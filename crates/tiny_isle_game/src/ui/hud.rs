//! In-game HUD: resources, tide gauge, forecast, build bar, inspector, banner and toasts.

use bevy::prelude::*;

use tiny_isle_core::boon::{LAST_STAND_CORE_FRACTION, WHITECAP_SECS};
use tiny_isle_core::{BoonId, BuildingKind, BuildingState, MillState, TidePhase};

use crate::assets::GameAssets;
use crate::data::{GameData, building_name, building_role, enemy_name};
use crate::game::GameplayVis;
use crate::save_io::ProfileState;
use crate::state::GameSession;
use crate::state::{HudDirty, ScreenState, UiAction};
use crate::ui::prompts::UpgradePrompts;
use crate::ui::theme::*;
use crate::world::UiBlocker;

// Text fields are driven by one system through this enum (single Text query).
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum HudField {
    Wood,
    Pearl,
    CoreText,
    Phase,
    Timer,
    Wave,
    Sub,
    BuffLine,
    ForecastTitle,
    ForecastBody,
    HornLabel,
    CallTideLabel,
    BannerTitle,
    BannerSub,
    Toasts,
    CardCost(BuildingKind),
    CardStatus(BuildingKind),
    TutorialBody,
}

#[derive(Component)]
pub struct HudRoot;
#[derive(Component)]
pub struct CoreBarFill;
#[derive(Component)]
pub struct TideBarFill;
#[derive(Component)]
pub struct TidePeakMarker;
#[derive(Component)]
pub struct FlashOverlay {
    pub color: Color,
}
#[derive(Component)]
pub struct FlashRed;
#[derive(Component)]
pub struct FlashGold;
#[derive(Component)]
pub struct BuildCard {
    pub kind: BuildingKind,
}
/// Marks a top-right simulation-speed button so the active speed can be highlighted.
#[derive(Component)]
pub struct SpeedButton {
    pub speed: f32,
}
/// Marks the bottom-right Ebb Horn button so availability can grey it out.
#[derive(Component)]
pub struct HornButton;
/// Marks the bottom-right Call Tide button so availability can grey it out.
#[derive(Component)]
pub struct CallTideButton;
#[derive(Component)]
pub struct InspectorRoot;
#[derive(Component)]
pub struct BoonChipsRoot;

#[derive(Resource)]
pub struct HudRuntime {
    pub tutorial_panel: Entity,
    /// Full-screen layer hosting floating upgrade badges (below HUD panels).
    pub prompt_layer: Entity,
}

fn row(commands: &mut Commands, parent: Entity, gap: f32) -> Entity {
    spawn_panel(
        commands,
        Some(parent),
        Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(gap),
            width: percent(100),
            ..default()
        },
        None,
        None,
        false,
    )
}

fn field_text(
    commands: &mut Commands,
    parent: Entity,
    assets: &GameAssets,
    field: HudField,
    text: &str,
    size: f32,
    color: Color,
    title_font: bool,
) -> Entity {
    let e = spawn_text(commands, parent, assets, text, size, color, title_font);
    commands.entity(e).insert(field);
    e
}

