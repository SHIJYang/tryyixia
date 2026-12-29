//! Persistent profile and in-run snapshot data structures.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

use crate::boon::BoonId;
use crate::building::Building;
use crate::enemy::Pickup;

/// Schema version for run snapshots.
pub const SNAPSHOT_SCHEMA_VERSION: u32 = 1;
/// Schema version for profiles.
pub const PROFILE_SCHEMA_VERSION: u32 = 1;

/// Lifetime statistics for a single run.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunStats {
    /// Enemies killed by towers, stranding or the horn.
    pub kills: u32,
    /// Enemies that reached the core.
    pub leaks: u32,
    /// Campaign waves cleared.
    pub waves_cleared: u32,
    /// Buildings placed.
    pub built_total: u32,
    /// Total pearls earned.
    pub pearls_earned: f32,
    /// Total wood earned.
    pub wood_earned: f32,
    /// Ebb Horn activations.
    pub horn_uses: u32,
    /// Total core damage taken.
    pub core_damage_taken: f32,
    /// Total tower damage dealt.
    pub damage_dealt: f32,
}

/// Snapshot taken at the start of a low tide.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RunSnapshot {
    /// Schema version.
    pub schema_version: u32,
    /// Chapter id.
    pub chapter_id: String,
    /// Difficulty id.
    pub difficulty_id: String,
    /// Endless flag.
    pub endless: bool,
    /// Run seed.
    pub seed: u64,
    /// Zero-based wave index.
    pub wave_index: u32,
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
    /// Pickups on the island.
    pub pickups: Vec<Pickup>,
    /// Chosen boons.
    pub boons: Vec<BoonId>,
    /// Next id allocator.
    pub next_id: u32,
    /// RNG state.
    pub rng_state: u64,
    /// Horn cooldown.
    pub horn_cooldown: f32,
    /// Run statistics.
    pub stats: RunStats,
}

/// Best campaign record for a chapter.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChapterRecord {
    /// Best star rating (0..=3).
    pub stars: u8,
    /// Best remaining core health fraction (0..1).
    pub best_core_fraction: f32,
    /// Difficulties on which the chapter was cleared.
    pub cleared_difficulties: BTreeSet<String>,
}

/// Game settings persisted with the profile.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Master volume 0..1.
    pub master_volume: f32,
    /// Music volume 0..1.
    pub music_volume: f32,
    /// SFX volume 0..1.
    pub sfx_volume: f32,
    /// Graphics preset: low / balanced / high.
    pub quality: String,
    /// Fullscreen toggle.
    pub fullscreen: bool,
    /// UI scale preference: 1.0 = compact (default), 1.15 = standard, 1.30 = large.
    pub ui_scale: f32,
    /// Reduce full-screen flashes for photosensitivity / comfort.
    pub reduce_flash: bool,
    /// Camera shake toggle.
    pub camera_shake: bool,
    /// Tutorial hints enabled.
    pub tutorial_hints: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            master_volume: 0.8,
            music_volume: 0.55,
            sfx_volume: 0.8,
            quality: "high".to_string(),
            fullscreen: false,
            ui_scale: 1.0,
            reduce_flash: false,
            camera_shake: true,
            tutorial_hints: true,
        }
    }
}

/// Persistent player profile.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    /// Schema version.
    pub schema_version: u32,
    /// Unlocked chapter ids.
    pub unlocked_chapters: Vec<String>,
    /// Best records per chapter id.
    pub records: BTreeMap<String, ChapterRecord>,
    /// Best endless wave per `chapter:difficulty` key.
    pub endless_best: BTreeMap<String, u32>,
    /// Boons ever seen (codex).
    pub boons_seen: BTreeSet<BoonId>,
    /// Tutorial completion flag.
    pub tutorial_done: bool,
    /// Endless Tide unlocked by clearing the final chapter.
    pub endless_unlocked: bool,
    /// Settings.
    pub settings: Settings,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            schema_version: PROFILE_SCHEMA_VERSION,
            unlocked_chapters: vec!["emerald_cove".to_string()],
            records: BTreeMap::new(),
            endless_best: BTreeMap::new(),
            boons_seen: BTreeSet::new(),
            tutorial_done: false,
            endless_unlocked: false,
            settings: Settings::default(),
        }
    }
}

impl Profile {
    /// True if a chapter is unlocked.
    #[must_use]
    pub fn is_unlocked(&self, chapter_id: &str) -> bool {
        self.unlocked_chapters.iter().any(|c| c == chapter_id)
    }

    /// Unlocks a chapter if not already unlocked; returns true if newly unlocked.
    pub fn unlock(&mut self, chapter_id: &str) -> bool {
        if self.is_unlocked(chapter_id) {
            false
        } else {
            self.unlocked_chapters.push(chapter_id.to_string());
            true
        }
    }

    /// Computes stars for a clear from remaining core fraction.
    #[must_use]
    pub fn stars_for(core_fraction: f32) -> u8 {
        if core_fraction >= 0.80 {
            3
        } else if core_fraction >= 0.50 {
            2
        } else if core_fraction > 0.0 {
            1
        } else {
            0
        }
    }

    /// Records a campaign clear and returns the star rating.
    pub fn record_clear(&mut self, chapter_id: &str, difficulty: &str, core_fraction: f32) -> u8 {
        let stars = Self::stars_for(core_fraction);
        let rec = self.records.entry(chapter_id.to_string()).or_default();
        rec.stars = rec.stars.max(stars);
        rec.best_core_fraction = rec.best_core_fraction.max(core_fraction.clamp(0.0, 1.0));
        rec.cleared_difficulties.insert(difficulty.to_string());
        stars
    }
}

/// Parses a profile, falling back to defaults when the schema is unknown.
#[must_use]
pub fn parse_profile(source: &str) -> Profile {
    match ron::from_str::<Profile>(source) {
        Ok(p) if p.schema_version == PROFILE_SCHEMA_VERSION => p,
        _ => Profile::default(),
    }
}

/// Parses a run snapshot.
///
/// # Errors
/// Returns a parser error string when malformed.
pub fn parse_snapshot(source: &str) -> Result<RunSnapshot, String> {
    ron::from_str::<RunSnapshot>(source).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_roundtrip() {
        let mut p = Profile::default();
        let stars = p.record_clear("emerald_cove", "standard", 0.85);
        assert_eq!(stars, 3);
        assert!(p.unlock("crimson_atoll"));
        p.boons_seen.insert(BoonId::TideResonance);
        let text = ron::to_string(&p).expect("serialize profile");
        let back = parse_profile(&text);
        assert_eq!(p, back);
    }

    #[test]
    fn star_thresholds() {
        assert_eq!(Profile::stars_for(0.8), 3);
        assert_eq!(Profile::stars_for(0.5), 2);
        assert_eq!(Profile::stars_for(0.01), 1);
        assert_eq!(Profile::stars_for(0.0), 0);
    }

    #[test]
    fn broken_profile_falls_back() {
        let p = parse_profile("not valid ron {");
        assert_eq!(p, Profile::default());
    }
}
