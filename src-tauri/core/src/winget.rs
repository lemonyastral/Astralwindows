//! Installs and updates programs with winget, Microsoft's own package manager in Windows 11.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Package {
    /// The name in winget, for example `Valve.Steam`.
    pub id: String,
    pub title: String,
    pub sub: String,
    pub group: String,
    /// How Windows lists it, see [`listed`].
    #[serde(default, skip_serializing)]
    pub find: Vec<String>,
    /// The folder, for the few installers that insist on being told. `%ProgramFiles(x86)%` and such are filled in.
    #[serde(default, skip_serializing)]
    pub place: Option<String>,
    /// Its installer hangs when it may not show its window, so the person clicks through it.
    #[serde(default, skip_serializing)]
    pub window: bool,
    #[serde(skip_deserializing)]
    pub installed: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Newer {
    pub id: String,
    pub name: String,
    pub version: String,
    pub available: String,
}

pub fn packages() -> &'static [Package] {
    static LIST: std::sync::OnceLock<Vec<Package>> = std::sync::OnceLock::new();
    LIST.get_or_init(|| serde_json::from_str(include_str!("../catalogue/programs.json")).expect("the shipped program list is valid"))
}

pub fn id_ok(id: &str) -> bool {
    id.len() > 2 && id.len() < 128 && id.contains('.') && !id.starts_with(['-', '.']) && id.chars().all(|c| c.is_ascii_alphanumeric() || ".-_+".contains(c))
}

/// Whether a name in Windows' list of programs is this one. A version, a language or "(x64)" may follow, but no other word:
/// "Steam" is not "Steam Link". A `*` stands for anything.
pub fn listed(find: &str, name: &str) -> bool {
    let (find, name) = (find.to_lowercase(), name.trim().to_lowercase());
    if let Some((start, end)) = find.split_once('*') {
        return name.strip_prefix(start).is_some_and(|r| r.contains(end));
    }
    name.strip_prefix(&find).is_some_and(|r| r.is_empty() || (r.starts_with(' ') && r.trim_start().trim_start_matches(['-', ' ']).trim_start_matches("version ").trim_start_matches('v').starts_with(|c: char| c == '(' || c.is_ascii_digit())))
}

/// The list with what the registry already tells. Takes no time, and finds programs that winget does not know it could have installed.
pub fn mark(names: &[String]) -> Vec<Package> {
    packages().iter().cloned().map(|mut p| { p.installed = names.iter().any(|n| p.find.iter().any(|f| listed(f, n))); p }).collect()
}

/// Ids in the file `winget export` writes.
pub fn parse_export(json: &str) -> BTreeSet<String> {
    let v: serde_json::Value = serde_json::from_str(json.trim_start_matches('\u{feff}')).unwrap_or_default();
    v["Sources"].as_array().into_iter().flatten().flat_map(|s| s["Packages"].as_array().into_iter().flatten()).filter_map(|p| p["PackageIdentifier"].as_str().map(str::to_lowercase)).collect()
}

/// How many columns a character takes in a console.
fn width(c: char) -> usize {
    if matches!(c as u32, 0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE6F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6) { 2 } else { 1 }
}

/// Reads the table `winget upgrade` prints. The headings are translated, so only their places are used:
/// name, id, version, available, source.
pub fn parse_upgrades(text: &str) -> Vec<Newer> {
    let lines: Vec<&str> = text.split(['\r', '\n']).filter(|l| !l.trim().is_empty()).collect();
    let mut out: Vec<Newer> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if i == 0 || line.len() < 20 || !line.trim().chars().all(|c| c == '-') {
            continue;
        }
        // Columns begin where a word follows a space.
        let mut starts = Vec::new();
        let (mut at, mut space) = (0, true);
        for c in lines[i - 1].chars() {
            if space && c != ' ' {
                starts.push(at);
            }
            space = c == ' ';
            at += width(c);
        }
        if starts.len() < 4 {
            continue;
        }
        for row in &lines[i + 1..] {
            let mut cells = vec![String::new(); starts.len()];
            let mut at = 0;
            for c in row.chars() {
                let col = starts.iter().rposition(|s| *s <= at).unwrap_or(0);
                cells[col].push(c);
                at += width(c);
            }
            let cell = |n: usize| cells[n].trim().to_string();
            let (name, id, version, available) = (cell(0), cell(1), cell(2), cell(3));
            // The last line only counts the updates, and a name that was cut off cannot be used.
            if !id_ok(&id) || available.is_empty() || !available.starts_with(|c: char| c.is_ascii_alphanumeric()) {
                continue;
            }
            if !out.iter().any(|o| o.id == id) {
                out.push(Newer { id, name, version, available });
            }
        }
        break;
    }
    out
}

