//! Inbound IPC command dispatcher organized into focused per-domain handlers.

use std::sync::atomic::Ordering;

use bevy::app::AppExit;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::app::states::AppState;
use crate::audio::{UiSfxEvent, UiSfxKind};
use crate::calibration::converters::{cm360_to_game_sens, game_sens_to_cm360};
use crate::calibration::sensitivity::calibrate_from_profile;
use crate::calibration::verification::{MAX_DPI, MIN_DPI};
use crate::core::performance::{
    IpcWakeupFlag, LivePerfStats, WebViewReadyState, WindowActivityState, apply_vsync_for_state,
};
use crate::profiles::game_definitions::find_game_definition;
use crate::profiles::manager::ProfileManager;
use crate::profiles::models::{GameId, UserProfile};
use crate::settings::crosshairs::CrosshairProfile;
use crate::settings::{PendingAppRestart, reset_all_settings_to_defaults};
use crate::training::routines::{RoutineManager, RoutineRunState};
use crate::training::session::{SessionConfig, SessionData};

use super::ipc::{ExportedProfileDto, IpcCommand, StatusDto, game_display_name};
use super::settings_apply::{
    SettingsWrite, apply_parity_dismiss, apply_parity_fix, apply_profile_submission,
    apply_settings_patch, copy_text_to_clipboard, format_system_info_summary, open_external_url,
    open_logs_directory,
};
use super::webview::UiBridge;

const MAX_IMPORT_JSON_BYTES: usize = 256 * 1024;
const MAX_CLIPBOARD_TEXT_BYTES: usize = 512 * 1024;

fn payload_exceeds_limit(
    payload: &str,
    max_bytes: usize,
    label: &str,
    bridge: &mut UiBridge,
) -> bool {
    if payload.len() <= max_bytes {
        return false;
    }
    bridge.status = Some(StatusDto {
        text: format!(
            "{label} rejected: payload exceeds {} KiB limit.",
            max_bytes / 1024
        ),
        is_error: true,
    });
    bridge.needs_push = true;
    true
}

#[derive(Resource, Default)]
pub(super) struct PendingValorantImport(
    pub  Option<
        bevy::tasks::Task<Result<crate::profiles::valorant_config::ValorantLocalConfig, String>>,
    >,
);

fn apply_imported_valorant_config(
    result: Result<crate::profiles::valorant_config::ValorantLocalConfig, String>,
    bridge: &mut UiBridge,
    profiles: &ProfileManager,
    ui_sfx: &mut MessageWriter<UiSfxEvent>,
) {
    match result {
        Ok(cfg) => {
            let mut updated = bridge
                .draft
                .clone()
                .or_else(|| profiles.active_profile().cloned())
                .unwrap_or_else(|| UserProfile::default_for_game(GameId::Valorant));
            updated.game_id = GameId::Valorant;
            updated.use_direct_cm360 = false;
            updated.game_sensitivity = cfg.mouse_sensitivity;
            updated.horizontal_fov = 103.0;
            updated.cm_360 = game_sens_to_cm360(
                GameId::Valorant,
                updated.dpi,
                updated.game_sensitivity,
                46.65,
            );
            let src_name = cfg
                .source_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("RiotUserSettings.ini");
            bridge.selected_id = Some(updated.id.clone());
            bridge.draft = Some(updated);
            bridge.pending_sync_inputs = true;
            ui_sfx.write(UiSfxEvent(UiSfxKind::Confirm));
            bridge.status = Some(StatusDto {
                text: format!(
                    "Imported VALORANT sens {:.4} from {src_name}. Verify your Mouse DPI & click Apply.",
                    cfg.mouse_sensitivity
                ),
                is_error: false,
            });
        }
        Err(msg) => {
            ui_sfx.write(UiSfxEvent(UiSfxKind::Error));
            bridge.status = Some(StatusDto {
                text: msg,
                is_error: true,
            });
        }
    }
    bridge.needs_push = true;
}

pub(super) fn poll_valorant_config_import(
    mut pending: ResMut<PendingValorantImport>,
    mut bridge: ResMut<UiBridge>,
    profiles: Res<ProfileManager>,
    mut ui_sfx: MessageWriter<UiSfxEvent>,
) {
    let finished = pending
        .0
        .as_ref()
        .is_some_and(bevy::tasks::Task::is_finished);
    if !finished {
        return;
    }
    if let Some(task) = pending.0.take() {
        let result = bevy::tasks::block_on(task);
        apply_imported_valorant_config(result, &mut bridge, &profiles, &mut ui_sfx);
    }
}

#[derive(SystemParam)]
pub(crate) struct IpcContext<'w, 's> {
    bridge: ResMut<'w, UiBridge>,
    app_state: Res<'w, State<AppState>>,
    profiles: ResMut<'w, ProfileManager>,
    settings: SettingsWrite<'w>,
    training_cfg: ResMut<'w, SessionConfig>,
    routines: ResMut<'w, RoutineManager>,
    routine_run: ResMut<'w, RoutineRunState>,
    session_data: ResMut<'w, SessionData>,
    activity: ResMut<'w, WindowActivityState>,
    ipc_wake: Option<Res<'w, IpcWakeupFlag>>,
    webview_ready: Option<ResMut<'w, WebViewReadyState>>,
    valo_import: Option<ResMut<'w, PendingValorantImport>>,
    perf_stats: Res<'w, LivePerfStats>,
    applied_perf: Option<Res<'w, crate::StartupAppliedPerf>>,
    pending_restart: Option<ResMut<'w, PendingAppRestart>>,
    next_state: ResMut<'w, NextState<AppState>>,
    redraw: MessageWriter<'w, bevy::window::RequestRedraw>,
    ui_sfx: MessageWriter<'w, UiSfxEvent>,
    exit: MessageWriter<'w, AppExit>,
    windows: Query<'w, 's, &'static mut Window, With<PrimaryWindow>>,
}

