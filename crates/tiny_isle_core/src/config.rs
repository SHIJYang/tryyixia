//! Data-driven balance, chapters and RON loading/validation.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

use crate::boon::BoonId;
use crate::hex::Hex;
use crate::tide::{ISLAND_RADIUS, total_channel_tiles, total_tiles};

/// Schema version for the balance file.
pub const BALANCE_SCHEMA_VERSION: u32 = 1;
/// Schema version for the chapters file.
pub const CHAPTERS_SCHEMA_VERSION: u32 = 1;

/// Errors produced while loading or validating configuration.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// RON parse failure.
    #[error("failed to parse {file}: {message}")]
    Parse {
        /// File label.
        file: &'static str,
        /// Parser message.
        message: String,
    },
    /// Semantic validation failure.
    #[error("invalid config: {0}")]
    Invalid(String),
}

/// A wood + pearl price.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cost {
    /// Wood amount.
    pub wood: f32,
    /// Pearl amount.
    pub pearls: f32,
}

/// Buildable structure kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildingKind {
    /// Produces wood while dry.
    Shed,
    /// Produces pearls, with boosted output in the tidal band.
    TideMill,
    /// Rapid single-target tower.
    Harpoon,
    /// Slow splash tower with armour piercing.
    Mortar,
    /// Support lamp that keeps nearby buildings dry and slows enemies.
    Warden,
}

impl BuildingKind {
    /// All kinds in build-bar order.
    pub const ALL: [Self; 5] = [
        Self::Shed,
        Self::TideMill,
        Self::Harpoon,
        Self::Mortar,
        Self::Warden,
    ];

    /// Stable snake_case id.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Shed => "shed",
            Self::TideMill => "tide_mill",
            Self::Harpoon => "harpoon",
            Self::Mortar => "mortar",
            Self::Warden => "warden",
        }
    }

    /// True for damaging towers.
    #[must_use]
    pub const fn is_tower(self) -> bool {
        matches!(self, Self::Harpoon | Self::Mortar)
    }
}

/// Per-level stats for a building.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LevelDef {
    /// Base pearls/wood per second out of the tidal band.
    pub production_base: f32,
    /// Pearls per second in the tidal band.
    pub production_tidal: f32,
    /// Damage per shot.
    pub damage: f32,
    /// Attack or aura range in hex-distance units.
    pub range: f32,
    /// Seconds between shots.
    pub cooldown: f32,
    /// Mortar splash radius.
    pub splash_radius: f32,
    /// Fraction of enemy armour ignored (0..1).
    pub armor_pierce: f32,
    /// Warden aura radius.
    pub aura_radius: f32,
    /// Warden slow fraction (0..1).
    pub slow_pct: f32,
}

/// Building definition.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BuildingDef {
    /// Chinese display name.
    pub name: String,
    /// Short description for tooltips.
    pub desc: String,
    /// Level-1 build cost.
    pub cost: Cost,
    /// Costs to reach level 2 and 3.
    pub upgrade_costs: Vec<Cost>,
    /// Cost of one foundation raise.
    pub raise_cost: Cost,
    /// Persistent dry-height bonus (tide mill stilts).
    #[serde(default)]
    pub stilt_bonus: f32,
    /// Maximum level (must be 3).
    #[serde(default = "default_three")]
    pub max_level: u8,
    /// Maximum foundation raises (must be 2).
    #[serde(default = "default_two")]
    pub max_raises: u8,
    /// Per-level stats; length must equal `max_level`.
    pub levels: Vec<LevelDef>,
}

fn default_three() -> u8 {
    3
}
fn default_two() -> u8 {
    2
}

impl BuildingDef {
    /// Stats at a level (1-based, clamped).
    #[must_use]
    pub fn level(&self, level: u8) -> &LevelDef {
        let idx = (level.saturating_sub(1) as usize).min(self.levels.len().saturating_sub(1));
        &self.levels[idx]
    }
}

/// Enemy kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnemyKind {
    /// Fast swarm crab.
    SprayCrab,
    /// Slow armoured barnacle brute.
    BarnacleBrute,
    /// Slow-immune floating jellyfish.
    GlimmerJelly,
    /// Support shaman that heals nearby enemies.
    CoralShaman,
    /// Final-wave boss.
    AbyssalColossus,
}

