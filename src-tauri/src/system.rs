//! Commands for long jobs, installing programs, repairing Windows, its features, OneDrive and the frame rate.

use crate::{busy, env_var, journal_path, new_reg, new_sh, now_secs};
use astral_core::features::{self, Feature};
use astral_core::fps::{self, Run};
use astral_core::games::{self, Game};
use astral_core::gpu_power::{self, Card};
use astral_core::job::{self, Status};
use astral_core::log::{self, Level};
use astral_core::overlays::{self, Overlay};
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

/// Waits, measures, and answers when it is ready.
#[tauri::command]
pub async fn fps_measure(wait: u32, seconds: u32) -> Result<Vec<Run>, String> {
    if MEASURING.swap(true, Ordering::SeqCst) {
        return Err("A measurement is already running.".into());
    }
    END.store(false, Ordering::SeqCst);
    let r = work(move || log::scope("Measure the frame rate", || measure(wait.min(60), seconds.clamp(5, 600)))).await;
    MEASURING.store(false, Ordering::SeqCst);
    r
}

fn measure(wait: u32, seconds: u32) -> Result<Vec<Run>, String> {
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
    #[cfg(windows)]
    let frames = fps::measure(go_on)?;
    #[cfg(not(windows))]
    let frames = { if go_on() { return Err(ONLY.into()); } fps::Frames::new() };
    let after = processes();
    let name = |pid: u32| [&after, &before].iter().find_map(|s| s.process(sysinfo::Pid::from_u32(pid)).map(|p| p.name().to_string_lossy().into_owned()));
    let (game, stats) = fps::pick(&frames, &name).ok_or("No game was seen. Start it, go back to it during the countdown, and play until the time is up. Games that use Vulkan or OpenGL may not show.")?;
    log::line(Level::Info, format!("{game}: {:.1} FPS on average, 1% low {:.1}, 0.1% low {:.1}", stats.average, stats.low1, stats.low01));
    fps::save(&fps_file(), Run { at: now_secs(), game, stats })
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
