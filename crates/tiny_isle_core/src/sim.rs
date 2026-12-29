//! The deterministic game simulation: commands in, ticked state + events out.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::boon::{
    BoonId, DRIFTWOOD_BONUS_WOOD, EBB_STRAND_BONUS, ENDLESS_ECHO_HEAL, ENDLESS_ECHO_PEARLS,
    ENDLESS_ECHO_WOOD, HARPOON_STRANDED_BONUS, LAST_STAND_CORE_FRACTION, MORTAR_SPLASH_BONUS,
    WAVE_STIPEND_PEARLS, WHITECAP_SECS,
};
use crate::building::{Building, BuildingState, MillState, TargetMode, new_building};
use crate::config::{
    BalanceConfig, BuildingKind, ChapterDef, Cost, DifficultyDef, EnemyKind, SpawnGroup, WaveDef,
};
use crate::enemy::{Enemy, KillCause, Pickup, PickupKind, Projectile, ProjectileKind};
use crate::hex::{Hex, Pos, smoothstep};
use crate::map::IslandMap;
use crate::rng::Rng;
use crate::save::{RunSnapshot, RunStats, SNAPSHOT_SCHEMA_VERSION};
use crate::tide::{ROUTE_LENGTH, TidePhase};
use crate::wave::{PendingSpawn, flatten_spawns, generate_endless_wave, wave_hp_scale};

/// Player/build-order commands accepted by the simulation.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Build a structure on a tile.
    PlaceBuilding {
        /// Building kind.
        kind: BuildingKind,
        /// Target tile.
        tile: Hex,
    },
    /// Upgrade a building by one level.
    UpgradeBuilding {
        /// Building id.
        id: u32,
    },
    /// Raise a building's foundation by one step.
    RaiseBuilding {
        /// Building id.
        id: u32,
    },
    /// Sell a building for a partial refund.
    SellBuilding {
        /// Building id.
        id: u32,
    },
    /// Cycle or set a tower's target priority.
    SetTargetMode {
        /// Building id.
        id: u32,
        /// New priority.
        mode: TargetMode,
    },
    /// Repair the core (low tide only).
    RepairCore,
    /// Collect a pickup.
    CollectPickup {
        /// Pickup id.
        id: u32,
    },
    /// Trigger the Ebb Horn.
    UseHorn,
    /// End the low tide early and start the rise.
    CallTideEarly,
    /// Choose one of the offered boons.
    ChooseBoon {
        /// Index into `boon_offers`.
        index: usize,
    },
}

/// Simulation errors (player-facing Chinese messages).
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum SimError {
    /// Unknown tile.
    #[error("地块不存在")]
    TileNotFound,
    /// Centre or channel tile.
    #[error("潮道与岛心不可建造")]
    TileNotBuildable,
    /// Tile already has a building.
    #[error("这里已经有建筑了")]
    TileOccupied,
    /// Tile is currently underwater.
    #[error("地块在水下，等退潮后再建")]
    TileUnderwater,
    /// Not enough resources.
    #[error("资源不足：需要 {wood:.0} 木材、{pearls:.0} 潮珠")]
    InsufficientResources {
        /// Required wood.
        wood: f32,
        /// Required pearls.
        pearls: f32,
    },
    /// Building id not found.
    #[error("建筑不存在")]
    BuildingNotFound,
    /// Already at max level.
    #[error("已达最高等级")]
    MaxLevel,
    /// Already raised twice.
    #[error("地基已达最高")]
    MaxRaises,
    /// Pickup id not found.
    #[error("拾取物不存在")]
    PickupNotFound,
    /// Pickup is already underwater.
    #[error("它已经被潮水带走了")]
    PickupUnavailable,
    /// Horn is cooling down.
    #[error("退潮号角冷却中（还需 {0:.1} 秒）")]
    HornOnCooldown(f32),
    /// Horn cannot be used at low tide.
    #[error("低潮时无需使用退潮号角")]
    HornNotDuringLow,
    /// Repair only during low tide.
    #[error("只能在低潮时修补信标")]
    RepairNotDuringLow,
    /// Core is full.
    #[error("信标耐久已满")]
    CoreFull,
    /// Not waiting for a boon choice.
    #[error("当前无需选择潮汐馈赠")]
    NotAwaitingBoon,
    /// Invalid offer index.
    #[error("无效的馈赠选择")]
    InvalidBoonChoice,
    /// Run already ended.
    #[error("本局已经结束")]
    RunFinished,
    /// Difficulty id missing.
    #[error("未知难度：{0}")]
    UnknownDifficulty(String),
    /// Snapshot does not match the setup.
    #[error("存档与当前章节或难度不匹配")]
    SnapshotMismatch,
}

/// Run outcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Outcome {
    /// All waves survived.
    Victory,
    /// Core health reached zero.
    Defeat,
}

/// Presentation-facing simulation events.
#[derive(Clone, Debug, PartialEq)]
pub enum SimEvent {
    /// Tide phase changed.
    TidePhaseChanged {
        /// New phase.
        phase: TidePhase,
        /// 1-based wave number.
        wave: u32,
    },
    /// Low tide began for a wave.
    LowTideStarted {
        /// 1-based wave number.
        wave: u32,
    },
    /// Tide was called early.
    TideCalledEarly {
        /// Bonus wood granted.
        bonus_wood: f32,
    },
    /// Building placed.
    BuildingPlaced {
        /// Id.
        id: u32,
        /// Kind.
        kind: BuildingKind,
        /// Tile.
        tile: Hex,
        /// Position.
        pos: Pos,
        /// Auto-collected pickup reward, if any.
        auto_wood: f32,
        /// Auto-collected pickup pearls, if any.
        auto_pearls: f32,
    },
    /// Building upgraded.
    BuildingUpgraded {
        /// Id.
        id: u32,
        /// Kind.
        kind: BuildingKind,
        /// New level.
        level: u8,
        /// Position.
        pos: Pos,
    },
    /// Building foundation raised.
    BuildingRaised {
        /// Id.
        id: u32,
        /// Kind.
        kind: BuildingKind,
        /// New raise count.
        raises: u8,
        /// Position.
        pos: Pos,
    },
    /// Building sold.
    BuildingSold {
        /// Id.
        id: u32,
        /// Kind.
        kind: BuildingKind,
        /// Position.
        pos: Pos,
        /// Wood refunded.
        wood_refund: f32,
        /// Pearls refunded.
        pearl_refund: f32,
    },
    /// Core repaired.
    CoreRepaired {
        /// Health restored.
        amount: f32,
        /// New core health.
        hp: f32,
    },
    /// Pickup spawned.
    PickupSpawned {
        /// Id.
        id: u32,
        /// Kind.
        kind: PickupKind,
        /// Tile.
        tile: Hex,
        /// Position.
        pos: Pos,
    },
    /// Pickup collected.
    PickupCollected {
        /// Id.
        id: u32,
        /// Kind.
        kind: PickupKind,
        /// Tile.
        tile: Hex,
        /// Wood gained.
        wood: f32,
        /// Pearls gained.
        pearls: f32,
        /// True when a building auto-collected it.
        auto: bool,
    },
    /// Pickup washed away by the tide.
    PickupWashed {
        /// Id.
        id: u32,
        /// Kind.
        kind: PickupKind,
        /// Tile.
        tile: Hex,
        /// Position.
        pos: Pos,
    },
    /// Enemy spawned.
    EnemySpawned {
        /// Id.
        id: u32,
        /// Kind.
        kind: EnemyKind,
        /// Channel.
        channel: u8,
        /// Position.
        pos: Pos,
    },
    /// Enemy took damage.
    EnemyHit {
        /// Id.
        id: u32,
        /// Kind.
        kind: EnemyKind,
        /// Position.
        pos: Pos,
        /// Damage dealt.
        damage: f32,
        /// Heavy hit feedback.
        heavy: bool,
    },
    /// Enemy killed.
    EnemyKilled {
        /// Id.
        id: u32,
        /// Kind.
        kind: EnemyKind,
        /// Position.
        pos: Pos,
        /// Pearls awarded.
        pearls: f32,
        /// What killed it.
        cause: KillCause,
    },
    /// Enemy reached the core.
    EnemyReachedCore {
        /// Id.
        id: u32,
        /// Kind.
        kind: EnemyKind,
        /// Position.
        pos: Pos,
        /// Core damage.
        damage: f32,
        /// Remaining core health.
        core_hp: f32,
    },
    /// Boss split into adds.
    BossSplit {
        /// Boss id.
        boss_id: u32,
        /// Boss position.
        pos: Pos,
        /// Number of adds.
        count: u32,
    },
    /// Shaman heal pulse.
    ShamanHeal {
        /// Shaman position.
        pos: Pos,
        /// Heal radius.
        radius: f32,
        /// Heal amount.
        amount: f32,
    },
    /// Projectile created.
    ProjectileSpawned {
        /// Projectile id.
        id: u32,
        /// Kind.
        kind: ProjectileKind,
        /// Source position.
        from: Pos,
        /// Target position.
        to: Pos,
        /// True for heavy hits.
        heavy: bool,
    },
    /// Projectile landed.
    ProjectileImpact {
        /// Projectile id.
        id: u32,
        /// Kind.
        kind: ProjectileKind,
        /// Impact position.
        pos: Pos,
        /// Splash radius (0 for harpoon).
        radius: f32,
        /// Enemies hit.
        hit_count: u32,
    },
    /// Projectile fizzled.
    ProjectileExpired {
        /// Projectile id.
        id: u32,
        /// Kind.
        kind: ProjectileKind,
        /// Position.
        pos: Pos,
    },
    /// Enemy washed away at the end of the fall.
    EnemyWashed {
        /// Id.
        id: u32,
        /// Kind.
        kind: EnemyKind,
        /// Position.
        pos: Pos,
    },
    /// Ebb Horn activated.
    HornUsed {
        /// Duration.
        duration: f32,
    },
    /// Ebb Horn ended.
    HornEnded,
    /// Wave cleared.
    WaveCleared {
        /// 1-based wave number.
        wave: u32,
        /// Wood reward.
        wood_reward: f32,
        /// Pearl reward.
        pearl_reward: f32,
        /// Enemies washed away without bounty.
        washed: u32,
    },
    /// Endless mode only: all 15 boons were already collected, so this wave
    /// clear grants an automatic "tide echo" (heal + resources) and advances
    /// straight to the next low tide instead of waiting for a boon pick.
    EndlessEcho {
        /// 1-based wave number that just ended.
        wave: u32,
        /// Wood granted.
        wood: f32,
        /// Pearls granted.
        pearls: f32,
        /// Core HP actually restored (clamped by missing HP).
        heal: f32,
    },
    /// A boon was chosen.
    BoonChosen {
        /// Chosen boon.
        boon: BoonId,
    },
    /// Run ended.
    GameOver {
        /// Outcome.
        outcome: Outcome,
        /// Final wave number.
        wave: u32,
    },
}

