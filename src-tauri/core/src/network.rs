//! Network: DNS servers per network adapter with a saved original, and repair actions.

use crate::types::{Hive, RawVal, Registry, Shell};
use serde::{Deserialize, Serialize};

pub struct DnsPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub sub: &'static str,
    /// Empty means "automatic", what your provider hands out.
    pub servers: &'static [&'static str],
}

pub const PRESETS: &[DnsPreset] = &[
    DnsPreset { id: "auto", name: "Automatic", sub: "What your provider gives you", servers: &[] },
    DnsPreset { id: "cloudflare", name: "Cloudflare", sub: "1.1.1.1, fast and private", servers: &["1.1.1.1", "1.0.0.1"] },
    DnsPreset { id: "google", name: "Google", sub: "8.8.8.8, widely available", servers: &["8.8.8.8", "8.8.4.4"] },
    DnsPreset { id: "quad9", name: "Quad9", sub: "9.9.9.9, blocks known bad sites", servers: &["9.9.9.9", "149.112.112.112"] },
];

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Adapter {
    pub name: String,
    pub guid: String,
    /// The DNS servers in use right now.
    pub servers: Vec<String>,
    /// True when DNS comes from the provider (DHCP) rather than being set by hand.
    pub automatic: bool,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct NetworkInfo {
    pub adapters: Vec<Adapter>,
    /// The preset id that every adapter matches, or `custom` for anything else.
    pub current: String,
}

/// What Astral saves before changing an adapter: the manual server list, or none for automatic.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedDns {
    pub name: String,
    pub manual: Vec<String>,
}

fn guid_ok(g: &str) -> bool {
    g.starts_with('{') && g.ends_with('}') && g.len() > 2 && g.chars().all(|c| c.is_ascii_hexdigit() || c == '-' || c == '{' || c == '}')
}

fn ip_ok(s: &str) -> bool {
    s.parse::<std::net::Ipv4Addr>().is_ok()
}

pub const LIST_SCRIPT: &str = "$ErrorActionPreference='SilentlyContinue'; \
Get-NetAdapter -Physical | Where-Object { $_.Status -eq 'Up' } | ForEach-Object { \
$d = Get-DnsClientServerAddress -InterfaceIndex $_.ifIndex -AddressFamily IPv4; \
if ($d) { $s = $d.ServerAddresses -join ','; 'ADAPTER|' + $_.InterfaceGuid + '|' + $_.Name + '|' + $s } }; exit 0";

/// Output of [`LIST_SCRIPT`]: `ADAPTER|{guid}|name|server,server`.
pub fn parse_adapters(text: &str) -> Vec<(String, String, Vec<String>)> {
    text.lines()
        .filter_map(|l| {
            let rest = l.trim().strip_prefix("ADAPTER|")?;
            let mut p = rest.splitn(3, '|');
            let guid = p.next()?.trim().to_string();
            let name = p.next()?.trim().to_string();
            let servers = p.next()?.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect();
            guid_ok(&guid).then_some((guid, name, servers))
        })
        .collect()
}

/// PowerShell that sets or resets the DNS servers of the adapter with this GUID. Only a checked GUID and checked IPv4 addresses are ever put into the script.
pub fn set_script(guid: &str, servers: &[String]) -> Result<String, String> {
    if !guid_ok(guid) || servers.iter().any(|s| !ip_ok(s)) {
        return Err("Refusing to build a network command from unexpected text.".into());
    }
    let action = if servers.is_empty() {
        "Set-DnsClientServerAddress -InterfaceIndex $a.ifIndex -ResetServerAddresses".to_string()
    } else {
        format!("Set-DnsClientServerAddress -InterfaceIndex $a.ifIndex -ServerAddresses ({})", servers.iter().map(|s| format!("'{s}'")).collect::<Vec<_>>().join(","))
    };
    Ok(format!("$ErrorActionPreference='Stop'; $a = Get-NetAdapter | Where-Object {{ $_.InterfaceGuid -eq '{guid}' }}; if (-not $a) {{ throw 'Network adapter not found' }}; {action}"))
}

pub fn read_adapters(reg: &dyn Registry, sh: &dyn Shell) -> Result<Vec<Adapter>, String> {
    let out = sh.run("powershell", &["-NoProfile", "-NonInteractive", "-Command", LIST_SCRIPT])?;
    if !out.ok {
        return Err("Could not read the network adapters from Windows.".into());
    }
    let mut adapters = Vec::new();
    for (guid, name, servers) in parse_adapters(&out.stdout) {
        // A manual setting is stored as NameServer on the interface. Empty or missing means automatic (DHCP).
        let manual = match reg.read(Hive::Hklm, &format!("SYSTEM\\CurrentControlSet\\Services\\Tcpip\\Parameters\\Interfaces\\{guid}"), "NameServer")? {
            Some(RawVal::Str(t) | RawVal::ExpandStr(t)) => t.split([',', ' ']).filter(|s| !s.is_empty()).count() > 0,
            _ => false,
        };
        adapters.push(Adapter { name, guid, servers, automatic: !manual });
    }
    Ok(adapters)
}

