//! The tweak catalogue: loaded from `catalogue/tweaks.json` and checked for duplicates.
//!
//! The catalogue is the single source of truth. The interface reads it from here, and the tests
//! refuse to build when it contains a duplicate.

use crate::types::{Hive, RawVal};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

pub const EMBEDDED: &str = include_str!("../catalogue/tweaks.json");

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegOp {
    pub hive: Hive,
    pub key: String,
    pub name: String,
    /// The value that turns the tweak on.
    pub value: RawVal,
    /// What Windows uses by default. Leave out when the value does not exist by default.
    #[serde(default)]
    pub default: Option<RawVal>,
    /// Some values hold a list such as `A=1;B=0;`. With `part` only that entry is read and written, and the rest is left alone.
    #[serde(default)]
    pub part: Option<String>,
    /// Only change the value where it is already there, as text or number like `value`. For settings some drivers do not have.
    #[serde(default)]
    pub existing: bool,
    /// Leave the value alone when Windows already has another one there.
    #[serde(default)]
    pub keep: bool,
}

/// Stands for every real network card in a registry key.
pub const NETWORK: &str = "{network}";

/// Stands for every graphics card in a registry key. Only for values the driver already has.
pub const GRAPHICS: &str = "{graphics}";

/// Every graphics card from one maker. For values that only that maker's driver could understand.
pub const NVIDIA: &str = "{nvidia}";
pub const AMD: &str = "{amd}";

/// Every graphics or network card's own place in Windows' list of devices.
pub const DEVICES: &[(&str, &str)] = &[("{pci-graphics}", "{4d36e968-e325-11ce-bfc1-08002be10318}"), ("{pci-network}", "{4d36e972-e325-11ce-bfc1-08002be10318}")];

/// `PCI\VEN_10DE&DEV_2702\4&1` and so on, for devices of one class.
fn pci_devices<R: crate::types::Registry>(reg: &R, class: &str) -> Vec<String> {
    const PCI: &str = "SYSTEM\\CurrentControlSet\\Enum\\PCI";
    let below = |key: &str| reg.list_subkeys(Hive::Hklm, key).unwrap_or_default();
    below(PCI).iter().flat_map(|d| below(&format!("{PCI}\\{d}")).into_iter().map(move |i| format!("{d}\\{i}")))
        .filter(|d| matches!(reg.read(Hive::Hklm, &format!("{PCI}\\{d}"), "ClassGUID"), Ok(Some(RawVal::Str(c))) if c.eq_ignore_ascii_case(class)))
        .map(|d| format!("PCI\\{d}")).collect()
}

/// Stands for the program of every game Windows has noticed, where a value is named after a program.
pub const GAMES: &str = "{games}";
/// Windows' own list of games that have run on the PC.
const NOTICED: &str = "System\\GameConfigStore\\Children";

fn noticed_games<R: crate::types::Registry>(reg: &R) -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();
    let ids = reg.list_subkeys(Hive::Hkcu, NOTICED).unwrap_or_default();
    ids.iter()
        .filter_map(|id| match reg.read(Hive::Hkcu, &format!("{NOTICED}\\{id}"), "MatchedExeFullPath") {
            Ok(Some(RawVal::Str(p))) if p.get(1..3) == Some(":\\") && p.to_lowercase().ends_with(".exe") => Some(p),
            _ => None,
        })
        .filter(|p| seen.insert(p.to_lowercase()))
        .collect()
}

/// The operations on this PC, with one of each for every game, network card or graphics card.
pub fn on_this_pc<R: crate::types::Registry>(reg: &R, ops: &[RegOp]) -> Vec<RegOp> {
    let mut out = Vec::new();
    for op in ops {
        if op.name == GAMES {
            out.extend(noticed_games(reg).into_iter().map(|name| RegOp { name, ..op.clone() }));
            continue;
        }
        if let Some((what, class)) = DEVICES.iter().find(|(w, _)| op.key.contains(w)) {
            out.extend(pci_devices(reg, class).into_iter().map(|d| RegOp { key: op.key.replace(what, &d), ..op.clone() }).filter(|o| !o.existing || matches!(reg.read(o.hive, &o.key, &o.name), Ok(Some(v)) if std::mem::discriminant(&v) == std::mem::discriminant(&o.value))));
            continue;
        }
        let split = |what: &str| op.key.split_once(what).map(|(a, b)| (a.to_string(), b.to_string()));
        let (class, below, network, maker) = match (op.key.strip_suffix(NETWORK), split(GRAPHICS), split(NVIDIA), split(AMD)) {
            (Some(class), ..) => (class.to_string(), String::new(), true, None),
            (_, Some((c, b)), ..) => (c, b, false, None),
            (_, _, Some((c, b)), _) => (c, b, false, Some("10de")),
            (.., Some((c, b))) => (c, b, false, Some("1002")),
            _ => {
                let there = !op.existing || matches!(reg.read(op.hive, &op.key, &op.name), Ok(Some(v)) if std::mem::discriminant(&v) == std::mem::discriminant(&op.value));
                if there && (!op.keep || !matches!(reg.read(op.hive, &op.key, &op.name), Ok(Some(v)) if v != op.value)) {
                    out.push(op.clone());
                }
                continue;
            }
        };
        for card in reg.list_subkeys(op.hive, class.trim_end_matches('\\')).unwrap_or_default() {
            let key = format!("{class}{card}{below}");
            // 4 means a real card. The others are made by Windows, VPNs and virtual machines.
            let real = card.bytes().all(|b| b.is_ascii_digit()) && (!network || matches!(reg.read(op.hive, &key, "Characteristics"), Ok(Some(RawVal::Dword(c))) if c & 4 != 0));
            let fits = !op.existing || matches!(reg.read(op.hive, &key, &op.name), Ok(Some(v)) if std::mem::discriminant(&v) == std::mem::discriminant(&op.value));
            // The device id says who made the card, whatever the driver calls itself.
            let made = maker.is_none_or(|m| matches!(reg.read(op.hive, &format!("{class}{card}"), "MatchingDeviceId"), Ok(Some(RawVal::Str(id))) if id.to_lowercase().contains(&format!("ven_{m}"))));
            if real && fits && made {
                out.push(RegOp { key, ..op.clone() });
            }
        }
    }
    out
}

impl RegOp {
    /// Reads one entry from a `A=1;B=0;` list.
    pub fn part_of(list: &str, part: &str) -> Option<String> {
        list.split(';').filter_map(|e| e.split_once('=')).find(|(k, _)| k.trim().eq_ignore_ascii_case(part)).map(|(_, v)| v.trim().to_string())
    }

