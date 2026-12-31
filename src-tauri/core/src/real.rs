//! The real Windows implementations of [`Registry`] and [`Shell`].

use crate::types::{Hive, RawVal, Registry, Shell, ShellOutput};
use std::io::{ErrorKind, Read};
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};
use winreg::enums::{RegType, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE};
use winreg::{RegKey, RegValue};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct WinRegistry;

fn root(h: Hive) -> RegKey {
    RegKey::predef(match h {
        Hive::Hklm => HKEY_LOCAL_MACHINE,
        Hive::Hkcu => HKEY_CURRENT_USER,
    })
}

/// Text stored in the registry is UTF-16 with a trailing zero.
fn utf16(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    String::from_utf16_lossy(&units).trim_end_matches('\0').to_string()
}

fn to_utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().chain(std::iter::once(0)).flat_map(|u| u.to_le_bytes()).collect()
}

fn decode(name: &str, raw: RegValue) -> Result<Option<RawVal>, String> {
    match raw.vtype {
        RegType::REG_DWORD => {
            let b: [u8; 4] = raw.bytes.get(..4).and_then(|s| s.try_into().ok()).ok_or_else(|| format!("{name} is not a valid DWORD"))?;
            Ok(Some(RawVal::Dword(u32::from_le_bytes(b))))
        }
        RegType::REG_QWORD => {
            let b: [u8; 8] = raw.bytes.get(..8).and_then(|s| s.try_into().ok()).ok_or_else(|| format!("{name} is not a valid QWORD"))?;
            Ok(Some(RawVal::Qword(u64::from_le_bytes(b))))
        }
        RegType::REG_SZ => Ok(Some(RawVal::Str(utf16(&raw.bytes)))),
        RegType::REG_EXPAND_SZ => Ok(Some(RawVal::ExpandStr(utf16(&raw.bytes)))),
        RegType::REG_BINARY => Ok(Some(RawVal::Binary(raw.bytes))),
        _ => Err(format!("{name} has a value type Astral will not overwrite")),
    }
}

fn put(k: &RegKey, name: &str, value: &RawVal) -> Result<(), String> {
    let result = match value {
        RawVal::Dword(n) => k.set_value(name, n),
        RawVal::Str(s) => k.set_value(name, s),
        RawVal::Qword(n) => k.set_value(name, n),
        RawVal::ExpandStr(t) => k.set_raw_value(name, &RegValue { bytes: to_utf16(t), vtype: RegType::REG_EXPAND_SZ }),
        RawVal::Binary(b) => k.set_raw_value(name, &RegValue { bytes: b.clone(), vtype: RegType::REG_BINARY }),
    };
    result.map_err(|e| format!("Cannot write {name}: {e}"))
}

fn remove(k: &RegKey, name: &str) -> Result<(), String> {
    match k.delete_value(name) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("Cannot delete {name}: {e}")),
    }
}

impl Registry for WinRegistry {
    fn read(&self, hive: Hive, key: &str, name: &str) -> Result<Option<RawVal>, String> {
        let k = match root(hive).open_subkey_with_flags(key, KEY_READ) {
            Ok(k) => k,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("Cannot open {key}: {e}")),
        };
        let raw = match k.get_raw_value(name) {
            Ok(v) => v,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("Cannot read {name}: {e}")),
        };
        decode(name, raw)
    }

    fn write(&mut self, hive: Hive, key: &str, name: &str, value: &RawVal) -> Result<(), String> {
        let (k, _) = root(hive)
            .create_subkey_with_flags(key, KEY_WRITE)
            .map_err(|e| format!("Cannot open {key}: {e}"))?;
        put(&k, name, value)
    }

    fn delete(&mut self, hive: Hive, key: &str, name: &str) -> Result<(), String> {
        let k = match root(hive).open_subkey_with_flags(key, KEY_WRITE) {
            Ok(k) => k,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(format!("Cannot open {key}: {e}")),
        };
        remove(&k, name)
    }

    fn list_subkeys(&self, hive: Hive, key: &str) -> Result<Vec<String>, String> {
        match root(hive).open_subkey_with_flags(key, KEY_READ) {
            Ok(k) => k.enum_keys().collect::<Result<Vec<_>, _>>().map_err(|e| format!("Cannot list {key}: {e}")),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(format!("Cannot open {key}: {e}")),
        }
    }

    fn list_values(&self, hive: Hive, key: &str) -> Result<Vec<(String, Option<RawVal>)>, String> {
        let k = match root(hive).open_subkey_with_flags(key, KEY_READ) {
            Ok(k) => k,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(format!("Cannot open {key}: {e}")),
        };
        let mut out = Vec::new();
        for item in k.enum_values() {
            let (name, raw) = item.map_err(|e| format!("Cannot list {key}: {e}"))?;
            out.push((name.clone(), decode(&name, raw).ok().flatten()));
        }
        Ok(out)
    }

    fn delete_key(&mut self, hive: Hive, key: &str) -> Result<(), String> {
        match root(hive).delete_subkey(key) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("Cannot delete {key}: {e}")),
        }
    }
}

