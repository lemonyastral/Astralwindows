//! Looks up the newest drivers for this PC on the makers' own pages: NVIDIA, AMD, Intel and the motherboard's maker.
//!
//! Astral never installs a driver by itself. It shows what the PC has, what the maker has, and opens the maker's page or file.
//! A page that changed its looks gives no version, never a wrong one.

use crate::types::Shell;
use serde::Serialize;
use serde_json::Value;
use std::time::Duration;

/// Something in the PC that has a driver.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Device {
    pub name: String,
    pub maker: String,
    /// Windows' group, such as "NET".
    pub class: String,
    pub version: String,
    /// 2026-09-18
    pub date: String,
    /// Windows' id, with the number of the chip's maker.
    pub id: String,
}

/// What the search needs to know about the PC.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pc {
    pub board_maker: String,
    pub board: String,
    pub board_version: String,
    pub system_maker: String,
    pub model: String,
    pub laptop: bool,
    pub cpu: String,
    pub build: u32,
    pub devices: Vec<Device>,
    /// The name AMD gives its driver package, such as 26.12.1.
    pub radeon: Option<String>,
    /// Versions from Windows' list of programs.
    pub amd_chipset: Option<String>,
    pub intel_chipset: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Item {
    pub id: String,
    /// "Graphics card", "Chipset" or "Motherboard".
    pub group: String,
    pub title: String,
    /// What it belongs to, such as the card's name.
    pub part: String,
    pub maker: String,
    pub installed: Option<String>,
    pub installed_date: Option<String>,
    pub newest: Option<String>,
    pub released: Option<String>,
    /// "new" there is a newer one, "ok" this is the newest, "compare" the numbers cannot be compared, "page" only the maker's page knows, "missing" the maker's driver is not installed.
    pub state: String,
    /// The maker's page for exactly this.
    pub page: String,
    /// The file itself, when the maker tells.
    pub file: Option<String>,
    pub note: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Found {
    pub board: String,
    pub items: Vec<Item>,
}

// ---------- reading the PC ----------

pub const PC_SCRIPT: &str = "$ErrorActionPreference='SilentlyContinue'; [Console]::OutputEncoding=[Text.Encoding]::UTF8; \
$b=Get-CimInstance Win32_BaseBoard | Select-Object -First 1; $c=Get-CimInstance Win32_ComputerSystem; \
$d=@(Get-CimInstance Win32_PnPSignedDriver | Where-Object { $_.DeviceClass -in 'DISPLAY','NET','MEDIA','BLUETOOTH' -and $_.DriverProviderName -and ($_.DriverProviderName -ne 'Microsoft' -or $_.DeviceID -like 'PCI\\*' -or $_.DeviceID -like 'HDAUDIO\\*') } | ForEach-Object { \
@{ name=[string]$_.DeviceName; maker=[string]$_.DriverProviderName; class=[string]$_.DeviceClass; version=[string]$_.DriverVersion; id=[string]$_.DeviceID; date=$(if ($_.DriverDate) { $_.DriverDate.ToString('yyyy-MM-dd',[Globalization.CultureInfo]::InvariantCulture) } else { '' }) } }); \
$r=Get-ItemProperty 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}\\0*' | Where-Object { $_.RadeonSoftwareVersion } | Select-Object -First 1; \
$o=@{ board_maker=[string]$b.Manufacturer; board=[string]$b.Product; board_version=[string]$b.Version; system_maker=[string]$c.Manufacturer; model=[string]$c.Model; laptop=($c.PCSystemType -eq 2); \
cpu=[string](Get-CimInstance Win32_Processor | Select-Object -First 1).Name; build=[int](Get-ItemProperty 'HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion').CurrentBuildNumber; radeon=[string]$r.RadeonSoftwareVersion; devices=$d }; \
ConvertTo-Json -Compress -Depth 4 -InputObject $o; exit 0";

pub fn parse_pc(text: &str) -> Option<Pc> {
    let v: Value = serde_json::from_str(text.trim().trim_start_matches('\u{feff}')).ok()?;
    let s = |v: &Value| v.as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
    let list = match &v["devices"] {
        Value::Array(a) => a.clone(),
        Value::Null => Vec::new(),
        one => vec![one.clone()],
    };
    let devices = list.iter().map(|d| Device { name: s(&d["name"]), maker: s(&d["maker"]), class: s(&d["class"]).to_uppercase(), version: s(&d["version"]), date: s(&d["date"]), id: s(&d["id"]).to_uppercase() }).filter(|d| !d.name.is_empty()).collect();
    Some(Pc { board_maker: s(&v["board_maker"]), board: s(&v["board"]), board_version: s(&v["board_version"]), system_maker: s(&v["system_maker"]), model: s(&v["model"]), laptop: v["laptop"] == true, cpu: s(&v["cpu"]), build: v["build"].as_u64().unwrap_or(0) as u32, devices, radeon: Some(s(&v["radeon"])).filter(|r| !r.is_empty()), ..Default::default() })
}

pub fn read_pc(sh: &dyn Shell, programs: &[(String, String)]) -> Result<Pc, String> {
    let o = sh.run_within("powershell", &["-NoProfile", "-NonInteractive", "-Command", PC_SCRIPT], 90)?;
    let mut pc = parse_pc(&o.stdout).ok_or("Windows did not tell which parts are in this PC.")?;
    let version = |names: &[&str]| programs.iter().find(|(n, _)| names.iter().any(|x| n.to_lowercase().starts_with(x))).map(|p| p.1.clone()).filter(|v| !v.is_empty());
    pc.amd_chipset = version(&["amd chipset software", "amd_chipset", "amd chipset drivers"]);
    pc.intel_chipset = version(&["intel(r) chipset device software", "intel® chipset device software"]);
    Ok(pc)
}

// ---------- versions ----------

fn numbers(v: &str) -> Vec<u64> {
    v.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).filter_map(|p| p.parse().ok()).collect()
}

/// Only versions that are counted the same way can be compared. A maker can have other numbers on its page than in the driver.
pub fn compare(installed: &str, newest: &str) -> Option<std::cmp::Ordering> {
    let (a, b) = (numbers(installed), numbers(newest));
    // Realtek's network drivers: 1125.21.903.2024 in Windows is 11.21.0903.2024 on a page. 25 is the chip, and Windows 10 and 11 have their own rows.
    if a.len() == 4 && b.len() == 4 && a[0] >= 1000 && a[0] / 100 == b[0] {
        return Some(a[1..].cmp(&b[1..]));
    }
    // Realtek's sound drivers: 6.0.9700.1 in Windows is 9700.1 on some pages.
    if a.len() == 4 && b.len() == 2 && a[2] >= 1000 && b[0] >= 1000 {
        return Some(a[2..].cmp(&b[..]));
    }
    (a.len() >= 2 && a.len() == b.len() && (a[0] == b[0] || a[0] < 100 && b[0] < 100 && a[0].abs_diff(b[0]) <= 2)).then(|| a.cmp(&b))
}

fn state(installed: Option<&str>, newest: Option<&str>) -> &'static str {
    match (installed, newest) {
        (_, None) => "page",
        (None, Some(_)) => "compare",
        (Some(i), Some(n)) => match compare(i, n) {
            Some(std::cmp::Ordering::Less) => "new",
            Some(_) => "ok",
            None => "compare",
        },
    }
}

/// For a maker that counts the same way on its page and in Windows, however far apart the versions are.
fn state_same(installed: Option<&str>, newest: &str) -> &'static str {
    match installed.map(numbers) {
        Some(i) if i.len() >= 2 => if i < numbers(newest) { "new" } else { "ok" },
        _ => "compare",
    }
}

/// Windows writes 32.0.16.2147 where NVIDIA says 621.47.
pub fn nvidia_version(windows: &str) -> Option<String> {
    let p: Vec<&str> = windows.split('.').collect();
    let [_, _, c, d] = p[..] else { return None };
    let all = format!("{c}{d:0>4}");
    let n = all.get(all.len().checked_sub(5)?..)?;
    n.bytes().all(|b| b.is_ascii_digit()).then(|| format!("{}.{}", &n[..3], &n[3..]))
}

// ---------- asking the makers ----------

pub trait Web: Sync {
    fn get(&self, url: &str) -> Result<String, String>;
}

pub struct Internet;
impl Web for Internet {
    fn get(&self, url: &str) -> Result<String, String> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .https_only(true)
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_global(Some(Duration::from_secs(40)))
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) Astral-Windows-Tool")
            .build()
            .into();
        let mut r = agent.get(url).header("Accept", "text/html,application/json,application/xml;q=0.9,*/*;q=0.8").header("Accept-Language", "en-US,en;q=0.9").call().map_err(|e| e.to_string())?;
        r.body_mut().with_config().limit(12 * 1024 * 1024).read_to_string().map_err(|e| e.to_string())
    }
}

/// Only these makers' addresses are ever opened.
const HOSTS: &[&str] = &["nvidia.com", "amd.com", "intel.com", "msi.com", "gigabyte.com", "asus.com", "asrock.com", "dell.com", "hp.com", "lenovo.com", "acer.com", "biostar.com.tw", "microsoft.com"];

