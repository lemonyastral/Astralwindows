//! Looks for a newer Astral on GitHub, downloads it, checks it and starts its installer.
//!
//! Only this project's own releases are ever used, only over HTTPS, and a file is started
//! only when its SHA-256 matches the one GitHub lists for it.

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

const LATEST: &str = "https://api.github.com/repos/lemonyastral/Astralwindows/releases/latest";
/// Where every download must come from.
const HOME: &str = "https://github.com/lemonyastral/Astralwindows/releases/download/";
/// The release workflow always uses this name, so the website can link to the newest one.
pub const INSTALLER: &str = "Astral-Windows-Tool-Setup.exe";
/// Far above the real size. Stops a wrong file from filling the disk.
const MAX_BYTES: u64 = 300 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Update {
    pub version: String,
    /// What is new, as written on GitHub.
    pub notes: String,
    pub bytes: u64,
    pub published: String,
    #[serde(skip)]
    url: String,
    #[serde(skip)]
    sha256: String,
}

fn parts(v: &str) -> Option<[u64; 3]> {
    let mut it = v.trim().trim_start_matches('v').split('.');
    let mut n = || it.next()?.parse().ok();
    let r = [n()?, n()?, n()?];
    it.next().is_none().then_some(r)
}

/// `true` when `new` is a later version than `old`. Anything that is not `1.2.3` is never newer.
pub fn is_newer(new: &str, old: &str) -> bool {
    matches!((parts(new), parts(old)), (Some(a), Some(b)) if a > b)
}

/// Reads GitHub's answer. `None` means that this Astral is already the newest.
pub fn read_release(json: &str, current: &str) -> Result<Option<Update>, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|_| "GitHub gave an answer Astral does not understand.".to_string())?;
    let text = |v: &serde_json::Value, k: &str| v[k].as_str().unwrap_or_default().to_string();
    let tag = text(&v, "tag_name");
    if v["draft"] == true || v["prerelease"] == true || !is_newer(&tag, current) {
        return Ok(None);
    }
    let version = tag.trim_start_matches('v').to_string();
    let asset = v["assets"].as_array().and_then(|a| a.iter().find(|a| a["name"] == INSTALLER));
    let asset = asset.ok_or_else(|| format!("Version {version} has no installer yet. Try again later."))?;
    let url = text(asset, "browser_download_url");
    let sha256 = text(asset, "digest").strip_prefix("sha256:").unwrap_or_default().to_ascii_lowercase();
    if url != format!("{HOME}{tag}/{INSTALLER}") {
        return Err("The update does not come from Astral's own page, so it was not used.".into());
    }
    if sha256.len() != 64 || !sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("The update has no checksum, so it was not used.".into());
    }
    Ok(Some(Update { version, notes: text(&v, "body"), bytes: asset["size"].as_u64().unwrap_or(0), published: text(&v, "published_at"), url, sha256 }))
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(true)
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_recv_response(Some(Duration::from_secs(20)))
        .timeout_global(Some(Duration::from_secs(1800)))
        .user_agent("Astral-Windows-Tool")
        .build()
        .into()
}

pub fn check(current: &str) -> Result<Option<Update>, String> {
    match agent().get(LATEST).header("Accept", "application/vnd.github+json").call() {
        Ok(mut r) => read_release(&r.body_mut().read_to_string().map_err(|e| format!("Could not read GitHub's answer: {e}"))?, current),
        // No release has been published yet.
        Err(ureq::Error::StatusCode(404)) => Ok(None),
        Err(ureq::Error::StatusCode(403 | 429)) => Err("GitHub has had too many questions from this network. Try again in an hour.".into()),
        Err(e) => Err(format!("Could not reach GitHub: {e}")),
    }
}

/// A checked installer. While this lives, no other program can change the file.
#[derive(Debug)]
pub struct Installer {
    path: PathBuf,
    _lock: File,
}

/// Opens a file so that others may read it but not write, rename or delete it (on Windows).
fn open_locked(path: &Path) -> std::io::Result<File> {
    let mut o = std::fs::OpenOptions::new();
    o.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        o.share_mode(1); // FILE_SHARE_READ
    }
    o.open(path)
}

