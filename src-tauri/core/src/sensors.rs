//! Hardware readings: temperatures, GPU load, clock speeds, and static hardware facts.
//!
//! Everything goes through the [`Shell`] trait and plain-text parsers, so the parsing is tested on any OS.
//! A reading that Windows cannot give is `None`, never a made-up number.

use crate::types::Shell;
use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct GpuReading {
    pub name: String,
    pub temp_c: Option<f32>,
    pub usage_pct: Option<f32>,
    pub core_mhz: Option<u32>,
    pub mem_mhz: Option<u32>,
    pub vram_used_mb: Option<u32>,
    pub vram_total_mb: Option<u32>,
    pub power_w: Option<f32>,
    pub fan_pct: Option<u32>,
    pub fan_rpm: Option<u32>,
    /// The hottest point on the chip.
    pub hot_c: Option<f32>,
    pub vram_temp_c: Option<f32>,
    /// Bus and device on the PCI bus.
    #[serde(skip)]
    pub at: Option<(u32, u32)>,
}

/// One temperature inside the processor: a core, or a chip with cores on a Ryzen.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CorePart {
    pub name: String,
    pub temp_c: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct CpuStatic {
    pub name: String,
    pub cores: u32,
    pub threads: u32,
    pub max_mhz: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct RamStatic {
    /// For example "DDR5". Empty when Windows does not say.
    pub kind: String,
    /// Speed the memory actually runs at, in MT/s.
    pub speed_mts: Option<u32>,
    /// Speed the sticks are sold as, read from their part numbers. `None` when any stick does not tell.
    pub rated_mts: Option<u32>,
    /// First timing the sticks are sold with, such as 30 for CL30. `None` when they differ or do not tell.
    pub rated_cl: Option<u32>,
    pub modules: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct HardwareInfo {
    pub cpu: CpuStatic,
    pub ram: RamStatic,
    pub gpus: Vec<String>,
    /// Whether Memory Integrity runs right now, not just what the setting says.
    pub memory_integrity: Option<bool>,
    /// A Ryzen 9 where only one of the two chips has the extra cache. Games must land on that one.
    pub two_die_x3d: bool,
    /// A Ryzen without the Windows update from August 2024 that made it faster in games.
    pub slow_windows: bool,
    /// Name of an NVIDIA card that supports Resizable BAR but runs without it.
    pub small_bar: Option<String>,
}

/// Windows 11 24H2, and older versions with KB5041587, predict branches better on Ryzen 5000 and newer.
pub fn misses_ryzen_update(cpu: &str, build: u32, revision: u32) -> bool {
    let model = cpu.split_whitespace().skip_while(|w| !w.eq_ignore_ascii_case("ryzen")).filter_map(|w| w.get(..4)?.parse::<u32>().ok()).next();
    let ryzen = cpu.to_ascii_uppercase().contains("RYZEN") && model.is_none_or(|m| m >= 5000);
    ryzen && ((22000..22621).contains(&build) || (22621..26100).contains(&build) && revision < 4112)
}

/// AMD's drivers keep games on the chip with the extra cache by parking the other one, which needs the Balanced power plan.
/// The X3D2 models have the cache on both chips.
pub fn is_two_die_x3d(cpu: &str) -> bool {
    let n = cpu.to_ascii_uppercase();
    n.contains("RYZEN 9") && n.contains("X3D") && !n.contains("X3D2")
}

/// Memory speed from a part number such as `F5-6000J3038F16G`, `CMK32GX5M2B6000C30`, `KF560C36BBE-16` or `CP16G60C36U5B`.
pub fn rated_memory_speed(part: &str) -> Option<u32> {
    let p = part.trim().to_ascii_uppercase();
    let real = |v: u32| (2133..=10000).contains(&v).then_some(v);
    let digits = |s: &str, n: usize| s.get(..n).filter(|d| d.bytes().all(|b| b.is_ascii_digit())).and_then(|d| d.parse::<u32>().ok());
    let then_latency = |s: &str| s.strip_prefix('C').and_then(|r| digits(r, 2)).is_some();
    for start in ["F4-", "F5-"] {
        if let Some(r) = p.strip_prefix(start) {
            return digits(r, 4).and_then(real);
        }
    }
    if let Some(r) = p.strip_prefix("KF4").or_else(|| p.strip_prefix("KF5")) {
        return digits(r, 2).filter(|_| then_latency(&r[2..])).and_then(|v| real(v * 100));
    }
    if p.starts_with("BL") || p.starts_with("CP") || p.starts_with("CT") {
        let r = &p[p.find('G')? + 1..];
        return digits(r, 2).filter(|_| then_latency(&r[2..])).and_then(|v| real(v * 100));
    }
    if p.starts_with("CM") || p.starts_with("KHX") {
        return (0..p.len()).find_map(|i| p.get(i..).and_then(|r| digits(r, 4).filter(|_| r.get(4..).is_some_and(then_latency)))).and_then(real);
    }
    None
}

/// The CL that follows the speed in the same part numbers: `6000J3038` and `6000C30` are CL30.
pub fn rated_latency(part: &str) -> Option<u32> {
    let p = part.trim().to_ascii_uppercase();
    let speed = rated_memory_speed(&p)?;
    [speed.to_string(), (speed / 100).to_string()].iter().find_map(|s| {
        p.match_indices(s.as_str()).find_map(|(i, _)| {
            let r = p.get(i + s.len()..)?.strip_prefix(['C', 'J'])?;
            r.get(..2)?.parse::<u32>().ok().filter(|c| (10..=60).contains(c))
        })
    })
}

/// Total size in MiB of the window the processor sees into each card's memory, from `nvidia-smi -q -d MEMORY`.
pub fn parse_bar_sizes(text: &str) -> Vec<u32> {
    let mut out = Vec::new();
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with("BAR1 Memory Usage") {
            inside = true;
        } else if inside {
            if let Some(v) = line.strip_prefix("Total") {
                out.push(v.trim_start_matches([' ', ':']).split(' ').next().and_then(|n| n.parse().ok()).unwrap_or(0));
                inside = false;
            }
        }
    }
    out
}

/// GeForce RTX 30 and newer can use Resizable BAR. Workstation cards have names like "RTX 4000" and are left out.
fn can_resize_bar(name: &str) -> bool {
    name.split("RTX ").nth(1).is_some_and(|r| {
        let b = r.as_bytes();
        b.len() >= 4 && (b'3'..=b'9').contains(&b[0]) && b[1] == b'0' && (b'5'..=b'9').contains(&b[2]) && b[3] == b'0'
    })
}

/// Without Resizable BAR the window is 256 MiB. Any doubt gives `None`.
pub fn read_small_bar(sh: &dyn Shell) -> Option<String> {
    let names = sh.run("nvidia-smi", &["--query-gpu=name", "--format=csv,noheader"]).ok().filter(|o| o.ok)?;
    let names: Vec<&str> = names.stdout.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if !names.iter().any(|n| can_resize_bar(n)) {
        return None;
    }
    let bars = parse_bar_sizes(&sh.run("nvidia-smi", &["-q", "-d", "MEMORY"]).ok().filter(|o| o.ok)?.stdout);
    if bars.len() != names.len() {
        return None;
    }
    names.iter().zip(bars).find(|(n, mib)| can_resize_bar(n) && (1..=256).contains(mib)).map(|(n, _)| n.to_string())
}

fn na(s: &str) -> Option<f32> {
    let t = s.trim();
    if t.is_empty() || t.starts_with('[') || t.eq_ignore_ascii_case("n/a") {
        return None;
    }
    t.parse::<f32>().ok()
}

/// Parses `nvidia-smi --query-gpu=name,temperature.gpu,utilization.gpu,clocks.gr,clocks.mem,memory.used,memory.total --format=csv,noheader,nounits`.
pub fn parse_nvidia_smi(text: &str) -> Vec<GpuReading> {
    text.lines()
        .filter_map(|line| {
            let parts: Vec<&str> = line.split(',').collect();
            if parts.len() < 7 {
                return None;
            }
            // The name is first and may itself contain a comma, so count the numbers from the right.
            let n = parts.len();
            let name = parts[..n - 6].join(",").trim().to_string();
            if name.is_empty() {
                return None;
            }
            let v: Vec<Option<f32>> = parts[n - 6..].iter().map(|p| na(p)).collect();
            Some(GpuReading {
                name,
                temp_c: v[0],
                usage_pct: v[1],
                core_mhz: v[2].map(|x| x as u32),
                mem_mhz: v[3].map(|x| x as u32),
                vram_used_mb: v[4].map(|x| x as u32),
                vram_total_mb: v[5].map(|x| x as u32),
                ..Default::default()
            })
        })
        .collect()
}

/// Reads NVIDIA cards through `nvidia-smi`, which ships with the NVIDIA driver.
pub fn read_nvidia(sh: &dyn Shell) -> Vec<GpuReading> {
    let args = [
        "--query-gpu=name,temperature.gpu,utilization.gpu,clocks.gr,clocks.mem,memory.used,memory.total",
        "--format=csv,noheader,nounits",
    ];
    match sh.run("nvidia-smi", &args) {
        Ok(o) if o.ok => parse_nvidia_smi(&o.stdout),
        _ => Vec::new(),
    }
}

/// Output of [`FALLBACK_GPU_SCRIPT`]: lines like `GPUNAME:Intel(R) UHD` and `GPUUSE:12.5`.
pub fn parse_gpu_fallback(text: &str) -> Vec<GpuReading> {
    let mut names = Vec::new();
    let mut usage = None;
    for line in text.lines() {
        let line = line.trim();
        if let Some(n) = line.strip_prefix("GPUNAME:") {
            if !n.trim().is_empty() {
                names.push(n.trim().to_string());
            }
        } else if let Some(u) = line.strip_prefix("GPUUSE:") {
            usage = na(u).map(|x| x.clamp(0.0, 100.0));
        }
    }
    // Windows gives one usage figure for all engines, so it is only honest with a single card.
    let single = names.len() == 1;
    names
        .into_iter()
        .map(|name| GpuReading { name, usage_pct: if single { usage } else { None }, ..Default::default() })
        .collect()
}

pub const FALLBACK_GPU_SCRIPT: &str = "$ErrorActionPreference='SilentlyContinue'; \
Get-CimInstance Win32_VideoController | ForEach-Object { 'GPUNAME:' + $_.Name }; \
$s = (Get-Counter '\\GPU Engine(*engtype_3D)\\Utilization Percentage').CounterSamples | Measure-Object CookedValue -Sum; \
if ($s.Count -gt 0) { 'GPUUSE:' + [math]::Round($s.Sum,1) }; exit 0";

/// `luid_0x00000000_0x0000D1B6` in a counter's name: Windows' number for the graphics card.
pub fn luid_of(name: &str) -> Option<(u32, u32)> {
    let name = name.to_ascii_lowercase();
    let mut it = name.split_once("luid_")?.1.split('_').map(|p| u32::from_str_radix(p.strip_prefix("0x")?, 16).ok());
    Some((it.next()??, it.next()??))
}

/// Load per card as Task Manager shows it: the busiest engine, where an engine is the sum over all programs.
pub fn engine_load(counters: &[(String, f64)]) -> std::collections::HashMap<(u32, u32), f32> {
    let mut engines: std::collections::HashMap<((u32, u32), String), f64> = Default::default();
    for (name, v) in counters {
        if let (Some(id), Some((_, engine))) = (luid_of(name), name.split_once("_phys_")) {
            *engines.entry((id, engine.to_string())).or_default() += v;
        }
    }
    let mut cards = std::collections::HashMap::new();
    for ((id, _), v) in engines {
        let best = cards.entry(id).or_insert(0.0f32);
        *best = best.max(v.clamp(0.0, 100.0) as f32);
    }
    cards
}

/// Graphics inside the processor. It is the same piece of silicon, so it is as warm as the processor.
pub fn inside_processor(gpu: &str) -> bool {
    let n = gpu.to_ascii_lowercase().replace("(tm)", "").replace("(r)", "");
    let n = n.split_whitespace().collect::<Vec<_>>().join(" ");
    n == "amd radeon graphics" || (n.starts_with("amd radeon ") && n.split(' ').nth(2).is_some_and(|m| m.len() == 4 && m.ends_with('m') && m[..3].bytes().all(|b| b.is_ascii_digit())))
        || (n.contains("radeon") && n.contains("vega") && n.ends_with("graphics")) || n.starts_with("intel uhd") || n.starts_with("intel iris") || n == "intel graphics" || n == "intel arc graphics" || (n.starts_with("intel arc 1") && n.contains("gpu"))
}

/// What NVIDIA's own tool says, filled in with what Windows says, and then the cards only Windows knows.
pub fn merge_gpus(mut nvidia: Vec<GpuReading>, windows: Vec<GpuReading>) -> Vec<GpuReading> {
    let mut used = vec![false; nvidia.len()];
    for w in windows {
        match (0..used.len()).find(|&i| !used[i] && if nvidia[i].at.is_some() && w.at.is_some() { nvidia[i].at == w.at } else { nvidia[i].name.eq_ignore_ascii_case(&w.name) }) {
            Some(i) => {
                used[i] = true;
                let n = &mut nvidia[i];
                n.temp_c = n.temp_c.or(w.temp_c);
                n.usage_pct = n.usage_pct.or(w.usage_pct);
                n.core_mhz = n.core_mhz.or(w.core_mhz);
                n.mem_mhz = n.mem_mhz.or(w.mem_mhz);
                n.vram_used_mb = n.vram_used_mb.or(w.vram_used_mb);
                n.vram_total_mb = n.vram_total_mb.or(w.vram_total_mb);
                n.fan_rpm = n.fan_rpm.or(w.fan_rpm);
                n.at = n.at.or(w.at);
            }
            None => nvidia.push(w),
        }
    }
    nvidia
}

/// Readings that need a driver of their own, taken from a program the user already has open.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Shared {
    /// The program they come from.
    pub source: Option<String>,
    pub cpu_temp_c: Option<f32>,
    /// Every core, when the other program tells.
    pub cpu_parts: Vec<CorePart>,
    pub ram_temp_c: Option<f32>,
    /// For example "30-38-38-96", as the memory runs now.
    pub ram_timings: Option<String>,
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn text_at(b: &[u8], at: usize, len: usize) -> Option<String> {
    let t = b.get(at..at.checked_add(len)?)?;
    Some(t.iter().take_while(|c| **c != 0).map(|c| *c as char).collect::<String>().trim().to_string())
}

fn warm(c: f32) -> bool {
    (1.0..=125.0).contains(&c)
}

/// HWiNFO's "Shared Memory Support". `now` is in seconds since 1970: old numbers are not shown as live ones.
pub fn parse_hwinfo(b: &[u8], now: i64) -> Option<Shared> {
    if !matches!(b.get(..4)?, b"HWiS" | b"SiWH") {
        return None;
    }
    let polled = i64::from_le_bytes(b.get(12..20)?.try_into().ok()?);
    if (now - polled).abs() > 120 {
        return None;
    }
    let at = |i: usize| u32_at(b, i).map(|v| v as usize);
    let (sensors, sensor_size, sensor_count) = (at(20)?, at(24)?, at(28)?);
    let (start, size, count) = (at(32)?, at(36)?, at(40)?);
    if size < 292 || count > 20_000 {
        return None;
    }
    let (mut cpu, mut hub, mut dimm): (Option<(usize, f32)>, Option<f32>, Option<f32>) = (None, None, None);
    let mut timing: [Option<u32>; 4] = [None; 4];
    let mut parts: Vec<CorePart> = Vec::new();
    // The best one first. Every one of them is a sensor inside the processor.
    const CPU: &[&str] = &["CPU (Tctl/Tdie)", "CPU (Tctl)", "CPU (Tdie)", "CPU Package", "CPU Die (average)", "Core Max"];
    for i in 0..count {
        let r = start.checked_add(i.checked_mul(size)?)?;
        let (Some(kind), Some(owner), Some(label), Some(raw)) = (u32_at(b, r), at(r + 4), text_at(b, r + 12, 128), b.get(r + 284..r + 292)) else { break };
        let value = f64::from_le_bytes(raw.try_into().ok()?) as f32;
        if kind == 1 && warm(value) {
            if let Some(name) = hwinfo_core(&label).filter(|n| parts.iter().all(|p| p.name != *n)) {
                parts.push(CorePart { name, temp_c: value });
            }
            if let Some(rank) = CPU.iter().position(|n| label.eq_ignore_ascii_case(n)) {
                if cpu.is_none_or(|(best, _)| rank < best) {
                    cpu = Some((rank, value));
                }
            }
            let from = if owner < sensor_count { sensors.checked_add(owner.checked_mul(sensor_size)?).and_then(|s| text_at(b, s.checked_add(8)?, 128)).unwrap_or_default() } else { String::new() };
            if label.contains("SPD Hub") {
                hub = Some(hub.map_or(value, |v: f32| v.max(value)));
            } else if label.contains("DIMM") || from.contains("DIMM") {
                dimm = Some(dimm.map_or(value, |v: f32| v.max(value)));
            }
        }
        let l = label.to_ascii_lowercase();
        if let Some(n) = ["tcas", "trcd", "trp", "tras"].iter().position(|t| l == *t || (*t == "trcd" && l == "trcdrd")) {
            if (1.0..=300.0).contains(&value) {
                timing[n].get_or_insert(value.round() as u32);
            }
        }
    }
    let ram_timings = timing.iter().map(|t| t.map(|v| v.to_string())).collect::<Option<Vec<_>>>().map(|t| t.join("-"));
    Some(Shared { source: Some("HWiNFO".into()), cpu_temp_c: cpu.map(|c| c.1), cpu_parts: parts, ram_temp_c: hub.or(dimm), ram_timings })
}

/// HWiNFO counts cores from 0: "P-core 0", "E-core 8", "Core 3". Its "Distance to TjMAX" is not a temperature.
fn hwinfo_core(label: &str) -> Option<String> {
    let (kind, n) = label.rsplit_once(' ')?;
    let n: u32 = n.parse().ok()?;
    matches!(kind, "P-core" | "E-core" | "LP E-core" | "Core").then(|| format!("{kind} {}", n + 1))
}

/// MSI Afterburner shares its readings whenever it is open.
pub fn parse_afterburner(b: &[u8]) -> Option<Shared> {
    if !matches!(b.get(..4)?, b"MAHM" | b"MHAM") {
        return None;
    }
    let at = |i: usize| u32_at(b, i).map(|v| v as usize);
    let (head, count, size) = (at(8)?, at(12)?, at(16)?);
    if size < 1304 || count > 5_000 {
        return None;
    }
    let (mut whole, mut core, mut parts): (Option<f32>, Option<f32>, Vec<CorePart>) = (None, None, Vec::new());
    for i in 0..count {
        let e = head.checked_add(i.checked_mul(size)?)?;
        let (Some(name), Some(raw)) = (text_at(b, e, 260), u32_at(b, e + 1300)) else { break };
        let value = f32::from_bits(raw);
        if !warm(value) {
            continue;
        }
        if name == "CPU temperature" {
            whole = Some(value);
        } else if let Some(n) = name.strip_prefix("CPU").and_then(|n| n.strip_suffix(" temperature")).filter(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit())) {
            parts.push(CorePart { name: format!("Thread {n}"), temp_c: value });
            core = Some(core.map_or(value, |v: f32| v.max(value)));
        }
    }
    Some(Shared { source: Some("MSI Afterburner".into()), cpu_temp_c: whole.or(core), cpu_parts: parts, ..Default::default() })
}

