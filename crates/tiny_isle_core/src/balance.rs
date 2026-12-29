//! Headless balance bot used by tests and the balance report binary.

use crate::boon::BoonId;
use crate::config::{BalanceConfig, BuildingKind, ChapterDef, Cost, EnemyKind};
use crate::hex::Hex;
use crate::sim::{Command, Outcome, Sim};

/// Result of one automated run.
#[derive(Clone, Debug)]
pub struct RunReport {
    /// Chapter id.
    pub chapter_id: String,
    /// Difficulty id.
    pub difficulty_id: String,
    /// Seed used.
    pub seed: u64,
    /// Outcome.
    pub outcome: Outcome,
    /// Wave number reached (1-based).
    pub wave_reached: u32,
    /// Remaining core health fraction.
    pub core_fraction: f32,
    /// Remaining core health.
    pub core_hp: f32,
    /// Run time in seconds.
    pub seconds: f32,
    /// Number of buildings at the end.
    pub buildings: u32,
    /// Chosen boons.
    pub boons: Vec<BoonId>,
    /// Leaks (enemies that reached the core).
    pub leaks: u32,
    /// Kills.
    pub kills: u32,
    /// Wood stock at the end.
    pub wood: f32,
    /// Pearl stock at the end.
    pub pearls: f32,
}

/// Boon preference order for the bot.
const BOON_PRIORITY: [BoonId; 15] = [
    BoonId::PearlGain,
    BoonId::MillSurge,
    BoonId::WardenRange,
    BoonId::RaiseDiscount,
    BoonId::MortarEcho,
    BoonId::HarpoonForge,
    BoonId::TideResonance,
    BoonId::WardenChill,
    BoonId::WaveStipend,
    BoonId::MoonBlessing,
    BoonId::EbbEcho,
    BoonId::WhitecapTempo,
    BoonId::LastStand,
    BoonId::ExtraClam,
    BoonId::ExtraDriftwood,
];

fn boon_rank(id: BoonId) -> usize {
    BOON_PRIORITY.iter().position(|&b| b == id).unwrap_or(99)
}

/// Simulates a full campaign chapter with the greedy tide-aware bot.
#[must_use]
pub fn run_campaign(
    balance: &BalanceConfig,
    chapter: &ChapterDef,
    difficulty: &str,
    seed: u64,
) -> RunReport {
    let mut sim = match Sim::new(balance, chapter, difficulty, false, seed) {
        Ok(s) => s,
        Err(_) => {
            return RunReport {
                chapter_id: chapter.id.clone(),
                difficulty_id: difficulty.to_string(),
                seed,
                outcome: Outcome::Defeat,
                wave_reached: 0,
                core_fraction: 0.0,
                core_hp: 0.0,
                seconds: 0.0,
                buildings: 0,
                boons: Vec::new(),
                leaks: 0,
                kills: 0,
                wood: 0.0,
                pearls: 0.0,
            };
        }
    };
    let dt = 1.0 / 60.0;
    let mut bot = AutoPlayer::new(seed);
    let mut guard = 0u32;
    loop {
        guard += 1;
        if guard > 2_000_000 {
            break;
        }
        bot.update(&mut sim);
        if sim.outcome.is_some() {
            break;
        }
        sim.step(dt);
    }
    let outcome = sim.outcome.unwrap_or(Outcome::Defeat);
    RunReport {
        chapter_id: chapter.id.clone(),
        difficulty_id: difficulty.to_string(),
        seed,
        outcome,
        wave_reached: sim.wave_number(),
        core_fraction: if sim.core_max_hp > 0.0 {
            sim.core_hp / sim.core_max_hp
        } else {
            0.0
        },
        core_hp: sim.core_hp,
        seconds: sim.run_time,
        buildings: sim.buildings.len() as u32,
        boons: sim.boons.clone(),
        leaks: sim.stats.leaks,
        kills: sim.stats.kills,
        wood: sim.wood,
        pearls: sim.pearls,
    }
}

/// Public tide-aware auto player shared by the balance report and the client autoplay mode.
#[derive(Clone, Debug)]
pub struct AutoPlayer {
    last_decision: f32,
}

impl AutoPlayer {
    /// Creates an auto player.
    pub fn new(_seed: u64) -> Self {
        Self {
            last_decision: -1.0,
        }
    }

    /// Advances the bot by one frame: collects pickups, picks boons, manages the island
    /// during low tide and triggers reactive abilities mid-wave.
    pub fn update(&mut self, sim: &mut Sim) {
        self.collect_pickups(sim);
        if sim.awaiting_boon {
            self.pick_boon(sim);
            return;
        }
        if sim.outcome.is_some() {
            return;
        }
        if sim.phase == crate::tide::TidePhase::Low && sim.run_time - self.last_decision > 0.25 {
            self.last_decision = sim.run_time;
            self.manage(sim);
            if sim.phase == crate::tide::TidePhase::Low {
                let _ = sim.execute(Command::CallTideEarly);
            }
        }
        if sim.phase != crate::tide::TidePhase::Low {
            self.combat_actions(sim);
        }
    }

