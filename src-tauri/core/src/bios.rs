//! What only the BIOS can change, for exactly this PC: what is right already, what is not, and where to find it in the menu.
//! Astral reads and explains. It never writes to the BIOS.

use crate::sensors::HardwareInfo;
use crate::types::Shell;
use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Raw {
    pub maker: String,
    pub board: String,
    pub version: String,
    /// 2026-09-18
    pub date: String,
    /// The processor's own correction code.
    pub microcode: Option<u32>,
    /// "Intel64 Family 6 Model 183 Stepping 1"
    pub cpu_id: String,
    pub laptop: bool,
    /// A PC from Dell, HP and the like has a BIOS with few choices.
    pub system_maker: String,
    pub slots: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Step {
    pub id: String,
    pub title: String,
    /// "ok", "do" it helps, "look" Windows cannot tell, "free" only for those who want to.
    pub state: String,
    pub text: String,
    /// Where it is in this maker's BIOS.
    pub path: Option<String>,
    pub warning: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Guide {
    pub board: String,
    pub version: String,
    pub date: String,
    pub microcode: Option<String>,
    /// Which keys open and save it.
    pub keys: String,
    pub steps: Vec<Step>,
    /// The maker's page with BIOS files.
    pub page: Option<String>,
}

pub const SCRIPT: &str = "$ErrorActionPreference='SilentlyContinue'; [Console]::OutputEncoding=[Text.Encoding]::UTF8; \
$b=Get-CimInstance Win32_BaseBoard | Select-Object -First 1; $i=Get-CimInstance Win32_BIOS | Select-Object -First 1; $c=Get-CimInstance Win32_ComputerSystem; \
$r=Get-ItemProperty 'HKLM:\\HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0'; $u=@($r.'Update Revision' | ForEach-Object { [int]$_ }); \
$o=@{ maker=[string]$b.Manufacturer; board=[string]$b.Product; version=[string]$i.SMBIOSBIOSVersion; date=$(if ($i.ReleaseDate) { $i.ReleaseDate.ToString('yyyy-MM-dd',[Globalization.CultureInfo]::InvariantCulture) } else { '' }); \
microcode=$u; cpu_id=[string]$r.Identifier; laptop=($c.PCSystemType -eq 2); system_maker=[string]$c.Manufacturer; slots=@(Get-CimInstance Win32_PhysicalMemory | ForEach-Object { [string]$_.DeviceLocator + ' ' + [string]$_.BankLabel }) }; \
ConvertTo-Json -Compress -Depth 3 -InputObject $o; exit 0";

pub fn parse(text: &str) -> Option<Raw> {
    let v: Value = serde_json::from_str(text.trim().trim_start_matches('\u{feff}')).ok()?;
    let s = |k: &str| v[k].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
    let bytes: Vec<u8> = v["microcode"].as_array().map(|a| a.iter().filter_map(|b| b.as_u64().map(|b| b as u8)).collect()).unwrap_or_default();
    // Eight bytes with the number in the last four. Older Windows had it in the first four.
    let four = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).filter(|n| !matches!(*n, 0 | u32::MAX));
    let slots = match &v["slots"] { Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(), Value::String(t) => vec![t.clone()], _ => Vec::new() };
    Some(Raw { maker: s("maker"), board: s("board"), version: s("version"), date: s("date"), microcode: four(4).or_else(|| four(0)), cpu_id: s("cpu_id"), laptop: v["laptop"] == true, system_maker: s("system_maker"), slots })
}

pub fn read(sh: &dyn Shell) -> Result<Raw, String> {
    parse(&sh.run_within("powershell", &["-NoProfile", "-NonInteractive", "-Command", SCRIPT], 60)?.stdout).ok_or_else(|| "Windows did not tell about the motherboard.".into())
}

#[derive(Clone, Copy, PartialEq)]
enum Maker { Asus, Msi, Gigabyte, Asrock, Other }

fn maker(r: &Raw) -> Maker {
    let m = r.maker.to_lowercase();
    if m.contains("asus") { Maker::Asus } else if m.contains("micro-star") || m == "msi" { Maker::Msi } else if m.contains("gigabyte") { Maker::Gigabyte } else if m.contains("asrock") { Maker::Asrock } else { Maker::Other }
}

/// Where things usually are. Makers move them between versions, so the page says so too.
fn path(m: Maker, what: &str, amd: bool) -> Option<&'static str> {
    Some(match (what, m) {
        ("memory", Maker::Asus) => if amd { "Ai Tweaker, Ai Overclock Tuner, EXPO or DOCP" } else { "Ai Tweaker, Ai Overclock Tuner, XMP" },
        ("memory", Maker::Msi) => if amd { "OC, A-XMP or EXPO" } else { "OC, Extreme Memory Profile (XMP)" },
        ("memory", Maker::Gigabyte) => "Tweaker, Extreme Memory Profile (XMP or EXPO)",
        ("memory", Maker::Asrock) => "OC Tweaker, DRAM Profile Configuration",
        ("bar", Maker::Asus) => "Advanced, PCI Subsystem Settings: Above 4G Decoding and Re-Size BAR",
        ("bar", Maker::Msi) => "Settings, Advanced, PCIe Sub-system Settings: Above 4G memory and Re-Size BAR",
        ("bar", Maker::Gigabyte) => "Settings, IO Ports: Above 4G Decoding and Re-Size BAR",
        ("bar", Maker::Asrock) => "Advanced, PCI or Chipset Configuration: Above 4G Decoding and C.A.M.",
        ("power", Maker::Asus) => if amd { "Advanced, AMD Overclocking, Precision Boost Overdrive" } else { "Ai Tweaker, Performance Preferences: Intel Default Settings" },
        ("power", Maker::Msi) => if amd { "OC, Advanced CPU Configuration, AMD Overclocking" } else { "OC, CPU Cooler Tuning or Performance Preset: Intel Default Settings" },
        ("power", Maker::Gigabyte) => if amd { "Settings, AMD Overclocking, Precision Boost Overdrive" } else { "Tweaker, Intel Default Settings" },
        ("power", Maker::Asrock) => if amd { "Advanced, AMD Overclocking, Precision Boost Overdrive" } else { "OC Tweaker, CPU Configuration: Intel Default" },
        ("timings", Maker::Asus) => "Ai Tweaker, DRAM Timing Control",
        ("timings", Maker::Msi) => "OC, Advanced DRAM Configuration",
        ("timings", Maker::Gigabyte) => "Tweaker, Advanced Memory Settings, Memory Subtimings",
        ("timings", Maker::Asrock) => "OC Tweaker, DRAM Timing Configuration",
        _ => return None,
    })
}

