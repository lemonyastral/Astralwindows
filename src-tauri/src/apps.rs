//! Commands for programs, Microsoft Edge and NVIDIA profiles.

use crate::{busy, env_var, journal_path, new_reg, new_sh};
use astral_core::edge::{self, Places, Status};
use astral_core::log::{self, Level};
use astral_core::nvidia;
use astral_core::programs::{self, Leftover, Program};
use astral_core::{Hive, RawVal, Registry, Shell};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;

/// The uninstall that is going on: the program, the others, and what was found after it.
static CURRENT: Mutex<Option<(Program, Vec<Program>, Vec<Leftover>)>> = Mutex::new(None);

async fn work<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

// ---------- programs ----------

#[tauri::command]
pub async fn list_programs() -> Result<Vec<Program>, String> {
    work(|| programs::scan(&new_reg(), &|n| env_var(n))).await
}

/// Opens the program's own uninstaller. It is not finished when this returns.
#[tauri::command]
pub async fn uninstall_program(id: String) -> Result<(), String> {
    work(move || {
        let all = programs::scan(&new_reg(), &|n| env_var(n))?;
        let p = programs::find(&new_reg(), &|n| env_var(n), &id)?;
        log::scope(&format!("Uninstall {}", p.name), || {
            // Its uninstaller cannot remove a driver that Astral has open.
            #[cfg(windows)]
            if p.name.eq_ignore_ascii_case("PawnIO") {
                astral_core::chip::rest(300);
            }
            #[cfg(windows)]
            programs::start(&p, &new_sh())?;
            log::line(Level::Info, "Its own uninstaller is open");
            Ok(())
        })?;
        *CURRENT.lock().map_err(busy)? = Some((p, all, Vec::new()));
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn program_installed(id: String) -> Result<bool, String> {
    work(move || Ok(programs::is_installed(&new_reg(), &id))).await
}

/// Folders of the program that was just uninstalled.
#[tauri::command]
pub async fn program_leftovers() -> Result<Vec<Leftover>, String> {
    work(|| {
        let mut guard = CURRENT.lock().map_err(busy)?;
        let Some((p, all, found)) = guard.as_mut() else { return Ok(Vec::new()) };
        if programs::is_installed(&new_reg(), &p.id) {
            return Ok(Vec::new());
        }
        let dir = |v: &str, rest: &str| env_var(v).map(|b| if rest.is_empty() { PathBuf::from(b) } else { PathBuf::from(b).join(rest) });
        let roots: Vec<(PathBuf, bool)> = [
            (dir("ProgramFiles", ""), false),
            (dir("ProgramFiles(x86)", ""), false),
            (dir("LOCALAPPDATA", "Programs"), false),
            (dir("ProgramData", ""), true),
            (dir("LOCALAPPDATA", ""), true),
            (dir("APPDATA", ""), true),
            (dir("USERPROFILE", "AppData\\LocalLow"), true),
        ]
        .into_iter()
        .filter_map(|(d, own)| d.filter(|d| d.is_absolute()).map(|d| (d, own)))
        .collect();
        *found = programs::leftovers(p, all, &roots);
        Ok(found.clone())
    })
    .await
}

/// Moves the chosen folders to the recycle bin. Only folders Astral found itself can be chosen.
#[tauri::command]
pub async fn delete_leftovers(paths: Vec<String>) -> Result<Vec<String>, String> {
    work(move || {
        let mut guard = CURRENT.lock().map_err(busy)?;
        let (p, _, found) = guard.as_mut().ok_or("Nothing was uninstalled.")?;
        log::scope(&format!("Delete what {} left", p.name), || {
            let mut failed = Vec::new();
            for l in found.iter().filter(|l| paths.contains(&l.path)) {
                #[cfg(windows)]
                let r = astral_core::native::recycle(std::path::Path::new(&l.path));
                #[cfg(not(windows))]
                let r: Result<(), String> = Err("Only on Windows.".into());
                match r {
                    Ok(()) => log::line(Level::Info, format!("To the recycle bin: {}", l.path)),
                    Err(e) => {
                        log::line(Level::Warn, &e);
                        failed.push(e);
                    }
                }
            }
            Ok(failed)
        })
    })
    .await
}

// ---------- Edge ----------

fn places() -> Result<Places, String> {
    Places::from_env(&|n| env_var(n)).ok_or_else(|| "Windows' program folders were not found.".into())
}

fn browsers() -> Vec<String> {
    let reg = new_reg();
    let mut names = Vec::new();
    for h in [Hive::Hklm, Hive::Hkcu] {
        let root = "SOFTWARE\\Clients\\StartMenuInternet";
        for sub in reg.list_subkeys(h, root).unwrap_or_default() {
            names.push(match reg.read(h, &format!("{root}\\{sub}"), "") {
                Ok(Some(RawVal::Str(t))) if !t.is_empty() => t,
                _ => sub,
            });
        }
    }
    edge::other_browsers(names)
}

#[tauri::command]
pub async fn edge_status() -> Result<Status, String> {
    work(|| Ok(places()?.status(browsers()))).await
}

/// Gives the files that could not be deleted.
#[tauri::command]
pub async fn edge_remove(with_data: bool) -> Result<Vec<String>, String> {
    work(move || {
        log::scope("Uninstall Microsoft Edge", || {
            #[cfg(windows)]
            return edge::remove(&places()?, &mut new_reg(), &new_sh(), with_data);
            #[cfg(not(windows))]
            Err(format!("Only on Windows. {with_data}"))
        })
    })
    .await
}

/// Lifts the block and opens Edge's page in the Store, which works without a browser.
#[tauri::command]
pub async fn edge_back() -> Result<(), String> {
    work(|| {
        log::scope("Get Microsoft Edge back", || {
            edge::allow_again(&mut new_reg())?;
            let out = new_sh().run("powershell", &["-NoProfile", "-NonInteractive", "-Command", "Start-Process 'ms-windows-store://pdp/?ProductId=XPFFTQ037JWMHS'"])?;
            if out.ok { Ok(()) } else { Err("The Microsoft Store could not be opened.".into()) }
        })
    })
    .await
}

// ---------- NVIDIA ----------

#[derive(Serialize)]
pub struct NvidiaPage {
    /// Why it cannot be used on this PC.
    problem: Option<String>,
    items: Vec<nvidia::Item>,
}

fn nvidia_file() -> PathBuf {
    journal_path().with_file_name("nvidia.json")
}

#[cfg(windows)]
fn driver() -> Result<nvidia::Driver, String> {
    nvidia::Driver::open()
}
#[cfg(not(windows))]
struct NoDriver;
#[cfg(not(windows))]
impl nvidia::Drs for NoDriver {
    fn find(&mut self, _: &str, _: &[String]) -> Result<Option<String>, String> { Err(String::new()) }
    fn create(&mut self, _: &str, _: &[String]) -> Result<(), String> { Err(String::new()) }
    fn delete(&mut self, _: &str) -> Result<(), String> { Err(String::new()) }
    fn get(&mut self, _: &str, _: u32) -> Result<Option<nvidia::Current>, String> { Err(String::new()) }
    fn set(&mut self, _: &str, _: u32, _: &nvidia::Value) -> Result<(), String> { Err(String::new()) }
    fn reset(&mut self, _: &str, _: u32) -> Result<(), String> { Err(String::new()) }
    fn save(&mut self) -> Result<(), String> { Err(String::new()) }
}
#[cfg(not(windows))]
fn driver() -> Result<NoDriver, String> {
    Err("Astral Windows Tool only works on Windows.".into())
}

#[tauri::command]
pub async fn nvidia_page() -> Result<NvidiaPage, String> {
    work(|| Ok(NvidiaPage { problem: driver().err(), items: nvidia::list(&nvidia_file())? })).await
}

/// Gives how many settings this driver did not take.
#[tauri::command]
pub async fn nvidia_set(id: String, on: bool) -> Result<usize, String> {
    work(move || {
        log::scope(if on { "Turn on an NVIDIA profile" } else { "Turn off an NVIDIA profile" }, || {
            let title = nvidia::list(&nvidia_file())?.into_iter().find(|i| i.id == id);
            let mut d = driver()?;
            if !on {
                nvidia::turn_off(&mut d, &nvidia_file(), &id)?;
                log::line(Level::Change, "The driver has its old values back");
                return Ok(0);
            }
            let refused = nvidia::apply(&mut d, &nvidia_file(), &id)?;
            write_down(title.as_slice(), refused);
            Ok(refused)
        })
    })
    .await
}

fn write_down(items: &[nvidia::Item], refused: usize) {
    for i in items {
        for s in &i.settings {
            log::line(Level::Change, format!("NVIDIA {}: {} -> {}", i.title, s.name, s.value));
        }
    }
    if refused > 0 {
        log::line(Level::Warn, format!("{refused} settings were left out"));
    }
}

/// Gives the names of the profiles in the file and how many settings were left out.
#[tauri::command]
pub async fn nvidia_import(bytes: Vec<u8>) -> Result<(Vec<String>, usize), String> {
    work(move || {
        if bytes.len() > 4_000_000 {
            return Err("This file is too big to be a profile.".into());
        }
        log::scope("Use an NVIDIA profile file", || {
            let r = nvidia::apply_file(&mut driver()?, &nvidia_file(), &bytes)?;
            let items: Vec<_> = nvidia::list(&nvidia_file())?.into_iter().filter(|i| r.0.contains(&i.title)).collect();
            write_down(&items, r.1);
            Ok(r)
        })
    })
    .await
}

/// Part of "Undo all changes".
pub fn undo_nvidia() -> Result<usize, String> {
    if !nvidia::anything_on(&nvidia_file()) {
        return Ok(0);
    }
    nvidia::undo_all(&mut driver()?, &nvidia_file())
}
