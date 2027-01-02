//! Commands for long jobs, installing programs, repairing Windows, its features, OneDrive and the frame rate.

use crate::{busy, env_var, journal_path, new_reg, new_sh, now_secs};
use astral_core::features::{self, Feature};
use astral_core::fps::{self, Run};
use astral_core::games::{self, Game};
use astral_core::gpu_power::{self, Card};
use astral_core::job::{self, Status};
use astral_core::log::{self, Level};
use astral_core::overlays::{self, Overlay};
use astral_core::stutter::{self, Moment};
use astral_core::winget::{self, Newer, Package};
use astral_core::onedrive;
use astral_core::{Hive, RawVal, Registry};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use sysinfo::{ProcessesToUpdate, System};
use tauri::Manager;

#[cfg(not(windows))]
const ONLY: &str = "Astral Windows Tool only works on Windows.";

async fn work<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn job_status() -> Option<Status> {
    job::status()
}
#[tauri::command]
pub fn job_stop() {
    job::stop();
}

// ---------- installing ----------

/// The names of every program Windows lists.
fn listed_names() -> Result<Vec<String>, String> {
    Ok(astral_core::programs::scan(&crate::new_reg(), &|n| crate::env_var(n))?.into_iter().map(|p| p.name).collect())
}

/// The same list as `winget_list`, at once, from the registry alone.
#[tauri::command]
pub async fn programs_present() -> Result<Vec<Package>, String> {
    work(|| Ok(winget::mark(&listed_names()?))).await
}

/// Installs or updates the driver that reads the processor's and the memory's temperatures. Only when the user pressed the button.
#[tauri::command]
pub fn sensors_install() -> Result<(), String> {
    job::begin("Turn on temperatures", false, || {
        #[cfg(windows)]
        return astral_core::chip::install();
        #[cfg(not(windows))]
        Err(ONLY.into())
    })
}

#[tauri::command]
pub async fn winget_list() -> Result<Vec<Package>, String> {
    #[cfg(windows)]
    return work(|| winget::list(&listed_names()?)).await;
    #[cfg(not(windows))]
    Err(ONLY.into())
}

/// What `winget_updates` found last. Only these can be updated.
static FOUND: Mutex<Vec<Newer>> = Mutex::new(Vec::new());

#[tauri::command]
pub async fn winget_updates() -> Result<Vec<Newer>, String> {
    #[cfg(windows)]
    return work(|| {
        let list = winget::upgrades()?;
        *FOUND.lock().map_err(busy)? = list.clone();
        Ok(list)
    })
    .await;
    #[cfg(not(windows))]
    Err(ONLY.into())
}

#[tauri::command]
pub fn winget_run(ids: Vec<String>, upgrade: bool) -> Result<(), String> {
    let known: Vec<(String, String)> = if upgrade { FOUND.lock().map_err(busy)?.iter().map(|n| (n.id.clone(), n.name.clone())).collect() } else { winget::packages().iter().map(|p| (p.id.clone(), p.title.clone())).collect() };
    let items: Vec<_> = known.into_iter().filter(|(id, _)| ids.contains(id) && winget::id_ok(id)).collect();
    if items.is_empty() {
        return Err("Nothing was chosen.".into());
    }
    job::begin(if upgrade { "Update programs" } else { "Install programs" }, true, move || {
        #[cfg(windows)]
        return winget::each(&items, upgrade);
        #[cfg(not(windows))]
        Err(format!("{ONLY} {}", items.len()))
    })
}

// ---------- repair ----------

#[tauri::command]
pub fn windows_repair(what: String) -> Result<(), String> {
    match what.as_str() {
        "files" => job::begin("Repair Windows files", true, || {
            #[cfg(windows)]
            return astral_core::restore::windows_files();
            #[cfg(not(windows))]
            Err(ONLY.into())
        }),
        "update" => job::begin("Reset Windows Update", false, || {
            #[cfg(windows)]
            return astral_core::restore::windows_update(&new_sh());
            #[cfg(not(windows))]
            Err(ONLY.into())
        }),
        _ => Err("Unknown repair.".into()),
    }
}

// ---------- features ----------

fn features_file() -> PathBuf {
    journal_path().with_file_name("features.json")
}

fn dism(args: &[&str]) -> Result<i32, String> {
    #[cfg(windows)]
    return job::run(&astral_core::native::system_program("dism").ok_or("dism was not found on this PC.")?, args).map(|r| r.0);
    #[cfg(not(windows))]
    Err(format!("{ONLY} {}", args.len()))
}

#[tauri::command]
pub async fn features_list() -> Result<Vec<Feature>, String> {
    work(|| features::list(&new_sh())).await
}

