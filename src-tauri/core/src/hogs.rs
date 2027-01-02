//! Programs that players often find behind stutter: lights, sensors, recorders, overlays and heavy antivirus.
//! Only says what each one does and what to do about it. No made-up percentages, and nothing is closed or removed by itself.

use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Hog {
    pub title: String,
    pub running: bool,
    /// What it does while you play.
    pub why: String,
    pub tip: String,
    /// Names of its programs that run now.
    pub exes: Vec<String>,
}

/// Title, programs in lower case, beginning of the name in Windows' list (empty: only worth a word while it runs), why, tip.
type Known = (&'static str, &'static [&'static str], &'static [&'static str], &'static str, &'static str);
const KNOWN: &[Known] = &[
    ("ASUS Armoury Crate", &["armourycrate.exe", "armourycrate.service.exe", "armourycrate.usersessionhelper.exe", "armourysocketserver.exe", "lightingservice.exe"], &["armoury crate", "aura service"], "Several services that read sensors and control lights all the time", "Set fans and lights in the BIOS. ASUS has its own uninstall tool for it."),
    ("MSI Center", &["msi.centralserver.exe", "msi.terminalserver.exe", "msi center.exe", "dragoncenter.exe"], &["msi center", "dragon center"], "Services that read sensors and control lights all the time", "Set the fans in the BIOS, and close or uninstall it."),
    ("Gigabyte Control Center", &["gcc.exe", "rgbfusion.exe", "gbtcloudservice.exe"], &["gigabyte control center", "rgb fusion", "gcc "], "Services that read sensors and control lights all the time", "Set the fans in the BIOS, and close or uninstall it."),
    ("Corsair iCUE", &["icue.exe", "corsair.service.exe", "corsairllaservice.exe", "icuedevicepluginhost.exe"], &["corsair icue"], "Talks to fans, lights and sensors all the time", "Save the lights in the devices themselves, and close iCUE while you play."),
    ("NZXT CAM", &["nzxt cam.exe", "cam_helper.exe"], &["nzxt cam"], "Reads sensors all the time and has an overlay", "Turn off its overlay, and close it while you play if the cooler keeps its curve."),
    ("Lian Li L-Connect", &["l-connect 3.exe", "lconnectservice.exe", "l-connect-service.exe"], &["l-connect"], "Talks to the fans all the time", "Close its window while you play."),
    ("SignalRGB", &["signalrgb.exe", "signalrgblauncher.exe"], &["signalrgb"], "Draws light effects many times a second and sends them to every device", "Choose a still colour, or close it while you play."),
    ("SteelSeries GG", &["steelseriesgg.exe", "steelseriesggclient.exe", "steelseriesmoments.exe"], &["steelseries gg"], "Moments records clips while you play", "Turn off Moments if you do not use it."),
    ("Logitech G HUB", &["lghub.exe", "lghub_agent.exe"], &["logitech g hub"], "Runs in the background to switch profiles for each game", "Save your profile in the mouse's own memory. Then it can be closed."),
    ("Razer Synapse", &["razer synapse 3.exe", "razer synapse service.exe", "razerappengine.exe", "rzsynapse.exe"], &["razer synapse"], "Runs in the background to switch profiles for each game", "Save your profile in the mouse's own memory. Then it can be closed."),
    ("Wallpaper Engine", &["wallpaper32.exe", "wallpaper64.exe"], &["wallpaper engine"], "Draws the background with the graphics card", "Settings, Performance: set Other application fullscreen and maximized to Stop."),
    ("Lively Wallpaper", &["lively.exe"], &["lively wallpaper"], "Draws the background with the graphics card", "Settings, Performance: set Fullscreen application to Pause."),
    ("Rainmeter", &["rainmeter.exe"], &["rainmeter"], "Updates its widgets all the time", "Close it while you play."),
    ("HWiNFO", &["hwinfo64.exe", "hwinfo32.exe"], &[], "Reads every sensor every second or two. Some sensors stop the PC for a moment", "Close it while you play. Use it for measuring only."),
    ("MSI Afterburner", &["msiafterburner.exe"], &[], "Reads the sensors all the time. Power percent is known to cause stutter on some cards", "Turn off the graphs you do not need, or close it. The card keeps its settings until a restart."),
    ("AIDA64 or another sensor program", &["aida64.exe", "openhardwaremonitor.exe", "librehardwaremonitor.exe"], &[], "Reads every sensor all the time", "Close it while you play."),
    ("Streamlabs", &["streamlabs desktop.exe", "streamlabs obs.exe"], &[], "Uses the graphics card even when you do not stream", "Close it when you do not stream."),
    ("Outplayed", &["outplayed.exe"], &["outplayed"], "Records clips while you play", "Turn off automatic recording if you do not use it."),
    ("Powder or Insights Capture", &["powder.exe", "insightscapture.exe"], &["powder", "insights capture"], "Records clips while you play", "Turn off automatic recording if you do not use it."),
    ("Norton or McAfee", &["nortonsecurity.exe", "nortonui.exe", "nsservice.exe", "mcuicnt.exe", "mcshield.exe", "mfemms.exe"], &["norton ", "mcafee"], "Checks every file the game opens, and scans in the background", "Use its game mode. Windows has its own antivirus, which starts by itself if you uninstall this one."),
    ("Avast or AVG", &["avastui.exe", "avastsvc.exe", "avgui.exe", "avgsvc.exe"], &["avast", "avg "], "Checks every file the game opens, and scans in the background", "Use its game mode. Windows has its own antivirus, which starts by itself if you uninstall this one."),
    ("Killer Intelligence Center", &["killernetworkservice.exe", "killercontrolcenter.exe", "kapsservice.exe"], &["killer intelligence", "killer performance", "killer control"], "Sorts your network traffic, which can add ping when it guesses wrong", "Uninstall the program and keep only the network driver."),
];

/// What is on this PC, the ones that run first.
pub fn find(running: &[String], installed: &[String]) -> Vec<Hog> {
    let have: std::collections::BTreeMap<String, &String> = running.iter().map(|r| (r.to_lowercase(), r)).collect();
    let there: Vec<String> = installed.iter().map(|n| n.to_lowercase()).collect();
    let mut out: Vec<Hog> = KNOWN.iter().filter_map(|(title, exes, names, why, tip)| {
        let exes: Vec<String> = exes.iter().filter_map(|e| have.get(*e)).map(|e| e.to_string()).collect();
        let is = !exes.is_empty();
        (is || names.iter().any(|n| there.iter().any(|t| t.starts_with(n)))).then(|| Hog { title: title.to_string(), running: is, why: why.to_string(), tip: tip.to_string(), exes })
    }).collect();
    out.sort_by_key(|h| !h.running);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_there_is_told() {
        let s = |l: &[&str]| l.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let h = find(&s(&["iCUE.exe", "explorer.exe", "HWiNFO64.EXE"]), &s(&["NZXT CAM 4.80", "Corsair iCUE 5 Software", "HWiNFO64", "My avg calculator"]));
        assert_eq!(h.iter().map(|x| (x.title.as_str(), x.running)).collect::<Vec<_>>(), [("Corsair iCUE", true), ("HWiNFO", true), ("NZXT CAM", false)]);
        assert_eq!(h[0].exes, ["iCUE.exe"]);
        assert!(find(&[], &[]).is_empty());
        let mut seen = std::collections::BTreeSet::new();
        for (t, exes, names, why, tip) in KNOWN {
            assert!(exes.iter().all(|e| *e == e.to_lowercase() && e.ends_with(".exe") && seen.insert(*e)), "{t}");
            assert!(names.iter().all(|n| *n == n.to_lowercase() && n.len() > 3) && !why.contains('%') && !tip.contains('%'), "{t}: no made-up numbers");
        }
    }
}
