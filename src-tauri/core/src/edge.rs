//! Uninstalls Microsoft Edge with its own installer, then deletes what it leaves.
//!
//! WebView2 is another product in a folder next to it. Astral and many programs draw with it, so it and its updater always stay.

#[cfg_attr(not(windows), allow(unused_imports))]
use crate::types::{Hive, RawVal, Registry};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// The stable Edge in Microsoft's updater.
pub const CHANNEL: &str = "{56EB18F8-B008-4CBD-B6D2-8C97FE7E9062}";

/// Where things are on this PC.
#[derive(Clone, Debug)]
pub struct Places {
    /// `C:\Program Files (x86)\Microsoft\Edge`
    pub program: PathBuf,
    /// `%LOCALAPPDATA%\Microsoft\Edge`: bookmarks, passwords, history and cache.
    pub data: PathBuf,
    pub shortcuts: Vec<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Status {
    pub installed: bool,
    pub version: String,
    pub bytes: u64,
    /// Without another browser, links open nowhere.
    pub other_browsers: Vec<String>,
}

impl Places {
    pub fn from_env(var: &dyn Fn(&str) -> Option<String>) -> Option<Places> {
        let get = |n: &str| var(n).filter(|v| Path::new(v).is_absolute()).map(PathBuf::from);
        let link = "Microsoft Edge.lnk";
        let mut shortcuts = Vec::new();
        let mut add = |base: &str, rest: &str| {
            if let Some(b) = get(base) {
                shortcuts.push(b.join(rest).join(link));
            }
        };
        add("PUBLIC", "Desktop");
        add("USERPROFILE", "Desktop");
        add("USERPROFILE", "OneDrive\\Desktop");
        add("ProgramData", "Microsoft\\Windows\\Start Menu\\Programs");
        add("APPDATA", "Microsoft\\Windows\\Start Menu\\Programs");
        add("APPDATA", "Microsoft\\Internet Explorer\\Quick Launch");
        add("APPDATA", "Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar");
        Some(Places {
            program: get("ProgramFiles(x86)").or_else(|| get("ProgramFiles"))?.join("Microsoft").join("Edge"),
            data: get("LOCALAPPDATA")?.join("Microsoft").join("Edge"),
            shortcuts,
        })
    }

    /// The newest version with an installer.
    pub fn installer(&self) -> Option<(String, PathBuf)> {
        let number = |v: &str| v.split('.').map(|n| n.parse::<u64>().ok()).collect::<Option<Vec<_>>>();
        std::fs::read_dir(self.program.join("Application"))
            .ok()?
            .flatten()
            .filter_map(|e| {
                let v = e.file_name().to_string_lossy().into_owned();
                let setup = e.path().join("Installer").join("setup.exe");
                Some((number(&v)?, v, setup)).filter(|x| x.2.is_file())
            })
            .max_by(|a, b| a.0.cmp(&b.0))
            .map(|(_, v, s)| (v, s))
    }

    pub fn browser(&self) -> PathBuf {
        self.program.join("Application").join("msedge.exe")
    }

    pub fn status(&self, other_browsers: Vec<String>) -> Status {
        let installed = self.browser().is_file();
        Status {
            installed,
            version: self.installer().map(|i| i.0).unwrap_or_default(),
            bytes: if installed { crate::programs::folder_bytes(&self.program) + crate::programs::folder_bytes(&self.data) } else { 0 },
            other_browsers,
        }
    }

    /// Deletes the files the uninstaller leaves. Gives the ones that could not be deleted.
    pub fn clean(&self, with_data: bool) -> Vec<String> {
        let mut left = Vec::new();
        let mut gone = |p: &Path, r: std::io::Result<()>| match r {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => left.push(p.display().to_string()),
            _ => {}
        };
        gone(&self.program, std::fs::remove_dir_all(&self.program));
        if with_data {
            gone(&self.data, std::fs::remove_dir_all(&self.data));
        }
        for s in &self.shortcuts {
            gone(s, std::fs::remove_file(s));
        }
        left
    }
}

pub fn uninstall_args(with_data: bool) -> Vec<&'static str> {
    let mut a = vec!["--uninstall", "--msedge", "--channel=stable", "--system-level", "--verbose-logging", "--force-uninstall"];
    if with_data {
        a.push("--delete-profile");
    }
    a
}

/// Names of the browsers Windows knows, except Edge and the old Internet Explorer.
pub fn other_browsers(names: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = names.into_iter().filter(|n| !n.is_empty() && !n.eq_ignore_ascii_case("Microsoft Edge") && !n.eq_ignore_ascii_case("IEXPLORE.EXE") && !n.eq_ignore_ascii_case("Internet Explorer")).collect();
    out.sort();
    out.dedup();
    out
}

/// Edge starts itself with Windows through an entry with a random ending.
pub fn drop_autostart<R: Registry>(reg: &mut R) -> Result<(), String> {
    let run = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    for (name, _) in reg.list_values(Hive::Hkcu, run).unwrap_or_default() {
        if name.to_ascii_lowercase().starts_with("microsoftedgeautolaunch_") {
            reg.delete(Hive::Hkcu, run, &name)?;
        }
    }
    Ok(())
}