/// A 13th or 14th generation desktop Core i5, i7 or i9, which Intel has warned about.
pub fn needs_microcode(cpu: &str, id: &str) -> bool {
    let model = cpu.split(|c: char| !c.is_ascii_alphanumeric()).find(|w| w.len() >= 5 && w.as_bytes()[..5].iter().all(u8::is_ascii_digit));
    let desktop = model.is_some_and(|m| (m.starts_with("13") || m.starts_with("14")) && !m[5..].contains(['H', 'U', 'P']));
    cpu.contains("Intel") && id.contains("Model 183") && desktop && ["i5", "i7", "i9"].iter().any(|i| cpu.contains(i))
}
/// What Intel asks for since May 2025.
const WANTED: u32 = 0x12F;

fn months_old(date: &str, today: &str) -> Option<i32> {
    let n = |d: &str| Some(d.get(..4)?.parse::<i32>().ok()? * 12 + d.get(5..7)?.parse::<i32>().ok()?);
    Some(n(today)? - n(date)?)
}

pub fn guide(r: &Raw, hw: &HardwareInfo, today: &str) -> Guide {
    let m = maker(r);
    let amd = hw.cpu.name.to_lowercase().contains("amd");
    let whole = ["dell", "alienware", "hewlett", "hp", "lenovo", "acer"].iter().any(|w| r.system_maker.to_lowercase().starts_with(w));
    let locked = r.laptop || whole;
    let what = format!("{} {} {}", r.maker, r.board, r.system_maker).to_lowercase();
    if ["virtual", "vmware", "qemu", "innotek", "xen", "parallels"].iter().any(|v| what.contains(v)) {
        let step = Step { id: "virtual".into(), title: "This is a virtual PC".into(), state: "ok".into(), text: "It has no BIOS of its own to change. Look at the real PC that it runs on.".into(), path: None, warning: None };
        return Guide { board: format!("{} {}", r.maker, r.board).trim().to_string(), version: r.version.clone(), date: r.date.clone(), steps: vec![step], ..Default::default() };
    }
    let mut steps = Vec::new();
    let mut add = |id: &str, title: &str, state: &str, text: String, path: Option<&str>, warning: Option<&str>| steps.push(Step { id: id.into(), title: title.into(), state: state.into(), text, path: path.map(Into::into), warning: warning.map(Into::into) });
    const UPDATE: &str = "Use the exact file for your board, and never turn the PC off while it updates. The BIOS forgets its settings, so turn on the memory profile again afterwards. With BitLocker, save the recovery key first.";

    if needs_microcode(&hw.cpu.name, &r.cpu_id) {
        match r.microcode {
            Some(n) if n >= WANTED => add("microcode", "The processor has Intel's fix", "ok", format!("Microcode 0x{n:X}. Intel asks for 0x12F or newer on your processor."), None, None),
            Some(n) => add("microcode", "Update the BIOS: your processor needs Intel's fix", "do", format!("It runs microcode 0x{n:X}, and Intel asks for 0x12F or newer. Older ones can give this processor too much voltage, which wears it out until games crash. Nothing in Windows can fix it."), None, Some(UPDATE)),
            None => add("microcode", "Check that the BIOS has microcode 0x12F or newer", "look", "Older ones can wear out 13th and 14th generation processors. Windows did not tell which one you have.".into(), None, Some(UPDATE)),
        }
    }
    match months_old(&r.date, today) {
        Some(a) if a >= 18 => steps.push(Step { id: "bios".into(), title: format!("The BIOS is {} years old", ((a as f64 / 12.0) * 2.0).round() / 2.0), state: "do".into(), text: "Newer ones often fix memory and stability problems. If the PC works well and no new processor or memory is coming, it can wait.".into(), path: None, warning: Some(UPDATE.into()) }),
        Some(_) => steps.push(Step { id: "bios".into(), title: "The BIOS is fairly new".into(), state: "ok".into(), text: format!("Version {} from {}.", r.version, r.date), path: None, warning: None }),
        None => {}
    }
    let mut add = |id: &str, title: &str, state: &str, text: String, path: Option<&str>, warning: Option<&str>| steps.push(Step { id: id.into(), title: title.into(), state: state.into(), text, path: path.map(Into::into), warning: warning.map(Into::into) });
    let ram = &hw.ram;
    let profile = if amd { "EXPO or DOCP" } else { "XMP" };
    if !ram.kind.starts_with("LP") {
        let (stock, name) = if ram.kind == "DDR5" { (5600, "DDR5") } else { (2666, "DDR4") };
        match (ram.speed_mts, ram.rated_mts) {
            (Some(now), Some(sold)) if sold >= now + 200 => add("memory", &format!("Turn on {profile}"), "do", format!("Your memory is sold as {sold} MT/s but runs at {now}. In tests this is one of the biggest gains for 1% lows, most of all when the processor sets the pace."), path(m, "memory", amd), Some("If the PC crashes or does not start, turn the profile off again. A PC that does not start tries by itself a few times and then goes back.")),
            (Some(now), Some(_)) => add("memory", "The memory runs at the speed it is sold as", "ok", format!("{now} MT/s."), None, None),
            (Some(now), None) if now <= stock && !locked => add("memory", &format!("Check that {profile} is on"), "look", format!("The memory runs at {now} MT/s, which is a common speed without a profile. {name} for games is often sold faster. Look at the sticks or the box."), path(m, "memory", amd), None),
            (Some(now), None) => add("memory", "The memory has a fast speed", "ok", format!("{now} MT/s. Windows could not tell what it is sold as."), None, None),
            _ => {}
        }
        if ram.modules == 1 {
            add("channels", "Only one memory stick", "do", "Two equal sticks let the processor read twice as much at once. Put them in the slots the manual says, often the second and the fourth from the processor.".into(), None, None);
        } else if ram.modules == 2 && one_channel(&r.slots) {
            add("channels", "Both memory sticks seem to be on the same channel", "look", "Then half the speed is lost. Look in the manual for the right slots, often the second and the fourth from the processor.".into(), None, None);
        }
    }
    match &hw.small_bar {
        Some(card) => add("bar", "Turn on Resizable BAR", "do", format!("{} can use it, but runs without it. In tests it gave a few percent on average, and much more in some games.", card.replace("NVIDIA ", "")), path(m, "bar", amd), Some("CSM has to be off. If Windows then does not start, its disk is of the old MBR kind: turn CSM on again.")),
        None if hw.gpus.iter().any(|g| g.contains("RTX 3") || g.contains("RTX 4") || g.contains("RTX 5")) => add("bar", "Resizable BAR is on", "ok", "The processor sees all of the graphics card's memory at once.".into(), None, None),
        None => {}
    }
    if !locked {
        if amd {
            let limit = if hw.cpu.name.contains("X3D") { " Start low with an X3D processor." } else { "" };
            add("power", "Let the Ryzen boost longer (Curve Optimizer)", "free", format!("Precision Boost Overdrive, Curve Optimizer, All Cores, Negative. Start at 10 and go up 5 at a time. It gives lower voltage, less heat and higher clocks.{limit}"), path(m, "power", true), Some("Too much gives crashes that can come days later, often when the PC rests. Test each step for a few days."));
        } else {
            let text = if needs_microcode(&hw.cpu.name, &r.cpu_id) { "Intel asks for this on your processor, together with the new microcode. Some boards came with higher limits, which give heat and wear but hardly any FPS." } else { "Some boards come with higher limits than Intel's, which give heat but hardly any FPS." };
            add("power", "Use Intel's own power limits", "look", text.into(), path(m, "power", false), None);
        }
        if ram.kind == "DDR5" || ram.kind == "DDR4" {
            let text = if ram.kind == "DDR5" { "tREFI gives the most: the memory pauses less often. 50,000 is a common daily value on sticks that stay under about 50 degrees. Then tRFC, which depends on the chips. Change one value at a time." } else { "tRRDS, tRRDL and tFAW at 4, 6 and 16 work on many kits, and tRFC depends on the chips. On Intel the memory controller should run in Gear 1. Change one value at a time." };
            add("timings", "Tighter memory timings", "free", text.into(), path(m, "timings", amd), Some("Only for those who like to tinker. Wrong values can damage files without any warning. Run TestMem5 or MemTest86 for hours after each change, and keep a backup."));
        }
    }
    let keys = match m {
        Maker::Asus => "Press Del or F2 when the PC starts, then F7 for all settings. F10 saves.",
        Maker::Msi => "Press Del when the PC starts, then F7 for all settings. F10 saves.",
        Maker::Gigabyte => "Press Del when the PC starts, then F2 for all settings. F10 saves.",
        Maker::Asrock => "Press F2 or Del when the PC starts, then F6 for all settings. F10 saves.",
        Maker::Other => "Hold Shift and press Restart in Windows, then Troubleshoot, Advanced options, UEFI Firmware Settings.",
    };
    let s = crate::drivers::slug(&r.board);
    let page = match m {
        _ if r.board.is_empty() || whole => None,
        Maker::Msi => Some(format!("https://www.msi.com/{}/{s}/support#bios", if r.laptop { "Laptop" } else { "Motherboard" })),
        Maker::Asus => Some(format!("https://www.asus.com/supportonly/{}/helpdesk_bios/", r.board.to_lowercase().replace(' ', "%20"))),
        Maker::Gigabyte => Some(format!("https://www.gigabyte.com/Search?kw={}", s.replace('-', "%20"))),
        Maker::Asrock => Some(format!("https://www.asrock.com/mb/{}/{}/index.asp#BIOS", if amd { "AMD" } else { "Intel" }, r.board.replace(' ', "%20").replace('/', ""))),
        Maker::Other => None,
    };
    let order = |s: &str| match s { "do" => 0, "look" => 1, "free" => 2, _ => 3 };
    steps.sort_by_key(|s| order(&s.state));
    Guide { board: format!("{} {}", r.maker, r.board).trim().to_string(), version: r.version.clone(), date: r.date.clone(), microcode: r.microcode.map(|n| format!("0x{n:X}")), keys: keys.into(), steps, page }
}