pub fn install_args(id: &str) -> Vec<&str> {
    vec!["install", "--id", id, "--exact", "--source", "winget", "--silent", "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"]
}
pub fn upgrade_args(id: &str) -> Vec<&str> {
    let mut a = install_args(id);
    a[0] = "upgrade";
    a
}

/// The program's own installer ended with an error.
pub const INSTALLER_ERROR: i32 = 0x8A15_0006_u32 as i32;
/// The installer refuses administrators, as Spotify's does.
pub const NOT_AS_ADMIN: i32 = 0x8A15_0056_u32 as i32;

/// PowerShell that runs winget once as the person at the screen, without administrator rights, and ends with winget's own code.
/// A scheduled task does it, because Astral itself is an administrator.
pub fn as_person_script(args: &[&str]) -> String {
    let line = args.join(" ").replace(['\'', '"'], "");
    format!(
        "$ErrorActionPreference='Stop'; $n='Astral install'; $u=(Get-CimInstance Win32_ComputerSystem).UserName; if (-not $u) {{ exit 1 }}; \
$a=New-ScheduledTaskAction -Execute 'powershell.exe' -Argument '-NoProfile -WindowStyle Hidden -Command \"& winget.exe {line}; exit $LASTEXITCODE\"'; \
$p=New-ScheduledTaskPrincipal -UserId $u -LogonType Interactive -RunLevel Limited; \
$s=New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Minutes 20); \
Register-ScheduledTask -TaskName $n -Action $a -Principal $p -Settings $s -Force | Out-Null; \
try {{ Start-ScheduledTask -TaskName $n; $i=0; do {{ Start-Sleep 1; $i++; $t=Get-ScheduledTask -TaskName $n }} while ($i -lt 1230 -and ($t.State -eq 'Running' -or $t.State -eq 'Queued' -or $i -lt 3)); \
$r=(Get-ScheduledTaskInfo -TaskName $n).LastTaskResult }} finally {{ Unregister-ScheduledTask -TaskName $n -Confirm:$false }}; \
if ($r -gt 2147483647) {{ $r=[int]($r - 4294967296) }}; exit $r"
    )
}

/// What an exit code of winget means. `Ok(true)` is done, `Ok(false)` was already so.
pub fn outcome(code: i32) -> Result<bool, String> {
    match code as u32 {
        0 => Ok(true),
        // Installed already, or nothing newer.
        0x8A15_0061 | 0x8A15_010D | 0x8A15_002B => Ok(false),
        0x8A15_0014 => Err("was not found".into()),
        0x8A15_0101 => Err("is open. Close it and try again".into()),
        0x8A15_0109 => Ok(true), // ready after a restart
        0x8A15_010A => Err("needs a restart of the PC first".into()),
        0x8A15_010C => Err("was cancelled in its own window".into()),
        0x8A15_0056 => Err("does not allow being installed by a program with administrator rights".into()),
        0x8A15_0011 => Err("has a file that does not match its checksum, so it was not installed".into()),
        0x8A15_0006 => Err("has an installer that stopped with an error. Restart the PC and try again".into()),
        0x8019_0193 | 0x8019_0194 => Err("could not be downloaded, because its maker's server said no. Try again later, or from the maker's own page".into()),
        c => Err(format!("failed (code 0x{c:08X})")),
    }
}

#[cfg(windows)]
mod real {
    use super::*;
    use crate::job;
    use std::path::PathBuf;

