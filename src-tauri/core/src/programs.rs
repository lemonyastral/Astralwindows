//! The programs installed on this PC, their own uninstallers, and what those leave behind.
//!
//! Astral never decides from text sent by the page: a program is looked up again in the registry each time.

use crate::types::{Hive, RawVal, Registry};
use serde::Serialize;
use std::path::{Path, PathBuf};

const UNINSTALL: &str = "Microsoft\\Windows\\CurrentVersion\\Uninstall";

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Program {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    /// 0 when the program does not say.
    pub bytes: u64,
    /// Why it cannot be uninstalled here.
    pub locked: Option<String>,
    #[serde(skip)]
    location: String,
    #[serde(skip)]
    command: Option<Command>,
    /// Installed for one person. That part of the registry can be written by any program, so it must not run as administrator.
    #[serde(skip)]
    personal: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Windows Installer, by product code.
    Msi(String),
    Exe { path: String, args: String },
}

fn guid(t: &str) -> Option<String> {
    let a = t.find('{')?;
    let g = t.get(a..a + 38)?;
    let ok = g.bytes().enumerate().all(|(i, b)| match i {
        0 => b == b'{',
        37 => b == b'}',
        9 | 14 | 19 | 24 => b == b'-',
        _ => b.is_ascii_hexdigit(),
    });
    ok.then(|| g.to_string())
}

/// Replaces `%ProgramFiles%` and the like.
fn expand(t: &str, var: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = t;
    while let Some(a) = rest.find('%') {
        let Some(b) = rest[a + 1..].find('%') else { break };
        let name = &rest[a + 1..a + 1 + b];
        out.push_str(&rest[..a]);
        match var(name) {
            Some(v) if !name.is_empty() => out.push_str(&v),
            _ => out.push_str(&rest[a..a + b + 2]),
        }
        rest = &rest[a + b + 2..];
    }
    out + rest
}

/// Reads an `UninstallString`. Many programs forget the quotes around a path with spaces.
pub fn parse_command(text: &str, var: &dyn Fn(&str) -> Option<String>) -> Option<Command> {
    let t = expand(text.trim(), var);
    let (path, args) = if let Some(r) = t.strip_prefix('"') {
        let e = r.find('"')?;
        (r[..e].to_string(), r[e + 1..].trim().to_string())
    } else {
        let lower = t.to_ascii_lowercase();
        let mut from = 0;
        let end = loop {
            let e = lower[from..].find(".exe")? + from + 4;
            if matches!(lower.as_bytes().get(e), None | Some(b' ' | b'\t')) {
                break e;
            }
            from = e;
        };
        (t[..end].to_string(), t[end..].trim().to_string())
    };
    let file = path.rsplit(['\\', '/']).next()?.to_ascii_lowercase();
    if file == "msiexec.exe" || file == "msiexec" {
        return guid(&args).map(Command::Msi);
    }
    // A bare name would be looked for in many places, so a full local path is required. Windows' own rundll32 is found by Astral.
    let b = path.as_bytes();
    let full = b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/');
    if file.ends_with(".exe") && !path.contains("..") && (full || path.eq_ignore_ascii_case("rundll32.exe")) {
        return Some(Command::Exe { path, args });
    }
    None
}

fn text<R: Registry>(r: &R, h: Hive, key: &str, name: &str) -> String {
    match r.read(h, key, name) {
        Ok(Some(RawVal::Str(t) | RawVal::ExpandStr(t))) => t.trim().to_string(),
        _ => String::new(),
    }
}
fn number<R: Registry>(r: &R, h: Hive, key: &str, name: &str) -> u32 {
    match r.read(h, key, name) {
        Ok(Some(RawVal::Dword(n))) => n,
        _ => 0,
    }
}

/// Every program Windows lists, by name.
pub fn scan<R: Registry>(r: &R, var: &dyn Fn(&str) -> Option<String>) -> Result<Vec<Program>, String> {
    // OneDrive has its own place in Astral, so it is not shown twice.
    Ok(everything(r, var)?.into_iter().filter(|p| !p.is_onedrive()).collect())
}

#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn onedrive<R: Registry>(r: &R, var: &dyn Fn(&str) -> Option<String>) -> Option<Program> {
    everything(r, var).ok()?.into_iter().find(Program::is_onedrive)
}

