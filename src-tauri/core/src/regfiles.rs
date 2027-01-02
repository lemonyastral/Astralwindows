//! Turns `.reg` files in the repository's `regfiler` folder into tweaks, one file each.
//!
//! For the owner, who does not write code: drop a file, get a switch. Such a tweak is always
//! Experimental with a warning, and goes through the same duplicate and safety rules as all others.
//! The messages are in Swedish because only the owner sees them, in the test on GitHub.

use crate::types::{Hive, RawVal};
use serde_json::{json, Value};

include!(concat!(env!("OUT_DIR"), "/regfiler.rs"));

const RISK: &str = "Astral has not tested this tweak on many PCs yet. Something in Windows or in a game can stop working as it should. Press \"Undo all changes\" to get everything back.";

/// What a `.reg` file may never touch, on top of `HARMFUL_TARGETS`. Lower case, found anywhere in `HIVE\key\name`.
const PROTECTED: &[(&str, &str)] = &[
    ("windows defender", "det rör virusskyddet"),
    ("\\securityhealth", "det rör virusskyddet"),
    ("\\wscsvc", "det rör virusskyddet"),
    ("smartscreen", "det rör SmartScreen"),
    ("windowsfirewall", "det rör brandväggen"),
    ("\\sharedaccess\\", "det rör brandväggen"),
    ("\\windowsupdate\\", "det rör Windows uppdateringar"),
    ("\\policies\\system\\enablelua", "det stänger av Windows fråga om administratör (UAC)"),
    ("\\policies\\system\\consentprompt", "det stänger av Windows fråga om administratör (UAC)"),
    ("\\policies\\system\\promptonsecuredesktop", "det stänger av Windows fråga om administratör (UAC)"),
    ("\\policies\\system\\localaccounttokenfilterpolicy", "det öppnar datorn för andra på nätverket"),
    ("\\control\\ci\\", "det rör skyddet mot farliga drivrutiner"),
    ("\\control\\deviceguard", "det rör Windows skydd av minnet"),
    ("\\control\\lsa\\", "det rör inloggningen"),
    ("\\currentversion\\winlogon\\", "Windows kan sluta starta"),
    ("\\control\\safeboot\\", "felsäkert läge kan sluta fungera"),
    ("\\session manager\\bootexecute", "Windows kan sluta starta"),
    ("\\currentversion\\run\\", "det startar ett program varje gång Windows startar"),
    ("\\currentversion\\runonce\\", "det startar ett program när Windows startar"),
    ("\\classes\\exefile\\", "program kan sluta öppnas"),
    ("\\classes\\.exe\\", "program kan sluta öppnas"),
    ("\\softwareprotectionplatform", "det rör Windows aktivering"),
    ("hklm\\sam\\", "det rör inloggningen"),
    ("hklm\\security\\", "det rör inloggningen"),
    ("hklm\\bcd", "Windows kan sluta starta"),
    ("\\control\\class\\", "värdet hör till ett visst kort i just din dator. Skicka filen till Claude, så görs den om så att den passar alla"),
    ("system\\currentcontrolset\\enum\\", "värdet hör till en viss del i just din dator. Skicka filen till Claude"),
];

/// Files are saved by Regedit (UTF-16), Notepad (UTF-8) or old programs (Windows-1252).
fn text(bytes: &[u8]) -> String {
    let wide = |b: &[u8], f: fn([u8; 2]) -> u16| String::from_utf16_lossy(&b.chunks_exact(2).map(|c| f([c[0], c[1]])).collect::<Vec<_>>());
    match bytes {
        [0xff, 0xfe, rest @ ..] => wide(rest, u16::from_le_bytes),
        [0xfe, 0xff, rest @ ..] => wide(rest, u16::from_be_bytes),
        [0xef, 0xbb, 0xbf, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| bytes.iter().map(|&b| b as char).collect()),
    }
}

