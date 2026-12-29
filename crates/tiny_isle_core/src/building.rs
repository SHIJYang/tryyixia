//! Building entities and their derived tide states.

use serde::{Deserialize, Serialize};

use crate::config::{BuildingKind, Cost};
use crate::hex::Hex;
use crate::hex::Pos;

/// How a tower picks its target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetMode {
    /// Closest to the core beacon.
    Furthest,
    /// Highest current health.
    Strongest,
    /// Closest to the tower.
    Nearest,
}

impl TargetMode {
    /// Next mode for the cycle button.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Furthest => Self::Strongest,
            Self::Strongest => Self::Nearest,
            Self::Nearest => Self::Furthest,
        }
    }

    /// Chinese label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Furthest => "最前",
            Self::Strongest => "最强",
            Self::Nearest => "最近",
        }
    }
}

/// Runtime building instance.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Building {
    /// Unique id.
    pub id: u32,
    /// Kind.
    pub kind: BuildingKind,
    /// Tile it sits on.
    pub tile: Hex,
    /// Ground position of that tile.
    pub pos: Pos,
    /// Current level 1..=3.
    pub level: u8,
    /// Foundation raises 0..=2.
    pub raises: u8,
    /// Seconds until next shot / pulse.
    pub cooldown: f32,
    /// Target priority for towers.
    pub target_mode: TargetMode,
    /// Resources invested so far (for sell refunds).
    pub invested: Cost,
}

/// Tide-mill operating state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MillState {
    /// Swamped: no production.
    Flooded,
    /// Exposed / low water: base production.
    Low,
    /// Water is over the deck but below the wheel top: boosted tidal production.
    Tidal,
}

/// High-level state of a building for UI status badges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildingState {
    /// Fully operational.
    Active,
    /// Flooded: no production, towers cannot fire, auras off.
    Flooded,
    /// Warden whose own feet are flooded (its aura is inactive).
    Swamped,
}

/// Wave-entry helper that creates a fresh building.
#[must_use]
pub fn new_building(id: u32, kind: BuildingKind, tile: Hex, pos: Pos, cost: Cost) -> Building {
    Building {
        id,
        kind,
        tile,
        pos,
        level: 1,
        raises: 0,
        cooldown: 0.15,
        target_mode: TargetMode::Furthest,
        invested: cost,
    }
}
