//! Live readings straight from Windows: the processor's real speed, and temperature, speed, load and memory of every
//! graphics card. The same sources as Task Manager uses. No driver of our own, so nothing for anti-cheat to react to.

use crate::sensors::{engine_load, luid_of, GpuReading};
use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use windows_sys::Wdk::Graphics::Direct3D as d3d;
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::Memory::{MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, VirtualQuery, FILE_MAP_READ, MEMORY_BASIC_INFORMATION};
use windows_sys::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhGetFormattedCounterValue, PdhOpenQueryW, PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE,
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

// ---------- Windows' counters ----------

/// Values above 100 % are real: a processor that boosts runs faster than its base speed.
const NO_CAP: u32 = 0x8000;

/// Kept open between readings, because most counters measure since the last time. Handles are stored as numbers.
struct Counters {
    query: usize,
    boost: usize,
    base: usize,
    engines: usize,
    vram: usize,
}

static COUNTERS: Mutex<Option<Counters>> = Mutex::new(None);

impl Counters {
    fn open() -> Option<Counters> {
        // SAFETY: every pointer is to a local or a text that ends with 0, and lives through the call.
        unsafe {
            let mut query = null_mut();
            if PdhOpenQueryW(null(), 0, &mut query) != 0 {
                return None;
            }
            // English names work in every language of Windows. One that this PC lacks stays 0.
            let add = |path: &str| {
                let mut c = null_mut();
                if PdhAddEnglishCounterW(query, wide(path).as_ptr(), 0, &mut c) == 0 { c as usize } else { 0 }
            };
            let c = Counters {
                query: query as usize,
                boost: add("\\Processor Information(_Total)\\% Processor Performance"),
                base: add("\\Processor Information(_Total)\\Processor Frequency"),
                engines: add("\\GPU Engine(*)\\Utilization Percentage"),
                vram: add("\\GPU Adapter Memory(*)\\Dedicated Usage"),
            };
            if PdhCollectQueryData(query) != 0 {
                PdhCloseQuery(query);
                return None;
            }
            Some(c)
        }
    }

    fn one(&self, counter: usize) -> Option<f64> {
        if counter == 0 {
            return None;
        }
        // SAFETY: the counter belongs to the open query, and a status of 0 means that `doubleValue` was written.
        unsafe {
            let mut v: PDH_FMT_COUNTERVALUE = zeroed();
            let r = PdhGetFormattedCounterValue(counter as _, PDH_FMT_DOUBLE | NO_CAP, null_mut(), &mut v);
            (r == 0 && v.CStatus <= 1).then(|| v.Anonymous.doubleValue)
        }
    }

    fn many(&self, counter: usize) -> Vec<(String, f64)> {
        if counter == 0 {
            return Vec::new();
        }
        let (mut bytes, mut count) = (0u32, 0u32);
        // SAFETY: the first call only asks for the size. The buffer is made of whole items, so it is aligned and at least that big.
        unsafe {
            PdhGetFormattedCounterArrayW(counter as _, PDH_FMT_DOUBLE, &mut bytes, &mut count, null_mut());
            if bytes == 0 {
                return Vec::new();
            }
            let mut buf: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> = vec![zeroed(); bytes as usize / size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>() + 1];
            if PdhGetFormattedCounterArrayW(counter as _, PDH_FMT_DOUBLE, &mut bytes, &mut count, buf.as_mut_ptr()) != 0 {
                return Vec::new();
            }
            buf.iter()
                .take(count as usize)
                .filter(|i| i.FmtValue.CStatus <= 1 && !i.szName.is_null())
                .map(|i| {
                    let len = (0..1024).take_while(|&n| *i.szName.add(n) != 0).count();
                    (String::from_utf16_lossy(std::slice::from_raw_parts(i.szName, len)), i.FmtValue.Anonymous.doubleValue)
                })
                .collect()
        }
    }
}

#[derive(Default)]
struct Counted {
    cpu_mhz: Option<u32>,
    load: HashMap<(u32, u32), f32>,
    vram: HashMap<(u32, u32), f64>,
}

