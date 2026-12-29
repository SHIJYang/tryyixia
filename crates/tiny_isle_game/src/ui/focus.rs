//! Keyboard focus / spatial navigation for menus and modals.
//!
//! When a modal is open (or on a non-gameplay screen), one button is focused.
//! Arrow keys / WASD move spatially, Tab cycles, and Enter / Space activate the
//! focused button through the same `UiQueue` used by mouse clicks. Hovering a
//! button with the mouse also moves focus to it.

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, UiGlobalTransform};

use crate::state::{AppState, Modal, ScreenState, UiAction, UiQueue};
use crate::ui::theme::{ActionButton, ButtonPalette, FocusDefault, FocusSkip, ModalUi, ScreenUi};

#[derive(Resource, Default)]
pub struct FocusState {
    /// Currently focused button entity (if any).
    pub focused: Option<Entity>,
    /// Screen/modal scope the current focus belongs to.
    pub scope: Option<(AppState, Modal)>,
    /// Last focused action, used to restore focus when a modal is rebuilt
    /// (e.g. toggling a settings row recreates the Settings modal).
    pub last_action: Option<UiAction>,
}

/// Set by `keyboard_focus` when Enter/Space/arrow keys were consumed so
/// gameplay hotkeys do not also react on the same frame.
#[derive(Resource, Default)]
pub struct FocusInput {
    pub consumed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusDir {
    Up,
    Down,
    Left,
    Right,
    Next,
    Prev,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FocusScope {
    Modal,
    Screen,
}

/// Chooses the next item index from a set of positions in reading order.
///
/// Spatial moves prefer candidates in the pressed half-plane and score by
/// distance plus a cross-axis penalty; Next/Prev cycle with wrap-around.
#[must_use]
pub fn focus_step(
    current: Vec2,
    items: &[Vec2],
    current_idx: usize,
    dir: FocusDir,
) -> Option<usize> {
    if items.is_empty() {
        return None;
    }
    match dir {
        FocusDir::Next => Some((current_idx + 1) % items.len()),
        FocusDir::Prev => Some((current_idx + items.len() - 1) % items.len()),
        _ => {
            let mut best: Option<(f32, usize)> = None;
            for (i, p) in items.iter().enumerate() {
                if i == current_idx {
                    continue;
                }
                let dx = p.x - current.x;
                let dy = p.y - current.y;
                let score = match dir {
                    FocusDir::Right if dx > 8.0 => dx + dy.abs() * 1.6,
                    FocusDir::Left if dx < -8.0 => -dx + dy.abs() * 1.6,
                    FocusDir::Down if dy > 6.0 => dy + dx.abs() * 1.4,
                    FocusDir::Up if dy < -6.0 => -dy + dx.abs() * 1.4,
                    _ => continue,
                };
                if best.is_none_or(|(s, _)| score < s) {
                    best = Some((score, i));
                }
            }
            best.map(|(_, i)| i)
        }
    }
}

fn ancestor_in_scope(
    mut current: Entity,
    scope: FocusScope,
    parents: &Query<&ChildOf>,
    modals: &Query<(), With<ModalUi>>,
    screens: &Query<(), With<ScreenUi>>,
    visibilities: &Query<&Visibility>,
) -> bool {
    for _ in 0..64 {
        // A hidden ancestor hides the whole subtree (e.g. hidden modal pages).
        if visibilities
            .get(current)
            .is_ok_and(|v| matches!(v, Visibility::Hidden))
        {
            return false;
        }
        let hit = match scope {
            FocusScope::Modal => modals.get(current).is_ok(),
            FocusScope::Screen => screens.get(current).is_ok(),
        };
        if hit {
            return true;
        }
        let Ok(parent) = parents.get(current) else {
            return false;
        };
        current = parent.parent();
    }
    false
}

/// Spatial keyboard focus for every active menu/modal button.
#[allow(clippy::too_many_arguments)]
pub fn keyboard_focus(
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<AppState>>,
    screen: Res<ScreenState>,
    mut focus: ResMut<FocusState>,
    mut input: ResMut<FocusInput>,
    mut queue: ResMut<UiQueue>,
    buttons: Query<
        (
            Entity,
            &ActionButton,
            &UiGlobalTransform,
            &ChildOf,
            &Hovered,
            Option<&Visibility>,
            Option<&InteractionDisabled>,
            Option<&FocusDefault>,
            Option<&FocusSkip>,
        ),
        With<ButtonPalette>,
    >,
    parents: Query<&ChildOf>,
    modals: Query<(), With<ModalUi>>,
    screens: Query<(), With<ScreenUi>>,
    visibilities: Query<&Visibility>,
) {
    input.consumed = false;
    let active_state = *state.get();
    let scope = if screen.modal != Modal::None {
        Some(FocusScope::Modal)
    } else if active_state != AppState::Playing {
        Some(FocusScope::Screen)
    } else {
        None
    };
    let Some(scope) = scope else {
        focus.focused = None;
        focus.last_action = None;
        return;
    };

    let scope_key = (active_state, screen.modal.clone());
    if focus.scope.as_ref() != Some(&scope_key) {
        focus.scope = Some(scope_key);
        focus.focused = None;
        focus.last_action = None;
    }

    let mut items: Vec<(Entity, Vec2, ActionButton, bool, bool)> = Vec::new();
    for (
        entity,
        action,
        transform,
        child_of,
        hovered,
        visibility,
        disabled,
        default_focus,
        focus_skip,
    ) in &buttons
    {
        if matches!(visibility, Some(Visibility::Hidden))
            || disabled.is_some()
            || focus_skip.is_some()
        {
            continue;
        }
        if !ancestor_in_scope(
            child_of.parent(),
            scope,
            &parents,
            &modals,
            &screens,
            &visibilities,
        ) {
            continue;
        }
        items.push((
            entity,
            transform.translation,
            action.clone(),
            hovered.get(),
            default_focus.is_some(),
        ));
    }
    if items.is_empty() {
        focus.focused = None;
        return;
    }
    items.sort_by(|a, b| a.1.y.total_cmp(&b.1.y).then(a.1.x.total_cmp(&b.1.x)));

    let mut idx = focus
        .focused
        .and_then(|f| items.iter().position(|(e, _, _, _, _)| *e == f))
        .or_else(|| {
            // The modal was rebuilt: follow the same action to its new button.
            let last = focus.last_action.as_ref()?;
            items
                .iter()
                .position(|(_, _, action, _, _)| &action.0 == last)
        })
        .or_else(|| items.iter().position(|(_, _, _, _, default)| *default));
    let hovered_idx = items.iter().position(|(_, _, _, hovered, _)| *hovered);

    let direction = if keys.just_pressed(KeyCode::ArrowRight) || keys.just_pressed(KeyCode::KeyD) {
        Some(FocusDir::Right)
    } else if keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::KeyA) {
        Some(FocusDir::Left)
    } else if keys.just_pressed(KeyCode::ArrowDown) || keys.just_pressed(KeyCode::KeyS) {
        Some(FocusDir::Down)
    } else if keys.just_pressed(KeyCode::ArrowUp) || keys.just_pressed(KeyCode::KeyW) {
        Some(FocusDir::Up)
    } else if keys.just_pressed(KeyCode::Tab) {
        if keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight) {
            Some(FocusDir::Prev)
        } else {
            Some(FocusDir::Next)
        }
    } else {
        None
    };

