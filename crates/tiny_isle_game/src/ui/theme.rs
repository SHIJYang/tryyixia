//! Design tokens and reusable UI builder helpers (Bevy 0.20 headless widgets).

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::Button as WidgetButton;

use crate::assets::GameAssets;
use crate::state::UiAction;
use crate::world::UiBlocker;

// Palette --------------------------------------------------------------------
pub const C_PANEL: Color = Color::srgba(0.043, 0.082, 0.112, 0.90);
pub const C_PANEL_SOLID: Color = Color::srgba(0.050, 0.090, 0.122, 0.97);
pub const C_TEXT: Color = Color::srgb(0.95, 0.91, 0.83);
pub const C_MUTED: Color = Color::srgb(0.64, 0.72, 0.74);
pub const C_DIM: Color = Color::srgb(0.42, 0.50, 0.54);
pub const C_GOLD: Color = Color::srgb(0.95, 0.74, 0.38);
pub const C_TEAL: Color = Color::srgb(0.36, 0.83, 0.78);
pub const C_CORAL: Color = Color::srgb(0.94, 0.44, 0.36);
pub const C_GREEN: Color = Color::srgb(0.52, 0.84, 0.50);
pub const C_PEARL: Color = Color::srgb(0.97, 0.93, 0.82);

/// Visual variants for buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BtnStyle {
    Primary,
    Secondary,
    Ghost,
    Danger,
    Card,
    BuildCard,
    Tab,
    TabActive,
    UpgradeBadge,
}

#[derive(Clone, Copy, Debug)]
pub struct BtnColors {
    pub normal: Color,
    pub hover: Color,
    pub pressed: Color,
    pub border: Color,
    pub hover_border: Color,
}

impl BtnStyle {
    pub fn colors(self) -> BtnColors {
        match self {
            BtnStyle::Primary => BtnColors {
                normal: Color::srgb(0.16, 0.42, 0.40),
                hover: Color::srgb(0.21, 0.54, 0.50),
                pressed: Color::srgb(0.12, 0.32, 0.31),
                border: Color::srgb(0.62, 0.86, 0.76),
                hover_border: Color::srgb(0.95, 0.86, 0.58),
            },
            BtnStyle::Secondary => BtnColors {
                normal: Color::srgba(0.10, 0.17, 0.22, 0.95),
                hover: Color::srgb(0.15, 0.26, 0.32),
                pressed: Color::srgb(0.08, 0.14, 0.18),
                border: Color::srgba(0.50, 0.62, 0.64, 0.7),
                hover_border: Color::srgb(0.95, 0.74, 0.38),
            },
            BtnStyle::Ghost => BtnColors {
                normal: Color::srgba(1.0, 1.0, 1.0, 0.04),
                hover: Color::srgba(1.0, 1.0, 1.0, 0.12),
                pressed: Color::srgba(1.0, 1.0, 1.0, 0.08),
                border: Color::srgba(1.0, 1.0, 1.0, 0.18),
                hover_border: Color::srgba(1.0, 0.84, 0.5, 0.8),
            },
            BtnStyle::Danger => BtnColors {
                normal: Color::srgba(0.36, 0.13, 0.12, 0.94),
                hover: Color::srgb(0.52, 0.19, 0.16),
                pressed: Color::srgb(0.28, 0.10, 0.09),
                border: Color::srgb(0.90, 0.46, 0.38),
                hover_border: Color::srgb(1.0, 0.72, 0.60),
            },
            BtnStyle::Card => BtnColors {
                normal: Color::srgba(0.062, 0.105, 0.14, 0.94),
                hover: Color::srgba(0.10, 0.18, 0.23, 0.98),
                pressed: Color::srgba(0.05, 0.09, 0.12, 0.98),
                border: Color::srgba(0.45, 0.58, 0.62, 0.55),
                hover_border: Color::srgb(0.95, 0.74, 0.38),
            },
            BtnStyle::BuildCard => BtnColors {
                normal: Color::srgba(0.060, 0.105, 0.138, 0.93),
                hover: Color::srgba(0.105, 0.185, 0.235, 0.97),
                pressed: Color::srgba(0.05, 0.09, 0.12, 0.98),
                border: Color::srgba(0.42, 0.56, 0.60, 0.55),
                hover_border: Color::srgb(0.95, 0.74, 0.38),
            },
            BtnStyle::Tab => BtnColors {
                normal: Color::srgba(1.0, 1.0, 1.0, 0.03),
                hover: Color::srgba(1.0, 1.0, 1.0, 0.09),
                pressed: Color::srgba(1.0, 1.0, 1.0, 0.06),
                border: Color::srgba(1.0, 1.0, 1.0, 0.10),
                hover_border: Color::srgba(1.0, 0.84, 0.5, 0.6),
            },
            BtnStyle::TabActive => BtnColors {
                normal: Color::srgba(0.150, 0.140, 0.100, 0.96),
                hover: Color::srgba(0.200, 0.185, 0.130, 0.98),
                pressed: Color::srgba(0.120, 0.110, 0.080, 0.98),
                border: Color::srgb(0.95, 0.74, 0.38),
                hover_border: Color::srgb(1.0, 0.86, 0.55),
            },
            BtnStyle::UpgradeBadge => BtnColors {
                normal: Color::srgb(0.955, 0.745, 0.365),
                hover: Color::srgb(1.0, 0.845, 0.50),
                pressed: Color::srgb(0.82, 0.60, 0.26),
                border: Color::srgb(1.0, 0.92, 0.72),
                hover_border: Color::srgb(1.0, 0.98, 0.90),
            },
        }
    }
}

/// Text colour used on golden upgrade badges and highlighted upgrade buttons.
pub const C_ON_GOLD: Color = Color::srgb(0.16, 0.10, 0.03);

