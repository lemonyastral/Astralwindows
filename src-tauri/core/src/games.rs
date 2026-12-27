//! Lowers the graphics settings of installed games in the files the games write themselves.
//!
//! Only settings that are already in the file are changed, never added. The game's program and memory are never touched.

use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Want {
    /// Lower to this when it is higher.
    AtMost(i64),
    Exactly(&'static str),
    /// The same for numbers that games write with decimals.
    Down(&'static str),
    /// Only this one value is worth changing.
    Instead(&'static str, &'static str),
}
use Want::*;

/// Setting, its name for people, what it should be, and whether it costs the processor.
type Rule = (&'static str, &'static str, Want, bool);

/// Games made with Unreal Engine share these names.
const UNREAL: &[Rule] = &[
    ("sg.ViewDistanceQuality", "View distance", AtMost(1), true),
    ("sg.ShadowQuality", "Shadows", AtMost(0), true),
    ("sg.FoliageQuality", "Grass and plants", AtMost(0), true),
    ("sg.EffectsQuality", "Effects", AtMost(0), true),
    ("sg.PostProcessQuality", "Post-processing", AtMost(0), false),
    ("sg.GlobalIlluminationQuality", "Indirect light", AtMost(0), false),
    ("sg.ReflectionQuality", "Reflections", AtMost(0), false),
    ("sg.ShadingQuality", "Surfaces", AtMost(0), false),
    // Only Fortnite has this one. Its Performance mode is made for high frame rates.
    ("PreferredFeatureLevel", "Rendering mode: Performance", Exactly("es31"), true),
    ("bShowGrass", "Grass", Exactly("False"), true),
    ("bMotionBlur", "Motion blur", Exactly("False"), false),
    ("bUseVSync", "V-Sync", Exactly("False"), false),
];
/// For the most FPS there is. The picture gets softer, so it is a choice of its own.
const UNREAL_MOST: &[Rule] = &[
    ("ScreenScale", "Render scale: 70%", Down("70.000000"), false),
    ("sg.ResolutionQuality", "Render scale: 70%", Down("70.000000"), false),
    // 0 means no limit.
    ("FrameRateLimit", "FPS limit: none", Down("0.000000"), false),
    ("InGameFrameRateLimitType", "FPS limit in matches: none", Exactly("Unlimited"), false),
];
/// Riot's own file, one for each account that has played on the PC.
const VALORANT: &[Rule] = &[
    ("EAresIntSettingName::MaterialQuality", "Material quality", AtMost(0), false),
    ("EAresIntSettingName::TextureQuality", "Texture quality", AtMost(0), false),
    ("EAresIntSettingName::DetailQuality", "Detail quality", AtMost(0), true),
    ("EAresIntSettingName::UIQuality", "UI quality", AtMost(0), true),
    ("EAresIntSettingName::BloomQuality", "Bloom", AtMost(0), false),
    ("EAresBoolSettingName::DisableDistortion", "Distortion off", Exactly("True"), false),
];
/// Dynamic shadows stay: they show enemies around corners.
const CS2: &[Rule] = &[
    ("setting.videocfg_shadow_quality", "Global shadow quality", AtMost(0), true),
    ("setting.videocfg_particle_detail", "Particle detail", AtMost(0), true),
    ("setting.shaderquality", "Shader detail", AtMost(0), false),
    ("setting.videocfg_ao_detail", "Ambient occlusion", AtMost(0), false),
    ("setting.msaa_samples", "Anti-aliasing: at most 2X MSAA", AtMost(2), false),
    ("setting.videocfg_texture_detail", "Model and texture detail", AtMost(0), false),
    // Trilinear is slower than the sharper settings after it.
    ("setting.r_texturefilteringquality", "Texture filtering: Anisotropic 2X instead of Trilinear", Instead("1", "2"), false),
    ("setting.mat_vsync", "V-Sync", Exactly("0"), false),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Unreal,
    Cs2,
    Valorant,
}
impl Kind {
    fn rules(self) -> &'static [Rule] {
        match self {
            Kind::Unreal => UNREAL,
            Kind::Cs2 => CS2,
            Kind::Valorant => VALORANT,
        }
    }
    /// The place of a value in a line, when the line sets `key`.
    fn value_in(self, line: &str, key: &str) -> Option<(usize, usize)> {
        let start = line.len() - line.trim_start().len();
        match self {
            Kind::Unreal | Kind::Valorant => {
                let from = start + key.len() + 1;
                (line[start..].starts_with(key) && line[start + key.len()..].starts_with('=')).then(|| (from, line.trim_end().len().max(from)))
            }
            Kind::Cs2 => {
                let rest = line[start..].strip_prefix('"')?.strip_prefix(key)?.strip_prefix('"')?;
                let open = line.len() - rest.len() + rest.find('"')? + 1;
                Some((open, open + line[open..].find('"')?))
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Setting {
    pub name: String,
    pub now: String,
    pub low: String,
    /// Costs processor time, not only graphics.
    pub cpu: bool,
    #[serde(skip)]
    key: &'static str,
}

/// What would change in a settings file.
pub fn plan(text: &str, kind: Kind) -> Vec<Setting> {
    changes(text, kind, kind.rules())
}

/// What goes further down for the most FPS.
pub fn plan_most(text: &str, kind: Kind) -> Vec<Setting> {
    let mut out = if kind == Kind::Unreal { changes(text, kind, UNREAL_MOST) } else { Vec::new() };
    // PUBG has a scale of its own. Lowering both would count twice.
    if text.lines().any(|l| kind.value_in(l, "ScreenScale").is_some()) {
        out.retain(|s| s.key != "sg.ResolutionQuality");
    }
    out
}

fn changes(text: &str, kind: Kind, rules: &[Rule]) -> Vec<Setting> {
    rules
        .iter()
        .filter_map(|(key, name, want, cpu)| {
            let now = text.lines().find_map(|l| kind.value_in(l, key).map(|(a, b)| l[a..b].to_string()))?;
            let low = match want {
                AtMost(n) => (now.parse::<f64>().ok()? > *n as f64).then(|| n.to_string())?,
                Down(v) => (now.parse::<f64>().ok()? > v.parse::<f64>().ok()?).then(|| v.to_string())?,
                Instead(bad, good) => (now == *bad).then(|| good.to_string())?,
                Exactly(v) => (!now.eq_ignore_ascii_case(v)).then(|| v.to_string())?,
            };
            Some(Setting { name: name.to_string(), now, low, cpu: *cpu, key })
        })
        .collect()
}

/// Writes values into every line that sets them. Line ends and everything else stay as they were.
fn write_values(text: &str, kind: Kind, values: &BTreeMap<String, String>) -> String {
    text.split_inclusive('\n')
        .map(|line| {
            let hit = values.iter().find_map(|(k, v)| kind.value_in(line, k).map(|r| (r, v)));
            hit.map_or(line.to_string(), |((a, b), v)| format!("{}{v}{}", &line[..a], &line[b..]))
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Game {
    pub id: String,
    pub title: String,
    pub on: bool,
    pub changes: Vec<Setting>,
    /// Goes down only when the player asks for the most FPS.
    pub most: Vec<Setting>,
    #[serde(skip)]
    pub file: PathBuf,
    #[serde(skip)]
    pub kind: Kind,
    /// Its programs begin like this.
    #[serde(skip)]
    pub program: String,
}
impl Serialize for Kind {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(match self {
            Kind::Unreal => "unreal",
            Kind::Cs2 => "cs2",
            Kind::Valorant => "valorant",
        })
    }
}

/// Setting to its value before and the one Astral wrote.
type Saved = BTreeMap<String, BTreeMap<String, (String, String)>>;

fn load(store: &Path) -> Result<Saved, String> {
    match std::fs::read_to_string(store) {
        Ok(t) => serde_json::from_str(&t).map_err(|e| format!("The list of changed games cannot be read: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Saved::new()),
        Err(e) => Err(e.to_string()),
    }
}
fn save(store: &Path, s: &Saved) -> Result<(), String> {
    if let Some(d) = store.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let tmp = store.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(s).map_err(|e| e.to_string())?).and_then(|_| std::fs::rename(&tmp, store)).map_err(|e| format!("Could not save the undo list: {e}"))
}

fn plain(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|m| !crate::junk::is_reparse(&m))
}

fn read_file(path: &Path) -> Result<String, String> {
    if !plain(path) || !path.parent().is_some_and(plain) || std::fs::metadata(path).map_or(true, |m| m.len() > 2_000_000) {
        return Err("The game's settings file cannot be used.".into());
    }
    String::from_utf8(std::fs::read(path).map_err(|e| e.to_string())?).map_err(|_| "The game's settings file has a form Astral does not know.".into())
}

/// Some guides make the file read-only. That is kept.
fn write_file(path: &Path, text: &str) -> Result<(), String> {
    let old = std::fs::metadata(path).map_err(|e| e.to_string())?.permissions();
    if old.readonly() {
        let mut open = old.clone();
        #[allow(clippy::permissions_set_readonly_false)]
        open.set_readonly(false);
        std::fs::set_permissions(path, open).map_err(|e| e.to_string())?;
    }
    let r = std::fs::write(path, text).map_err(|e| format!("The game's settings could not be saved: {e}"));
    if old.readonly() {
        let _ = std::fs::set_permissions(path, old);
    }
    r
}

/// Folder in AppData to a name people know. An empty title means that it is not a game, or that its settings live online.
const NAMES: &[(&str, &str)] = &[("FortniteGame", "Fortnite"), ("TslGame", "PUBG"), ("Marvel", "Marvel Rivals"), ("VALORANT", ""), ("EpicGamesLauncher", ""), ("UnrealEngine", ""), ("UnrealEngineLauncher", "")];

/// Finds games with a settings file. `steam` is Steam's folder.
pub fn find(local: &Path, steam: Option<&Path>, store: &Path) -> Result<Vec<Game>, String> {
    let saved = load(store)?;
    let mut out = Vec::new();
    let mut add = |title: String, file: PathBuf, kind: Kind, program: &str| {
        let Ok(text) = read_file(&file) else { return };
        let id = file.display().to_string();
        if kind.rules().iter().filter(|r| text.lines().any(|l| kind.value_in(l, r.0).is_some())).count() >= if kind == Kind::Valorant { 1 } else { 3 } {
            out.push(Game { on: saved.contains_key(&id), changes: plan(&text, kind), most: plan_most(&text, kind), id, title, file, kind, program: program.to_lowercase() });
        }
    };
    if let Some(users) = steam.and_then(|s| std::fs::read_dir(s.join("userdata")).ok()) {
        let users: Vec<_> = users.flatten().map(|u| u.path().join("730/local/cfg/cs2_video.txt".split('/').collect::<PathBuf>())).filter(|f| f.is_file()).collect();
        for (n, f) in users.iter().enumerate() {
            add(if users.len() > 1 { format!("Counter-Strike 2 (account {})", n + 1) } else { "Counter-Strike 2".into() }, f.clone(), Kind::Cs2, "cs2.exe");
        }
    }
    let mut accounts: Vec<PathBuf> = std::fs::read_dir(local.join("VALORANT").join("Saved").join("Config"))
        .into_iter()
        .flatten()
        .flatten()
        .flat_map(|a| ["WindowsClient", "Windows"].map(|w| a.path().join(w).join("RiotUserSettings.ini")))
        .filter(|f| f.is_file())
        .collect();
    accounts.sort();
    let many = accounts.len() > 1;
    for (n, f) in accounts.into_iter().enumerate() {
        add(if many { format!("Valorant (account {})", n + 1) } else { "Valorant".into() }, f, Kind::Valorant, "VALORANT");
    }
    let mut dirs: Vec<_> = std::fs::read_dir(local).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| plain(p)).collect();
    dirs.sort();
    for d in dirs {
        let folder = d.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let title = NAMES.iter().find(|(f, _)| f.eq_ignore_ascii_case(&folder)).map_or(folder.as_str(), |n| n.1);
        if title.is_empty() {
            continue;
        }
        // The first one that is there: newer versions of a game leave the older folder behind.
        if let Some(f) = ["WindowsClient", "Windows", "WindowsNoEditor"].iter().map(|c| d.join("Saved").join("Config").join(c).join("GameUserSettings.ini")).find(|f| f.is_file()) {
            add(title.to_string(), f, Kind::Unreal, if folder.eq_ignore_ascii_case("FortniteGame") { "FortniteClient" } else { &folder });
        }
    }
    Ok(out)
}

/// Lowers the settings, and with `most` also the render scale and the FPS limit. What they were is written down first.
pub fn lower(g: &Game, most: bool, store: &Path) -> Result<Vec<Setting>, String> {
    let text = read_file(&g.file)?;
    let mut changes = plan(&text, g.kind);
    if most {
        changes.extend(plan_most(&text, g.kind));
    }
    if changes.is_empty() {
        return Err(format!("{} already has low settings.", g.title));
    }
    let mut saved = load(store)?;
    let mine = saved.entry(g.id.clone()).or_default();
    for c in &changes {
        // The very first value is the user's own.
        mine.entry(c.key.into()).and_modify(|v| v.1 = c.low.clone()).or_insert((c.now.clone(), c.low.clone()));
    }
    save(store, &saved)?;
    write_file(&g.file, &write_values(&text, g.kind, &changes.iter().map(|c| (c.key.to_string(), c.low.clone())).collect()))?;
    Ok(changes)
}

fn kind_of(file: &str) -> Kind {
    match file.to_lowercase() {
        f if f.ends_with("cs2_video.txt") => Kind::Cs2,
        f if f.ends_with("riotusersettings.ini") => Kind::Valorant,
        _ => Kind::Unreal,
    }
}

/// Puts the settings back. One that was changed in the game since then is left alone.
pub fn undo(id: &str, store: &Path) -> Result<(), String> {
    let mut saved = load(store)?;
    let Some(old) = saved.get(id).cloned() else { return Ok(()) };
    let (path, kind) = (Path::new(id), kind_of(id));
    // Uninstalled since then: nothing to put back.
    if path.is_file() {
        let text = read_file(path)?;
        let same = |k: &str, wrote: &str| text.lines().any(|l| kind.value_in(l, k).is_some_and(|(a, b)| l[a..b].eq_ignore_ascii_case(wrote) || matches!((l[a..b].parse::<f64>(), wrote.parse::<f64>()), (Ok(x), Ok(y)) if x == y)));
        let back = old.into_iter().filter(|(k, (_, wrote))| same(k, wrote)).map(|(k, (before, _))| (k, before)).collect();
        write_file(path, &write_values(&text, kind, &back))?;
    }
    saved.remove(id);
    save(store, &saved)
}

pub fn undo_all(store: &Path) -> Result<usize, String> {
    let ids: Vec<String> = load(store)?.into_keys().collect();
    for id in &ids {
        undo(id, store)?;
    }
    Ok(ids.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    const INI: &str = "[ScalabilityGroups]\r\nsg.ResolutionQuality=100.000000\r\nsg.ViewDistanceQuality=3\r\nsg.ShadowQuality=2\r\nsg.TextureQuality=3\r\nsg.EffectsQuality=0\r\n\r\n[/Script/FortniteGame.FortGameUserSettings]\r\nbUseVSync=True\r\nbUseVSyncOther=True\r\nPreferred=sg.ShadowQuality=2\r\n";
    const CFG: &str = "\"video.cfg\"\n{\n\t\"setting.mat_vsync\"\t\t\"0\"\n\t\"setting.videocfg_shadow_quality\"\t\t\"3\"\n\t\"setting.videocfg_dynamic_shadows\"\t\t\"1\"\n\t\"setting.r_texturefilteringquality\"\t\t\"1\"\n}\n";

    fn place(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("astral-games-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn settings_go_down_and_exactly_back() {
        let root = place("back");
        let store = root.join("games.json");
        let ini = root.join("local/FortniteGame/Saved/Config/WindowsClient/GameUserSettings.ini");
        let cfg = root.join("steam/userdata/123/730/local/cfg/cs2_video.txt");
        for (f, t) in [(&ini, INI), (&cfg, CFG), (&root.join("local/VALORANT/Saved/Config/Windows/GameUserSettings.ini"), INI), (&root.join("local/Notes/Saved/Config/Windows/GameUserSettings.ini"), "a=1\n")] {
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, t).unwrap();
        }
        let list = || find(&root.join("local"), Some(&root.join("steam")), &store).unwrap();
        let games = list();
        assert_eq!(games.iter().map(|g| (g.title.as_str(), g.on, g.changes.len())).collect::<Vec<_>>(), [("Counter-Strike 2", false, 2), ("Fortnite", false, 3)]);
        for g in &games {
            lower(g, false, &store).unwrap();
            assert!(lower(g, false, &store).is_err(), "already low");
        }
        let now = std::fs::read_to_string(&ini).unwrap();
        assert_eq!(now, INI.replace("sg.ViewDistanceQuality=3", "sg.ViewDistanceQuality=1").replacen("sg.ShadowQuality=2", "sg.ShadowQuality=0", 1).replace("bUseVSync=True", "bUseVSync=False"));
        assert!(std::fs::read_to_string(&cfg).unwrap().contains("dynamic_shadows\"\t\t\"1\"") && std::fs::read_to_string(&cfg).unwrap().contains("filteringquality\"\t\t\"2\""));
        assert!(list().iter().all(|g| g.on && g.changes.is_empty()));
        assert_eq!(undo_all(&store).unwrap(), 2);
        assert_eq!(std::fs::read_to_string(&ini).unwrap(), INI);
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), CFG);
        assert_eq!(undo_all(&store).unwrap(), 0);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn valorant_and_fortnites_performance_mode() {
        let root = place("riot");
        let store = root.join("games.json");
        let riot = "[Settings]\r\nEAresIntSettingName::MaterialQuality=2\r\nEAresIntSettingName::TextureQuality=0\r\nEAresBoolSettingName::ShowBlood=True\r\n";
        let f = root.join("VALORANT/Saved/Config/1234-eu/Windows/RiotUserSettings.ini");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, riot).unwrap();
        let g = find(&root, None, &store).unwrap();
        assert_eq!((g.len(), g[0].title.as_str(), g[0].changes.len()), (1, "Valorant", 1));
        lower(&g[0], false, &store).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), riot.replace("MaterialQuality=2", "MaterialQuality=0"));
        undo_all(&store).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), riot);
        let p = plan("[D3DRHIPreference]\nPreferredRHI=dx12\nPreferredFeatureLevel=sm6\n", Kind::Unreal);
        assert_eq!((p.len(), p[0].low.as_str()), (1, "es31"));
        assert!(plan("PreferredFeatureLevel=ES31\n", Kind::Unreal).is_empty());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_most_fps_lowers_the_scale_once_and_goes_back() {
        let root = place("most");
        let store = root.join("games.json");
        let ini = INI.replace("bUseVSync=True", "FrameRateLimit=144.000000\r\nbUseVSync=True");
        let f = root.join("FortniteGame/Saved/Config/WindowsClient/GameUserSettings.ini");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, &ini).unwrap();
        let game = || find(&root, None, &store).unwrap().remove(0);
        lower(&game(), false, &store).unwrap();
        assert_eq!((game().on, game().most.len()), (true, 2), "the picture stays sharp until the player asks");
        assert_eq!(lower(&game(), true, &store).unwrap().len(), 2);
        let now = std::fs::read_to_string(&f).unwrap();
        assert!(now.contains("sg.ResolutionQuality=70.000000\r\n") && now.contains("FrameRateLimit=0.000000\r\n"));
        // The game writes the same number in another way.
        std::fs::write(&f, now.replace("=70.000000", "=70")).unwrap();
        undo_all(&store).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), ini);
        let pubg = "ScreenScale=120.000000\nsg.ResolutionQuality=100.000000\nInGameFrameRateLimitType=DisplayBased\nFrameRateLimit=0.000000\n";
        assert_eq!(plan_most(pubg, Kind::Unreal).iter().map(|s| s.key).collect::<Vec<_>>(), ["ScreenScale", "InGameFrameRateLimitType"]);
        assert!(plan_most("sg.ResolutionQuality=0\n", Kind::Unreal).is_empty(), "0 lets the game choose");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn what_the_player_changed_later_stays() {
        let root = place("later");
        let store = root.join("games.json");
        let ini = root.join("TslGame/Saved/Config/WindowsNoEditor/GameUserSettings.ini");
        std::fs::create_dir_all(ini.parent().unwrap()).unwrap();
        std::fs::write(&ini, INI).unwrap();
        let mut p = std::fs::metadata(&ini).unwrap().permissions();
        p.set_readonly(true);
        std::fs::set_permissions(&ini, p).unwrap();
        lower(&find(&root, None, &store).unwrap()[0], false, &store).unwrap();
        assert!(std::fs::metadata(&ini).unwrap().permissions().readonly(), "still read-only");
        let t = std::fs::read_to_string(&ini).unwrap().replace("sg.ViewDistanceQuality=1", "sg.ViewDistanceQuality=2");
        write_file(&ini, &t).unwrap();
        undo_all(&store).unwrap();
        assert_eq!(std::fs::read_to_string(&ini).unwrap(), INI.replace("sg.ViewDistanceQuality=3", "sg.ViewDistanceQuality=2"));
        // A file that is gone does not stop the undo.
        lower(&find(&root, None, &store).unwrap()[0], false, &store).unwrap();
        std::fs::remove_dir_all(root.join("TslGame")).unwrap();
        assert_eq!(undo_all(&store).unwrap(), 1);
        let _ = std::fs::remove_dir_all(root);
    }
}
