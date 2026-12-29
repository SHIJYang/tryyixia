//! Tiny Isle client entry point.
#![forbid(unsafe_code)]

mod assets;
mod audio;
mod camera;
mod data;
mod dev;
mod env;
mod flow;
mod game;
mod save_io;
mod shaders;
mod state;
mod sync;
mod ui;
mod vfx;
mod world;

use bevy::prelude::*;
use bevy::window::{
    Monitor, MonitorSelection, PrimaryMonitor, PrimaryWindow, WindowMode, WindowPosition,
    WindowResizeConstraints, WindowResolution,
};
use std::path::PathBuf;

use crate::assets::GameAssets;
use crate::audio::{setup_audio, update_audio};
use crate::camera::{spin_attract_models, update_camera_fov, update_camera_rig};
use crate::data::GameData;
use crate::dev::{DevState, dev_runner};
use crate::env::{CurrentBiome, update_atmosphere};
use crate::flow::{
    cleanup_hud_system, enter_chapter_select, enter_codex, enter_main_menu, enter_playing,
    exit_playing, handle_ui_actions,
};
use crate::game::{
    DevArgs, SimInbox, detect_run_end, gameplay_input, handle_sim_events, tick_simulation,
    update_gameplay_overlays, update_pointer,
};
use crate::save_io::{ProfileState, SavePaths, load_run_snapshot, save_profile_system};
use crate::shaders::{SkyMaterial, WaterMaterial};
use crate::state::{AppState, HudDirty, PointerState, ScreenState, UiQueue};
use crate::sync::{
    animate_building_parts, sync_buildings, sync_enemies, sync_pickups, sync_projectiles,
    sync_water_plane, tick_session_timers,
};
use crate::ui::focus::{FocusInput, FocusState, keyboard_focus};
use crate::ui::hud::{
    update_hud_bars, update_hud_colors, update_hud_dynamic, update_hud_fields,
    update_tutorial_progress,
};
use crate::ui::prompts::{UpgradePrompts, sync_upgrade_prompts};
use crate::ui::{
    ModalCache, ScreenDirty, on_activate, sync_modal_ui, sync_screen_ui, update_button_styles,
    update_ui_scale,
};
use crate::vfx::{setup_vfx_mats, update_vfx};
use crate::world::{WorldRuntime, rebuild_world_if_dirty, setup_persistent_scene};