impl EnemyKind {
    /// All kinds in codex order.
    pub const ALL: [Self; 5] = [
        Self::SprayCrab,
        Self::BarnacleBrute,
        Self::GlimmerJelly,
        Self::CoralShaman,
        Self::AbyssalColossus,
    ];

    /// Stable snake_case id.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::SprayCrab => "spray_crab",
            Self::BarnacleBrute => "barnacle_brute",
            Self::GlimmerJelly => "glimmer_jelly",
            Self::CoralShaman => "coral_shaman",
            Self::AbyssalColossus => "abyssal_colossus",
        }
    }
}

/// Enemy definition.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EnemyDef {
    /// Chinese display name.
    pub name: String,
    /// Short description.
    pub desc: String,
    /// Base hit points before scaling.
    pub hp: f32,
    /// Movement speed in hex distances per second.
    pub speed: f32,
    /// Fraction of incoming damage blocked (0..1).
    #[serde(default)]
    pub armor: f32,
    /// Core damage on reaching the beacon.
    pub core_damage: f32,
    /// Base pearls awarded on kill.
    pub bounty: f32,
    /// Collision/health-bar radius visual hint.
    #[serde(default = "default_radius")]
    pub radius: f32,
    /// Immune to slow effects (warden, stranding slow).
    #[serde(default)]
    pub slow_immune: bool,
    /// Health healed per pulse (shaman).
    #[serde(default)]
    pub heal_amount: f32,
    /// Heal radius in tiles.
    #[serde(default)]
    pub heal_radius: f32,
    /// Seconds between heal pulses.
    #[serde(default)]
    pub heal_interval: f32,
    /// Spawn adds once when crossing half health.
    #[serde(default)]
    pub split_at_half: bool,
    /// Number of adds spawned on split.
    #[serde(default)]
    pub split_count: u32,
    /// Multiplier on stranding damage-over-time.
    #[serde(default = "default_one")]
    pub strand_resist: f32,
    /// Boss presentation flag.
    #[serde(default)]
    pub boss: bool,
}

fn default_radius() -> f32 {
    0.2
}
fn default_one() -> f32 {
    1.0
}

/// Tide clock and global tide tuning.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TideConfig {
    /// Lowest water height.
    pub low_water: f32,
    /// Default low-tide preparation seconds.
    pub low_secs: f32,
    /// First-wave low-tide seconds.
    pub first_low_secs: f32,
    /// Seconds for the water to rise.
    pub rise_secs: f32,
    /// Seconds the water holds at peak.
    pub peak_secs: f32,
    /// Seconds for the water to fall.
    pub fall_secs: f32,
    /// Duration of the Ebb Horn effect.
    pub horn_secs: f32,
    /// Cooldown of the Ebb Horn.
    pub horn_cooldown: f32,
    /// Speed multiplier for stranded enemies (non slow-immune).
    pub strand_speed_mult: f32,
    /// Fraction of max health lost per second while stranded.
    pub strand_dps_pct: f32,
    /// Dry-height bonus one foundation raise gives.
    pub raise_step: f32,
    /// Dry-height bonus the warden aura gives.
    pub ward_bonus: f32,
    /// Dry-height bonus of the moon blessing boon.
    pub moon_blessing_bonus: f32,
    /// Float tolerance for dry checks.
    pub flood_eps: f32,
    /// Fraction of invested resources refunded on sell.
    pub sell_refund: f32,
    /// Cost to repair the core.
    pub repair_cost: Cost,
    /// Core health restored per repair.
    pub repair_amount: f32,
    /// Endless mode low-tide seconds.
    pub endless_low_secs: f32,
}

/// Difficulty tuning.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DifficultyDef {
    /// Stable id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Description.
    pub desc: String,
    /// Enemy health multiplier.
    pub enemy_hp_mult: f32,
    /// Enemy speed multiplier.
    pub enemy_speed_mult: f32,
    /// Starting resource multiplier.
    pub start_bonus_mult: f32,
    /// Pearl bounty multiplier.
    pub bounty_mult: f32,
}