/// Target info cached when a tower picks an enemy.
#[derive(Clone, Copy, Debug)]
struct TargetInfo {
    enemy_id: u32,
    pos: Pos,
    channel: u8,
    s: f32,
    lane: f32,
    speed_effective: f32,
}

/// Complete game simulation.
#[derive(Clone, Debug)]
pub struct Sim {
    /// Balance data.
    pub balance: BalanceConfig,
    /// Chapter definition (map, wave tables, modifiers).
    pub chapter: ChapterDef,
    /// Difficulty definition.
    pub difficulty: DifficultyDef,
    /// Whether this is an endless run.
    pub endless: bool,
    /// Map derived from the chapter.
    pub map: IslandMap,
    /// Run seed.
    pub seed: u64,
    /// Deterministic RNG.
    pub rng: Rng,
    /// Current wave index (0-based).
    pub wave_index: u32,
    /// Number of waves in the campaign chapter.
    pub campaign_wave_count: u32,
    /// Wave definitions (campaign: preloaded; endless: generated on demand).
    pub waves: Vec<WaveDef>,
    /// Current tide phase.
    pub phase: TidePhase,
    /// Seconds left in the current phase.
    pub phase_timer: f32,
    /// Total seconds of the current phase.
    pub phase_total: f32,
    /// Actual water height used for gameplay.
    pub water: f32,
    /// Water height the tide itself would have without the Ebb Horn.
    pub base_water: f32,
    /// Remaining Ebb Horn effect time.
    pub horn_remaining: f32,
    /// Remaining Ebb Horn cooldown.
    pub horn_cooldown: f32,
    /// Seconds elapsed since the rise began (0 during low tide).
    pub rise_elapsed: f32,
    /// Seconds elapsed since the rise began, frozen during fall.
    pub wave_elapsed: f32,
    /// Pending spawns of the current wave.
    pub pending_spawns: Vec<PendingSpawn>,
    /// Cursor into `pending_spawns`.
    pub spawn_cursor: usize,
    /// Wood stock.
    pub wood: f32,
    /// Pearl stock.
    pub pearls: f32,
    /// Core health.
    pub core_hp: f32,
    /// Core max health.
    pub core_max_hp: f32,
    /// Buildings.
    pub buildings: Vec<Building>,
    /// Living enemies.
    pub enemies: Vec<Enemy>,
    /// Projectiles in flight.
    pub projectiles: Vec<Projectile>,
    /// Collectibles on the island.
    pub pickups: Vec<Pickup>,
    /// Chosen boons.
    pub boons: Vec<BoonId>,
    /// Current boon offers.
    pub boon_offers: Vec<BoonId>,
    /// Waiting for the player to choose a boon.
    pub awaiting_boon: bool,
    /// Final outcome, if any.
    pub outcome: Option<Outcome>,
    /// Run statistics.
    pub stats: RunStats,
    /// Total run time in seconds.
    pub run_time: f32,
    /// Wave scaling cached for boss splits.
    hp_scale: f32,
    speed_scale: f32,
    bounty_scale: f32,
    /// Id allocator.
    next_id: u32,
}

impl Sim {
    /// Creates a fresh run.
    ///
    /// # Errors
    /// Returns [`SimError::UnknownDifficulty`] if the difficulty id is unknown.
    pub fn new(
        balance: &BalanceConfig,
        chapter: &ChapterDef,
        difficulty_id: &str,
        endless: bool,
        seed: u64,
    ) -> Result<Self, SimError> {
        let difficulty = balance
            .difficulty(difficulty_id)
            .cloned()
            .ok_or_else(|| SimError::UnknownDifficulty(difficulty_id.to_string()))?;
        let map = IslandMap::from_chapter(chapter);
        let waves = if endless {
            vec![generate_endless_wave(0, seed)]
        } else {
            chapter.waves.clone()
        };
        let campaign_wave_count = chapter.waves.len() as u32;
        let mult = difficulty.start_bonus_mult;
        let core_max_hp = chapter.core_hp;
        let seed = if seed == 0 { 0x5EED_1234 } else { seed };
        let mut sim = Self {
            balance: balance.clone(),
            chapter: chapter.clone(),
            difficulty,
            endless,
            map,
            seed,
            rng: Rng::new(seed),
            wave_index: 0,
            campaign_wave_count,
            waves,
            phase: TidePhase::Low,
            phase_timer: 0.0,
            phase_total: 1.0,
            water: balance.tide.low_water,
            base_water: balance.tide.low_water,
            horn_remaining: 0.0,
            horn_cooldown: 0.0,
            rise_elapsed: 0.0,
            wave_elapsed: 0.0,
            pending_spawns: Vec::new(),
            spawn_cursor: 0,
            wood: (chapter.start_wood * mult).round(),
            pearls: (chapter.start_pearls * mult).round(),
            core_hp: core_max_hp,
            core_max_hp,
            buildings: Vec::new(),
            enemies: Vec::new(),
            projectiles: Vec::new(),
            pickups: Vec::new(),
            boons: Vec::new(),
            boon_offers: Vec::new(),
            awaiting_boon: false,
            outcome: None,
            stats: RunStats::default(),
            run_time: 0.0,
            hp_scale: 1.0,
            speed_scale: 1.0,
            bounty_scale: 1.0,
            next_id: 1,
        };
        let mut ignored = Vec::new();
        sim.begin_low(&mut ignored);
        Ok(sim)
    }

    /// Restores a run from a snapshot taken at the start of a low tide.
    ///
    /// # Errors
    /// Returns an error when the snapshot does not match the setup.
    pub fn from_snapshot(
        balance: &BalanceConfig,
        chapter: &ChapterDef,
        snap: &RunSnapshot,
    ) -> Result<Self, SimError> {
        if snap.schema_version != SNAPSHOT_SCHEMA_VERSION || snap.chapter_id != chapter.id {
            return Err(SimError::SnapshotMismatch);
        }
        let mut sim = Self::new(
            balance,
            chapter,
            &snap.difficulty_id,
            snap.endless,
            snap.seed,
        )?;
        if !snap.endless && snap.wave_index >= sim.campaign_wave_count {
            return Err(SimError::SnapshotMismatch);
        }
        if snap.endless {
            while sim.waves.len() <= snap.wave_index as usize {
                let idx = sim.waves.len() as u32;
                sim.waves.push(generate_endless_wave(idx, sim.seed));
            }
        }
        sim.wave_index = snap.wave_index;
        sim.wood = snap.wood;
        sim.pearls = snap.pearls;
        sim.core_hp = snap.core_hp.min(snap.core_max_hp);
        sim.core_max_hp = snap.core_max_hp;
        sim.buildings = snap.buildings.clone();
        sim.pickups = snap.pickups.clone();
        sim.boons = snap.boons.clone();
        sim.next_id = snap.next_id;
        sim.rng = Rng::from_state(snap.rng_state);
        sim.horn_cooldown = snap.horn_cooldown;
        sim.horn_remaining = 0.0;
        sim.stats = snap.stats.clone();
        sim.outcome = None;
        sim.awaiting_boon = false;
        sim.boon_offers.clear();
        sim.enemies.clear();
        sim.projectiles.clear();
        sim.phase = TidePhase::Low;
        sim.phase_timer = sim.low_duration();
        sim.phase_total = sim.phase_timer;
        sim.water = sim.balance.tide.low_water;
        sim.base_water = sim.balance.tide.low_water;
        sim.rise_elapsed = 0.0;
        sim.wave_elapsed = 0.0;
        sim.pending_spawns = flatten_spawns(sim.current_wave());
        sim.spawn_cursor = 0;
        sim.update_scales();
        Ok(sim)
    }

    /// Captures a snapshot when the run is at the start of a low tide.
    #[must_use]
    pub fn snapshot(&self) -> Option<RunSnapshot> {
        if self.phase != TidePhase::Low
            || self.awaiting_boon
            || self.outcome.is_some()
            || self.rise_elapsed > 0.5
        {
            return None;
        }
        Some(RunSnapshot {
            schema_version: SNAPSHOT_SCHEMA_VERSION,
            chapter_id: self.chapter.id.clone(),
            difficulty_id: self.difficulty.id.clone(),
            endless: self.endless,
            seed: self.seed,
            wave_index: self.wave_index,
            wood: self.wood,
            pearls: self.pearls,
            core_hp: self.core_hp,
            core_max_hp: self.core_max_hp,
            buildings: self.buildings.clone(),
            pickups: self.pickups.clone(),
            boons: self.boons.clone(),
            next_id: self.next_id,
            rng_state: self.rng.state(),
            horn_cooldown: self.horn_cooldown,
            stats: self.stats.clone(),
        })
    }

