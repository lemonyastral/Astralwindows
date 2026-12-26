//! The journal remembers what Windows looked like before Astral changed it,
//! so every change can be undone exactly.

use crate::types::{Hive, RawVal};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    pub hive: Hive,
    pub key: String,
    pub name: String,
    pub prev: Option<RawVal>,
    /// Only this part of a `Name=value;` list was changed. Then `prev` holds the part, not the whole value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowerSaved {
    /// The scheme that was active before.
    pub previous: String,
    /// The scheme Astral activated.
    pub activated: String,
    /// True when Astral created `activated` and should delete it again.
    pub created: bool,
    /// Which of Astral's plans it is.
    #[serde(default = "ultimate")]
    pub plan: String,
}

fn ultimate() -> String {
    "ultimate".into()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameModeSaved {
    /// True when Game Mode switched the power plan itself.
    pub power_by_game: bool,
    /// Services that were running and that Game Mode stopped. Their start type is never changed.
    #[serde(default)]
    pub paused_services: Vec<String>,
}

/// A scheduled task and whether it was enabled before Astral disabled it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedTask {
    pub task: String,
    pub was_enabled: bool,
}

/// What Astral remembers about a command tweak it ran.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedCommand {
    /// The registry value that tells whether the tweak is on, as it was before. Used to put things back
    /// exactly when the "off" command itself fails, for example because the PC's firmware lacks the feature.
    #[serde(default)]
    pub prev_state: Option<RawVal>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Journal {
    #[serde(default)]
    pub tweaks: BTreeMap<String, Vec<Saved>>,
    #[serde(default)]
    pub power: Option<PowerSaved>,
    #[serde(default)]
    pub game_mode: Option<GameModeSaved>,
    #[serde(default)]
    pub tasks: BTreeMap<String, Vec<SavedTask>>,
    /// Startup app on/off values as they were before Astral changed them, keyed by startup item id.
    /// DNS servers per network adapter (keyed by adapter GUID) as they were before Astral changed them.
    #[serde(default)]
    pub dns: BTreeMap<String, crate::network::SavedDns>,
    #[serde(default)]
    pub startup: BTreeMap<String, Vec<Saved>>,
    /// Command tweaks Astral turned on itself, so "undo all" knows which `off` steps to run.
    #[serde(default)]
    pub commands: BTreeMap<String, SavedCommand>,
}

impl Journal {
    pub fn load(path: &Path) -> Result<Journal, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| format!("Journal is damaged: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Journal::default()),
            Err(e) => Err(format!("Cannot read journal: {e}")),
        }
    }

    /// Writes to a temp file first so a crash never leaves a half-written journal.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
        }
        let tmp: PathBuf = path.with_extension("json.tmp");
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, text).map_err(|e| format!("Cannot write journal: {e}"))?;
        std::fs::rename(&tmp, path).map_err(|e| format!("Cannot save journal: {e}"))
    }
}