impl Program {
    fn is_onedrive(&self) -> bool {
        self.name.eq_ignore_ascii_case("Microsoft OneDrive")
    }
}

fn everything<R: Registry>(r: &R, var: &dyn Fn(&str) -> Option<String>) -> Result<Vec<Program>, String> {
    let mut out: Vec<Program> = Vec::new();
    let places = [("m", Hive::Hklm, format!("SOFTWARE\\{UNINSTALL}")), ("w", Hive::Hklm, format!("SOFTWARE\\WOW6432Node\\{UNINSTALL}")), ("u", Hive::Hkcu, format!("Software\\{UNINSTALL}"))];
    for (tag, h, root) in places {
        for sub in r.list_subkeys(h, &root).unwrap_or_default() {
            let key = format!("{root}\\{sub}");
            let get = |n: &str| text(r, h, &key, n);
            let name = get("DisplayName");
            let kind = get("ReleaseType").to_ascii_lowercase();
            if name.is_empty() || number(r, h, &key, "SystemComponent") == 1 || !get("ParentKeyName").is_empty() || kind.contains("update") || kind.contains("hotfix") {
                continue;
            }
            let lower = name.to_ascii_lowercase();
            // Edge has its own place, and Edge Update keeps WebView2 safe.
            if lower == "microsoft edge" || lower == "microsoft edge update" || lower == "astral windows tool" {
                continue;
            }
            let command = if number(r, h, &key, "WindowsInstaller") == 1 { guid(&sub).map(Command::Msi) } else { None }.or_else(|| parse_command(&get("UninstallString"), var));
            let locked = if lower.contains("webview2 runtime") {
                Some("Astral and many other programs draw their windows with this.".to_string())
            } else if number(r, h, &key, "NoRemove") == 1 {
                Some("Its maker does not allow it to be uninstalled.".to_string())
            } else if command.is_none() {
                Some("It has no uninstaller that can be used.".to_string())
            } else {
                None
            };
            let p = Program {
                id: format!("{tag}:{sub}"),
                name,
                publisher: get("Publisher"),
                version: get("DisplayVersion"),
                bytes: number(r, h, &key, "EstimatedSize") as u64 * 1024,
                locked,
                location: expand(get("InstallLocation").trim_matches('"'), var),
                command,
                personal: tag == "u",
            };
            // The same program can be listed twice, for 32 and 64 bits.
            if !out.iter().any(|o| o.name == p.name && o.version == p.version && (o.command == p.command || p.command.is_none())) {
                out.push(p);
            }
        }
    }
    out.sort_by_key(|p| p.name.to_lowercase());
    Ok(out)
}

pub fn find<R: Registry>(r: &R, var: &dyn Fn(&str) -> Option<String>, id: &str) -> Result<Program, String> {
    let p = scan(r, var)?.into_iter().find(|p| p.id == id).ok_or("This program is not installed any more.")?;
    match &p.locked {
        Some(why) => Err(format!("{} cannot be uninstalled here. {why}", p.name)),
        None => Ok(p),
    }
}

pub fn is_installed<R: Registry>(r: &R, id: &str) -> bool {
    let (h, root, sub) = match id.split_once(':') {
        Some(("m", s)) => (Hive::Hklm, "SOFTWARE\\", s),
        Some(("w", s)) => (Hive::Hklm, "SOFTWARE\\WOW6432Node\\", s),
        Some(("u", s)) => (Hive::Hkcu, "Software\\", s),
        _ => return false,
    };
    !text(r, h, &format!("{root}{UNINSTALL}\\{sub}"), "DisplayName").is_empty()
}

/// PowerShell that starts a program as the signed-in person instead of as administrator, by asking the desktop to do it.
pub fn as_user_script(path: &str, args: &str) -> String {
    let q = |t: &str| t.replace('\'', "''").replace(['\u{2018}', '\u{2019}', '\u{201a}', '\u{201b}'], "''");
    format!(
        "$ErrorActionPreference='Stop'; $h = 0; $s = New-Object -ComObject Shell.Application; \
$d = $s.Windows().FindWindowSW(0, 0, 8, [ref]$h, 1); $d.Document.Application.ShellExecute('{}', '{}', '', 'open', 1)",
        q(path),
        q(args)
    )
}

