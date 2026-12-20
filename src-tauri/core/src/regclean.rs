//! Registry cleaner. Finds entries that point to files that no longer exist.
//!
//! Registry cleaners rarely speed a PC up, and careless ones break things, so this one is deliberately cautious:
//! - it only looks at a short list of well-understood places;
//! - an entry is only reported when its file is missing AND the drive it points to is present;
//! - anything it cannot restore exactly is left alone;
//! - everything it removes is first written to a backup file, and one click restores it.

use crate::junk::{expand_vars, EnvFn};
use crate::types::{Hive, RawVal, Registry};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub struct Check {
    pub id: &'static str,
    pub title: &'static str,
    pub sub: &'static str,
}

pub const CHECKS: &[Check] = &[
    Check { id: "app-paths", title: "Missing program shortcuts", sub: "App Paths entries whose program was deleted" },
    Check { id: "shared-dlls", title: "Missing shared files", sub: "Shared file counters for files that are gone" },
    Check { id: "mui-cache", title: "Old program names", sub: "Cached names of programs that no longer exist" },
    Check { id: "startup", title: "Startup entries for missing programs", sub: "Programs set to start with Windows that are gone" },
    Check { id: "uninstall", title: "Broken uninstall entries", sub: "Entries in Apps and features whose uninstaller is gone" },
];

