use bevy::prelude::*;

/// Execution stages when entering [`AppState::Training`] so UI hiding precedes cursor capture and session setup.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrainingEntrySet {
    HideOverlay,
    LockCursor,
    ResetSession,
}

/// Top-level application screen and gameplay state.
#[derive(States, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppState {
    #[default]
    MainMenu,
    Profiles,
    TrainingSetup,
    History,
    Settings,
    Training,
    Paused,
    Results,
}