/// Starts the program's own uninstaller, with its own window.
#[cfg(windows)]
pub fn start(p: &Program, sh: &dyn crate::types::Shell) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let system = |n: &str| crate::native::system_program(n).ok_or_else(|| format!("{n} was not found on this PC."));
    let (path, args) = match p.command.as_ref().ok_or("It has no uninstaller that can be used.")? {
        Command::Msi(g) => (system("msiexec")?, format!("/x {g}")),
        Command::Exe { path, args } if path.eq_ignore_ascii_case("rundll32.exe") => (system("rundll32")?, args.clone()),
        Command::Exe { path, args } => (PathBuf::from(path), args.clone()),
    };
    if !path.is_file() {
        return Err(format!("The uninstaller of {} is gone. Install the program again and then uninstall it.", p.name));
    }
    if p.personal {
        let out = sh.run("powershell", &["-NoProfile", "-NonInteractive", "-Command", &as_user_script(&path.display().to_string(), &args)])?;
        return if out.ok { Ok(()) } else { Err(format!("Windows would not start the uninstaller of {}.", p.name)) };
    }
    let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
    std::process::Command::new(&path).raw_arg(args).current_dir(dir).spawn().map(|_| ()).map_err(|e| format!("Could not start the uninstaller of {}: {e}", p.name))
}

// ---------- what is left ----------

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Leftover {
    pub path: String,
    pub bytes: u64,
    /// Can hold saved games or settings somebody wants to keep.
    pub personal: bool,
}

/// `Astro Studio 2.1 (x64)` is `astro studio` on disk as often as not.
fn short_name(name: &str) -> String {
    let cut = name.split(['(', '[']).next().unwrap_or(name);
    let mut words: Vec<&str> = cut.split_whitespace().collect();
    while words.len() > 1 && words.last().is_some_and(|w| w.eq_ignore_ascii_case("version") || w.trim_start_matches(['v', 'V']).chars().all(|c| c.is_ascii_digit() || c == '.')) {
        words.pop();
    }
    words.join(" ")
}

/// Folders that many programs share. Never offered, whatever a program calls itself.
const SHARED: &[&str] = &[
    "microsoft", "windows", "common files", "google", "adobe", "nvidia", "nvidia corporation", "amd", "intel", "apple", "steam", "steamapps", "epic games", "riot games", "ubisoft", "ea games", "electronic arts", "temp", "packages", "programs", "package cache", "windowsapps", "windows nt",
    "windows defender", "internet explorer", "modifiablewindowsapps", "mozilla", "oracle", "java", "dotnet", "local", "roaming", "program files", "program files (x86)", "programdata", "users", "games", "microsoft visual studio", "reference assemblies", "msbuild", "game", "launcher", "python", "node", "git",
];

/// Finds folders the uninstaller left. `roots` are Program Files and the like, with `true` for the ones that hold people's own data.
pub fn leftovers(p: &Program, others: &[Program], roots: &[(PathBuf, bool)]) -> Vec<Leftover> {
    let same = |a: &Path, b: &Path| a.as_os_str().eq_ignore_ascii_case(b.as_os_str());
    let inside = |a: &Path, dir: &Path| a.to_string_lossy().to_lowercase().starts_with(&(dir.to_string_lossy().to_lowercase() + std::path::MAIN_SEPARATOR_STR));
    let mut names = vec![p.name.clone(), short_name(&p.name)];
    names.retain(|n| n.chars().count() >= 3 && !SHARED.contains(&n.to_lowercase().as_str()) && !n.contains(['\\', '/', ':', '*', '?']) && !n.starts_with('.'));
    names.dedup();

    let mut found: Vec<(PathBuf, bool)> = Vec::new();
    for (root, personal) in roots {
        for n in &names {
            found.push((root.join(n), *personal));
            let maker = p.publisher.trim();
            if maker.chars().count() >= 2 && !maker.contains(['\\', '/', ':', '*', '?']) && !maker.starts_with('.') {
                found.push((root.join(maker).join(n), *personal));
            }
        }
    }
    let place = PathBuf::from(p.location.trim_end_matches(['\\', '/']));
    // Its own folder, but only somewhere programs normally live, and never a folder others share.
    if roots.iter().any(|(r, _)| inside(&place, r)) && !place.file_name().is_none_or(|n| SHARED.contains(&n.to_string_lossy().to_lowercase().as_str())) {
        found.push((place, false));
    }

    let mut out: Vec<Leftover> = Vec::new();
    for (path, personal) in found {
        let real = std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir() && !crate::junk::is_reparse(&m));
        let used = others.iter().any(|o| {
            let l = PathBuf::from(o.location.trim_end_matches(['\\', '/']));
            !o.location.is_empty() && o.id != p.id && (same(&l, &path) || inside(&l, &path))
        });
        if real && !used && !out.iter().any(|l| same(Path::new(&l.path), &path) || inside(&path, Path::new(&l.path))) {
            out.push(Leftover { bytes: folder_bytes(&path), path: path.display().to_string(), personal });
        }
    }
    out
}

