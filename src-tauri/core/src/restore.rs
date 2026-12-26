//! Repairs Windows itself with Windows' own tools: its files, and Windows Update.

#[cfg(windows)]
use crate::job;
#[cfg(windows)]
use crate::types::Shell;

/// What `sfc` wrote to its report since it was started. Its own text is translated, the report never is.
#[derive(Debug, Default, PartialEq)]
pub struct Checked {
    pub repaired: usize,
    pub broken: usize,
}

pub fn read_report(new_part: &str) -> Checked {
    let mut broken = std::collections::BTreeSet::new();
    let mut repaired = std::collections::BTreeSet::new();
    for l in new_part.lines() {
        let Some((_, t)) = l.split_once("[SR]") else { continue };
        let t = t.trim();
        // The file's name is in the quotes. The same file is written about several times.
        let file = t.split('\'').nth(1).or_else(|| t.split('"').nth(1)).unwrap_or(t).to_string();
        if t.starts_with("Cannot repair member file") {
            broken.insert(file);
        } else if t.starts_with("Repairing corrupted file") || t.starts_with("Repaired file") {
            repaired.insert(file);
        }
    }
    Checked { repaired: repaired.len(), broken: broken.len() }
}

/// DISM fetches healthy copies, then sfc puts them in place. Takes 10 to 30 minutes.
#[cfg(windows)]
pub fn windows_files() -> Result<String, String> {
    use std::io::{Read, Seek, SeekFrom};
    let tool = |n: &str| crate::native::system_program(n).ok_or_else(|| format!("{n} was not found on this PC."));
    job::step("Fetching healthy copies from Microsoft (1 of 2)");
    let (dism, _) = job::run(&tool("dism")?, &["/Online", "/Cleanup-Image", "/RestoreHealth", "/NoRestart"])?;
    let report = std::env::var_os("SystemRoot").map(std::path::PathBuf::from).unwrap_or_default().join("Logs\\CBS\\CBS.log");
    let before = std::fs::metadata(&report).map(|m| m.len()).unwrap_or(0);
    job::step("Checking every Windows file (2 of 2)");
    let (sfc, _) = job::run(&tool("sfc")?, &["/scannow"])?;
    let mut text = Vec::new();
    if let Ok(mut f) = std::fs::File::open(&report) {
        // Windows starts a new report when the old one is big.
        let from = if f.metadata().map(|m| m.len()).unwrap_or(0) >= before { before } else { 0 };
        let _ = f.seek(SeekFrom::Start(from)).and_then(|_| f.take(200_000_000).read_to_end(&mut text));
    }
    let c = read_report(&String::from_utf8_lossy(&text));
    if c.broken > 0 {
        return Err(format!("{} Windows files are still damaged. Restart the PC and run this once more.", c.broken));
    }
    if dism != 0 && dism != 3010 {
        return Err(format!("Windows could not fetch healthy copies (code 0x{:08X}). Check the internet connection. The file check found nothing it could not repair.", dism as u32));
    }
    if sfc != 0 && c == Checked::default() {
        return Err(format!("The file check did not finish (code {sfc}). Restart the PC and try again."));
    }
    Ok(if c.repaired > 0 { format!("{} damaged Windows files were repaired. Restart the PC.", c.repaired) } else { "No damaged Windows files were found.".into() })
}

/// Clears what Windows Update remembers, so it starts over. Installed updates stay.
#[cfg(windows)]
pub fn windows_update(sh: &dyn Shell) -> Result<String, String> {
    let root = std::env::var_os("SystemRoot").map(std::path::PathBuf::from).ok_or("Windows' folder was not found.")?;
    let (dir, old) = (root.join("SoftwareDistribution"), root.join("SoftwareDistribution.astral-old"));
    job::step("Stopping Windows Update");
    let mut moved = Err(String::new());
    for _ in 0..20 {
        // Windows starts them again by itself, so they are stopped before each try.
        for s in ["wuauserv", "bits", "usosvc", "dosvc"] {
            let _ = sh.run("sc", &["stop", s]);
        }
        let _ = std::fs::remove_dir_all(&old);
        std::thread::sleep(std::time::Duration::from_secs(1));
        moved = if dir.exists() { std::fs::rename(&dir, &old).map_err(|e| e.to_string()) } else { Ok(()) };
        if moved.is_ok() {
            break;
        }
    }
    job::step("Starting Windows Update again");
    let _ = sh.run("sc", &["start", "wuauserv"]);
    moved.map_err(|e| format!("Windows Update is busy, so nothing was changed. Restart the PC and try again. ({e})"))?;
    let _ = std::fs::remove_dir_all(&old);
    Ok("Windows Update starts from zero. The first search for updates takes longer.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_report_is_counted_per_file() {
        let t = "2026-12-26 20:00:01, Info                  CSI    00000a [SR] Verifying 100 components\r\n\
2026-12-26 20:00:02, Info  CSI 0b [SR] Cannot repair member file [l:9]'a.dll' of X, Version = 1\r\n\
2026-12-26 20:00:03, Info  CSI 0c [SR] Cannot repair member file [l:9]'a.dll' of X, Version = 1\r\n\
2026-12-26 20:00:03, Info  CSI 0d [SR] Repairing corrupted file \\??\\C:\\Windows\\b.dll from store\r\n\
2026-12-26 20:00:04, Info  CBS Cannot repair member file without the mark\r\n";
        assert_eq!(read_report(t), Checked { repaired: 1, broken: 1 });
        assert_eq!(read_report(""), Checked::default());
    }
}