    /// winget itself, in the protected folder for Store apps when it can run from there.
    pub fn find() -> Result<PathBuf, String> {
        static FOUND: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
        FOUND
            .get_or_init(|| {
                let works = |p: &PathBuf| job::run(p, &["--version"]).is_ok_and(|(c, t)| c == 0 && t.trim().starts_with('v'));
                let version = |n: &str| n.split('_').nth(1).map(|v| v.split('.').filter_map(|x| x.parse::<u32>().ok()).collect::<Vec<_>>());
                let store = std::env::var_os("ProgramFiles").map(|p| PathBuf::from(p).join("WindowsApps"));
                let mut dirs: Vec<_> = store
                    .and_then(|s| std::fs::read_dir(s).ok())
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
                    .filter(|(n, _)| n.starts_with("Microsoft.DesktopAppInstaller_") && n.ends_with("__8wekyb3d8bbwe"))
                    .collect();
                dirs.sort_by_key(|(n, _)| std::cmp::Reverse(version(n)));
                let own = dirs.into_iter().map(|(_, p)| p.join("winget.exe")).find(works);
                own.or_else(|| std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Microsoft\\WindowsApps\\winget.exe")).filter(works))
            })
            .clone()
            .ok_or_else(|| "winget was not found. Update \"App Installer\" in the Microsoft Store and try again.".to_string())
    }

    /// `names` is what Windows lists. winget adds what it knows, and is not needed.
    pub fn list(names: &[String]) -> Result<Vec<Package>, String> {
        Ok(match exported() {
            Ok(have) => mark(names).into_iter().map(|mut p| { p.installed |= have.contains(&p.id.to_lowercase()); p }).collect(),
            Err(_) => mark(names),
        })
    }

    fn exported() -> Result<BTreeSet<String>, String> {
        let file = std::env::temp_dir().join(format!("astral-winget-{}.json", std::process::id()));
        // Its exit code also complains about programs it does not know, so the file decides.
        job::run(&find()?, &["export", "--output", &file.display().to_string(), "--source", "winget", "--accept-source-agreements", "--disable-interactivity"])?;
        let have = parse_export(&std::fs::read_to_string(&file).unwrap_or_default());
        let _ = std::fs::remove_file(&file);
        Ok(have)
    }

    pub fn upgrades() -> Result<Vec<Newer>, String> {
        let (_, text) = job::run(&find()?, &["upgrade", "--source", "winget", "--accept-source-agreements", "--disable-interactivity"])?;
        Ok(parse_upgrades(&text))
    }

    /// Whether Windows lists the program now.
    fn seen(id: &str) -> bool {
        let names: Vec<String> = crate::programs::scan(&crate::real::WinRegistry, &|n| std::env::var(n).ok()).unwrap_or_default().into_iter().map(|p| p.name).collect();
        mark(&names).iter().any(|p| p.id == id && p.installed)
    }

    /// One after the other. A program that fails does not stop the rest.
    pub fn each(items: &[(String, String)], upgrade: bool) -> Result<String, String> {
        let tool = find()?;
        let (mut done, mut failed) = (0, Vec::new());
        for (n, (id, name)) in items.iter().enumerate() {
            job::step(format!("{name} ({} of {})", n + 1, items.len()));
            let mut args = if upgrade { upgrade_args(id) } else { install_args(id) };
            let place = packages().iter().find(|p| p.id == *id && !upgrade).and_then(|p| p.place.as_deref()).map(|p| p.replace("%ProgramFiles(x86)%", &std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| "C:\\Program Files (x86)".into())));
            if let Some(p) = &place {
                args.extend(["--location", p]);
            }
            if packages().iter().any(|p| p.id == *id && p.window) {
                args.iter_mut().filter(|a| **a == "--silent").for_each(|a| *a = "--interactive");
                // winget does not allow both.
                args.retain(|a| *a != "--disable-interactivity");
            }
            let (mut code, _) = job::run(&tool, &args)?;
            if code == NOT_AS_ADMIN {
                if let Some(ps) = crate::native::system_program("powershell") {
                    code = job::run(&ps, &["-NoProfile", "-NonInteractive", "-Command", &as_person_script(&args)])?.0;
                }
            }
            match outcome(code) {
                Ok(_) => done += 1,
                // Some installers, Logitech's among them, end with an error although the program is there.
                Err(_) if code == INSTALLER_ERROR && !upgrade && seen(id) => done += 1,
                Err(e) => failed.push(format!("{name} {e}.")),
            }
        }
        let what = if upgrade { "updated" } else { "installed" };
        let text = format!("{done} {} {what}.", if done == 1 { "program" } else { "programs" });
        if failed.is_empty() { Ok(text) } else { Err(format!("{text} {}", failed.join(" "))) }
    }
}
#[cfg(windows)]
pub use real::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_are_recognised_by_the_name_windows_lists() {
        for (id, name) in [
            ("Guru3D.Afterburner", "MSI Afterburner 4.6.6"), ("Valve.Steam", "Steam"), ("Mozilla.Firefox", "Mozilla Firefox (x64 sv-SE)"), ("7zip.7zip", "7-Zip 25.01 (x64)"), ("VideoLAN.VLC", "VLC media player"),
            ("Discord.Discord", "Discord"), ("OBSProject.OBSStudio", "OBS Studio"), ("REALiX.HWiNFO", "HWiNFO® 64"), ("REALiX.HWiNFO", "HWiNFO64 Version 8.30"), ("CPUID.CPU-Z", "CPUID CPU-Z 2.16"), ("Notepad++.Notepad++", "Notepad++ (64-bit x64)"),
            ("Microsoft.VisualStudioCode", "Microsoft Visual Studio Code (User)"), ("Microsoft.PowerToys", "PowerToys (Preview) x64"), ("Zoom.Zoom", "Zoom Workplace (64-bit)"), ("TheDocumentFoundation.LibreOffice", "LibreOffice 25.8.1.1"),
            ("Microsoft.VCRedist.2015+.x64", "Microsoft Visual C++ 2015-2022 Redistributable (x64) - 14.44.35211"), ("Microsoft.VCRedist.2015+.x86", "Microsoft Visual C++ v14 Redistributable (x86) - 14.50.35719"),
            ("Microsoft.DotNet.DesktopRuntime.8", "Microsoft Windows Desktop Runtime - 8.0.22 (x64)"), ("Intel.IntelDriverAndSupportAssistant", "Intel® Driver & Support Assistant"), ("ElectronicArts.EADesktop", "EA app"), ("GIMP.GIMP.3", "GIMP 3.0.6"),
            ("Opera.OperaGX", "Opera GX Stable 142.0.6098.68"), ("Opera.Opera", "Opera Stable 142.0.6098.63"), ("Git.Git", "Git"), ("Git.Git", "Git version 2.44.0"), ("GitHub.GitHubDesktop", "GitHub Desktop"), ("Roblox.Roblox", "Roblox Player for Anna"),
        ] {
            let on: Vec<_> = mark(&[name.to_string()]).into_iter().filter(|p| p.installed).map(|p| p.id).collect();
            assert_eq!(on, [id], "{name}");
        }
        for name in ["Steam Link", "Discord PTB", "Microsoft Visual C++ 2012 Redistributable (x64) - 11.0.61030", "Microsoft Windows Desktop Runtime - 9.0.1 (x64)", "Everything Toolbar", "Signalizer", "GIMP 2.10.38", ""] {
            assert!(mark(&[name.to_string()]).iter().all(|p| !p.installed), "{name}");
        }
        assert!(packages().iter().all(|p| !p.find.is_empty() && p.find.iter().all(|f| f.len() > 2)));
    }

    #[test]
    fn a_program_that_refuses_administrators_is_installed_as_the_person() {
        let s = as_person_script(&install_args("Spotify.Spotify"));
        assert!(s.contains("& winget.exe install --id Spotify.Spotify --exact") && s.contains("RunLevel Limited") && s.contains("Unregister-ScheduledTask"));
        assert!(!as_person_script(&["a'; calc; \""]).contains("a';"));
        assert!(packages().iter().filter_map(|p| p.place.as_ref()).all(|p| p.starts_with("%ProgramFiles")));
    }

    #[test]
    fn the_shipped_programs_are_unique() {
        let (mut ids, mut titles) = (BTreeSet::new(), BTreeSet::new());
        for p in packages() {
            assert!(id_ok(&p.id) && ids.insert(p.id.to_lowercase()), "{}", p.id);
            assert!(!p.title.is_empty() && !p.sub.is_empty() && !p.group.is_empty() && titles.insert(p.title.to_lowercase()), "{}", p.title);
        }
        for bad in ["--all", "a b.c", "x", "a.b;c", ".ab.c", "a.b\"", ""] {
            assert!(!id_ok(bad), "{bad}");
        }
    }

    #[test]
    fn updates_are_read_in_any_language() {
        let en = "   - \r   \\ \rName               Id                      Version  Available Source\r\n----------------------------------------------------------------------\r\n7-Zip 24.08 (x64)  7zip.7zip               24.08    26.06     winget\r\nBig Program Name … Very.Long.Id.That.Is.C… 1.0      2.0       winget\r\nVLC                VideoLAN.VLC            < 3.0.20 3.0.21    winget\r\n3 upgrades available.\r\n";
        let got = parse_upgrades(en);
        assert_eq!(got.iter().map(|n| (n.id.as_str(), n.version.as_str(), n.available.as_str())).collect::<Vec<_>>(), [("7zip.7zip", "24.08", "26.06"), ("VideoLAN.VLC", "< 3.0.20", "3.0.21")]);
        assert_eq!(got[0].name, "7-Zip 24.08 (x64)");
        let sv = "Namn         ID           Version Tillgänglig Källa\n--------------------------------------------------\nÅäö program  Ab.Program   1.0     1.1         winget\n";
        assert_eq!(parse_upgrades(sv)[0].name, "Åäö program");
        // Wide letters take two places in the table.
        let ja = "名前      ID         バージョン 利用可能 ソース\n------------------------------------------------\n漢字      Ab.Kanji   1.0        2.0      winget\n";
        assert_eq!(parse_upgrades(ja)[0].available, "2.0");
        assert!(parse_upgrades("No installed package found matching input criteria.").is_empty() && parse_upgrades("").is_empty());
    }

    #[test]
    fn installed_ids_come_from_the_export() {
        let ids = parse_export(r#"{"Sources":[{"Packages":[{"PackageIdentifier":"Valve.Steam"},{"PackageIdentifier":"Git.Git"}]},{}]}"#);
        assert!(ids.contains("valve.steam") && ids.len() == 2);
        assert!(parse_export("junk").is_empty());
        assert_eq!(outcome(0), Ok(true));
        assert_eq!(outcome(0x8A15_002Bu32 as i32), Ok(false));
        assert!(outcome(5).unwrap_err().contains("0x00000005"));
    }
}