#[tauri::command]
pub async fn feature_set(id: String, on: bool) -> Result<(), String> {
    work(move || {
        let now = features::list(&new_sh())?;
        let f = now.iter().find(|f| f.id == id).cloned().ok_or("This Windows does not have that feature.")?;
        job::begin(&format!("Turn {} {}", if on { "on" } else { "off" }, f.title), false, move || {
            job::step(if on { "Windows may need to download it" } else { "Windows removes it" });
            let restart = features::set(&features_file(), &now, &id, on, &mut dism)?;
            Ok(format!("{} is {}.{}", f.title, if on { "on" } else { "off" }, if restart { " Restart the PC to finish." } else { "" }))
        })
    })
    .await
}

/// Part of "Undo all changes".
pub fn undo_features() -> Result<usize, String> {
    let saved = features::load(&features_file());
    if saved.is_empty() {
        return Ok(0);
    }
    log::scope("Undo Windows features", || {
        let now = features::list(&new_sh())?;
        let failed: Vec<String> = saved.iter().filter_map(|(id, was)| features::set(&features_file(), &now, id, *was, &mut dism).err()).collect();
        if failed.is_empty() { Ok(saved.len()) } else { Err(failed.join(" ")) }
    })
}

// ---------- OneDrive ----------

#[tauri::command]
pub async fn onedrive_status() -> Result<onedrive::Status, String> {
    work(|| Ok(onedrive::status(&new_reg(), &|n| env_var(n)))).await
}

#[tauri::command]
pub fn onedrive_remove() -> Result<(), String> {
    job::begin("Uninstall OneDrive", false, || {
        #[cfg(windows)]
        {
            let left = onedrive::remove(&mut new_reg(), &new_sh(), &|n| env_var(n))?;
            left.iter().for_each(|l| log::line(Level::Warn, format!("Still in use: {l}")));
            return Ok(if left.is_empty() { "OneDrive is uninstalled. Your own files are still there.".into() } else { "OneDrive is uninstalled. Some of its files are in use until the PC restarts.".into() });
        }
        #[cfg(not(windows))]
        Err(ONLY.into())
    })
}

#[tauri::command]
pub fn onedrive_back() -> Result<(), String> {
    job::begin("Install OneDrive", true, || {
        onedrive::allow_again(&mut new_reg());
        #[cfg(windows)]
        return winget::each(&[("Microsoft.OneDrive".into(), "OneDrive".into())], false);
        #[cfg(not(windows))]
        Err(ONLY.into())
    })
}

// ---------- saved choices ----------

/// Writes the file to the Downloads folder and gives its place.
#[tauri::command]
pub async fn save_choices(app: tauri::AppHandle, text: String) -> Result<String, String> {
    if text.len() > 200_000 {
        return Err("The file is too big.".into());
    }
    let dir = app.path().download_dir().map_err(|e| e.to_string())?;
    work(move || {
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        // Never over an older one.
        let path = (1..1000).map(|n| dir.join(if n == 1 { "Astral choices.json".to_string() } else { format!("Astral choices {n}.json") })).find(|p| !p.exists()).ok_or("There are too many saved files in Downloads.")?;
        std::fs::write(&path, text).map_err(|e| format!("Could not save the file: {e}"))?;
        log::line(Level::Info, format!("Saved your choices: {}", path.display()));
        Ok(path.display().to_string())
    })
    .await
}

// ---------- background programs ----------

/// Browsers and sync programs that can wait while a game runs. Never voice chat, recording or drivers, and never a
/// launcher that starts games: Windows hands its low priority down to the game.
const CAN_WAIT: &[&str] = &["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe", "steamwebhelper.exe", "epicwebhelper.exe", "galaxyclient helper.exe", "onedrive.exe", "dropbox.exe", "googledrivefs.exe", "spotify.exe", "ms-teams.exe", "slack.exe", "whatsapp.exe", "wallpaper32.exe", "wallpaper64.exe", "searchindexer.exe"];

/// Process number and when it started, so a number that is used again is not mistaken for the old program.
static WAITING: Mutex<Vec<(u32, u64)>> = Mutex::new(Vec::new());

/// The same list on disk. Astral can be closed while the game runs, and must still find them when Game Mode stops.
fn waiting_file() -> PathBuf {
    journal_path().with_file_name("waiting.json")
}