pub fn spawn_hud(commands: &mut Commands, assets: &GameAssets) {
    let root = commands
        .spawn((
            HudRoot,
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: percent(100),
                height: percent(100),
                ..default()
            },
        ))
        .id();

    // Full-screen flashes & vignette (no input blocking).
    let red = commands
        .spawn((
            FlashRed,
            FlashOverlay {
                color: Color::srgba(0.90, 0.16, 0.10, 0.0),
            },
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: percent(100),
                height: percent(100),
                ..default()
            },
            BackgroundColor(Color::srgba(0.90, 0.16, 0.10, 0.0)),
        ))
        .id();
    commands.entity(root).add_child(red);
    let gold = commands
        .spawn((
            FlashGold,
            FlashOverlay {
                color: Color::srgba(0.98, 0.78, 0.36, 0.0),
            },
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: percent(100),
                height: percent(100),
                ..default()
            },
            BackgroundColor(Color::srgba(0.98, 0.78, 0.36, 0.0)),
        ))
        .id();
    commands.entity(root).add_child(gold);
    let vig = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: percent(100),
                height: percent(100),
                ..default()
            },
            ImageNode::new(assets.vignette.clone()),
        ))
        .id();
    commands.entity(root).add_child(vig);

    // Floating upgrade prompt layer: spawned before the HUD panels so badges sit
    // underneath them while still receiving clicks when unobstructed.
    let prompt_layer = commands
        .spawn((Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            width: percent(100),
            height: percent(100),
            ..default()
        },))
        .id();
    commands.entity(root).add_child(prompt_layer);

    // ---------------- Top-left resources ----------------
    let res_panel = spawn_panel(
        commands,
        Some(root),
        Node {
            position_type: PositionType::Absolute,
            left: px(16),
            top: px(14),
            width: px(324),
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(13)),
            padding: UiRect::all(px(9)),
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            ..default()
        },
        Some(C_PANEL),
        Some(Color::srgba(0.78, 0.64, 0.38, 0.45)),
        true,
    );
    let r1 = row(commands, res_panel, 7.0);
    spawn_badge(
        commands,
        r1,
        assets,
        "木",
        Color::srgb(0.42, 0.30, 0.16),
        C_PEARL,
        26.0,
        24.0,
    );
    field_text(
        commands,
        r1,
        assets,
        HudField::Wood,
        "木材 45",
        18.0,
        C_TEXT,
        false,
    );
    let r2 = row(commands, res_panel, 7.0);
    spawn_badge(
        commands,
        r2,
        assets,
        "珠",
        Color::srgb(0.14, 0.42, 0.42),
        C_PEARL,
        26.0,
        24.0,
    );
    field_text(
        commands,
        r2,
        assets,
        HudField::Pearl,
        "潮珠 12",
        18.0,
        C_TEXT,
        false,
    );
    let r3 = row(commands, res_panel, 7.0);
    spawn_text(commands, r3, assets, "信标", 15.0, C_CORAL, false);
    let bar_bg = spawn_panel(
        commands,
        Some(r3),
        Node {
            width: px(150),
            height: px(13),
            border_radius: BorderRadius::all(px(6)),
            overflow: Overflow::clip(),
            ..default()
        },
        Some(Color::srgba(0.02, 0.03, 0.05, 0.9)),
        Some(Color::srgba(1.0, 0.5, 0.4, 0.30)),
        false,
    );
    let fill = spawn_panel(
        commands,
        Some(bar_bg),
        Node {
            width: percent(100),
            height: percent(100),
            border_radius: BorderRadius::all(px(7)),
            ..default()
        },
        Some(C_CORAL),
        None,
        false,
    );
    commands.entity(fill).insert(CoreBarFill);
    field_text(
        commands,
        r3,
        assets,
        HudField::CoreText,
        "100 / 100",
        15.5,
        C_TEXT,
        false,
    );

    // Boon chips.
    let boon_panel = spawn_panel(
        commands,
        Some(root),
        Node {
            position_type: PositionType::Absolute,
            left: px(16),
            top: px(112),
            width: px(324),
            padding: UiRect::all(px(6)),
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(11)),
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(4),
            row_gap: px(4),
            ..default()
        },
        Some(Color::srgba(0.03, 0.06, 0.08, 0.0)),
        Some(Color::srgba(0.78, 0.64, 0.38, 0.0)),
        false,
    );
    commands.entity(boon_panel).insert(BoonChipsRoot);

    // Tutorial.
    let tut_panel = spawn_panel(
        commands,
        Some(root),
        Node {
            position_type: PositionType::Absolute,
            left: px(16),
            top: px(204),
            width: px(324),
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(12)),
            padding: UiRect::all(px(9)),
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            ..default()
        },
        Some(C_PANEL),
        Some(Color::srgba(0.45, 0.80, 0.74, 0.40)),
        false,
    );
    spawn_text(commands, tut_panel, assets, "潮汐教学", 13.5, C_GOLD, true);
    field_text(
        commands,
        tut_panel,
        assets,
        HudField::TutorialBody,
        "",
        12.5,
        C_TEXT,
        false,
    );

    // ---------------- Top-center tide gauge ----------------
    let tide_panel = spawn_panel(
        commands,
        Some(root),
        Node {
            position_type: PositionType::Absolute,
            top: px(14),
            left: percent(50),
            margin: UiRect::left(px(-265)),
            width: px(530),
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(14)),
            padding: UiRect::axes(px(14), px(8)),
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            ..default()
        },
        Some(C_PANEL),
        Some(Color::srgba(0.78, 0.64, 0.38, 0.5)),
        true,
    );
    let tide_top = row(commands, tide_panel, 12.0);
    field_text(
        commands,
        tide_top,
        assets,
        HudField::Phase,
        "低潮",
        25.0,
        C_TEAL,
        true,
    );
    field_text(
        commands,
        tide_top,
        assets,
        HudField::Wave,
        "第 1 / 8 潮",
        17.0,
        C_TEXT,
        false,
    );
    spawn_panel(
        commands,
        Some(tide_top),
        Node {
            flex_grow: 1.0,
            height: px(1),
            ..default()
        },
        None,
        None,
        false,
    );
    field_text(
        commands,
        tide_top,
        assets,
        HudField::Timer,
        "22.0 秒",
        17.0,
        C_TEXT,
        false,
    );

    let bar_outer = spawn_panel(
        commands,
        Some(tide_panel),
        Node {
            width: percent(100),
            height: px(13),
            border_radius: BorderRadius::all(px(7)),
            overflow: Overflow::visible(),
            ..default()
        },
        Some(Color::srgba(0.02, 0.04, 0.06, 0.9)),
        Some(Color::srgba(1.0, 1.0, 1.0, 0.16)),
        false,
    );
    let tide_fill = spawn_panel(
        commands,
        Some(bar_outer),
        Node {
            width: percent(10),
            height: percent(100),
            border_radius: BorderRadius::all(px(8)),
            ..default()
        },
        Some(C_TEAL),
        None,
        false,
    );
    commands.entity(tide_fill).insert(TideBarFill);
    let peak_marker = spawn_panel(
        commands,
        None,
        Node {
            position_type: PositionType::Absolute,
            left: percent(22),
            top: px(-3),
            width: px(3),
            height: px(19),
            border_radius: BorderRadius::all(px(2)),
            ..default()
        },
        Some(C_GOLD),
        None,
        false,
    );
    commands.entity(peak_marker).insert(TidePeakMarker);
    commands.entity(bar_outer).add_child(peak_marker);
    field_text(
        commands,
        tide_panel,
        assets,
        HudField::Sub,
        "",
        13.0,
        C_MUTED,
        false,
    );
    let buff_line = field_text(
        commands,
        tide_panel,
        assets,
        HudField::BuffLine,
        "",
        12.0,
        C_GOLD,
        false,
    );
    commands.entity(buff_line).insert(Visibility::Hidden);

    // ---------------- Top-right controls & forecast ----------------
    let ctrl = spawn_panel(
        commands,
        Some(root),
        Node {
            position_type: PositionType::Absolute,
            right: px(16),
            top: px(14),
            height: px(34),
            flex_direction: FlexDirection::Row,
            column_gap: px(5),
            ..default()
        },
        None,
        None,
        false,
    );
    for sp in [1.0_f32, 2.0, 3.0] {
        let btn = spawn_button(
            commands,
            ctrl,
            assets,
            &format!("{sp:.0}×"),
            UiAction::SetSpeed(sp),
            BtnStyle::Ghost,
            40.0,
            34.0,
            15.0,
            true,
        );
        commands.entity(btn).insert(SpeedButton { speed: sp });
    }
    spawn_button(
        commands,
        ctrl,
        assets,
        "暂停",
        UiAction::OpenPause,
        BtnStyle::Ghost,
        60.0,
        34.0,
        15.0,
        true,
    );
    spawn_button(
        commands,
        ctrl,
        assets,
        "帮助",
        UiAction::OpenHelp,
        BtnStyle::Ghost,
        60.0,
        34.0,
        15.0,
        true,
    );

    let forecast_panel = spawn_panel(
        commands,
        Some(root),
        Node {
            position_type: PositionType::Absolute,
            right: px(16),
            top: px(54),
            width: px(286),
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(12)),
            padding: UiRect::all(px(9)),
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            ..default()
        },
        Some(C_PANEL),
        Some(Color::srgba(0.78, 0.64, 0.38, 0.42)),
        true,
    );
    field_text(
        commands,
        forecast_panel,
        assets,
        HudField::ForecastTitle,
        "下一潮预报",
        17.0,
        C_GOLD,
        true,
    );
    field_text(
        commands,
        forecast_panel,
        assets,
        HudField::ForecastBody,
        "",
        12.5,
        C_TEXT,
        false,
    );

    // Inspector.
    let inspector = spawn_panel(
        commands,
        Some(root),
        Node {
            position_type: PositionType::Absolute,
            right: px(16),
            top: px(262),
            width: px(286),
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(12)),
            padding: UiRect::all(px(9)),
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            ..default()
        },
        Some(C_PANEL),
        Some(Color::srgba(0.56, 0.70, 0.74, 0.42)),
        true,
    );
    commands.entity(inspector).insert(InspectorRoot);

    // ---------------- Bottom-center build bar ----------------
    let bar_width = 5.0 * 140.0 + 4.0 * 8.0 + 20.0;
    let build_panel = spawn_panel(
        commands,
        Some(root),
        Node {
            position_type: PositionType::Absolute,
            bottom: px(16),
            left: percent(50),
            margin: UiRect::left(px(-bar_width * 0.5)),
            width: px(bar_width),
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(16)),
            padding: UiRect::all(px(10)),
            flex_direction: FlexDirection::Row,
            column_gap: px(8),
            align_items: AlignItems::Center,
            ..default()
        },
        Some(C_PANEL),
        Some(Color::srgba(0.78, 0.64, 0.38, 0.45)),
        true,
    );
    for (i, kind) in BuildingKind::ALL.iter().enumerate() {
        let colors = BtnStyle::BuildCard.colors();
        let card = commands
            .spawn((
                bevy::ui_widgets::Button,
                bevy::picking::hover::Hovered::default(),
                ActionButton(UiAction::SelectBuild(*kind)),
                ButtonPalette(BtnStyle::BuildCard),
                UiBlocker,
                BuildCard { kind: *kind },
                Node {
                    width: px(140),
                    height: px(108),
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(12)),
                    padding: UiRect::axes(px(8), px(6)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexStart,
                    row_gap: px(2),
                    ..default()
                },
                BackgroundColor(colors.normal),
                BorderColor::all(colors.border),
            ))
            .id();
        commands.entity(build_panel).add_child(card);
        let top = row(commands, card, 6.0);
        spawn_badge(
            commands,
            top,
            assets,
            &format!("{}", i + 1),
            Color::srgba(1.0, 0.86, 0.55, 0.16),
            C_GOLD,
            24.0,
            24.0,
        );
        spawn_text(
            commands,
            top,
            assets,
            building_name(*kind),
            18.0,
            C_TEXT,
            false,
        );
        spawn_text(
            commands,
            card,
            assets,
            building_role(*kind),
            13.0,
            C_MUTED,
            false,
        );
        field_text(
            commands,
            card,
            assets,
            HudField::CardCost(*kind),
            "",
            15.0,
            C_GOLD,
            false,
        );
        field_text(
            commands,
            card,
            assets,
            HudField::CardStatus(*kind),
            "",
            13.0,
            C_TEAL,
            false,
        );
    }

    // ---------------- Bottom-right abilities ----------------
    let ability_panel = spawn_panel(
        commands,
        Some(root),
        Node {
            position_type: PositionType::Absolute,
            right: px(20),
            bottom: px(20),
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
            align_items: AlignItems::FlexEnd,
            ..default()
        },
        None,
        None,
        false,
    );
    let (horn_btn, horn_text) = spawn_button_ex(
        commands,
        ability_panel,
        assets,
        "退潮号角 [B]",
        UiAction::UseHorn,
        BtnStyle::Primary,
        190.0,
        46.0,
        19.0,
        true,
    );
    commands.entity(horn_btn).insert(HornButton);
    commands.entity(horn_text).insert(HudField::HornLabel);
    let (tide_btn, tide_text) = spawn_button_ex(
        commands,
        ability_panel,
        assets,
        "迎潮 [Enter]",
        UiAction::CallTide,
        BtnStyle::Secondary,
        190.0,
        46.0,
        19.0,
        true,
    );
    commands.entity(tide_btn).insert(CallTideButton);
    commands.entity(tide_text).insert(HudField::CallTideLabel);

    // ---------------- Banner & toasts ----------------
    let banner_panel = spawn_panel(
        commands,
        Some(root),
        Node {
            position_type: PositionType::Absolute,
            // Leaves room for the top-center buff line when it is visible.
            top: px(118),
            left: percent(50),
            margin: UiRect::left(px(-310)),
            width: px(620),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(2),
            ..default()
        },
        None,
        None,
        false,
    );
    field_text(
        commands,
        banner_panel,
        assets,
        HudField::BannerTitle,
        "",
        38.0,
        C_GOLD,
        true,
    );
    field_text(
        commands,
        banner_panel,
        assets,
        HudField::BannerSub,
        "",
        16.0,
        C_TEXT,
        false,
    );
    let toast = field_text(
        commands,
        root,
        assets,
        HudField::Toasts,
        "",
        15.0,
        C_TEXT,
        false,
    );
    commands.entity(toast).insert((
        Node {
            position_type: PositionType::Absolute,
            top: px(196),
            left: percent(50),
            margin: UiRect::left(px(-300)),
            width: px(600),
            ..default()
        },
        TextLayout::justify(Justify::Center),
    ));

    commands.insert_resource(HudRuntime {
        tutorial_panel: tut_panel,
        prompt_layer,
    });
    let _ = boon_panel;
}

