//! Development harness: deterministic screenshot presets and real-client autoplay.

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::window::{PresentMode, PrimaryWindow};

use tiny_isle_core::balance::AutoPlayer;
use tiny_isle_core::{
    BoonId, BuildingKind, BuildingState, Command, EnemyKind, Hex, Outcome, Sim, TidePhase,
};

use crate::data::GameData;
use crate::game::{DevArgs, FIXED_DT, start_run};
use crate::save_io::ProfileState;
use crate::state::GameSession;
use crate::state::{AppState, Modal, ScreenState};
use crate::world::{CameraRig, WorldMode, WorldRuntime};

#[derive(Resource, Default)]
pub struct DevState {
    pub init: bool,
    pub stage: u32,
    pub frames: u32,
    pub shot_requested: bool,
    pub shot_out: Option<String>,
    pub bench_samples: Vec<f32>,
    pub bench_warmup: u32,
    pub bench_total: u32,
}

/// Linear-interpolated percentile over an already sorted slice.
pub fn percentile(sorted: &[f32], pct: f32) -> f32 {
    if sorted.is_empty() {
        return 0.0;
    }
    let pos = (pct.clamp(0.0, 100.0) / 100.0) * (sorted.len() - 1) as f32;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    sorted[lo] + (sorted[hi] - sorted[lo]) * (pos - lo as f32)
}

fn pick_best_tile(
    sim: &Sim,
    occupied: &[Hex],
    score: &dyn Fn(&tiny_isle_core::map::Tile) -> f32,
) -> Option<Hex> {
    sim.map
        .tiles
        .iter()
        .filter(|t| t.buildable && !occupied.contains(&t.hex) && sim.building_at(t.hex).is_none())
        .max_by(|a, b| score(a).total_cmp(&score(b)))
        .map(|t| t.hex)
}

fn channel_point(sim: &Sim, channel: usize, s: f32) -> tiny_isle_core::Pos {
    sim.map.channels[channel % 4].route_pos(s, 0.0)
}

fn place(sim: &mut Sim, kind: BuildingKind, tile: Hex) -> Option<u32> {
    sim.execute(Command::PlaceBuilding { kind, tile }).ok()?;
    sim.building_at(tile).map(|b| b.id)
}

/// Curated showcase island used by the low / peak / boon presets.
fn prepare_showcase(session: &mut GameSession) -> Option<u32> {
    let sim = &mut session.sim;
    sim.wood = 680.0;
    sim.pearls = 680.0;
    let mut occ: Vec<Hex> = Vec::new();

    let shed_tile = pick_best_tile(sim, &occ, &|t| t.elevation * 2.0 - t.pos.length() * 0.3)?;
    occ.push(shed_tile);
    let shed = place(sim, BuildingKind::Shed, shed_tile)?;

    let mill_tile = pick_best_tile(sim, &occ, &|t| {
        if t.elevation <= 0.14 {
            10.0 - (t.pos.length() - 2.0).abs()
        } else {
            -(t.elevation - 0.12).abs()
        }
    })?;
    occ.push(mill_tile);
    let mill = place(sim, BuildingKind::TideMill, mill_tile)?;

    let c0 = channel_point(sim, 0, 2.1);
    let harp_tile = pick_best_tile(sim, &occ, &|t| -t.pos.distance(c0) - t.pos.length() * 0.2)?;
    occ.push(harp_tile);
    let harp = place(sim, BuildingKind::Harpoon, harp_tile)?;

    let c2 = channel_point(sim, 2, 2.1);
    let mortar_tile = pick_best_tile(sim, &occ, &|t| -t.pos.distance(c2) - t.pos.length() * 0.2)?;
    occ.push(mortar_tile);
    let mortar = place(sim, BuildingKind::Mortar, mortar_tile)?;

    let warden_tile = pick_best_tile(sim, &occ, &|t| t.elevation * 3.0 - t.pos.length() * 0.4)?;
    occ.push(warden_tile);
    let _warden = place(sim, BuildingKind::Warden, warden_tile)?;

    let c1 = channel_point(sim, 1, 2.3);
    if let Some(tile) = pick_best_tile(sim, &occ, &|t| -t.pos.distance(c1) - t.pos.length() * 0.2) {
        occ.push(tile);
        let h2 = place(sim, BuildingKind::Harpoon, tile)?;
        let _ = sim.execute(Command::UpgradeBuilding { id: h2 });
    }

    for (id, up, raise) in [(mill, 1, 1), (harp, 1, 0), (mortar, 1, 0), (shed, 1, 0)] {
        for _ in 0..up {
            let _ = sim.execute(Command::UpgradeBuilding { id });
        }
        for _ in 0..raise {
            let _ = sim.execute(Command::RaiseBuilding { id });
        }
    }
    session.selected_building = Some(mortar);
    session.selected_tile = sim.building_by_id(mortar).map(|b| b.tile);
    session.inspector_dirty = true;
    session.forecast_dirty = true;
    Some(mortar)
}