    // ------------------------------------------------------------------
    // Queries
    // ------------------------------------------------------------------

    /// 1-based wave number.
    #[must_use]
    pub fn wave_number(&self) -> u32 {
        self.wave_index + 1
    }

    /// Current wave definition.
    #[must_use]
    pub fn current_wave(&self) -> &WaveDef {
        &self.waves[self.wave_index as usize]
    }

    /// Peak of the current wave.
    #[must_use]
    pub fn current_peak(&self) -> f32 {
        self.current_wave().peak
    }

    /// True on the last campaign wave.
    #[must_use]
    pub fn is_final_wave(&self) -> bool {
        !self.endless && self.wave_index + 1 >= self.campaign_wave_count
    }

    /// Total wave count for campaign runs.
    #[must_use]
    pub fn total_waves(&self) -> Option<u32> {
        if self.endless {
            None
        } else {
            Some(self.campaign_wave_count)
        }
    }

    /// Duration of the current low tide.
    #[must_use]
    pub fn low_duration(&self) -> f32 {
        let t = &self.balance.tide;
        if self.wave_index == 0 {
            t.first_low_secs
        } else if self.endless {
            t.endless_low_secs
        } else {
            t.low_secs
        }
    }

    /// Value of a boon if it has been chosen.
    #[must_use]
    pub fn boon_value(&self, id: BoonId) -> Option<f32> {
        if !self.boons.contains(&id) {
            return None;
        }
        self.balance
            .boons
            .iter()
            .find(|b| b.id == id)
            .map(|b| b.value)
    }

    /// True if the boon is active.
    #[must_use]
    pub fn has_boon(&self, id: BoonId) -> bool {
        self.boons.contains(&id)
    }

    /// Total pearl income multiplier from chapter + boon.
    #[must_use]
    pub fn pearl_multiplier(&self) -> f32 {
        self.chapter.pearl_mult * (1.0 + self.boon_value(BoonId::PearlGain).unwrap_or(0.0))
    }

    /// Extra dry height from Moon Blessing.
    fn moon_bonus(&self) -> f32 {
        self.boon_value(BoonId::MoonBlessing).unwrap_or(0.0)
    }

    /// Dry height without any warden protection.
    #[must_use]
    pub fn base_dry_height(&self, b: &Building) -> f32 {
        let elev = self.map.tile(b.tile).map_or(0.0, |t| t.elevation);
        let def = self.balance.building(b.kind);
        elev + def.stilt_bonus
            + f32::from(b.raises) * self.balance.tide.raise_step
            + self.moon_bonus()
    }

    /// True while a warden's own feet are dry at `water` (wardens ignore all auras).
    #[must_use]
    pub fn warden_aura_active_at_water(&self, w: &Building, water: f32) -> bool {
        w.kind == BuildingKind::Warden
            && water + self.balance.tide.flood_eps < self.base_dry_height(w)
    }

    /// True while a warden's own feet are dry at the current water level.
    #[must_use]
    pub fn warden_aura_active(&self, w: &Building) -> bool {
        self.warden_aura_active_at_water(w, self.water)
    }

    /// Warden aura radius including boons.
    #[must_use]
    pub fn warden_radius(&self, w: &Building) -> f32 {
        self.balance.building(w.kind).level(w.level).aura_radius
            + self.boon_value(BoonId::WardenRange).unwrap_or(0.0)
    }

    /// Warden slow fraction including boons.
    #[must_use]
    pub fn warden_slow(&self, w: &Building) -> f32 {
        (self.balance.building(w.kind).level(w.level).slow_pct
            + self.boon_value(BoonId::WardenChill).unwrap_or(0.0))
        .min(0.9)
    }

    /// True when another warden that stays dry at `water` covers this building.
    #[must_use]
    pub fn is_protected_by_warden_at_water(&self, b: &Building, water: f32) -> bool {
        if b.kind == BuildingKind::Warden {
            return false;
        }
        self.buildings.iter().any(|w| {
            w.kind == BuildingKind::Warden
                && w.id != b.id
                && self.warden_aura_active_at_water(w, water)
                && w.pos.distance(b.pos) <= self.warden_radius(w) + 1e-4
        })
    }

    /// True when another active warden covers this building.
    #[must_use]
    pub fn is_protected_by_warden(&self, b: &Building) -> bool {
        self.is_protected_by_warden_at_water(b, self.water)
    }

    /// Dry height of a brand-new, unraised building of `kind` placed on a tile
    /// at `elevation` (includes stilt bonus and Moon Blessing, no Warden aura).
    #[must_use]
    pub fn fresh_dry_height(&self, kind: BuildingKind, elevation: f32) -> f32 {
        elevation + self.balance.building(kind).stilt_bonus + self.moon_bonus()
    }

    /// True when a fresh Tide Mill on a tile at `elevation` would sit in its
    /// tidal band at the next peak: the base deck floods, but the stilt top
    /// stays dry (so the mill runs at double pearl output during peak tide).
    #[must_use]
    pub fn is_tidal_site_at_peak(&self, elevation: f32) -> bool {
        let peak = self.current_peak();
        let eps = self.balance.tide.flood_eps;
        elevation < peak + eps
            && self.fresh_dry_height(BuildingKind::TideMill, elevation) > peak + eps
    }

    /// Effective dry height including warden protection that is itself dry at `water`.
    #[must_use]
    pub fn dry_height_at_water(&self, b: &Building, water: f32) -> f32 {
        let ward = if self.is_protected_by_warden_at_water(b, water) {
            self.balance.tide.ward_bonus
        } else {
            0.0
        };
        self.base_dry_height(b) + ward
    }

    /// Effective dry height at the current water level including warden protection.
    #[must_use]
    pub fn building_dry_height(&self, b: &Building) -> f32 {
        self.dry_height_at_water(b, self.water)
    }

    /// True if the building is currently above water.
    #[must_use]
    pub fn is_building_dry(&self, b: &Building) -> bool {
        self.water + self.balance.tide.flood_eps < self.building_dry_height(b)
    }

    /// High-level state for UI badges at the current water level.
    #[must_use]
    pub fn building_state(&self, b: &Building) -> BuildingState {
        self.building_state_at_water(b, self.water)
    }

    /// High-level state for UI badges if the water were at `water`.
    #[must_use]
    pub fn building_state_at_water(&self, b: &Building, water: f32) -> BuildingState {
        if b.kind == BuildingKind::Warden {
            if self.warden_aura_active_at_water(b, water) {
                BuildingState::Active
            } else {
                BuildingState::Swamped
            }
        } else if water + self.balance.tide.flood_eps < self.dry_height_at_water(b, water) {
            BuildingState::Active
        } else {
            BuildingState::Flooded
        }
    }

    /// Tide-mill operating state at the current water level.
    #[must_use]
    pub fn mill_state(&self, b: &Building) -> MillState {
        self.mill_state_at_water(b, self.water)
    }

    /// Tide-mill operating state if the water were at `water`.
    #[must_use]
    pub fn mill_state_at_water(&self, b: &Building, water: f32) -> MillState {
        if b.kind != BuildingKind::TideMill
            || water + self.balance.tide.flood_eps >= self.dry_height_at_water(b, water)
        {
            return MillState::Flooded;
        }
        let elev = self.map.tile(b.tile).map_or(0.0, |t| t.elevation);
        if water > elev + self.balance.tide.flood_eps {
            MillState::Tidal
        } else {
            MillState::Low
        }
    }

    /// Effective dry height at the next wave's peak high-water line.
    #[must_use]
    pub fn peak_dry_height(&self, b: &Building) -> f32 {
        self.dry_height_at_water(b, self.current_peak())
    }

    /// Predicted building state at the next wave's peak high-water line.
    #[must_use]
    pub fn peak_building_state(&self, b: &Building) -> BuildingState {
        self.building_state_at_water(b, self.current_peak())
    }

    /// Predicted Tide Mill state at the next wave's peak high-water line.
    #[must_use]
    pub fn peak_mill_state(&self, b: &Building) -> MillState {
        self.mill_state_at_water(b, self.current_peak())
    }

    /// Active wardens as `(pos, radius, slow)`.
    #[must_use]
    pub fn active_wardens(&self) -> Vec<(Pos, f32, f32)> {
        self.buildings
            .iter()
            .filter(|w| self.warden_aura_active(w))
            .map(|w| (w.pos, self.warden_radius(w), self.warden_slow(w)))
            .collect()
    }

    /// Current production rates `(wood/s, pearls/s)` for UI and ticking.
    #[must_use]
    pub fn production_rates(&self) -> (f32, f32) {
        let mut wood = 0.0;
        let mut pearls = 0.0;
        for b in &self.buildings {
            let active = if b.kind == BuildingKind::Warden {
                self.warden_aura_active(b)
            } else {
                self.is_building_dry(b)
            };
            if !active {
                continue;
            }
            let def = self.balance.building(b.kind);
            let lv = def.level(b.level);
            match b.kind {
                BuildingKind::Shed => wood += lv.production_base,
                BuildingKind::TideMill => {
                    let v = if self.mill_state(b) == MillState::Tidal {
                        lv.production_tidal
                            * (1.0 + self.boon_value(BoonId::MillSurge).unwrap_or(0.0))
                    } else {
                        lv.production_base
                    };
                    pearls += v * self.pearl_multiplier();
                }
                _ => {}
            }
        }
        (wood, pearls)
    }

