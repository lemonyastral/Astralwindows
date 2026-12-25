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
    pub modules: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct HardwareInfo {
    pub cpu: CpuStatic,
    pub ram: RamStatic,
    pub gpus: Vec<String>,
    /// Whether Memory Integrity runs right now, not just what the setting says.
    pub memory_integrity: Option<bool>,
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
    match sh.run("powershell", &["-NoProfile", "-NonInteractive", "-Command", FALLBACK_GPU_SCRIPT]) {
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
    match sh.run("powershell", &["-NoProfile", "-NonInteractive", "-Command", CPU_TEMP_SCRIPT]) {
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
        modules: mods.len() as u32,
    };
    let gpus = items(&v["gpu"]).iter().filter_map(|g| g["Name"].as_str().map(|s| s.trim().to_string())).filter(|s| !s.is_empty()).collect();
    Some(HardwareInfo { cpu: cpu.unwrap_or_default(), ram, gpus, memory_integrity: v["hvci"].as_bool() })
}

pub const INFO_SCRIPT: &str = "$ErrorActionPreference='SilentlyContinue'; \
$o = @{ cpu = @(Get-CimInstance Win32_Processor | Select-Object Name,NumberOfCores,NumberOfLogicalProcessors,MaxClockSpeed); \
ram = @(Get-CimInstance Win32_PhysicalMemory | Select-Object Speed,ConfiguredClockSpeed,SMBIOSMemoryType); \
gpu = @(Get-CimInstance Win32_VideoController | Select-Object Name) }; \
$g = Get-CimInstance -Namespace root/Microsoft/Windows/DeviceGuard -ClassName Win32_DeviceGuard; if ($g) { $o.hvci = @($g.SecurityServicesRunning) -contains 2 }; \
ConvertTo-Json -Compress -Depth 4 -InputObject $o; exit 0";

pub fn read_hardware_info(sh: &dyn Shell) -> Option<HardwareInfo> {
    match sh.run("powershell", &["-NoProfile", "-NonInteractive", "-Command", INFO_SCRIPT]) {
        Ok(o) if o.ok => parse_hardware_info(&o.stdout),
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