/// HWiNFO tells the most. Afterburner fills in the processor when HWiNFO does not.
pub fn read_shared() -> Shared {
    #[cfg(windows)]
    {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        let first = crate::live::shared_memory("Global\\HWiNFO_SENS_SM2").and_then(|b| parse_hwinfo(&b, now)).unwrap_or_default();
        if first.cpu_temp_c.is_some() {
            return first;
        }
        if let Some(second) = crate::live::shared_memory("MAHMSharedMemory").and_then(|b| parse_afterburner(&b)).filter(|s| s.cpu_temp_c.is_some()) {
            return Shared { cpu_temp_c: second.cpu_temp_c, cpu_parts: second.cpu_parts, source: first.source.clone().or(second.source), ..first };
        }
        first
    }
    #[cfg(not(windows))]
    Shared::default()
}

/// The processor's speed right now, and all graphics cards of every make.
pub fn read_live(sh: &dyn Shell) -> (Option<u32>, Vec<GpuReading>) {
    #[cfg(windows)]
    {
        let (mhz, cards) = crate::live::read();
        let mut gpus = merge_gpus(crate::nvml::read().unwrap_or_default(), cards);
        let heat = crate::gpu_heat::read(&gpus);
        crate::gpu_heat::fill(&mut gpus, &heat);
        if !gpus.is_empty() {
            return (mhz, gpus);
        }
        // Takes seconds, so not every time.
        static OLD: std::sync::Mutex<Option<(Vec<GpuReading>, std::time::Instant)>> = std::sync::Mutex::new(None);
        let mut old = OLD.lock().unwrap_or_else(|e| e.into_inner());
        if old.as_ref().is_none_or(|o| o.1.elapsed().as_secs() > 20) {
            *old = Some((read_gpus(sh), std::time::Instant::now()));
        }
        (mhz, old.as_ref().map(|o| o.0.clone()).unwrap_or_default())
    }
    #[cfg(not(windows))]
    (None, read_gpus(sh))
}