// ---------------------------------------------------------------------------
// Text updates (one query over all HudField texts)
// ---------------------------------------------------------------------------

fn qv(value: f32, scale: f32) -> i64 {
    (value * scale).round() as i64
}

fn stamp_pair(a: i64, b: i64) -> u64 {
    (a as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (b as u64).rotate_left(29)
}

fn cache_stamp(cache: &[(HudField, u64)], field: HudField) -> Option<u64> {
    cache
        .iter()
        .find(|(cached, _)| *cached == field)
        .map(|(_, stamp)| *stamp)
}

fn cache_store(cache: &mut Vec<(HudField, u64)>, field: HudField, stamp: u64) {
    if let Some(entry) = cache.iter_mut().find(|(cached, _)| *cached == field) {
        entry.1 = stamp;
    } else {
        cache.push((field, stamp));
    }
}

/// Active conditional boon effects shown in the top-center buff line.
#[must_use]
pub fn active_buff_summary(sim: &tiny_isle_core::Sim) -> String {
    let mut parts: Vec<String> = Vec::new();
    if sim.phase == TidePhase::Peak && sim.has_boon(BoonId::TideResonance) {
        let pct = sim.boon_value(BoonId::TideResonance).unwrap_or(0.0) * 100.0;
        parts.push(format!("潮汐共鸣 +{pct:.0}% 攻速"));
    }
    if sim.phase == TidePhase::Rise
        && sim.rise_elapsed <= WHITECAP_SECS
        && sim.has_boon(BoonId::WhitecapTempo)
    {
        let pct = sim.boon_value(BoonId::WhitecapTempo).unwrap_or(0.0) * 100.0;
        let left = (WHITECAP_SECS - sim.rise_elapsed).max(0.0);
        parts.push(format!("白浪先机 +{pct:.0}% 攻速 {left:.1}s"));
    }
    if sim.core_max_hp > 0.0
        && sim.core_hp / sim.core_max_hp < LAST_STAND_CORE_FRACTION
        && sim.has_boon(BoonId::LastStand)
    {
        let pct = sim.boon_value(BoonId::LastStand).unwrap_or(0.0) * 100.0;
        parts.push(format!("背水一战 +{pct:.0}% 塔伤"));
    }
    parts.join(" · ")
}

fn buff_line_stamp(sim: &tiny_isle_core::Sim) -> u64 {
    let res = sim.phase == TidePhase::Peak && sim.has_boon(BoonId::TideResonance);
    let last = sim.core_max_hp > 0.0
        && sim.core_hp / sim.core_max_hp < LAST_STAND_CORE_FRACTION
        && sim.has_boon(BoonId::LastStand);
    let tempo_tenths = if sim.phase == TidePhase::Rise
        && sim.rise_elapsed <= WHITECAP_SECS
        && sim.has_boon(BoonId::WhitecapTempo)
    {
        ((WHITECAP_SECS - sim.rise_elapsed).max(0.0) * 10.0).round() as i64
    } else {
        -1
    };
    stamp_pair((i64::from(res) << 1) | i64::from(last), tempo_tenths)
}

/// Updates every HUD text only when its displayed content actually changes.
///
/// Each field computes a cheap numeric stamp first; formatting/layout is skipped
/// while the stamp matches the cached value, avoiding per-frame string allocation
/// and Parley re-layout on a steady HUD.
pub fn update_hud_fields(
    session: Option<Res<GameSession>>,
    data: Res<GameData>,
    profile: Res<ProfileState>,
    screen: Res<ScreenState>,
    mut fields: Query<(&HudField, &mut Text, &mut TextColor, &mut Visibility)>,
    mut cache: Local<Vec<(HudField, u64)>>,
) {
    let Some(session) = session else { return };
    let sim = &session.sim;
    let (w_rate, p_rate) = sim.production_rates();
    let peak = sim.current_peak();
    let eps = sim.balance.tide.flood_eps;

    for (field_ref, mut text, mut color, mut vis) in &mut fields {
        let field = *field_ref;
        match field {
            HudField::Wood => {
                let stamp = stamp_pair(qv(sim.wood.floor(), 1.0), qv(w_rate, 10.0));
                if cache_stamp(&cache, field) == Some(stamp) {
                    continue;
                }
                text.0 = format!("木材 {:.0}（+{:.1}/秒）", sim.wood.floor(), w_rate);
                color.0 = C_TEXT;
                cache_store(&mut cache, field, stamp);
            }
            HudField::Pearl => {
                let stamp = stamp_pair(qv(sim.pearls.floor(), 1.0), qv(p_rate, 100.0));
                if cache_stamp(&cache, field) == Some(stamp) {
                    continue;
                }
                text.0 = format!("潮珠 {:.0}（+{:.2}/秒）", sim.pearls.floor(), p_rate);
                color.0 = C_TEXT;
                cache_store(&mut cache, field, stamp);
            }
            HudField::CoreText => {
                let low = sim.core_hp / sim.core_max_hp < 0.35;
                let stamp = stamp_pair(
                    sim.core_hp.ceil() as i64,
                    qv(sim.core_max_hp, 1.0) + if low { 1_000_000 } else { 0 },
                );
                if cache_stamp(&cache, field) == Some(stamp) {
                    continue;
                }
                text.0 = format!("{:.0} / {:.0}", sim.core_hp.ceil(), sim.core_max_hp);
                color.0 = if low { C_CORAL } else { C_TEXT };
                cache_store(&mut cache, field, stamp);
            }
            HudField::Phase => {
                let stamp = sim.phase as u8 as i64;
                if cache_stamp(&cache, field) == Some(stamp as u64) {
                    continue;
                }
                let (label, col) = match sim.phase {
                    TidePhase::Low => ("低潮 · 可建造", C_TEAL),
                    TidePhase::Rise => ("涨潮 · 海怪登陆", C_GOLD),
                    TidePhase::Peak => ("高潮 · 死守！", C_CORAL),
                    TidePhase::Fall => ("退潮 · 残敌搁浅", C_TEAL),
                };
                text.0 = label.to_string();
                color.0 = col;
                cache_store(&mut cache, field, stamp as u64);
            }
            HudField::Timer => {
                let mode: i64 = if sim.outcome.is_some() {
                    0
                } else if sim.awaiting_boon {
                    1
                } else if sim.horn_remaining > 0.0 && sim.phase != TidePhase::Low {
                    2
                } else {
                    3
                };
                let quant = match mode {
                    2 => qv(sim.horn_remaining, 10.0),
                    3 => qv(sim.phase_timer.max(0.0), 10.0),
                    _ => 0,
                };
                let stamp = stamp_pair(mode, quant);
                if cache_stamp(&cache, field) == Some(stamp) {
                    continue;
                }
                text.0 = match mode {
                    0 => "已结束".to_string(),
                    1 => "选择馈赠".to_string(),
                    2 => format!("号角退潮 {:.1}s", sim.horn_remaining),
                    _ => format!("{:.1} 秒", sim.phase_timer.max(0.0)),
                };
                color.0 = C_TEXT;
                cache_store(&mut cache, field, stamp);
            }
            HudField::Wave => {
                let (cur, total) = (sim.wave_number() as i64, sim.total_waves());
                let stamp = stamp_pair(cur, total.map_or(1_000_000, |n| n as i64));
                if cache_stamp(&cache, field) == Some(stamp) {
                    continue;
                }
                text.0 = match total {
                    Some(n) => format!("第 {} / {} 潮", sim.wave_number(), n),
                    None => format!("无尽 · 第 {} 潮", sim.wave_number()),
                };
                color.0 = C_TEXT;
                cache_store(&mut cache, field, stamp);
            }
            HudField::Sub => {
                // Stamp first; only scan the 91 tiles when the displayed wave/water
                // (and therefore the predicted flood count) can have changed.
                let stamp = stamp_pair(
                    qv(sim.water, 100.0),
                    stamp_pair(qv(peak, 100.0), sim.wave_index as i64) as i64,
                );
                if cache_stamp(&cache, field) == Some(stamp) {
                    continue;
                }
                let flood = sim
                    .map
                    .tiles
                    .iter()
                    .filter(|t| !t.is_center && t.elevation < peak + eps)
                    .count() as i64;
                text.0 = format!(
                    "水位 {:.2} · 高潮线 {:.2} · 预计淹没 {} 格",
                    sim.water, peak, flood
                );
                color.0 = C_MUTED;
                cache_store(&mut cache, field, stamp);
            }
            HudField::BuffLine => {
                let stamp = buff_line_stamp(sim);
                if cache_stamp(&cache, field) == Some(stamp) {
                    continue;
                }
                let summary = active_buff_summary(sim);
                let has_buff = !summary.is_empty();
                if text.0 != summary {
                    text.0 = summary;
                }
                if color.0 != C_GOLD {
                    color.0 = C_GOLD;
                }
                let desired = if has_buff {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                };
                if *vis != desired {
                    *vis = desired;
                }
                cache_store(&mut cache, field, stamp);
            }
            HudField::ForecastTitle => {
                let stamp = i64::from(sim.phase == TidePhase::Low);
                if cache_stamp(&cache, field) == Some(stamp as u64) {
                    continue;
                }
                text.0 = if sim.phase == TidePhase::Low {
                    "下一潮预报"
                } else {
                    "当前潮汐"
                }
                .to_string();
                color.0 = C_GOLD;
                cache_store(&mut cache, field, stamp as u64);
            }
            HudField::ForecastBody => {
                let mut stamp = stamp_pair(
                    sim.wave_index as i64,
                    stamp_pair(sim.phase as u8 as i64, sim.wave_remaining() as i64) as i64,
                );
                stamp = stamp_pair(
                    stamp as i64,
                    (sim.wave_total_spawns() as i64)
                        ^ (i64::from(sim.endless) << 50)
                        ^ (i64::from(sim.awaiting_boon) << 51)
                        ^ (i64::from(sim.outcome.is_some()) << 52),
                );
                if cache_stamp(&cache, field) == Some(stamp) {
                    continue;
                }
                let wave = sim.current_wave();
                let flood = sim
                    .map
                    .tiles
                    .iter()
                    .filter(|t| !t.is_center && t.elevation < wave.peak + eps)
                    .count() as i64;
                let mut s = String::new();
                s.push_str(&format!("高潮线 {:.2} · 将淹没 {} 格\n", wave.peak, flood));
                let mut by_kind: Vec<(tiny_isle_core::EnemyKind, u32)> = Vec::new();
                for g in &wave.groups {
                    if let Some(entry) = by_kind.iter_mut().find(|(k, _)| *k == g.enemy) {
                        entry.1 += g.count;
                    } else {
                        by_kind.push((g.enemy, g.count));
                    }
                }
                let wave_idx = sim.wave_index as usize;
                let campaign_waves = &sim.chapter.waves;
                for (kind, count) in &by_kind {
                    // Telegraph the wave in which a species first appears.
                    let is_new = !sim.endless
                        && wave_idx < campaign_waves.len()
                        && !campaign_waves[..wave_idx]
                            .iter()
                            .any(|w| w.groups.iter().any(|g| g.enemy == *kind));
                    s.push_str(&format!(
                        "· {} ×{}{}\n",
                        enemy_name(*kind),
                        count,
                        if is_new { "（新）" } else { "" }
                    ));
                }
                let mut channels: Vec<u8> = wave.groups.iter().map(|g| g.channel).collect();
                channels.sort_unstable();
                channels.dedup();
                let chs: Vec<String> = channels.iter().map(|c| format!("{}", c + 1)).collect();
                s.push_str(&format!("登陆潮道：{} 号", chs.join("、")));
                if sim.phase != TidePhase::Low && sim.outcome.is_none() && !sim.awaiting_boon {
                    s.push_str(&format!(
                        "\n战场：剩余 {} / 计划 {}",
                        sim.wave_remaining(),
                        sim.wave_total_spawns()
                    ));
                }
                if sim.endless {
                    s.push_str("\n无尽潮汐：水位与敌群持续增强");
                }
                text.0 = s;
                color.0 = C_TEXT;
                cache_store(&mut cache, field, stamp);
            }
            HudField::HornLabel => {
                let mode: i64 = if sim.horn_cooldown > 0.01 {
                    1000 + sim.horn_cooldown.ceil() as i64
                } else if sim.phase == TidePhase::Low {
                    0
                } else {
                    1
                };
                if cache_stamp(&cache, field) == Some(mode as u64) {
                    continue;
                }
                text.0 = if sim.horn_cooldown > 0.01 {
                    format!("号角冷却 {:.0}s [B]", sim.horn_cooldown.ceil())
                } else if sim.phase == TidePhase::Low {
                    "退潮号角 [B]".to_string()
                } else {
                    "退潮号角 · 就绪 [B]".to_string()
                };
                color.0 = if sim.horn_cooldown > 0.01 {
                    C_MUTED
                } else {
                    C_TEXT
                };
                cache_store(&mut cache, field, mode as u64);
            }
            HudField::CallTideLabel => {
                let bonus = if sim.phase == TidePhase::Low && !sim.awaiting_boon {
                    (sim.phase_timer / sim.balance.early_call_secs_per_wood.max(0.01))
                        .floor()
                        .clamp(0.0, sim.balance.early_call_max_wood) as i64
                } else {
                    -1
                };
                let stamp = stamp_pair(sim.phase as u8 as i64, bonus);
                if cache_stamp(&cache, field) == Some(stamp) {
                    continue;
                }
                text.0 = match sim.phase {
                    TidePhase::Low if !sim.awaiting_boon => format!("迎潮 [Enter] +{bonus}木"),
                    TidePhase::Rise => "涨潮中…".to_string(),
                    TidePhase::Peak => "高潮死守".to_string(),
                    TidePhase::Fall => "退潮中…".to_string(),
                    _ => "迎潮 [Enter]".to_string(),
                };
                color.0 = if sim.phase == TidePhase::Low {
                    C_TEXT
                } else {
                    C_MUTED
                };
                cache_store(&mut cache, field, stamp);
            }
            HudField::BannerTitle => {
                if let Some(b) = &session.banner {
                    if text.0 != b.text {
                        text.0 = b.text.clone();
                    }
                    if color.0 != b.color {
                        color.0 = b.color;
                    }
                } else if !text.0.is_empty() {
                    text.0.clear();
                }
            }
            HudField::BannerSub => {
                let desired = session.banner.as_ref().map_or("", |b| b.sub.as_str());
                if text.0 != desired {
                    text.0 = desired.to_string();
                }
                if color.0 != C_TEXT {
                    color.0 = C_TEXT;
                }
            }
            HudField::Toasts => {
                let desired = if session.toasts.is_empty() {
                    String::new()
                } else {
                    session
                        .toasts
                        .iter()
                        .rev()
                        .take(4)
                        .map(|t| t.text.as_str())
                        .collect::<Vec<_>>()
                        .join("\n")
                };
                if text.0 != desired {
                    text.0 = desired;
                }
                if color.0 != C_TEXT {
                    color.0 = C_TEXT;
                }
            }
            HudField::CardCost(kind) => {
                let def = data.balance.building(kind);
                let affordable =
                    sim.wood + 1e-3 >= def.cost.wood && sim.pearls + 1e-3 >= def.cost.pearls;
                let stamp = u64::from(affordable);
                if cache_stamp(&cache, field) == Some(stamp) {
                    continue;
                }
                text.0 = fmt_cost(def.cost.wood, def.cost.pearls);
                color.0 = if affordable { C_GOLD } else { C_CORAL };
                cache_store(&mut cache, field, stamp);
            }
            HudField::CardStatus(kind) => {
                let def = data.balance.building(kind);
                let affordable =
                    sim.wood + 1e-3 >= def.cost.wood && sim.pearls + 1e-3 >= def.cost.pearls;
                let is_low = sim.phase == TidePhase::Low;
                let stamp = u64::from(affordable) | (u64::from(is_low) << 1);
                if cache_stamp(&cache, field) == Some(stamp) {
                    continue;
                }
                let (label, col) = if !affordable {
                    ("资源不足", C_DIM)
                } else if !is_low {
                    ("需干燥地块", C_MUTED)
                } else {
                    ("可建造", C_TEAL)
                };
                text.0 = label.to_string();
                color.0 = col;
                cache_store(&mut cache, field, stamp);
            }
            HudField::TutorialBody => {
                let step = session.tutorial_step;
                let stamp = u64::from(step);
                if cache_stamp(&cache, field) == Some(stamp) {
                    continue;
                }
                let steps = [
                    ("① 点击发光的潮珠贝或漂流木", 0u8),
                    ("② 建造任意 2 座建筑", 1),
                    ("③ 建造任意一座防御塔（鱼叉塔 / 潮汐炮）", 2),
                    ("④ 迎战第一波潮汐（Enter 或「迎潮」）", 3),
                ];
                let mut out = String::new();
                for (label, idx) in steps {
                    if step > idx {
                        out.push_str(&format!("✓ {label}\n"));
                    } else if step == idx {
                        out.push_str(&format!("▶ {label}\n"));
                    } else {
                        out.push_str(&format!("   {label}\n"));
                    }
                }
                out.push_str(
                    "\n按 1–5 选建筑，左键放置；右键取消。\n屋顶金色 ↑ 可直接升级；退潮号角按 B。",
                );
                text.0 = out;
                color.0 = C_TEXT;
                cache_store(&mut cache, field, stamp);
            }
        }
    }
    let _ = (&profile, &screen);
}

// ---------------------------------------------------------------------------
// Bars & colors
// ---------------------------------------------------------------------------

pub fn update_hud_bars(
    session: Option<Res<GameSession>>,
    mut cache: Local<Option<[f32; 3]>>,
    mut q_core: Query<
        &mut Node,
        (
            With<CoreBarFill>,
            Without<TideBarFill>,
            Without<TidePeakMarker>,
        ),
    >,
    mut q_tide: Query<
        &mut Node,
        (
            With<TideBarFill>,
            Without<TidePeakMarker>,
            Without<CoreBarFill>,
        ),
    >,
    mut q_peak: Query<
        &mut Node,
        (
            With<TidePeakMarker>,
            Without<TideBarFill>,
            Without<CoreBarFill>,
        ),
    >,
) {
    let Some(session) = session else { return };
    let sim = &session.sim;
    let mut prev = cache.unwrap_or([-1.0; 3]);
    let core = (sim.core_hp / sim.core_max_hp.max(1.0) * 100.0).clamp(0.0, 100.0);
    if (core - prev[0]).abs() > 0.01 {
        if let Ok(mut n) = q_core.single_mut() {
            n.width = percent(core);
            prev[0] = core;
        }
    }
    let tide = (sim.water / 1.05 * 100.0).clamp(0.0, 100.0);
    if (tide - prev[1]).abs() > 0.01 {
        if let Ok(mut n) = q_tide.single_mut() {
            n.width = percent(tide);
            prev[1] = tide;
        }
    }
    let peak_x = (sim.current_peak() / 1.05 * 100.0).clamp(0.0, 100.0);
    if (peak_x - prev[2]).abs() > 0.01 {
        if let Ok(mut n) = q_peak.single_mut() {
            n.left = percent(peak_x);
            prev[2] = peak_x;
        }
    }
    *cache = Some(prev);
}

/// Screen-flash opacity after the accessibility "减弱闪烁" setting.
#[must_use]
pub fn flash_alpha(base: f32, reduce_flash: bool) -> f32 {
    let scale = if reduce_flash { 0.35 } else { 1.0 };
    (base * scale).clamp(0.0, 0.45)
}

pub fn update_hud_colors(
    session: Option<Res<GameSession>>,
    profile: Res<ProfileState>,
    mut flashes: Query<(&FlashOverlay, &mut BackgroundColor)>,
) {
    let Some(session) = session else { return };
    let reduce_flash = profile.profile.settings.reduce_flash;
    for (flash, mut bg) in &mut flashes {
        let c = flash.color.to_srgba();
        let base = if c.red > 0.8 && c.green < 0.3 {
            session.flash_red * 0.32
        } else {
            session.flash_gold * 0.18
        };
        let a = flash_alpha(base, reduce_flash);
        let col = Color::srgba(c.red, c.green, c.blue, a);
        if bg.0 != col {
            bg.0 = col;
        }
    }
}

// ---------------------------------------------------------------------------
// Dynamic panels: boon chips, tutorial visibility, inspector
// ---------------------------------------------------------------------------

type InspectorKey = (
    Option<u32>,
    Option<tiny_isle_core::Hex>,
    Option<BuildingKind>,
    TidePhase,
    usize,
    i32,
    u8,
    bool,
    i32,
    i32,
    u32,
);

#[allow(clippy::too_many_arguments)]
pub fn update_hud_dynamic(
    mut commands: Commands,
    assets: Res<GameAssets>,
    data: Res<GameData>,
    session: Option<Res<GameSession>>,
    profile: Res<ProfileState>,
    screen: Res<ScreenState>,
    vis: Option<ResMut<GameplayVis>>,
    mut hud_dirty: ResMut<HudDirty>,
    runtime: Option<Res<HudRuntime>>,
    inspector_q: Query<Entity, With<InspectorRoot>>,
    boon_q: Query<Entity, With<BoonChipsRoot>>,
    mut tutorial_vis: Query<&mut Visibility>,
    mut last_key: Local<Option<InspectorKey>>,
) {
    let Some(session) = session else { return };
    let Some(mut vis) = vis else { return };
    let sim = &session.sim;

    // Boon chips.
    if vis.boons_seen != Some(sim.boons.len()) {
        vis.boons_seen = Some(sim.boons.len());
        debug!("boon chips rebuilt count={}", sim.boons.len());
        if let Ok(root) = boon_q.single() {
            commands.entity(root).despawn_children();
            if sim.boons.is_empty() {
                commands
                    .entity(root)
                    .insert(BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.0)));
                commands
                    .entity(root)
                    .insert(BorderColor::all(Color::srgba(0.0, 0.0, 0.0, 0.0)));
            } else {
                commands.entity(root).insert(BackgroundColor(C_PANEL));
                commands
                    .entity(root)
                    .insert(BorderColor::all(Color::srgba(0.78, 0.64, 0.38, 0.35)));
                for &id in &sim.boons {
                    if let Some(def) = data.balance.boons.iter().find(|b| b.id == id) {
                        let short: String = def.name.chars().take(6).collect();
                        let chip = spawn_panel(
                            &mut commands,
                            Some(root),
                            Node {
                                padding: UiRect::axes(px(6), px(3)),
                                border_radius: BorderRadius::all(px(999)),
                                ..default()
                            },
                            Some(Color::srgba(0.90, 0.70, 0.34, 0.18)),
                            Some(Color::srgba(0.95, 0.74, 0.38, 0.45)),
                            false,
                        );
                        spawn_text(
                            &mut commands,
                            chip,
                            &assets,
                            format!("◆ {short}"),
                            12.0,
                            C_GOLD,
                            false,
                        );
                    }
                }
            }
        }
    }

    // Tutorial visibility.
    let show_tut = screen.chapter_idx == 0
        && !session.endless
        && !profile.profile.tutorial_done
        && !screen.tutorial_dismissed
        && profile.profile.settings.tutorial_hints;
    if let Some(rt) = runtime.as_deref() {
        let desired = if show_tut {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        // Direct query write, change-gated: avoids queueing a Commands::insert
        // (and dirtying the archetype) every frame when visibility is steady.
        if let Ok(mut vis) = tutorial_vis.get_mut(rt.tutorial_panel) {
            if *vis != desired {
                *vis = desired;
            }
        }
    }

    // Inspector rebuild key.
    let sel_b = session
        .selected_building
        .and_then(|id| sim.building_by_id(id));
    let status_bits = sel_b.map_or(0u8, |b| {
        let mut bits = 0u8;
        if sim.is_building_dry(b) {
            bits |= 1;
        }
        if sim.is_protected_by_warden(b) {
            bits |= 2;
        }
        if sim.mill_state(b) == MillState::Tidal {
            bits |= 4;
        }
        if sim.warden_aura_active(b) {
            bits |= 8;
        }
        if matches!(
            sim.peak_building_state(b),
            BuildingState::Flooded | BuildingState::Swamped
        ) {
            bits |= 16;
        }
        if b.kind == BuildingKind::TideMill {
            match sim.peak_mill_state(b) {
                MillState::Tidal => bits |= 32,
                MillState::Flooded => bits |= 64,
                MillState::Low => {}
            }
        }
        bits
    });
    let key: InspectorKey = (
        session.selected_building,
        session.selected_tile,
        session.build_mode,
        sim.phase,
        sim.boons.len(),
        sim.core_hp.ceil() as i32,
        status_bits,
        sim.phase == TidePhase::Low,
        sim.wood.floor() as i32 / 4,
        sim.pearls.floor() as i32 / 4,
        sim.wave_index,
    );
    if *last_key != Some(key) || session.inspector_dirty || hud_dirty.rebuild_inspector {
        *last_key = Some(key);
        if let Ok(root) = inspector_q.single() {
            commands.entity(root).despawn_children();
            build_inspector(&mut commands, root, &assets, &data, &session);
        }
        hud_dirty.rebuild_inspector = false;
    }
}

