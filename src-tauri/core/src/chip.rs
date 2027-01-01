//! Sensors inside the processor and on the memory, read by Astral itself.
//!
//! Windows lets only drivers read these. Astral uses PawnIO: a signed, open driver that runs small signed modules, which
//! only allow certain registers. Astral installs it when the user presses the button, and here only ever reads.

/// The oldest PawnIO Astral uses. FACEIT refuses older ones and asks for the latest.
pub const OLDEST: [u32; 3] = [2, 2, 0];
pub const WINGET_ID: &str = "namazso.PawnIO";

use crate::sensors::CorePart;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    /// The whole processor: Intel calls it package, AMD Tctl.
    pub cpu_temp_c: Option<f32>,
    pub cpu_parts: Vec<CorePart>,
    pub cpu_watts: Option<f32>,
    pub ram_temp_c: Option<f32>,
    pub ram_timings: Option<String>,
}

/// "missing", "old" or "ready".
pub fn driver_state<R: crate::types::Registry>(r: &R) -> &'static str {
    use crate::types::{Hive, RawVal};
    let version = ["SOFTWARE", "SOFTWARE\\WOW6432Node"].iter().find_map(|root| match r.read(Hive::Hklm, &format!("{root}\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\PawnIO"), "DisplayVersion") {
        Ok(Some(RawVal::Str(v))) => Some(v),
        _ => None,
    });
    let Some(version) = version else { return "missing" };
    let n: Vec<u32> = version.split('.').map(|p| p.trim().parse().unwrap_or(0)).collect();
    if n.as_slice() < OLDEST.as_slice() { "old" } else { "ready" }
}

fn sane(c: f32) -> Option<f32> {
    (1.0..=125.0).contains(&c).then_some(c)
}

/// Intel: how far the package is below its limit, and the limit.
pub fn intel_temp(status: u64, target: u64) -> Option<f32> {
    let limit = (target >> 16) & 0xff;
    // A virtual PC answers 0 to everything. That is no answer, not a processor at its limit.
    if limit == 0 || status == 0 {
        return None;
    }
    sane(limit as f32 - ((status >> 16) & 0x7f) as f32)
}

/// One Intel core. Its register says itself whether the number is valid.
pub fn intel_core_temp(status: u64, target: u64) -> Option<f32> {
    if status & (1 << 31) == 0 { None } else { intel_temp(status, target) }
}

/// What to call the cores, in Windows' order. `class` is higher for faster cores, and the same for all when there is one kind.
pub fn core_names(classes: &[u8]) -> Vec<String> {
    let (low, high) = (classes.iter().min().copied().unwrap_or(0), classes.iter().max().copied().unwrap_or(0));
    let (mut fast, mut small) = (0, 0);
    classes
        .iter()
        .map(|c| {
            let n = if *c == high { &mut fast } else { &mut small };
            *n += 1;
            format!("{} {n}", if low == high { "Core" } else if *c == high { "P-core" } else { "E-core" })
        })
        .collect()
}

/// Where a Ryzen keeps the temperature of each chip with cores, and how many there can be. Ryzen tells no single cores this way.
pub fn ccd_place(family: u32, model: u32) -> Option<(u64, u64)> {
    Some(match (family, model) {
        (0x17, 0x30..=0x3f | 0x60..=0x6f | 0x70..=0x7f | 0xa0..=0xaf) => (0x59954, 8),
        (0x19, 0x00..=0x0f | 0x20..=0x2f | 0x50..=0x5f) => (0x59954, 8),
        (0x19, 0x10..=0x1f | 0xa0..=0xaf) => (0x59b00, 12),
        (0x19, 0x40..=0x4f) => (0x59b00, 8),
        (0x19, 0x60..=0x7f) => (0x59b08, 8),
        (0x1a, 0x00..=0x2f) => (0x599f0, 16),
        (0x1a, 0x40..=0x7f) => (0x59b08, 8),
        _ => return None,
    })
}

/// One such chip. Bit 11 says that it is there.
pub fn ccd_temp(reg: u64) -> Option<f32> {
    if reg & 0x800 == 0 { None } else { sane((reg & 0x7ff) as f32 * 0.125 - 49.0) }
}