fn configure_camera(rig: &mut CameraRig, yaw: f32, pitch: f32, dist: f32, target: Vec3) {
    rig.auto_orbit = 0.0;
    rig.desired_yaw = yaw;
    rig.desired_pitch = pitch;
    rig.desired_distance = dist;
    rig.desired_target = target;
    rig.snap();
}

/// Advances the deterministic bot until the busy final-wave boss scene is reached.
fn run_to_boss_peak(sim: &mut Sim) {
    let mut bot = AutoPlayer::new(sim.seed.wrapping_add(17));
    let mut guard = 0u32;
    loop {
        guard += 1;
        if guard > 300_000 {
            break;
        }
        bot.update(sim);
        if sim.wave_index == 7
            && sim.phase == TidePhase::Peak
            && sim
                .enemies
                .iter()
                .any(|e| e.kind == EnemyKind::AbyssalColossus && !e.dead)
        {
            break;
        }
        if sim.outcome.is_some() {
            break;
        }
        sim.step(FIXED_DT);
    }
}

/// Advances the deterministic bot to a deep endless wave (default wave 50 peak)
/// where the swarm/boss caps are active. Core HP is topped up so the dev
/// benchmark can reach the scene; it does not reflect normal survival.
fn run_to_endless_peak(sim: &mut Sim, target_wave_index: u32) -> bool {
    let mut bot = AutoPlayer::new(sim.seed.wrapping_add(17));
    let mut guard = 0u32;
    loop {
        guard += 1;
        if guard > 2_000_000 {
            break;
        }
        bot.update(sim);
        if sim.wave_index < target_wave_index && sim.core_hp < sim.core_max_hp * 0.5 {
            sim.core_hp = sim.core_max_hp;
        }
        if sim.wave_index >= target_wave_index
            && sim.phase == TidePhase::Peak
            && sim.spawn_cursor >= sim.pending_spawns.len()
            && sim.enemies.len() >= 20
        {
            return true;
        }
        if sim.outcome.is_some() {
            break;
        }
        sim.step(FIXED_DT);
    }
    false
}