    fn collect_pickups(&mut self, sim: &mut Sim) {
        let ids: Vec<u32> = sim
            .pickups
            .iter()
            .filter(|p| sim.tile_is_dry_now(p.tile))
            .map(|p| p.id)
            .collect();
        for id in ids {
            let _ = sim.execute(Command::CollectPickup { id });
        }
    }

    fn pick_boon(&mut self, sim: &mut Sim) {
        if sim.boon_offers.is_empty() {
            return;
        }
        let mut best = 0usize;
        let mut best_rank = usize::MAX;
        for (i, &id) in sim.boon_offers.iter().enumerate() {
            let rank = boon_rank(id);
            if rank < best_rank {
                best_rank = rank;
                best = i;
            }
        }
        let _ = sim.execute(Command::ChooseBoon { index: best });
    }

    fn combat_actions(&mut self, sim: &mut Sim) {
        // Use the Ebb Horn if a tower or the mill is flooded at peak, or a boss is close.
        if sim.phase == crate::tide::TidePhase::Peak && sim.check_horn().is_ok() {
            let flooded_tower = sim
                .buildings
                .iter()
                .any(|b| b.kind.is_tower() && !sim.is_building_dry(b));
            let boss_close = sim
                .enemies
                .iter()
                .any(|e| e.boss && !e.dead && crate::tide::ROUTE_LENGTH - e.s < 1.6);
            if flooded_tower || boss_close {
                let _ = sim.execute(Command::UseHorn);
            }
        }
    }

    fn manage(&mut self, sim: &mut Sim) {
        // Repair at low tide when damaged.
        if sim.core_hp / sim.core_max_hp < 0.70 && sim.check_repair().is_ok() {
            let _ = sim.execute(Command::RepairCore);
        }
        // Loop over purchases until nothing affordable is useful.
        for _ in 0..40 {
            if self.try_safety_raise(sim) {
                continue;
            }
            if self.try_build(sim) {
                continue;
            }
            if self.try_upgrade(sim) {
                continue;
            }
            break;
        }
    }

    fn next_peak(sim: &Sim) -> f32 {
        sim.current_peak()
    }

    fn try_safety_raise(&mut self, sim: &mut Sim) -> bool {
        let peak = Self::next_peak(sim);
        let eps = sim.balance.tide.flood_eps;
        // Protect wardens first (they ignore their own aura) then other dry-critical assets.
        let mut candidates: Vec<(u8, u32)> = Vec::new();
        for b in &sim.buildings {
            let dry_h = sim.building_dry_height(b);
            if dry_h <= peak + eps {
                let raises_left = sim.balance.building(b.kind).max_raises > b.raises;
                if raises_left {
                    let priority = match b.kind {
                        BuildingKind::Warden => 0,
                        BuildingKind::TideMill => 1,
                        BuildingKind::Mortar => 2,
                        BuildingKind::Harpoon => 3,
                        BuildingKind::Shed => 4,
                    };
                    candidates.push((priority, b.id));
                }
            }
        }
        candidates.sort_unstable();
        for (_, id) in candidates {
            if sim.check_raise(id).is_ok() {
                if sim.execute(Command::RaiseBuilding { id }).is_ok() {
                    return true;
                }
            }
        }
        false
    }

    fn count(&self, sim: &Sim, kind: BuildingKind) -> usize {
        sim.buildings.iter().filter(|b| b.kind == kind).count()
    }

    fn try_build(&mut self, sim: &mut Sim) -> bool {
        let wave = sim.wave_index;
        let towers: usize = sim.buildings.iter().filter(|b| b.kind.is_tower()).count();
        let target_towers = match wave {
            0..=1 => 2,
            2..=3 => 4,
            4..=5 => 6,
            _ => 8,
        };
        let want = if self.count(sim, BuildingKind::Shed) < 1 + usize::from(wave >= 3) {
            Some(BuildingKind::Shed)
        } else if self.count(sim, BuildingKind::TideMill) < 1 + usize::from(wave >= 3) {
            Some(BuildingKind::TideMill)
        } else if towers < 1 {
            Some(BuildingKind::Harpoon)
        } else if self.count(sim, BuildingKind::Warden) < 1 {
            Some(BuildingKind::Warden)
        } else if towers < target_towers {
            // Alternate harpoon and mortar, starting with a mortar once 2 harpoons exist.
            let mortars = self.count(sim, BuildingKind::Mortar);
            if mortars * 2 < towers + 1 || (wave >= 2 && mortars < 1) {
                Some(BuildingKind::Mortar)
            } else {
                Some(BuildingKind::Harpoon)
            }
        } else if self.count(sim, BuildingKind::Warden) < 2 && wave >= 5 {
            Some(BuildingKind::Warden)
        } else {
            None
        };
        let Some(kind) = want else {
            return false;
        };
        let Some(tile) = self.best_tile(sim, kind) else {
            return false;
        };
        sim.execute(Command::PlaceBuilding { kind, tile }).is_ok()
    }

