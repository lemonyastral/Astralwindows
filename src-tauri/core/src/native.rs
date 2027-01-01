//! Direct calls to Windows for the few things the registry and command line tools cannot do.

use std::ffi::c_void;
use std::path::PathBuf;

type Handle = isize;

#[link(name = "kernel32")]
extern "system" {
    fn GetSystemDirectoryW(buf: *mut u16, len: u32) -> u32;
    fn MultiByteToWideChar(page: u32, flags: u32, src: *const u8, src_len: i32, dst: *mut u16, dst_len: i32) -> i32;
    fn GetCurrentProcess() -> Handle;
    fn CloseHandle(h: Handle) -> i32;
}
#[link(name = "advapi32")]
extern "system" {
    fn OpenProcessToken(process: Handle, access: u32, token: *mut Handle) -> i32;
    fn GetTokenInformation(token: Handle, class: i32, out: *mut c_void, len: u32, need: *mut u32) -> i32;
    fn OpenSCManagerW(machine: *const u16, database: *const u16, access: u32) -> Handle;
    fn OpenServiceW(manager: Handle, name: *const u16, access: u32) -> Handle;
    fn CloseServiceHandle(h: Handle) -> i32;
    #[allow(clippy::too_many_arguments)]
    fn ChangeServiceConfigW(service: Handle, kind: u32, start: u32, error: u32, path: *const u16, group: *const u16, tag: *mut u32, deps: *const u16, user: *const u16, pass: *const u16, display: *const u16) -> i32;
    fn GetUserNameW(buf: *mut u16, len: *mut u32) -> i32;
}
#[link(name = "user32")]
extern "system" {
    fn SystemParametersInfoW(action: u32, param: u32, data: *mut c_void, flags: u32) -> i32;
    fn GetKeyState(key: i32) -> i16;
    fn keybd_event(key: u8, scan: u8, flags: u32, extra: usize);
    fn SendMessageTimeoutW(window: Handle, msg: u32, w: usize, l: *const u16, flags: u32, timeout: u32, result: *mut usize) -> isize;
    fn EnumDisplayDevicesW(device: *const u16, index: u32, out: *mut DisplayDevice, flags: u32) -> i32;
    fn EnumDisplaySettingsW(device: *const u16, mode: u32, out: *mut DevMode) -> i32;
    fn ChangeDisplaySettingsExW(device: *const u16, mode: *const DevMode, window: Handle, flags: u32, param: *const c_void) -> i32;
}
#[link(name = "wtsapi32")]
extern "system" {
    fn WTSQuerySessionInformationW(server: Handle, session: u32, class: i32, buf: *mut *mut u16, bytes: *mut u32) -> i32;
    fn WTSFreeMemory(p: *mut c_void);
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn narrow(w: &[u16]) -> String {
    String::from_utf16_lossy(&w[..w.iter().position(|c| *c == 0).unwrap_or(w.len())])
}

// ---------- programs ----------

/// Full path of one of Windows' own programs. A bare name would first be looked for next to Astral itself,
/// so a fake `sc.exe` in the Downloads folder could run as administrator.
pub fn system_program(name: &str) -> Option<PathBuf> {
    let mut buf = [0u16; 260];
    // SAFETY: the buffer and its length match.
    let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n == 0 || n >= buf.len() || name.contains(['\\', '/', ':']) {
        return None;
    }
    let dir = PathBuf::from(String::from_utf16_lossy(&buf[..n]));
    let path = if name == "explorer" { dir.parent()?.join("explorer.exe") } else if name == "powershell" { dir.join("WindowsPowerShell\\v1.0\\powershell.exe") } else { dir.join(format!("{name}.exe")) };
    path.is_file().then_some(path)
}

/// Windows' tools answer in the PC's own old code page, so "Trådlös" is not valid UTF-8.
pub fn decode_output(bytes: &[u8]) -> String {
    if let Ok(t) = std::str::from_utf8(bytes) {
        return t.to_string();
    }
    const CP_OEMCP: u32 = 1;
    let len = bytes.len() as i32;
    let mut out = vec![0u16; bytes.len()];
    // SAFETY: one byte never becomes more than one UTF-16 unit in these code pages, and the lengths match the buffers.
    let n = unsafe { MultiByteToWideChar(CP_OEMCP, 0, bytes.as_ptr(), len, out.as_mut_ptr(), len) };
    if n <= 0 {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    String::from_utf16_lossy(&out[..n as usize])
}

// ---------- who runs Astral ----------

pub fn is_elevated() -> bool {
    const TOKEN_QUERY: u32 = 8;
    const TOKEN_ELEVATION: i32 = 20;
    // SAFETY: plain out-parameters that outlive the calls. The token is closed.
    unsafe {
        let mut token = 0;
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let (mut on, mut need) = (0u32, 0u32);
        let ok = GetTokenInformation(token, TOKEN_ELEVATION, (&mut on as *mut u32).cast(), 4, &mut need);
        CloseHandle(token);
        ok != 0 && on != 0
    }
}

/// The name of the person signed in, when Astral runs as someone else. Then personal settings would end up on the wrong account.
pub fn other_user() -> Option<String> {
    const WTS_USER_NAME: i32 = 5;
    const CURRENT_SESSION: u32 = u32::MAX;
    // SAFETY: Windows allocates the session name and it is freed below. The local buffer and its length match.
    unsafe {
        let (mut p, mut bytes) = (std::ptr::null_mut::<u16>(), 0u32);
        if WTSQuerySessionInformationW(0, CURRENT_SESSION, WTS_USER_NAME, &mut p, &mut bytes) == 0 || p.is_null() {
            return None;
        }
        let session = narrow(std::slice::from_raw_parts(p, bytes as usize / 2));
        WTSFreeMemory(p.cast());
        let mut buf = [0u16; 257];
        let mut len = buf.len() as u32;
        if GetUserNameW(buf.as_mut_ptr(), &mut len) == 0 {
            return None;
        }
        let me = narrow(&buf);
        (!session.is_empty() && !session.eq_ignore_ascii_case(&me)).then_some(session)
    }
}

// ---------- services ----------

pub fn service_start_type(name: &str, start: u32) -> Result<(), String> {
    const CONNECT: u32 = 1;
    const CHANGE_CONFIG: u32 = 2;
    const NO_CHANGE: u32 = u32::MAX;
    let n = std::ptr::null();
    let id = wide(name);
    // SAFETY: only null or live pointers are passed, and both handles are closed.
    unsafe {
        let manager = OpenSCManagerW(n, n, CONNECT);
        if manager == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let service = OpenServiceW(manager, id.as_ptr(), CHANGE_CONFIG);
        let result = if service != 0 && ChangeServiceConfigW(service, NO_CHANGE, start, NO_CHANGE, n, n, std::ptr::null_mut(), n, n, n, n) != 0 {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error().to_string())
        };
        if service != 0 {
            CloseServiceHandle(service);
        }
        CloseServiceHandle(manager);
        result
    }
}

// ---------- settings that take effect at once ----------

/// The two thresholds and the acceleration of the mouse pointer that are in use right now.
pub fn mouse_in_use() -> [i32; 3] {
    const GET_MOUSE: u32 = 3;
    let mut v = [0i32; 3];
    // SAFETY: SPI_GETMOUSE fills exactly three integers.
    unsafe { SystemParametersInfoW(GET_MOUSE, 0, v.as_mut_ptr().cast(), 0) };
    v
}

pub fn use_mouse(mut v: [i32; 3]) {
    const SET_MOUSE: u32 = 4;
    // SAFETY: SPI_SETMOUSE reads exactly three integers. Flag 0 leaves the registry alone.
    unsafe { SystemParametersInfoW(SET_MOUSE, 0, v.as_mut_ptr().cast(), 0) };
}

pub fn use_menu_delay(ms: u32) {
    const SET_MENU_SHOW_DELAY: u32 = 0x6B;
    // SAFETY: no pointer is used.
    unsafe { SystemParametersInfoW(SET_MENU_SHOW_DELAY, ms, std::ptr::null_mut(), 0) };
}

/// Whether the light for Num Lock is on.
pub fn num_lock() -> bool {
    // A new thread, because an old one can remember how the key was before.
    // SAFETY: no pointer is used.
    std::thread::spawn(|| unsafe { GetKeyState(0x90) } & 1 != 0).join().unwrap_or(false)
}

/// Presses Num Lock when it is not as wanted. Windows saves how the key is when you sign out, over the value in the registry.
pub fn use_num_lock(on: bool) {
    if num_lock() != on {
        // SAFETY: no pointer is used. 1 is the extended key, 2 is letting go of it.
        unsafe {
            keybd_event(0x90, 0x45, 1, 0);
            keybd_event(0x90, 0x45, 3, 0);
        }
    }
}

pub fn use_hover_delay(ms: u32) {
    const SET_MOUSE_HOVER_TIME: u32 = 0x67;
    // SAFETY: no pointer is used.
    unsafe { SystemParametersInfoW(SET_MOUSE_HOVER_TIME, ms, std::ptr::null_mut(), 0) };
}

/// Tells every window that a group of settings has changed.
pub fn broadcast(topic: &str) {
    const EVERYONE: Handle = 0xffff;
    const SETTING_CHANGE: u32 = 0x1A;
    const ABORT_IF_HUNG: u32 = 2;
    let t = wide(topic);
    let mut r = 0usize;
    // SAFETY: the text lives until the call returns.
    unsafe { SendMessageTimeoutW(EVERYONE, SETTING_CHANGE, 0, t.as_ptr(), ABORT_IF_HUNG, 200, &mut r) };
}

// ---------- displays ----------

#[repr(C)]
struct DisplayDevice {
    size: u32,
    name: [u16; 32],
    text: [u16; 128],
    flags: u32,
    id: [u16; 128],
    key: [u16; 128],
}

/// DEVMODEW, with the parts Astral does not use left as padding.
#[repr(C)]
#[derive(Clone, Copy)]
struct DevMode {
    device: [u16; 32],
    versions: [u16; 2],
    size: u16,
    extra: u16,
    fields: u32,
    position: [i32; 2],
    orientation: [u32; 2],
    printer: [i16; 5],
    form: [u16; 32],
    log_pixels: u16,
    bits: u32,
    width: u32,
    height: u32,
    flags: u32,
    hz: u32,
    rest: [u32; 8],
}

const _: () = assert!(std::mem::size_of::<DevMode>() == 220 && std::mem::size_of::<DisplayDevice>() == 840);

fn blank() -> DevMode {
    // SAFETY: every field is a plain number, for which zero is valid.
    let mut m: DevMode = unsafe { std::mem::zeroed() };
    m.size = 220;
    m
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Display {
    /// Such as `\\.\DISPLAY1`.
    pub id: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub hz: u32,
    /// The highest refresh rate the screen offers at this resolution.
    pub max_hz: u32,
}

pub fn displays() -> Vec<Display> {
    const ATTACHED: u32 = 1;
    const CURRENT: u32 = u32::MAX;
    let mut out = Vec::new();
    for i in 0..16 {
        // SAFETY: plain numbers, zero is valid. `size` tells Windows how much it may fill.
        let mut d: DisplayDevice = unsafe { std::mem::zeroed() };
        d.size = 840;
        // SAFETY: `d` outlives the call.
        if unsafe { EnumDisplayDevicesW(std::ptr::null(), i, &mut d, 0) } == 0 {
            break;
        }
        if d.flags & ATTACHED == 0 {
            continue;
        }
        let mut now = blank();
        // SAFETY: the name is zero-terminated by Windows, and `now` outlives the call.
        if unsafe { EnumDisplaySettingsW(d.name.as_ptr(), CURRENT, &mut now) } == 0 {
            continue;
        }
        let mut max = now.hz;
        for n in 0..4000 {
            let mut m = blank();
            // SAFETY: as above.
            if unsafe { EnumDisplaySettingsW(d.name.as_ptr(), n, &mut m) } == 0 {
                break;
            }
            // Same picture, and not interlaced.
            if m.width == now.width && m.height == now.height && m.bits == now.bits && m.flags & 2 == 0 {
                max = max.max(m.hz);
            }
        }
        // Ask again with the adapter's name to get the monitor's own name.
        // SAFETY: as above.
        let mut mon: DisplayDevice = unsafe { std::mem::zeroed() };
        mon.size = 840;
        let named = unsafe { EnumDisplayDevicesW(d.name.as_ptr(), 0, &mut mon, 0) } != 0;
        out.push(Display { id: narrow(&d.name), name: if named { narrow(&mon.text) } else { String::new() }, width: now.width, height: now.height, hz: now.hz, max_hz: max });
    }
    out
}

/// Uses the highest refresh rate of a display. With `keep` false it only lasts until [`reset_display`], so a screen that goes black comes back.
pub fn fastest_refresh(id: &str, keep: bool) -> Result<(), String> {
    const CURRENT: u32 = u32::MAX;
    const FREQUENCY: u32 = 0x40_0000;
    const SAVE: u32 = 1;
    let d = displays().into_iter().find(|d| d.id == id).ok_or("That screen is no longer connected.")?;
    let name = wide(&d.id);
    let mut m = blank();
    // SAFETY: the name and the mode outlive the calls.
    let code = unsafe {
        if EnumDisplaySettingsW(name.as_ptr(), CURRENT, &mut m) == 0 {
            return Err("Windows could not read the screen's settings.".into());
        }
        m.hz = d.max_hz;
        m.fields = FREQUENCY;
        ChangeDisplaySettingsExW(name.as_ptr(), &m, 0, if keep { SAVE } else { 0 }, std::ptr::null())
    };
    if code == 0 {
        Ok(())
    } else {
        Err(format!("Windows would not use {} Hz on this screen.", d.max_hz))
    }
}

/// Back to the refresh rate that is saved in Windows.
pub fn reset_display(id: &str) {
    let name = wide(id);
    // SAFETY: a null mode means "what is saved".
    unsafe { ChangeDisplaySettingsExW(name.as_ptr(), std::ptr::null(), 0, 0, std::ptr::null()) };
}

// ---------- priority ----------

#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
    fn GetPriorityClass(process: Handle) -> u32;
    fn SetPriorityClass(process: Handle, class: u32) -> i32;
    fn SetProcessInformation(process: Handle, what: i32, data: *const c_void, size: u32) -> i32;
}

/// Asks Windows to run a program on the efficient cores at a low clock, and to take its memory first when it runs short.
/// `false` hands both back to Windows.
unsafe fn save_power(process: Handle, yes: bool) {
    const MEMORY_PRIORITY: i32 = 0;
    const POWER_THROTTLING: i32 = 4;
    // Version, which settings are decided here, and their values. 1 is the execution speed.
    let power: [u32; 3] = [1, yes as u32, yes as u32];
    let memory: u32 = if yes { 2 } else { 5 }; // low, normal
    // SAFETY: both structures are plain 32-bit numbers that live until the calls return.
    unsafe {
        SetProcessInformation(process, POWER_THROTTLING, power.as_ptr().cast(), 12);
        SetProcessInformation(process, MEMORY_PRIORITY, (&memory as *const u32).cast(), 4);
    }
}

/// Lets a background program give way to the game, or puts it back. Only moves between normal and just below normal,
/// so a program that chose its own priority keeps it. Tells whether it was changed.
pub fn give_way(pid: u32, yes: bool) -> bool {
    const NORMAL: u32 = 0x20;
    const BELOW_NORMAL: u32 = 0x4000;
    const SET_AND_ASK: u32 = 0x0200 | 0x1000;
    let (from, to) = if yes { (NORMAL, BELOW_NORMAL) } else { (BELOW_NORMAL, NORMAL) };
    // SAFETY: the handle is checked before use and closed once.
    unsafe {
        let p = OpenProcess(SET_AND_ASK, 0, pid);
        if p == 0 {
            return false;
        }
        let done = GetPriorityClass(p) == from && SetPriorityClass(p, to) != 0;
        if done {
            save_power(p, yes);
        }
        CloseHandle(p);
        done
    }
}

// ---------- memory ----------

#[link(name = "kernel32")]
extern "system" {
    fn K32EmptyWorkingSet(process: Handle) -> i32;
}
#[link(name = "ntdll")]
extern "system" {
    fn NtSetSystemInformation(what: i32, data: *const c_void, size: u32) -> i32;
}

/// Takes the memory a background program is not using right now. It gets back what it needs when it needs it.
pub fn trim(pid: u32) -> bool {
    const QUOTA_AND_ASK: u32 = 0x0100 | 0x1000;
    // SAFETY: the handle is checked before use and closed once.
    unsafe {
        let p = OpenProcess(QUOTA_AND_ASK, 0, pid);
        if p == 0 {
            return false;
        }
        let ok = K32EmptyWorkingSet(p) != 0;
        CloseHandle(p);
        ok
    }
}

/// Empties the part of the memory where Windows keeps files it has read before.
pub fn drop_file_cache() -> bool {
    const MEMORY_LIST: i32 = 80;
    const PURGE_STANDBY: u32 = 4;
    const RIGHT: &str = "SeProfileSingleProcessPrivilege";
    if !crate::real::switch_right(RIGHT, true) {
        return false;
    }
    // SAFETY: the command is one 32-bit number that outlives the call.
    let code = unsafe { NtSetSystemInformation(MEMORY_LIST, (&PURGE_STANDBY as *const u32).cast(), 4) };
    crate::real::switch_right(RIGHT, false);
    code >= 0
}

// ---------- recycle bin ----------

#[repr(C)]
struct FileOperation {
    window: Handle,
    what: u32,
    from: *const u16,
    to: *const u16,
    flags: u16,
    aborted: i32,
    names: *mut c_void,
    title: *const u16,
}
#[link(name = "shell32")]
extern "system" {
    fn SHFileOperationW(op: *mut FileOperation) -> i32;
}

/// Moves a file or folder to the recycle bin, where the user can get it back.
pub fn recycle(path: &std::path::Path) -> Result<(), String> {
    const DELETE: u32 = 3;
    const SILENT: u16 = 0x4;
    const NO_CONFIRMATION: u16 = 0x10;
    const ALLOW_UNDO: u16 = 0x40;
    const NO_ERROR_UI: u16 = 0x400;
    if !path.is_absolute() {
        return Err("Only a full path can be moved to the recycle bin.".into());
    }
    // A list of names, ended by an empty one.
    let mut from = wide(&path.display().to_string());
    from.push(0);
    let mut op = FileOperation { window: 0, what: DELETE, from: from.as_ptr(), to: std::ptr::null(), flags: SILENT | NO_CONFIRMATION | ALLOW_UNDO | NO_ERROR_UI, aborted: 0, names: std::ptr::null_mut(), title: std::ptr::null() };
    // SAFETY: the list lives until the call returns, and the structure is the 64-bit SHFILEOPSTRUCTW.
    let r = unsafe { SHFileOperationW(&mut op) };
    if r != 0 || op.aborted != 0 || path.exists() {
        return Err(format!("{} is in use or protected.", path.display()));
    }
    Ok(())
}
