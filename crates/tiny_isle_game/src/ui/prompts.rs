//! Floating "upgrade now" badges projected above every affordable building.
//!
//! When a building is below max level and the player can pay for its next
//! upgrade, a compact golden `↑` pill appears above its roof. Hovering the
//! building / badge or selecting the building expands it into
//! `↑ 升级 Lv.N · X木 Y珠`; clicking the badge upgrades immediately without
//! having to select the building first.

use std::collections::{HashMap, HashSet};

use bevy::ecs::system::SystemParam;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{UiScale, UiTransform};
use bevy::ui_widgets::Button as WidgetButton;

use tiny_isle_core::BuildingKind;

use crate::assets::GameAssets;
use crate::audio::play_sfx;
use crate::save_io::ProfileState;
use crate::state::{AppState, GameSession, Modal, PointerState, ScreenState, UiAction};
use crate::ui::hud::HudRuntime;
use crate::ui::theme::{ActionButton, BtnStyle, ButtonPalette, C_ON_GOLD, spawn_text};
use crate::world::{MainCamera, UiBlocker};

/// Approximate roof height above the building base, used as the badge anchor.
fn badge_top_height(kind: BuildingKind) -> f32 {
    match kind {
        BuildingKind::Shed => 0.86,
        BuildingKind::TideMill => 1.32,
        BuildingKind::Harpoon => 0.72,
        BuildingKind::Mortar => 0.76,
        BuildingKind::Warden => 1.50,
    }
}

/// Rough rendered width of a single-line pill label in logical pixels.
fn pill_width(label: &str, font: f32) -> f32 {
    let mut w = 0.0;
    for ch in label.chars() {
        w += if ch == '↑' {
            font * 0.95
        } else if ch.is_ascii() {
            font * 0.58
        } else {
            font
        };
    }
    (w + 24.0).clamp(30.0, 220.0)
}

/// Ease-out-back curve for the badge pop-in animation.
fn ease_out_back(t: f32) -> f32 {
    let c1 = 1.701_58_f32;
    let c3 = c1 + 1.0;
    let u = t - 1.0;
    1.0 + c3 * u * u * u + c1 * u * u
}

struct PromptEntry {
    root: Entity,
    label: Entity,
    label_text: String,
    expanded: bool,
    width: f32,
    height: f32,
    spawn_t: f32,
    visible: bool,
}

/// All live badges, keyed by simulation building id.
#[derive(Resource, Default)]
pub struct UpgradePrompts {
    layer: Option<Entity>,
    entries: HashMap<u32, PromptEntry>,
}

struct BadgeInfo {
    id: u32,
    label: String,
    width: f32,
    height: f32,
    expanded: bool,
    anchor: Option<Vec2>,
}