fn count() -> Counted {
    let mut lock = COUNTERS.lock().unwrap_or_else(|e| e.into_inner());
    if lock.is_none() {
        *lock = Counters::open();
        // A load needs two readings with some time between.
        std::thread::sleep(std::time::Duration::from_millis(400));
    }
    let Some(c) = lock.as_ref() else { return Counted::default() };
    // SAFETY: the query stays open for as long as the program runs.
    if unsafe { PdhCollectQueryData(c.query as _) } != 0 {
        return Counted::default();
    }
    let cpu_mhz = c.one(c.base).zip(c.one(c.boost)).map(|(base, boost)| (base * boost / 100.0) as u32).filter(|m| (100..=10_000).contains(m));
    let mut vram = HashMap::new();
    for (name, bytes) in c.many(c.vram) {
        if let Some(id) = luid_of(&name) {
            *vram.entry(id).or_insert(0.0) += bytes;
        }
    }
    Counted { cpu_mhz, load: engine_load(&c.many(c.engines)), vram }
}

// ---------- graphics cards ----------

/// As Windows' own header has it today. Older ones lack the last field, so a smaller size is tried too.
#[repr(C)]
struct NodePerf {
    old: d3d::D3DKMT_NODE_PERFDATA,
    reserved: u64,
}

/// Asks the kernel's graphics part one question about a card. `false` when this card or driver does not answer.
fn ask<T>(adapter: u32, what: i32, data: &mut T, size: usize) -> bool {
    debug_assert!(size <= size_of::<T>());
    let mut q = d3d::D3DKMT_QUERYADAPTERINFO { hAdapter: adapter, Type: what, pPrivateDriverData: data as *mut T as *mut c_void, PrivateDriverDataSize: size as u32 };
    // SAFETY: `data` is at least `size` bytes and outlives the call.
    unsafe { d3d::D3DKMTQueryAdapterInfo(&mut q) >= 0 }
}

fn mhz(hz: u64) -> Option<u32> {
    Some((hz / 1_000_000) as u32).filter(|m| (1..=40_000).contains(m))
}

fn card(info: &d3d::D3DKMT_ADAPTERINFO, counted: &Counted) -> Option<GpuReading> {
    let a = info.hAdapter;
    // Bit 0: can draw. Bit 2: made of software, such as Microsoft's Basic Render Driver.
    let mut kind = 0u32;
    if !ask(a, d3d::KMTQAITYPE_ADAPTERTYPE, &mut kind, 4) || kind & 1 == 0 || kind & 4 != 0 {
        return None;
    }
    let mut reg = d3d::D3DKMT_ADAPTERREGISTRYINFO::default();
    if !ask(a, d3d::KMTQAITYPE_ADAPTERREGISTRYINFO, &mut reg, size_of::<d3d::D3DKMT_ADAPTERREGISTRYINFO>()) {
        return None;
    }
    let name = String::from_utf16_lossy(&reg.AdapterString).split('\0').next().unwrap_or("").trim().to_string();
    if name.is_empty() {
        return None;
    }
    let mut perf = d3d::D3DKMT_ADAPTER_PERFDATA::default();
    let has_perf = ask(a, d3d::KMTQAITYPE_ADAPTERPERFDATA, &mut perf, size_of::<d3d::D3DKMT_ADAPTER_PERFDATA>());
    // SAFETY: plain numbers, for which 0 is fine.
    let mut node: NodePerf = unsafe { zeroed() };
    let has_node = [size_of::<NodePerf>(), size_of::<d3d::D3DKMT_NODE_PERFDATA>()].into_iter().any(|s| ask(a, d3d::KMTQAITYPE_NODEPERFDATA, &mut node, s));
    let mut mem = d3d::D3DKMT_SEGMENTSIZEINFO::default();
    let has_mem = ask(a, d3d::KMTQAITYPE_GETSEGMENTSIZE, &mut mem, size_of::<d3d::D3DKMT_SEGMENTSIZEINFO>());
    let mut place = d3d::D3DKMT_ADAPTERADDRESS::default();
    let has_place = ask(a, d3d::KMTQAITYPE_ADAPTERADDRESS, &mut place, size_of::<d3d::D3DKMT_ADAPTERADDRESS>());
    let id = (info.AdapterLuid.HighPart as u32, info.AdapterLuid.LowPart);
    Some(GpuReading {
        name,
        // Tenths of a degree. Drivers that do not know say 0.
        temp_c: has_perf.then_some(perf.Temperature as f32 / 10.0).filter(|c| (1.0..=125.0).contains(c)),
        usage_pct: counted.load.get(&id).copied(),
        core_mhz: if has_node { mhz(node.old.Frequency).filter(|m| *m <= 10_000) } else { None },
        mem_mhz: if has_perf { mhz(perf.MemoryFrequency) } else { None },
        vram_used_mb: counted.vram.get(&id).map(|b| (b / 1_048_576.0) as u32),
        vram_total_mb: has_mem.then_some((mem.DedicatedVideoMemorySize / 1_048_576) as u32).filter(|m| *m > 0),
        power_w: None,
        fan_pct: None,
        fan_rpm: has_perf.then_some(perf.FanRPM).filter(|r| (1..=20_000).contains(r)),
        at: has_place.then_some((place.BusNumber, place.DeviceNumber)),
        ..Default::default()
    })
}