pub(crate) fn process_ipc_commands(mut ctx: IpcContext) {
    if let Some(flag) = &ctx.ipc_wake {
        flag.0.store(false, Ordering::Release);
    }
    let mut current_state = *ctx.app_state.get();
    let commands: Vec<IpcCommand> = {
        let Ok(rx) = ctx.bridge.ipc_rx.lock() else {
            return;
        };
        rx.try_iter().collect()
    };
    if commands.is_empty() {
        return;
    }

    let mut had_ui_activity = false;
    for cmd in commands {
        if current_state == AppState::Training {
            // Drain stale UI/focus messages while actively training; only honor global runtime shortcuts/SFX/quit.
            match cmd {
                IpcCommand::Quit
                | IpcCommand::CycleFpsMode
                | IpcCommand::ToggleFullscreen
                | IpcCommand::PlayUiSfx { .. } => {}
                _ => continue,
            }
        }
        let is_focus_ping = matches!(cmd, IpcCommand::WebviewFocus { .. });
        match cmd {
            cmd @ (IpcCommand::Ready
            | IpcCommand::UiFrameReady { .. }
            | IpcCommand::StartArena
            | IpcCommand::OpenProfiles
            | IpcCommand::OpenTrainingSetup
            | IpcCommand::OpenHistory
            | IpcCommand::OpenSettings
            | IpcCommand::SetHistoryFilters { .. }
            | IpcCommand::BackToMenu
            | IpcCommand::BackFromScreen
            | IpcCommand::Resume
            | IpcCommand::RestartSession
            | IpcCommand::RetrySession
            | IpcCommand::SetTrainingSetup { .. }
            | IpcCommand::Quit) => {
                if let Some(dest) = handle_navigation_cmd(cmd, current_state, &mut ctx) {
                    current_state = dest;
                    had_ui_activity = true;
                }
            }

            cmd @ (IpcCommand::SelectProfile { .. }
            | IpcCommand::CreateProfile
            | IpcCommand::DuplicateProfile { .. }
            | IpcCommand::DeleteProfile { .. }
            | IpcCommand::UpdateProfileDraft { .. }
            | IpcCommand::ApplyProfile { .. }
            | IpcCommand::ApplyAndContinueProfile { .. }
            | IpcCommand::ExportProfileJson { .. }
            | IpcCommand::ImportProfileJson { .. }
            | IpcCommand::ImportLocalValorantConfig
            | IpcCommand::SetProfilesTab { .. }
            | IpcCommand::UpdateConverter { .. }
            | IpcCommand::SwapConverterGames
            | IpcCommand::ApplyConverterProfile { .. }) => {
                handle_profile_cmd(cmd, &mut ctx);
                had_ui_activity = true;
            }

            cmd @ (IpcCommand::SelectCrosshairProfile { .. }
            | IpcCommand::CreateCrosshairProfile
            | IpcCommand::DuplicateCrosshairProfile { .. }
            | IpcCommand::RenameCrosshairProfile { .. }
            | IpcCommand::DeleteCrosshairProfile { .. }
            | IpcCommand::ExportCrosshairProfileJson { .. }
            | IpcCommand::ImportCrosshairProfileJson { .. }) => {
                handle_crosshair_cmd(cmd, &mut ctx);
                had_ui_activity = true;
            }

            cmd @ (IpcCommand::SetTrainingSetupTab { .. }
            | IpcCommand::SelectRoutine { .. }
            | IpcCommand::CreateRoutine
            | IpcCommand::DuplicateRoutine { .. }
            | IpcCommand::DeleteRoutine { .. }
            | IpcCommand::SaveRoutine { .. }
            | IpcCommand::StartRoutine { .. }
            | IpcCommand::ExportRoutineJson { .. }
            | IpcCommand::ImportRoutineJson { .. }) => {
                handle_routine_cmd(cmd, &mut ctx);
                had_ui_activity = true;
            }

            cmd @ (IpcCommand::CopyToClipboard { .. }
            | IpcCommand::OpenLogsFolder
            | IpcCommand::CopySystemInfo
            | IpcCommand::OpenSupportLink
            | IpcCommand::DismissCrashNotice
            | IpcCommand::PlayUiSfx { .. }
            | IpcCommand::FixParityIssue { .. }
            | IpcCommand::DismissParityIssue { .. }
            | IpcCommand::UpdateSettings(_)
            | IpcCommand::ResetSettingsDefaults
            | IpcCommand::RestartApp
            | IpcCommand::CycleFpsMode
            | IpcCommand::ToggleFullscreen
            | IpcCommand::WebviewFocus { .. }) => {
                handle_settings_diag_cmd(cmd, &mut ctx);
                if !is_focus_ping {
                    had_ui_activity = true;
                }
            }
        }
    }

    if (had_ui_activity || ctx.bridge.needs_push) && current_state != AppState::Training {
        if had_ui_activity && !crate::app::is_external_window_foreground() {
            ctx.activity.webview_focused = true;
            ctx.activity.clear_webview_focus_grace();
        }
        ctx.activity
            .boost_transitions(std::time::Duration::from_millis(120));
        ctx.redraw.write(bevy::window::RequestRedraw);
    }
}
pub(super) fn open_profiles_screen(
    current_state: AppState,
    bridge: &mut UiBridge,
    profiles: &ProfileManager,
    next_state: &mut NextState<AppState>,
    redraw: &mut MessageWriter<bevy::window::RequestRedraw>,
) {
    let from_pause = current_state == AppState::Paused
        || bridge.profiles_from_pause
        || bridge.setup_from_pause
        || bridge.settings_from_pause;
    bridge.profiles_from_pause = from_pause;
    bridge.setup_from_pause = false;
    bridge.settings_from_pause = false;
    bridge.converter.tab_active = false;
    if let Some(active) = profiles.active_profile() {
        bridge.converter.sync_from_profile(active);
    }
    bridge.reset_draft_to_active(profiles);
    next_state.set(AppState::Profiles);
    redraw.write(bevy::window::RequestRedraw);
}

pub(super) fn open_training_setup_screen(
    current_state: AppState,
    bridge: &mut UiBridge,
    next_state: &mut NextState<AppState>,
    redraw: &mut MessageWriter<bevy::window::RequestRedraw>,
) {
    let from_pause = current_state == AppState::Paused
        || bridge.profiles_from_pause
        || bridge.setup_from_pause
        || bridge.settings_from_pause;
    bridge.setup_from_pause = from_pause;
    bridge.profiles_from_pause = false;
    bridge.settings_from_pause = false;
    bridge.draft = None;
    bridge.status = None;
    next_state.set(AppState::TrainingSetup);
    redraw.write(bevy::window::RequestRedraw);
}

pub(super) fn open_settings_screen(
    current_state: AppState,
    bridge: &mut UiBridge,
    next_state: &mut NextState<AppState>,
    redraw: &mut MessageWriter<bevy::window::RequestRedraw>,
) {
    let from_pause = current_state == AppState::Paused
        || bridge.profiles_from_pause
        || bridge.setup_from_pause
        || bridge.settings_from_pause;
    bridge.settings_from_pause = from_pause;
    bridge.profiles_from_pause = false;
    bridge.setup_from_pause = false;
    bridge.draft = None;
    bridge.status = None;
    bridge.needs_push = true;
    next_state.set(AppState::Settings);
    redraw.write(bevy::window::RequestRedraw);
}

