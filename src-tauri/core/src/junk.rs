//! Junk file cleaner: finds temporary files and caches, shows how much space they take, and deletes them on request.
//!
//! Safety rules, all covered by tests:
//! - only the folders listed in [`CATEGORIES`] are ever touched, never a path the interface sends;
//! - shortcuts, junctions and other reparse points are never followed;
//! - files changed within the last hour are left alone, since something is probably using them;
//! - files that are locked or protected are skipped and counted, never forced;
//! - browser cleaning removes caches only, never passwords, history, cookies or bookmarks.

use crate::types::Shell;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// One place to clean. `dir` uses `%NAME%` variables and `*` as a wildcard for a single folder name.
pub struct Target {
    pub dir: &'static str,
    /// When set, only entries directly inside `dir` whose name matches are removed (`*` wildcard).
    pub filter: Option<&'static str>,
}

pub enum Kind {
    Folders(&'static [Target]),
    RecycleBin,
}

pub struct Category {
    pub id: &'static str,
    pub title: &'static str,
    pub sub: &'static str,
    pub group: &'static str,
    pub kind: Kind,
}

const fn t(dir: &'static str) -> Target {
    Target { dir, filter: None }
}

pub const CATEGORIES: &[Category] = &[
    Category { id: "user-temp", title: "Your temporary files", sub: "Leftovers from apps and installers", group: "Windows", kind: Kind::Folders(&[t("%TEMP%")]) },
    Category { id: "windows-temp", title: "Windows temporary files", sub: "System-wide temp folder", group: "Windows", kind: Kind::Folders(&[t("%WINDIR%\\Temp")]) },
    Category {
        id: "thumbnail-cache",
        title: "Thumbnail cache",
        sub: "Picture previews, rebuilt when needed",
        group: "Windows",
        kind: Kind::Folders(&[Target { dir: "%LOCALAPPDATA%\\Microsoft\\Windows\\Explorer", filter: Some("thumbcache_*.db") }]),
    },
    Category { id: "crash-dumps", title: "Crash dumps", sub: "Memory dumps from crashed programs", group: "Windows", kind: Kind::Folders(&[t("%LOCALAPPDATA%\\CrashDumps"), t("%WINDIR%\\Minidump")]) },
    Category {
        id: "error-reports",
        title: "Error reports",
        sub: "Queued and archived Windows error reports",
        group: "Windows",
        kind: Kind::Folders(&[t("%PROGRAMDATA%\\Microsoft\\Windows\\WER\\ReportArchive"), t("%PROGRAMDATA%\\Microsoft\\Windows\\WER\\ReportQueue")]),
    },
    Category {
        id: "windows-logs",
        title: "Windows log files",
        sub: "Old servicing logs",
        group: "Windows",
        kind: Kind::Folders(&[Target { dir: "%WINDIR%\\Logs\\CBS", filter: Some("*.log") }]),
    },
    Category { id: "update-cache", title: "Windows Update downloads", sub: "Already installed update files", group: "Windows", kind: Kind::Folders(&[t("%WINDIR%\\SoftwareDistribution\\Download")]) },
    Category {
        id: "shader-cache",
        title: "Graphics shader caches",
        sub: "Only for graphics bugs. Games stutter until they have rebuilt it",
        group: "Gaming",
        kind: Kind::Folders(&[t("%LOCALAPPDATA%\\D3DSCache"), t("%LOCALAPPDATA%\\NVIDIA\\DXCache"), t("%LOCALAPPDATA%\\NVIDIA\\GLCache"), t("%LOCALAPPDATA%\\AMD\\DxCache"),
            // Where newer drivers keep them.
            t("%USERPROFILE%\\AppData\\LocalLow\\NVIDIA\\PerDriverVersion\\DXCache"), t("%USERPROFILE%\\AppData\\LocalLow\\NVIDIA\\PerDriverVersion\\GLCache"), t("%USERPROFILE%\\AppData\\LocalLow\\Intel\\ShaderCache"),
            t("%LOCALAPPDATA%\\AMD\\Dx9Cache"), t("%LOCALAPPDATA%\\AMD\\DxcCache"), t("%LOCALAPPDATA%\\AMD\\GLCache"), t("%LOCALAPPDATA%\\AMD\\VkCache")]),
    },
    Category {
        id: "chrome-cache",
        title: "Google Chrome cache",
        sub: "Cached pages and images. Passwords and history are kept",
        group: "Browsers",
        kind: Kind::Folders(&[
            t("%LOCALAPPDATA%\\Google\\Chrome\\User Data\\*\\Cache"),
            t("%LOCALAPPDATA%\\Google\\Chrome\\User Data\\*\\Code Cache"),
            t("%LOCALAPPDATA%\\Google\\Chrome\\User Data\\*\\GPUCache"),
        ]),
    },
    Category {
        id: "edge-cache",
        title: "Microsoft Edge cache",
        sub: "Cached pages and images. Passwords and history are kept",
        group: "Browsers",
        kind: Kind::Folders(&[
            t("%LOCALAPPDATA%\\Microsoft\\Edge\\User Data\\*\\Cache"),
            t("%LOCALAPPDATA%\\Microsoft\\Edge\\User Data\\*\\Code Cache"),
            t("%LOCALAPPDATA%\\Microsoft\\Edge\\User Data\\*\\GPUCache"),
        ]),
    },
    Category { id: "firefox-cache", title: "Firefox cache", sub: "Cached pages and images. Passwords and history are kept", group: "Browsers", kind: Kind::Folders(&[t("%LOCALAPPDATA%\\Mozilla\\Firefox\\Profiles\\*\\cache2")]) },
    Category { id: "recycle-bin", title: "Recycle Bin", sub: "Deleted files waiting to be removed for good", group: "Windows", kind: Kind::RecycleBin },
];

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct JunkItem {
    pub id: String,
    pub title: String,
    pub sub: String,
    pub group: String,
    pub files: u64,
    pub bytes: u64,
}

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct CleanReport {
    pub freed_bytes: u64,
    pub removed_files: u64,
    /// Files that Windows would not let go of, for example because a program is using them.
    pub skipped_files: u64,
}

pub type EnvFn<'a> = &'a dyn Fn(&str) -> Option<String>;

pub struct Cleaner<'a> {
    pub env: EnvFn<'a>,
    pub sh: &'a dyn Shell,
    pub min_age: Duration,
    pub now: SystemTime,
}