/// `"text"` at the start, with `\\` and `\"`. Gives the text and what comes after it.
fn quoted(s: &str) -> Option<(String, &str)> {
    let mut out = String::new();
    let mut it = s.strip_prefix('"')?.char_indices();
    while let Some((i, c)) = it.next() {
        match c {
            '"' => return Some((out, &s[i + 2..])),
            '\\' => out.push(it.next()?.1),
            c => out.push(c),
        }
    }
    None
}

/// The part of a line before a comment, outside quotes.
fn uncommented(s: &str) -> &str {
    s.split(';').next().unwrap_or("").trim()
}

fn key(path: &str) -> Result<(Hive, String), String> {
    let mut parts: Vec<&str> = path.split('\\').map(str::trim).filter(|p| !p.is_empty()).collect();
    let root = if parts.is_empty() { String::new() } else { parts.remove(0).to_uppercase() };
    let hive = match root.as_str() {
        "HKEY_LOCAL_MACHINE" | "HKLM" => Hive::Hklm,
        "HKEY_CURRENT_USER" | "HKCU" => Hive::Hkcu,
        "HKEY_CLASSES_ROOT" | "HKCR" => {
            parts.splice(0..0, ["SOFTWARE", "Classes"]);
            Hive::Hklm
        }
        _ => return Err(format!("[{path}] går inte att använda. Nyckeln måste börja med HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER eller HKEY_CLASSES_ROOT")),
    };
    // ControlSet001 is the same place under another name, which would slip past the rules.
    if hive == Hive::Hklm && parts.len() > 1 && parts[0].eq_ignore_ascii_case("SYSTEM") {
        let set = parts[1].to_lowercase();
        if set.strip_prefix("controlset").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
            parts[1] = "CurrentControlSet";
        }
    }
    if parts.is_empty() {
        return Err(format!("[{path}] saknar en nyckel"));
    }
    if parts.iter().any(|p| p.contains(['{', '}']) && ["{network}", "{graphics}", "{nvidia}", "{amd}", "{pci-graphics}", "{pci-network}"].contains(&p.to_lowercase().as_str())) {
        return Err(format!("[{path}] innehåller ett namn som Astral använder själv"));
    }
    Ok((hive, parts.join("\\")))
}

fn value(raw: &str, old: bool) -> Result<RawVal, String> {
    if raw.starts_with('"') {
        return match quoted(raw) {
            Some((v, rest)) if uncommented(rest).is_empty() => Ok(RawVal::Str(v)),
            _ => Err("texten slutar inte med ett citattecken".into()),
        };
    }
    let raw = uncommented(raw);
    if raw == "-" {
        return Err("raden tar bort ett värde (\"=-\"). Det kan mappen inte göra. Ta bort raden".into());
    }
    let (kind, data) = raw.split_once(':').ok_or("värdet ska se ut som dword:00000001 eller \"text\"")?;
    let kind = kind.trim().to_lowercase();
    if kind == "dword" {
        return u32::from_str_radix(data.trim(), 16).map(RawVal::Dword).map_err(|_| format!("\"{}\" är inget dword-tal", data.trim()));
    }
    let bytes = data.split(',').map(str::trim).filter(|b| !b.is_empty()).map(|b| u8::from_str_radix(b, 16)).collect::<Result<Vec<u8>, _>>().map_err(|_| "hex-värdet innehåller något som inte är hex".to_string())?;
    let string = || {
        let s = if old { bytes.iter().map(|&b| b as char).collect::<String>() } else { String::from_utf16_lossy(&bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) };
        s.trim_end_matches('\0').to_string()
    };
    match kind.as_str() {
        "hex" | "hex(3)" => Ok(RawVal::Binary(bytes)),
        "hex(1)" => Ok(RawVal::Str(string())),
        "hex(2)" => Ok(RawVal::ExpandStr(string())),
        "hex(4)" => bytes.try_into().map(|b| RawVal::Dword(u32::from_le_bytes(b))).map_err(|_| "ett dword ska ha 4 delar".into()),
        "hex(b)" => bytes.try_into().map(|b| RawVal::Qword(u64::from_le_bytes(b))).map_err(|_| "ett qword ska ha 8 delar".into()),
        _ => Err(format!("typen {kind} stöds inte. Skicka filen till Claude")),
    }
}

