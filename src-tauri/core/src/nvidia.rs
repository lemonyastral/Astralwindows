//! NVIDIA driver profiles, the ones NVIDIA Profile Inspector edits: read a `.nip` file, apply it, put the old values back.
//!
//! The driver itself is reached through [`Drs`], so everything except the raw calls is tested on any OS.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Number(u32),
    Text(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Setting {
    pub id: u32,
    pub name: String,
    pub value: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub name: String,
    pub apps: Vec<String>,
    pub settings: Vec<Setting>,
}

/// What the driver has for one setting in one profile.
#[derive(Clone, Debug, PartialEq)]
pub struct Current {
    pub value: Value,
    /// Set in this very profile by a person or a program, not by NVIDIA and not inherited.
    pub custom: bool,
}

pub trait Drs {
    /// The driver's profile with this name, or else the one one of the programs belongs to. Gives the profile's real name.
    fn find(&mut self, name: &str, apps: &[String]) -> Result<Option<String>, String>;
    fn create(&mut self, name: &str, apps: &[String]) -> Result<(), String>;
    fn delete(&mut self, name: &str) -> Result<(), String>;
    fn get(&mut self, profile: &str, id: u32) -> Result<Option<Current>, String>;
    fn set(&mut self, profile: &str, id: u32, value: &Value) -> Result<(), String>;
    /// Back to what NVIDIA ships for this profile, or nothing at all.
    fn reset(&mut self, profile: &str, id: u32) -> Result<(), String>;
    /// Nothing counts until this has worked.
    fn save(&mut self) -> Result<(), String>;
}

// ---------- the shipped profiles ----------

/// The driver's own name for its settings for all games.
const BASE: &str = "Base Profile";

#[derive(Deserialize)]
struct Shipped {
    id: String,
    title: String,
    by: String,
    profile: String,
    apps: Vec<String>,
    settings: Vec<(u32, u32, String)>,
}

fn shipped() -> Vec<Shipped> {
    #[derive(Deserialize)]
    struct File {
        profiles: Vec<Shipped>,
    }
    serde_json::from_str::<File>(include_str!("../catalogue/nvidia_profiles.json")).expect("the shipped NVIDIA profiles are valid").profiles
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Line {
    pub name: String,
    pub value: String,
}

/// One row on the page.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Item {
    /// The id of a shipped profile, or `file:<profile name>`.
    pub id: String,
    pub title: String,
    pub by: String,
    pub on: bool,
    pub settings: Vec<Line>,
}

fn line(s: &Setting) -> Line {
    let name = if s.name.trim().is_empty() { format!("Setting 0x{:08X}", s.id) } else { s.name.clone() };
    let value = match &s.value {
        Value::Number(n) if *n > 0xFFFF => format!("0x{n:08X}"),
        Value::Number(n) => n.to_string(),
        Value::Text(t) => t.clone(),
    };
    Line { name, value }
}

fn to_profile(s: &Shipped) -> Profile {
    Profile { name: s.profile.clone(), apps: s.apps.clone(), settings: s.settings.iter().map(|(id, v, n)| Setting { id: *id, name: n.clone(), value: Value::Number(*v) }).collect() }
}

// ---------- .nip files ----------

/// Holds the id of one exact graphics card, so the value from another PC is wrong here.
const PREFERRED_GPU: u32 = 0x20D0_F3E6;

fn tag<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let start = text.find(&format!("<{name}>"))? + name.len() + 2;
    let end = text[start..].find(&format!("</{name}>"))? + start;
    Some(&text[start..end])
}

fn each<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    let (open, close) = (format!("<{name}>"), format!("</{name}>"));
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(a) = rest.find(&open) {
        let body = &rest[a + open.len()..];
        let Some(b) = body.find(&close) else { break };
        out.push(&body[..b]);
        rest = &body[b + close.len()..];
    }
    out
}

fn plain(t: &str) -> String {
    t.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&").trim().to_string()
}