pub(super) fn return_to_main_menu(
    bridge: &mut UiBridge,
    training_cfg: &mut SessionConfig,
    routine_run: &mut RoutineRunState,
    session_data: &mut SessionData,
    next_state: &mut NextState<AppState>,
    redraw: &mut MessageWriter<bevy::window::RequestRedraw>,
) {
    bridge.draft = None;
    bridge.status = None;
    bridge.profiles_from_pause = false;
    bridge.setup_from_pause = false;
    bridge.settings_from_pause = false;
    routine_run.clear_and_restore(training_cfg);
    session_data.pending_fresh_start = true;
    next_state.set(AppState::MainMenu);
    redraw.write(bevy::window::RequestRedraw);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn restart_training_session(
    current_state: AppState,
    bridge: &mut UiBridge,
    profiles: &ProfileManager,
    routines: &RoutineManager,
    training_cfg: &mut SessionConfig,
    routine_run: &mut RoutineRunState,
    session_data: &mut SessionData,
    next_state: &mut NextState<AppState>,
    redraw: &mut MessageWriter<bevy::window::RequestRedraw>,
    ui_sfx: &mut MessageWriter<UiSfxEvent>,
) {
    bridge.draft = None;
    bridge.status = None;
    bridge.profiles_from_pause = false;
    bridge.setup_from_pause = false;
    bridge.settings_from_pause = false;
    let retry_routine_id = if routine_run.active {
        Some(routine_run.routine_id.clone())
    } else if current_state == AppState::Results {
        routine_run
            .last_report
            .as_ref()
            .map(|rep| rep.routine_id.clone())
    } else {
        None
    };
    if let Some(rid) = retry_routine_id
        && let Some(routine) = routines
            .list()
            .iter()
            .find(|r| r.id == rid)
            .cloned()
            .or_else(|| routines.active_routine().cloned())
    {
        let (pid, pname) = profiles
            .active_profile()
            .map(|p| (p.id.as_str(), p.name.as_str()))
            .unwrap_or(("default", "Default"));
        routine_run.start_routine(&routine, training_cfg, pid, pname);
    } else {
        routine_run.clear_all();
    }
    session_data.pending_fresh_start = true;
    ui_sfx.write(UiSfxEvent(UiSfxKind::Launch));
    next_state.set(AppState::Training);
    redraw.write(bevy::window::RequestRedraw);
}

fn handle_navigation_cmd(
    cmd: IpcCommand,
    current_state: AppState,
    ctx: &mut IpcContext<'_, '_>,
) -> Option<AppState> {
    let IpcContext {
        bridge,
        profiles,
        training_cfg,
        routines,
        routine_run,
        session_data,
        webview_ready,
        next_state,
        redraw,
        ui_sfx,
        exit,
        ..
    } = ctx;

    let mut transitioned = None;
    match cmd {
        IpcCommand::Ready => {
            bridge.page_ready = true;
            bridge.pending_sync_inputs = true;
            bridge.needs_push = true;
            bridge.reset_catalog_cache();
            if let Some(ready) = webview_ready
                && !ready.0
            {
                ready.0 = true;
            }
        }
        IpcCommand::UiFrameReady { reveal_gen } => {
            if reveal_gen == 0 || reveal_gen == bridge.active_reveal_gen {
                bridge.acked_reveal_gen = bridge.active_reveal_gen;
            }
        }
        IpcCommand::StartArena => {
            bridge.draft = None;
            bridge.status = None;
            bridge.profiles_from_pause = false;
            bridge.setup_from_pause = false;
            bridge.settings_from_pause = false;
            routine_run.clear_and_restore(training_cfg);
            session_data.pending_fresh_start = true;
            ui_sfx.write(UiSfxEvent(UiSfxKind::Launch));
            next_state.set(AppState::Training);
            redraw.write(bevy::window::RequestRedraw);
            transitioned = Some(AppState::Training);
        }
        IpcCommand::OpenProfiles => {
            open_profiles_screen(current_state, bridge, profiles, next_state, redraw);
            transitioned = Some(AppState::Profiles);
        }
        IpcCommand::OpenTrainingSetup => {
            open_training_setup_screen(current_state, bridge, next_state, redraw);
            transitioned = Some(AppState::TrainingSetup);
        }
        IpcCommand::OpenHistory => {
            bridge.history_return_state = if current_state == AppState::Results {
                AppState::Results
            } else {
                AppState::MainMenu
            };
            bridge.draft = None;
            bridge.status = None;
            bridge.needs_push = true;
            next_state.set(AppState::History);
            redraw.write(bevy::window::RequestRedraw);
            transitioned = Some(AppState::History);
        }
        IpcCommand::OpenSettings => {
            open_settings_screen(current_state, bridge, next_state, redraw);
            transitioned = Some(AppState::Settings);
        }
        IpcCommand::SetHistoryFilters { mode, profile_id } => {
            bridge.history_filter_mode = mode;
            bridge.history_filter_profile = profile_id;
            bridge.needs_push = true;
        }
        IpcCommand::BackToMenu => {
            return_to_main_menu(
                bridge,
                training_cfg,
                routine_run,
                session_data,
                next_state,
                redraw,
            );
            transitioned = Some(AppState::MainMenu);
        }
        IpcCommand::BackFromScreen => {
            bridge.draft = None;
            bridge.status = None;
            let dest = match current_state {
                AppState::Profiles if bridge.profiles_from_pause => {
                    bridge.profiles_from_pause = false;
                    AppState::Paused
                }
                AppState::TrainingSetup if bridge.setup_from_pause => {
                    bridge.setup_from_pause = false;
                    AppState::Paused
                }
                AppState::Settings if bridge.settings_from_pause => {
                    bridge.settings_from_pause = false;
                    AppState::Paused
                }
                AppState::History => bridge.history_return_state,
                _ => {
                    bridge.profiles_from_pause = false;
                    bridge.setup_from_pause = false;
                    bridge.settings_from_pause = false;
                    routine_run.clear_and_restore(training_cfg);
                    session_data.pending_fresh_start = true;
                    AppState::MainMenu
                }
            };
            next_state.set(dest);
            redraw.write(bevy::window::RequestRedraw);
            transitioned = Some(dest);
        }
        IpcCommand::Resume => {
            bridge.profiles_from_pause = false;
            bridge.setup_from_pause = false;
            bridge.settings_from_pause = false;
            ui_sfx.write(UiSfxEvent(UiSfxKind::Launch));
            next_state.set(AppState::Training);
            redraw.write(bevy::window::RequestRedraw);
            transitioned = Some(AppState::Training);
        }
        IpcCommand::RestartSession | IpcCommand::RetrySession => {
            restart_training_session(
                current_state,
                bridge,
                profiles,
                routines,
                training_cfg,
                routine_run,
                session_data,
                next_state,
                redraw,
                ui_sfx,
            );
            transitioned = Some(AppState::Training);
        }
        IpcCommand::SetTrainingSetup {
            mode,
            difficulty,
            duration_secs,
            target_size_scale,
            custom_params,
            valorant_bot_head_scale,
        } => {
            if routine_run.active {
                routine_run.cancel_with_restore(training_cfg);
            }
            training_cfg.set_mode_and_difficulty(mode, difficulty);
            if duration_secs.is_finite() {
                training_cfg.duration_secs = duration_secs.clamp(10.0, 600.0);
            }
            if let Some(bot_head) = valorant_bot_head_scale {
                training_cfg.valorant_bot_head_scale = bot_head;
            }
            if target_size_scale.is_finite() {
                training_cfg.target_size_scale = target_size_scale.clamp(0.35, 1.50);
            }
            if let Some(params) = custom_params {
                training_cfg.custom_params = params.sanitized(mode);
            }
            session_data.pending_fresh_start = true;
            bridge.needs_push = true;
        }
        IpcCommand::Quit => {
            exit.write(AppExit::Success);
        }
        _ => {}
    }
    transitioned
}

fn handle_profile_cmd(cmd: IpcCommand, ctx: &mut IpcContext<'_, '_>) {
    let IpcContext {
        bridge,
        profiles,
        valo_import,
        session_data,
        next_state,
        redraw,
        ui_sfx,
        ..
    } = ctx;

    match cmd {
        IpcCommand::SelectProfile { id } => {
            if let Some(found) = profiles.list().iter().find(|p| p.id == id).cloned() {
                bridge.selected_id = Some(found.id.clone());
                bridge.draft = Some(found);
                bridge.status = None;
                bridge.pending_sync_inputs = true;
                bridge.needs_push = true;
            }
        }
        IpcCommand::CreateProfile => {
            let mut idx = profiles.list().len() + 1;
            while profiles
                .list()
                .iter()
                .any(|p| p.id == format!("custom-{idx}"))
            {
                idx += 1;
            }
            let mut created = UserProfile::default_for_game(GameId::Valorant);
            created.id = format!("custom-{idx}");
            created.name = format!("Custom Profile {idx}");

            match profiles.create(created.clone()) {
                Ok(()) => {
                    bridge.selected_id = Some(created.id.clone());
                    bridge.draft = Some(created);
                    bridge.status = Some(StatusDto {
                        text: "Created new profile.".to_string(),
                        is_error: false,
                    });
                    bridge.pending_sync_inputs = true;
                }
                Err(err) => {
                    bridge.status = Some(StatusDto {
                        text: format!("Error: {err}"),
                        is_error: true,
                    });
                }
            }
            bridge.needs_push = true;
        }
        IpcCommand::DuplicateProfile { id } => {
            let mut idx = profiles.list().len() + 1;
            while profiles
                .list()
                .iter()
                .any(|p| p.id == format!("{id}-copy-{idx}"))
            {
                idx += 1;
            }
            let new_id = format!("{id}-copy-{idx}");
            let base_name = profiles
                .list()
                .iter()
                .find(|p| p.id == id)
                .map(|p| p.name.as_str())
                .unwrap_or("Profile");
            let new_name = format!("{base_name} (Copy {idx})");

            match profiles.duplicate(&id, new_id.clone(), new_name) {
                Ok(()) => {
                    if let Some(cloned) = profiles.list().iter().find(|p| p.id == new_id).cloned() {
                        bridge.selected_id = Some(cloned.id.clone());
                        bridge.draft = Some(cloned);
                    }
                    bridge.status = Some(StatusDto {
                        text: "Profile duplicated.".to_string(),
                        is_error: false,
                    });
                    bridge.pending_sync_inputs = true;
                }
                Err(err) => {
                    bridge.status = Some(StatusDto {
                        text: format!("Error: {err}"),
                        is_error: true,
                    });
                }
            }
            bridge.needs_push = true;
        }
        IpcCommand::DeleteProfile { id } => {
            match profiles.delete(&id) {
                Ok(()) => {
                    let fallback = profiles.active_profile().cloned();
                    bridge.selected_id = fallback.as_ref().map(|p| p.id.clone());
                    bridge.draft = fallback;
                    bridge.status = Some(StatusDto {
                        text: "Profile deleted.".to_string(),
                        is_error: false,
                    });
                    bridge.pending_sync_inputs = true;
                }
                Err(err) => {
                    bridge.status = Some(StatusDto {
                        text: format!("Error: {err}"),
                        is_error: true,
                    });
                }
            }
            bridge.needs_push = true;
        }
        IpcCommand::UpdateProfileDraft {
            id,
            name,
            game_id,
            game_sensitivity,
            cm_360,
            dpi,
            horizontal_fov,
            use_direct_cm360,
        } => {
            let existing = profiles.list().iter().find(|p| p.id == id);
            let draft_matching = bridge.draft.as_ref().filter(|d| d.id == id);
            let prev_game_id = draft_matching.map(|d| d.game_id);
            let base_dpi = dpi
                .or_else(|| draft_matching.map(|d| d.dpi))
                .or_else(|| existing.map(|p| p.dpi))
                .unwrap_or(800);

            let game_def = find_game_definition(game_id);
            let game_changed = prev_game_id != Some(game_id);
            let resolved_fov = if game_changed {
                horizontal_fov
                    .filter(|v| v.is_finite())
                    .or_else(|| game_def.map(|d| d.default_fov_h))
                    .unwrap_or(103.0)
            } else {
                horizontal_fov
                    .filter(|v| v.is_finite())
                    .or_else(|| draft_matching.map(|d| d.horizontal_fov))
                    .or_else(|| existing.map(|p| p.horizontal_fov))
                    .or_else(|| game_def.map(|d| d.default_fov_h))
                    .unwrap_or(103.0)
            };
            let resolved_direct = use_direct_cm360
                .unwrap_or_else(|| game_id == GameId::GenericCm360)
                || game_id == GameId::GenericCm360;

            let resolved_sens = if game_changed {
                game_def
                    .map(|d| d.default_sensitivity)
                    .unwrap_or(game_sensitivity)
            } else {
                game_sensitivity
            };
            let resolved_cm = if resolved_direct {
                if game_changed {
                    draft_matching
                        .map(|d| d.cm_360)
                        .filter(|v| v.is_finite() && *v > 0.0)
                        .unwrap_or(40.0)
                } else {
                    cm_360
                }
            } else {
                game_sens_to_cm360(game_id, base_dpi.max(1), resolved_sens, cm_360)
            };

            let next_draft = UserProfile {
                id: id.clone(),
                name,
                game_id,
                dpi: base_dpi,
                game_sensitivity: resolved_sens,
                cm_360: resolved_cm,
                horizontal_fov: resolved_fov,
                use_direct_cm360: resolved_direct,
            };

            bridge.selected_id = Some(id);
            bridge.draft = Some(next_draft);
            bridge.status = None;
            if game_changed {
                bridge.pending_sync_inputs = true;
            }
            bridge.needs_push = true;
        }
        IpcCommand::ApplyProfile {
            id,
            name,
            game_id,
            game_sensitivity,
            cm_360,
            dpi,
            horizontal_fov,
            use_direct_cm360,
        } => {
            let ok = apply_profile_submission(
                bridge,
                profiles,
                id,
                name,
                game_id,
                game_sensitivity,
                cm_360,
                dpi,
                horizontal_fov,
                use_direct_cm360,
            );
            ui_sfx.write(UiSfxEvent(if ok {
                UiSfxKind::Confirm
            } else {
                UiSfxKind::Error
            }));
        }
        IpcCommand::ApplyAndContinueProfile {
            id,
            name,
            game_id,
            game_sensitivity,
            cm_360,
            dpi,
            horizontal_fov,
            use_direct_cm360,
        } => {
            if apply_profile_submission(
                bridge,
                profiles,
                id,
                name,
                game_id,
                game_sensitivity,
                cm_360,
                dpi,
                horizontal_fov,
                use_direct_cm360,
            ) {
                let from_pause = bridge.profiles_from_pause;
                bridge.profiles_from_pause = false;
                bridge.needs_push = false;
                session_data.pending_fresh_start = !from_pause;
                ui_sfx.write(UiSfxEvent(UiSfxKind::Launch));
                next_state.set(AppState::Training);
                redraw.write(bevy::window::RequestRedraw);
            } else {
                ui_sfx.write(UiSfxEvent(UiSfxKind::Error));
            }
        }
        IpcCommand::ExportProfileJson { id } => {
            match profiles.export_profile_json(&id) {
                Ok(json) => {
                    let name = profiles
                        .list()
                        .iter()
                        .find(|p| p.id == id)
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| id.clone());
                    let safe_slug = crate::sanitize_filename_slug(&id, "export");
                    bridge.export_seq = bridge.export_seq.saturating_add(1);
                    bridge.exported_profile = Some(ExportedProfileDto {
                        export_seq: bridge.export_seq,
                        id: id.clone(),
                        name: name.clone(),
                        filename: format!("aimrituals-profile-{safe_slug}.json"),
                        json,
                    });
                    bridge.status = Some(StatusDto {
                        text: format!("Exported \"{name}\"."),
                        is_error: false,
                    });
                }
                Err(err) => {
                    bridge.status = Some(StatusDto {
                        text: format!("Export failed: {err}"),
                        is_error: true,
                    });
                }
            }
            bridge.needs_push = true;
        }
        IpcCommand::ImportLocalValorantConfig => {
            if let Some(pending) = valo_import {
                if pending.0.is_none() {
                    pending.0 = Some(bevy::tasks::AsyncComputeTaskPool::get().spawn(async {
                        crate::profiles::valorant_config::load_local_valorant_config()
                    }));
                }
            } else {
                let result = crate::profiles::valorant_config::load_local_valorant_config();
                apply_imported_valorant_config(result, bridge, profiles, ui_sfx);
            }
        }
        IpcCommand::ImportProfileJson { json } => {
            if payload_exceeds_limit(&json, MAX_IMPORT_JSON_BYTES, "Profile import", bridge) {
                return;
            }
            match profiles.import_profile_json(&json) {
                Ok(imported) => {
                    let name = imported.name.clone();
                    bridge.selected_id = Some(imported.id.clone());
                    bridge.draft = Some(imported);
                    bridge.status = Some(StatusDto {
                        text: format!("Imported profile \"{name}\"."),
                        is_error: false,
                    });
                    bridge.pending_sync_inputs = true;
                }
                Err(err) => {
                    bridge.status = Some(StatusDto {
                        text: format!("Import failed: {err}"),
                        is_error: true,
                    });
                }
            }
            bridge.needs_push = true;
        }
        IpcCommand::SetProfilesTab { converter } => {
            bridge.converter.tab_active = converter;
            bridge.status = None;
            bridge.pending_sync_inputs = true;
            bridge.needs_push = true;
        }
        IpcCommand::UpdateConverter {
            src_game,
            dst_game,
            src_sens,
            src_dpi,
            dst_dpi,
        } => {
            let clean_dst = if dst_game == GameId::GenericCm360 {
                GameId::Valorant
            } else {
                dst_game
            };
            bridge.converter.src_game = src_game;
            bridge.converter.dst_game = clean_dst;
            bridge.converter.src_dpi = src_dpi.clamp(MIN_DPI, MAX_DPI);
            bridge.converter.dst_dpi = dst_dpi.clamp(MIN_DPI, MAX_DPI);
            bridge.converter.src_sens = match src_sens.filter(|v| v.is_finite() && *v > 0.0) {
                Some(v) => v.clamp(0.0001, 500.0),
                None => {
                    if src_game == GameId::GenericCm360 {
                        40.0
                    } else {
                        find_game_definition(src_game)
                            .map(|d| d.default_sensitivity)
                            .unwrap_or(0.35)
                    }
                }
            };
            bridge.needs_push = true;
        }
        IpcCommand::SwapConverterGames => {
            if bridge.converter.src_game != GameId::GenericCm360 {
                let cm = bridge.converter.compute_cm360();
                let conv = &mut bridge.converter;
                let old_src = conv.src_game;
                let old_dst = conv.dst_game;
                conv.src_game = old_dst;
                conv.dst_game = old_src;
                std::mem::swap(&mut conv.src_dpi, &mut conv.dst_dpi);
                conv.src_sens = cm360_to_game_sens(old_dst, conv.src_dpi, cm);
                bridge.pending_sync_inputs = true;
                bridge.needs_push = true;
            }
        }
        IpcCommand::ApplyConverterProfile { create_new } => {
            let (cm_360, dst_sens) = bridge.converter.resolved_target_sens();
            let dst_game = if bridge.converter.dst_game == GameId::GenericCm360 {
                GameId::Valorant
            } else {
                bridge.converter.dst_game
            };
            let dst_dpi = bridge.converter.dst_dpi.clamp(MIN_DPI, MAX_DPI);
            let horizontal_fov = find_game_definition(dst_game)
                .map(|d| d.default_fov_h)
                .unwrap_or(103.0);

            if create_new {
                let mut idx = profiles.list().len() + 1;
                while profiles
                    .list()
                    .iter()
                    .any(|p| p.id == format!("custom-{idx}"))
                {
                    idx += 1;
                }
                let created = UserProfile {
                    id: format!("custom-{idx}"),
                    name: format!("{} {:.1}cm", game_display_name(dst_game), cm_360),
                    game_id: dst_game,
                    dpi: dst_dpi,
                    game_sensitivity: dst_sens,
                    cm_360,
                    horizontal_fov,
                    use_direct_cm360: false,
                };
                match calibrate_from_profile(&created)
                    .map_err(|e| e.to_string())
                    .and_then(|_| profiles.create(created.clone()).map_err(|e| e.to_string()))
                    .and_then(|_| {
                        profiles
                            .select_active(&created.id)
                            .map_err(|e| e.to_string())
                    }) {
                    Ok(()) => {
                        let label = created.name.clone();
                        bridge.selected_id = Some(created.id.clone());
                        bridge.draft = Some(created);
                        bridge.converter.tab_active = false;
                        bridge.pending_sync_inputs = true;
                        bridge.status = Some(StatusDto {
                            text: format!("Created & activated \"{label}\"."),
                            is_error: false,
                        });
                    }
                    Err(err) => {
                        bridge.status = Some(StatusDto {
                            text: format!("Could not save profile: {err}"),
                            is_error: true,
                        });
                    }
                }
            } else {
                let base = bridge
                    .draft
                    .clone()
                    .or_else(|| profiles.active_profile().cloned())
                    .unwrap_or_else(|| UserProfile::default_for_game(dst_game));
                let loaded = UserProfile {
                    id: base.id.clone(),
                    name: base.name,
                    game_id: dst_game,
                    dpi: dst_dpi,
                    game_sensitivity: dst_sens,
                    cm_360,
                    horizontal_fov,
                    use_direct_cm360: false,
                };
                bridge.selected_id = Some(loaded.id.clone());
                bridge.draft = Some(loaded);
                bridge.converter.tab_active = false;
                bridge.pending_sync_inputs = true;
                bridge.status = Some(StatusDto {
                    text: format!(
                        "Loaded converted {} ({:.4}) into draft. Click Apply to save.",
                        game_display_name(dst_game),
                        dst_sens
                    ),
                    is_error: false,
                });
            }
            bridge.needs_push = true;
        }
        _ => {}
    }
}