/// The old way, for a PC where Windows' graphics part does not answer: name and load only, except for NVIDIA.
pub fn read_gpus(sh: &dyn Shell) -> Vec<GpuReading> {
    let nv = read_nvidia(sh);
    if !nv.is_empty() {
        return nv;
    }
    match sh.run_within("powershell", &["-NoProfile", "-NonInteractive", "-Command", FALLBACK_GPU_SCRIPT], 60) {
        Ok(o) if o.ok => parse_gpu_fallback(&o.stdout),
        _ => Vec::new(),
    }
}

/// Output of [`CPU_TEMP_SCRIPT`]: `ACPI:<tenths of Kelvin>` or `PERF:<Kelvin>` per thermal zone.
pub fn parse_cpu_temp(text: &str) -> Option<f32> {
    let mut best: Option<f32> = None;
    for line in text.lines() {
        let line = line.trim();
        let celsius = if let Some(v) = line.strip_prefix("ACPI:") {
            v.trim().parse::<f32>().ok().map(|t| t / 10.0 - 273.15)
        } else if let Some(v) = line.strip_prefix("PERF:") {
            v.trim().parse::<f32>().ok().map(|k| k - 273.15)
        } else {
            None
        };
        // Many boards have a zone that always says 16.8 or 27.8. A processor that runs Windows is warmer than that.
        if let Some(c) = celsius.filter(|c| (30.0..=125.0).contains(c)) {
            best = Some(best.map_or(c, |b: f32| b.max(c)));
        }
    }
    best.map(|c| (c * 10.0).round() / 10.0)
}

