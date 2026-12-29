//! Wave schedules, campaign helpers and the endless wave generator.

use crate::config::{EnemyKind, SpawnGroup, WaveDef};
use crate::rng::Rng;

/// A single scheduled spawn relative to the start of the rise.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PendingSpawn {
    /// Seconds after the rise begins.
    pub at: f32,
    /// Channel index 0..4.
    pub channel: u8,
    /// Enemy kind.
    pub kind: EnemyKind,
}

/// Flattens all spawn groups of a wave into a time-sorted spawn list.
#[must_use]
pub fn flatten_spawns(wave: &WaveDef) -> Vec<PendingSpawn> {
    let mut out = Vec::new();
    for g in &wave.groups {
        for i in 0..g.count {
            out.push(PendingSpawn {
                at: g.start + g.interval * i as f32,
                channel: g.channel,
                kind: g.enemy,
            });
        }
    }
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    out
}

/// Total scheduled enemies in a wave.
#[must_use]
pub fn wave_enemy_count(wave: &WaveDef) -> u32 {
    wave.groups.iter().map(|g| g.count).sum()
}

/// Maximum regular (non-boss) enemies scheduled in one endless wave.
///
/// Swarm size grows linearly in early endless waves, then saturates here so
/// deep runs stress the player with HP/speed/bosses instead of unboundedly
/// spawning hundreds of entities per wave (which would hurt frame time and
/// wade into the tide window).
pub const ENDLESS_SWARM_CAP: u32 = 120;
/// Maximum bosses in one endless wave (every fifth wave from wave 5).
pub const ENDLESS_BOSS_CAP: u32 = 3;

/// Builds an endless-mode wave for `index` (0-based).
///
/// Peaks climb towards 0.99, swarms widen, new species join and a boss arrives
/// every fifth wave; late waves cap their regular swarm and boss count while
/// HP scaling keeps climbing. The schedule always fits inside the 24-second
/// rise+peak window.
#[must_use]
pub fn generate_endless_wave(index: u32, seed: u64) -> WaveDef {
    let mut rng = Rng::new(seed.wrapping_add(u64::from(index) * 0x9E37_79B9));
    let peak = (0.30 + 0.032 * index as f32).min(0.99);
    let n = index;
    let raw_counts = [
        5 + n + n / 2,
        if n >= 2 { 1 + n / 3 } else { 0 },
        if n >= 3 { 1 + n / 4 } else { 0 },
        if n >= 4 { 1 + n / 6 } else { 0 },
    ];
    let mut counts = raw_counts;
    let raw_total: u32 = raw_counts.iter().sum();
    if raw_total > ENDLESS_SWARM_CAP {
        let scale = ENDLESS_SWARM_CAP as f32 / raw_total as f32;
        for (slot, &raw) in counts.iter_mut().zip(raw_counts.iter()) {
            *slot = if raw == 0 {
                0
            } else {
                ((raw as f32 * scale).round() as u32).max(1)
            };
        }
        // Rounding can overshoot the cap by a few; trim from the largest group.
        let mut sum: u32 = counts.iter().sum();
        while sum > ENDLESS_SWARM_CAP {
            let mut largest: Option<(usize, u32)> = None;
            for (i, &c) in counts.iter().enumerate() {
                if c > 1 && largest.is_none_or(|(_, best)| c > best) {
                    largest = Some((i, c));
                }
            }
            let Some((idx, _)) = largest else {
                break;
            };
            counts[idx] -= 1;
            sum -= 1;
        }
    }
    let crab_count = counts[0];
    let brute_count = counts[1];
    let jelly_count = counts[2];
    let shaman_count = counts[3];
    let is_boss = n > 0 && (n + 1) % 5 == 0;
    let hp_scale = 1.0 + 0.05 * n as f32;

    let mut groups = Vec::new();
    let mut cursor = [0.0_f32; 4];

    let mut push_group = |kind: EnemyKind,
                          count: u32,
                          interval: f32,
                          groups: &mut Vec<SpawnGroup>,
                          cursor: &mut [f32; 4]| {
        if count == 0 {
            return;
        }
        // Spread groups over the channels, cycling with RNG offset.
        let chunks = 1 + rng.range_usize(2 + (count >= 8) as usize);
        let base_channel = rng.range_usize(4);
        let mut remaining = count;
        for c in 0..chunks {
            if remaining == 0 {
                break;
            }
            let share = ((remaining as f32) / ((chunks - c) as f32)).ceil() as u32;
            let channel = ((base_channel + c * 2 + c) % 4) as u8;
            let start = (cursor[usize::from(channel)] + rng.range_f32(0.0, 1.2)).min(20.5);
            groups.push(SpawnGroup {
                channel,
                enemy: kind,
                count: share,
                start,
                interval,
            });
            cursor[usize::from(channel)] = start + interval * share as f32 + 0.4;
            remaining -= share;
        }
    };

    push_group(
        EnemyKind::SprayCrab,
        crab_count,
        0.55,
        &mut groups,
        &mut cursor,
    );
    if brute_count > 0 {
        push_group(
            EnemyKind::BarnacleBrute,
            brute_count,
            1.6,
            &mut groups,
            &mut cursor,
        );
    }
    if jelly_count > 0 {
        push_group(
            EnemyKind::GlimmerJelly,
            jelly_count,
            1.25,
            &mut groups,
            &mut cursor,
        );
    }
    if shaman_count > 0 {
        push_group(
            EnemyKind::CoralShaman,
            shaman_count,
            1.8,
            &mut groups,
            &mut cursor,
        );
    }
    if is_boss {
        let bosses = (1 + (n as usize / 15) as u32).min(ENDLESS_BOSS_CAP);
        for b in 0..bosses {
            let channel = ((rng.range_usize(4) + b as usize) % 4) as u8;
            groups.push(SpawnGroup {
                channel,
                enemy: EnemyKind::AbyssalColossus,
                count: 1,
                start: 5.0 + 6.0 * b as f32,
                interval: 1.0,
            });
        }
    }

    // Compress intervals and clamp start times so every spawn finishes inside
    // the rise+peak window (24 s) even for very large late-game swarms.
    for g in &mut groups {
        let count = g.count.max(1) as f32;
        let max_interval = (23.2 / (count + 0.5)).max(0.16);
        if g.interval > max_interval {
            g.interval = max_interval;
        }
        let latest = 23.4 - g.interval * count;
        if g.start > latest {
            g.start = latest.max(0.0);
        }
    }

    WaveDef {
        peak,
        groups,
        hp_scale,
    }
}

/// Endless helper for code that only knows `hp_scale` on generated waves.
#[must_use]
pub fn wave_hp_scale(wave: &WaveDef, chapter_growth: f32, wave_index: u32, endless: bool) -> f32 {
    let base = 1.0 + chapter_growth * wave_index as f32;
    if endless {
        base * wave.hp_scale.max(1.0)
    } else {
        base
    }
}