/// Part of Game Mode. The game itself is never touched.
pub fn let_background_wait(yes: bool) {
    // Only when memory is short. Otherwise the programs would just have to fetch it again.
    if yes && matches!(memory_left(), (left, all) if left < all / 4) {
        free_up(false);
    }
    let mut list = WAITING.lock().unwrap_or_else(|e| e.into_inner());
    if list.is_empty() {
        *list = astral_core::kept::read(&waiting_file()).ok().flatten().unwrap_or_default();
    }
    if !yes && list.is_empty() {
        return;
    }
    let all = processes();
    let mut names = std::collections::BTreeSet::new();
    let mut change = |pid: u32, name: &str| {
        #[cfg(windows)]
        let done = astral_core::native::give_way(pid, yes);
        #[cfg(not(windows))]
        let done = pid == 0;
        if done {
            names.insert(name.to_string());
        }
        done
    };
    if yes {
        for (pid, p) in all.processes() {
            let name = p.name().to_string_lossy().to_lowercase();
            if CAN_WAIT.contains(&name.as_str()) && change(pid.as_u32(), &name) {
                list.push((pid.as_u32(), p.start_time()));
            }
        }
    } else {
        for (pid, start) in list.drain(..) {
            if let Some(p) = all.process(sysinfo::Pid::from_u32(pid)).filter(|p| p.start_time() == start) {
                change(pid, &p.name().to_string_lossy().to_lowercase());
            }
        }
    }
    if let Ok(text) = serde_json::to_string(&*list) {
        let _ = astral_core::kept::write(&waiting_file(), &text);
    }
    if !names.is_empty() {
        let names = names.into_iter().collect::<Vec<_>>().join(", ");
        log::line(Level::Change, if yes { format!("These give way to the game: {names}") } else { format!("Back to normal: {names}") });
    }
}

// ---------- the game's own cores ----------

/// Looks every few seconds for Counter-Strike 2 and the launchers, and gives them the cores the user chose.
pub fn watch_cores() {
    #[cfg(windows)]
    std::thread::spawn(|| {
        use astral_core::cores;
        let mode = |value: &str| match new_reg().read(Hive::Hkcu, cores::KEY, value) {
            Ok(Some(RawVal::Dword(m @ 1..=2))) => m,
            _ => 0,
        };
        // Who was given what, so it is done once.
        let mut done: std::collections::BTreeMap<u32, u32> = Default::default();
        loop {
            std::thread::sleep(std::time::Duration::from_secs(4));
            let (game, launcher) = (mode(cores::VALUE), mode(cores::LAUNCHER_VALUE));
            // Nothing to do for almost everybody, so nothing is looked up.
            if game == 0 && launcher == 0 && done.is_empty() {
                continue;
            }
            let mut seen = std::collections::BTreeSet::new();
            for (pid, p) in processes().processes() {
                let (pid, name) = (pid.as_u32(), p.name().to_string_lossy().into_owned());
                let is_game = name.eq_ignore_ascii_case(cores::GAME);
                if !is_game && !cores::LAUNCHERS.iter().any(|l| name.eq_ignore_ascii_case(l)) {
                    continue;
                }
                seen.insert(pid);
                let want = if is_game { game } else { launcher };
                if done.get(&pid).copied().unwrap_or(0) == want {
                    continue;
                }
                let all = cores::cpus();
                let ids = if want == 0 { Vec::new() } else { cores::choose(&all, want).unwrap_or_default() };
                let ok = if is_game { cores::give(pid, &ids) } else { cores::allow(pid, cores::mask(&all, &ids)) };
                let who = if is_game { "Counter-Strike 2".to_string() } else { format!("{name} and the games it starts") };
                log::line(if ok { Level::Change } else { Level::Warn }, match (ok, want) {
                    (false, _) => format!("The cores of {who} could not be chosen"),
                    (true, 0) => format!("{who}: every core again"),
                    (true, _) => format!("{who}: {} chosen processors", ids.len()),
                });
                done.insert(pid, want);
            }
            done.retain(|pid, want| seen.contains(pid) && *want != 0);
        }
    });
}

// ---------- what is running ----------

#[derive(Serialize)]
pub struct Busy {
    name: String,
    /// Share of the whole processor.
    cpu: f32,
    bytes: u64,
    /// Whether Game Mode makes it give way.
    waits: bool,
}

/// Never offered for closing: drivers, security, anti-cheat and Astral with its window.
const KEEP: &[&str] = &["astral-windows-tool.exe", "msedgewebview2.exe", "vgc.exe", "vgtray.exe", "faceitservice.exe", "faceitclient.exe", "easyanticheat.exe", "beservice.exe", "msmpeng.exe", "nvcontainer.exe", "nvdisplay.container.exe", "amdrsserv.exe", "radeonsoftware.exe", "audiodg.exe"];

fn can_close(p: &sysinfo::Process) -> bool {
    let windows = env_var("SystemRoot").unwrap_or_default().to_lowercase();
    let name = p.name().to_string_lossy().to_lowercase();
    // Without a path it is protected, so it is left alone.
    p.exe().is_some_and(|e| !windows.is_empty() && !e.to_string_lossy().to_lowercase().starts_with(&(windows + "\\"))) && !KEEP.contains(&name.as_str())
}