fn save(mut from: impl Read, to: &Path, total: u64, mut progress: impl FnMut(u64)) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("The download stopped: {e}");
    let mut file = File::create(to).map_err(|e| format!("Could not save the update: {e}"))?;
    let mut buf = vec![0u8; 64 * 1024];
    let mut done = 0u64;
    loop {
        let n = from.read(&mut buf).map_err(fail)?;
        if n == 0 {
            break;
        }
        done += n as u64;
        if done > MAX_BYTES {
            return Err("The update is far too big, so it was not used.".into());
        }
        file.write_all(&buf[..n]).map_err(fail)?;
        progress(done);
    }
    if total > 0 && done != total {
        return Err("The download stopped before it was complete. Try again.".into());
    }
    file.sync_all().map_err(fail)
}

/// Locks the file first and checks it after, so that it cannot be swapped in between.
fn verify(path: &Path, sha256: &str) -> Result<Installer, String> {
    let mut lock = open_locked(path).map_err(|e| format!("Could not open the update: {e}"))?;
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        match lock.read(&mut buf).map_err(|e| format!("Could not read the update: {e}"))? {
            0 => break,
            n => hash.update(&buf[..n]),
        }
    }
    let got: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if got != sha256 {
        drop(lock);
        let _ = std::fs::remove_file(path);
        return Err("The downloaded file is not the one GitHub lists, so it was deleted. Try again.".into());
    }
    let _ = lock.seek(SeekFrom::Start(0));
    Ok(Installer { path: path.to_path_buf(), _lock: lock })
}

/// Downloads and checks the update. `progress` gets the number of bytes so far.
pub fn download(u: &Update, dir: &Path, progress: impl FnMut(u64)) -> Result<Installer, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Could not save the update: {e}"))?;
    let path = dir.join(format!("Astral-{}-Setup.exe", u.version));
    let r = agent().get(&u.url).call().map_err(|e| format!("Could not download the update: {e}"))?;
    if let Err(e) = save(r.into_body().into_reader(), &path, u.bytes, progress) {
        let _ = std::fs::remove_file(&path);
        return Err(e);
    }
    verify(&path, &u.sha256)
}

/// Uses an installer that is already on this PC. Only for tests of [`start`].
pub fn local(path: &Path, sha256: &str) -> Result<Installer, String> {
    verify(path, sha256)
}

/// Where Astral will be once the installer is done: where it is now, or the normal place when this copy was never installed.
pub fn app_after_update(exe: &Path, program_files: Option<PathBuf>) -> PathBuf {
    let installed = exe.parent().is_some_and(|d| d.join("uninstall.exe").is_file());
    match (installed, program_files, exe.file_name()) {
        (false, Some(pf), Some(name)) => pf.join("Astral Windows Tool").join(name),
        _ => exe.to_path_buf(),
    }
}

/// What the helper runs: wait for the installer, then start Astral again. The installer only shows its progress (`/P`).
pub fn helper_line(installer: &Path, app: &Path) -> Result<String, String> {
    let (i, a) = (installer.display().to_string(), app.display().to_string());
    // These would end the quotes or be replaced by cmd. No normal folder has them.
    if [&i, &a].iter().any(|p| p.contains(['"', '%', '\r', '\n'])) {
        return Err("Astral is in a folder with a name the updater cannot use. Download the new version from the website.".into());
    }
    Ok(format!("/D /V:OFF /S /C \"start \"\" /wait \"{i}\" /P /UPDATE & start \"\" \"{a}\"\""))
}

/// Starts the installer. Astral must close right after, so that its own file can be replaced.
#[cfg(windows)]
pub fn start(installer: &Installer, app: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    let line = helper_line(&installer.path, app)?;
    let cmd = crate::native::system_program("cmd").ok_or("Windows' command program was not found.")?;
    // cmd cannot stand in a network folder, and the app's own folder must be free to be replaced.
    let stand = cmd.parent().map(Path::to_path_buf).unwrap_or_default();
    std::process::Command::new(cmd).raw_arg(line).current_dir(stand).creation_flags(NO_WINDOW).spawn().map(|_| ()).map_err(|e| format!("Could not start the installer: {e}"))
}