fn handle_crosshair_cmd(cmd: IpcCommand, ctx: &mut IpcContext<'_, '_>) {
    let IpcContext {
        bridge, settings, ..
    } = ctx;

    match cmd {
        IpcCommand::SelectCrosshairProfile { id } => {
            match settings.crosshair_profiles.select_active(&id) {
                Ok(selected) => {
                    selected.apply_to_config(&mut settings.crosshair);
                    bridge.status = Some(StatusDto {
                        text: format!("Active crosshair: \"{}\".", selected.name),
                        is_error: false,
                    });
                }
                Err(err) => {
                    bridge.status = Some(StatusDto {
                        text: format!("{err}"),
                        is_error: true,
                    });
                }
            }
            bridge.needs_push = true;
        }
        IpcCommand::CreateCrosshairProfile => {
            let mut created = CrosshairProfile::default();
            created.capture_from_config(&settings.crosshair);
            created.id = String::new();
            created.name = format!(
                "Custom Crosshair {}",
                settings.crosshair_profiles.list().len() + 1
            );
            match settings.crosshair_profiles.create(created) {
                Ok(saved) => {
                    saved.apply_to_config(&mut settings.crosshair);
                    bridge.status = Some(StatusDto {
                        text: format!("Created crosshair \"{}\".", saved.name),
                        is_error: false,
                    });
                }
                Err(err) => {
                    bridge.status = Some(StatusDto {
                        text: format!("Create failed: {err}"),
                        is_error: true,
                    });
                }
            }
            bridge.needs_push = true;
        }
        IpcCommand::DuplicateCrosshairProfile { id } => {
            match settings.crosshair_profiles.duplicate(&id) {
                Ok(cloned) => {
                    cloned.apply_to_config(&mut settings.crosshair);
                    bridge.status = Some(StatusDto {
                        text: format!("Duplicated crosshair \"{}\".", cloned.name),
                        is_error: false,
                    });
                }
                Err(err) => {
                    bridge.status = Some(StatusDto {
                        text: format!("Duplicate failed: {err}"),
                        is_error: true,
                    });
                }
            }
            bridge.needs_push = true;
        }
        IpcCommand::RenameCrosshairProfile { id, name } => {
            match settings.crosshair_profiles.rename_active(&id, &name) {
                Ok(updated) => {
                    bridge.status = Some(StatusDto {
                        text: format!("Renamed crosshair to \"{}\".", updated.name),
                        is_error: false,
                    });
                }
                Err(err) => {
                    bridge.status = Some(StatusDto {
                        text: format!("Rename failed: {err}"),
                        is_error: true,
                    });
                }
            }
            bridge.needs_push = true;
        }
        IpcCommand::DeleteCrosshairProfile { id } => {
            match settings.crosshair_profiles.delete(&id) {
                Ok(fallback) => {
                    fallback.apply_to_config(&mut settings.crosshair);
                    bridge.status = Some(StatusDto {
                        text: format!("Deleted crosshair. Active: \"{}\".", fallback.name),
                        is_error: false,
                    });
                }
                Err(err) => {
                    bridge.status = Some(StatusDto {
                        text: format!("{err}"),
                        is_error: true,
                    });
                }
            }
            bridge.needs_push = true;
        }
        IpcCommand::ExportCrosshairProfileJson { id } => {
            match settings.crosshair_profiles.export_json(&id) {
                Ok(json) => {
                    let name = settings
                        .crosshair_profiles
                        .list()
                        .iter()
                        .find(|p| p.id == id)
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| id.clone());
                    let safe_slug = crate::sanitize_filename_slug(&id, "export");
                    bridge.export_seq = bridge.export_seq.saturating_add(1);
                    bridge.exported_crosshair = Some(ExportedProfileDto {
                        export_seq: bridge.export_seq,
                        id,
                        name: name.clone(),
                        filename: format!("aimrituals-crosshair-{safe_slug}.json"),
                        json,
                    });
                    bridge.status = Some(StatusDto {
                        text: format!("Exported crosshair \"{name}\"."),
                        is_error: false,
                    });
                }
                Err(err) => {
                    bridge.status = Some(StatusDto {
                        text: format!("Export failed: {err}"),
                        is_error: true,
                    });
                }
            }
            bridge.needs_push = true;
        }
        IpcCommand::ImportCrosshairProfileJson { json } => {
            if payload_exceeds_limit(&json, MAX_IMPORT_JSON_BYTES, "Crosshair import", bridge) {
                return;
            }
            match settings.crosshair_profiles.import_json(&json) {
                Ok(imported) => {
                    imported.apply_to_config(&mut settings.crosshair);
                    bridge.status = Some(StatusDto {
                        text: format!("Imported crosshair \"{}\".", imported.name),
                        is_error: false,
                    });
                }
                Err(err) => {
                    bridge.status = Some(StatusDto {
                        text: format!("Import failed: {err}"),
                        is_error: true,
                    });
                }
            }
            bridge.needs_push = true;
        }
        _ => {}
    }
}