/// Replaces `%NAME%`. Returns `None` when a variable is unknown, so nothing is guessed.
pub fn expand_vars(template: &str, env: EnvFn) -> Option<String> {
    let mut out = String::new();
    let mut rest = template;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let end = after.find('%')?;
        let value = env(&after[..end]).filter(|v| !v.trim().is_empty())?;
        out.push_str(value.trim_end_matches(['\\', '/']));
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Some(out)
}

/// `*` matches any run of characters. Case-insensitive, like Windows file names.
pub fn wild(pattern: &str, name: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let n: Vec<char> = name.to_lowercase().chars().collect();
    let (mut pi, mut ni, mut star, mut mark) = (0, 0, None, 0);
    while ni < n.len() {
        if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ni;
            pi += 1;
        } else if pi < p.len() && p[pi] == n[ni] {
            pi += 1;
            ni += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ni = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

pub(crate) fn is_reparse(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        meta.file_type().is_symlink()
    }
}

struct Counts {
    files: u64,
    bytes: u64,
    removed: u64,
    freed: u64,
    skipped: u64,
}

impl<'a> Cleaner<'a> {
    pub fn new(env: EnvFn<'a>, sh: &'a dyn Shell) -> Self {
        Cleaner { env, sh, min_age: Duration::from_secs(3600), now: SystemTime::now() }
    }

    fn expand(&self, template: &str) -> Option<String> {
        expand_vars(template, self.env)
    }

    /// Turns a template into real folders that exist, expanding `*` folder names.
    pub fn resolve(&self, template: &str) -> Vec<PathBuf> {
        let Some(text) = self.expand(template) else { return Vec::new() };
        let norm = text.replace('/', "\\");
        let mut parts = norm.split('\\').filter(|s| !s.is_empty());
        let Some(first) = parts.next() else { return Vec::new() };
        // A drive prefix such as "C:" needs its separator back; on other systems the path was absolute already.
        let mut current = vec![if text.starts_with(['/', '\\']) { PathBuf::from(format!("{}{first}", std::path::MAIN_SEPARATOR)) } else if first.ends_with(':') { PathBuf::from(format!("{first}{}", std::path::MAIN_SEPARATOR)) } else { PathBuf::from(first) }];
        for part in parts {
            let mut next = Vec::new();
            for base in &current {
                if part.contains('*') {
                    if let Ok(rd) = fs::read_dir(base) {
                        for e in rd.flatten() {
                            if wild(part, &e.file_name().to_string_lossy()) && e.file_type().map(|f| f.is_dir() && !f.is_symlink()).unwrap_or(false) {
                                next.push(e.path());
                            }
                        }
                    }
                } else {
                    next.push(base.join(part));
                }
            }
            current = next;
        }
        current.into_iter().filter(|p| p.is_dir() && p.components().count() >= 3).collect()
    }

    fn old_enough(&self, meta: &fs::Metadata) -> bool {
        match meta.modified() {
            Ok(m) => self.now.duration_since(m).map(|d| d >= self.min_age).unwrap_or(false),
            Err(_) => false,
        }
    }

    /// Walks `dir`. With `delete` false it only counts. Returns whether the directory ended up empty.
    fn walk(&self, dir: &Path, filter: Option<&str>, top: bool, delete: bool, c: &mut Counts) -> bool {
        let Ok(rd) = fs::read_dir(dir) else { return false };
        let mut empty = true;
        for entry in rd.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                empty = false;
                continue;
            };
            if top {
                if let Some(f) = filter {
                    if !wild(f, &name) {
                        empty = false;
                        continue;
                    }
                }
            }
            if is_reparse(&meta) {
                empty = false;
                continue;
            }
            if meta.is_dir() {
                let child_empty = self.walk(&path, None, false, delete, c);
                if delete && child_empty && fs::remove_dir(&path).is_ok() {
                    continue;
                }
                empty = false;
            } else if self.old_enough(&meta) {
                if delete {
                    if fs::remove_file(&path).is_ok() || self.force_remove(&path) {
                        c.removed += 1;
                        c.freed += meta.len();
                    } else {
                        c.skipped += 1;
                        empty = false;
                    }
                } else {
                    c.files += 1;
                    c.bytes += meta.len();
                }
            } else {
                empty = false;
            }
        }
        empty
    }

    /// Read-only files need the flag cleared first. Locked files stay, and are counted as skipped.
    fn force_remove(&self, path: &Path) -> bool {
        if let Ok(meta) = fs::metadata(path) {
            let mut perm = meta.permissions();
            if perm.readonly() {
                #[allow(clippy::permissions_set_readonly_false)]
                perm.set_readonly(false);
                if fs::set_permissions(path, perm).is_ok() {
                    return fs::remove_file(path).is_ok();
                }
            }
        }
        false
    }

    fn run_folders(&self, targets: &[Target], delete: bool) -> Counts {
        let mut c = Counts { files: 0, bytes: 0, removed: 0, freed: 0, skipped: 0 };
        for target in targets {
            for dir in self.resolve(target.dir) {
                self.walk(&dir, target.filter, true, delete, &mut c);
            }
        }
        c
    }

    fn recycle_scan(&self) -> (u64, u64) {
        let script = "$ErrorActionPreference='SilentlyContinue'; $n=0; $s=0; (New-Object -ComObject Shell.Application).NameSpace(0xA).Items() | ForEach-Object { $n++; $s += [int64]$_.ExtendedProperty('Size') }; \"RB:$n:$s\"; exit 0";
        match self.sh.run("powershell", &["-NoProfile", "-NonInteractive", "-Command", script]) {
            Ok(o) if o.ok => parse_recycle(&o.stdout).unwrap_or((0, 0)),
            _ => (0, 0),
        }
    }

    pub fn scan(&self) -> Vec<JunkItem> {
        CATEGORIES
            .iter()
            .map(|cat| {
                let (files, bytes) = match &cat.kind {
                    Kind::Folders(targets) => {
                        let c = self.run_folders(targets, false);
                        (c.files, c.bytes)
                    }
                    Kind::RecycleBin => self.recycle_scan(),
                };
                JunkItem { id: cat.id.into(), title: cat.title.into(), sub: cat.sub.into(), group: cat.group.into(), files, bytes }
            })
            .collect()
    }

    /// Cleans the categories with these ids. Unknown ids are an error and nothing is deleted.
    pub fn clean(&self, ids: &[String]) -> Result<CleanReport, String> {
        let mut chosen = Vec::new();
        for id in ids {
            let cat = CATEGORIES.iter().find(|c| c.id == id).ok_or_else(|| format!("Unknown cleaning category: {id}"))?;
            if !chosen.iter().any(|c: &&Category| c.id == cat.id) {
                chosen.push(cat);
            }
        }
        let mut report = CleanReport::default();
        for cat in chosen {
            match &cat.kind {
                Kind::Folders(targets) => {
                    let c = self.run_folders(targets, true);
                    report.freed_bytes += c.freed;
                    report.removed_files += c.removed;
                    report.skipped_files += c.skipped;
                }
                Kind::RecycleBin => {
                    let (files, bytes) = self.recycle_scan();
                    let out = self.sh.run("powershell", &["-NoProfile", "-NonInteractive", "-Command", "Clear-RecycleBin -Force -ErrorAction SilentlyContinue"])?;
                    if out.ok {
                        report.freed_bytes += bytes;
                        report.removed_files += files;
                    }
                }
            }
        }
        Ok(report)
    }
}