fn parse_dev_args() -> DevArgs {
    let args: Vec<String> = std::env::args().collect();
    let mut dev = DevArgs::default();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--capture" => {
                if i + 2 < args.len() {
                    dev.capture = Some((args[i + 1].clone(), args[i + 2].clone()));
                    dev.no_save = true;
                    i += 3;
                } else {
                    i += 1;
                }
            }
            "--autoplay" => {
                if i + 2 < args.len() {
                    dev.autoplay = Some((args[i + 1].clone(), args[i + 2].clone()));
                    dev.no_save = true;
                    i += 3;
                } else {
                    i += 1;
                }
            }
            "--seed" => {
                if i + 1 < args.len() {
                    dev.seed = args[i + 1].parse::<u64>().ok();
                    i += 2;
                } else {
                    i += 1;
                }
            }
            "--size" => {
                if i + 1 < args.len() {
                    if let Some((w, h)) = args[i + 1]
                        .split_once('x')
                        .or_else(|| args[i + 1].split_once('X'))
                    {
                        let w = w.parse::<u32>().ok().filter(|v| *v >= 640);
                        let h = h.parse::<u32>().ok().filter(|v| *v >= 360);
                        dev.window_size = w.zip(h);
                    }
                    i += 2;
                } else {
                    i += 1;
                }
            }
            "--bench" => {
                if i + 3 < args.len() {
                    let frames = args[i + 2].parse::<u32>().unwrap_or(300).max(30);
                    dev.bench = Some((args[i + 1].clone(), frames, args[i + 3].clone()));
                    dev.no_save = true;
                    i += 4;
                } else {
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    dev
}

fn resolve_assets_dir() -> String {
    if let Ok(p) = std::env::var("TINY_ISLE_ASSETS") {
        return p;
    }
    if let Ok(cwd) = std::env::current_dir() {
        let cand = cwd.join("assets");
        if cand.join("models").is_dir() {
            return cand.to_string_lossy().into_owned();
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut dir = exe.parent().map(PathBuf::from).unwrap_or_default();
        for _ in 0..5 {
            let cand = dir.join("assets");
            if cand.join("models").is_dir() {
                return cand.to_string_lossy().into_owned();
            }
            if !dir.pop() {
                break;
            }
        }
    }
    "assets".to_string()
}

/// Sizes the initial window to fit the primary monitor and centers it.
/// Runs once, as soon as Bevy exposes the monitor list.
fn fit_window_to_monitor(
    profile: Res<ProfileState>,
    monitors: Query<&Monitor, With<PrimaryMonitor>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut done: Local<bool>,
) {
    if *done {
        return;
    }
    // A saved fullscreen preference is applied by `apply_window_mode`; leave the
    // window geometry untouched so borderless fullscreen can take over cleanly.
    if profile.profile.settings.fullscreen {
        *done = true;
        return;
    }
    let Ok(monitor) = monitors.single() else {
        return;
    };
    let Ok(mut window) = windows.single_mut() else {
        return;
    };
    *done = true;
    let scale = monitor.scale_factor.max(0.5) as f32;
    let logical_w = monitor.physical_width as f32 / scale;
    let logical_h = monitor.physical_height as f32 / scale;
    // Leave room for the title bar / taskbar and never exceed the 1600×900 design size.
    let fit = ((logical_w * 0.92) / 1600.0)
        .min((logical_h * 0.90) / 900.0)
        .min(1.0);
    if fit < 0.995 {
        let w = (1600.0 * fit).floor().max(800.0);
        let h = (900.0 * fit).floor().max(450.0);
        window.resolution.set(w, h);
    }
    window.position = WindowPosition::Centered(MonitorSelection::Primary);
}

/// Applies the persisted fullscreen preference whenever it changes (F11 or Settings).
/// Remembers the windowed size so leaving borderless fullscreen restores it.
fn apply_window_mode(
    profile: Res<ProfileState>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut applied: Local<Option<bool>>,
    mut windowed_size: Local<Option<(f32, f32)>>,
) {
    let want = profile.profile.settings.fullscreen;
    if *applied == Some(want) {
        return;
    }
    let Ok(mut window) = windows.single_mut() else {
        return;
    };
    let first = applied.is_none();
    if want {
        if !matches!(window.mode, WindowMode::BorderlessFullscreen(_)) {
            let size = window.resolution.size();
            if size.x >= 640.0 && size.y >= 360.0 {
                *windowed_size = Some((size.x, size.y));
            }
        }
        window.mode = WindowMode::BorderlessFullscreen(MonitorSelection::Primary);
    } else {
        window.mode = WindowMode::Windowed;
        if !first {
            if let Some((w, h)) = *windowed_size {
                window.resolution.set(w, h);
                window.position = WindowPosition::Centered(MonitorSelection::Primary);
            }
        }
    }
    *applied = Some(want);
}

fn main() {
    let dev = parse_dev_args();
    let assets_dir = resolve_assets_dir();
    let (init_w, init_h) = dev.window_size.unwrap_or((1600, 900));

    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "微缩荒岛 · Tiny Isle".into(),
                    resolution: WindowResolution::new(init_w, init_h),
                    position: WindowPosition::Centered(MonitorSelection::Primary),
                    resize_constraints: WindowResizeConstraints {
                        min_width: 800.0,
                        min_height: 450.0,
                        ..default()
                    },
                    resizable: true,
                    ..default()
                }),
                ..default()
            })
            .set(AssetPlugin {
                file_path: assets_dir,
                ..default()
            }),
    )
    .add_plugins(MaterialPlugin::<WaterMaterial>::default())
    .add_plugins(MaterialPlugin::<SkyMaterial>::default())
    .insert_resource(GameData::load())
    .insert_state(AppState::MainMenu)
    .insert_resource(dev.clone())
    .insert_resource(DevState::default())
    .init_resource::<ScreenState>()
    .init_resource::<UiQueue>()
    .init_resource::<PointerState>()
    .init_resource::<SimInbox>()
    .init_resource::<HudDirty>()
    .init_resource::<WorldRuntime>()
    .init_resource::<CurrentBiome>()
    .init_resource::<ScreenDirty>()
    .init_resource::<ModalCache>()
    .init_resource::<UpgradePrompts>()
    .init_resource::<FocusState>()
    .init_resource::<FocusInput>()
    .insert_resource(SavePaths::resolve());

    {
        let paths = app.world().resource::<SavePaths>().clone();
        app.insert_resource(ProfileState::load(&paths));
        let asset_server = app.world().resource::<AssetServer>().clone();
        app.insert_resource(GameAssets::load(&asset_server));
        if load_run_snapshot(&paths).is_some() {
            app.world_mut().resource_mut::<ScreenState>().has_snapshot = true;
        }
    }

    app.add_observer(on_activate)
        .add_systems(
            Startup,
            (setup_persistent_scene, setup_vfx_mats, setup_audio),
        )
        .add_systems(OnEnter(AppState::MainMenu), enter_main_menu)
        .add_systems(OnEnter(AppState::ChapterSelect), enter_chapter_select)
        .add_systems(OnEnter(AppState::Codex), enter_codex)
        .add_systems(OnEnter(AppState::Playing), enter_playing)
        .add_systems(
            OnExit(AppState::Playing),
            (exit_playing, cleanup_hud_system).chain(),
        )
        .configure_sets(
            Update,
            (
                GameSet::Input,
                GameSet::Sim,
                GameSet::Visual,
                GameSet::Ui,
                GameSet::Save,
            )
                .chain(),
        )
        .add_systems(
            Update,
            (
                fit_window_to_monitor,
                update_ui_scale,
                update_camera_fov,
                apply_window_mode,
            )
                .chain()
                .in_set(GameSet::Input)
                .before(dev_runner),
        )
        .add_systems(
            Update,
            (
                dev_runner,
                ui::menu_hotkeys,
                keyboard_focus,
                handle_ui_actions,
                update_pointer,
                update_camera_rig,
                gameplay_input,
            )
                .chain()
                .in_set(GameSet::Input),
        )
        .add_systems(
            Update,
            (
                tick_simulation,
                handle_sim_events,
                tick_session_timers,
                detect_run_end,
                update_tutorial_progress,
            )
                .chain()
                .in_set(GameSet::Sim),
        )
        .add_systems(
            Update,
            (
                rebuild_world_if_dirty,
                sync_buildings,
                sync_pickups,
                sync_enemies,
                sync_projectiles,
                animate_building_parts,
                sync_water_plane,
                update_gameplay_overlays,
                update_vfx,
                spin_attract_models,
                update_atmosphere,
                update_audio,
                ui::apply_graphics_quality,
            )
                .chain()
                .in_set(GameSet::Visual),
        )
        .add_systems(
            Update,
            (
                sync_screen_ui,
                sync_modal_ui,
                update_hud_dynamic,
                update_hud_fields,
                update_hud_bars,
                update_button_styles,
                update_hud_colors,
            )
                .chain()
                .in_set(GameSet::Ui),
        )
        .add_systems(
            Update,
            sync_upgrade_prompts
                .in_set(GameSet::Ui)
                .after(update_hud_dynamic)
                .before(update_button_styles),
        )
        .add_systems(Update, save_profile_system.in_set(GameSet::Save));
    app.run();
}

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum GameSet {
    Input,
    Sim,
    Visual,
    Ui,
    Save,
}
