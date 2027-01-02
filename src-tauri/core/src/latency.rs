//! Finds the driver that makes the PC stutter or the sound crackle.
//!
//! While a driver handles its hardware (an interrupt, or the work right after it), nothing else runs on that processor
//! core, not even the game. Windows can write down how long each one takes. Nothing is installed for this.

use serde::Serialize;
use std::collections::HashMap;

/// A driver in Windows' memory.
#[derive(Clone, Debug, PartialEq)]
pub struct Module {
    pub start: u64,
    pub size: u64,
    /// Full path as Windows has it, such as `\SystemRoot\System32\drivers\ndis.sys`.
    pub path: String,
}

/// How long each routine held a core, by its address.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Held {
    pub times: u64,
    pub total_us: f64,
    pub worst_us: f64,
    /// Times over half a millisecond.
    pub long: u64,
}
impl Held {
    pub fn add(&mut self, us: f64) {
        self.times += 1;
        self.total_us += us;
        self.worst_us = self.worst_us.max(us);
        self.long += u64::from(us >= 500.0);
    }
    fn join(&mut self, o: &Held) {
        self.times += o.times;
        self.total_us += o.total_us;
        self.worst_us = self.worst_us.max(o.worst_us);
        self.long += o.long;
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Driver {
    pub file: String,
    /// What it is, in plain words.
    pub what: String,
    pub tip: Option<String>,
    pub worst_us: f64,
    pub average_us: f64,
    pub per_second: f64,
    pub long: u64,
    /// "good", "high" or "bad".
    pub level: &'static str,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Report {
    pub seconds: f64,
    pub drivers: Vec<Driver>,
    /// Every event from Windows, and how many of them belong to no driver in the list.
    pub events: u64,
    pub nobody: u64,
}

const NETWORK: &str = "Update the network driver from the motherboard's maker. Also try a cable instead of Wi-Fi, or the other way round, to see if it goes away.";
const GRAPHICS: &str = "Install a newer graphics driver. If it began after an update, go back to the one before.";
const SOUND: &str = "Update the sound driver. Turn off sound devices you do not use in Windows' sound settings, such as the one in the screen.";
const DISK: &str = "Update the chipset driver, and check the drive's health and its own firmware.";
const USB: &str = "Unplug USB devices one at a time and measure again. A hub, a webcam or a wireless receiver is often behind it. Then update the chipset driver.";
const CHIPSET: &str = "Update the chipset driver and the BIOS. Programs that read sensors or control lights can also cause this.";

/// Files that many PCs have: beginning of the name, what it is, what to do.
const KNOWN: &[(&str, &str, Option<&str>)] = &[
    ("nvlddmkm", "NVIDIA's graphics driver", Some(GRAPHICS)),
    ("amdkmdag", "AMD's graphics driver", Some(GRAPHICS)),
    ("atikmdag", "AMD's graphics driver", Some(GRAPHICS)),
    ("igdkmd", "Intel's graphics driver", Some(GRAPHICS)),
    ("dxgkrnl", "Windows' graphics part", Some(GRAPHICS)),
    ("dxgmms", "Windows' graphics part", Some(GRAPHICS)),
    ("nvhda", "NVIDIA's sound over HDMI", Some(SOUND)),
    ("atihdwt", "AMD's sound over HDMI", Some(SOUND)),
    ("amdhda", "AMD's sound over HDMI", Some(SOUND)),
    ("hdaudbus", "Windows' sound part", Some(SOUND)),
    ("portcls", "Windows' sound part", Some(SOUND)),
    ("rtkvhd", "Realtek's sound driver", Some(SOUND)),
    ("usbaudio", "Sound over USB", Some(SOUND)),
    ("ndis", "Windows' network part", Some(NETWORK)),
    ("tcpip", "Windows' network part", Some(NETWORK)),
    ("netio", "Windows' network part", Some(NETWORK)),
    ("rt640", "Realtek's network driver", Some(NETWORK)),
    ("rtcx21", "Realtek's network driver", Some(NETWORK)),
    ("rt68cx21", "Realtek's network driver", Some(NETWORK)),
    ("rt25cx21", "Realtek's network driver", Some(NETWORK)),
    ("rtwlane", "Realtek's Wi-Fi driver", Some(NETWORK)),
    ("netwtw", "Intel's Wi-Fi driver", Some(NETWORK)),
    ("netwaw", "Intel's Wi-Fi driver", Some(NETWORK)),
    ("e1d", "Intel's network driver", Some(NETWORK)),
    ("e1r", "Intel's network driver", Some(NETWORK)),
    ("e2f", "Intel's network driver", Some(NETWORK)),
    ("mtkwl", "MediaTek's Wi-Fi driver", Some(NETWORK)),
    ("vwififlt", "Windows' Wi-Fi part", Some(NETWORK)),
    ("storport", "Windows' disk part", Some(DISK)),
    ("stornvme", "Windows' disk part", Some(DISK)),
    ("storahci", "Windows' disk part", Some(DISK)),
    ("iastor", "Intel's disk driver", Some(DISK)),
    ("rcraid", "AMD's disk driver", Some(DISK)),
    ("usbxhci", "Windows' USB part", Some(USB)),
    ("usbport", "Windows' USB part", Some(USB)),
    ("usbhub", "Windows' USB part", Some(USB)),
    ("ucx01000", "Windows' USB part", Some(USB)),
    ("hidclass", "Mouse, keyboard and controllers", Some(USB)),
    ("acpi", "Power and sensors on the motherboard", Some(CHIPSET)),
    ("amdppm", "Windows' processor power part", Some(CHIPSET)),
    ("intelppm", "Windows' processor power part", Some(CHIPSET)),
    ("wdf01000", "Windows' base for many drivers", Some("Another driver works through it. Look at the next ones in the list, and unplug USB devices one at a time.")),
    ("pci.sys", "Windows' part for cards and slots", Some(CHIPSET)),
    ("ntoskrnl", "Windows itself", None),
    ("hal.dll", "Windows itself", None),
    ("win32k", "Windows' windows and input", None),
    ("fltmgr", "Windows' file part", Some("Antivirus and backup programs work through it. See if it goes away when they rest.")),
    ("vmbus", "A virtual computer's connection", None),
];

/// The part of a path after the last slash.
fn file_of(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// Long enough to be felt: a game at 240 FPS has 4.2 ms for a whole frame, and sound cards often ask every millisecond.
fn level(worst_us: f64) -> &'static str {
    if worst_us >= 1000.0 { "bad" } else if worst_us >= 500.0 { "high" } else { "good" }
}

/// Puts names to the addresses. `describe` gives the description inside a file.
pub fn report(held: &HashMap<u64, Held>, modules: &[Module], seconds: f64, describe: &dyn Fn(&str) -> Option<String>) -> Report {
    let mut files: HashMap<&str, (Held, &str)> = HashMap::new();
    let (mut events, mut nobody) = (0, 0);
    for (address, h) in held {
        // Anything outside every driver cannot be blamed on one.
        events += h.times;
        let Some(m) = modules.iter().find(|m| (m.start..m.start + m.size).contains(address)) else {
            nobody += h.times;
            continue;
        };
        files.entry(file_of(&m.path)).or_insert((Held::default(), &m.path)).0.join(h);
    }
    let mut drivers: Vec<Driver> = files.into_iter().map(|(file, (h, path))| {
        let low = file.to_ascii_lowercase();
        let known = KNOWN.iter().find(|k| low.starts_with(k.0));
        let what = known.map(|k| k.1.to_string()).or_else(|| describe(path).filter(|d| !d.trim().is_empty())).unwrap_or_else(|| "A driver that does not say what it is".into());
        let tip = known.map_or(Some("Look for a newer version of this driver, or remove the program or device it belongs to."), |k| k.2);
        Driver { file: file.into(), what, tip: tip.map(Into::into), worst_us: h.worst_us, average_us: h.total_us / h.times.max(1) as f64, per_second: h.times as f64 / seconds.max(0.1), long: h.long, level: level(h.worst_us) }
    }).collect();
    drivers.sort_by(|a, b| b.worst_us.total_cmp(&a.worst_us).then(a.file.cmp(&b.file)));
    Report { seconds, drivers, events, nobody }
}

#[cfg(windows)]
mod real {
    use super::*;
    use std::ffi::c_void;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    use windows_sys::core::GUID;
    use windows_sys::Wdk::System::SystemInformation::NtQuerySystemInformation;
    use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    use windows_sys::Win32::System::Diagnostics::Etw::*;
    use windows_sys::Win32::System::Performance::QueryPerformanceFrequency;

    const NAME: &str = "AstralDriverDelay";
    const SESSION: GUID = GUID::from_u128(0x6f1d2a53_8c0b_4f0e_9a57_2b7f6c1f4e91);
    /// Windows' own events about interrupts.
    const PERF_INFO: u32 = 0xce1dbfb4;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    #[repr(C)]
    struct Session {
        p: EVENT_TRACE_PROPERTIES,
        name: [u16; 64],
    }
    fn session() -> Session {
        // SAFETY: plain numbers and handles, for which zero is a valid value.
        let mut s: Session = unsafe { std::mem::zeroed() };
        s.p.Wnode.BufferSize = std::mem::size_of::<Session>() as u32;
        s.p.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
        s.p.Wnode.Guid = SESSION;
        s.p.Wnode.ClientContext = 1; // the precise clock
        // A session of its own, so that other tools that listen to Windows are not disturbed.
        s.p.LogFileMode = EVENT_TRACE_REAL_TIME_MODE | EVENT_TRACE_SYSTEM_LOGGER_MODE;
        s.p.EnableFlags = EVENT_TRACE_FLAG_DPC | EVENT_TRACE_FLAG_INTERRUPT;
        s.p.BufferSize = 256;
        s.p.MinimumBuffers = 64;
        s.p.MaximumBuffers = 256;
        s.p.FlushTimer = 1;
        s.p.LoggerNameOffset = std::mem::offset_of!(Session, name) as u32;
        s
    }

    /// Events by number, and what was left out. Only looked at by tests.
    pub static COUNTS: Mutex<[u64; 260]> = Mutex::new([0; 260]);

    struct Seen {
        held: Mutex<HashMap<u64, Held>>,
        per_second: f64,
    }

    unsafe extern "system" fn on_event(e: *mut EVENT_RECORD) {
        // SAFETY: Windows gives a valid record that lives during this call.
        let e = unsafe { &*e };
        if let Ok(mut c) = COUNTS.lock() {
            c[if e.EventHeader.ProviderId.data1 == PERF_INFO { e.EventHeader.EventDescriptor.Opcode as usize } else { 256 }] += 1;
        }
        // 66 to 69: the work after an interrupt, the interrupt itself, and timers.
        if e.EventHeader.ProviderId.data1 != PERF_INFO || !(66..=69).contains(&e.EventHeader.EventDescriptor.Opcode) || e.UserData.is_null() || e.UserDataLength < 16 {
            return;
        }
        // SAFETY: the length was checked. First when it began, then the address of the routine.
        let (began, routine) = unsafe { ((e.UserData as *const i64).read_unaligned(), (e.UserData as *const u64).add(1).read_unaligned()) };
        // SAFETY: the context is what `measure` keeps alive until ProcessTrace has returned.
        let seen = unsafe { &*(e.UserContext as *const Seen) };
        let us = (e.EventHeader.TimeStamp - began) as f64 / seen.per_second * 1e6;
        // A second is no interrupt but a PC that slept.
        if !(0.0..1e6).contains(&us) {
            if let Ok(mut c) = COUNTS.lock() {
                c[if us < 0.0 { 257 } else { 258 }] += 1;
            }
            return;
        }
        if let Ok(mut h) = seen.held.lock() {
            h.entry(routine).or_default().add(us);
        }
    }

    /// Listens while `go_on` says so.
    pub fn measure(mut go_on: impl FnMut() -> bool) -> Result<Report, String> {
        let name = wide(NAME);
        let mut frequency = 0i64;
        // SAFETY: a pointer to a local.
        unsafe { QueryPerformanceFrequency(&mut frequency) };
        let seen = Seen { held: Mutex::new(HashMap::new()), per_second: frequency.max(1) as f64 };
        let mut handle = CONTROLTRACE_HANDLE::default();
        let clock = Instant::now();
        // SAFETY: every pointer is to a local that outlives the call, and Session has room for the name.
        unsafe {
            // Left over if Astral was closed in the middle of a measurement.
            let mut old = session();
            ControlTraceW(CONTROLTRACE_HANDLE::default(), name.as_ptr(), &mut old.p, EVENT_TRACE_CONTROL_STOP);
            let mut s = session();
            let r = StartTraceW(&mut handle, name.as_ptr(), &mut s.p);
            if r != 0 {
                return Err(match r {
                    5 => "Astral must run as administrator for this.".into(),
                    1450 => "Too many programs listen to Windows right now. Close other measuring programs and try again.".into(),
                    _ => format!("Windows did not start the measurement (code {r})."),
                });
            }
            let stop = || {
                let mut end = session();
                ControlTraceW(handle, std::ptr::null(), &mut end.p, EVENT_TRACE_CONTROL_STOP);
                if let Ok(mut c) = COUNTS.lock() {
                    c[259] = (end.p.EventsLost + end.p.RealTimeBuffersLost) as u64;
                }
            };
            let mut log: EVENT_TRACE_LOGFILEW = std::mem::zeroed();
            log.LoggerName = name.as_ptr() as *mut u16;
            // Times as the processor counts them, because that is how the events tell when they began.
            log.Anonymous1.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD | PROCESS_TRACE_MODE_RAW_TIMESTAMP;
            log.Anonymous2.EventRecordCallback = Some(on_event);
            log.Context = &seen as *const Seen as *mut c_void;
            let trace = OpenTraceW(&mut log);
            if trace.Value == u64::MAX {
                stop();
                return Err("Windows did not open the measurement.".into());
            }
            std::thread::scope(|sc| {
                sc.spawn(move || ProcessTrace(&trace, 1, std::ptr::null(), std::ptr::null()));
                while go_on() {
                    std::thread::sleep(Duration::from_millis(100));
                }
                stop();
                CloseTrace(trace);
            });
        }
        let seconds = clock.elapsed().as_secs_f64();
        let held = seen.held.into_inner().map_err(|_| "The measurement failed.")?;
        if held.is_empty() {
            return Err(if seconds < 3.0 { "Stopped before Windows had told anything.".into() } else { "Windows told nothing about its drivers. Restart the PC and try again.".into() });
        }
        let modules = modules();
        let r = report(&held, &modules, seconds, &describe);
        if r.drivers.is_empty() { Err("Windows would not tell which drivers are loaded.".into()) } else { Ok(r) }
    }

    /// Every driver in memory. Since Windows 11 24H2 the addresses are only told to a program that may debug.
    pub fn modules() -> Vec<Module> {
        const MODULES: i32 = 11;
        const ENTRY: usize = 296;
        const RIGHT: &str = "SeDebugPrivilege";
        let had = crate::real::switch_right(RIGHT, true);
        let mut buf = vec![0u64; 64 * 1024];
        let mut need = 0u32;
        let mut ok = false;
        for _ in 0..4 {
            // SAFETY: the buffer is as long as told.
            let code = unsafe { NtQuerySystemInformation(MODULES, buf.as_mut_ptr().cast(), (buf.len() * 8) as u32, &mut need) };
            if code >= 0 {
                ok = true;
                break;
            }
            buf = vec![0u64; (need as usize / 8 + 1024).max(buf.len() * 2)];
        }
        if had {
            crate::real::switch_right(RIGHT, false);
        }
        if !ok {
            return Vec::new();
        }
        // SAFETY: plain bytes of the buffer above.
        let bytes = unsafe { std::slice::from_raw_parts(buf.as_ptr().cast::<u8>(), buf.len() * 8) };
        let n = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
        // A count, then entries: section, mapped base, base, size, flags, four short numbers, and the path in 256 bytes.
        bytes[8..].chunks_exact(ENTRY).take(n).filter_map(|e| {
            let start = u64::from_le_bytes(e[16..24].try_into().unwrap());
            let size = u32::from_le_bytes(e[24..28].try_into().unwrap()) as u64;
            let path: String = e[40..].iter().take_while(|b| **b != 0).map(|b| *b as char).collect();
            (start != 0).then_some(Module { start, size, path })
        }).collect()
    }

    /// The description inside a driver's file.
    fn describe(path: &str) -> Option<String> {
        let windows = std::env::var("SystemRoot").ok()?;
        let low = path.to_ascii_lowercase();
        let real = if low.starts_with("\\systemroot\\") { format!("{windows}{}", &path[11..]) } else { path.trim_start_matches("\\??\\").to_string() };
        let file = wide(&real);
        // SAFETY: the buffer is as long as Windows asked for, and what is read back points into it.
        unsafe {
            let size = GetFileVersionInfoSizeW(file.as_ptr(), std::ptr::null_mut());
            if size == 0 {
                return None;
            }
            let mut buf = vec![0u8; size as usize];
            if GetFileVersionInfoW(file.as_ptr(), 0, size, buf.as_mut_ptr().cast()) == 0 {
                return None;
            }
            let get = |what: &str| {
                let (mut at, mut len) = (std::ptr::null_mut::<c_void>(), 0u32);
                (VerQueryValueW(buf.as_ptr().cast(), wide(what).as_ptr(), &mut at, &mut len) != 0 && !at.is_null() && len > 0).then_some((at, len))
            };
            let (t, _) = get("\\VarFileInfo\\Translation").filter(|t| t.1 >= 4)?;
            let (lang, page) = ((t as *const u16).read_unaligned(), (t as *const u16).add(1).read_unaligned());
            let (text, len) = get(&format!("\\StringFileInfo\\{lang:04x}{page:04x}\\FileDescription"))?;
            let units: Vec<u16> = (0..len as usize).map(|i| (text as *const u16).add(i).read_unaligned()).take_while(|u| *u != 0).collect();
            Some(String::from_utf16_lossy(&units).trim().to_string())
        }
    }
}
#[cfg(windows)]
pub use real::{measure, modules, COUNTS};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_right_driver_gets_the_blame() {
        let m = |start, path: &str| Module { start, size: 0x1000, path: path.into() };
        let modules = [m(0x1000, "\\SystemRoot\\System32\\drivers\\ndis.sys"), m(0x3000, "\\SystemRoot\\System32\\DriverStore\\nvlddmkm.sys"), m(0x9000, "\\??\\C:\\x\\odd.sys")];
        let held = |us: &[f64]| { let mut h = Held::default(); us.iter().for_each(|u| h.add(*u)); h };
        let all = HashMap::from([(0x1010, held(&[10.0, 20.0])), (0x1020, held(&[600.0])), (0x3001, held(&[1500.0, 100.0])), (0x9fff, held(&[5.0])), (0xa000, held(&[9999.0]))]);
        let r = report(&all, &modules, 10.0, &|p| p.contains("odd").then(|| "Odd Filter".into()));
        let short: Vec<_> = r.drivers.iter().map(|d| (d.file.as_str(), d.level, d.long)).collect();
        assert_eq!(short, [("nvlddmkm.sys", "bad", 1), ("ndis.sys", "high", 1), ("odd.sys", "good", 0)]);
        assert_eq!((r.drivers[0].what.as_str(), r.drivers[2].what.as_str()), ("NVIDIA's graphics driver", "Odd Filter"));
        assert!((r.drivers[1].average_us - 210.0).abs() < 1e-9 && (r.drivers[1].per_second - 0.3).abs() < 1e-9);
    }

    #[test]
    fn known_names_are_written_right() {
        for (name, what, _) in KNOWN {
            assert!(!what.is_empty() && *name == name.to_ascii_lowercase(), "{name}");
        }
    }
}
