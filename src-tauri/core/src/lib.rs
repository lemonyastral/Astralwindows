//! Astral core: Windows tweak logic with no UI dependencies.
//!
//! Everything that touches Windows goes through two small traits
//! ([`Registry`] and [`Shell`]) so the logic can be tested on any OS.

pub mod engine;
pub mod journal;
pub mod junk;
pub mod regclean;
pub mod sensors;
pub mod tweaks;
pub mod types;

#[cfg(windows)]
pub mod real;

pub use engine::{Engine, Listing, OptionInfo, RestoreOutcome, TweakInfo};
pub use types::{Hive, RawVal, Registry, Shell, ShellOutput};