/// Pickup tuning.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PickupConfig {
    /// Clams spawned per low tide.
    pub clam_count: u32,
    /// Minimum pearls per clam.
    pub clam_min: u32,
    /// Maximum pearls per clam.
    pub clam_max: u32,
    /// Driftwood bundles spawned per low tide.
    pub driftwood_count: u32,
    /// Minimum wood per bundle.
    pub driftwood_min: f32,
    /// Maximum wood per bundle.
    pub driftwood_max: f32,
}

/// Boon definition (effect logic lives in `boon.rs`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoonDef {
    /// Boon id.
    pub id: BoonId,
    /// Display name.
    pub name: String,
    /// Description shown on the card.
    pub desc: String,
    /// Numeric magnitude interpreted by the effect handler.
    #[serde(default)]
    pub value: f32,
}

/// Wave-clear reward.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClearReward {
    /// Wood granted on clearing a wave.
    pub wood: f32,
    /// Pearls granted on clearing a wave.
    pub pearls: f32,
}

/// Root balance document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BalanceConfig {
    /// Schema version.
    pub schema_version: u32,
    /// Tide tuning.
    pub tide: TideConfig,
    /// Wave-clear reward.
    pub clear_reward: ClearReward,
    /// Pickup tuning.
    pub pickups: PickupConfig,
    /// Starting resources on standard difficulty.
    pub start_wood: f32,
    /// Starting pearls on standard difficulty.
    pub start_pearls: f32,
    /// Core health.
    pub core_hp: f32,
    /// Early tide call bonus: one wood per this many remaining seconds.
    pub early_call_secs_per_wood: f32,
    /// Maximum early-call wood.
    pub early_call_max_wood: f32,
    /// Buildings keyed by kind.
    pub buildings: BTreeMap<String, BuildingDef>,
    /// Enemies keyed by kind.
    pub enemies: BTreeMap<String, EnemyDef>,
    /// Boons.
    pub boons: Vec<BoonDef>,
    /// Difficulties.
    pub difficulties: Vec<DifficultyDef>,
}

impl BalanceConfig {
    /// Looks up a building definition.
    #[must_use]
    pub fn building(&self, kind: BuildingKind) -> &BuildingDef {
        self.buildings
            .get(kind.id())
            .expect("validated balance config has every building")
    }

    /// Looks up an enemy definition.
    #[must_use]
    pub fn enemy(&self, kind: EnemyKind) -> &EnemyDef {
        self.enemies
            .get(kind.id())
            .expect("validated balance config has every enemy")
    }

    /// Looks up a difficulty.
    #[must_use]
    pub fn difficulty(&self, id: &str) -> Option<&DifficultyDef> {
        self.difficulties.iter().find(|d| d.id == id)
    }
}

/// One tile entry in a chapter map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TileDef {
    /// Axial q.
    pub q: i32,
    /// Axial r.
    pub r: i32,
    /// Elevation tier 0..3.
    pub level: u8,
}

/// A group of enemies spawned on one channel.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpawnGroup {
    /// Channel index 0..3.
    pub channel: u8,
    /// Enemy kind.
    pub enemy: EnemyKind,
    /// How many to spawn.
    pub count: u32,
    /// Seconds after the rise begins when the first enemy appears.
    pub start: f32,
    /// Seconds between enemies in this group.
    pub interval: f32,
}

/// One tide wave.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WaveDef {
    /// Peak water height of this wave.
    pub peak: f32,
    /// Spawn groups.
    pub groups: Vec<SpawnGroup>,
    /// Additional endless-mode HP scaling factor (campaign waves use 1.0).
    #[serde(default = "default_one")]
    pub hp_scale: f32,
}

/// Chapter definition.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChapterDef {
    /// Stable id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Subtitle.
    pub subtitle: String,
    /// Biome palette id: emerald / crimson / frost.
    pub biome: String,
    /// Chapter modifier description.
    pub modifier: String,
    /// Starting wood on standard difficulty.
    pub start_wood: f32,
    /// Starting pearls on standard difficulty.
    pub start_pearls: f32,
    /// Core health.
    pub core_hp: f32,
    /// Enemy HP multiplier for the chapter.
    #[serde(default = "default_one")]
    pub enemy_hp_mult: f32,
    /// Enemy speed multiplier for the chapter.
    #[serde(default = "default_one")]
    pub enemy_speed_mult: f32,
    /// Pearl income multiplier.
    #[serde(default = "default_one")]
    pub pearl_mult: f32,
    /// Growth of enemy HP per wave index.
    #[serde(default)]
    pub wave_hp_growth: f32,
    /// Tile elevations for the complete hexagonal island (`total_tiles()`).
    pub tiles: Vec<TileDef>,
    /// Four radial channel directions (indices into `HEX_DIRS`).
    pub channels: Vec<u8>,
    /// Exactly 8 waves.
    pub waves: Vec<WaveDef>,
}

