//! The real Windows implementations of [`Registry`] and [`Shell`].

use crate::types::{Hive, RawVal, Registry, Shell, ShellOutput};
use std::io::ErrorKind;
use std::os::windows::process::CommandExt;
use std::process::Command;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE};
use winreg::RegKey;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct WinRegistry;

fn root(h: Hive) -> RegKey {
    RegKey::predef(match h {
        Hive::Hklm => HKEY_LOCAL_MACHINE,
        Hive::Hkcu => HKEY_CURRENT_USER,
    })
}

impl Registry for WinRegistry {
    fn read(&self, hive: Hive, key: &str, name: &str) -> Result<Option<RawVal>, String> {
        let k = match root(hive).open_subkey_with_flags(key, KEY_READ) {
            Ok(k) => k,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("Cannot open {key}: {e}")),
        };
        match k.get_value::<u32, _>(name) {
            Ok(n) => return Ok(Some(RawVal::Dword(n))),
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(_) => {}
        }
        match k.get_value::<String, _>(name) {
            Ok(s) => Ok(Some(RawVal::Str(s))),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(_) => Err(format!("{name} has a value type Astral will not overwrite")),
        }
    }

    fn write(&mut self, hive: Hive, key: &str, name: &str, value: &RawVal) -> Result<(), String> {
        let (k, _) = root(hive)
            .create_subkey_with_flags(key, KEY_WRITE)
            .map_err(|e| format!("Cannot open {key}: {e}"))?;
        let result = match value {
            RawVal::Dword(n) => k.set_value(name, n),
            RawVal::Str(s) => k.set_value(name, s),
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