pub const CPU_TEMP_SCRIPT: &str = "$ErrorActionPreference='SilentlyContinue'; \
Get-CimInstance -Namespace root/wmi -ClassName MSAcpi_ThermalZoneTemperature | ForEach-Object { 'ACPI:' + $_.CurrentTemperature }; \
Get-CimInstance Win32_PerfFormattedData_Counters_ThermalZoneInformation | ForEach-Object { 'PERF:' + $_.Temperature }; exit 0";

/// CPU temperature from the ACPI thermal zones. Many PCs expose none, and then this is `None`.
pub fn read_cpu_temp(sh: &dyn Shell) -> Option<f32> {
    match sh.run_within("powershell", &["-NoProfile", "-NonInteractive", "-Command", CPU_TEMP_SCRIPT], 60) {
        Ok(o) if o.ok => parse_cpu_temp(&o.stdout),
        _ => None,
    }
}

fn ram_kind(code: u64) -> &'static str {
    match code {
        20 => "DDR",
        21 => "DDR2",
        24 => "DDR3",
        26 => "DDR4",
        34 => "DDR5",
        29 | 30 => "LPDDR4",
        35 => "LPDDR5",
        _ => "",
    }
}

fn items(v: &Value) -> Vec<&Value> {
    match v {
        Value::Array(a) => a.iter().collect(),
        Value::Null => Vec::new(),
        other => vec![other],
    }
}

