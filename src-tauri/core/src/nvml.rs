//! NVIDIA's own library, which comes with the driver. Answers in a millisecond, where starting nvidia-smi takes a tenth of a second.

use crate::sensors::GpuReading;
use std::ffi::{c_char, c_void, CStr};
use std::ptr::null_mut;
use std::sync::OnceLock;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

type Card = *mut c_void;

struct Nvml {
    count: unsafe extern "C" fn(*mut u32) -> i32,
    card: unsafe extern "C" fn(u32, *mut Card) -> i32,
    name: unsafe extern "C" fn(Card, *mut c_char, u32) -> i32,
    temp: unsafe extern "C" fn(Card, i32, *mut u32) -> i32,
    load: unsafe extern "C" fn(Card, *mut [u32; 2]) -> i32,
    clock: unsafe extern "C" fn(Card, i32, *mut u32) -> i32,
    memory: unsafe extern "C" fn(Card, *mut [u64; 3]) -> i32,
    power: unsafe extern "C" fn(Card, *mut u32) -> i32,
    fan: unsafe extern "C" fn(Card, *mut u32) -> i32,
    place: unsafe extern "C" fn(Card, *mut [u32; 17]) -> i32,
    /// Only in drivers from 2024 and newer.
    get_offset: Option<unsafe extern "C" fn(Card, *mut [i32; 6]) -> i32>,
    set_offset: Option<unsafe extern "C" fn(Card, *mut [i32; 6]) -> i32>,
}

fn load() -> Option<Nvml> {
    let file: Vec<u16> = "nvml.dll\0".encode_utf16().collect();
    // SAFETY: only Windows' own protected folder is searched. The types are those in NVIDIA's public header.
    unsafe {
        let dll = LoadLibraryExW(file.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if dll.is_null() {
            return None;
        }
        macro_rules! get {
            ($n:literal) => {
                std::mem::transmute(GetProcAddress(dll, concat!($n, "\0").as_ptr())?)
            };
        }
        let init: unsafe extern "C" fn() -> i32 = get!("nvmlInit_v2");
        let n = Nvml {
            count: get!("nvmlDeviceGetCount_v2"),
            card: get!("nvmlDeviceGetHandleByIndex_v2"),
            name: get!("nvmlDeviceGetName"),
            temp: get!("nvmlDeviceGetTemperature"),
            load: get!("nvmlDeviceGetUtilizationRates"),
            clock: get!("nvmlDeviceGetClockInfo"),
            memory: get!("nvmlDeviceGetMemoryInfo"),
            power: get!("nvmlDeviceGetPowerUsage"),
            fan: get!("nvmlDeviceGetFanSpeed"),
            place: get!("nvmlDeviceGetPciInfo_v3"),
            get_offset: GetProcAddress(dll, c"nvmlDeviceGetClockOffsets".as_ptr().cast()).map(|f| std::mem::transmute(f)),
            set_offset: GetProcAddress(dll, c"nvmlDeviceSetClockOffsets".as_ptr().cast()).map(|f| std::mem::transmute(f)),
        };
        (init() == 0).then_some(n)
    }
}

fn lib() -> Option<&'static Nvml> {
    static LIB: OnceLock<Option<Nvml>> = OnceLock::new();
    LIB.get_or_init(load).as_ref()
}