#[cfg(not(windows))]
pub fn start(_: &Installer, _: &Path) -> Result<(), String> {
    Err("Astral Windows Tool only works on Windows.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUM: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"; // "abc"

    fn release(tag: &str, url: &str, digest: &str) -> String {
        serde_json::json!({ "tag_name": tag, "body": "- Faster", "published_at": "2026-12-26T10:00:00Z",
            "assets": [{ "name": "notes.txt" }, { "name": INSTALLER, "size": 3, "browser_download_url": url, "digest": digest }] })
        .to_string()
    }
    fn good(tag: &str) -> String {
        release(tag, &format!("{HOME}{tag}/{INSTALLER}"), &format!("sha256:{SUM}"))
    }
    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("astral-update-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn versions_are_compared_as_numbers() {
        assert!(is_newer("v0.10.0", "0.9.9"));
        assert!(is_newer("1.0.0", "0.99.99"));
        for (new, old) in [("0.2.0", "0.2.0"), ("0.1.9", "0.2.0"), ("nightly", "0.1.0"), ("1.0", "0.1.0"), ("1.0.0-beta", "0.1.0"), ("1.0.0.0", "0.1.0"), ("", "0.1.0")] {
            assert!(!is_newer(new, old), "{new} over {old}");
        }
    }

    #[test]
    fn a_newer_release_is_offered_and_the_same_one_is_not() {
        let u = read_release(&good("v0.3.0"), "0.2.0").unwrap().unwrap();
        assert_eq!((u.version.as_str(), u.bytes, u.notes.as_str(), u.sha256.as_str()), ("0.3.0", 3, "- Faster", SUM));
        assert_eq!(read_release(&good("v0.2.0"), "0.2.0").unwrap(), None);
        assert_eq!(read_release(&good("v0.1.0"), "0.2.0").unwrap(), None);
        let early = good("v0.3.0").replacen('{', "{\"prerelease\":true,", 1);
        assert_eq!(read_release(&early, "0.2.0").unwrap(), None);
    }

    #[test]
    fn a_release_that_cannot_be_trusted_is_refused() {
        let sum = format!("sha256:{SUM}");
        for url in ["https://evil.example/Astral-Windows-Tool-Setup.exe", "http://github.com/lemonyastral/Astralwindows/releases/download/v0.3.0/Astral-Windows-Tool-Setup.exe", "https://github.com/lemonyastral/Astralwindows/releases/download/../../../../x/y/releases/download/v0.3.0/Astral-Windows-Tool-Setup.exe"] {
            assert!(read_release(&release("v0.3.0", url, &sum), "0.2.0").is_err(), "{url}");
        }
        for digest in ["", "sha256:", "md5:0123", "sha256:zz"] {
            assert!(read_release(&release("v0.3.0", &format!("{HOME}v0.3.0/{INSTALLER}"), digest), "0.2.0").is_err(), "{digest}");
        }
        assert!(read_release("not json", "0.2.0").is_err());
        assert!(read_release(r#"{"tag_name":"v0.3.0","assets":[]}"#, "0.2.0").unwrap_err().contains("no installer"));
    }

    #[test]
    fn only_the_right_file_is_accepted() {
        let d = dir("verify");
        let p = d.join("a.exe");
        let mut seen = vec![];
        save(&b"abc"[..], &p, 3, |n| seen.push(n)).unwrap();
        assert_eq!(seen, [3]);
        assert!(verify(&p, SUM).is_ok());
        std::fs::write(&p, b"abd").unwrap();
        assert!(verify(&p, SUM).unwrap_err().contains("not the one"));
        assert!(!p.exists(), "a wrong file must not stay");
        assert!(save(&b"ab"[..], &p, 3, |_| {}).unwrap_err().contains("before it was complete"));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn the_helper_installs_and_then_starts_astral() {
        let line = helper_line(Path::new(r"C:\Users\A & B\Temp\Astral-0.3.0-Setup.exe"), Path::new(r"C:\Program Files\Astral Windows Tool\astral-windows-tool.exe")).unwrap();
        assert_eq!(line, r#"/D /V:OFF /S /C "start "" /wait "C:\Users\A & B\Temp\Astral-0.3.0-Setup.exe" /P /UPDATE & start "" "C:\Program Files\Astral Windows Tool\astral-windows-tool.exe"""#);
        assert!(helper_line(Path::new("C:\\a%PATH%\\x.exe"), Path::new("b")).is_err());
        assert!(helper_line(Path::new("x"), Path::new("a\" & calc \"")).is_err());
    }

    #[test]
    fn astral_starts_again_from_where_it_is_installed() {
        let d = dir("place");
        let exe = d.join("astral-windows-tool.exe");
        let pf = PathBuf::from("PF");
        assert_eq!(app_after_update(&exe, Some(pf.clone())), pf.join("Astral Windows Tool").join("astral-windows-tool.exe"));
        std::fs::write(d.join("uninstall.exe"), b"").unwrap();
        assert_eq!(app_after_update(&exe, Some(pf)), exe);
        let _ = std::fs::remove_dir_all(d);
    }
}