/// Links are not followed, and a folder that cannot be read counts as nothing.
pub fn folder_bytes(dir: &Path) -> u64 {
    let mut total = 0;
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            match e.path().symlink_metadata() {
                Ok(m) if crate::junk::is_reparse(&m) => {}
                Ok(m) if m.is_dir() => todo.push(e.path()),
                Ok(m) => total += m.len(),
                Err(_) => {}
            }
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::MemReg;

    fn no(_: &str) -> Option<String> {
        None
    }
    fn exe(p: &str, a: &str) -> Option<Command> {
        Some(Command::Exe { path: p.into(), args: a.into() })
    }
    const G: &str = "{90160000-008C-0000-1000-0000000FF1CE}";

    fn reg(rows: &[(Hive, &str, &str, &[(&str, &str)])]) -> MemReg {
        let mut r = MemReg::default();
        for (h, soft, sub, vals) in rows {
            for (n, v) in *vals {
                let v = v.parse::<u32>().map(RawVal::Dword).unwrap_or_else(|_| RawVal::Str(v.to_string()));
                r.put(*h, &format!("{soft}\\{UNINSTALL}\\{sub}"), n, v);
            }
        }
        r
    }

    #[test]
    fn uninstall_commands_are_read_as_programs_write_them() {
        for (t, want) in [
            (r#""C:\Program Files\A B\unins000.exe" /SILENT"#, exe(r"C:\Program Files\A B\unins000.exe", "/SILENT")),
            (r"C:\Program Files\A B\uninstall.exe", exe(r"C:\Program Files\A B\uninstall.exe", "")),
            (r"C:\Tools\my.exe.old\u.exe --all", exe(r"C:\Tools\my.exe.old\u.exe", "--all")),
            (r"%ProgramFiles%\X\u.exe /S", exe(r"C:\PF\X\u.exe", "/S")),
            (r"RunDll32.exe C:\a\b.dll,Remove", exe("RunDll32.exe", r"C:\a\b.dll,Remove")),
            (&format!("MsiExec.exe /I{G}"), Some(Command::Msi(G.into()))),
            (&format!(r#""C:\Windows\System32\msiexec.exe" /x {G} /qb"#), Some(Command::Msi(G.into()))),
            ("uninstall.exe", None),
            (r"\\server\share\u.exe", None),
            (r"C:\a\..\b\u.exe", None),
            ("MsiExec.exe /X{nonsense}", None),
            (r"C:\a\u.bat", None),
            ("\"", None),
            ("", None),
        ] {
            assert_eq!(parse_command(t, &|n| (n == "ProgramFiles").then(|| r"C:\PF".to_string())), want, "{t}");
        }
    }

    #[test]
    fn the_list_has_real_programs_once_each() {
        let r = reg(&[
            (Hive::Hklm, "SOFTWARE", "Zed", &[("DisplayName", "Zed"), ("UninstallString", r"C:\z\u.exe"), ("EstimatedSize", "2048"), ("Publisher", "Z")]),
            (Hive::Hklm, "SOFTWARE\\WOW6432Node", "Zed", &[("DisplayName", "Zed"), ("UninstallString", r"C:\z\u.exe")]),
            (Hive::Hklm, "SOFTWARE", G, &[("DisplayName", "Msi thing"), ("WindowsInstaller", "1")]),
            (Hive::Hklm, "SOFTWARE", "Hidden", &[("DisplayName", "Driver bits"), ("SystemComponent", "1"), ("UninstallString", r"C:\d\u.exe")]),
            (Hive::Hklm, "SOFTWARE", "KB1", &[("DisplayName", "Update"), ("ParentKeyName", "Office"), ("UninstallString", r"C:\d\u.exe")]),
            (Hive::Hklm, "SOFTWARE", "Fixed", &[("DisplayName", "Fixed"), ("NoRemove", "1"), ("UninstallString", r"C:\f\u.exe")]),
            (Hive::Hklm, "SOFTWARE", "Nameless", &[("UninstallString", r"C:\n\u.exe")]),
            (Hive::Hklm, "SOFTWARE\\WOW6432Node", "Microsoft Edge", &[("DisplayName", "Microsoft Edge"), ("UninstallString", r"C:\e\setup.exe")]),
            (Hive::Hklm, "SOFTWARE\\WOW6432Node", "EW", &[("DisplayName", "Microsoft Edge WebView2 Runtime"), ("UninstallString", r"C:\e\setup.exe")]),
            (Hive::Hkcu, "Software", "chat", &[("DisplayName", "chat app"), ("UninstallString", r#""C:\Users\me\chat\Update.exe" --uninstall"#)]),
        ]);
        let list = scan(&r, &no).unwrap();
        assert_eq!(list.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["chat app", "Fixed", "Microsoft Edge WebView2 Runtime", "Msi thing", "Zed"]);
        assert!(list[0].personal && !list[4].personal);
        assert_eq!(list[4].bytes, 2048 * 1024);
        assert_eq!(list.iter().filter(|p| p.locked.is_some()).count(), 2);
        // The test registry gives key names in small letters.
        let g = G.to_lowercase();
        assert_eq!(find(&r, &no, &format!("m:{g}")).unwrap().command, Some(Command::Msi(g)));
        assert!(find(&r, &no, "m:fixed").is_err() && find(&r, &no, "w:ew").is_err() && find(&r, &no, "m:hidden").is_err() && find(&r, &no, "x").is_err());
        assert!(is_installed(&r, "u:chat") && !is_installed(&r, "m:chat") && !is_installed(&r, "chat"));
    }

    #[test]
    fn quotes_cannot_break_out_of_the_start_script() {
        let s = as_user_script(r"C:\it's\u.exe", "a'; calc; '\u{2019}");
        assert!(s.contains(r"ShellExecute('C:\it''s\u.exe', 'a''; calc; ''''', "), "{s}");
    }

    #[test]
    fn names_lose_their_version() {
        for (a, b) in [("Astro Studio 2.1 (x64)", "Astro Studio"), ("7-Zip 24.08 (x64)", "7-Zip"), ("Tool version 3", "Tool"), ("Portal 2", "Portal"), ("2048", "2048")] {
            assert_eq!(short_name(a), b);
        }
    }

    #[test]
    fn only_the_programs_own_folders_are_offered() {
        let root = std::env::temp_dir().join(format!("astral-left-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (pf, data) = (root.join("PF"), root.join("Data"));
        for d in ["PF/Astro Studio/bin", "PF/Maker/Astro Studio", "PF/Other", "PF/Microsoft", "Data/Astro Studio", "PF/Host/plugins/x"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        std::fs::write(pf.join("Astro Studio/bin/a"), [0; 10]).unwrap();
        let program = |name: &str, publisher: &str, location: &Path| Program { id: name.into(), name: name.into(), publisher: publisher.into(), version: String::new(), bytes: 0, locked: None, location: location.display().to_string(), command: None, personal: false };
        let roots = [(pf.clone(), false), (data.clone(), true)];
        let p = program("Astro Studio 2.1", "Maker", &pf.join("Astro Studio"));
        let got = leftovers(&p, &[p.clone()], &roots);
        assert_eq!(got.iter().map(|l| (l.path.clone(), l.bytes, l.personal)).collect::<Vec<_>>(), [(pf.join("Astro Studio").display().to_string(), 10, false), (pf.join("Maker/Astro Studio").display().to_string(), 0, false), (data.join("Astro Studio").display().to_string(), 0, true)]);
        // Another program lives inside: not a leftover.
        let guest = program("Guest", "", &pf.join("Host/plugins/x"));
        assert!(leftovers(&program("Host", "", &pf.join("Host")), &[guest], &roots).is_empty());
        // Shared or silly places are never offered.
        for p in [program("Microsoft", "", &pf.join("Microsoft")), program("X1", "", &pf), program("..", "..", Path::new("")), program("Other", "", &root)] {
            let l = leftovers(&p, &[], &roots);
            assert!(l.iter().all(|l| l.path.ends_with("Other")), "{l:?}");
        }
        let _ = std::fs::remove_dir_all(root);
    }
}