#[derive(Clone, Copy)]
struct Rect {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

impl Rect {
    fn overlaps(self, other: Self) -> bool {
        self.left < other.right + 4.0
            && self.right + 4.0 > other.left
            && self.top < other.bottom + 3.0
            && self.bottom + 3.0 > other.top
    }
}

/// Grouped UI queries so the system stays below Bevy's parameter limit.
#[derive(SystemParam)]
pub struct PromptUiQueries<'w, 's> {
    nodes: Query<'w, 's, &'static mut Node>,
    texts: Query<'w, 's, &'static mut Text>,
    fonts: Query<'w, 's, &'static mut TextFont>,
    visuals: Query<'w, 's, &'static mut Visibility>,
    transforms: Query<'w, 's, &'static mut UiTransform>,
    hovered: Query<'w, 's, &'static Hovered>,
}

/// Spawns, moves, animates and cleans up floating upgrade badges.
#[allow(clippy::too_many_arguments)]
pub fn sync_upgrade_prompts(
    mut commands: Commands,
    time: Res<Time>,
    state: Res<State<AppState>>,
    session: Option<Res<GameSession>>,
    screen: Res<ScreenState>,
    pointer: Res<PointerState>,
    assets: Res<GameAssets>,
    profile: Res<ProfileState>,
    runtime: Option<Res<HudRuntime>>,
    camera: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    ui_scale: Res<UiScale>,
    mut prompts: ResMut<UpgradePrompts>,
    mut ui: PromptUiQueries,
) {
    if *state.get() != AppState::Playing {
        return;
    }
    let (Some(session), Some(rt)) = (session.as_deref(), runtime.as_deref()) else {
        return;
    };
    let layer = rt.prompt_layer;
    if prompts.layer != Some(layer) {
        prompts.layer = Some(layer);
        prompts.entries.clear();
    }

    // Autoplay drives the simulation directly and does not need prompts.
    if session.autoplay.is_some() {
        for (_, entry) in prompts.entries.drain() {
            commands.entity(entry.root).despawn();
        }
        return;
    }

    let Ok((cam, cam_gt)) = camera.single() else {
        return;
    };
    let Some(logical_viewport) = cam.logical_viewport_size() else {
        return;
    };
    // Badge coordinates live in Bevy UI units; when the window is resized,
    // `update_ui_scale` rescales the UI so divide the camera's logical pixels
    // by the active UI scale before positioning absolute nodes.
    let window_scale = ui_scale.0.max(0.25);
    let vsize = logical_viewport / window_scale;
    let now = time.elapsed_secs();
    let sim = &session.sim;
    let hide_all = screen.modal != Modal::None
        || session.build_mode.is_some()
        || sim.outcome.is_some()
        || sim.awaiting_boon;

    // 1. Collect every building that can be upgraded right now.
    let mut infos: Vec<BadgeInfo> = Vec::new();
    for b in &sim.buildings {
        let Ok(cost) = sim.check_upgrade(b.id) else {
            continue;
        };
        let Some(tile) = sim.map.tile(b.tile) else {
            continue;
        };
        let world = Vec3::new(
            tile.pos.x,
            tile.elevation + f32::from(b.raises) * 0.26 + badge_top_height(b.kind),
            tile.pos.z,
        );
        let anchor = cam
            .world_to_viewport(cam_gt, world)
            .ok()
            .map(|p| p / window_scale);
        let badge_hovered = prompts.entries.get(&b.id).is_some_and(|entry| {
            ui.hovered
                .get(entry.root)
                .map(|h| h.get())
                .unwrap_or_default()
        });
        let expanded = session.selected_building == Some(b.id)
            || pointer.hovered_tile == Some(tile.hex)
            || badge_hovered;
        let label = if expanded {
            format!(
                "↑ 升级 Lv.{} · {:.0}木 {:.0}珠",
                b.level + 1,
                cost.wood.round(),
                cost.pearls.round()
            )
        } else {
            "↑".to_string()
        };
        let height = if expanded { 28.0 } else { 26.0 };
        let width = if expanded {
            pill_width(&label, 13.0)
        } else {
            30.0
        };
        infos.push(BadgeInfo {
            id: b.id,
            label,
            width,
            height,
            expanded,
            anchor,
        });
    }

    // 2. Drop badges for buildings that were sold, maxed, or became unaffordable.
    let active: HashSet<u32> = infos.iter().map(|i| i.id).collect();
    let stale: Vec<u32> = prompts
        .entries
        .keys()
        .filter(|id| !active.contains(id))
        .copied()
        .collect();
    for id in stale {
        if let Some(entry) = prompts.entries.remove(&id) {
            commands.entity(entry.root).despawn();
        }
    }

    // 3. Resolve screen anchors and nudge overlapping pills downwards.
    let mut positioned: Vec<(u32, Vec2, f32, f32)> = infos
        .iter()
        .filter_map(|info| {
            let p = info.anchor?;
            let on_screen = p.x > -info.width * 0.5
                && p.x < vsize.x + info.width * 0.5
                && p.y > -12.0
                && p.y < vsize.y + 30.0;
            on_screen.then_some((info.id, p, info.width, info.height))
        })
        .collect();
    positioned.sort_by(|a, b| a.1.y.total_cmp(&b.1.y).then(a.1.x.total_cmp(&b.1.x)));
    let mut placed: Vec<Rect> = Vec::new();
    let mut screen_pos: HashMap<u32, Vec2> = HashMap::new();
    for (id, mut p, w, h) in positioned {
        p.x =
            p.x.clamp(w * 0.5 + 6.0, (vsize.x - w * 0.5 - 6.0).max(w * 0.5 + 6.0));
        let mut guard = 0;
        loop {
            let left = p.x - w * 0.5;
            let top = p.y - h;
            let rect = Rect {
                left,
                top,
                right: left + w,
                bottom: top + h,
            };
            if guard >= 8 || !placed.iter().any(|r| rect.overlaps(*r)) {
                placed.push(rect);
                break;
            }
            p.y += h + 4.0;
            guard += 1;
        }
        if p.y <= vsize.y - 4.0 {
            screen_pos.insert(id, p);
        }
    }

    // 4. Spawn newly affordable badges.
    let colors = BtnStyle::UpgradeBadge.colors();
    let mut ping = false;
    for info in &infos {
        if prompts.entries.contains_key(&info.id) {
            continue;
        }
        let pos = screen_pos.get(&info.id).copied();
        let (left, top, visibility) = match pos {
            Some(p) => (
                p.x - info.width * 0.5,
                p.y - info.height,
                Visibility::Visible,
            ),
            None => (0.0, 0.0, Visibility::Hidden),
        };
        let root = commands
            .spawn((
                WidgetButton,
                Hovered::default(),
                ActionButton(UiAction::UpgradeBuilding(info.id)),
                ButtonPalette(BtnStyle::UpgradeBadge),
                UiBlocker,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(left),
                    top: px(top),
                    width: px(info.width),
                    height: px(info.height),
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(info.height * 0.5)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    padding: UiRect::horizontal(px(6)),
                    overflow: Overflow::clip(),
                    flex_shrink: 0.0,
                    ..default()
                },
                BackgroundColor(colors.normal),
                BorderColor::all(colors.border),
                UiTransform::from_scale(Vec2::splat(0.6)),
                visibility,
            ))
            .id();
        commands.entity(layer).add_child(root);
        let label = spawn_text(
            &mut commands,
            root,
            &assets,
            info.label.clone(),
            if info.expanded { 13.0 } else { 15.5 },
            C_ON_GOLD,
            false,
        );
        prompts.entries.insert(
            info.id,
            PromptEntry {
                root,
                label,
                label_text: info.label.clone(),
                expanded: info.expanded,
                width: info.width,
                height: info.height,
                spawn_t: now,
                visible: pos.is_some(),
            },
        );
        ping = true;
    }
    if ping {
        // Soft "ready" chime, rate-limited to at most once per frame.
        play_sfx(&mut commands, &assets, &profile, "collect_pearl", 0.20);
    }

