//! The real Windows implementations of [`Registry`] and [`Shell`].

use crate::types::{Hive, RawVal, Registry, Shell, ShellOutput};
use std::io::ErrorKind;
use std::os::windows::process::CommandExt;
use std::process::Command;
use winreg::enums::{RegType, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE};
use winreg::{RegKey, RegValue};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct WinRegistry;

fn root(h: Hive) -> RegKey {
    RegKey::predef(match h {
        Hive::Hklm => HKEY_LOCAL_MACHINE,
        Hive::Hkcu => HKEY_CURRENT_USER,
    })
}

/// Text stored in the registry is UTF-16 with a trailing zero.
fn utf16(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    String::from_utf16_lossy(&units).trim_end_matches('\0').to_string()
}

fn to_utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().chain(std::iter::once(0)).flat_map(|u| u.to_le_bytes()).collect()
}

fn decode(name: &str, raw: RegValue) -> Result<Option<RawVal>, String> {
    match raw.vtype {
        RegType::REG_DWORD => {
            let b: [u8; 4] = raw.bytes.get(..4).and_then(|s| s.try_into().ok()).ok_or_else(|| format!("{name} is not a valid DWORD"))?;
            Ok(Some(RawVal::Dword(u32::from_le_bytes(b))))
        }
        RegType::REG_QWORD => {
            let b: [u8; 8] = raw.bytes.get(..8).and_then(|s| s.try_into().ok()).ok_or_else(|| format!("{name} is not a valid QWORD"))?;
            Ok(Some(RawVal::Qword(u64::from_le_bytes(b))))
        }
        RegType::REG_SZ => Ok(Some(RawVal::Str(utf16(&raw.bytes)))),
        RegType::REG_EXPAND_SZ => Ok(Some(RawVal::ExpandStr(utf16(&raw.bytes)))),
        RegType::REG_BINARY => Ok(Some(RawVal::Binary(raw.bytes))),
        _ => Err(format!("{name} has a value type Astral will not overwrite")),
    }
}

impl Registry for WinRegistry {
    fn read(&self, hive: Hive, key: &str, name: &str) -> Result<Option<RawVal>, String> {
        let k = match root(hive).open_subkey_with_flags(key, KEY_READ) {
            Ok(k) => k,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("Cannot open {key}: {e}")),
        };
        let raw = match k.get_raw_value(name) {
            Ok(v) => v,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("Cannot read {name}: {e}")),
        };
        decode(name, raw)
    }

    fn write(&mut self, hive: Hive, key: &str, name: &str, value: &RawVal) -> Result<(), String> {
        let (k, _) = root(hive)
            .create_subkey_with_flags(key, KEY_WRITE)
            .map_err(|e| format!("Cannot open {key}: {e}"))?;
        let result = match value {
            RawVal::Dword(n) => k.set_value(name, n),
            RawVal::Str(s) => k.set_value(name, s),
            RawVal::Qword(n) => k.set_value(name, n),
            RawVal::ExpandStr(t) => k.set_raw_value(name, &RegValue { bytes: to_utf16(t), vtype: RegType::REG_EXPAND_SZ }),
            RawVal::Binary(b) => k.set_raw_value(name, &RegValue { bytes: b.clone(), vtype: RegType::REG_BINARY }),
        };
        result.map_err(|e| format!("Cannot write {name}: {e}"))
    }

    fn delete(&mut self, hive: Hive, key: &str, name: &str) -> Result<(), String> {
        let k = match root(hive).open_subkey_with_flags(key, KEY_WRITE) {
            Ok(k) => k,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(format!("Cannot open {key}: {e}")),
        };
        match k.delete_value(name) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("Cannot delete {name}: {e}")),
        }
    }

    fn list_subkeys(&self, hive: Hive, key: &str) -> Result<Vec<String>, String> {
        match root(hive).open_subkey_with_flags(key, KEY_READ) {
            Ok(k) => k.enum_keys().collect::<Result<Vec<_>, _>>().map_err(|e| format!("Cannot list {key}: {e}")),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(format!("Cannot open {key}: {e}")),
        }
    }

    fn list_values(&self, hive: Hive, key: &str) -> Result<Vec<(String, Option<RawVal>)>, String> {
        let k = match root(hive).open_subkey_with_flags(key, KEY_READ) {
            Ok(k) => k,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(format!("Cannot open {key}: {e}")),
        };
        let mut out = Vec::new();
        for item in k.enum_values() {
            let (name, raw) = item.map_err(|e| format!("Cannot list {key}: {e}"))?;
            out.push((name.clone(), decode(&name, raw).ok().flatten()));
        }
        Ok(out)
    }

    fn delete_key(&mut self, hive: Hive, key: &str) -> Result<(), String> {
        match root(hive).delete_subkey(key) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("Cannot delete {key}: {e}")),
        }
    }
}

pub struct WinShell;

impl Shell for WinShell {
    fn run(&self, program: &str, args: &[&str]) -> Result<ShellOutput, String> {
        let out = Command::new(program)
            .args(args)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Cannot run {program}: {e}"))?;
        Ok(ShellOutput {
            ok: out.status.success(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }
}