/// The programs that take the most processor time and memory right now.
#[tauri::command]
pub async fn busy_programs() -> Result<Vec<Busy>, String> {
    work(|| {
        let mut s = processes();
        std::thread::sleep(std::time::Duration::from_millis(1500));
        s.refresh_processes(ProcessesToUpdate::All, true);
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f32;
        let mut sum: std::collections::BTreeMap<String, (f32, u64)> = Default::default();
        for p in s.processes().values().filter(|p| can_close(p)) {
            let e = sum.entry(p.name().to_string_lossy().into_owned()).or_default();
            e.0 += p.cpu_usage() / cores;
            e.1 += p.memory();
        }
        let mut list: Vec<Busy> = sum.into_iter().map(|(name, (cpu, bytes))| Busy { waits: CAN_WAIT.contains(&name.to_lowercase().as_str()), name, cpu, bytes }).filter(|b| b.cpu >= 0.5 || b.bytes > 150_000_000).collect();
        // One percent of the processor weighs as much as 200 MB.
        list.sort_by(|a, b| (b.cpu as f64 + b.bytes as f64 / 2e8).total_cmp(&(a.cpu as f64 + a.bytes as f64 / 2e8)));
        list.truncate(10);
        Ok(list)
    })
    .await
}

/// Asks a program to close, as its own X does, so it can save first. Tells whether it is gone.
#[tauri::command]
pub async fn close_program(name: String) -> Result<bool, String> {
    work(move || {
        let there = || processes().processes().values().any(|p| p.name().to_string_lossy() == name.as_str() && can_close(p));
        if !there() {
            return Ok(true);
        }
        log::scope(&format!("Close {name}"), || {
            use astral_core::Shell;
            let _ = new_sh().run("taskkill", &["/IM", &name]);
            for _ in 0..8 {
                std::thread::sleep(std::time::Duration::from_millis(500));
                if !there() {
                    return Ok(true);
                }
            }
            log::line(Level::Info, "It is still running");
            Ok(false)
        })
    })
    .await
}

// ---------- settings in games ----------

fn games_file() -> PathBuf {
    journal_path().with_file_name("games.json")
}

fn find_games() -> Result<Vec<Game>, String> {
    let local = env_var("LOCALAPPDATA").map(PathBuf::from).filter(|p| p.is_absolute()).ok_or("Windows' folder for settings was not found.")?;
    let steam = match new_reg().read(Hive::Hkcu, "Software\\Valve\\Steam", "SteamPath") {
        Ok(Some(RawVal::Str(t))) => Some(PathBuf::from(t)).filter(|p| p.is_absolute()),
        _ => None,
    };
    games::find(&local, steam.as_deref(), &games_file())
}

#[tauri::command]
pub async fn games_list() -> Result<Vec<Game>, String> {
    work(find_games).await
}

/// Lowers the settings of one game, or puts them back.
#[tauri::command]
pub async fn game_lower(id: String, on: bool, most: bool) -> Result<(), String> {
    work(move || {
        let g = find_games()?.into_iter().find(|g| g.id == id).ok_or("This game is not here any more.")?;
        // A game writes its settings when it closes, and would undo this.
        if is_running(&g) {
            return Err(format!("Close {} first.", g.title));
        }
        log::scope(&format!("{} settings in {}", if on { "Lower" } else { "Put back" }, g.title), || {
            if !on {
                return games::undo(&g.id, &games_file());
            }
            let done = games::lower(&g, most, &games_file())?;
            done.iter().for_each(|c| log::line(Level::Change, format!("{}: {} -> {}", c.name, c.now, c.low)));
            Ok(())
        })
    })
    .await
}

/// Part of "Undo all changes".
pub fn undo_games() -> Result<usize, String> {
    // A game that is running writes its settings when it closes, and would undo this.
    let running: Vec<Game> = find_games().unwrap_or_default().into_iter().filter(|g| g.on && is_running(g)).collect();
    let (n, mut failed) = games::undo_all(&games_file(), &running.iter().map(|g| g.id.clone()).collect::<Vec<_>>())?;
    failed.extend(running.iter().map(|g| format!("Close {} and undo again to get its settings back.", g.title)));
    if failed.is_empty() { Ok(n) } else { Err(failed.join(" ")) }
}

fn is_running(g: &Game) -> bool {
    processes().processes().values().any(|p| p.name().to_string_lossy().to_lowercase().starts_with(&g.program))
}

// ---------- graphics card power ----------

fn power_file() -> PathBuf {
    journal_path().with_file_name("gpu-power")
}

#[derive(Serialize)]
pub struct CardPower {
    on: bool,
    cards: Vec<Card>,
}

#[tauri::command]
pub async fn gpu_power() -> Result<CardPower, String> {
    work(|| Ok(CardPower { on: gpu_power::is_on(&power_file()), cards: gpu_power::cards(&new_sh()) })).await
}