pub fn may_open(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("").to_ascii_lowercase();
    url.bytes().all(|b| b.is_ascii_graphic() && !matches!(b, b'"' | b'\'' | b'`' | b'<' | b'>' | b'\\')) && !host.contains('@') && !host.contains(':') && HOSTS.iter().any(|h| host == *h || host.ends_with(&format!(".{h}")))
}

fn decode(t: &str) -> String {
    t.replace("&nbsp;", " ").replace("&#160;", " ").replace("&amp;", "&").replace("&reg;", "®").replace("&#174;", "®").replace("&trade;", "™").replace("&quot;", "\"").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">")
}

/// What a person reads on a page, one piece per tag.
pub fn words(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(i) = rest.find('<') {
        let t = decode(&rest[..i]).split_whitespace().collect::<Vec<_>>().join(" ");
        if !t.is_empty() {
            out.push(t);
        }
        rest = &rest[i..];
        let low: String = rest.chars().take(8).collect::<String>().to_ascii_lowercase();
        let end = if low.starts_with("<script") { "</script" } else if low.starts_with("<style") { "</style" } else if low.starts_with("<!--") { "-->" } else { ">" };
        let Some(j) = rest.get(1..).and_then(|r| r.find(end)) else { return out };
        rest = &rest[1 + j..];
        let Some(k) = rest.find('>') else { return out };
        rest = &rest[k + 1..];
    }
    let t = decode(rest).split_whitespace().collect::<Vec<_>>().join(" ");
    if !t.is_empty() {
        out.push(t);
    }
    out
}

fn date_in(t: &str) -> Option<String> {
    let t = t.trim();
    let b = t.as_bytes();
    if b.len() >= 10 && b[4] == b'-' && b[7] == b'-' && t.get(..4)?.bytes().all(|c| c.is_ascii_digit()) {
        return t.get(..10).map(String::from);
    }
    // "Dec 11, 2026", "December 11, 2026" or "Tue Dec 01, 2026"
    const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let w: Vec<String> = t.split([' ', ',']).filter(|w| !w.is_empty()).map(|w| w.to_ascii_lowercase()).collect();
    (0..w.len().saturating_sub(2)).find_map(|i| {
        let m = MONTHS.iter().position(|m| w[i].starts_with(m))? + 1;
        let (d, y) = (w[i + 1].parse::<u32>().ok().filter(|d| (1..=31).contains(d))?, w[i + 2].parse::<u32>().ok().filter(|y| (2000..=2100).contains(y))?);
        Some(format!("{y}-{m:02}-{d:02}"))
    })
}

// ---------- NVIDIA ----------

const NVIDIA_PAGE: &str = "https://www.nvidia.com/en-us/drivers/";

fn plain_name(n: &str) -> String {
    let n = n.to_lowercase().replace("(r)", "").replace("(tm)", "").replace('®', "").replace('™', "");
    n.split_whitespace().filter(|w| !matches!(*w, "nvidia" | "amd" | "ati" | "intel")).collect::<Vec<_>>().join(" ")
}

/// Every product on NVIDIA's own list: series, number and name.
pub fn nvidia_products(xml: &str) -> Vec<(u32, u32, String)> {
    let inside = |t: &str, a: &str, b: &str| t.split_once(a).and_then(|x| x.1.split_once(b)).map(|x| x.0.to_string());
    xml.split("<LookupValue ").skip(1).filter_map(|e| Some((inside(e, "ParentID=\"", "\"")?.parse().ok()?, inside(e, "<Value>", "</Value>")?.trim().parse().ok()?, decode(inside(e, "<Name>", "</Name>")?.trim())))).collect()
}

/// The numbers NVIDIA uses for this card. A few names exist both for desktops and laptops.
pub fn nvidia_numbers(products: &[(u32, u32, String)], notebooks: &[u32], card: &str, laptop: bool) -> Option<(u32, u32)> {
    // Windows also tells how much memory the card has, or that it is a cooler version. NVIDIA's list does not.
    let whole = plain_name(card);
    let short = whole.split(" with max-q").next().unwrap_or(&whole).split_whitespace().filter(|w| !w.strip_suffix("gb").is_some_and(|n| n.parse::<u32>().is_ok())).collect::<Vec<_>>().join(" ");
    let named = |want: &str| products.iter().filter(|p| plain_name(&p.2) == want).collect::<Vec<_>>();
    let mut same = named(&whole);
    if same.is_empty() {
        same = named(&short);
    }
    same.sort_by_key(|p| notebooks.contains(&p.0) != laptop);
    same.first().map(|p| (p.0, p.1))
}

fn nvidia(web: &dyn Web, pc: &Pc, d: &Device) -> Item {
    let installed = nvidia_version(&d.version);
    let mut it = Item { id: format!("nvidia-{}", d.name), group: "Graphics card".into(), title: "GeForce Game Ready Driver".into(), part: d.name.clone(), maker: "NVIDIA".into(), installed: installed.clone().or_else(|| Some(d.version.clone())), installed_date: Some(d.date.clone()).filter(|d| !d.is_empty()), page: NVIDIA_PAGE.into(), state: "page".into(), ..Default::default() };
    let ask = || -> Result<(String, String, String, String), String> {
        let list = nvidia_products(&web.get("https://www.nvidia.com/Download/API/lookupValueSearch.aspx?TypeID=3")?);
        let notebooks: Vec<u32> = nvidia_products(&web.get("https://www.nvidia.com/Download/API/lookupValueSearch.aspx?TypeID=2").unwrap_or_default()).into_iter().filter(|s| s.2.to_lowercase().contains("notebook")).map(|s| s.1).collect();
        let (series, card) = nvidia_numbers(&list, &notebooks, &d.name, pc.laptop).ok_or("the card is not on NVIDIA's list")?;
        let os = if pc.build >= 22000 { 135 } else { 57 };
        let v: Value = serde_json::from_str(&web.get(&format!("https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&psfid={series}&pfid={card}&osID={os}&languageCode=1033&beta=0&isWHQL=1&dltype=-1&dch=1&upCRD=0&sort1=0&numberOfResults=1"))?).map_err(|e| e.to_string())?;
        let i = &v["IDS"][0]["downloadInfo"];
        let s = |k: &str| i[k].as_str().unwrap_or("").to_string();
        if numbers(&s("Version")).len() != 2 {
            return Err("NVIDIA gave no version".into());
        }
        Ok((s("Version"), s("ReleaseDateTime"), s("DetailsURL"), s("DownloadURL")))
    };
    match ask() {
        Ok((version, date, page, file)) => {
            it.state = state_same(installed.as_deref(), &version).into();
            it.newest = Some(version);
            it.released = date_in(&date);
            if may_open(&page) {
                it.page = page;
            }
            it.file = Some(file).filter(|f| may_open(f));
        }
        Err(e) => it.note = Some(format!("NVIDIA's page could not be read ({e}). Open it to see the newest one.")),
    }
    it
}

// ---------- AMD ----------

const AMD: &str = "https://www.amd.com/en/support/downloads/drivers.html";

/// The driver page of a Radeon card with a name such as "AMD Radeon RX 9070 XT".
pub fn radeon_page(card: &str) -> Option<String> {
    let n = plain_name(card);
    let rest = n.strip_prefix("radeon rx ")?;
    let model: u32 = rest.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()?;
    if !(5000..10000).contains(&model) {
        return None;
    }
    let (kind, series) = ("radeon-rx", model / 1000 * 1000);
    Some(format!("{AMD}/graphics/{kind}/radeon-rx-{series}-series/amd-radeon-rx-{}.html", rest.replace(' ', "-")))
}

/// The version and date that follow a driver's name on AMD's pages.
pub fn amd_version(page: &[String], name: &str) -> Option<(String, Option<String>)> {
    let starts: Vec<usize> = page.iter().enumerate().filter(|(_, w)| w.trim_end_matches('*').trim() == name).map(|(i, _)| i).collect();
    starts.into_iter().find_map(|s| {
        let part = &page[s + 1..(s + 30).min(page.len())];
        let at = part.iter().position(|w| w == "Revision Number")?;
        let raw = part.get(at + 1)?;
        let version = raw.split_whitespace().find(|w| numbers(w).len() >= 3 && w.bytes().all(|b| b.is_ascii_digit() || b == b'.'))?.to_string();
        let date = part.iter().position(|w| w == "Release Date").and_then(|i| date_in(part.get(i + 1)?));
        Some((version, date))
    })
}

fn radeon(web: &dyn Web, pc: &Pc, d: &Device) -> Item {
    let installed = pc.radeon.clone().and_then(|r| r.split_whitespace().find(|w| numbers(w).len() >= 2).map(String::from));
    let page = radeon_page(&d.name);
    let mut it = Item { id: format!("amd-{}", d.name), group: "Graphics card".into(), title: "AMD Software: Adrenalin Edition".into(), part: d.name.clone(), maker: "AMD".into(), installed: installed.clone().or_else(|| Some(d.version.clone())), installed_date: Some(d.date.clone()).filter(|d| !d.is_empty()), page: page.clone().unwrap_or_else(|| AMD.into()), state: "page".into(), ..Default::default() };
    let Some(page) = page else {
        it.note = Some("AMD's page has a tool that finds the right driver for this one.".into());
        return it;
    };
    match web.get(&page).map(|h| amd_version(&words(&h), "AMD Software: Adrenalin Edition")) {
        Ok(Some((version, date))) => {
            it.state = state_same(installed.as_deref(), &version).into();
            it.newest = Some(version);
            it.released = date;
        }
        Ok(None) => it.note = Some("Open AMD's page to see the newest one.".into()),
        // The guess of the address can be wrong for an odd card, so the button goes to the page that always exists.
        Err(e) => it.page = { it.note = Some(format!("AMD's page could not be read ({e}). Open it to see the newest one.")); AMD.into() },
    }
    it
}