/// The registry for changes the user picked. Some keys only let Windows itself write, even for an administrator.
/// Then Astral opens the key with the restore right that backup programs use. The key's owner and permissions stay as they were.
/// The catalogue guard still decides what may be changed at all.
pub struct ForcedRegistry;

pub(crate) use restore_right::switch_right;

mod restore_right {
    use std::ffi::c_void;
    use winreg::{RegKey, HKEY};

    #[repr(C)]
    struct TokenPrivileges {
        count: u32,
        luid: [u32; 2],
        attributes: u32,
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn OpenProcessToken(process: isize, access: u32, token: *mut isize) -> i32;
        fn LookupPrivilegeValueW(system: *const u16, name: *const u16, luid: *mut [u32; 2]) -> i32;
        fn AdjustTokenPrivileges(token: isize, disable_all: i32, new: *const TokenPrivileges, len: u32, old: *mut c_void, old_len: *mut u32) -> i32;
        fn RegCreateKeyExW(key: HKEY, sub: *const u16, reserved: u32, class: *const u16, options: u32, access: u32, security: *const c_void, out: *mut HKEY, disposition: *mut u32) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn CloseHandle(handle: isize) -> i32;
        fn GetLastError() -> u32;
    }

    const TOKEN_ADJUST_PRIVILEGES: u32 = 0x20;
    const SE_PRIVILEGE_ENABLED: u32 = 2;
    const REG_OPTION_BACKUP_RESTORE: u32 = 4;
    const KEY_WRITE: u32 = 0x20006;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Turns a right the administrator has on or off for this program.
    pub fn switch_right(right: &str, on: bool) -> bool {
        let name = wide(right);
        // SAFETY: every pointer is to a local that outlives the call, and the token is closed below.
        unsafe {
            let mut token = 0isize;
            if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES, &mut token) == 0 {
                return false;
            }
            let mut p = TokenPrivileges { count: 1, luid: [0; 2], attributes: if on { SE_PRIVILEGE_ENABLED } else { 0 } };
            let ok = LookupPrivilegeValueW(std::ptr::null(), name.as_ptr(), &mut p.luid) != 0
                && AdjustTokenPrivileges(token, 0, &p, 0, std::ptr::null_mut(), std::ptr::null_mut()) != 0
                // It also "succeeds" when the right is missing; the last error tells.
                && GetLastError() == 0;
            CloseHandle(token);
            ok
        }
    }

    /// Opens `key` for writing with the restore right, runs `work`, and gives the right back.
    pub fn with_key(root: HKEY, key: &str, work: impl FnOnce(&RegKey) -> Result<(), String>) -> Result<(), String> {
        if !switch_right("SeRestorePrivilege", true) {
            return Err("Astral needs to run as administrator for this change.".into());
        }
        let name = wide(key);
        let mut out: HKEY = Default::default();
        // SAFETY: `name` and `out` outlive the call. RegKey closes the handle when it is dropped.
        let code = unsafe {
            RegCreateKeyExW(root, name.as_ptr(), 0, std::ptr::null(), REG_OPTION_BACKUP_RESTORE, KEY_WRITE, std::ptr::null(), &mut out, std::ptr::null_mut())
        };
        let result = if code == 0 {
            let k = RegKey::predef(out);
            work(&k)
        } else {
            Err(format!("Windows protects {key}: {}", std::io::Error::from_raw_os_error(code)))
        };
        switch_right("SeRestorePrivilege", false);
        result
    }
}

fn refused(e: &str) -> bool {
    e.ends_with("(os error 5)")
}

impl Registry for ForcedRegistry {
    fn read(&self, hive: Hive, key: &str, name: &str) -> Result<Option<RawVal>, String> {
        WinRegistry.read(hive, key, name)
    }
    fn write(&mut self, hive: Hive, key: &str, name: &str, value: &RawVal) -> Result<(), String> {
        match WinRegistry.write(hive, key, name, value) {
            Err(e) if refused(&e) && hive == Hive::Hklm => {
                crate::log::detail(crate::log::Level::Info, format!("Windows protects {key}. Using administrator rights to change it anyway."));
                restore_right::with_key(HKEY_LOCAL_MACHINE, key, |k| put(k, name, value))
            }
            other => other,
        }
    }
    fn delete(&mut self, hive: Hive, key: &str, name: &str) -> Result<(), String> {
        match WinRegistry.delete(hive, key, name) {
            Err(e) if refused(&e) && hive == Hive::Hklm => restore_right::with_key(HKEY_LOCAL_MACHINE, key, |k| remove(k, name)),
            other => other,
        }
    }
    fn list_subkeys(&self, hive: Hive, key: &str) -> Result<Vec<String>, String> {
        WinRegistry.list_subkeys(hive, key)
    }
    fn list_values(&self, hive: Hive, key: &str) -> Result<Vec<(String, Option<RawVal>)>, String> {
        WinRegistry.list_values(hive, key)
    }
    fn delete_key(&mut self, hive: Hive, key: &str) -> Result<(), String> {
        WinRegistry.delete_key(hive, key)
    }
}

