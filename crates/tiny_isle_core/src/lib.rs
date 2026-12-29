//! Deterministic simulation core for Tiny Isle.
//!
//! The crate is deliberately free of rendering and engine dependencies. The
//! Bevy client sends [`sim::Command`]s and renders the resulting state and
//! [`sim::SimEvent`]s.
#![forbid(unsafe_code)]

pub mod balance;
pub mod boon;
pub mod building;
pub mod config;
pub mod enemy;
pub mod hex;
pub mod map;
pub mod rng;
pub mod save;
pub mod sim;
pub mod tide;
pub mod wave;

pub use boon::BoonId;
pub use building::{Building, BuildingState, MillState, TargetMode};
pub use config::{
    BalanceConfig, BuildingKind, ChapterDef, ChaptersConfig, EnemyKind, parse_balance,
    parse_chapters,
};
pub use enemy::{Pickup, PickupKind, ProjectileKind};
pub use hex::{Hex, Pos};
pub use rng::Rng;
pub use save::{Profile, RunSnapshot, RunStats, Settings, parse_profile, parse_snapshot};
pub use sim::{Command, Outcome, Sim, SimError, SimEvent};
pub use tide::TidePhase;
