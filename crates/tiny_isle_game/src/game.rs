//! Gameplay systems: session lifecycle, simulation stepping, events, input and overlays.

use bevy::camera::Camera;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use tiny_isle_core::config::EnemyKind;
use tiny_isle_core::enemy::KillCause;
use tiny_isle_core::tide::CENTER_ELEVATION;
use tiny_isle_core::{
    BuildingKind, BuildingState, Command, Hex, Pos, RunSnapshot, Sim, SimEvent, TargetMode,
    TidePhase,
};

use crate::assets::GameAssets;
use crate::audio::play_sfx;
use crate::data::{GameData, building_model, building_name, enemy_name};
use crate::save_io::{ProfileState, SavePaths, clear_run_snapshot, save_run_snapshot};
use crate::state::{
    AppState, AutoplayState, Banner, GameSession, HudDirty, Modal, PointerState, RunResultInfo,
    ScreenState, Toast, UiAction, UiQueue,
};
use crate::ui::theme::{C_CORAL, C_GOLD, C_GREEN, C_TEAL};
use crate::vfx::{self, VfxColor, VfxMats};
use crate::world::{
    CameraRig, MainCamera, OverlayMats, WorldEntity, WorldGeom, WorldMode, WorldRuntime,
};

pub const FIXED_DT: f32 = 1.0 / 60.0;

/// Development flags parsed from the command line.
#[derive(Resource, Clone, Debug, Default)]
pub struct DevArgs {
    /// `(preset, output_png)` for automated screenshots.
    pub capture: Option<(String, String)>,
    /// `(chapter_id, difficulty_id)` for real-client autoplay.
    pub autoplay: Option<(String, String)>,
    /// Optional fixed seed for dev runs.
    pub seed: Option<u64>,
    /// Optional initial window size override (`--size 1280x720`) for UI checks.
    pub window_size: Option<(u32, u32)>,
    /// `(scene, sample_frames, output_json)` for the release frame-time benchmark.
    pub bench: Option<(String, u32, String)>,
    /// Suppresses profile/run writes during dev runs.
    pub no_save: bool,
}

/// Events emitted by the simulation, consumed by the presentation layer.
#[derive(Resource, Default)]
pub struct SimInbox(pub Vec<SimEvent>);

/// Visual entity bookkeeping for the active run.
#[derive(Resource, Default)]
pub struct GameplayVis {
    pub building_state: HashMap<u32, (u8, u8)>,
    pub pickup_entities: HashMap<u32, Entity>,
    pub enemy_entities: HashMap<u32, Entity>,
    pub enemy_bars: HashMap<u32, (Entity, Entity, bool)>,
    pub projectile_entities: HashMap<u32, Entity>,
    pub hover_hex: Option<Entity>,
    pub selected_hex: Option<Entity>,
    pub range_ring: Option<Entity>,
    pub ghost: Option<Entity>,
    pub ghost_kind: Option<BuildingKind>,
    pub flood_entities: Vec<Entity>,
    pub flood_key: Option<(u32, bool)>,
    /// Tide Mill tidal-sweet-spot highlights shown while placing a Tide Mill.
    pub tidal_entities: Vec<Entity>,
    pub tidal_key: Option<(u32, bool)>,
    /// Low-tide coral rings under buildings that will flood at the next peak.
    pub risk_rings: HashMap<u32, Entity>,
    pub boons_seen: Option<usize>,
    pub water_level: f32,
}

#[derive(Component)]
pub struct EnemyBarBg;

#[derive(Component)]
pub struct EnemyBarFill;

impl GameSession {
    pub fn new(
        sim: Sim,
        chapter_idx: usize,
        difficulty_idx: usize,
        endless: bool,
        seed: u64,
    ) -> Self {
        let tutorial_step = 0;
        let last_saved_wave = u32::MAX;
        Self {
            sim,
            chapter_idx,
            difficulty_idx,
            endless,
            seed,
            speed: 1.0,
            accumulator: 0.0,
            build_mode: None,
            selected_tile: None,
            selected_building: None,
            inspector_dirty: true,
            forecast_dirty: true,
            ticks: 0,
            flash_red: 0.0,
            flash_gold: 0.0,
            banner: None,
            toasts: Vec::new(),
            last_saved_wave,
            result_handled: false,
            autoplay: None,
            tutorial_step,
        }
    }
}

pub fn new_seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x5EED_1234)
        ^ 0x9E37_79B9_7F4A_7C15
}

pub fn push_toast(session: &mut GameSession, text: impl Into<String>, color: Color, ttl: f32) {
    if session.toasts.len() >= 6 {
        session.toasts.remove(0);
    }
    let _ = color;
    session.toasts.push(Toast {
        text: text.into(),
        ttl,
    });
}

pub fn push_banner(
    session: &mut GameSession,
    text: impl Into<String>,
    sub: impl Into<String>,
    color: Color,
    ttl: f32,
) {
    session.banner = Some(Banner {
        text: text.into(),
        sub: sub.into(),
        color,
        ttl,
    });
}

/// Starts (or restores) a run and transitions to the Playing state.
#[allow(clippy::too_many_arguments)]
pub fn start_run(
    commands: &mut Commands,
    data: &GameData,
    screen: &mut ScreenState,
    runtime: &mut WorldRuntime,
    profile: &mut ProfileState,
    dev: &DevArgs,
    chapter_idx: usize,
    difficulty_idx: usize,
    endless: bool,
    snapshot: Option<RunSnapshot>,
) {
    let chapter_idx = chapter_idx.min(data.count_chapters() - 1);
    let chapter = &data.chapters.chapters[chapter_idx];
    let diff_idx = difficulty_idx.min(data.count_difficulties() - 1);
    let sim_result = if let Some(snap) = snapshot {
        Sim::from_snapshot(&data.balance, chapter, &snap)
    } else {
        let seed = dev.seed.unwrap_or_else(new_seed);
        Sim::new(
            &data.balance,
            chapter,
            data.difficulty_id(diff_idx),
            endless,
            seed,
        )
    };
    match sim_result {
        Ok(sim) => {
            let seed = sim.seed;
            let mut session = GameSession::new(sim, chapter_idx, diff_idx, endless, seed);
            session.tutorial_step = 0;
            session.forecast_dirty = true;
            session.inspector_dirty = true;
            if let Some((cid, did)) = &dev.autoplay {
                if *cid == chapter.id && *did == data.difficulty_id(diff_idx) {
                    session.autoplay = Some(AutoplayState {
                        bot: tiny_isle_core::balance::AutoPlayer::new(seed.wrapping_add(17)),
                        elapsed: 0.0,
                        done: false,
                    });
                    session.speed = 10.0;
                }
            }
            commands.insert_resource(session);
            // Always start from fresh visual bookkeeping. This also matters for
            // in-Playing restarts (RestartRun / PlayAgain / NextChapter), where
            // Bevy skips OnEnter(Playing) because it is an identity transition.
            commands.insert_resource(GameplayVis::default());
            commands.insert_resource(SimInbox::default());
            screen.modal = Modal::None;
            screen.run_in_progress = true;
            screen.endless = endless;
            screen.chapter_idx = chapter_idx;
            screen.difficulty_idx = diff_idx;
            screen.last_result = None;
            screen.tutorial_step = 0;
            screen.tutorial_dismissed = false;
            runtime.mode = Some(WorldMode::Playing);
            runtime.dirty = true;
            let _ = profile;
            commands.insert_resource(NextState::<AppState>::Pending(AppState::Playing));
            info!(
                "starting run chapter={} difficulty={} endless={endless}",
                chapter.id,
                data.difficulty_id(diff_idx)
            );
        }
        Err(err) => {
            warn!("failed to start run: {err}");
        }
    }
}

// ---------------------------------------------------------------------------
// Geometry helpers
// ---------------------------------------------------------------------------

/// Approximate ground height for an event position (tile centre or open water).
pub fn approx_ground(sim: &Sim, pos: Pos) -> f32 {
    let hex = Hex::from_pos(pos);
    if let Some(t) = sim.map.tile(hex) {
        if t.pos.distance(pos) <= 0.68 {
            return t.elevation;
        }
    }
    sim.balance.tide.low_water + 0.03
}

