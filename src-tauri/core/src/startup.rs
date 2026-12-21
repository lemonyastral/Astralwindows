//! Startup apps: what starts with Windows, and a way to switch each one off and on again.
//!
//! Windows keeps the on/off choice in `StartupApproved`, the same place Task Manager uses, so nothing is deleted:
//! the Run entry stays where it is and switching back on is always possible.

use crate::junk::EnvFn;
use crate::types::{Hive, RawVal, Registry};
use serde::Serialize;
use std::fs;

const APPROVED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved";

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct StartupItem {
    /// `source|name`. Rebuilt on every scan so the interface can only name things that were found.
    pub id: String,
    pub name: String,
    /// The command line, or the shortcut path for the Startup folder.
    pub command: String,
    pub source: String,
    pub enabled: bool,
    /// Where Windows stores the on/off choice: hive, key and value name.
    #[serde(skip)]
    pub targets: Vec<(Hive, String, String)>,
}

struct RunSource {
    id: &'static str,
    label: &'static str,
    hive: Hive,
    key: &'static str,
    approved: &'static str,
    approved_hives: &'static [Hive],
}

const RUN_SOURCES: &[RunSource] = &[
    RunSource { id: "run-user", label: "Your apps", hive: Hive::Hkcu, key: "Software\\Microsoft\\Windows\\CurrentVersion\\Run", approved: "Run", approved_hives: &[Hive::Hkcu] },
    RunSource { id: "run-all", label: "All users", hive: Hive::Hklm, key: "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run", approved: "Run", approved_hives: &[Hive::Hkcu, Hive::Hklm] },
    RunSource { id: "run-all32", label: "All users (32-bit)", hive: Hive::Hklm, key: "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run", approved: "Run32", approved_hives: &[Hive::Hkcu, Hive::Hklm] },
];

/// The 12 bytes Windows writes: first byte 2 for enabled, 3 for disabled, then the time it was disabled.
pub fn approved_bytes(enabled: bool, filetime: u64) -> Vec<u8> {
    let mut v = vec![if enabled { 2 } else { 3 }, 0, 0, 0];
    v.extend_from_slice(&(if enabled { 0 } else { filetime }).to_le_bytes());
    v
}

/// Windows treats an odd first byte (3, 7) as disabled. A missing value means enabled.
pub fn is_disabled(value: &Option<RawVal>) -> bool {
    matches!(value, Some(RawVal::Binary(b)) if b.first().map(|x| x & 1 == 1).unwrap_or(false))
}

/// Seconds since 1601, in 100 ns steps, as Windows stores times.
pub fn filetime_now() -> u64 {
    let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    (unix + 11_644_473_600) * 10_000_000
}

fn text(v: &RawVal) -> Option<&str> {
    match v {
        RawVal::Str(s) | RawVal::ExpandStr(s) => Some(s),
        _ => None,
    }
}

