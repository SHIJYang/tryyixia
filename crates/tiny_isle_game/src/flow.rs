//! Screen transitions and the central UI action handler.

use bevy::prelude::*;

use tiny_isle_core::{Command, SimEvent, TidePhase};

use crate::assets::GameAssets;
use crate::data::{GameData, building_name};
use crate::game::{DevArgs, GameplayVis, SimInbox, push_toast, start_run};
use crate::save_io::{
    ProfileState, SavePaths, load_run_snapshot, save_run_snapshot, write_profile_now,
};
use crate::state::GameSession;
use crate::state::{AppState, CodexTab, HudDirty, Modal, ScreenState, UiAction, UiQueue};
use crate::ui::hud::{cleanup_playing_ui, spawn_hud};
use crate::ui::theme::{C_CORAL, C_GOLD, C_TEAL};
use crate::ui::{ModalCache, ScreenDirty};
use crate::world::{CameraRig, WorldMode, WorldRuntime};

// ---------------------------------------------------------------------------
// State transitions
// ---------------------------------------------------------------------------

pub fn enter_main_menu(
    mut commands: Commands,
    mut runtime: ResMut<WorldRuntime>,
    mut screen: ResMut<ScreenState>,
    mut dirty: ResMut<ScreenDirty>,
    mut cache: ResMut<ModalCache>,
    assets: Res<GameAssets>,
) {
    screen.modal = Modal::None;
    runtime.mode = Some(WorldMode::Attract {
        chapter_idx: screen.chapter_idx.min(2),
        env_seed: 71,
    });
    runtime.dirty = true;
    dirty.0 = true;
    cache.invalidate();
    let _ = (&mut commands, &assets);
}

pub fn enter_chapter_select(
    mut runtime: ResMut<WorldRuntime>,
    mut screen: ResMut<ScreenState>,
    mut dirty: ResMut<ScreenDirty>,
    mut cache: ResMut<ModalCache>,
) {
    screen.modal = Modal::None;
    runtime.mode = Some(WorldMode::Attract {
        chapter_idx: screen.chapter_idx.min(2),
        env_seed: 71,
    });
    runtime.dirty = true;
    dirty.0 = true;
    cache.invalidate();
}

pub fn enter_codex(
    screen: Res<ScreenState>,
    mut runtime: ResMut<WorldRuntime>,
    mut dirty: ResMut<ScreenDirty>,
    mut cache: ResMut<ModalCache>,
) {
    runtime.mode = Some(WorldMode::Codex {
        tab: screen.codex_tab,
        entry: screen.codex_entry,
    });
    runtime.dirty = true;
    dirty.0 = true;
    cache.invalidate();
}

#[allow(clippy::too_many_arguments)]
pub fn enter_playing(
    mut commands: Commands,
    assets: Res<GameAssets>,
    mut screen: ResMut<ScreenState>,
    mut runtime: ResMut<WorldRuntime>,
    mut dirty: ResMut<ScreenDirty>,
    mut cache: ResMut<ModalCache>,
    mut rig: ResMut<CameraRig>,
) {
    screen.modal = Modal::None;
    runtime.mode = Some(WorldMode::Playing);
    runtime.dirty = true;
    dirty.0 = true;
    cache.invalidate();
    rig.desired_yaw = 0.55;
    rig.desired_pitch = 0.80;
    rig.desired_distance = 16.2;
    rig.desired_target = Vec3::new(0.0, 0.62, 0.05);
    commands.insert_resource(GameplayVis::default());
    commands.insert_resource(SimInbox::default());
    spawn_hud(&mut commands, &assets);
}

pub fn exit_playing(
    mut commands: Commands,
    mut screen: ResMut<ScreenState>,
    mut cache: ResMut<ModalCache>,
    mut dirty: ResMut<ScreenDirty>,
) {
    screen.modal = Modal::None;
    cache.invalidate();
    dirty.0 = true;
    commands.remove_resource::<GameSession>();
    commands.remove_resource::<GameplayVis>();
}

pub fn cleanup_hud_system(
    mut commands: Commands,
    roots: Query<Entity, With<crate::ui::hud::HudRoot>>,
) {
    cleanup_playing_ui(&mut commands, &roots);
}

// ---------------------------------------------------------------------------
// UI action handling
// ---------------------------------------------------------------------------

fn next_volume(v: f32) -> f32 {
    let steps = [0.0_f32, 0.25, 0.5, 0.75, 1.0];
    steps.iter().copied().find(|s| *s > v + 0.02).unwrap_or(0.0)
}