    fn try_upgrade(&mut self, sim: &mut Sim) -> bool {
        // Upgrade economy and towers in a balanced order, keeping a small reserve early.
        let reserve_wood = 4.0;
        let mut order: Vec<(u8, u32)> = Vec::new();
        for b in &sim.buildings {
            let maxed = b.level >= sim.balance.building(b.kind).max_level;
            if maxed {
                continue;
            }
            let priority = match b.kind {
                BuildingKind::TideMill => 0,
                BuildingKind::Mortar => 1,
                BuildingKind::Harpoon => 2,
                BuildingKind::Warden => 3,
                BuildingKind::Shed => 4,
            };
            order.push((priority, b.id));
        }
        order.sort_unstable();
        for (_, id) in order {
            if sim.wood < reserve_wood {
                return false;
            }
            if sim.check_upgrade(id).is_ok() && sim.execute(Command::UpgradeBuilding { id }).is_ok()
            {
                return true;
            }
        }
        false
    }

    fn best_tile(&self, sim: &Sim, kind: BuildingKind) -> Option<Hex> {
        let peak = sim.current_peak();
        let eps = sim.balance.tide.flood_eps;
        let def = sim.balance.building(kind);
        let mut best: Option<(f32, Hex)> = None;
        for tile in &sim.map.tiles {
            if !tile.buildable || sim.building_at(tile.hex).is_some() {
                continue;
            }
            if sim.water + eps >= tile.elevation {
                continue;
            }
            // Base survivability at next peak: will it flood with current raises?
            let mut score = 0.0_f32;
            match kind {
                BuildingKind::Shed => {
                    // Safe high-ish ground; low floods too often.
                    score += tile.elevation * 14.0;
                }
                BuildingKind::TideMill => {
                    // Tidal sweet spot: deck below peak, wheel top above peak if possible.
                    let stilt_total = tile.elevation + def.stilt_bonus;
                    if stilt_total > peak + eps && tile.elevation < peak - 0.02 {
                        score += 30.0;
                    } else if stilt_total > peak + eps {
                        score += 6.0;
                    } else {
                        score -= 10.0;
                    }
                    score -= tile.elevation * 4.0;
                }
                BuildingKind::Warden => {
                    // Must stand above next peak with at most 2 raises; prefer places near towers & channels.
                    let max_h = tile.elevation + 2.0 * sim.balance.tide.raise_step;
                    if tile.elevation > peak + eps {
                        score += 12.0;
                    } else if max_h > peak + eps {
                        // Needs 1-2 raises: cheaper on higher tiles.
                        let raises_needed =
                            ((peak + eps - tile.elevation) / sim.balance.tide.raise_step).ceil();
                        score += 8.0 - raises_needed * 2.5;
                    } else {
                        continue;
                    }
                    let near = sim
                        .buildings
                        .iter()
                        .filter(|b| {
                            b.kind != BuildingKind::Warden && b.pos.distance(tile.pos) <= 1.6
                        })
                        .count() as f32;
                    score += near * 4.0 + self.channel_coverage(sim, tile.pos, 1.5) * 1.5;
                }
                BuildingKind::Harpoon | BuildingKind::Mortar => {
                    let range = def.level(1).range;
                    let max_h = tile.elevation + 2.0 * sim.balance.tide.raise_step;
                    if tile.elevation > peak + eps {
                        score += 4.0;
                    } else if max_h > peak + eps {
                        let raises_needed =
                            ((peak + eps - tile.elevation) / sim.balance.tide.raise_step).ceil();
                        score += 4.0 - raises_needed * 1.5;
                    } else {
                        continue;
                    }
                    let cover = self.channel_coverage(sim, tile.pos, range);
                    let center_bonus = 1.0 - tile.pos.length() / 6.5;
                    let warded = sim
                        .buildings
                        .iter()
                        .any(|w| w.kind == BuildingKind::Warden && w.pos.distance(tile.pos) <= 1.6);
                    score += cover * 5.0 + center_bonus * 2.0 + if warded { 1.5 } else { 0.0 };
                }
            }
            if best.is_none_or(|(s, _)| score > s) {
                best = Some((score, tile.hex));
            }
        }
        best.map(|(_, h)| h)
    }

    fn channel_coverage(&self, sim: &Sim, pos: crate::hex::Pos, range: f32) -> f32 {
        let step = 0.25;
        let mut total = 0.0;
        for ch in &sim.map.channels {
            let mut s = 0.4;
            while s <= crate::tide::ROUTE_LENGTH - 0.2 {
                let p = ch.route_pos(s, 0.0);
                if p.distance(pos) <= range {
                    total += 1.0;
                }
                s += step;
            }
        }
        total
    }
}

/// Enemy-kind summary helper used in reports.
#[must_use]
pub fn enemy_display(kind: EnemyKind) -> &'static str {
    match kind {
        EnemyKind::SprayCrab => "潮蟹",
        EnemyKind::BarnacleBrute => "藤壶卫",
        EnemyKind::GlimmerJelly => "幽光水母",
        EnemyKind::CoralShaman => "珊瑚祭司",
        EnemyKind::AbyssalColossus => "深渊巨螯",
    }
}

/// Formats a cost for report tables.
#[must_use]
pub fn format_cost_short(cost: Cost) -> String {
    format!("{:.0}/{:.0}", cost.wood, cost.pearls)
}
