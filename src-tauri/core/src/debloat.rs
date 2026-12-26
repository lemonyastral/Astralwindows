//! Debloat: remove preinstalled apps from a curated list.
//!
//! Only apps in `catalogue/apps.json` can ever be removed, never a name sent by the interface, and the catalogue
//! cannot contain anything Windows itself relies on. Removal is for your own account and cannot be undone by Astral,
//! but every app can be installed again from the Microsoft Store.

use crate::types::Shell;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const EMBEDDED: &str = include_str!("../catalogue/apps.json");

/// Packages Windows needs. They may never be in the catalogue.
const PROTECTED_EXACT: &[&str] = &[
    "Microsoft.WindowsStore",
    "Microsoft.DesktopAppInstaller",
    "Microsoft.SecHealthUI",
    "Microsoft.StorePurchaseApp",
    "Microsoft.XboxIdentityProvider",
    "Microsoft.WindowsTerminal",
    "Microsoft.Paint",
    "Microsoft.WindowsNotepad",
    "Microsoft.ScreenSketch",
    "Microsoft.Windows.Photos",
    "Microsoft.WindowsCalculator",
    "Microsoft.MicrosoftEdge",
    "Microsoft.MicrosoftEdge.Stable",
    "Microsoft.WebView2",
    "Microsoft.AAD.BrokerPlugin",
    "Microsoft.AccountsControl",
    "Microsoft.LockApp",
    "MicrosoftWindows.Client.CBS",
];
const PROTECTED_PARTS: &[&str] = &["VCLibs", "UI.Xaml", "NET.Native", "WindowsAppRuntime", "Runtime", "ShellExperience", "StartMenu", "Framework", "Defender", "Security", "CloudExperienceHost", "Win32WebViewHost"];

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawApp {
    id: String,
    title: String,
    sub: String,
    group: String,
    package: String,
    /// More packages that belong to the same app.
    #[serde(default)]
    also: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCatalogue {
    groups: Vec<String>,
    apps: Vec<RawApp>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AppDef {
    pub id: String,
    pub title: String,
    pub sub: String,
    pub group: String,
    pub package: String,
    pub also: Vec<String>,
}

impl AppDef {
    fn packages(&self) -> impl Iterator<Item = &String> {
        std::iter::once(&self.package).chain(&self.also)
    }
}

#[derive(Clone, Debug)]
pub struct Apps {
    pub groups: Vec<String>,
    pub apps: Vec<AppDef>,
}

fn norm(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

fn package_chars_ok(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
}

impl Apps {
    pub fn embedded() -> Result<Apps, Vec<String>> {
        Apps::parse(EMBEDDED)
    }

    /// Reads the catalogue. Every problem is reported at once, and the catalogue is refused if there is any.
    pub fn parse(text: &str) -> Result<Apps, Vec<String>> {
        let raw: RawCatalogue = serde_json::from_str(text).map_err(|e| vec![format!("The app list is not valid: {e}")])?;
        let mut errors = Vec::new();
        let mut ids = BTreeSet::new();
        let mut titles = BTreeSet::new();
        let mut packages = BTreeSet::new();
        let mut groups = BTreeSet::new();
        for g in &raw.groups {
            if !groups.insert(g.to_lowercase()) {
                errors.push(format!("Duplicate group \"{g}\"."));
            }
        }
        let mut apps = Vec::new();
        for a in raw.apps {
            let label = format!("App \"{}\"", a.id);
            if a.id.is_empty() || !a.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
                errors.push(format!("{label}: the id may only use lowercase letters, digits and dashes."));
            }
            if !ids.insert(a.id.clone()) {
                errors.push(format!("Duplicate id \"{}\".", a.id));
            }
            if !titles.insert(norm(&a.title)) {
                errors.push(format!("Duplicate title \"{}\".", a.title));
            }
            if !groups.contains(&a.group.to_lowercase()) {
                errors.push(format!("{label}: unknown group \"{}\".", a.group));
            }
            for package in std::iter::once(&a.package).chain(&a.also) {
                if !packages.insert(package.to_lowercase()) {
                    errors.push(format!("Duplicate package \"{package}\"."));
                }
                if !package_chars_ok(package) {
                    errors.push(format!("{label}: the package name \"{package}\" has unexpected characters."));
                }
                let lower = package.to_lowercase();
                if PROTECTED_EXACT.iter().any(|p| p.eq_ignore_ascii_case(package)) || PROTECTED_PARTS.iter().any(|p| lower.contains(&p.to_lowercase())) || lower.starts_with("windows.") {
                    errors.push(format!("{label}: \"{package}\" is something Windows relies on and can never be removed."));
                }
            }
            apps.push(AppDef { id: a.id, title: a.title, sub: a.sub, group: a.group, package: a.package, also: a.also });
        }
        if errors.is_empty() {
            Ok(Apps { groups: raw.groups, apps })
        } else {
            Err(errors)
        }
    }
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct AppItem {
    pub id: String,
    pub title: String,
    pub sub: String,
    pub group: String,
    pub bytes: u64,
}

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct RemoveReport {
    pub removed: Vec<String>,
    pub failed: Vec<String>,
}

/// One `APP|name|fullname|bytes` line per installed package. The package list comes from the catalogue, never from outside.
pub fn scan_script(apps: &Apps) -> String {
    let names = apps.apps.iter().flat_map(AppDef::packages).map(|p| format!("'{p}'")).collect::<Vec<_>>().join(",");
    format!(
        "$ErrorActionPreference='SilentlyContinue'; foreach ($n in @({names})) {{ Get-AppxPackage -Name $n | ForEach-Object {{ \
$b = 0; if ($_.InstallLocation) {{ $b = (Get-ChildItem -LiteralPath $_.InstallLocation -Recurse -File -Force | Measure-Object Length -Sum).Sum }}; \
'APP|' + $_.Name + '|' + $_.PackageFullName + '|' + [int64]$b }} }}; exit 0"
    )
}

/// (package name, full name, bytes) for each line.
pub fn parse_scan(text: &str) -> Vec<(String, String, u64)> {
    text.lines()
        .filter_map(|l| {
            let rest = l.trim().strip_prefix("APP|")?;
            let mut p = rest.splitn(3, '|');
            let name = p.next()?.to_string();
            let full = p.next()?.to_string();
            let bytes = p.next()?.trim().parse().unwrap_or(0);
            (package_chars_ok(&name) && package_chars_ok(&full)).then_some((name, full, bytes))
        })
        .collect()
}

pub fn remove_script(full_name: &str, what_if: bool) -> Result<String, String> {
    if !package_chars_ok(full_name) {
        return Err("Refusing to build a remove command from unexpected text.".into());
    }
    Ok(format!("$ErrorActionPreference='Stop'; Remove-AppxPackage -Package '{full_name}'{}", if what_if { " -WhatIf" } else { "" }))
}

fn installed(apps: &Apps, sh: &dyn Shell) -> Result<Vec<(AppDef, String, u64)>, String> {
    let out = sh.run("powershell", &["-NoProfile", "-NonInteractive", "-Command", &scan_script(apps)])?;
    if !out.ok {
        return Err("Could not read the installed apps from Windows.".into());
    }
    let found = parse_scan(&out.stdout);
    let mut result = Vec::new();
    for app in &apps.apps {
        for (name, full, bytes) in &found {
            if app.packages().any(|p| name.eq_ignore_ascii_case(p)) {
                result.push((app.clone(), full.clone(), *bytes));
            }
        }
    }
    Ok(result)
}

/// The catalogue apps that are installed on this PC.
pub fn scan(apps: &Apps, sh: &dyn Shell) -> Result<Vec<AppItem>, String> {
    let mut items: Vec<AppItem> = Vec::new();
    for (app, _, bytes) in installed(apps, sh)? {
        // One app can have several package versions or architectures installed: show it once.
        match items.iter_mut().find(|i| i.id == app.id) {
            Some(i) => i.bytes += bytes,
            None => items.push(AppItem { id: app.id, title: app.title, sub: app.sub, group: app.group, bytes }),
        }
    }
    Ok(items)
}

/// Removes the chosen apps for the current user. An id that is not in the catalogue stops everything before anything is removed.
pub fn remove(apps: &Apps, sh: &dyn Shell, ids: &[String]) -> Result<RemoveReport, String> {
    for id in ids {
        if !apps.apps.iter().any(|a| &a.id == id) {
            return Err(format!("Unknown app: {id}"));
        }
    }
    let present = installed(apps, sh)?;
    let mut report = RemoveReport::default();
    for id in ids {
        let title = &apps.apps.iter().find(|a| &a.id == id).unwrap().title;
        let packages: Vec<_> = present.iter().filter(|(a, _, _)| &a.id == id).collect();
        if packages.is_empty() {
            continue;
        }
        let mut ok = true;
        for (_, full, _) in packages {
            let out = sh.run("powershell", &["-NoProfile", "-NonInteractive", "-Command", &remove_script(full, false)?])?;
            if !out.ok {
                ok = false;
                report.failed.push(format!("{title}: {}", out.stderr.lines().next().unwrap_or("Windows refused").trim()));
            }
        }
        if ok {
            report.removed.push(id.clone());
        }
    }
    Ok(report)
}

/// The Store page for an app, so it can be installed again.
pub fn store_url(apps: &Apps, id: &str) -> Option<String> {
    let app = apps.apps.iter().find(|a| a.id == id)?;
    Some(format!("ms-windows-store://search/?query={}", app.title.replace(' ', "%20").replace(['+', '&', '#', '%'], "")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::ShellOutput;
    use std::cell::RefCell;

    fn one(app: &str) -> String {
        format!(r#"{{ "groups": ["G"], "apps": [ {app} ] }}"#)
    }
    fn app(id: &str, title: &str, package: &str) -> String {
        format!(r#"{{ "id": "{id}", "title": "{title}", "sub": "s", "group": "G", "package": "{package}" }}"#)
    }
    fn errors(text: &str) -> String {
        Apps::parse(text).unwrap_err().join("\n")
    }

    #[test]
    fn embedded_catalogue_is_valid() {
        let a = Apps::embedded().expect("the shipped app list must be valid");
        assert!(a.apps.len() >= 20);
    }

    #[test]
    fn duplicates_are_rejected() {
        assert!(errors(&one(&[app("a", "A", "X.One"), app("a", "B", "X.Two")].join(","))).contains("Duplicate id"));
        assert!(errors(&one(&[app("a", "Same Name", "X.One"), app("b", "same-name!", "X.Two")].join(","))).contains("Duplicate title"));
        assert!(errors(&one(&[app("a", "A", "X.One"), app("b", "B", "x.one")].join(","))).contains("Duplicate package"));
    }

    #[test]
    fn windows_essentials_can_never_be_listed() {
        for p in ["Microsoft.WindowsStore", "microsoft.desktopappinstaller", "Microsoft.VCLibs.140.00", "Microsoft.UI.Xaml.2.8", "Microsoft.NET.Native.Runtime.2.2", "Windows.CBSPreview", "Microsoft.SecHealthUI", "Microsoft.Windows.ShellExperienceHost", "Microsoft.WindowsAppRuntime.1.5", "Microsoft.Windows.Photos"] {
            assert!(errors(&one(&app("a", "A", p))).contains("never be removed"), "{p}");
        }
    }

    #[test]
    fn shipped_catalogue_contains_nothing_protected() {
        // Same rules as above, applied to the real file by parsing it. A failure here names the offending app.
        Apps::embedded().unwrap();
    }

    #[test]
    fn bad_ids_groups_and_package_names_are_rejected() {
        assert!(errors(&one(&app("Bad Id", "A", "X.One"))).contains("lowercase"));
        assert!(errors(&one(&app("a", "A", "X.One'; calc; '"))).contains("unexpected characters"));
        let g = r#"{ "id": "a", "title": "A", "sub": "s", "group": "Nope", "package": "X.One" }"#;
        assert!(errors(&one(g)).contains("unknown group"));
    }

    struct Fake {
        out: String,
        calls: RefCell<Vec<String>>,
        fail_on: Option<&'static str>,
    }
    impl Shell for Fake {
        fn run(&self, _: &str, args: &[&str]) -> Result<ShellOutput, String> {
            let script = args.last().unwrap().to_string();
            self.calls.borrow_mut().push(script.clone());
            let bad = self.fail_on.map(|f| script.contains(f)).unwrap_or(false);
            Ok(ShellOutput { ok: !bad, stdout: self.out.clone(), stderr: if bad { "Deployment failed".into() } else { String::new() } })
        }
    }
    fn fake(out: &str) -> Fake {
        Fake { out: out.into(), calls: RefCell::new(vec![]), fail_on: None }
    }
    fn small() -> Apps {
        Apps::parse(&one(&[app("news", "News", "Microsoft.BingNews"), app("weather", "Weather", "Microsoft.BingWeather")].join(","))).unwrap()
    }

    #[test]
    fn scan_shows_only_installed_catalogue_apps_once() {
        let sh = fake("APP|Microsoft.BingNews|Microsoft.BingNews_4.0_x64__abc|1000\nAPP|Microsoft.BingNews|Microsoft.BingNews_4.0_arm64__abc|500\nAPP|Some.Other|Some.Other_1_x64__z|9\n");
        let items = scan(&small(), &sh).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "news");
        assert_eq!(items[0].bytes, 1500);
    }

    #[test]
    fn remove_only_touches_the_requested_installed_packages() {
        let sh = fake("APP|Microsoft.BingNews|Microsoft.BingNews_4.0_x64__abc|1000\nAPP|Microsoft.BingWeather|Microsoft.BingWeather_4.0_x64__abc|1\n");
        let r = remove(&small(), &sh, &["news".into()]).unwrap();
        assert_eq!(r.removed, vec!["news".to_string()]);
        let calls = sh.calls.borrow();
        assert_eq!(calls.iter().filter(|c| c.contains("Remove-AppxPackage")).count(), 1);
        assert!(calls.iter().any(|c| c.contains("Remove-AppxPackage -Package 'Microsoft.BingNews_4.0_x64__abc'")));
        assert!(!calls.iter().any(|c| c.contains("Remove-AppxPackage") && c.contains("Weather")));
    }

    #[test]
    fn unknown_id_stops_before_anything_is_removed() {
        let sh = fake("APP|Microsoft.BingNews|Microsoft.BingNews_4.0_x64__abc|1\n");
        assert!(remove(&small(), &sh, &["news".into(), "Microsoft.WindowsStore".into()]).is_err());
        assert!(sh.calls.borrow().is_empty());
    }

    #[test]
    fn failed_removal_is_reported_per_app() {
        let mut sh = fake("APP|Microsoft.BingNews|Microsoft.BingNews_4.0_x64__abc|1\n");
        sh.fail_on = Some("Remove-AppxPackage");
        let r = remove(&small(), &sh, &["news".into()]).unwrap();
        assert!(r.removed.is_empty());
        assert!(r.failed[0].contains("News") && r.failed[0].contains("Deployment failed"));
    }

    #[test]
    fn removal_script_refuses_unexpected_text() {
        assert!(remove_script("A_1.0_x64__abc", false).unwrap().ends_with("'A_1.0_x64__abc'"));
        assert!(remove_script("A_1.0_x64__abc", true).unwrap().ends_with("-WhatIf"));
        assert!(remove_script("x'; Remove-Item C:\\ -Recurse; '", false).is_err());
        assert!(remove_script("", false).is_err());
    }

    #[test]
    fn scan_script_ends_cleanly_and_store_links_are_safe() {
        assert!(scan_script(&small()).trim_end().ends_with("exit 0"));
        let url = store_url(&small(), "news").unwrap();
        assert_eq!(url, "ms-windows-store://search/?query=News");
        assert!(store_url(&small(), "../x").is_none());
    }
}
