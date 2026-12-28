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

/// All graphics cards: full readings for NVIDIA, name and load for the rest.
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
        // Zones reporting 0 K or silly values are broken sensors, not a cold or burning CPU.
        if let Some(c) = celsius.filter(|c| (1.0..=125.0).contains(c)) {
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