fn build_inspector(
    commands: &mut Commands,
    root: Entity,
    assets: &GameAssets,
    data: &GameData,
    session: &GameSession,
) {
    let sim = &session.sim;
    if let Some(kind) = session.build_mode {
        let def = data.balance.building(kind);
        spawn_text(
            commands,
            root,
            assets,
            format!("建造 · {}", def.name),
            17.5,
            C_GOLD,
            true,
        );
        spawn_text(
            commands,
            root,
            assets,
            def.desc.clone(),
            12.5,
            C_TEXT,
            false,
        );
        spawn_text(
            commands,
            root,
            assets,
            format!(
                "造价 {} · 左键放置 · Shift 连放 · 右键取消",
                fmt_cost(def.cost.wood, def.cost.pearls)
            ),
            12.5,
            C_GOLD,
            false,
        );
        let tip = match kind {
            BuildingKind::TideMill => {
                "潮汐甜区：地面被淹、脚架干燥 → 产量翻倍。\n青色 = 甜区 · 琥珀色 = 会被淹。"
            }
            BuildingKind::Warden => {
                "镇潮灯以光环保护周围其他建筑；自身被淹则失效，且不能被别的灯保护。"
            }
            BuildingKind::Harpoon | BuildingKind::Mortar => {
                "琥珀色地块会在下次高潮被淹——记得按 R 垫高或让镇潮灯保护。"
            }
            BuildingKind::Shed => "拾木棚产木材；尽量避开会被高潮淹没的低地。",
        };
        spawn_text(commands, root, assets, tip, 12.0, C_MUTED, false);
        return;
    }

    if let Some(b) = session
        .selected_building
        .and_then(|id| sim.building_by_id(id))
    {
        let def = data.balance.building(b.kind);
        let lv = def.level(b.level);
        spawn_text(
            commands,
            root,
            assets,
            format!("{}  Lv.{}", def.name, b.level),
            17.5,
            C_GOLD,
            true,
        );
        let dry =
            sim.is_building_dry(b) || (b.kind == BuildingKind::Warden && sim.warden_aura_active(b));
        let protected = sim.is_protected_by_warden(b);
        let dry_h = sim.building_dry_height(b);
        let status = match b.kind {
            BuildingKind::Warden => {
                if sim.warden_aura_active(b) {
                    format!(
                        "干燥 · 光环半径 {:.2} 格 · 减速 {:.0}%",
                        sim.warden_radius(b),
                        sim.warden_slow(b) * 100.0
                    )
                } else {
                    format!(
                        "被淹没 · 光环失效（干燥高度 {dry_h:.2} < 水位 {:.2}）",
                        sim.water
                    )
                }
            }
            BuildingKind::TideMill => match sim.mill_state(b) {
                MillState::Tidal => format!(
                    "潮汐运转 · 产量翻倍（+{:.2} 潮珠/秒）",
                    sim.production_rates().1
                ),
                MillState::Low => format!(
                    "低潮待机 · 水位漫过基座后进入潮汐运转（{:.2}/秒）",
                    lv.production_base * sim.pearl_multiplier()
                ),
                MillState::Flooded => format!(
                    "被淹没 · 停工（干燥高度 {dry_h:.2} < 水位 {:.2}）",
                    sim.water
                ),
            },
            _ => {
                if dry {
                    format!(
                        "干燥 · 运转中{}（干燥高度 {dry_h:.2} / 水位 {:.2}）",
                        if protected {
                            " · 受镇潮灯保护"
                        } else {
                            ""
                        },
                        sim.water
                    )
                } else {
                    format!(
                        "被淹没 · 停工（干燥高度 {dry_h:.2} < 水位 {:.2}）",
                        sim.water
                    )
                }
            }
        };
        spawn_text(
            commands,
            root,
            assets,
            status,
            12.5,
            if dry { C_TEAL } else { C_CORAL },
            false,
        );
        spawn_text(
            commands,
            root,
            assets,
            format!(
                "垫高 {}/{} · 下次高潮线 {:.2}",
                b.raises,
                def.max_raises,
                sim.current_peak()
            ),
            12.0,
            C_MUTED,
            false,
        );
        let (peak_text, peak_color) = match b.kind {
            BuildingKind::TideMill => match sim.peak_mill_state(b) {
                MillState::Tidal => ("下次高潮：潮汐运转（产量翻倍）".to_string(), C_GOLD),
                MillState::Low => ("下次高潮：低潮待机（可垫高进入甜区）".to_string(), C_MUTED),
                MillState::Flooded => {
                    ("下次高潮：会被淹！按 R 垫高或靠镇潮灯".to_string(), C_CORAL)
                }
            },
            BuildingKind::Warden => match sim.peak_building_state(b) {
                BuildingState::Active => ("下次高潮：光环有效".to_string(), C_TEAL),
                _ => ("下次高潮：会被淹！光环将失效".to_string(), C_CORAL),
            },
            _ => match sim.peak_building_state(b) {
                BuildingState::Flooded | BuildingState::Swamped => {
                    ("下次高潮：会被淹！按 R 垫高或靠镇潮灯".to_string(), C_CORAL)
                }
                BuildingState::Active => {
                    let margin =
                        sim.peak_dry_height(b) - (sim.current_peak() + sim.balance.tide.flood_eps);
                    (format!("下次高潮：安全（余量 +{margin:.2}）"), C_TEAL)
                }
            },
        };
        spawn_text(commands, root, assets, peak_text, 12.0, peak_color, false);
        match b.kind {
            BuildingKind::Shed => {
                spawn_text(
                    commands,
                    root,
                    assets,
                    format!(
                        "木材产量 {:.1}/秒（下一级 {:.1}/秒）",
                        lv.production_base,
                        def.level(b.level + 1).production_base
                    ),
                    12.5,
                    C_TEXT,
                    false,
                );
            }
            BuildingKind::TideMill => {
                spawn_text(
                    commands,
                    root,
                    assets,
                    format!(
                        "低潮 {:.2}/秒 → 潮汐 {:.2}/秒（含加成）",
                        lv.production_base * sim.pearl_multiplier(),
                        lv.production_tidal
                            * (1.0
                                + sim
                                    .boon_value(tiny_isle_core::BoonId::MillSurge)
                                    .unwrap_or(0.0))
                            * sim.pearl_multiplier()
                    ),
                    12.5,
                    C_TEXT,
                    false,
                );
            }
            BuildingKind::Harpoon | BuildingKind::Mortar => {
                let dmg = lv.damage * sim.damage_mult(b.kind);
                let dps = if lv.cooldown > 0.0 {
                    dmg / lv.cooldown
                } else {
                    0.0
                };
                spawn_text(
                    commands,
                    root,
                    assets,
                    format!(
                        "伤害 {dmg:.0} · 射程 {:.2} 格 · 间隔 {:.2}s · DPS≈{dps:.0}",
                        lv.range, lv.cooldown
                    ),
                    12.5,
                    C_TEXT,
                    false,
                );
                if b.kind == BuildingKind::Mortar {
                    spawn_text(
                        commands,
                        root,
                        assets,
                        format!("溅射半径 {:.2} 格 · 50% 破甲", lv.splash_radius),
                        12.0,
                        C_MUTED,
                        false,
                    );
                }
            }
            BuildingKind::Warden => {
                spawn_text(
                    commands,
                    root,
                    assets,
                    "光环：其他建筑 +0.26 干燥高度 · 不保护自己。",
                    12.0,
                    C_MUTED,
                    false,
                );
            }
        }
        let row1 = row(commands, root, 5.0);
        if let Some(cost) = sim.next_upgrade_cost(b) {
            let ok = sim.wood + 1e-3 >= cost.wood && sim.pearls + 1e-3 >= cost.pearls;
            spawn_button(
                commands,
                row1,
                assets,
                &format!("升级 {}木 {}珠", cost.wood.round(), cost.pearls.round()),
                UiAction::UpgradeSelected,
                if ok {
                    BtnStyle::UpgradeBadge
                } else {
                    BtnStyle::Ghost
                },
                130.0,
                31.0,
                12.5,
                true,
            );
        } else {
            spawn_text(commands, row1, assets, "已满级", 12.5, C_DIM, false);
        }
        if let Some(cost) = sim.next_raise_cost(b) {
            let ok = sim.wood + 1e-3 >= cost.wood && sim.pearls + 1e-3 >= cost.pearls;
            spawn_button(
                commands,
                row1,
                assets,
                &format!("垫高 {}木 {}珠", cost.wood.round(), cost.pearls.round()),
                UiAction::RaiseSelected,
                if ok {
                    BtnStyle::Secondary
                } else {
                    BtnStyle::Ghost
                },
                130.0,
                31.0,
                12.5,
                true,
            );
        }
        let row2 = row(commands, root, 4.0);
        let refund = sim.sell_value(b);
        spawn_button(
            commands,
            row2,
            assets,
            &format!("出售 +{:.0}木 +{:.0}珠", refund.wood, refund.pearls),
            UiAction::SellSelected,
            BtnStyle::Danger,
            146.0,
            31.0,
            12.0,
            true,
        );
        if b.kind.is_tower() {
            spawn_button(
                commands,
                row2,
                assets,
                &format!("目标：{}", b.target_mode.label()),
                UiAction::CycleTarget,
                BtnStyle::Ghost,
                114.0,
                31.0,
                12.0,
                true,
            );
        }
        spawn_text(
            commands,
            root,
            assets,
            "快捷键：U 升级 · R 垫高 · X 出售 · T 目标",
            11.5,
            C_DIM,
            false,
        );
        return;
    }

    if let Some(hex) = session.selected_tile {
        if let Some(tile) = sim.map.tile(hex) {
            if tile.is_center {
                spawn_text(
                    commands,
                    root,
                    assets,
                    "潮汐信标（岛心）",
                    17.5,
                    C_GOLD,
                    true,
                );
                spawn_text(
                    commands,
                    root,
                    assets,
                    format!(
                        "核心耐久 {:.0} / {:.0}",
                        sim.core_hp.ceil(),
                        sim.core_max_hp
                    ),
                    13.0,
                    C_TEXT,
                    false,
                );
                spawn_text(
                    commands,
                    root,
                    assets,
                    "岛心永不淹没；海怪抵达会削减耐久。\n撑到最后一潮退潮即通关。",
                    12.0,
                    C_MUTED,
                    false,
                );
                let cost = sim.repair_cost();
                let can = sim.check_repair().is_ok();
                spawn_button(
                    commands,
                    root,
                    assets,
                    &format!(
                        "修补信标 +{:.0}（{:.0}木 {:.0}珠）",
                        sim.balance.tide.repair_amount, cost.wood, cost.pearls
                    ),
                    UiAction::RepairCore,
                    if can {
                        BtnStyle::Primary
                    } else {
                        BtnStyle::Ghost
                    },
                    266.0,
                    32.0,
                    12.5,
                    true,
                );
                spawn_text(
                    commands,
                    root,
                    assets,
                    "只能在低潮时修补，且需要信标受损。",
                    11.5,
                    C_DIM,
                    false,
                );
                return;
            }
            if tile.channel.is_some() {
                spawn_text(commands, root, assets, "潮道", 17.5, C_GOLD, true);
                spawn_text(
                    commands,
                    root,
                    assets,
                    format!(
                        "高度 {:.2} · 海怪沿潮道涌向岛心\n潮道格不可建造；在两侧布置鱼叉塔与潮汐炮。",
                        tile.elevation
                    ),
                    12.5,
                    C_TEXT,
                    false,
                );
                return;
            }
            let level_name = ["浅滩", "滩涂", "台地", "高地"][tile.level as usize];
            let peak = sim.current_peak();
            let eps = sim.balance.tide.flood_eps;
            let will_flood = tile.elevation < peak + eps;
            let now_dry = sim.tile_is_dry_now(hex);
            spawn_text(
                commands,
                root,
                assets,
                format!("空地 · {level_name}"),
                17.5,
                C_GOLD,
                true,
            );
            spawn_text(
                commands,
                root,
                assets,
                format!(
                    "地面高度 {:.2} · 当前水位 {:.2}\n{}",
                    tile.elevation,
                    sim.water,
                    if now_dry {
                        "现在可以建造"
                    } else {
                        "现在被水淹没，退潮后可建"
                    }
                ),
                12.5,
                C_TEXT,
                false,
            );
            spawn_text(
                commands,
                root,
                assets,
                if will_flood {
                    format!("下次高潮线 {peak:.2}：这格会被淹没。\n在此建塔需垫高或由镇潮灯保护。")
                } else {
                    format!("下次高潮线 {peak:.2}：这格安全。")
                },
                12.0,
                if will_flood { C_GOLD } else { C_TEAL },
                false,
            );
            return;
        }
    }

    spawn_text(commands, root, assets, "潮汐手册", 17.5, C_GOLD, true);
    spawn_text(
        commands,
        root,
        assets,
        "· 水高过「干燥高度」→ 被淹：塔停火、磨坊停工。\n· 潮汐磨坊在潮水漫过基座但没顶前产量翻倍。\n· 垫高 +0.26；镇潮灯为周围其他建筑 +0.26 并减速敌人。\n· 退潮时残敌搁浅，撑到退潮结束即守住本潮。",
        12.0,
        C_TEXT,
        false,
    );
    spawn_text(
        commands,
        root,
        assets,
        "点击地块/建筑查看详情 · 低潮点击岛心或按 C 修补信标（15木 8珠） · F1 完整帮助",
        11.5,
        C_DIM,
        false,
    );
}

