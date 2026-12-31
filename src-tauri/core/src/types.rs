use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hive {
    #[serde(rename = "HKLM", alias = "Hklm")]
    Hklm,
    #[serde(rename = "HKCU", alias = "Hkcu")]
    Hkcu,
}

impl Hive {
    pub fn short(self) -> &'static str {
        match self {
            Hive::Hklm => "HKLM",
            Hive::Hkcu => "HKCU",
        }
    }
}

/// Registry value types Astral reads and writes. Anything else is refused, so we never overwrite what we cannot restore.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RawVal {
    #[serde(rename = "dword", alias = "Dword")]
    Dword(u32),
    #[serde(rename = "sz", alias = "Str")]
    Str(String),
    /// A string that Windows expands, such as `%SystemRoot%\\notepad.exe` (REG_EXPAND_SZ).
    #[serde(rename = "expand_sz")]
    ExpandStr(String),
    #[serde(rename = "qword")]
    Qword(u64),
    /// Written in the catalogue as a hex string, for example "90 12 03 80".
    #[serde(rename = "binary", with = "hex_bytes")]
    Binary(Vec<u8>),
}

mod hex_bytes {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(bytes: &[u8], s: S) -> Result<S::Ok, S::Error> {
        let text: Vec<String> = bytes.iter().map(|b| format!("{b:02x}")).collect();
        s.serialize_str(&text.join(" "))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        let text = String::deserialize(d)?;
        text.split(|c: char| c.is_whitespace() || c == ',')
            .filter(|t| !t.is_empty())
            .map(|t| u8::from_str_radix(t.trim_start_matches("0x"), 16).map_err(|_| serde::de::Error::custom(format!("not a hex byte: {t}"))))
            .collect()
    }
}

pub trait Registry {
    /// `Ok(None)` means the key or value does not exist.
    fn read(&self, hive: Hive, key: &str, name: &str) -> Result<Option<RawVal>, String>;
    fn write(&mut self, hive: Hive, key: &str, name: &str, value: &RawVal) -> Result<(), String>;
    /// Deleting something that does not exist is not an error.
    fn delete(&mut self, hive: Hive, key: &str, name: &str) -> Result<(), String>;

    /// Names of the subkeys of `key`. A key that does not exist has none.
    fn list_subkeys(&self, _hive: Hive, _key: &str) -> Result<Vec<String>, String> {
        Err("Listing registry keys is not supported here".into())
    }
    /// Every value in `key`. A value of a type Astral cannot restore exactly is `None`, so callers can leave it alone.
    fn list_values(&self, _hive: Hive, _key: &str) -> Result<Vec<(String, Option<RawVal>)>, String> {
        Err("Listing registry values is not supported here".into())
    }
    /// Deletes a key that has no subkeys. Deleting a key that does not exist is not an error.
    fn delete_key(&mut self, _hive: Hive, _key: &str) -> Result<(), String> {
        Err("Deleting registry keys is not supported here".into())
    }
}

#[derive(Clone, Debug, Default)]
pub struct ShellOutput {
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
}

pub trait Shell {
    fn run(&self, program: &str, args: &[&str]) -> Result<ShellOutput, String>;

    /// Like `run`, but gives up after some seconds. For questions a page waits for.
    fn run_within(&self, program: &str, args: &[&str], _seconds: u64) -> Result<ShellOutput, String> {
        self.run(program, args)
    }

    /// Tells the running service manager about a new start type (2 automatic, 3 manual, 4 disabled).
    /// It only reads the registry when Windows starts, so without this a service that was just disabled can still be started.
    fn service_start_type(&self, _name: &str, _start: u32) -> Result<(), String> {
        Ok(())
    }

    /// Makes running programs notice changed settings now instead of at the next sign-in. `keys` are the registry keys that changed, each with the value's name at the end.
    fn settings_changed(&self, _keys: &[String]) {}
}
