use crate::journal::{GameModeSaved, Journal, PowerSaved, Saved, SavedCommand, SavedTask};
use crate::tweaks::{service_of, service_ops, Action, Catalogue, CommandDef, RegOp, Requires, StateCheck, Step, TweakDef, SERVICES_KEY};
use crate::types::{Hive, RawVal, Registry, Shell};
use serde::Serialize;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const ULTIMATE_TEMPLATE: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";
const HIGH_PERFORMANCE: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
/// The option for "whatever plan the user had".
const OWN_PLAN: &str = "own";

/// A power plan made by someone else, as the values it sets on top of High performance while plugged in.
#[derive(serde::Deserialize)]
struct PlanDef {
    id: String,
    title: String,
    name: String,
    /// Other names the same plan has on PCs where it was imported from a file.
    #[serde(default)]
    aka: Vec<String>,
    settings: Vec<(String, String, u32)>,
}

fn power_plans() -> &'static [PlanDef] {
    #[derive(serde::Deserialize)]
    struct File {
        plans: Vec<PlanDef>,
    }
    static PLANS: std::sync::OnceLock<Vec<PlanDef>> = std::sync::OnceLock::new();
    PLANS.get_or_init(|| serde_json::from_str::<File>(include_str!("../catalogue/power_plans.json")).expect("the shipped power plans are valid").plans)
}

const BALANCED_CPU_NOTE: &str = "Not for your processor. Only half of its cores have the extra game cache, and AMD needs the Balanced plan, Windows Game Mode and Xbox Game Bar to keep games on them.";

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
    /// What tests found in games.
    pub gain: Option<String>,
    pub helps: Option<crate::tweaks::Helps>,
    /// What can go wrong, for tweaks the user has to accept first.
    pub risk: Option<String>,
    pub tags: Vec<String>,
    /// "toggle", "choice" or "planned".
    pub kind: String,
    pub options: Vec<OptionInfo>,
    /// For choices: the option that matches Windows right now.
    pub selected: Option<String>,
    /// For choices: the option that equals the Windows default.
    pub baseline: Option<String>,
    /// False for planned tweaks and for tweaks this PC cannot use (see `unsupported_reason`).
    pub implemented: bool,
    /// Why a tweak that exists is switched off on this PC, in plain words.
    pub unsupported_reason: Option<String>,
    /// On for toggles; for choices, true when set to something other than the default.
    pub applied: bool,
    /// Who turned it on: "astral", or "already" when Windows had it before Astral touched it.
    pub origin: Option<String>,
    /// Astral turned it on, but Windows or another program has changed it back since.
    pub reset: bool,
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

const NEW_DISK_DRIVER: &str = "native-nvme";

pub struct Engine<R: Registry, S: Shell> {
    reg: R,
    sh: S,
    journal_path: PathBuf,
    cat: Catalogue,
    /// Windows build number of this PC, when it could be read.
    build: Option<u32>,
    /// Scheduled task states are slow to read, so they are kept for a few seconds and dropped after every task change.
    task_cache: RefCell<Option<(Instant, BTreeMap<String, bool>)>>,
}

const TASK_CACHE_SECONDS: u64 = 10;

/// Friendly names for the Windows 11 builds people know.
pub fn build_name(build: u32) -> String {
    let name = match build {
        22000 => Some("21H2"),
        22621 => Some("22H2"),
        22631 => Some("23H2"),
        26100 => Some("24H2"),
        26200 => Some("25H2"),
        26300 => Some("26H2"),
        _ => None,
    };
    match name {
        Some(n) => format!("Windows 11 {n} (build {build})"),
        None => format!("Windows build {build}"),
    }
}

fn ps_quote(text: &str) -> String {
    text.replace('\'', "''")
}

/// `\Microsoft\Windows\Folder\Name` becomes (`\Microsoft\Windows\Folder\`, `Name`).
fn split_task(path: &str) -> (String, String) {
    match path.rsplit_once('\\') {
        Some((dir, name)) => (format!("{dir}\\"), name.to_string()),
        None => ("\\".to_string(), path.to_string()),
    }
}

