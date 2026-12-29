//! Embedded game data (RON sources live in `assets/data/`).

use bevy::prelude::Resource;
use tiny_isle_core::{
    BalanceConfig, BuildingKind, ChaptersConfig, EnemyKind, parse_balance, parse_chapters,
};

pub const BALANCE_RON: &str = include_str!("../../../assets/data/balance.ron");
pub const CHAPTERS_RON: &str = include_str!("../../../assets/data/chapters.ron");

/// Validated gameplay configuration shared by every client system.
#[derive(Resource, Clone)]
pub struct GameData {
    pub balance: BalanceConfig,
    pub chapters: ChaptersConfig,
}

impl GameData {
    pub fn load() -> Self {
        let balance = parse_balance(BALANCE_RON).expect("embedded balance.ron must be valid");
        let chapters = parse_chapters(CHAPTERS_RON).expect("embedded chapters.ron must be valid");
        Self { balance, chapters }
    }

    pub fn difficulty_id(&self, index: usize) -> &str {
        &self.balance.difficulties[index].id
    }

    pub fn count_chapters(&self) -> usize {
        self.chapters.chapters.len()
    }

    pub fn count_difficulties(&self) -> usize {
        self.balance.difficulties.len()
    }
}

/// Stable ids for every visual asset. Paths are derived from the id prefix.
pub const MODEL_IDS: &[(&str, &str)] = &[
    ("tile_emerald_h0", "tiles"),
    ("tile_emerald_h1", "tiles"),
    ("tile_emerald_h2", "tiles"),
    ("tile_emerald_h3", "tiles"),
    ("tile_crimson_h0", "tiles"),
    ("tile_crimson_h1", "tiles"),
    ("tile_crimson_h2", "tiles"),
    ("tile_crimson_h3", "tiles"),
    ("tile_frost_h0", "tiles"),
    ("tile_frost_h1", "tiles"),
    ("tile_frost_h2", "tiles"),
    ("tile_frost_h3", "tiles"),
    ("decor_emerald_tree", "decor"),
    ("decor_emerald_flora", "decor"),
    ("decor_emerald_rock", "decor"),
    ("decor_crimson_tree", "decor"),
    ("decor_crimson_flora", "decor"),
    ("decor_crimson_rock", "decor"),
    ("decor_frost_tree", "decor"),
    ("decor_frost_flora", "decor"),
    ("decor_frost_rock", "decor"),
    ("prop_base_diorama", "props"),
    ("prop_sea_stack_a", "props"),
    ("prop_sea_stack_b", "props"),
    ("prop_buoy", "props"),
    ("pickup_pearl_clam", "props"),
    ("pickup_driftwood", "props"),
    ("bld_core_beacon", "buildings"),
    ("bld_shed", "buildings"),
    ("bld_shed_elite", "buildings"),
    ("bld_tide_mill", "buildings"),
    ("bld_tide_mill_elite", "buildings"),
    ("part_tide_mill_wheel", "buildings"),
    ("bld_harpoon", "buildings"),
    ("bld_harpoon_elite", "buildings"),
    ("part_harpoon_head", "buildings"),
    ("bld_mortar", "buildings"),
    ("bld_mortar_elite", "buildings"),
    ("part_mortar_barrel", "buildings"),
    ("bld_warden", "buildings"),
    ("bld_warden_elite", "buildings"),
    ("bld_plinth_1", "buildings"),
    ("bld_plinth_2", "buildings"),
    ("enemy_spray_crab", "enemies"),
    ("enemy_barnacle_brute", "enemies"),
    ("enemy_glimmer_jelly", "enemies"),
    ("enemy_coral_shaman", "enemies"),
    ("enemy_abyssal_colossus", "enemies"),
    ("proj_harpoon", "projectiles"),
    ("proj_mortar_shell", "projectiles"),
];

/// SFX ids and paths relative to `assets/audio/`.
pub const SFX_IDS: &[&str] = &[
    "ui_click",
    "place",
    "upgrade",
    "raise",
    "sell",
    "collect_pearl",
    "collect_wood",
    "harpoon",
    "mortar_fire",
    "explosion",
    "hit",
    "enemy_die",
    "horn",
    "wave_bell",
    "core_hit",
    "repair",
    "error",
    "heal",
    "victory",
    "defeat",
    "whoosh",
];

/// UI display names for buildings.
pub fn building_name(kind: BuildingKind) -> &'static str {
    match kind {
        BuildingKind::Shed => "拾木棚",
        BuildingKind::TideMill => "潮汐磨坊",
        BuildingKind::Harpoon => "鱼叉塔",
        BuildingKind::Mortar => "潮汐炮",
        BuildingKind::Warden => "镇潮灯",
    }
}

/// Short role line for build cards.
pub fn building_role(kind: BuildingKind) -> &'static str {
    match kind {
        BuildingKind::Shed => "产木材",
        BuildingKind::TideMill => "产潮珠",
        BuildingKind::Harpoon => "单体速射",
        BuildingKind::Mortar => "范围破甲",
        BuildingKind::Warden => "干燥光环",
    }
}

/// UI display names for enemies.
pub fn enemy_name(kind: EnemyKind) -> &'static str {
    match kind {
        EnemyKind::SprayCrab => "潮蟹",
        EnemyKind::BarnacleBrute => "藤壶卫",
        EnemyKind::GlimmerJelly => "幽光水母",
        EnemyKind::CoralShaman => "珊瑚祭司",
        EnemyKind::AbyssalColossus => "深渊巨螯",
    }
}

/// Model id for an enemy kind.
pub fn enemy_model(kind: EnemyKind) -> &'static str {
    match kind {
        EnemyKind::SprayCrab => "enemy_spray_crab",
        EnemyKind::BarnacleBrute => "enemy_barnacle_brute",
        EnemyKind::GlimmerJelly => "enemy_glimmer_jelly",
        EnemyKind::CoralShaman => "enemy_coral_shaman",
        EnemyKind::AbyssalColossus => "enemy_abyssal_colossus",
    }
}

/// Model id for a building at a level.
pub fn building_model(kind: BuildingKind, elite: bool) -> &'static str {
    match (kind, elite) {
        (BuildingKind::Shed, false) => "bld_shed",
        (BuildingKind::Shed, true) => "bld_shed_elite",
        (BuildingKind::TideMill, false) => "bld_tide_mill",
        (BuildingKind::TideMill, true) => "bld_tide_mill_elite",
        (BuildingKind::Harpoon, false) => "bld_harpoon",
        (BuildingKind::Harpoon, true) => "bld_harpoon_elite",
        (BuildingKind::Mortar, false) => "bld_mortar",
        (BuildingKind::Mortar, true) => "bld_mortar_elite",
        (BuildingKind::Warden, false) => "bld_warden",
        (BuildingKind::Warden, true) => "bld_warden_elite",
    }
}

/// Codex model id for a building kind (uses elite form).
pub fn building_codex_model(kind: BuildingKind) -> &'static str {
    match kind {
        BuildingKind::Shed => "bld_shed_elite",
        BuildingKind::TideMill => "bld_tide_mill_elite",
        BuildingKind::Harpoon => "bld_harpoon_elite",
        BuildingKind::Mortar => "bld_mortar_elite",
        BuildingKind::Warden => "bld_warden_elite",
    }
}