/// Files from Profile Inspector are UTF-16, but people save them as UTF-8 too.
pub fn decode_nip(bytes: &[u8]) -> Result<String, String> {
    let units = |b: &[u8], f: fn([u8; 2]) -> u16| b.chunks_exact(2).map(|c| f([c[0], c[1]])).collect::<Vec<_>>();
    match bytes {
        [0xFF, 0xFE, rest @ ..] => String::from_utf16(&units(rest, u16::from_le_bytes)).map_err(|_| BAD.to_string()),
        [0xFE, 0xFF, rest @ ..] => String::from_utf16(&units(rest, u16::from_be_bytes)).map_err(|_| BAD.to_string()),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8(rest.to_vec()).map_err(|_| BAD.to_string()),
        _ => String::from_utf8(bytes.to_vec()).map_err(|_| BAD.to_string()),
    }
}

const BAD: &str = "This is not a profile from NVIDIA Profile Inspector.";

/// The profiles in the file, and how many settings had to be left out.
pub fn parse_nip(text: &str) -> Result<(Vec<Profile>, usize), String> {
    let mut left_out = 0;
    let mut out = Vec::new();
    for p in each(text, "Profile") {
        let name = plain(tag(p, "ProfileName").unwrap_or_default());
        if name.is_empty() || name.encode_utf16().count() > 1000 {
            return Err(BAD.into());
        }
        let apps = tag(p, "Executeables").map(|a| each(a, "string").into_iter().map(plain).filter(|a| !a.is_empty() && a.len() < 1000).collect()).unwrap_or_default();
        let mut settings: Vec<Setting> = Vec::new();
        for s in each(p, "ProfileSetting") {
            let id = tag(s, "SettingID").and_then(|t| t.trim().parse().ok()).ok_or(BAD)?;
            let raw = plain(tag(s, "SettingValue").unwrap_or_default());
            let value = match tag(s, "ValueType").map(str::trim) {
                None | Some("Dword") => raw.parse().ok().map(Value::Number),
                Some("String") if raw.encode_utf16().count() < 2000 => Some(Value::Text(raw)),
                _ => None,
            };
            match value {
                Some(value) if id != PREFERRED_GPU && !settings.iter().any(|x| x.id == id) => settings.push(Setting { id, name: plain(tag(s, "SettingNameInfo").unwrap_or_default()), value }),
                _ => left_out += 1,
            }
        }
        if !settings.is_empty() {
            out.push(Profile { name, apps, settings });
        }
    }
    if out.is_empty() {
        return Err(BAD.into());
    }
    Ok((out, left_out))
}

// ---------- what was there before ----------

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Before {
    title: String,
    by: String,
    /// Astral made this profile, so undo removes it.
    created: bool,
    /// `None`: NVIDIA's own value, or no value.
    values: BTreeMap<u32, Option<Value>>,
    now: BTreeMap<u32, (String, Value)>,
}

type Store = BTreeMap<String, Before>;

fn load(path: &Path) -> Result<Store, String> {
    match std::fs::read_to_string(path) {
        Ok(t) => serde_json::from_str(&t).map_err(|e| format!("Astral's list of NVIDIA changes is damaged: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Store::new()),
        Err(e) => Err(format!("Could not read Astral's list of NVIDIA changes: {e}")),
    }
}

fn store(path: &Path, s: &Store) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("Could not save the old NVIDIA values, so nothing was changed: {e}");
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(fail)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(s).unwrap_or_default()).map_err(fail)?;
    std::fs::rename(tmp, path).map_err(fail)
}

