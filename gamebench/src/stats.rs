//! Turns frame times into numbers that can be trusted, and says when a difference is too small to mean anything.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pass {
    pub average: f64,
    pub low1: f64,
    pub low01: f64,
    /// The slowest and the fastest single frame, as FPS.
    pub slowest: f64,
    pub fastest: f64,
    pub frames: usize,
    pub seconds: f64,
}

/// `ms` holds the time each frame took. The lows are the average speed of the slowest 1 % and 0.1 % of the frames.
pub fn pass(ms: &[f64]) -> Option<Pass> {
    let mut v: Vec<f64> = ms.iter().copied().filter(|m| m.is_finite() && *m > 0.0).collect();
    if v.len() < 2 {
        return None;
    }
    let total: f64 = v.iter().sum();
    v.sort_by(|a, b| b.total_cmp(a));
    let low = |part: f64| {
        let n = ((v.len() as f64 * part).ceil() as usize).max(1);
        1000.0 * n as f64 / v[..n].iter().sum::<f64>()
    };
    Some(Pass { average: 1000.0 * v.len() as f64 / total, low1: low(0.01), low01: low(0.001), slowest: 1000.0 / v[0], fastest: 1000.0 / v[v.len() - 1], frames: v.len(), seconds: total / 1000.0 })
}

pub fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n == 0 { 0.0 } else if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Change {
    pub percent: f64,
    /// False means "no certain difference".
    pub certain: bool,
}

/// Compares the same number before and after. It only counts when the slowest run of one side beats the fastest of
/// the other, and the difference is at least 1 %.
pub fn compare(before: &[f64], after: &[f64]) -> Option<Change> {
    if before.is_empty() || after.is_empty() {
        return None;
    }
    let (b, a) = (median(before.to_vec()), median(after.to_vec()));
    if b <= 0.0 {
        return None;
    }
    let percent = (a - b) / b * 100.0;
    let max = |v: &[f64]| v.iter().copied().fold(f64::MIN, f64::max);
    let min = |v: &[f64]| v.iter().copied().fold(f64::MAX, f64::min);
    let apart = min(after) > max(before) || min(before) > max(after);
    Some(Change { percent, certain: before.len() >= 3 && after.len() >= 3 && apart && percent.abs() >= 1.0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn average_is_frames_per_second_and_lows_are_the_slow_frames() {
        let mut ms = vec![10.0; 990];
        ms.extend([50.0; 10]);
        let p = pass(&ms).unwrap();
        assert!((p.average - 1000.0 * 1000.0 / 10400.0).abs() < 1e-6);
        assert!((p.low1 - 20.0).abs() < 1e-9);
        assert!((p.low01 - 20.0).abs() < 1e-9);
        assert!(p.low01 <= p.low1 && p.low1 <= p.average);
        assert_eq!(pass(&[f64::NAN, 0.0, 5.0]), None);
    }

    #[test]
    fn noise_is_not_called_a_gain() {
        assert!(!compare(&[100.0, 103.0, 98.0], &[102.0, 101.0, 105.0]).unwrap().certain);
        assert!(!compare(&[100.0, 100.0, 100.0], &[100.4, 100.5, 100.6]).unwrap().certain);
        assert!(!compare(&[100.0], &[120.0]).unwrap().certain);
    }

    #[test]
    fn a_clear_change_is_reported_both_ways() {
        let up = compare(&[100.0, 101.0, 99.0], &[110.0, 111.0, 109.0]).unwrap();
        assert!(up.certain && (up.percent - 10.0).abs() < 1e-9);
        let down = compare(&[110.0, 111.0, 109.0], &[100.0, 101.0, 99.0]).unwrap();
        assert!(down.certain && down.percent < 0.0);
    }
}
