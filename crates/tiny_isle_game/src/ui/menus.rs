//! Menu screens (main menu, chapter select, codex) and modal overlays.

use bevy::prelude::*;

use tiny_isle_core::{BuildingKind, EnemyKind, Outcome};

use crate::assets::GameAssets;
use crate::data::{GameData, building_codex_model, building_name, enemy_model, enemy_name};
use crate::save_io::ProfileState;
use crate::state::GameSession;
use crate::state::UiAction;
use crate::state::{CodexTab, Modal, ScreenState};
use crate::ui::theme::*;
use crate::world::UiBlocker;

fn wrap_text(
    commands: &mut Commands,
    parent: Entity,
    assets: &GameAssets,
    text: impl Into<String>,
    size: f32,
    color: Color,
    width: f32,
) -> Entity {
    let e = spawn_text(commands, parent, assets, text, size, color, false);
    commands.entity(e).insert(Node {
        width: px(width),
        ..default()
    });
    e
}

fn spawn_row(commands: &mut Commands, parent: Entity, gap: f32) -> Entity {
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

fn screen_root(commands: &mut Commands) -> Entity {
    commands
        .spawn((
            ScreenUi,
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: percent(100),
                height: percent(100),
                ..default()
            },
        ))
        .id()
}

// ---------------------------------------------------------------------------
// Main menu
// ---------------------------------------------------------------------------

pub fn spawn_main_menu(
    commands: &mut Commands,
    assets: &GameAssets,
    screen: &ScreenState,
    profile: &ProfileState,
) {
    let root = screen_root(commands);
    let panel = spawn_panel(
        commands,
        Some(root),
        Node {
            position_type: PositionType::Absolute,
            left: px(54),
            top: px(56),
            width: px(540),
            bottom: px(56),
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(24)),
            padding: UiRect::axes(px(38), px(34)),
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
            ..default()
        },
        Some(Color::srgba(0.030, 0.065, 0.090, 0.72)),
        Some(Color::srgba(0.85, 0.70, 0.42, 0.38)),
        true,
    );
    spawn_text(commands, panel, assets, "TINY ISLE", 22.0, C_TEAL, true);
    spawn_text(commands, panel, assets, "微缩荒岛", 96.0, C_PEARL, true);
    spawn_text(commands, panel, assets, "潮汐攻防沙盘", 30.0, C_GOLD, true);
    wrap_text(
        commands,
        panel,
        assets,
        "低潮抢地拾贝，涨潮死守高台。\n让潮水替你决定，哪一块土地值得留下。",
        18.0,
        C_MUTED,
        450.0,
    );
    const _: () = ();
    spawn_panel(
        commands,
        Some(panel),
        Node {
            width: percent(100),
            height: px(1),
            margin: UiRect::vertical(px(12)),
            ..default()
        },
        Some(Color::srgba(1.0, 0.86, 0.56, 0.22)),
        None,
        false,
    );
    let has_save = screen.has_snapshot;
    let start_btn = spawn_button(
        commands,
        panel,
        assets,
        "开始航程",
        UiAction::GoChapterSelect,
        BtnStyle::Primary,
        330.0,
        58.0,
        24.0,
        true,
    );
    commands.entity(start_btn).insert(FocusDefault);
    let cont_label = if has_save {
        "继续航程"
    } else {
        "继续航程（无存档）"
    };
    let cont_btn = spawn_button(
        commands,
        panel,
        assets,
        cont_label,
        UiAction::ContinueRun,
        if has_save {
            BtnStyle::Secondary
        } else {
            BtnStyle::Ghost
        },
        330.0,
        54.0,
        21.0,
        true,
    );
    if !has_save {
        commands.entity(cont_btn).insert(FocusSkip);
    }
    spawn_button(
        commands,
        panel,
        assets,
        "潮汐图鉴",
        UiAction::GoCodex,
        BtnStyle::Ghost,
        330.0,
        48.0,
        20.0,
        true,
    );
    spawn_button(
        commands,
        panel,
        assets,
        "设置",
        UiAction::OpenSettings,
        BtnStyle::Ghost,
        330.0,
        48.0,
        20.0,
        true,
    );
    spawn_button(
        commands,
        panel,
        assets,
        "退出游戏",
        UiAction::Quit,
        BtnStyle::Ghost,
        330.0,
        48.0,
        20.0,
        true,
    );
    spawn_panel(
        commands,
        Some(panel),
        Node {
            flex_grow: 1.0,
            ..default()
        },
        None,
        None,
        false,
    );
    let unlocked = profile.profile.unlocked_chapters.len();
    spawn_text(
        commands,
        panel,
        assets,
        format!(
            "已解锁 {unlocked} / 3 座岛屿 · 潮汐馈赠 {} / 15",
            profile.profile.boons_seen.len()
        ),
        15.0,
        C_MUTED,
        false,
    );
    let ver = spawn_text(
        commands,
        root,
        assets,
        "v0.1.0 · Rust + Bevy 0.20 · 原创模型由 Sculta 生成 · 原创合成音频与字体 OFL",
        14.0,
        Color::srgba(0.92, 0.90, 0.84, 0.76),
        false,
    );
    commands.entity(ver).insert(Node {
        position_type: PositionType::Absolute,
        left: px(58),
        bottom: px(24),
        ..default()
    });
}

// ---------------------------------------------------------------------------
// Chapter select
// ---------------------------------------------------------------------------

