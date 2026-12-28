//! Finds settings that other tools or old guides left behind and that make Windows worse,
//! and puts Windows' own value back. Everything here is also refused by the catalogue guard.

use crate::types::{Hive, RawVal, Registry};
use serde::Serialize;

enum Bad {
    Is(u32),
    Below(u32),
    /// Anything except these.
    Not(&'static [u32]),
}

struct Check {
    hive: Hive,
    key: &'static str,
    name: &'static str,
    bad: Bad,
    /// The value Windows has by default. `None` means it does not exist.
    normal: Option<RawVal>,
}

pub struct Repair {
    pub id: &'static str,
    title: &'static str,
    why: &'static str,
    checks: Vec<Check>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Finding {
    pub id: String,
    pub title: String,
    pub why: String,
    /// What was found, such as `MouseDataQueueSize is 30, normally 100`.
    pub details: Vec<String>,
}

fn check(hive: Hive, key: &'static str, name: &'static str, bad: Bad, normal: Option<RawVal>) -> Check {
    Check { hive, key, name, bad, normal }
}

pub fn all() -> Vec<Repair> {
    use Bad::*;
    use Hive::*;
    const TCP: &str = "SYSTEM\\CurrentControlSet\\Services\\Tcpip\\Parameters";
    const AFD: &str = "SYSTEM\\CurrentControlSet\\Services\\AFD\\Parameters";
    const DESK: &str = "Control Panel\\Desktop";
    let num = |n| Some(RawVal::Dword(n));
    vec![
        Repair {
            id: "input-buffer",
            title: "Mouse and keyboard buffer is too small",
            why: "It can drop mouse movement and key presses, and gives no lower delay.",
            checks: vec![
                check(Hklm, "SYSTEM\\CurrentControlSet\\Services\\mouclass\\Parameters", "MouseDataQueueSize", Below(100), num(100)),
                check(Hklm, "SYSTEM\\CurrentControlSet\\Services\\kbdclass\\Parameters", "KeyboardDataQueueSize", Below(100), num(100)),
            ],
        },
        Repair {
            id: "prefetch",
            title: "Prefetch is off",
            why: "Programs and games load slower.",
            checks: vec![check(Hklm, "SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Memory Management\\PrefetchParameters", "EnablePrefetcher", Is(0), num(3))],
        },
        Repair {
            id: "foreground",
            title: "Windows no longer favours the program in front",
            why: "Other values than the default can cause stutter.",
            checks: vec![check(Hklm, "SYSTEM\\CurrentControlSet\\Control\\PriorityControl", "Win32PrioritySeparation", Not(&[2, 0x26]), num(2))],
        },
        Repair {
            id: "network-stack",
            title: "Network settings that slow downloads",
            why: "They make downloads slower or give up on connections too early.",
            checks: vec![
                check(Hklm, TCP, "Tcp1323Opts", Is(0), None),
                check(Hklm, TCP, "TcpMaxConnectRetransmissions", Below(2), None),
                check(Hklm, AFD, "DynamicSendBufferDisable", Is(1), None),
                check(Hklm, AFD, "IgnorePushBitOnReceives", Is(1), None),
            ],
        },
        Repair {
            id: "update-off",
            title: "Windows Update is turned off",
            why: "The PC no longer gets security fixes, and the Store can stop working.",
            checks: vec![
                check(Hklm, "SOFTWARE\\Policies\\Microsoft\\Windows\\WindowsUpdate\\AU", "NoAutoUpdate", Is(1), None),
                check(Hklm, "SYSTEM\\CurrentControlSet\\Services\\wuauserv", "Start", Is(4), num(3)),
                check(Hklm, "SYSTEM\\CurrentControlSet\\Services\\BITS", "Start", Is(4), num(3)),
            ],
        },
        Repair {
            id: "game-input",
            title: "The controller service is off",
            why: "Some games use it to read controllers.",
            checks: vec![check(Hklm, "SYSTEM\\CurrentControlSet\\Services\\GameInputSvc", "Start", Is(4), num(3))],
        },
        Repair {
            id: "overlays-off",
            title: "Overlays are blocked in the graphics driver",
            why: "Full screen games can flicker and crash. Restart the PC after the repair.",
            checks: vec![check(Hklm, "SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers", "DisableOverlays", Is(1), None)],
        },
        Repair {
            id: "driver-recovery",
            title: "Windows cannot restart the graphics driver",
            why: "When the driver stops, the screen stays frozen until you restart the PC.",
            checks: vec![check(Hklm, "SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers", "TdrLevel", Not(&[3]), None)],
        },
        Repair {
            id: "forced-close",
            title: "Programs are closed without a chance to save",
            why: "Unsaved work can be lost when you shut down.",
            checks: vec![
                check(Hkcu, DESK, "AutoEndTasks", Is(1), None),
                check(Hkcu, DESK, "WaitToKillAppTimeout", Below(5000), None),
                check(Hkcu, DESK, "HungAppTimeout", Below(5000), None),
                check(Hklm, "SYSTEM\\CurrentControlSet\\Control", "WaitToKillServiceTimeout", Below(5000), Some(RawVal::Str("5000".into()))),
            ],
        },
    ]
}

fn number(v: &RawVal) -> Option<u32> {
    match v {
        RawVal::Dword(n) => Some(*n),
        RawVal::Str(s) => s.trim().parse().ok(),
        _ => None,
    }
}

impl Check {
    /// The value found, when it is a bad one. A value that is missing, or that cannot be read, is never reported.
    fn found<R: Registry>(&self, reg: &R) -> Option<RawVal> {
        let v = reg.read(self.hive, self.key, self.name).ok().flatten()?;
        let n = number(&v)?;
        let bad = match self.bad {
            Bad::Is(x) => n == x,
            Bad::Below(x) => n < x,
            Bad::Not(good) => !good.contains(&n),
        };
        bad.then_some(v)
    }
}

/// The values to put back for one repair: (hive, key, name, Windows' own value).
pub fn wrong_values<R: Registry>(reg: &R, id: &str) -> Vec<(Hive, String, String, Option<RawVal>)> {
    all()
        .into_iter()
        .filter(|r| r.id == id)
        .flat_map(|r| r.checks)
        .filter(|c| c.found(reg).is_some())
        .map(|c| (c.hive, c.key.to_string(), c.name.to_string(), c.normal))
        .collect()
}

pub fn scan<R: Registry>(reg: &R, chosen: &dyn Fn(Hive, &str, &str) -> bool) -> Vec<Finding> {
    all()
        .into_iter()
        .filter_map(|r| {
            let details: Vec<String> = r
                .checks
                .iter()
                .filter(|c| !chosen(c.hive, c.key, c.name))
                .filter_map(|c| {
                    let v = c.found(reg)?;
                    let n = if c.name == "Start" { format!("{} service", c.key.rsplit('\\').next().unwrap_or(c.key)) } else { c.name.to_string() };
                    Some(format!("{n} is {}, normally {}", crate::log::show(Some(&v)), crate::log::show(c.normal.as_ref())))
                })
                .collect();
            (!details.is_empty()).then(|| Finding { id: r.id.into(), title: r.title.into(), why: r.why.into(), details })
        })
        .collect()
}
