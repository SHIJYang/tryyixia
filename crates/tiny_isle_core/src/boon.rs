//! Tide boons: light roguelite modifiers chosen after each wave.

use serde::{Deserialize, Serialize};

/// Fixed secondary tuning for boon effects (descriptions in `balance.ron`).
pub const HARPOON_STRANDED_BONUS: f32 = 0.30;
pub const MORTAR_SPLASH_BONUS: f32 = 0.20;
pub const EBB_STRAND_BONUS: f32 = 0.50;
pub const DRIFTWOOD_BONUS_WOOD: f32 = 3.0;
pub const WAVE_STIPEND_PEARLS: f32 = 6.0;
pub const LAST_STAND_CORE_FRACTION: f32 = 0.40;
pub const WHITECAP_SECS: f32 = 3.0;
/// Endless-mode reward granted after a wave clear once all 15 boons are owned
/// (there is nothing left to offer, so the run must never wait for a boon pick).
pub const ENDLESS_ECHO_WOOD: f32 = 24.0;
/// Pearls granted by an Endless Echo.
pub const ENDLESS_ECHO_PEARLS: f32 = 12.0;
/// Core HP restored by an Endless Echo (capped at max HP).
pub const ENDLESS_ECHO_HEAL: f32 = 12.0;

/// Every boon in the pool. Each may be chosen at most once per run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoonId {
    /// All pearl income +25%.
    PearlGain,
    /// One extra pearl clam each low tide.
    ExtraClam,
    /// One extra driftwood bundle each low tide (+3 wood each).
    ExtraDriftwood,
    /// Tide mill tidal-band output +50%.
    MillSurge,
    /// Harpoon tower damage +20%, +30% more against stranded enemies.
    HarpoonForge,
    /// Mortar damage +15%, splash radius +20%.
    MortarEcho,
    /// Warden aura radius +0.3 tiles.
    WardenRange,
    /// Warden slow +10 percentage points.
    WardenChill,
    /// Ebb Horn cooldown -25%, stranding damage +50%.
    EbbEcho,
    /// Foundation raise cost -30%.
    RaiseDiscount,
    /// Each wave starts with +10 wood and +6 pearls.
    WaveStipend,
    /// Below 40% core health, tower damage +30%.
    LastStand,
    /// During peak tide, tower attack speed +20%.
    TideResonance,
    /// For the first 3 seconds after the rise begins, tower attack speed +50%.
    WhitecapTempo,
    /// All buildings gain +0.13 dry height.
    MoonBlessing,
}

impl BoonId {
    /// Stable snake_case id.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::PearlGain => "pearl_gain",
            Self::ExtraClam => "extra_clam",
            Self::ExtraDriftwood => "extra_driftwood",
            Self::MillSurge => "mill_surge",
            Self::HarpoonForge => "harpoon_forge",
            Self::MortarEcho => "mortar_echo",
            Self::WardenRange => "warden_range",
            Self::WardenChill => "warden_chill",
            Self::EbbEcho => "ebb_echo",
            Self::RaiseDiscount => "raise_discount",
            Self::WaveStipend => "wave_stipend",
            Self::LastStand => "last_stand",
            Self::TideResonance => "tide_resonance",
            Self::WhitecapTempo => "whitecap_tempo",
            Self::MoonBlessing => "moon_blessing",
        }
    }

    /// Every boon in codex order.
    pub const ALL: [Self; 15] = [
        Self::PearlGain,
        Self::ExtraClam,
        Self::ExtraDriftwood,
        Self::MillSurge,
        Self::HarpoonForge,
        Self::MortarEcho,
        Self::WardenRange,
        Self::WardenChill,
        Self::EbbEcho,
        Self::RaiseDiscount,
        Self::WaveStipend,
        Self::LastStand,
        Self::TideResonance,
        Self::WhitecapTempo,
        Self::MoonBlessing,
    ];
}

impl std::fmt::Display for BoonId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.id())
    }
}