/// Tasks as plain `'dir|name'` strings. Nested PowerShell arrays collapse when there is only one task, so they are avoided.
fn task_list(tasks: &[String]) -> String {
    tasks
        .iter()
        .map(|t| {
            let (d, n) = split_task(t);
            format!("'{}|{}'", ps_quote(&d), ps_quote(&n))
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// PowerShell that prints `TASK|<path>|<State>` for each task that exists.
pub fn task_query_script(tasks: &[String]) -> String {
    format!(
        "$ErrorActionPreference='SilentlyContinue'; foreach ($p in @({})) {{ $d, $n = $p -split '\\|', 2; $x = Get-ScheduledTask -TaskPath $d -TaskName $n; if ($x) {{ 'TASK|' + $d + $n + '|' + $x.State }} }}; exit 0",
        task_list(tasks)
    )
}

/// PowerShell that turns tasks on or off, one by one. It prints `LOCKED|<path>|<why>` for a task Windows does not let go of.
pub fn task_set_script(tasks: &[String], enable: bool) -> String {
    let verb = if enable { "Enable" } else { "Disable" };
    // Windows removes some of its tasks by itself. There is nothing to turn on again then, and it must not stop the undo.
    let gone = if enable { "if ((Get-Service Schedule).Status -eq 'Running' -and -not (Get-ScheduledTask -TaskPath $d -TaskName $n -ErrorAction SilentlyContinue)) { continue }; " } else { "" };
    format!(
        "$ErrorActionPreference='Stop'; foreach ($p in @({})) {{ $d, $n = $p -split '\\|', 2; {gone}try {{ {verb}-ScheduledTask -TaskPath $d -TaskName $n | Out-Null }} catch {{ 'LOCKED|' + $d + $n + '|' + $_.Exception.Message.Trim() }} }}; exit 0",
        task_list(tasks)
    )
}

/// Reads the output of [`task_query_script`]. A task is enabled unless Windows says Disabled.
pub fn parse_task_states(text: &str) -> BTreeMap<String, bool> {
    text.lines()
        .filter_map(|l| {
            let rest = l.trim().strip_prefix("TASK|")?;
            let (path, state) = rest.rsplit_once('|')?;
            Some((path.to_string(), !state.trim().eq_ignore_ascii_case("disabled")))
        })
        .collect()
}

/// Reads the output of [`task_set_script`]: the tasks that could not be changed, and why.
pub fn parse_locked_tasks(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter_map(|l| {
            let (path, why) = l.trim().strip_prefix("LOCKED|")?.split_once('|')?;
            Some((path.to_string(), why.to_string()))
        })
        .collect()
}

/// They cannot stop Windows from starting, so they can wait.
pub const NO_TASKS_IN_SAFE_MODE: &str = "Scheduled jobs can only be changed when Windows has started normally. Restart the PC and undo once more.";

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

fn dedupe(all: Vec<RegOp>) -> Vec<RegOp> {
    let mut seen = BTreeSet::new();
    all.into_iter().filter(|op| seen.insert(target_key(op))).collect()
}

/// Background services Game Mode pauses while you play. None of them may also be a catalogue tweak.
const GAME_MODE_SERVICES: [&str; 2] = ["SysMain", "WSearch"];

impl<R: Registry, S: Shell> Engine<R, S> {
    pub fn new(reg: R, sh: S, journal_path: PathBuf, cat: Catalogue) -> Self {
        let build = reg
            .read(crate::types::Hive::Hklm, "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion", "CurrentBuildNumber")
            .ok()
            .flatten()
            .and_then(|v| match v {
                RawVal::Str(t) => t.trim().parse().ok(),
                _ => None,
            });
        Engine { reg, sh, journal_path, cat, build, task_cache: RefCell::new(None) }
    }

    /// Overrides the detected Windows build. For tests.
    pub fn with_build(mut self, build: Option<u32>) -> Self {
        self.build = build;
        self
    }

    /// The registry values a tweak changes on THIS PC. Services this PC does not have are left out.
    fn ops_of(&self, t: &TweakDef) -> Vec<RegOp> {
        match &t.action {
            Action::Registry(ops) => dedupe(crate::tweaks::on_this_pc(&self.reg, ops)),
            Action::Service(defs) => {
                let present: Vec<_> = defs.iter().filter(|d| self.service_exists(&d.name)).cloned().collect();
                service_ops(&present)
            }
            Action::Choice(options) => dedupe(options.iter().flat_map(|o| o.ops.iter().cloned()).collect()),
            _ => Vec::new(),
        }
    }

    fn service_exists(&self, name: &str) -> bool {
        matches!(self.reg.read(crate::types::Hive::Hklm, &format!("{SERVICES_KEY}\\{name}"), "Type"), Ok(Some(_)))
    }

    /// A new driver for the start disk makes BitLocker ask for its key and stops VeraCrypt from starting Windows.
    fn locked_disk(&self) -> Option<String> {
        let read = |key: &str, name: &str| self.reg.read(Hive::Hklm, key, name).ok().flatten();
        if matches!(read(r"SYSTEM\CurrentControlSet\Control\BitlockerStatus", "BootStatus"), Some(RawVal::Dword(s)) if s != 0) {
            return Some("BitLocker is on for the Windows disk. Turn it off first, or the PC can lock itself at the next start.".into());
        }
        read(r"SYSTEM\CurrentControlSet\Services\veracrypt", "ImagePath").map(|_| "VeraCrypt is installed. With this driver an encrypted Windows no longer starts.".into())
    }

    /// Why this PC cannot use the tweak, or `None` when it can.
    fn unsupported(&self, t: &TweakDef, tasks: Option<&BTreeMap<String, bool>>) -> Option<String> {
        if let Some(cur) = self.build {
            if let Some(min) = t.min_build.filter(|m| cur < *m) {
                return Some(format!("Needs {} or newer. This PC has {}.", build_name(min), build_name(cur)));
            }
            if let Some(max) = t.max_build.filter(|m| cur > *m) {
                return Some(format!("Only for {} or older. This PC has {}.", build_name(max), build_name(cur)));
            }
        }
        if t.id == crate::cores::TWEAK || t.id == crate::cores::LAUNCHER_TWEAK {
            return crate::cores::problem();
        }
        // What Astral has turned on can always be turned off again.
        if t.needs.is_some() && self.load().is_ok_and(|j| j.tweaks.contains_key(&t.id)) {
            return None;
        }
        if t.id == NEW_DISK_DRIVER {
            if let Some(why) = self.locked_disk() {
                return Some(why);
            }
        }
        if let Some(n) = &t.needs {
            if !matches!(self.reg.read(n.hive, &n.key, &n.name), Ok(Some(_))) {
                return Some(n.missing.clone());
            }
        }
        match &t.action {
            Action::Registry(ops) if ops.iter().any(|o| o.name == crate::tweaks::GAMES) && self.ops_of(t).is_empty() => Some("Windows has not noticed any game on this PC yet. Start a game once and come back.".to_string()),
            Action::Registry(ops) if ops.iter().any(|o| o.key.contains(crate::tweaks::GRAPHICS)) && self.ops_of(t).is_empty() => Some("No Radeon card with this setting was found.".to_string()),
            Action::Registry(ops) if ops.iter().any(|o| o.key.contains(crate::tweaks::NVIDIA)) && self.ops_of(t).is_empty() => Some("No NVIDIA card was found.".to_string()),
            Action::Registry(ops) if ops.iter().any(|o| o.key.contains(crate::tweaks::AMD)) && self.ops_of(t).is_empty() => Some("No Radeon card was found.".to_string()),
            Action::Registry(ops) if ops.iter().any(|o| crate::tweaks::DEVICES.iter().any(|d| o.key.contains(d.0))) && self.ops_of(t).is_empty() => Some("No card in this PC has this setting.".to_string()),
            Action::Service(_) if self.ops_of(t).is_empty() => Some("This PC does not have the Windows service this tweak changes.".to_string()),
            Action::Registry(_) if self.ops_of(t).is_empty() => Some("The network card in this PC does not have this setting.".to_string()),
            Action::Tasks(list) => match tasks {
                Some(states) if !list.iter().any(|p| states.contains_key(p)) => Some("This PC does not have the scheduled tasks this tweak changes.".to_string()),
                _ => None,
            },
            _ => None,
        }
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
        let tasks = self.task_states();
        let tweaks = self.cat.tweaks.iter().map(|t| self.info(t, &j, active.as_deref(), tasks.as_ref())).collect();
        Ok(Listing { categories: self.cat.categories.clone(), tweaks })
    }

    /// Reads a value, or one part of a `Name=value;` list.
    fn read_part(&self, hive: Hive, key: &str, name: &str, part: Option<&str>) -> Result<Option<RawVal>, String> {
        let whole = self.reg.read(hive, key, name)?;
        Ok(match (part, whole) {
            (None, v) => v,
            (Some(p), Some(RawVal::Str(t) | RawVal::ExpandStr(t))) => RegOp::part_of(&t, p).map(RawVal::Str),
            (Some(_), _) => None,
        })
    }

    /// Writes a value or one part of a list, or removes it when `value` is `None`.
    fn write_part(&mut self, hive: Hive, key: &str, name: &str, part: Option<&str>, value: Option<&RawVal>) -> Result<(), String> {
        let Some(p) = part else {
            return match value {
                Some(v) => self.reg.write(hive, key, name, v),
                None => self.reg.delete(hive, key, name),
            };
        };
        let list = match self.reg.read(hive, key, name)? {
            Some(RawVal::Str(t) | RawVal::ExpandStr(t)) => t,
            _ => String::new(),
        };
        let text = match value {
            Some(RawVal::Str(t)) => Some(t.as_str()),
            _ => None,
        };
        let new = RegOp::with_part(&list, p, text);
        if new.is_empty() {
            self.reg.delete(hive, key, name)
        } else {
            self.reg.write(hive, key, name, &RawVal::Str(new))
        }
    }

    fn read_op(&self, op: &RegOp) -> Result<Option<RawVal>, String> {
        self.read_part(op.hive, &op.key, &op.name, op.part.as_deref())
    }

    /// What the registry holds for an op, or Windows' default when the value is absent.
    fn effective(&self, op: &RegOp) -> Option<RawVal> {
        match self.read_op(op) {
            Ok(Some(v)) => Some(v),
            Ok(None) => op.default.clone(),
            Err(_) => None,
        }
    }

    fn ops_match(&self, ops: &[RegOp]) -> bool {
        !ops.is_empty() && ops.iter().all(|op| self.effective(op).as_ref() == Some(&op.value))
    }

    fn info(&self, t: &TweakDef, j: &Journal, active: Option<&str>, tasks: Option<&BTreeMap<String, bool>>) -> TweakInfo {
        let mut info = TweakInfo {
            id: t.id.clone(),
            title: t.title.clone(),
            sub: t.sub.clone(),
            category: t.category.clone(),
            advanced: t.advanced,
            requires: t.requires,
            note: t.note.clone(),
            gain: t.gain.clone(),
            helps: t.helps,
            risk: t.risk.clone(),
            tags: t.tags.clone(),
            kind: "toggle".into(),
            options: Vec::new(),
            selected: None,
            baseline: None,
            implemented: !matches!(t.action, Action::Planned),
            unsupported_reason: None,
            applied: false,
            origin: None,
            reset: false,
        };
        if let Some(reason) = self.unsupported(t, tasks) {
            info.implemented = false;
            info.unsupported_reason = Some(reason);
        }
        match &t.action {
            Action::Registry(_) | Action::Service(_) => info.applied = self.ops_match(&self.ops_of(t)),
            Action::Tasks(list) => {
                info.applied = tasks.map(|states| {
                    // A task Windows keeps for itself is not in the journal, and must not make the switch jump back.
                    let mine: Vec<&String> = match j.tasks.get(&t.id) {
                        Some(saved) => saved.iter().filter(|s| !s.stayed_on).map(|s| &s.task).collect(),
                        None => list.iter().collect(),
                    };
                    let present: Vec<_> = mine.into_iter().filter_map(|p| states.get(p)).collect();
                    !present.is_empty() && present.iter().all(|enabled| !**enabled)
                }).unwrap_or(false);
            }
            Action::Command(c) => info.applied = self.command_on(c),
            Action::PowerPlan => {
                info.kind = "choice".into();
                info.options = [(OWN_PLAN, "Your own"), ("ultimate", "Ultimate Performance")]
                    .into_iter()
                    .map(|(id, label)| OptionInfo { id: id.into(), label: label.into() })
                    .chain(power_plans().iter().map(|p| OptionInfo { id: p.id.clone(), label: p.title.clone() }))
                    .collect();
                info.baseline = Some(OWN_PLAN.into());
                info.selected = active.map(|a| self.plan_in_use(j, a));
                info.applied = info.selected.is_some() && info.selected != info.baseline;
                if self.needs_balanced_plan() {
                    // Still free to choose, but never suggested. Kept in sight while it is on, so that it can be turned off.
                    info.advanced = !info.applied;
                    info.note = Some(BALANCED_CPU_NOTE.into());
                }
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
        let ours = match &t.action {
            Action::Tasks(_) => j.tasks.contains_key(&t.id),
            Action::Command(_) => j.commands.contains_key(&t.id),
            Action::PowerPlan => j.power.is_some(),
            _ => j.tweaks.contains_key(&t.id),
        };
        if info.applied {
            info.origin = Some(if ours { "astral" } else { "already" }.into());
        } else {
            // Another power plan may simply be chosen by hand, and a choice has no single value to go back to.
            info.reset = ours && info.implemented && info.kind == "toggle" && !matches!(t.action, Action::PowerPlan);
        }
        info
    }

    // ---------- apply / revert ----------

    pub fn set(&mut self, id: &str, enabled: bool) -> Result<(), String> {
        let t = self.def(id)?;
        self.set_inner(&t, enabled)?;
        self.announce(&self.ops_of(&t));
        Ok(())
    }

    fn announce(&self, ops: &[RegOp]) {
        let keys: Vec<String> = ops.iter().map(|o| format!("{}\\{}", o.key, o.name)).collect::<BTreeSet<_>>().into_iter().collect();
        if !keys.is_empty() {
            self.sh.settings_changed(&keys);
        }
    }

    fn set_inner(&mut self, t: &TweakDef, enabled: bool) -> Result<(), String> {
        if let Some(why) = self.unsupported(&t, self.task_states().as_ref()) {
            return Err(format!("\"{}\" is not available on this PC. {why}", t.title));
        }
        match (&t.action, enabled) {
            (Action::Registry(_) | Action::Service(_), false) => self.revert_tweak(&t),
            (Action::Registry(_) | Action::Service(_), true) => {
                let ops = self.ops_of(&t);
                self.apply_ops(&t, &ops)
            }
            (Action::Tasks(list), true) => self.apply_tasks(&t, list),
            (Action::Tasks(list), false) => self.revert_tasks(&t, list),
            (Action::Command(c), true) => self.apply_command(&t, c),
            (Action::Command(c), false) => self.revert_command(&t, c),
            (Action::PowerPlan, true) => self.apply_power(),
            (Action::PowerPlan, false) => self.revert_power(),
            (Action::Choice(_), _) => Err(format!("\"{}\" is a choice. Pick one of its options.", t.title)),
            (Action::Planned, _) => Err(format!("\"{}\" is not available yet.", t.title)),
        }
    }

    pub fn set_choice(&mut self, id: &str, option: &str) -> Result<(), String> {
        let t = self.def(id)?;
        if let Some(why) = self.unsupported(&t, None) {
            return Err(format!("\"{}\" is not available on this PC. {why}", t.title));
        }
        if matches!(t.action, Action::PowerPlan) {
            return match option {
                OWN_PLAN => self.revert_power(),
                "ultimate" => self.apply_power(),
                other => match power_plans().iter().find(|p| p.id == other) {
                    Some(p) => self.apply_plan(Some(p)),
                    None => Err(format!("\"{}\" has no option \"{option}\".", t.title)),
                },
            };
        }
        let Action::Choice(options) = &t.action else {
            return Err(format!("\"{}\" is not a choice.", t.title));
        };
        let chosen = options.iter().find(|o| o.id == option).ok_or_else(|| format!("\"{}\" has no option \"{option}\".", t.title))?;
        let is_baseline = chosen.ops.iter().all(|op| op.default.as_ref() == Some(&op.value));
        if is_baseline {
            self.revert_tweak(&t)?;
        } else {
            let ops = chosen.ops.clone();
            self.apply_ops(&t, &ops)?;
        }
        self.announce(&self.ops_of(&t));
        Ok(())
    }

    /// Captures the original values of every target the tweak can touch, once per target.
    /// A newer Astral can give a tweak more targets, so ones that were not saved before are added.
    fn capture(&mut self, t: &TweakDef, j: &mut Journal) -> Result<(), String> {
        let mut saved = j.tweaks.get(&t.id).cloned().unwrap_or_default();
        let before = saved.len();
        for op in self.ops_of(t) {
            if saved.iter().any(|s| s.hive == op.hive && s.key.eq_ignore_ascii_case(&op.key) && s.name.eq_ignore_ascii_case(&op.name) && s.part == op.part) {
                continue;
            }
            let prev = self.read_op(&op)?;
            saved.push(Saved { hive: op.hive, key: op.key.clone(), name: op.name.clone(), prev, part: op.part.clone() });
        }
        if before > 0 && saved.len() == before {
            return Ok(());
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
            if let Err(e) = self.write_part(op.hive, &op.key, &op.name, op.part.as_deref(), Some(&op.value)) {
                for s in &saved {
                    let _ = self.restore_one(s);
                }
                j.tweaks.remove(&t.id);
                let _ = self.save(&j);
                return Err(format!("Could not change {}: {e}", op.name));
            }
        }
        // Windows can accept a value and quietly put the old one back. Never call that done.
        if let Some(op) = ops.iter().find(|op| !matches!(self.read_op(op), Ok(Some(v)) if v == op.value)) {
            for s in &saved {
                let _ = self.restore_one(s);
            }
            j.tweaks.remove(&t.id);
            let _ = self.save(&j);
            return Err(format!("Windows did not keep the change to {}.", op.name));
        }
        // A disabled service keeps running until it is stopped. Failing to stop it is not an error: it stops at the next restart.
        for op in ops {
            if let (Some(svc), RawVal::Dword(start)) = (service_of(op.hive, &op.key, &op.name), &op.value) {
                let _ = self.sh.service_start_type(&svc, *start);
            }
            if let (Some(svc), RawVal::Dword(4)) = (service_of(op.hive, &op.key, &op.name), &op.value) {
                if !self.is_driver(op.hive, &op.key) {
                    let _ = self.sh.run("sc", &["stop", &svc]);
                }
            }
        }
        Ok(())
    }

    /// Restores a value and, for a service that goes back to automatic, starts it again.
    fn restore_and_start(&mut self, s: &Saved) -> Result<(), String> {
        self.restore_one(s)?;
        if let (Some(svc), Some(RawVal::Dword(start))) = (service_of(s.hive, &s.key, &s.name), &s.prev) {
            let _ = self.sh.service_start_type(&svc, *start);
        }
        if let (Some(svc), Some(RawVal::Dword(2))) = (service_of(s.hive, &s.key, &s.name), &s.prev) {
            if !self.is_driver(s.hive, &s.key) {
                let _ = self.sh.run("sc", &["start", &svc]);
            }
        }
        Ok(())
    }

    /// Taking a driver out or putting it in while Windows runs can freeze the PC. Drivers change at the next restart instead.
    fn is_driver(&self, hive: Hive, key: &str) -> bool {
        matches!(self.reg.read(hive, key, "Type"), Ok(Some(RawVal::Dword(1 | 2 | 8))))
    }

    fn restore_one(&mut self, s: &Saved) -> Result<(), String> {
        match &s.prev {
            Some(v) => self.write_part(s.hive, &s.key, &s.name, s.part.as_deref(), Some(v)),
            None => {
                self.write_part(s.hive, &s.key, &s.name, s.part.as_deref(), None)?;
                self.drop_empty_class(s);
                Ok(())
            }
        }
    }

    /// An empty key under the user's own CLSID list still overrides Windows' own, so keys Astral created there must go too.
    /// Only empty keys are removed.
    fn drop_empty_class(&mut self, s: &Saved) {
        // Astral's own entries in the right-click menu would stay as empty ones.
        const ROOTS: [&str; 3] = ["software\\classes\\clsid\\", "software\\classes\\exefile\\shell\\astral", "software\\classes\\desktopbackground\\shell\\astral"];
        if s.hive != Hive::Hkcu {
            return;
        }
        let mut key = s.key.clone();
        while ROOTS.iter().any(|r| key.to_lowercase().starts_with(r)) {
            let empty = matches!((self.reg.list_values(s.hive, &key), self.reg.list_subkeys(s.hive, &key)), (Ok(v), Ok(k)) if v.is_empty() && k.is_empty());
            if !empty || self.reg.delete_key(s.hive, &key).is_err() {
                return;
            }
            match key.rfind('\\') {
                Some(i) => key.truncate(i),
                None => return,
            }
        }
    }

    // ---------- values Astral no longer sets ----------

    /// Puts back values an older Astral set and that turned out to be harmful. Gives the titles of the tweaks.
    pub fn take_back(&mut self) -> Result<Vec<String>, String> {
        /// Full screen games flickered and the graphics driver crashed with it.
        const HARMFUL: [(&str, &str); 1] = [("multiplane-overlay", "DisableOverlays")];
        let mut titles = Vec::new();
        for (id, name) in HARMFUL {
            let mut j = self.load()?;
            let Some(all) = j.tweaks.get_mut(id) else { continue };
            let (bad, good): (Vec<Saved>, Vec<Saved>) = std::mem::take(all).into_iter().partition(|s| s.name == name);
            if bad.is_empty() {
                continue;
            }
            *all = good;
            for s in &bad {
                self.restore_one(s)?;
            }
            self.save(&j)?;
            titles.push(self.title(id));
        }
        Ok(titles)
    }

    // ---------- repair ----------

    pub fn repair_scan(&self) -> Vec<crate::repair::Finding> {
        // What the user chose in Astral, after a warning, is not a leftover from another tool.
        let chosen: Vec<Saved> = self.load().map(|j| j.tweaks.into_iter().filter(|(id, _)| self.cat.find(id).is_some_and(|t| t.risk.is_some())).flat_map(|(_, s)| s).collect()).unwrap_or_default();
        crate::repair::scan(&self.reg, &|hive, key, name| chosen.iter().any(|s| s.hive == hive && s.key.eq_ignore_ascii_case(key) && s.name.eq_ignore_ascii_case(name)))
    }

    /// Puts Windows' own values back. What was there is saved first, so this can be undone like everything else.
    pub fn repair_fix(&mut self, ids: &[String]) -> Result<Vec<crate::repair::Finding>, String> {
        for id in ids {
            let wrong = crate::repair::wrong_values(&self.reg, id);
            if wrong.is_empty() {
                continue;
            }
            let slot = format!("repair:{id}");
            let mut j = self.load()?;
            let saved = j.tweaks.entry(slot).or_default();
            for (hive, key, name, _) in &wrong {
                if !saved.iter().any(|s| s.hive == *hive && s.key == *key && s.name == *name) {
                    saved.push(Saved { hive: *hive, key: key.clone(), name: name.clone(), prev: self.reg.read(*hive, key, name)?, part: None });
                }
            }
            self.save(&j)?;
            for (hive, key, name, normal) in &wrong {
                match normal {
                    Some(v) => self.reg.write(*hive, key, name, v)?,
                    None => self.reg.delete(*hive, key, name)?,
                }
                if let (Some(svc), Some(RawVal::Dword(start))) = (service_of(*hive, key, name), normal) {
                    let _ = self.sh.service_start_type(&svc, *start);
                }
            }
        }
        Ok(self.repair_scan())
    }

    pub fn title(&self, id: &str) -> String {
        self.cat.find(id).map(|t| t.title.clone()).unwrap_or_else(|| id.to_string())
    }

    fn revert_tweak(&mut self, t: &TweakDef) -> Result<(), String> {
        let mut j = self.load()?;
        if let Some(saved) = j.tweaks.get(&t.id).cloned() {
            for s in &saved {
                self.restore_and_start(s)?;
            }
            j.tweaks.remove(&t.id);
            self.save(&j)
        } else {
            // Applied by something else: fall back to the Windows default.
            // Touch only what differs from the default. A missing value already means "default",
            // and writing it would hide the fact that the value did not exist before.
            for op in self.ops_of(t) {
                let now = self.read_op(&op)?;
                if now.clone().or_else(|| op.default.clone()) == op.default {
                    continue;
                }
                self.write_part(op.hive, &op.key, &op.name, op.part.as_deref(), op.default.as_ref())?;
                if let (Some(svc), Some(RawVal::Dword(start))) = (service_of(op.hive, &op.key, &op.name), &op.default) {
                    let _ = self.sh.service_start_type(&svc, *start);
                }
            }
            Ok(())
        }
    }

    // ---------- network ----------

    pub fn network_info(&self) -> Result<crate::network::NetworkInfo, String> {
        let adapters = crate::network::read_adapters(&self.reg, &self.sh)?;
        let current = crate::network::current_preset(&adapters);
        Ok(crate::network::NetworkInfo { adapters, current })
    }

    fn run_dns(&self, guid: &str, servers: &[String]) -> Result<(), String> {
        let script = crate::network::set_script(guid, servers)?;
        let out = self.sh.run("powershell", &["-NoProfile", "-NonInteractive", "-Command", &script])?;
        if out.ok {
            Ok(())
        } else {
            Err(format!("Windows would not change the DNS servers: {}", out.stderr.trim()))
        }
    }

    /// Sets the DNS servers of every connected adapter. The original of each adapter is saved the first time.
    pub fn dns_set(&mut self, preset: &str) -> Result<crate::network::NetworkInfo, String> {
        let p = crate::network::PRESETS.iter().find(|p| p.id == preset).ok_or_else(|| "Unknown DNS choice.".to_string())?;
        let adapters = crate::network::read_adapters(&self.reg, &self.sh)?;
        if adapters.is_empty() {
            return Err("No connected network adapter was found.".into());
        }
        let wanted: Vec<String> = p.servers.iter().map(|s| s.to_string()).collect();
        let mut j = self.load()?;
        for a in &adapters {
            j.dns.entry(a.guid.clone()).or_insert_with(|| crate::network::SavedDns { name: a.name.clone(), manual: if a.automatic { Vec::new() } else { a.servers.clone() } });
        }
        self.save(&j)?;
        for a in &adapters {
            self.run_dns(&a.guid, &wanted).map_err(|e| format!("{}: {e}", a.name))?;
        }
        self.network_info()
    }

    pub fn network_repair(&self, id: &str) -> Result<String, String> {
        crate::network::repair(&self.sh, id)
    }

    // ---------- startup apps ----------

    pub fn startup_list(&self, env: crate::junk::EnvFn) -> Result<Vec<crate::startup::StartupItem>, String> {
        crate::startup::scan(&self.reg, env)
    }

    /// Switches one startup app on or off. The original on/off values are saved first, once, so "undo all" restores them.
    pub fn startup_set(&mut self, env: crate::junk::EnvFn, id: &str, enabled: bool) -> Result<Vec<crate::startup::StartupItem>, String> {
        let items = crate::startup::scan(&self.reg, env)?;
        let item = items.iter().find(|i| i.id == id).ok_or_else(|| "That startup app is no longer there. Refresh the list.".to_string())?;
        let mut j = self.load()?;
        if !j.startup.contains_key(id) {
            let mut saved = Vec::new();
            for (h, k, n) in &item.targets {
                saved.push(Saved { hive: *h, key: k.clone(), name: n.clone(), prev: self.reg.read(*h, k, n)?, part: None });
            }
            j.startup.insert(id.to_string(), saved);
            self.save(&j)?;
        }
        let bytes = crate::startup::approved_bytes(enabled, crate::startup::filetime_now());
        for (h, k, n) in &item.targets {
            self.reg.write(*h, k, n, &RawVal::Binary(bytes.clone()))?;
        }
        crate::startup::scan(&self.reg, env)
    }

    // ---------- scheduled tasks ----------

    fn all_task_paths(&self) -> Vec<String> {
        self.cat.tweaks.iter().filter_map(|t| if let Action::Tasks(l) = &t.action { Some(l.clone()) } else { None }).flatten().collect()
    }

    /// Enabled state of every catalogue task that exists on this PC. `None` when Windows could not be asked.
    fn task_states(&self) -> Option<BTreeMap<String, bool>> {
        let all = self.all_task_paths();
        if all.is_empty() {
            return None;
        }
        if let Some((at, map)) = self.task_cache.borrow().as_ref() {
            if at.elapsed() < Duration::from_secs(TASK_CACHE_SECONDS) {
                return Some(map.clone());
            }
        }
        let out = self.sh.run_within("powershell", &["-NoProfile", "-NonInteractive", "-Command", &task_query_script(&all)], 60).ok().filter(|o| o.ok)?;
        let map = parse_task_states(&out.stdout);
        *self.task_cache.borrow_mut() = Some((Instant::now(), map.clone()));
        Some(map)
    }

    fn forget_tasks(&self) {
        *self.task_cache.borrow_mut() = None;
    }

    /// Windows makes this key only while it runs in Safe Mode. Its scheduler does not run then.
    fn safe_mode(&self) -> bool {
        matches!(self.reg.read(Hive::Hklm, "SYSTEM\\CurrentControlSet\\Control\\SafeBoot\\Option", "OptionValue"), Ok(Some(_)))
    }

    /// Gives back the tasks Windows would not change.
    fn run_task_script(&self, tasks: &[String], enable: bool) -> Result<BTreeMap<String, String>, String> {
        if self.safe_mode() {
            return Err(NO_TASKS_IN_SAFE_MODE.to_string());
        }
        let out = self.sh.run("powershell", &["-NoProfile", "-NonInteractive", "-Command", &task_set_script(tasks, enable)])?;
        self.forget_tasks();
        if out.ok {
            Ok(parse_locked_tasks(&out.stdout))
        } else {
            Err(format!("Windows would not {} the scheduled tasks: {}", if enable { "enable" } else { "disable" }, out.stderr.trim()))
        }
    }

    fn enable_tasks(&self, tasks: &[String]) -> Result<(), String> {
        if tasks.is_empty() {
            return Ok(());
        }
        match self.run_task_script(tasks, true)?.into_iter().next() {
            Some((task, why)) => Err(format!("Windows would not enable the scheduled task {task}: {why}")),
            None => Ok(()),
        }
    }

    fn apply_tasks(&mut self, t: &TweakDef, list: &[String]) -> Result<(), String> {
        self.forget_tasks();
        let states = self.task_states().ok_or_else(|| "Could not read the scheduled tasks from Windows.".to_string())?;
        let present: Vec<String> = list.iter().filter(|p| states.contains_key(*p)).cloned().collect();
        if present.is_empty() {
            return Err("This PC does not have these scheduled tasks.".to_string());
        }
        let mut j = self.load()?;
        if !j.tasks.contains_key(&t.id) {
            j.tasks.insert(t.id.clone(), present.iter().map(|p| SavedTask { task: p.clone(), was_enabled: states[p], stayed_on: false }).collect());
            self.save(&j)?;
        }
        let result = self.run_task_script(&present, false).and_then(|locked| {
            // Windows can say yes and leave a task on anyway. Only what it says afterwards counts.
            let now = self.task_states().unwrap_or_default();
            let stayed: Vec<String> = present.iter().filter(|p| now.get(*p) == Some(&true) && !locked.contains_key(*p)).cloned().collect();
            if locked.len() + stayed.len() < present.len() {
                Ok((locked, stayed))
            } else {
                Err(format!("Windows would not disable the scheduled tasks: {}", locked.values().next().map_or("they were still on afterwards.", |w| w)))
            }
        });
        let mut j = self.load()?;
        match result {
            Ok((locked, stayed)) => {
                if !locked.is_empty() || !stayed.is_empty() {
                    for task in &stayed {
                        crate::log::line(crate::log::Level::Warn, format!("Windows left the task {task} on."));
                    }
                    for (task, why) in &locked {
                        crate::log::line(crate::log::Level::Warn, format!("Windows keeps the task {task} for itself: {why}"));
                    }
                    if let Some(saved) = j.tasks.get_mut(&t.id) {
                        saved.retain(|s| !locked.contains_key(&s.task));
                        saved.iter_mut().for_each(|s| s.stayed_on = stayed.contains(&s.task));
                    }
                    self.save(&j)?;
                }
                Ok(())
            }
            Err(e) => {
                j.tasks.remove(&t.id);
                let _ = self.save(&j);
                Err(e)
            }
        }
    }

    fn revert_tasks(&mut self, t: &TweakDef, list: &[String]) -> Result<(), String> {
        let mut j = self.load()?;
        let to_enable: Vec<String> = match j.tasks.get(&t.id) {
            Some(saved) => saved.iter().filter(|s| s.was_enabled).map(|s| s.task.clone()).collect(),
            // Disabled by something else: the Windows default is enabled.
            None => {
                self.forget_tasks();
                let states = self.task_states().unwrap_or_default();
                list.iter().filter(|p| states.get(*p) == Some(&false)).cloned().collect()
            }
        };
        self.enable_tasks(&to_enable)?;
        j.tasks.remove(&t.id);
        self.save(&j)
    }

    // ---------- commands ----------

    fn command_on(&self, c: &CommandDef) -> bool {
        match &c.state {
            StateCheck::Reg { hive, key, name, value } => matches!(self.reg.read(*hive, key, name), Ok(Some(v)) if &v == value),
            StateCheck::Output { step, contains } => {
                let args: Vec<&str> = step.args.iter().map(String::as_str).collect();
                matches!(self.sh.run(&step.program, &args), Ok(o) if o.ok && o.stdout.to_lowercase().contains(&contains.to_lowercase()))
            }
        }
    }

    fn run_steps(&self, steps: &[Step]) -> Result<(), String> {
        for st in steps {
            let args: Vec<&str> = st.args.iter().map(String::as_str).collect();
            let out = self.sh.run(&st.program, &args)?;
            if !out.ok {
                let msg = if out.stderr.trim().is_empty() { out.stdout.trim().to_string() } else { out.stderr.trim().to_string() };
                return Err(format!("{} {} failed: {msg}", st.program, st.args.join(" ")));
            }
        }
        Ok(())
    }

    fn apply_command(&mut self, t: &TweakDef, c: &CommandDef) -> Result<(), String> {
        if self.command_on(c) {
            // Already on, set by the user or Windows: nothing to do, and Astral must not undo what it did not do.
            return Ok(());
        }
        let prev_state = match &c.state {
            StateCheck::Reg { hive, key, name, .. } => self.reg.read(*hive, key, name).ok().flatten(),
            StateCheck::Output { .. } => None,
        };
        let mut j = self.load()?;
        j.commands.insert(t.id.clone(), SavedCommand { prev_state });
        self.save(&j)?;
        if let Err(e) = self.run_steps(&c.on) {
            let _ = self.undo_steps(&t.id, c);
            let mut j = self.load()?;
            j.commands.remove(&t.id);
            let _ = self.save(&j);
            return Err(e);
        }
        Ok(())
    }

    /// Runs the `off` steps. If they fail and Astral knows the original registry state, that state is put back
    /// instead, so the PC ends up exactly as it was and the tweak can always be undone.
    fn undo_steps(&mut self, id: &str, c: &CommandDef) -> Result<(), String> {
        let Err(e) = self.run_steps(&c.off) else { return Ok(()) };
        let saved = self.load().ok().and_then(|j| j.commands.get(id).cloned());
        if let (Some(saved), StateCheck::Reg { hive, key, name, .. }) = (saved, &c.state) {
            let back = match &saved.prev_state {
                Some(v) => self.reg.write(*hive, key, name, v),
                None => self.reg.delete(*hive, key, name),
            };
            if back.is_ok() && !self.command_on(c) {
                return Ok(());
            }
        }
        Err(e)
    }

    fn revert_command(&mut self, t: &TweakDef, c: &CommandDef) -> Result<(), String> {
        self.undo_steps(&t.id, c)?;
        let mut j = self.load()?;
        j.commands.remove(&t.id);
        self.save(&j)
    }

    // ---------- power plan ----------

    fn active_scheme(&self) -> Result<String, String> {
        let out = self.sh.run("powercfg", &["/getactivescheme"])?;
        if !out.ok {
            return Err(format!("powercfg failed: {}", out.stderr.trim()));
        }
        find_guid(&out.stdout).ok_or_else(|| "Could not read the active power plan.".to_string())
    }

    /// A Ryzen 9 X3D with two chips steers games to the right one only with the Balanced plan.
    fn needs_balanced_plan(&self) -> bool {
        let name = self.reg.read(Hive::Hklm, "HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0", "ProcessorNameString");
        matches!(name, Ok(Some(RawVal::Str(n))) if crate::sensors::is_two_die_x3d(&n))
    }

    /// Which option is on: one of Astral's own, the same plan from somewhere else, or something the user has.
    fn plan_in_use(&self, j: &Journal, active: &str) -> String {
        if let Some(p) = &j.power {
            return if p.activated == active { p.plan.clone() } else { OWN_PLAN.into() };
        }
        if active == ULTIMATE_TEMPLATE {
            return "ultimate".into();
        }
        // Imported from a file, the plan can have another name.
        let name = self.sh.run("powercfg", &["/getactivescheme"]).map(|o| o.stdout.to_lowercase()).unwrap_or_default();
        power_plans().iter().find(|p| name.contains(&p.name.to_lowercase()) || p.aka.iter().any(|a| name.contains(a))).map(|p| p.id.clone()).unwrap_or_else(|| OWN_PLAN.into())
    }

    fn apply_power(&mut self) -> Result<(), String> {
        self.apply_plan(None)
    }

    /// `None` is Windows' own Ultimate Performance.
    fn apply_plan(&mut self, plan: Option<&PlanDef>) -> Result<(), String> {
        let id = plan.map_or("ultimate", |p| p.id.as_str());
        let mut j = self.load()?;
        if let Some(p) = j.power.clone() {
            if p.plan != id {
                // From one of Astral's plans to another: back to the user's own first, so that one is what is remembered.
                self.revert_power()?;
                j = self.load()?;
            } else if self.active_scheme()? == p.activated || self.sh.run("powercfg", &["/setactive", &p.activated])?.ok {
                // Astral's plan exists, but someone may have picked another one since.
                return Ok(());
            } else {
                // The plan itself is gone: forget it and make a new one.
                j.power = None;
            }
        }
        let previous = self.active_scheme()?;
        let copy = |from: &str| self.sh.run("powercfg", &["-duplicatescheme", from]).ok().filter(|o| o.ok).and_then(|o| find_guid(&o.stdout));
        let (activated, created) = match plan {
            None => copy(ULTIMATE_TEMPLATE).map_or((HIGH_PERFORMANCE.to_string(), false), |g| (g, true)),
            Some(_) => (copy(HIGH_PERFORMANCE).or_else(|| copy(BALANCED)).ok_or("Windows would not make a new power plan on this PC.")?, true),
        };
        j.power = Some(PowerSaved { previous, activated: activated.clone(), created, plan: id.into() });
        self.save(&j)?;
        let mut kept = 1;
        if let Some(p) = plan {
            let _ = self.sh.run("powercfg", &["/changename", &activated, &p.name]);
            // A setting that this PC does not have is refused and does not matter.
            kept = p.settings.iter().filter(|(group, setting, v)| self.sh.run("powercfg", &["/setacvalueindex", &activated, group, setting, &v.to_string()]).is_ok_and(|o| o.ok)).count();
        }
        if kept == 0 || !self.sh.run("powercfg", &["/setactive", &activated])?.ok {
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
        let Some(p) = j.power.clone() else {
            // The plan was on before Astral came: turning it off means Windows' normal plan.
            let active = self.active_scheme()?;
            if self.plan_in_use(&j, &active) != OWN_PLAN {
                self.sh.run("powercfg", &["/setactive", BALANCED])?;
            }
            return Ok(());
        };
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
        self.game_mode_start_with(true, true)
    }

    /// Starts Game Mode with only the parts the user has left on.
    pub fn game_mode_start_with(&mut self, power: bool, services: bool) -> Result<(), String> {
        let j = self.load()?;
        if j.game_mode.is_some() {
            return Ok(());
        }
        // A plan the user has picked for games stays.
        let power_by_game = power && j.power.is_none() && !self.needs_balanced_plan() && self.active_scheme().map(|a| self.plan_in_use(&j, &a) == OWN_PLAN).unwrap_or(true);
        if power_by_game {
            self.apply_power()?;
        }
        let running: Vec<String> = GAME_MODE_SERVICES.iter().filter(|_| services).filter(|s| self.service_state(s).contains("RUNNING")).map(|s| s.to_string()).collect();
        let mut j = self.load()?;
        j.game_mode = Some(GameModeSaved { power_by_game, paused_services: running.clone() });
        // Saved before anything is stopped, so STOP and "Undo all" can always bring the services back.
        self.save(&j)?;
        for svc in &running {
            // A service that refuses to stop simply keeps running.
            let _ = self.sh.run("sc", &["stop", svc]);
        }
        Ok(())
    }

    pub fn game_mode_stop(&mut self) -> Result<(), String> {
        let j = self.load()?;
        let Some(g) = j.game_mode.clone() else { return Ok(()) };
        if g.power_by_game {
            self.revert_power()?;
        }
        let failed: Vec<String> = g.paused_services.iter().filter(|s| !self.resume_service(s)).cloned().collect();
        let mut j = self.load()?;
        j.game_mode = if failed.is_empty() { None } else { Some(GameModeSaved { power_by_game: false, paused_services: failed.clone() }) };
        self.save(&j)?;
        if failed.is_empty() {
            Ok(())
        } else {
            Err(format!("Could not start {} again. Press STOP to retry, or restart the PC.", failed.join(", ")))
        }
    }

    fn service_state(&mut self, name: &str) -> String {
        self.sh.run("sc", &["query", name]).map(|o| o.stdout).unwrap_or_default()
    }

    /// The exact words, because a running service also says "(STOPPABLE, ...)".
    fn service_is_stopping(&mut self, name: &str) -> bool {
        let s = self.service_state(name);
        s.contains("STOPPED") || s.contains("STOP_PENDING")
    }

    /// Starts a service Game Mode stopped. True when nothing more needs doing.
    fn resume_service(&mut self, name: &str) -> bool {
        let key = format!("SYSTEM\\CurrentControlSet\\Services\\{name}");
        // Disabled since it was paused (by a tweak or by hand): leave it off.
        if matches!(self.reg.read(Hive::Hklm, &key, "Start"), Ok(Some(RawVal::Dword(4)))) {
            return true;
        }
        // It may still be shutting down; it cannot be started until that is done.
        for _ in 0..20 {
            if !self.service_state(name).contains("STOP_PENDING") {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        if self.service_state(name).contains("RUNNING") {
            return true;
        }
        // `sc start` answers before the service is up, and Windows sometimes stops it again right away. Wait and see, and try again.
        for _ in 0..3 {
            if !self.sh.run("sc", &["start", name]).map(|o| o.ok).unwrap_or(false) {
                return false;
            }
            for _ in 0..20 {
                if !self.service_state(name).contains("START_PENDING") {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
            // "Running" can be true for a moment only, so look once more a little later.
            if !self.service_is_stopping(name) {
                std::thread::sleep(std::time::Duration::from_millis(1500));
                if !self.service_is_stopping(name) {
                    return true;
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        false
    }

    // ---------- undo everything ----------

    /// Puts back every value Astral ever changed. Returns the ids that were undone.
    /// Works from the journal alone, so it still works for tweaks that were later removed from the catalogue.
    /// Puts everything back. One thing that cannot be put back never stops the rest: it stays in the journal, and is told.
    pub fn revert_all(&mut self) -> Result<Vec<String>, String> {
        let (undone, failed) = self.revert_all_told()?;
        if failed.is_empty() { Ok(undone) } else { Err(failed.join(" ")) }
    }

    pub fn revert_all_told(&mut self) -> Result<(Vec<String>, Vec<String>), String> {
        let mut undone = Vec::new();
        let mut failed: Vec<String> = Vec::new();
        let _ = self.game_mode_stop();
        let mut j = self.load()?;
        let ids: Vec<String> = j.tweaks.keys().cloned().collect();
        let keys: Vec<String> = j.tweaks.values().flatten().map(|s| format!("{}\\{}", s.key, s.name)).collect::<BTreeSet<_>>().into_iter().collect();
        for id in ids {
            let saved = j.tweaks.get(&id).cloned().unwrap_or_default();
            let errors: Vec<String> = saved.iter().filter_map(|s| self.restore_and_start(s).err()).collect();
            if let Some(e) = errors.first() {
                failed.push(format!("{}: {e}", self.title(&id)));
                continue;
            }
            j.tweaks.remove(&id);
            self.save(&j)?;
            undone.push(id);
        }
        if !keys.is_empty() {
            self.sh.settings_changed(&keys);
        }
        let dns_ids: Vec<String> = j.dns.keys().cloned().collect();
        for guid in dns_ids {
            let saved = j.dns[&guid].clone();
            // An adapter that is unplugged right now cannot be changed: its saved state stays until it is back.
            if self.run_dns(&guid, &saved.manual).is_ok() {
                j.dns.remove(&guid);
                self.save(&j)?;
                undone.push(format!("DNS: {}", saved.name));
            }
        }
        let startup_ids: Vec<String> = j.startup.keys().cloned().collect();
        for id in startup_ids {
            let errors: Vec<String> = j.startup[&id].clone().iter().filter_map(|sv| self.restore_one(sv).err()).collect();
            if let Some(e) = errors.first() {
                failed.push(format!("Startup app {}: {e}", id.rsplit('|').next().unwrap_or(&id)));
                continue;
            }
            j.startup.remove(&id);
            self.save(&j)?;
            undone.push(id);
        }
        let task_ids: Vec<String> = j.tasks.keys().cloned().collect();
        let wait = !task_ids.is_empty() && self.safe_mode();
        if wait {
            failed.push(NO_TASKS_IN_SAFE_MODE.to_string());
        }
        for id in task_ids.into_iter().filter(|_| !wait) {
            let enable: Vec<String> = j.tasks[&id].iter().filter(|s| s.was_enabled).map(|s| s.task.clone()).collect();
            if let Err(e) = self.enable_tasks(&enable) {
                failed.push(format!("{}: {e}", self.title(&id)));
                continue;
            }
            j.tasks.remove(&id);
            self.save(&j)?;
            undone.push(id);
        }
        let command_ids: Vec<String> = j.commands.keys().cloned().collect();
        for id in command_ids {
            // A command whose tweak left the catalogue cannot be undone safely: it stays in the journal.
            let def = self.cat.find(&id).and_then(|d| if let Action::Command(c) = &d.action { Some(c.clone()) } else { None });
            if let Some(c) = def {
                if let Err(e) = self.undo_steps(&id, &c) {
                    failed.push(format!("{}: {e}", self.title(&id)));
                    continue;
                }
                j.commands.remove(&id);
                self.save(&j)?;
                undone.push(id);
            }
        }
        if self.load()?.power.is_some() {
            match self.revert_power() {
                Ok(()) => undone.push("ultimate-power-plan".to_string()),
                Err(e) => failed.push(e),
            }
        }
        Ok((undone, failed))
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
            let ok = |s: String| Ok(ShellOutput { ok: true, stdout: s, stderr: String::new() });
            if program != "powercfg" {
                // Task queries, `sc` and other helpers: this fake knows nothing about them and finds nothing.
                return ok(String::new());
            }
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
                "/changename" | "/setacvalueindex" if self.schemes.borrow().iter().any(|s| s == args[1]) => ok(String::new()),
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
    fn two_chip_x3d_keeps_the_balanced_plan_in_game_mode() {
        let mut r = rig("x3d", true, None);
        r.store.borrow_mut().insert(k(Hive::Hklm, "HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0", "ProcessorNameString"), RawVal::Str("AMD Ryzen 9 7950X3D 16-Core Processor".into()));
        let i = info(&r, "ultimate-power-plan");
        assert!(i.advanced && i.implemented && i.note.unwrap().contains("Balanced"));
        r.eng.game_mode_start().unwrap();
        assert_eq!(*r.active.borrow(), BALANCED);
        assert!(r.eng.game_mode_active().unwrap());
        r.eng.game_mode_stop().unwrap();
        assert_eq!(*r.active.borrow(), BALANCED);
        // Who wants it anyway can still have it, and sees it where it can be turned off.
        r.eng.set("ultimate-power-plan", true).unwrap();
        let i = info(&r, "ultimate-power-plan");
        assert!(i.applied && !i.advanced);
    }

    #[test]
    fn the_shipped_power_plans_are_clean() {
        for p in power_plans() {
            assert!(!p.title.is_empty() && !p.name.is_empty() && p.id != OWN_PLAN && p.id != "ultimate" && p.id == p.id.to_lowercase());
            let mut seen = std::collections::BTreeSet::new();
            for (g, s, _) in &p.settings {
                assert!(find_guid(g).as_ref() == Some(g) && find_guid(s).as_ref() == Some(s), "{g} {s}");
                assert!(seen.insert((g, s)), "the same setting twice in {}: {s}", p.id);
            }
        }
    }

    #[test]
    fn plans_can_be_switched_and_the_users_own_always_comes_back() {
        let mut r = rig("plans", true, None);
        let on = |r: &Rig| info(r, "ultimate-power-plan").selected.unwrap();
        assert_eq!(on(&r), "own");
        *r.active.borrow_mut() = "99999999-2222-3333-4444-555555555555".into();
        r.eng.set_choice("ultimate-power-plan", "astral").unwrap();
        assert_eq!(on(&r), "astral");
        assert!(info(&r, "ultimate-power-plan").applied);
        // Game Mode does not replace it.
        r.eng.game_mode_start().unwrap();
        assert_eq!(on(&r), "astral");
        r.eng.game_mode_stop().unwrap();
        assert_eq!(on(&r), "astral");
        r.eng.set_choice("ultimate-power-plan", "ultimate").unwrap();
        assert_eq!(on(&r), "ultimate");
        assert_eq!(r.schemes.borrow().len(), 1, "the plan that is not used any more must be gone");
        r.eng.set_choice("ultimate-power-plan", "own").unwrap();
        assert_eq!(*r.active.borrow(), "99999999-2222-3333-4444-555555555555");
        assert!(r.schemes.borrow().is_empty());
        assert!(r.eng.set_choice("ultimate-power-plan", "nonsense").is_err());
        r.eng.set_choice("ultimate-power-plan", "astral").unwrap();
        r.eng.revert_all().unwrap();
        assert_eq!(on(&r), "own");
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
    fn one_value_that_cannot_be_put_back_never_stops_the_rest() {
        let mut r = rig("stuck", true, None);
        let delay = k(Hive::Hkcu, r"Control Panel\Desktop", "MenuShowDelay");
        r.store.borrow_mut().insert(delay.clone(), RawVal::Str("200".into()));
        r.eng.set("game-bar-capture", true).unwrap();
        r.eng.set_choice("menu-delay", "instant").unwrap();
        r.eng.set("telemetry", true).unwrap();
        r.eng.set("ultimate-power-plan", true).unwrap();
        r.eng.reg.fail_on = Some("MenuShowDelay".into());
        let (undone, failed) = r.eng.revert_all_told().unwrap();
        assert_eq!((undone.len(), failed.len()), (3, 1), "{failed:?}");
        assert_eq!(*r.active.borrow(), BALANCED);
        // It is still known, so the next try can put it back.
        r.eng.reg.fail_on = None;
        assert_eq!(r.eng.revert_all().unwrap(), ["menu-delay"]);
        assert_eq!(r.store.borrow().get(&delay), Some(&RawVal::Str("200".into())));
        assert_eq!(r.store.borrow().len(), 1);
    }

    #[test]
    fn unknown_tweaks_are_refused() {
        let mut r = rig("unknown", true, None);
        assert!(r.eng.set("nonsense", true).is_err());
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

    // ---------- services, tasks, commands, builds ----------

    /// A shell that understands just enough of sc, powercfg and the task scripts to test the engine end to end.
    struct ExtShell {
        calls: Rc<RefCell<Vec<String>>>,
        store: Store,
        /// Task path (as written in the catalogue) -> enabled.
        tasks: Rc<RefCell<BTreeMap<String, bool>>>,
        fail_programs: Vec<String>,
    }
    impl Shell for ExtShell {
        fn run(&self, program: &str, args: &[&str]) -> Result<ShellOutput, String> {
            let line = format!("{program} {}", args.join(" "));
            self.calls.borrow_mut().push(line.clone());
            let ok = |out: String| Ok(ShellOutput { ok: true, stdout: out, stderr: String::new() });
            if self.fail_programs.iter().any(|p| p == program || *p == line) {
                return Ok(ShellOutput { ok: false, stdout: String::new(), stderr: "boom".into() });
            }
            match program {
                "sc" => {
                    let key = k(Hive::Hklm, &format!("SYSTEM\\CurrentControlSet\\Services\\{}", args[1]), "TestRunning");
                    let mut store = self.store.borrow_mut();
                    let running = store.get(&key) == Some(&RawVal::Dword(1));
                    if args[0] == "query" {
                        return ok(if running { "STATE : 4  RUNNING".into() } else { "STATE : 1  STOPPED".into() });
                    }
                    if store.contains_key(&key) {
                        store.insert(key, RawVal::Dword((args[0] == "start") as u32));
                    }
                    ok(String::new())
                }
                "powercfg" if args == ["/hibernate", "off"] => {
                    self.store.borrow_mut().insert(k(Hive::Hklm, "SYSTEM\\CurrentControlSet\\Control\\Power", "HibernateEnabled"), RawVal::Dword(0));
                    ok(String::new())
                }
                "powercfg" if args == ["/hibernate", "on"] => {
                    self.store.borrow_mut().insert(k(Hive::Hklm, "SYSTEM\\CurrentControlSet\\Control\\Power", "HibernateEnabled"), RawVal::Dword(1));
                    ok(String::new())
                }
                "powercfg" => ok(format!("Energischemats-GUID: {}  (Balanserad)", BALANCED)),
                "powershell" => {
                    let script = args.last().copied().unwrap_or("");
                    let mut tasks = self.tasks.borrow_mut();
                    let names: Vec<String> = tasks.keys().cloned().collect();
                    let mentioned: Vec<String> = names
                        .into_iter()
                        .filter(|p| {
                            let (d, n) = split_task(p);
                            script.contains(&format!("'{d}|{n}'"))
                        })
                        .collect();
                    if script.contains("'TASK|'") {
                        let out: Vec<String> = mentioned.iter().map(|p| format!("TASK|{p}|{}", if tasks[p] { "Ready" } else { "Disabled" })).collect();
                        ok(out.join("\n"))
                    } else {
                        let enable = script.contains("Enable-ScheduledTask");
                        let mut said = String::new();
                        for p in mentioned {
                            if self.fail_programs.contains(&format!("stubborn:{p}")) {
                                continue;
                            }
                            if self.fail_programs.contains(&format!("locked:{p}")) {
                                said += &format!("LOCKED|{p}|Access is denied.\n");
                            } else {
                                tasks.insert(p, enable);
                            }
                        }
                        ok(said)
                    }
                }
                _ => ok(String::new()),
            }
        }
    }

    struct Ext {
        eng: Engine<FakeReg, ExtShell>,
        store: Store,
        calls: Rc<RefCell<Vec<String>>>,
        tasks: Rc<RefCell<BTreeMap<String, bool>>>,
    }

    fn ext(name: &str, catalogue: &str, build: Option<u32>, fail: &[&str]) -> Ext {
        let store: Store = Rc::default();
        let calls = Rc::new(RefCell::new(Vec::new()));
        let tasks = Rc::new(RefCell::new(BTreeMap::new()));
        let path = std::env::temp_dir().join(format!("astral-ext-{name}-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let eng = Engine::new(
            FakeReg { store: store.clone(), fail_on: None },
            ExtShell { calls: calls.clone(), store: store.clone(), tasks: tasks.clone(), fail_programs: fail.iter().map(|s| s.to_string()).collect() },
            path,
            Catalogue::parse(catalogue).expect("test catalogue must be valid"),
        )
        .with_build(build);
        Ext { eng, store, calls, tasks }
    }

    fn put_service(e: &Ext, name: &str, start: u32) {
        let key = format!("SYSTEM\\CurrentControlSet\\Services\\{name}");
        e.store.borrow_mut().insert(k(Hive::Hklm, &key, "Type"), RawVal::Dword(32));
        e.store.borrow_mut().insert(k(Hive::Hklm, &key, "Start"), RawVal::Dword(start));
    }
    fn start_of(e: &Ext, name: &str) -> Option<RawVal> {
        e.store.borrow().get(&k(Hive::Hklm, &format!("SYSTEM\\CurrentControlSet\\Services\\{name}"), "Start")).cloned()
    }
    fn lookup(e: &Ext, id: &str) -> TweakInfo {
        e.eng.list().unwrap().tweaks.into_iter().find(|t| t.id == id).unwrap()
    }

    const SVC: &str = r#"{ "categories": ["Performance"], "tweaks": [
        { "id": "svc", "title": "Stop services", "sub": "s", "category": "Performance", "kind": "service",
          "services": [ { "name": "SysMain", "start": "disabled", "default": "automatic" }, { "name": "Fax", "start": "disabled", "default": "manual" }, { "name": "NotHere", "start": "disabled", "default": "manual" } ] } ] }"#;

    fn run_state(e: &Ext, name: &str) -> Option<RawVal> {
        e.store.borrow().get(&k(Hive::Hklm, &format!("SYSTEM\\CurrentControlSet\\Services\\{name}"), "TestRunning")).cloned()
    }
    fn set_running(e: &Ext, name: &str, on: u32) {
        e.store.borrow_mut().insert(k(Hive::Hklm, &format!("SYSTEM\\CurrentControlSet\\Services\\{name}"), "TestRunning"), RawVal::Dword(on));
    }

    #[test]
    fn game_mode_pauses_only_running_services_and_brings_them_back() {
        let mut e = ext("gm-svc", SVC, None, &[]);
        put_service(&e, "SysMain", 2);
        put_service(&e, "WSearch", 2);
        set_running(&e, "SysMain", 1);
        set_running(&e, "WSearch", 0);
        e.eng.game_mode_start().unwrap();
        assert_eq!(run_state(&e, "SysMain"), Some(RawVal::Dword(0)));
        assert_eq!(start_of(&e, "SysMain"), Some(RawVal::Dword(2)), "the start type is never changed");
        e.eng.game_mode_stop().unwrap();
        assert_eq!(run_state(&e, "SysMain"), Some(RawVal::Dword(1)));
        assert_eq!(run_state(&e, "WSearch"), Some(RawVal::Dword(0)), "a stopped service stays stopped");
        assert!(!e.eng.game_mode_active().unwrap());
    }

    #[test]
    fn game_mode_parts_can_be_switched_off() {
        let mut e = ext("gm-off", SVC, None, &[]);
        put_service(&e, "SysMain", 2);
        set_running(&e, "SysMain", 1);
        e.eng.game_mode_start_with(false, false).unwrap();
        assert_eq!(run_state(&e, "SysMain"), Some(RawVal::Dword(1)));
        assert!(!e.calls.borrow().iter().any(|c| c.starts_with("powercfg")));
        e.eng.game_mode_stop().unwrap();
    }

    #[test]
    fn game_mode_keeps_a_service_that_would_not_start_for_a_retry() {
        let mut e = ext("gm-fail", SVC, None, &["sc start SysMain"]);
        put_service(&e, "SysMain", 2);
        set_running(&e, "SysMain", 1);
        e.eng.game_mode_start().unwrap();
        assert!(e.eng.game_mode_stop().is_err());
        assert!(e.eng.game_mode_active().unwrap());
    }

    #[test]
    fn game_mode_services_are_not_also_tweaks() {
        let cat = Catalogue::embedded().unwrap();
        for t in cat.tweaks.iter().filter(|t| t.risk.is_none()) {
            if let Action::Service(d) = &t.action {
                assert!(!d.iter().any(|d| GAME_MODE_SERVICES.contains(&d.name.as_str())), "{} changes a service Game Mode pauses", t.id);
            }
        }
    }

    #[test]
    fn service_tweak_disables_stops_and_restores() {
        let mut e = ext("svc", SVC, None, &[]);
        put_service(&e, "SysMain", 2);
        put_service(&e, "Fax", 3);
        assert!(lookup(&e, "svc").implemented);
        assert!(!lookup(&e, "svc").applied);

        e.eng.set("svc", true).unwrap();
        assert_eq!(start_of(&e, "SysMain"), Some(RawVal::Dword(4)));
        assert_eq!(start_of(&e, "Fax"), Some(RawVal::Dword(4)));
        assert_eq!(start_of(&e, "NotHere"), None, "a service this PC lacks must not be created");
        assert!(e.calls.borrow().iter().any(|c| c == "sc stop SysMain"));
        assert!(lookup(&e, "svc").applied);

        e.eng.set("svc", false).unwrap();
        assert_eq!(start_of(&e, "SysMain"), Some(RawVal::Dword(2)));
        assert_eq!(start_of(&e, "Fax"), Some(RawVal::Dword(3)));
        assert!(e.calls.borrow().iter().any(|c| c == "sc start SysMain"), "an automatic service is started again");
        assert!(!e.calls.borrow().iter().any(|c| c == "sc start Fax"), "a manual service is left alone");
    }

    #[test]
    fn service_tweak_is_unavailable_when_no_service_exists() {
        let mut e = ext("svc-none", SVC, None, &[]);
        let i = lookup(&e, "svc");
        assert!(!i.implemented);
        assert!(i.unsupported_reason.unwrap().contains("service"));
        assert!(e.eng.set("svc", true).is_err());
    }

    #[test]
    fn the_new_disk_driver_is_refused_on_a_locked_disk_but_can_always_be_undone() {
        let cat = include_str!("../catalogue/tweaks.json");
        let mut e = ext("nvme", cat, None, &[]);
        let id = NEW_DISK_DRIVER;
        let mut put = |e: &mut Ext, key: &str, name: &str, v: RawVal| e.eng.reg.write(Hive::Hklm, key, name, &v).unwrap();
        assert!(e.eng.set(id, true).is_err(), "Windows without the driver");
        put(&mut e, r"SYSTEM\CurrentControlSet\Services\nvmedisk", "ImagePath", RawVal::Str("nvmedisk.sys".into()));
        put(&mut e, r"SYSTEM\CurrentControlSet\Control\BitlockerStatus", "BootStatus", RawVal::Dword(1));
        assert!(e.eng.set(id, true).unwrap_err().contains("BitLocker"));
        put(&mut e, r"SYSTEM\CurrentControlSet\Control\BitlockerStatus", "BootStatus", RawVal::Dword(0));
        // Windows has its own entry for Safe Mode here. It stays.
        let safe = r"SYSTEM\CurrentControlSet\Control\SafeBoot\Minimal\{75416E63-5912-4DFA-AE8F-3EFACCAFFB14}";
        put(&mut e, safe, "", RawVal::Str("NvmeDisk".into()));
        e.eng.set(id, true).unwrap();
        assert_eq!(e.eng.reg.read(Hive::Hklm, safe, "").unwrap(), Some(RawVal::Str("NvmeDisk".into())));
        let own = r"SYSTEM\CurrentControlSet\Control\SafeBoot\Minimal\nvmedisk";
        assert_eq!(e.eng.reg.read(Hive::Hklm, own, "").unwrap(), Some(RawVal::Str("Service".into())));
        // BitLocker was turned on later. Undo must still work.
        put(&mut e, r"SYSTEM\CurrentControlSet\Control\BitlockerStatus", "BootStatus", RawVal::Dword(1));
        e.eng.set(id, false).unwrap();
        assert_eq!(e.eng.reg.read(Hive::Hklm, own, "").unwrap(), None);
        assert_eq!(e.eng.reg.read(Hive::Hklm, safe, "").unwrap(), Some(RawVal::Str("NvmeDisk".into())));
    }

    #[test]
    fn undo_all_restores_services_from_the_journal_alone() {
        let mut e = ext("svc-undo", SVC, None, &[]);
        put_service(&e, "SysMain", 2);
        put_service(&e, "Fax", 3);
        e.eng.set("svc", true).unwrap();
        let undone = e.eng.revert_all().unwrap();
        assert_eq!(undone, vec!["svc".to_string()]);
        assert_eq!(start_of(&e, "SysMain"), Some(RawVal::Dword(2)));
    }

    const TASKS: &str = r#"{ "categories": ["Privacy"], "tweaks": [
        { "id": "tk", "title": "Stop tasks", "sub": "s", "category": "Privacy", "kind": "tasks",
          "tasks": [ "\\Microsoft\\Windows\\Application Experience\\Appraiser", "\\Microsoft\\Windows\\Application Experience\\Updater", "\\Microsoft\\Windows\\Gone\\Missing" ] } ] }"#;
    const T1: &str = "\\Microsoft\\Windows\\Application Experience\\Appraiser";
    const T2: &str = "\\Microsoft\\Windows\\Application Experience\\Updater";

    #[test]
    fn tasks_are_disabled_and_only_previously_enabled_ones_come_back() {
        let mut e = ext("tasks", TASKS, None, &[]);
        e.tasks.borrow_mut().insert(T1.into(), true);
        e.tasks.borrow_mut().insert(T2.into(), false); // already disabled by the user
        assert!(lookup(&e, "tk").implemented);
        assert!(!lookup(&e, "tk").applied);

        e.eng.set("tk", true).unwrap();
        assert_eq!(e.tasks.borrow()[T1], false);
        assert!(lookup(&e, "tk").applied);

        e.eng.set("tk", false).unwrap();
        assert_eq!(e.tasks.borrow()[T1], true, "enabled before, so enabled again");
        assert_eq!(e.tasks.borrow()[T2], false, "the user disabled it before Astral, so it stays disabled");
        assert!(!lookup(&e, "tk").applied);
    }

    #[test]
    fn a_driver_is_never_stopped_or_started_while_windows_runs() {
        let cat = r#"{ "categories": ["Performance"], "tweaks": [ { "id": "d", "title": "Driver", "sub": "s", "category": "Performance", "kind": "service", "requires": "restart",
            "services": [ { "name": "TestDrv", "start": "disabled", "default": "automatic" }, { "name": "TestSvc", "start": "disabled", "default": "automatic" } ] } ] }"#;
        let mut e = ext("driver", cat, None, &[]);
        put_service(&e, "TestDrv", 2);
        put_service(&e, "TestSvc", 2);
        e.store.borrow_mut().insert(k(Hive::Hklm, "SYSTEM\\CurrentControlSet\\Services\\TestDrv", "Type"), RawVal::Dword(1));
        e.eng.set("d", true).unwrap();
        let calls = e.calls.borrow().join("\n");
        assert!(calls.contains("stop TestSvc") && !calls.contains("stop TestDrv"), "{calls}");
        e.eng.set("d", false).unwrap();
        let calls = e.calls.borrow().join("\n");
        assert!(calls.contains("start TestSvc") && !calls.contains("start TestDrv"), "{calls}");
    }

    #[test]
    fn a_task_windows_keeps_for_itself_does_not_stop_the_others() {
        let mut e = ext("tasks-locked", TASKS, None, &[&format!("locked:{T2}")]);
        e.tasks.borrow_mut().insert(T1.into(), true);
        e.tasks.borrow_mut().insert(T2.into(), true);
        e.eng.set("tk", true).unwrap();
        assert!(!e.tasks.borrow()[T1]);
        assert!(e.eng.list().unwrap().tweaks[0].applied, "the switch stays on");
        e.eng.set("tk", false).unwrap();
        assert!(e.tasks.borrow()[T1] && e.tasks.borrow()[T2]);
        assert!(!e.eng.list().unwrap().tweaks[0].applied);

        // In Safe Mode everything else is undone, and the jobs wait for a normal start.
        let mut e = ext("tasks-safe-mode", TASKS, None, &[]);
        e.tasks.borrow_mut().insert(T1.into(), true);
        e.eng.set("tk", true).unwrap();
        let safe = "SYSTEM\\CurrentControlSet\\Control\\SafeBoot\\Option";
        e.eng.reg.write(Hive::Hklm, safe, "OptionValue", &RawVal::Dword(2)).unwrap();
        let (undone, failed) = e.eng.revert_all_told().unwrap();
        assert!(undone.is_empty() && failed == [NO_TASKS_IN_SAFE_MODE] && !e.tasks.borrow()[T1]);
        assert_eq!(e.eng.set("tk", false).unwrap_err(), NO_TASKS_IN_SAFE_MODE);
        e.eng.reg.delete(Hive::Hklm, safe, "OptionValue").unwrap();
        assert_eq!(e.eng.revert_all().unwrap(), ["tk"]);
        assert!(e.tasks.borrow()[T1]);

        // The same when Windows says yes and does nothing.
        let mut e = ext("tasks-stubborn", TASKS, None, &[&format!("stubborn:{T2}")]);
        e.tasks.borrow_mut().insert(T1.into(), true);
        e.tasks.borrow_mut().insert(T2.into(), true);
        e.eng.set("tk", true).unwrap();
        assert!(e.eng.list().unwrap().tweaks[0].applied && !e.tasks.borrow()[T1]);
        e.eng.set("tk", false).unwrap();
        assert!(e.tasks.borrow()[T1] && !e.eng.list().unwrap().tweaks[0].applied);
        let mut e = ext("tasks-all-stubborn", TASKS, None, &[&format!("stubborn:{T1}")]);
        e.tasks.borrow_mut().insert(T1.into(), true);
        assert!(e.eng.set("tk", true).unwrap_err().contains("still on"));
        assert!(e.eng.revert_all().unwrap().is_empty());

        // Nothing changed at all is an error, and leaves nothing to undo.
        let mut e = ext("tasks-all-locked", TASKS, None, &[&format!("locked:{T1}")]);
        e.tasks.borrow_mut().insert(T1.into(), true);
        assert!(e.eng.set("tk", true).unwrap_err().contains("Access is denied"));
        assert!(e.eng.revert_all().unwrap().is_empty());
    }

    #[test]
    fn tasks_tweak_is_unavailable_when_none_exist_and_revert_all_enables() {
        let e0 = ext("tasks-none", TASKS, None, &[]);
        assert!(!lookup(&e0, "tk").implemented);
        let mut e = ext("tasks-undo", TASKS, None, &[]);
        e.tasks.borrow_mut().insert(T1.into(), true);
        e.eng.set("tk", true).unwrap();
        e.eng.revert_all().unwrap();
        assert_eq!(e.tasks.borrow()[T1], true);
    }

    #[test]
    fn failed_task_change_leaves_no_journal_entry() {
        let mut e = ext("tasks-fail", TASKS, None, &["powershell-never"]);
        e.tasks.borrow_mut().insert(T1.into(), true);
        e.eng.set("tk", true).unwrap();
        // Disabling twice is harmless and keeps the very first saved state.
        e.eng.set("tk", true).unwrap();
        e.eng.set("tk", false).unwrap();
        assert_eq!(e.tasks.borrow()[T1], true);
    }

    #[test]
    fn task_script_helpers_are_quoted_safely() {
        assert_eq!(split_task("\\A\\B\\Name"), ("\\A\\B\\".to_string(), "Name".to_string()));
        assert!(task_query_script(&["\\A\\O'Brien".to_string()]).contains("O''Brien"));
        // One task must stay a plain string, not a nested array that PowerShell flattens.
        let one = task_set_script(&["\\A\\B".to_string()], false);
        assert!(one.contains("@('\\A\\|B')"), "{one}");
        let parsed = parse_task_states("noise\nTASK|\\A\\B|Ready\nTASK|\\A\\C|Disabled\n");
        assert_eq!(parsed["\\A\\B"], true);
        assert_eq!(parsed["\\A\\C"], false);
    }

    const CMD: &str = r#"{ "categories": ["Performance"], "tweaks": [
        { "id": "hib", "title": "Turn off hibernation", "sub": "s", "category": "Performance", "kind": "command",
          "on":  [ { "program": "powercfg", "args": ["/hibernate", "off"] } ],
          "off": [ { "program": "powercfg", "args": ["/hibernate", "on"] } ],
          "state": { "reg": { "hive": "HKLM", "key": "SYSTEM\\CurrentControlSet\\Control\\Power", "name": "HibernateEnabled", "value": { "dword": 0 } } } } ] }"#;

    fn hib(e: &Ext) -> Option<RawVal> {
        e.store.borrow().get(&k(Hive::Hklm, "SYSTEM\\CurrentControlSet\\Control\\Power", "HibernateEnabled")).cloned()
    }

    #[test]
    fn command_tweak_runs_on_and_off_steps() {
        let mut e = ext("cmd", CMD, None, &[]);
        e.store.borrow_mut().insert(k(Hive::Hklm, "SYSTEM\\CurrentControlSet\\Control\\Power", "HibernateEnabled"), RawVal::Dword(1));
        assert!(!lookup(&e, "hib").applied);
        e.eng.set("hib", true).unwrap();
        assert_eq!(hib(&e), Some(RawVal::Dword(0)));
        assert!(lookup(&e, "hib").applied);
        e.eng.set("hib", false).unwrap();
        assert_eq!(hib(&e), Some(RawVal::Dword(1)));
    }

    #[test]
    fn command_already_on_is_not_taken_over_by_undo_all() {
        let mut e = ext("cmd-pre", CMD, None, &[]);
        // The user had hibernation off before Astral ever ran.
        e.store.borrow_mut().insert(k(Hive::Hklm, "SYSTEM\\CurrentControlSet\\Control\\Power", "HibernateEnabled"), RawVal::Dword(0));
        e.eng.set("hib", true).unwrap();
        e.eng.revert_all().unwrap();
        assert_eq!(hib(&e), Some(RawVal::Dword(0)), "Astral did not turn it off, so it must not turn it on");
    }

    #[test]
    fn undo_all_runs_off_steps_of_commands_astral_ran() {
        let mut e = ext("cmd-undo", CMD, None, &[]);
        e.store.borrow_mut().insert(k(Hive::Hklm, "SYSTEM\\CurrentControlSet\\Control\\Power", "HibernateEnabled"), RawVal::Dword(1));
        e.eng.set("hib", true).unwrap();
        let undone = e.eng.revert_all().unwrap();
        assert_eq!(undone, vec!["hib".to_string()]);
        assert_eq!(hib(&e), Some(RawVal::Dword(1)));
    }

    #[test]
    fn failing_command_rolls_back_and_reports() {
        let mut e = ext("cmd-fail", CMD, None, &["powercfg"]);
        let err = e.eng.set("hib", true).unwrap_err();
        assert!(err.contains("failed"));
        assert!(e.eng.revert_all().unwrap().is_empty(), "nothing was recorded for a command that failed");
    }

    const BUILD: &str = r#"{ "categories": ["Appearance"], "tweaks": [
        { "id": "new", "title": "Needs new Windows", "sub": "s", "category": "Appearance", "kind": "registry", "min_build": 26100,
          "ops": [ { "hive": "HKCU", "key": "Software\\Test", "name": "A", "value": { "dword": 1 } } ] },
        { "id": "old", "title": "Only old Windows", "sub": "s", "category": "Appearance", "kind": "registry", "max_build": 22631,
          "ops": [ { "hive": "HKCU", "key": "Software\\Test", "name": "B", "value": { "dword": 1 } } ] } ] }"#;

    #[test]
    fn windows_version_limits_are_enforced() {
        let mut e = ext("build", BUILD, Some(22631), &[]);
        assert!(!lookup(&e, "new").implemented);
        assert!(lookup(&e, "new").unsupported_reason.unwrap().contains("24H2"));
        assert!(lookup(&e, "old").implemented);
        assert!(e.eng.set("new", true).is_err());
        assert!(e.eng.set("old", true).is_ok());

        let mut e = ext("build2", BUILD, Some(26100), &[]);
        assert!(lookup(&e, "new").implemented);
        assert!(!lookup(&e, "old").implemented);
        assert!(e.eng.set("old", true).is_err());
        assert!(e.eng.set("new", true).is_ok());
    }

    #[test]
    fn unknown_windows_build_blocks_nothing() {
        let e = ext("build3", BUILD, None, &[]);
        assert!(lookup(&e, "new").implemented && lookup(&e, "old").implemented);
    }

    #[test]
    fn failing_off_command_still_restores_the_original_state() {
        // The PC's firmware refuses "/hibernate on", as seen on a real virtual machine.
        let mut e = ext("cmd-offfail", CMD, None, &["powercfg /hibernate on"]);
        let key = k(Hive::Hklm, "SYSTEM\\CurrentControlSet\\Control\\Power", "HibernateEnabled");
        e.store.borrow_mut().insert(key, RawVal::Dword(1));
        e.eng.set("hib", true).unwrap();
        assert_eq!(hib(&e), Some(RawVal::Dword(0)));
        e.eng.set("hib", false).unwrap();
        assert_eq!(hib(&e), Some(RawVal::Dword(1)), "the registry state is put back exactly");
        assert!(!lookup(&e, "hib").applied);
        assert!(e.eng.revert_all().unwrap().is_empty());
    }

    #[test]
    fn failing_off_command_removes_a_value_that_did_not_exist_before() {
        let mut e = ext("cmd-offfail2", CMD, None, &["powercfg /hibernate on"]);
        e.eng.set("hib", true).unwrap();
        assert_eq!(hib(&e), Some(RawVal::Dword(0)));
        e.eng.revert_all().unwrap();
        assert_eq!(hib(&e), None);
    }

    #[test]
    fn failing_off_command_without_a_saved_state_is_reported() {
        // Turned on outside Astral: nothing is saved, so a failing "off" must be an honest error.
        let mut e = ext("cmd-offfail3", CMD, None, &["powercfg /hibernate on"]);
        e.store.borrow_mut().insert(k(Hive::Hklm, "SYSTEM\\CurrentControlSet\\Control\\Power", "HibernateEnabled"), RawVal::Dword(0));
        assert!(e.eng.set("hib", false).is_err());
    }

    #[test]
    fn task_query_script_exits_cleanly_even_if_the_last_task_is_missing() {
        assert!(task_query_script(&["\\A\\B".to_string()]).trim_end().ends_with("exit 0"));
    }

    #[test]
    fn the_list_tells_who_turned_a_tweak_on() {
        let mut r = rig("origin", true, None);
        let ops = |id: &str| match &Catalogue::embedded().unwrap().find(id).unwrap().action {
            Action::Registry(o) => o.clone(),
            _ => unreachable!(),
        };
        let first = ops("advertising-id")[0].clone();
        assert_eq!(info(&r, "advertising-id").origin, None);
        r.store.borrow_mut().insert(k(first.hive, &first.key, &first.name), first.value.clone());
        assert_eq!(info(&r, "advertising-id").origin.as_deref(), Some("already"));

        r.eng.set("autoplay", true).unwrap();
        assert_eq!(info(&r, "autoplay").origin.as_deref(), Some("astral"));
        let op = ops("autoplay")[0].clone();
        r.store.borrow_mut().remove(&k(op.hive, &op.key, &op.name));
        let i = info(&r, "autoplay");
        assert!(i.reset && !i.applied && i.origin.is_none());
        r.eng.set("autoplay", true).unwrap();
        assert!(info(&r, "autoplay").applied);
        r.eng.set("autoplay", false).unwrap();
        assert!(!info(&r, "autoplay").reset);
    }

    #[test]
    fn harmful_leftovers_are_found_fixed_and_undone() {
        let mut r = rig("repair", true, None);
        assert!(r.eng.repair_scan().is_empty(), "a clean Windows has nothing to repair");
        let mouse = k(Hive::Hklm, "SYSTEM\\CurrentControlSet\\Services\\mouclass\\Parameters", "MouseDataQueueSize");
        let tcp = k(Hive::Hklm, "SYSTEM\\CurrentControlSet\\Services\\Tcpip\\Parameters", "Tcp1323Opts");
        let end = k(Hive::Hkcu, "Control Panel\\Desktop", "WaitToKillAppTimeout");
        r.store.borrow_mut().extend([(mouse.clone(), RawVal::Dword(30)), (tcp.clone(), RawVal::Dword(0)), (end.clone(), RawVal::Str("1000".into()))]);
        let found: Vec<String> = r.eng.repair_scan().into_iter().map(|f| f.id).collect();
        assert_eq!(found, ["input-buffer", "network-stack", "forced-close"]);
        assert!(r.eng.repair_fix(&found).unwrap().is_empty());
        assert_eq!(r.store.borrow().get(&mouse), Some(&RawVal::Dword(100)));
        assert_eq!(r.store.borrow().get(&tcp), None);
        r.eng.revert_all().unwrap();
        assert_eq!(r.store.borrow().get(&mouse), Some(&RawVal::Dword(30)));
        assert_eq!(r.store.borrow().get(&end), Some(&RawVal::Str("1000".into())));
    }

    #[test]
    fn a_harmful_value_from_an_older_astral_is_taken_back() {
        let mut r = rig("take-back", true, None);
        let key = "SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers";
        let bad = k(Hive::Hklm, key, "DisableOverlays");
        r.eng.set("multiplane-overlay", true).unwrap();
        assert!(r.eng.take_back().unwrap().is_empty(), "today's tweak does not set it");
        // As version 0.2.0 left it.
        let mut j = r.eng.load().unwrap();
        j.tweaks.get_mut("multiplane-overlay").unwrap().push(Saved { hive: Hive::Hklm, key: key.into(), name: "DisableOverlays".into(), prev: None, part: None });
        r.eng.save(&j).unwrap();
        r.store.borrow_mut().insert(bad.clone(), RawVal::Dword(1));
        assert_eq!(r.eng.repair_scan()[0].id, "overlays-off");
        assert_eq!(r.eng.take_back().unwrap().len(), 1);
        assert!(!r.store.borrow().contains_key(&bad) && r.eng.repair_scan().is_empty());
        assert!(info(&r, "multiplane-overlay").applied, "the rest of the tweak stays");
        assert!(r.eng.take_back().unwrap().is_empty());
        r.eng.revert_all().unwrap();
        assert!(r.store.borrow().is_empty());
    }

    #[test]
    fn a_tweak_that_grew_still_undoes_everything() {
        // An older Astral saved only one of the values this tweak has today.
        let mut r = rig("grew", true, None);
        let Action::Registry(ops) = Catalogue::embedded().unwrap().find("telemetry").unwrap().action.clone() else { unreachable!() };
        let mut j = Journal::default();
        j.tweaks.insert("telemetry".into(), vec![Saved { hive: ops[0].hive, key: ops[0].key.clone(), name: ops[0].name.clone(), prev: None, part: None }]);
        j.save(&r.eng.journal_path).unwrap();
        r.eng.set("telemetry", true).unwrap();
        assert!(info(&r, "telemetry").applied);
        r.eng.revert_all().unwrap();
        assert!(r.store.borrow().is_empty(), "left behind: {:?}", r.store.borrow());
    }

    #[test]
    fn choosing_another_power_plan_by_hand_does_not_break_the_switch() {
        let mut r = rig("plan-changed", true, None);
        r.eng.set("ultimate-power-plan", true).unwrap();
        *r.active.borrow_mut() = BALANCED.to_string();
        assert!(!info(&r, "ultimate-power-plan").applied);
        r.eng.set("ultimate-power-plan", true).unwrap();
        assert!(info(&r, "ultimate-power-plan").applied);
        r.eng.set("ultimate-power-plan", false).unwrap();
        assert_eq!(*r.active.borrow(), BALANCED);
    }

    #[test]
    fn only_its_own_part_of_a_list_is_changed() {
        assert_eq!(RegOp::with_part("", "A", Some("1")), "A=1;");
        assert_eq!(RegOp::with_part("VRROptimizeEnable=0;A=0;", "a", Some("1")), "VRROptimizeEnable=0;a=1;");
        assert_eq!(RegOp::with_part("A=1;B=2;", "A", None), "B=2;");
        let mut r = rig("part", true, None);
        let key = k(Hive::Hkcu, "Software\\Microsoft\\DirectX\\UserGpuPreferences", "DirectXUserGlobalSettings");
        r.store.borrow_mut().insert(key.clone(), RawVal::Str("VRROptimizeEnable=1;".into()));
        r.eng.set("windowed-games", true).unwrap();
        assert_eq!(r.store.borrow().get(&key), Some(&RawVal::Str("VRROptimizeEnable=1;SwapEffectUpgradeEnable=1;".into())));
        // Changed by the user in between: undo must not touch it.
        r.store.borrow_mut().insert(key.clone(), RawVal::Str("VRROptimizeEnable=0;SwapEffectUpgradeEnable=1;".into()));
        r.eng.set("windowed-games", false).unwrap();
        assert_eq!(r.store.borrow().get(&key), Some(&RawVal::Str("VRROptimizeEnable=0;".into())));
    }
}
