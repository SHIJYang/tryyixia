//! UI plugin: widgets, screen builders, modal cache and button styling.

pub mod focus;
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
use crate::ui::hud::{BuildCard, CallTideButton, HornButton, SpeedButton};
use theme::*;
use tiny_isle_core::{BoonId, Outcome, TidePhase};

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
    profile: Res<ProfileState>,
    mut ui_scale: ResMut<UiScale>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let target = fit_ui_scale_with_pref(
        window.resolution.width(),
        window.resolution.height(),
        profile.profile.settings.ui_scale,
    );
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
///
/// Uses a typed snapshot instead of formatting a string every frame, so a
/// steady modal costs a handful of field comparisons and zero allocations.
#[derive(Resource, Default)]
pub struct ModalCache {
    key: Option<ModalKey>,
}

impl ModalCache {
    /// Forces the next `sync_modal_ui` pass to rebuild the modal overlay.
    pub fn invalidate(&mut self) {
        self.key = None;
    }
}

#[derive(Clone, Debug, PartialEq)]
struct ResultKey {
    outcome: Outcome,
    chapter_idx: usize,
    wave: u32,
    core_fraction: f32,
}

#[derive(Clone, Debug, PartialEq)]
struct ModalKey {
    state: AppState,
    modal: Modal,
    master_volume: f32,
    music_volume: f32,
    sfx_volume: f32,
    quality: u8,
    camera_shake: bool,
    tutorial_hints: bool,
    fullscreen: bool,
    ui_scale: f32,
    reduce_flash: bool,
    boon_offers: Option<Vec<BoonId>>,
    result: Option<ResultKey>,
}

