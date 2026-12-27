//! Lets an NVIDIA card use all the power its maker allows. The limit is one the driver itself reports, never higher.
//! The driver forgets it at a restart, so Astral sets it again when it opens.

use crate::types::Shell;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Card {
    pub index: u32,
    pub name: String,
    /// All in watts.
    pub now: f32,
    pub normal: f32,
    pub max: f32,
}

/// Lines of index, name, limit now, normal limit and highest limit. Laptops often say `[N/A]` and are left out.
pub fn parse(text: &str) -> Vec<Card> {
    text.lines()
        .filter_map(|l| {
            let (index, rest) = l.split_once(',')?;
            // A name may hold a comma, so the numbers are read from the right.
            let mut p = rest.rsplitn(4, ',').map(str::trim);
            let mut watts = || p.next()?.parse::<f32>().ok().filter(|w| w.is_finite() && *w > 0.0);
            let (max, normal, now) = (watts()?, watts()?, watts()?);
            Some(Card { index: index.trim().parse().ok()?, name: p.next()?.to_string(), now, normal, max }).filter(|c| c.max >= c.normal)
        })
        .collect()
}

pub fn cards(sh: &dyn Shell) -> Vec<Card> {
    match sh.run("nvidia-smi", &["--query-gpu=index,name,power.limit,power.default_limit,power.max_limit", "--format=csv,noheader,nounits"]) {
        Ok(o) if o.ok => parse(&o.stdout),
        _ => Vec::new(),
    }
}

fn set(sh: &dyn Shell, card: &Card, watts: f32) -> Result<(), String> {
    let o = sh.run("nvidia-smi", &["-i", &card.index.to_string(), "-pl", &format!("{watts:.2}")])?;
    let now = cards(sh).into_iter().find(|c| c.index == card.index).map(|c| c.now);
    if o.ok && now.is_some_and(|n| (n - watts).abs() < 1.0) {
        Ok(())
    } else {
        Err(format!("The driver would not change the power limit of {}.", card.name))
    }
}

/// Whether the user turned it on.
pub fn is_on(mark: &Path) -> bool {
    mark.is_file()
}

/// Gives every card its highest limit. Tells which ones changed, with what they had before.
pub fn raise(sh: &dyn Shell, mark: &Path) -> Result<Vec<Card>, String> {
    let low: Vec<Card> = cards(sh).into_iter().filter(|c| c.max - c.now >= 1.0).collect();
    if low.is_empty() && !is_on(mark) {
        return Err("No NVIDIA card here can use more power than it does.".into());
    }
    if let Some(d) = mark.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    if !is_on(mark) {
        // What each card had, so undo gives back a limit the user set with another program.
        let had: BTreeMap<u32, f32> = low.iter().map(|c| (c.index, c.now)).collect();
        std::fs::write(mark, serde_json::to_string(&had).map_err(|e| e.to_string())?).map_err(|e| format!("Could not save the choice: {e}"))?;
    }
    for c in &low {
        if let Err(e) = set(sh, c, c.max) {
            let _ = undo(sh, mark);
            return Err(e);
        }
    }
    Ok(low)
}

/// Back to the limit each card had. Tells whether there was anything to undo.
pub fn undo(sh: &dyn Shell, mark: &Path) -> Result<bool, String> {
    if !is_on(mark) {
        return Ok(false);
    }
    let had: BTreeMap<u32, f32> = std::fs::read_to_string(mark).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    for c in cards(sh) {
        let before = had.get(&c.index).copied().filter(|w| *w <= c.max).unwrap_or(c.normal);
        if (c.now - before).abs() >= 1.0 {
            set(sh, &c, before)?;
        }
    }
    std::fs::remove_file(mark).map_err(|e| e.to_string())?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::ShellOutput;
    use std::cell::Cell;

    /// A driver with one card that can go from 200 to 220 watts.
    struct Driver {
        now: Cell<f32>,
        refuses: bool,
    }
    impl Shell for Driver {
        fn run(&self, program: &str, args: &[&str]) -> Result<ShellOutput, String> {
            assert_eq!(program, "nvidia-smi");
            if let ["-i", "0", "-pl", w] = args {
                if !self.refuses {
                    self.now.set(w.parse().unwrap());
                }
            }
            Ok(ShellOutput { ok: true, stdout: format!("0, NVIDIA GeForce RTX 4070, {:.2}, 200.00, 220.00\n", self.now.get()), ..Default::default() })
        }
    }

    #[test]
    fn goes_to_the_makers_limit_and_back() {
        let mark = std::env::temp_dir().join(format!("astral-power-{}", std::process::id()));
        let _ = std::fs::remove_file(&mark);
        let d = Driver { now: Cell::new(190.0), refuses: false };
        assert!(!undo(&d, &mark).unwrap());
        assert_eq!(raise(&d, &mark).unwrap()[0].now, 190.0);
        assert_eq!((d.now.get(), is_on(&mark)), (220.0, true));
        // After a restart the driver has forgotten it.
        d.now.set(200.0);
        raise(&d, &mark).unwrap();
        assert_eq!(d.now.get(), 220.0);
        assert!(undo(&d, &mark).unwrap());
        assert_eq!((d.now.get(), is_on(&mark)), (190.0, false), "the limit the user had");
        let no = Driver { now: Cell::new(200.0), refuses: true };
        assert!(raise(&no, &mark).is_err() && !is_on(&mark));
    }

    #[test]
    fn a_laptop_without_the_setting_is_left_out() {
        assert!(parse("0, NVIDIA GeForce RTX 4060 Laptop GPU, [N/A], [N/A], 140.00\n").is_empty());
        assert_eq!(parse("1, NVIDIA, Inc. Card, 90.5, 100.00, 100.00")[0].name, "NVIDIA, Inc. Card");
        assert!(parse("Failed to initialize NVML").is_empty());
    }
}