    /// The list with one entry changed, added, or removed (`None`). Everything else keeps its place.
    pub fn with_part(list: &str, part: &str, value: Option<&str>) -> String {
        let mut out = String::new();
        let mut done = false;
        for e in list.split(';').filter(|e| !e.trim().is_empty()) {
            if e.split_once('=').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(part)) {
                if let (Some(v), false) = (value, done) {
                    out.push_str(&format!("{part}={v};"));
                }
                done = true;
            } else {
                out.push_str(e);
                out.push(';');
            }
        }
        if let (Some(v), false) = (value, done) {
            out.push_str(&format!("{part}={v};"));
        }
        out
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChoiceOption {
    pub id: String,
    pub label: String,
    pub ops: Vec<RegOp>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawService {
    name: String,
    /// What the tweak sets: "disabled", "manual" or "automatic".
    start: String,
    /// What Windows uses by default.
    default: String,
}

/// One Windows service whose start type the tweak changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceDef {
    pub name: String,
    /// Registry number: 2 automatic, 3 manual, 4 disabled.
    pub start: u32,
    pub default: u32,
}

/// One command to run. Never goes through a shell, so nothing in `args` can be misread as extra commands.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub program: String,
    #[serde(default)]
    pub args: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStateReg {
    hive: Hive,
    key: String,
    name: String,
    value: RawVal,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStateOutput {
    program: String,
    #[serde(default)]
    args: Vec<String>,
    contains: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawState {
    reg: Option<RawStateReg>,
    output: Option<RawStateOutput>,
}

/// How to tell whether a command tweak is currently on. A registry value is best: it does not depend on Windows' language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StateCheck {
    Reg { hive: Hive, key: String, name: String, value: RawVal },
    Output { step: Step, contains: String },
}

#[derive(Clone, Debug)]
pub struct CommandDef {
    pub on: Vec<Step>,
    /// Required: a command tweak without a way back is not allowed.
    pub off: Vec<Step>,
    pub state: StateCheck,
}

/// Programs a command tweak may run. No shells, no scripting hosts, no `reg`.
pub const ALLOWED_PROGRAMS: &[&str] = &["powercfg", "bcdedit", "netsh", "fsutil", "sc", "net", "wevtutil", "ipconfig", "dism", "w32tm", "lodctr"];

/// Settings that other tools offer as "FPS tweaks" but that cost security, break features or make games worse.
/// The catalogue refuses them, so an import can never bring them in. Written in lower case: (start of `HIVE\\key\\name`, why).
pub const HARMFUL_TARGETS: &[(&str, &str)] = &[
    ("hklm\\software\\policies\\microsoft\\windows defender\\", "turns off virus protection"),
    ("hklm\\software\\microsoft\\windows defender\\", "turns off virus protection"),
    ("hklm\\system\\currentcontrolset\\services\\windefend\\", "turns off virus protection"),
    ("hklm\\system\\currentcontrolset\\services\\mpssvc\\", "turns off the firewall"),
    ("hklm\\system\\currentcontrolset\\services\\bfe\\", "turns off the firewall"),
    ("hklm\\system\\currentcontrolset\\services\\wuauserv\\", "stops security updates and the Store"),
    ("hklm\\system\\currentcontrolset\\services\\cryptsvc\\", "breaks updates, signatures and anti-cheat"),
    ("hklm\\system\\currentcontrolset\\services\\bam\\", "a driver Windows needs"),
    ("hklm\\system\\currentcontrolset\\services\\vgc\\", "part of Riot Vanguard"),
    ("hklm\\system\\currentcontrolset\\services\\vgk\\", "part of Riot Vanguard"),
    ("hklm\\system\\currentcontrolset\\services\\tcpip\\parameters\\interfaces\\", "the Nagle tweak only touches TCP, and these games use UDP"),
    ("hklm\\system\\currentcontrolset\\services\\tcpip6\\parameters\\disabledcomponents", "Microsoft advises against it, and it can break Xbox and voice chat"),
    ("hklm\\system\\currentcontrolset\\control\\secureboot\\", "anti-cheat needs Secure Boot"),
    ("hklm\\system\\currentcontrolset\\control\\session manager\\memory management\\featuresettingsoverride", "turns off processor security fixes"),
    ("hklm\\system\\currentcontrolset\\control\\session manager\\memory management\\pagingfiles", "games crash without a page file"),
    ("hklm\\system\\currentcontrolset\\control\\session manager\\memory management\\disablepagingexecutive", "no gain, and it can cost memory"),
    ("hklm\\system\\currentcontrolset\\control\\session manager\\memory management\\largesystemcache", "meant for file servers, takes memory from games"),
    ("hklm\\system\\currentcontrolset\\control\\prioritycontrol\\win32priorityseparation", "Windows already favours the program in front, and other values can cause stutter"),
    ("hklm\\software\\microsoft\\windows nt\\currentversion\\image file execution options\\", "anti-cheat can react to it"),
    ("hklm\\system\\currentcontrolset\\services\\kbdclass\\parameters\\keyboarddataqueuesize", "a smaller buffer can drop key presses and gives no lower delay"),
    ("hklm\\system\\currentcontrolset\\services\\mouclass\\parameters\\mousedataqueuesize", "a smaller buffer can drop mouse movement and gives no lower delay"),
    ("hklm\\system\\currentcontrolset\\services\\gameinputsvc\\", "games use it to read controllers"),
    ("hklm\\system\\currentcontrolset\\services\\trkwks\\", "it keeps shortcuts working when files move"),
    ("hklm\\system\\currentcontrolset\\services\\bits\\", "Windows Update and the Store need it"),
    ("hklm\\system\\currentcontrolset\\services\\afd\\parameters\\", "undocumented or already the default, and it can slow down the network"),
    ("hklm\\system\\currentcontrolset\\services\\tcpip\\parameters\\tcp1323opts", "makes downloads much slower"),
    ("hklm\\system\\currentcontrolset\\services\\tcpip\\parameters\\tcpmaxconnectretransmissions", "connections give up too early"),
    ("hklm\\system\\currentcontrolset\\control\\session manager\\memory management\\prefetchparameters\\", "programs and games load slower"),
    ("hklm\\system\\currentcontrolset\\control\\graphicsdrivers\\disableoverlays", "makes full screen games flicker and crash"),
    ("hklm\\system\\currentcontrolset\\control\\graphicsdrivers\\tdr", "Windows can no longer restart a graphics driver that has stopped"),
    ("hklm\\system\\currentcontrolset\\control\\waittokillservicetimeout", "cuts services off while they save"),
    ("hkcu\\control panel\\desktop\\autoendtasks", "closes programs with unsaved work"),
    ("hkcu\\control panel\\desktop\\waittokillapptimeout", "closes programs with unsaved work"),
    ("hklm\\software\\policies\\microsoft\\windows\\windowsupdate\\au\\noautoupdate", "stops security updates"),
];

/// Harmful settings the user may still choose, each with a warning they have to accept. Everything else above stays refused.
/// Nothing here turns off virus protection, the firewall, updates or anti-cheat, or can stop Windows from starting.
pub const WITH_WARNING: &[&str] = &[
    "hklm\\system\\currentcontrolset\\control\\prioritycontrol\\win32priorityseparation",
    "hklm\\system\\currentcontrolset\\services\\kbdclass\\parameters\\keyboarddataqueuesize",
    "hklm\\system\\currentcontrolset\\services\\mouclass\\parameters\\mousedataqueuesize",
    "hklm\\system\\currentcontrolset\\services\\gameinputsvc\\",
    "hklm\\system\\currentcontrolset\\services\\trkwks\\",
    "hklm\\system\\currentcontrolset\\services\\afd\\parameters\\",
    "hklm\\system\\currentcontrolset\\services\\tcpip\\parameters\\tcp1323opts",
    "hklm\\system\\currentcontrolset\\services\\tcpip\\parameters\\tcpmaxconnectretransmissions",
    "hklm\\system\\currentcontrolset\\control\\session manager\\memory management\\prefetchparameters\\",
    "hklm\\system\\currentcontrolset\\control\\waittokillservicetimeout",
    "hkcu\\control panel\\desktop\\autoendtasks",
    "hkcu\\control panel\\desktop\\waittokillapptimeout",
    "tscsyncpolicy",
];

/// Command arguments that are refused for the same reason.
pub const HARMFUL_ARGS: &[(&str, &str)] = &[
    ("useplatformclock", "a slower timer, which causes stutter"),
    ("useplatformtick", "a slower timer, which causes stutter"),
    ("disabledynamictick", "an old laptop tweak that can cause stutter"),
    ("tscsyncpolicy", "can make the system clock unstable"),
    ("testsigning", "anti-cheat refuses to start"),
    ("nointegritychecks", "anti-cheat refuses to start"),
    ("nx", "turns off memory protection that anti-cheat needs"),
    ("hypervisorlaunchtype", "breaks virtualisation, FACEIT and Vanguard on demand"),
    ("autotuninglevel=disabled", "makes downloads much slower"),
    ("x2apicpolicy", "can stop the PC from starting"),
];

pub const SERVICES_KEY: &str = "SYSTEM\\CurrentControlSet\\Services";

/// The registry values behind a set of services, so services use the same journal, undo and duplicate rules as any registry tweak.
pub fn service_ops(defs: &[ServiceDef]) -> Vec<RegOp> {
    defs.iter()
        .map(|d| RegOp { hive: Hive::Hklm, key: format!("{SERVICES_KEY}\\{}", d.name), name: "Start".into(), value: RawVal::Dword(d.start), default: Some(RawVal::Dword(d.default)), part: None, existing: false, keep: false })
        .collect()
}

/// `SYSTEM\CurrentControlSet\Services\Name` and `Start` mean a service. Returns the name.
pub fn service_of(hive: Hive, key: &str, name: &str) -> Option<String> {
    let rest = key.strip_prefix(&format!("{SERVICES_KEY}\\"))?;
    (hive == Hive::Hklm && name == "Start" && !rest.contains('\\')).then(|| rest.to_string())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Requires {
    #[default]
    None,
    Signout,
    Restart,
}

/// The part of the PC a tweak takes load off.
#[derive(Clone, Copy, Debug, Deserialize, serde::Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Helps {
    Cpu,
    Ram,
    Gpu,
}

/// A registry value that shows that the PC has what the tweak is for. Without it the tweak is shown with the reason.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Needs {
    pub hive: Hive,
    pub key: String,
    pub name: String,
    pub missing: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTweak {
    id: String,
    title: String,
    sub: String,
    category: String,
    kind: String,
    #[serde(default)]
    advanced: bool,
    #[serde(default)]
    requires: Requires,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    ops: Vec<RegOp>,
    #[serde(default)]
    options: Vec<ChoiceOption>,
    #[serde(default)]
    services: Vec<RawService>,
    #[serde(default)]
    tasks: Vec<String>,
    #[serde(default)]
    on: Vec<Step>,
    #[serde(default)]
    off: Vec<Step>,
    #[serde(default)]
    state: Option<RawState>,
    /// Oldest Windows build the tweak works on, for example 26100 for 24H2.
    #[serde(default)]
    min_build: Option<u32>,
    #[serde(default)]
    max_build: Option<u32>,
    #[serde(default)]
    needs: Option<Needs>,
    /// What tests found in games. Only for tweaks where a player can notice the difference.
    #[serde(default)]
    gain: Option<String>,
    /// What it takes load off in games.
    #[serde(default)]
    helps: Option<Helps>,
    /// What can go wrong. The user has to accept it before the tweak is turned on.
    #[serde(default)]
    risk: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCatalogue {
    categories: Vec<String>,
    tweaks: Vec<RawTweak>,
}

#[derive(Clone, Debug)]
pub enum Action {
    Registry(Vec<RegOp>),
    Choice(Vec<ChoiceOption>),
    PowerPlan,
    /// Start types of Windows services.
    Service(Vec<ServiceDef>),
    /// Scheduled tasks to disable, written as full paths like `\\Microsoft\\Windows\\X\\Name`.
    Tasks(Vec<String>),
    Command(CommandDef),
    /// Listed in the interface but not built yet.
    Planned,
}

#[derive(Clone, Debug)]
pub struct TweakDef {
    pub id: String,
    pub title: String,
    pub sub: String,
    pub category: String,
    pub advanced: bool,
    pub requires: Requires,
    pub note: Option<String>,
    pub tags: Vec<String>,
    pub min_build: Option<u32>,
    pub max_build: Option<u32>,
    pub needs: Option<Needs>,
    pub gain: Option<String>,
    pub helps: Option<Helps>,
    pub risk: Option<String>,
    pub action: Action,
}

#[derive(Clone, Debug)]
pub struct Catalogue {
    pub categories: Vec<String>,
    pub tweaks: Vec<TweakDef>,
}

/// "Disable Telemetry!" and "disable  telemetry" count as the same title.
pub fn normalize(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

fn target(hive: Hive, key: &str, name: &str) -> String {
    format!("{}\\{}\\{}", hive.short(), key.trim_matches('\\'), name).to_lowercase()
}

impl Catalogue {
    pub fn embedded() -> Result<Catalogue, Vec<String>> {
        Catalogue::parse(&crate::regfiles::with_files(EMBEDDED, crate::regfiles::FILES)?)
    }

    /// Parses and checks a catalogue. Returns every problem found, not just the first.
    pub fn parse(text: &str) -> Result<Catalogue, Vec<String>> {
        let raw: RawCatalogue = serde_json::from_str(text).map_err(|e| vec![format!("tweaks.json is not valid: {e}")])?;
        let mut errors = Vec::new();

        let mut seen_cat = BTreeSet::new();
        for c in &raw.categories {
            if c.trim().is_empty() {
                errors.push("A category name is empty.".to_string());
            } else if !seen_cat.insert(normalize(c)) {
                errors.push(format!("Duplicate category: {c}"));
            }
        }

        let mut ids: BTreeMap<String, usize> = BTreeMap::new();
        let mut titles: BTreeMap<String, String> = BTreeMap::new();
        let mut targets: BTreeMap<String, String> = BTreeMap::new();
        let mut power_owner: Option<String> = None;
        let mut task_owner: BTreeMap<String, String> = BTreeMap::new();
        let mut cmd_owner: BTreeMap<String, String> = BTreeMap::new();
        let mut tweaks = Vec::new();

        for (i, t) in raw.tweaks.into_iter().enumerate() {
            let label = if t.id.is_empty() { format!("#{}", i + 1) } else { t.id.clone() };

            if t.id.is_empty() || !t.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
                errors.push(format!("{label}: id must be lowercase letters, digits and dashes."));
            }
            if let Some(first) = ids.insert(t.id.clone(), i + 1) {
                errors.push(format!("Duplicate id \"{}\" (entries #{} and #{}).", t.id, first, i + 1));
            }
            if t.title.trim().is_empty() || t.sub.trim().is_empty() {
                errors.push(format!("{label}: title and sub must not be empty."));
            }
            let nt = normalize(&t.title);
            if let Some(other) = titles.insert(nt, t.id.clone()) {
                errors.push(format!("Duplicate title: \"{}\" is the same as the title of \"{}\".", t.title, other));
            }
            if !seen_cat.contains(&normalize(&t.category)) {
                errors.push(format!("{label}: unknown category \"{}\".", t.category));
            }

            let warned = t.risk.as_deref().is_some_and(|r| !r.trim().is_empty());
            if warned != (t.category == "Experimental") || (warned && (!t.advanced || t.helps.is_some() || t.gain.is_some())) {
                errors.push(format!("{label}: a tweak in Experimental needs a \"risk\", must be advanced and may not promise more FPS. Only those tweaks have a risk."));
            }

            // Every thing a tweak changes must belong to one tweak only.
            let mut own: BTreeSet<String> = BTreeSet::new();
            let mut note_op = |op: &RegOp, errors: &mut Vec<String>, own: &mut BTreeSet<String>, allow_repeat: bool| {
                if op.key.trim().is_empty() || op.key.starts_with('\\') {
                    errors.push(format!("{label}: registry key \"{}\" is empty or starts with a backslash.", op.key));
                }
                if (op.key.contains(NVIDIA) || op.key.contains(AMD) || DEVICES.iter().any(|d| op.key.contains(d.0))) && !warned {
                    errors.push(format!("{label}: {} is a driver value and needs a \"risk\".", op.name));
                }
                if op.key.contains(GRAPHICS) && !op.existing {
                    errors.push(format!("{label}: {} is for graphics cards and needs \"existing\".", op.name));
                }
                let mut tg = target(op.hive, &op.key, &op.name);
                if let Some(p) = &op.part {
                    tg = format!("{tg}|{}", p.to_lowercase());
                    if p.is_empty() || p.contains(['=', ';']) || !matches!(&op.value, RawVal::Str(v) if !v.contains([';', '='])) {
                        errors.push(format!("{label}: \"part\" needs a plain name and a plain text value."));
                    }
                }
                // Windows' own way to choose a program's priority. Nothing touches the game itself.
                let priority = tg.ends_with("\\perfoptions\\cpupriorityclass") || tg.ends_with("\\perfoptions\\iopriority");
                if let Some((_, why)) = HARMFUL_TARGETS.iter().find(|(p, _)| tg.starts_with(p) && !(priority && p.ends_with("image file execution options\\")) && !(warned && WITH_WARNING.contains(p))) {
                    errors.push(format!("{label}: {tg} is not allowed: {why}."));
                }
                if own.contains(&tg) {
                    if !allow_repeat {
                        errors.push(format!("{label}: changes {tg} twice."));
                    }
                } else {
                    own.insert(tg.clone());
                    if let Some(other) = targets.insert(tg.clone(), t.id.clone()) {
                        errors.push(format!("Duplicate target {tg}: used by both \"{other}\" and \"{}\".", t.id));
                    }
                }
            };

            let action = match t.kind.as_str() {
                "registry" => {
                    if t.ops.is_empty() {
                        errors.push(format!("{label}: a registry tweak needs at least one op."));
                    }
                    if !t.options.is_empty() {
                        errors.push(format!("{label}: a registry tweak cannot have options."));
                    }
                    for op in &t.ops {
                        note_op(op, &mut errors, &mut own, false);
                    }
                    Action::Registry(t.ops)
                }
                "choice" => {
                    if t.options.len() < 2 {
                        errors.push(format!("{label}: a choice tweak needs at least two options."));
                    }
                    if !t.ops.is_empty() {
                        errors.push(format!("{label}: put ops inside the options of a choice tweak."));
                    }
                    let mut opt_ids = BTreeSet::new();
                    let mut opt_labels = BTreeSet::new();
                    for o in &t.options {
                        if !opt_ids.insert(o.id.clone()) {
                            errors.push(format!("{label}: duplicate option id \"{}\".", o.id));
                        }
                        if !opt_labels.insert(normalize(&o.label)) {
                            errors.push(format!("{label}: duplicate option label \"{}\".", o.label));
                        }
                        if o.ops.is_empty() {
                            errors.push(format!("{label}: option \"{}\" has no ops.", o.id));
                        }
                        let mut in_option = BTreeSet::new();
                        for op in &o.ops {
                            let tg = target(op.hive, &op.key, &op.name);
                            if !in_option.insert(tg.clone()) {
                                errors.push(format!("{label}: option \"{}\" changes {tg} twice.", o.id));
                            }
                            // Options of one tweak may share targets: that is how a choice works.
                            note_op(op, &mut errors, &mut own, true);
                        }
                    }
                    Action::Choice(t.options)
                }
                "power" => {
                    if let Some(other) = power_owner.replace(t.id.clone()) {
                        errors.push(format!("Duplicate power plan tweak: \"{other}\" and \"{}\".", t.id));
                    }
                    Action::PowerPlan
                }
                "service" => {
                    if t.services.is_empty() {
                        errors.push(format!("{label}: a service tweak needs at least one service."));
                    }
                    let start_of = |text: &str| match text.to_lowercase().as_str() {
                        "automatic" => Some(2u32),
                        "manual" => Some(3),
                        "disabled" => Some(4),
                        _ => None,
                    };
                    let mut defs = Vec::new();
                    for sv in &t.services {
                        if sv.name.is_empty() || !sv.name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.') {
                            errors.push(format!("{label}: service name \"{}\" may only use letters, digits, dots, dashes and underscores.", sv.name));
                            continue;
                        }
                        match (start_of(&sv.start), start_of(&sv.default)) {
                            (Some(a), Some(b)) if a == b => errors.push(format!("{label}: service {} would be set to what it already is by default.", sv.name)),
                            (Some(a), Some(b)) => defs.push(ServiceDef { name: sv.name.clone(), start: a, default: b }),
                            _ => errors.push(format!("{label}: service {} needs start and default of automatic, manual or disabled.", sv.name)),
                        }
                    }
                    for op in service_ops(&defs) {
                        // Duplicate services, inside this tweak or between tweaks, are caught as duplicate registry targets.
                        note_op(&op, &mut errors, &mut own, false);
                    }
                    Action::Service(defs)
                }
                "tasks" => {
                    if t.tasks.is_empty() {
                        errors.push(format!("{label}: a tasks tweak needs at least one task."));
                    }
                    let mut mine = BTreeSet::new();
                    for task in &t.tasks {
                        let bad = task.chars().any(|c| c.is_control() || "'\"$`|;<>".contains(c));
                        if !task.starts_with('\\') || task.ends_with('\\') || task.matches('\\').count() < 1 || bad {
                            errors.push(format!("{label}: task \"{task}\" must be a full path like \\Microsoft\\Windows\\Folder\\Name without quotes or symbols."));
                            continue;
                        }
                        let key = task.to_lowercase();
                        if !mine.insert(key.clone()) {
                            errors.push(format!("{label}: lists task {task} twice."));
                        } else if let Some(other) = task_owner.insert(key, t.id.clone()) {
                            errors.push(format!("Duplicate task {task}: used by both \"{other}\" and \"{}\".", t.id));
                        }
                    }
                    Action::Tasks(t.tasks)
                }
                "command" => {
                    let program_ok = |p: &str| ALLOWED_PROGRAMS.contains(&p.to_lowercase().trim_end_matches(".exe"));
                    if t.on.is_empty() || t.off.is_empty() {
                        errors.push(format!("{label}: a command tweak needs both \"on\" and \"off\" steps. A way back is required."));
                    }
                    for st in t.on.iter().chain(t.off.iter()) {
                        if !program_ok(&st.program) {
                            errors.push(format!("{label}: program \"{}\" is not allowed (allowed: {}).", st.program, ALLOWED_PROGRAMS.join(", ")));
                        }
                    }
                    if !t.ops.is_empty() || !t.options.is_empty() {
                        errors.push(format!("{label}: a command tweak cannot also have ops or options."));
                    }
                    let state = match t.state {
                        Some(RawState { reg: Some(r), output: None }) => Some(StateCheck::Reg { hive: r.hive, key: r.key, name: r.name, value: r.value }),
                        Some(RawState { reg: None, output: Some(o) }) => {
                            if !program_ok(&o.program) || o.contains.trim().is_empty() {
                                errors.push(format!("{label}: the state check needs an allowed program and a non-empty \"contains\"."));
                            }
                            Some(StateCheck::Output { step: Step { program: o.program, args: o.args }, contains: o.contains })
                        }
                        _ => {
                            errors.push(format!("{label}: a command tweak needs a \"state\" with exactly one of \"reg\" or \"output\", so Astral can tell if it is on."));
                            None
                        }
                    };
                    let fingerprint = t.on.iter().map(|s| format!("{} {}", s.program.to_lowercase().trim_end_matches(".exe"), s.args.join(" ").to_lowercase())).collect::<Vec<_>>().join(" && ");
                    for arg in t.on.iter().flat_map(|step| &step.args) {
                        if let Some((_, why)) = HARMFUL_ARGS.iter().find(|(a, _)| arg.eq_ignore_ascii_case(a) && !(warned && WITH_WARNING.contains(a))) {
                            errors.push(format!("{label}: \"{arg}\" is not allowed: {why}."));
                        }
                    }
                    if !fingerprint.is_empty() {
                        if let Some(other) = cmd_owner.insert(fingerprint.clone(), t.id.clone()) {
                            errors.push(format!("Duplicate command \"{fingerprint}\": used by both \"{other}\" and \"{}\".", t.id));
                        }
                    }
                    match state {
                        Some(state) => Action::Command(CommandDef { on: t.on, off: t.off, state }),
                        None => Action::Planned,
                    }
                }
                "planned" => Action::Planned,
                other => {
                    errors.push(format!("{label}: unknown kind \"{other}\" (use registry, choice, service, tasks, command, power or planned)."));
                    Action::Planned
                }
            };

            for b in [t.min_build, t.max_build].into_iter().flatten() {
                if !(22000..=99999).contains(&b) {
                    errors.push(format!("{label}: build {b} is not a Windows 11 build (they start at 22000)."));
                }
            }
            if let (Some(a), Some(b)) = (t.min_build, t.max_build) {
                if a > b {
                    errors.push(format!("{label}: min_build {a} is higher than max_build {b}."));
                }
            }

            tweaks.push(TweakDef { id: t.id, title: t.title, sub: t.sub, category: t.category, advanced: t.advanced, requires: t.requires, note: t.note, tags: t.tags, min_build: t.min_build, max_build: t.max_build, needs: t.needs, gain: t.gain, helps: t.helps, risk: t.risk, action });
        }

        if errors.is_empty() {
            Ok(Catalogue { categories: raw.categories, tweaks })
        } else {
            Err(errors)
        }
    }

    pub fn find(&self, id: &str) -> Option<&TweakDef> {
        self.tweaks.iter().find(|t| t.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(extra: &str) -> String {
        format!(r#"{{ "categories": ["Privacy", "Gaming"], "tweaks": [ {extra} ] }}"#)
    }
    fn reg(id: &str, title: &str, name: &str) -> String {
        format!(
            r#"{{ "id": "{id}", "title": "{title}", "sub": "s", "category": "Privacy", "kind": "registry",
               "ops": [ {{ "hive": "HKLM", "key": "SOFTWARE\\Test", "name": "{name}", "value": {{ "dword": 0 }} }} ] }}"#
        )
    }
    fn errors(text: &str) -> String {
        Catalogue::parse(text).err().map(|e| e.join(" | ")).unwrap_or_default()
    }

    #[test]
    fn the_shipped_catalogue_is_valid_and_has_no_duplicates() {
        if let Err(e) = Catalogue::embedded() {
            panic!("tweaks.json has problems:\n{}", e.join("\n"));
        }
    }

    #[test]
    fn harmful_settings_are_rejected() {
        let nagle = r#"{ "id": "a", "title": "A", "sub": "s", "category": "Gaming", "kind": "registry", "ops": [ { "hive": "HKLM", "key": "SYSTEM\\CurrentControlSet\\Services\\Tcpip\\Parameters\\Interfaces\\{x}", "name": "TcpNoDelay", "value": { "dword": 1 } } ] }"#;
        assert!(errors(&one(nagle)).contains("is not allowed"));
        let defender = r#"{ "id": "a", "title": "A", "sub": "s", "category": "Gaming", "kind": "service", "services": [ { "name": "WinDefend", "start": "disabled", "default": "automatic" } ] }"#;
        assert!(errors(&one(defender)).contains("virus protection"));
        let clock = r#"{ "id": "a", "title": "A", "sub": "s", "category": "Gaming", "kind": "command", "on": [ {"program": "bcdedit", "args": ["/set", "UsePlatformClock", "true"]} ], "off": [ {"program": "bcdedit", "args": ["/deletevalue", "useplatformclock"]} ], "state": { "output": { "program": "bcdedit", "contains": "useplatformclock" } } }"#;
        assert!(errors(&one(clock)).contains("slower timer"));
        let mouse = r#"{ "id": "a", "title": "A", "sub": "s", "category": "Gaming", "kind": "registry", "ops": [ { "hive": "HKLM", "key": "SYSTEM\\CurrentControlSet\\Services\\mouclass\\Parameters", "name": "MouseDataQueueSize", "value": { "dword": 30 } } ] }"#;
        assert!(errors(&one(mouse)).contains("drop mouse movement"));
        let updates = r#"{ "id": "a", "title": "A", "sub": "s", "category": "Gaming", "kind": "registry", "ops": [ { "hive": "HKLM", "key": "SOFTWARE\\Policies\\Microsoft\\Windows\\WindowsUpdate\\AU", "name": "NoAutoUpdate", "value": { "dword": 1 } } ] }"#;
        assert!(errors(&one(updates)).contains("security updates"));
        let apic = r#"{ "id": "a", "title": "A", "sub": "s", "category": "Gaming", "kind": "command", "on": [ {"program": "bcdedit", "args": ["/set", "x2apicpolicy", "enable"]} ], "off": [ {"program": "bcdedit", "args": ["/deletevalue", "x2apicpolicy"]} ], "state": { "output": { "program": "bcdedit", "contains": "x2apicpolicy" } } }"#;
        assert!(errors(&one(apic)).contains("stop the PC from starting"));
    }

    #[test]
    fn a_warning_opens_some_doors_but_never_the_dangerous_ones() {
        let t = |key: &str, name: &str, risk: &str| format!(r#"{{ "categories": ["Experimental"], "tweaks": [ {{ "id": "a", "title": "A", "sub": "s", {risk} "category": "Experimental", "advanced": true, "kind": "registry", "ops": [ {{ "hive": "HKLM", "key": "{key}", "name": "{name}", "value": {{ "dword": 1 }} }} ] }} ] }}"#);
        let risk = r#""risk": "It can break.","#;
        let afd = r"SYSTEM\\CurrentControlSet\\Services\\AFD\\Parameters";
        assert_eq!(errors(&t(afd, "X", risk)), "");
        assert!(errors(&t(afd, "X", "")).contains("not allowed"));
        for (key, name) in [
            (r"SOFTWARE\\Policies\\Microsoft\\Windows Defender\\X", "Y"),
            (r"SOFTWARE\\Policies\\Microsoft\\Windows\\WindowsUpdate\\AU", "NoAutoUpdate"),
            (r"SYSTEM\\CurrentControlSet\\Services\\mpssvc", "Start"),
            (r"SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers", "DisableOverlays"),
            (r"SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers", "TdrLevel"),
            (r"SYSTEM\\CurrentControlSet\\Services\\vgk", "Start"),
        ] {
            assert!(errors(&t(key, name, risk)).contains("not allowed"), "{name}");
        }
        for p in WITH_WARNING {
            assert!(HARMFUL_TARGETS.iter().any(|(h, _)| h == p) || HARMFUL_ARGS.iter().any(|(h, _)| h == p), "{p}");
        }
    }

    /// Hidden driver values must never land on another maker's card.
    #[test]
    fn driver_values_only_reach_cards_from_that_maker() {
        use crate::testutil::*;
        let cat = Catalogue::embedded().unwrap();
        let ops = |id: &str| match &cat.find(id).unwrap().action { Action::Registry(o) => o.clone(), _ => unreachable!() };
        let mut r = MemReg::default();
        let class = "SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}\\";
        for (n, id) in [("0000", "PCI\\VEN_1002&DEV_1638"), ("0001", "PCI\\VEN_10DE&DEV_2786"), ("0002", "ROOT\\BasicDisplay")] {
            r.put(Hive::Hklm, &format!("{class}{n}"), "MatchingDeviceId", RawVal::Str(id.into()));
        }
        let keys = |id: &str| on_this_pc(&r, &ops(id)).iter().map(|o| o.key[class.len()..].split('\\').next().unwrap().to_string()).collect::<BTreeSet<_>>();
        assert_eq!(keys("exp-nvidia-hidden"), ["0001".to_string()].into());
        assert_eq!(keys("exp-nvidia-power"), ["0001".to_string()].into());
        assert_eq!(keys("exp-amd-driver"), ["0000".to_string()].into());
        assert_eq!(keys("exp-amd-latency"), ["0000".to_string()].into());
    }

    /// Tweaks that take a feature away or lower security must be "advanced", because "Review safe tweaks" picks every tweak that is not.
    #[test]
    fn risky_tweaks_are_never_offered_as_safe() {
        let cat = Catalogue::embedded().unwrap();
        for id in ["memory-integrity", "location", "notifications", "sticky-keys", "background-apps", "web-search", "driver-updates", "multiplane-overlay", "online-speech"] {
            assert!(cat.find(id).unwrap_or_else(|| panic!("{id} is missing")).advanced, "{id} must be advanced");
        }
    }

    #[test]
    fn only_real_network_cards_with_the_setting_are_changed() {
        let mut r = crate::testutil::MemReg::default();
        let cat = Catalogue::embedded().unwrap();
        let ops = |id: &str| match &cat.find(id).unwrap().action { Action::Registry(o) => o.clone(), _ => panic!() };
        let class = ops("network-awake")[0].key.replace(NETWORK, "");
        for (card, kind, eee) in [("0001", 0x84, Some(RawVal::Str("1".into()))), ("0002", 0x9, Some(RawVal::Str("1".into()))), ("0003", 0x84, Some(RawVal::Dword(1))), ("0004", 0x84, None)] {
            r.put(Hive::Hklm, &format!("{class}{card}"), "Characteristics", RawVal::Dword(kind));
            if let Some(v) = eee {
                r.put(Hive::Hklm, &format!("{class}{card}"), "*EEE", v);
            }
        }
        r.put(Hive::Hklm, &format!("{class}Properties"), "Characteristics", RawVal::Dword(4));
        let got = on_this_pc(&r, &ops("network-awake"));
        let cards = |n: &str| got.iter().filter(|o| o.name == n).map(|o| o.key[class.len()..].to_string()).collect::<Vec<_>>();
        assert_eq!(cards("PnPCapabilities"), ["0001", "0003", "0004"]);
        assert_eq!(cards("*EEE"), ["0001"], "not where it is missing or a number");
        assert!(on_this_pc(&r, &ops("network-interrupts")).is_empty());
        // Other tweaks are untouched by this.
        assert_eq!(on_this_pc(&r, &ops("telemetry")).len(), ops("telemetry").len());
    }

    #[test]
    fn devices_are_found_by_their_class() {
        let mut r = crate::testutil::MemReg::default();
        let cat = Catalogue::embedded().unwrap();
        let ops = |id: &str| match &cat.find(id).unwrap().action { Action::Registry(o) => o.clone(), _ => panic!() };
        assert!(on_this_pc(&r, &ops("exp-message-interrupts")).is_empty() && on_this_pc(&r, &ops("exp-interrupt-priority")).is_empty());
        let pci = "SYSTEM\\CurrentControlSet\\Enum\\PCI";
        for (d, class, msi) in [("VEN_10DE\\1", "{4D36E968-E325-11CE-BFC1-08002BE10318}", Some(0)), ("VEN_8086\\2", "{4d36e972-e325-11ce-bfc1-08002be10318}", None), ("VEN_8086\\3", "{36fc9e60-c465-11cf-8056-444553540000}", Some(0))] {
            r.put(Hive::Hklm, &format!("{pci}\\{d}"), "ClassGUID", RawVal::Str(class.into()));
            if let Some(m) = msi {
                r.put(Hive::Hklm, &format!("{pci}\\{d}\\Device Parameters\\Interrupt Management\\MessageSignaledInterruptProperties"), "MSISupported", RawVal::Dword(m));
            }
        }
        let keys = |id: &str| on_this_pc(&r, &ops(id)).iter().map(|o| o.key[pci.len() + 1..].to_uppercase().split("\\DEVICE P").next().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(keys("exp-message-interrupts"), ["VEN_10DE\\1"], "only where the value is, and never a USB controller");
        assert_eq!(keys("exp-interrupt-priority"), ["VEN_10DE\\1", "VEN_8086\\2"]);
    }

    #[test]
    fn a_measured_gain_is_listed_under_most_fps() {
        for t in &Catalogue::embedded().unwrap().tweaks {
            assert!(t.gain.is_none() || t.helps.is_some(), "{}", t.id);
        }
    }

    #[test]
    fn every_game_windows_noticed_gets_the_fast_graphics_card() {
        let mut r = crate::testutil::MemReg::default();
        let cat = Catalogue::embedded().unwrap();
        let Action::Registry(ops) = &cat.find("game-graphics-card").unwrap().action else { panic!() };
        assert!(on_this_pc(&r, ops).is_empty());
        for (id, path) in [("a", "D:\\Riot\\VALORANT-Win64-Shipping.exe"), ("b", "d:\\riot\\valorant-win64-shipping.exe"), ("c", "Store.App_1234"), ("d", "C:\\Games\\cs2.exe")] {
            r.put(Hive::Hkcu, &format!("{NOTICED}\\{id}"), "MatchedExeFullPath", RawVal::Str(path.into()));
        }
        let names: Vec<_> = on_this_pc(&r, ops).into_iter().map(|o| o.name).collect();
        assert_eq!(names, ["D:\\Riot\\VALORANT-Win64-Shipping.exe", "C:\\Games\\cs2.exe"]);
    }

    #[test]
    fn only_graphics_cards_with_the_setting_are_changed() {
        let mut r = crate::testutil::MemReg::default();
        let cat = Catalogue::embedded().unwrap();
        let Action::Registry(ops) = &cat.find("amd-shader-cache").unwrap().action else { panic!() };
        assert!(on_this_pc(&r, ops).is_empty());
        let class = ops[0].key.split_once(GRAPHICS).unwrap().0;
        r.put(Hive::Hklm, &format!("{class}0000"), "DriverDesc", RawVal::Str("NVIDIA".into()));
        r.put(Hive::Hklm, &format!("{class}0001\\UMD"), "ShaderCache", RawVal::Binary(vec![0x31, 0]));
        let got = on_this_pc(&r, ops);
        assert_eq!(got.iter().map(|o| o.key[class.len()..].to_string()).collect::<Vec<_>>(), ["0001\\UMD"]);
        assert_eq!(got[0].value, RawVal::Binary(vec![0x32, 0]));
    }

    #[test]
    fn a_clean_catalogue_passes() {
        assert!(Catalogue::parse(&one(&format!("{}, {}", reg("a", "Alpha", "A"), reg("b", "Beta", "B")))).is_ok());
    }

    #[test]
    fn duplicate_ids_are_rejected() {
        let e = errors(&one(&format!("{}, {}", reg("same", "Alpha", "A"), reg("same", "Beta", "B"))));
        assert!(e.contains("Duplicate id"), "{e}");
    }

    #[test]
    fn duplicate_titles_are_rejected_even_with_different_spelling() {
        let e = errors(&one(&format!("{}, {}", reg("a", "Disable Telemetry", "A"), reg("b", "disable  telemetry!", "B"))));
        assert!(e.contains("Duplicate title"), "{e}");
    }

    #[test]
    fn the_same_registry_value_in_two_tweaks_is_rejected() {
        let e = errors(&one(&format!("{}, {}", reg("a", "Alpha", "Same"), reg("b", "Beta", "same"))));
        assert!(e.contains("Duplicate target"), "{e}");
    }

    #[test]
    fn the_same_value_twice_inside_one_tweak_is_rejected() {
        let t = r#"{ "id": "a", "title": "Alpha", "sub": "s", "category": "Privacy", "kind": "registry", "ops": [
            { "hive": "HKCU", "key": "K", "name": "N", "value": { "dword": 0 } },
            { "hive": "HKCU", "key": "K", "name": "N", "value": { "dword": 1 } } ] }"#;
        assert!(errors(&one(t)).contains("twice"));
    }

    #[test]
    fn options_of_one_choice_may_share_a_value() {
        let t = r#"{ "id": "c", "title": "Pick", "sub": "s", "category": "Gaming", "kind": "choice", "options": [
            { "id": "x", "label": "X", "ops": [ { "hive": "HKCU", "key": "K", "name": "N", "value": { "dword": 0 } } ] },
            { "id": "y", "label": "Y", "ops": [ { "hive": "HKCU", "key": "K", "name": "N", "value": { "dword": 1 } } ] } ] }"#;
        assert!(Catalogue::parse(&one(t)).is_ok());
    }

    #[test]
    fn a_choice_cannot_share_a_value_with_another_tweak() {
        let t = r#"{ "id": "c", "title": "Pick", "sub": "s", "category": "Gaming", "kind": "choice", "options": [
            { "id": "x", "label": "X", "ops": [ { "hive": "HKCU", "key": "K", "name": "N", "value": { "dword": 0 } } ] },
            { "id": "y", "label": "Y", "ops": [ { "hive": "HKCU", "key": "K", "name": "N", "value": { "dword": 1 } } ] } ] }"#;
        let other = r#"{ "id": "o", "title": "Other", "sub": "s", "category": "Privacy", "kind": "registry", "ops": [
            { "hive": "HKCU", "key": "k", "name": "n", "value": { "dword": 5 } } ] }"#;
        assert!(errors(&one(&format!("{t}, {other}"))).contains("Duplicate target"));
    }

    #[test]
    fn duplicate_option_ids_and_labels_are_rejected() {
        let t = r#"{ "id": "c", "title": "Pick", "sub": "s", "category": "Gaming", "kind": "choice", "options": [
            { "id": "x", "label": "Same", "ops": [ { "hive": "HKCU", "key": "K", "name": "N", "value": { "dword": 0 } } ] },
            { "id": "x", "label": "same", "ops": [ { "hive": "HKCU", "key": "K", "name": "N", "value": { "dword": 1 } } ] } ] }"#;
        let e = errors(&one(t));
        assert!(e.contains("duplicate option id") && e.contains("duplicate option label"), "{e}");
    }

    #[test]
    fn two_power_plan_tweaks_are_rejected() {
        let p = |id: &str, title: &str| format!(r#"{{ "id": "{id}", "title": "{title}", "sub": "s", "category": "Gaming", "kind": "power" }}"#);
        assert!(errors(&one(&format!("{}, {}", p("p1", "Plan one"), p("p2", "Plan two")))).contains("Duplicate power plan"));
    }

    #[test]
    fn unknown_category_kind_and_fields_are_rejected() {
        let bad_cat = r#"{ "id": "a", "title": "A", "sub": "s", "category": "Nope", "kind": "planned" }"#;
        assert!(errors(&one(bad_cat)).contains("unknown category"));
        let bad_kind = r#"{ "id": "a", "title": "A", "sub": "s", "category": "Gaming", "kind": "magic" }"#;
        assert!(errors(&one(bad_kind)).contains("unknown kind"));
        let typo = r#"{ "id": "a", "title": "A", "sub": "s", "category": "Gaming", "kind": "planned", "advnced": true }"#;
        assert!(errors(&one(typo)).contains("advnced"));
    }

    #[test]
    fn duplicate_categories_are_rejected() {
        assert!(errors(r#"{ "categories": ["Gaming", "gaming"], "tweaks": [] }"#).contains("Duplicate category"));
    }

    #[test]
    fn binary_values_use_hex_text() {
        let v: RawVal = serde_json::from_str(r#"{ "binary": "90 12 03 80" }"#).unwrap();
        assert_eq!(v, RawVal::Binary(vec![0x90, 0x12, 0x03, 0x80]));
        let back = serde_json::to_string(&v).unwrap();
        assert_eq!(serde_json::from_str::<RawVal>(&back).unwrap(), v);
    }

    #[test]
    fn journals_from_version_one_still_load() {
        let v: RawVal = serde_json::from_str(r#"{ "Dword": 1 }"#).unwrap();
        assert_eq!(v, RawVal::Dword(1));
        let h: Hive = serde_json::from_str(r#""Hkcu""#).unwrap();
        assert_eq!(h, Hive::Hkcu);
    }

    fn svc(id: &str, title: &str, names: &[&str]) -> String {
        let list: Vec<String> = names.iter().map(|n| format!(r#"{{ "name": "{n}", "start": "disabled", "default": "manual" }}"#)).collect();
        format!(r#"{{ "id": "{id}", "title": "{title}", "sub": "s", "category": "Privacy", "kind": "service", "services": [ {} ] }}"#, list.join(","))
    }
    fn tasks(id: &str, title: &str, paths: &[&str]) -> String {
        let list: Vec<String> = paths.iter().map(|p| format!("\"{}\"", p.replace('\\', "\\\\"))).collect();
        format!(r#"{{ "id": "{id}", "title": "{title}", "sub": "s", "category": "Privacy", "kind": "tasks", "tasks": [ {} ] }}"#, list.join(","))
    }
    fn cmd(id: &str, title: &str, on: &str, off: &str, extra: &str) -> String {
        format!(
            r#"{{ "id": "{id}", "title": "{title}", "sub": "s", "category": "Privacy", "kind": "command",
               "on": [ {on} ], "off": [ {off} ],
               "state": {{ "reg": {{ "hive": "HKLM", "key": "SOFTWARE\\X", "name": "{id}", "value": {{ "dword": 1 }} }} }} {extra} }}"#
        )
    }
    const POWER_ON: &str = r#"{ "program": "powercfg", "args": ["/hibernate", "off"] }"#;
    const POWER_OFF: &str = r#"{ "program": "powercfg", "args": ["/hibernate", "on"] }"#;

    #[test]
    fn valid_service_task_and_command_tweaks_parse() {
        let text = one(&[svc("a", "A", &["Fax"]), tasks("b", "B", &["\\Microsoft\\Windows\\X\\Y"]), cmd("c", "C", POWER_ON, POWER_OFF, "")].join(","));
        let c = Catalogue::parse(&text).unwrap();
        assert_eq!(c.tweaks.len(), 3);
        assert!(matches!(c.tweaks[0].action, Action::Service(_)));
    }

    #[test]
    fn same_service_in_two_tweaks_is_a_duplicate() {
        let e = errors(&one(&[svc("a", "A", &["Fax"]), svc("b", "B", &["fax"])].join(",")));
        assert!(e.contains("Duplicate target"), "{e}");
    }

    #[test]
    fn same_service_twice_in_one_tweak_is_an_error() {
        assert!(errors(&one(&svc("a", "A", &["Fax", "Fax"]))).contains("twice"));
    }

    #[test]
    fn service_that_is_a_registry_tweak_target_too_is_a_duplicate() {
        let r = r#"{ "id": "r", "title": "R", "sub": "s", "category": "Privacy", "kind": "registry",
              "ops": [ { "hive": "HKLM", "key": "SYSTEM\\CurrentControlSet\\Services\\Fax", "name": "Start", "value": { "dword": 4 } } ] }"#;
        assert!(errors(&one(&[svc("a", "A", &["Fax"]), r.to_string()].join(","))).contains("Duplicate target"));
    }

    #[test]
    fn bad_service_definitions_are_rejected() {
        assert!(errors(&one(&svc("a", "A", &["bad name"]))).contains("may only use"));
        let same = r#"{ "id": "a", "title": "A", "sub": "s", "category": "Privacy", "kind": "service", "services": [ { "name": "X", "start": "manual", "default": "manual" } ] }"#;
        assert!(errors(&one(same)).contains("already is"));
        let odd = r#"{ "id": "a", "title": "A", "sub": "s", "category": "Privacy", "kind": "service", "services": [ { "name": "X", "start": "sometimes", "default": "manual" } ] }"#;
        assert!(errors(&one(odd)).contains("automatic, manual or disabled"));
    }

    #[test]
    fn same_task_in_two_tweaks_is_a_duplicate_ignoring_case() {
        let e = errors(&one(&[tasks("a", "A", &["\\M\\W\\Task"]), tasks("b", "B", &["\\m\\w\\TASK"])].join(",")));
        assert!(e.contains("Duplicate task"), "{e}");
    }

    #[test]
    fn task_paths_must_be_plain_full_paths() {
        for bad in ["Relative\\Task", "\\Folder\\", "\\A\\B'; calc; '", "\\A\\$x"] {
            assert!(errors(&one(&tasks("a", "A", &[bad]))).contains("full path"), "{bad}");
        }
    }

    #[test]
    fn same_command_in_two_tweaks_is_a_duplicate() {
        let e = errors(&one(&[cmd("a", "A", POWER_ON, POWER_OFF, ""), cmd("b", "B", POWER_ON, POWER_OFF, "")].join(",")));
        assert!(e.contains("Duplicate command"), "{e}");
    }

    #[test]
    fn commands_need_a_way_back_and_an_allowed_program() {
        assert!(errors(&one(&cmd("a", "A", POWER_ON, "", ""))).contains("way back"));
        let shell = r#"{ "program": "cmd", "args": ["/c", "del", "x"] }"#;
        assert!(errors(&one(&cmd("a", "A", shell, POWER_OFF, ""))).contains("not allowed"));
        let ps = r#"{ "program": "powershell", "args": ["-c", "x"] }"#;
        assert!(errors(&one(&cmd("a", "A", POWER_ON, ps, ""))).contains("not allowed"));
        let reg = r#"{ "program": "reg.exe", "args": ["delete", "HKLM"] }"#;
        assert!(errors(&one(&cmd("a", "A", reg, POWER_OFF, ""))).contains("not allowed"));
    }

    #[test]
    fn command_needs_exactly_one_state_check() {
        let none = r#"{ "id": "a", "title": "A", "sub": "s", "category": "Privacy", "kind": "command", "on": [ {"program": "powercfg"} ], "off": [ {"program": "powercfg"} ] }"#;
        assert!(errors(&one(none)).contains("state"));
    }

    #[test]
    fn build_limits_are_checked() {
        let base = |extra: &str| format!(r#"{{ "id": "a", "title": "A", "sub": "s", "category": "Privacy", "kind": "planned" {extra} }}"#);
        assert!(Catalogue::parse(&one(&base(r#", "min_build": 26100, "max_build": 26200"#))).is_ok());
        assert!(errors(&one(&base(r#", "min_build": 19045"#))).contains("not a Windows 11 build"));
        assert!(errors(&one(&base(r#", "min_build": 26200, "max_build": 26100"#))).contains("higher than"));
    }

    #[test]
    fn unknown_fields_in_new_kinds_are_rejected() {
        let typo = r#"{ "id": "a", "title": "A", "sub": "s", "category": "Privacy", "kind": "service", "services": [ { "name": "X", "start": "disabled", "default": "manual", "stat": 1 } ] }"#;
        assert!(errors(&one(typo)).contains("unknown field"));
    }

    #[test]
    fn service_helpers_round_trip() {
        let defs = [ServiceDef { name: "Fax".into(), start: 4, default: 3 }];
        let op = &service_ops(&defs)[0];
        assert_eq!(service_of(op.hive, &op.key, &op.name), Some("Fax".to_string()));
        assert_eq!(service_of(Hive::Hklm, "SYSTEM\\CurrentControlSet\\Services\\Fax\\Parameters", "Start"), None);
        assert_eq!(service_of(Hive::Hkcu, &op.key, "Start"), None);
    }
}
