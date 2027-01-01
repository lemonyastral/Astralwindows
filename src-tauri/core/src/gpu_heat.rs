//! Hot spot and video memory temperature, which Windows itself does not tell. Each maker's own library, which comes with
//! the driver, is asked: NvAPI for GeForce, ADL for Radeon and IGCL for Arc. Everything here only reads.
//!
//! A number that cannot be right is left out. Cards are told apart by their place on the PCI bus.

use crate::sensors::GpuReading;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heat {
    /// Bus and device.
    pub at: (u32, u32),
    pub core: Option<f32>,
    pub hot: Option<f32>,
    pub memory: Option<f32>,
    pub watts: Option<f32>,
}

fn sane(c: f32) -> Option<f32> {
    (1.0..=125.0).contains(&c).then_some(c)
}

/// The hottest point is never clearly colder than the middle of the card.
pub fn hot_ok(hot: Option<f32>, core: Option<f32>) -> Option<f32> {
    hot.filter(|h| core.is_none_or(|c| *h >= c - 3.0))
}

/// GeForce RTX 50 and its workstation cards. NVIDIA took the hot spot out of its library there.
pub fn is_blackwell(name: &str) -> bool {
    let n = name.to_ascii_uppercase();
    n.contains("GEFORCE RTX 50") || n.contains("BLACKWELL")
}

/// NvAPI gives 32 numbers in parts of 256. Which one is what depends on the generation.
pub fn nvidia(name: &str, v: &[i32; 32]) -> (Option<f32>, Option<f32>) {
    let c = |i: usize| sane(v[i] as f32 / 256.0);
    if is_blackwell(name) {
        (None, c(2))
    } else if name.to_ascii_uppercase().contains("GEFORCE RTX 40") {
        (c(1), c(7))
    } else {
        (c(1), c(9))
    }
}

/// The six channels the driver module reads from an RTX 50. Bit 30 says that the number is real.
pub fn blackwell_hot(raw: &[u64; 6]) -> Option<f32> {
    raw.iter().filter(|r| *r & (1 << 30) != 0).filter_map(|r| sane((r & 0xffff) as f32 / 256.0)).reduce(f32::max)
}

/// ADL's list: pairs of "is there" and the number.
pub fn radeon(list: &[[i32; 2]]) -> Heat {
    let v = |i: usize| list.get(i).filter(|p| p[0] != 0).map(|p| p[1] as f32);
    let c = |i: usize| v(i).and_then(sane);
    let hot = [27, 50, 51].into_iter().filter_map(c).reduce(f32::max);
    Heat { at: (0, 0), core: c(8).or_else(|| c(28)), hot, memory: c(9), watts: v(73).or_else(|| v(23)).filter(|w| (1.0..=1500.0).contains(w)) }
}

/// One item of IGCL's telemetry: is there, unit, type, value. 24 bytes.
fn arc_item(b: &[u8], at: usize) -> Option<f32> {
    let n = |o: usize| b.get(at + o..at + o + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap_or_default()));
    // Unit 5 is degrees Celsius.
    if *b.get(at)? == 0 || n(4)? != 5 {
        return None;
    }
    let raw: [u8; 8] = b.get(at + 16..at + 24)?.try_into().ok()?;
    let v = match n(8)? {
        4 => i32::from_le_bytes(raw[..4].try_into().ok()?) as f32,
        5 => u32::from_le_bytes(raw[..4].try_into().ok()?) as f32,
        8 => f32::from_le_bytes(raw[..4].try_into().ok()?),
        9 => f64::from_le_bytes(raw) as f32,
        _ => return None,
    };
    sane(v)
}

/// Core and memory from IGCL's telemetry.
pub fn arc(b: &[u8]) -> (Option<f32>, Option<f32>) {
    (arc_item(b, 104), arc_item(b, 352))
}

/// Puts what the makers' libraries say on the right cards.
pub fn fill(gpus: &mut [GpuReading], heat: &[Heat]) {
    for h in heat {
        if let Some(g) = gpus.iter_mut().find(|g| g.at == Some(h.at)) {
            g.temp_c = g.temp_c.or(h.core);
            g.hot_c = g.hot_c.or(hot_ok(h.hot, g.temp_c));
            g.vram_temp_c = g.vram_temp_c.or(h.memory);
            g.power_w = g.power_w.or(h.watts);
        }
    }
}

