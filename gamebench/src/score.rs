//! From measurements to points, and the list of earlier results.

use crate::memory::Memory;
use crate::stats::{self, Change, Pass};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Raise this when the tests change, so that old results are never compared with new ones.
pub const VERSION: u32 = 2;

/// One time through all tests.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Round {
    pub graphics1: Pass,
    pub graphics2: Pass,
    /// Physics steps per second.
    pub cpu: f64,
    pub memory: Memory,
    pub combined: Pass,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Points {
    pub total: f64,
    pub graphics: f64,
    pub cpu: f64,
    pub memory: f64,
    pub combined: f64,
}

fn harmonic(v: &[(f64, f64)]) -> f64 {
    if v.iter().any(|x| x.1 <= 0.0) {
        return 0.0;
    }
    v.iter().map(|x| x.0).sum::<f64>() / v.iter().map(|x| x.0 / x.1).sum::<f64>()
}

impl Round {
    /// A weighted harmonic mean: one weak part pulls the total down, like it does in a game.
    pub fn points(&self) -> Points {
        let graphics = 100.0 * harmonic(&[(1.0, self.graphics1.average), (1.0, self.graphics2.average)]);
        let cpu = 10.0 * self.cpu;
        let memory = 100.0 * self.memory.gb_per_second;
        let combined = 100.0 * self.combined.average;
        Points { total: harmonic(&[(0.7, graphics), (0.15, cpu), (0.05, memory), (0.1, combined)]), graphics, cpu, memory, combined }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Outcome {
    pub version: u32,
    /// "Before", "After" or empty.
    pub label: String,
    /// Seconds since 1970.
    pub when: u64,
    pub preset: String,
    pub width: u32,
    pub height: u32,
    pub materials: u32,
    pub rays: u32,
    pub ray_tracing: bool,
    pub api: String,
    pub graphics_card: String,
    pub driver: String,
    pub processor: String,
    pub ram_gb: f64,
    pub points: Points,
    pub rounds: Vec<Round>,
}

impl Outcome {
    pub fn middle(&self, f: impl Fn(&Round) -> f64) -> f64 {
        stats::median(self.rounds.iter().map(f).collect())
    }

    /// Only results from the same test with the same settings can be compared.
    pub fn same_test(&self, o: &Outcome) -> bool {
        (self.version, self.width, self.height, self.materials, self.rays, self.ray_tracing, &self.api) == (o.version, o.width, o.height, o.materials, o.rays, o.ray_tracing, &o.api)
    }

    pub fn against(&self, old: &Outcome, f: impl Fn(&Round) -> f64) -> Option<Change> {
        let v = |o: &Outcome| o.rounds.iter().map(&f).collect::<Vec<_>>();
        stats::compare(&v(old), &v(self))
    }
}

pub fn middle(rounds: &[Round]) -> Points {
    let p: Vec<Points> = rounds.iter().map(Round::points).collect();
    let m = |f: fn(&Points) -> f64| stats::median(p.iter().map(f).collect());
    Points { total: m(|p| p.total), graphics: m(|p| p.graphics), cpu: m(|p| p.cpu), memory: m(|p| p.memory), combined: m(|p| p.combined) }
}

/// The result to compare with: the newest "Before" with the same settings, or otherwise the newest one at all.
pub fn earlier<'a>(all: &'a [Outcome], now: &Outcome) -> Option<&'a Outcome> {
    let mut same: Vec<&Outcome> = all.iter().filter(|o| o.same_test(now) && o.when < now.when).collect();
    same.sort_by_key(|o| o.when);
    if now.label == "After" {
        if let Some(o) = same.iter().rev().find(|o| o.label == "Before") {
            return Some(o);
        }
    }
    same.last().copied()
}

pub fn folder() -> Option<PathBuf> {
    let base = if cfg!(windows) { std::env::var_os("LOCALAPPDATA").map(PathBuf::from) } else { std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")) };
    base.map(|b| b.join("AstralCity"))
}

pub fn load(dir: &Path) -> Vec<Outcome> {
    let Ok(text) = std::fs::read(dir.join("results.json")) else { return vec![] };
    serde_json::from_slice(&text).unwrap_or_else(|_| {
        // Keep a file that cannot be read instead of writing over it.
        let _ = std::fs::rename(dir.join("results.json"), dir.join("results-unreadable.json"));
        vec![]
    })
}

pub fn save(dir: &Path, all: &[Outcome]) -> Result<(), String> {
    let bad = |e: std::io::Error| format!("The result could not be saved: {e}");
    std::fs::create_dir_all(dir).map_err(bad)?;
    let text = serde_json::to_vec_pretty(&all[all.len().saturating_sub(200)..]).map_err(|e| e.to_string())?;
    // Written next to it first, so a power cut never leaves half a file.
    std::fs::write(dir.join("results.new"), text).map_err(bad)?;
    std::fs::rename(dir.join("results.new"), dir.join("results.json")).map_err(bad)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn round(k: f64) -> Round {
        let p = |a: f64| Pass { average: a * k, low1: a * k * 0.7, low01: a * k * 0.55, slowest: a * k * 0.4, fastest: a * k * 1.6, frames: 1000, seconds: 10.0 };
        Round { graphics1: p(80.0), graphics2: p(50.0), cpu: 600.0 * k, memory: Memory { gb_per_second: 60.0 * k, nanoseconds: 80.0 / k }, combined: p(55.0) }
    }

    pub fn outcome(label: &str, when: u64, k: [f64; 3]) -> Outcome {
        let rounds: Vec<Round> = k.map(round).into();
        Outcome { version: VERSION, label: label.into(), when, preset: "4K Ultra".into(), width: 3840, height: 2160, materials: 2048, rays: 1, ray_tracing: true, api: "dx12".into(), graphics_card: "Example".into(), driver: String::new(), processor: "Example".into(), ram_gb: 32.0, points: middle(&rounds), rounds }
    }

    #[test]
    fn twice_as_fast_gives_twice_the_points() {
        let (a, b) = (round(1.0).points(), round(2.0).points());
        assert!((b.total / a.total - 2.0).abs() < 1e-9 && a.total > 0.0);
        // The weakest part counts more than in an ordinary average.
        assert!(a.total < a.graphics.max(a.combined).max(a.cpu));
    }

    #[test]
    fn after_is_compared_with_the_newest_before() {
        let all = vec![outcome("Before", 1, [1.0; 3]), outcome("Before", 2, [1.0, 1.01, 0.99]), outcome("After", 3, [1.2; 3])];
        let now = outcome("After", 4, [1.1, 1.11, 1.09]);
        let old = earlier(&all, &now).unwrap();
        assert_eq!(old.when, 2);
        let c = now.against(old, |r| r.points().total).unwrap();
        assert!(c.certain && (c.percent - 10.0).abs() < 1e-6);
        let mut other = now.clone();
        other.width = 1920;
        assert!(earlier(&all, &other).is_none());
    }

    #[test]
    fn results_survive_saving_and_a_broken_file_is_kept() {
        let dir = std::env::temp_dir().join(format!("astral-city-test-{}", std::process::id()));
        save(&dir, &[outcome("Before", 1, [1.0; 3])]).unwrap();
        assert_eq!(load(&dir).len(), 1);
        std::fs::write(dir.join("results.json"), "broken").unwrap();
        assert!(load(&dir).is_empty());
        assert!(dir.join("results-unreadable.json").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