#[tauri::command]
pub async fn gpu_power_set(on: bool) -> Result<(), String> {
    work(move || {
        log::scope(if on { "Raise the graphics card's power limit" } else { "Normal power limit for the graphics card" }, || {
            if !on {
                return undo_power().map(|_| ());
            }
            for c in gpu_power::raise(&new_sh(), &power_file())? {
                log::line(Level::Change, format!("{}: {:.0} W -> {:.0} W", c.name, c.now, c.max));
            }
            Ok(())
        })
    })
    .await
}

/// Part of "Undo all changes".
pub fn undo_power() -> Result<bool, String> {
    gpu_power::undo(&new_sh(), &power_file())
}

/// When the graphics driver has crashed lately, in milliseconds since 1970.
#[tauri::command]
pub async fn graphics_crashes() -> Result<Vec<u64>, String> {
    work(|| astral_core::crashes::graphics(&new_sh())).await
}

/// The driver forgets the limit at a restart. Nothing happens for those who never turned it on.
pub fn keep_power() {
    if gpu_power::is_on(&power_file()) {
        std::thread::spawn(|| {
            // Never again on a card whose driver has crashed with it.
            let since = std::fs::metadata(power_file()).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
            if astral_core::crashes::graphics(&new_sh()).is_ok_and(|all| all.iter().any(|t| *t > since)) {
                let _ = undo_power();
                return log::line(Level::Warn, "The graphics driver has crashed since the power limit was raised, so the normal limit is back.");
            }
            match gpu_power::raise(&new_sh(), &power_file()) {
                Ok(c) if !c.is_empty() => log::line(Level::Change, "The graphics card has its higher power limit again."),
                Ok(_) => {}
                Err(e) => log::line(Level::Warn, e),
            }
        });
    }
}

// ---------- graphics card clocks ----------

use astral_core::gpu_clock::{self, Boost};

fn clock_file() -> PathBuf {
    journal_path().with_file_name("gpu-clock.json")
}

#[cfg(windows)]
use gpu_clock::Clocks;
#[cfg(not(windows))]
struct Clocks;
#[cfg(not(windows))]
impl gpu_clock::Driver for Clocks {
    fn cards(&self) -> Vec<gpu_clock::Card> {
        Vec::new()
    }
    fn set(&self, _: u32, _: Boost) -> Result<(), String> {
        Err(ONLY.into())
    }
}

#[derive(Serialize)]
pub struct CardClock {
    cards: Vec<gpu_clock::Card>,
    /// What the user chose, and whether it is kept or only on trial.
    saved: Option<gpu_clock::Saved>,
}

#[tauri::command]
pub async fn gpu_clock() -> Result<CardClock, String> {
    work(|| {
        use gpu_clock::Driver;
        // The sliders end where Astral or the driver ends.
        let cards = Clocks.cards().into_iter().map(|c| gpu_clock::Card { most: gpu_clock::fit(Boost { core: i32::MAX, memory: i32::MAX }, c.most), ..c }).collect();
        Ok(CardClock { cards, saved: gpu_clock::load(&clock_file()) })
    })
    .await
}

/// Until the next restart, or until it is kept. No clocks at all puts the normal ones back.
#[tauri::command]
pub async fn gpu_clock_try(index: u32, core: i32, memory: i32) -> Result<(), String> {
    work(move || {
        log::scope("Change the graphics card's clocks", || {
            let b = gpu_clock::attempt(&Clocks, &clock_file(), index, Boost { core, memory }, now_secs())?;
            log::line(Level::Change, format!("Graphics card: core +{} MHz, memory +{} MHz", b.core, b.memory));
            Ok(())
        })
    })
    .await
}

#[tauri::command]
pub async fn gpu_clock_keep() -> Result<(), String> {
    work(|| gpu_clock::keep(&clock_file(), now_secs())).await
}

/// Part of "Undo all changes".
pub fn undo_clock() -> Result<bool, String> {
    gpu_clock::undo(&Clocks, &clock_file())
}

/// The driver forgets the clocks at a restart. Nothing happens for those who never changed them.
pub fn keep_clock() {
    if gpu_clock::load(&clock_file()).is_none() {
        return;
    }
    std::thread::spawn(|| {
        // When Windows does not answer, it may have crashed: then the clocks stay normal.
        let crashed = |since: u64| {
            let after = |r: Result<Vec<u64>, String>| r.map_or(true, |all| all.iter().any(|t| *t > since * 1000));
            after(astral_core::crashes::graphics(&new_sh())) || after(astral_core::crashes::hard_stops(&new_sh()))
        };
        match gpu_clock::again(&Clocks, &clock_file(), &crashed) {
            Ok(Some(b)) => log::line(Level::Change, format!("The graphics card has your clocks again: core +{} MHz, memory +{} MHz", b.core, b.memory)),
            Ok(None) => {}
            Err(e) => log::line(Level::Warn, e),
        }
    });
}