fn handle_routine_cmd(cmd: IpcCommand, ctx: &mut IpcContext<'_, '_>) {
    let IpcContext {
        bridge,
        profiles,
        routines,
        routine_run,
        training_cfg,
        session_data,
        next_state,
        redraw,
        ui_sfx,
        ..
    } = ctx;

    match cmd {
        IpcCommand::SetTrainingSetupTab {
            routines: want_routines,
        } => {
            bridge.routines_tab = want_routines;
            bridge.status = None;
            bridge.needs_push = true;
        }
        IpcCommand::SelectRoutine { id } => {
            match routines.select_active(&id) {
                Ok(_) => bridge.status = None,
                Err(err) => {
                    bridge.status = Some(StatusDto {
                        text: format!("{err}"),
                        is_error: true,
                    });
                }
            }
            bridge.needs_push = true;
        }
        IpcCommand::CreateRoutine => {
            let draft = crate::training::routines::TrainingRoutine {
                id: String::new(),
                name: format!("Custom Routine {}", routines.list().len() + 1),
                ..Default::default()
            };
            match routines.create(draft) {
                Ok(saved) => {
                    bridge.status = Some(StatusDto {
                        text: format!("Created routine \"{}\".", saved.name),
                        is_error: false,
                    });
                }
                Err(err) => {
                    bridge.status = Some(StatusDto {
                        text: format!("Create failed: {err}"),
                        is_error: true,
                    });
                }
            }
            bridge.needs_push = true;
        }
        IpcCommand::DuplicateRoutine { id } => {
            match routines.duplicate(&id) {
                Ok(cloned) => {
                    bridge.status = Some(StatusDto {
                        text: format!("Duplicated routine \"{}\".", cloned.name),
                        is_error: false,
                    });
                }
                Err(err) => {
                    bridge.status = Some(StatusDto {
                        text: format!("Duplicate failed: {err}"),
                        is_error: true,
                    });
                }
            }
            bridge.needs_push = true;
        }
        IpcCommand::DeleteRoutine { id } => {
            match routines.delete(&id) {
                Ok(fallback) => {
                    bridge.status = Some(StatusDto {
                        text: format!("Deleted routine. Active: \"{}\".", fallback.name),
                        is_error: false,
                    });
                }
                Err(err) => {
                    bridge.status = Some(StatusDto {
                        text: format!("{err}"),
                        is_error: true,
                    });
                }
            }
            bridge.needs_push = true;
        }
        IpcCommand::SaveRoutine { routine } => {
            match routines.update(routine) {
                Ok(saved) => {
                    bridge.status = Some(StatusDto {
                        text: format!("Saved routine \"{}\".", saved.name),
                        is_error: false,
                    });
                }
                Err(err) => {
                    bridge.status = Some(StatusDto {
                        text: format!("Save failed: {err}"),
                        is_error: true,
                    });
                }
            }
            bridge.needs_push = true;
        }
        IpcCommand::StartRoutine { id } => {
            let selected = id
                .as_deref()
                .and_then(|rid| routines.select_active(rid).ok())
                .or_else(|| routines.active_routine().cloned());
            if let Some(routine) = selected {
                let (pid, pname) = profiles
                    .active_profile()
                    .map(|p| (p.id.as_str(), p.name.as_str()))
                    .unwrap_or(("default", "Default"));
                if routine_run.start_routine(&routine, training_cfg, pid, pname) {
                    bridge.draft = None;
                    bridge.status = None;
                    bridge.profiles_from_pause = false;
                    bridge.setup_from_pause = false;
                    bridge.settings_from_pause = false;
                    bridge.needs_push = false;
                    session_data.pending_fresh_start = true;
                    ui_sfx.write(UiSfxEvent(UiSfxKind::Launch));
                    next_state.set(AppState::Training);
                    redraw.write(bevy::window::RequestRedraw);
                }
            } else {
                ui_sfx.write(UiSfxEvent(UiSfxKind::Error));
                bridge.status = Some(StatusDto {
                    text: "No valid routine selected.".to_string(),
                    is_error: true,
                });
                bridge.needs_push = true;
            }
        }
        IpcCommand::ExportRoutineJson { id } => {
            match routines.export_routine_json(&id) {
                Ok(json) => {
                    let name = routines
                        .list()
                        .iter()
                        .find(|r| r.id == id)
                        .map(|r| r.name.clone())
                        .unwrap_or_else(|| id.clone());
                    let safe_slug = crate::sanitize_filename_slug(&id, "export");
                    bridge.export_seq = bridge.export_seq.saturating_add(1);
                    bridge.exported_routine = Some(ExportedProfileDto {
                        export_seq: bridge.export_seq,
                        id,
                        name: name.clone(),
                        filename: format!("aimrituals-routine-{safe_slug}.json"),
                        json,
                    });
                    bridge.status = Some(StatusDto {
                        text: format!("Exported routine \"{name}\"."),
                        is_error: false,
                    });
                }
                Err(err) => {
                    bridge.status = Some(StatusDto {
                        text: format!("Export failed: {err}"),
                        is_error: true,
                    });
                }
            }
            bridge.needs_push = true;
        }
        IpcCommand::ImportRoutineJson { json } => {
            if payload_exceeds_limit(&json, MAX_IMPORT_JSON_BYTES, "Routine import", bridge) {
                return;
            }
            match routines.import_routine_json(&json) {
                Ok(imported) => {
                    bridge.status = Some(StatusDto {
                        text: format!("Imported routine \"{}\".", imported.name),
                        is_error: false,
                    });
                }
                Err(err) => {
                    bridge.status = Some(StatusDto {
                        text: format!("Import failed: {err}"),
                        is_error: true,
                    });
                }
            }
            bridge.needs_push = true;
        }
        _ => {}
    }
}

