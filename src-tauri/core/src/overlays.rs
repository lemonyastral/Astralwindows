//! Programs that can draw over games. Found by their names only: looking inside a game could upset its anti-cheat.

use crate::types::{Hive, RawVal, Registry};
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Overlay {
    pub title: String,
    pub how: String,
}

const KNOWN: &[(&str, &[&str], &str)] = &[
    ("Discord", &["discord.exe", "discordptb.exe", "discordcanary.exe"], "Discord: User Settings, Game Overlay"),
    ("Steam", &["steam.exe"], "Steam: Settings, In Game, Steam Overlay"),
    ("NVIDIA App", &["nvidia overlay.exe", "nvidia share.exe"], "NVIDIA App: Settings, NVIDIA Overlay"),
    ("AMD Software", &["amdrsserv.exe"], "AMD Software: Settings, Preferences, In-Game Overlay"),
    ("RivaTuner (MSI Afterburner)", &["rtss.exe"], "Close RivaTuner by the clock on the taskbar"),
    ("Xbox Game Bar", &["gamebar.exe", "gamebarftserver.exe", "xboxgamebarwidgets.exe"], "Astral: Apps, Windows apps, Xbox Game Bar"),
    ("Overwolf", &["overwolf.exe"], "Close Overwolf by the clock on the taskbar"),
    ("Epic Games", &["eosoverlayrenderer-win64-shipping.exe", "eosoverlayrenderer-win32-shipping.exe"], "Epic Games: Settings, In-Game Overlay"),
    ("EA app", &["igoproxy64.exe", "igoproxy32.exe", "eadesktop.exe"], "EA app: Settings, Application, In-Game Overlay"),
    ("Ubisoft Connect", &["upc.exe"], "Ubisoft Connect: Settings, General, In-Game Overlay"),
    ("GOG Galaxy", &["galaxyclient.exe"], "GOG Galaxy: Settings, Game Features, Overlay"),
    ("OBS Studio", &["obs64.exe"], "Use Display Capture instead of Game Capture, or close OBS while you play"),
    ("Medal", &["medal.exe", "medalencoder.exe"], "Medal: Settings, Overlay"),
    ("Razer Cortex", &["razercortex.exe"], "Close Razer Cortex by the clock on the taskbar"),
];

pub fn running(processes: &[String]) -> Vec<Overlay> {
    let have: std::collections::BTreeSet<String> = processes.iter().map(|p| p.to_lowercase()).collect();
    KNOWN.iter().filter(|(_, exes, _)| exes.iter().any(|e| have.contains(*e))).map(|(t, _, how)| Overlay { title: t.to_string(), how: how.to_string() }).collect()
}

/// Files that Windows loads into every Vulkan game, whether their program runs or not.
pub fn vulkan_layers<R: Registry>(r: &R) -> Vec<String> {
    let mut out = Vec::new();
    for h in [Hive::Hklm, Hive::Hkcu] {
        for (name, v) in r.list_values(h, "SOFTWARE\\Khronos\\Vulkan\\ImplicitLayers").unwrap_or_default() {
            let file = name.rsplit(['\\', '/']).next().unwrap_or(&name).trim_end_matches(".json").to_string();
            if v == Some(RawVal::Dword(0)) && !out.contains(&file) {
                out.push(file);
            }
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overlays_are_found_by_name_once() {
        let got = running(&["Discord.exe".into(), "discord.exe".into(), "RTSS.exe".into(), "notsteam.exe".into()]);
        assert_eq!(got.iter().map(|o| o.title.as_str()).collect::<Vec<_>>(), ["Discord", "RivaTuner (MSI Afterburner)"]);
        let mut seen = std::collections::BTreeSet::new();
        assert!(KNOWN.iter().flat_map(|k| k.1).all(|e| *e == e.to_lowercase() && seen.insert(*e)));
        let mut r = crate::testutil::MemReg::default();
        for (n, v) in [("C:\\a\\SteamOverlayVulkanLayer64.json", 0), ("C:\\b\\off.json", 1)] {
            r.put(Hive::Hklm, "SOFTWARE\\Khronos\\Vulkan\\ImplicitLayers", n, RawVal::Dword(v));
        }
        assert_eq!(vulkan_layers(&r).len(), 1);
    }
}
