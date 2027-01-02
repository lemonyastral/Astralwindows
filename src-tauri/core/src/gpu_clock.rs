//! A little higher clocks for an NVIDIA card, through the same library that comes with the driver. No other program is needed.
//! The voltage is never touched. The driver forgets the clocks at a restart, and Astral only sets them again when the user has
//! tried them and pressed Keep, and nothing has crashed since.

use serde::{Deserialize, Serialize};
use std::path::Path;

/// Higher than this is for people with other tools and a lot of patience.
pub const MOST_CORE: i32 = 200;
/// As MSI Afterburner counts it. The driver counts memory twice.
pub const MOST_MEMORY: i32 = 1200;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Boost {
    pub core: i32,
    pub memory: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    /// Which card. The others are never touched.
    pub index: u32,
    pub boost: Boost,
    /// What it had before, for example from MSI Afterburner.
    #[serde(default)]
    pub had: Boost,
    pub kept: bool,
    /// Seconds since 1970.
    pub at: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Card {
    pub index: u32,
    pub name: String,
    pub now: Boost,
    pub most: Boost,
}

/// The library in the driver, so that the logic can be tested without a card.
pub trait Driver {
    fn cards(&self) -> Vec<Card>;
    fn set(&self, index: u32, b: Boost) -> Result<(), String>;
}

/// Never below normal, and never above our own limit or the driver's.
pub fn fit(b: Boost, most: Boost) -> Boost {
    Boost { core: b.core.clamp(0, most.core.clamp(0, MOST_CORE)), memory: b.memory.clamp(0, most.memory.clamp(0, MOST_MEMORY)) }
}

pub fn load(file: &Path) -> Option<Saved> {
    crate::kept::read(file).ok().flatten()
}
fn save(file: &Path, s: &Saved) -> Result<(), String> {
    crate::kept::write(file, &serde_json::to_string(s).map_err(|e| e.to_string())?).map_err(|e| format!("Could not save the choice: {e}"))
}

/// Sets the clocks on trial: a restart takes them away again.
pub fn attempt(d: &dyn Driver, file: &Path, index: u32, b: Boost, now: u64) -> Result<Boost, String> {
    let cards = d.cards();
    let c = cards.iter().find(|c| c.index == index).ok_or("This card does not let the driver change its clocks.")?;
    let b = fit(b, c.most);
    // The one card that was raised before goes back first, so that only one is ever raised.
    let old = load(file);
    if old.as_ref().is_some_and(|o| o.index != index) {
        undo(d, file)?;
    }
    if b == Boost::default() {
        let _ = crate::kept::remove(file);
        if c.now != b {
            d.set(index, b)?;
        }
        return Ok(b);
    }
    let had = old.filter(|o| o.index == index).map_or(c.now, |o| o.had);
    // Written down first, so that undo knows about it whatever happens.
    save(file, &Saved { index, boost: b, had, kept: false, at: now })?;
    if let Err(e) = d.set(index, b) {
        let _ = undo(d, file);
        return Err(e);
    }
    Ok(b)
}

pub fn keep(file: &Path, now: u64) -> Result<(), String> {
    let s = load(file).ok_or("There is nothing on trial.")?;
    save(file, &Saved { kept: true, at: now, ..s })
}

/// What the card had before. Tells whether there was anything to undo.
pub fn undo(d: &dyn Driver, file: &Path) -> Result<bool, String> {
    if !file.is_file() {
        return Ok(false);
    }
    // A file that cannot be read tells nothing, so the first card becomes normal.
    let s = load(file).unwrap_or_default();
    if let Some(c) = d.cards().iter().find(|c| c.index == s.index && c.now != s.had) {
        d.set(c.index, s.had)?;
    }
    crate::kept::remove(file).map_err(|e| e.to_string())?;
    Ok(true)
}

/// At the start of Astral. `crashed_since` tells whether the driver or the whole PC has crashed after a time.
/// Gives what was set, or why it was taken away.
pub fn again(d: &dyn Driver, file: &Path, crashed_since: &dyn Fn(u64) -> bool) -> Result<Option<Boost>, String> {
    let Some(s) = load(file) else { return Ok(None) };
    if crashed_since(s.at) {
        // Normal, and not what it had: that can be the cause too.
        if d.cards().iter().any(|c| c.index == s.index && c.now != Boost::default()) {
            let _ = d.set(s.index, Boost::default());
        }
        let _ = crate::kept::remove(file);
        return Err("The graphics driver or the PC has crashed since the clocks were raised, so they are normal again.".into());
    }
    if !s.kept {
        // A trial that was never kept. After a restart the driver has forgotten it, and so does Astral.
        if d.cards().iter().all(|c| c.index != s.index || c.now != fit(s.boost, c.most)) {
            let _ = crate::kept::remove(file);
        }
        return Ok(None);
    }
    if let Some(c) = d.cards().iter().find(|c| c.index == s.index && c.now != fit(s.boost, c.most)) {
        // The PC has restarted, and everybody's clocks are forgotten.
        save(file, &Saved { had: Boost::default(), ..s.clone() })?;
        d.set(c.index, fit(s.boost, c.most))?;
    }
    Ok(Some(s.boost))
}

#[cfg(windows)]
pub use crate::nvml::Clocks;

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct Fake { now: Cell<Boost>, refuses: bool }
    impl Driver for Fake {
        fn cards(&self) -> Vec<Card> {
            vec![Card { index: 0, name: "NVIDIA GeForce RTX 4080 SUPER".into(), now: self.now.get(), most: Boost { core: 1000, memory: 3000 } }]
        }
        fn set(&self, _: u32, b: Boost) -> Result<(), String> {
            if self.refuses && b != Boost::default() { return Err("no".into()) }
            self.now.set(b);
            Ok(())
        }
    }
    fn file(n: &str) -> std::path::PathBuf {
        let f = std::env::temp_dir().join(format!("astral-clock-{n}-{}", std::process::id()));
        let _ = std::fs::remove_file(&f);
        f
    }
    const B: Boost = Boost { core: 100, memory: 400 };

    #[test]
    fn a_trial_is_forgotten_and_a_kept_one_comes_back() {
        let (d, f) = (Fake { now: Cell::new(Boost::default()), refuses: false }, file("keep"));
        assert_eq!(attempt(&d, &f, 0, B, 10).unwrap(), B);
        assert!(!load(&f).unwrap().kept);
        // Restart: the driver forgets, and so does Astral.
        d.now.set(Boost::default());
        assert_eq!(again(&d, &f, &|_| false).unwrap(), None);
        assert!(load(&f).is_none() && d.now.get() == Boost::default());
        attempt(&d, &f, 0, B, 20).unwrap();
        keep(&f, 30).unwrap();
        d.now.set(Boost::default());
        assert_eq!(again(&d, &f, &|t| { assert_eq!(t, 30); false }).unwrap(), Some(B));
        assert_eq!(d.now.get(), B);
        assert!(undo(&d, &f).unwrap() && !undo(&d, &f).unwrap());
        assert_eq!(d.now.get(), Boost::default());
    }

    #[test]
    fn undo_gives_back_what_another_program_had_set() {
        let other = Boost { core: 45, memory: 100 };
        let (d, f) = (Fake { now: Cell::new(other), refuses: false }, file("had"));
        attempt(&d, &f, 0, B, 10).unwrap();
        attempt(&d, &f, 0, Boost { core: 120, memory: 400 }, 11).unwrap();
        assert!(undo(&d, &f).unwrap());
        assert_eq!(d.now.get(), other);
        // "Normal clocks" means normal.
        attempt(&d, &f, 0, B, 10).unwrap();
        attempt(&d, &f, 0, Boost::default(), 12).unwrap();
        assert!(d.now.get() == Boost::default() && load(&f).is_none());
        // A damaged file must not stop the undo.
        attempt(&d, &f, 0, B, 10).unwrap();
        std::fs::write(&f, "{").unwrap();
        assert!(undo(&d, &f).unwrap() && d.now.get() == Boost::default());
    }

    #[test]
    fn a_crash_takes_it_away_for_good() {
        let (d, f) = (Fake { now: Cell::new(Boost::default()), refuses: false }, file("crash"));
        attempt(&d, &f, 0, B, 20).unwrap();
        keep(&f, 30).unwrap();
        assert!(again(&d, &f, &|_| true).is_err());
        assert!(load(&f).is_none() && d.now.get() == Boost::default());
        // Also a trial that crashed without a restart.
        attempt(&d, &f, 0, B, 20).unwrap();
        assert!(again(&d, &f, &|_| true).is_err() && d.now.get() == Boost::default());
    }

    #[test]
    fn nothing_goes_over_the_limits_and_a_refusal_leaves_nothing() {
        assert_eq!(fit(Boost { core: 999, memory: 9999 }, Boost { core: 1000, memory: 3000 }), Boost { core: MOST_CORE, memory: MOST_MEMORY });
        assert_eq!(fit(Boost { core: 150, memory: 900 }, Boost { core: 90, memory: -5 }), Boost { core: 90, memory: 0 });
        assert_eq!(fit(Boost { core: -50, memory: -1 }, Boost { core: 90, memory: 90 }), Boost::default());
        let (d, f) = (Fake { now: Cell::new(Boost::default()), refuses: true }, file("no"));
        assert!(attempt(&d, &f, 0, B, 1).is_err() && load(&f).is_none());
        assert!(attempt(&d, &f, 7, B, 1).is_err() && keep(&f, 1).is_err());
    }
}