/// The tweak's id comes from the file name. A new name is a new tweak.
fn id(title: &str) -> String {
    let plain = title.to_lowercase().chars().map(|c| match c { 'å' | 'ä' | 'á' | 'à' => 'a', 'ö' | 'ó' => 'o', 'é' | 'è' | 'ë' => 'e', 'ü' => 'u', c if c.is_ascii_alphanumeric() => c, _ => ' ' }).collect::<String>();
    format!("reg-{}", plain.split_whitespace().collect::<Vec<_>>().join("-"))
}

/// One file as an entry for the catalogue, or everything that is wrong with it.
pub fn tweak(file: &str, bytes: &[u8]) -> Result<Value, Vec<String>> {
    let mut errors = Vec::new();
    let (stem, ending) = file.rsplit_once('.').unwrap_or((file, ""));
    if !["reg", "txt"].contains(&ending.to_lowercase().as_str()) {
        return Err(vec!["Filen måste sluta med .reg".into()]);
    }
    let words = stem.replace('_', " ").split_whitespace().collect::<Vec<_>>().join(" ");
    let title: String = words.chars().take(1).flat_map(char::to_uppercase).chain(words.chars().skip(1)).collect();
    let id = id(&title);
    if id == "reg-" {
        errors.push("Filnamnet måste innehålla bokstäver eller siffror".into());
    }

    let (mut ops, mut place, mut sub, mut risk, mut old) = (Vec::new(), None, None, RISK.to_string(), false);
    // Regedit breaks long hex values over several lines with a backslash at the end.
    let mut lines: Vec<(usize, String)> = Vec::new();
    let mut open = false;
    for (n, l) in text(bytes).lines().enumerate() {
        let l = l.trim();
        // Only hex values: a comment may end with a backslash, and a key may be typed with one.
        let more = l.ends_with('\\') && !l.starts_with([';', '[']) && (open || l.contains("hex"));
        let part = if more { l.trim_end_matches('\\') } else { l };
        if open {
            lines.last_mut().unwrap().1.push_str(part);
        } else {
            lines.push((n + 1, part.to_string()));
        }
        open = more;
    }

    for (n, line) in &lines {
        let l = line.as_str();
        let mut wrong = |why: String| errors.push(format!("Rad {n}: {why}."));
        if let Some(c) = l.strip_prefix(';') {
            if let Some((k, v)) = c.split_once(':').filter(|(_, v)| !v.trim().is_empty()) {
                match k.trim().to_lowercase().as_str() {
                    "text" => sub = Some(v.trim().to_string()),
                    "risk" => risk = v.trim().to_string(),
                    _ => {}
                }
            }
        } else if l.is_empty() || l.to_lowercase().starts_with("windows registry editor") {
        } else if l.eq_ignore_ascii_case("REGEDIT4") {
            old = true;
        } else if l.starts_with("[-") {
            place = None;
            wrong(format!("{l} tar bort en hel nyckel. Det kan mappen inte göra, för det går inte att ångra"));
        } else if l.starts_with('[') {
            place = None;
            match l.rfind(']').ok_or_else(|| "nyckeln slutar inte med ]".to_string()).and_then(|e| key(&l[1..e])) {
                Ok(p) => place = Some(p),
                Err(e) => wrong(e),
            }
        } else if l.starts_with(['"', '@']) {
            let (name, rest) = match l.strip_prefix('@').map(|r| (String::new(), r)).or_else(|| quoted(l)) {
                Some(x) => x,
                None => {
                    wrong("namnet slutar inte med ett citattecken".into());
                    continue;
                }
            };
            let Some(raw) = rest.trim_start().strip_prefix('=') else {
                wrong("det saknas ett = efter namnet".into());
                continue;
            };
            let Some((hive, k)) = &place else {
                wrong("raden har ingen giltig nyckel inom [ ] ovanför sig".into());
                continue;
            };
            let full = format!("{}\\{k}\\{name}", hive.short()).to_lowercase();
            if let Some((_, why)) = PROTECTED.iter().find(|(p, _)| full.contains(p)) {
                wrong(format!("{name} är inte tillåtet: {why}"));
                continue;
            }
            // `SYSTEM\CurrentControlSet\Services\Name` itself: how a service or driver starts.
            let service = full.strip_prefix("hklm\\system\\currentcontrolset\\services\\").is_some_and(|r| r.matches('\\').count() == 1);
            if service {
                wrong("det ändrar en tjänst eller drivrutin. Skicka filen till Claude, så läggs den in på rätt sätt".into());
                continue;
            }
            if name == crate::tweaks::GAMES {
                wrong(format!("{name} är ett namn som Astral använder själv"));
                continue;
            }
            match value(raw.trim(), old) {
                Ok(v) => ops.push(json!({ "hive": hive, "key": k, "name": name, "value": v })),
                Err(e) => wrong(e),
            }
        } else {
            wrong(format!("Astral förstår inte \"{}\"", l.chars().take(60).collect::<String>()));
        }
    }
    if ops.is_empty() && errors.is_empty() {
        errors.push("Filen ändrar ingenting i registret".into());
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let sub = sub.unwrap_or_else(|| if ops.len() == 1 { "Changes one registry value".into() } else { format!("Changes {} registry values", ops.len()) });
    Ok(json!({ "id": id, "title": title, "sub": sub, "risk": risk, "category": "Experimental", "kind": "registry", "advanced": true, "requires": "restart", "tags": ["experimental", "regedit"], "ops": ops }))
}

/// The catalogue with a tweak for each file at the end.
pub fn with_files(catalogue: &str, files: &[(&str, &[u8])]) -> Result<String, Vec<String>> {
    if files.is_empty() {
        return Ok(catalogue.to_string());
    }
    let mut all: Value = serde_json::from_str(catalogue).map_err(|e| vec![format!("tweaks.json is not valid: {e}")])?;
    let mut errors = Vec::new();
    for (file, bytes) in files {
        match tweak(file, bytes) {
            Ok(t) => all["tweaks"].as_array_mut().ok_or_else(|| vec!["tweaks.json has no tweaks".to_string()])?.push(t),
            Err(e) => errors.extend(e.into_iter().map(|e| format!("regfiler/{file}: {e}"))),
        }
    }
    if errors.is_empty() { Ok(all.to_string()) } else { Err(errors) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tweaks::{Action, Catalogue, EMBEDDED};

    fn ops(body: &str) -> Vec<(Hive, String, String, RawVal)> {
        let text = with_files(r#"{"categories":["Experimental"],"tweaks":[]}"#, &[("my_test.reg", body.as_bytes())]).unwrap();
        let cat = Catalogue::parse(&text).unwrap();
        let Action::Registry(o) = &cat.tweaks[0].action else { panic!() };
        o.iter().map(|o| (o.hive, o.key.clone(), o.name.clone(), o.value.clone())).collect()
    }
    fn wrong(body: &str) -> String {
        tweak("x.reg", body.as_bytes()).unwrap_err().join(" | ")
    }

    #[test]
    fn every_kind_of_value_is_read_as_regedit_does() {
        let got = ops("Windows Registry Editor Version 5.00\r\n\r\n; ends with \\\r\n[HKEY_CURRENT_USER\\Software\\My; App]\r\n@=\"a \\\"b\\\" C:\\\\x;y\" ; why\r\n\"n;\\\\\"=dword:00000010 ; sixteen\r\n\"h\"=hex:90,12,\\\r\n  03,80\r\n\"e\"=hex(2):25,00,61,00,00,00\r\n\"q\"=hex(b):01,00,00,00,00,00,00,00\r\n[HKEY_CLASSES_ROOT\\.abc]\r\n\"s\"=\"\"\r\n[HKLM\\SYSTEM\\ControlSet001\\Control\\Test\\]\r\n\"t\"=dword:ffffffff");
        let k = "Software\\My; App".to_string();
        let cu = |n: &str, v| (Hive::Hkcu, k.clone(), n.to_string(), v);
        assert_eq!(got, vec![
            cu("", RawVal::Str("a \"b\" C:\\x;y".into())),
            cu("n;\\", RawVal::Dword(16)),
            cu("h", RawVal::Binary(vec![0x90, 0x12, 3, 0x80])),
            cu("e", RawVal::ExpandStr("%a".into())),
            cu("q", RawVal::Qword(1)),
            (Hive::Hklm, "SOFTWARE\\Classes\\.abc".into(), "s".into(), RawVal::Str("".into())),
            (Hive::Hklm, "SYSTEM\\CurrentControlSet\\Control\\Test".into(), "t".into(), RawVal::Dword(u32::MAX)),
        ]);
    }

    #[test]
    fn a_file_saved_by_regedit_becomes_a_tweak_with_a_warning() {
        let body = "Windows Registry Editor Version 5.00\r\n; Text: Åäö\r\n[HKEY_CURRENT_USER\\A]\r\n\"b\"=dword:1\r\n";
        let bytes: Vec<u8> = [0xff, 0xfe].into_iter().chain(body.encode_utf16().flat_map(u16::to_le_bytes)).collect();
        let t = tweak("snabbare_Menyer på.reg", &bytes).unwrap();
        assert_eq!((t["id"].as_str(), t["title"].as_str(), t["sub"].as_str()), (Some("reg-snabbare-menyer-pa"), Some("Snabbare Menyer på"), Some("Åäö")));
        assert!(!t["risk"].as_str().unwrap().is_empty() && t["advanced"] == true);
        assert!(tweak("photo.png", &bytes).is_err() && tweak("åäö!.reg", &bytes).is_ok() && tweak("!.reg", &bytes).is_err());
    }

    #[test]
    fn what_cannot_be_undone_or_is_off_limits_is_refused() {
        for (body, why) in [
            ("[-HKEY_CURRENT_USER\\A]", "hel nyckel"),
            ("[HKCU\\A]\n\"b\"=-", "tar bort ett värde"),
            ("[HKCU\\A]\n\"b\"=hex(7):00,00", "stöds inte"),
            ("[HKEY_USERS\\S-1-5\\A]\n\"b\"=dword:1", "måste börja med"),
            ("\"b\"=dword:1", "ingen giltig nyckel"),
            ("[HKCU\\A]\nreg add", "förstår inte"),
            ("[HKCU\\A]\n\"b\"=dword:xyz", "dword-tal"),
            ("[HKCU\\A]", "ändrar ingenting"),
            ("[HKLM\\SYSTEM\\ControlSet002\\Services\\\\disk]\n\"Start\"=dword:4", "tjänst"),
            ("[HKLM\\SOFTWARE\\WOW6432Node\\Policies\\Microsoft\\Windows Defender]\n\"b\"=dword:1", "virusskyddet"),
            ("[HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Policies\\System]\n\"EnableLUA\"=dword:0", "UAC"),
            ("[HKLM\\SYSTEM\\CurrentControlSet\\Control\\Class\\{x}\\0000]\n\"b\"=dword:1", "just din dator"),
        ] {
            assert!(wrong(body).contains(why), "{body}: {}", wrong(body));
        }
    }

    #[test]
    fn the_same_rules_apply_as_for_all_other_tweaks() {
        let check = |body: &str| Catalogue::parse(&with_files(EMBEDDED, &[("New one.reg", body.as_bytes())]).unwrap()).err().unwrap_or_default().join(" | ");
        assert_eq!(check("[HKCU\\Software\\AstralTest]\n\"b\"=dword:1"), "");
        assert!(check("[HKCU\\control panel\\keyboard]\n\"initialkeyboardindicators\"=\"2\"").contains("Duplicate target"));
        assert!(check("[HKLM\\SYSTEM\\ControlSet001\\Control\\GraphicsDrivers]\n\"TdrDelay\"=dword:1").contains("not allowed"));
    }
}