    // 5. Update existing badges (position, size, label, visibility, pop animation).
    for info in &infos {
        let Some(entry) = prompts.entries.get_mut(&info.id) else {
            continue;
        };
        let pos = screen_pos.get(&info.id).copied();
        let visible_now = pos.is_some() && !hide_all;

        // Width may change when the pill expands/collapses; recompute the anchor.
        if (entry.width - info.width).abs() > 0.01 || (entry.height - info.height).abs() > 0.01 {
            entry.width = info.width;
            entry.height = info.height;
        }
        if let Some(p) = pos {
            let left = p.x - entry.width * 0.5;
            let top = p.y - entry.height;
            if let Ok(mut node) = ui.nodes.get_mut(entry.root) {
                node.left = px(left);
                node.top = px(top);
                node.width = px(entry.width);
                node.height = px(entry.height);
                node.border_radius = BorderRadius::all(px(entry.height * 0.5));
            }
        }
        if entry.visible != visible_now {
            entry.visible = visible_now;
            if let Ok(mut vis) = ui.visuals.get_mut(entry.root) {
                *vis = if visible_now {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                };
            }
        }
        if entry.expanded != info.expanded || entry.label_text != info.label {
            entry.expanded = info.expanded;
            entry.label_text.clone_from(&info.label);
            if let Ok(mut text) = ui.texts.get_mut(entry.label) {
                text.0 = info.label.clone();
            }
            if let Ok(mut font) = ui.fonts.get_mut(entry.label) {
                font.font_size = FontSize::Px(if info.expanded { 13.0 } else { 15.5 });
            }
        }
        let t = ((now - entry.spawn_t) / 0.22).clamp(0.0, 1.0);
        let pop = ease_out_back(t);
        let hover_boost = if info.expanded { 1.04 } else { 1.0 };
        if let Ok(mut tf) = ui.transforms.get_mut(entry.root) {
            tf.scale = Vec2::splat((pop * hover_boost).max(0.01));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expanded_pill_width_fits_label_and_is_clamped() {
        let label = "↑ 升级 Lv.2 · 30木 32珠";
        let width = pill_width(label, 13.0);
        assert!((100.0..=220.0).contains(&width), "width {width}");
        // More ASCII digits never shrink the pill.
        assert!(pill_width("↑ 升级 Lv.3 · 100木 100珠", 13.0) >= width);
        // Pathological labels stay inside the documented bounds.
        assert_eq!(pill_width("", 13.0), 30.0);
        assert_eq!(pill_width(&"↑".repeat(100), 13.0), 220.0);
    }

    #[test]
    fn pop_animation_starts_at_zero_and_settles_at_one() {
        assert!(ease_out_back(0.0).abs() < 1e-4);
        assert!((ease_out_back(1.0) - 1.0).abs() < 1e-4);
        assert!(ease_out_back(0.7) > 1.0, "overshoots before settling");
    }
}