fn num(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_f64().map(|f| f as u64))
}

/// Parses the JSON from [`INFO_SCRIPT`]. PowerShell turns one-item lists into plain objects, so both shapes are accepted.
pub fn parse_hardware_info(text: &str) -> Option<HardwareInfo> {
    let v: Value = serde_json::from_str(text.trim().trim_start_matches('\u{feff}')).ok()?;
    let cpus = items(&v["cpu"]);
    let cpu = cpus.first().map(|c| CpuStatic {
        name: c["Name"].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" "),
        cores: num(&c["NumberOfCores"]).unwrap_or(0) as u32,
        threads: num(&c["NumberOfLogicalProcessors"]).unwrap_or(0) as u32,
        max_mhz: num(&c["MaxClockSpeed"]).unwrap_or(0) as u32,
    });
    let mods = items(&v["ram"]);
    let ram = RamStatic {
        kind: mods.first().map(|m| ram_kind(num(&m["SMBIOSMemoryType"]).unwrap_or(0)).to_string()).unwrap_or_default(),
        speed_mts: mods.iter().filter_map(|m| num(&m["ConfiguredClockSpeed"]).filter(|s| *s > 0).or_else(|| num(&m["Speed"]).filter(|s| *s > 0))).max().map(|s| s as u32),
        // Sticks of different kinds run at the slowest one's speed.
        rated_mts: mods.iter().map(|m| rated_memory_speed(m["PartNumber"].as_str().unwrap_or(""))).collect::<Option<Vec<_>>>().and_then(|v| v.into_iter().min()),
        rated_cl: mods.iter().map(|m| rated_latency(m["PartNumber"].as_str().unwrap_or(""))).collect::<Option<Vec<_>>>().filter(|v| v.windows(2).all(|w| w[0] == w[1])).and_then(|v| v.first().copied()),
        modules: mods.len() as u32,
    };
    let gpus = items(&v["gpu"]).iter().filter_map(|g| g["Name"].as_str().map(|s| s.trim().to_string())).filter(|s| !s.is_empty()).collect();
    let cpu = cpu.unwrap_or_default();
    let slow_windows = misses_ryzen_update(&cpu.name, num(&v["build"]).unwrap_or(0) as u32, num(&v["ubr"]).unwrap_or(0) as u32);
    let two_die_x3d = is_two_die_x3d(&cpu.name);
    Some(HardwareInfo { cpu, ram, gpus, memory_integrity: v["hvci"].as_bool(), two_die_x3d, slow_windows, small_bar: None })
}

pub const INFO_SCRIPT: &str = "$ErrorActionPreference='SilentlyContinue'; \
$o = @{ cpu = @(Get-CimInstance Win32_Processor | Select-Object Name,NumberOfCores,NumberOfLogicalProcessors,MaxClockSpeed); \
ram = @(Get-CimInstance Win32_PhysicalMemory | Select-Object Speed,ConfiguredClockSpeed,SMBIOSMemoryType,PartNumber); \
gpu = @(Get-CimInstance Win32_VideoController | Select-Object Name) }; \
$g = Get-CimInstance -Namespace root/Microsoft/Windows/DeviceGuard -ClassName Win32_DeviceGuard; if ($g) { $o.hvci = @($g.SecurityServicesRunning) -contains 2 }; \
$w = Get-ItemProperty 'HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion'; $o.build = [int]$w.CurrentBuildNumber; $o.ubr = [int]$w.UBR; \
ConvertTo-Json -Compress -Depth 4 -InputObject $o; exit 0";

