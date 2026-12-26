//! One long piece of work at a time (repairing Windows, installing programs), with its progress for the window to show.

use crate::log::{self, Level};
use serde::Serialize;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Mutex, MutexGuard};
use std::time::Duration;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Status {
    /// Grows with every job, so the window can tell an old result from a new one.
    pub id: u64,
    pub title: String,
    pub step: String,
    pub percent: Option<f64>,
    pub running: bool,
    pub can_stop: bool,
    pub done: Option<String>,
    pub error: Option<String>,
}

static JOB: Mutex<Option<Status>> = Mutex::new(None);
static STOP: AtomicBool = AtomicBool::new(false);
const STOPPED: &str = "Stopped.";

fn job() -> MutexGuard<'static, Option<Status>> {
    JOB.lock().unwrap_or_else(|e| e.into_inner())
}
fn change(f: impl FnOnce(&mut Status)) {
    if let Some(s) = job().as_mut() {
        f(s);
    }
}

pub fn status() -> Option<Status> {
    job().clone()
}

/// Starts `work` in the background. Refused while another job runs.
pub fn begin(title: &str, can_stop: bool, work: impl FnOnce() -> Result<String, String> + Send + 'static) -> Result<(), String> {
    {
        let mut j = job();
        if let Some(s) = j.as_ref().filter(|s| s.running) {
            return Err(format!("Wait until this is ready: {}.", s.title));
        }
        STOP.store(false, Ordering::SeqCst);
        let id = j.as_ref().map_or(1, |s| s.id + 1);
        *j = Some(Status { id, title: title.into(), running: true, can_stop, ..Default::default() });
    }
    let title = title.to_string();
    std::thread::spawn(move || {
        // Even a bug in the work must not leave the job running forever.
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| log::scope(&title, work))).unwrap_or_else(|_| Err("Something went wrong in Astral.".into()));
        change(|s| {
            s.running = false;
            s.percent = None;
            match r {
                Ok(t) => s.done = Some(t),
                Err(e) => s.error = Some(e),
            }
        });
    });
    Ok(())
}

pub fn stop() {
    if job().as_ref().is_some_and(|s| s.running && s.can_stop) {
        STOP.store(true, Ordering::SeqCst);
    }
}

pub fn stopped() -> Result<(), String> {
    if STOP.load(Ordering::SeqCst) { Err(STOPPED.into()) } else { Ok(()) }
}

pub fn step(text: impl Into<String>) {
    let text = text.into();
    log::detail(Level::Info, &text);
    change(|s| {
        s.step = text;
        s.percent = None;
    });
}

/// `sfc` answers in UTF-16 when nobody looks, `winget` in UTF-8 and the rest in the PC's old code page.
pub fn decode(bytes: &[u8]) -> String {
    let zeros = bytes.iter().skip(1).step_by(2).filter(|b| **b == 0).count();
    if bytes.len() > 3 && zeros * 3 > bytes.len() / 2 {
        let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return String::from_utf16_lossy(&units);
    }
    #[cfg(windows)]
    return crate::native::decode_output(bytes);
    #[cfg(not(windows))]
    String::from_utf8_lossy(bytes).into_owned()
}

/// The last "45 %", "45.2%" or "45,2 %" in a text.
pub fn last_percent(text: &str) -> Option<f64> {
    text.char_indices().filter(|(_, c)| *c == '%').filter_map(|(i, _)| {
        let before = text[..i].trim_end_matches([' ', '\u{a0}']);
        let start = before.rfind(|c: char| !c.is_ascii_digit() && c != '.' && c != ',').map_or(0, |p| p + before[p..].chars().next().map_or(1, char::len_utf8));
        before[start..].replace(',', ".").parse::<f64>().ok().filter(|p| (0.0..=100.0).contains(p))
    }).last()
}

