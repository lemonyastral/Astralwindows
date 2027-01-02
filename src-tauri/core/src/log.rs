//! The console: everything Astral does to Windows, line by line.
//!
//! Only work inside [`scope`] is written down, so the live meters, which ask Windows things every few seconds, stay out of it.

use crate::types::{Hive, RawVal, Registry, Shell, ShellOutput};
use serde::Serialize;
use std::cell::Cell;
use std::collections::VecDeque;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const KEEP: usize = 2000;
const MAX_FILE: u64 = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// The start of something the user asked for.
    Task,
    /// A registry value that got a new value.
    Change,
    Command,
    Info,
    Ok,
    Warn,
    Error,
}

#[derive(Clone, Debug, Serialize)]
pub struct Line {
    pub id: u64,
    /// Milliseconds since 1970.
    pub t: u64,
    pub level: Level,
    pub text: String,
}

struct Log {
    next: u64,
    lines: VecDeque<Line>,
    file: Option<PathBuf>,
}

static LOG: Mutex<Log> = Mutex::new(Log { next: 1, lines: VecDeque::new(), file: None });

thread_local! {
    static DEPTH: Cell<u32> = const { Cell::new(0) };
}

fn log() -> std::sync::MutexGuard<'static, Log> {
    LOG.lock().unwrap_or_else(|e| e.into_inner())
}

/// `2026-12-25 17:03:09` in UTC.
fn stamp(ms: u64) -> String {
    let s = ms / 1000;
    let z = (s / 86400) as i64 + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}", s / 3600 % 24, s / 60 % 60, s % 60)
}

/// The date now, as 2026-12-24.
pub fn today() -> String {
    stamp(SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0))[..10].to_string()
}

/// Also keeps the lines in a file, so they can be read after a restart. A file that has grown too big starts over.
pub fn to_file(path: PathBuf) {
    if std::fs::metadata(&path).map(|m| m.len() > MAX_FILE).unwrap_or(false) {
        let _ = std::fs::rename(&path, path.with_extension("old.log"));
    }
    log().file = Some(path);
}

/// Writes a line no matter what.
pub fn line(level: Level, text: impl Into<String>) {
    let text = text.into();
    let t = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    let mut l = log();
    let id = l.next;
    l.next += 1;
    if let Some(path) = &l.file {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(f, "{} {level:?}: {text}", stamp(t));
        }
    }
    l.lines.push_back(Line { id, t, level, text });
    if l.lines.len() > KEEP {
        l.lines.pop_front();
    }
}

/// Writes a line only while something the user asked for is running.
pub fn detail(level: Level, text: impl Into<String>) {
    if DEPTH.with(Cell::get) > 0 {
        line(level, text);
    }
}

fn active() -> bool {
    DEPTH.with(Cell::get) > 0
}

pub fn since(id: u64) -> Vec<Line> {
    log().lines.iter().filter(|l| l.id > id).cloned().collect()
}

pub fn clear() {
    log().lines.clear();
}

/// Runs `work` with the console listening, and writes how it ended.
pub fn scope<T>(title: &str, work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    struct Leave;
    impl Drop for Leave {
        fn drop(&mut self) {
            DEPTH.with(|d| d.set(d.get() - 1));
        }
    }
    line(Level::Task, title);
    DEPTH.with(|d| d.set(d.get() + 1));
    let _leave = Leave;
    let out = work();
    match &out {
        Ok(_) => line(Level::Ok, "Done"),
        Err(e) => line(Level::Error, e.clone()),
    }
    out
}

pub fn show(v: Option<&RawVal>) -> String {
    match v {
        None => "not set".into(),
        Some(RawVal::Dword(n)) => n.to_string(),
        Some(RawVal::Qword(n)) => n.to_string(),
        Some(RawVal::Str(s) | RawVal::ExpandStr(s)) => format!("\"{s}\""),
        Some(RawVal::Binary(b)) => format!("{} bytes", b.len()),
    }
}

fn place(hive: Hive, key: &str, name: &str) -> String {
    format!("{}\\{key}\\{}", hive.short(), if name.is_empty() { "(Default)" } else { name })
}

/// A registry that writes every change to the console.
pub struct LoggedRegistry<R>(pub R);