    /// Attack-speed multiplier from boons and current phase.
    #[must_use]
    pub fn attack_speed_mult(&self) -> f32 {
        let mut m = 1.0;
        if self.phase == TidePhase::Peak {
            m += self.boon_value(BoonId::TideResonance).unwrap_or(0.0);
        }
        if self.phase == TidePhase::Rise && self.rise_elapsed <= WHITECAP_SECS {
            m += self.boon_value(BoonId::WhitecapTempo).unwrap_or(0.0);
        }
        m
    }

    /// Damage multiplier for a tower kind from boons.
    #[must_use]
    pub fn damage_mult(&self, kind: BuildingKind) -> f32 {
        let mut m = 1.0;
        match kind {
            BuildingKind::Harpoon => m += self.boon_value(BoonId::HarpoonForge).unwrap_or(0.0),
            BuildingKind::Mortar => m += self.boon_value(BoonId::MortarEcho).unwrap_or(0.0),
            _ => {}
        }
        if self.core_max_hp > 0.0 && self.core_hp / self.core_max_hp < LAST_STAND_CORE_FRACTION {
            m += self.boon_value(BoonId::LastStand).unwrap_or(0.0);
        }
        m
    }

    /// True if the tile is above water right now.
    #[must_use]
    pub fn tile_is_dry_now(&self, hex: Hex) -> bool {
        self.map
            .tile(hex)
            .is_some_and(|t| self.water + self.balance.tide.flood_eps < t.elevation)
    }

    /// Total spawns scheduled for the current wave.
    #[must_use]
    pub fn wave_total_spawns(&self) -> u32 {
        self.current_wave().groups.iter().map(|g| g.count).sum()
    }

    /// Remaining spawns + living enemies.
    #[must_use]
    pub fn wave_remaining(&self) -> u32 {
        let pending = self.pending_spawns.len().saturating_sub(self.spawn_cursor) as u32;
        let alive = self.enemies.iter().filter(|e| !e.dead).count() as u32;
        pending + alive
    }

    /// Enemies with the given id.
    #[must_use]
    pub fn enemy_by_id(&self, id: u32) -> Option<&Enemy> {
        self.enemies.iter().find(|e| e.id == id)
    }

    /// Building with the given id.
    #[must_use]
    pub fn building_by_id(&self, id: u32) -> Option<&Building> {
        self.buildings.iter().find(|b| b.id == id)
    }

    /// Building on a tile.
    #[must_use]
    pub fn building_at(&self, tile: Hex) -> Option<&Building> {
        self.buildings.iter().find(|b| b.tile == tile)
    }

    /// Current position of an enemy.
    #[must_use]
    pub fn enemy_pos(&self, e: &Enemy) -> Pos {
        self.map.route_pos(e.channel, e.s, e.lane)
    }

    /// Current position of a pickup tile.
    #[must_use]
    pub fn pickup_pos(&self, p: &Pickup) -> Pos {
        p.pos
    }

    /// Checks whether a building can be placed now and returns its cost.
    ///
    /// # Errors
    /// Returns the blocking reason.
    pub fn check_place(&self, kind: BuildingKind, tile: Hex) -> Result<Cost, SimError> {
        if self.outcome.is_some() {
            return Err(SimError::RunFinished);
        }
        let Some(t) = self.map.tile(tile) else {
            return Err(SimError::TileNotFound);
        };
        if !t.buildable {
            return Err(SimError::TileNotBuildable);
        }
        if self.building_at(tile).is_some() {
            return Err(SimError::TileOccupied);
        }
        if self.water + self.balance.tide.flood_eps >= t.elevation {
            return Err(SimError::TileUnderwater);
        }
        let cost = self.balance.building(kind).cost;
        self.check_afford(cost)?;
        Ok(cost)
    }

    /// Checks whether a building can be upgraded and returns the cost.
    ///
    /// # Errors
    /// Returns the blocking reason.
    pub fn check_upgrade(&self, id: u32) -> Result<Cost, SimError> {
        if self.outcome.is_some() {
            return Err(SimError::RunFinished);
        }
        let b = self.building_by_id(id).ok_or(SimError::BuildingNotFound)?;
        let def = self.balance.building(b.kind);
        if b.level >= def.max_level {
            return Err(SimError::MaxLevel);
        }
        let cost = def
            .upgrade_costs
            .get(usize::from(b.level - 1))
            .copied()
            .unwrap_or_default();
        self.check_afford(cost)?;
        Ok(cost)
    }

    /// Cost of the next upgrade (ignores affordability).
    #[must_use]
    pub fn next_upgrade_cost(&self, b: &Building) -> Option<Cost> {
        let def = self.balance.building(b.kind);
        if b.level >= def.max_level {
            None
        } else {
            def.upgrade_costs.get(usize::from(b.level - 1)).copied()
        }
    }

    /// Checks whether a foundation can be raised and returns the cost.
    ///
    /// # Errors
    /// Returns the blocking reason.
    pub fn check_raise(&self, id: u32) -> Result<Cost, SimError> {
        if self.outcome.is_some() {
            return Err(SimError::RunFinished);
        }
        let b = self.building_by_id(id).ok_or(SimError::BuildingNotFound)?;
        let def = self.balance.building(b.kind);
        if b.raises >= def.max_raises {
            return Err(SimError::MaxRaises);
        }
        let cost = self.raise_cost_for(b.kind);
        self.check_afford(cost)?;
        Ok(cost)
    }

    /// Raise cost for a kind after boon discounts.
    #[must_use]
    pub fn raise_cost_for(&self, kind: BuildingKind) -> Cost {
        let base = self.balance.building(kind).raise_cost;
        let mult = 1.0 - self.boon_value(BoonId::RaiseDiscount).unwrap_or(0.0);
        Cost {
            wood: base.wood * mult,
            pearls: base.pearls * mult,
        }
    }

    /// Cost of one foundation raise for a building (ignores affordability).
    #[must_use]
    pub fn next_raise_cost(&self, b: &Building) -> Option<Cost> {
        let def = self.balance.building(b.kind);
        if b.raises >= def.max_raises {
            None
        } else {
            Some(self.raise_cost_for(b.kind))
        }
    }

    /// Refund value of a building.
    #[must_use]
    pub fn sell_value(&self, b: &Building) -> Cost {
        let r = self.balance.tide.sell_refund;
        Cost {
            wood: b.invested.wood * r,
            pearls: b.invested.pearls * r,
        }
    }

    /// Cost of repairing the core (ignores phase/health).
    #[must_use]
    pub fn repair_cost(&self) -> Cost {
        self.balance.tide.repair_cost
    }

    /// Checks whether the core can be repaired now.
    ///
    /// # Errors
    /// Returns the blocking reason.
    pub fn check_repair(&self) -> Result<Cost, SimError> {
        if self.outcome.is_some() {
            return Err(SimError::RunFinished);
        }
        if self.phase != TidePhase::Low || self.awaiting_boon {
            return Err(SimError::RepairNotDuringLow);
        }
        if self.core_hp >= self.core_max_hp {
            return Err(SimError::CoreFull);
        }
        let cost = self.repair_cost();
        self.check_afford(cost)?;
        Ok(cost)
    }

    /// Checks whether the Ebb Horn can be used.
    ///
    /// # Errors
    /// Returns the blocking reason.
    pub fn check_horn(&self) -> Result<(), SimError> {
        if self.outcome.is_some() {
            return Err(SimError::RunFinished);
        }
        if self.horn_cooldown > 0.0 {
            return Err(SimError::HornOnCooldown(self.horn_cooldown));
        }
        if self.phase == TidePhase::Low || self.awaiting_boon {
            return Err(SimError::HornNotDuringLow);
        }
        Ok(())
    }

    fn check_afford(&self, cost: Cost) -> Result<(), SimError> {
        if self.wood + 1e-4 < cost.wood || self.pearls + 1e-4 < cost.pearls {
            Err(SimError::InsufficientResources {
                wood: cost.wood,
                pearls: cost.pearls,
            })
        } else {
            Ok(())
        }
    }

    fn spend(&mut self, cost: Cost) {
        self.wood = (self.wood - cost.wood).max(0.0);
        self.pearls = (self.pearls - cost.pearls).max(0.0);
    }