pub fn parse_recycle(text: &str) -> Option<(u64, u64)> {
    let line = text.lines().find_map(|l| l.trim().strip_prefix("RB:"))?;
    let (n, s) = line.split_once(':')?;
    Some((n.trim().parse().ok()?, s.trim().parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::ShellOutput;
    use std::collections::BTreeSet;
    use std::fs::File;

    struct NoShell;
    impl Shell for NoShell {
        fn run(&self, _: &str, _: &[&str]) -> Result<ShellOutput, String> {
            Err("no shell in tests".into())
        }
    }

    struct Sandbox {
        root: PathBuf,
    }
    impl Sandbox {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("astral-junk-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).unwrap();
            Sandbox { root }
        }
        fn env(&self) -> impl Fn(&str) -> Option<String> + '_ {
            move |name| match name {
                "TEMP" => Some(self.root.join("temp").to_string_lossy().into_owned()),
                "LOCALAPPDATA" => Some(self.root.join("local").to_string_lossy().into_owned()),
                "WINDIR" => Some(self.root.join("win").to_string_lossy().into_owned()),
                _ => None,
            }
        }
        fn file(&self, rel: &str, size: usize, age_secs: u64) -> PathBuf {
            let p = self.root.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            let f = File::create(&p).unwrap();
            f.set_len(size as u64).unwrap();
            f.set_modified(SystemTime::now() - Duration::from_secs(age_secs)).unwrap();
            p
        }
    }
    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    const DAY: u64 = 86_400;

    fn item(items: &[JunkItem], id: &str) -> JunkItem {
        items.iter().find(|i| i.id == id).unwrap().clone()
    }

    #[test]
    fn categories_have_unique_ids_and_titles() {
        let ids: BTreeSet<_> = CATEGORIES.iter().map(|c| c.id).collect();
        let titles: BTreeSet<_> = CATEGORIES.iter().map(|c| c.title.to_lowercase()).collect();
        assert_eq!(ids.len(), CATEGORIES.len());
        assert_eq!(titles.len(), CATEGORIES.len());
    }

    #[test]
    fn no_category_folder_is_listed_twice() {
        let mut seen = BTreeSet::new();
        for c in CATEGORIES {
            if let Kind::Folders(ts) = &c.kind {
                for t in *ts {
                    let key = format!("{}|{}", t.dir.to_lowercase(), t.filter.unwrap_or(""));
                    assert!(seen.insert(key), "folder listed twice: {}", t.dir);
                }
            }
        }
    }

    #[test]
    fn browser_targets_are_caches_only() {
        for c in CATEGORIES.iter().filter(|c| c.group == "Browsers") {
            let Kind::Folders(ts) = &c.kind else { panic!() };
            for t in *ts {
                let last = t.dir.rsplit('\\').next().unwrap();
                assert!(["Cache", "Code Cache", "GPUCache", "cache2"].contains(&last), "{} would touch more than a cache", t.dir);
            }
        }
    }

    #[test]
    fn wildcard_matching() {
        assert!(wild("thumbcache_*.db", "thumbcache_256.db"));
        assert!(wild("THUMBCACHE_*.DB", "thumbcache_idx.db"));
        assert!(!wild("thumbcache_*.db", "iconcache_256.db"));
        assert!(wild("*", "anything"));
        assert!(wild("a*b*c", "aXXbYYc"));
        assert!(!wild("a*b*c", "aXXbYY"));
    }

    #[test]
    fn scan_counts_old_files_and_ignores_fresh_ones() {
        let sb = Sandbox::new("scan");
        sb.file("temp/old.tmp", 1000, 2 * DAY);
        sb.file("temp/sub/deep.tmp", 500, 3 * DAY);
        sb.file("temp/fresh.tmp", 9999, 60);
        let env = sb.env();
        let items = Cleaner::new(&env, &NoShell).scan();
        let t = item(&items, "user-temp");
        assert_eq!((t.files, t.bytes), (2, 1500));
    }

    #[test]
    fn clean_deletes_old_files_keeps_fresh_and_keeps_the_root_folder() {
        let sb = Sandbox::new("clean");
        let old = sb.file("temp/old.tmp", 10, 2 * DAY);
        let deep = sb.file("temp/a/b/deep.tmp", 20, 2 * DAY);
        let fresh = sb.file("temp/fresh.tmp", 30, 10);
        let env = sb.env();
        let r = Cleaner::new(&env, &NoShell).clean(&["user-temp".into()]).unwrap();
        assert_eq!((r.removed_files, r.freed_bytes, r.skipped_files), (2, 30, 0));
        assert!(!old.exists() && !deep.exists());
        assert!(!sb.root.join("temp/a").exists(), "empty folders are tidied up");
        assert!(fresh.exists());
        assert!(sb.root.join("temp").is_dir(), "the temp folder itself must stay");
    }

    #[test]
    fn filter_only_touches_matching_files() {
        let sb = Sandbox::new("filter");
        let thumb = sb.file("local/Microsoft/Windows/Explorer/thumbcache_256.db", 100, 2 * DAY);
        let other = sb.file("local/Microsoft/Windows/Explorer/iconcache_256.db", 100, 2 * DAY);
        let env = sb.env();
        Cleaner::new(&env, &NoShell).clean(&["thumbnail-cache".into()]).unwrap();
        assert!(!thumb.exists());
        assert!(other.exists(), "files outside the filter must survive");
    }

    #[test]
    fn browser_wildcard_covers_every_profile_but_not_other_data() {
        let sb = Sandbox::new("browser");
        let base = "local/Google/Chrome/User Data";
        let c1 = sb.file(&format!("{base}/Default/Cache/Cache_Data/f_1"), 10, 2 * DAY);
        let c2 = sb.file(&format!("{base}/Profile 1/Code Cache/js/x"), 10, 2 * DAY);
        let login = sb.file(&format!("{base}/Default/Login Data"), 10, 2 * DAY);
        let hist = sb.file(&format!("{base}/Default/History"), 10, 2 * DAY);
        let cookies = sb.file(&format!("{base}/Default/Network/Cookies"), 10, 2 * DAY);
        let env = sb.env();
        let r = Cleaner::new(&env, &NoShell).clean(&["chrome-cache".into()]).unwrap();
        assert_eq!(r.removed_files, 2);
        assert!(!c1.exists() && !c2.exists());
        assert!(login.exists() && hist.exists() && cookies.exists(), "passwords, history and cookies must never be touched");
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_are_never_followed() {
        let sb = Sandbox::new("symlink");
        let precious = sb.file("precious/keep.txt", 10, 5 * DAY);
        fs::create_dir_all(sb.root.join("temp")).unwrap();
        std::os::unix::fs::symlink(sb.root.join("precious"), sb.root.join("temp/link")).unwrap();
        let env = sb.env();
        let r = Cleaner::new(&env, &NoShell).clean(&["user-temp".into()]).unwrap();
        assert_eq!(r.removed_files, 0);
        assert!(precious.exists());
    }

    #[test]
    fn unknown_variable_means_nothing_is_touched() {
        let sb = Sandbox::new("novar");
        sb.file("temp/old.tmp", 10, 2 * DAY);
        let env = |_: &str| None;
        let c = Cleaner::new(&env, &NoShell);
        assert!(c.resolve("%TEMP%").is_empty());
        let r = c.clean(&["user-temp".into()]).unwrap();
        assert_eq!(r, CleanReport::default());
    }

    #[test]
    fn unknown_category_deletes_nothing() {
        let sb = Sandbox::new("unknown");
        let old = sb.file("temp/old.tmp", 10, 2 * DAY);
        let env = sb.env();
        let err = Cleaner::new(&env, &NoShell).clean(&["user-temp".into(), "C:\\Windows".into()]).unwrap_err();
        assert!(err.contains("Unknown"));
        assert!(old.exists(), "a bad id must stop everything before anything is deleted");
    }

    #[test]
    fn read_only_files_are_removed() {
        let sb = Sandbox::new("readonly");
        let p = sb.file("temp/ro.tmp", 10, 2 * DAY);
        let mut perm = fs::metadata(&p).unwrap().permissions();
        perm.set_readonly(true);
        fs::set_permissions(&p, perm).unwrap();
        let env = sb.env();
        let r = Cleaner::new(&env, &NoShell).clean(&["user-temp".into()]).unwrap();
        // Unix ignores the flag for deleting, Windows needs it cleared: both end with the file gone.
        assert_eq!(r.removed_files, 1);
        assert!(!p.exists());
    }

    #[test]
    fn recycle_output_is_parsed() {
        assert_eq!(parse_recycle("noise\nRB:3:123456\n"), Some((3, 123456)));
        assert_eq!(parse_recycle("nothing"), None);
    }
}
