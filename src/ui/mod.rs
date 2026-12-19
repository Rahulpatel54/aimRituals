//! Embedded WebView2 menu shell, IPC coordination, and in-arena performance HUD.

pub mod hud;
pub mod ipc;

pub(crate) mod commands;
mod pause;
mod perf_hud;
mod settings_apply;
mod webview;

use std::sync::mpsc;

use bevy::prelude::*;

use crate::app::states::{AppState, TrainingEntrySet};

use commands::{PendingValorantImport, poll_valorant_config_import, process_ipc_commands};
use hud::HudPlugin;
use ipc::IpcCommand;
use pause::{
    handle_pause_buttons, on_enter_paused_ui, on_exit_paused_ui, spawn_pause_overlay,
    sync_pause_overlay_texts,
};
use perf_hud::{
    hide_arena_perf_hud, push_perf_to_webview, spawn_arena_perf_hud, sync_arena_perf_hud,
};
use webview::{
    UiBridge, WebViewInitAttempted, WebViewState, cleanup_webview_on_exit, ensure_webview_created,
    flush_pending_training_hide, flush_pending_webview_reveal, hide_webview_on_enter_paused,
    hide_webview_on_enter_training, push_state_to_webview, show_webview_on_enter_menu,
    show_webview_on_enter_menu_or_setup, show_webview_on_enter_profiles, sync_webview_bounds,
};

fn not_training_or_paused(state: Res<State<AppState>>) -> bool {
    !matches!(*state.get(), AppState::Training | AppState::Paused)
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        let (tx, rx) = mpsc::channel::<IpcCommand>();

        app.add_plugins(HudPlugin)
            .insert_non_send(WebViewState::default())
            .init_resource::<WebViewInitAttempted>()
            .init_resource::<PendingValorantImport>()
            .insert_resource(UiBridge::new(tx, rx))
            .add_systems(Startup, (spawn_arena_perf_hud, spawn_pause_overlay))
            .add_systems(
                OnEnter(AppState::Training),
                hide_webview_on_enter_training.in_set(TrainingEntrySet::HideOverlay),
            )
            .add_systems(OnExit(AppState::Training), hide_arena_perf_hud)
            .add_systems(OnEnter(AppState::MainMenu), show_webview_on_enter_menu)
            .add_systems(OnEnter(AppState::Profiles), show_webview_on_enter_profiles)
            .add_systems(
                OnEnter(AppState::TrainingSetup),
                show_webview_on_enter_menu_or_setup,
            )
            .add_systems(
                OnEnter(AppState::History),
                show_webview_on_enter_menu_or_setup,
            )
            .add_systems(
                OnEnter(AppState::Settings),
                show_webview_on_enter_menu_or_setup,
            )
            .add_systems(
                OnEnter(AppState::Paused),
                (on_enter_paused_ui, hide_webview_on_enter_paused),
            )
            .add_systems(OnExit(AppState::Paused), on_exit_paused_ui)
            .add_systems(
                OnEnter(AppState::Results),
                show_webview_on_enter_menu_or_setup,
            )
            .add_systems(
                Update,
                (
                    ensure_webview_created
                        .run_if(|attempted: Res<WebViewInitAttempted>| !attempted.0),
                    process_ipc_commands,
                    poll_valorant_config_import
                        .after(process_ipc_commands)
                        .before(push_state_to_webview),
                    (push_state_to_webview, flush_pending_webview_reveal)
                        .chain()
                        .after(process_ipc_commands)
                        .run_if(not_training_or_paused),
                    push_perf_to_webview
                        .after(push_state_to_webview)
                        .run_if(in_state(AppState::Settings)),
                    (sync_pause_overlay_texts, handle_pause_buttons)
                        .run_if(in_state(AppState::Paused)),
                    (sync_arena_perf_hud, flush_pending_training_hide)
                        .run_if(in_state(AppState::Training)),
                ),
            )
            .add_systems(
                PostUpdate,
                sync_webview_bounds.run_if(not_training_or_paused),
            )
            .add_systems(Last, cleanup_webview_on_exit);
    }
}