    fn alloc_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        id
    }

    // ------------------------------------------------------------------
    // Commands
    // ------------------------------------------------------------------

    /// Applies a player command, returning the events it produced.
    ///
    /// # Errors
    /// Returns a [`SimError`] when the command is not allowed.
    pub fn execute(&mut self, command: Command) -> Result<Vec<SimEvent>, SimError> {
        let mut events = Vec::new();
        match command {
            Command::PlaceBuilding { kind, tile } => {
                let cost = self.check_place(kind, tile)?;
                self.spend(cost);
                let mut auto_wood = 0.0;
                let mut auto_pearls = 0.0;
                if let Some(p) = self.pickups.iter().find(|p| p.tile == tile).cloned() {
                    self.pickups.retain(|x| x.id != p.id);
                    let (w, pe) = self.pickup_reward(&p);
                    if p.kind == PickupKind::Driftwood {
                        auto_wood += w;
                        self.wood += w;
                        self.stats.wood_earned += w;
                    } else {
                        auto_pearls += pe;
                        self.pearls += pe;
                        self.stats.pearls_earned += pe;
                    }
                    events.push(SimEvent::PickupCollected {
                        id: p.id,
                        kind: p.kind,
                        tile: p.tile,
                        wood: w,
                        pearls: pe,
                        auto: true,
                    });
                }
                let pos = self.map.tile(tile).map_or(Pos::ZERO, |t| t.pos);
                let id = self.alloc_id();
                self.buildings.push(new_building(id, kind, tile, pos, cost));
                self.stats.built_total += 1;
                events.push(SimEvent::BuildingPlaced {
                    id,
                    kind,
                    tile,
                    pos,
                    auto_wood,
                    auto_pearls,
                });
            }
            Command::UpgradeBuilding { id } => {
                let cost = self.check_upgrade(id)?;
                self.spend(cost);
                let idx = self
                    .buildings
                    .iter()
                    .position(|b| b.id == id)
                    .ok_or(SimError::BuildingNotFound)?;
                let b = &mut self.buildings[idx];
                b.level += 1;
                b.invested.wood += cost.wood;
                b.invested.pearls += cost.pearls;
                let (kind, level, pos) = (b.kind, b.level, b.pos);
                events.push(SimEvent::BuildingUpgraded {
                    id,
                    kind,
                    level,
                    pos,
                });
            }
            Command::RaiseBuilding { id } => {
                let cost = self.check_raise(id)?;
                self.spend(cost);
                let idx = self
                    .buildings
                    .iter()
                    .position(|b| b.id == id)
                    .ok_or(SimError::BuildingNotFound)?;
                let b = &mut self.buildings[idx];
                b.raises += 1;
                b.invested.wood += cost.wood;
                b.invested.pearls += cost.pearls;
                let (kind, raises, pos) = (b.kind, b.raises, b.pos);
                events.push(SimEvent::BuildingRaised {
                    id,
                    kind,
                    raises,
                    pos,
                });
            }
            Command::SellBuilding { id } => {
                if self.outcome.is_some() {
                    return Err(SimError::RunFinished);
                }
                let idx = self
                    .buildings
                    .iter()
                    .position(|b| b.id == id)
                    .ok_or(SimError::BuildingNotFound)?;
                let b = self.buildings.remove(idx);
                let refund = self.sell_value(&b);
                self.wood += refund.wood;
                self.pearls += refund.pearls;
                events.push(SimEvent::BuildingSold {
                    id: b.id,
                    kind: b.kind,
                    pos: b.pos,
                    wood_refund: refund.wood,
                    pearl_refund: refund.pearls,
                });
            }
            Command::SetTargetMode { id, mode } => {
                let b = self
                    .buildings
                    .iter_mut()
                    .find(|b| b.id == id)
                    .ok_or(SimError::BuildingNotFound)?;
                b.target_mode = mode;
            }
            Command::RepairCore => {
                let cost = self.check_repair()?;
                self.spend(cost);
                let amount = (self.core_max_hp - self.core_hp).min(self.balance.tide.repair_amount);
                self.core_hp += amount;
                events.push(SimEvent::CoreRepaired {
                    amount,
                    hp: self.core_hp,
                });
            }
            Command::CollectPickup { id } => {
                if self.outcome.is_some() {
                    return Err(SimError::RunFinished);
                }
                let idx = self
                    .pickups
                    .iter()
                    .position(|p| p.id == id)
                    .ok_or(SimError::PickupNotFound)?;
                let dry = self.tile_is_dry_now(self.pickups[idx].tile);
                if !dry {
                    return Err(SimError::PickupUnavailable);
                }
                let p = self.pickups.remove(idx);
                let (w, pe) = self.pickup_reward(&p);
                self.wood += w;
                self.pearls += pe;
                self.stats.wood_earned += w;
                self.stats.pearls_earned += pe;
                events.push(SimEvent::PickupCollected {
                    id: p.id,
                    kind: p.kind,
                    tile: p.tile,
                    wood: w,
                    pearls: pe,
                    auto: false,
                });
            }
            Command::UseHorn => {
                self.check_horn()?;
                let cd = self.balance.tide.horn_cooldown
                    * (1.0 - self.boon_value(BoonId::EbbEcho).unwrap_or(0.0));
                self.horn_remaining = self.balance.tide.horn_secs;
                self.horn_cooldown = cd;
                self.stats.horn_uses += 1;
                events.push(SimEvent::HornUsed {
                    duration: self.balance.tide.horn_secs,
                });
            }
            Command::CallTideEarly => {
                if self.outcome.is_some() {
                    return Err(SimError::RunFinished);
                }
                if self.phase != TidePhase::Low || self.awaiting_boon {
                    return Ok(events);
                }
                let per = self.balance.early_call_secs_per_wood.max(0.01);
                let bonus =
                    ((self.phase_timer / per).floor()).clamp(0.0, self.balance.early_call_max_wood);
                if bonus > 0.0 {
                    self.wood += bonus;
                    self.stats.wood_earned += bonus;
                }
                events.push(SimEvent::TideCalledEarly { bonus_wood: bonus });
                self.start_rise(&mut events);
            }
            Command::ChooseBoon { index } => {
                if !self.awaiting_boon {
                    return Err(SimError::NotAwaitingBoon);
                }
                let boon = *self
                    .boon_offers
                    .get(index)
                    .ok_or(SimError::InvalidBoonChoice)?;
                self.boons.push(boon);
                self.awaiting_boon = false;
                self.boon_offers.clear();
                events.push(SimEvent::BoonChosen { boon });
                self.wave_index += 1;
                if self.endless {
                    while self.waves.len() <= self.wave_index as usize {
                        let idx = self.waves.len() as u32;
                        self.waves.push(generate_endless_wave(idx, self.seed));
                    }
                } else if self.wave_index >= self.campaign_wave_count {
                    // Should be unreachable: final waves finish as victory.
                    self.outcome = Some(Outcome::Victory);
                    return Ok(events);
                }
                self.begin_low(&mut events);
            }
        }
        Ok(events)
    }

    fn pickup_reward(&self, p: &Pickup) -> (f32, f32) {
        match p.kind {
            PickupKind::Driftwood => (p.wood, 0.0),
            PickupKind::PearlClam => {
                let pearls = (p.pearls * self.pearl_multiplier()).round();
                (0.0, pearls)
            }
        }
    }

    // ------------------------------------------------------------------
    // Wave / tide lifecycle
    // ------------------------------------------------------------------

    fn update_scales(&mut self) {
        let wave = self.current_wave().clone();
        self.hp_scale = wave_hp_scale(
            &wave,
            self.chapter.wave_hp_growth,
            self.wave_index,
            self.endless,
        ) * self.chapter.enemy_hp_mult
            * self.difficulty.enemy_hp_mult;
        self.speed_scale = self.chapter.enemy_speed_mult * self.difficulty.enemy_speed_mult;
        self.bounty_scale = self.difficulty.bounty_mult;
    }

    fn begin_low(&mut self, events: &mut Vec<SimEvent>) {
        let low = self.balance.tide.low_water;
        self.phase = TidePhase::Low;
        let low_dur = self.low_duration();
        self.phase_timer = low_dur;
        self.phase_total = low_dur.max(0.01);
        self.water = low;
        self.base_water = low;
        self.rise_elapsed = 0.0;
        self.wave_elapsed = 0.0;
        self.spawn_cursor = 0;
        self.enemies.clear();
        self.projectiles.clear();
        self.pickups.clear();
        self.pending_spawns = flatten_spawns(self.current_wave());
        self.update_scales();
        if self.wave_index > 0 {
            if let Some(v) = self.boon_value(BoonId::WaveStipend) {
                let wood = v.round();
                self.wood += wood;
                self.stats.wood_earned += wood;
                self.pearls += WAVE_STIPEND_PEARLS;
                self.stats.pearls_earned += WAVE_STIPEND_PEARLS;
            }
        }
        self.spawn_pickups(events);
        events.push(SimEvent::LowTideStarted {
            wave: self.wave_number(),
        });
    }

    fn spawn_pickups(&mut self, events: &mut Vec<SimEvent>) {
        let cfg = self.balance.pickups.clone();
        let extra_clam = self.boon_value(BoonId::ExtraClam).unwrap_or(0.0).round() as u32;
        let extra_drift = self
            .boon_value(BoonId::ExtraDriftwood)
            .unwrap_or(0.0)
            .round() as u32;
        let want_clams = cfg.clam_count + extra_clam;
        let want_drift = cfg.driftwood_count + extra_drift;
        let total = (want_clams + want_drift) as usize;
        let peak = self.current_peak();
        let eps = self.balance.tide.flood_eps;
        let low = self.balance.tide.low_water;

        let mut flooded: Vec<usize> = Vec::new();
        let mut fallback: Vec<usize> = Vec::new();
        for (i, t) in self.map.tiles.iter().enumerate() {
            if !t.buildable || self.building_at(t.hex).is_some() {
                continue;
            }
            // Must be exposed right now.
            if low + eps >= t.elevation {
                continue;
            }
            if t.elevation < peak + eps {
                flooded.push(i);
            } else {
                fallback.push(i);
            }
        }
        self.rng.shuffle(&mut flooded);
        self.rng.shuffle(&mut fallback);
        let mut chosen: Vec<usize> = Vec::new();
        chosen.extend(flooded.into_iter().take(total));
        if chosen.len() < total {
            // Prefer the lowest remaining tiles as a fallback.
            fallback.sort_by(|&a, &b| {
                self.map.tiles[a]
                    .elevation
                    .total_cmp(&self.map.tiles[b].elevation)
            });
            for idx in fallback {
                if chosen.len() >= total {
                    break;
                }
                if !chosen.contains(&idx) {
                    chosen.push(idx);
                }
            }
        }
        for (n, tile_idx) in chosen.into_iter().enumerate() {
            let t = &self.map.tiles[tile_idx];
            let (tile, pos) = (t.hex, t.pos);
            let kind = if n < want_clams as usize {
                PickupKind::PearlClam
            } else {
                PickupKind::Driftwood
            };
            let (wood, pearls) = match kind {
                PickupKind::PearlClam => {
                    let base = self
                        .rng
                        .range_u32_between(cfg.clam_min.max(1), cfg.clam_max.max(cfg.clam_min));
                    (0.0, base as f32)
                }
                PickupKind::Driftwood => {
                    let mut w = self
                        .rng
                        .range_f32(cfg.driftwood_min, cfg.driftwood_max)
                        .round();
                    if extra_drift > 0 {
                        w += DRIFTWOOD_BONUS_WOOD;
                    }
                    (w, 0.0)
                }
            };
            let id = self.alloc_id();
            self.pickups.push(Pickup {
                id,
                kind,
                tile,
                pos,
                wood,
                pearls,
                age: 0.0,
            });
            events.push(SimEvent::PickupSpawned {
                id,
                kind,
                tile,
                pos,
            });
        }
    }

    fn start_rise(&mut self, events: &mut Vec<SimEvent>) {
        let t = &self.balance.tide;
        self.phase = TidePhase::Rise;
        self.phase_timer = t.rise_secs;
        self.phase_total = t.rise_secs.max(0.01);
        self.rise_elapsed = 0.0;
        self.wave_elapsed = 0.0;
        events.push(SimEvent::TidePhaseChanged {
            phase: TidePhase::Rise,
            wave: self.wave_number(),
        });
    }

    fn finish_wave(&mut self, events: &mut Vec<SimEvent>) {
        let mut washed = 0u32;
        for e in self.enemies.drain(..) {
            if !e.dead {
                washed += 1;
                let pos = self.map.route_pos(e.channel, e.s, e.lane);
                events.push(SimEvent::EnemyWashed {
                    id: e.id,
                    kind: e.kind,
                    pos,
                });
            }
        }
        for p in self.projectiles.drain(..) {
            if !p.dead {
                events.push(SimEvent::ProjectileExpired {
                    id: p.id,
                    kind: p.kind,
                    pos: p.pos,
                });
            }
        }
        for p in self.pickups.drain(..) {
            events.push(SimEvent::PickupWashed {
                id: p.id,
                kind: p.kind,
                tile: p.tile,
                pos: p.pos,
            });
        }
        self.horn_remaining = 0.0;
        self.base_water = self.balance.tide.low_water;
        self.water = self.balance.tide.low_water;
        let wave_num = self.wave_number();
        let wood_reward = self.balance.clear_reward.wood;
        let pearl_reward = (self.balance.clear_reward.pearls * self.pearl_multiplier()).round();
        self.wood += wood_reward;
        self.pearls += pearl_reward;
        self.stats.wood_earned += wood_reward;
        self.stats.pearls_earned += pearl_reward;
        self.stats.waves_cleared = wave_num;
        events.push(SimEvent::WaveCleared {
            wave: wave_num,
            wood_reward,
            pearl_reward,
            washed,
        });
        if self.is_final_wave() {
            self.outcome = Some(Outcome::Victory);
            events.push(SimEvent::GameOver {
                outcome: Outcome::Victory,
                wave: wave_num,
            });
        } else {
            let offers = self.roll_boons(3);
            if offers.is_empty() && self.endless {
                // Every one of the 15 boons is already owned. Never leave the
                // endless run waiting on an empty offer: grant a tide echo and
                // roll straight into the next low tide.
                let missing = (self.core_max_hp - self.core_hp).max(0.0);
                let heal = ENDLESS_ECHO_HEAL.min(missing);
                self.core_hp = (self.core_hp + heal).min(self.core_max_hp);
                self.wood += ENDLESS_ECHO_WOOD;
                self.stats.wood_earned += ENDLESS_ECHO_WOOD;
                self.pearls += ENDLESS_ECHO_PEARLS;
                self.stats.pearls_earned += ENDLESS_ECHO_PEARLS;
                events.push(SimEvent::EndlessEcho {
                    wave: wave_num,
                    wood: ENDLESS_ECHO_WOOD,
                    pearls: ENDLESS_ECHO_PEARLS,
                    heal,
                });
                self.wave_index += 1;
                while self.waves.len() <= self.wave_index as usize {
                    let idx = self.waves.len() as u32;
                    self.waves.push(generate_endless_wave(idx, self.seed));
                }
                self.awaiting_boon = false;
                self.boon_offers.clear();
                self.begin_low(events);
            } else {
                self.awaiting_boon = true;
                self.boon_offers = offers;
            }
        }
    }

    fn roll_boons(&mut self, count: usize) -> Vec<BoonId> {
        let mut pool: Vec<BoonId> = self
            .balance
            .boons
            .iter()
            .map(|b| b.id)
            .filter(|id| !self.boons.contains(id))
            .collect();
        self.rng.shuffle(&mut pool);
        pool.truncate(count);
        pool
    }

    // ------------------------------------------------------------------
    // Tick
    // ------------------------------------------------------------------

    /// Advances the simulation by `dt` seconds.
    pub fn step(&mut self, dt: f32) -> Vec<SimEvent> {
        let mut events = Vec::new();
        if dt <= 0.0 || self.awaiting_boon || self.outcome.is_some() {
            return events;
        }
        self.run_time += dt;
        let tide = self.balance.tide.clone();
        if self.horn_cooldown > 0.0 {
            self.horn_cooldown = (self.horn_cooldown - dt).max(0.0);
        }
        if self.horn_remaining > 0.0 {
            self.horn_remaining = (self.horn_remaining - dt).max(0.0);
            if self.horn_remaining <= 0.0 {
                events.push(SimEvent::HornEnded);
            }
        }

        // Phase progression.
        match self.phase {
            TidePhase::Low => {
                self.phase_timer -= dt;
                if self.phase_timer <= 0.0 {
                    self.start_rise(&mut events);
                }
            }
            TidePhase::Rise => {
                self.phase_timer -= dt;
                self.rise_elapsed += dt;
                self.wave_elapsed += dt;
                if self.phase_timer <= 0.0 {
                    self.phase = TidePhase::Peak;
                    self.phase_timer = tide.peak_secs;
                    self.phase_total = tide.peak_secs.max(0.01);
                    events.push(SimEvent::TidePhaseChanged {
                        phase: TidePhase::Peak,
                        wave: self.wave_number(),
                    });
                }
            }
            TidePhase::Peak => {
                self.phase_timer -= dt;
                self.rise_elapsed += dt;
                self.wave_elapsed += dt;
                if self.phase_timer <= 0.0 {
                    self.phase = TidePhase::Fall;
                    self.phase_timer = tide.fall_secs;
                    self.phase_total = tide.fall_secs.max(0.01);
                    events.push(SimEvent::TidePhaseChanged {
                        phase: TidePhase::Fall,
                        wave: self.wave_number(),
                    });
                }
            }
            TidePhase::Fall => {
                self.phase_timer -= dt;
                self.rise_elapsed += dt;
                self.wave_elapsed += dt;
                if self.phase_timer <= 0.0 {
                    self.finish_wave(&mut events);
                    return events;
                }
            }
        }

        let low = tide.low_water;
        let peak = self.current_peak();
        let ratio = if self.phase_total > 0.0 {
            (1.0 - self.phase_timer / self.phase_total).clamp(0.0, 1.0)
        } else {
            1.0
        };
        self.base_water = match self.phase {
            TidePhase::Low => low,
            TidePhase::Rise => low + (peak - low) * smoothstep(ratio),
            TidePhase::Peak => peak,
            TidePhase::Fall => low + (peak - low) * (1.0 - smoothstep(ratio)),
        };
        let horn_active = self.horn_remaining > 0.0;
        self.water = if horn_active { low } else { self.base_water };

        // Spawns during rise and peak.
        if matches!(self.phase, TidePhase::Rise | TidePhase::Peak) {
            while self.spawn_cursor < self.pending_spawns.len() {
                let next = self.pending_spawns[self.spawn_cursor];
                if self.rise_elapsed + 1e-4 < next.at {
                    break;
                }
                self.spawn_cursor += 1;
                self.spawn_enemy(next.kind, next.channel, 0.0, &mut events);
            }
        }

        // Production.
        let (wood_rate, pearl_rate) = self.production_rates();
        if wood_rate > 0.0 {
            let add = wood_rate * dt;
            self.wood += add;
            self.stats.wood_earned += add;
        }
        if pearl_rate > 0.0 {
            let add = pearl_rate * dt;
            self.pearls += add;
            self.stats.pearls_earned += add;
        }

        self.update_enemies(dt, &mut events);
        self.update_towers(dt, &mut events);
        self.update_projectiles(dt, &mut events);
        self.enemies.retain(|e| !e.dead);
        self.update_pickups(dt, &mut events);

        if self.core_hp <= 0.0 {
            self.core_hp = 0.0;
            self.outcome = Some(Outcome::Defeat);
            self.awaiting_boon = false;
            self.boon_offers.clear();
            events.push(SimEvent::GameOver {
                outcome: Outcome::Defeat,
                wave: self.wave_number(),
            });
        }
        events
    }

    fn spawn_enemy(&mut self, kind: EnemyKind, channel: u8, s: f32, events: &mut Vec<SimEvent>) {
        let def = self.balance.enemy(kind).clone();
        let lane = self.rng.range_f32(-0.26, 0.26);
        let id = self.alloc_id();
        let enemy = Enemy::from_def(
            id,
            kind,
            &def,
            self.hp_scale,
            self.speed_scale,
            self.bounty_scale,
            channel,
            s,
            lane,
        );
        let pos = self.map.route_pos(channel, s, lane);
        self.enemies.push(enemy);
        events.push(SimEvent::EnemySpawned {
            id,
            kind,
            channel,
            pos,
        });
    }

    fn update_enemies(&mut self, dt: f32, events: &mut Vec<SimEvent>) {
        let tide = self.balance.tide.clone();
        let strand_active = self.phase == TidePhase::Fall || self.horn_remaining > 0.0;
        let mut strand_dps = tide.strand_dps_pct;
        if self.has_boon(BoonId::EbbEcho) {
            strand_dps += tide.strand_dps_pct * EBB_STRAND_BONUS;
        }
        let wardens = self.active_wardens();
        let strand_speed_penalty = 1.0 - tide.strand_speed_mult;

        let mut i = 0;
        while i < self.enemies.len() {
            if self.enemies[i].dead {
                i += 1;
                continue;
            }
            self.enemies[i].age += dt;

            // Current position and ward/strand slows.
            let channel = self.enemies[i].channel;
            let s = self.enemies[i].s;
            let lane = self.enemies[i].lane;
            let pos = self.map.route_pos(channel, s, lane);
            let slow_immune = self.enemies[i].slow_immune;
            let mut slow_penalty = 0.0_f32;
            if !slow_immune {
                for &(wpos, radius, slow) in &wardens {
                    if pos.distance(wpos) <= radius + 1e-4 {
                        slow_penalty = slow_penalty.max(slow);
                    }
                }
                if strand_active {
                    slow_penalty = slow_penalty.max(strand_speed_penalty);
                }
            }
            slow_penalty = slow_penalty.clamp(0.0, 0.95);
            self.enemies[i].current_slow = slow_penalty;
            self.enemies[i].stranded = strand_active;

            // Movement.
            let speed = self.enemies[i].speed * (1.0 - slow_penalty);
            let new_s = self.enemies[i].s + speed * dt;
            if new_s >= ROUTE_LENGTH {
                let dmg = self.enemies[i].core_damage;
                let id = self.enemies[i].id;
                let kind = self.enemies[i].kind;
                self.enemies[i].dead = true;
                self.enemies[i].kill_cause = Some(KillCause::ReachedCore);
                self.core_hp = (self.core_hp - dmg).max(0.0);
                self.stats.leaks += 1;
                self.stats.core_damage_taken += dmg;
                events.push(SimEvent::EnemyReachedCore {
                    id,
                    kind,
                    pos: Pos::ZERO,
                    damage: dmg,
                    core_hp: self.core_hp,
                });
            } else {
                self.enemies[i].s = new_s;
            }

            // Stranding damage over time.
            if strand_active && !self.enemies[i].dead {
                let dot = self.enemies[i].max_hp * strand_dps * self.enemies[i].strand_resist * dt;
                self.enemies[i].hp -= dot;
                if self.enemies[i].hp <= 0.0 {
                    let cause = if self.horn_remaining > 0.0 {
                        KillCause::Horn
                    } else {
                        KillCause::Stranded
                    };
                    self.kill_enemy(i, cause, events);
                }
            }

            // Shaman heal pulse.
            if !self.enemies[i].dead
                && self.enemies[i].kind == EnemyKind::CoralShaman
                && self.enemies[i].heal_amount > 0.0
            {
                self.enemies[i].heal_timer -= dt;
                if self.enemies[i].heal_timer <= 0.0 {
                    let interval = self.enemies[i].heal_interval.max(0.1);
                    self.enemies[i].heal_timer += interval;
                    let radius = self.enemies[i].heal_radius;
                    let amount = self.enemies[i].heal_amount;
                    let healer_pos = self.map.route_pos(
                        self.enemies[i].channel,
                        self.enemies[i].s,
                        self.enemies[i].lane,
                    );
                    let mut healed_any = false;
                    for j in 0..self.enemies.len() {
                        if j == i || self.enemies[j].dead {
                            continue;
                        }
                        let p = self.map.route_pos(
                            self.enemies[j].channel,
                            self.enemies[j].s,
                            self.enemies[j].lane,
                        );
                        if p.distance(healer_pos) <= radius + 1e-4
                            && self.enemies[j].hp < self.enemies[j].max_hp
                        {
                            self.enemies[j].hp =
                                (self.enemies[j].hp + amount).min(self.enemies[j].max_hp);
                            healed_any = true;
                        }
                    }
                    if healed_any {
                        events.push(SimEvent::ShamanHeal {
                            pos: healer_pos,
                            radius,
                            amount,
                        });
                    }
                }
            }
            i += 1;
        }
    }

    fn pick_target(&self, pos: Pos, range: f32, mode: TargetMode) -> Option<TargetInfo> {
        let mut best: Option<(TargetInfo, f32)> = None;
        for e in &self.enemies {
            if e.dead {
                continue;
            }
            let ep = self.map.route_pos(e.channel, e.s, e.lane);
            let dist = ep.distance(pos);
            if dist > range + 1e-4 {
                continue;
            }
            let info = TargetInfo {
                enemy_id: e.id,
                pos: ep,
                channel: e.channel,
                s: e.s,
                lane: e.lane,
                speed_effective: e.speed * (1.0 - e.current_slow),
            };
            let better = match &best {
                None => true,
                Some((cur, cur_dist)) => match mode {
                    TargetMode::Furthest => info.s > cur.s + 1e-4,
                    TargetMode::Strongest => {
                        let cur_hp = self.enemy_by_id(cur.enemy_id).map_or(0.0, |x| x.hp);
                        let new_hp = self.enemy_by_id(info.enemy_id).map_or(0.0, |x| x.hp);
                        new_hp > cur_hp + 1e-3
                    }
                    TargetMode::Nearest => dist < *cur_dist - 1e-4,
                },
            };
            if better {
                best = Some((info, dist));
            }
        }
        best.map(|(t, _)| t)
    }

    fn update_towers(&mut self, dt: f32, events: &mut Vec<SimEvent>) {
        let speed_mult = self.attack_speed_mult();
        let mut i = 0;
        while i < self.buildings.len() {
            let kind = self.buildings[i].kind;
            if !kind.is_tower() {
                i += 1;
                continue;
            }
            self.buildings[i].cooldown = (self.buildings[i].cooldown - dt).max(0.0);
            let dry = self.is_building_dry(&self.buildings[i]);
            if !dry || self.buildings[i].cooldown > 1e-4 {
                i += 1;
                continue;
            }
            let level = self.buildings[i].level;
            let pos = self.buildings[i].pos;
            let id = self.buildings[i].id;
            let mode = self.buildings[i].target_mode;
            let lv = self.balance.building(kind).level(level).clone();
            let Some(target) = self.pick_target(pos, lv.range, mode) else {
                i += 1;
                continue;
            };
            let dmg_mult = self.damage_mult(kind);
            let proj_id = self.alloc_id();
            match kind {
                BuildingKind::Harpoon => {
                    let damage = lv.damage * dmg_mult;
                    let dist = pos.distance(target.pos);
                    self.projectiles.push(Projectile {
                        id: proj_id,
                        kind: ProjectileKind::Harpoon,
                        owner: id,
                        pos,
                        start: pos,
                        target_pos: target.pos,
                        target_enemy: Some(target.enemy_id),
                        t: 0.0,
                        duration: 0.0,
                        speed: 11.0,
                        damage,
                        splash_radius: 0.0,
                        armor_pierce: lv.armor_pierce,
                        heavy: false,
                        dead: false,
                    });
                    let _ = dist;
                    events.push(SimEvent::ProjectileSpawned {
                        id: proj_id,
                        kind: ProjectileKind::Harpoon,
                        from: pos,
                        to: target.pos,
                        heavy: false,
                    });
                    self.buildings[i].cooldown = lv.cooldown / speed_mult.max(0.1);
                }
                BuildingKind::Mortar => {
                    let damage = lv.damage * dmg_mult;
                    let dist = pos.distance(target.pos);
                    let travel = (dist / 4.0).max(0.6);
                    let pred_s =
                        (target.s + target.speed_effective * travel).min(ROUTE_LENGTH - 0.12);
                    let target_pos = self.map.route_pos(target.channel, pred_s, target.lane);
                    let splash = lv.splash_radius
                        * (1.0
                            + if self.has_boon(BoonId::MortarEcho) {
                                MORTAR_SPLASH_BONUS
                            } else {
                                0.0
                            });
                    self.projectiles.push(Projectile {
                        id: proj_id,
                        kind: ProjectileKind::Mortar,
                        owner: id,
                        pos,
                        start: pos,
                        target_pos,
                        target_enemy: None,
                        t: 0.0,
                        duration: travel,
                        speed: 0.0,
                        damage,
                        splash_radius: splash,
                        armor_pierce: lv.armor_pierce,
                        heavy: true,
                        dead: false,
                    });
                    events.push(SimEvent::ProjectileSpawned {
                        id: proj_id,
                        kind: ProjectileKind::Mortar,
                        from: pos,
                        to: target_pos,
                        heavy: true,
                    });
                    self.buildings[i].cooldown = lv.cooldown / speed_mult.max(0.1);
                }
                _ => {}
            }
            i += 1;
        }
    }

    fn update_projectiles(&mut self, dt: f32, events: &mut Vec<SimEvent>) {
        let mut i = 0;
        while i < self.projectiles.len() {
            if self.projectiles[i].dead {
                i += 1;
                continue;
            }
            let kind = self.projectiles[i].kind;
            match kind {
                ProjectileKind::Harpoon => {
                    let target_id = self.projectiles[i].target_enemy;
                    let Some(tidx) = target_id
                        .and_then(|id| self.enemies.iter().position(|e| e.id == id && !e.dead))
                    else {
                        let p = self.projectiles[i].clone();
                        self.projectiles[i].dead = true;
                        events.push(SimEvent::ProjectileExpired {
                            id: p.id,
                            kind: p.kind,
                            pos: p.pos,
                        });
                        i += 1;
                        continue;
                    };
                    let target_pos = self.map.route_pos(
                        self.enemies[tidx].channel,
                        self.enemies[tidx].s,
                        self.enemies[tidx].lane,
                    );
                    let cur = self.projectiles[i].pos;
                    let step = self.projectiles[i].speed * dt;
                    let dist = cur.distance(target_pos);
                    if dist <= step + 0.10 {
                        let pid = self.projectiles[i].id;
                        let mut dmg = self.projectiles[i].damage;
                        if self.has_boon(BoonId::HarpoonForge) && self.enemies[tidx].stranded {
                            dmg *= 1.0 + HARPOON_STRANDED_BONUS;
                        }
                        let pierce = self.projectiles[i].armor_pierce;
                        self.projectiles[i].dead = true;
                        self.projectiles[i].pos = target_pos;
                        let hit_count = u32::from(!self.enemies[tidx].dead);
                        self.apply_damage_to_enemy(
                            tidx,
                            dmg,
                            pierce,
                            false,
                            KillCause::Tower,
                            events,
                        );
                        events.push(SimEvent::ProjectileImpact {
                            id: pid,
                            kind: ProjectileKind::Harpoon,
                            pos: target_pos,
                            radius: 0.0,
                            hit_count,
                        });
                    } else {
                        let dir = (target_pos - cur).normalized();
                        self.projectiles[i].pos = cur + dir * step;
                        self.projectiles[i].target_pos = target_pos;
                    }
                }
                ProjectileKind::Mortar => {
                    let duration = self.projectiles[i].duration.max(0.05);
                    self.projectiles[i].t += dt / duration;
                    let start = self.projectiles[i].start;
                    let target = self.projectiles[i].target_pos;
                    let t = self.projectiles[i].t.clamp(0.0, 1.0);
                    self.projectiles[i].pos = start.lerp(target, t);
                    if self.projectiles[i].t >= 1.0 {
                        let pid = self.projectiles[i].id;
                        let center = target;
                        let radius = self.projectiles[i].splash_radius;
                        let damage = self.projectiles[i].damage;
                        let pierce = self.projectiles[i].armor_pierce;
                        self.projectiles[i].dead = true;
                        let mut hit_count = 0u32;
                        let mut j = 0;
                        while j < self.enemies.len() {
                            if !self.enemies[j].dead {
                                let ep = self.map.route_pos(
                                    self.enemies[j].channel,
                                    self.enemies[j].s,
                                    self.enemies[j].lane,
                                );
                                if ep.distance(center) <= radius + 1e-4 {
                                    hit_count += 1;
                                    self.apply_damage_to_enemy(
                                        j,
                                        damage,
                                        pierce,
                                        true,
                                        KillCause::Tower,
                                        events,
                                    );
                                }
                            }
                            j += 1;
                        }
                        events.push(SimEvent::ProjectileImpact {
                            id: pid,
                            kind: ProjectileKind::Mortar,
                            pos: center,
                            radius,
                            hit_count,
                        });
                    }
                }
            }
            i += 1;
        }
        self.projectiles.retain(|p| !p.dead);
    }

    /// Applies damage to enemy index `idx`; handles armour, boss split, kills and bounties.
    fn apply_damage_to_enemy(
        &mut self,
        idx: usize,
        base_damage: f32,
        armor_pierce: f32,
        heavy: bool,
        cause: KillCause,
        events: &mut Vec<SimEvent>,
    ) {
        if idx >= self.enemies.len() || self.enemies[idx].dead || base_damage <= 0.0 {
            return;
        }
        let armor = self.enemies[idx].armor;
        let damage = base_damage * (1.0 - armor * (1.0 - armor_pierce.clamp(0.0, 1.0)));
        self.enemies[idx].hp -= damage;
        let id = self.enemies[idx].id;
        let kind = self.enemies[idx].kind;
        let pos = self.map.route_pos(
            self.enemies[idx].channel,
            self.enemies[idx].s,
            self.enemies[idx].lane,
        );
        self.stats.damage_dealt += damage;
        events.push(SimEvent::EnemyHit {
            id,
            kind,
            pos,
            damage,
            heavy,
        });

        // Boss split at half health.
        if self.enemies[idx].split_at_half
            && !self.enemies[idx].split_done
            && self.enemies[idx].hp <= self.enemies[idx].max_hp * 0.5
        {
            self.enemies[idx].split_done = true;
            let count = self.enemies[idx].split_count;
            let channel = self.enemies[idx].channel;
            let boss_s = self.enemies[idx].s;
            let boss_lane = self.enemies[idx].lane;
            let def = self.balance.enemy(EnemyKind::SprayCrab).clone();
            for k in 0..count {
                let add_id = self.alloc_id();
                let s = (boss_s - 0.10 - 0.08 * k as f32).max(0.05);
                let lane = (boss_lane + (-0.22 + 0.11 * k as f32)).clamp(-0.28, 0.28);
                let add = Enemy::from_def(
                    add_id,
                    EnemyKind::SprayCrab,
                    &def,
                    self.hp_scale,
                    self.speed_scale,
                    self.bounty_scale,
                    channel,
                    s,
                    lane,
                );
                let add_pos = self.map.route_pos(channel, s, lane);
                self.enemies.push(add);
                events.push(SimEvent::EnemySpawned {
                    id: add_id,
                    kind: EnemyKind::SprayCrab,
                    channel,
                    pos: add_pos,
                });
            }
            events.push(SimEvent::BossSplit {
                boss_id: id,
                pos,
                count,
            });
        }

        if self.enemies[idx].hp <= 0.0 {
            self.kill_enemy(idx, cause, events);
        }
    }

    fn kill_enemy(&mut self, idx: usize, cause: KillCause, events: &mut Vec<SimEvent>) {
        if idx >= self.enemies.len() || self.enemies[idx].dead {
            return;
        }
        self.enemies[idx].dead = true;
        self.enemies[idx].kill_cause = Some(cause);
        let id = self.enemies[idx].id;
        let kind = self.enemies[idx].kind;
        let pos = self.map.route_pos(
            self.enemies[idx].channel,
            self.enemies[idx].s,
            self.enemies[idx].lane,
        );
        let bounty = if cause == KillCause::ReachedCore {
            0.0
        } else {
            (self.enemies[idx].bounty * self.pearl_multiplier()).round()
        };
        if bounty > 0.0 {
            self.pearls += bounty;
            self.stats.pearls_earned += bounty;
        }
        self.stats.kills += 1;
        events.push(SimEvent::EnemyKilled {
            id,
            kind,
            pos,
            pearls: bounty,
            cause,
        });
    }

    fn update_pickups(&mut self, dt: f32, events: &mut Vec<SimEvent>) {
        let eps = self.balance.tide.flood_eps;
        let water = self.water;
        let tiles = &self.map;
        let mut i = 0;
        while i < self.pickups.len() {
            self.pickups[i].age += dt;
            let elev = tiles
                .tile(self.pickups[i].tile)
                .map_or(0.0, |t| t.elevation);
            if water + eps >= elev {
                let p = self.pickups.remove(i);
                events.push(SimEvent::PickupWashed {
                    id: p.id,
                    kind: p.kind,
                    tile: p.tile,
                    pos: p.pos,
                });
            } else {
                i += 1;
            }
        }
    }
}