pub fn scan(reg: &dyn Registry, env: EnvFn) -> Result<Vec<StartupItem>, String> {
    let mut out = Vec::new();
    let enabled_of = |targets: &[(Hive, String, String)]| -> Result<bool, String> {
        for (h, k, n) in targets {
            if is_disabled(&reg.read(*h, k, n)?) {
                return Ok(false);
            }
        }
        Ok(true)
    };

    for src in RUN_SOURCES {
        for (name, value) in reg.list_values(src.hive, src.key)? {
            let Some(command) = value.as_ref().and_then(text) else { continue };
            let targets: Vec<_> = src.approved_hives.iter().map(|h| (*h, format!("{APPROVED}\\{}", src.approved), name.clone())).collect();
            out.push(StartupItem { id: format!("{}|{name}", src.id), name, command: command.to_string(), source: src.label.to_string(), enabled: enabled_of(&targets)?, targets });
        }
    }

    // Shortcuts in the Startup folders.
    for (id, label, var, rest, hives) in [
        ("folder-user", "Startup folder", "APPDATA", "Microsoft\\Windows\\Start Menu\\Programs\\Startup", &[Hive::Hkcu][..]),
        ("folder-all", "Startup folder (all users)", "ProgramData", "Microsoft\\Windows\\Start Menu\\Programs\\StartUp", &[Hive::Hkcu, Hive::Hklm][..]),
    ] {
        let Some(base) = env(var).filter(|b| !b.trim().is_empty()) else { continue };
        let dir = std::path::Path::new(&base).join(rest.replace('\\', std::path::MAIN_SEPARATOR_STR));
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        let mut files: Vec<_> = rd.flatten().filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false)).collect();
        files.sort_by_key(|e| e.file_name());
        for e in files {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let targets: Vec<_> = hives.iter().map(|h| (*h, format!("{APPROVED}\\StartupFolder"), name.clone())).collect();
            out.push(StartupItem { id: format!("{id}|{name}"), name: name.clone(), command: e.path().to_string_lossy().into_owned(), source: label.to_string(), enabled: enabled_of(&targets)?, targets });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Engine;
    use crate::testutil::{MemReg, NoShell};
    use crate::tweaks::Catalogue;

    const RUN_USER: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const RUN_ALL: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run";
    const APPROVED_RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";

    fn no_env(_: &str) -> Option<String> {
        None
    }

    fn engine(name: &str, reg: MemReg) -> Engine<MemReg, NoShell> {
        let path = std::env::temp_dir().join(format!("astral-startup-{name}-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        Engine::new(reg, NoShell, path, Catalogue::parse(r#"{ "categories": ["A"], "tweaks": [] }"#).unwrap())
    }

    fn sample() -> MemReg {
        let mut r = MemReg::default();
        r.put(Hive::Hkcu, RUN_USER, "Spotify", RawVal::Str("\"C:\\Users\\a\\Spotify.exe\" --minimized".into()));
        r.put(Hive::Hkcu, RUN_USER, "Discord", RawVal::ExpandStr("%LOCALAPPDATA%\\Discord\\Update.exe".into()));
        r.put(Hive::Hklm, RUN_ALL, "Realtek", RawVal::Str("C:\\Windows\\rtk.exe".into()));
        r.put(Hive::Hkcu, RUN_USER, "Junk", RawVal::Dword(1));
        r
    }

    #[test]
    fn approved_bytes_and_detection() {
        assert_eq!(approved_bytes(true, 123), vec![2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let off = approved_bytes(false, 0x0102030405060708);
        assert_eq!(off[0], 3);
        assert_eq!(off.len(), 12);
        assert_eq!(&off[4..], &0x0102030405060708u64.to_le_bytes());
        assert!(is_disabled(&Some(RawVal::Binary(vec![3, 0, 0, 0]))));
        assert!(is_disabled(&Some(RawVal::Binary(vec![7, 0, 0, 0]))));
        assert!(!is_disabled(&Some(RawVal::Binary(vec![2, 0, 0, 0]))));
        assert!(!is_disabled(&Some(RawVal::Binary(vec![6, 0, 0, 0]))));
        assert!(!is_disabled(&None));
        assert!(!is_disabled(&Some(RawVal::Dword(3))), "only the binary form counts");
    }

    #[test]
    fn scan_lists_text_entries_with_their_state() {
        let mut reg = sample();
        reg.put(Hive::Hkcu, APPROVED_RUN, "Discord", RawVal::Binary(approved_bytes(false, 1)));
        let items = scan(&reg, &no_env).unwrap();
        assert_eq!(items.len(), 3, "the DWORD value is not a startup command");
        let get = |n: &str| items.iter().find(|i| i.name.eq_ignore_ascii_case(n)).unwrap();
        assert!(get("spotify").enabled);
        assert!(!get("discord").enabled);
        assert_eq!(get("realtek").source, "All users");
        assert_eq!(get("realtek").targets.len(), 2, "all-users entries are approved per user and per machine");
    }

    #[test]
    fn startup_folder_shortcuts_are_listed() {
        let root = std::env::temp_dir().join(format!("astral-startfolder-{}", std::process::id()));
        let dir = root.join("Microsoft/Windows/Start Menu/Programs/Startup");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Tool.lnk"), "x").unwrap();
        std::fs::write(dir.join("desktop.ini"), "x").unwrap();
        let base = root.to_string_lossy().into_owned();
        let env = move |n: &str| (n == "APPDATA").then(|| base.clone());
        let items = scan(&MemReg::default(), &env).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "Tool.lnk");
        assert_eq!(items[0].id, "folder-user|Tool.lnk");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn disable_and_enable_change_only_the_approved_state() {
        let mut e = engine("toggle", sample());
        let before = scan_ids(&e);
        e.startup_set(&no_env, "run-user|Spotify", false).unwrap();
        let items = e.startup_list(&no_env).unwrap();
        assert!(!items.iter().find(|i| i.name == "Spotify").unwrap().enabled);
        assert!(items.iter().find(|i| i.name == "Discord").unwrap().enabled);
        assert_eq!(scan_ids(&e), before, "the Run entry itself must stay where it is");
        e.startup_set(&no_env, "run-user|Spotify", true).unwrap();
        assert!(e.startup_list(&no_env).unwrap().iter().all(|i| i.enabled));
    }

    fn scan_ids(e: &Engine<MemReg, NoShell>) -> Vec<String> {
        e.startup_list(&no_env).unwrap().into_iter().map(|i| i.id).collect()
    }

    #[test]
    fn all_users_entry_is_disabled_in_both_places() {
        let mut e = engine("all", sample());
        e.startup_set(&no_env, "run-all|Realtek", false).unwrap();
        assert!(!e.startup_list(&no_env).unwrap().iter().find(|i| i.name == "Realtek").unwrap().enabled);
        e.startup_set(&no_env, "run-all|Realtek", true).unwrap();
        assert!(e.startup_list(&no_env).unwrap().iter().find(|i| i.name == "Realtek").unwrap().enabled, "enabling must clear the machine-wide switch as well");
    }

    #[test]
    fn undo_all_puts_startup_state_back_exactly() {
        let mut reg = sample();
        // Discord was already switched off by the user before Astral.
        reg.put(Hive::Hkcu, APPROVED_RUN, "Discord", RawVal::Binary(approved_bytes(false, 99)));
        let mut e = engine("undo", reg);
        e.startup_set(&no_env, "run-user|Spotify", false).unwrap();
        e.startup_set(&no_env, "run-user|Discord", true).unwrap();
        e.startup_set(&no_env, "run-all|Realtek", false).unwrap();
        let undone = e.revert_all().unwrap();
        assert_eq!(undone.len(), 3);
        let items = e.startup_list(&no_env).unwrap();
        assert!(items.iter().find(|i| i.name == "Spotify").unwrap().enabled);
        assert!(!items.iter().find(|i| i.name == "Discord").unwrap().enabled, "it was off before Astral, so it is off again");
        assert!(items.iter().find(|i| i.name == "Realtek").unwrap().enabled);
    }

    #[test]
    fn ids_that_the_scan_did_not_produce_are_refused() {
        let mut e = engine("bad", sample());
        assert!(e.startup_set(&no_env, "run-user|DoesNotExist", false).is_err());
        assert!(e.startup_set(&no_env, "../../evil", false).is_err());
    }
}