/// The whole removal. Only returns `Ok` when Edge's program file is really gone.
#[cfg(windows)]
pub fn remove<R: Registry>(p: &Places, reg: &mut R, sh: &dyn crate::types::Shell, with_data: bool) -> Result<Vec<String>, String> {
    use crate::log::{self, Level};
    use std::os::windows::process::CommandExt;
    use std::time::{Duration, Instant};

    let (version, setup) = p.installer().ok_or("Edge's own installer was not found, so it cannot be uninstalled.")?;
    let _ = sh.run("taskkill", &["/F", "/IM", "msedge.exe"]);
    // Outside the EU Edge only lets itself be uninstalled when these are in place.
    let allow = "SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdateDev";
    let had = reg.read(Hive::Hklm, allow, "AllowUninstall")?;
    reg.write(Hive::Hklm, allow, "AllowUninstall", &RawVal::Str(String::new()))?;
    let stub = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_default().join("SystemApps\\Microsoft.MicrosoftEdge_8wekyb3d8bbwe\\MicrosoftEdge.exe");
    let made_dir = stub.parent().is_some_and(|d| !d.exists());
    let made = !stub.exists() && std::fs::create_dir_all(stub.parent().unwrap()).and_then(|_| std::fs::write(&stub, b"")).is_ok();

    log::line(Level::Command, format!("Edge {version}: setup.exe {}", uninstall_args(with_data).join(" ")));
    let ran = std::process::Command::new(&setup).args(uninstall_args(with_data)).creation_flags(0x0800_0000).status();
    // The installer hands over to a copy of itself, so its end is not the end.
    let start = Instant::now();
    while ran.is_ok() && p.browser().is_file() && start.elapsed() < Duration::from_secs(60) {
        std::thread::sleep(Duration::from_millis(500));
    }

    if made {
        let _ = std::fs::remove_file(&stub);
        if made_dir {
            let _ = std::fs::remove_dir(stub.parent().unwrap());
        }
    }
    let _ = match had {
        Some(v) => reg.write(Hive::Hklm, allow, "AllowUninstall", &v),
        None => reg.delete(Hive::Hklm, allow, "AllowUninstall"),
    };
    if p.browser().is_file() {
        let code = ran.ok().and_then(|s| s.code()).map(|c| format!(" (code {c})")).unwrap_or_default();
        return Err(format!("Windows did not let Edge go{code}. Nothing was deleted. Restart the PC and try again."));
    }
    log::line(Level::Info, "Edge is uninstalled. Deleting what is left.");
    std::thread::sleep(Duration::from_secs(2));
    let left = p.clean(with_data);
    drop_autostart(reg)?;
    // Asks Microsoft's updater not to bring it back. WebView2 has its own id and is still updated.
    reg.write(Hive::Hklm, "SOFTWARE\\Policies\\Microsoft\\EdgeUpdate", &format!("Install{CHANNEL}"), &RawVal::Dword(0))?;
    Ok(left)
}

/// Lets Edge be installed again.
pub fn allow_again<R: Registry>(reg: &mut R) -> Result<(), String> {
    reg.delete(Hive::Hklm, "SOFTWARE\\Policies\\Microsoft\\EdgeUpdate", &format!("Install{CHANNEL}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webview2_is_never_in_reach() {
        let root = std::env::temp_dir().join(format!("astral-edge-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in ["PF/Microsoft/Edge/Application/9.0.1.2/Installer", "PF/Microsoft/Edge/Application/143.0.1.2/Installer", "PF/Microsoft/Edge/Application/200.0.0.0", "PF/Microsoft/EdgeWebView/Application", "PF/Microsoft/EdgeUpdate", "Local/Microsoft/Edge/User Data", "Local/Microsoft/EdgeWebView"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        for f in ["PF/Microsoft/Edge/Application/9.0.1.2/Installer/setup.exe", "PF/Microsoft/Edge/Application/143.0.1.2/Installer/setup.exe", "PF/Microsoft/Edge/Application/msedge.exe"] {
            std::fs::write(root.join(f), b"x").unwrap();
        }
        let var = |n: &str| match n {
            "ProgramFiles(x86)" => Some(root.join("PF").display().to_string()),
            "LOCALAPPDATA" => Some(root.join("Local").display().to_string()),
            _ => None,
        };
        let p = Places::from_env(&var).unwrap();
        assert_eq!(p.installer().unwrap().0, "143.0.1.2");
        let s = p.status(vec![]);
        assert!(s.installed && s.bytes == 3);
        assert!(p.clean(false).is_empty());
        assert!(p.data.exists() && !p.program.exists());
        assert!(p.clean(true).is_empty(), "deleting twice is fine");
        assert!(!p.data.exists());
        for keep in ["PF/Microsoft/EdgeWebView/Application", "PF/Microsoft/EdgeUpdate", "Local/Microsoft/EdgeWebView"] {
            assert!(root.join(keep).exists(), "{keep}");
        }
        assert!(Places::from_env(&|_| None).is_none() && Places::from_env(&|_| Some("relative".into())).is_none());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn only_edge_loses_its_autostart() {
        let mut r = crate::testutil::MemReg::default();
        let run = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
        for n in ["MicrosoftEdgeAutoLaunch_0A1B", "Discord"] {
            r.put(Hive::Hkcu, run, n, RawVal::Str("x".into()));
        }
        drop_autostart(&mut r).unwrap();
        assert!(r.read(Hive::Hkcu, run, "MicrosoftEdgeAutoLaunch_0A1B").unwrap().is_none());
        assert!(r.read(Hive::Hkcu, run, "Discord").unwrap().is_some());
    }

    #[test]
    fn passwords_are_only_deleted_when_asked() {
        assert!(!uninstall_args(false).contains(&"--delete-profile") && uninstall_args(true).contains(&"--delete-profile"));
        assert!(!uninstall_args(true).iter().any(|a| a.contains("webview")));
        assert_eq!(other_browsers(["Microsoft Edge", "Firefox", "IEXPLORE.EXE", "", "Firefox"].map(String::from).to_vec()), ["Firefox"]);
    }
}
