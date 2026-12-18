use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hive {
    Hklm,
    Hkcu,
}

/// The only registry value types Astral reads or writes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RawVal {
    Dword(u32),
    Str(String),
}

pub trait Registry {
    /// `Ok(None)` means the key or value does not exist.
    /// Values of any other type than DWORD/SZ are an error, so we never overwrite what we cannot restore.
    fn read(&self, hive: Hive, key: &str, name: &str) -> Result<Option<RawVal>, String>;
    fn write(&mut self, hive: Hive, key: &str, name: &str, value: &RawVal) -> Result<(), String>;
    /// Deleting something that does not exist is not an error.
    fn delete(&mut self, hive: Hive, key: &str, name: &str) -> Result<(), String>;
}

#[derive(Clone, Debug, Default)]
pub struct ShellOutput {
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
}

pub trait Shell {
    fn run(&self, program: &str, args: &[&str]) -> Result<ShellOutput, String>;
}