/// Root chapters document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChaptersConfig {
    /// Schema version.
    pub schema_version: u32,
    /// Ordered chapters.
    pub chapters: Vec<ChapterDef>,
}

impl ChaptersConfig {
    /// Looks up a chapter by id.
    #[must_use]
    pub fn chapter(&self, id: &str) -> Option<&ChapterDef> {
        self.chapters.iter().find(|c| c.id == id)
    }
}

/// Parses and validates `balance.ron`.
///
/// # Errors
/// Returns a [`ConfigError`] when parsing or validation fails.
pub fn parse_balance(source: &str) -> Result<BalanceConfig, ConfigError> {
    let cfg: BalanceConfig = ron::from_str(source).map_err(|e| ConfigError::Parse {
        file: "balance.ron",
        message: e.to_string(),
    })?;
    validate_balance(&cfg)?;
    Ok(cfg)
}

/// Parses and validates `chapters.ron`.
///
/// # Errors
/// Returns a [`ConfigError`] when parsing or validation fails.
pub fn parse_chapters(source: &str) -> Result<ChaptersConfig, ConfigError> {
    let cfg: ChaptersConfig = ron::from_str(source).map_err(|e| ConfigError::Parse {
        file: "chapters.ron",
        message: e.to_string(),
    })?;
    validate_chapters(&cfg)?;
    Ok(cfg)
}

