//! Windows' own optional parts, such as Hyper-V and .NET 3.5, on and off.

use crate::types::Shell;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

struct Known {
    name: &'static str,
    title: &'static str,
    sub: &'static str,
    /// Old and unsafe: Astral only turns it off.
    only_off: bool,
}
const fn k(name: &'static str, title: &'static str, sub: &'static str) -> Known {
    Known { name, title, sub, only_off: false }
}

const KNOWN: &[Known] = &[
    k("NetFx3", ".NET Framework 3.5", "Some older games and programs need it"),
    k("DirectPlay", "DirectPlay", "Games from around 2000 need it"),
    k("Containers-DisposableClientVM", "Windows Sandbox", "Opens files you do not trust in a throwaway Windows"),
    k("Microsoft-Hyper-V-All", "Hyper-V", "Runs virtual computers"),
    k("VirtualMachinePlatform", "Virtual Machine Platform", "Linux in Windows and some Android emulators need it"),
    k("HypervisorPlatform", "Windows Hypervisor Platform", "Lets other virtual machine programs use Hyper-V"),
    k("Microsoft-Windows-Subsystem-Linux", "Linux in Windows (WSL)", "Runs Linux programs"),
    k("Printing-PrintToPDFServices-Features", "Microsoft Print to PDF", "Saves any document as a PDF from the print window"),
    k("Printing-XPSServices-Features", "XPS document writer", "An old alternative to PDF"),
    k("WorkFolders-Client", "Work Folders", "Syncs files with a company server"),
    k("TelnetClient", "Telnet client", "An old tool for network devices"),
    Known { name: "SMB1Protocol", title: "SMB 1 file sharing", sub: "Old and unsafe. Only very old network drives need it, so it can only be turned off here", only_off: true },
];

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Feature {
    pub id: String,
    pub title: String,
    pub sub: String,
    pub on: bool,
    /// Changed, but Windows wants a restart first.
    pub pending: bool,
    pub only_off: bool,
}

const LIST: &str = "$ErrorActionPreference='Stop'; Get-WindowsOptionalFeature -Online | ForEach-Object { 'F|' + $_.FeatureName + '|' + $_.State.ToString() }";

pub fn parse(text: &str) -> Vec<Feature> {
    let states: BTreeMap<String, String> = text
        .lines()
        .filter_map(|l| l.trim().strip_prefix("F|")?.split_once('|'))
        .map(|(n, s)| (n.to_lowercase(), s.to_lowercase()))
        .collect();
    KNOWN
        .iter()
        .filter_map(|k| {
            // Home editions miss some of them.
            let s = states.get(&k.name.to_lowercase())?;
            let f = Feature { id: k.name.into(), title: k.title.into(), sub: k.sub.into(), on: s.starts_with("enable"), pending: s.ends_with("pending"), only_off: k.only_off };
            (!f.only_off || f.on).then_some(f)
        })
        .collect()
}

pub fn list(sh: &dyn Shell) -> Result<Vec<Feature>, String> {
    let out = sh.run("powershell", &["-NoProfile", "-NonInteractive", "-Command", LIST])?;
    if !out.ok {
        return Err("Windows did not give its list of features.".into());
    }
    Ok(parse(&out.stdout))
}

pub fn dism_args(id: &str, on: bool) -> Result<Vec<String>, String> {
    let k = KNOWN.iter().find(|k| k.name == id).ok_or("Unknown feature.")?;
    if on && k.only_off {
        return Err(format!("{} is unsafe and is not turned on by Astral.", k.title));
    }
    let mut a = vec!["/Online".to_string(), if on { "/Enable-Feature" } else { "/Disable-Feature" }.into(), format!("/FeatureName:{id}"), "/NoRestart".into()];
    if on {
        a.push("/All".into());
    }
    Ok(a)
}

pub fn load(path: &Path) -> BTreeMap<String, bool> {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}
fn save(path: &Path, m: &BTreeMap<String, bool>) -> Result<(), String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let t = path.with_extension("tmp");
    std::fs::write(&t, serde_json::to_string_pretty(m).map_err(|e| e.to_string())?).and_then(|_| std::fs::rename(&t, path)).map_err(|e| format!("Could not save the undo list: {e}"))
}

/// Turns one on or off with `run`, which gives DISM's exit code. How it was is written down first.
pub fn set(path: &Path, now: &[Feature], id: &str, on: bool, run: &mut dyn FnMut(&[&str]) -> Result<i32, String>) -> Result<bool, String> {
    let args = dism_args(id, on)?;
    let was = now.iter().find(|f| f.id == id).ok_or("This Windows does not have that feature.")?.on;
    let mut saved = load(path);
    if was != on && !saved.contains_key(id) {
        saved.insert(id.into(), was);
        save(path, &saved)?;
    }
    let code = run(&args.iter().map(String::as_str).collect::<Vec<_>>())?;
    if code != 0 && code != 3010 {
        return Err(format!("Windows could not change it (code 0x{:08X}).", code as u32));
    }
    if saved.get(id) == Some(&on) {
        saved.remove(id);
        save(path, &saved)?;
    }
    Ok(code == 3010)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn features_are_unique_and_only_what_windows_has_is_shown() {
        for text in [|k: &Known| k.name.to_lowercase(), |k: &Known| k.title.to_lowercase()] {
            assert_eq!(KNOWN.iter().map(text).collect::<std::collections::BTreeSet<_>>().len(), KNOWN.len());
        }
        let f = parse("F|NetFx3|Disabled\r\nF|TelnetClient|EnablePending\r\nF|Other|Enabled\r\nF|SMB1Protocol|Disabled\r\n");
        assert_eq!(f.iter().map(|f| (f.id.as_str(), f.on, f.pending)).collect::<Vec<_>>(), [("NetFx3", false, false), ("TelnetClient", true, true)]);
        assert!(dism_args("SMB1Protocol", true).is_err() && dism_args("SMB1Protocol", false).is_ok() && dism_args("x /y", true).is_err());
    }

    #[test]
    fn how_it_was_is_kept_until_it_is_back() {
        let p = std::env::temp_dir().join(format!("astral-features-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&p);
        let off = parse("F|TelnetClient|Disabled");
        let on = parse("F|TelnetClient|Enabled");
        assert!(set(&p, &off, "TelnetClient", true, &mut |_| Ok(5)).is_err());
        assert_eq!(load(&p).get("TelnetClient"), Some(&false), "it may be half done");
        assert_eq!(set(&p, &off, "TelnetClient", true, &mut |_| Ok(3010)), Ok(true));
        assert_eq!(set(&p, &on, "TelnetClient", false, &mut |a| { assert!(a.contains(&"/Disable-Feature")); Ok(0) }), Ok(false));
        assert!(load(&p).is_empty());
        assert!(set(&p, &[], "TelnetClient", true, &mut |_| panic!()).is_err());
        let _ = std::fs::remove_file(p);
    }
}
