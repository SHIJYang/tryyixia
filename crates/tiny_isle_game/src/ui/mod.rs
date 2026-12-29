//! UI plugin: widgets, screen builders, modal cache and button styling.

pub mod hud;
pub mod menus;
pub mod prompts;
pub mod theme;

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed, UiScale};
use bevy::ui_widgets::Activate;
use bevy::window::PrimaryWindow;

use crate::assets::GameAssets;
use crate::data::GameData;
use crate::save_io::ProfileState;
use crate::state::GameSession;
use crate::state::{AppState, Modal, ScreenState, UiAction, UiQueue};
use theme::*;

/// Reference resolution the HUD and menus are authored for.
pub const UI_REF_WIDTH: f32 = 1600.0;
pub const UI_REF_HEIGHT: f32 = 900.0;
/// Narrowest UI layout width before scaling kicks in on 4:3 / tall windows.
/// The HUD columns need ~1360 logical pixels; height drives the scale first
/// so narrower windows keep text larger than a pure 1600-wide fit would allow.
pub const UI_MIN_LOGICAL_WIDTH: f32 = 1360.0;

/// Adapts the whole UI to the live window size.
///
/// All screens are laid out in the 1600×900 design space with edge/centre
/// anchors. Scaling that space by `min(width / 1600, height / 900)` keeps
/// every panel proportional on smaller/larger windows, while the anchors let
/// extra width or height on non-16:9 screens turn into breathing room rather
/// than clipping. `upgrade_badges` divides camera viewport coordinates by the
/// same scale so world-space pins stay glued to buildings.
pub fn update_ui_scale(
    windows: Query<&Window, With<PrimaryWindow>>,
    mut ui_scale: ResMut<UiScale>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let w = window.resolution.width().max(1.0);
    let h = window.resolution.height().max(1.0);
    let target = fit_ui_scale(w, h);
    if (ui_scale.0 - target).abs() > 0.0005 {
        ui_scale.0 = target;
    }
}

/// Pure UI scale calculation for a window of logical size `width × height`.
///
/// Height drives the scale at 16:9 and wider (wider windows reveal more of the
/// diorama rather than oversized UI); narrower windows stop shrinking once
/// the HUD columns would need less than `UI_MIN_LOGICAL_WIDTH` and scale with
/// the remaining width instead.
#[must_use]
pub fn fit_ui_scale(width: f32, height: f32) -> f32 {
    let w = width.max(1.0);
    let h = height.max(1.0);
    let fit_reference = (w / UI_REF_WIDTH).min(h / UI_REF_HEIGHT);
    let height_first = (w / UI_MIN_LOGICAL_WIDTH).min(h / UI_REF_HEIGHT);
    fit_reference.max(height_first).clamp(0.35, 1.75)
}

/// Forces the active menu screen (MainMenu / ChapterSelect / Codex) to rebuild.
#[derive(Resource, Default)]
pub struct ScreenDirty(pub bool);

/// Tracks the modal key already built in the UI.
#[derive(Resource, Default)]
pub struct ModalCache {
    pub key: String,
}

/// Global observer for all headless buttons carrying an `ActionButton`.
pub fn on_activate(
    trigger: On<Activate>,
    buttons: Query<&ActionButton>,
    mut queue: ResMut<UiQueue>,
) {
    let entity = trigger.event().entity;
    if let Ok(btn) = buttons.get(entity) {
        queue.0.push(btn.0.clone());
    }
}

/// Applies hover / press / disabled styling to every action button.
pub fn update_button_styles(
    mut buttons: Query<
        (
            &Hovered,
            Has<Pressed>,
            Has<InteractionDisabled>,
            &ButtonPalette,
            &mut BackgroundColor,
            &mut BorderColor,
        ),
        With<ActionButton>,
    >,
) {
    for (hovered, pressed, disabled, palette, mut bg, mut border) in &mut buttons {
        let c = palette.0.colors();
        let (bg_col, border_col) = if disabled {
            (
                Color::srgba(0.10, 0.12, 0.14, 0.7),
                Color::srgba(0.4, 0.45, 0.48, 0.35),
            )
        } else if pressed {
            (c.pressed, c.hover_border)
        } else if hovered.get() {
            (c.hover, c.hover_border)
        } else {
            (c.normal, c.border)
        };
        bg.0 = bg_col;
        border.set_all(border_col);
    }
}

/// Rebuilds main menu / chapter select / codex screens when dirty.
#[allow(clippy::too_many_arguments)]
pub fn sync_screen_ui(
    mut commands: Commands,
    state: Res<State<AppState>>,
    mut dirty: ResMut<ScreenDirty>,
    screen: Res<ScreenState>,
    profile: Res<ProfileState>,
    data: Res<GameData>,
    assets: Res<GameAssets>,
    existing: Query<Entity, With<ScreenUi>>,
) {
    if !dirty.0 {
        return;
    }
    dirty.0 = false;
    info!(
        "sync_screen_ui state={:?} existing={}",
        state.get(),
        existing.iter().count()
    );
    for e in &existing {
        commands.entity(e).despawn();
    }
    match state.get() {
        AppState::MainMenu => menus::spawn_main_menu(&mut commands, &assets, &screen, &profile),
        AppState::ChapterSelect => {
            menus::spawn_chapter_select(&mut commands, &assets, &data, &screen, &profile)
        }
        AppState::Codex => menus::spawn_codex(&mut commands, &assets, &data, &screen, &profile),
        AppState::Playing => {}
    }
}

