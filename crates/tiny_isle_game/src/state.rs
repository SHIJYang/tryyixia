//! Application states, UI actions and shared view resources.

use bevy::prelude::*;
use tiny_isle_core::{BuildingKind, Hex, Outcome, Sim};

/// Top-level screens.
#[derive(States, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppState {
    #[default]
    MainMenu,
    ChapterSelect,
    Playing,
    Codex,
}

/// Codex tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodexTab {
    Buildings,
    Enemies,
    TideManual,
    Boons,
}

/// Modal overlays.
#[derive(Clone, Debug, PartialEq)]
pub enum Modal {
    None,
    Pause,
    Settings { from_pause: bool },
    Help,
    Boon,
    Result,
}

/// Persistent button/action queue fed by UI observers.
#[derive(Resource, Default)]
pub struct UiQueue(pub Vec<UiAction>);

/// Every button in the game maps to one of these actions.
#[derive(Clone, Debug, PartialEq)]
pub enum UiAction {
    GoChapterSelect,
    ContinueRun,
    GoCodex,
    OpenSettings,
    Quit,
    BackToMenu,
    SelectChapter(usize),
    SelectDifficulty(usize),
    LaunchCampaign,
    LaunchEndless,
    Resume,
    OpenPause,
    RestartRun,
    CloseModal,
    OpenHelp,
    SetSpeed(f32),
    SelectBuild(BuildingKind),
    UpgradeSelected,
    /// Upgrade a specific building directly (from its floating roof badge).
    UpgradeBuilding(u32),
    RaiseSelected,
    SellSelected,
    CycleTarget,
    RepairCore,
    UseHorn,
    CallTide,
    ChooseBoon(usize),
    NextChapter,
    PlayAgain,
    ResultToMenu,
    CodexTab(CodexTab),
    CodexEntry(usize),
    CycleMaster,
    CycleMusic,
    CycleSfx,
    CycleQuality,
    ToggleShake,
    ToggleTutorialHints,
    /// Toggle borderless fullscreen vs windowed (`F11` or Settings).
    ToggleFullscreen,
    BackToPause,
    CaptureDone,
}

/// Global menu / modal / selection state that is not part of the simulation.
#[derive(Resource, Debug)]
pub struct ScreenState {
    pub chapter_idx: usize,
    pub difficulty_idx: usize,
    pub endless: bool,
    pub codex_tab: CodexTab,
    pub codex_entry: usize,
    pub modal: Modal,
    pub tutorial_step: u8,
    pub tutorial_dismissed: bool,
    pub run_in_progress: bool,
    pub has_snapshot: bool,
    pub last_result: Option<RunResultInfo>,
}

impl Default for ScreenState {
    fn default() -> Self {
        Self {
            chapter_idx: 0,
            difficulty_idx: 1,
            endless: false,
            codex_tab: CodexTab::Buildings,
            codex_entry: 0,
            modal: Modal::None,
            tutorial_step: 0,
            tutorial_dismissed: false,
            run_in_progress: false,
            has_snapshot: false,
            last_result: None,
        }
    }
}

/// Extra result information captured when a run ends.
#[derive(Clone, Debug)]
pub struct RunResultInfo {
    pub outcome: Outcome,
    pub chapter_idx: usize,
    pub difficulty_idx: usize,
    pub endless: bool,
    pub stars: u8,
    pub wave: u32,
    pub core_fraction: f32,
    pub seconds: f32,
    pub kills: u32,
    pub leaks: u32,
    pub built: u32,
    pub boons: Vec<tiny_isle_core::BoonId>,
    pub unlocked_chapter: Option<String>,
}

/// Active run simulation + transient session data.
#[derive(Resource)]
pub struct GameSession {
    pub sim: Sim,
    pub chapter_idx: usize,
    pub difficulty_idx: usize,
    pub endless: bool,
    pub seed: u64,
    pub speed: f32,
    pub accumulator: f32,
    pub build_mode: Option<BuildingKind>,
    pub selected_tile: Option<Hex>,
    pub selected_building: Option<u32>,
    pub inspector_dirty: bool,
    pub forecast_dirty: bool,
    pub ticks: u32,
    pub flash_red: f32,
    pub flash_gold: f32,
    pub banner: Option<Banner>,
    pub toasts: Vec<Toast>,
    pub last_saved_wave: u32,
    pub result_handled: bool,
    pub autoplay: Option<AutoplayState>,
    pub tutorial_step: u8,
}

/// Animated top-centre banner.
#[derive(Clone, Debug)]
pub struct Banner {
    pub text: String,
    pub sub: String,
    pub color: Color,
    pub ttl: f32,
}

/// Small toast message.
#[derive(Clone, Debug)]
pub struct Toast {
    pub text: String,
    pub ttl: f32,
}

/// Client-side autoplay driver state.
#[derive(Clone, Debug)]
pub struct AutoplayState {
    pub bot: tiny_isle_core::balance::AutoPlayer,
    pub elapsed: f32,
    pub done: bool,
}

/// Pointer state.
#[derive(Resource, Default, Debug)]
pub struct PointerState {
    pub over_ui: bool,
    pub cursor_world: Option<Vec2>,
    pub hovered_tile: Option<Hex>,
    pub cursor_screen: Option<Vec2>,
}

/// UI dirty flag forcing a HUD rebuild (e.g. after actions).
#[derive(Resource, Default)]
pub struct HudDirty {
    pub rebuild_inspector: bool,
    pub rebuild_forecast: bool,
}