#[derive(Component, Clone, Copy, Debug)]
pub struct ButtonPalette(pub BtnStyle);

/// Marks all clickable action buttons.
#[derive(Component, Clone, Debug)]
pub struct ActionButton(pub UiAction);

/// Preferred initial keyboard-focus target when a screen or modal opens.
#[derive(Component, Default, Clone, Copy)]
pub struct FocusDefault;

/// Excluded from keyboard focus (e.g. a locked/empty menu slot) while still
/// keeping its mouse click feedback.
#[derive(Component, Default, Clone, Copy)]
pub struct FocusSkip;

/// Marker for screen-level UI roots.
#[derive(Component)]
pub struct ScreenUi;

/// Marker for modal roots.
#[derive(Component)]
pub struct ModalUi;

/// Marker for decorative background nodes that should not block world input.
#[derive(Component)]
pub struct NoBlock;

/// Spawns an empty Node with optional background/border and optional parent.
pub fn spawn_panel(
    commands: &mut Commands,
    parent: Option<Entity>,
    node: Node,
    bg: Option<Color>,
    border: Option<Color>,
    marker_blk: bool,
) -> Entity {
    let mut e = commands.spawn((Node { ..node }, NoBlock));
    if let Some(c) = bg {
        e.insert(BackgroundColor(c));
    }
    if let Some(c) = border {
        e.insert(BorderColor::all(c));
    }
    if marker_blk {
        e.insert(UiBlocker);
    }
    let id = e.id();
    if let Some(p) = parent {
        commands.entity(p).add_child(id);
    }
    id
}

/// Spawns a text child.
#[allow(clippy::too_many_arguments)]
pub fn spawn_text(
    commands: &mut Commands,
    parent: Entity,
    assets: &GameAssets,
    text: impl Into<String>,
    size: f32,
    color: Color,
    title_font: bool,
) -> Entity {
    let font: Handle<Font> = if title_font {
        assets.title_font.clone()
    } else {
        assets.body_font.clone()
    };
    let e = commands
        .spawn((
            Text::new(text),
            TextFont {
                font: font.into(),
                font_size: FontSize::Px(size),
                ..default()
            },
            TextColor(color),
        ))
        .id();
    commands.entity(parent).add_child(e);
    e
}

/// Spawns a text node with an optional background pill (useful for badges).
pub fn spawn_badge(
    commands: &mut Commands,
    parent: Entity,
    assets: &GameAssets,
    label: &str,
    bg: Color,
    fg: Color,
    width: f32,
    height: f32,
) -> Entity {
    let id = spawn_panel(
        commands,
        Some(parent),
        Node {
            width: px(width),
            height: px(height),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(px(height * 0.5)),
            flex_shrink: 0.0,
            ..default()
        },
        Some(bg),
        None,
        false,
    );
    spawn_text(commands, id, assets, label, height * 0.58, fg, false);
    id
}

/// Core button builder returning `(button_entity, label_text_entity)`.
#[allow(clippy::too_many_arguments)]
pub fn spawn_button_ex(
    commands: &mut Commands,
    parent: Entity,
    assets: &GameAssets,
    label: &str,
    action: UiAction,
    style: BtnStyle,
    width: f32,
    height: f32,
    font_size: f32,
    blocker: bool,
) -> (Entity, Entity) {
    let colors = style.colors();
    let mut e = commands.spawn((
        WidgetButton,
        Hovered::default(),
        ActionButton(action),
        ButtonPalette(style),
        Node {
            width: px(width),
            height: px(height),
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(10)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            padding: UiRect::horizontal(px(10)),
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(colors.normal),
        BorderColor::all(colors.border),
    ));
    if blocker {
        e.insert(UiBlocker);
    }
    let id = e.id();
    commands.entity(parent).add_child(id);
    let text_color = match style {
        BtnStyle::Primary => Color::srgb(0.97, 0.96, 0.90),
        BtnStyle::Danger => Color::srgb(1.0, 0.88, 0.82),
        BtnStyle::UpgradeBadge => C_ON_GOLD,
        _ => C_TEXT,
    };
    let text = spawn_text(commands, id, assets, label, font_size, text_color, false);
    (id, text)
}

/// Core button builder: uses the 0.20 headless `ui_widgets::Button` plus our palette.
#[allow(clippy::too_many_arguments)]
pub fn spawn_button(
    commands: &mut Commands,
    parent: Entity,
    assets: &GameAssets,
    label: &str,
    action: UiAction,
    style: BtnStyle,
    width: f32,
    height: f32,
    font_size: f32,
    blocker: bool,
) -> Entity {
    spawn_button_ex(
        commands, parent, assets, label, action, style, width, height, font_size, blocker,
    )
    .0
}

/// Spawns a full-screen dim backdrop (for modals) that blocks world input.
pub fn spawn_modal_backdrop(commands: &mut Commands, opacity: f32) -> Entity {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.010, 0.020, 0.035, opacity)),
            UiBlocker,
            ModalUi,
        ))
        .id()
}

/// Spawns a named section label.
pub fn spawn_section_label(
    commands: &mut Commands,
    parent: Entity,
    assets: &GameAssets,
    label: &str,
) -> Entity {
    spawn_text(commands, parent, assets, label, 15.0, C_GOLD, true)
}

/// Formats costs for compact labels.
pub fn fmt_cost(wood: f32, pearls: f32) -> String {
    match (wood >= 0.5, pearls >= 0.5) {
        (true, true) => format!("{wood:.0}木 {}珠", pearls.round()),
        (true, false) => format!("{wood:.0} 木材"),
        (false, true) => format!("{:.0} 潮珠", pearls.round()),
        (false, false) => "免费".to_string(),
    }
}
