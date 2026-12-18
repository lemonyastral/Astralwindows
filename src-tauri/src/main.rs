// Hides the console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use astral_core::{Engine, RestoreOutcome, TweakInfo};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use sysinfo::System;
use tauri::State;

#[cfg(windows)]
type Eng = Engine<astral_core::real::WinRegistry, astral_core::real::WinShell>;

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
type Eng = Engine<unsupported::Nope, unsupported::Nope>;

struct AppState {
    engine: Mutex<Eng>,
    sys: Mutex<System>,
}

fn busy<T>(_: T) -> String {
    "Astral is busy, try again in a moment.".to_string()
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
        use std::os::windows::process::CommandExt;
        // `net session` only succeeds with administrator rights.
        std::process::Command::new("net")
            .arg("session")
            .creation_flags(0x0800_0000)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        false
    }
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
        version: env!("CARGO_PKG_VERSION").to_string(),
        is_admin: is_admin(),
        os: System::long_os_version().unwrap_or_else(|| "Windows".to_string()),
    })
}

#[tauri::command]
async fn list_tweaks(state: State<'_, AppState>) -> Result<Vec<TweakInfo>, String> {
    state.engine.lock().map_err(busy)?.list()
}

#[tauri::command]
async fn set_tweak(state: State<'_, AppState>, id: String, enabled: bool) -> Result<Vec<TweakInfo>, String> {
    let mut eng = state.engine.lock().map_err(busy)?;
    eng.set(&id, enabled)?;
    eng.list()
}

#[tauri::command]
async fn create_restore_point(state: State<'_, AppState>) -> Result<RestoreOutcome, String> {
    state.engine.lock().map_err(busy)?.create_restore_point()
}

#[tauri::command]
async fn game_mode_status(state: State<'_, AppState>) -> Result<bool, String> {
    state.engine.lock().map_err(busy)?.game_mode_active()
}

#[tauri::command]
async fn game_mode(state: State<'_, AppState>, active: bool) -> Result<bool, String> {
    let mut eng = state.engine.lock().map_err(busy)?;
    if active {
        eng.game_mode_start()?;
    } else {
        eng.game_mode_stop()?;
    }
    eng.game_mode_active()
}

#[tauri::command]
async fn revert_all(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    state.engine.lock().map_err(busy)?.revert_all()
}

#[tauri::command]
async fn system_stats(state: State<'_, AppState>) -> Result<Stats, String> {
    let (cpu, used, total) = {
        let mut sys = state.sys.lock().map_err(busy)?;
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        (sys.global_cpu_usage(), sys.used_memory(), sys.total_memory())
    };
    let latency = tauri::async_runtime::spawn_blocking(latency_ms).await.unwrap_or(None);
    let gb = |b: u64| (b as f64 / 1_073_741_824.0) as f32;
    Ok(Stats { cpu, mem_used_gb: gb(used), mem_total_gb: gb(total), latency_ms: latency })
}

fn make_engine() -> Eng {
    #[cfg(windows)]
    {
        Engine::new(astral_core::real::WinRegistry, astral_core::real::WinShell, journal_path())
    }
    #[cfg(not(windows))]
    {
        Engine::new(unsupported::Nope, unsupported::Nope, journal_path())
    }
}

fn main() {
    let mut sys = System::new();
    sys.refresh_cpu_usage();
    sys.refresh_memory();

    tauri::Builder::default()
        .manage(AppState { engine: Mutex::new(make_engine()), sys: Mutex::new(sys) })
        .invoke_handler(tauri::generate_handler![
            app_info,
            list_tweaks,
            set_tweak,
            create_restore_point,
            game_mode_status,
            game_mode,
            revert_all,
            system_stats
        ])
        .run(tauri::generate_context!())
        .expect("error while running Astral Windows Tool");
}
