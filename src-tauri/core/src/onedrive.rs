//! Uninstalls OneDrive with its own uninstaller. The files in the user's OneDrive folder are never touched.

use crate::types::{Hive, RawVal, Registry};
use serde::Serialize;
use std::path::{Path, PathBuf};

const FOLDERS: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\User Shell Folders";
const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const SIDEBAR: [&str; 2] = ["Software\\Classes\\CLSID\\{018D5C66-4533-4307-9B53-224DE2ED1FE6}", "Software\\Classes\\Wow6432Node\\CLSID\\{018D5C66-4533-4307-9B53-224DE2ED1FE6}"];
const PIN: &str = "System.IsPinnedToNameSpaceTree";

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Status {
    pub installed: bool,
    /// The user's own files. Astral never deletes this folder.
    pub folder: Option<String>,
    /// Desktop, Documents or Pictures that really live in the OneDrive folder.
    pub moved: Vec<String>,
}

type Var<'a> = &'a dyn Fn(&str) -> Option<String>;

fn dir(var: Var, name: &str) -> Option<PathBuf> {
    var(name).map(PathBuf::from).filter(|p| p.is_absolute())
}

pub fn programs(var: Var) -> Vec<PathBuf> {
    [("LOCALAPPDATA", "Microsoft"), ("ProgramFiles", ""), ("ProgramFiles(x86)", "")]
        .iter()
        .filter_map(|(v, sub)| Some(dir(var, v)?.join(sub).join(if sub.is_empty() { "Microsoft OneDrive" } else { "OneDrive" }).join("OneDrive.exe")))
        .collect()
}

pub fn status<R: Registry>(r: &R, var: Var) -> Status {
    let text = |k: &str, n: &str| match r.read(Hive::Hkcu, k, n) {
        Ok(Some(RawVal::Str(t) | RawVal::ExpandStr(t))) => t,
        _ => String::new(),
    };
    let folder = text("Software\\Microsoft\\OneDrive", "UserFolder");
    let folder = Some(folder).filter(|f| !f.is_empty()).or_else(|| var("OneDrive")).filter(|f| Path::new(f).is_dir());
    let moved = [("Desktop", "Desktop"), ("Personal", "Documents"), ("My Pictures", "Pictures")].iter().filter(|(n, _)| text(FOLDERS, n).to_lowercase().split(['\\', '/']).any(|p| p == "onedrive" || p.starts_with("onedrive - ") || p == "%onedrive%")).map(|(_, t)| t.to_string()).collect();
    Status { installed: programs(var).iter().any(|p| p.is_file()), folder, moved }
}

/// Program files and shortcuts it leaves. None of them is the user's own folder.
fn leftovers(var: Var) -> Vec<PathBuf> {
    [("LOCALAPPDATA", "Microsoft/OneDrive"), ("ProgramData", "Microsoft OneDrive"), ("ProgramFiles", "Microsoft OneDrive"), ("ProgramFiles(x86)", "Microsoft OneDrive"), ("APPDATA", "Microsoft/Windows/Start Menu/Programs/OneDrive.lnk"), ("ProgramData", "Microsoft/Windows/Start Menu/Programs/OneDrive.lnk")]
        .iter()
        .filter_map(|(v, p)| Some(dir(var, v)?.join(p.split('/').collect::<PathBuf>())))
        .collect()
}

/// Deletes what is left, and gives what could not be deleted.
pub fn clean<R: Registry>(r: &mut R, var: Var) -> Vec<String> {
    let mut left = Vec::new();
    for p in leftovers(var) {
        let done = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
        if done.is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound) {
            left.push(p.display().to_string());
        }
    }
    for n in ["OneDrive", "OneDriveSetup"] {
        let _ = r.delete(Hive::Hkcu, RUN, n);
    }
    for k in SIDEBAR {
        let _ = r.write(Hive::Hkcu, k, PIN, &RawVal::Dword(0));
    }
    left
}