/// The shipped profiles, and any from files that are on.
pub fn list(path: &Path) -> Result<Vec<Item>, String> {
    let s = load(path)?;
    let mut items: Vec<Item> = shipped()
        .iter()
        .map(|p| Item { id: p.id.clone(), title: p.title.clone(), by: p.by.clone(), on: s.values().any(|b| b.title == p.title && b.by == p.by), settings: to_profile(p).settings.iter().map(line).collect() })
        .collect();
    for (name, b) in &s {
        if !items.iter().any(|i| i.title == b.title && i.by == b.by) {
            items.push(Item { id: format!("file:{name}"), title: b.title.clone(), by: b.by.clone(), on: true, settings: b.now.iter().map(|(id, (n, v))| line(&Setting { id: *id, name: n.clone(), value: v.clone() })).collect() });
        }
    }
    Ok(items)
}

/// Gives how many settings this driver did not take.
fn apply_one(d: &mut dyn Drs, path: &Path, p: &Profile, title: &str, by: &str) -> Result<usize, String> {
    // A profile that is on already is taken away first, so that no value of the old one stays behind.
    let found = d.find(&p.name, &p.apps)?;
    if let Some(name) = &found {
        if load(path)?.contains_key(name) {
            undo(d, path, name)?;
        }
    }
    let found = d.find(&p.name, &p.apps)?;
    // The profile for all games comes with the driver. A new one with its name would do nothing.
    if found.is_none() && p.apps.is_empty() && p.name == BASE {
        return Err("The NVIDIA driver did not show its settings for all games.".into());
    }
    let name = found.clone().unwrap_or_else(|| p.name.clone());
    let mut b = Before { title: title.into(), by: by.into(), created: found.is_none(), ..Default::default() };
    for s in &p.settings {
        let old = if found.is_some() { d.get(&name, s.id)? } else { None };
        b.values.insert(s.id, old.filter(|c| c.custom).map(|c| c.value));
        b.now.insert(s.id, (s.name.clone(), s.value.clone()));
    }
    let mut all = load(path)?;
    all.insert(name.clone(), b);
    store(path, &all)?;

    let mut refused = Vec::new();
    let result = (|| {
        if found.is_none() {
            d.create(&name, &p.apps)?;
        }
        for s in &p.settings {
            if d.set(&name, s.id, &s.value).is_err() {
                refused.push(s.id);
            }
        }
        if refused.len() == p.settings.len() {
            return Err("The NVIDIA driver did not take any of the settings.".to_string());
        }
        d.save()
    })();
    let mut all = load(path)?;
    if result.is_err() {
        all.remove(&name);
    } else if let Some(b) = all.get_mut(&name) {
        for id in &refused {
            b.values.remove(id);
            b.now.remove(id);
        }
    }
    store(path, &all)?;
    result.map(|_| refused.len())
}

/// Turns on one of the shipped profiles.
pub fn apply(d: &mut dyn Drs, path: &Path, id: &str) -> Result<usize, String> {
    let all = shipped();
    let p = all.iter().find(|p| p.id == id).ok_or("Unknown profile.")?;
    apply_one(d, path, &to_profile(p), &p.title, &p.by)
}

/// Turns on everything in a `.nip` file. Gives how many settings were left out or refused.
pub fn apply_file(d: &mut dyn Drs, path: &Path, bytes: &[u8]) -> Result<(Vec<String>, usize), String> {
    let (profiles, mut skipped) = parse_nip(&decode_nip(bytes)?)?;
    let mut names = Vec::new();
    for p in &profiles {
        skipped += apply_one(d, path, p, &p.name, "your file")?;
        names.push(p.name.clone());
    }
    Ok((names, skipped))
}

/// Puts the driver's old values back for one of Astral's changed profiles.
fn undo(d: &mut dyn Drs, path: &Path, name: &str) -> Result<(), String> {
    let mut all = load(path)?;
    let Some(b) = all.get(name).cloned() else { return Ok(()) };
    // After a new driver the profile can be gone, and then there is nothing to put back.
    if d.find(name, &[])?.is_some() {
        if b.created {
            d.delete(name)?;
        } else {
            for (id, old) in &b.values {
                match old {
                    Some(v) => d.set(name, *id, v)?,
                    None => d.reset(name, *id)?,
                }
            }
        }
        d.save()?;
    }
    all.remove(name);
    store(path, &all)
}