pub fn spawn_chapter_select(
    commands: &mut Commands,
    assets: &GameAssets,
    data: &GameData,
    screen: &ScreenState,
    profile: &ProfileState,
) {
    let root = screen_root(commands);
    // Header.
    let header = spawn_panel(
        commands,
        Some(root),
        Node {
            position_type: PositionType::Absolute,
            left: px(36),
            top: px(20),
            flex_direction: FlexDirection::Column,
            ..default()
        },
        None,
        None,
        false,
    );
    spawn_text(commands, header, assets, "选择航程", 46.0, C_PEARL, true);
    spawn_text(
        commands,
        header,
        assets,
        "选择一座岛、一档潮汐难度，然后启航。",
        16.0,
        C_MUTED,
        false,
    );
    let back = spawn_button(
        commands,
        root,
        assets,
        "返回主菜单  Esc",
        UiAction::BackToMenu,
        BtnStyle::Ghost,
        176.0,
        42.0,
        18.0,
        true,
    );
    commands.entity(back).insert(Node {
        position_type: PositionType::Absolute,
        right: px(30),
        top: px(28),
        width: px(176),
        height: px(42),
        border: UiRect::all(px(1.5)),
        border_radius: BorderRadius::all(px(10)),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    });
    // Left column cards.
    let col = spawn_panel(
        commands,
        Some(root),
        Node {
            position_type: PositionType::Absolute,
            left: px(32),
            top: px(96),
            width: px(500),
            flex_direction: FlexDirection::Column,
            row_gap: px(12),
            ..default()
        },
        None,
        None,
        false,
    );
    for (i, ch) in data.chapters.chapters.iter().enumerate() {
        let unlocked = profile.profile.is_unlocked(&ch.id);
        let selected = screen.chapter_idx == i;
        let rec = profile.profile.records.get(&ch.id);
        let stars = rec.map_or(0, |r| r.stars);
        let style = if selected {
            BtnStyle::TabActive
        } else {
            BtnStyle::Card
        };
        let colors = style.colors();
        let card = commands
            .spawn((
                bevy::ui_widgets::Button,
                bevy::picking::hover::Hovered::default(),
                ActionButton(UiAction::SelectChapter(i)),
                ButtonPalette(style),
                UiBlocker,
                Node {
                    width: px(500),
                    height: px(150),
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(16)),
                    padding: UiRect::all(px(14)),
                    flex_direction: FlexDirection::Row,
                    column_gap: px(12),
                    ..default()
                },
                BackgroundColor(if selected {
                    Color::srgba(0.10, 0.16, 0.14, 0.94)
                } else {
                    colors.normal
                }),
                BorderColor::all(if selected { C_GOLD } else { colors.border }),
            ))
            .id();
        commands.entity(col).add_child(card);
        spawn_badge(
            commands,
            card,
            assets,
            &format!("0{}", i + 1),
            if unlocked {
                Color::srgba(0.90, 0.70, 0.34, 0.22)
            } else {
                Color::srgba(0.5, 0.5, 0.5, 0.16)
            },
            if unlocked { C_GOLD } else { C_DIM },
            50.0,
            50.0,
        );
        let body = spawn_panel(
            commands,
            Some(card),
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(2),
                width: px(398),
                ..default()
            },
            None,
            None,
            false,
        );
        let title_row = spawn_panel(
            commands,
            Some(body),
            Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: px(10),
                width: percent(100),
                ..default()
            },
            None,
            None,
            false,
        );
        spawn_text(
            commands,
            title_row,
            assets,
            &ch.name,
            28.0,
            if unlocked { C_PEARL } else { C_DIM },
            true,
        );
        spawn_text(
            commands,
            title_row,
            assets,
            &ch.subtitle,
            15.0,
            C_MUTED,
            false,
        );
        let star_str = format!(
            "{}{}{}",
            if stars >= 1 { "★" } else { "☆" },
            if stars >= 2 { "★" } else { "☆" },
            if stars >= 3 { "★" } else { "☆" }
        );
        spawn_text(
            commands,
            body,
            assets,
            format!("{star_str}  最佳 {} 星", stars),
            15.0,
            C_GOLD,
            false,
        );
        wrap_text(
            commands,
            body,
            assets,
            ch.modifier.clone(),
            13.5,
            if unlocked { C_TEXT } else { C_DIM },
            386.0,
        );
        if !unlocked {
            spawn_text(
                commands,
                body,
                assets,
                "未解锁 · 通关上一章后开放",
                14.0,
                C_CORAL,
                false,
            );
        } else {
            let cleared = rec.map_or(0, |r| r.cleared_difficulties.len());
            spawn_text(
                commands,
                body,
                assets,
                format!("8 潮 · 已通关难度 {cleared}/3"),
                13.5,
                C_TEAL,
                false,
            );
        }
    }

    // Difficulty selector.
    let diff_panel = spawn_panel(
        commands,
        Some(root),
        Node {
            position_type: PositionType::Absolute,
            left: px(32),
            top: px(596),
            width: px(500),
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
            padding: UiRect::all(px(12)),
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(16)),
            ..default()
        },
        Some(C_PANEL),
        Some(Color::srgba(0.78, 0.64, 0.38, 0.4)),
        true,
    );
    spawn_section_label(commands, diff_panel, assets, "潮汐难度");
    let drow = spawn_panel(
        commands,
        Some(diff_panel),
        Node {
            flex_direction: FlexDirection::Row,
            column_gap: px(8),
            width: percent(100),
            ..default()
        },
        None,
        None,
        false,
    );
    for (i, diff) in data.balance.difficulties.iter().enumerate() {
        let selected = screen.difficulty_idx == i;
        spawn_button(
            commands,
            drow,
            assets,
            &diff.name,
            UiAction::SelectDifficulty(i),
            if selected {
                BtnStyle::TabActive
            } else {
                BtnStyle::Tab
            },
            154.0,
            40.0,
            18.0,
            true,
        );
    }
    if let Some(diff) = data.balance.difficulties.get(screen.difficulty_idx) {
        wrap_text(
            commands,
            diff_panel,
            assets,
            diff.desc.clone(),
            14.5,
            C_TEXT,
            468.0,
        );
    }
    // Launch buttons.
    let launch_row = spawn_panel(
        commands,
        Some(diff_panel),
        Node {
            flex_direction: FlexDirection::Row,
            column_gap: px(8),
            width: percent(100),
            margin: UiRect::top(px(4)),
            ..default()
        },
        None,
        None,
        false,
    );
    let chapter = &data.chapters.chapters[screen.chapter_idx.min(data.count_chapters() - 1)];
    let unlocked = profile.profile.is_unlocked(&chapter.id);
    let launch_btn = spawn_button(
        commands,
        launch_row,
        assets,
        if unlocked {
            "启航 · 8 潮"
        } else {
            "尚未解锁"
        },
        UiAction::LaunchCampaign,
        if unlocked {
            BtnStyle::Primary
        } else {
            BtnStyle::Ghost
        },
        236.0,
        50.0,
        21.0,
        true,
    );
    commands.entity(launch_btn).insert(FocusDefault);
    let endless_ready = profile.profile.endless_unlocked && unlocked;
    let endless_btn = spawn_button(
        commands,
        launch_row,
        assets,
        if endless_ready {
            "无尽潮汐"
        } else {
            "无尽（通关霜雾屿解锁）"
        },
        UiAction::LaunchEndless,
        if endless_ready {
            BtnStyle::Secondary
        } else {
            BtnStyle::Ghost
        },
        236.0,
        50.0,
        16.5,
        true,
    );
    if !endless_ready {
        commands.entity(endless_btn).insert(FocusSkip);
    }
    let best = profile
        .profile
        .endless_best
        .get(&format!(
            "{}:{}",
            chapter.id,
            data.difficulty_id(screen.difficulty_idx)
        ))
        .copied()
        .unwrap_or(0);
    if best > 0 {
        spawn_text(
            commands,
            diff_panel,
            assets,
            format!("本岛本难度无尽最佳：第 {best} 潮"),
            14.0,
            C_GOLD,
            false,
        );
    }
}