    let mut moved = false;
    if let Some(dir) = direction {
        let positions: Vec<Vec2> = items.iter().map(|(_, p, _, _, _)| *p).collect();
        let next = match idx {
            Some(cur) => focus_step(positions[cur], &positions, cur, dir),
            None => Some(0),
        };
        if let Some(n) = next {
            idx = Some(n);
        }
        moved = true;
        input.consumed = true;
        debug!("focus {:?} -> {:?}", dir, idx.map(|i| &items[i].2.0));
    }

    let activate = keys.just_pressed(KeyCode::Enter)
        || keys.just_pressed(KeyCode::NumpadEnter)
        || keys.just_pressed(KeyCode::Space);
    if activate {
        input.consumed = true;
    }

    // Mouse hover moves focus so pointer and keyboard users share one cursor.
    if !moved {
        if let Some(h) = hovered_idx {
            idx = Some(h);
        }
    }
    let idx = idx.unwrap_or(0);
    focus.focused = Some(items[idx].0);
    focus.last_action = Some(items[idx].2.0.clone());
    if activate {
        debug!("focus activate {:?}", items[idx].2.0);
        queue.0.push(items[idx].2.0.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> Vec<Vec2> {
        vec![
            Vec2::new(100.0, 100.0),
            Vec2::new(300.0, 100.0),
            Vec2::new(100.0, 200.0),
            Vec2::new(300.0, 200.0),
        ]
    }

    #[test]
    fn spatial_focus_moves_to_nearest_button_in_direction() {
        let items = grid();
        assert_eq!(focus_step(items[0], &items, 0, FocusDir::Right), Some(1));
        assert_eq!(focus_step(items[0], &items, 0, FocusDir::Down), Some(2));
        assert_eq!(focus_step(items[3], &items, 3, FocusDir::Left), Some(2));
        assert_eq!(focus_step(items[3], &items, 3, FocusDir::Up), Some(1));
        // No candidate further right from the right column.
        assert_eq!(focus_step(items[1], &items, 1, FocusDir::Right), None);
    }

    #[test]
    fn tab_cycles_and_wraps_in_reading_order() {
        let items = grid();
        assert_eq!(focus_step(items[0], &items, 0, FocusDir::Next), Some(1));
        assert_eq!(focus_step(items[0], &items, 0, FocusDir::Prev), Some(3));
        assert_eq!(focus_step(items[3], &items, 3, FocusDir::Next), Some(0));
        assert_eq!(focus_step(Vec2::ZERO, &[], 0, FocusDir::Next), None);
    }

    use bevy::input::ButtonInput;
    use bevy::ui::InteractionDisabled;

    fn headless_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin));
        app.init_state::<AppState>();
        app.insert_resource(ScreenState::default());
        app.insert_resource(FocusState::default());
        app.insert_resource(FocusInput::default());
        app.insert_resource(UiQueue::default());
        app.insert_resource(ButtonInput::<KeyCode>::default());
        app.add_systems(Update, keyboard_focus);
        app
    }

    fn spawn_button(world: &mut World, parent: Entity, x: f32, y: f32, action: UiAction) -> Entity {
        let id = world
            .spawn((
                ActionButton(action),
                ButtonPalette(crate::ui::theme::BtnStyle::Primary),
                UiGlobalTransform::from_xy(x, y),
                Hovered::default(),
            ))
            .id();
        world.entity_mut(parent).add_child(id);
        id
    }

    #[test]
    fn keyboard_focus_traps_scope_and_activates_buttons_headless() {
        let mut app = headless_app();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Playing);
        app.update();
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Playing
        );

        let modal_root = app.world_mut().spawn(ModalUi).id();
        let screen_root = app.world_mut().spawn(ScreenUi).id();
        let resume = spawn_button(app.world_mut(), modal_root, 800.0, 420.0, UiAction::Resume);
        let help = spawn_button(
            app.world_mut(),
            modal_root,
            800.0,
            476.0,
            UiAction::OpenHelp,
        );
        let hud_button = spawn_button(
            app.world_mut(),
            screen_root,
            100.0,
            100.0,
            UiAction::OpenPause,
        );
        // Hidden and disabled modal buttons must never receive focus.
        let hidden = app.world_mut().spawn(Visibility::Hidden).id();
        let hidden_btn = app
            .world_mut()
            .spawn((
                ActionButton(UiAction::Quit),
                ButtonPalette(crate::ui::theme::BtnStyle::Primary),
                UiGlobalTransform::from_xy(800.0, 500.0),
                Hovered::default(),
            ))
            .id();
        app.world_mut().entity_mut(hidden).add_child(hidden_btn);
        app.world_mut().entity_mut(modal_root).add_child(hidden);
        let disabled_btn = app
            .world_mut()
            .spawn((
                ActionButton(UiAction::Quit),
                ButtonPalette(crate::ui::theme::BtnStyle::Primary),
                UiGlobalTransform::from_xy(800.0, 540.0),
                Hovered::default(),
                InteractionDisabled,
            ))
            .id();
        app.world_mut()
            .entity_mut(modal_root)
            .add_child(disabled_btn);

        app.world_mut().resource_mut::<ScreenState>().modal = Modal::Pause;
        app.update();
        // Scope changed: default focus is the first modal button (Resume).
        assert_eq!(app.world().resource::<FocusState>().focused, Some(resume));

        // ArrowDown moves to Help and stays inside the modal (not the HUD button).
        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.clear();
            keys.press(KeyCode::ArrowDown);
        }
        app.update();
        assert_eq!(app.world().resource::<FocusState>().focused, Some(help));
        assert!(app.world().resource::<FocusInput>().consumed);

        // ArrowDown past the last button keeps focus trapped (no wrap to HUD).
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ArrowDown);
        app.update();
        assert_eq!(app.world().resource::<FocusState>().focused, Some(help));

        // Tab wraps back to Resume; Enter pushes its action to the UI queue.
        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.clear();
            keys.press(KeyCode::Tab);
        }
        app.update();
        assert_eq!(app.world().resource::<FocusState>().focused, Some(resume));
        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.clear();
            keys.press(KeyCode::Enter);
        }
        app.update();
        assert_eq!(app.world().resource::<UiQueue>().0, vec![UiAction::Resume]);

        // Closing the modal clears focus; non-gameplay screens focus their own buttons.
        {
            let mut screen = app.world_mut().resource_mut::<ScreenState>();
            screen.modal = Modal::None;
        }
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::MainMenu);
        app.update();
        // On a non-gameplay screen without a modal, screen-level buttons are focusable.
        assert_eq!(
            app.world().resource::<FocusState>().focused,
            Some(hud_button)
        );
    }

    #[test]
    fn focus_follows_action_when_modal_rebuilds() {
        let mut app = headless_app();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Playing);
        app.update();
        app.world_mut().resource_mut::<ScreenState>().modal = Modal::Settings { from_pause: true };
        let root = app.world_mut().spawn(ModalUi).id();
        let _scale = spawn_button(app.world_mut(), root, 800.0, 420.0, UiAction::CycleUiScale);
        let _done = spawn_button(app.world_mut(), root, 800.0, 476.0, UiAction::CloseModal);
        app.update();
        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.clear();
            keys.press(KeyCode::ArrowDown);
        }
        app.update();
        let focused_before = app
            .world()
            .resource::<FocusState>()
            .focused
            .expect("focus on Done button");
        assert_eq!(
            app.world()
                .entity(focused_before)
                .get::<ActionButton>()
                .map(|a| &a.0),
            Some(&UiAction::CloseModal)
        );
        // Rebuild the Settings modal (a setting toggle recreates it): the new
        // Done button should inherit focus via the retained action.
        app.world_mut().entity_mut(root).despawn();
        let root2 = app.world_mut().spawn(ModalUi).id();
        spawn_button(app.world_mut(), root2, 800.0, 420.0, UiAction::CycleUiScale);
        let done2 = spawn_button(app.world_mut(), root2, 800.0, 476.0, UiAction::CloseModal);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
        app.update();
        assert_eq!(app.world().resource::<FocusState>().focused, Some(done2));
    }
}
