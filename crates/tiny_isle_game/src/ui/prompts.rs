//! Floating "upgrade now" badges projected above every affordable building.
//!
//! When a building is below max level and the player can pay for its next
//! upgrade, a compact golden `↑` pill appears above its roof. Hovering the
//! building / badge or selecting the building expands it into
//! `↑ 升级 Lv.N · X木 Y珠`; clicking the badge upgrades immediately without
//! having to select the building first.

use std::collections::HashMap;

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

fn expanded_label(level: u8, wood: i32, pearls: i32) -> String {
    format!("↑ 升级 Lv.{level} · {wood}木 {pearls}珠")
}

struct PromptEntry {
    root: Entity,
    label: Entity,
    label_text: String,
    expanded: bool,
    level: u8,
    wood: i32,
    pearls: i32,
    width: f32,
    height: f32,
    left: f32,
    top: f32,
    last_scale: f32,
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
    /// Next upgrade level shown in the expanded pill.
    level: u8,
    /// Rounded upgrade prices (displayed values).
    wood: i32,
    pearls: i32,
    /// Formatted label; `None` means the existing entry label is still valid.
    new_label: Option<String>,
    width: f32,
    height: f32,
    expanded: bool,
    anchor: Option<Vec2>,
    /// Resolved screen position after overlap nudging (if on screen).
    screen_pos: Option<Vec2>,
}

/// Reused per-frame scratch buffers so badge syncing does not allocate fresh
/// vectors/sets on every frame.
#[derive(Default)]
pub struct PromptScratch {
    infos: Vec<BadgeInfo>,
    positioned: Vec<(usize, Vec2, f32, f32)>,
    placed: Vec<Rect>,
    stale: Vec<u32>,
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
    mut scratch: Local<PromptScratch>,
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

    let sim = &session.sim;
    let hide_all = screen.modal != Modal::None
        || session.build_mode.is_some()
        || sim.outcome.is_some()
        || sim.awaiting_boon;
    if hide_all {
        // Modals / build mode / result screens hide all badges while active;
        // skip projection, label and overlap work until normal play resumes.
        for entry in prompts.entries.values_mut() {
            if entry.visible {
                entry.visible = false;
                if let Ok(mut vis) = ui.visuals.get_mut(entry.root) {
                    *vis = Visibility::Hidden;
                }
            }
        }
        return;
    }
    if sim.buildings.is_empty() && prompts.entries.is_empty() {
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

    let PromptScratch {
        infos,
        positioned,
        placed,
        stale,
    } = &mut *scratch;
    infos.clear();
    positioned.clear();
    placed.clear();
    stale.clear();

    // 1. Collect every building that can be upgraded right now. Labels are
    // only formatted when the displayed values actually changed, and existing
    // entries reuse their cached pill width.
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
        let level = b.level + 1;
        let wood = cost.wood.round() as i32;
        let pearls = cost.pearls.round() as i32;
        let height = if expanded { 28.0 } else { 26.0 };
        let (width, new_label) = if expanded {
            let cached = prompts.entries.get(&b.id).filter(|entry| {
                entry.expanded
                    && entry.level == level
                    && entry.wood == wood
                    && entry.pearls == pearls
            });
            match cached {
                Some(entry) => (entry.width, None),
                None => {
                    let text = expanded_label(level, wood, pearls);
                    let width = pill_width(&text, 13.0);
                    (width, Some(text))
                }
            }
        } else {
            (30.0, None)
        };
        infos.push(BadgeInfo {
            id: b.id,
            level,
            wood,
            pearls,
            new_label,
            width,
            height,
            expanded,
            anchor,
            screen_pos: None,
        });
    }

    // 2. Drop badges for buildings that were sold, maxed, or became unaffordable.
    for &id in prompts.entries.keys() {
        if !infos.iter().any(|i| i.id == id) {
            stale.push(id);
        }
    }
    for &id in stale.iter() {
        if let Some(entry) = prompts.entries.remove(&id) {
            commands.entity(entry.root).despawn();
        }
    }