/// AMD's processors before Ryzen.
pub fn old_amd_temp(reg: u64, family: u32, model: u32) -> Option<f32> {
    let (mut raw, kind) = ((reg >> 21) & 0x7ff, (reg >> 16) & 3);
    if family == 0x15 && (0x60..=0x7f).contains(&model) && kind != 0 {
        return None;
    }
    let low = family >= 0x15 && kind == 3;
    if low && family == 0x15 && model <= 0x0f {
        raw &= 0x7fc;
    }
    sane(raw as f32 * 0.125 - if low { 49.0 } else { 0.0 })
}

/// Ryzen: eighths of a degree at the top. Two bits say that the scale starts at -49. The first Ryzens add a number for their fans.
pub fn amd_temp(reg: u64, cpu: &str) -> Option<f32> {
    let mut c = ((reg >> 21) & 0x7ff) as f32 * 0.125;
    if reg & (1 << 19) != 0 || (reg >> 16) & 3 == 3 {
        c -= 49.0;
    }
    let extra = [("1600X", 20.0), ("1700X", 20.0), ("1800X", 20.0), ("2700X", 10.0), ("Threadripper 19", 27.0), ("Threadripper 29", 27.0)];
    sane(c - extra.iter().find(|(n, _)| cpu.contains(n)).map_or(0.0, |x| x.1))
}

/// The sensor in the hub of every DDR5 stick: quarters of a degree, signed, from bit 2.
pub fn ddr5_temp(word: u64) -> Option<f32> {
    let v = ((word >> 2) & 0x7ff) as i32;
    sane(if v & 0x400 != 0 { v - 0x800 } else { v } as f32 * 0.25)
}

/// The sensor some DDR4 sticks have: sixteenths of a degree with the bytes swapped.
pub fn ddr4_temp(word: u64) -> Option<f32> {
    let v = (word as u16).swap_bytes();
    let c = (v & 0x0fff) as f32 / 16.0;
    if v & 0x1000 != 0 { None } else { sane(c) }
}

/// The timings a Ryzen's memory controller runs with now: CL-tRCD-tRP-tRAS.
pub fn amd_timings(a: u64, b: u64) -> Option<String> {
    let (cl, ras, rcd, rp) = (a & 0x3f, (a >> 8) & 0x7f, (a >> 16) & 0x3f, (b >> 16) & 0x3f);
    ((8..=63).contains(&cl) && (8..=63).contains(&rcd) && (8..=63).contains(&rp) && ras >= 16).then(|| format!("{cl}-{rcd}-{rp}-{ras}"))
}

/// Power from two readings of an energy counter that starts over at 32 bits.
pub fn watts(before: u64, now: u64, unit: u64, seconds: f64) -> Option<f32> {
    let used = (now as u32).wrapping_sub(before as u32) as f64 / (1u64 << ((unit >> 8) & 0x1f)) as f64;
    let w = (used / seconds) as f32;
    (seconds > 0.05 && (0.1..=1000.0).contains(&w)).then_some(w)
}

#[cfg(windows)]
pub use os::*;