fn cards(counted: &Counted) -> Vec<GpuReading> {
    let mut list = d3d::D3DKMT_ENUMADAPTERS2::default();
    // SAFETY: without a buffer the call only counts. Then the buffer has room for that many, and some that may come in between.
    let found = unsafe {
        if d3d::D3DKMTEnumAdapters2(&mut list) < 0 || list.NumAdapters == 0 {
            return Vec::new();
        }
        let mut buf = vec![d3d::D3DKMT_ADAPTERINFO::default(); list.NumAdapters as usize + 8];
        list.NumAdapters = buf.len() as u32;
        list.pAdapters = buf.as_mut_ptr();
        if d3d::D3DKMTEnumAdapters2(&mut list) < 0 {
            return Vec::new();
        }
        buf.truncate(list.NumAdapters as usize);
        buf
    };
    let mut out = Vec::new();
    for info in &found {
        out.extend(card(info, counted));
        // SAFETY: the handle came from the call above and is not used again.
        unsafe { d3d::D3DKMTCloseAdapter(&d3d::D3DKMT_CLOSEADAPTER { hAdapter: info.hAdapter }) };
    }
    // The card games use has the most memory of its own.
    out.sort_by_key(|g| std::cmp::Reverse(g.vram_total_mb.unwrap_or(0)));
    out
}

/// The processor's speed right now, and every graphics card.
pub fn read() -> (Option<u32>, Vec<GpuReading>) {
    let counted = count();
    (counted.cpu_mhz, cards(&counted))
}

// ---------- what other programs share ----------

/// A copy of memory that another program shares under this name. Read only.
pub fn shared_memory(name: &str) -> Option<Vec<u8>> {
    // SAFETY: Windows tells how much of the view is there, and no more than that is copied. The view is closed on every path.
    unsafe {
        let h = OpenFileMappingW(FILE_MAP_READ, 0, wide(name).as_ptr());
        if h.is_null() {
            return None;
        }
        let view = MapViewOfFile(h, FILE_MAP_READ, 0, 0, 0);
        let mut out = None;
        if !view.Value.is_null() {
            let mut info: MEMORY_BASIC_INFORMATION = zeroed();
            if VirtualQuery(view.Value, &mut info, size_of::<MEMORY_BASIC_INFORMATION>()) != 0 {
                let mut copy = vec![0u8; info.RegionSize.min(8 * 1024 * 1024)];
                std::ptr::copy_nonoverlapping(view.Value as *const u8, copy.as_mut_ptr(), copy.len());
                out = Some(copy);
            }
            UnmapViewOfFile(view);
        }
        CloseHandle(h);
        out
    }
}
