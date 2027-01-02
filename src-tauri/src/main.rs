// Hides the console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod apps;
mod system;

use astral_core::bench::{self, BenchResult, Plan};
use astral_core::debloat::{self, AppItem, Apps, RemoveReport};
use astral_core::log::{self, Level, Line, LoggedRegistry, LoggedShell};
use astral_core::repair::Finding;
use astral_core::junk::{CleanReport, Cleaner, JunkItem};
use astral_core::network::NetworkInfo;
use astral_core::startup::StartupItem;
use astral_core::regclean::{BackupInfo, RegCleanReport, RegCleaner, RegIssue};
use astral_core::sensors::{self, GpuReading, HardwareInfo};
use astral_core::tweaks::Catalogue;
use astral_core::update::{self, Update};
use astral_core::{Engine, Listing, RestoreOutcome};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use sysinfo::{CpuRefreshKind, System};
use tauri::{Manager, State};
use tauri_plugin_window_state::StateFlags;

#[cfg(windows)]
type Eng = Engine<LoggedRegistry<astral_core::real::ForcedRegistry>, LoggedShell<astral_core::real::WinShell>>;

// Astral only changes Windows. On other systems the commands answer with a clear error,
// which keeps `npm run tauri dev` usable for interface work.
#[cfg(not(windows))]
mod unsupported {
    use astral_core::{Hive, RawVal, Registry, Shell, ShellOutput};
    const MSG: &str = "Astral Windows Tool only works on Windows.";
    pub struct Nope;
    impl Registry for Nope {
        fn read(&self, _: Hive, _: &str, _: &str) -> Result<Option<RawVal>, String> {
            Err(MSG.into())
        }
        fn write(&mut self, _: Hive, _: &str, _: &str, _: &RawVal) -> Result<(), String> {
            Err(MSG.into())
        }
        fn delete(&mut self, _: Hive, _: &str, _: &str) -> Result<(), String> {
            Err(MSG.into())
        }
    }
    impl Shell for Nope {
        fn run(&self, _: &str, _: &[&str]) -> Result<ShellOutput, String> {
            Err(MSG.into())
        }
    }
}
#[cfg(not(windows))]
type Eng = Engine<LoggedRegistry<unsupported::Nope>, LoggedShell<unsupported::Nope>>;

#[cfg(windows)]
fn new_reg() -> LoggedRegistry<astral_core::real::WinRegistry> {
    LoggedRegistry(astral_core::real::WinRegistry)
}
#[cfg(windows)]
fn new_sh() -> LoggedShell<astral_core::real::WinShell> {
    LoggedShell(astral_core::real::WinShell)
}
#[cfg(not(windows))]
fn new_reg() -> LoggedRegistry<unsupported::Nope> {
    LoggedRegistry(unsupported::Nope)
}
#[cfg(not(windows))]
fn new_sh() -> LoggedShell<unsupported::Nope> {
    LoggedShell(unsupported::Nope)
}