/// Lines worth keeping: no progress bars and spinners.
pub fn plain_lines(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for l in text.split(['\r', '\n', '\u{8}']) {
        let l = l.trim().trim_start_matches('\u{feff}');
        if l.chars().filter(|c| c.is_alphanumeric()).count() >= 3 && !l.contains(['%', '█', '▒']) && out.last().is_none_or(|o| o != l) {
            out.push(l.to_string());
        }
    }
    out
}

/// Runs a program without a window, follows its percentage, and gives its exit code and text.
pub fn run(program: &Path, args: &[&str]) -> Result<(i32, String), String> {
    let name = program.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    stopped()?;
    log::detail(Level::Command, format!("{name} {}", args.join(" ")));
    let mut c = Command::new(program);
    c.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    let mut child = c.spawn().map_err(|e| format!("Cannot run {name}: {e}"))?;
    let mut out = child.stdout.take().ok_or("No output")?;
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        while let Ok(n) = out.read(&mut buf) {
            if n == 0 || tx.send(buf[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    let mut all = Vec::new();
    let mut ended = None;
    loop {
        match rx.recv_timeout(Duration::from_millis(400)) {
            Ok(b) => {
                all.extend(b);
                let from = all.len().saturating_sub(600) & !1;
                if let Some(p) = last_percent(&decode(&all[from..])) {
                    change(|s| s.percent = Some(p));
                }
            }
            // A program that was started by it can keep the pipe open, so its own end counts.
            Err(mpsc::RecvTimeoutError::Timeout) if ended.is_some() => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                if ended.is_none() {
                    std::thread::sleep(Duration::from_millis(50));
                } else {
                    break;
                }
            }
        }
        if ended.is_none() {
            ended = child.try_wait().map_err(|e| e.to_string())?;
        }
        if STOP.load(Ordering::SeqCst) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(STOPPED.into());
        }
    }
    let text = decode(&all);
    let lines = plain_lines(&text);
    for l in &lines[lines.len().saturating_sub(25)..] {
        log::detail(Level::Info, l);
    }
    Ok((ended.and_then(|s| s.code()).unwrap_or(-1), text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_is_read_in_any_language() {
        for (t, want) in [("Verification 45% complete.\rVerification 46% complete.", Some(46.0)), ("[====    20.0%   ", Some(20.0)), ("Kontrollen är klar till 7 %", Some(7.0)), ("å12,5 % ", Some(12.5)), ("no", None), ("%", None), ("900%", None)] {
            assert_eq!(last_percent(t), want, "{t}");
        }
        let wide: Vec<u8> = "Klart till 45 %".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(last_percent(&decode(&wide)), Some(45.0));
        assert_eq!(decode("Klart".as_bytes()), "Klart");
        assert_eq!(plain_lines("-\r\\\r|\rFound it\r\n  ███▒▒ 4 MB\r\n 50%\r\nFound it\r\nDone\n"), ["Found it", "Done"]);
    }

    #[cfg(unix)]
    #[test]
    fn one_job_at_a_time_and_it_can_be_stopped() {
        let sh = Path::new("/bin/sh");
        begin("Long", true, move || {
            step("First");
            assert_eq!(run(sh, &["-c", "echo 40%; echo hello; exit 3"])?, (3, "40%\nhello\n".into()));
            run(sh, &["-c", "echo 41%; sleep 20"])?;
            Ok("never".into())
        }).unwrap();
        for _ in 0..100 {
            if status().unwrap().percent == Some(41.0) { break }
            std::thread::sleep(Duration::from_millis(50));
        }
        let s = status().unwrap();
        assert!(s.running && s.step == "First" && s.percent == Some(41.0), "{s:?}");
        assert!(begin("Other", true, || Ok(String::new())).unwrap_err().contains("Long"));
        stop();
        for _ in 0..100 {
            if !status().unwrap().running { break }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(status().unwrap().error.as_deref(), Some("Stopped."));
        begin("Next", false, || panic!("bug")).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let n = status().unwrap();
        assert!(n.id == s.id + 1 && !n.running && n.error.is_some());
    }
}
