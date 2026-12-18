use crate::journal::{GameModeSaved, Journal, PowerSaved, Saved};
use crate::tweaks::{self, Action, RegOp, TweakDef};
use crate::types::{Registry, Shell};
use serde::Serialize;
use std::path::PathBuf;

const ULTIMATE_TEMPLATE: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";
const HIGH_PERFORMANCE: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";

#[derive(Clone, Debug, Serialize)]
pub struct TweakInfo {
    pub id: String,
    pub title: String,
    pub sub: String,
    pub category: String,
    pub advanced: bool,
    pub note: Option<String>,
    pub implemented: bool,
    pub applied: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct RestoreOutcome {
    pub created: bool,
    pub message: String,
}

pub struct Engine<R: Registry, S: Shell> {
    reg: R,
    sh: S,
    journal_path: PathBuf,
}

/// Finds the first GUID in text. Works in any Windows language because it ignores the words around it.
pub fn find_guid(text: &str) -> Option<String> {
    text.split(|c: char| !(c.is_ascii_hexdigit() || c == '-'))
        .find(|tok| {
            let b = tok.as_bytes();
            b.len() == 36 && b[8] == b'-' && b[13] == b'-' && b[18] == b'-' && b[23] == b'-'
        })
        .map(|t| t.to_lowercase())
}

impl<R: Registry, S: Shell> Engine<R, S> {
    pub fn new(reg: R, sh: S, journal_path: PathBuf) -> Self {
        Engine { reg, sh, journal_path }
    }

    fn load(&self) -> Result<Journal, String> {
        Journal::load(&self.journal_path)
    }

    fn save(&self, j: &Journal) -> Result<(), String> {
        j.save(&self.journal_path)
    }

    // ---------- listing ----------

    pub fn list(&self) -> Result<Vec<TweakInfo>, String> {
        let j = self.load()?;
        let active = self.active_scheme().ok();
        Ok(tweaks::TWEAKS
            .iter()
            .map(|t| TweakInfo {
                id: t.id.to_string(),
                title: t.title.to_string(),
                sub: t.sub.to_string(),
                category: t.category.to_string(),
                advanced: t.advanced,
                note: t.note.map(|s| s.to_string()),
                implemented: !matches!(t.action, Action::Planned),
                applied: self.is_applied(t, &j, active.as_deref()),
            })
            .collect())
    }

    fn is_applied(&self, t: &TweakDef, j: &Journal, active: Option<&str>) -> bool {
        match t.action {
            Action::Registry(ops) => ops.iter().all(|op| {
                matches!(self.reg.read(op.hive, op.key, op.name), Ok(Some(v)) if v == op.value.to_raw())
            }),
            Action::PowerPlan => match (&j.power, active) {
                (Some(p), Some(a)) => p.activated == a,
                _ => false,
            },
            Action::Planned => false,
        }
    }

    // ---------- apply / revert ----------

    pub fn set(&mut self, id: &str, enabled: bool) -> Result<(), String> {
        let t = tweaks::find(id).ok_or_else(|| format!("Unknown tweak: {id}"))?;
        match (t.action, enabled) {
            (Action::Registry(ops), true) => self.apply_registry(t.id, ops),
            (Action::Registry(ops), false) => self.revert_registry(t.id, ops),
            (Action::PowerPlan, true) => self.apply_power(),
            (Action::PowerPlan, false) => self.revert_power(),
            (Action::Planned, _) => Err(format!("\"{}\" is not available yet.", t.title)),
        }
    }

    fn apply_registry(&mut self, id: &str, ops: &'static [RegOp]) -> Result<(), String> {
        let mut j = self.load()?;
        // Capture the original values only the first time, so re-applying never loses them.
        if !j.tweaks.contains_key(id) {
            let mut saved = Vec::new();
            for op in ops {
                let prev = self.reg.read(op.hive, op.key, op.name)?;
                saved.push(Saved { hive: op.hive, key: op.key.to_string(), name: op.name.to_string(), prev });
            }
            j.tweaks.insert(id.to_string(), saved);
            // Journal first, registry second: a crash in between can never lose the originals.
            self.save(&j)?;
        }
        for (i, op) in ops.iter().enumerate() {
            if let Err(e) = self.reg.write(op.hive, op.key, op.name, &op.value.to_raw()) {
                // Roll back what this call already changed.
                let saved = j.tweaks.get(id).cloned().unwrap_or_default();
                for s in saved.iter().take(i) {
                    let _ = self.restore_one(s);
                }
                j.tweaks.remove(id);
                let _ = self.save(&j);
                return Err(format!("Could not change {}: {e}", op.name));
            }
        }
        Ok(())
    }