fn env_var(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

fn path_exists(path: &str) -> bool {
    std::path::Path::new(path).exists()
}

fn backup_dir() -> PathBuf {
    journal_path().with_file_name("registry-backups")
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

struct AppState {
    /// `Err` holds the problems found in the tweak catalogue, such as a duplicate.
    engine: Mutex<Result<Eng, Vec<String>>>,
    sys: Mutex<System>,
}

fn busy<T>(_: T) -> String {
    "Astral is busy, try again in a moment.".to_string()
}

/// Runs `f` on the engine, or explains why the tweak catalogue could not be loaded.
fn with_engine<T>(state: &State<'_, AppState>, f: impl FnOnce(&mut Eng) -> Result<T, String>) -> Result<T, String> {
    // Windows can take long to answer. The rest of the program must go on meanwhile, not wait behind this.
    tokio::task::block_in_place(|| {
        let mut guard = state.engine.lock().map_err(busy)?;
        match guard.as_mut() {
            Ok(eng) => f(eng),
            Err(problems) => Err(format!("The tweak list has problems and was not loaded: {}", problems.join(" | "))),
        }
    })
}

fn journal_path() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("AstralWindowsTool").join("journal.json")
}

#[derive(Serialize)]
struct AppInfo {
    version: String,
    is_admin: bool,
    os: String,
    journal_path: String,
    /// Who is signed in, when Astral runs as another account.
    other_user: Option<String>,
    /// Something the user has to know at the start.
    notice: Option<String>,
}

/// Set once at the start, when a harmful value from an older Astral was put back.
static NOTICE: std::sync::OnceLock<String> = std::sync::OnceLock::new();

fn take_back(engine: &mut Result<Eng, Vec<String>>) {
    let Ok(e) = engine else { return };
    match e.take_back() {
        Ok(t) if !t.is_empty() => {
            let _ = NOTICE.set(format!("An older Astral set a value in \"{}\" that can make full screen games flicker and the graphics driver crash. It is gone now. Restart the PC before you play.", t.join(", ")));
        }
        Ok(_) => {}
        Err(e) => log::line(Level::Warn, e),
    }
}

#[derive(Serialize)]
struct Stats {
    cpu: f32,
    mem_used_gb: f32,
    mem_total_gb: f32,
    latency_ms: Option<u32>,
}

fn is_admin() -> bool {
    #[cfg(windows)]
    {
        astral_core::native::is_elevated()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// The last ping. A new one is taken in the background every five seconds, so nothing waits for the network.
fn last_latency() -> Option<u32> {
    static LAST: Mutex<(Option<u32>, Option<Instant>)> = Mutex::new((None, None));
    let mut l = LAST.lock().ok()?;
    if l.1.is_none_or(|t| t.elapsed() > Duration::from_secs(5)) {
        l.1 = Some(Instant::now());
        std::thread::spawn(|| {
            let ms = latency_ms();
            if let Ok(mut l) = LAST.lock() {
                l.0 = ms;
            }
        });
    }
    l.0
}

fn latency_ms() -> Option<u32> {
    let addr: std::net::SocketAddr = "1.1.1.1:443".parse().ok()?;
    let start = Instant::now();
    std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(1500)).ok()?;
    Some(start.elapsed().as_millis() as u32)
}

#[tauri::command]
async fn app_info() -> Result<AppInfo, String> {
    Ok(AppInfo {
        notice: NOTICE.get().cloned(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        is_admin: is_admin(),
        os: System::long_os_version().unwrap_or_else(|| "Windows".to_string()),
        journal_path: journal_path().display().to_string(),
        #[cfg(windows)]
        other_user: astral_core::native::other_user(),
        #[cfg(not(windows))]
        other_user: None,
    })
}

#[tauri::command]
async fn list_tweaks(state: State<'_, AppState>) -> Result<Listing, String> {
    with_engine(&state, |e| e.list())
}

#[tauri::command]
async fn set_tweak(state: State<'_, AppState>, id: String, enabled: bool) -> Result<Listing, String> {
    with_engine(&state, |e| {
        let title = format!("{}: {}", e.title(&id), if enabled { "turn on" } else { "turn off" });
        log::scope(&title, || e.set(&id, enabled))?;
        e.list()
    })
}

#[tauri::command]
async fn set_choice(state: State<'_, AppState>, id: String, option: String) -> Result<Listing, String> {
    with_engine(&state, |e| {
        let title = format!("{}: {option}", e.title(&id));
        log::scope(&title, || e.set_choice(&id, &option))?;
        e.list()
    })
}

#[tauri::command]
async fn create_restore_point(state: State<'_, AppState>) -> Result<RestoreOutcome, String> {
    with_engine(&state, |e| log::scope("Create a restore point", || {
        let r = e.create_restore_point()?;
        log::line(Level::Info, r.message.clone());
        Ok(r)
    }))
}

#[tauri::command]
async fn game_mode_status(state: State<'_, AppState>) -> Result<bool, String> {
    with_engine(&state, |e| e.game_mode_active())
}

#[tauri::command]
async fn game_mode(state: State<'_, AppState>, active: bool, power: bool, services: bool, background: bool) -> Result<bool, String> {
    // First, so that a service that will not start again does not keep programs slow.
    if !active {
        let _ = tauri::async_runtime::spawn_blocking(|| system::let_background_wait(false)).await;
    }
    let on = with_engine(&state, |e| {
        log::scope(if active { "Start Game Mode" } else { "Stop Game Mode" }, || {
            if active {
                e.game_mode_start_with(power, services)
            } else {
                e.game_mode_stop()
            }
        })?;
        e.game_mode_active()
    })?;
    if on && background {
        let _ = tauri::async_runtime::spawn_blocking(move || system::let_background_wait(on)).await;
    }
    Ok(on)
}

#[tauri::command]
async fn revert_all(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    // One part that fails never stops the others: a graphics driver that has crashed must not keep the tweaks on.
    let (mut undone, mut failed) = with_engine(&state, |e| log::scope("Undo everything", || e.revert_all_told()))?;
    let (more, errors) = tauri::async_runtime::spawn_blocking(|| {
        system::let_background_wait(false);
        let (mut more, mut errors) = (Vec::new(), Vec::new());
        let mut take = |what: &str, r: Result<usize, String>| match r {
            Ok(n) => more.extend((0..n).map(|i| format!("{what}-{i}"))),
            Err(e) => errors.push(e),
        };
        take("nvidia", apps::undo_nvidia());
        take("gpu-power", system::undo_power().map(usize::from));
        take("gpu-clock", system::undo_clock().map(usize::from));
        take("game", system::undo_games());
        take("feature", system::undo_features());
        (more, errors)
    })
    .await
    .map_err(|e| e.to_string())?;
    undone.extend(more);
    failed.extend(errors);
    if failed.is_empty() {
        return Ok(undone);
    }
    failed.iter().for_each(|e| log::line(Level::Warn, e.clone()));
    Err(format!("{} undone, but not this: {}", undone.len(), failed.join(" ")))
}

#[tauri::command]
async fn system_stats(state: State<'_, AppState>) -> Result<Stats, String> {
    let (cpu, used, total) = {
        let mut sys = state.sys.lock().map_err(busy)?;
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        (sys.global_cpu_usage(), sys.used_memory(), sys.total_memory())
    };
    let latency = last_latency();
    let gb = |b: u64| (b as f64 / 1_073_741_824.0) as f32;
    Ok(Stats { cpu, mem_used_gb: gb(used), mem_total_gb: gb(total), latency_ms: latency })
}

#[derive(Serialize)]
struct LiveHardware {
    cpu_mhz: Option<u32>,
    cpu_temp_c: Option<f32>,
    /// Every core, or every chip with cores on a Ryzen.
    cpu_parts: Vec<sensors::CorePart>,
    cpu_watts: Option<f32>,
    ram_temp_c: Option<f32>,
    ram_timings: Option<String>,
    /// The program that shares what Windows does not know.
    source: Option<String>,
    /// The driver for temperatures: "missing", "old", "silent" (there, but it does not answer) or "ready".
    driver: &'static str,
    gpus: Vec<GpuReading>,
}

/// Fixed facts about this PC (CPU model, RAM type and speed, graphics cards). Asked once.
#[tauri::command]
async fn hardware_info() -> Result<Option<HardwareInfo>, String> {
    Ok(tauri::async_runtime::spawn_blocking(|| sensors::read_hardware_info(&new_sh())).await.map_err(|e| e.to_string())?)
}

/// Temperatures, GPU load and clock speeds. Anything Windows cannot tell us is left empty, never guessed.
#[tauri::command]
async fn live_hardware(state: State<'_, AppState>) -> Result<LiveHardware, String> {
    let base_mhz = {
        let mut sys = state.sys.lock().map_err(busy)?;
        sys.refresh_cpu_specifics(CpuRefreshKind::nothing().with_frequency());
        let n = sys.cpus().len() as u64;
        (n > 0).then(|| (sys.cpus().iter().map(|c| c.frequency()).sum::<u64>() / n) as u32).filter(|m| *m > 0)
    };
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(windows)]
        let own = astral_core::chip::read();
        #[cfg(not(windows))]
        let own: Option<astral_core::chip::Reading> = None;
        let mut driver = astral_core::chip::driver_state(&new_reg());
        if driver == "ready" && own.is_none() {
            driver = "silent";
        }
        let own = own.unwrap_or_default();
        // Another program is only asked for what is missing.
        let shared = if own.cpu_temp_c.is_none() || own.ram_temp_c.is_none() || own.ram_timings.is_none() { sensors::read_shared() } else { Default::default() };
        let cpu_temp_c = own.cpu_temp_c.or(shared.cpu_temp_c).or_else(board_temp);
        let (mhz, mut gpus) = sensors::read_live(&new_sh());
        for g in &mut gpus {
            if g.temp_c.is_none() && sensors::inside_processor(&g.name) {
                g.temp_c = cpu_temp_c;
            }
        }
        // Only named when something really comes from it.
        let used = own.cpu_temp_c.is_none() && shared.cpu_temp_c.is_some() || own.ram_temp_c.is_none() && shared.ram_temp_c.is_some() || own.ram_timings.is_none() && shared.ram_timings.is_some();
        // The parts must come from the same place as the whole.
        let cpu_parts = if own.cpu_temp_c.is_some() { own.cpu_parts } else { shared.cpu_parts };
        LiveHardware { cpu_mhz: mhz.or(base_mhz), cpu_temp_c, cpu_parts, cpu_watts: own.cpu_watts, ram_temp_c: own.ram_temp_c.or(shared.ram_temp_c), ram_timings: own.ram_timings.or(shared.ram_timings), source: shared.source.filter(|_| used), driver, gpus }
    })
    .await
    .map_err(|e| e.to_string())
}