/// Formats a boon cost for diagnostics/tests.
#[must_use]
pub fn format_cost(cost: Cost) -> String {
    format!("{:.0}木/{:.0}珠", cost.wood, cost.pearls)
}

/// Human-readable label for a building kind (from config fallback).
#[must_use]
pub fn building_kind_label(kind: BuildingKind) -> &'static str {
    match kind {
        BuildingKind::Shed => "拾木棚",
        BuildingKind::TideMill => "潮汐磨坊",
        BuildingKind::Harpoon => "鱼叉塔",
        BuildingKind::Mortar => "潮汐炮",
        BuildingKind::Warden => "镇潮灯",
    }
}

/// Simple mapping from boon id to configured value (used by tests and UI helpers).
#[must_use]
pub fn boon_lookup(balance: &BalanceConfig, id: BoonId) -> Option<&crate::config::BoonDef> {
    balance.boons.iter().find(|b| b.id == id)
}

/// Convenience for tests: builds a default group.
#[must_use]
pub fn spawn_group(
    channel: u8,
    enemy: EnemyKind,
    count: u32,
    start: f32,
    interval: f32,
) -> SpawnGroup {
    SpawnGroup {
        channel,
        enemy,
        count,
        start,
        interval,
    }
}

/// Map of boon values precomputed (reserved for UI summaries).
#[must_use]
pub fn chosen_boon_values(sim: &Sim) -> BTreeMap<BoonId, f32> {
    sim.boons
        .iter()
        .filter_map(|&id| sim.boon_value(id).map(|v| (id, v)))
        .collect()
}