#[allow(clippy::too_many_arguments)]
pub fn dev_runner(
    mut commands: Commands,
    dev: Res<DevArgs>,
    mut st: ResMut<DevState>,
    time: Res<Time>,
    data: Res<GameData>,
    state: Res<State<AppState>>,
    mut screen: ResMut<ScreenState>,
    mut profile: ResMut<ProfileState>,
    mut runtime: ResMut<WorldRuntime>,
    mut rig: ResMut<CameraRig>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    session: Option<ResMut<GameSession>>,
) {
    // ---------------- Frame-time benchmark mode ----------------
    if let Some((scene, frames, out)) = dev.bench.clone() {
        if !st.init {
            st.init = true;
            st.bench_total = frames.max(30);
            if let Ok(mut window) = windows.single_mut() {
                // Measure real work, not the display refresh cap.
                window.present_mode = PresentMode::AutoNoVsync;
            }
            let (ch, diff, endless) = match scene.as_str() {
                "boss" => (2usize, 1usize, false),
                "low" => (0usize, 1usize, false),
                "endless" => (0usize, 1usize, true),
                other => {
                    warn!("unknown bench scene '{other}' (expected boss|low|endless)");
                    std::process::exit(2);
                }
            };
            start_run(
                &mut commands,
                &data,
                &mut screen,
                &mut runtime,
                &mut profile,
                &dev,
                ch,
                diff,
                endless,
                None,
            );
            st.stage = 1;
            return;
        }
        if st.stage == 1 {
            let Some(mut sess) = session else {
                return;
            };
            match scene.as_str() {
                "boss" => {
                    run_to_boss_peak(&mut sess.sim);
                    sess.selected_building = None;
                    sess.selected_tile = None;
                    sess.build_mode = None;
                    configure_camera(&mut rig, 0.55, 0.80, 17.0, Vec3::new(0.0, 0.62, 0.05));
                }
                "low" => {
                    let _ = prepare_showcase(&mut sess);
                    configure_camera(&mut rig, 0.55, 0.80, 16.0, Vec3::new(0.0, 0.58, 0.05));
                }
                "endless" => {
                    let reached = run_to_endless_peak(&mut sess.sim, 49);
                    sess.selected_building = None;
                    sess.selected_tile = None;
                    sess.build_mode = None;
                    configure_camera(&mut rig, 0.55, 0.80, 17.0, Vec3::new(0.0, 0.62, 0.05));
                    info!(
                        "bench endless reached={reached} wave={} enemies={} buildings={} phase={:?}",
                        sess.sim.wave_index + 1,
                        sess.sim.enemies.len(),
                        sess.sim.buildings.len(),
                        sess.sim.phase
                    );
                }
                _ => {}
            }
            screen.modal = Modal::None;
            st.bench_warmup = 45;
            st.stage = 2;
            return;
        }
        if st.stage == 2 {
            if st.bench_warmup > 0 {
                st.bench_warmup -= 1;
                return;
            }
            let ms = time.delta_secs() * 1000.0;
            if ms.is_finite() && ms > 0.0 {
                st.bench_samples.push(ms);
            }
            if st.bench_samples.len() as u32 >= st.bench_total {
                let mut sorted = st.bench_samples.clone();
                sorted.sort_by(f32::total_cmp);
                let avg = sorted.iter().sum::<f32>() / sorted.len() as f32;
                let p50 = percentile(&sorted, 50.0);
                let p95 = percentile(&sorted, 95.0);
                let p99 = percentile(&sorted, 99.0);
                let max = *sorted.last().unwrap_or(&0.0);
                let min = *sorted.first().unwrap_or(&0.0);
                let json = format!(
                    "{{\"scene\":\"{scene}\",\"frames\":{},\"avg_ms\":{avg:.3},\"p50_ms\":{p50:.3},\"p95_ms\":{p95:.3},\"p99_ms\":{p99:.3},\"max_ms\":{max:.3},\"min_ms\":{min:.3}}}",
                    sorted.len()
                );
                println!("BENCH_RESULT {json}");
                if let Err(err) = std::fs::write(&out, &json) {
                    warn!("failed to write bench output {out}: {err}");
                }
                std::process::exit(0);
            }
            return;
        }
    }

    // ---------------- Screenshot capture mode ----------------
    if let Some((preset, out)) = dev.capture.clone() {
        if !st.init {
            st.init = true;
            st.shot_out = Some(out.clone());
        }
        if st.stage == 0 {
            match preset.as_str() {
                "menu" => {
                    st.stage = 50;
                }
                "chapters" => {
                    screen.chapter_idx = 1;
                    screen.difficulty_idx = 1;
                    commands
                        .insert_resource(NextState::<AppState>::Pending(AppState::ChapterSelect));
                    st.stage = 50;
                }
                "codex" => {
                    screen.codex_tab = crate::state::CodexTab::Buildings;
                    screen.codex_entry = 1;
                    commands.insert_resource(NextState::<AppState>::Pending(AppState::Codex));
                    st.stage = 50;
                }
                "settings" => {
                    screen.modal = Modal::Settings { from_pause: false };
                    st.stage = 50;
                }
                "help" => {
                    screen.modal = Modal::Help { from_pause: false };
                    st.stage = 50;
                }
                "low" | "peak" | "boon" | "victory" | "defeat" | "boss" | "tidal" | "risk"
                | "buff" => {
                    let (ch, diff) = match preset.as_str() {
                        "boss" => (2usize, 1usize),
                        _ => (0usize, 1usize),
                    };
                    start_run(
                        &mut commands,
                        &data,
                        &mut screen,
                        &mut runtime,
                        &mut profile,
                        &dev,
                        ch,
                        diff,
                        false,
                        None,
                    );
                    st.stage = 1;
                    return;
                }
                other => {
                    warn!("unknown capture preset '{other}'");
                    std::process::exit(2);
                }
            }
        }
        if st.stage == 1 {
            if let Some(mut sess) = session {
                match preset.as_str() {
                    "low" => {
                        let _ = prepare_showcase(&mut sess);
                        configure_camera(&mut rig, 0.55, 0.80, 16.0, Vec3::new(0.0, 0.58, 0.05));
                    }
                    "tidal" => {
                        // Tide Mill placement view showing amber flood preview +
                        // teal tidal-band sweet-spot tiles.
                        let _ = prepare_showcase(&mut sess);
                        sess.build_mode = Some(BuildingKind::TideMill);
                        sess.selected_building = None;
                        sess.selected_tile = None;
                        sess.inspector_dirty = true;
                        configure_camera(&mut rig, 0.55, 0.80, 16.0, Vec3::new(0.0, 0.58, 0.05));
                    }
                    "buff" => {
                        // Deterministic peak scene with Tide Resonance active so the
                        // conditional boon buff line is visible for visual QA.
                        let _ = prepare_showcase(&mut sess);
                        sess.sim.boons = vec![
                            BoonId::TideResonance,
                            BoonId::WhitecapTempo,
                            BoonId::LastStand,
                        ];
                        let _ = sess.sim.execute(Command::CallTideEarly);
                        for _ in 0..(14.0 / FIXED_DT) as usize {
                            sess.sim.step(FIXED_DT);
                            if sess.sim.phase == TidePhase::Peak {
                                break;
                            }
                        }
                        sess.selected_building = None;
                        sess.selected_tile = None;
                        sess.inspector_dirty = true;
                        sess.forecast_dirty = true;
                        configure_camera(&mut rig, 0.55, 0.78, 16.2, Vec3::new(0.0, 0.58, 0.05));
                    }
                    "risk" => {
                        // Later-wave peak puts several showcase buildings at risk;
                        // select one to verify the inspector's next-peak prediction.
                        let _ = prepare_showcase(&mut sess);
                        sess.sim.wave_index = 4;
                        let at_risk = sess.sim.buildings.iter().find_map(|b| {
                            matches!(
                                sess.sim.peak_building_state(b),
                                BuildingState::Flooded | BuildingState::Swamped
                            )
                            .then_some((b.id, b.tile))
                        });
                        if let Some((id, tile)) = at_risk {
                            sess.selected_building = Some(id);
                            sess.selected_tile = Some(tile);
                        }
                        sess.inspector_dirty = true;
                        sess.forecast_dirty = true;
                        configure_camera(&mut rig, 0.55, 0.80, 16.0, Vec3::new(0.0, 0.58, 0.05));
                    }
                    "peak" => {
                        let _ = prepare_showcase(&mut sess);
                        let sim = &mut sess.sim;
                        let _ = sim.execute(Command::CallTideEarly);
                        for _ in 0..(40.0 / FIXED_DT) as usize {
                            sim.step(FIXED_DT);
                            if sim.awaiting_boon {
                                break;
                            }
                        }
                        if sim.awaiting_boon {
                            let _ = sim.execute(Command::ChooseBoon { index: 0 });
                        }
                        // Clear wave 2 as well so wave 3 (brutes + more crabs) is on screen.
                        let _ = sim.execute(Command::CallTideEarly);
                        for _ in 0..(40.0 / FIXED_DT) as usize {
                            sim.step(FIXED_DT);
                            if sim.awaiting_boon {
                                break;
                            }
                        }
                        if sim.awaiting_boon {
                            let _ = sim.execute(Command::ChooseBoon { index: 1 });
                        }
                        let _ = sim.execute(Command::CallTideEarly);
                        for _ in 0..(15.0 / FIXED_DT) as usize {
                            sim.step(FIXED_DT);
                            if sim.phase == TidePhase::Peak && !sim.enemies.is_empty() {
                                break;
                            }
                            if sim.phase == TidePhase::Peak && sim.rise_elapsed > 9.6 {
                                break;
                            }
                        }
                        sess.selected_building = None;
                        sess.selected_tile = None;
                        configure_camera(&mut rig, 0.55, 0.78, 16.2, Vec3::new(0.0, 0.58, 0.05));
                    }
                    "boon" => {
                        let _ = prepare_showcase(&mut sess);
                        let sim = &mut sess.sim;
                        let _ = sim.execute(Command::CallTideEarly);
                        for _ in 0..(40.0 / FIXED_DT) as usize {
                            sim.step(FIXED_DT);
                            if sim.awaiting_boon {
                                break;
                            }
                        }
                        sim.awaiting_boon = true;
                        sim.boon_offers =
                            vec![BoonId::PearlGain, BoonId::MillSurge, BoonId::WardenRange];
                        screen.modal = Modal::Boon;
                        sess.selected_building = None;
                        sess.selected_tile = None;
                        configure_camera(&mut rig, 0.55, 0.78, 16.4, Vec3::new(0.0, 0.58, 0.05));
                    }
                    "boss" | "victory" => {
                        let sim = &mut sess.sim;
                        let mut bot = AutoPlayer::new(sim.seed.wrapping_add(17));
                        let mut guard = 0;
                        loop {
                            guard += 1;
                            if guard > 300_000 {
                                break;
                            }
                            bot.update(sim);
                            if preset == "victory" && sim.outcome.is_some() {
                                break;
                            }
                            if preset == "boss"
                                && sim.wave_index == 7
                                && sim.phase == TidePhase::Peak
                                && sim.enemies.iter().any(|e| {
                                    e.kind == tiny_isle_core::EnemyKind::AbyssalColossus && !e.dead
                                })
                            {
                                break;
                            }
                            if sim.outcome.is_some() {
                                break;
                            }
                            sim.step(FIXED_DT);
                        }
                        sess.selected_building = None;
                        sess.selected_tile = None;
                        sess.build_mode = None;
                        configure_camera(&mut rig, 0.55, 0.80, 17.0, Vec3::new(0.0, 0.62, 0.05));
                    }
                    "defeat" => {
                        let sim = &mut sess.sim;
                        sim.wood = 0.0;
                        sim.pearls = 0.0;
                        sim.core_hp = 2.0;
                        let _ = sim.execute(Command::CallTideEarly);
                        for _ in 0..(45.0 / FIXED_DT) as usize {
                            sim.step(FIXED_DT);
                            if sim.outcome.is_some() {
                                break;
                            }
                        }
                        sess.selected_building = None;
                        sess.selected_tile = None;
                        configure_camera(&mut rig, 0.55, 0.80, 16.4, Vec3::new(0.0, 0.62, 0.05));
                    }
                    _ => {}
                }
                if preset != "boon" {
                    screen.modal = Modal::None;
                }
                st.stage = 50;
            }
            return;
        }
        if st.stage == 50 {
            st.frames += 1;
            if st.frames == 95 {
                if let Some(out) = st.shot_out.clone() {
                    info!("capturing screenshot preset={preset} -> {out}");
                    commands
                        .spawn(Screenshot::primary_window())
                        .observe(save_to_disk(out));
                }
                st.shot_requested = true;
                st.frames = 0;
            }
            if st.shot_requested && st.frames > 45 {
                info!("dev capture complete");
                std::process::exit(0);
            }
        }
        let _ = state;
        return;
    }

    // ---------------- Real-client autoplay mode ----------------
    if let Some((ch_id, diff_id)) = dev.autoplay.clone() {
        if !st.init {
            st.init = true;
            let ch = data
                .chapters
                .chapters
                .iter()
                .position(|c| c.id == ch_id)
                .unwrap_or(0);
            let diff = data
                .balance
                .difficulties
                .iter()
                .position(|d| d.id == diff_id)
                .unwrap_or(1);
            start_run(
                &mut commands,
                &data,
                &mut screen,
                &mut runtime,
                &mut profile,
                &dev,
                ch,
                diff,
                false,
                None,
            );
            return;
        }
        if let Some(sess) = session {
            if sess.sim.outcome.is_some() && sess.result_handled {
                let o = sess.sim.outcome.unwrap_or(Outcome::Defeat);
                println!(
                    "AUTOPLAY_RESULT chapter={} difficulty={} outcome={:?} wave={} core={:.0} boons={} kills={} leaks={} seconds={:.1}",
                    data.chapters.chapters[sess.chapter_idx].id,
                    data.difficulty_id(sess.difficulty_idx),
                    o,
                    sess.sim.wave_number(),
                    sess.sim.core_hp,
                    sess.sim.boons.len(),
                    sess.sim.stats.kills,
                    sess.sim.stats.leaks,
                    sess.sim.run_time
                );
                std::process::exit(0);
            }
        }
    }
    let _ = WorldMode::Playing;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentile_interpolates_sorted_samples() {
        let v = [4.0, 8.0, 12.0, 16.0, 20.0];
        assert!((percentile(&v, 0.0) - 4.0).abs() < 1e-4);
        assert!((percentile(&v, 50.0) - 12.0).abs() < 1e-4);
        assert!((percentile(&v, 100.0) - 20.0).abs() < 1e-4);
        assert!((percentile(&v, 90.0) - 18.4).abs() < 1e-4);
        assert_eq!(percentile(&[], 50.0), 0.0);
    }
}