/// What the motherboard tells Windows about the processor. Asking takes seconds, so it goes on in the background and the last answer is used.
fn board_temp() -> Option<f32> {
    static LAST: Mutex<(Option<f32>, Option<Instant>, u32)> = Mutex::new((None, None, 0));
    let mut l = LAST.lock().ok()?;
    // Most desktops never answer. After three misses it is asked once a minute.
    let wait = Duration::from_secs(if l.2 < 3 { 5 } else { 60 });
    if l.1.is_none_or(|t| t.elapsed() > wait) {
        l.1 = Some(Instant::now());
        std::thread::spawn(|| {
            let t = sensors::read_cpu_temp(&new_sh());
            if let Ok(mut l) = LAST.lock() {
                *l = (t, Some(Instant::now()), if t.is_some() { 0 } else { l.2 + 1 });
            }
        });
    }
    l.0
}

#[tauri::command]
async fn scan_junk() -> Result<Vec<JunkItem>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let sh = new_sh();
        Cleaner::new(&env_var, &sh).scan()
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn clean_junk(ids: Vec<String>) -> Result<CleanReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let sh = new_sh();
        log::scope("Clean junk files", || {
            log::line(Level::Info, ids.join(", "));
            let r = Cleaner::new(&env_var, &sh).clean(&ids)?;
            log::line(Level::Info, format!("Removed {} files, {} MB. {} files are in use and were left.", r.removed_files, r.freed_bytes / 1_048_576, r.skipped_files));
            Ok(r)
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

fn reg_cleaner() -> RegCleaner<'static> {
    RegCleaner { env: &env_var, exists: &path_exists, backup_dir: backup_dir(), now_secs: now_secs() }
}

#[tauri::command]
async fn scan_registry() -> Result<Vec<RegIssue>, String> {
    tauri::async_runtime::spawn_blocking(|| reg_cleaner().scan(&new_reg())).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn clean_registry(ids: Vec<String>) -> Result<RegCleanReport, String> {
    tauri::async_runtime::spawn_blocking(move || log::scope("Clean the registry", || reg_cleaner().clean(&mut new_reg(), &ids))).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn registry_backups() -> Result<Vec<BackupInfo>, String> {
    tauri::async_runtime::spawn_blocking(|| reg_cleaner().backups()).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn restore_registry(file: String) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || log::scope("Restore a registry backup", || reg_cleaner().restore(&mut new_reg(), &file))).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn startup_list(state: State<'_, AppState>) -> Result<Vec<StartupItem>, String> {
    with_engine(&state, |e| e.startup_list(&env_var))
}

#[tauri::command]
async fn startup_set(state: State<'_, AppState>, id: String, enabled: bool) -> Result<Vec<StartupItem>, String> {
    with_engine(&state, |e| {
        let title = format!("Startup app {}: {}", id.rsplit('|').next().unwrap_or(&id), if enabled { "turn on" } else { "turn off" });
        log::scope(&title, || e.startup_set(&env_var, &id, enabled))
    })
}

#[tauri::command]
async fn network_info(state: State<'_, AppState>) -> Result<NetworkInfo, String> {
    with_engine(&state, |e| e.network_info())
}

#[tauri::command]
async fn dns_set(state: State<'_, AppState>, preset: String) -> Result<NetworkInfo, String> {
    with_engine(&state, |e| log::scope(&format!("Change DNS: {preset}"), || e.dns_set(&preset)))
}

#[tauri::command]
async fn network_repair(state: State<'_, AppState>, id: String) -> Result<String, String> {
    with_engine(&state, |e| log::scope(&format!("Network repair: {id}"), || e.network_repair(&id)))
}

fn app_list() -> Result<Apps, String> {
    Apps::embedded().map_err(|e| e.join("\n"))
}

#[tauri::command]
async fn scan_apps() -> Result<Vec<AppItem>, String> {
    tauri::async_runtime::spawn_blocking(|| debloat::scan(&app_list()?, &new_sh())).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn remove_apps(ids: Vec<String>) -> Result<RemoveReport, String> {
    tauri::async_runtime::spawn_blocking(move || log::scope("Remove apps", || {
        let r = debloat::remove(&app_list()?, &new_sh(), &ids)?;
        r.removed.iter().for_each(|a| log::line(Level::Info, format!("Removed {a}")));
        r.failed.iter().for_each(|a| log::line(Level::Warn, format!("Could not remove {a}")));
        Ok(r)
    })).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn app_store_url(id: String) -> Result<String, String> {
    debloat::store_url(&app_list()?, &id).ok_or_else(|| "Unknown app.".to_string())
}

fn bench_path() -> PathBuf {
    journal_path().with_file_name("benchmarks.json")
}

#[tauri::command]
async fn run_benchmark(label: String) -> Result<Vec<BenchResult>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let samples: Vec<f64> = (0..3).filter_map(|_| latency_ms().map(|m| m as f64)).collect();
        let latency = if samples.is_empty() { None } else { Some(samples.iter().sum::<f64>() / samples.len() as f64) };
        let label: String = label.chars().take(40).collect();
        let r = bench::run(Plan::FULL, &std::env::temp_dir(), &label, now_secs(), latency)?;
        bench::save_run(&bench_path(), r)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn benchmark_history() -> Result<Vec<BenchResult>, String> {
    Ok(bench::load_history(&bench_path()))
}

#[tauri::command]
async fn clear_benchmarks() -> Result<(), String> {
    bench::clear_history(&bench_path())
}

/// Everything written to the console after line `after`.
#[tauri::command]
fn console_lines(after: u64) -> Vec<Line> {
    log::since(after)
}

#[tauri::command]
fn console_clear() {
    log::clear();
}

/// Harmful settings that something else left on this PC.
#[tauri::command]
async fn repair_scan(state: State<'_, AppState>) -> Result<Vec<Finding>, String> {
    with_engine(&state, |e| Ok(e.repair_scan()))
}

#[tauri::command]
async fn repair_fix(state: State<'_, AppState>, ids: Vec<String>) -> Result<Vec<Finding>, String> {
    with_engine(&state, |e| log::scope("Repair settings", || e.repair_fix(&ids)))
}

#[cfg(windows)]
mod screen {
    use astral_core::log::{self, Level};
    use astral_core::native::{self, Display};

    #[tauri::command]
    pub async fn displays() -> Vec<Display> {
        native::displays()
    }

    /// Tries the fastest refresh rate. The interface asks "can you see this?" and then calls `display_keep` or `display_reset`.
    #[tauri::command]
    pub async fn display_try(id: String) -> Result<(), String> {
        log::scope("Try the fastest refresh rate", || native::fastest_refresh(&id, false))
    }

    #[tauri::command]
    pub async fn display_keep(id: String) -> Result<(), String> {
        log::scope("Keep the refresh rate", || native::fastest_refresh(&id, true))
    }

    #[tauri::command]
    pub async fn display_reset(id: String) {
        log::line(Level::Info, "The old refresh rate is back.");
        native::reset_display(&id);
    }
}
#[cfg(not(windows))]
mod screen {
    #[tauri::command]
    pub async fn displays() -> Vec<()> {
        Vec::new()
    }
    #[tauri::command]
    pub async fn display_try(_id: String) -> Result<(), String> {
        Err("Only on Windows.".into())
    }
    #[tauri::command]
    pub async fn display_keep(_id: String) -> Result<(), String> {
        Err("Only on Windows.".into())
    }
    #[tauri::command]
    pub async fn display_reset(_id: String) {}
}

/// Bytes downloaded so far, and whether a download is running.
static UPDATE_BYTES: AtomicU64 = AtomicU64::new(0);
static UPDATING: AtomicBool = AtomicBool::new(false);

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Is there a newer Astral on GitHub?
#[tauri::command]
async fn update_check() -> Result<Option<Update>, String> {
    tauri::async_runtime::spawn_blocking(|| update::check(VERSION)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn update_progress() -> u64 {
    UPDATE_BYTES.load(Ordering::Relaxed)
}

/// Downloads the newest Astral, checks it, starts its installer and closes. The installer starts Astral again.
#[tauri::command]
async fn update_install(app: tauri::AppHandle) -> Result<(), String> {
    if UPDATING.swap(true, Ordering::SeqCst) {
        return Err("The update is already on its way.".into());
    }
    UPDATE_BYTES.store(0, Ordering::Relaxed);
    let result = tauri::async_runtime::spawn_blocking(move || {
        log::scope("Update Astral", || {
            let u = update::check(VERSION)?.ok_or("This is already the newest version.")?;
            log::line(Level::Info, format!("Downloading version {} from GitHub", u.version));
            let dir = std::env::temp_dir().join("AstralWindowsTool");
            let installer = update::download(&u, &dir, |n| UPDATE_BYTES.store(n, Ordering::Relaxed))?;
            log::line(Level::Info, "The file matches the checksum on GitHub. Starting the installer.");
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let next = update::app_after_update(&exe, std::env::var_os("ProgramFiles").map(PathBuf::from));
            // Wait for a change that is being written, and let no new one start.
            let state = app.state::<AppState>();
            let _engine = state.engine.lock().map_err(busy)?;
            update::start(&installer, &next)?;
            // The installer needs a moment to open its own file before Astral lets go of it.
            std::thread::sleep(Duration::from_millis(1200));
            app.exit(0);
            std::thread::sleep(Duration::from_secs(5));
            Ok(())
        })
    })
    .await
    .map_err(|e| e.to_string());
    UPDATING.store(false, Ordering::SeqCst);
    result?
}

fn make_engine() -> Result<Eng, Vec<String>> {
    let catalogue = Catalogue::embedded()?;
    #[cfg(windows)]
    {
        Ok(Engine::new(LoggedRegistry(astral_core::real::ForcedRegistry), new_sh(), journal_path(), catalogue))
    }
    #[cfg(not(windows))]
    {
        Ok(Engine::new(new_reg(), new_sh(), journal_path(), catalogue))
    }
}

/// F11.
#[tauri::command]
fn toggle_fullscreen(window: tauri::WebviewWindow) -> Result<(), String> {
    let on = window.is_fullscreen().map_err(|e| e.to_string())?;
    window.set_fullscreen(!on).map_err(|e| e.to_string())
}

/// On a small or strongly scaled screen the window would not fit, so start maximized there.
fn fit_to_screen(window: &tauri::WebviewWindow) {
    let (Ok(size), Ok(Some(monitor))) = (window.outer_size(), window.current_monitor()) else { return };
    let screen = monitor.size();
    if size.width > screen.width || size.height + 40 > screen.height {
        let _ = window.maximize();
    }
}

fn main() {
    let mut sys = System::new();
    sys.refresh_cpu_usage();
    sys.refresh_memory();
    log::to_file(journal_path().with_file_name("console.log"));
    log::line(Level::Info, format!("Astral {} started. Administrator: {}.", env!("CARGO_PKG_VERSION"), if is_admin() { "yes" } else { "no" }));

    let mut engine = make_engine();
    take_back(&mut engine);

    tauri::Builder::default()
        // Must be first. Two Astrals at once would overwrite each other's undo history, so a second start shows the first window.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        // Remembers where the window was and how big. Never full screen: the app should not surprise anyone at the next start.
        .plugin(tauri_plugin_window_state::Builder::default().with_state_flags(StateFlags::POSITION | StateFlags::SIZE | StateFlags::MAXIMIZED).build())
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                fit_to_screen(&window);
            }
            system::watch_cores();
            system::keep_power();
            system::keep_clock();
            Ok(())
        })
        .manage(AppState { engine: Mutex::new(engine), sys: Mutex::new(sys) })
        .invoke_handler(tauri::generate_handler![
            toggle_fullscreen,
            app_info,
            list_tweaks,
            set_tweak,
            set_choice,
            create_restore_point,
            game_mode_status,
            game_mode,
            revert_all,
            system_stats,
            hardware_info,
            live_hardware,
            scan_junk,
            clean_junk,
            scan_registry,
            clean_registry,
            registry_backups,
            restore_registry,
            startup_list,
            startup_set,
            network_info,
            dns_set,
            network_repair,
            scan_apps,
            remove_apps,
            app_store_url,
            system::busy_programs,
            system::close_program,
            system::games_list,
            system::game_lower,
            system::graphics_crashes,
            system::gpu_power,
            system::gpu_power_set,
            system::gpu_clock,
            system::gpu_clock_try,
            system::gpu_clock_keep,
            system::game_servers,
            system::hogs_list,
            system::bios_guide,
            system::bios_restart,
            system::free_memory,
            system::job_status,
            system::job_stop,
            system::winget_list,
            system::programs_present,
            system::sensors_install,
            system::winget_updates,
            system::winget_run,
            system::windows_repair,
            system::features_list,
            system::feature_set,
            system::onedrive_status,
            system::onedrive_remove,
            system::onedrive_back,
            system::save_choices,
            system::fps_history,
            system::fps_measure,
            system::fps_stop,
            system::fps_clear,
            system::overlay_list,
            system::driver_delay,
            system::lag_part,
            system::drivers_look,
            system::open_maker,
            apps::list_programs,
            apps::uninstall_program,
            apps::program_installed,
            apps::program_leftovers,
            apps::delete_leftovers,
            apps::edge_status,
            apps::edge_remove,
            apps::edge_back,
            apps::nvidia_page,
            apps::nvidia_set,
            apps::nvidia_import,
            run_benchmark,
            benchmark_history,
            clear_benchmarks,
            update_check,
            update_progress,
            update_install,
            console_lines,
            console_clear,
            repair_scan,
            repair_fix,
            screen::displays,
            screen::display_try,
            screen::display_keep,
            screen::display_reset
        ])
        .run(tauri::generate_context!())
        .expect("error while running Astral Windows Tool");
}