fn validate_balance(cfg: &BalanceConfig) -> Result<(), ConfigError> {
    let mut errs: Vec<String> = Vec::new();
    if cfg.schema_version != BALANCE_SCHEMA_VERSION {
        errs.push(format!(
            "schema_version {} != {BALANCE_SCHEMA_VERSION}",
            cfg.schema_version
        ));
    }
    if cfg.core_hp <= 0.0 {
        errs.push("core_hp must be positive".into());
    }
    if cfg.tide.raise_step <= 0.0 || cfg.tide.ward_bonus <= 0.0 {
        errs.push("raise_step and ward_bonus must be positive".into());
    }
    if cfg.tide.low_water < 0.0 {
        errs.push("low_water must be non-negative".into());
    }
    if cfg.tide.horn_cooldown <= 0.0 || cfg.tide.horn_secs <= 0.0 {
        errs.push("horn timings must be positive".into());
    }
    for kind in BuildingKind::ALL {
        match cfg.buildings.get(kind.id()) {
            None => errs.push(format!("missing building '{}'", kind.id())),
            Some(def) => {
                if def.levels.len() != usize::from(def.max_level) {
                    errs.push(format!(
                        "building '{}': {} levels, expected {}",
                        kind.id(),
                        def.levels.len(),
                        def.max_level
                    ));
                }
                if usize::from(def.max_level) != 3 || def.max_raises != 2 {
                    errs.push(format!(
                        "building '{}': max_level must be 3 and max_raises 2",
                        kind.id()
                    ));
                }
                if def.upgrade_costs.len() + 1 != usize::from(def.max_level) {
                    errs.push(format!(
                        "building '{}': upgrade_costs must have {} entries",
                        kind.id(),
                        def.max_level - 1
                    ));
                }
                for (i, lv) in def.levels.iter().enumerate() {
                    if kind.is_tower()
                        && (lv.damage <= 0.0 || lv.range <= 0.0 || lv.cooldown <= 0.0)
                    {
                        errs.push(format!(
                            "tower '{}' level {} needs damage/range/cooldown",
                            kind.id(),
                            i + 1
                        ));
                    }
                    if kind == BuildingKind::Mortar && lv.splash_radius <= 0.0 {
                        errs.push(format!("mortar level {} needs splash_radius", i + 1));
                    }
                    if kind == BuildingKind::Warden && (lv.aura_radius <= 0.0 || lv.slow_pct <= 0.0)
                    {
                        errs.push(format!("warden level {} needs aura_radius/slow_pct", i + 1));
                    }
                    if matches!(kind, BuildingKind::Shed | BuildingKind::TideMill)
                        && lv.production_base <= 0.0
                    {
                        errs.push(format!(
                            "producer '{}' level {} needs production",
                            kind.id(),
                            i + 1
                        ));
                    }
                }
                if kind == BuildingKind::TideMill
                    && def
                        .levels
                        .iter()
                        .any(|l| l.production_tidal <= l.production_base)
                {
                    errs.push("tide_mill tidal output must exceed base output".into());
                }
            }
        }
    }
    for kind in EnemyKind::ALL {
        match cfg.enemies.get(kind.id()) {
            None => errs.push(format!("missing enemy '{}'", kind.id())),
            Some(def) => {
                if def.hp <= 0.0 || def.speed <= 0.0 || def.core_damage <= 0.0 {
                    errs.push(format!(
                        "enemy '{}' needs positive hp/speed/core_damage",
                        kind.id()
                    ));
                }
                if !(0.0..1.0).contains(&def.armor) {
                    errs.push(format!("enemy '{}' armour must be in [0,1)", kind.id()));
                }
                if def.heal_amount > 0.0 && (def.heal_radius <= 0.0 || def.heal_interval <= 0.0) {
                    errs.push(format!(
                        "enemy '{}' healer needs radius/interval",
                        kind.id()
                    ));
                }
                if def.split_at_half && def.split_count == 0 {
                    errs.push(format!("enemy '{}' split needs count", kind.id()));
                }
            }
        }
    }
    if cfg.boons.len() < 8 {
        errs.push("need at least 8 boons for meaningful choices".into());
    }
    let mut seen = std::collections::BTreeSet::new();
    for b in &cfg.boons {
        if !seen.insert(b.id) {
            errs.push(format!("duplicate boon '{}'", b.id.id()));
        }
    }
    for diff in &cfg.difficulties {
        if diff.enemy_hp_mult <= 0.0 || diff.enemy_speed_mult <= 0.0 || diff.start_bonus_mult <= 0.0
        {
            errs.push(format!(
                "difficulty '{}' has non-positive multipliers",
                diff.id
            ));
        }
    }
    for required in ["relaxed", "standard", "harsh"] {
        if !cfg.difficulties.iter().any(|d| d.id == required) {
            errs.push(format!("missing difficulty '{required}'"));
        }
    }
    finish(errs)
}

fn validate_chapters(cfg: &ChaptersConfig) -> Result<(), ConfigError> {
    let mut errs: Vec<String> = Vec::new();
    if cfg.schema_version != CHAPTERS_SCHEMA_VERSION {
        errs.push(format!(
            "schema_version {} != {CHAPTERS_SCHEMA_VERSION}",
            cfg.schema_version
        ));
    }
    if cfg.chapters.is_empty() {
        errs.push("no chapters".into());
    }
    let mut ids = std::collections::BTreeSet::new();
    for ch in &cfg.chapters {
        if !ids.insert(ch.id.clone()) {
            errs.push(format!("duplicate chapter id '{}'", ch.id));
        }
        validate_chapter(ch, &mut errs);
    }
    finish(errs)
}

