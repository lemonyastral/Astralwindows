use crate::journal::{GameModeSaved, Journal, PowerSaved, Saved};
use crate::tweaks::{Action, Catalogue, RegOp, Requires, TweakDef};
use crate::types::{RawVal, Registry, Shell};
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::PathBuf;

const ULTIMATE_TEMPLATE: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";
const HIGH_PERFORMANCE: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";

#[derive(Clone, Debug, Serialize)]
pub struct OptionInfo {
    pub id: String,
    pub label: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct TweakInfo {
    pub id: String,
    pub title: String,
    pub sub: String,
    pub category: String,
    pub advanced: bool,
    pub requires: Requires,
    pub note: Option<String>,
    pub tags: Vec<String>,
    /// "toggle", "choice" or "planned".
    pub kind: String,
    pub options: Vec<OptionInfo>,
    /// For choices: the option that matches Windows right now.
    pub selected: Option<String>,
    /// For choices: the option that equals the Windows default.
    pub baseline: Option<String>,
    pub implemented: bool,
    /// On for toggles; for choices, true when set to something other than the default.
    pub applied: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Listing {
    pub categories: Vec<String>,
    pub tweaks: Vec<TweakInfo>,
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
    cat: Catalogue,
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

fn target_key(op: &RegOp) -> String {
    format!("{}\\{}\\{}", op.hive.short(), op.key, op.name).to_lowercase()
}

/// Every distinct registry target a tweak touches, first occurrence wins.
fn union_ops(def: &TweakDef) -> Vec<&RegOp> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    let all: Vec<&RegOp> = match &def.action {
        Action::Registry(ops) => ops.iter().collect(),
        Action::Choice(options) => options.iter().flat_map(|o| o.ops.iter()).collect(),
        _ => Vec::new(),
    };
    for op in all {
        if seen.insert(target_key(op)) {
            out.push(op);
        }
    }
    out
}

impl<R: Registry, S: Shell> Engine<R, S> {
    pub fn new(reg: R, sh: S, journal_path: PathBuf, cat: Catalogue) -> Self {
        Engine { reg, sh, journal_path, cat }
    }

    fn load(&self) -> Result<Journal, String> {
        Journal::load(&self.journal_path)
    }

    fn save(&self, j: &Journal) -> Result<(), String> {
        j.save(&self.journal_path)
    }

    fn def(&self, id: &str) -> Result<TweakDef, String> {
        self.cat.find(id).cloned().ok_or_else(|| format!("Unknown tweak: {id}"))
    }

    // ---------- listing ----------

    pub fn list(&self) -> Result<Listing, String> {
        let j = self.load()?;
        let active = self.active_scheme().ok();
        let tweaks = self.cat.tweaks.iter().map(|t| self.info(t, &j, active.as_deref())).collect();
        Ok(Listing { categories: self.cat.categories.clone(), tweaks })
    }

    /// What the registry holds for an op, or Windows' default when the value is absent.
    fn effective(&self, op: &RegOp) -> Option<RawVal> {
        match self.reg.read(op.hive, &op.key, &op.name) {
            Ok(Some(v)) => Some(v),
            Ok(None) => op.default.clone(),
            Err(_) => None,
        }
    }

    fn ops_match(&self, ops: &[RegOp]) -> bool {
        !ops.is_empty() && ops.iter().all(|op| self.effective(op).as_ref() == Some(&op.value))
    }

    fn info(&self, t: &TweakDef, j: &Journal, active: Option<&str>) -> TweakInfo {
        let mut info = TweakInfo {
            id: t.id.clone(),
            title: t.title.clone(),
            sub: t.sub.clone(),
            category: t.category.clone(),
            advanced: t.advanced,
            requires: t.requires,
            note: t.note.clone(),
            tags: t.tags.clone(),
            kind: "toggle".into(),
            options: Vec::new(),
            selected: None,
            baseline: None,
            implemented: !matches!(t.action, Action::Planned),
            applied: false,
        };
        match &t.action {
            Action::Registry(ops) => info.applied = self.ops_match(ops),
            Action::PowerPlan => {
                info.applied = matches!((&j.power, active), (Some(p), Some(a)) if p.activated == a);
            }
            Action::Choice(options) => {
                info.kind = "choice".into();
                info.options = options.iter().map(|o| OptionInfo { id: o.id.clone(), label: o.label.clone() }).collect();
                info.baseline = options
                    .iter()
                    .find(|o| o.ops.iter().all(|op| op.default.as_ref() == Some(&op.value)))
                    .map(|o| o.id.clone());
                info.selected = options.iter().find(|o| self.ops_match(&o.ops)).map(|o| o.id.clone());
                info.applied = info.selected.is_some() && info.selected != info.baseline;
            }
            Action::Planned => info.kind = "planned".into(),
        }
        info
    }

    // ---------- apply / revert ----------

    pub fn set(&mut self, id: &str, enabled: bool) -> Result<(), String> {
        let t = self.def(id)?;
        match (&t.action, enabled) {
            (Action::Registry(ops), true) => self.apply_ops(&t, ops),
            (Action::Registry(_), false) => self.revert_tweak(&t),
            (Action::PowerPlan, true) => self.apply_power(),
            (Action::PowerPlan, false) => self.revert_power(),
            (Action::Choice(_), _) => Err(format!("\"{}\" is a choice. Pick one of its options.", t.title)),
            (Action::Planned, _) => Err(format!("\"{}\" is not available yet.", t.title)),
        }
    }

    pub fn set_choice(&mut self, id: &str, option: &str) -> Result<(), String> {
        let t = self.def(id)?;
        let Action::Choice(options) = &t.action else {
            return Err(format!("\"{}\" is not a choice.", t.title));
        };
        let chosen = options.iter().find(|o| o.id == option).ok_or_else(|| format!("\"{}\" has no option \"{option}\".", t.title))?;
        let is_baseline = chosen.ops.iter().all(|op| op.default.as_ref() == Some(&op.value));
        if is_baseline {
            self.revert_tweak(&t)
        } else {
            let ops = chosen.ops.clone();
            self.apply_ops(&t, &ops)
        }
    }

    /// Captures the original values of every target the tweak can touch, once.
    fn capture(&mut self, t: &TweakDef, j: &mut Journal) -> Result<(), String> {
        if j.tweaks.contains_key(&t.id) {
            return Ok(());
        }
        let mut saved = Vec::new();
        for op in union_ops(t) {
            let prev = self.reg.read(op.hive, &op.key, &op.name)?;
            saved.push(Saved { hive: op.hive, key: op.key.clone(), name: op.name.clone(), prev });
        }
        j.tweaks.insert(t.id.clone(), saved);
        // Journal first, registry second: a crash in between can never lose the originals.
        self.save(j)
    }

    fn apply_ops(&mut self, t: &TweakDef, ops: &[RegOp]) -> Result<(), String> {
        let mut j = self.load()?;
        self.capture(t, &mut j)?;
        let saved = j.tweaks.get(&t.id).cloned().unwrap_or_default();
        // Start from the originals so an earlier option never leaves stray values behind.
        for s in &saved {
            self.restore_one(s)?;
        }
        for op in ops {
            if let Err(e) = self.reg.write(op.hive, &op.key, &op.name, &op.value) {
                for s in &saved {
                    let _ = self.restore_one(s);
                }
                j.tweaks.remove(&t.id);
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

    fn revert_tweak(&mut self, t: &TweakDef) -> Result<(), String> {
        let mut j = self.load()?;
        if let Some(saved) = j.tweaks.get(&t.id).cloned() {
            for s in &saved {
                self.restore_one(s)?;
            }
            j.tweaks.remove(&t.id);
            self.save(&j)
        } else {
            // Applied by something else: fall back to the Windows default.
            // Touch only what differs from the default. A missing value already means "default",
            // and writing it would hide the fact that the value did not exist before.
            for op in union_ops(t) {
                let now = self.reg.read(op.hive, &op.key, &op.name)?;
                if now.clone().or_else(|| op.default.clone()) == op.default {
                    continue;
                }
                match &op.default {
                    Some(d) => self.reg.write(op.hive, &op.key, &op.name, d)?,
                    None => self.reg.delete(op.hive, &op.key, &op.name)?,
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
    /// Works from the journal alone, so it still works for tweaks that were later removed from the catalogue.
    pub fn revert_all(&mut self) -> Result<Vec<String>, String> {
        let mut undone = Vec::new();
        let _ = self.game_mode_stop();
        let mut j = self.load()?;
        let ids: Vec<String> = j.tweaks.keys().cloned().collect();
        for id in ids {
            let saved = j.tweaks.get(&id).cloned().unwrap_or_default();
            for s in &saved {
                self.restore_one(s)?;
            }
            j.tweaks.remove(&id);
            self.save(&j)?;
            undone.push(id);
        }
        if self.load()?.power.is_some() {
            self.revert_power()?;
            undone.push("ultimate-power-plan".to_string());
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
    use crate::types::{Hive, ShellOutput};
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    type Store = Rc<RefCell<HashMap<String, RawVal>>>;

    struct FakeReg {
        store: Store,
        fail_on: Option<String>,
    }
    fn k(h: Hive, key: &str, name: &str) -> String {
        format!("{}\\{}\\{}", h.short(), key, name).to_lowercase()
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

    fn rig_with(name: &str, cat: Catalogue, allow_duplicate: bool, fail_on: Option<&str>) -> Rig {
        let store: Store = Rc::default();
        let active = Rc::new(RefCell::new(BALANCED.to_string()));
        let schemes = Rc::new(RefCell::new(Vec::new()));
        let path = std::env::temp_dir().join(format!("astral-test-{name}-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let eng = Engine::new(
            FakeReg { store: store.clone(), fail_on: fail_on.map(|s| s.to_string()) },
            FakeShell { active: active.clone(), schemes: schemes.clone(), allow_duplicate },
            path,
            cat,
        );
        Rig { eng, store, active, schemes }
    }

    fn rig(name: &str, allow_duplicate: bool, fail_on: Option<&str>) -> Rig {
        rig_with(name, Catalogue::embedded().expect("embedded catalogue is valid"), allow_duplicate, fail_on)
    }

    fn get(r: &Rig, name: &str) -> Option<RawVal> {
        r.store.borrow().iter().find(|(key, _)| key.ends_with(&format!("\\{}", name.to_lowercase()))).map(|(_, v)| v.clone())
    }

    fn info(r: &Rig, id: &str) -> TweakInfo {
        r.eng.list().unwrap().tweaks.into_iter().find(|t| t.id == id).unwrap()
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
        r.eng.set("mouse-acceleration", true).unwrap();
        assert_eq!(get(&r, "MouseSpeed"), Some(RawVal::Str("0".into())));
        assert!(info(&r, "mouse-acceleration").applied);
        r.eng.set("mouse-acceleration", false).unwrap();
        assert_eq!(get(&r, "MouseSpeed"), Some(RawVal::Str("1".into())));
        // MouseThreshold1 did not exist before, so it is removed again.
        assert_eq!(get(&r, "MouseThreshold1"), None);
        assert!(!info(&r, "mouse-acceleration").applied);
    }

    #[test]
    fn applying_twice_keeps_the_true_original() {
        let mut r = rig("twice", true, None);
        r.store.borrow_mut().insert(k(Hive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled"), RawVal::Dword(1));
        r.eng.set("advertising-id", true).unwrap();
        r.eng.set("advertising-id", true).unwrap();
        r.eng.set("advertising-id", false).unwrap();
        assert_eq!(get(&r, "Enabled"), Some(RawVal::Dword(1)));
    }

    #[test]
    fn failed_write_rolls_back() {
        let mut r = rig("rollback", true, Some("MouseThreshold2"));
        r.store.borrow_mut().insert(k(Hive::Hkcu, r"Control Panel\Mouse", "MouseSpeed"), RawVal::Str("1".into()));
        assert!(r.eng.set("mouse-acceleration", true).is_err());
        assert_eq!(get(&r, "MouseSpeed"), Some(RawVal::Str("1".into())));
        assert_eq!(get(&r, "MouseThreshold1"), None);
        assert!(!info(&r, "mouse-acceleration").applied);
    }

    #[test]
    fn power_plan_round_trip_and_cleanup() {
        let mut r = rig("power", true, None);
        r.eng.set("ultimate-power-plan", true).unwrap();
        assert_eq!(*r.active.borrow(), "11111111-2222-3333-4444-555555555555");
        assert!(info(&r, "ultimate-power-plan").applied);
        r.eng.set("ultimate-power-plan", false).unwrap();
        assert_eq!(*r.active.borrow(), BALANCED);
        assert!(r.schemes.borrow().is_empty());
    }

    #[test]
    fn power_plan_falls_back_to_high_performance() {
        let mut r = rig("powerfb", false, None);
        r.eng.set("ultimate-power-plan", true).unwrap();
        assert_eq!(*r.active.borrow(), HIGH_PERFORMANCE);
        r.eng.set("ultimate-power-plan", false).unwrap();
        assert_eq!(*r.active.borrow(), BALANCED);
    }

    #[test]
    fn game_mode_leaves_a_user_applied_power_plan_alone() {
        let mut r = rig("game", true, None);
        r.eng.set("ultimate-power-plan", true).unwrap();
        r.eng.game_mode_start().unwrap();
        r.eng.game_mode_stop().unwrap();
        assert!(info(&r, "ultimate-power-plan").applied);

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
        r.eng.set("game-bar-capture", true).unwrap();
        r.eng.set("ultimate-power-plan", true).unwrap();
        r.eng.set_choice("taskbar-alignment", "left").unwrap();
        let undone = r.eng.revert_all().unwrap();
        assert_eq!(undone.len(), 4);
        assert!(r.store.borrow().is_empty());
        assert_eq!(*r.active.borrow(), BALANCED);
    }

    #[test]
    fn planned_tweaks_are_refused() {
        let mut r = rig("planned", true, None);
        assert!(r.eng.set("dns-servers", true).is_err());
    }

    #[test]
    fn picking_the_default_first_does_not_hide_the_original() {
        let mut r = rig("default-first", true, None);
        // Windows has no TaskbarAl value. Picking "center" (the default) must not create one.
        r.eng.set_choice("taskbar-alignment", "center").unwrap();
        assert_eq!(get(&r, "TaskbarAl"), None);
        r.eng.set_choice("taskbar-alignment", "left").unwrap();
        r.eng.revert_all().unwrap();
        assert_eq!(get(&r, "TaskbarAl"), None);
    }

    #[test]
    fn choice_tweak_selects_and_reverts() {
        let mut r = rig("choice", true, None);
        // Nothing stored: Windows is on its default, which is the baseline option.
        let i = info(&r, "taskbar-alignment");
        assert_eq!(i.kind, "choice");
        assert_eq!(i.selected.as_deref(), Some("center"));
        assert_eq!(i.baseline.as_deref(), Some("center"));
        assert!(!i.applied);

        r.eng.set_choice("taskbar-alignment", "left").unwrap();
        assert_eq!(get(&r, "TaskbarAl"), Some(RawVal::Dword(0)));
        let i = info(&r, "taskbar-alignment");
        assert_eq!(i.selected.as_deref(), Some("left"));
        assert!(i.applied);

        // Choosing the default option gives back what Windows had, which here is "no value at all".
        r.eng.set_choice("taskbar-alignment", "center").unwrap();
        assert_eq!(get(&r, "TaskbarAl"), None);
        assert!(!info(&r, "taskbar-alignment").applied);
    }

    #[test]
    fn choice_restores_a_custom_original() {
        let mut r = rig("choice2", true, None);
        r.store.borrow_mut().insert(k(Hive::Hkcu, r"Control Panel\Desktop", "MenuShowDelay"), RawVal::Str("200".into()));
        r.eng.set_choice("menu-delay", "instant").unwrap();
        assert_eq!(get(&r, "MenuShowDelay"), Some(RawVal::Str("0".into())));
        r.eng.set_choice("menu-delay", "fast").unwrap();
        assert_eq!(get(&r, "MenuShowDelay"), Some(RawVal::Str("150".into())));
        r.eng.set_choice("menu-delay", "default").unwrap();
        assert_eq!(get(&r, "MenuShowDelay"), Some(RawVal::Str("200".into())));
    }

    #[test]
    fn switching_options_leaves_no_stray_values() {
        let cat = Catalogue::parse(
            r#"{ "categories": ["Test"], "tweaks": [ {
              "id": "pick", "title": "Pick one", "sub": "x", "category": "Test", "kind": "choice",
              "options": [
                { "id": "off", "label": "Off", "ops": [ { "hive": "HKCU", "key": "T", "name": "X", "value": { "dword": 1 }, "default": { "dword": 1 } } ] },
                { "id": "a", "label": "A", "ops": [ { "hive": "HKCU", "key": "T", "name": "X", "value": { "dword": 2 } }, { "hive": "HKCU", "key": "T", "name": "Y", "value": { "dword": 2 } } ] },
                { "id": "b", "label": "B", "ops": [ { "hive": "HKCU", "key": "T", "name": "X", "value": { "dword": 3 } } ] }
              ] } ] }"#,
        )
        .unwrap();
        let mut r = rig_with("stray", cat, true, None);
        r.eng.set_choice("pick", "a").unwrap();
        assert_eq!(get(&r, "Y"), Some(RawVal::Dword(2)));
        r.eng.set_choice("pick", "b").unwrap();
        assert_eq!(get(&r, "X"), Some(RawVal::Dword(3)));
        assert_eq!(get(&r, "Y"), None);
    }
}