fn handle_settings_diag_cmd(cmd: IpcCommand, ctx: &mut IpcContext<'_, '_>) {
    let IpcContext {
        bridge,
        profiles,
        settings,
        training_cfg,
        routine_run,
        session_data,
        activity,
        perf_stats,
        applied_perf,
        pending_restart,
        ui_sfx,
        redraw,
        windows,
        ..
    } = ctx;

    match cmd {
        IpcCommand::CopyToClipboard { text } => {
            if payload_exceeds_limit(&text, MAX_CLIPBOARD_TEXT_BYTES, "Clipboard copy", bridge) {
                return;
            }
            copy_text_to_clipboard(bridge, text, "Copied to clipboard.".to_string());
        }
        IpcCommand::OpenLogsFolder => {
            match open_logs_directory() {
                Ok(_dir) => {
                    bridge.status = Some(StatusDto {
                        text: "Opened logs folder.".to_string(),
                        is_error: false,
                    });
                }
                Err(err) => {
                    tracing::warn!(?err, "Failed to open logs directory");
                    bridge.status = Some(StatusDto {
                        text: format!("Could not open logs folder: {err}"),
                        is_error: true,
                    });
                }
            }
            bridge.needs_push = true;
        }
        IpcCommand::CopySystemInfo => {
            let summary = format_system_info_summary(settings, perf_stats, applied_perf.as_deref());
            copy_text_to_clipboard(
                bridge,
                summary,
                "Copied system info summary to clipboard.".to_string(),
            );
        }
        IpcCommand::OpenSupportLink => {
            match open_external_url(crate::SUPPORT_KOFI_URL) {
                Ok(()) => {
                    bridge.status = Some(StatusDto {
                        text: "Opened Ko-fi support page in your browser.".to_string(),
                        is_error: false,
                    });
                }
                Err(err) => {
                    tracing::warn!(?err, "Failed to open support URL");
                    bridge.status = Some(StatusDto {
                        text: format!("Could not open support page: {err}"),
                        is_error: true,
                    });
                }
            }
            bridge.needs_push = true;
        }
        IpcCommand::DismissCrashNotice => {
            if let Some(notice) = settings.storage.crash_notice.take() {
                settings.storage.warnings.retain(|w| w != &notice);
            }
            bridge.needs_push = true;
        }
        IpcCommand::PlayUiSfx { kind } => {
            ui_sfx.write(UiSfxEvent(kind));
        }
        IpcCommand::FixParityIssue { key } => {
            match apply_parity_fix(&key, bridge, profiles, settings, windows) {
                Ok(msg) => {
                    ui_sfx.write(UiSfxEvent(UiSfxKind::Confirm));
                    bridge.status = Some(StatusDto {
                        text: msg,
                        is_error: false,
                    });
                }
                Err(err) => {
                    ui_sfx.write(UiSfxEvent(UiSfxKind::Error));
                    bridge.status = Some(StatusDto {
                        text: format!("Parity fix failed: {err}"),
                        is_error: true,
                    });
                }
            }
            bridge.needs_push = true;
        }
        IpcCommand::DismissParityIssue { key } => {
            let msg = apply_parity_dismiss(&key, &mut settings.perf);
            ui_sfx.write(UiSfxEvent(UiSfxKind::Click));
            bridge.status = Some(StatusDto {
                text: msg,
                is_error: false,
            });
            bridge.needs_push = true;
        }
        IpcCommand::UpdateSettings(patch) => {
            apply_settings_patch(*patch, settings, training_cfg, windows);
            bridge.needs_push = true;
        }
        IpcCommand::ResetSettingsDefaults => {
            if routine_run.active {
                routine_run.clear_and_restore(training_cfg);
            } else {
                routine_run.clear_all();
            }
            reset_all_settings_to_defaults(
                &mut settings.audio,
                &mut settings.crosshair,
                &mut settings.viewmodel,
                &mut settings.frame,
                &mut settings.runtime,
                training_cfg,
                &mut settings.perf,
                profiles,
                &mut settings.crosshair_profiles,
                Some(&mut settings.arena),
            );
            settings.window_sync.needs_window_apply = true;
            session_data.pending_fresh_start = true;
            apply_vsync_for_state(settings.frame.vsync, false, windows);
            bridge.status = Some(StatusDto {
                text: "Restored default settings.".to_string(),
                is_error: false,
            });
            bridge.needs_push = true;
        }
        IpcCommand::RestartApp => {
            if let Some(pending) = pending_restart {
                pending.requested = true;
            } else {
                bridge.status = Some(StatusDto {
                    text: "Restart is unavailable in this environment.".to_string(),
                    is_error: true,
                });
                bridge.needs_push = true;
            }
        }
        IpcCommand::CycleFpsMode => {
            settings.frame.fps_display = settings.frame.fps_display.next();
            tracing::info!(
                mode = settings.frame.fps_display.as_str(),
                "FPS overlay mode changed"
            );
            bridge.needs_push = true;
        }
        IpcCommand::ToggleFullscreen => {
            if let Ok(mut window) = windows.single_mut()
                && crate::settings::toggle_primary_window_fullscreen(
                    &mut window,
                    Some(&mut settings.runtime),
                    Some(&mut settings.window_sync),
                    Some(activity),
                    redraw,
                )
                .is_some()
            {
                bridge.needs_push = true;
            }
        }
        IpcCommand::WebviewFocus { focused } => {
            activity.webview_focused = focused;
            if focused {
                activity.clear_webview_focus_grace();
            } else if !crate::app::is_external_window_foreground() {
                // Native WebView2 dropdown popups (`<select>` / `<input type="color">`) steal WebView
                // document focus briefly while staying inside this process; avoid dropping to 15 FPS.
                activity.begin_webview_focus_grace(std::time::Duration::from_millis(250));
            }
        }
        _ => {}
    }
}