/// Advances tutorial steps for steps 2 -> 3 -> done and hides/flags completion.
pub fn update_tutorial_progress(
    session: Option<ResMut<GameSession>>,
    mut profile: ResMut<ProfileState>,
) {
    let Some(mut session) = session else { return };
    let (step, has_tower, phase) = {
        let sim = &session.sim;
        (
            session.tutorial_step,
            sim.buildings.iter().any(|b| b.kind.is_tower()),
            sim.phase,
        )
    };
    if step == 2 && has_tower {
        session.tutorial_step = 3;
    }
    if step == 3 && phase != TidePhase::Low {
        session.tutorial_step = 4;
        if !profile.profile.tutorial_done {
            profile.profile.tutorial_done = true;
            profile.dirty = true;
            crate::game::push_banner(
                &mut session,
                "潮汐教学完成",
                "低潮抢建 · 涨潮垫高 · 退潮清场",
                C_GOLD,
                2.6,
            );
        }
    }
}

pub fn cleanup_playing_ui(commands: &mut Commands, roots: &Query<Entity, With<HudRoot>>) {
    for e in roots {
        commands.entity(e).despawn();
    }
    commands.remove_resource::<HudRuntime>();
    commands.insert_resource(UpgradePrompts::default());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hud_stamp_cache_only_changes_on_new_values() {
        let mut cache: Vec<(HudField, u64)> = Vec::new();
        let stamp_a = stamp_pair(qv(12.0, 1.0), qv(1.44, 10.0));
        assert_eq!(cache_stamp(&cache, HudField::Wood), None);
        cache_store(&mut cache, HudField::Wood, stamp_a);
        assert_eq!(cache_stamp(&cache, HudField::Wood), Some(stamp_a));
        // Same displayed values map to the same stamp (no text rebuild).
        assert_eq!(stamp_pair(qv(12.0, 1.0), qv(1.44, 10.0)), stamp_a);
        // A changed resource value updates the stamp for that field only.
        let stamp_b = stamp_pair(qv(13.0, 1.0), qv(1.44, 10.0));
        assert_ne!(stamp_a, stamp_b);
        cache_store(&mut cache, HudField::Wood, stamp_b);
        assert_eq!(cache_stamp(&cache, HudField::Wood), Some(stamp_b));
        assert_eq!(cache_stamp(&cache, HudField::Pearl), None);
        // Quantization ignores sub-display-precision jitter.
        assert_eq!(qv(1.44, 10.0), qv(1.441, 10.0));
    }

    #[test]
    fn reduce_flash_scales_overlay_alpha_and_respects_cap() {
        assert!((flash_alpha(0.32, false) - 0.32).abs() < 1e-6);
        assert!((flash_alpha(0.32, true) - 0.112).abs() < 1e-5);
        // Even a deep pulse stays under the 0.45 overlay cap.
        assert_eq!(flash_alpha(2.0, false), 0.45);
        assert!(flash_alpha(0.32, true) < flash_alpha(0.32, false));
    }

    #[test]
    fn inspector_key_tuple_changes_with_selection_and_resources() {
        let base: InspectorKey = (
            Some(1),
            None,
            None,
            TidePhase::Low,
            0,
            100,
            0,
            true,
            2,
            3,
            0,
        );
        let mut changed = base;
        changed.6 = 1; // status bits (dry / warden / mill state)
        assert_ne!(base, changed);
        let mut selected = base;
        selected.0 = Some(2);
        assert_ne!(base, selected);
        let mut next_wave = base;
        next_wave.10 = 3;
        assert_ne!(base, next_wave);
    }

    #[test]
    fn active_buff_summary_reports_conditional_boons() {
        let balance =
            tiny_isle_core::parse_balance(include_str!("../../../../assets/data/balance.ron"))
                .unwrap();
        let chapters =
            tiny_isle_core::parse_chapters(include_str!("../../../../assets/data/chapters.ron"))
                .unwrap();
        let mut sim =
            tiny_isle_core::Sim::new(&balance, &chapters.chapters[0], "standard", false, 1)
                .unwrap();
        assert_eq!(active_buff_summary(&sim), "");
        sim.boons = vec![
            BoonId::TideResonance,
            BoonId::WhitecapTempo,
            BoonId::LastStand,
        ];
        sim.phase = TidePhase::Peak;
        assert!(active_buff_summary(&sim).contains("潮汐共鸣"));
        sim.phase = TidePhase::Rise;
        sim.rise_elapsed = 1.0;
        let tempo = active_buff_summary(&sim);
        assert!(
            tempo.contains("白浪先机") && tempo.contains("2.0s"),
            "{tempo}"
        );
        sim.phase = TidePhase::Fall;
        sim.core_hp = sim.core_max_hp * 0.3;
        assert!(active_buff_summary(&sim).contains("背水一战"));
    }
}