pub fn turn_off(d: &mut dyn Drs, path: &Path, id: &str) -> Result<(), String> {
    let on = load(path)?;
    let item = list(path)?.into_iter().find(|i| i.id == id && i.on).ok_or("This profile is not on.")?;
    for (name, _) in on.iter().filter(|(n, b)| id.strip_prefix("file:").map_or(b.title == item.title && b.by == item.by, |f| f == *n)) {
        undo(d, path, name)?;
    }
    Ok(())
}

pub fn anything_on(path: &Path) -> bool {
    load(path).is_ok_and(|s| !s.is_empty())
}

pub fn undo_all(d: &mut dyn Drs, path: &Path) -> Result<usize, String> {
    let names: Vec<String> = load(path)?.into_keys().collect();
    for n in &names {
        undo(d, path, n)?;
    }
    Ok(names.len())
}

// ---------- the driver ----------

/// Sizes and names from NVIDIA's public `nvapi.h` (MIT).
#[allow(dead_code)]
mod abi {
    pub const TEXT: usize = 2048;
    pub type Text = [u16; TEXT];

    #[repr(C)]
    pub struct Setting {
        pub version: u32,
        pub name: Text,
        pub id: u32,
        pub kind: u32,
        pub location: u32,
        pub is_current_predefined: u32,
        pub is_predefined_valid: u32,
        pub predefined: [u32; 1025],
        pub current: [u32; 1025],
    }
    #[repr(C)]
    pub struct Application {
        pub version: u32,
        pub is_predefined: u32,
        pub name: Text,
        pub friendly_name: Text,
        pub launcher: Text,
    }
    #[repr(C)]
    pub struct Profile {
        pub version: u32,
        pub name: Text,
        pub gpu_support: u32,
        pub is_predefined: u32,
        pub apps: u32,
        pub settings: u32,
    }
    pub const fn version<T>(v: u32) -> u32 {
        std::mem::size_of::<T>() as u32 | v << 16
    }
}

#[cfg(windows)]
pub use driver::Driver;

#[cfg(windows)]
mod driver {
    use super::{abi, Current, Drs, Value};
    use std::ffi::c_void;