    fn restore_one(&mut self, s: &Saved) -> Result<(), String> {
        match &s.prev {
            Some(v) => self.reg.write(s.hive, &s.key, &s.name, v),
            None => self.reg.delete(s.hive, &s.key, &s.name),
        }
    }

    fn revert_registry(&mut self, id: &str, ops: &'static [RegOp]) -> Result<(), String> {
        let mut j = self.load()?;
        if let Some(saved) = j.tweaks.get(id).cloned() {
            for s in &saved {
                self.restore_one(s)?;
            }
            j.tweaks.remove(id);
            self.save(&j)
        } else {
            // Applied by something else: fall back to the Windows default.
            for op in ops {
                match op.default {
                    Some(d) => self.reg.write(op.hive, op.key, op.name, &d.to_raw())?,
                    None => self.reg.delete(op.hive, op.key, op.name)?,
                }
            }
            Ok(())
        }
    }

    // ---------- power plan ----------

    fn active_scheme(&self) -> Result<String, String> {
        let out = self.sh.run("powercfg", &["/getactivescheme"])?;
        if !out.ok {
            return Err(format!("powercfg failed: {}", out.stderr.trim()));
        }
        find_guid(&out.stdout).ok_or_else(|| "Could not read the active power plan.".to_string())
    }

    fn apply_power(&mut self) -> Result<(), String> {
        let mut j = self.load()?;
        if j.power.is_some() {
            return Ok(());
        }
        let previous = self.active_scheme()?;
        let (activated, created) = {
            let dup = self.sh.run("powercfg", &["-duplicatescheme", ULTIMATE_TEMPLATE])?;
            match (dup.ok, find_guid(&dup.stdout)) {
                (true, Some(g)) => (g, true),
                _ => (HIGH_PERFORMANCE.to_string(), false),
            }
        };
        j.power = Some(PowerSaved { previous, activated: activated.clone(), created });
        self.save(&j)?;
        let set = self.sh.run("powercfg", &["/setactive", &activated])?;
        if !set.ok {
            if created {
                let _ = self.sh.run("powercfg", &["/delete", &activated]);
            }
            j.power = None;
            let _ = self.save(&j);
            return Err("Windows would not switch the power plan on this PC.".to_string());
        }
        Ok(())
    }

    fn revert_power(&mut self) -> Result<(), String> {
        let mut j = self.load()?;
        let Some(p) = j.power.clone() else { return Ok(()) };
        let back = self.sh.run("powercfg", &["/setactive", &p.previous])?;
        if !back.ok {
            // The old plan is gone: fall back to Balanced rather than stay on the new one.
            let bal = self.sh.run("powercfg", &["/setactive", BALANCED])?;
            if !bal.ok {
                return Err("Could not restore the previous power plan.".to_string());
            }
        }
        if p.created {
            let _ = self.sh.run("powercfg", &["/delete", &p.activated]);
        }
        j.power = None;
        self.save(&j)
    }

    // ---------- game mode ----------

    pub fn game_mode_active(&self) -> Result<bool, String> {
        Ok(self.load()?.game_mode.is_some())
    }

    pub fn game_mode_start(&mut self) -> Result<(), String> {
        let j = self.load()?;
        if j.game_mode.is_some() {
            return Ok(());
        }
        let power_by_game = j.power.is_none();
        if power_by_game {
            self.apply_power()?;
        }
        let mut j = self.load()?;
        j.game_mode = Some(GameModeSaved { power_by_game });
        self.save(&j)
    }

    pub fn game_mode_stop(&mut self) -> Result<(), String> {
        let j = self.load()?;
        let Some(g) = j.game_mode.clone() else { return Ok(()) };
        if g.power_by_game {
            self.revert_power()?;
        }
        let mut j = self.load()?;
        j.game_mode = None;
        self.save(&j)
    }

    // ---------- undo everything ----------

    /// Puts back every value Astral ever changed. Returns the ids that were undone.
    pub fn revert_all(&mut self) -> Result<Vec<String>, String> {
        let mut undone = Vec::new();
        let _ = self.game_mode_stop();
        let ids: Vec<String> = self.load()?.tweaks.keys().cloned().collect();
        for id in ids {
            if let Some(t) = tweaks::find(&id) {
                if let Action::Registry(ops) = t.action {
                    self.revert_registry(&id, ops)?;
                    undone.push(id);
                }
            }
        }
        if self.load()?.power.is_some() {
            self.revert_power()?;
            undone.push("power".to_string());
        }
        Ok(undone)
    }

    // ---------- restore point ----------