const CV: &str = "Software\\Microsoft\\Windows\\CurrentVersion";
const CV_WOW: &str = "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion";
const MUI: &str = "Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\Shell\\MuiCache";

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct RegIssue {
    /// Stable text id, rebuilt on every scan, so the interface can never name something Astral did not find.
    pub id: String,
    pub check: String,
    pub hive: Hive,
    pub key: String,
    /// `None` means the whole key.
    pub value: Option<String>,
    /// What the entry points to, which is missing.
    pub missing: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct BackupItem {
    hive: Hive,
    key: String,
    /// `None` means the whole key was removed and `values` holds all of its values.
    value: Option<String>,
    values: Vec<(String, RawVal)>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct Backup {
    created: u64,
    items: Vec<BackupItem>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct BackupInfo {
    pub file: String,
    pub created: u64,
    pub items: usize,
}

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct RegCleanReport {
    pub removed: usize,
    pub backup_file: Option<String>,
}

/// Pulls the program path out of a command line such as `"C:\\Apps\\x.exe" --flag`.
/// Returns `None` when the text is not clearly a path to an .exe, in which case the entry is left alone.
pub fn extract_exe(command: &str) -> Option<String> {
    let t = command.trim();
    let path = if let Some(rest) = t.strip_prefix('"') {
        rest[..rest.find('"')?].to_string()
    } else {
        let lower = t.to_lowercase();
        let end = lower.find(".exe")? + 4;
        t[..end].to_string()
    };
    let path = path.trim().to_string();
    path.to_lowercase().ends_with(".exe").then_some(path)
}

fn drive_root(path: &str) -> Option<String> {
    let b = path.as_bytes();
    (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')).then(|| path[..3].to_string())
}

pub struct RegCleaner<'a> {
    pub env: EnvFn<'a>,
    pub exists: &'a dyn Fn(&str) -> bool,
    pub backup_dir: PathBuf,
    pub now_secs: u64,
}

fn text(v: &RawVal) -> Option<&str> {
    match v {
        RawVal::Str(s) | RawVal::ExpandStr(s) => Some(s),
        _ => None,
    }
}

impl<'a> RegCleaner<'a> {
    /// Files inside the Windows folder belong to Windows. 32-bit entries there also point at SysWOW64 through
    /// file system redirection, so a "missing" file is often not missing at all. Never touch these.
    fn in_windows_dir(&self, full: &str) -> bool {
        let windir = (self.env)("SystemRoot").or_else(|| (self.env)("WINDIR")).unwrap_or_else(|| "C:\\Windows".to_string());
        let windir = windir.trim_end_matches(['\\', '/']).to_lowercase();
        full.to_lowercase().replace('/', "\\").starts_with(&format!("{windir}\\"))
    }

    /// `Some(path)` only when the file is certainly gone: absolute, outside Windows' own folder,
    /// on a drive that is present, and not found.
    fn missing_path(&self, path: &str) -> Option<String> {
        let full = expand_vars(path, self.env)?;
        let root = drive_root(&full)?;
        if self.in_windows_dir(&full) || !(self.exists)(&root) || (self.exists)(&full) {
            return None;
        }
        Some(full)
    }

    fn missing(&self, command: &str) -> Option<String> {
        self.missing_path(&extract_exe(command)?)
    }

    fn issue(check: &str, hive: Hive, key: &str, value: Option<&str>, missing: String) -> RegIssue {
        RegIssue { id: format!("{check}|{}|{key}|{}", hive.short(), value.unwrap_or("")), check: check.into(), hive, key: key.into(), value: value.map(str::to_string), missing }
    }

    pub fn scan(&self, reg: &dyn Registry) -> Result<Vec<RegIssue>, String> {
        let mut out = Vec::new();

        // App Paths: the whole key goes when its program is missing.
        for (hive, base) in [(Hive::Hklm, format!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths")), (Hive::Hklm, format!("{CV_WOW}\\App Paths")), (Hive::Hkcu, format!("{CV}\\App Paths"))] {
            for sub in reg.list_subkeys(hive, &base)? {
                let key = format!("{base}\\{sub}");
                if !reg.list_subkeys(hive, &key)?.is_empty() {
                    continue;
                }
                let vals = reg.list_values(hive, &key)?;
                if vals.iter().any(|(_, v)| v.is_none()) {
                    continue;
                }
                let default = vals.iter().find(|(n, _)| n.is_empty()).and_then(|(_, v)| v.as_ref()).and_then(text);
                if let Some(m) = default.and_then(|d| self.missing(d)) {
                    out.push(Self::issue("app-paths", hive, &key, None, m));
                }
            }
        }

        // Shared DLL counters: the value name is the file.
        for base in ["SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\SharedDLLs", &format!("{CV_WOW}\\SharedDLLs")] {
            for (name, _) in reg.list_values(Hive::Hklm, base)? {
                let lower = name.to_lowercase();
                if !(lower.ends_with(".dll") || lower.ends_with(".ocx") || lower.ends_with(".exe")) {
                    continue;
                }
                if let Some(full) = self.missing_path(&name) {
                    out.push(Self::issue("shared-dlls", Hive::Hklm, base, Some(&name), full));
                }
            }
        }

        // MUI cache: names look like `C:\\path\\app.exe.FriendlyAppName`.
        for (name, _) in reg.list_values(Hive::Hkcu, MUI)? {
            if let Some(m) = self.missing(&name) {
                out.push(Self::issue("mui-cache", Hive::Hkcu, MUI, Some(&name), m));
            }
        }

        // Startup entries.
        for (hive, key) in [(Hive::Hkcu, format!("{CV}\\Run")), (Hive::Hklm, format!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run")), (Hive::Hklm, format!("{CV_WOW}\\Run"))] {
            for (name, v) in reg.list_values(hive, &key)? {
                if let Some(m) = v.as_ref().and_then(text).and_then(|c| self.missing(c)) {
                    out.push(Self::issue("startup", hive, &key, Some(&name), m));
                }
            }
        }

        // Uninstall entries: only plain exe uninstallers whose install folder is also gone.
        for (hive, base) in [(Hive::Hklm, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall".to_string()), (Hive::Hklm, format!("{CV_WOW}\\Uninstall")), (Hive::Hkcu, format!("{CV}\\Uninstall"))] {
            for sub in reg.list_subkeys(hive, &base)? {
                let key = format!("{base}\\{sub}");
                if !reg.list_subkeys(hive, &key)?.is_empty() {
                    continue;
                }
                let vals = reg.list_values(hive, &key)?;
                if vals.iter().any(|(_, v)| v.is_none()) {
                    continue;
                }
                let get = |n: &str| vals.iter().find(|(k, _)| k.eq_ignore_ascii_case(n)).and_then(|(_, v)| v.as_ref());
                if matches!(get("WindowsInstaller"), Some(RawVal::Dword(1))) || matches!(get("SystemComponent"), Some(RawVal::Dword(1))) || get("DisplayName").is_none() {
                    continue;
                }
                let Some(m) = get("UninstallString").and_then(text).and_then(|u| self.missing(u)) else { continue };
                // If the install folder is still there, the program may be portable or half moved: do not touch it.
                let folder_alive = get("InstallLocation").and_then(text).and_then(|l| expand_vars(l.trim_matches('"'), self.env)).map(|l| !l.is_empty() && (self.exists)(&l)).unwrap_or(false);
                if !folder_alive {
                    out.push(Self::issue("uninstall", hive, &key, None, m));
                }
            }
        }
        Ok(out)
    }

    fn backup_path(&self, secs: u64) -> PathBuf {
        self.backup_dir.join(format!("registry-{secs}.json"))
    }

    /// Removes the chosen issues. The backup file is written and checked BEFORE the first deletion.
    pub fn clean(&self, reg: &mut dyn Registry, ids: &[String]) -> Result<RegCleanReport, String> {
        let found = self.scan(reg)?;
        let mut chosen: Vec<&RegIssue> = Vec::new();
        for id in ids {
            let issue = found.iter().find(|i| &i.id == id).ok_or_else(|| "One of the entries has changed since the scan. Scan again.".to_string())?;
            if !chosen.iter().any(|c| c.id == issue.id) {
                chosen.push(issue);
            }
        }
        if chosen.is_empty() {
            return Ok(RegCleanReport::default());
        }
        let mut items = Vec::new();
        for i in &chosen {
            let values = match &i.value {
                Some(name) => reg.read(i.hive, &i.key, name)?.map(|v| vec![(name.clone(), v)]).unwrap_or_default(),
                None => reg.list_values(i.hive, &i.key)?.into_iter().filter_map(|(n, v)| v.map(|v| (n, v))).collect(),
            };
            items.push(BackupItem { hive: i.hive, key: i.key.clone(), value: i.value.clone(), values });
        }
        fs::create_dir_all(&self.backup_dir).map_err(|e| format!("Cannot create the backup folder: {e}"))?;
        let path = self.backup_path(self.now_secs);
        let json = serde_json::to_string_pretty(&Backup { created: self.now_secs, items: items.clone() }).map_err(|e| e.to_string())?;
        fs::write(&path, &json).map_err(|e| format!("Cannot write the backup, so nothing was removed: {e}"))?;
        let check: Backup = serde_json::from_str(&fs::read_to_string(&path).map_err(|e| e.to_string())?).map_err(|e| format!("The backup could not be verified, so nothing was removed: {e}"))?;
        if check.items != items {
            return Err("The backup did not match, so nothing was removed.".into());
        }

        let mut removed = 0;
        for i in &chosen {
            let result = match &i.value {
                Some(name) => reg.delete(i.hive, &i.key, name),
                None => reg.delete_key(i.hive, &i.key),
            };
            match result {
                Ok(()) => removed += 1,
                Err(e) => return Err(format!("Removed {removed} of {}. Stopped at {}: {e}. Everything is in the backup.", chosen.len(), i.key)),
            }
        }
        Ok(RegCleanReport { removed, backup_file: Some(path.file_name().unwrap().to_string_lossy().into_owned()) })
    }

    pub fn backups(&self) -> Vec<BackupInfo> {
        let mut out: Vec<BackupInfo> = fs::read_dir(&self.backup_dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                name.starts_with("registry-").then_some(())?;
                let b: Backup = serde_json::from_str(&fs::read_to_string(e.path()).ok()?).ok()?;
                Some(BackupInfo { file: name, created: b.created, items: b.items.len() })
            })
            .collect();
        out.sort_by(|a, b| b.created.cmp(&a.created));
        out
    }

    /// Puts a backup back exactly as it was, then removes the backup file.
    pub fn restore(&self, reg: &mut dyn Registry, file: &str) -> Result<usize, String> {
        // The name comes from the interface: only a plain file name inside the backup folder is accepted.
        if file.contains(['/', '\\']) || !file.starts_with("registry-") || !file.ends_with(".json") || Path::new(file).file_name().map(|f| f != file).unwrap_or(true) {
            return Err("That is not one of Astral's backups.".into());
        }
        let path = self.backup_dir.join(file);
        let b: Backup = serde_json::from_str(&fs::read_to_string(&path).map_err(|e| format!("Cannot read the backup: {e}"))?).map_err(|e| format!("The backup is damaged: {e}"))?;
        let mut count = 0;
        for item in &b.items {
            for (name, val) in &item.values {
                reg.write(item.hive, &item.key, name, val)?;
            }
            count += 1;
        }
        let _ = fs::remove_file(&path);
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    #[derive(Default)]
    struct MemReg {
        keys: BTreeMap<String, BTreeMap<String, Option<RawVal>>>,
        fail_delete: bool,
    }
    fn k(h: Hive, key: &str) -> String {
        format!("{}\\{}", h.short(), key).to_lowercase()
    }
    impl MemReg {
        fn put(&mut self, h: Hive, key: &str, name: &str, v: RawVal) {
            self.keys.entry(k(h, key)).or_default().insert(name.to_string(), Some(v));
        }
        fn put_unsupported(&mut self, h: Hive, key: &str, name: &str) {
            self.keys.entry(k(h, key)).or_default().insert(name.to_string(), None);
        }
        fn has_key(&self, h: Hive, key: &str) -> bool {
            self.keys.contains_key(&k(h, key))
        }
    }
    impl Registry for MemReg {
        fn read(&self, h: Hive, key: &str, name: &str) -> Result<Option<RawVal>, String> {
            Ok(self.keys.get(&k(h, key)).and_then(|m| m.get(name).cloned().flatten()))
        }
        fn write(&mut self, h: Hive, key: &str, name: &str, v: &RawVal) -> Result<(), String> {
            self.put(h, key, name, v.clone());
            Ok(())
        }
        fn delete(&mut self, h: Hive, key: &str, name: &str) -> Result<(), String> {
            if self.fail_delete {
                return Err("denied".into());
            }
            if let Some(m) = self.keys.get_mut(&k(h, key)) {
                m.remove(name);
            }
            Ok(())
        }
        fn list_subkeys(&self, h: Hive, key: &str) -> Result<Vec<String>, String> {
            let prefix = format!("{}\\", k(h, key));
            let mut out = BTreeSet::new();
            for full in self.keys.keys() {
                if let Some(rest) = full.strip_prefix(&prefix) {
                    out.insert(rest.split('\\').next().unwrap().to_string());
                }
            }
            Ok(out.into_iter().collect())
        }
        fn list_values(&self, h: Hive, key: &str) -> Result<Vec<(String, Option<RawVal>)>, String> {
            Ok(self.keys.get(&k(h, key)).map(|m| m.iter().map(|(n, v)| (n.clone(), v.clone())).collect()).unwrap_or_default())
        }
        fn delete_key(&mut self, h: Hive, key: &str) -> Result<(), String> {
            if self.fail_delete {
                return Err("denied".into());
            }
            if !self.list_subkeys(h, key)?.is_empty() {
                return Err("has subkeys".into());
            }
            self.keys.remove(&k(h, key));
            Ok(())
        }
    }

    fn s(t: &str) -> RawVal {
        RawVal::Str(t.into())
    }

    fn present(set: &'static [&'static str]) -> impl Fn(&str) -> bool {
        move |p: &str| set.iter().any(|x| x.eq_ignore_ascii_case(p))
    }

    fn cleaner<'a>(name: &str, env: EnvFn<'a>, exists: &'a dyn Fn(&str) -> bool) -> RegCleaner<'a> {
        let dir = std::env::temp_dir().join(format!("astral-reg-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        RegCleaner { env, exists, backup_dir: dir, now_secs: 1_700_000_000 }
    }

    const APP_PATHS: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths";

    fn env(n: &str) -> Option<String> {
        match n {
            "SystemRoot" => Some("C:\\Windows".to_string()),
            "ProgramFiles" => Some("C:\\Program Files".to_string()),
            _ => None,
        }
    }

    #[test]
    fn extract_exe_handles_quotes_spaces_and_junk() {
        assert_eq!(extract_exe("\"C:\\Program Files\\A\\a.exe\" --x"), Some("C:\\Program Files\\A\\a.exe".into()));
        assert_eq!(extract_exe("C:\\Program Files\\A\\a.exe -silent"), Some("C:\\Program Files\\A\\a.exe".into()));
        assert_eq!(extract_exe("C:\\x\\A.EXE"), Some("C:\\x\\A.EXE".into()));
        assert_eq!(extract_exe("msiexec /x {GUID}"), None);
        assert_eq!(extract_exe("\"unterminated"), None);
        assert_eq!(extract_exe(""), None);
    }

    #[test]
    fn missing_program_is_found_but_existing_and_offline_drives_are_not() {
        let mut reg = MemReg::default();
        reg.put(Hive::Hklm, &format!("{APP_PATHS}\\gone.exe"), "", s("C:\\Gone\\gone.exe"));
        reg.put(Hive::Hklm, &format!("{APP_PATHS}\\here.exe"), "", s("C:\\Here\\here.exe"));
        reg.put(Hive::Hklm, &format!("{APP_PATHS}\\usb.exe"), "", s("E:\\Tools\\usb.exe"));
        reg.put(Hive::Hklm, &format!("{APP_PATHS}\\expand.exe"), "", RawVal::ExpandStr("%ProgramFiles%\\Gone\\expand.exe".into()));
        let ex = present(&["C:\\", "C:\\Here\\here.exe"]);
        let c = cleaner("find", &env, &ex);
        let found = c.scan(&reg).unwrap();
        let keys: Vec<&str> = found.iter().map(|i| i.key.as_str()).collect();
        assert!(keys.iter().any(|k| k.ends_with("gone.exe")));
        assert!(keys.iter().any(|k| k.ends_with("expand.exe")), "variables are expanded before checking");
        assert!(!keys.iter().any(|k| k.ends_with("here.exe")), "existing program must not be reported");
        assert!(!keys.iter().any(|k| k.ends_with("usb.exe")), "an unplugged drive is not proof the file is gone");
    }

    #[test]
    fn windows_own_folder_is_never_touched() {
        let mut reg = MemReg::default();
        // Found on a real Windows machine: 32-bit entries that point at system32 really live in SysWOW64.
        reg.put(Hive::Hklm, "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\SharedDLLs", "C:\\Windows\\system32\\libomp140.i386.dll", RawVal::Dword(1));
        reg.put(Hive::Hklm, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\SharedDLLs", "C:\\WINDOWS\\Microsoft.NET\\Framework\\v1.0.3705\\x.dll", RawVal::Dword(1));
        reg.put(Hive::Hkcu, &format!("{CV}\\Run"), "Sys", s("%SystemRoot%\\system32\\gone.exe"));
        reg.put(Hive::Hkcu, &format!("{CV}\\Run"), "Other", s("C:\\Gone\\gone.exe"));
        let ex = present(&["C:\\"]);
        let found = cleaner("windir", &env, &ex).scan(&reg).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].value.as_deref(), Some("Other"));
    }

    #[test]
    fn unknown_variable_or_relative_path_is_never_reported() {
        let mut reg = MemReg::default();
        reg.put(Hive::Hkcu, &format!("{CV}\\Run"), "A", s("%NOPE%\\a.exe"));
        reg.put(Hive::Hkcu, &format!("{CV}\\Run"), "B", s("notepad.exe"));
        reg.put(Hive::Hkcu, &format!("{CV}\\Run"), "C", s("C:\\gone\\c.exe"));
        let ex = present(&["C:\\"]);
        let found = cleaner("rel", &env, &ex).scan(&reg).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].value.as_deref(), Some("C"));
    }

    #[test]
    fn keys_with_subkeys_or_unrestorable_values_are_left_alone() {
        let mut reg = MemReg::default();
        let a = format!("{APP_PATHS}\\a.exe");
        reg.put(Hive::Hklm, &a, "", s("C:\\gone\\a.exe"));
        reg.put(Hive::Hklm, &format!("{a}\\child"), "x", s("1"));
        let b = format!("{APP_PATHS}\\b.exe");
        reg.put(Hive::Hklm, &b, "", s("C:\\gone\\b.exe"));
        reg.put_unsupported(Hive::Hklm, &b, "Weird");
        let ex = present(&["C:\\"]);
        assert!(cleaner("skip", &env, &ex).scan(&reg).unwrap().is_empty());
    }

    #[test]
    fn uninstall_entries_are_handled_conservatively() {
        let mut reg = MemReg::default();
        let base = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall";
        let broken = format!("{base}\\Broken");
        reg.put(Hive::Hklm, &broken, "DisplayName", s("Broken App"));
        reg.put(Hive::Hklm, &broken, "UninstallString", s("\"C:\\Gone\\unins000.exe\""));
        let msi = format!("{base}\\Msi");
        reg.put(Hive::Hklm, &msi, "DisplayName", s("Msi App"));
        reg.put(Hive::Hklm, &msi, "UninstallString", s("C:\\Gone\\x.exe"));
        reg.put(Hive::Hklm, &msi, "WindowsInstaller", RawVal::Dword(1));
        let portable = format!("{base}\\Portable");
        reg.put(Hive::Hklm, &portable, "DisplayName", s("Portable"));
        reg.put(Hive::Hklm, &portable, "UninstallString", s("C:\\Moved\\unins.exe"));
        reg.put(Hive::Hklm, &portable, "InstallLocation", s("C:\\Moved"));
        let noname = format!("{base}\\KB123");
        reg.put(Hive::Hklm, &noname, "UninstallString", s("C:\\Gone\\kb.exe"));
        let ex = present(&["C:\\", "C:\\Moved"]);
        let found = cleaner("unins", &env, &ex).scan(&reg).unwrap();
        assert_eq!(found.len(), 1);
        assert!(found[0].key.to_lowercase().ends_with("broken"));
    }

    #[test]
    fn mui_cache_and_shared_dlls() {
        let mut reg = MemReg::default();
        reg.put(Hive::Hkcu, MUI, "C:\\Gone\\old.exe.FriendlyAppName", s("Old"));
        reg.put(Hive::Hkcu, MUI, "C:\\Here\\new.exe.FriendlyAppName", s("New"));
        reg.put(Hive::Hkcu, MUI, "LangID", RawVal::Binary(vec![9, 4]));
        let sd = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\SharedDLLs";
        reg.put(Hive::Hklm, sd, "C:\\Gone\\x.dll", RawVal::Dword(1));
        reg.put(Hive::Hklm, sd, "C:\\Here\\y.dll", RawVal::Dword(1));
        let ex = present(&["C:\\", "C:\\Here\\new.exe", "C:\\Here\\y.dll"]);
        let found = cleaner("mui", &env, &ex).scan(&reg).unwrap();
        let ids: Vec<&str> = found.iter().map(|i| i.check.as_str()).collect();
        assert_eq!(ids.iter().filter(|c| **c == "mui-cache").count(), 1);
        assert_eq!(ids.iter().filter(|c| **c == "shared-dlls").count(), 1);
        assert_eq!(found.len(), 2);
    }

    fn two_problems() -> MemReg {
        let mut reg = MemReg::default();
        reg.put(Hive::Hklm, &format!("{APP_PATHS}\\gone.exe"), "", s("C:\\Gone\\gone.exe"));
        reg.put(Hive::Hklm, &format!("{APP_PATHS}\\gone.exe"), "Path", RawVal::ExpandStr("%SystemRoot%\\x".into()));
        reg.put(Hive::Hkcu, &format!("{CV}\\Run"), "Dead", s("C:\\Gone\\dead.exe"));
        reg.put(Hive::Hkcu, &format!("{CV}\\Run"), "Alive", s("C:\\Here\\alive.exe"));
        reg
    }

    #[test]
    fn clean_backs_up_removes_and_restore_is_exact() {
        let mut reg = two_problems();
        let before = reg.keys.clone();
        let ex = present(&["C:\\", "C:\\Here\\alive.exe"]);
        let c = cleaner("roundtrip", &env, &ex);
        let found = c.scan(&reg).unwrap();
        assert_eq!(found.len(), 2);
        let ids: Vec<String> = found.iter().map(|i| i.id.clone()).collect();
        let r = c.clean(&mut reg, &ids).unwrap();
        assert_eq!(r.removed, 2);
        assert!(!reg.has_key(Hive::Hklm, &format!("{APP_PATHS}\\gone.exe")));
        assert!(reg.read(Hive::Hkcu, &format!("{CV}\\Run"), "Dead").unwrap().is_none());
        assert!(reg.read(Hive::Hkcu, &format!("{CV}\\Run"), "Alive").unwrap().is_some(), "healthy entries stay");

        let backups = c.backups();
        assert_eq!(backups.len(), 1);
        assert_eq!(backups[0].items, 2);
        c.restore(&mut reg, &backups[0].file).unwrap();
        assert_eq!(reg.keys, before, "registry must be identical after restore, including the expandable string");
        assert!(c.backups().is_empty());
        let _ = fs::remove_dir_all(&c.backup_dir);
    }

    #[test]
    fn nothing_is_deleted_when_the_backup_cannot_be_written() {
        let mut reg = two_problems();
        let ex = present(&["C:\\"]);
        let mut c = cleaner("nobackup", &env, &ex);
        // A file where the backup folder should be makes writing impossible.
        let blocker = std::env::temp_dir().join(format!("astral-reg-blocker-{}", std::process::id()));
        fs::write(&blocker, "x").unwrap();
        c.backup_dir = blocker.join("sub");
        let ids: Vec<String> = c.scan(&reg).unwrap().into_iter().map(|i| i.id).collect();
        assert!(c.clean(&mut reg, &ids).is_err());
        assert!(reg.has_key(Hive::Hklm, &format!("{APP_PATHS}\\gone.exe")), "no backup, no deletion");
        let _ = fs::remove_file(blocker);
    }

    #[test]
    fn an_id_the_scan_did_not_produce_is_refused() {
        let mut reg = two_problems();
        let ex = present(&["C:\\"]);
        let c = cleaner("fake", &env, &ex);
        let err = c.clean(&mut reg, &["startup|HKCU|Software\\Microsoft\\Windows\\NT|Winlogon".into()]).unwrap_err();
        assert!(err.contains("Scan again"));
        assert!(reg.has_key(Hive::Hklm, &format!("{APP_PATHS}\\gone.exe")));
    }

    #[test]
    fn failed_delete_reports_and_keeps_the_backup() {
        let mut reg = two_problems();
        reg.fail_delete = true;
        let ex = present(&["C:\\"]);
        let c = cleaner("faildel", &env, &ex);
        let ids: Vec<String> = c.scan(&reg).unwrap().into_iter().map(|i| i.id).collect();
        let err = c.clean(&mut reg, &ids).unwrap_err();
        assert!(err.contains("backup"));
        assert_eq!(c.backups().len(), 1);
        let _ = fs::remove_dir_all(&c.backup_dir);
    }

    #[test]
    fn restore_refuses_paths_outside_the_backup_folder() {
        let mut reg = MemReg::default();
        let ex = present(&[]);
        let c = cleaner("path", &env, &ex);
        for bad in ["..\\registry-1.json", "../registry-1.json", "C:\\x\\registry-1.json", "notes.json", "registry-1.txt"] {
            assert!(c.restore(&mut reg, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn check_ids_are_unique() {
        let ids: BTreeSet<_> = CHECKS.iter().map(|c| c.id).collect();
        assert_eq!(ids.len(), CHECKS.len());
    }
}