// ---------------------------------------------------------------------------
// Codex
// ---------------------------------------------------------------------------

pub fn spawn_codex(
    commands: &mut Commands,
    assets: &GameAssets,
    data: &GameData,
    screen: &ScreenState,
    profile: &ProfileState,
) {
    let root = screen_root(commands);
    let header = spawn_panel(
        commands,
        Some(root),
        Node {
            position_type: PositionType::Absolute,
            left: px(30),
            top: px(22),
            flex_direction: FlexDirection::Column,
            row_gap: px(0),
            ..default()
        },
        None,
        None,
        false,
    );
    spawn_text(commands, header, assets, "潮汐图鉴", 44.0, C_PEARL, true);
    spawn_text(
        commands,
        header,
        assets,
        "TIDE CODEX · 建筑 / 海怪 / 规则 / 馈赠",
        15.0,
        C_TEAL,
        true,
    );
    let back = spawn_button(
        commands,
        root,
        assets,
        "返回主菜单  Esc",
        UiAction::BackToMenu,
        BtnStyle::Ghost,
        176.0,
        42.0,
        18.0,
        true,
    );
    commands.entity(back).insert(Node {
        position_type: PositionType::Absolute,
        right: px(30),
        top: px(28),
        width: px(176),
        height: px(42),
        border: UiRect::all(px(1.5)),
        border_radius: BorderRadius::all(px(10)),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    });

    // Left panel tabs + list.
    let left = spawn_panel(
        commands,
        Some(root),
        Node {
            position_type: PositionType::Absolute,
            left: px(30),
            top: px(106),
            width: px(300),
            bottom: px(36),
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(18)),
            padding: UiRect::all(px(12)),
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
            ..default()
        },
        Some(Color::srgba(0.030, 0.065, 0.090, 0.72)),
        Some(Color::srgba(0.78, 0.64, 0.38, 0.30)),
        false,
    );
    let tabs = [
        (CodexTab::Buildings, "建筑"),
        (CodexTab::Enemies, "海怪"),
        (CodexTab::TideManual, "潮汐手册"),
        (CodexTab::Boons, "馈赠"),
    ];
    let tab_row1 = spawn_row(commands, left, 6.0);
    for (i, (tab, label)) in tabs.iter().enumerate() {
        if i >= 2 {
            continue;
        }
        let active = screen.codex_tab == *tab;
        let tab_btn = spawn_button(
            commands,
            tab_row1,
            assets,
            label,
            UiAction::CodexTab(*tab),
            if active {
                BtnStyle::TabActive
            } else {
                BtnStyle::Tab
            },
            88.0,
            38.0,
            16.0,
            true,
        );
        if i == 0 {
            commands.entity(tab_btn).insert(FocusDefault);
        }
    }
    let tab_row2 = spawn_row(commands, left, 6.0);
    for (i, (tab, label)) in tabs.iter().enumerate() {
        if i != 2 && i != 3 {
            continue;
        }
        let active = screen.codex_tab == *tab;
        spawn_button(
            commands,
            tab_row2,
            assets,
            label,
            UiAction::CodexTab(*tab),
            if active {
                BtnStyle::TabActive
            } else {
                BtnStyle::Tab
            },
            126.0,
            36.0,
            15.5,
            true,
        );
    }
    match screen.codex_tab {
        CodexTab::Buildings => {
            for (i, kind) in BuildingKind::ALL.iter().enumerate() {
                let active = screen.codex_entry == i;
                spawn_button(
                    commands,
                    left,
                    assets,
                    &format!("◆  {}", building_name(*kind)),
                    UiAction::CodexEntry(i),
                    if active {
                        BtnStyle::TabActive
                    } else {
                        BtnStyle::Card
                    },
                    272.0,
                    42.0,
                    17.5,
                    true,
                );
            }
        }
        CodexTab::Enemies => {
            for (i, kind) in EnemyKind::ALL.iter().enumerate() {
                let active = screen.codex_entry == i;
                spawn_button(
                    commands,
                    left,
                    assets,
                    &format!("◆  {}", enemy_name(*kind)),
                    UiAction::CodexEntry(i),
                    if active {
                        BtnStyle::TabActive
                    } else {
                        BtnStyle::Card
                    },
                    272.0,
                    42.0,
                    17.5,
                    true,
                );
            }
        }
        _ => {}
    }
    wrap_text(
        commands,
        left,
        assets,
        "提示：中间模型缓慢旋转展示。\n低潮抢建 · 涨潮垫高 · 退潮清场。",
        13.5,
        C_MUTED,
        270.0,
    );

    // Right info panel.
    let info = spawn_panel(
        commands,
        Some(root),
        Node {
            position_type: PositionType::Absolute,
            right: px(30),
            top: px(130),
            width: px(470),
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(18)),
            padding: UiRect::all(px(18)),
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
            ..default()
        },
        Some(C_PANEL),
        Some(Color::srgba(0.78, 0.64, 0.38, 0.42)),
        true,
    );
    match screen.codex_tab {
        CodexTab::Buildings => {
            let kind = BuildingKind::ALL[screen.codex_entry % BuildingKind::ALL.len()];
            let def = data.balance.building(kind);
            let lv = def.level(3);
            spawn_text(commands, info, assets, def.name.clone(), 34.0, C_GOLD, true);
            spawn_text(
                commands,
                info,
                assets,
                "可建造建筑 · Lv.3 精英形态预览",
                14.0,
                C_TEAL,
                false,
            );
            wrap_text(
                commands,
                info,
                assets,
                def.desc.clone(),
                16.0,
                C_TEXT,
                430.0,
            );
            let mut stats = format!(
                "造价：{}\n升级：Lv2 {}  /  Lv3 {}\n垫高：{}（每次 +0.26 干燥高度，最多 2 次）\n",
                fmt_cost(def.cost.wood, def.cost.pearls),
                fmt_cost(def.upgrade_costs[0].wood, def.upgrade_costs[0].pearls),
                fmt_cost(def.upgrade_costs[1].wood, def.upgrade_costs[1].pearls),
                fmt_cost(def.raise_cost.wood, def.raise_cost.pearls),
            );
            match kind {
                BuildingKind::Shed => {
                    stats.push_str(&format!(
                        "Lv1/2/3 木材产量：{:.1} / {:.1} / {:.1} 每秒",
                        def.level(1).production_base,
                        def.level(2).production_base,
                        def.level(3).production_base
                    ));
                }
                BuildingKind::TideMill => {
                    stats.push_str(&format!(
                        "自带宽脚 +0.26。低潮 {:.2}/{:.2}/{:.2} 潮珠每秒；潮汐运转 {:.2}/{:.2}/{:.2} 潮珠每秒。",
                        def.level(1).production_base,
                        def.level(2).production_base,
                        def.level(3).production_base,
                        def.level(1).production_tidal,
                        def.level(2).production_tidal,
                        def.level(3).production_tidal
                    ));
                }
                BuildingKind::Harpoon => {
                    stats.push_str(&format!(
                        "Lv3：伤害 {:.0} · 射程 {:.2} 格 · 间隔 {:.2}s · 攻速 DPS≈{:.0}",
                        lv.damage,
                        lv.range,
                        lv.cooldown,
                        lv.damage / lv.cooldown
                    ));
                }
                BuildingKind::Mortar => {
                    stats.push_str(&format!(
                        "Lv3：伤害 {:.0} · 射程 {:.2} 格 · 间隔 {:.2}s · 溅射 {:.2} 格 · 50% 破甲",
                        lv.damage, lv.range, lv.cooldown, lv.splash_radius
                    ));
                }
                BuildingKind::Warden => {
                    stats.push_str(&format!(
                        "Lv3：光环半径 {:.2} 格 · 敌人减速 {:.0}% · 为其他建筑 +0.26 干燥高度（不保护自己）",
                        lv.aura_radius,
                        lv.slow_pct * 100.0
                    ));
                }
            }
            wrap_text(commands, info, assets, stats, 15.0, C_TEXT, 430.0);
            spawn_text(
                commands,
                info,
                assets,
                format!("模型：{}", building_codex_model(kind)),
                13.0,
                C_DIM,
                false,
            );
        }
        CodexTab::Enemies => {
            let kind = EnemyKind::ALL[screen.codex_entry % EnemyKind::ALL.len()];
            let def = data.balance.enemy(kind);
            spawn_text(commands, info, assets, def.name.clone(), 34.0, C_GOLD, true);
            spawn_text(
                commands,
                info,
                assets,
                format!("模型：{}", enemy_model(kind)),
                13.0,
                C_DIM,
                false,
            );
            wrap_text(
                commands,
                info,
                assets,
                def.desc.clone(),
                16.0,
                C_TEXT,
                430.0,
            );
            let mut stats = format!(
                "基础生命 {:.0} · 速度 {:.2} 格/秒 · 护甲 {:.0}% · 核心伤害 {:.0} · 赏金 {:.0} 珠",
                def.hp,
                def.speed,
                def.armor * 100.0,
                def.core_damage,
                def.bounty
            );
            if def.heal_amount > 0.0 {
                stats.push_str(&format!(
                    "\n治疗：每 {:.1}s 为 {:.1} 格内友军恢复 {:.0} 生命",
                    def.heal_interval, def.heal_radius, def.heal_amount
                ));
            }
            if def.split_at_half {
                stats.push_str(&format!(
                    "\n半血分裂：{} 只潮蟹；搁浅伤害 ×{:.1}",
                    def.split_count, def.strand_resist
                ));
            }
            if def.slow_immune {
                stats.push_str("\n免疫减速效果（镇潮灯 / 搁浅减速），但仍会受到搁浅伤害。");
            }
            wrap_text(commands, info, assets, stats, 15.0, C_TEXT, 430.0);
        }
        CodexTab::TideManual => {
            spawn_text(commands, info, assets, "潮汐手册", 34.0, C_GOLD, true);
            wrap_text(
                commands,
                info,
                assets,
                "【水位与干燥高度】\n地块高度：浅滩 0.12 / 滩涂 0.38 / 台地 0.64 / 高地 0.92，岛心 1.06 永不淹。\n水位 + 0.015 ≥ 建筑干燥高度 → 被淹没：塔停火、磨坊停工、镇潮灯失效。\n\n【潮汐阶段】\n低潮 16 秒（首潮 22 秒）：可建造、修补信标、抢收滩涂。\n涨潮 8 秒：海怪从 4 条潮道入口登陆；海怪沿固定潮道走向岛心。\n高潮 16 秒：水位停在本次高潮线，压力最大。\n退潮 7 秒：残敌搁浅（减速并持续掉血），退潮结束仍未死的被浪卷走，本潮守住。\n\n【关键手段】\n垫高：每次 +0.26，最多 2 次；被淹也能升级/垫高/出售。\n潮汐磨坊：脚架 +0.26；水位高过地面但未没顶 → 潮汐运转，产量翻倍。\n镇潮灯：为范围内其他建筑 +0.26，并减速敌人；不能被别的灯保护。\n退潮号角：冷却 40 秒，强制退潮 4.5 秒并让全体敌人搁浅。\n\n【星星评价】\n通关时信标耐久 ≥80% 三星，≥50% 二星，其余一星。",
                15.0,
                C_TEXT,
                430.0,
            );
        }
        CodexTab::Boons => {
            spawn_text(commands, info, assets, "潮汐馈赠", 34.0, C_GOLD, true);
            spawn_text(
                commands,
                info,
                assets,
                "每波退潮后三选一，每种限一次",
                14.0,
                C_TEAL,
                false,
            );
            for b in &data.balance.boons {
                let seen = profile.profile.boons_seen.contains(&b.id);
                let line = if seen {
                    format!("◆ {}：{}", b.name, b.desc)
                } else {
                    format!("◇ 未发现的馈赠：{}", b.desc.replace(&b.name, "？？？"))
                };
                wrap_text(
                    commands,
                    info,
                    assets,
                    if seen {
                        line
                    } else {
                        format!("◇ ？？？：{}", "在航程中遇见后解锁说明。")
                    },
                    14.5,
                    if seen { C_TEXT } else { C_DIM },
                    430.0,
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Modals
// ---------------------------------------------------------------------------

pub fn spawn_modal(
    commands: &mut Commands,
    assets: &GameAssets,
    data: &GameData,
    screen: &ScreenState,
    profile: &ProfileState,
    session: Option<&GameSession>,
) {
    match &screen.modal {
        Modal::None => {}
        Modal::Pause => spawn_pause_modal(commands, assets, screen),
        Modal::Settings { from_pause } => {
            spawn_settings_modal(commands, assets, profile, *from_pause)
        }
        Modal::Help { .. } => spawn_help_modal(commands, assets, screen),
        Modal::Boon => {
            if let Some(session) = session {
                spawn_boon_modal(commands, assets, data, session);
            }
        }
        Modal::Result => spawn_result_modal(commands, assets, data, screen, profile),
    }
}

fn modal_panel(commands: &mut Commands, backdrop: Entity, width: f32, row_gap: f32) -> Entity {
    let panel = commands
        .spawn((
            Node {
                width: px(width),
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(22)),
                padding: UiRect::all(px(26)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(row_gap),
                ..default()
            },
            BackgroundColor(C_PANEL_SOLID),
            BorderColor::all(Color::srgba(0.85, 0.70, 0.42, 0.55)),
            UiBlocker,
        ))
        .id();
    commands.entity(backdrop).add_child(panel);
    panel
}

fn spawn_pause_modal(commands: &mut Commands, assets: &GameAssets, _screen: &ScreenState) {
    let backdrop = spawn_modal_backdrop(commands, 0.55);
    let panel = modal_panel(commands, backdrop, 430.0, 10.0);
    spawn_text(commands, panel, assets, "暂停", 48.0, C_PEARL, true);
    spawn_text(
        commands,
        panel,
        assets,
        "潮水会等你，但不会等你太久。",
        16.0,
        C_MUTED,
        false,
    );
    let resume_btn = spawn_button(
        commands,
        panel,
        assets,
        "继续对局",
        UiAction::Resume,
        BtnStyle::Primary,
        320.0,
        52.0,
        21.0,
        true,
    );
    commands.entity(resume_btn).insert(FocusDefault);
    spawn_button(
        commands,
        panel,
        assets,
        "重新开始",
        UiAction::RestartRun,
        BtnStyle::Secondary,
        320.0,
        46.0,
        19.0,
        true,
    );
    spawn_button(
        commands,
        panel,
        assets,
        "设置",
        UiAction::OpenSettings,
        BtnStyle::Ghost,
        320.0,
        44.0,
        18.0,
        true,
    );
    spawn_button(
        commands,
        panel,
        assets,
        "操作与规则",
        UiAction::OpenHelp,
        BtnStyle::Ghost,
        320.0,
        44.0,
        18.0,
        true,
    );
    spawn_button(
        commands,
        panel,
        assets,
        "返回主菜单（保留进度）",
        UiAction::BackToMenu,
        BtnStyle::Ghost,
        320.0,
        44.0,
        17.0,
        true,
    );
}

fn cycle_label(cur: f32, options: &[f32], labels: &[&str]) -> &'static str {
    let _ = (cur, options, labels);
    ""
}

fn spawn_settings_modal(
    commands: &mut Commands,
    assets: &GameAssets,
    profile: &ProfileState,
    from_pause: bool,
) {
    let s = &profile.profile.settings;
    let backdrop = spawn_modal_backdrop(commands, 0.62);
    let panel = modal_panel(commands, backdrop, 560.0, 9.0);
    spawn_text(commands, panel, assets, "设置", 44.0, C_PEARL, true);
    let pct = |v: f32| format!("{:.0}%", (v * 100.0).round());
    let quality_label = match s.quality.as_str() {
        "low" => "流畅",
        "balanced" => "均衡",
        _ => "极致",
    };
    let rows: [(&str, String, UiAction); 9] = [
        ("总音量", pct(s.master_volume), UiAction::CycleMaster),
        ("音乐音量", pct(s.music_volume), UiAction::CycleMusic),
        ("音效音量", pct(s.sfx_volume), UiAction::CycleSfx),
        (
            "画质预设",
            quality_label.to_string(),
            UiAction::CycleQuality,
        ),
        (
            "窗口模式",
            if s.fullscreen {
                "无边框全屏"
            } else {
                "窗口"
            }
            .to_string(),
            UiAction::ToggleFullscreen,
        ),
        (
            "界面字号",
            crate::ui::ui_scale_label(s.ui_scale).to_string(),
            UiAction::CycleUiScale,
        ),
        (
            "减弱闪烁",
            if s.reduce_flash { "开" } else { "关" }.to_string(),
            UiAction::ToggleReduceFlash,
        ),
        (
            "镜头震动",
            if s.camera_shake { "开" } else { "关" }.to_string(),
            UiAction::ToggleShake,
        ),
        (
            "教学提示",
            if s.tutorial_hints { "开" } else { "关" }.to_string(),
            UiAction::ToggleTutorialHints,
        ),
    ];
    let list = spawn_panel(
        commands,
        Some(panel),
        Node {
            width: px(500),
            flex_direction: FlexDirection::Column,
            row_gap: px(5),
            ..default()
        },
        None,
        None,
        false,
    );
    for (label, value, action) in rows {
        let r = spawn_panel(
            commands,
            Some(list),
            Node {
                width: percent(100),
                height: px(40),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                padding: UiRect::horizontal(px(6)),
                border: UiRect::bottom(px(1)),
                border_radius: BorderRadius::all(px(0)),
                ..default()
            },
            Some(Color::srgba(1.0, 1.0, 1.0, 0.025)),
            None,
            false,
        );
        spawn_text(commands, r, assets, label, 18.5, C_TEXT, false);
        spawn_button(
            commands,
            r,
            assets,
            &value,
            action.clone(),
            BtnStyle::Secondary,
            168.0,
            32.0,
            15.5,
            true,
        );
    }
    spawn_text(
        commands,
        panel,
        assets,
        "提示：F11 全屏 · 方向键/Enter 可操作菜单 · 对局中按 1–5 建造。",
        13.5,
        C_MUTED,
        false,
    );
    let close_action = if from_pause {
        UiAction::BackToPause
    } else {
        UiAction::CloseModal
    };
    spawn_button(
        commands,
        panel,
        assets,
        "完成",
        close_action,
        BtnStyle::Primary,
        220.0,
        46.0,
        20.0,
        true,
    );
}

fn spawn_help_modal(commands: &mut Commands, assets: &GameAssets, _screen: &ScreenState) {
    let backdrop = spawn_modal_backdrop(commands, 0.62);
    let panel = modal_panel(commands, backdrop, 820.0, 10.0);
    spawn_text(
        commands,
        panel,
        assets,
        "潮汐手册 · 操作与规则",
        40.0,
        C_PEARL,
        true,
    );
    let grid = spawn_panel(
        commands,
        Some(panel),
        Node {
            width: percent(100),
            flex_direction: FlexDirection::Row,
            column_gap: px(22),
            ..default()
        },
        None,
        None,
        false,
    );
    let left = spawn_panel(
        commands,
        Some(grid),
        Node {
            width: px(370),
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            ..default()
        },
        None,
        None,
        false,
    );
    let right = spawn_panel(
        commands,
        Some(grid),
        Node {
            width: px(370),
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            ..default()
        },
        None,
        None,
        false,
    );
    spawn_section_label(commands, left, assets, "操作");
    wrap_text(
        commands,
        left,
        assets,
        "左键：选择地块 / 建造 / 拾取\n点击屋顶金色 ↑：立即升级\n1–5：选择建筑（再按一次取消）\nU / R / X：升级 / 垫高 / 出售\nT：切换目标优先级（最前/最强/最近）\nB：退潮号角\nC：低潮修补信标（也可点击岛心）\nEnter：低潮时提前迎潮\n- / =：调整 1× / 2× / 3× 速度\n空格：暂停与继续\n菜单/弹窗：方向键或 Tab 选按钮，Enter / 空格确认\n右键拖动：环绕沙盘；右键单击：取消\nWASD / 方向键：平移，滚轮：缩放\nQ / E：旋转，F1：打开/关闭本页\nF11：窗口 / 无边框全屏\n馈赠三选一：点击或按 1 / 2 / 3\nEsc：取消选择 / 暂停",
        16.5,
        C_TEXT,
        360.0,
    );
    spawn_section_label(commands, right, assets, "规则速览");
    wrap_text(
        commands,
        right,
        assets,
        "· 水位高过建筑干燥高度 → 被淹：塔停火、磨坊停工、镇潮灯失效。\n· 建筑不会被摧毁；水退后自动恢复。\n· 新建筑只能放在露出的地块上；升级/垫高/出售随时可做。\n· 垫高每次 +0.26（最多 2 次）；镇潮灯为周围其他建筑 +0.26 并减速敌人。\n· 潮汐磨坊在水漫过基座但未没顶时产量翻倍。\n· 退潮时残敌搁浅持续掉血；退潮结束被浪卷走并结算本潮。\n· 每波退潮后三选一「潮汐馈赠」，只强化已有规则。\n· 核心耐久归零即败；撑到最后一潮退潮即通关。\n· 星星：耐久 ≥80% 三星，≥50% 二星。",
        16.0,
        C_TEXT,
        360.0,
    );
    spawn_button(
        commands,
        panel,
        assets,
        "知道了",
        UiAction::CloseModal,
        BtnStyle::Primary,
        220.0,
        46.0,
        20.0,
        true,
    );
}

fn spawn_boon_modal(
    commands: &mut Commands,
    assets: &GameAssets,
    data: &GameData,
    session: &GameSession,
) {
    let backdrop = spawn_modal_backdrop(commands, 0.64);
    let panel = modal_panel(commands, backdrop, 1040.0, 12.0);
    spawn_text(
        commands,
        panel,
        assets,
        "退潮馈赠 · 三选一",
        44.0,
        C_GOLD,
        true,
    );
    spawn_text(
        commands,
        panel,
        assets,
        "潮水退去，留下一点馈赠。点击卡牌或按 1 / 2 / 3，选择一枚改变本局潮汐规则。",
        17.0,
        C_MUTED,
        false,
    );
    let row = spawn_panel(
        commands,
        Some(panel),
        Node {
            width: percent(100),
            flex_direction: FlexDirection::Row,
            column_gap: px(14),
            justify_content: JustifyContent::Center,
            margin: UiRect::top(px(8)),
            ..default()
        },
        None,
        None,
        false,
    );
    let offers = &session.sim.boon_offers;
    for (i, id) in offers.iter().enumerate() {
        let Some(def) = data.balance.boons.iter().find(|b| b.id == *id) else {
            continue;
        };
        let colors = BtnStyle::Card.colors();
        let card = commands
            .spawn((
                bevy::ui_widgets::Button,
                bevy::picking::hover::Hovered::default(),
                ActionButton(UiAction::ChooseBoon(i)),
                ButtonPalette(BtnStyle::Card),
                UiBlocker,
                Node {
                    width: px(304),
                    height: px(300),
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(18)),
                    padding: UiRect::all(px(18)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(10),
                    ..default()
                },
                BackgroundColor(colors.normal),
                BorderColor::all(colors.border),
            ))
            .id();
        commands.entity(row).add_child(card);
        spawn_badge(
            commands,
            card,
            assets,
            "◆ 潮汐馈赠",
            Color::srgba(0.90, 0.70, 0.34, 0.18),
            C_GOLD,
            120.0,
            28.0,
        );
        spawn_text(commands, card, assets, &def.name, 28.0, C_PEARL, true);
        wrap_text(commands, card, assets, &def.desc, 18.0, C_TEXT, 252.0);
        spawn_text(
            commands,
            card,
            assets,
            format!("点击选择 · 数字键 {}", i + 1),
            14.0,
            C_MUTED,
            false,
        );
    }
}

fn spawn_result_modal(
    commands: &mut Commands,
    assets: &GameAssets,
    data: &GameData,
    screen: &ScreenState,
    profile: &ProfileState,
) {
    let backdrop = spawn_modal_backdrop(commands, 0.70);
    let panel = modal_panel(commands, backdrop, 760.0, 10.0);
    let Some(res) = &screen.last_result else {
        spawn_button(
            commands,
            panel,
            assets,
            "返回主菜单",
            UiAction::ResultToMenu,
            BtnStyle::Primary,
            260.0,
            48.0,
            20.0,
            true,
        );
        return;
    };
    let chapter = &data.chapters.chapters[res.chapter_idx.min(data.count_chapters() - 1)];
    let victory = res.outcome == Outcome::Victory;
    let title = if victory {
        "航程完成"
    } else {
        "信标熄灭"
    };
    spawn_text(
        commands,
        panel,
        assets,
        title,
        58.0,
        if victory { C_GOLD } else { C_CORAL },
        true,
    );
    spawn_text(
        commands,
        panel,
        assets,
        format!(
            "{} · {} · {}",
            chapter.name,
            data.difficulty_id(res.difficulty_idx),
            if res.endless {
                format!("无尽潮汐 第 {} 潮", res.wave)
            } else {
                format!("第 {} / 8 潮", res.wave)
            }
        ),
        19.0,
        C_MUTED,
        false,
    );
    if !res.endless && victory {
        let star_str = format!(
            "{}{}{}",
            if res.stars >= 1 { "★" } else { "☆" },
            if res.stars >= 2 { "★" } else { "☆" },
            if res.stars >= 3 { "★" } else { "☆" }
        );
        spawn_text(commands, panel, assets, star_str, 46.0, C_GOLD, false);
        spawn_text(
            commands,
            panel,
            assets,
            format!(
                "核心耐久 {:.0}% · 达成 {} 星",
                res.core_fraction * 100.0,
                res.stars
            ),
            16.0,
            C_TEXT,
            false,
        );
    } else if res.endless {
        spawn_text(
            commands,
            panel,
            assets,
            format!(
                "本局抵达第 {} 潮 · 清场 {} 波",
                res.wave,
                res.wave.saturating_sub(1)
            ),
            22.0,
            C_GOLD,
            true,
        );
    }
    let stats = spawn_panel(
        commands,
        Some(panel),
        Node {
            width: px(640),
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::Center,
            column_gap: px(26),
            padding: UiRect::axes(px(16), px(10)),
            border_radius: BorderRadius::all(px(14)),
            margin: UiRect::vertical(px(4)),
            ..default()
        },
        Some(Color::srgba(1.0, 1.0, 1.0, 0.045)),
        Some(Color::srgba(1.0, 1.0, 1.0, 0.10)),
        false,
    );
    for (label, value) in [
        ("击杀", format!("{}", res.kills)),
        ("漏怪", format!("{}", res.leaks)),
        ("建造", format!("{}", res.built)),
        ("用时", format!("{:.0}s", res.seconds)),
    ] {
        let cell = spawn_panel(
            commands,
            Some(stats),
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(2),
                width: px(120),
                ..default()
            },
            None,
            None,
            false,
        );
        spawn_text(commands, cell, assets, value, 26.0, C_PEARL, true);
        spawn_text(commands, cell, assets, label, 14.0, C_MUTED, false);
    }
    if let Some(next) = &res.unlocked_chapter {
        if let Some(ch) = data.chapters.chapter(next) {
            spawn_text(
                commands,
                panel,
                assets,
                format!("新航程解锁：{}", ch.name),
                20.0,
                C_TEAL,
                true,
            );
        }
    }
    if victory && !res.endless && res.chapter_idx + 1 >= data.count_chapters() {
        spawn_text(
            commands,
            panel,
            assets,
            "无尽潮汐已解锁 · 可在章节选择中继续冲潮",
            19.0,
            C_TEAL,
            true,
        );
    }
    if !res.boons.is_empty() {
        let names: Vec<String> = res
            .boons
            .iter()
            .filter_map(|id| {
                data.balance
                    .boons
                    .iter()
                    .find(|b| b.id == *id)
                    .map(|b| b.name.clone())
            })
            .collect();
        wrap_text(
            commands,
            panel,
            assets,
            format!("本局馈赠：{}", names.join(" / ")),
            14.5,
            C_MUTED,
            640.0,
        );
    }
    let row = spawn_panel(
        commands,
        Some(panel),
        Node {
            flex_direction: FlexDirection::Row,
            column_gap: px(10),
            margin: UiRect::top(px(6)),
            ..default()
        },
        None,
        None,
        false,
    );
    let has_next = victory
        && !res.endless
        && res.unlocked_chapter.is_some()
        && profile.profile.is_unlocked(
            &data.chapters.chapters[(res.chapter_idx + 1).min(data.count_chapters() - 1)].id,
        );
    if has_next {
        spawn_button(
            commands,
            row,
            assets,
            "下一章",
            UiAction::NextChapter,
            BtnStyle::Primary,
            180.0,
            48.0,
            20.0,
            true,
        );
    }
    spawn_button(
        commands,
        row,
        assets,
        "再来一次",
        UiAction::PlayAgain,
        BtnStyle::Secondary,
        180.0,
        48.0,
        20.0,
        true,
    );
    spawn_button(
        commands,
        row,
        assets,
        "返回主菜单",
        UiAction::ResultToMenu,
        BtnStyle::Ghost,
        180.0,
        48.0,
        20.0,
        true,
    );
    let _ = (&cycle_label, BuildingKind::Shed);
}
