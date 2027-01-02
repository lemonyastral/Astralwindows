//! Astral core: Windows tweak logic with no UI dependencies.
//!
//! Everything that touches Windows goes through two small traits
//! ([`Registry`] and [`Shell`]) so the logic can be tested on any OS.

pub mod bench;
pub mod bios;
pub mod cores;
pub mod debloat;
pub mod drivers;
pub mod edge;
pub mod engine;
pub mod features;
pub mod fps;
pub mod crashes;
pub mod games;
pub mod gpu_clock;
pub mod gpu_heat;
pub mod gpu_power;
pub mod hogs;
pub mod job;
pub mod journal;
pub mod junk;
pub mod kept;
pub mod lag;
pub mod latency;
pub mod log;
pub mod network;
pub mod nvidia;
pub mod onedrive;
pub mod overlays;
pub mod programs;
pub mod regclean;
pub mod regfiles;
pub mod repair;
pub mod restore;
pub mod servers;
pub mod startup;
pub mod stutter;
#[cfg(test)]
pub(crate) mod testutil;
pub mod sensors;
pub mod tweaks;
pub mod types;
pub mod update;
pub mod winget;

pub mod chip;
#[cfg(windows)]
pub mod live;
#[cfg(windows)]
pub mod native;
#[cfg(windows)]
pub mod nvml;
#[cfg(windows)]
pub mod real;

pub use engine::{Engine, Listing, OptionInfo, RestoreOutcome, TweakInfo};
pub use types::{Hive, RawVal, Registry, Shell, ShellOutput};