pub fn current_preset(adapters: &[Adapter]) -> String {
    if adapters.is_empty() {
        return "custom".into();
    }
    for p in PRESETS {
        let all = adapters.iter().all(|a| if p.servers.is_empty() { a.automatic } else { !a.automatic && a.servers.iter().map(String::as_str).eq(p.servers.iter().copied()) });
        if all {
            return p.id.to_string();
        }
    }
    "custom".into()
}

pub struct Repair {
    pub id: &'static str,
    pub title: &'static str,
    pub sub: &'static str,
    pub restart: bool,
}

pub const REPAIRS: &[Repair] = &[
    Repair { id: "flush-dns", title: "Flush DNS cache", sub: "Clears remembered website addresses. Safe any time.", restart: false },
    Repair { id: "renew-ip", title: "Renew IP address", sub: "Asks your router for a fresh address. The connection drops for a moment.", restart: false },
    Repair { id: "reset-winsock", title: "Reset Winsock", sub: "Fixes broken network settings. A restart is needed afterwards.", restart: true },
];

/// Runs one repair. The steps are fixed here, so nothing from the interface is ever put into a command.
pub fn repair(sh: &dyn Shell, id: &str) -> Result<String, String> {
    let steps: &[(&str, &[&str])] = match id {
        "flush-dns" => &[("ipconfig", &["/flushdns"])],
        "renew-ip" => &[("ipconfig", &["/release"]), ("ipconfig", &["/renew"])],
        "reset-winsock" => &[("netsh", &["winsock", "reset"])],
        _ => return Err("Unknown repair.".into()),
    };
    for (program, args) in steps {
        let out = sh.run(program, args)?;
        if !out.ok {
            return Err(format!("{program} {} failed: {}", args.join(" "), if out.stderr.trim().is_empty() { out.stdout.trim() } else { out.stderr.trim() }));
        }
    }
    let r = REPAIRS.iter().find(|r| r.id == id).unwrap();
    Ok(if r.restart { format!("{} done. Restart your PC to finish.", r.title) } else { format!("{} done.", r.title) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::MemReg;
    use crate::types::ShellOutput;
    use std::cell::RefCell;

    const G1: &str = "{11111111-2222-3333-4444-555555555555}";

    struct Fake {
        listing: String,
        calls: RefCell<Vec<String>>,
        fail: bool,
    }
    impl Shell for Fake {
        fn run(&self, program: &str, args: &[&str]) -> Result<ShellOutput, String> {
            self.calls.borrow_mut().push(format!("{program} {}", args.join(" ")));
            Ok(ShellOutput { ok: !self.fail, stdout: self.listing.clone(), stderr: "nope".into() })
        }
    }
    fn fake(listing: &str) -> Fake {
        Fake { listing: listing.into(), calls: RefCell::new(vec![]), fail: false }
    }

    #[test]
    fn presets_have_unique_ids_and_valid_addresses() {
        let mut ids: Vec<_> = PRESETS.iter().map(|p| p.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), PRESETS.len());
        for p in PRESETS {
            assert!(p.servers.iter().all(|s| ip_ok(s)), "{}", p.id);
        }
        let mut r: Vec<_> = REPAIRS.iter().map(|r| r.id).collect();
        r.sort();
        r.dedup();
        assert_eq!(r.len(), REPAIRS.len());
    }

    #[test]
    fn adapter_lines_are_parsed_and_junk_is_ignored() {
        let text = format!("noise\nADAPTER|{G1}|Ethernet|192.168.1.1,8.8.8.8\nADAPTER|not-a-guid|Bad|1.1.1.1\nADAPTER|{G1}|Wi-Fi|\n");
        let a = parse_adapters(&text);
        assert_eq!(a.len(), 2);
        assert_eq!(a[0].2, vec!["192.168.1.1", "8.8.8.8"]);
        assert!(a[1].2.is_empty());
    }

    #[test]
    fn automatic_versus_manual_comes_from_the_registry() {
        let mut reg = MemReg::default();
        let key = format!("SYSTEM\\CurrentControlSet\\Services\\Tcpip\\Parameters\\Interfaces\\{G1}");
        let sh = fake(&format!("ADAPTER|{G1}|Ethernet|1.1.1.1,1.0.0.1\n"));
        assert!(read_adapters(&reg, &sh).unwrap()[0].automatic);
        reg.put(Hive::Hklm, &key, "NameServer", RawVal::Str(String::new()));
        assert!(read_adapters(&reg, &sh).unwrap()[0].automatic, "an empty NameServer means DHCP");
        reg.put(Hive::Hklm, &key, "NameServer", RawVal::Str("1.1.1.1,1.0.0.1".into()));
        let a = read_adapters(&reg, &sh).unwrap();
        assert!(!a[0].automatic);
        assert_eq!(current_preset(&a), "cloudflare");
    }

    #[test]
    fn current_preset_needs_every_adapter_to_match() {
        let a = |auto: bool, s: &[&str]| Adapter { name: "x".into(), guid: G1.into(), servers: s.iter().map(|x| x.to_string()).collect(), automatic: auto };
        assert_eq!(current_preset(&[a(true, &["192.168.1.1"]), a(true, &[])]), "auto");
        assert_eq!(current_preset(&[a(false, &["8.8.8.8", "8.8.4.4"])]), "google");
        assert_eq!(current_preset(&[a(false, &["8.8.8.8", "8.8.4.4"]), a(true, &[])]), "custom");
        assert_eq!(current_preset(&[a(false, &["8.8.8.8"])]), "custom");
        assert_eq!(current_preset(&[]), "custom");
    }

    #[test]
    fn set_script_accepts_only_checked_input() {
        let ok = set_script(G1, &["1.1.1.1".into(), "1.0.0.1".into()]).unwrap();
        assert!(ok.contains("-ServerAddresses ('1.1.1.1','1.0.0.1')"));
        assert!(set_script(G1, &[]).unwrap().contains("-ResetServerAddresses"));
        assert!(set_script("{x}'; calc; '", &[]).is_err());
        assert!(set_script(G1, &["1.1.1.1'); calc; ('".into()]).is_err());
        assert!(set_script(G1, &["dns.example.com".into()]).is_err());
        assert!(set_script(G1, &["::1".into()]).is_err());
    }

    #[test]
    fn repairs_run_fixed_commands_and_report_restart() {
        let sh = fake("");
        assert_eq!(repair(&sh, "flush-dns").unwrap(), "Flush DNS cache done.");
        assert!(repair(&sh, "reset-winsock").unwrap().contains("Restart"));
        repair(&sh, "renew-ip").unwrap();
        let calls = sh.calls.borrow().clone();
        assert_eq!(calls, vec!["ipconfig /flushdns", "netsh winsock reset", "ipconfig /release", "ipconfig /renew"]);
        assert!(repair(&sh, "format c:").is_err());
        let bad = Fake { listing: String::new(), calls: RefCell::new(vec![]), fail: true };
        assert!(repair(&bad, "flush-dns").unwrap_err().contains("failed"));
    }

    #[test]
    fn engine_saves_the_original_dns_and_undo_all_restores_it() {
        use crate::engine::Engine;
        use crate::tweaks::Catalogue;
        let mut reg = MemReg::default();
        let key = format!("SYSTEM\\CurrentControlSet\\Services\\Tcpip\\Parameters\\Interfaces\\{G1}");
        // Adapter one has hand-set servers, so undo must put exactly those back, not "automatic".
        reg.put(Hive::Hklm, &key, "NameServer", RawVal::Str("9.9.9.9".into()));
        let sh = fake(&format!("ADAPTER|{G1}|Ethernet|9.9.9.9\n"));
        let path = std::env::temp_dir().join(format!("astral-dns-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut e = Engine::new(reg, sh, path, Catalogue::parse(r#"{ "categories": ["A"], "tweaks": [] }"#).unwrap());
        e.dns_set("google").unwrap();
        e.dns_set("cloudflare").unwrap();
        let undone = e.revert_all().unwrap();
        assert_eq!(undone, vec!["DNS: Ethernet".to_string()]);
        assert!(e.revert_all().unwrap().is_empty(), "nothing is left to undo");
    }

    #[test]
    fn unknown_dns_choice_changes_nothing() {
        use crate::engine::Engine;
        use crate::tweaks::Catalogue;
        let path = std::env::temp_dir().join(format!("astral-dns2-{}.json", std::process::id()));
        let mut e = Engine::new(MemReg::default(), fake(""), path, Catalogue::parse(r#"{ "categories": ["A"], "tweaks": [] }"#).unwrap());
        assert!(e.dns_set("evil.example.com").is_err());
        assert!(e.dns_set("google").is_err(), "no adapter, so a clear error");
    }
}
