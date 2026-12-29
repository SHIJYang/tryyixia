//! Tide clock phases and shared constants.

use serde::{Deserialize, Serialize};

/// The four phases of one tide wave.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TidePhase {
    /// Low water: building, collecting, preparation.
    Low,
    /// Water rises from low to peak.
    Rise,
    /// Water holds at peak and the assault is at full strength.
    Peak,
    /// Water falls again; remaining enemies are stranded.
    Fall,
}

impl TidePhase {
    /// Chinese label used by UI and logs.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Low => "低潮",
            Self::Rise => "涨潮",
            Self::Peak => "高潮",
            Self::Fall => "退潮",
        }
    }

    /// Stable snake_case id.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Rise => "rise",
            Self::Peak => "peak",
            Self::Fall => "fall",
        }
    }
}

/// Discrete tile elevations for tiers 0..=3.
pub const ELEVATIONS: [f32; 4] = [0.12, 0.38, 0.64, 0.92];
/// Elevation of the centre tile (never floods).
pub const CENTER_ELEVATION: f32 = 1.06;
/// Island radius in hex steps.
pub const ISLAND_RADIUS: i32 = 5;
/// Length of a channel route from open water to the core (`radius + 1`).
pub const ROUTE_LENGTH: f32 = ISLAND_RADIUS as f32 + 1.0;
/// Route parameter where the route enters the outer tile.
pub const ROUTE_ENTRY: f32 = 1.0;

/// Total tiles of a complete hexagonal island of `ISLAND_RADIUS`.
pub const fn total_tiles() -> usize {
    (1 + 3 * ISLAND_RADIUS * (ISLAND_RADIUS + 1)) as usize
}

/// Tiles occupied by the four radial tide channels.
pub const fn total_channel_tiles() -> usize {
    4 * ISLAND_RADIUS as usize
}

/// Buildable tiles (everything except the core and the four channels).
pub const fn total_buildable_tiles() -> usize {
    total_tiles() - total_channel_tiles() - 1
}
/// Seconds a runtime buff indicator stays visible.
pub const BANNER_SECS: f32 = 2.8;