fn quality_code(quality: &str) -> u8 {
    match quality {
        "low" => 0,
        "balanced" => 1,
        "high" => 2,
        _ => 3,
    }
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

// Warm near-white border + hover fill marks the keyboard-focused button.
const FOCUS_BORDER: Color = Color::srgb(1.0, 0.96, 0.80);
const CARD_SELECTED_BG: Color = Color::srgba(0.15, 0.33, 0.31, 0.98);
const SPEED_SELECTED_BG: Color = Color::srgba(0.16, 0.42, 0.40, 0.95);

/// Pure button colour selection shared by the styling system and unit tests.
///
/// Precedence: disabled → selected build card / active speed → pressed →
/// keyboard focus → hover → idle. Selected buttons keep their gold border even
/// while hovered or pressed.
#[must_use]
pub fn button_colors(
    palette: BtnStyle,
    disabled: bool,
    selected_bg: Option<Color>,
    pressed: bool,
    focused: bool,
    hovered: bool,
) -> (Color, Color) {
    let c = palette.colors();
    if disabled {
        return (
            Color::srgba(0.10, 0.12, 0.14, 0.7),
            Color::srgba(0.4, 0.45, 0.48, 0.35),
        );
    }
    if let Some(bg) = selected_bg {
        return (bg, C_GOLD);
    }
    if pressed {
        return (
            c.pressed,
            if focused {
                FOCUS_BORDER
            } else {
                c.hover_border
            },
        );
    }
    if focused {
        return (c.hover, FOCUS_BORDER);
    }
    if hovered {
        return (c.hover, c.hover_border);
    }
    (c.normal, c.border)
}

/// Applies disabled / selected / hover / press / focus styling to every action button.
///
/// Selected build cards and speed buttons are resolved here in one pass (rather
/// than being overridden by a later system) and every write is change-gated.
pub fn update_button_styles(
    session: Option<Res<GameSession>>,
    mut buttons: Query<
        (
            Entity,
            &Hovered,
            Has<Pressed>,
            Has<InteractionDisabled>,
            &ButtonPalette,
            Option<&BuildCard>,
            Option<&SpeedButton>,
            Option<&HornButton>,
            Option<&CallTideButton>,
            &mut BackgroundColor,
            &mut BorderColor,
        ),
        With<ActionButton>,
    >,
    focus: Res<crate::ui::focus::FocusState>,
) {
    for (
        entity,
        hovered,
        pressed,
        disabled,
        palette,
        card,
        speed_btn,
        horn_btn,
        tide_btn,
        mut bg,
        mut border,
    ) in &mut buttons
    {
        let ability_unavailable = session.as_deref().is_some_and(|sess| {
            if horn_btn.is_some() {
                sess.sim.check_horn().is_err()
            } else if tide_btn.is_some() {
                sess.sim.phase != TidePhase::Low
                    || sess.sim.awaiting_boon
                    || sess.sim.outcome.is_some()
            } else {
                false
            }
        });
        let selected_bg = session.as_deref().and_then(|sess| {
            if let Some(card) = card {
                (sess.build_mode == Some(card.kind)).then_some(CARD_SELECTED_BG)
            } else if let Some(sp) = speed_btn {
                ((sess.speed - sp.speed).abs() < 0.01).then_some(SPEED_SELECTED_BG)
            } else {
                None
            }
        });
        let (bg_col, border_col) = button_colors(
            palette.0,
            disabled || ability_unavailable,
            selected_bg,
            pressed,
            focus.focused == Some(entity),
            hovered.get(),
        );
        if bg.0 != bg_col {
            bg.0 = bg_col;
        }
        if border.top != border_col {
            border.set_all(border_col);
        }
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
    let key = ModalKey {
        state: *state.get(),
        modal: screen.modal.clone(),
        master_volume: s.master_volume,
        music_volume: s.music_volume,
        sfx_volume: s.sfx_volume,
        quality: quality_code(&s.quality),
        camera_shake: s.camera_shake,
        tutorial_hints: s.tutorial_hints,
        fullscreen: s.fullscreen,
        ui_scale: s.ui_scale,
        reduce_flash: s.reduce_flash,
        boon_offers: if screen.modal == Modal::Boon {
            session.as_deref().map(|sess| sess.sim.boon_offers.clone())
        } else {
            None
        },
        result: if screen.modal == Modal::Result {
            screen.last_result.as_ref().map(|res| ResultKey {
                outcome: res.outcome,
                chapter_idx: res.chapter_idx,
                wave: res.wave,
                core_fraction: res.core_fraction,
            })
        } else {
            None
        },
    };
    if cache.key.as_ref() == Some(&key) {
        return;
    }
    cache.key = Some(key);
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
            if matches!(screen.modal, Modal::Settings { .. } | Modal::Help { .. }) {
                queue.0.push(UiAction::CloseModal);
            }
        }
        AppState::ChapterSelect | AppState::Codex => {
            if matches!(screen.modal, Modal::Settings { .. } | Modal::Help { .. }) {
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

/// Applies the player's UI-size preference on top of the fit scale.
///
/// Enlarging the UI shrinks the logical layout viewport, so the preference is
/// capped by the free room available: the 1600x900 HUD needs about 1230x692
/// logical pixels before panels would collide. This lets the 130% option work
/// at 16:9 while gracefully falling back on 4:3 / small windows.
#[must_use]
pub fn fit_ui_scale_with_pref(width: f32, height: f32, pref: f32) -> f32 {
    let w = width.max(1.0);
    let h = height.max(1.0);
    let base = fit_ui_scale(w, h);
    let wanted = if pref.is_finite() {
        pref.clamp(1.0, 1.5)
    } else {
        1.0
    };
    let logical_w = w / base.max(0.001);
    let logical_h = h / base.max(0.001);
    let room = (logical_w / 1230.0).min(logical_h / 692.0);
    let effective = wanted.min(room).max(1.0);
    (base * effective).clamp(0.35, 2.25)
}

/// Human-readable label for the UI size preference.
#[must_use]
pub fn ui_scale_label(pref: f32) -> &'static str {
    if pref < 1.07 {
        "紧凑"
    } else if pref < 1.22 {
        "标准 115%"
    } else {
        "大 130%"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_scale_preferences_respect_layout_room() {
        // 16:9 has just enough room for the 130% option.
        assert!((fit_ui_scale_with_pref(1600.0, 900.0, 1.0) - 1.0).abs() < 1e-4);
        assert!((fit_ui_scale_with_pref(1600.0, 900.0, 1.15) - 1.15).abs() < 1e-4);
        assert!((fit_ui_scale_with_pref(1600.0, 900.0, 1.30) - 1.30).abs() < 1e-4);
        // 4:3 at 1024x768 must not blow past the logical-width guard.
        let small = fit_ui_scale_with_pref(1024.0, 768.0, 1.30);
        assert!(small > fit_ui_scale(1024.0, 768.0));
        assert!(1024.0 / small >= 1228.0, "logical width {}", 1024.0 / small);
        // Fullscreen 1080p scales normally.
        let full = fit_ui_scale_with_pref(1920.0, 1080.0, 1.30);
        assert!((full - 1.2 * 1.30).abs() < 1e-3);
        assert_eq!(ui_scale_label(1.0), "紧凑");
        assert_eq!(ui_scale_label(1.15), "标准 115%");
        assert_eq!(ui_scale_label(1.30), "大 130%");
    }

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

    #[test]
    fn button_colors_prefer_disabled_and_selected_states() {
        let palette = BtnStyle::BuildCard;
        let base = palette.colors();
        // Idle / hover / focus precedence.
        let (bg, border) = button_colors(palette, false, None, false, false, false);
        assert_eq!((bg, border), (base.normal, base.border));
        let (bg, border) = button_colors(palette, false, None, false, false, true);
        assert_eq!((bg, border), (base.hover, base.hover_border));
        let (bg, border) = button_colors(palette, false, None, true, false, false);
        assert_eq!((bg, border), (base.pressed, base.hover_border));
        let (bg, border) = button_colors(palette, false, None, false, true, false);
        assert_eq!((bg, border), (base.hover, FOCUS_BORDER));
        // Selected build card / active speed wins over hover and pressed.
        let (bg, border) = button_colors(palette, false, Some(CARD_SELECTED_BG), true, false, true);
        assert_eq!((bg, border), (CARD_SELECTED_BG, C_GOLD));
        let (bg, border) =
            button_colors(palette, false, Some(SPEED_SELECTED_BG), false, false, true);
        assert_eq!((bg, border), (SPEED_SELECTED_BG, C_GOLD));
        // Disabled beats everything.
        let (bg, _) = button_colors(palette, true, Some(CARD_SELECTED_BG), true, true, true);
        assert_eq!(bg, Color::srgba(0.10, 0.12, 0.14, 0.7));
    }

    #[test]
    fn modal_key_distinguishes_settings_and_payload_fields() {
        let base = ModalKey {
            state: AppState::Playing,
            modal: Modal::Settings { from_pause: true },
            master_volume: 0.8,
            music_volume: 0.55,
            sfx_volume: 0.8,
            quality: quality_code("high"),
            camera_shake: true,
            tutorial_hints: true,
            fullscreen: false,
            ui_scale: 1.0,
            reduce_flash: false,
            boon_offers: None,
            result: None,
        };
        assert_eq!(base.clone(), base);
        assert_eq!(quality_code("high"), 2);
        let mut changed = base.clone();
        changed.ui_scale = 1.15;
        assert_ne!(base, changed);
        let mut changed = base.clone();
        changed.reduce_flash = true;
        assert_ne!(base, changed);
        let mut changed = base.clone();
        changed.modal = Modal::Help { from_pause: true };
        assert_ne!(base, changed);
        let mut changed = base.clone();
        changed.boon_offers = Some(vec![BoonId::PearlGain]);
        assert_ne!(base, changed);
        let mut changed = base.clone();
        changed.result = Some(ResultKey {
            outcome: Outcome::Victory,
            chapter_idx: 0,
            wave: 8,
            core_fraction: 0.8,
        });
        assert_ne!(base, changed);
    }
}