pub struct WinShell;

fn collect(from: Option<impl Read + Send + 'static>) -> Receiver<Vec<u8>> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut all = Vec::new();
        if let Some(mut f) = from {
            let _ = f.read_to_end(&mut all);
        }
        let _ = tx.send(all);
    });
    rx
}

impl Shell for WinShell {
    fn run(&self, program: &str, args: &[&str]) -> Result<ShellOutput, String> {
        // Nothing may hold Astral up for ever. NVIDIA's tool never answers when the driver has crashed.
        let seconds = match program {
            "nvidia-smi" => 15,
            "powershell" => 900,
            _ => 90,
        };
        self.run_within(program, args, seconds)
    }

    fn run_within(&self, program: &str, args: &[&str], seconds: u64) -> Result<ShellOutput, String> {
        let path = crate::native::system_program(program).ok_or_else(|| format!("{program} was not found on this PC."))?;
        let mut child = Command::new(path)
            .args(args)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Cannot run {program}: {e}"))?;
        let end = Instant::now() + Duration::from_secs(seconds);
        // Read while it runs, or a long answer would fill the pipe and stop it.
        let (stdout, stderr) = (collect(child.stdout.take()), collect(child.stderr.take()));
        let late = || format!("{program} did not answer within {seconds} seconds. Windows may be busy, so try again in a few minutes.");
        let mut pause = 2;
        let status = loop {
            if let Some(s) = child.try_wait().map_err(|e| format!("Cannot run {program}: {e}"))? {
                break s;
            }
            if Instant::now() > end {
                let _ = child.kill();
                return Err(late());
            }
            std::thread::sleep(Duration::from_millis(pause));
            pause = (pause * 2).min(50);
        };
        let left = || end.saturating_duration_since(Instant::now()).max(Duration::from_secs(5));
        let stdout = stdout.recv_timeout(left()).map_err(|_| late())?;
        let stderr = stderr.recv_timeout(left()).unwrap_or_default();
        Ok(ShellOutput { ok: status.success(), stdout: crate::native::decode_output(&stdout), stderr: crate::native::decode_output(&stderr) })
    }

    fn service_start_type(&self, name: &str, start: u32) -> Result<(), String> {
        crate::native::service_start_type(name, start)
    }

    fn settings_changed(&self, keys: &[String]) {
        use crate::native;
        let keys: Vec<String> = keys.iter().map(|k| k.to_lowercase()).collect();
        let has = |part: &str| keys.iter().any(|k| k.contains(part));
        let number = |key: &str, name: &str| match WinRegistry.read(Hive::Hkcu, key, name) {
            Ok(Some(RawVal::Str(t))) => t.trim().parse::<u32>().ok(),
            _ => None,
        };
        if has("control panel\\mouse") {
            const MOUSE: &str = "Control Panel\\Mouse";
            if let (Some(a), Some(b), Some(s)) = (number(MOUSE, "MouseThreshold1"), number(MOUSE, "MouseThreshold2"), number(MOUSE, "MouseSpeed")) {
                native::use_mouse([a as i32, b as i32, s as i32]);
            }
            native::use_hover_delay(number(MOUSE, "MouseHoverTime").unwrap_or(400));
        }
        if has("control panel\\desktop") {
            native::use_menu_delay(number("Control Panel\\Desktop", "MenuShowDelay").unwrap_or(400));
        }
        // The value itself, not only its key: other tweaks there must not press Num Lock.
        if has("\\initialkeyboardindicators") {
            if let Some(n) = number("Control Panel\\Keyboard", "InitialKeyboardIndicators") {
                native::use_num_lock(n & 2 != 0);
            }
        }
        let mut topics = Vec::new();
        if has("themes\\personalize") {
            topics.push("ImmersiveColorSet");
        }
        if has("explorer\\advanced") || has("currentversion\\search") {
            topics.push("TraySettings");
        }
        if has("\\policies\\") {
            topics.push("Policy");
        }
        // Every window is asked in turn, so this must not hold Astral up.
        std::thread::spawn(move || topics.into_iter().for_each(native::broadcast));
    }
}