    type Ptr = *mut c_void;
    type Query = unsafe extern "C" fn(u32) -> *const c_void;

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryExW(name: *const u16, file: isize, flags: u32) -> isize;
        fn GetProcAddress(module: isize, name: *const u8) -> *const c_void;
    }

    const NOT_FOUND: [i32; 3] = [-160, -163, -166]; // setting, profile, program

    pub struct Driver {
        query: Query,
        session: Ptr,
    }

    fn text(s: &str) -> Box<abi::Text> {
        let mut t = Box::new([0u16; abi::TEXT]);
        for (a, b) in t.iter_mut().zip(s.encode_utf16().take(abi::TEXT - 1)) {
            *a = b;
        }
        t
    }
    fn from_text(t: &[u16]) -> String {
        String::from_utf16_lossy(&t[..t.iter().position(|c| *c == 0).unwrap_or(t.len())])
    }
    /// All of these structures are plain numbers, for which all zeroes is a valid value.
    fn zeroed<T>() -> Box<T> {
        // SAFETY: only used with the structures in `abi`.
        unsafe { Box::new(std::mem::zeroed()) }
    }

    impl Driver {
        pub fn open() -> Result<Driver, String> {
            let none = "No NVIDIA driver was found on this PC.".to_string();
            let name: Vec<u16> = "nvapi64.dll\0".encode_utf16().collect();
            const ONLY_SYSTEM32: u32 = 0x800;
            // SAFETY: a null-terminated name; the function has had this signature since the first NVAPI.
            let query: Query = unsafe {
                let m = LoadLibraryExW(name.as_ptr(), 0, ONLY_SYSTEM32);
                if m == 0 {
                    return Err(none);
                }
                let f = GetProcAddress(m, b"nvapi_QueryInterface\0".as_ptr());
                if f.is_null() {
                    return Err(none);
                }
                std::mem::transmute(f)
            };
            let mut d = Driver { query, session: std::ptr::null_mut() };
            // SAFETY: signatures as in nvapi.h.
            unsafe {
                let init: unsafe extern "C" fn() -> i32 = std::mem::transmute(d.function(0x0150_E828)?);
                if init() != 0 {
                    return Err("No NVIDIA graphics card was found on this PC.".into());
                }
                let create: unsafe extern "C" fn(*mut Ptr) -> i32 = std::mem::transmute(d.function(0x0694_D52E)?);
                let mut session = std::ptr::null_mut();
                d.check(create(&mut session))?;
                d.session = session;
                let load: unsafe extern "C" fn(Ptr) -> i32 = std::mem::transmute(d.function(0x375D_BD6B)?);
                d.check(load(session))?;
            }
            Ok(d)
        }

        fn function(&self, id: u32) -> Result<*const c_void, String> {
            // SAFETY: gives null for an unknown id.
            let f = unsafe { (self.query)(id) };
            if f.is_null() { Err("This NVIDIA driver is too old for profiles.".into()) } else { Ok(f) }
        }

        fn check(&self, status: i32) -> Result<(), String> {
            match status {
                0 => Ok(()),
                -137 => Err("The NVIDIA driver only takes changes from an administrator.".into()),
                n => Err(format!("The NVIDIA driver answered with error {n}.")),
            }
        }

        fn profile(&self, name: &str) -> Result<Option<Ptr>, String> {
            let n = text(name);
            let mut p = std::ptr::null_mut();
            // SAFETY: signature as in nvapi.h; the name is a full-size buffer.
            let s = unsafe {
                let f: unsafe extern "C" fn(Ptr, *const u16, *mut Ptr) -> i32 = std::mem::transmute(self.function(0x7E4A_9A0B)?);
                f(self.session, n.as_ptr(), &mut p)
            };
            if NOT_FOUND.contains(&s) {
                return Ok(None);
            }
            self.check(s).map(|_| Some(p))
        }
        fn must(&self, name: &str) -> Result<Ptr, String> {
            self.profile(name)?.ok_or_else(|| format!("The NVIDIA driver has no profile named \"{name}\"."))
        }
        /// Functions that take a profile and a setting id and give nothing back.
        fn by_id(&self, function: u32, profile: Ptr, id: u32) -> Result<i32, String> {
            // SAFETY: signature as in nvapi.h.
            unsafe {
                let f: unsafe extern "C" fn(Ptr, Ptr, u32) -> i32 = std::mem::transmute(self.function(function)?);
                Ok(f(self.session, profile, id))
            }
        }
    }

    impl Drop for Driver {
        fn drop(&mut self) {
            if self.session.is_null() {
                return;
            }
            if let Ok(f) = self.function(0xDAD9_CFF8) {
                // SAFETY: signature as in nvapi.h, and the session is not used again.
                unsafe {
                    let f: unsafe extern "C" fn(Ptr) -> i32 = std::mem::transmute(f);
                    f(self.session);
                }
            }
        }
    }

    impl Drs for Driver {
        fn find(&mut self, name: &str, apps: &[String]) -> Result<Option<String>, String> {
            if self.profile(name)?.is_some() {
                return Ok(Some(name.into()));
            }
            for app in apps {
                let n = text(app);
                let mut p = std::ptr::null_mut();
                let mut a = zeroed::<abi::Application>();
                a.version = abi::version::<abi::Application>(1);
                // SAFETY: signatures as in nvapi.h; versions and sizes are set.
                unsafe {
                    let f: unsafe extern "C" fn(Ptr, *const u16, *mut Ptr, *mut abi::Application) -> i32 = std::mem::transmute(self.function(0xEEE5_66B2)?);
                    if f(self.session, n.as_ptr(), &mut p, &mut *a) != 0 {
                        continue;
                    }
                    let mut i = zeroed::<abi::Profile>();
                    i.version = abi::version::<abi::Profile>(1);
                    let f: unsafe extern "C" fn(Ptr, Ptr, *mut abi::Profile) -> i32 = std::mem::transmute(self.function(0x61CD_6FD6)?);
                    self.check(f(self.session, p, &mut *i))?;
                    return Ok(Some(from_text(&i.name)));
                }
            }
            Ok(None)
        }

        fn create(&mut self, name: &str, apps: &[String]) -> Result<(), String> {
            let mut i = zeroed::<abi::Profile>();
            i.version = abi::version::<abi::Profile>(1);
            i.name = *text(name);
            let mut p = std::ptr::null_mut();
            // SAFETY: signatures as in nvapi.h; versions and sizes are set.
            unsafe {
                let f: unsafe extern "C" fn(Ptr, *mut abi::Profile, *mut Ptr) -> i32 = std::mem::transmute(self.function(0xCC17_6068)?);
                self.check(f(self.session, &mut *i, &mut p))?;
                let f: unsafe extern "C" fn(Ptr, Ptr, *mut abi::Application) -> i32 = std::mem::transmute(self.function(0x4347_A9DE)?);
                for app in apps {
                    let mut a = zeroed::<abi::Application>();
                    a.version = abi::version::<abi::Application>(1);
                    a.name = *text(app);
                    self.check(f(self.session, p, &mut *a))?;
                }
            }
            Ok(())
        }

        fn delete(&mut self, name: &str) -> Result<(), String> {
            let p = self.must(name)?;
            // SAFETY: signature as in nvapi.h.
            let s = unsafe {
                let f: unsafe extern "C" fn(Ptr, Ptr) -> i32 = std::mem::transmute(self.function(0x1709_3206)?);
                f(self.session, p)
            };
            self.check(s)
        }

        fn get(&mut self, profile: &str, id: u32) -> Result<Option<Current>, String> {
            let p = self.must(profile)?;
            let mut v = zeroed::<abi::Setting>();
            v.version = abi::version::<abi::Setting>(1);
            // SAFETY: signature as in nvapi.h; version and size are set.
            let s = unsafe {
                let f: unsafe extern "C" fn(Ptr, Ptr, u32, *mut abi::Setting) -> i32 = std::mem::transmute(self.function(0x73BF_8338)?);
                f(self.session, p, id, &mut *v)
            };
            if NOT_FOUND.contains(&s) {
                return Ok(None);
            }
            self.check(s)?;
            let value = match v.kind {
                0 => Value::Number(v.current[0]),
                2 | 3 => Value::Text(from_text(&v.current.iter().flat_map(|n| [*n as u16, (*n >> 16) as u16]).collect::<Vec<_>>())),
                // A kind Astral never writes, so it cannot be one that has to be put back.
                _ => return Ok(None),
            };
            Ok(Some(Current { value, custom: v.location == 0 && v.is_current_predefined == 0 }))
        }

        fn set(&mut self, profile: &str, id: u32, value: &Value) -> Result<(), String> {
            let p = self.must(profile)?;
            let mut v = zeroed::<abi::Setting>();
            v.version = abi::version::<abi::Setting>(1);
            v.id = id;
            match value {
                Value::Number(n) => v.current[0] = *n,
                Value::Text(t) => {
                    v.kind = 3;
                    for (a, c) in v.current.iter_mut().zip(text(t).chunks_exact(2)) {
                        *a = c[0] as u32 | (c[1] as u32) << 16;
                    }
                }
            }
            // SAFETY: signature as in nvapi.h; version and size are set.
            let s = unsafe {
                let f: unsafe extern "C" fn(Ptr, Ptr, *mut abi::Setting) -> i32 = std::mem::transmute(self.function(0x577D_D202)?);
                f(self.session, p, &mut *v)
            };
            self.check(s)
        }

        fn reset(&mut self, profile: &str, id: u32) -> Result<(), String> {
            let p = self.must(profile)?;
            // NVIDIA's own value when it has one for this profile, otherwise the setting is simply taken out.
            if self.by_id(0x53F0_381E, p, id)? == 0 {
                return Ok(());
            }
            match self.by_id(0xE4A2_6362, p, id)? {
                s if NOT_FOUND.contains(&s) => Ok(()),
                s => self.check(s),
            }
        }

        fn save(&mut self) -> Result<(), String> {
            // SAFETY: signature as in nvapi.h.
            let s = unsafe {
                let f: unsafe extern "C" fn(Ptr) -> i32 = std::mem::transmute(self.function(0xFCBC_7E14)?);
                f(self.session)
            };
            self.check(s)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::path::PathBuf;

    #[derive(Default)]
    struct Fake {
        /// profile -> setting -> (value, custom)
        now: HashMap<String, HashMap<u32, Current>>,
        apps: HashMap<String, String>,
        saved: usize,
        refuse: Vec<u32>,
        fail_save: bool,
    }
    impl Drs for Fake {
        fn find(&mut self, name: &str, apps: &[String]) -> Result<Option<String>, String> {
            if self.now.contains_key(name) {
                return Ok(Some(name.into()));
            }
            Ok(apps.iter().find_map(|a| self.apps.get(a).cloned()))
        }
        fn create(&mut self, name: &str, apps: &[String]) -> Result<(), String> {
            self.now.insert(name.into(), HashMap::new());
            apps.iter().for_each(|a| drop(self.apps.insert(a.clone(), name.into())));
            Ok(())
        }
        fn delete(&mut self, name: &str) -> Result<(), String> {
            self.now.remove(name);
            self.apps.retain(|_, p| p != name);
            Ok(())
        }
        fn get(&mut self, p: &str, id: u32) -> Result<Option<Current>, String> {
            Ok(self.now[p].get(&id).cloned())
        }
        fn set(&mut self, p: &str, id: u32, v: &Value) -> Result<(), String> {
            if self.refuse.contains(&id) {
                return Err("no".into());
            }
            self.now.get_mut(p).unwrap().insert(id, Current { value: v.clone(), custom: true });
            Ok(())
        }
        fn reset(&mut self, p: &str, id: u32) -> Result<(), String> {
            self.now.get_mut(p).unwrap().remove(&id);
            Ok(())
        }
        fn save(&mut self) -> Result<(), String> {
            self.saved += 1;
            if self.fail_save { Err("full".into()) } else { Ok(()) }
        }
    }

    fn file(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("astral-nvidia-{name}-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&p);
        p
    }
    fn nip(settings: &str) -> String {
        format!("<?xml version=\"1.0\" encoding=\"utf-16\"?><ArrayOfProfile><Profile><ProfileName>A &amp; B</ProfileName><Executeables><string>a.exe</string></Executeables><Settings>{settings}</Settings></Profile></ArrayOfProfile>")
    }
    fn setting(id: u32, v: &str, kind: &str) -> String {
        format!("<ProfileSetting><SettingNameInfo /><SettingID>{id}</SettingID><SettingValue>{v}</SettingValue><ValueType>{kind}</ValueType></ProfileSetting>")
    }

    #[test]
    fn structures_have_the_sizes_the_driver_checks() {
        assert_eq!(abi::version::<abi::Setting>(1), 0x1_3020);
        assert_eq!(abi::version::<abi::Application>(1), 0x1_3008);
        assert_eq!(abi::version::<abi::Profile>(1), 0x1_1014);
    }

    #[test]
    fn shipped_profiles_are_clean() {
        for p in shipped() {
            let mut ids: Vec<u32> = p.settings.iter().map(|s| s.0).collect();
            ids.sort_unstable();
            let n = ids.len();
            ids.dedup();
            assert!(n > 0 && ids.len() == n && !ids.contains(&PREFERRED_GPU) && !p.by.is_empty() && (!p.apps.is_empty() || p.profile == BASE));
        }
    }

    #[test]
    fn nip_files_are_read_in_every_encoding() {
        let t = nip(&(setting(5, "7", "Dword") + &setting(6, "x &lt; y", "String") + &setting(8, "00", "Binary") + &setting(PREFERRED_GPU, "id,2.0", "String") + &setting(5, "9", "Dword")));
        let mut le = vec![0xFF, 0xFE];
        t.encode_utf16().for_each(|u| le.extend(u.to_le_bytes()));
        let mut be = vec![0xFE, 0xFF];
        t.encode_utf16().for_each(|u| be.extend(u.to_be_bytes()));
        for bytes in [le, be, t.clone().into_bytes(), [&[0xEF, 0xBB, 0xBF][..], t.as_bytes()].concat()] {
            let (p, left_out) = parse_nip(&decode_nip(&bytes).unwrap()).unwrap();
            assert_eq!((p.len(), p[0].name.as_str(), p[0].apps.as_slice(), left_out), (1, "A & B", &["a.exe".to_string()][..], 3));
            assert_eq!(p[0].settings.iter().map(|s| s.value.clone()).collect::<Vec<_>>(), [Value::Number(7), Value::Text("x < y".into())]);
        }
        for bad in ["", "hello", "<Profile></Profile>", "<Profile><ProfileName>x</ProfileName>", &nip("")] {
            assert!(parse_nip(bad).is_err(), "{bad}");
        }
        assert!(decode_nip(&[0x80, 0x81]).is_err());
    }

    #[test]
    fn a_profile_goes_on_and_everything_comes_back() {
        let (path, mut d) = (file("round"), Fake::default());
        let ids: Vec<u32> = shipped()[0].settings.iter().map(|s| s.0).collect();
        let mine = Current { value: Value::Number(77), custom: true };
        let theirs = Current { value: Value::Number(5), custom: false };
        // The driver knows the game under another name.
        d.now.insert("CS 2 (driver)".into(), HashMap::from([(ids[0], mine.clone()), (ids[1], theirs)]));
        d.apps.insert("cs2.exe".into(), "CS 2 (driver)".into());
        assert_eq!(apply(&mut d, &path, "cs2-astral").unwrap(), 0);
        assert!(list(&path).unwrap()[0].on);
        assert_eq!(d.now["CS 2 (driver)"].len(), ids.len());
        // Again: must not mistake Astral's values for the user's.
        apply(&mut d, &path, "cs2-astral").unwrap();
        turn_off(&mut d, &path, "cs2-astral").unwrap();
        assert_eq!(d.now["CS 2 (driver)"], HashMap::from([(ids[0], mine)]));
        assert!(!list(&path).unwrap()[0].on && !anything_on(&path));
    }

    #[test]
    fn a_profile_astral_made_is_removed_again() {
        let (path, mut d) = (file("made"), Fake::default());
        let t = nip(&(setting(5, "7", "Dword") + &setting(6, "1", "Dword")));
        d.refuse = vec![6];
        let (names, skipped) = apply_file(&mut d, &path, t.as_bytes()).unwrap();
        assert_eq!((names, skipped), (vec!["A & B".to_string()], 1));
        let i = list(&path).unwrap().pop().unwrap();
        assert_eq!((i.id.as_str(), i.on, i.settings.len()), ("file:A & B", true, 1));
        assert_eq!(undo_all(&mut d, &path).unwrap(), 1);
        assert!(d.now.is_empty() && !anything_on(&path));
    }

    #[test]
    fn nothing_is_remembered_when_the_driver_says_no() {
        let (path, mut d) = (file("no"), Fake { fail_save: true, ..Default::default() });
        assert!(apply(&mut d, &path, "cs2-astral").is_err());
        assert!(!anything_on(&path));
        assert!(apply(&mut d, &path, "nonsense").is_err());
        assert!(turn_off(&mut d, &path, "cs2-astral").is_err());
    }
}
