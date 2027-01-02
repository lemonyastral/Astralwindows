//! Files that hold what Windows looked like before Astral changed it. A PC that freezes in the middle of a game must
//! never cost anyone their undo history.

use std::io::Write;
use std::path::{Path, PathBuf};

fn beside(path: &Path, end: &str) -> PathBuf {
    let mut n = path.file_name().unwrap_or_default().to_os_string();
    n.push(end);
    path.with_file_name(n)
}

/// Writes the whole text to the disk before it takes the old file's place. The file before stays as a spare.
pub fn write(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = beside(path, ".tmp");
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(text.as_bytes())?;
    // Without this the PC can lose power with the new name on an empty file.
    f.sync_all()?;
    drop(f);
    // A damaged file must not take the place of a spare that works.
    if std::fs::read_to_string(path).is_ok_and(|t| serde_json::from_str::<serde_json::Value>(&t).is_ok()) {
        let _ = std::fs::copy(path, beside(path, ".bak"));
    }
    std::fs::rename(&tmp, path)
}

/// Takes away the file and its spare, so that an old spare is never taken for a newer choice.
pub fn remove(path: &Path) -> std::io::Result<()> {
    let _ = std::fs::remove_file(beside(path, ".bak"));
    std::fs::remove_file(path)
}

/// `None` when there is no file. A damaged file is replaced by the spare when that one can be read.
pub fn read<T: serde::de::DeserializeOwned>(path: &Path) -> Result<Option<T>, String> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("Astral's undo history cannot be read: {e}")),
    };
    match serde_json::from_slice(&bytes) {
        Ok(v) => Ok(Some(v)),
        Err(e) => {
            let spare = std::fs::read(beside(path, ".bak")).ok().and_then(|b| serde_json::from_slice(&b).ok());
            spare.map(Some).ok_or_else(|| format!("Astral's undo history is damaged ({e}). To start over, rename this file: {}", path.display()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_the_pc_lost_is_read_from_the_spare() {
        let p = std::env::temp_dir().join(format!("astral-kept-{}/list.json", std::process::id()));
        let _ = std::fs::remove_dir_all(p.parent().unwrap());
        assert_eq!(read::<Vec<u32>>(&p).unwrap(), None);
        write(&p, "[1]").unwrap();
        write(&p, "[1,2]").unwrap();
        assert_eq!(read::<Vec<u32>>(&p).unwrap(), Some(vec![1, 2]));
        // What a power cut leaves on NTFS: the right length, only zeroes.
        std::fs::write(&p, [0u8; 5]).unwrap();
        assert_eq!(read::<Vec<u32>>(&p).unwrap(), Some(vec![1]));
        // The next change must not copy the damaged one over the spare.
        write(&p, "[1,3]").unwrap();
        std::fs::write(&p, "").unwrap();
        assert_eq!(read::<Vec<u32>>(&p).unwrap(), Some(vec![1]));
        std::fs::remove_file(beside(&p, ".bak")).unwrap();
        assert!(read::<Vec<u32>>(&p).unwrap_err().contains("list.json"));
    }
}