#[cfg(windows)]
pub use os::read;

#[cfg(windows)]
mod os {
    use super::*;
    use std::ffi::c_void;
    use std::ptr::null_mut;
    use std::sync::{Mutex, OnceLock};
    use windows_sys::Win32::Foundation::HMODULE;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

    type Any = *mut c_void;

    /// Only Windows' own protected folder is searched.
    fn library(name: &str) -> Option<HMODULE> {
        let file: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // SAFETY: the name ends with 0.
        let dll = unsafe { LoadLibraryExW(file.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
        (!dll.is_null()).then_some(dll)
    }

    macro_rules! get {
        ($dll:expr, $n:literal) => {
            std::mem::transmute(GetProcAddress($dll, concat!($n, "\0").as_ptr())?)
        };
    }

    // ---------- NVIDIA ----------

    #[repr(C)]
    struct NvHeat {
        version: u32,
        mask: u32,
        reserved: [i32; 8],
        values: [i32; 32],
    }

    struct Nv {
        cards: unsafe extern "C" fn(*mut Any, *mut u32) -> i32,
        name: unsafe extern "C" fn(Any, *mut u8) -> i32,
        bus: unsafe extern "C" fn(Any, *mut u32) -> i32,
        slot: unsafe extern "C" fn(Any, *mut u32) -> i32,
        heat: unsafe extern "C" fn(Any, *mut NvHeat) -> i32,
    }

    fn nv_load() -> Option<Nv> {
        let dll = library("nvapi64.dll")?;
        // SAFETY: NvAPI gives out its functions by number. The types are the ones NVIDIA and open monitoring programs use.
        unsafe {
            let ask: unsafe extern "C" fn(u32) -> Any = get!(dll, "nvapi_QueryInterface");
            let f = |id: u32| { let p = ask(id); (!p.is_null()).then_some(p) };
            let init: unsafe extern "C" fn() -> i32 = std::mem::transmute(f(0x0150_E828)?);
            let n = Nv {
                cards: std::mem::transmute::<Any, unsafe extern "C" fn(*mut Any, *mut u32) -> i32>(f(0xE5AC_921F)?),
                name: std::mem::transmute::<Any, unsafe extern "C" fn(Any, *mut u8) -> i32>(f(0xCEEE_8E9F)?),
                bus: std::mem::transmute::<Any, unsafe extern "C" fn(Any, *mut u32) -> i32>(f(0x1BE0_B8E5)?),
                slot: std::mem::transmute::<Any, unsafe extern "C" fn(Any, *mut u32) -> i32>(f(0x2A0A_350F)?),
                heat: std::mem::transmute::<Any, unsafe extern "C" fn(Any, *mut NvHeat) -> i32>(f(0x65FE_3AAD)?),
            };
            (init() == 0).then_some(n)
        }
    }

    fn nv_ask(n: &Nv, card: Any, mask: u32) -> Option<[i32; 32]> {
        let mut h = NvHeat { version: std::mem::size_of::<NvHeat>() as u32 | 2 << 16, mask, reserved: [0; 8], values: [0; 32] };
        // SAFETY: the structure carries its own size and version, and NvAPI refuses one it does not know.
        (unsafe { (n.heat)(card, &mut h) } == 0).then_some(h.values)
    }

    fn nv_read() -> Vec<Heat> {
        static LIB: OnceLock<Option<Nv>> = OnceLock::new();
        /// Which sensors each card has, by its place. Found once.
        static MASKS: Mutex<Vec<((u32, u32), u32)>> = Mutex::new(Vec::new());
        let Some(n) = LIB.get_or_init(nv_load).as_ref() else { return Vec::new() };
        let (mut cards, mut count) = ([null_mut(); 64], 0u32);
        // SAFETY: NvAPI writes at most 64 cards, and names of at most 64 bytes.
        unsafe {
            if (n.cards)(cards.as_mut_ptr(), &mut count) != 0 {
                return Vec::new();
            }
            let mut masks = MASKS.lock().unwrap_or_else(|e| e.into_inner());
            cards.iter().take(count.min(64) as usize).filter_map(|c| {
                let (mut name, mut bus, mut slot) = ([0u8; 64], 0, 0);
                if (n.name)(*c, name.as_mut_ptr()) != 0 || (n.bus)(*c, &mut bus) != 0 || (n.slot)(*c, &mut slot) != 0 {
                    return None;
                }
                let name = String::from_utf8_lossy(&name).split('\0').next().unwrap_or("").to_string();
                let at = (bus, slot);
                let mask = masks.iter().find(|m| m.0 == at).map(|m| m.1).unwrap_or_else(|| {
                    // The card refuses a sensor it does not have, so the first refusal ends the list.
                    let has = (0..32).take_while(|b| nv_ask(n, *c, 1 << b).is_some()).count() as u32;
                    let mask = if has == 32 { u32::MAX } else { (1 << has) - 1 };
                    masks.push((at, mask));
                    mask
                });
                let (mut hot, memory) = if mask == 0 { (None, None) } else { nv_ask(n, *c, mask).map_or((None, None), |v| nvidia(&name, &v)) };
                if hot.is_none() && is_blackwell(&name) {
                    hot = crate::chip::blackwell_hot(bus, slot);
                }
                Some(Heat { at, hot, memory, ..Default::default() })
            }).collect()
        }
    }

    // ---------- AMD ----------

    const NAME: usize = 256;
    /// As in AMD's public header.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct AdlCard {
        size: i32,
        index: i32,
        udid: [u8; NAME],
        bus: i32,
        device: i32,
        function: i32,
        vendor: i32,
        name: [u8; NAME],
        display: [u8; NAME],
        present: i32,
        exist: i32,
        driver: [u8; NAME],
        driver_more: [u8; NAME],
        pnp: [u8; NAME],
        os_display: i32,
    }

    #[repr(C)]
    struct AdlLog {
        size: i32,
        list: [[i32; 2]; 256],
    }

    struct Adl {
        context: usize,
        count: unsafe extern "C" fn(Any, *mut i32) -> i32,
        cards: unsafe extern "C" fn(Any, *mut AdlCard, i32) -> i32,
        log: Option<unsafe extern "C" fn(Any, i32, *mut AdlLog) -> i32>,
        /// Cards before RX 5000.
        old: Option<unsafe extern "C" fn(Any, i32, i32, *mut i32) -> i32>,
    }

    /// ADL asks the program for memory. It is never given back, and ADL asks only while it starts.
    unsafe extern "C" fn memory(size: i32) -> Any {
        let Ok(l) = std::alloc::Layout::from_size_align(size.max(1) as usize, 16) else { return null_mut() };
        std::alloc::alloc_zeroed(l).cast()
    }

    fn adl_load() -> Option<Adl> {
        let dll = library("atiadlxx.dll")?;
        // SAFETY: the types are those in AMD's public header.
        unsafe {
            let create: unsafe extern "C" fn(unsafe extern "C" fn(i32) -> Any, i32, *mut Any) -> i32 = get!(dll, "ADL2_Main_Control_Create");
            let mut context = null_mut();
            let a = Adl {
                context: 0,
                count: get!(dll, "ADL2_Adapter_NumberOfAdapters_Get"),
                cards: get!(dll, "ADL2_Adapter_AdapterInfo_Get"),
                log: GetProcAddress(dll, c"ADL2_New_QueryPMLogData_Get".as_ptr().cast()).map(|f| std::mem::transmute(f)),
                old: GetProcAddress(dll, c"ADL2_OverdriveN_Temperature_Get".as_ptr().cast()).map(|f| std::mem::transmute(f)),
            };
            (create(memory, 1, &mut context) == 0).then(|| Adl { context: context as usize, ..a })
        }
    }

    fn adl_read() -> Vec<Heat> {
        static LIB: OnceLock<Option<Adl>> = OnceLock::new();
        /// Index and place of every card. Found once, because asking is slow.
        static CARDS: Mutex<Option<Vec<(i32, (u32, u32))>>> = Mutex::new(None);
        let Some(a) = LIB.get_or_init(adl_load).as_ref() else { return Vec::new() };
        let context = a.context as Any;
        let mut cards = CARDS.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: every buffer is as long as said and outlives the call.
        unsafe {
            let list = cards.get_or_insert_with(|| {
                let mut count = 0;
                if (a.count)(context, &mut count) != 0 || !(1..=250).contains(&count) {
                    return Vec::new();
                }
                let mut buf: Vec<AdlCard> = vec![std::mem::zeroed(); count as usize];
                if (a.cards)(context, buf.as_mut_ptr(), (buf.len() * std::mem::size_of::<AdlCard>()) as i32) != 0 {
                    return Vec::new();
                }
                // One card has an entry for every connector.
                let mut out: Vec<(i32, (u32, u32))> = Vec::new();
                for c in buf.iter().filter(|c| c.present != 0 && c.bus >= 0 && c.device >= 0) {
                    let at = (c.bus as u32, c.device as u32);
                    if !out.iter().any(|o| o.1 == at) {
                        out.push((c.index, at));
                    }
                }
                out
            });
            list.iter().map(|&(index, at)| {
                let mut h = Heat::default();
                if let Some(f) = a.log {
                    let mut l = AdlLog { size: std::mem::size_of::<AdlLog>() as i32, list: [[0; 2]; 256] };
                    if f(context, index, &mut l) == 0 {
                        h = radeon(&l.list);
                    }
                }
                if let (Some(f), None) = (a.old, h.hot) {
                    let ask = |kind: i32| { let mut t = 0; (f(context, index, kind, &mut t) == 0).then_some(t as f32).and_then(|t| sane(if t >= 1000.0 { t / 1000.0 } else { t })) };
                    h.hot = ask(7);
                    h.memory = h.memory.or_else(|| ask(2));
                }
                Heat { at, ..h }
            }).collect()
        }
    }

    // ---------- Intel ----------

    #[repr(C, align(8))]
    struct Bytes([u8; 1024]);
    impl Bytes {
        fn new(size: u32, version: u8) -> Bytes {
            let mut b = Bytes([0; 1024]);
            b.0[..4].copy_from_slice(&size.to_le_bytes());
            b.0[4] = version;
            b
        }
    }

    struct Igcl {
        cards: Vec<(usize, (u32, u32))>,
        heat: unsafe extern "C" fn(Any, *mut Bytes) -> i32,
    }

    fn igcl_load() -> Option<Igcl> {
        let dll = library("ControlLib.dll")?;
        // SAFETY: sizes and places are those in Intel's public header. Every buffer is at least as big as it says.
        unsafe {
            let init: unsafe extern "C" fn(*mut Bytes, *mut Any) -> i32 = get!(dll, "ctlInit");
            let list: unsafe extern "C" fn(Any, *mut u32, *mut Any) -> i32 = get!(dll, "ctlEnumerateDevices");
            let about: unsafe extern "C" fn(Any, *mut Bytes) -> i32 = get!(dll, "ctlGetDeviceProperties");
            let mut args = Bytes::new(36, 0);
            args.0[8..12].copy_from_slice(&(1u32 << 16 | 1).to_le_bytes());
            args.0[12] = 1; // readings need this
            let mut api = null_mut();
            if init(&mut args, &mut api) != 0 {
                return None;
            }
            let (mut count, mut cards) = (0u32, [null_mut(); 16]);
            if list(api, &mut count, null_mut()) != 0 || count == 0 {
                return None;
            }
            count = count.min(16);
            if list(api, &mut count, cards.as_mut_ptr()) != 0 {
                return None;
            }
            let cards = cards.iter().take(count.min(16) as usize).filter_map(|c| {
                let mut luid = [0u64; 2];
                let mut p = Bytes::new(320, 2);
                p.0[8..16].copy_from_slice(&(luid.as_mut_ptr() as usize as u64).to_le_bytes());
                p.0[16] = 8;
                (about(*c, &mut p) == 0).then_some((*c as usize, (p.0[200] as u32, p.0[201] as u32)))
            }).collect();
            Some(Igcl { cards, heat: get!(dll, "ctlPowerTelemetryGet") })
        }
    }

    fn igcl_read() -> Vec<Heat> {
        static LIB: OnceLock<Option<Igcl>> = OnceLock::new();
        let Some(l) = LIB.get_or_init(igcl_load).as_ref() else { return Vec::new() };
        l.cards.iter().filter_map(|&(card, at)| {
            let mut b = Bytes::new(1024, 1);
            // SAFETY: the buffer is as big as it says.
            if unsafe { (l.heat)(card as Any, &mut b) } != 0 {
                return None;
            }
            let (core, memory) = arc(&b.0);
            Some(Heat { at, core, memory, ..Default::default() })
        }).collect()
    }

    /// Only asks the makers whose cards are in the PC.
    pub fn read(gpus: &[GpuReading]) -> Vec<Heat> {
        let has = |words: &[&str]| gpus.iter().any(|g| words.iter().any(|w| g.name.to_ascii_lowercase().contains(w)));
        let mut out = Vec::new();
        if has(&["nvidia", "geforce"]) {
            out.extend(nv_read());
        }
        if has(&["radeon", "amd "]) {
            out.extend(adl_read());
        }
        if has(&["intel"]) {
            out.extend(igcl_read());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_generation_of_geforce_is_read_right() {
        let mut v = [0i32; 32];
        (v[0], v[1], v[2], v[7], v[9]) = (51 * 256, 62 * 256 + 128, 70 * 256, 76 * 256, 84 * 256);
        assert_eq!(nvidia("NVIDIA GeForce RTX 4080 SUPER", &v), (Some(62.5), Some(76.0)));
        assert_eq!(nvidia("NVIDIA GeForce RTX 3080", &v), (Some(62.5), Some(84.0)));
        assert_eq!(nvidia("NVIDIA GeForce RTX 5070 Ti", &v), (None, Some(70.0)), "NVIDIA hides the hot spot there");
        assert_eq!(nvidia("NVIDIA GeForce GTX 1660", &[0; 32]), (None, None));
        assert_eq!(nvidia("x", &[255 * 256; 32]), (None, None), "255 means that there is none");
        assert!(is_blackwell("NVIDIA GeForce RTX 5060 Laptop GPU") && !is_blackwell("NVIDIA RTX 5000 Ada Generation"));
        assert_eq!(blackwell_hot(&[1 << 30 | 61 * 256, 99 * 256, 1 << 30 | 66 * 256, 0, 0, 1 << 30 | 250 * 256]), Some(66.0));
        assert_eq!(blackwell_hot(&[0; 6]), None);
    }

    #[test]
    fn radeon_and_arc_are_read_right() {
        let mut l = vec![[0, 0]; 256];
        (l[8], l[9], l[27], l[23]) = ([1, 55], [1, 78], [1, 71], [1, 180]);
        assert_eq!(radeon(&l), Heat { at: (0, 0), core: Some(55.0), hot: Some(71.0), memory: Some(78.0), watts: Some(180.0) });
        l[27] = [0, 71];
        assert_eq!(radeon(&l).hot, None);
        assert_eq!(radeon(&[]), Heat::default());

        let mut b = vec![0u8; 1024];
        let mut put = |at: usize, unit: u32, kind: u32, v: f64| {
            b[at] = 1;
            b[at + 4..at + 8].copy_from_slice(&unit.to_le_bytes());
            b[at + 8..at + 12].copy_from_slice(&kind.to_le_bytes());
            b[at + 16..at + 24].copy_from_slice(&if kind == 9 { v.to_le_bytes() } else { let mut r = [0; 8]; r[..4].copy_from_slice(&(v as f32).to_le_bytes()); r });
        };
        put(104, 5, 9, 58.0);
        put(352, 5, 8, 64.0);
        assert_eq!(arc(&b), (Some(58.0), Some(64.0)));
        b[108] = 0; // another unit
        assert_eq!(arc(&b).0, None);
        assert_eq!(arc(&[]), (None, None));
    }

    #[test]
    fn a_reading_lands_on_the_right_card() {
        let g = |bus, t| GpuReading { name: "Same".into(), at: Some((bus, 0)), temp_c: t, ..Default::default() };
        let mut list = vec![g(1, Some(50.0)), g(5, Some(70.0)), g(9, None)];
        fill(&mut list, &[Heat { at: (5, 0), hot: Some(82.0), ..Default::default() }, Heat { at: (1, 0), hot: Some(20.0), ..Default::default() }, Heat { at: (9, 0), core: Some(44.0), ..Default::default() }, Heat { at: (7, 0), hot: Some(99.0), ..Default::default() }]);
        assert_eq!(list.iter().map(|g| (g.temp_c, g.hot_c)).collect::<Vec<_>>(), [(Some(50.0), None), (Some(70.0), Some(82.0)), (Some(44.0), None)]);
    }
}