/// `None` when the PC has no NVIDIA driver.
pub fn read() -> Option<Vec<GpuReading>> {
    let n = lib()?;
    // SAFETY: every pointer is to a local of the type the library writes, and 0 means that it was written.
    unsafe {
        let mut count = 0;
        if (n.count)(&mut count) != 0 {
            return None;
        }
        let list = (0..count.min(16)).filter_map(|i| {
            let mut c: Card = null_mut();
            let mut name = [0 as c_char; 96];
            if (n.card)(i, &mut c) != 0 || (n.name)(c, name.as_mut_ptr(), 95) != 0 {
                return None;
            }
            let one = |f: &dyn Fn(*mut u32) -> i32| { let mut v = 0; (f(&mut v) == 0).then_some(v) };
            let mut load = [0u32; 2];
            let has_load = (n.load)(c, &mut load) == 0;
            let mut mem = [0u64; 3];
            let has_mem = (n.memory)(c, &mut mem) == 0;
            // 16 letters, then domain, bus and device, and more that is not used.
            let mut place = [0u32; 17];
            let has_place = (n.place)(c, &mut place) == 0;
            Some(GpuReading {
                name: CStr::from_ptr(name.as_ptr()).to_string_lossy().trim().to_string(),
                temp_c: one(&|v| (n.temp)(c, 0, v)).map(|t| t as f32),
                usage_pct: has_load.then_some(load[0] as f32),
                core_mhz: one(&|v| (n.clock)(c, 0, v)),
                mem_mhz: one(&|v| (n.clock)(c, 2, v)),
                vram_total_mb: has_mem.then_some((mem[0] / 1_048_576) as u32),
                vram_used_mb: has_mem.then_some((mem[2] / 1_048_576) as u32),
                power_w: one(&|v| (n.power)(c, v)).map(|mw| mw as f32 / 1000.0),
                fan_pct: one(&|v| (n.fan)(c, v)),
                fan_rpm: None,
                at: has_place.then_some((place[5], place[6])),
                ..Default::default()
            })
        });
        Some(list.collect())
    }
}

/// The clocks above or below normal, at full speed (P0). Kind 0 is the core and 2 the memory, which the driver counts twice.
pub struct Clocks;

/// Version, kind, state, offset, lowest and highest offset. The version holds the size in bytes.
fn question(kind: i32) -> [i32; 6] {
    [24 | 1 << 24, kind, 0, 0, 0, 0]
}

impl crate::gpu_clock::Driver for Clocks {
    fn cards(&self) -> Vec<crate::gpu_clock::Card> {
        use crate::gpu_clock::{Boost, Card as One};
        let Some(n) = lib() else { return Vec::new() };
        let (Some(get), Some(_)) = (n.get_offset, n.set_offset) else { return Vec::new() };
        // SAFETY: every pointer is to a local of the type the library writes, and 0 means that it was written.
        unsafe {
            let mut count = 0;
            if (n.count)(&mut count) != 0 {
                return Vec::new();
            }
            (0..count.min(16)).filter_map(|i| {
                let mut c: Card = null_mut();
                let mut name = [0 as c_char; 96];
                if (n.card)(i, &mut c) != 0 || (n.name)(c, name.as_mut_ptr(), 95) != 0 {
                    return None;
                }
                let (mut core, mut memory) = (question(0), question(2));
                if get(c, &mut core) != 0 || get(c, &mut memory) != 0 || core[5] <= 0 {
                    return None;
                }
                Some(One { index: i, name: CStr::from_ptr(name.as_ptr()).to_string_lossy().trim().to_string(), now: Boost { core: core[3], memory: memory[3] / 2 }, most: Boost { core: core[5], memory: memory[5] / 2 } })
            }).collect()
        }
    }

    fn set(&self, index: u32, b: crate::gpu_clock::Boost) -> Result<(), String> {
        let n = lib().ok_or("There is no NVIDIA driver here.")?;
        let (Some(get), Some(set)) = (n.get_offset, n.set_offset) else { return Err("This driver is too old to change the clocks.".into()) };
        // SAFETY: as above.
        unsafe {
            let mut c: Card = null_mut();
            if (n.card)(index, &mut c) != 0 {
                return Err("The card did not answer.".into());
            }
            for (kind, mhz) in [(0, b.core), (2, b.memory * 2)] {
                let mut q = question(kind);
                q[3] = mhz;
                let code = set(c, &mut q);
                if code != 0 {
                    return Err(match code {
                        3 => "This card does not let the driver change its clocks.".into(),
                        4 => "Astral must run as administrator for this.".into(),
                        _ => format!("The driver would not change the clocks (code {code})."),
                    });
                }
                // What it says it did is not always what it did.
                let mut now = question(kind);
                if get(c, &mut now) == 0 && (now[3] - mhz).abs() > 15 {
                    return Err(format!("The driver took {} MHz instead of {mhz}.", now[3]));
                }
            }
        }
        Ok(())
    }
}