fn exec_sim(
    session: &mut GameSession,
    cmd: Command,
    inbox: &mut SimInbox,
    commands: &mut Commands,
    assets: &GameAssets,
    profile: &ProfileState,
) -> bool {
    match session.sim.execute(cmd) {
        Ok(evs) => {
            inbox.0.extend(evs);
            session.inspector_dirty = true;
            session.forecast_dirty = true;
            true
        }
        Err(err) => {
            push_toast(session, err.to_string(), C_CORAL, 2.1);
            crate::audio::play_sfx(commands, assets, profile, "error", 0.6);
            false
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn handle_ui_actions(
    mut commands: Commands,
    mut queue: ResMut<UiQueue>,
    state: Res<State<AppState>>,
    mut screen: ResMut<ScreenState>,
    mut profile: ResMut<ProfileState>,
    data: Res<GameData>,
    assets: Res<GameAssets>,
    paths: Res<SavePaths>,
    dev: Res<DevArgs>,
    mut runtime: ResMut<WorldRuntime>,
    mut dirty: ResMut<ScreenDirty>,
    _cache: ResMut<ModalCache>,
    mut session: Option<ResMut<GameSession>>,
    mut inbox: Option<ResMut<SimInbox>>,
    mut hud_dirty: ResMut<HudDirty>,
) {
    if queue.0.is_empty() {
        return;
    }
    let actions = std::mem::take(&mut queue.0);
    let current_state = *state.get();
    for action in actions {
        if action != UiAction::CaptureDone {
            crate::audio::play_sfx(&mut commands, &assets, &profile, "ui_click", 0.55);
        }
        match action {
            UiAction::GoChapterSelect => {
                commands.insert_resource(NextState::<AppState>::Pending(AppState::ChapterSelect));
            }
            UiAction::ContinueRun => {
                if let Some(snap) = load_run_snapshot(&paths) {
                    let ch_idx = data
                        .chapters
                        .chapters
                        .iter()
                        .position(|c| c.id == snap.chapter_id)
                        .unwrap_or(0);
                    let diff_idx = data
                        .balance
                        .difficulties
                        .iter()
                        .position(|d| d.id == snap.difficulty_id)
                        .unwrap_or(1);
                    start_run(
                        &mut commands,
                        &data,
                        &mut screen,
                        &mut runtime,
                        &mut profile,
                        &dev,
                        ch_idx,
                        diff_idx,
                        snap.endless,
                        Some(snap),
                    );
                }
            }
            UiAction::GoCodex => {
                screen.codex_tab = CodexTab::Buildings;
                screen.codex_entry = 0;
                commands.insert_resource(NextState::<AppState>::Pending(AppState::Codex));
            }
            UiAction::OpenSettings => {
                screen.modal = Modal::opened_settings(&screen.modal, current_state);
                info!("ui modal -> {:?}", screen.modal);
            }
            UiAction::Quit => {
                if profile.dirty {
                    write_profile_now(&paths, &mut profile);
                }
                std::process::exit(0);
            }
            UiAction::BackToMenu => {
                if current_state == AppState::Playing {
                    if profile.dirty {
                        write_profile_now(&paths, &mut profile);
                    }
                }
                screen.modal = Modal::None;
                commands.insert_resource(NextState::<AppState>::Pending(AppState::MainMenu));
            }
            UiAction::SelectChapter(i) => {
                let i = i.min(data.count_chapters() - 1);
                screen.chapter_idx = i;
                runtime.mode = Some(WorldMode::Attract {
                    chapter_idx: i,
                    env_seed: 71 + i as u64 * 13,
                });
                runtime.dirty = true;
                dirty.0 = true;
            }
            UiAction::SelectDifficulty(i) => {
                screen.difficulty_idx = i.min(data.count_difficulties() - 1);
                dirty.0 = true;
            }
            UiAction::LaunchCampaign | UiAction::LaunchEndless => {
                let endless = action == UiAction::LaunchEndless;
                let idx = screen.chapter_idx.min(data.count_chapters() - 1);
                let ch_id = data.chapters.chapters[idx].id.clone();
                let unlocked = profile.profile.is_unlocked(&ch_id);
                let endless_ok = !endless || profile.profile.endless_unlocked;
                if unlocked && endless_ok {
                    screen.endless = endless;
                    let diff_idx = screen.difficulty_idx;
                    start_run(
                        &mut commands,
                        &data,
                        &mut screen,
                        &mut runtime,
                        &mut profile,
                        &dev,
                        idx,
                        diff_idx,
                        endless,
                        None,
                    );
                } else {
                    crate::audio::play_sfx(&mut commands, &assets, &profile, "error", 0.6);
                }
            }
            UiAction::OpenPause => {
                if current_state == AppState::Playing && screen.modal == Modal::None {
                    screen.modal = Modal::Pause;
                    info!("ui modal -> Pause");
                }
            }
            UiAction::Resume => {
                if screen.modal == Modal::Pause {
                    screen.modal = Modal::None;
                    info!("ui modal -> None (resume)");
                }
            }
            UiAction::RestartRun | UiAction::PlayAgain => {
                if current_state == AppState::Playing {
                    if let Some(sess) = session.as_deref() {
                        let (ch, diff, endless) =
                            (sess.chapter_idx, sess.difficulty_idx, sess.endless);
                        screen.modal = Modal::None;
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
                    }
                }
            }
            UiAction::CloseModal => {
                if let Some(prev) = screen.modal.back_target() {
                    screen.modal = prev;
                    info!("ui modal -> {:?} (close)", screen.modal);
                }
            }
            UiAction::BackToPause => {
                screen.modal = Modal::Pause;
            }
            UiAction::OpenHelp => {
                screen.modal = Modal::opened_help(&screen.modal);
                info!("ui modal -> {:?}", screen.modal);
            }
            UiAction::NextChapter => {
                if let Some(res) = screen.last_result.clone() {
                    let next = res.chapter_idx + 1;
                    if next < data.count_chapters() && !res.endless {
                        let diff = res.difficulty_idx;
                        screen.modal = Modal::None;
                        start_run(
                            &mut commands,
                            &data,
                            &mut screen,
                            &mut runtime,
                            &mut profile,
                            &dev,
                            next,
                            diff,
                            false,
                            None,
                        );
                    }
                }
            }
            UiAction::ResultToMenu => {
                screen.modal = Modal::None;
                screen.run_in_progress = false;
                commands.insert_resource(NextState::<AppState>::Pending(AppState::MainMenu));
            }
            UiAction::CodexTab(tab) => {
                screen.codex_tab = tab;
                screen.codex_entry = 0;
                runtime.mode = Some(WorldMode::Codex { tab, entry: 0 });
                runtime.dirty = true;
                dirty.0 = true;
            }
            UiAction::CodexEntry(i) => {
                screen.codex_entry = i;
                runtime.mode = Some(WorldMode::Codex {
                    tab: screen.codex_tab,
                    entry: i,
                });
                runtime.dirty = true;
                dirty.0 = true;
            }
            UiAction::CycleMaster => {
                let s = &mut profile.profile.settings;
                s.master_volume = next_volume(s.master_volume);
                profile.dirty = true;
            }
            UiAction::CycleMusic => {
                let s = &mut profile.profile.settings;
                s.music_volume = next_volume(s.music_volume);
                profile.dirty = true;
            }
            UiAction::CycleSfx => {
                let s = &mut profile.profile.settings;
                s.sfx_volume = next_volume(s.sfx_volume);
                profile.dirty = true;
            }
            UiAction::CycleQuality => {
                let s = &mut profile.profile.settings;
                s.quality = match s.quality.as_str() {
                    "low" => "balanced".into(),
                    "balanced" => "high".into(),
                    _ => "low".into(),
                };
                profile.dirty = true;
            }
            UiAction::CycleUiScale => {
                let s = &mut profile.profile.settings;
                s.ui_scale = if s.ui_scale < 1.07 {
                    1.15
                } else if s.ui_scale < 1.22 {
                    1.30
                } else {
                    1.0
                };
                profile.dirty = true;
                info!(
                    "setting ui_scale -> {:.2}",
                    profile.profile.settings.ui_scale
                );
            }
            UiAction::ToggleReduceFlash => {
                profile.profile.settings.reduce_flash = !profile.profile.settings.reduce_flash;
                profile.dirty = true;
                info!(
                    "setting reduce_flash -> {}",
                    profile.profile.settings.reduce_flash
                );
            }
            UiAction::ToggleShake => {
                profile.profile.settings.camera_shake = !profile.profile.settings.camera_shake;
                profile.dirty = true;
                info!(
                    "setting camera_shake -> {}",
                    profile.profile.settings.camera_shake
                );
            }
            UiAction::ToggleTutorialHints => {
                profile.profile.settings.tutorial_hints = !profile.profile.settings.tutorial_hints;
                profile.dirty = true;
            }
            UiAction::ToggleFullscreen => {
                profile.profile.settings.fullscreen = !profile.profile.settings.fullscreen;
                profile.dirty = true;
            }
            UiAction::SetSpeed(v) => {
                if let Some(sess) = session.as_deref_mut() {
                    sess.speed = v.clamp(1.0, 3.0);
                }
            }
            UiAction::SelectBuild(kind) => {
                if let Some(sess) = session.as_deref_mut() {
                    sess.build_mode = if sess.build_mode == Some(kind) {
                        None
                    } else {
                        Some(kind)
                    };
                    sess.inspector_dirty = true;
                    hud_dirty.rebuild_inspector = true;
                }
            }
            UiAction::UpgradeSelected => {
                if let (Some(sess), Some(inbox)) = (session.as_deref_mut(), inbox.as_deref_mut()) {
                    if let Some(id) = sess.selected_building {
                        let ok = exec_sim(
                            sess,
                            Command::UpgradeBuilding { id },
                            inbox,
                            &mut commands,
                            &assets,
                            &profile,
                        );
                        let _ = ok;
                        hud_dirty.rebuild_inspector = true;
                    }
                }
            }
            UiAction::UpgradeBuilding(id) => {
                if let (Some(sess), Some(inbox)) = (session.as_deref_mut(), inbox.as_deref_mut()) {
                    let ok = exec_sim(
                        sess,
                        Command::UpgradeBuilding { id },
                        inbox,
                        &mut commands,
                        &assets,
                        &profile,
                    );
                    info!(
                        "upgrade badge click building={id} ok={ok} level={}",
                        sess.sim
                            .building_by_id(id)
                            .map_or(0, |building| building.level)
                    );
                    hud_dirty.rebuild_inspector = true;
                }
            }
            UiAction::RaiseSelected => {
                if let (Some(sess), Some(inbox)) = (session.as_deref_mut(), inbox.as_deref_mut()) {
                    if let Some(id) = sess.selected_building {
                        let _ = exec_sim(
                            sess,
                            Command::RaiseBuilding { id },
                            inbox,
                            &mut commands,
                            &assets,
                            &profile,
                        );
                        hud_dirty.rebuild_inspector = true;
                    }
                }
            }
            UiAction::SellSelected => {
                if let (Some(sess), Some(inbox)) = (session.as_deref_mut(), inbox.as_deref_mut()) {
                    if let Some(id) = sess.selected_building {
                        if exec_sim(
                            sess,
                            Command::SellBuilding { id },
                            inbox,
                            &mut commands,
                            &assets,
                            &profile,
                        ) {
                            sess.selected_building = None;
                            sess.inspector_dirty = true;
                        }
                        hud_dirty.rebuild_inspector = true;
                    }
                }
            }
            UiAction::CycleTarget => {
                if let (Some(sess), Some(inbox)) = (session.as_deref_mut(), inbox.as_deref_mut()) {
                    if let Some(id) = sess.selected_building {
                        if let Some(b) = sess.sim.building_by_id(id) {
                            let mode = b.target_mode.next();
                            let _ = exec_sim(
                                sess,
                                Command::SetTargetMode { id, mode },
                                inbox,
                                &mut commands,
                                &assets,
                                &profile,
                            );
                            sess.inspector_dirty = true;
                            hud_dirty.rebuild_inspector = true;
                        }
                    }
                }
            }
            UiAction::RepairCore => {
                if let (Some(sess), Some(inbox)) = (session.as_deref_mut(), inbox.as_deref_mut()) {
                    let _ = exec_sim(
                        sess,
                        Command::RepairCore,
                        inbox,
                        &mut commands,
                        &assets,
                        &profile,
                    );
                    hud_dirty.rebuild_inspector = true;
                }
            }
            UiAction::UseHorn => {
                if let (Some(sess), Some(inbox)) = (session.as_deref_mut(), inbox.as_deref_mut()) {
                    let _ = exec_sim(
                        sess,
                        Command::UseHorn,
                        inbox,
                        &mut commands,
                        &assets,
                        &profile,
                    );
                }
            }
            UiAction::CallTide => {
                if let (Some(sess), Some(inbox)) = (session.as_deref_mut(), inbox.as_deref_mut()) {
                    if sess.sim.phase == TidePhase::Low && !sess.sim.awaiting_boon {
                        let _ = exec_sim(
                            sess,
                            Command::CallTideEarly,
                            inbox,
                            &mut commands,
                            &assets,
                            &profile,
                        );
                    }
                }
            }
            UiAction::ChooseBoon(i) => {
                if let (Some(sess), Some(inbox)) = (session.as_deref_mut(), inbox.as_deref_mut()) {
                    if sess.sim.awaiting_boon {
                        match sess.sim.execute(Command::ChooseBoon { index: i }) {
                            Ok(evs) => {
                                inbox.0.extend(evs);
                                screen.modal = Modal::None;
                                sess.inspector_dirty = true;
                                sess.forecast_dirty = true;
                                hud_dirty.rebuild_inspector = true;
                                hud_dirty.rebuild_forecast = true;
                                // Save the fresh low-tide snapshot right away.
                                if !dev.no_save {
                                    if let Some(snap) = sess.sim.snapshot() {
                                        save_run_snapshot(&paths, &snap);
                                        sess.last_saved_wave = sess.sim.wave_index;
                                        screen.has_snapshot = true;
                                    }
                                }
                            }
                            Err(err) => {
                                push_toast(sess, err.to_string(), C_CORAL, 2.0);
                            }
                        }
                    }
                }
            }
            UiAction::CaptureDone => {}
        }
    }
    let _ = (C_GOLD, C_TEAL, building_name, SimEvent::HornEnded);
}