impl<R: Registry> Registry for LoggedRegistry<R> {
    fn read(&self, hive: Hive, key: &str, name: &str) -> Result<Option<RawVal>, String> {
        self.0.read(hive, key, name)
    }
    fn write(&mut self, hive: Hive, key: &str, name: &str, value: &RawVal) -> Result<(), String> {
        if !active() {
            return self.0.write(hive, key, name, value);
        }
        let old = self.0.read(hive, key, name).ok().flatten();
        self.0.write(hive, key, name, value)?;
        if old.as_ref() != Some(value) {
            line(Level::Change, format!("{}: {} -> {}", place(hive, key, name), show(old.as_ref()), show(Some(value))));
        }
        Ok(())
    }
    fn delete(&mut self, hive: Hive, key: &str, name: &str) -> Result<(), String> {
        let old = if active() { self.0.read(hive, key, name).ok().flatten() } else { None };
        self.0.delete(hive, key, name)?;
        if old.is_some() {
            line(Level::Change, format!("{}: {} -> not set", place(hive, key, name), show(old.as_ref())));
        }
        Ok(())
    }
    fn list_subkeys(&self, hive: Hive, key: &str) -> Result<Vec<String>, String> {
        self.0.list_subkeys(hive, key)
    }
    fn list_values(&self, hive: Hive, key: &str) -> Result<Vec<(String, Option<RawVal>)>, String> {
        self.0.list_values(hive, key)
    }
    fn delete_key(&mut self, hive: Hive, key: &str) -> Result<(), String> {
        self.0.delete_key(hive, key)?;
        detail(Level::Change, format!("{}\\{key}: removed", hive.short()));
        Ok(())
    }
}

/// A shell that writes every command to the console.
pub struct LoggedShell<S>(pub S);

/// Commands that only look, and would drown the ones that change something.
fn only_looks(program: &str, args: &[&str]) -> bool {
    (program == "sc" && args.first() == Some(&"query")) || args.last().is_some_and(|a| a.contains("'TASK|'"))
}

fn shorten(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max {
        return flat;
    }
    format!("{}...", flat.chars().take(max).collect::<String>())
}

impl<S: Shell> Shell for LoggedShell<S> {
    fn service_start_type(&self, name: &str, start: u32) -> Result<(), String> {
        self.0.service_start_type(name, start)
    }
    fn settings_changed(&self, keys: &[String]) {
        self.0.settings_changed(keys)
    }
    fn run_within(&self, program: &str, args: &[&str], seconds: u64) -> Result<ShellOutput, String> {
        self.0.run_within(program, args, seconds)
    }
    fn run(&self, program: &str, args: &[&str]) -> Result<ShellOutput, String> {
        if !active() || only_looks(program, args) {
            return self.0.run(program, args);
        }
        let shown = match args.iter().position(|a| *a == "-Command") {
            Some(i) => args[i + 1..].join(" "),
            None => args.join(" "),
        };
        line(Level::Command, format!("{program} {}", shorten(&shown, 400)));
        let out = self.0.run(program, args)?;
        if !out.ok {
            let why = if out.stderr.trim().is_empty() { &out.stdout } else { &out.stderr };
            line(Level::Warn, format!("Windows answered: {}", if why.trim().is_empty() { "failed without a reason".into() } else { shorten(why, 400) }));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{MemReg, NoShell};

    #[test]
    fn dates_are_right() {
        assert_eq!(stamp(1_709_210_096_000), "2024-02-29 12:34:56");
        assert_eq!(stamp(1_798_131_789_000), "2026-12-24 17:03:09");
    }

    #[test]
    fn only_work_the_user_asked_for_is_written() {
        let mut r = LoggedRegistry(MemReg::default());
        r.write(Hive::Hkcu, "Log\\Quiet", "a", &RawVal::Dword(1)).unwrap();
        scope("Log test", || {
            r.write(Hive::Hkcu, "Log\\Loud", "a", &RawVal::Dword(1))?;
            r.write(Hive::Hkcu, "Log\\Loud", "a", &RawVal::Dword(1))?;
            r.delete(Hive::Hkcu, "Log\\Loud", "a")?;
            let _ = LoggedShell(NoShell).run("sc", &["query", "LogLoud"]);
            let _ = LoggedShell(NoShell).run("sc", &["stop", "LogLoud"]);
            Ok(())
        })
        .unwrap();
        let all: Vec<String> = since(0).into_iter().map(|l| l.text).filter(|t| t.contains("Log\\") || t.contains("LogLoud")).collect();
        assert_eq!(all, ["HKCU\\Log\\Loud\\a: not set -> 1", "HKCU\\Log\\Loud\\a: 1 -> not set", "sc stop LogLoud"]);
    }

    #[test]
    fn errors_end_up_in_the_console() {
        let r: Result<(), String> = scope("Log failure", || Err("log-boom".into()));
        assert!(r.is_err());
        assert!(since(0).iter().any(|l| l.level == Level::Error && l.text == "log-boom"));
    }
}