// ---------- servers, BIOS and programs in the way ----------

/// Ping to the places where games have their servers.
#[tauri::command]
pub async fn game_servers() -> Result<astral_core::servers::Found, String> {
    alone(|| log::scope("Ping game servers", || {
        let f = astral_core::servers::look(&astral_core::drivers::Internet)?;
        for (what, l) in [("Counter-Strike", &f.cs2), ("Cities", &f.cities)] {
            if let Some(p) = l.first() {
                log::line(Level::Info, format!("{what}: {} is nearest, {:.0} ms. {} answered", p.name, p.ping.usual_ms, l.len()));
            }
        }
        Ok(f)
    })).await
}

/// Programs that often make games stutter. Changes nothing.
#[tauri::command]
pub async fn hogs_list() -> Result<Vec<astral_core::hogs::Hog>, String> {
    work(|| {
        let names: Vec<String> = processes().processes().values().map(|p| p.name().to_string_lossy().into_owned()).collect();
        Ok(astral_core::hogs::find(&names, &listed_names()?))
    })
    .await
}

/// What the BIOS can do for this PC. Only reads.
#[tauri::command]
pub async fn bios_guide() -> Result<astral_core::bios::Guide, String> {
    work(|| {
        use astral_core::{bios, sensors};
        let hw = sensors::read_hardware_info(&new_sh()).ok_or("Windows did not tell what is in this PC.")?;
        Ok(bios::guide(&bios::read(&new_sh())?, &hw, &log::today()))
    })
    .await
}

/// Restarts the PC straight into the BIOS. Only after the user said yes.
#[tauri::command]
pub async fn bios_restart() -> Result<(), String> {
    work(|| log::scope("Restart into the BIOS", || {
        use astral_core::Shell;
        let o = new_sh().run("shutdown", &["/r", "/fw", "/t", "5"])?;
        if o.ok { Ok(()) } else { Err("This PC cannot be told to open its BIOS. Restart it and press the key instead.".into()) }
    }))
    .await
}

// ---------- memory ----------

#[derive(Serialize)]
pub struct Freed {
    /// Memory programs can take, in bytes.
    before: u64,
    after: u64,
    programs: usize,
}

fn memory_left() -> (u64, u64) {
    let mut s = System::new();
    s.refresh_memory();
    (s.available_memory(), s.total_memory())
}

/// Takes unused memory from programs that can wait. `files` also empties Windows' store of files it has read.
fn free_up(files: bool) -> Freed {
    let before = memory_left().0;
    let mut names = std::collections::BTreeSet::new();
    for (pid, p) in processes().processes() {
        let name = p.name().to_string_lossy().to_lowercase();
        #[cfg(windows)]
        let done = CAN_WAIT.contains(&name.as_str()) && astral_core::native::trim(pid.as_u32());
        #[cfg(not(windows))]
        let done = CAN_WAIT.contains(&name.as_str()) && pid.as_u32() == 0;
        if done {
            names.insert(name);
        }
    }
    #[cfg(windows)]
    if files && !astral_core::native::drop_file_cache() {
        log::line(Level::Warn, "Windows would not empty its store of read files.");
    }
    #[cfg(not(windows))]
    let _ = files;
    let after = memory_left().0;
    let gb = |b: u64| b as f64 / 1_073_741_824.0;
    log::line(Level::Change, format!("Free memory: {:.1} GB -> {:.1} GB{}", gb(before), gb(after), if names.is_empty() { String::new() } else { format!(", taken from {}", names.iter().cloned().collect::<Vec<_>>().join(", ")) }));
    Freed { before, after, programs: names.len() }
}

#[tauri::command]
pub async fn free_memory() -> Result<Freed, String> {
    work(|| log::scope("Free memory", || Ok(free_up(true)))).await
}

// ---------- frame rate ----------

static MEASURING: AtomicBool = AtomicBool::new(false);
static END: AtomicBool = AtomicBool::new(false);

fn fps_file() -> PathBuf {
    journal_path().with_file_name("fps.json")
}

fn processes() -> System {
    let mut s = System::new();
    s.refresh_processes(ProcessesToUpdate::All, true);
    s
}

#[tauri::command]
pub async fn fps_history() -> Result<Vec<Run>, String> {
    Ok(fps::load(&fps_file()))
}

/// Waits, measures, and answers when it is ready. A test of a tweak asks not to `save`, so that only its own runs are compared.
#[tauri::command]
pub async fn fps_measure(wait: u32, seconds: u32, save: bool) -> Result<Vec<Run>, String> {
    alone(move || log::scope("Measure the frame rate", || measure(wait.min(60), seconds.clamp(5, 600), save))).await
}