/// The chipset page that goes with a motherboard.
pub fn amd_chipset_page(board: &str, laptop: bool) -> String {
    const AM5: &[&str] = &["a620", "b650e", "b650", "x670e", "x670", "b840", "b850", "x870e", "x870"];
    const AM4: &[&str] = &["a320", "b350", "x370", "b450", "x470", "a520", "b550", "x570"];
    let b = board.to_lowercase();
    if laptop {
        return format!("{AMD}/chipsets/laptop-chipsets/amd-ryzen-and-athlon-mobile-chipset.html");
    }
    let find = |l: &[&str], s: &str| l.iter().find(|c| b.contains(**c)).map(|c| format!("{AMD}/chipsets/{s}/{c}.html"));
    find(AM5, "am5").or_else(|| find(AM4, "am4")).unwrap_or_else(|| format!("{AMD}/chipsets/am5/b650.html"))
}

fn amd_chipset(web: &dyn Web, pc: &Pc) -> Item {
    let page = amd_chipset_page(&pc.board, pc.laptop);
    let mut it = Item { id: "amd-chipset".into(), group: "Chipset".into(), title: "AMD Chipset Drivers".into(), part: pc.cpu.clone(), maker: "AMD".into(), installed: pc.amd_chipset.clone(), page: page.clone(), state: "page".into(), ..Default::default() };
    // One package is for every Ryzen, so another page of AMD's tells the same when this one does not.
    let pages = [page, format!("{AMD}/chipsets/am5/b650.html"), format!("{AMD}/chipsets/laptop-chipsets/amd-ryzen-and-athlon-mobile-chipset.html")];
    let mut why = String::new();
    for p in pages {
        match web.get(&p).map(|h| amd_version(&words(&h), "AMD Chipset Drivers")) {
            Ok(Some((version, date))) => {
                it.state = state_same(pc.amd_chipset.as_deref(), &version).into();
                it.newest = Some(version);
                it.released = date;
                it.page = p;
                break;
            }
            Ok(None) => {}
            Err(e) => why = format!(" ({e})"),
        }
    }
    it.note = match (&it.newest, &it.installed) {
        (None, _) => Some(format!("AMD's page could not be read{why}. Open it to see the newest one.")),
        (_, None) => Some("AMD's package is not installed on this PC. It gives Windows the right power settings and, on X3D processors, keeps games on the right cores.".into()),
        _ => None,
    };
    it
}

// ---------- Intel ----------

/// Newest version and date on one of Intel's download pages.
pub fn intel_version(page: &[String]) -> Option<(String, Option<String>)> {
    page.iter().enumerate().find_map(|(i, w)| {
        let n = w.strip_prefix("Version").map(str::trim)?;
        let n = if n.is_empty() { page.get(i + 1)?.as_str() } else { n };
        let v = n.split_whitespace().next().filter(|v| numbers(v).len() == 4 && v.bytes().all(|b| b.is_ascii_digit() || b == b'.'))?;
        Some((v.to_string(), page[i..(i + 12).min(page.len())].iter().find_map(|w| date_in(w))))
    })
}

fn intel(web: &dyn Web, mut it: Item) -> Item {
    match web.get(&it.page).map(|h| intel_version(&words(&h))) {
        Ok(Some((version, date))) => {
            it.state = state_same(it.installed.as_deref(), &version).into();
            it.newest = Some(version);
            it.released = date;
        }
        Ok(None) => it.note = Some("Open Intel's page to see the newest one.".into()),
        Err(e) => it.note = Some(format!("Intel's page could not be read ({e}). Open it to see the newest one.")),
    }
    it
}

fn intel_graphics_page(name: &str) -> &'static str {
    let n = plain_name(name);
    if n.contains("arc") {
        "https://www.intel.com/content/www/us/en/download/785597/intel-arc-graphics-windows.html"
    } else if n.contains("iris xe") || n.contains("uhd graphics 7") || n == "uhd graphics" {
        "https://www.intel.com/content/www/us/en/download/864990/intel-11th-14th-gen-processor-graphics-windows.html"
    } else {
        "https://www.intel.com/content/www/us/en/support/detect.html"
    }
}

// ---------- motherboards ----------

/// One driver on the motherboard's page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Offer {
    pub title: String,
    /// The heading it stands under, when the page has any.
    pub group: String,
    pub version: String,
    pub date: Option<String>,
    pub file: Option<String>,
    /// For Windows 11, as far as the page tells.
    pub eleven: bool,
    pub ten: bool,
}

/// "MAG B650 TOMAHAWK WIFI (MS-7D75)" is called MAG-B650-TOMAHAWK-WIFI in addresses.
pub fn slug(board: &str) -> String {
    let b = board.split('(').next().unwrap_or(board);
    b.split(|c: char| !c.is_ascii_alphanumeric() && c != '+' && c != '.').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-")
}

pub fn msi_offers(json: &str) -> Vec<Offer> {
    let v: Value = serde_json::from_str(json).unwrap_or_default();
    let Some(groups) = v["result"]["downloads"].as_object() else { return Vec::new() };
    groups.values().filter_map(Value::as_array).flatten().filter_map(|d| {
        let s = |k: &str| d[k].as_str().unwrap_or("").trim().to_string();
        let os = s("os").to_lowercase();
        (!s("download_title").is_empty() && !s("download_version").is_empty()).then(|| Offer { title: s("download_title"), group: s("type_title"), version: s("download_version"), date: date_in(&s("download_release")), file: Some(s("download_url")).filter(|u| may_open(u)), eleven: os.contains("win11"), ten: os.contains("win10") })
    }).collect()
}

/// Gigabyte writes each driver as Description, Version, OS, Size and Date.
pub fn gigabyte_offers(page: &[String]) -> Vec<Offer> {
    let mut out: Vec<Offer> = Vec::new();
    for (i, w) in page.iter().enumerate() {
        if w != "Description" {
            continue;
        }
        let part = &page[i + 1..(i + 16).min(page.len())];
        let end = part.iter().position(|w| w == "Description").unwrap_or(part.len());
        let part = &part[..end];
        let after = |k: &str| part.iter().position(|w| w == k).and_then(|p| part.get(p + 1)).cloned();
        let (Some(title), Some(version), Some(date)) = (part.first().cloned(), after("Version"), after("Date").and_then(|d| date_in(&d))) else { continue };
        if numbers(&version).is_empty() || title == "Version" {
            continue;
        }
        let os = part.join(" ");
        out.push(Offer { title, group: String::new(), version, date: Some(date), file: None, eleven: os.contains("Windows 11"), ten: os.contains("Windows 10") });
    }
    out
}

/// ASUS answers with groups of files. Titles end with the version and the versions of Windows.
pub fn asus_offers(json: &str) -> Vec<Offer> {
    let v: Value = serde_json::from_str(json).unwrap_or_default();
    let Some(groups) = v["Result"]["Obj"].as_array() else { return Vec::new() };
    groups.iter().filter_map(|g| Some((g["Name"].as_str().unwrap_or(""), g["Files"].as_array()?))).flat_map(|(group, files)| files.iter().filter_map(move |f| {
        let s = |k: &str| f[k].as_str().unwrap_or("").trim().to_string();
        let whole = s("Title");
        let first = whole.split("<br").next().unwrap_or("").to_string();
        let version = s("Version").trim_start_matches(|c: char| !c.is_ascii_digit()).to_string();
        if first.is_empty() || numbers(&version).len() < 2 {
            return None;
        }
        // "Realtek Audio Driver V6.0.9 for Windows 11" without what is shown elsewhere.
        let b = first.as_bytes();
        let cut = (1..b.len().saturating_sub(1)).find(|&i| b[i - 1] == b' ' && matches!(b[i], b'V' | b'v') && (b[i + 1].is_ascii_digit() || b[i + 1] == b' ' || b.get(i + 2).is_some_and(u8::is_ascii_digit))).unwrap_or(first.len());
        let title = first.get(..cut).unwrap_or(&first).split_whitespace().collect::<Vec<_>>().join(" ");
        let low = whole.to_lowercase();
        let (ten, eleven) = (low.contains("windows 10"), ["windows 11", "10/11", "10 & 11", "10 and 11", "10 / 11"].iter().any(|w| low.contains(w)));
        let file = f["DownloadUrl"]["Global"].as_str().map(|u| if u.starts_with("/pub/") { format!("https://dlcdnets.asus.com{}", u.replace(' ', "%20")) } else { u.to_string() }).filter(|u| may_open(u));
        Some(Offer { title, group: group.into(), version, date: date_in(&s("ReleaseDate").replace('/', "-")), file, eleven: eleven || !ten, ten: ten || !eleven })
    })).collect()
}