pub fn read_hardware_info(sh: &dyn Shell) -> Option<HardwareInfo> {
    match sh.run_within("powershell", &["-NoProfile", "-NonInteractive", "-Command", INFO_SCRIPT], 120) {
        Ok(o) if o.ok => parse_hardware_info(&o.stdout).map(|h| HardwareInfo { small_bar: read_small_bar(sh), ..h }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nvidia_line_is_parsed() {
        let g = parse_nvidia_smi("NVIDIA GeForce RTX 4070, 61, 37, 2535, 10501, 1834, 12282\n");
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].name, "NVIDIA GeForce RTX 4070");
        assert_eq!(g[0].temp_c, Some(61.0));
        assert_eq!(g[0].usage_pct, Some(37.0));
        assert_eq!(g[0].core_mhz, Some(2535));
        assert_eq!(g[0].mem_mhz, Some(10501));
        assert_eq!(g[0].vram_used_mb, Some(1834));
        assert_eq!(g[0].vram_total_mb, Some(12282));
    }

    #[test]
    fn nvidia_not_available_values_become_none() {
        let g = parse_nvidia_smi("Tesla T4, [N/A], 0, [Not Supported], 5000, 10, 15360");
        assert_eq!(g[0].temp_c, None);
        assert_eq!(g[0].core_mhz, None);
        assert_eq!(g[0].usage_pct, Some(0.0));
    }

    #[test]
    fn nvidia_name_with_comma_and_junk_lines() {
        let g = parse_nvidia_smi("Some, Odd Card, 50, 10, 300, 400, 1, 2\nNo devices were found\n");
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].name, "Some, Odd Card");
        assert_eq!(g[0].vram_total_mb, Some(2));
    }

    #[test]
    fn fallback_gives_usage_only_for_a_single_card() {
        let one = parse_gpu_fallback("GPUNAME:Intel(R) UHD Graphics\nGPUUSE:12.5\n");
        assert_eq!(one[0].usage_pct, Some(12.5));
        assert_eq!(one[0].temp_c, None);
        let two = parse_gpu_fallback("GPUNAME:AMD Radeon\nGPUNAME:Basic Display\nGPUUSE:50\n");
        assert_eq!(two.len(), 2);
        assert!(two.iter().all(|g| g.usage_pct.is_none()));
    }

    #[test]
    fn cpu_temp_converts_and_takes_the_hottest_sane_zone() {
        // 3282 tenths of Kelvin is 55.05 C, 3332 is 60.05 C.
        assert_eq!(parse_cpu_temp("ACPI:3282\nACPI:3332\n"), Some(60.1));
        assert_eq!(parse_cpu_temp("PERF:318\n"), Some(44.9));
    }

    #[test]
    fn cpu_temp_ignores_broken_sensors() {
        assert_eq!(parse_cpu_temp("ACPI:0\nACPI:99999\nPERF:abc\n"), None);
        assert_eq!(parse_cpu_temp(""), None);
    }

    #[test]
    fn a_board_that_always_says_the_same_is_not_a_processor() {
        assert_eq!(parse_cpu_temp("ACPI:3010\nPERF:290\n"), None);
    }

    #[test]
    fn load_is_the_busiest_engine_of_the_right_card() {
        let c = |pid: u32, luid: &str, eng: &str, v: f64| (format!("pid_{pid}_luid_0x00000000_{luid}_phys_0_eng_{eng}"), v);
        let l = engine_load(&[c(1, "0x0000D1B6", "0_engtype_3D", 40.0), c(2, "0x0000D1B6", "0_engtype_3D", 25.0), c(2, "0x0000D1B6", "5_engtype_Copy", 50.0), c(1, "0x0000AAAA", "0_engtype_3D", 130.0), ("junk".into(), 9.0)]);
        assert_eq!((l[&(0, 0xd1b6)], l[&(0, 0xaaaa)], l.len()), (65.0, 100.0, 2));
        assert_eq!(luid_of("luid_0x00000001_0x0000d1b6_phys_0"), Some((1, 0xd1b6)));
        assert!(luid_of("luid_x").is_none() && luid_of("").is_none());
    }

    #[test]
    fn graphics_inside_the_processor_are_known() {
        for n in ["AMD Radeon(TM) Graphics", "AMD Radeon 780M Graphics", "AMD Radeon(TM) Vega 8 Graphics", "Intel(R) UHD Graphics 770", "Intel(R) Iris(R) Xe Graphics", "Intel(R) Arc(TM) Graphics"] { assert!(inside_processor(n), "{n}"); }
        for n in ["AMD Radeon RX 7800 XT", "AMD Radeon RX 6700M", "Radeon RX Vega", "Intel(R) Arc(TM) B580 Graphics", "NVIDIA GeForce RTX 3070", ""] { assert!(!inside_processor(n), "{n}"); }
    }

    #[test]
    fn windows_fills_in_what_nvidia_does_not_say() {
        let g = |name: &str, t: Option<f32>, m: Option<u32>| GpuReading { name: name.into(), temp_c: t, core_mhz: m, ..Default::default() };
        // Two cards of the same kind are told apart by their place.
        let at = |bus, t| GpuReading { at: Some((bus, 0)), ..g("Twin", t, None) };
        let twins = merge_gpus(vec![at(1, None), at(2, None)], vec![at(2, Some(70.0)), at(1, Some(50.0))]);
        assert_eq!(twins.iter().map(|g| g.temp_c).collect::<Vec<_>>(), [Some(50.0), Some(70.0)]);
        let got = merge_gpus(vec![g("NVIDIA A", None, Some(2500))], vec![g("AMD Radeon(TM) Graphics", Some(44.0), Some(400)), g("nvidia a", Some(61.0), Some(1))]);
        assert_eq!(got, vec![g("NVIDIA A", Some(61.0), Some(2500)), g("AMD Radeon(TM) Graphics", Some(44.0), Some(400))]);
        assert_eq!(merge_gpus(vec![], vec![g("AMD Radeon RX 7800 XT", Some(55.0), None)]).len(), 1);
    }

    /// As HWiNFO lays it out: a head, a list of sensors, and a list of readings.
    pub(crate) fn hwinfo(now: i64, readings: &[(u32, u32, &str, f64)]) -> Vec<u8> {
        let sensors = ["CPU [#0]: AMD Ryzen", "DDR5 DIMM [#1]"];
        let mut b = b"HWiS".to_vec();
        for v in [2u32, 1] { b.extend(v.to_le_bytes()); }
        b.extend(now.to_le_bytes());
        for v in [44u32, 264, 2, 44 + 2 * 264, 316, readings.len() as u32] { b.extend(v.to_le_bytes()); }
        let pad = |t: &str, n: usize| { let mut v = t.as_bytes().to_vec(); v.resize(n, 0); v };
        for s in sensors { b.extend([0u8; 8]); b.extend(pad(s, 128)); b.extend(pad(s, 128)); }
        for (kind, owner, label, v) in readings {
            for n in [*kind, *owner, 0] { b.extend(n.to_le_bytes()); }
            b.extend(pad(label, 128)); b.extend(pad("mine", 128)); b.extend(pad("", 16));
            for _ in 0..4 { b.extend(v.to_le_bytes()); }
        }
        b
    }

    #[test]
    fn hwinfo_gives_the_processor_the_memory_and_its_timings() {
        let all = [(1, 0, "Core Max", 70.0), (1, 0, "CPU (Tctl/Tdie)", 66.5), (1, 1, "SPD Hub Temperature", 41.0), (1, 1, "SPD Hub Temperature", 43.5), (1, 1, "PMIC", 60.0), (8, 0, "Tcas", 30.0), (8, 0, "Trcd", 38.0), (8, 0, "Trp", 38.0), (8, 0, "Tras", 96.0)];
        let b = hwinfo(1000, &all);
        assert_eq!(parse_hwinfo(&b, 1002), Some(Shared { source: Some("HWiNFO".into()), cpu_temp_c: Some(66.5), cpu_parts: vec![], ram_temp_c: Some(43.5), ram_timings: Some("30-38-38-96".into()) }));
        let cores = [(1, 0, "P-core 0", 61.0), (1, 0, "P-core 0 Distance to TjMAX", 39.0), (1, 0, "E-core 8", 55.0), (1, 1, "P-core 0", 9.0), (1, 0, "CPU Package", 63.0)];
        assert_eq!(parse_hwinfo(&hwinfo(1, &cores), 1).unwrap().cpu_parts.iter().map(|p| (p.name.as_str(), p.temp_c)).collect::<Vec<_>>(), [("P-core 1", 61.0), ("E-core 9", 55.0)]);
        assert_eq!(parse_hwinfo(&b, 5000), None, "old numbers are not live");
        assert_eq!(parse_hwinfo(&hwinfo(1, &all[5..8]), 1).unwrap().ram_timings, None, "never half a line");
        // Cut anywhere, or full of nonsense: no crash.
        for n in 0..b.len() { let _ = parse_hwinfo(&b[..n], 1000); }
        for at in (20..44).step_by(4) { let mut c = b.clone(); c[at..at + 4].fill(0xff); let _ = parse_hwinfo(&c, 1000); }
    }

    #[test]
    fn afterburner_gives_the_processor() {
        let make = |list: &[(&str, f32)]| {
            let mut b = b"MHAM".to_vec();
            for v in [0x20000u32, 32, list.len() as u32, 1324, 0, 0, 0] { b.extend(v.to_le_bytes()); }
            for (name, v) in list { let mut e = name.as_bytes().to_vec(); e.resize(1300, 0); e.extend(v.to_le_bytes()); e.resize(1324, 0); b.extend(e); }
            b
        };
        let t = |l: &[(&str, f32)]| parse_afterburner(&make(l)).unwrap().cpu_temp_c;
        assert_eq!(t(&[("GPU temperature", 80.0), ("CPU1 temperature", 50.0), ("CPU2 temperature", 55.0)]), Some(55.0));
        assert_eq!(t(&[("CPU2 temperature", 55.0), ("CPU temperature", 52.0)]), Some(52.0));
        assert_eq!(t(&[("CPU temperature", f32::MAX)]), None);
        let b = make(&[("CPU temperature", 52.0)]);
        for n in 0..b.len() { let _ = parse_afterburner(&b[..n]); }
        for at in (8..20).step_by(4) { let mut c = b.clone(); c[at..at + 4].fill(0xff); let _ = parse_afterburner(&c); }
    }

    #[test]
    fn the_first_timing_is_read_from_the_part_number() {
        for (part, cl) in [("F5-6000J3038F16G", 30), ("F4-3600C16-8GTZNC", 16), ("CMK32GX5M2B6000C30", 30), ("KF560C36BBE-16", 36), ("KHX3200C16D4/8GX", 16), ("CP16G60C36U5B.M8B1", 36)] {
            assert_eq!(rated_latency(part), Some(cl), "{part}");
        }
        for part in ["", "HMCG78AEBSA095N", "F5-6000", "F5-6000X3038"] {
            assert_eq!(rated_latency(part), None, "{part}");
        }
    }

    #[test]
    fn hardware_info_accepts_single_objects_and_lists() {
        let single = r#"{"cpu":{"Name":"AMD Ryzen 7  5800X   8-Core","NumberOfCores":8,"NumberOfLogicalProcessors":16,"MaxClockSpeed":3801},"ram":{"Speed":3600,"ConfiguredClockSpeed":3600,"SMBIOSMemoryType":26},"gpu":{"Name":"NVIDIA GeForce RTX 3070"}}"#;
        let h = parse_hardware_info(single).unwrap();
        assert_eq!(h.cpu.name, "AMD Ryzen 7 5800X 8-Core");
        assert_eq!(h.cpu.threads, 16);
        assert_eq!(h.ram.kind, "DDR4");
        assert_eq!(h.ram.speed_mts, Some(3600));
        assert_eq!(h.ram.modules, 1);
        assert_eq!(h.gpus, vec!["NVIDIA GeForce RTX 3070"]);

        let list = r#"{"cpu":[{"Name":"Intel i5","NumberOfCores":6,"NumberOfLogicalProcessors":12,"MaxClockSpeed":2500}],"ram":[{"Speed":4800,"ConfiguredClockSpeed":4800,"SMBIOSMemoryType":34},{"Speed":4800,"ConfiguredClockSpeed":0,"SMBIOSMemoryType":34}],"gpu":[{"Name":"A"},{"Name":"B"}]}"#;
        let h = parse_hardware_info(list).unwrap();
        assert_eq!(h.ram.kind, "DDR5");
        assert_eq!(h.ram.modules, 2);
        assert_eq!(h.gpus.len(), 2);
    }

    #[test]
    fn memory_speed_is_read_from_the_part_number() {
        for (part, speed) in [
            ("F5-6000J3038F16G", 6000), ("F4-3600C16-8GTZNC   ", 3600), ("CMK32GX5M2B6000C30", 6000), ("CMW16GX4M2C3200C16", 3200),
            ("KF560C36BBE-16", 6000), ("KF436C17BB/8", 3600), ("KHX3200C16D4/8GX", 3200), ("CP16G60C36U5B.M8B1", 6000), ("BL8G36C16U4B.M8FE1", 3600),
        ] {
            assert_eq!(rated_memory_speed(part), Some(speed), "{part}");
        }
        for part in ["", "Unknown", "M471A1K43DB1-CWE", "HMCG78AEBSA095N", "F5", "KF5", "KF5\u{e5}\u{e5}", "CM", "BL", "CMK9999"] {
            assert_eq!(rated_memory_speed(part), None, "{part}");
        }
        let ram = |a: &str, b: &str| parse_hardware_info(&format!(r#"{{"cpu":[],"gpu":[],"ram":[{{"ConfiguredClockSpeed":4800,"PartNumber":"{a}"}},{{"ConfiguredClockSpeed":4800,"PartNumber":"{b}"}}]}}"#)).unwrap().ram;
        assert_eq!(ram("F5-6000J3038F16G", "F5-6000J3038F16G").rated_mts, Some(6000));
        assert_eq!(ram("F5-6000J3038F16G", "F5-5200J3636C16G").rated_mts, Some(5200));
        assert_eq!(ram("F5-6000J3038F16G", "HMCG78AEBSA095N").rated_mts, None, "an unknown stick may be the slow one");
    }

    #[test]
    fn old_windows_is_only_slow_on_newer_ryzen() {
        let new = "AMD Ryzen 7 7800X3D 8-Core Processor";
        for (cpu, build, ubr, want) in [(new, 22631, 4037, true), (new, 22631, 4112, false), (new, 22000, 9999, true), (new, 26100, 1, false), (new, 0, 0, false), ("AMD Ryzen 5 3600 6-Core Processor", 22631, 1, false), ("AMD Ryzen AI 9 HX 370", 22631, 1, true), ("Intel(R) Core(TM) i7-14700K", 22631, 1, false)] {
            assert_eq!(misses_ryzen_update(cpu, build, ubr), want, "{cpu} {build}.{ubr}");
        }
    }

    #[test]
    fn only_ryzen_with_cache_on_one_of_two_chips_is_special() {
        for n in ["AMD Ryzen 9 7950X3D 16-Core Processor", "AMD Ryzen 9 7900X3D 12-Core Processor", "AMD Ryzen 9 9950X3D 16-Core Processor", "AMD Ryzen 9 9955HX3D 16-Core Processor"] {
            assert!(is_two_die_x3d(n), "{n}");
        }
        for n in ["AMD Ryzen 7 9800X3D 8-Core Processor", "AMD Ryzen 9 9950X3D2 16-Core Processor", "AMD Ryzen 9 9950X 16-Core Processor", "Intel(R) Core(TM) i9-14900K", ""] {
            assert!(!is_two_die_x3d(n), "{n}");
        }
    }

    #[test]
    fn the_size_of_the_memory_window_is_read() {
        let one = "    FB Memory Usage\n        Total                             : 12282 MiB\n    BAR1 Memory Usage\n        Total                             : 256 MiB\n        Used                              : 229 MiB\n    Conf Compute Protected Memory Usage\n        Total                             : 0 MiB\n";
        assert_eq!(parse_bar_sizes(one), [256]);
        assert_eq!(parse_bar_sizes(&format!("{one}{}", one.replace("256", "16384"))), [256, 16384]);
        assert!(parse_bar_sizes("").is_empty());
        assert!(can_resize_bar("NVIDIA GeForce RTX 3060 Ti") && can_resize_bar("NVIDIA GeForce RTX 5090 Laptop GPU"));
        for n in ["NVIDIA GeForce RTX 2080", "NVIDIA RTX 4000 Ada Generation", "NVIDIA GeForce GTX 1080", "Tesla T4", "NVIDIA GeForce RTX "] {
            assert!(!can_resize_bar(n), "{n}");
        }
    }

    #[test]
    fn hardware_info_survives_garbage_and_bom() {
        assert!(parse_hardware_info("not json").is_none());
        assert!(parse_hardware_info("\u{feff}{\"cpu\":[],\"ram\":[],\"gpu\":[]}").is_some());
    }

    #[test]
    fn read_only_scripts_always_exit_cleanly() {
        // PowerShell exits with 1 when the LAST command found nothing, which would throw away earlier good readings.
        for script in [FALLBACK_GPU_SCRIPT, CPU_TEMP_SCRIPT, INFO_SCRIPT] {
            assert!(script.trim_end().ends_with("exit 0"), "{script}");
        }
    }
}