/// One measurement at a time: they would disturb each other.
async fn alone<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    if MEASURING.swap(true, Ordering::SeqCst) {
        return Err("A measurement is already running.".into());
    }
    END.store(false, Ordering::SeqCst);
    let r = work(f).await;
    MEASURING.store(false, Ordering::SeqCst);
    r
}

/// The clock Windows puts on its events: steps of 100 ns since 1601.
fn event_clock() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| (d.as_nanos() / 100) as i64) + 116_444_736_000_000_000
}

/// A reading, and the programs that used the processor most. Which one is the game is only known afterwards.
type Seen = (Moment, Vec<(String, f32)>);

/// Reads the PC about once a second until `stop`.
fn watch_pc(stop: &AtomicBool) -> Vec<Seen> {
    use std::time::{Duration, Instant};
    let mut out = Vec::new();
    let mut s = System::new();
    s.refresh_cpu_usage();
    s.refresh_processes(ProcessesToUpdate::All, true);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()) as f32;
    let mut next = Instant::now() + Duration::from_secs(1);
    while !stop.load(Ordering::SeqCst) {
        if Instant::now() < next {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }
        next = Instant::now() + Duration::from_secs(1);
        s.refresh_cpu_usage();
        s.refresh_memory();
        s.refresh_processes(ProcessesToUpdate::All, true);
        let mut sum: std::collections::BTreeMap<String, f32> = Default::default();
        for (_, p) in s.processes().iter().filter(|(pid, _)| pid.as_u32() > 4) {
            *sum.entry(p.name().to_string_lossy().into_owned()).or_default() += p.cpu_usage() / threads;
        }
        let mut busiest: Vec<(String, f32)> = sum.into_iter().filter(|p| p.1 >= 0.5).collect();
        busiest.sort_by(|a, b| b.1.total_cmp(&a.1));
        busiest.truncate(5);
        let mut m = Moment { clock: event_clock(), cpu: s.global_cpu_usage(), thread: s.cpus().iter().map(|c| c.cpu_usage()).fold(0.0, f32::max), free: if s.total_memory() > 0 { s.available_memory() as f32 / s.total_memory() as f32 } else { 1.0 }, ..Default::default() };
        let (mhz, gpus) = astral_core::sensors::read_live(&new_sh());
        m.cpu_mhz = mhz;
        // The card games use has the most memory of its own.
        if let Some(g) = gpus.iter().max_by_key(|g| g.vram_total_mb.unwrap_or(0)) {
            m.gpu = g.usage_pct;
            m.gpu_mhz = g.core_mhz;
            m.gpu_c = g.temp_c;
            m.gpu_hot_c = g.hot_c;
            m.vram = g.vram_used_mb.zip(g.vram_total_mb).filter(|v| v.1 > 1024).map(|(u, t)| u as f32 / t as f32);
        }
        #[cfg(windows)]
        if let Some(c) = astral_core::chip::read() {
            m.cpu_c = c.cpu_temp_c;
        }
        out.push((m, busiest));
    }
    out
}

