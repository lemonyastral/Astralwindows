//! Shared fakes for unit tests. Not compiled into the app.
use crate::types::{Hive, RawVal, Registry, Shell, ShellOutput};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(crate) struct MemReg {
    pub(crate) keys: BTreeMap<String, BTreeMap<String, Option<RawVal>>>,
    pub(crate) fail_delete: bool,
}
pub(crate) fn k(h: Hive, key: &str) -> String {
    format!("{}\\{}", h.short(), key).to_lowercase()
}
impl MemReg {
    pub(crate) fn put(&mut self, h: Hive, key: &str, name: &str, v: RawVal) {
        self.keys.entry(k(h, key)).or_default().insert(name.to_string(), Some(v));
    }
    pub(crate) fn put_unsupported(&mut self, h: Hive, key: &str, name: &str) {
        self.keys.entry(k(h, key)).or_default().insert(name.to_string(), None);
    }
    pub(crate) fn has_key(&self, h: Hive, key: &str) -> bool {
        self.keys.contains_key(&k(h, key))
    }
}
impl Registry for MemReg {
    fn read(&self, h: Hive, key: &str, name: &str) -> Result<Option<RawVal>, String> {
        Ok(self.keys.get(&k(h, key)).and_then(|m| m.get(name).cloned().flatten()))
    }
    fn write(&mut self, h: Hive, key: &str, name: &str, v: &RawVal) -> Result<(), String> {
        self.put(h, key, name, v.clone());
        Ok(())
    }
    fn delete(&mut self, h: Hive, key: &str, name: &str) -> Result<(), String> {
        if self.fail_delete {
            return Err("denied".into());
        }
        if let Some(m) = self.keys.get_mut(&k(h, key)) {
            m.remove(name);
        }
        Ok(())
    }
    fn list_subkeys(&self, h: Hive, key: &str) -> Result<Vec<String>, String> {
        let prefix = format!("{}\\", k(h, key));
        let mut out = BTreeSet::new();
        for full in self.keys.keys() {
            if let Some(rest) = full.strip_prefix(&prefix) {
                out.insert(rest.split('\\').next().unwrap().to_string());
            }
        }
        Ok(out.into_iter().collect())
    }
    fn list_values(&self, h: Hive, key: &str) -> Result<Vec<(String, Option<RawVal>)>, String> {
        Ok(self.keys.get(&k(h, key)).map(|m| m.iter().map(|(n, v)| (n.clone(), v.clone())).collect()).unwrap_or_default())
    }
    fn delete_key(&mut self, h: Hive, key: &str) -> Result<(), String> {
        if self.fail_delete {
            return Err("denied".into());
        }
        if !self.list_subkeys(h, key)?.is_empty() {
            return Err("has subkeys".into());
        }
        self.keys.remove(&k(h, key));
        Ok(())
    }
}


/// A shell that never succeeds, for code that must not run commands.
pub(crate) struct NoShell;
impl Shell for NoShell {
    fn run(&self, _: &str, _: &[&str]) -> Result<ShellOutput, String> {
        Err("no shell in tests".into())
    }
}