    pub fn create_restore_point(&self) -> Result<RestoreOutcome, String> {
        let script = "$ErrorActionPreference = 'Stop'; \
            try { Enable-ComputerRestore -Drive ($env:SystemDrive + '\\') } catch {}; \
            $start = Get-Date; \
            Checkpoint-Computer -Description 'Astral Windows Tool' -RestorePointType 'MODIFY_SETTINGS' -WarningAction SilentlyContinue; \
            $rp = Get-ComputerRestorePoint | Sort-Object SequenceNumber | Select-Object -Last 1; \
            if ($rp -and $rp.Description -eq 'Astral Windows Tool' -and [Management.ManagementDateTimeConverter]::ToDateTime($rp.CreationTime) -ge $start.AddMinutes(-1)) { 'ASTRAL_CREATED' } else { 'ASTRAL_SKIPPED' }";
        let out = self.sh.run("powershell", &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])?;
        if out.stdout.contains("ASTRAL_CREATED") {
            Ok(RestoreOutcome { created: true, message: "Restore point created.".into() })
        } else if out.stdout.contains("ASTRAL_SKIPPED") {
            Ok(RestoreOutcome {
                created: false,
                message: "Windows did not create a new restore point (it allows one every 24 hours). Your changes are still fully undoable from Astral.".into(),
            })
        } else {
            Err(format!("Could not create a restore point: {}", out.stderr.trim()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Hive, RawVal, ShellOutput};
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    type Store = Rc<RefCell<HashMap<String, RawVal>>>;

    struct FakeReg {
        store: Store,
        fail_on: Option<String>,
    }
    fn k(h: Hive, key: &str, name: &str) -> String {
        format!("{h:?}\\{key}\\{name}")
    }
    impl Registry for FakeReg {
        fn read(&self, h: Hive, key: &str, name: &str) -> Result<Option<RawVal>, String> {
            Ok(self.store.borrow().get(&k(h, key, name)).cloned())
        }
        fn write(&mut self, h: Hive, key: &str, name: &str, v: &RawVal) -> Result<(), String> {
            if self.fail_on.as_deref() == Some(name) {
                return Err("access denied".into());
            }
            self.store.borrow_mut().insert(k(h, key, name), v.clone());
            Ok(())
        }
        fn delete(&mut self, h: Hive, key: &str, name: &str) -> Result<(), String> {
            self.store.borrow_mut().remove(&k(h, key, name));
            Ok(())
        }
    }

    struct FakeShell {
        active: Rc<RefCell<String>>,
        schemes: Rc<RefCell<Vec<String>>>,
        allow_duplicate: bool,
    }
    impl Shell for FakeShell {
        fn run(&self, program: &str, args: &[&str]) -> Result<ShellOutput, String> {
            assert_eq!(program, "powercfg");
            let ok = |s: String| Ok(ShellOutput { ok: true, stdout: s, stderr: String::new() });
            let fail = || Ok(ShellOutput { ok: false, stdout: String::new(), stderr: "no".into() });
            match args[0] {
                "/getactivescheme" => ok(format!("Energischemats-GUID: {}  (Balanserad)", self.active.borrow())),
                "-duplicatescheme" if self.allow_duplicate => {
                    let g = "11111111-2222-3333-4444-555555555555".to_string();
                    self.schemes.borrow_mut().push(g.clone());
                    ok(format!("Energischemats-GUID: {g}  (Ultimate Performance)"))
                }
                "-duplicatescheme" => fail(),
                "/setactive" => {
                    *self.active.borrow_mut() = args[1].to_string();
                    ok(String::new())
                }
                "/delete" => {
                    self.schemes.borrow_mut().retain(|s| s != args[1]);
                    ok(String::new())
                }
                _ => fail(),
            }
        }
    }

    struct Rig {
        eng: Engine<FakeReg, FakeShell>,
        store: Store,
        active: Rc<RefCell<String>>,
        schemes: Rc<RefCell<Vec<String>>>,
    }

    fn rig(name: &str, allow_duplicate: bool, fail_on: Option<&str>) -> Rig {
        let store: Store = Rc::default();
        let active = Rc::new(RefCell::new(BALANCED.to_string()));
        let schemes = Rc::new(RefCell::new(Vec::new()));
        let path = std::env::temp_dir().join(format!("astral-test-{name}-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let eng = Engine::new(
            FakeReg { store: store.clone(), fail_on: fail_on.map(|s| s.to_string()) },
            FakeShell { active: active.clone(), schemes: schemes.clone(), allow_duplicate },
            path,
        );
        Rig { eng, store, active, schemes }
    }

    fn get(r: &Rig, name: &str) -> Option<RawVal> {
        r.store.borrow().iter().find(|(key, _)| key.ends_with(&format!("\\{name}"))).map(|(_, v)| v.clone())
    }

    #[test]
    fn guid_is_found_in_any_language() {
        assert_eq!(
            find_guid("Power Scheme GUID: 381B4222-F694-41F0-9685-FF5BB260DF2E  (Balanced)").as_deref(),
            Some("381b4222-f694-41f0-9685-ff5bb260df2e")
        );
        assert_eq!(find_guid("inget här"), None);
    }

    #[test]
    fn apply_then_revert_restores_original_values() {
        let mut r = rig("mouse", true, None);
        r.store.borrow_mut().insert(k(Hive::Hkcu, r"Control Panel\Mouse", "MouseSpeed"), RawVal::Str("1".into()));
        r.eng.set("mouse", true).unwrap();
        assert_eq!(get(&r, "MouseSpeed"), Some(RawVal::Str("0".into())));
        assert!(r.eng.list().unwrap().iter().find(|t| t.id == "mouse").unwrap().applied);
        r.eng.set("mouse", false).unwrap();
        assert_eq!(get(&r, "MouseSpeed"), Some(RawVal::Str("1".into())));
        // MouseThreshold1 did not exist before, so it is removed again.
        assert_eq!(get(&r, "MouseThreshold1"), None);
        assert!(!r.eng.list().unwrap().iter().find(|t| t.id == "mouse").unwrap().applied);
    }

    #[test]
    fn applying_twice_keeps_the_true_original() {
        let mut r = rig("twice", true, None);
        r.store.borrow_mut().insert(k(Hive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled"), RawVal::Dword(1));
        r.eng.set("ads", true).unwrap();
        r.eng.set("ads", true).unwrap();
        r.eng.set("ads", false).unwrap();
        assert_eq!(get(&r, "Enabled"), Some(RawVal::Dword(1)));
    }

    #[test]
    fn failed_write_rolls_back() {
        let mut r = rig("rollback", true, Some("MouseThreshold2"));
        r.store.borrow_mut().insert(k(Hive::Hkcu, r"Control Panel\Mouse", "MouseSpeed"), RawVal::Str("1".into()));
        assert!(r.eng.set("mouse", true).is_err());
        assert_eq!(get(&r, "MouseSpeed"), Some(RawVal::Str("1".into())));
        assert_eq!(get(&r, "MouseThreshold1"), None);
        assert!(!r.eng.list().unwrap().iter().find(|t| t.id == "mouse").unwrap().applied);
    }

    #[test]
    fn power_plan_round_trip_and_cleanup() {
        let mut r = rig("power", true, None);
        r.eng.set("power", true).unwrap();
        assert_eq!(*r.active.borrow(), "11111111-2222-3333-4444-555555555555");
        assert!(r.eng.list().unwrap().iter().find(|t| t.id == "power").unwrap().applied);
        r.eng.set("power", false).unwrap();
        assert_eq!(*r.active.borrow(), BALANCED);
        assert!(r.schemes.borrow().is_empty());
    }

    #[test]
    fn power_plan_falls_back_to_high_performance() {
        let mut r = rig("powerfb", false, None);
        r.eng.set("power", true).unwrap();
        assert_eq!(*r.active.borrow(), HIGH_PERFORMANCE);
        r.eng.set("power", false).unwrap();
        assert_eq!(*r.active.borrow(), BALANCED);
    }

    #[test]
    fn game_mode_leaves_a_user_applied_power_plan_alone() {
        let mut r = rig("game", true, None);
        r.eng.set("power", true).unwrap();
        r.eng.game_mode_start().unwrap();
        r.eng.game_mode_stop().unwrap();
        assert!(r.eng.list().unwrap().iter().find(|t| t.id == "power").unwrap().applied);

        let mut r2 = rig("game2", true, None);
        r2.eng.game_mode_start().unwrap();
        assert!(r2.eng.game_mode_active().unwrap());
        r2.eng.game_mode_stop().unwrap();
        assert_eq!(*r2.active.borrow(), BALANCED);
        assert!(!r2.eng.game_mode_active().unwrap());
    }

    #[test]
    fn revert_all_undoes_everything() {
        let mut r = rig("all", true, None);
        r.eng.set("telemetry", true).unwrap();
        r.eng.set("gamebar", true).unwrap();
        r.eng.set("power", true).unwrap();
        let undone = r.eng.revert_all().unwrap();
        assert_eq!(undone.len(), 3);
        assert!(r.store.borrow().is_empty());
        assert_eq!(*r.active.borrow(), BALANCED);
    }

    #[test]
    fn planned_tweaks_are_refused() {
        let mut r = rig("planned", true, None);
        assert!(r.eng.set("dns", true).is_err());
    }
}