/// ASRock lists "Realtek Lan driver ver:10.72.524.2024", then Windows versions, size and date.
pub fn asrock_offers(page: &[String]) -> Vec<Offer> {
    page.iter().enumerate().filter_map(|(i, w)| {
        let (title, version) = w.split_once("ver:")?;
        let version = version.split_whitespace().next().filter(|v| numbers(v).len() >= 2)?.split('_').next()?.trim_end_matches(',').to_string();
        let part = page[i + 1..(i + 14).min(page.len())].iter().take_while(|w| !w.contains("ver:")).cloned().collect::<Vec<_>>().join(" ");
        // "2026/9/29" or "10/13/2026", sometimes right after the size.
        let date = page[i + 1..(i + 14).min(page.len())].iter().take_while(|w| !w.contains("ver:")).find_map(|w| {
            let w = w.rsplit("MB").next()?.trim();
            let p: Vec<u32> = w.split('/').map(|x| x.trim().parse().ok()).collect::<Option<_>>()?;
            match p[..] {
                [y, m, d] if y > 2000 => Some(format!("{y}-{m:02}-{d:02}")),
                [m, d, y] if y > 2000 => Some(format!("{y}-{m:02}-{d:02}")),
                _ => None,
            }
        });
        Some(Offer { title: title.trim().into(), group: String::new(), version, date, file: None, eleven: part.contains("11 64bit"), ten: part.contains("10 64bit") })
    }).collect()
}

/// What a driver on the page is for, and in which group Windows has such devices.
fn kind(title: &str, group: &str) -> Option<(&'static str, &'static str)> {
    let t = title.to_lowercase();
    let group = group.to_lowercase();
    let has = |l: &[&str]| l.iter().any(|w| t.contains(w));
    // Parts of a Windows setup, tools, and what the chip's own maker has newer.
    if has(&["tool", "utility", "raid", "preinstall", "pre-install", "chipset", "graphics", "vga", "apu", "firmware", "fw update", "console", "nahimic", "sonic", "dts", "ndis", "acx", "le audio"]) {
        return None;
    }
    if has(&["bluetooth"]) || t.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| w == "bt") {
        return Some(("Bluetooth", "BLUETOOTH"));
    }
    if has(&["wi-fi", "wifi", "wlan", "wireless"]) {
        return Some(("Wi-Fi", "NET"));
    }
    if has(&["lan", "ethernet", "network", "i225", "i226", "i219"]) {
        return Some(("Network", "NET"));
    }
    (has(&["audio"]) || group.contains("audio")).then_some(("Sound", "MEDIA")).or_else(|| group.contains("bluetooth").then_some(("Bluetooth", "BLUETOOTH"))).or_else(|| (group == "lan").then_some(("Network", "NET")))
}

/// The device in this PC that a driver on the page is for. It must be the same make and the same sort of thing.
fn device_for<'a>(devices: &'a [Device], title: &str, version: &str, kind: (&str, &str)) -> Option<&'a Device> {
    const MAKERS: &[(&str, &[&str])] = &[("realtek", &["realtek"]), ("intel", &["intel"]), ("killer", &["killer"]), ("mediatek", &["mediatek"]), ("qualcomm", &["qualcomm"]), ("marvell", &["marvell", "aquantia"]), ("aquantia", &["marvell", "aquantia"]), ("amd", &["mediatek", "amd", "qualcomm", "realtek"]), ("broadcom", &["broadcom"])];
    let t = title.to_lowercase();
    let names = MAKERS.iter().find(|m| t.contains(m.0)).map(|m| m.1);
    devices.iter().filter(|d| d.class == kind.1).find(|d| {
        let n = format!("{} {}", d.name, d.maker).to_lowercase();
        let wireless = ["wi-fi", "wifi", "wireless", "wlan", "802.11"].iter().any(|w| n.contains(w));
        let plain = ["virtual", "tap-", "vpn", "usb gbe", "nvidia", "high definition audio device"].iter().all(|w| !n.contains(w));
        // Some pages only say "Bluetooth Driver". Then the numbers must be of the same sort.
        plain && names.map_or_else(|| compare(&d.version, version).is_some(), |l| l.iter().any(|m| n.contains(m))) && (kind.1 != "NET" || wireless == (kind.0 == "Wi-Fi"))
    })
}

/// Realtek has one sound driver for chips on the board (6.0) and another for chips connected over USB (6.2 and up).
fn other_realtek(installed: &str, page: &str) -> bool {
    let on_board = |v: &str| match numbers(v)[..] {
        [6, n, _, _] => Some(n == 0),
        [n, _] if n >= 1000 => Some(true),
        _ => None,
    };
    matches!((on_board(installed), on_board(page)), (Some(a), Some(b)) if a != b)
}

/// Keeps the drivers that are for something in this PC, the newest of each.
pub fn board_items(pc: &Pc, maker: &str, page: &str, offers: &[Offer]) -> Vec<Item> {
    let mut out: Vec<(bool, Item)> = Vec::new();
    for o in offers.iter().filter(|o| if pc.build >= 22000 { o.eleven } else { o.ten }) {
        let Some(k) = kind(&o.title, &o.group) else { continue };
        let Some(d) = device_for(&pc.devices, &o.title, &o.version, k) else { continue };
        if k.0 == "Sound" && other_realtek(&d.version, &o.version) {
            continue;
        }
        let s = match state(Some(&d.version), Some(&o.version)) {
            // Other numbers, but a driver from after the release cannot be older than it.
            "compare" if o.date.as_ref().is_some_and(|r| !d.date.is_empty() && d.date >= *r) => "ok",
            s => s,
        };
        let id = format!("board-{}", k.0);
        let it = Item { id: id.clone(), group: "Motherboard".into(), title: o.title.clone(), part: d.name.clone(), maker: maker.into(), installed: Some(d.version.clone()), installed_date: Some(d.date.clone()).filter(|d| !d.is_empty()), newest: Some(o.version.clone()), released: o.date.clone(), state: s.into(), page: page.into(), file: o.file.clone(), note: (s == "compare").then(|| "The maker counts its versions in another way than Windows does, so go by the dates.".into()) };
        let alike = compare(&d.version, &o.version).is_some();
        match out.iter_mut().find(|x| x.1.id == id) {
            // The newest, but one that can be compared goes before one that cannot.
            Some(x) if (x.0, &x.1.released) < (alike, &it.released) => *x = (alike, it),
            Some(_) => {}
            None => out.push((alike, it)),
        }
    }
    out.into_iter().map(|x| x.1).collect()
}

fn first_page(web: &dyn Web, pages: &[String], read: &dyn Fn(&str) -> Vec<Offer>) -> (String, Vec<Offer>) {
    for p in pages {
        let found = web.get(p).map(|h| read(&h)).unwrap_or_default();
        if !found.is_empty() {
            return (p.clone(), found);
        }
    }
    (String::new(), Vec::new())
}