/// Route height profile along a channel: open water -> spawn tile -> ... -> core.
pub fn route_y(sim: &Sim, channel: u8, s: f32) -> f32 {
    use tiny_isle_core::tide::{ISLAND_RADIUS, ROUTE_LENGTH};

    let ch = &sim.map.channels[usize::from(channel.min(3))];
    let radius = ISLAND_RADIUS as usize;
    // Breakpoints at integer route steps: open water, ring `R` down to ring 1, core.
    let mut hs = Vec::with_capacity(radius + 2);
    hs.push(sim.balance.tide.low_water + 0.09);
    for k in (1..=ISLAND_RADIUS).rev() {
        let fallback = 0.12 + 0.26 * (ISLAND_RADIUS - k) as f32;
        hs.push(
            sim.map
                .tile(Hex::along(usize::from(ch.dir), k))
                .map_or(fallback, |t| t.elevation),
        );
    }
    hs.push(CENTER_ELEVATION);
    let s = s.clamp(0.0, ROUTE_LENGTH);
    let i = (s.floor() as usize).min(hs.len() - 2);
    let f = s - i as f32;
    hs[i] + (hs[i + 1] - hs[i]) * f
}

/// World position of an enemy root (ground height at its feet).
pub fn enemy_world_pos(sim: &Sim, e: &tiny_isle_core::enemy::Enemy) -> Vec3 {
    let pos = sim.map.route_pos(e.channel, e.s, e.lane);
    Vec3::new(pos.x, route_y(sim, e.channel, e.s), pos.z)
}

pub fn enemy_scale(kind: EnemyKind) -> f32 {
    match kind {
        EnemyKind::SprayCrab => 0.84,
        EnemyKind::BarnacleBrute => 0.94,
        EnemyKind::GlimmerJelly => 0.82,
        EnemyKind::CoralShaman => 0.88,
        EnemyKind::AbyssalColossus => 0.82,
    }
}

pub fn enemy_height_offset(kind: EnemyKind) -> f32 {
    match kind {
        EnemyKind::SprayCrab => 0.44,
        EnemyKind::BarnacleBrute => 0.72,
        EnemyKind::GlimmerJelly => 0.55,
        EnemyKind::CoralShaman => 0.86,
        EnemyKind::AbyssalColossus => 1.02,
    }
}

/// Local target selection mirrored for turret visuals.
pub fn visual_tower_target(
    sim: &Sim,
    b: &tiny_isle_core::Building,
    range: f32,
) -> Option<tiny_isle_core::enemy::Enemy> {
    let mut best: Option<(f32, tiny_isle_core::enemy::Enemy)> = None;
    for e in &sim.enemies {
        if e.dead {
            continue;
        }
        let p = sim.map.route_pos(e.channel, e.s, e.lane);
        let d = p.distance(b.pos);
        if d > range {
            continue;
        }
        let score = match b.target_mode {
            TargetMode::Furthest => e.s,
            TargetMode::Strongest => e.hp * 0.01,
            TargetMode::Nearest => -d,
        };
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, e.clone()));
        }
    }
    best.map(|(_, e)| e)
}

// ---------------------------------------------------------------------------
// Simulation stepping
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub fn tick_simulation(
    time: Res<Time>,
    state: Res<State<AppState>>,
    session: Option<ResMut<GameSession>>,
    mut screen: ResMut<ScreenState>,
    paths: Res<SavePaths>,
    dev: Res<DevArgs>,
    mut inbox: ResMut<SimInbox>,
) {
    if *state.get() != AppState::Playing {
        return;
    }
    let Some(mut session) = session else {
        return;
    };
    let dt_real = time.delta_secs().min(0.1);

    // Autoplay bot drives input inside the real client and bypasses modals.
    if session.autoplay.is_some() {
        let mut auto = session.autoplay.take().expect("checked");
        if !auto.done {
            auto.bot.update(&mut session.sim);
            auto.elapsed += dt_real;
            if session.sim.outcome.is_some() {
                auto.done = true;
            }
        }
        session.autoplay = Some(auto);
    }

    let blocked =
        screen.modal != Modal::None || session.sim.awaiting_boon || session.sim.outcome.is_some();

    if !blocked {
        let mop_up = session.sim.phase != TidePhase::Low && session.sim.wave_remaining() == 0;
        let boost = if mop_up { 2.4 } else { 1.0 };
        session.accumulator += dt_real * session.speed * boost;
        let mut steps = 0;
        while session.accumulator >= FIXED_DT && steps < 16 {
            session.accumulator -= FIXED_DT;
            let evs = session.sim.step(FIXED_DT);
            inbox.0.extend(evs);
            steps += 1;
        }
        if steps >= 16 {
            session.accumulator = 0.0;
        }
        session.ticks = session.ticks.wrapping_add(steps);
    }

    // Autosave at the beginning of each low tide.
    if session.sim.phase == TidePhase::Low
        && !session.sim.awaiting_boon
        && session.sim.outcome.is_none()
        && session.last_saved_wave != session.sim.wave_index
        && !dev.no_save
    {
        if let Some(snap) = session.sim.snapshot() {
            save_run_snapshot(&paths, &snap);
            session.last_saved_wave = session.sim.wave_index;
            screen.has_snapshot = true;
        }
    }

    if session.sim.awaiting_boon && screen.modal == Modal::None && session.autoplay.is_none() {
        screen.modal = Modal::Boon;
    }
}

/// Detects the end of a run, updates the profile and opens the result modal.
#[allow(clippy::too_many_arguments)]
pub fn detect_run_end(
    state: Res<State<AppState>>,
    mut session: Option<ResMut<GameSession>>,
    mut screen: ResMut<ScreenState>,
    mut profile: ResMut<ProfileState>,
    data: Res<GameData>,
    paths: Res<SavePaths>,
    dev: Res<DevArgs>,
) {
    if *state.get() != AppState::Playing {
        return;
    }
    let Some(session) = session.as_mut() else {
        return;
    };
    let Some(outcome) = session.sim.outcome else {
        return;
    };
    if session.result_handled {
        return;
    }
    session.result_handled = true;
    session.build_mode = None;
    let core_fraction = (session.sim.core_hp / session.sim.core_max_hp.max(1.0)).clamp(0.0, 1.0);
    let wave = session.sim.wave_number();
    let chapter = &data.chapters.chapters[session.chapter_idx];
    let diff_id = data.difficulty_id(session.difficulty_idx).to_string();
    let mut stars = 0u8;
    let mut unlocked_chapter = None;

    if session.endless {
        if outcome == tiny_isle_core::Outcome::Victory || session.sim.stats.waves_cleared > 0 {
            let key = format!("{}:{}", chapter.id, diff_id);
            let cleared = session.sim.stats.waves_cleared.max(wave.saturating_sub(1));
            let entry = profile.profile.endless_best.entry(key).or_insert(0);
            if cleared > *entry {
                *entry = cleared;
                profile.dirty = true;
            }
        }
    } else if outcome == tiny_isle_core::Outcome::Victory {
        let prev_stars = profile
            .profile
            .records
            .get(&chapter.id)
            .map_or(0, |r| r.stars);
        stars = profile
            .profile
            .record_clear(&chapter.id, &diff_id, core_fraction);
        let _ = prev_stars;
        if session.chapter_idx + 1 < data.count_chapters() {
            let next_id = data.chapters.chapters[session.chapter_idx + 1].id.clone();
            if profile.profile.unlock(&next_id) {
                unlocked_chapter = Some(next_id);
            }
        } else if !profile.profile.endless_unlocked {
            profile.profile.endless_unlocked = true;
        }
        profile.dirty = true;
    }
    for b in &session.sim.boons {
        if profile.profile.boons_seen.insert(*b) {
            profile.dirty = true;
        }
    }
    if !dev.no_save {
        clear_run_snapshot(&paths);
    }
    screen.has_snapshot = false;
    screen.run_in_progress = false;
    screen.last_result = Some(RunResultInfo {
        outcome,
        chapter_idx: session.chapter_idx,
        difficulty_idx: session.difficulty_idx,
        endless: session.endless,
        stars,
        wave,
        core_fraction,
        seconds: session.sim.run_time,
        kills: session.sim.stats.kills,
        leaks: session.sim.stats.leaks,
        built: session.sim.stats.built_total,
        boons: session.sim.boons.clone(),
        unlocked_chapter,
    });
    screen.modal = Modal::Result;
    info!(
        "run finished outcome={outcome:?} chapter={} endless={} wave={wave} core={:.0}% stars={stars}",
        chapter.id,
        session.endless,
        core_fraction * 100.0
    );
}

