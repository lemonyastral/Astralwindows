//! A small honest benchmark: what this PC does per second, measured with its own work, not a game.
//! Run it before and after changes and compare. Higher is better for every number except `latency_ms`.

use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct BenchResult {
    pub taken: u64,
    pub label: String,
    /// Millions of mixing steps per second on one core.
    pub cpu_single: f64,
    /// The same on all cores at once.
    pub cpu_multi: f64,
    /// Memory copy speed in MB per second.
    pub memory_mbs: f64,
    /// Writing and reading a temporary file, MB per second.
    pub disk_write_mbs: f64,
    pub disk_read_mbs: f64,
    /// Time to open a connection to the internet. `None` when offline.
    pub latency_ms: Option<f64>,
}

#[derive(Clone, Copy, Debug)]
pub struct Plan {
    pub cpu_millis: u64,
    pub memory_mb: usize,
    pub disk_mb: usize,
}

impl Plan {
    pub const FULL: Plan = Plan { cpu_millis: 1200, memory_mb: 256, disk_mb: 256 };
    pub const QUICK: Plan = Plan { cpu_millis: 40, memory_mb: 8, disk_mb: 4 };
}

/// Runs a mixing loop for about `millis` and returns millions of steps per second.
fn cpu_rate(millis: u64) -> f64 {
    let end = Duration::from_millis(millis.max(1));
    let start = Instant::now();
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut steps: u64 = 0;
    while start.elapsed() < end {
        for _ in 0..100_000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x = x.wrapping_mul(0x2545_F491_4F6C_DD1D);
        }
        steps += 100_000;
    }
    std::hint::black_box(x);
    steps as f64 / start.elapsed().as_secs_f64() / 1e6
}

fn cpu_multi(millis: u64) -> f64 {
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let handles: Vec<_> = (0..n).map(|_| std::thread::spawn(move || cpu_rate(millis))).collect();
    handles.into_iter().filter_map(|h| h.join().ok()).sum()
}

fn memory_rate(mb: usize) -> f64 {
    let size = mb.max(1) * 1024 * 1024;
    let src = vec![7u8; size];
    let mut dst = vec![0u8; size];
    let start = Instant::now();
    let rounds = 4;
    for r in 0..rounds {
        dst.copy_from_slice(&src);
        dst[r] = dst[r].wrapping_add(1);
        std::hint::black_box(&dst);
    }
    (size * rounds) as f64 / 1e6 / start.elapsed().as_secs_f64()
}

/// (write MB/s, read MB/s). The file is removed afterwards. Reads may come from the system cache, which is the same
/// before and after, so the comparison stays fair.
fn disk_rates(dir: &Path, mb: usize) -> Result<(f64, f64), String> {
    let path = dir.join(format!("astral-bench-{}.tmp", std::process::id()));
    let result = (|| {
        let block = vec![0xA5u8; 1024 * 1024];
        let start = Instant::now();
        {
            let mut f = std::fs::File::create(&path).map_err(|e| e.to_string())?;
            for _ in 0..mb.max(1) {
                f.write_all(&block).map_err(|e| e.to_string())?;
            }
            f.sync_all().map_err(|e| e.to_string())?;
        }
        let write = mb.max(1) as f64 / start.elapsed().as_secs_f64();
        let start = Instant::now();
        let mut f = std::fs::File::open(&path).map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; 1024 * 1024];
        let mut total = 0usize;
        loop {
            let n = f.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            total += n;
        }
        Ok((write, total as f64 / 1e6 / start.elapsed().as_secs_f64()))
    })();
    let _ = std::fs::remove_file(&path);
    result
}

pub fn run(plan: Plan, temp_dir: &Path, label: &str, now: u64, latency_ms: Option<f64>) -> Result<BenchResult, String> {
    let (w, r) = disk_rates(temp_dir, plan.disk_mb)?;
    Ok(BenchResult {
        taken: now,
        label: label.to_string(),
        cpu_single: cpu_rate(plan.cpu_millis),
        cpu_multi: cpu_multi(plan.cpu_millis),
        memory_mbs: memory_rate(plan.memory_mb),
        disk_write_mbs: w,
        disk_read_mbs: r,
        latency_ms,
    })
}

/// Percent change from `before` to `after`. For latency a drop is an improvement, so the sign is flipped.
pub fn change_percent(before: f64, after: f64, lower_is_better: bool) -> Option<f64> {
    if !before.is_finite() || !after.is_finite() || before <= 0.0 {
        return None;
    }
    let p = (after - before) / before * 100.0;
    Some(if lower_is_better { -p } else { p })
}

pub const HISTORY_LIMIT: usize = 20;

pub fn load_history(path: &Path) -> Vec<BenchResult> {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// Adds a run (newest first) and keeps the last `HISTORY_LIMIT`.
pub fn save_run(path: &Path, run: BenchResult) -> Result<Vec<BenchResult>, String> {
    let mut all = load_history(path);
    all.insert(0, run);
    all.truncate(HISTORY_LIMIT);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| e.to_string())?;
    Ok(all)
}

pub fn clear_history(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("astral-bench-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn quick_run_measures_everything_and_cleans_up() {
        let d = tmp("run");
        let r = run(Plan::QUICK, &d, "test", 5, Some(12.0)).unwrap();
        assert!(r.cpu_single > 0.0 && r.cpu_multi > 0.0 && r.memory_mbs > 0.0);
        assert!(r.disk_write_mbs > 0.0 && r.disk_read_mbs > 0.0);
        assert_eq!(r.latency_ms, Some(12.0));
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 0, "the temporary file must be removed");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn disk_test_in_a_missing_folder_is_an_error_not_a_panic() {
        assert!(run(Plan::QUICK, Path::new("/definitely/not/here"), "x", 0, None).is_err());
    }

    #[test]
    fn change_percent_handles_direction_and_bad_input() {
        assert_eq!(change_percent(100.0, 125.0, false), Some(25.0));
        assert_eq!(change_percent(20.0, 10.0, true), Some(50.0));
        assert_eq!(change_percent(0.0, 5.0, false), None);
        assert_eq!(change_percent(f64::NAN, 5.0, false), None);
    }

    #[test]
    fn history_keeps_newest_first_and_a_limit() {
        let d = tmp("hist");
        let p = d.join("sub").join("bench.json");
        let mk = |t: u64| BenchResult { taken: t, label: String::new(), cpu_single: 1.0, cpu_multi: 1.0, memory_mbs: 1.0, disk_write_mbs: 1.0, disk_read_mbs: 1.0, latency_ms: None };
        for t in 0..(HISTORY_LIMIT as u64 + 5) {
            save_run(&p, mk(t)).unwrap();
        }
        let h = load_history(&p);
        assert_eq!(h.len(), HISTORY_LIMIT);
        assert_eq!(h[0].taken, HISTORY_LIMIT as u64 + 4);
        clear_history(&p).unwrap();
        assert!(load_history(&p).is_empty());
        clear_history(&p).unwrap();
        std::fs::write(&p, "not json").ok();
        assert!(load_history(&p).is_empty());
        std::fs::remove_dir_all(&d).ok();
    }
}