fn measure(wait: u32, seconds: u32, save: bool) -> Result<Vec<Run>, String> {
    use std::time::{Duration, Instant};
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(wait as u64) {
        if END.load(Ordering::SeqCst) {
            return Err("Stopped before it began.".into());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    // The game may be closed before the measurement ends, so its name is remembered from the start too.
    let before = processes();
    let start = Instant::now();
    let go_on = move || start.elapsed() < Duration::from_secs(seconds as u64) && !END.load(Ordering::SeqCst);
    let stop = AtomicBool::new(false);
    let (frames, seen) = std::thread::scope(|s| {
        let watcher = s.spawn(|| watch_pc(&stop));
        #[cfg(windows)]
        let frames = fps::measure(go_on);
        #[cfg(not(windows))]
        let frames: Result<fps::Frames, String> = { let _ = go_on(); Err(ONLY.into()) };
        stop.store(true, Ordering::SeqCst);
        (frames, watcher.join().unwrap_or_default())
    });
    let frames = frames?;
    let after = processes();
    let name = |pid: u32| [&after, &before].iter().find_map(|s| s.process(sysinfo::Pid::from_u32(pid)).map(|p| p.name().to_string_lossy().into_owned()));
    let (game, stats, times) = fps::pick(&frames, &name).ok_or("No game was seen. Start it, go back to it during the countdown, and play until the time is up. Games that use Vulkan or OpenGL may not show.")?;
    log::line(Level::Info, format!("{game}: {:.1} FPS on average, 1% low {:.1}, 0.1% low {:.1}", stats.average, stats.low1, stats.low01));
    // Astral's own work, and what draws the game on the screen, is not something else.
    const OWN: &[&str] = &["astral-windows-tool.exe", "msedgewebview2.exe", "dwm.exe", "csrss.exe"];
    let moments = seen.into_iter().map(|(m, busiest)| Moment { other: busiest.into_iter().find(|(n, _)| !n.eq_ignore_ascii_case(&game) && !OWN.contains(&n.to_lowercase().as_str())), ..m }).collect();
    let report = stutter::explain(times, moments);
    log::line(Level::Info, format!("{} hitches, {:.1} a minute{}", report.hitches.len(), report.per_minute, report.causes.first().map(|c| format!(". {}: {}", c.title, c.seen)).unwrap_or_default()));
    let run = Run { at: now_secs(), game, stats, report: Some(report) };
    if save { fps::save(&fps_file(), run) } else { Ok(vec![run]) }
}

/// Which driver holds the processor longest.
#[tauri::command]
pub async fn driver_delay(seconds: u32) -> Result<astral_core::latency::Report, String> {
    alone(move || log::scope("Measure the drivers' delay", || {
        let start = std::time::Instant::now();
        let go_on = move || start.elapsed().as_secs() < seconds.clamp(5, 300) as u64 && !END.load(Ordering::SeqCst);
        #[cfg(windows)]
        let r = astral_core::latency::measure(go_on)?;
        #[cfg(not(windows))]
        let r = if go_on() { return Err(ONLY.into()) } else { astral_core::latency::Report::default() };
        if let Some(d) = r.drivers.first() {
            log::line(Level::Info, format!("Longest: {} ({}), {:.0} microseconds", d.file, d.what, d.worst_us));
        }
        Ok(r)
    })).await
}

/// One part of the test of the connection: "idle", "down" or "up".
#[tauri::command]
pub async fn lag_part(part: String, seconds: u32) -> Result<astral_core::lag::Stage, String> {
    alone(move || log::scope(&format!("Measure the connection: {part}"), || {
        let r = astral_core::lag::stage(&part, seconds.clamp(3, 30), &|| !END.load(Ordering::SeqCst))?;
        log::line(Level::Info, format!("Ping {:.0} ms, slowest {:.0} ms, {} of {} lost{}", r.internet.usual_ms, r.internet.worst_ms, r.internet.lost, r.internet.sent, r.mbps.map(|m| format!(", {m:.0} Mbit/s")).unwrap_or_default()));
        Ok(r)
    })).await
}

// ---------- drivers ----------

/// Looks at the makers' pages for newer drivers. Changes nothing.
#[tauri::command]
pub async fn drivers_look() -> Result<astral_core::drivers::Found, String> {
    work(|| log::scope("Look for newer drivers", || {
        use astral_core::drivers;
        let list: Vec<(String, String)> = astral_core::programs::scan(&new_reg(), &|n| env_var(n))?.into_iter().map(|p| (p.name, p.version)).collect();
        let found = drivers::look(&drivers::Internet, &drivers::read_pc(&new_sh(), &list)?);
        for i in &found.items {
            log::line(Level::Info, format!("{} {}: {} here, {} at {}", i.maker, i.title, i.installed.as_deref().unwrap_or("none"), i.newest.as_deref().unwrap_or("not told"), i.page));
        }
        Ok(found)
    })).await
}

/// Opens a maker's page or file in the person's own browser, not as administrator.
#[tauri::command]
pub async fn open_maker(url: String) -> Result<(), String> {
    if !astral_core::drivers::may_open(&url) {
        return Err("This address does not belong to a driver maker Astral knows.".into());
    }
    work(move || log::scope(&format!("Open {url}"), || {
        use astral_core::Shell;
        let script = astral_core::programs::as_user_script(&url, "");
        if new_sh().run_within("powershell", &["-NoProfile", "-NonInteractive", "-Command", &script], 20).is_ok_and(|o| o.ok) {
            return Ok(());
        }
        // Without a desktop to ask, Explorer hands the address on.
        new_sh().run_within("explorer", &[&url], 20).map(|_| ())
    })).await
}

#[tauri::command]
pub fn fps_stop() {
    END.store(true, Ordering::SeqCst);
}

#[tauri::command]
pub async fn fps_clear() -> Result<(), String> {
    match std::fs::remove_file(fps_file()) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

#[derive(Serialize)]
pub struct Overlays {
    running: Vec<Overlay>,
    vulkan: Vec<String>,
}

#[tauri::command]
pub async fn overlay_list() -> Result<Overlays, String> {
    work(|| {
        let names: Vec<String> = processes().processes().values().map(|p| p.name().to_string_lossy().into_owned()).collect();
        Ok(Overlays { running: overlays::running(&names), vulkan: overlays::vulkan_layers(&new_reg()) })
    })
    .await
}