    // 3. Resolve screen anchors and nudge overlapping pills downwards.
    for (idx, info) in infos.iter().enumerate() {
        let Some(p) = info.anchor else {
            continue;
        };
        let on_screen = p.x > -info.width * 0.5
            && p.x < vsize.x + info.width * 0.5
            && p.y > -12.0
            && p.y < vsize.y + 30.0;
        if on_screen {
            positioned.push((idx, p, info.width, info.height));
        }
    }
    positioned.sort_by(|a, b| a.1.y.total_cmp(&b.1.y).then(a.1.x.total_cmp(&b.1.x)));
    for &(idx, mut p, w, h) in positioned.iter() {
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
            infos[idx].screen_pos = Some(p);
        }
    }

    // 4. Spawn newly affordable badges.
    let colors = BtnStyle::UpgradeBadge.colors();
    let mut ping = false;
    for info in infos.iter() {
        if prompts.entries.contains_key(&info.id) {
            continue;
        }
        let label_text = info.new_label.clone().unwrap_or_else(|| {
            if info.expanded {
                expanded_label(info.level, info.wood, info.pearls)
            } else {
                "↑".to_string()
            }
        });
        let pos = info.screen_pos;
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
            label_text.clone(),
            if info.expanded { 13.0 } else { 15.5 },
            C_ON_GOLD,
            false,
        );
        prompts.entries.insert(
            info.id,
            PromptEntry {
                root,
                label,
                label_text,
                expanded: info.expanded,
                level: info.level,
                wood: info.wood,
                pearls: info.pearls,
                width: info.width,
                height: info.height,
                left,
                top,
                last_scale: 0.6,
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
    // All writes are change-gated so a steady HUD avoids layout/UI dirtying.
    for info in infos.iter() {
        let Some(entry) = prompts.entries.get_mut(&info.id) else {
            continue;
        };
        let pos = info.screen_pos;
        let visible_now = pos.is_some();

        let size_changed =
            (entry.width - info.width).abs() > 0.01 || (entry.height - info.height).abs() > 0.01;
        if size_changed {
            entry.width = info.width;
            entry.height = info.height;
        }
        let left = pos.map(|p| p.x - entry.width * 0.5);
        let top = pos.map(|p| p.y - entry.height);
        let position_changed = match (left, top) {
            (Some(l), Some(t)) => (l - entry.left).abs() > 0.05 || (t - entry.top).abs() > 0.05,
            _ => false,
        };
        if (size_changed || position_changed) && left.is_some() && top.is_some() {
            let l = left.unwrap_or(entry.left);
            let t = top.unwrap_or(entry.top);
            entry.left = l;
            entry.top = t;
            if let Ok(mut node) = ui.nodes.get_mut(entry.root) {
                node.left = px(l);
                node.top = px(t);
                if size_changed {
                    node.width = px(entry.width);
                    node.height = px(entry.height);
                    node.border_radius = BorderRadius::all(px(entry.height * 0.5));
                }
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
        if entry.expanded != info.expanded
            || entry.level != info.level
            || entry.wood != info.wood
            || entry.pearls != info.pearls
        {
            entry.expanded = info.expanded;
            entry.level = info.level;
            entry.wood = info.wood;
            entry.pearls = info.pearls;
            let text = info.new_label.clone().unwrap_or_else(|| {
                if info.expanded {
                    expanded_label(info.level, info.wood, info.pearls)
                } else {
                    "↑".to_string()
                }
            });
            entry.label_text = text.clone();
            if let Ok(mut label) = ui.texts.get_mut(entry.label) {
                label.0 = text;
            }
            if let Ok(mut font) = ui.fonts.get_mut(entry.label) {
                font.font_size = FontSize::Px(if info.expanded { 13.0 } else { 15.5 });
            }
        }
        let t = ((now - entry.spawn_t) / 0.22).clamp(0.0, 1.0);
        let pop = ease_out_back(t);
        let hover_boost = if info.expanded { 1.04 } else { 1.0 };
        let scale = (pop * hover_boost).max(0.01);
        if (entry.last_scale - scale).abs() > 0.0015 {
            entry.last_scale = scale;
            if let Ok(mut tf) = ui.transforms.get_mut(entry.root) {
                tf.scale = Vec2::splat(scale);
            }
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