fn validate_chapter(ch: &ChapterDef, errs: &mut Vec<String>) {
    if ch.biome != "emerald" && ch.biome != "crimson" && ch.biome != "frost" {
        errs.push(format!("{}: unknown biome '{}'", ch.id, ch.biome));
    }
    let expected_tiles = total_tiles();
    if ch.tiles.len() != expected_tiles {
        errs.push(format!(
            "{}: expected {expected_tiles} tiles, got {}",
            ch.id,
            ch.tiles.len()
        ));
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut buildable_low = 0;
    for t in &ch.tiles {
        let h = Hex::new(t.q, t.r);
        if !seen.insert(h) {
            errs.push(format!("{}: duplicate tile ({},{})", ch.id, t.q, t.r));
        }
        if h.length() > ISLAND_RADIUS {
            errs.push(format!(
                "{}: tile ({},{}) outside radius {ISLAND_RADIUS}",
                ch.id, t.q, t.r
            ));
        }
        if t.level > 3 {
            errs.push(format!(
                "{}: tile ({},{}) has invalid level {}",
                ch.id, t.q, t.r, t.level
            ));
        }
        if h == Hex::ZERO && t.level != 3 {
            errs.push(format!("{}: centre tile level must be 3", ch.id));
        }
    }
    for q in -ISLAND_RADIUS..=ISLAND_RADIUS {
        for r in -ISLAND_RADIUS..=ISLAND_RADIUS {
            let h = Hex::new(q, r);
            if h.length() <= ISLAND_RADIUS && !seen.contains(&h) {
                errs.push(format!("{}: missing tile ({q},{r})", ch.id));
            }
        }
    }
    if ch.channels.len() != 4 {
        errs.push(format!("{}: expected 4 channels", ch.id));
    }
    let mut dirs = std::collections::BTreeSet::new();
    for &d in &ch.channels {
        if d >= 6 || !dirs.insert(d) {
            errs.push(format!(
                "{}: channel direction {d} invalid or duplicated",
                ch.id
            ));
        }
    }
    let channel_tiles: std::collections::BTreeSet<Hex> = ch
        .channels
        .iter()
        .flat_map(|&d| (1..=ISLAND_RADIUS).map(move |k| Hex::along(usize::from(d), k)))
        .collect();
    for t in &ch.tiles {
        let h = Hex::new(t.q, t.r);
        if h != Hex::ZERO && !channel_tiles.contains(&h) && t.level == 0 {
            buildable_low += 1;
        }
    }
    if buildable_low < 9 {
        errs.push(format!(
            "{}: only {buildable_low} buildable low tiles; need at least 9 for pickups",
            ch.id
        ));
    }
    // Channel spokes must not share tiles (they only share the centre).
    let distinct_channel_tiles: std::collections::BTreeSet<(i32, i32)> =
        channel_tiles.iter().map(|h| (h.q, h.r)).collect();
    let expected_channels = total_channel_tiles();
    if distinct_channel_tiles.len() != expected_channels {
        errs.push(format!(
            "{}: channel tile count {} != {expected_channels}",
            ch.id,
            distinct_channel_tiles.len()
        ));
    }
    if ch.waves.len() != 8 {
        errs.push(format!(
            "{}: expected 8 waves, got {}",
            ch.id,
            ch.waves.len()
        ));
    }
    let mut prev_peak = 0.0_f32;
    for (i, w) in ch.waves.iter().enumerate() {
        if w.peak <= prev_peak {
            errs.push(format!("{}: wave {} peak must increase", ch.id, i + 1));
        }
        if w.peak >= 1.02 {
            errs.push(format!(
                "{}: wave {} peak {} too high",
                ch.id,
                i + 1,
                w.peak
            ));
        }
        prev_peak = w.peak;
        if w.groups.is_empty() {
            errs.push(format!("{}: wave {} has no groups", ch.id, i + 1));
        }
        for g in &w.groups {
            if g.channel >= 4 {
                errs.push(format!(
                    "{}: wave {} channel {} invalid",
                    ch.id,
                    i + 1,
                    g.channel
                ));
            }
            if g.count == 0 {
                errs.push(format!("{}: wave {} group has zero count", ch.id, i + 1));
            }
            if g.interval < 0.05 {
                errs.push(format!(
                    "{}: wave {} group interval too small",
                    ch.id,
                    i + 1
                ));
            }
            if g.start < 0.0 || g.start > 22.5 {
                errs.push(format!(
                    "{}: wave {} group start {} outside rise+peak",
                    ch.id,
                    i + 1,
                    g.start
                ));
            }
        }
    }
    let last = &ch.waves[ch.waves.len() - 1];
    if !last
        .groups
        .iter()
        .any(|g| g.enemy == EnemyKind::AbyssalColossus)
    {
        errs.push(format!("{}: final wave must include the boss", ch.id));
    }
}

fn finish(errs: Vec<String>) -> Result<(), ConfigError> {
    if errs.is_empty() {
        Ok(())
    } else {
        Err(ConfigError::Invalid(errs.join("; ")))
    }
}

impl fmt::Display for BuildingKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

impl fmt::Display for EnemyKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}