// ---------------------------------------------------------------------------
// Event presentation
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub fn handle_sim_events(
    mut commands: Commands,
    state: Res<State<AppState>>,
    session: Option<ResMut<GameSession>>,
    mut inbox: ResMut<SimInbox>,
    assets: Res<GameAssets>,
    profile: ResMut<ProfileState>,
    geom: Res<WorldGeom>,
    mats: Res<VfxMats>,
    mut rig: ResMut<CameraRig>,
    mut hud_dirty: ResMut<HudDirty>,
) {
    if inbox.0.is_empty() {
        return;
    }
    let events = std::mem::take(&mut inbox.0);
    let Some(mut session) = session else {
        return;
    };
    let playing = *state.get() == AppState::Playing;
    for ev in events {
        match ev {
            SimEvent::LowTideStarted { wave } => {
                if playing {
                    push_banner(
                        &mut session,
                        format!("第 {wave} 潮 · 低潮"),
                        "抢收滩涂，布置防线",
                        C_TEAL,
                        2.2,
                    );
                }
                session.forecast_dirty = true;
                session.inspector_dirty = true;
                hud_dirty.rebuild_inspector = true;
                hud_dirty.rebuild_forecast = true;
                play_sfx(&mut commands, &assets, &profile, "whoosh", 0.35);
            }
            SimEvent::TideCalledEarly { bonus_wood } => {
                push_toast(
                    &mut session,
                    format!("提前迎潮 +{bonus_wood:.0} 木材"),
                    C_GOLD,
                    2.0,
                );
            }
            SimEvent::TidePhaseChanged { phase, .. } => {
                let peak = session.sim.current_peak();
                match phase {
                    TidePhase::Rise => {
                        push_banner(
                            &mut session,
                            "涨潮来袭",
                            "海怪正随浪沿潮道登陆",
                            C_GOLD,
                            2.6,
                        );
                        play_sfx(&mut commands, &assets, &profile, "wave_bell", 0.75);
                        rig.shake += 0.25;
                    }
                    TidePhase::Peak => {
                        push_banner(
                            &mut session,
                            "高潮",
                            format!("水位 {peak:.2} · 守住低处防线"),
                            C_CORAL,
                            2.4,
                        );
                    }
                    TidePhase::Fall => {
                        push_banner(&mut session, "退潮", "残敌搁浅，撑到潮水退尽", C_TEAL, 2.2);
                    }
                    TidePhase::Low => {}
                }
                session.forecast_dirty = true;
                session.inspector_dirty = true;
                hud_dirty.rebuild_forecast = true;
                hud_dirty.rebuild_inspector = true;
            }
            SimEvent::BuildingPlaced {
                id,
                kind,
                tile,
                pos,
                auto_wood,
                auto_pearls,
            } => {
                let y = approx_ground(&session.sim, pos);
                let p = Vec3::new(pos.x, y + 0.12, pos.z);
                vfx::burst(
                    &mut commands,
                    &geom,
                    &mats,
                    p,
                    VfxColor::Dust,
                    12,
                    0.9,
                    0.8,
                    0.055,
                    0.55,
                    id * 17 + 3,
                );
                vfx::ring(
                    &mut commands,
                    &geom,
                    &mats,
                    Vec3::new(pos.x, y + 0.04, pos.z),
                    VfxColor::Teal,
                    0.2,
                    0.72,
                    0.45,
                );
                play_sfx(&mut commands, &assets, &profile, "place", 0.8);
                if auto_wood > 0.0 || auto_pearls > 0.0 {
                    push_toast(
                        &mut session,
                        format!("顺手收取 +{auto_wood:.0} 木 +{auto_pearls:.0} 珠"),
                        C_TEAL,
                        1.8,
                    );
                }
                if kind == BuildingKind::TideMill
                    && session
                        .sim
                        .map
                        .tile(tile)
                        .is_some_and(|t| session.sim.is_tidal_site_at_peak(t.elevation))
                {
                    push_toast(
                        &mut session,
                        "潮汐甜区：下次高潮时进入潮汐运转，产量翻倍".to_string(),
                        C_TEAL,
                        2.4,
                    );
                }
                let _ = building_name(kind);
                session.inspector_dirty = true;
                session.forecast_dirty = true;
                if session.autoplay.is_none() {
                    session.selected_building = Some(id);
                    session.selected_tile = Some(tile);
                }
                // Tutorial progress: two buildings.
                if session.sim.chapter.id == "emerald_cove"
                    && !profile.profile.tutorial_done
                    && session.tutorial_step == 1
                    && session.sim.buildings.len() >= 2
                {
                    session.tutorial_step = 2;
                }
                hud_dirty.rebuild_inspector = true;
            }
            SimEvent::BuildingUpgraded {
                id,
                kind,
                level,
                pos,
            } => {
                let y = approx_ground(&session.sim, pos);
                let p = Vec3::new(pos.x, y + 0.45, pos.z);
                vfx::burst(
                    &mut commands,
                    &geom,
                    &mats,
                    p,
                    VfxColor::Gold,
                    14,
                    1.2,
                    1.4,
                    0.05,
                    0.65,
                    id * 31 + level as u32,
                );
                vfx::ring(
                    &mut commands,
                    &geom,
                    &mats,
                    Vec3::new(pos.x, y + 0.06, pos.z),
                    VfxColor::Gold,
                    0.25,
                    0.85,
                    0.5,
                );
                play_sfx(&mut commands, &assets, &profile, "upgrade", 0.8);
                push_toast(
                    &mut session,
                    format!("{} 升至 {} 级", building_name(kind), level),
                    C_GOLD,
                    1.8,
                );
                session.inspector_dirty = true;
                hud_dirty.rebuild_inspector = true;
            }
            SimEvent::BuildingRaised {
                id,
                kind,
                raises,
                pos,
            } => {
                let y = approx_ground(&session.sim, pos);
                vfx::burst(
                    &mut commands,
                    &geom,
                    &mats,
                    Vec3::new(pos.x, y + 0.10, pos.z),
                    VfxColor::Dust,
                    10,
                    1.0,
                    0.6,
                    0.055,
                    0.55,
                    id * 13 + raises as u32,
                );
                play_sfx(&mut commands, &assets, &profile, "raise", 0.8);
                push_toast(
                    &mut session,
                    format!("{} 垫高至 {} 层", building_name(kind), raises),
                    C_GOLD,
                    1.6,
                );
                session.inspector_dirty = true;
                session.forecast_dirty = true;
                hud_dirty.rebuild_inspector = true;
            }
            SimEvent::BuildingSold {
                id,
                kind,
                pos,
                wood_refund,
                pearl_refund,
            } => {
                let y = approx_ground(&session.sim, pos);
                vfx::burst(
                    &mut commands,
                    &geom,
                    &mats,
                    Vec3::new(pos.x, y + 0.15, pos.z),
                    VfxColor::Dust,
                    14,
                    1.0,
                    0.7,
                    0.055,
                    0.55,
                    id * 7 + 1,
                );
                play_sfx(&mut commands, &assets, &profile, "sell", 0.8);
                push_toast(
                    &mut session,
                    format!(
                        "出售{} +{wood_refund:.0}木 +{pearl_refund:.0}珠",
                        building_name(kind)
                    ),
                    C_GOLD,
                    1.8,
                );
                if session.selected_building == Some(id) {
                    session.selected_building = None;
                }
                session.inspector_dirty = true;
                session.forecast_dirty = true;
                hud_dirty.rebuild_inspector = true;
            }
            SimEvent::CoreRepaired { amount, .. } => {
                vfx::ring(
                    &mut commands,
                    &geom,
                    &mats,
                    Vec3::new(0.0, CENTER_ELEVATION + 0.08, 0.0),
                    VfxColor::Green,
                    0.3,
                    1.1,
                    0.6,
                );
                vfx::burst(
                    &mut commands,
                    &geom,
                    &mats,
                    Vec3::new(0.0, CENTER_ELEVATION + 0.7, 0.0),
                    VfxColor::Green,
                    12,
                    0.8,
                    1.5,
                    0.05,
                    0.7,
                    5,
                );
                play_sfx(&mut commands, &assets, &profile, "repair", 0.85);
                push_toast(&mut session, format!("信标修复 +{amount:.0}"), C_GREEN, 2.0);
                session.inspector_dirty = true;
                hud_dirty.rebuild_inspector = true;
            }
            SimEvent::PickupSpawned { .. } => {}
            SimEvent::PickupCollected {
                kind,
                tile,
                wood,
                pearls,
                auto,
                ..
            } => {
                let pos = session
                    .sim
                    .map
                    .tile(tile)
                    .map(|t| t.pos)
                    .unwrap_or(Pos::ZERO);
                let y = approx_ground(&session.sim, pos);
                let color = if kind == tiny_isle_core::PickupKind::PearlClam {
                    VfxColor::Teal
                } else {
                    VfxColor::Gold
                };
                vfx::burst(
                    &mut commands,
                    &geom,
                    &mats,
                    Vec3::new(pos.x, y + 0.22, pos.z),
                    color,
                    9,
                    0.9,
                    1.3,
                    0.045,
                    0.55,
                    tile.q as u32 + tile.r as u32 + 11,
                );
                if !auto {
                    if pearls > 0.0 {
                        play_sfx(&mut commands, &assets, &profile, "collect_pearl", 0.75);
                        push_toast(&mut session, format!("+{pearls:.0} 潮珠"), C_TEAL, 1.4);
                    } else {
                        play_sfx(&mut commands, &assets, &profile, "collect_wood", 0.75);
                        push_toast(&mut session, format!("+{wood:.0} 木材"), C_GOLD, 1.4);
                    }
                }
                if !profile.profile.tutorial_done && session.tutorial_step == 0 {
                    session.tutorial_step = 1;
                }
            }
            SimEvent::PickupWashed { pos, .. } => {
                let y = session.sim.water + 0.02;
                vfx::burst(
                    &mut commands,
                    &geom,
                    &mats,
                    Vec3::new(pos.x, y, pos.z),
                    VfxColor::Blue,
                    5,
                    0.6,
                    0.5,
                    0.04,
                    0.45,
                    pos.x.to_bits() & 0xFF,
                );
            }
            SimEvent::EnemySpawned {
                kind, channel, pos, ..
            } => {
                let p = session.sim.map.route_pos(channel, 0.05, 0.0);
                let y = session.sim.water.max(0.06) + 0.02;
                let big = kind == EnemyKind::AbyssalColossus;
                vfx::ring(
                    &mut commands,
                    &geom,
                    &mats,
                    Vec3::new(p.x, y, p.z),
                    if big { VfxColor::Red } else { VfxColor::Teal },
                    0.10,
                    if big { 1.0 } else { 0.5 },
                    if big { 0.8 } else { 0.5 },
                );
                vfx::burst(
                    &mut commands,
                    &geom,
                    &mats,
                    Vec3::new(p.x, y + 0.05, p.z),
                    VfxColor::White,
                    if big { 16 } else { 6 },
                    0.8,
                    if big { 1.3 } else { 0.8 },
                    0.05,
                    0.55,
                    channel as u32 * 7 + 1,
                );
                if big {
                    push_banner(
                        &mut session,
                        "深渊巨螯现身",
                        "高潮将至，集中火力！",
                        C_CORAL,
                        2.8,
                    );
                    rig.shake += 0.8;
                    play_sfx(&mut commands, &assets, &profile, "horn", 0.55);
                }
                let _ = (pos, enemy_name(kind));
            }
            SimEvent::EnemyHit {
                pos,
                damage,
                heavy,
                kind,
                ..
            } => {
                let y = approx_ground(&session.sim, pos) + 0.38;
                let p = Vec3::new(pos.x, y, pos.z);
                vfx::burst(
                    &mut commands,
                    &geom,
                    &mats,
                    p,
                    if heavy {
                        VfxColor::Fire
                    } else {
                        VfxColor::White
                    },
                    if heavy { 5 } else { 2 },
                    0.7,
                    0.7,
                    if heavy { 0.06 } else { 0.038 },
                    0.3,
                    damage.to_bits() & 0xFF,
                );
                if heavy && kind == EnemyKind::AbyssalColossus {
                    rig.shake += 0.05;
                }
                play_sfx(&mut commands, &assets, &profile, "hit", 0.25);
            }
            SimEvent::EnemyKilled {
                kind,
                pos,
                pearls,
                cause,
                ..
            } => {
                let y = approx_ground(&session.sim, pos) + 0.30;
                let p = Vec3::new(pos.x, y, pos.z);
                let boss = kind == EnemyKind::AbyssalColossus;
                vfx::burst(
                    &mut commands,
                    &geom,
                    &mats,
                    p,
                    if boss { VfxColor::Gold } else { VfxColor::Red },
                    if boss { 32 } else { 10 },
                    if boss { 2.2 } else { 1.15 },
                    if boss { 2.0 } else { 1.2 },
                    if boss { 0.09 } else { 0.055 },
                    if boss { 1.1 } else { 0.6 },
                    pos.x.to_bits() & 0xFF,
                );
                vfx::ring(
                    &mut commands,
                    &geom,
                    &mats,
                    Vec3::new(pos.x, approx_ground(&session.sim, pos) + 0.05, pos.z),
                    if boss { VfxColor::Gold } else { VfxColor::Teal },
                    0.12,
                    if boss { 1.5 } else { 0.55 },
                    if boss { 0.8 } else { 0.42 },
                );
                play_sfx(
                    &mut commands,
                    &assets,
                    &profile,
                    "enemy_die",
                    if boss { 1.0 } else { 0.45 },
                );
                if cause == KillCause::Stranded || cause == KillCause::Horn {
                    vfx::burst(
                        &mut commands,
                        &geom,
                        &mats,
                        Vec3::new(pos.x, session.sim.water + 0.03, pos.z),
                        VfxColor::Blue,
                        5,
                        0.5,
                        0.6,
                        0.045,
                        0.5,
                        91,
                    );
                }
                if boss {
                    push_banner(
                        &mut session,
                        "深渊巨螯退散",
                        format!("+{pearls:.0} 潮珠"),
                        C_GOLD,
                        2.5,
                    );
                    rig.shake += 1.0;
                } else if pearls >= 3.0 {
                    push_toast(&mut session, format!("+{pearls:.0} 潮珠"), C_TEAL, 1.1);
                }
            }
            SimEvent::EnemyReachedCore {
                damage,
                core_hp,
                kind,
                ..
            } => {
                rig.shake += (0.45 + damage * 0.035).min(1.6);
                session.flash_red = 1.0;
                play_sfx(&mut commands, &assets, &profile, "core_hit", 0.9);
                vfx::burst(
                    &mut commands,
                    &geom,
                    &mats,
                    Vec3::new(0.0, CENTER_ELEVATION + 0.8, 0.0),
                    VfxColor::Red,
                    18,
                    1.8,
                    1.6,
                    0.07,
                    0.8,
                    13,
                );
                push_toast(
                    &mut session,
                    format!("信标受损 -{damage:.0}（剩余 {core_hp:.0}）"),
                    C_CORAL,
                    2.2,
                );
                let _ = kind;
                session.inspector_dirty = true;
                hud_dirty.rebuild_inspector = true;
            }
            SimEvent::BossSplit { pos, count, .. } => {
                let y = approx_ground(&session.sim, pos) + 0.4;
                vfx::ring(
                    &mut commands,
                    &geom,
                    &mats,
                    Vec3::new(pos.x, y, pos.z),
                    VfxColor::Red,
                    0.2,
                    1.6,
                    0.6,
                );
                vfx::burst(
                    &mut commands,
                    &geom,
                    &mats,
                    Vec3::new(pos.x, y, pos.z),
                    VfxColor::Red,
                    20,
                    2.0,
                    1.2,
                    0.065,
                    0.85,
                    27,
                );
                push_banner(
                    &mut session,
                    "巨螯裂壳",
                    format!("分裂出 {count} 只潮蟹"),
                    C_CORAL,
                    2.2,
                );
                rig.shake += 0.85;
                play_sfx(&mut commands, &assets, &profile, "explosion", 0.65);
            }
            SimEvent::ShamanHeal { pos, radius, .. } => {
                let y = approx_ground(&session.sim, pos) + 0.08;
                vfx::ring(
                    &mut commands,
                    &geom,
                    &mats,
                    Vec3::new(pos.x, y, pos.z),
                    VfxColor::Green,
                    0.15,
                    radius,
                    0.65,
                );
                vfx::burst(
                    &mut commands,
                    &geom,
                    &mats,
                    Vec3::new(pos.x, y + 0.35, pos.z),
                    VfxColor::Green,
                    7,
                    0.5,
                    1.1,
                    0.045,
                    0.6,
                    pos.x.to_bits() & 0xFF,
                );
                play_sfx(&mut commands, &assets, &profile, "heal", 0.35);
            }
            SimEvent::ProjectileSpawned {
                kind,
                from,
                to,
                heavy,
                ..
            } => {
                let y = approx_ground(&session.sim, from) + 0.74;
                let p = Vec3::new(from.x, y, from.z);
                match kind {
                    tiny_isle_core::ProjectileKind::Harpoon => {
                        play_sfx(&mut commands, &assets, &profile, "harpoon", 0.32);
                        vfx::burst(
                            &mut commands,
                            &geom,
                            &mats,
                            p,
                            VfxColor::White,
                            2,
                            0.6,
                            0.4,
                            0.035,
                            0.18,
                            3,
                        );
                    }
                    tiny_isle_core::ProjectileKind::Mortar => {
                        play_sfx(&mut commands, &assets, &profile, "mortar_fire", 0.65);
                        vfx::burst(
                            &mut commands,
                            &geom,
                            &mats,
                            p,
                            VfxColor::Fire,
                            7,
                            1.1,
                            0.8,
                            0.06,
                            0.38,
                            9,
                        );
                        rig.shake += 0.07;
                    }
                }
                let _ = (from, to, heavy);
            }
            SimEvent::ProjectileImpact {
                kind,
                pos,
                radius,
                hit_count,
                ..
            } => match kind {
                tiny_isle_core::ProjectileKind::Harpoon => {
                    let y = approx_ground(&session.sim, pos) + 0.36;
                    vfx::burst(
                        &mut commands,
                        &geom,
                        &mats,
                        Vec3::new(pos.x, y, pos.z),
                        VfxColor::White,
                        4,
                        0.9,
                        0.7,
                        0.04,
                        0.3,
                        5,
                    );
                }
                tiny_isle_core::ProjectileKind::Mortar => {
                    let gy = approx_ground(&session.sim, pos);
                    let y = gy + 0.12;
                    let p = Vec3::new(pos.x, y, pos.z);
                    vfx::burst(
                        &mut commands,
                        &geom,
                        &mats,
                        p,
                        VfxColor::Fire,
                        if hit_count > 0 { 18 } else { 9 },
                        1.9,
                        1.5,
                        0.075,
                        0.62,
                        pos.x.to_bits() & 0xFF | 1,
                    );
                    vfx::burst(
                        &mut commands,
                        &geom,
                        &mats,
                        p + Vec3::Y * 0.1,
                        VfxColor::Dust,
                        6,
                        1.2,
                        0.8,
                        0.10,
                        0.75,
                        21,
                    );
                    vfx::ring(
                        &mut commands,
                        &geom,
                        &mats,
                        Vec3::new(pos.x, gy + 0.05, pos.z),
                        VfxColor::Gold,
                        0.12,
                        radius.max(0.3),
                        0.42,
                    );
                    play_sfx(&mut commands, &assets, &profile, "explosion", 0.55);
                    rig.shake += 0.10;
                }
            },
            SimEvent::ProjectileExpired { pos, .. } => {
                let y = approx_ground(&session.sim, pos) + 0.4;
                vfx::burst(
                    &mut commands,
                    &geom,
                    &mats,
                    Vec3::new(pos.x, y, pos.z),
                    VfxColor::Dust,
                    3,
                    0.4,
                    0.4,
                    0.04,
                    0.35,
                    7,
                );
            }
            SimEvent::EnemyWashed { pos, .. } => {
                let p = session.sim.map.route_pos(0, 0.0, 0.0);
                let _ = p;
                let y = session.sim.balance.tide.low_water + 0.04;
                vfx::burst(
                    &mut commands,
                    &geom,
                    &mats,
                    Vec3::new(pos.x, y, pos.z),
                    VfxColor::Blue,
                    6,
                    0.6,
                    0.7,
                    0.045,
                    0.55,
                    pos.z.to_bits() & 0xFF,
                );
            }
            SimEvent::HornUsed { duration } => {
                let y = session.sim.water + 0.03;
                vfx::ring(
                    &mut commands,
                    &geom,
                    &mats,
                    Vec3::new(0.0, y, 0.0),
                    VfxColor::Gold,
                    0.4,
                    4.6,
                    1.1,
                );
                vfx::ring(
                    &mut commands,
                    &geom,
                    &mats,
                    Vec3::new(0.0, y + 0.01, 0.0),
                    VfxColor::Teal,
                    0.3,
                    3.9,
                    1.4,
                );
                rig.shake += 0.65;
                play_sfx(&mut commands, &assets, &profile, "horn", 1.0);
                push_banner(
                    &mut session,
                    "退潮号角",
                    format!("潮水骤退 {duration:.1} 秒"),
                    C_GOLD,
                    2.0,
                );
                session.inspector_dirty = true;
                hud_dirty.rebuild_inspector = true;
            }
            SimEvent::HornEnded => {
                session.inspector_dirty = true;
            }
            SimEvent::WaveCleared {
                wave,
                wood_reward,
                pearl_reward,
                washed,
            } => {
                push_toast(
                    &mut session,
                    format!(
                        "第 {wave} 潮守住：+{wood_reward:.0} 木 +{pearl_reward:.0} 珠{}",
                        if washed > 0 {
                            format!("（{washed} 只被浪卷走）")
                        } else {
                            String::new()
                        }
                    ),
                    C_GOLD,
                    3.2,
                );
                session.flash_gold = 0.8;
                session.forecast_dirty = true;
                session.inspector_dirty = true;
                hud_dirty.rebuild_forecast = true;
                hud_dirty.rebuild_inspector = true;
            }
            SimEvent::EndlessEcho {
                wave,
                wood,
                pearls,
                heal,
            } => {
                push_banner(
                    &mut session,
                    "潮汐回响",
                    format!(
                        "第 {wave} 潮 · 馈赠已集齐：信标 +{heal:.0} · 木材 +{wood:.0} · 潮珠 +{pearls:.0}"
                    ),
                    C_GOLD,
                    2.6,
                );
                push_toast(
                    &mut session,
                    format!("无尽回响：信标 +{heal:.0} · 木材 +{wood:.0} · 潮珠 +{pearls:.0}"),
                    C_GOLD,
                    2.8,
                );
                session.flash_gold = 0.7;
                play_sfx(&mut commands, &assets, &profile, "heal", 0.7);
                session.forecast_dirty = true;
                session.inspector_dirty = true;
                hud_dirty.rebuild_forecast = true;
                hud_dirty.rebuild_inspector = true;
            }
            SimEvent::BoonChosen { boon } => {
                let name = session
                    .sim
                    .balance
                    .boons
                    .iter()
                    .find(|b| b.id == boon)
                    .map_or_else(|| "潮汐馈赠".to_string(), |b| b.name.clone());
                push_toast(&mut session, format!("获得馈赠：{name}"), C_GOLD, 2.6);
                play_sfx(&mut commands, &assets, &profile, "upgrade", 0.65);
                session.forecast_dirty = true;
                session.inspector_dirty = true;
                hud_dirty.rebuild_inspector = true;
                hud_dirty.rebuild_forecast = true;
            }
            SimEvent::GameOver { outcome, .. } => {
                let (id, gain) = if outcome == tiny_isle_core::Outcome::Victory {
                    ("victory", 0.95)
                } else {
                    ("defeat", 0.95)
                };
                play_sfx(&mut commands, &assets, &profile, id, gain);
                if outcome == tiny_isle_core::Outcome::Defeat {
                    rig.shake += 1.1;
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Input
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub fn gameplay_input(
    mut commands: Commands,
    state: Res<State<AppState>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut session: Option<ResMut<GameSession>>,
    screen: ResMut<ScreenState>,
    pointer: Res<PointerState>,
    assets: Res<GameAssets>,
    profile: Res<ProfileState>,
    mut inbox: ResMut<SimInbox>,
    mut queue: ResMut<UiQueue>,
    mut hud_dirty: ResMut<HudDirty>,
    focus_input: Res<crate::ui::focus::FocusInput>,
) {
    if *state.get() != AppState::Playing {
        return;
    }
    if focus_input.consumed {
        // Keyboard focus already handled Enter/Space/arrows for the open modal.
        return;
    }
    let Some(session) = session.as_mut() else {
        return;
    };

    // Global keys.
    if keys.just_pressed(KeyCode::Escape) {
        if screen.modal != Modal::None {
            queue.0.push(UiAction::CloseModal);
        } else if session.build_mode.is_some() || session.selected_tile.is_some() {
            session.build_mode = None;
            session.selected_building = None;
            session.selected_tile = None;
            session.inspector_dirty = true;
            hud_dirty.rebuild_inspector = true;
        } else {
            queue.0.push(UiAction::OpenPause);
        }
        return;
    }
    if keys.just_pressed(KeyCode::F1) {
        match screen.modal {
            Modal::Help { .. } => queue.0.push(UiAction::CloseModal),
            Modal::None | Modal::Pause => queue.0.push(UiAction::OpenHelp),
            _ => {}
        }
        return;
    }
    if keys.just_pressed(KeyCode::Space) {
        // When a modal is open, the keyboard-focus system consumes Space to
        // activate the focused button (the default focus in Pause is Resume).
        if screen.modal == Modal::None {
            queue.0.push(UiAction::OpenPause);
        }
        return;
    }
    if screen.modal == Modal::Boon {
        let count = session.sim.boon_offers.len();
        let picks = [
            (KeyCode::Digit1, 0usize),
            (KeyCode::Numpad1, 0usize),
            (KeyCode::Digit2, 1usize),
            (KeyCode::Numpad2, 1usize),
            (KeyCode::Digit3, 2usize),
            (KeyCode::Numpad3, 2usize),
        ];
        for (key, idx) in picks {
            if idx < count && keys.just_pressed(key) {
                queue.0.push(UiAction::ChooseBoon(idx));
                break;
            }
        }
        return;
    }
    if screen.modal != Modal::None {
        return;
    }

    // Build hotkeys.
    let hotkeys = [
        (KeyCode::Digit1, BuildingKind::Shed),
        (KeyCode::Digit2, BuildingKind::TideMill),
        (KeyCode::Digit3, BuildingKind::Harpoon),
        (KeyCode::Digit4, BuildingKind::Mortar),
        (KeyCode::Digit5, BuildingKind::Warden),
    ];
    for (key, kind) in hotkeys {
        if keys.just_pressed(key) {
            if session.build_mode == Some(kind) {
                session.build_mode = None;
            } else {
                session.build_mode = Some(kind);
            }
            session.inspector_dirty = true;
            hud_dirty.rebuild_inspector = true;
            play_sfx(&mut commands, &assets, &profile, "ui_click", 0.5);
            info!("build mode -> {:?}", session.build_mode);
        }
    }

    if keys.just_pressed(KeyCode::Minus) {
        session.speed = (session.speed - 1.0).max(1.0);
    }
    if keys.just_pressed(KeyCode::Equal) {
        session.speed = (session.speed + 1.0).min(3.0);
    }

    // Selected-building actions.
    let selected_building = session
        .selected_building
        .filter(|id| session.sim.building_by_id(*id).is_some());

    let mut run_selected = |cmd_for: &dyn Fn(u32) -> Command| {
        if let Some(id) = selected_building {
            let cmd = cmd_for(id);
            match session.sim.execute(cmd) {
                Ok(evs) => {
                    inbox.0.extend(evs);
                    session.inspector_dirty = true;
                    session.forecast_dirty = true;
                    hud_dirty.rebuild_inspector = true;
                    hud_dirty.rebuild_forecast = true;
                }
                Err(err) => {
                    push_toast(session, err.to_string(), C_CORAL, 2.0);
                    play_sfx(&mut commands, &assets, &profile, "error", 0.6);
                }
            }
        }
    };
    if keys.just_pressed(KeyCode::KeyU) {
        run_selected(&|id| Command::UpgradeBuilding { id });
    }
    if keys.just_pressed(KeyCode::KeyR) {
        run_selected(&|id| Command::RaiseBuilding { id });
    }
    if keys.just_pressed(KeyCode::KeyX) {
        run_selected(&|id| Command::SellBuilding { id });
    }
    if keys.just_pressed(KeyCode::KeyT) {
        if let Some(id) = selected_building {
            if let Some(b) = session.sim.building_by_id(id) {
                let mode = b.target_mode.next();
                let _ = session.sim.execute(Command::SetTargetMode { id, mode });
                session.inspector_dirty = true;
                hud_dirty.rebuild_inspector = true;
            }
        }
    }
    if keys.just_pressed(KeyCode::KeyB) {
        match session.sim.execute(Command::UseHorn) {
            Ok(evs) => inbox.0.extend(evs),
            Err(err) => {
                push_toast(session, err.to_string(), C_CORAL, 2.0);
                play_sfx(&mut commands, &assets, &profile, "error", 0.6);
            }
        }
    }
    if keys.just_pressed(KeyCode::KeyC) && session.sim.core_hp < session.sim.core_max_hp {
        match session.sim.execute(Command::RepairCore) {
            Ok(evs) => {
                inbox.0.extend(evs);
                session.inspector_dirty = true;
                hud_dirty.rebuild_inspector = true;
            }
            Err(err) => {
                push_toast(session, err.to_string(), C_CORAL, 2.0);
                play_sfx(&mut commands, &assets, &profile, "error", 0.6);
            }
        }
    }
    if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) {
        if session.sim.phase == TidePhase::Low {
            match session.sim.execute(Command::CallTideEarly) {
                Ok(evs) => inbox.0.extend(evs),
                Err(err) => push_toast(session, err.to_string(), C_CORAL, 2.0),
            }
        }
    }

    // Mouse interactions on the 3D table.
    if mouse.just_pressed(MouseButton::Right) {
        if session.build_mode.is_some() || session.selected_tile.is_some() {
            session.build_mode = None;
            session.selected_building = None;
            session.selected_tile = None;
            session.inspector_dirty = true;
            hud_dirty.rebuild_inspector = true;
        }
        return;
    }
    if !mouse.just_pressed(MouseButton::Left) || pointer.over_ui {
        return;
    }
    let Some(tile) = pointer.hovered_tile else {
        return;
    };
    if let Some(kind) = session.build_mode {
        let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
        match session.sim.execute(Command::PlaceBuilding { kind, tile }) {
            Ok(evs) => {
                let new_id = session.sim.building_at(tile).map(|b| b.id);
                info!("placed {kind:?} at {tile:?} -> id={new_id:?}");
                inbox.0.extend(evs);
                session.selected_tile = Some(tile);
                if shift {
                    // Keep placing the same kind.
                    session.selected_building = new_id;
                } else {
                    session.build_mode = None;
                    session.selected_building = new_id;
                }
                session.inspector_dirty = true;
                session.forecast_dirty = true;
                hud_dirty.rebuild_inspector = true;
            }
            Err(err) => {
                push_toast(session, err.to_string(), C_CORAL, 1.9);
                play_sfx(&mut commands, &assets, &profile, "error", 0.6);
            }
        }
        return;
    }
    // Collect pickup if one is under the cursor and dry.
    if let Some(p) = session
        .sim
        .pickups
        .iter()
        .find(|p| p.tile == tile)
        .map(|p| p.id)
    {
        if session.sim.tile_is_dry_now(tile) {
            match session.sim.execute(Command::CollectPickup { id: p }) {
                Ok(evs) => inbox.0.extend(evs),
                Err(err) => push_toast(session, err.to_string(), C_CORAL, 1.8),
            }
            return;
        }
    }
    // Select tile / building.
    session.selected_tile = Some(tile);
    session.selected_building = session.sim.building_at(tile).map(|b| b.id);
    session.inspector_dirty = true;
    hud_dirty.rebuild_inspector = true;
    play_sfx(&mut commands, &assets, &profile, "ui_click", 0.35);
}

// ---------------------------------------------------------------------------
// Pointer & UI capture
// ---------------------------------------------------------------------------

pub fn update_pointer(
    window: Query<&Window, With<PrimaryWindow>>,
    blockers: Query<
        (&ComputedNode, &UiGlobalTransform, Option<&Visibility>),
        With<crate::world::UiBlocker>,
    >,
    camera: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    state: Res<State<AppState>>,
    screen: Res<ScreenState>,
    session: Option<Res<GameSession>>,
    mut pointer: ResMut<PointerState>,
) {
    pointer.hovered_tile = None;
    pointer.over_ui = false;
    pointer.cursor_world = None;
    let Ok(window) = window.single() else {
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        pointer.cursor_screen = None;
        return;
    };
    pointer.cursor_screen = Some(cursor);
    let physical = cursor * window.scale_factor();
    pointer.over_ui = blockers.iter().any(|(node, transform, visibility)| {
        !matches!(visibility, Some(Visibility::Hidden)) && node.contains_point(*transform, physical)
    });
    if *state.get() != AppState::Playing || screen.modal != Modal::None || pointer.over_ui {
        return;
    }
    let Some(session) = session else {
        return;
    };
    let Ok((cam, cam_gt)) = camera.single() else {
        return;
    };
    let Ok(ray) = cam.viewport_to_world(cam_gt, cursor) else {
        return;
    };
    let mut hit_hex = None;
    let mut plane_y = 0.45_f32;
    for _ in 0..3 {
        if ray.direction.y.abs() < 1e-4 {
            break;
        }
        let t = (plane_y - ray.origin.y) / ray.direction.y;
        if t <= 0.0 {
            break;
        }
        let hit = ray.origin + ray.direction * t;
        let hex = Hex::from_pos(Pos::new(hit.x, hit.z));
        hit_hex = Some(hex);
        if let Some(tile) = session.sim.map.tile(hex) {
            plane_y = tile.elevation;
        } else {
            break;
        }
    }
    if let Some(hex) = hit_hex {
        if session.sim.map.tile(hex).is_some() {
            pointer.hovered_tile = Some(hex);
            pointer.cursor_world = Some(Vec2::new(pointer.cursor_screen.map_or(0.0, |c| c.x), 0.0));
        }
    }
}

// ---------------------------------------------------------------------------
// Overlay visuals (hover, selection, ghost, range, flood preview)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub fn update_gameplay_overlays(
    mut commands: Commands,
    state: Res<State<AppState>>,
    session: Option<Res<GameSession>>,
    screen: Res<ScreenState>,
    pointer: Res<PointerState>,
    assets: Res<GameAssets>,
    geom: Res<WorldGeom>,
    overlays: Res<OverlayMats>,
    vis: Option<ResMut<GameplayVis>>,
    mut transforms: Query<(
        &mut Transform,
        &mut Visibility,
        Option<&mut MeshMaterial3d<StandardMaterial>>,
    )>,
    mut runtime: ResMut<WorldRuntime>,
) {
    if *state.get() != AppState::Playing {
        return;
    }
    let Some(session) = session else {
        return;
    };
    let Some(mut vis) = vis else {
        return;
    };
    let sim = &session.sim;

    // Ensure base overlay entities exist.
    if vis.hover_hex.is_none() {
        let e = commands
            .spawn((
                WorldEntity,
                Mesh3d(geom.hex_ring.clone()),
                MeshMaterial3d(overlays.hover_neutral.clone()),
                Transform::default(),
                Visibility::Hidden,
            ))
            .id();
        vis.hover_hex = Some(e);
    }
    if vis.selected_hex.is_none() {
        let e = commands
            .spawn((
                WorldEntity,
                Mesh3d(geom.hex_ring.clone()),
                MeshMaterial3d(overlays.selected.clone()),
                Transform::default(),
                Visibility::Hidden,
            ))
            .id();
        vis.selected_hex = Some(e);
    }
    if vis.range_ring.is_none() {
        let e = commands
            .spawn((
                WorldEntity,
                Mesh3d(geom.ring.clone()),
                MeshMaterial3d(overlays.range_tower.clone()),
                Transform::default(),
                Visibility::Hidden,
            ))
            .id();
        vis.range_ring = Some(e);
    }

    let modal_open = screen.modal != Modal::None;

    // Selected tile ring.
    if let Some(e) = vis.selected_hex {
        if let Some(tile) = session.selected_tile.and_then(|h| sim.map.tile(h)) {
            if let Ok((mut t, mut v, mut m)) = transforms.get_mut(e) {
                t.translation = Vec3::new(tile.pos.x, tile.elevation + 0.03, tile.pos.z);
                t.scale = Vec3::splat(0.605);
                t.rotation = Quat::IDENTITY;
                *v = Visibility::Visible;
                if let Some(mat) = m.as_mut() {
                    mat.0 = overlays.selected.clone();
                }
            }
        } else if let Ok((_, mut v, _)) = transforms.get_mut(e) {
            *v = Visibility::Hidden;
        }
    }

    // Hover marker and ghost.
    let mut range_desired: Option<(Vec3, f32, Handle<StandardMaterial>)> = None;
    let build_mode = session.build_mode;
    let hover_tile = if modal_open || pointer.over_ui {
        None
    } else {
        pointer.hovered_tile
    };
    if let Some(e) = vis.hover_hex {
        if let Some(tile) = hover_tile.and_then(|h| sim.map.tile(h)) {
            let (mat_h, scale_h) = if let Some(kind) = build_mode {
                let valid = sim.check_place(kind, tile.hex).is_ok();
                let will_flood = tile.elevation < sim.current_peak() + sim.balance.tide.flood_eps;
                let tidal_site =
                    kind == BuildingKind::TideMill && sim.is_tidal_site_at_peak(tile.elevation);
                let m = if !valid {
                    overlays.hover_bad.clone()
                } else if will_flood && !tidal_site {
                    overlays.hover_neutral.clone()
                } else {
                    overlays.hover_ok.clone()
                };
                (m, 0.552)
            } else if sim
                .pickups
                .iter()
                .any(|p| p.tile == tile.hex && sim.tile_is_dry_now(tile.hex))
            {
                (overlays.hover_ok.clone(), 0.61)
            } else {
                (overlays.hover_neutral.clone(), 0.61)
            };
            if let Ok((mut t, mut v, mut m)) = transforms.get_mut(e) {
                t.translation = Vec3::new(tile.pos.x, tile.elevation + 0.032, tile.pos.z);
                t.scale = Vec3::splat(scale_h);
                *v = Visibility::Visible;
                if let Some(mat_c) = m.as_mut() {
                    mat_c.0 = mat_h;
                }
            }
            // Range preview for build mode / hovered tower.
            if let Some(kind) = build_mode {
                let def = sim.balance.building(kind);
                let lv = def.level(1);
                let pos = Vec3::new(tile.pos.x, tile.elevation + 0.045, tile.pos.z);
                match kind {
                    BuildingKind::Harpoon | BuildingKind::Mortar => {
                        range_desired = Some((pos, lv.range, overlays.range_tower.clone()));
                    }
                    BuildingKind::Warden => {
                        range_desired = Some((pos, lv.aura_radius, overlays.range_ward.clone()));
                    }
                    _ => {}
                }
            } else if let Some(b) = sim.building_at(tile.hex) {
                let def = sim.balance.building(b.kind);
                let lv = def.level(b.level);
                let pos = Vec3::new(tile.pos.x, tile.elevation + 0.045, tile.pos.z);
                match b.kind {
                    BuildingKind::Harpoon | BuildingKind::Mortar => {
                        range_desired = Some((pos, lv.range, overlays.range_tower.clone()));
                    }
                    BuildingKind::Warden => {
                        range_desired =
                            Some((pos, sim.warden_radius(b), overlays.range_ward.clone()));
                    }
                    _ => {}
                }
            }
        } else if let Ok((_, mut v, _)) = transforms.get_mut(e) {
            *v = Visibility::Hidden;
        }
    }

    // Selected tower range overrides hover preview when not building.
    if build_mode.is_none() && !modal_open {
        if let Some(b) = session
            .selected_building
            .and_then(|id| sim.building_by_id(id))
        {
            let def = sim.balance.building(b.kind);
            let lv = def.level(b.level);
            let tile = sim.map.tile(b.tile);
            if let Some(tile) = tile {
                let pos = Vec3::new(tile.pos.x, tile.elevation + 0.045, tile.pos.z);
                match b.kind {
                    BuildingKind::Harpoon | BuildingKind::Mortar => {
                        range_desired = Some((pos, lv.range, overlays.range_tower.clone()));
                    }
                    BuildingKind::Warden => {
                        range_desired =
                            Some((pos, sim.warden_radius(b), overlays.range_ward.clone()));
                    }
                    _ => {}
                }
            }
        }
    }

    if let Some(e) = vis.range_ring {
        if let Some((pos, radius, mat)) = range_desired {
            if let Ok((mut t, mut v, mut m)) = transforms.get_mut(e) {
                t.translation = pos;
                t.scale = Vec3::new(radius.max(0.1), 1.0, radius.max(0.1));
                *v = Visibility::Visible;
                if let Some(mat_c) = m.as_mut() {
                    mat_c.0 = mat;
                }
            }
        } else if let Ok((_, mut v, _)) = transforms.get_mut(e) {
            *v = Visibility::Hidden;
        }
    }

    // Build ghost.
    let ghost_tile = if let Some(kind) = build_mode {
        hover_tile
            .and_then(|h| sim.map.tile(h))
            .filter(|t| sim.tile_is_dry_now(t.hex))
            .map(|t| (t.hex, t.pos, t.elevation, kind))
    } else {
        None
    };
    match (vis.ghost, ghost_tile) {
        (Some(e), Some((_, pos, elevation, kind))) if vis.ghost_kind == Some(kind) => {
            if let Ok((mut t, mut v, _)) = transforms.get_mut(e) {
                t.translation = Vec3::new(pos.x, elevation + 0.014, pos.z);
                *v = Visibility::Visible;
            }
        }
        (Some(e), None) => {
            commands.entity(e).despawn();
            vis.ghost = None;
            vis.ghost_kind = None;
        }
        (Some(e), Some((_, pos, elevation, kind))) => {
            commands.entity(e).despawn();
            let e = commands
                .spawn((
                    WorldEntity,
                    WorldAssetRoot(assets.model(building_model(kind, false))),
                    Transform::from_xyz(pos.x, elevation + 0.014, pos.z)
                        .with_scale(Vec3::splat(0.94)),
                ))
                .id();
            vis.ghost = Some(e);
            vis.ghost_kind = Some(kind);
        }
        (None, Some((_, pos, elevation, kind))) => {
            let e = commands
                .spawn((
                    WorldEntity,
                    WorldAssetRoot(assets.model(building_model(kind, false))),
                    Transform::from_xyz(pos.x, elevation + 0.014, pos.z)
                        .with_scale(Vec3::splat(0.94)),
                ))
                .id();
            vis.ghost = Some(e);
            vis.ghost_kind = Some(kind);
        }
        (None, None) => {}
    }

    // Flood preview overlays (low tide only).
    let show_flood = sim.phase == TidePhase::Low && !sim.awaiting_boon && sim.outcome.is_none();
    let key = (sim.wave_index, show_flood);
    if vis.flood_key != Some(key) {
        for e in vis.flood_entities.drain(..) {
            commands.entity(e).despawn();
        }
        vis.flood_key = Some(key);
        if show_flood {
            let peak = sim.current_peak();
            let eps = sim.balance.tide.flood_eps;
            let mut count = 0usize;
            for tile in &sim.map.tiles {
                if tile.is_center || tile.elevation >= peak + eps {
                    continue;
                }
                let e = commands
                    .spawn((
                        WorldEntity,
                        Mesh3d(geom.hex_fill.clone()),
                        MeshMaterial3d(overlays.flood.clone()),
                        Transform::from_xyz(tile.pos.x, tile.elevation + 0.02, tile.pos.z)
                            .with_scale(Vec3::new(0.553, 1.0, 0.553)),
                    ))
                    .id();
                vis.flood_entities.push(e);
                count += 1;
            }
            debug!("flood overlay rebuilt tiles={count}");
        }
    }

    // Tide Mill placement hint: highlight empty buildable tiles that will sit
    // in the tidal band (base flooded, stilt top dry) at the next peak.
    let show_tidal = show_flood && session.build_mode == Some(BuildingKind::TideMill);
    let tidal_key = (sim.wave_index, show_tidal);
    if vis.tidal_key != Some(tidal_key) {
        for e in vis.tidal_entities.drain(..) {
            commands.entity(e).despawn();
        }
        vis.tidal_key = Some(tidal_key);
        if show_tidal {
            let mut count = 0usize;
            for tile in &sim.map.tiles {
                if tile.is_center
                    || !tile.buildable
                    || sim.building_at(tile.hex).is_some()
                    || !sim.is_tidal_site_at_peak(tile.elevation)
                {
                    continue;
                }
                let e = commands
                    .spawn((
                        WorldEntity,
                        Mesh3d(geom.hex_fill.clone()),
                        MeshMaterial3d(overlays.tidal.clone()),
                        Transform::from_xyz(tile.pos.x, tile.elevation + 0.024, tile.pos.z)
                            .with_scale(Vec3::new(0.548, 1.0, 0.548)),
                    ))
                    .id();
                vis.tidal_entities.push(e);
                count += 1;
            }
            debug!("tidal overlay rebuilt tiles={count}");
        }
    }

    // Low-tide risk markers: coral rings under buildings that current raises /
    // warden coverage will not keep dry at the next peak. Only rebuilt while
    // the flood preview is active; stale/sold buildings are removed immediately.
    if show_flood {
        let mut at_risk: Vec<u32> = Vec::new();
        for b in &sim.buildings {
            if matches!(
                sim.peak_building_state(b),
                BuildingState::Flooded | BuildingState::Swamped
            ) {
                at_risk.push(b.id);
            }
        }
        let stale: Vec<u32> = vis
            .risk_rings
            .keys()
            .filter(|id| !at_risk.contains(id))
            .copied()
            .collect();
        for id in stale {
            if let Some(e) = vis.risk_rings.remove(&id) {
                commands.entity(e).despawn();
            }
        }
        for id in at_risk {
            let Some(b) = sim.building_by_id(id) else {
                continue;
            };
            let Some(tile) = sim.map.tile(b.tile) else {
                continue;
            };
            let y = tile.elevation + 0.034;
            if let Some(&e) = vis.risk_rings.get(&id) {
                if let Ok((mut t, _, _)) = transforms.get_mut(e) {
                    t.translation = Vec3::new(tile.pos.x, y, tile.pos.z);
                }
            } else {
                let e = commands
                    .spawn((
                        WorldEntity,
                        Mesh3d(geom.ring.clone()),
                        MeshMaterial3d(overlays.danger.clone()),
                        Transform::from_xyz(tile.pos.x, y, tile.pos.z)
                            .with_scale(Vec3::new(0.42, 1.0, 0.42)),
                    ))
                    .id();
                vis.risk_rings.insert(id, e);
            }
        }
    } else if !vis.risk_rings.is_empty() {
        for (_, e) in vis.risk_rings.drain() {
            commands.entity(e).despawn();
        }
    }
    let _ = (&mut runtime, &mut commands);
}