/// "DIMM 0 P0 CHANNEL A" and "DIMM 1 P0 CHANNEL A" are on one channel. Any doubt says no.
fn one_channel(slots: &[String]) -> bool {
    let of = |s: &String| { let u = s.to_uppercase().replace("CHANNEL", " CHANNEL ").replace(['-', '_', '/'], " "); let w: Vec<String> = u.split_whitespace().map(String::from).collect(); w.iter().position(|x| x == "CHANNEL").and_then(|i| w.get(i + 1).cloned()).filter(|c| c.starts_with(|c: char| c.is_ascii_uppercase() || c.is_ascii_digit())).map(|c| c.chars().next().unwrap()) };
    matches!((slots.first().and_then(of), slots.get(1).and_then(of)), (Some(a), Some(b)) if a == b) && slots.len() == 2
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sensors::{CpuStatic, RamStatic};

    fn hw(cpu: &str, kind: &str, now: u32, sold: Option<u32>, bar: Option<&str>) -> HardwareInfo {
        HardwareInfo { cpu: CpuStatic { name: cpu.into(), cores: 8, threads: 16, max_mhz: 4000 }, ram: RamStatic { kind: kind.into(), speed_mts: Some(now), rated_mts: sold, modules: 2, ..Default::default() }, gpus: vec!["NVIDIA GeForce RTX 4080 SUPER".into()], small_bar: bar.map(Into::into), ..Default::default() }
    }
    fn raw(maker: &str, board: &str, micro: Option<u32>, id: &str, date: &str) -> Raw {
        Raw { maker: maker.into(), board: board.into(), version: "1.80".into(), date: date.into(), microcode: micro, cpu_id: id.into(), ..Default::default() }
    }
    fn states(g: &Guide) -> Vec<(&str, &str)> {
        g.steps.iter().map(|s| (s.id.as_str(), s.state.as_str())).collect()
    }
    const I7: &str = "Intel(R) Core(TM) i7-14700K";
    const ID: &str = "Intel64 Family 6 Model 183 Stepping 1";

    #[test]
    fn a_14700k_with_old_microcode_is_told_first() {
        let g = guide(&raw("Micro-Star International Co., Ltd.", "MPG Z790 EDGE WIFI (MS-7D91)", Some(0x12B), ID, "2024-10-01"), &hw(I7, "DDR5", 6400, Some(6400), None), "2027-01-02");
        assert_eq!(states(&g), [("microcode", "do"), ("bios", "do"), ("power", "look"), ("timings", "free"), ("memory", "ok"), ("bar", "ok")]);
        assert!(g.steps[0].text.contains("0x12B") && g.steps[2].path.as_deref().unwrap().starts_with("OC,"));
        assert_eq!(g.page.as_deref(), Some("https://www.msi.com/Motherboard/MPG-Z790-EDGE-WIFI/support#bios"));
        let g = guide(&raw("ASUSTeK COMPUTER INC.", "PRIME Z790-P WIFI", Some(0x133), ID, "2026-09-01"), &hw(I7, "DDR5", 4800, Some(6000), Some("NVIDIA GeForce RTX 4080 SUPER")), "2027-01-02");
        assert_eq!(states(&g), [("memory", "do"), ("bar", "do"), ("power", "look"), ("timings", "free"), ("microcode", "ok"), ("bios", "ok")]);
        assert!(crate::drivers::may_open(g.page.as_deref().unwrap()));
    }

    #[test]
    fn only_the_processors_intel_named_are_warned() {
        for (cpu, id, yes) in [(I7, ID, true), ("13th Gen Intel(R) Core(TM) i9-13900KF", ID, true), ("Intel(R) Core(TM) i5-14600K", ID, true), ("12th Gen Intel(R) Core(TM) i7-12700K", "Intel64 Family 6 Model 151 Stepping 2", false), ("13th Gen Intel(R) Core(TM) i7-13700H", "Intel64 Family 6 Model 186 Stepping 2", false), ("13th Gen Intel(R) Core(TM) i9-13980HX", ID, false), ("AMD Ryzen 7 7800X3D", ID, false), ("", "", false)] {
            assert_eq!(needs_microcode(cpu, id), yes, "{cpu}");
        }
    }

    #[test]
    fn an_amd_pc_never_hears_about_intel() {
        let g = guide(&raw("ASRock", "B650M Pro RS", Some(0x0A60_1209), "AMD64 Family 25 Model 97 Stepping 2", "2026-12-10"), &hw("AMD Ryzen 7 7800X3D 8-Core Processor", "DDR5", 4800, None, None), "2027-01-02");
        assert_eq!(states(&g), [("memory", "look"), ("power", "free"), ("timings", "free"), ("bios", "ok"), ("bar", "ok")]);
        assert!(g.steps.iter().all(|s| !format!("{s:?}").contains("Intel") && !format!("{s:?}").contains("XMP,")));
    }

    #[test]
    fn a_virtual_pc_gets_no_advice() {
        let g = guide(&raw("Microsoft Corporation", "Virtual Machine", None, "x", "2026-04-22"), &hw("AMD EPYC 7763", "DDR4", 2400, None, None), "2027-01-02");
        assert_eq!(states(&g), [("virtual", "ok")]);
        assert!(g.keys.is_empty() && g.page.is_none());
    }

    #[test]
    fn a_laptop_gets_no_overclocking() {
        let mut r = raw("LENOVO", "LNVNB161216", None, "x", "2025-01-01");
        (r.laptop, r.system_maker) = (true, "LENOVO".into());
        let g = guide(&r, &hw("AMD Ryzen 7 7840HS", "LPDDR5", 6400, None, None), "2027-01-02");
        assert!(g.steps.iter().all(|s| s.state != "free") && g.page.is_none());
    }

    /// Nothing a board or a processor calls itself may stop Astral, which closes at a panic.
    #[test]
    fn rubbish_never_stops_it() {
        let bits = ["Intel", "i7-", "13900", "14700KF", "Ryzen", "å世", " ", "", "(", ")", "/", "-", "0", "99999999", "\0", "CHANNEL", "A", "ASUS", "Micro-Star", "2026-01-02", "é-é-é", "DDR5", "Model 183", "X3D", "\"", "%"];
        let mut n = 7u32;
        let mut next = |most: u32| { n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (n >> 16) % most };
        for _ in 0..20_000 {
            let mut t = || (0..next(6)).map(|_| bits[next(bits.len() as u32) as usize]).collect::<String>();
            let r = Raw { maker: t(), board: t(), version: t(), date: t(), microcode: Some(1), cpu_id: t(), laptop: false, system_maker: t(), slots: vec![t(), t()] };
            let g = guide(&r, &hw(&t(), &t(), 1, Some(u32::MAX), Some(&t())), &t());
            assert!(g.page.is_none_or(|p| !p.contains(' ')));
            let _ = parse(&t());
        }
    }

    #[test]
    fn what_windows_tells_is_read() {
        let r = parse(r#"{"maker":"ASUS","board":"X","version":"1","date":"2026-01-02","microcode":[0,0,0,0,47,1,0,0],"cpu_id":"i","laptop":false,"slots":"DIMM 0"}"#).unwrap();
        assert_eq!((r.microcode, r.slots.len()), (Some(0x12F), 1));
        assert_eq!(parse(r#"{"microcode":[43,1,0,0,0,0,0,0]}"#).unwrap().microcode, Some(0x12B));
        assert_eq!(parse(r#"{"microcode":null}"#).unwrap().microcode, None);
        assert_eq!(parse(r#"{"microcode":[255,255,255,255,255,255,255,255]}"#).unwrap().microcode, None, "a virtual PC");
        assert!(parse("").is_none());
        let s = |a: &str, b: &str| one_channel(&[a.into(), b.into()]);
        assert!(s("DIMM 0 P0 CHANNEL A", "DIMM 1 P0 CHANNEL A") && !s("DIMM 1 P0 CHANNEL A", "DIMM 1 P0 CHANNEL B") && !s("DIMM_A2 BANK 1", "DIMM_B2 BANK 3") && !s("", "") && !s("ChannelA-DIMM1 ", "ChannelB-DIMM1 "));
        assert!(s("ChannelA-DIMM0 ", "ChannelA-DIMM1 "));
    }
}