/// Builds or tears down the modal overlay whenever its key changes.
#[allow(clippy::too_many_arguments)]
pub fn sync_modal_ui(
    mut commands: Commands,
    state: Res<State<AppState>>,
    screen: Res<ScreenState>,
    profile: Res<ProfileState>,
    data: Res<GameData>,
    assets: Res<GameAssets>,
    session: Option<Res<GameSession>>,
    mut cache: ResMut<ModalCache>,
    existing: Query<Entity, With<ModalUi>>,
) {
    let s = &profile.profile.settings;
    let mut key = format!(
        "{:?}|{:.2}|{:.2}|{:.2}|{}|{}|{}|{}",
        screen.modal,
        s.master_volume,
        s.music_volume,
        s.sfx_volume,
        s.quality,
        s.camera_shake,
        s.tutorial_hints,
        s.fullscreen
    );
    if screen.modal == Modal::Boon {
        if let Some(sess) = session.as_deref() {
            key.push_str(&format!("|boon{:?}", sess.sim.boon_offers));
        }
    }
    if screen.modal == Modal::Result {
        if let Some(res) = &screen.last_result {
            key.push_str(&format!(
                "|res{:?}{}{}{:.2}",
                res.outcome, res.chapter_idx, res.wave, res.core_fraction
            ));
        }
    }
    if *state.get() != AppState::Playing && !matches!(screen.modal, Modal::Settings { .. }) {
        // Settings from the main menu is still allowed; other modals only during play.
        if screen.modal != Modal::Help {
            key = format!("{:?}|{:?}", state.get(), screen.modal);
        }
    }
    if cache.key == key {
        return;
    }
    cache.key = key;
    for e in &existing {
        commands.entity(e).despawn();
    }
    match screen.modal {
        Modal::None => {}
        _ => menus::spawn_modal(
            &mut commands,
            &assets,
            &data,
            &screen,
            &profile,
            session.as_deref(),
        ),
    }
}

/// Handles Escape in menu screens (close settings or return to main menu).
#[allow(clippy::too_many_arguments)]
pub fn menu_hotkeys(
    state: Res<State<AppState>>,
    keys: Res<ButtonInput<KeyCode>>,
    screen: Res<ScreenState>,
    mut queue: ResMut<UiQueue>,
) {
    if keys.just_pressed(KeyCode::F11) {
        queue.0.push(UiAction::ToggleFullscreen);
    }
    if !keys.just_pressed(KeyCode::Escape) {
        return;
    }
    match *state.get() {
        AppState::MainMenu => {
            if matches!(screen.modal, Modal::Settings { .. } | Modal::Help) {
                queue.0.push(UiAction::CloseModal);
            }
        }
        AppState::ChapterSelect | AppState::Codex => {
            if matches!(screen.modal, Modal::Settings { .. } | Modal::Help) {
                queue.0.push(UiAction::CloseModal);
            } else {
                queue.0.push(UiAction::BackToMenu);
            }
        }
        AppState::Playing => {}
    }
}

/// Applies the graphics preset to bloom and shadow settings.
pub fn apply_graphics_quality(
    profile: Res<ProfileState>,
    mut camera: Query<&mut bevy::post_process::bloom::Bloom>,
    mut lights: Query<&mut DirectionalLight>,
) {
    if !profile.is_changed() {
        return;
    }
    let q = profile.profile.settings.quality.as_str();
    if let Ok(mut bloom) = camera.single_mut() {
        bloom.intensity = match q {
            "low" => 0.08,
            "balanced" => 0.18,
            _ => 0.28,
        };
    }
    let shadows = q != "low";
    for mut light in &mut lights {
        light.shadow_maps_enabled = shadows;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_scale_adapts_to_common_window_sizes() {
        assert!((fit_ui_scale(1600.0, 900.0) - 1.0).abs() < 1e-4);
        assert!((fit_ui_scale(1920.0, 1080.0) - 1.2).abs() < 1e-4);
        assert!((fit_ui_scale(1280.0, 720.0) - 0.8).abs() < 1e-4);
        // 4:3 windows use the width guard (1360 logical px) instead of 1600.
        let square = fit_ui_scale(1024.0, 768.0);
        assert!((square - 1024.0 / 1360.0).abs() < 1e-4);
        // 16:9 tiny window scales with height; very large / tiny values clamp.
        assert!((fit_ui_scale(800.0, 450.0) - 0.5).abs() < 1e-4);
        assert!((fit_ui_scale(3840.0, 2160.0) - 1.75).abs() < 1e-4);
        assert!((fit_ui_scale(320.0, 200.0) - 0.35).abs() < 1e-4);
    }
}