/// Shows it in File Explorer again, for when it is installed anew.
pub fn allow_again<R: Registry>(r: &mut R) {
    for k in SIDEBAR {
        let _ = r.delete(Hive::Hkcu, k, PIN);
    }
}

#[cfg(windows)]
pub fn remove<R: Registry>(r: &mut R, sh: &dyn crate::types::Shell, var: Var) -> Result<Vec<String>, String> {
    use std::os::windows::process::CommandExt;
    use std::time::{Duration, Instant};
    let there = || programs(var).iter().any(|p| p.is_file());
    let wait = |s: u64| {
        let t = Instant::now();
        while there() && t.elapsed() < Duration::from_secs(s) {
            std::thread::sleep(Duration::from_millis(500));
        }
    };
    let _ = sh.run("taskkill", &["/F", "/IM", "OneDrive.exe"]);
    if let Some(p) = crate::programs::onedrive(r, var) {
        let _ = crate::programs::start(&p, sh);
        wait(60);
    }
    if there() {
        let root = dir(var, "SystemRoot").unwrap_or_default();
        for s in ["SysWOW64", "System32"] {
            let setup = root.join(s).join("OneDriveSetup.exe");
            if there() && setup.is_file() {
                let _ = std::process::Command::new(setup).arg("/uninstall").creation_flags(0x0800_0000).status();
                wait(60);
            }
        }
    }
    if there() {
        return Err("OneDrive's own uninstaller did not finish. Nothing was deleted. Restart the PC and try again.".into());
    }
    std::thread::sleep(Duration::from_secs(2));
    Ok(clean(r, var))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::MemReg;

    #[test]
    fn the_users_own_files_stay() {
        let root = std::env::temp_dir().join(format!("astral-onedrive-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in ["Local/Microsoft/OneDrive", "Local/Microsoft/Edge", "Data/Microsoft OneDrive", "me/OneDrive/Desktop"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        std::fs::write(root.join("Local/Microsoft/OneDrive/OneDrive.exe"), b"x").unwrap();
        std::fs::write(root.join("me/OneDrive/Desktop/cv.txt"), b"x").unwrap();
        let var = |n: &str| match n {
            "LOCALAPPDATA" => Some(root.join("Local").display().to_string()),
            "ProgramData" => Some(root.join("Data").display().to_string()),
            "OneDrive" => Some(root.join("me/OneDrive").display().to_string()),
            _ => None,
        };
        let mut r = MemReg::default();
        r.put(Hive::Hkcu, FOLDERS, "Desktop", RawVal::ExpandStr("C:\\Users\\me\\OneDrive\\Desktop".into()));
        r.put(Hive::Hkcu, FOLDERS, "Personal", RawVal::ExpandStr("%USERPROFILE%\\Documents".into()));
        r.put(Hive::Hkcu, FOLDERS, "My Pictures", RawVal::ExpandStr("C:\\Users\\me\\OneDrive - Work\\Bilder".into()));
        r.put(Hive::Hkcu, RUN, "OneDrive", RawVal::Str("x".into()));
        let s = status(&r, &var);
        assert!(s.installed && s.folder.is_some());
        assert_eq!(s.moved, ["Desktop", "Pictures"]);
        assert!(clean(&mut r, &var).is_empty());
        assert!(!status(&r, &var).installed);
        assert!(root.join("me/OneDrive/Desktop/cv.txt").is_file() && root.join("Local/Microsoft/Edge").is_dir());
        assert!(r.read(Hive::Hkcu, RUN, "OneDrive").unwrap().is_none());
        assert_eq!(r.read(Hive::Hkcu, SIDEBAR[0], PIN).unwrap(), Some(RawVal::Dword(0)));
        allow_again(&mut r);
        assert!(r.read(Hive::Hkcu, SIDEBAR[0], PIN).unwrap().is_none());
        let _ = std::fs::remove_dir_all(root);
    }
}