/// The motherboard or laptop maker's drivers.
fn board(web: &dyn Web, pc: &Pc) -> Vec<Item> {
    let (maker, name) = (pc.board_maker.to_lowercase(), pc.board.as_str());
    let s = slug(name);
    let system = pc.system_maker.to_lowercase();
    let only = |maker: &str, page: String, note: &str| vec![Item { id: "board".into(), group: "Motherboard".into(), title: "Sound, network and Bluetooth".into(), part: if pc.laptop || pc.board.is_empty() { pc.model.clone() } else { pc.board.clone() }, maker: maker.into(), page, state: "page".into(), note: Some(note.into()), ..Default::default() }];
    const OPEN: &str = "Astral cannot read this maker's list by itself. Open the page and take the newest sound and network drivers.";
    // A whole PC from one maker has its drivers on that maker's page, whoever made the board.
    let whole: &[(&str, &str, &str)] = &[("dell", "Dell", "https://www.dell.com/support/home/"), ("alienware", "Dell", "https://www.dell.com/support/home/"), ("hewlett", "HP", "https://support.hp.com/drivers"), ("hp", "HP", "https://support.hp.com/drivers"), ("lenovo", "Lenovo", "https://support.lenovo.com/"), ("acer", "Acer", "https://www.acer.com/support/drivers-and-manuals"), ("microsoft", "Microsoft", "https://support.microsoft.com/surface/drivers-and-firmware")];
    if let Some((_, m, p)) = whole.iter().find(|w| system.starts_with(w.0)).filter(|w| w.1 != "Microsoft" || pc.model.starts_with("Surface")) {
        return only(m, p.to_string(), "The page can find the right drivers by the PC's serial number.");
    }
    let (items, maker, page) = if maker.contains("micro-star") || maker == "msi" {
        let page = format!("https://www.msi.com/{}/{s}/support", if pc.laptop { "Laptop" } else { "Motherboard" });
        let offers = web.get(&format!("https://www.msi.com/api/v1/product/support/panel?product={s}&type=driver")).map(|j| msi_offers(&j)).unwrap_or_default();
        (board_items(pc, "MSI", &page, &offers), "MSI", page)
    } else if maker.contains("gigabyte") {
        let root = format!("https://www.gigabyte.com/Motherboard/{s}");
        let mut pages = vec![format!("{root}/support")];
        // Some boards came out more than once. The number is printed on the board, and sometimes Windows knows it.
        let n = numbers(&pc.board_version);
        if n.len() == 2 {
            pages.insert(0, format!("{root}-rev-{}{}/support", n[0], n[1]));
        }
        pages.extend(["rev-10-11", "rev-10", "rev-1x", "rev-11", "rev-12", "rev-13"].iter().map(|r| format!("{root}-{r}/support")));
        let (page, offers) = first_page(web, &pages, &|h| gigabyte_offers(&words(h)));
        let mut items = board_items(pc, "Gigabyte", &page, &offers);
        if page.contains("-rev-") && n.len() != 2 {
            items.iter_mut().for_each(|i| i.note = Some("This board exists in several revisions. Check the number in the corner of the board, and choose the same one on the page.".into()));
        }
        (items, "Gigabyte", if page.is_empty() { format!("https://www.gigabyte.com/Search?kw={}", s.replace('-', "%20")) } else { page })
    } else if maker.contains("asus") {
        let page = format!("https://www.asus.com/supportonly/{}/helpdesk_download/", name.to_lowercase().replace(' ', "%20"));
        let os = if pc.build >= 22000 { 52 } else { 45 };
        let model = name.replace(' ', "%20");
        let asks = ["asus", "rog"].map(|c| format!("https://www.asus.com/support/webapi/ProductV2/GetPDDrivers?website=global&model={model}&osid={os}&systemCode={c}"));
        let (_, offers) = first_page(web, &asks, &asus_offers);
        (board_items(pc, "ASUS", &page, &offers), "ASUS", page)
    } else if maker.contains("asrock") {
        let amd = pc.cpu.to_lowercase().contains("amd");
        let page = format!("https://www.asrock.com/mb/{}/{}/download.html", if amd { "AMD" } else { "Intel" }, name.replace(' ', "%20").replace('/', ""));
        let (found, offers) = first_page(web, &[page.clone()], &|h| asrock_offers(&words(h)));
        // Some boards have another name on the web. The list of all boards always exists.
        let own = page.replace("download.html", "index.asp");
        let page = if !found.is_empty() { found } else if web.get(&own).is_ok_and(|t| t.len() > 5000) { own } else { "https://www.asrock.com/support/index.asp?cat=Drivers".to_string() };
        (board_items(pc, "ASRock", &page, &offers), "ASRock", page)
    } else if maker.contains("biostar") {
        (Vec::new(), "Biostar", "https://www.biostar.com.tw/app/en/support/download.php".to_string())
    } else {
        return Vec::new();
    };
    if items.is_empty() { only(maker, page, OPEN) } else { items }
}

// ---------- all of it ----------