#[cfg(windows)]
mod os {
    use super::*;
    use std::ptr::{null, null_mut};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE, WAIT_ABANDONED, WAIT_OBJECT_0};
    use windows_sys::Win32::Security::{InitializeSecurityDescriptor, SetSecurityDescriptorDacl, SECURITY_ATTRIBUTES, SECURITY_DESCRIPTOR};
    use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
    use windows_sys::Win32::System::SystemInformation::{GetLogicalProcessorInformationEx, RelationProcessorCore, GROUP_AFFINITY};
    use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentThread, GetThreadGroupAffinity, OpenMutexW, ReleaseMutex, SetThreadGroupAffinity, WaitForSingleObject};
    use windows_sys::Win32::System::IO::DeviceIoControl;

    const LOAD: u32 = (41394 << 16) | (0x821 << 2);
    const EXECUTE: u32 = (41394 << 16) | (0x841 << 2);
    const READ_WRITE: u32 = 0xC000_0000;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    /// A handle that closes itself. Kept as a number so that it can live in a static.
    struct Handle(isize);
    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: this is the only owner.
            unsafe { CloseHandle(self.0 as HANDLE) };
        }
    }

    /// One signed module running in the driver.
    struct Module(Handle);
    impl Module {
        fn load(code: &[u8]) -> Option<Module> {
            // SAFETY: the path ends with 0, and the buffer is as long as said.
            unsafe {
                let h = CreateFileW(wide("\\\\?\\GLOBALROOT\\Device\\PawnIO").as_ptr(), READ_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, null_mut());
                if h == INVALID_HANDLE_VALUE || h.is_null() {
                    return None;
                }
                let m = Module(Handle(h as isize));
                let mut n = 0;
                (DeviceIoControl(h, LOAD, code.as_ptr().cast(), code.len() as u32, null_mut(), 0, &mut n, null_mut()) != 0).then_some(m)
            }
        }

        fn call<const O: usize>(&self, name: &str, input: &[u64]) -> Option<[u64; O]> {
            let mut buf = vec![0u8; 32 + input.len() * 8];
            buf[..name.len()].copy_from_slice(name.as_bytes());
            for (i, v) in input.iter().enumerate() {
                buf[32 + i * 8..40 + i * 8].copy_from_slice(&v.to_le_bytes());
            }
            let (mut out, mut n) = ([0u64; O], 0);
            // SAFETY: both buffers are as long as said, and outlive the call, which waits until it is done.
            let ok = unsafe { DeviceIoControl(self.0 .0 as HANDLE, EXECUTE, buf.as_ptr().cast(), buf.len() as u32, out.as_mut_ptr().cast(), (O * 8) as u32, &mut n, null_mut()) };
            (ok != 0 && n as usize == O * 8).then_some(out)
        }

        fn one(&self, name: &str, input: u64) -> Option<u64> {
            self.call::<1>(name, &[input]).map(|o| o[0])
        }

        /// Two bytes from a chip on the memory's bus. Only ever a read.
        fn word(&self, chip: u64, register: u64) -> Option<u64> {
            self.call::<5>("ioctl_smbus_xfer", &[chip, 1, register, 3, 0, 0, 0, 0, 0]).map(|o| o[0] & 0xffff)
        }
    }

    /// The names every monitoring program agrees on, so that two of them never talk to the same chip at once.
    struct Turn(Handle);
    impl Turn {
        fn new(name: &str) -> Option<Turn> {
            let name = wide(name);
            // SAFETY: the descriptor lives through the call. An empty list lets programs without administrator rights take turns too.
            unsafe {
                let mut h = OpenMutexW(0x0010_0000, 0, name.as_ptr());
                if h.is_null() {
                    let mut sd: SECURITY_DESCRIPTOR = std::mem::zeroed();
                    let p = &mut sd as *mut SECURITY_DESCRIPTOR;
                    InitializeSecurityDescriptor(p.cast(), 1);
                    SetSecurityDescriptorDacl(p.cast(), 1, null(), 0);
                    let sa = SECURITY_ATTRIBUTES { nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: p.cast(), bInheritHandle: 0 };
                    h = CreateMutexW(&sa, 0, name.as_ptr());
                }
                (!h.is_null()).then(|| Turn(Handle(h as isize)))
            }
        }

        /// `None` when another program keeps it too long. Then the old value stays.
        fn take<T>(&self, f: impl FnOnce() -> Option<T>) -> Option<T> {
            let h = self.0 .0 as HANDLE;
            // SAFETY: the handle is open, and is released on the same thread.
            unsafe {
                let r = WaitForSingleObject(h, 100);
                if r != WAIT_OBJECT_0 && r != WAIT_ABANDONED {
                    return None;
                }
                let out = f();
                ReleaseMutex(h);
                out
            }
        }
    }

    /// A core's first thread: which group of 64 and which bit, and the limit its temperature counts from.
    struct Core {
        group: u16,
        mask: usize,
        name: String,
        limit: Option<u64>,
    }

    enum Cpu {
        Intel(Vec<Core>),
        Amd { pci: Turn, name: String, family: u32, model: u32 },
        /// Before Ryzen.
        Old { pci: Turn, family: u32, model: u32 },
    }

    /// Every core with its first thread, in Windows' order.
    fn cores() -> Vec<Core> {
        let mut bytes = 0u32;
        // SAFETY: the first call only asks for the size. Then only whole entries inside the buffer are read.
        let buf = unsafe {
            GetLogicalProcessorInformationEx(RelationProcessorCore, null_mut(), &mut bytes);
            let mut buf = vec![0u64; bytes as usize / 8 + 1];
            if bytes == 0 || GetLogicalProcessorInformationEx(RelationProcessorCore, buf.as_mut_ptr().cast(), &mut bytes) == 0 {
                return Vec::new();
            }
            std::slice::from_raw_parts(buf.as_ptr().cast::<u8>(), bytes as usize).to_vec()
        };
        // Kind 4, size 4, flags 1, class 1, reserved 20, groups 2, then mask 8 and group 2.
        let (mut at, mut found) = (0, Vec::new());
        while let Some(e) = buf.get(at..at + 48) {
            let size = u32::from_le_bytes([e[4], e[5], e[6], e[7]]) as usize;
            let mask = u64::from_le_bytes(e[32..40].try_into().unwrap_or_default()) as usize;
            if mask != 0 {
                found.push((e[9], u16::from_le_bytes([e[40], e[41]]), mask & mask.wrapping_neg()));
            }
            if size < 48 {
                break;
            }
            at += size;
        }
        let names = core_names(&found.iter().map(|c| c.0).collect::<Vec<_>>());
        found.into_iter().zip(names).map(|((_, group, mask), name)| Core { group, mask, name, limit: None }).collect()
    }

    /// Runs `f` on each core in turn, and then lets the thread go where it was.
    fn on_each(cores: &mut [Core], mut f: impl FnMut(&mut Core) -> Option<f32>) -> Vec<CorePart> {
        let mut out = Vec::new();
        // SAFETY: both structures live through the calls, and the thread is this one.
        unsafe {
            let mut before: GROUP_AFFINITY = std::mem::zeroed();
            if GetThreadGroupAffinity(GetCurrentThread(), &mut before) == 0 {
                return out;
            }
            for c in cores {
                let here = GROUP_AFFINITY { Mask: c.mask, Group: c.group, Reserved: [0; 3] };
                if SetThreadGroupAffinity(GetCurrentThread(), &here, null_mut()) != 0 {
                    if let Some(temp_c) = f(c) {
                        out.push(CorePart { name: c.name.clone(), temp_c });
                    }
                }
            }
            SetThreadGroupAffinity(GetCurrentThread(), &before, null_mut());
        }
        out
    }

    enum Stick {
        Ddr5(u64),
        Ddr4(u64),
    }

    struct Probe {
        cpu: Cpu,
        module: Module,
        energy: Option<(u64, Instant)>,
        bus: Option<(Module, Turn, Vec<Stick>)>,
        ram: (Option<f32>, Option<Instant>),
        timings: Option<String>,
        tries: u32,
        misses: u32,
    }

    /// Whether AMD made the processor, its name, family and model.
    fn cpu_id() -> (bool, String, u32, u32) {
        #[cfg(target_arch = "x86_64")]
        {
            use std::arch::x86_64::__cpuid;
            #[allow(unused_unsafe)]
            // SAFETY: every 64-bit processor has this instruction and these pages.
            let (v, one, pages) = unsafe { (__cpuid(0), __cpuid(1).eax, [__cpuid(0x8000_0002), __cpuid(0x8000_0003), __cpuid(0x8000_0004)]) };
            let name: Vec<u8> = pages.iter().flat_map(|p| [p.eax, p.ebx, p.ecx, p.edx]).flat_map(u32::to_le_bytes).take_while(|b| *b != 0).collect();
            let (base, more) = ((one >> 8) & 0xf, (one >> 20) & 0xff);
            let family = if base == 0xf { base + more } else { base };
            (v.ebx == u32::from_le_bytes(*b"Auth"), String::from_utf8_lossy(&name).trim().to_string(), family, (one >> 4) & 0xf | (one >> 12) & 0xf0)
        }
        #[cfg(not(target_arch = "x86_64"))]
        (false, String::new(), 0, 0)
    }

    fn sticks(m: &Module) -> Vec<Stick> {
        // The hub on DDR5 says 0x5118 in its first two registers.
        let new: Vec<Stick> = (0x50..0x58).filter(|a| m.word(*a, 0) == Some(0x1851)).map(Stick::Ddr5).collect();
        if !new.is_empty() {
            return new;
        }
        // A DDR4 sensor keeps some bits at 0 and names its maker.
        (0x18..0x20)
            .filter(|a| {
                let (Some(able), Some(set), Some(maker)) = (m.word(*a, 0), m.word(*a, 1), m.word(*a, 6)) else { return false };
                let swap = |v: u64| (v as u16).swap_bytes();
                swap(able) & 0xff00 == 0 && swap(able) != 0 && swap(set) & 0xf800 == 0 && maker != 0 && maker != 0xffff && m.word(*a, 5).and_then(ddr4_temp).is_some()
            })
            .map(Stick::Ddr4)
            .collect()
    }

    impl Probe {
        fn open() -> Option<Probe> {
            let (amd, name, family, model) = cpu_id();
            let old = amd && family < 0x17;
            let module = Module::load(if old { include_bytes!("../pawnio/AMDFamily10.bin") } else if amd { include_bytes!("../pawnio/AMDFamily17.bin") } else { include_bytes!("../pawnio/IntelMSR.bin") })?;
            let cpu = if !amd {
                Cpu::Intel(cores())
            } else {
                let pci = Turn::new("Global\\Access_PCI")?;
                if old { Cpu::Old { pci, family, model } } else { Cpu::Amd { pci, name, family, model } }
            };
            let bus = Turn::new("Global\\Access_SMBUS.HTP.Method").and_then(|turn| {
                let m = Module::load(if amd { include_bytes!("../pawnio/SmbusPIIX4.bin") } else { include_bytes!("../pawnio/SmbusI801.bin") })?;
                let found = turn.take(|| Some(sticks(&m)))?;
                (!found.is_empty()).then_some((m, turn, found))
            });
            Some(Probe { cpu, module, energy: None, bus, ram: (None, None), timings: None, tries: 0, misses: 0 })
        }

        fn read(&mut self) -> Reading {
            let m = &self.module;
            let smn = |pci: &Turn, at: u64| pci.take(|| m.one("ioctl_read_smn", at));
            let (temp, parts, unit, energy) = match &mut self.cpu {
                Cpu::Intel(cores) => {
                    let parts = on_each(cores, |c| {
                        // Fast and small cores can have different limits. They do not change while the PC is on.
                        c.limit = c.limit.or_else(|| m.one("ioctl_read_msr", 0x1a2).filter(|t| t >> 16 & 0xff != 0));
                        intel_core_temp(m.one("ioctl_read_msr", 0x19c)?, c.limit?)
                    });
                    let whole = m.one("ioctl_read_msr", 0x1b1).zip(m.one("ioctl_read_msr", 0x1a2)).and_then(|(s, t)| intel_temp(s, t));
                    // Very old ones have no sensor for the whole. The hottest core is the same thing.
                    (whole.or_else(|| parts.iter().map(|p| p.temp_c).reduce(f32::max)), parts, 0x606, 0x611)
                }
                Cpu::Amd { pci, name, family, model } => {
                    let (at, count) = ccd_place(*family, *model).unwrap_or((0, 0));
                    let chips: Vec<f32> = (0..count).filter_map(|i| smn(pci, at + i * 4).and_then(ccd_temp)).collect();
                    let parts = chips.iter().enumerate().map(|(i, t)| CorePart { name: if chips.len() == 1 { "Core chip".into() } else { format!("Core chip {}", i + 1) }, temp_c: *t }).collect();
                    (smn(pci, 0x59800).and_then(|r| amd_temp(r, name)), parts, 0xc001_0299, 0xc001_029b)
                }
                Cpu::Old { pci, family, model } => {
                    let raw = pci.take(|| if *family == 0x15 && (0x60..=0x7f).contains(model) { m.one("ioctl_read_smu", 0xd820_0ca4) } else { m.call::<1>("ioctl_read_miscctl", &[0, 0xa4]).map(|o| o[0]) });
                    (raw.and_then(|r| old_amd_temp(r, *family, *model)), Vec::new(), 0, 0)
                }
            };
            let now = Instant::now();
            let used = if energy == 0 { None } else { m.one("ioctl_read_msr", energy) };
            let power = self.energy.zip(used).zip(m.one("ioctl_read_msr", unit)).and_then(|(((before, at), used), unit)| watts(before, used, unit, (now - at).as_secs_f64()));
            self.energy = used.map(|u| (u, now));
            if let (Cpu::Amd { pci, .. }, None, true) = (&self.cpu, &self.timings, self.tries < 5) {
                self.tries += 1;
                // One memory controller per channel. The first one in use tells.
                self.timings = (0..8u64).find_map(|ch| amd_timings(smn(pci, (ch << 20) | 0x50204)?, smn(pci, (ch << 20) | 0x50208)?));
            }
            // The bus is slow and shared with the lights, so the memory is asked every other second.
            if let Some((bus, turn, list)) = self.bus.as_ref().filter(|_| self.ram.1.is_none_or(|t| t.elapsed() > Duration::from_millis(1800))) {
                let hottest = turn.take(|| {
                    list.iter()
                        .filter_map(|s| match s {
                            Stick::Ddr5(a) => bus.word(*a, 0x31).and_then(ddr5_temp),
                            Stick::Ddr4(a) => bus.word(*a, 5).and_then(ddr4_temp),
                        })
                        .reduce(f32::max)
                });
                self.ram = (hottest.or(self.ram.0), Some(Instant::now()));
            }
            self.misses = if temp.is_some() { 0 } else { self.misses + 1 };
            Reading { cpu_temp_c: temp, cpu_parts: parts, cpu_watts: power, ram_temp_c: self.ram.0, ram_timings: self.timings.clone() }
        }
    }

    struct State {
        probe: Option<Probe>,
        /// Not tried again before this.
        next: Option<Instant>,
    }
    static STATE: Mutex<State> = Mutex::new(State { probe: None, next: None });

    /// Lets go of the driver for a while, so that it can be installed, updated or removed. 0 starts again at once.
    pub fn rest(seconds: u64) {
        let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
        s.probe = None;
        s.next = Some(Instant::now() + Duration::from_secs(seconds));
    }

    /// The hottest point of a GeForce RTX 50, which NVIDIA's own library keeps quiet about.
    pub fn blackwell_hot(bus: u32, device: u32) -> Option<f32> {
        /// The module, and when it may be tried again.
        static CARD: Mutex<(Option<(Module, Turn)>, Option<Instant>)> = Mutex::new((None, None));
        loaded()?; // the driver is there, and is not being installed or removed
        let mut c = CARD.lock().unwrap_or_else(|e| e.into_inner());
        if c.0.is_none() && c.1.is_none_or(|t| t.elapsed() > Duration::from_secs(30)) {
            c.1 = Some(Instant::now());
            c.0 = Module::load(include_bytes!("../pawnio/Nvidia.bin")).zip(Turn::new("Global\\Access_PCI"));
        }
        let (m, turn) = c.0.as_ref()?;
        let raw = turn.take(|| m.call::<6>("ioctl_read_thermal_registers", &[bus as u64, device as u64, 0]));
        if raw.is_none() {
            c.0 = None;
        }
        raw.and_then(|r| crate::gpu_heat::blackwell_hot(&r))
    }

    /// For the tests: whether the driver accepts the module for RTX 50 cards. It loads without such a card too.
    pub fn takes_nvidia_module() -> bool {
        Module::load(include_bytes!("../pawnio/Nvidia.bin")).is_some()
    }

    /// Whether the driver took Astral's module, and how many memory sticks have a sensor.
    pub fn loaded() -> Option<usize> {
        STATE.lock().unwrap_or_else(|e| e.into_inner()).probe.as_ref().map(|p| p.bus.as_ref().map_or(0, |b| b.2.len()))
    }

    /// `None` when the driver is not there.
    pub fn read() -> Option<Reading> {
        let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
        if s.probe.is_none() {
            if s.next.is_some_and(|n| Instant::now() < n) {
                return None;
            }
            s.probe = Probe::open();
            s.next = Some(Instant::now() + Duration::from_secs(5));
        }
        let r = s.probe.as_mut()?.read();
        // The driver was removed, or the PC slept: start over.
        if s.probe.as_ref().is_some_and(|p| p.misses > 20) {
            s.probe = None;
            s.next = Some(Instant::now() + Duration::from_secs(60));
        }
        Some(r)
    }

    /// Installs or updates the driver. winget checks the file and takes the newest, which is the one FACEIT asks for.
    pub fn install() -> Result<String, String> {
        rest(900);
        let done = crate::winget::each(&[(WINGET_ID.into(), "Sensor driver".into())], false);
        rest(0);
        done?;
        for _ in 0..10 {
            if read().is_some_and(|r| r.cpu_temp_c.is_some()) {
                return Ok("Temperatures are on.".into());
            }
            std::thread::sleep(Duration::from_secs(1));
            rest(0);
        }
        Ok("The sensor driver is installed. Restart the PC if the temperatures do not show up.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn processors_tell_their_temperature() {
        assert_eq!(intel_temp(0x8828_0000 & !0x8000_0000, 0x0064_0000), Some(60.0));
        assert_eq!((intel_temp(40 << 16, 0), intel_temp(0, 0), intel_temp(0, 100 << 16)), (None, None, None), "never made up");
        assert_eq!(amd_temp((488 << 21) | (3 << 16), ""), Some(12.0));
        assert_eq!(amd_temp(((62 + 49) * 8) << 21 | 1 << 19, "AMD Ryzen 7 7800X3D"), Some(62.0));
        assert_eq!(amd_temp((70 * 8) << 21, "AMD Ryzen 7 2700X Eight-Core"), Some(60.0));
        assert_eq!((amd_temp(0, ""), intel_temp(0, 0xff << 16)), (None, None));
    }

    #[test]
    fn every_core_is_read_and_named() {
        assert_eq!(intel_core_temp(1 << 31 | 43 << 16, 100 << 16), Some(57.0));
        assert_eq!((intel_core_temp(43 << 16, 100 << 16), intel_core_temp(0, 100 << 16)), (None, None), "not marked as valid");
        assert_eq!(core_names(&[1, 1, 0, 0, 0]), ["P-core 1", "P-core 2", "E-core 1", "E-core 2", "E-core 3"]);
        assert_eq!(core_names(&[0, 0]), ["Core 1", "Core 2"]);
        assert!(core_names(&[]).is_empty());
    }

    #[test]
    fn every_ryzen_chip_is_read() {
        assert_eq!(ccd_temp(0x800 | (62 + 49) * 8), Some(62.0));
        assert_eq!((ccd_temp((62 + 49) * 8), ccd_temp(0), ccd_temp(0xfff)), (None, None, None));
        for (family, model, at) in [(0x17, 0x71, Some(0x59954)), (0x19, 0x21, Some(0x59954)), (0x19, 0x61, Some(0x59b08)), (0x1a, 0x44, Some(0x59b08)), (0x1a, 0x08, Some(0x599f0)), (0x17, 0x08, None), (0x06, 0xb7, None)] {
            assert_eq!(ccd_place(family, model).map(|p| p.0), at, "{family:x} {model:x}");
        }
        assert_eq!(old_amd_temp(45 * 8 << 21, 0x10, 4), Some(45.0));
        assert_eq!(old_amd_temp((45 + 49) * 8 << 21 | 3 << 16, 0x15, 2), Some(45.0));
        assert_eq!((old_amd_temp(45 * 8 << 21 | 1 << 16, 0x15, 0x65), old_amd_temp(0, 0x10, 4)), (None, None));
    }

    #[test]
    fn memory_tells_its_temperature_and_timings() {
        assert_eq!(ddr5_temp(0x02d0), Some(45.0));
        assert_eq!((ddr5_temp(0x1ff0), ddr5_temp(0xffff), ddr5_temp(0)), (None, None, None));
        assert_eq!(ddr4_temp(0xa8c2), Some(42.5));
        assert_eq!(ddr4_temp(0xffff), None);
        assert_eq!(amd_timings(30 | 96 << 8 | 38 << 16 | 38 << 24, 134 | 38 << 16).as_deref(), Some("30-38-38-96"));
        assert_eq!((amd_timings(0, 0), amd_timings(0xffff_ffff, 0)), (None, None));
    }

    #[test]
    fn power_survives_a_counter_that_starts_over() {
        let unit = 16 << 8;
        assert_eq!(watts(0, 65536 * 88, unit, 1.0), Some(88.0));
        assert_eq!(watts(0xffff_0000, 65536 * 9, unit, 1.0), Some(10.0));
        assert_eq!((watts(5, 5, unit, 1.0), watts(0, 65536, unit, 0.0)), (None, None));
    }

    #[test]
    fn an_old_driver_is_told_apart() {
        use crate::{testutil::MemReg, types::{Hive, RawVal, Registry}};
        let mut r = MemReg::default();
        assert_eq!(driver_state(&r), "missing");
        for (v, s) in [("2.1.0.0", "old"), ("2.2.0.0", "ready"), ("2.2.0", "ready"), ("3.0", "ready"), ("", "old")] {
            r.write(Hive::Hklm, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\PawnIO", "DisplayVersion", &RawVal::Str(v.into())).unwrap();
            assert_eq!(driver_state(&r), s, "{v}");
        }
    }
}
