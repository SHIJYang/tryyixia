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
    Help { from_pause: bool },
    Boon,
    Result,
}

impl Modal {
    /// Opens Help and remembers whether closing it should return to Pause.
    #[must_use]
    pub fn opened_help(current: &Self) -> Self {
        Self::Help {
            from_pause: matches!(current, Self::Pause),
        }
    }

    /// Opens Settings and remembers whether closing it should return to Pause.
    #[must_use]
    pub fn opened_settings(current: &Self, state: AppState) -> Self {
        let from_pause = state == AppState::Playing
            && matches!(current, Self::Pause | Self::Help { from_pause: true });
        Self::Settings { from_pause }
    }

    /// Target modal for `CloseModal` / `Esc`; `None` for modals that cannot be
    /// dismissed directly (boon/result must be resolved by their own actions).
    #[must_use]
    pub fn back_target(&self) -> Option<Self> {
        match self {
            Self::Pause => Some(Self::None),
            Self::Settings { from_pause: true } | Self::Help { from_pause: true } => {
                Some(Self::Pause)
            }
            Self::Settings { from_pause: false } | Self::Help { from_pause: false } => {
                Some(Self::None)
            }
            Self::None | Self::Boon | Self::Result => None,
        }
    }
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
    CycleUiScale,
    ToggleReduceFlash,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn help_opened_from_pause_returns_to_pause() {
        let help = Modal::opened_help(&Modal::Pause);
        assert_eq!(help, Modal::Help { from_pause: true });
        assert_eq!(help.back_target(), Some(Modal::Pause));
        assert_eq!(Modal::Pause.back_target(), Some(Modal::None));

        // Help opened directly during play (F1) resumes gameplay when closed.
        let direct = Modal::opened_help(&Modal::None);
        assert_eq!(direct, Modal::Help { from_pause: false });
        assert_eq!(direct.back_target(), Some(Modal::None));
    }

    #[test]
    fn settings_return_target_tracks_pause_origin() {
        let from_pause = Modal::opened_settings(&Modal::Pause, AppState::Playing);
        assert_eq!(from_pause, Modal::Settings { from_pause: true });
        assert_eq!(from_pause.back_target(), Some(Modal::Pause));

        let from_menu = Modal::opened_settings(&Modal::None, AppState::MainMenu);
        assert_eq!(from_menu, Modal::Settings { from_pause: false });
        assert_eq!(from_menu.back_target(), Some(Modal::None));

        // Boon and Result modals cannot be dismissed by Esc/CloseModal.
        assert_eq!(Modal::Boon.back_target(), None);
        assert_eq!(Modal::Result.back_target(), None);
    }
}
