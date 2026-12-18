//! The tweak catalogue. This is the single source of truth: the UI reads it from here.

use crate::types::{Hive, RawVal};

#[derive(Clone, Copy, Debug)]
pub enum Val {
    D(u32),
    S(&'static str),
}

impl Val {
    pub fn to_raw(self) -> RawVal {
        match self {
            Val::D(n) => RawVal::Dword(n),
            Val::S(s) => RawVal::Str(s.to_string()),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RegOp {
    pub hive: Hive,
    pub key: &'static str,
    pub name: &'static str,
    /// The value that turns the tweak on.
    pub value: Val,
    /// What Windows uses by default. `None` means "the value does not exist by default".
    pub default: Option<Val>,
}

#[derive(Clone, Copy, Debug)]
pub enum Action {
    Registry(&'static [RegOp]),
    PowerPlan,
    /// Listed in the UI but not built yet.
    Planned,
}

#[derive(Clone, Copy, Debug)]
pub struct TweakDef {
    pub id: &'static str,
    pub title: &'static str,
    pub sub: &'static str,
    pub category: &'static str,
    pub advanced: bool,
    pub note: Option<&'static str>,
    pub action: Action,
}

const TELEMETRY: &[RegOp] = &[RegOp {
    hive: Hive::Hklm,
    key: r"SOFTWARE\Policies\Microsoft\Windows\DataCollection",
    name: "AllowTelemetry",
    value: Val::D(0),
    default: None,
}];

const ADS: &[RegOp] = &[RegOp {
    hive: Hive::Hkcu,
    key: r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo",
    name: "Enabled",
    value: Val::D(0),
    default: Some(Val::D(1)),
}];

const AI: &[RegOp] = &[
    RegOp {
        hive: Hive::Hklm,
        key: r"SOFTWARE\Policies\Microsoft\Windows\WindowsAI",
        name: "DisableAIDataAnalysis",
        value: Val::D(1),
        default: None,
    },
    RegOp {
        hive: Hive::Hkcu,
        key: r"Software\Policies\Microsoft\Windows\WindowsCopilot",
        name: "TurnOffWindowsCopilot",
        value: Val::D(1),
        default: None,
    },
];

const MOUSE: &[RegOp] = &[
    RegOp {
        hive: Hive::Hkcu,
        key: r"Control Panel\Mouse",
        name: "MouseSpeed",
        value: Val::S("0"),
        default: Some(Val::S("1")),
    },
    RegOp {
        hive: Hive::Hkcu,
        key: r"Control Panel\Mouse",
        name: "MouseThreshold1",
        value: Val::S("0"),
        default: Some(Val::S("6")),
    },
    RegOp {
        hive: Hive::Hkcu,
        key: r"Control Panel\Mouse",
        name: "MouseThreshold2",
        value: Val::S("0"),
        default: Some(Val::S("10")),
    },
];

const GAMEBAR: &[RegOp] = &[
    RegOp {
        hive: Hive::Hkcu,
        key: r"System\GameConfigStore",
        name: "GameDVR_Enabled",
        value: Val::D(0),
        default: Some(Val::D(1)),
    },
    RegOp {
        hive: Hive::Hkcu,
        key: r"Software\Microsoft\Windows\CurrentVersion\GameDVR",
        name: "AppCaptureEnabled",
        value: Val::D(0),
        default: Some(Val::D(1)),
    },
];

pub const TWEAKS: &[TweakDef] = &[
    TweakDef {
        id: "telemetry",
        title: "Disable telemetry",
        sub: "Limits diagnostic data sent to Microsoft",
        category: "Privacy",
        advanced: false,
        note: Some("Home and Pro editions keep the minimum level Windows requires."),
        action: Action::Registry(TELEMETRY),
    },
    TweakDef {
        id: "ads",
        title: "Remove advertising ID",
        sub: "No personalised ads inside apps",
        category: "Privacy",
        advanced: false,
        note: None,
        action: Action::Registry(ADS),
    },
    TweakDef {
        id: "recall",
        title: "Disable Recall and Copilot",
        sub: "No AI indexing running in the background",
        category: "Privacy",
        advanced: false,
        note: Some("Sign out and back in for this to take effect."),
        action: Action::Registry(AI),
    },
    TweakDef {
        id: "power",
        title: "Ultimate Performance power plan",
        sub: "Keeps the CPU at full speed",
        category: "Performance",
        advanced: false,
        note: Some("Uses more power. Best for desktops."),
        action: Action::PowerPlan,
    },
    TweakDef {
        id: "visual",
        title: "Reduce visual effects",
        sub: "Snappier menus and windows",
        category: "Performance",
        advanced: false,
        note: None,
        action: Action::Planned,
    },
    TweakDef {
        id: "services",
        title: "Pause unused services",
        sub: "Frees memory and CPU time",
        category: "Performance",
        advanced: true,
        note: None,
        action: Action::Planned,
    },
    TweakDef {
        id: "mouse",
        title: "Disable mouse acceleration",
        sub: "Raw, consistent aim",
        category: "Gaming",
        advanced: false,
        note: Some("Sign out and back in for this to take effect."),
        action: Action::Registry(MOUSE),
    },
    TweakDef {
        id: "prio",
        title: "Prioritise game processes",
        sub: "Gives your game more CPU time",
        category: "Gaming",
        advanced: false,
        note: None,
        action: Action::Planned,
    },
    TweakDef {
        id: "gamebar",
        title: "Turn off Xbox Game Bar capture",
        sub: "Stops background game recording",
        category: "Gaming",
        advanced: true,
        note: Some("Sign out and back in for this to take effect."),
        action: Action::Registry(GAMEBAR),
    },
    TweakDef {
        id: "taskbar",
        title: "Classic taskbar layout",
        sub: "Left-aligned icons, no widgets",
        category: "Appearance",
        advanced: false,
        note: None,
        action: Action::Planned,
    },
    TweakDef {
        id: "dns",
        title: "Faster DNS servers",
        sub: "Switches to Cloudflare 1.1.1.1",
        category: "Network",
        advanced: false,
        note: None,
        action: Action::Planned,
    },
    TweakDef {
        id: "latency",
        title: "Lower network latency",
        sub: "Turns off packet batching",
        category: "Network",
        advanced: true,
        note: None,
        action: Action::Planned,
    },
];

pub fn find(id: &str) -> Option<&'static TweakDef> {
    TWEAKS.iter().find(|t| t.id == id)
}