pub fn look(web: &dyn Web, pc: &Pc) -> Found {
    let cpu = pc.cpu.to_lowercase();
    let mut cards: Vec<&Device> = Vec::new();
    for d in pc.devices.iter().filter(|d| d.class == "DISPLAY") {
        if !cards.iter().any(|c| c.name == d.name) {
            cards.push(d);
        }
    }
    let items = std::thread::scope(|s| {
        let mut work: Vec<std::thread::ScopedJoinHandle<Vec<Item>>> = Vec::new();
        for d in cards {
            let n = format!("{} {}", d.name, d.maker).to_lowercase();
            // A new PC without its driver: Windows only knows who made the chip.
            if d.maker == "Microsoft" {
                let (maker, page) = if d.id.contains("VEN_10DE") { ("NVIDIA", NVIDIA_PAGE) } else if d.id.contains("VEN_1002") { ("AMD", AMD) } else if d.id.contains("VEN_8086") { ("Intel", "https://www.intel.com/content/www/us/en/support/detect.html") } else { continue };
                work.push(s.spawn(move || vec![Item { id: format!("none-{maker}"), group: "Graphics card".into(), title: "Graphics driver".into(), part: format!("{maker} graphics without its own driver"), maker: maker.into(), page: page.into(), state: "missing".into(), note: Some("Windows uses its simple driver, so games run very slowly. Install the maker's driver first of all.".into()), ..Default::default() }]));
            } else if n.contains("nvidia") {
                work.push(s.spawn(move || vec![nvidia(web, pc, d)]));
            } else if n.contains("radeon") || n.contains("advanced micro") {
                work.push(s.spawn(move || vec![radeon(web, pc, d)]));
            } else if n.contains("intel") {
                let it = Item { id: format!("intel-{}", d.name), group: "Graphics card".into(), title: "Intel Graphics Driver".into(), part: d.name.clone(), maker: "Intel".into(), installed: Some(d.version.clone()), installed_date: Some(d.date.clone()).filter(|d| !d.is_empty()), page: intel_graphics_page(&d.name).into(), state: "page".into(), ..Default::default() };
                work.push(s.spawn(move || vec![intel(web, it)]));
            }
        }
        if cpu.contains("amd") {
            work.push(s.spawn(|| vec![amd_chipset(web, pc)]));
        } else if cpu.contains("intel") {
            work.push(s.spawn(|| {
                let mut it = intel(web, Item { id: "intel-chipset".into(), group: "Chipset".into(), title: "Intel Chipset Device Software".into(), part: pc.cpu.clone(), maker: "Intel".into(), installed: pc.intel_chipset.clone(), page: "https://www.intel.com/content/www/us/en/download/19347/chipset-inf-utility.html".into(), state: "page".into(), ..Default::default() });
                if it.installed.is_none() && it.note.is_none() {
                    it.note = Some("This package is not installed here. It only tells Windows the names of the chipset's parts and gives no FPS.".into());
                }
                vec![it]
            }));
        }
        work.push(s.spawn(|| board(web, pc)));
        work.into_iter().flat_map(|w| w.join().unwrap_or_default()).collect::<Vec<_>>()
    });
    Found { board: [pc.board_maker.as_str(), pc.board.as_str()].join(" ").trim().to_string(), items }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Ordering::*;

    fn dev(class: &str, name: &str, maker: &str, version: &str, date: &str) -> Device {
        Device { name: name.into(), maker: maker.into(), class: class.into(), version: version.into(), date: date.into(), id: String::new() }
    }
    fn his_pc() -> Pc {
        Pc {
            board_maker: "Micro-Star International Co., Ltd.".into(), board: "MAG B650 TOMAHAWK WIFI (MS-7D75)".into(), cpu: "AMD Ryzen 7 7800X3D 8-Core Processor".into(), build: 26200, amd_chipset: Some("8.03.25.247".into()),
            devices: vec![
                dev("DISPLAY", "NVIDIA GeForce RTX 4080 SUPER", "NVIDIA", "32.0.15.9186", "2026-06-01"), dev("NET", "Realtek Gaming 2.5GbE Family Controller", "Realtek", "1125.21.903.2024", "2024-09-03"),
                dev("NET", "TAP-Windows Adapter V9", "TAP-Windows Provider V9", "9.24.2.601", "2019-09-27"), dev("MEDIA", "Realtek USB Audio", "Realtek Semiconductor Corp.", "6.4.0.2420", "2025-05-02"), dev("MEDIA", "NVIDIA High Definition Audio", "NVIDIA Corporation", "1.4.5.0", "2025-01-01"),
            ],
            ..Default::default()
        }
    }

    #[test]
    fn versions_are_only_compared_when_they_are_counted_alike() {
        assert_eq!(compare("591.86", "621.47"), None, "first numbers far apart need NVIDIA's own rule");
        assert_eq!(compare("8.03.25.247", "8.11.26.148"), Some(Less));
        assert_eq!(compare("26.12.1", "26.12.1"), Some(Equal));
        assert_eq!(compare("25.12.1", "26.1.1"), Some(Less));
        assert_eq!(compare("6.4.0.2420", "6.4.0.2443"), Some(Less));
        assert_eq!(compare("1125.21.903.2024", "10.79.50.1003"), None);
        assert_eq!(compare("1125.21.903.2024", "11.21.0903.2024"), Some(Equal));
        assert_eq!(compare("1125.21.903.2024", "11.29.50.0202"), Some(Less));
        assert_eq!(compare("6.0.9700.1", "10007.1"), Some(Less));
        assert_eq!(compare("6.0.10007.1", "10007.1"), Some(Equal));
        assert_eq!(compare("1.2", "1.2.3"), None);
        assert_eq!(compare("", "1.2"), None);
    }

    #[test]
    fn nvidia_numbers_are_read_from_windows_numbers() {
        assert_eq!(nvidia_version("32.0.16.2147").as_deref(), Some("621.47"));
        assert_eq!(nvidia_version("32.0.15.6636").as_deref(), Some("566.36"));
        assert_eq!(nvidia_version("31.0.15.0097").as_deref(), Some("500.97"));
        assert_eq!(nvidia_version("10.0.1"), None);
    }

    #[test]
    fn a_card_is_found_on_nvidias_list() {
        let xml = r#"<LookupValueSearch><LookupValues><LookupValue ParentID="127"><Name>GeForce RTX 4080 SUPER</Name><Value>1041</Value></LookupValue><LookupValue ParentID="101"><Name>GeForce GTX 1050</Name><Value>811</Value></LookupValue><LookupValue ParentID="102" x="1"><Name>GeForce GTX 1050</Name><Value>813</Value></LookupValue></LookupValues></LookupValueSearch>"#;
        let p = nvidia_products(xml);
        assert_eq!(p.len(), 3);
        assert_eq!(nvidia_numbers(&p, &[102], "NVIDIA GeForce RTX 4080 SUPER", false), Some((127, 1041)));
        assert_eq!(nvidia_numbers(&p, &[102], "NVIDIA GeForce GTX 1050", true), Some((102, 813)));
        assert_eq!(nvidia_numbers(&p, &[102], "NVIDIA GeForce GTX 1050", false), Some((101, 811)));
        assert_eq!(nvidia_numbers(&p, &[], "NVIDIA GeForce RTX 9999", false), None);
        assert_eq!(nvidia_numbers(&p, &[102], "NVIDIA GeForce GTX 1050 3GB", false), Some((101, 811)));
        assert_eq!(nvidia_numbers(&p, &[102], "NVIDIA GeForce GTX 1050 with Max-Q Design", true), Some((102, 813)));
    }

    #[test]
    fn the_right_amd_pages_are_chosen() {
        assert_eq!(radeon_page("AMD Radeon RX 9070 XT").unwrap(), format!("{AMD}/graphics/radeon-rx/radeon-rx-9000-series/amd-radeon-rx-9070-xt.html"));
        assert_eq!(radeon_page("AMD Radeon(TM) Graphics"), None);
        assert_eq!(radeon_page("Radeon RX 580 Series"), None);
        assert!(amd_chipset_page("ROG STRIX X670E-E GAMING WIFI", false).ends_with("am5/x670e.html"));
        assert!(amd_chipset_page("B550 AORUS ELITE V2", false).ends_with("am4/b550.html"));
        assert!(amd_chipset_page("X", true).contains("laptop"));
    }

    #[test]
    fn a_page_is_read_as_a_person_reads_it() {
        let w = words("<div><script>var a='<b>no</b>';</script><!-- <p>no</p> --><h4>AMD Chipset Drivers</h4> <strong>Revision Number</strong><div>8.11.26.148</div><b>Release Date</b><i> 2026-12-03 </i></div>&nbsp;end&amp;");
        assert_eq!(w, ["AMD Chipset Drivers", "Revision Number", "8.11.26.148", "Release Date", "2026-12-03", "end&"]);
        assert_eq!(amd_version(&w, "AMD Chipset Drivers"), Some(("8.11.26.148".into(), Some("2026-12-03".into()))));
        assert_eq!(amd_version(&w, "AMD Software: Adrenalin Edition"), None);
        assert!(words("<div").is_empty() && words("").is_empty() && words("<script>x").is_empty());
        for (t, d) in [("Tue Dec 01, 2026", Some("2026-12-01")), ("December 11, 2026", Some("2026-12-11")), ("2026-09-18 x", Some("2026-09-18")), ("May 5", None), ("", None), ("åäö åäö 2026", None)] {
            assert_eq!(date_in(t).as_deref(), d, "{t}");
        }
    }

    #[test]
    fn intels_version_is_found() {
        let w = words("<h1>Intel Arc</h1><span>Latest</span><b>Version 32.0.101.9261 WHQL Certified</b><i>December 11, 2026</i>");
        assert_eq!(intel_version(&w), Some(("32.0.101.9261".into(), Some("2026-12-11".into()))));
        assert_eq!(intel_version(&words("<b>Version history</b>")), None);
    }

    #[test]
    fn only_drivers_for_what_is_in_the_pc_are_shown() {
        let o = |title: &str, version: &str, date: &str| Offer { title: title.into(), group: String::new(), version: version.into(), date: Some(date.into()), file: None, eleven: true, ten: true };
        let offers = [o("AMD Chipset Driver", "8.03.25.247", "2026-09-18"), o("AMD WIFI Drivers", "3.05", "2026-09-18"), o("Realtek PCI-E Ethernet Drivers", "10.79.50.1003", "2025-12-10"), o("Realtek PCI-E Ethernet Drivers", "10.50.1", "2023-01-01"), o("Realtek HD Universal Driver", "6.4.0.2443", "2026-05-18"), o("Realtek Audio Driver", "6.4.0.2443", "2026-05-18"), o("MSI USB Audio FW Update Tool", "1.0", "2024-09-26")];
        let it = board_items(&his_pc(), "MSI", "https://www.msi.com/x", &offers);
        let short: Vec<_> = it.iter().map(|i| (i.id.as_str(), i.newest.as_deref().unwrap(), i.state.as_str(), i.part.as_str())).collect();
        assert_eq!(short, [("board-Network", "10.79.50.1003", "compare", "Realtek Gaming 2.5GbE Family Controller"), ("board-Sound", "6.4.0.2443", "new", "Realtek USB Audio")]);
        // A small extra package that is newer must not take the real driver's place, and a heading can tell what a vague title does not.
        let extra = [o("Realtek Audio Driver", "6.4.0.2443", "2026-05-18"), o("Realtek ACX driver for LE Audio", "2.0.11.0", "2026-08-18"), o("Realtek LAN Driver", "11.29.50.0202", "2026-01-01"), o("Realtek LAN Driver", "10.90.1.1", "2026-09-01"), o("Intel I226 LAN NDIS driver", "1.1.4.38", "2026-09-01")];
        let it = board_items(&his_pc(), "x", "https://www.msi.com/x", &extra);
        assert_eq!(it.iter().map(|i| (i.newest.as_deref().unwrap(), i.state.as_str())).collect::<Vec<_>>(), [("6.4.0.2443", "new"), ("11.29.50.0202", "new")]);
        let mut pc = his_pc();
        pc.devices = vec![dev("BLUETOOTH", "Intel(R) Wireless Bluetooth(R)", "Intel", "23.60.0.1", "2024-01-01")];
        let nameless = [o("BlueTooth Driver", "24.40.0.3", "2026-04-15")];
        assert_eq!(board_items(&pc, "x", "https://www.msi.com/x", &nameless)[0].state, "new");
        pc.devices[0].version = "1.1146.0.602".into();
        assert!(board_items(&pc, "x", "https://www.msi.com/x", &nameless).is_empty(), "MediaTek's numbers are of another sort");
        let vague = Offer { group: "On-Board Audio Drivers".into(), ..o("Realtek HD Universal Driver", "6.4.0.2443", "2026-05-18") };
        assert_eq!(board_items(&his_pc(), "x", "https://www.msi.com/x", &[vague]).len(), 1);
    }

    #[test]
    fn the_two_sound_drivers_from_realtek_are_not_mixed() {
        assert!(other_realtek("6.0.9700.1", "6.3.9600.2342") && other_realtek("6.4.0.2420", "10007.1"));
        assert!(!other_realtek("6.0.9700.1", "6.0.9927.1") && !other_realtek("6.0.9700.1", "10007.1") && !other_realtek("6.3.9600.2342", "6.4.0.2443") && !other_realtek("1.2.3", "6.0.1.1"));
    }

    #[test]
    fn gigabyte_and_asrock_lists_are_read() {
        let p = words("<b>Description</b><i>Realtek LAN Driver</i><b>Version</b><i>11.29.50.0202</i><b>OS</b><i>Windows 11 64bit</i><b>Size</b><i>12 MB</i><b>Date</b><i>Jun 24, 2026</i><b>Description</b><b>Version</b><b>OS</b><b>Size</b><b>Date</b>");
        assert_eq!(gigabyte_offers(&p), [Offer { title: "Realtek LAN Driver".into(), group: String::new(), version: "11.29.50.0202".into(), date: Some("2026-06-24".into()), file: None, eleven: true, ten: false }]);
        let p = words("<td>Intel Wireless Lan driver ver:22.2</td><td>Windows® 10 64bit</td><td>5.39MB2026/9/29</td><td>Realtek Lan driver ver:11.21.903.2024_WHQL</td><td>SHA256: ab</td><td>Windows<sup>®</sup> 11 64bit</td><td>5MB</td><td>2024/11/5</td>");
        assert_eq!(asrock_offers(&p), [Offer { title: "Intel Wireless Lan driver".into(), group: String::new(), version: "22.2".into(), date: Some("2026-09-29".into()), file: None, eleven: false, ten: true }, Offer { title: "Realtek Lan driver".into(), group: String::new(), version: "11.21.903.2024".into(), date: Some("2024-11-05".into()), file: None, eleven: true, ten: false }]);
    }

    #[test]
    fn the_answer_from_asus_is_read() {
        let o = asus_offers(r#"{"Result":{"Obj":[{"Name":"LAN","Files":[{"Title":"Intel I226 LAN driver V2.1.5.10 for Windows 11 64-bit.","Version":"2.1.5.10","ReleaseDate":"2026/03/31","DownloadUrl":{"Global":"/pub/ASUS/mb/a b.zip"}},{"Title":"Intel I225 LAN Driver V1.1.4.38 For Windows 10 64-bit.<br/>NDIS","Version":"V1.1.4.38","ReleaseDate":"2023/11/06","DownloadUrl":{"Global":"https://evil.example/x"}},{"Title":"Realtek USB Audio Driver VB6.3.9600.2342 For Windows 10/11 64-bit.","Version":"VB6.3.9600.2342","ReleaseDate":"2023/03/31"},{"Title":"Tool","Version":"","ReleaseDate":""}]}]}}"#);
        assert_eq!(o, [
            Offer { title: "Intel I226 LAN driver".into(), group: "LAN".into(), version: "2.1.5.10".into(), date: Some("2026-03-31".into()), file: Some("https://dlcdnets.asus.com/pub/ASUS/mb/a%20b.zip".into()), eleven: true, ten: false },
            Offer { title: "Intel I225 LAN Driver".into(), group: "LAN".into(), version: "1.1.4.38".into(), date: Some("2023-11-06".into()), file: None, eleven: false, ten: true },
            Offer { title: "Realtek USB Audio Driver".into(), group: "LAN".into(), version: "6.3.9600.2342".into(), date: Some("2023-03-31".into()), file: None, eleven: true, ten: true },
        ]);
        assert!(asus_offers(r#"{"Result":null,"Status":"FAIL"}"#).is_empty() && asus_offers("").is_empty());
    }

    #[test]
    fn only_the_makers_addresses_are_opened() {
        for ok in ["https://www.nvidia.com/en-us/drivers/", "https://us.download.nvidia.com/a.exe", "https://download.msi.com/dvr_exe/mb/a.zip"] {
            assert!(may_open(ok), "{ok}");
        }
        for bad in ["http://www.nvidia.com/", "https://nvidia.com.evil.example/", "https://evilnvidia.com/", "https://a@nvidia.com/", "https://evil.example/nvidia.com", "https://www.nvidia.com/'; calc", "https://www.nvidia.com:99/", "file:///c:/", ""] {
            assert!(!may_open(bad), "{bad}");
        }
    }

    struct Pages;
    impl Web for Pages {
        fn get(&self, url: &str) -> Result<String, String> {
            Ok(match url {
                u if u.ends_with("TypeID=3") => r#"<LookupValue ParentID="127"><Name>GeForce RTX 4080 SUPER</Name><Value>1041</Value></LookupValue>"#.into(),
                u if u.contains("AjaxDriverService") && u.contains("psfid=127&pfid=1041&osID=135") => r#"{"Success":"1","IDS":[{"downloadInfo":{"Version":"621.47","ReleaseDateTime":"Tue Dec 01, 2026","DetailsURL":"https://www.nvidia.com/en-us/drivers/details/1/","DownloadURL":"https://us.download.nvidia.com/a.exe"}}]}"#.into(),
                u if u.contains("amd.com") => "<h4>AMD Chipset Drivers</h4><b>Revision Number</b><i>8.11.26.148</i><b>Release Date</b><i>2026-12-03</i>".into(),
                u if u.contains("product=MAG-B650-TOMAHAWK-WIFI&type=driver") => r#"{"result":{"downloads":{"LAN Drivers":[{"download_title":"Realtek PCI-E Ethernet Drivers","download_version":"10.79.50.1003","download_release":"2025-12-10","os":"Win11 64","download_url":"https:\/\/download.msi.com\/a.zip"}],"os":["Win11 64"]}}}"#.into(),
                _ => return Err("offline".into()),
            })
        }
    }
    struct Offline;
    impl Web for Offline {
        fn get(&self, _: &str) -> Result<String, String> {
            Err("offline".into())
        }
    }

    #[test]
    fn a_whole_pc_is_looked_up() {
        let f = look(&Pages, &his_pc());
        let short: Vec<_> = f.items.iter().map(|i| (i.maker.as_str(), i.installed.as_deref().unwrap_or(""), i.newest.as_deref().unwrap_or(""), i.state.as_str())).collect();
        assert_eq!(short, [("NVIDIA", "591.86", "621.47", "new"), ("AMD", "8.03.25.247", "8.11.26.148", "new"), ("MSI", "1125.21.903.2024", "10.79.50.1003", "compare")]);
        assert!(f.items.iter().all(|i| may_open(&i.page) && i.file.as_ref().is_none_or(|f| may_open(f))));
    }

    #[test]
    fn without_answers_the_pages_are_still_there() {
        let f = look(&Offline, &his_pc());
        assert_eq!(f.items.len(), 3);
        for i in f.items {
            assert!(i.state == "page" && i.newest.is_none() && i.note.is_some() && may_open(&i.page), "{i:?}");
        }
        let odd = Pc { board_maker: "Unknown".into(), cpu: "x".into(), ..Default::default() };
        assert!(look(&Offline, &odd).items.is_empty());
        for m in ["ASUSTeK COMPUTER INC.", "Gigabyte Technology Co., Ltd.", "ASRock", "BIOSTAR Group"] {
            let f = look(&Offline, &Pc { board_maker: m.into(), board: "PRIME B650M-A WIFI II".into(), build: 26200, ..Default::default() });
            assert!(f.items.len() == 1 && may_open(&f.items[0].page), "{m}: {f:?}");
        }
    }

    #[test]
    fn a_new_pc_without_a_graphics_driver_is_told_where_to_go() {
        let mut pc = his_pc();
        pc.devices = vec![Device { id: "PCI\\VEN_10DE&DEV_2702".into(), ..dev("DISPLAY", "Microsoft Basic Display Adapter", "Microsoft", "10.0.1", "2006-06-21") }];
        let f = look(&Offline, &pc);
        assert_eq!((f.items[0].maker.as_str(), f.items[0].state.as_str()), ("NVIDIA", "missing"));
        pc.devices[0].id = "ROOT\\BASICDISPLAY".into();
        assert!(look(&Offline, &pc).items.iter().all(|i| i.group != "Graphics card"));
    }

    #[test]
    fn what_windows_tells_is_read() {
        let pc = parse_pc(r#"{"board_maker":"ASRock","board":"B650M  Pro RS","laptop":false,"build":26200,"radeon":"","devices":{"name":"AMD Radeon RX 9070 XT","class":"Display","maker":"Advanced Micro Devices, Inc.","version":"32.0.1","date":"2026-01-02"}}"#).unwrap();
        assert_eq!((pc.board.as_str(), pc.build, pc.devices.len(), pc.devices[0].class.as_str(), pc.radeon), ("B650M Pro RS", 26200, 1, "DISPLAY", None));
        assert!(parse_pc("").is_none());
    }

    /// A page can send anything. Astral closes when something panics, so nothing may.
    #[test]
    fn rubbish_never_stops_it() {
        let bits = ["<", ">", "<script", "</script>", "<!--", "-->", "&amp;", "&", "\"", "Description", "Version", " V1", "Revision Number", "Release Date", "AMD Chipset Drivers", "ver:", "2026/1/2", "2026-13", "May 5, 2026", "®", "å", "漢字", "\u{1F600}", "{", "}", "[", "]", ":", ",", "LAN", "Realtek Audio", "99999999999999999999999", "1.2.3.4", "0", " ", "\n", "ParentID=\"", "<LookupValue ", "<Value>", "</Value>", "<Name>", "</Name>", "MB", "/", "11 64bit", "Title", "Result", "Obj", "Files"];
        let mut seed = 7u64;
        let mut next = |n: usize| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed % n as u64) as usize };
        let pc = his_pc();
        for _ in 0..40_000 {
            let t: String = (0..next(24)).map(|_| bits[next(bits.len())]).collect();
            let w = words(&t);
            amd_version(&w, "AMD Chipset Drivers");
            intel_version(&w);
            date_in(&t);
            nvidia_products(&t);
            nvidia_version(&t);
            compare(&t, "1.2.3.4");
            slug(&t);
            may_open(&t);
            radeon_page(&t);
            parse_pc(&t);
            msi_offers(&t);
            asus_offers(&serde_json::json!({"Result":{"Obj":[{"Name":"LAN","Files":[{"Title":t.clone(),"Version":t.clone(),"ReleaseDate":t.clone(),"DownloadUrl":{"Global":t.clone()}}]}]}}).to_string());
            for o in [asrock_offers(&w), gigabyte_offers(&w)] {
                board_items(&pc, "x", "https://www.msi.com/", &o);
            }
        }
    }

    /// Cards and boards that many people have, against the real pages. Run by CI with [makers].
    #[test]
    #[ignore = "needs the internet"]
    fn common_parts_are_found() {
        let list = nvidia_products(&Internet.get("https://www.nvidia.com/Download/API/lookupValueSearch.aspx?TypeID=3").unwrap());
        println!("NVIDIA lists {} products", list.len());
        let pc = |board_maker: &str, board: &str, cpu: &str, d: Device| Pc { board_maker: board_maker.into(), board: board.into(), cpu: cpu.into(), build: 26200, devices: vec![d, dev("NET", "Realtek Gaming 2.5GbE Family Controller", "Realtek", "1125.21.903.2024", "2024-09-03"), dev("NET", "Intel(R) Wi-Fi 6E AX211 160MHz", "Intel", "22.1.0.1", "2022-09-03"), dev("NET", "Intel(R) Ethernet Controller I226-V", "Intel", "2.1.3.3", "2022-09-03"), dev("BLUETOOTH", "Intel(R) Wireless Bluetooth(R)", "Intel", "22.1.0.1", "2022-09-03"), dev("MEDIA", "Realtek High Definition Audio", "Realtek Semiconductor Corp.", "6.0.9000.1", "2021-09-03")], ..Default::default() };
        let mut bad = Vec::new();
        for card in ["RTX 5090", "RTX 5070 Ti", "RTX 5060", "RTX 4090", "RTX 4080 SUPER", "RTX 4070 Ti SUPER", "RTX 4060 Ti", "RTX 4060", "RTX 4070 Laptop GPU", "RTX 3080 Ti", "RTX 3060 Ti", "RTX 3060", "RTX 3050 Laptop GPU", "RTX 2070 SUPER", "RTX 2060", "GTX 1660 Ti", "GTX 1660 SUPER", "GTX 1650", "GTX 1080 Ti", "GTX 1070", "GTX 1060 6GB", "GTX 1060 3GB", "GTX 1050 Ti", "RTX 2070 with Max-Q Design", "GTX 970"] {
            let d = dev("DISPLAY", &format!("NVIDIA GeForce {card}"), "NVIDIA", "32.0.15.6000", "2025-01-01");
            let p = Pc { laptop: card.contains("Laptop") || card.contains("Max-Q"), build: 26200, ..Default::default() };
            let i = nvidia(&Internet, &p, &d);
            println!("{card:28} {:?} {:?} {:?}", i.newest, i.released, i.note);
            if i.newest.is_none() { bad.push(card.to_string()) }
        }
        for card in ["RX 9070 XT", "RX 9070", "RX 9060 XT", "RX 7900 XTX", "RX 7900 GRE", "RX 7800 XT", "RX 7600", "RX 7600 XT", "RX 6950 XT", "RX 6700 XT", "RX 6650 XT", "RX 6600", "RX 5700 XT", "RX 5600 XT", "RX 580 Series", "(TM) Graphics"] {
            let i = radeon(&Internet, &pc("x", "x", "AMD", Device::default()), &dev("DISPLAY", &format!("AMD Radeon {card}"), "Advanced Micro Devices, Inc.", "32.0.1", "2025-01-01"));
            println!("{card:28} {:?} {:?} {} {:?}", i.newest, i.released, i.page, i.note);
            if i.newest.is_none() && !card.contains("580") && !card.contains("(TM)") { bad.push(card.to_string()) }
            if Internet.get(&i.page).is_err() { bad.push(format!("page of {card}")) }
        }
        let boards = [("Micro-Star International Co., Ltd.", vec!["MPG Z790 EDGE WIFI (MS-7D91)", "MAG Z790 TOMAHAWK WIFI (MS-7D91)", "PRO Z790-A MAX WIFI (MS-7E07)", "MPG B550 GAMING PLUS (MS-7C56)", "B450 TOMAHAWK MAX (MS-7C02)", "MAG X870 TOMAHAWK WIFI (MS-7E51)", "PRO B760M-A WIFI DDR4 (MS-7D99)"]),
            ("ASUSTeK COMPUTER INC.", vec!["ROG MAXIMUS Z790 HERO", "TUF GAMING Z790-PLUS WIFI", "PRIME Z790-P WIFI", "TUF GAMING B650-PLUS WIFI", "ROG STRIX B550-F GAMING (WI-FI)", "TUF GAMING X570-PLUS (WI-FI)", "PRIME B650M-A WIFI II", "ROG STRIX X870E-E GAMING WIFI"]),
            ("Gigabyte Technology Co., Ltd.", vec!["Z790 AORUS ELITE AX", "B760M DS3H DDR4", "B650 EAGLE AX", "B550 AORUS ELITE V2", "Z790 UD AX", "X870 AORUS ELITE WIFI7", "B450 AORUS ELITE", "Z690 AORUS PRO"]),
            ("ASRock", vec!["Z790 Pro RS", "B760M Steel Legend WiFi", "X670E Steel Legend", "B550M Pro4", "B450M Pro4", "B650E PG Riptide WiFi", "B550M-ITX/ac"])];
        for (maker, names) in boards {
            for name in names {
                let low = name.to_lowercase();
                let amd = ["b450", "b550", "x570", "b650", "x670", "x870"].iter().any(|c| low.contains(c));
                let all = board(&Internet, &pc(maker, name, if amd { "AMD Ryzen" } else { "Intel Core" }, Device::default()));
                let page = all.first().map(|i| i.page.clone()).unwrap_or_default();
                let opens = Internet.get(&page).map(|t| t.len()).map_err(|e| e.to_string());
                println!("{name:36} {:?}\n{:38}{page} {opens:?}", all.iter().map(|i| format!("{} {} {}", i.id, i.newest.as_deref().unwrap_or("-"), i.state)).collect::<Vec<_>>(), "");
                if opens.is_err() { bad.push(format!("page of {name}")) }
                if all.iter().all(|i| i.newest.is_none()) { bad.push(name.to_string()) }
            }
        }
        println!("NOT FOUND: {bad:#?}");
    }

    /// Asks the real pages. Run by hand or by CI with [makers], because a maker's page can be down.
    #[test]
    #[ignore = "needs the internet"]
    fn the_makers_answer() {
        let pcs = [
            ("MSI + NVIDIA + AMD", his_pc()),
            ("Gigabyte + Radeon", Pc { board_maker: "Gigabyte Technology Co., Ltd.".into(), board: "B650 AORUS ELITE AX".into(), devices: vec![dev("DISPLAY", "AMD Radeon RX 9070 XT", "Advanced Micro Devices, Inc.", "32.0.1", "2026-01-01"), dev("NET", "Realtek PCIe 2.5GbE Family Controller", "Realtek", "1125.21.903.2024", "2024-09-03"), dev("MEDIA", "Realtek High Definition Audio", "Realtek Semiconductor Corp.", "6.0.9700.1", "2024-09-03")], radeon: Some("25.12.1".into()), ..his_pc() }),
            ("ASUS + Intel", Pc { board_maker: "ASUSTeK COMPUTER INC.".into(), board: "ROG STRIX Z790-F GAMING WIFI".into(), cpu: "Intel(R) Core(TM) i7-14700K".into(), devices: vec![dev("DISPLAY", "Intel(R) UHD Graphics 770", "Intel Corporation", "32.0.101.6000", "2025-01-01"), dev("DISPLAY", "Intel(R) Arc(TM) B580 Graphics", "Intel Corporation", "32.0.101.6000", "2025-01-01"), dev("NET", "Intel(R) Ethernet Controller I226-V", "Intel", "2.1.3.15", "2023-01-01"), dev("MEDIA", "Realtek High Definition Audio", "Realtek Semiconductor Corp.", "6.0.9700.1", "2024-09-03")], ..his_pc() }),
            ("ASRock", Pc { board_maker: "ASRock".into(), board: "B650M Pro RS WiFi".into(), devices: vec![dev("DISPLAY", "AMD Radeon RX 6600 XT", "Advanced Micro Devices, Inc.", "32.0.1", "2026-01-01"), dev("NET", "Realtek PCIe 2.5GbE Family Controller", "Realtek", "1125.21.903.2024", "2024-09-03"), dev("MEDIA", "Realtek High Definition Audio", "Realtek Semiconductor Corp.", "6.0.9700.1", "2024-09-03")], ..his_pc() }),
        ];
        for (what, pc) in pcs {
            println!("\n== {what}");
            for i in look(&Internet, &pc).items {
                println!("{:12} {:<40} has {:<20} newest {:<18} {} {:<8} {}\n             file {:?} note {:?}", i.maker, i.title, i.installed.unwrap_or_default(), i.newest.unwrap_or_default(), i.released.unwrap_or_default(), i.state, i.page, i.file, i.note);
            }
        }
        if let Ok(j) = Internet.get("https://www.asus.com/support/webapi/ProductV2/GetPDDrivers?website=global&model=ROG%20STRIX%20Z790-F%20GAMING%20WIFI&osid=52&systemCode=asus") {
            asus_offers(&j).iter().filter(|o| kind(&o.title, &o.group).is_some() || o.title.to_lowercase().contains("audio")).for_each(|o| println!("{o:?}"));
        }
        // What the ones that are hard to read really send.
        for u in ["https://www.asrock.com/mb/AMD/B650M%20Pro%20RS%20WiFi/download.html", "https://www.intel.com/content/www/us/en/download/19347/chipset-inf-utility.html"] {
            match Internet.get(u) {
                Ok(t) => {
                    let w = words(&t);
                    let near = w.iter().position(|x| x.contains("ver:") || x == "Revision Number" || x == "Realtek LAN Driver" || x.starts_with("Version ")).unwrap_or(0);
                    println!("\n-- {u}\n{} bytes, {} words, from {near}: {:?}", t.len(), w.len(), w.iter().skip(near.saturating_sub(3)).take(30).map(|x| x.chars().take(160).collect::<String>()).collect::<Vec<_>>());
                }
                Err(e) => println!("\n-- {u}\n{e}"),
            }
        }
    }
}
