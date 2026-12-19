use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bevy::app::AppExit;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use serde::{Deserialize, Serialize};

use crate::app::states::AppState;
use crate::audio::AudioSettings;
use crate::camera::viewmodel::ViewmodelConfig;
use crate::core::performance::{FrameLimitConfig, PerformanceSettings};
use crate::profiles::manager::ProfileManager;
use crate::training::routines::RoutineManager;
use crate::training::session::SessionConfig;
use crate::ui::hud::CrosshairConfig;
use crate::world::arena::ArenaCustomization;

use super::apply_window_settings_inner;
use super::crosshairs::CrosshairProfileManager;
use super::schema::{
    AppRuntimeSettings, AppSettingsFile, GraphicsSettingsFile, PendingAppRestart,
    PerformanceSection, SETTINGS_VERSION, SettingsStorageStatus, StartupAppliedPerf,
    WindowSyncState,
};
use crate::training::routines::RoutineRunState;

/// Startup bundle pre-loaded once before plugins initialize so `app.toml` is not parsed twice.
#[derive(Resource, Default)]
pub struct StartupLoadedSettings(pub Option<LoadedSettingsBundle>);

/// Resolves the root settings directory (`%APPDATA%/AimRituals/settings`).
pub fn resolve_settings_directory() -> PathBuf {
    crate::resolve_app_data_dir().join("settings")
}

/// Reads `[performance]` from `settings/app.toml` at app bootstrap without mutating files.
pub fn load_startup_performance_section() -> PerformanceSection {
    let path = resolve_settings_directory().join("app.toml");
    let Ok(raw) = fs::read_to_string(path) else {
        return PerformanceSection::default();
    };
    match toml::from_str::<AppSettingsFile>(&raw) {
        Ok(parsed) if parsed.version.trim() == SETTINGS_VERSION => parsed.sanitized().performance,
        _ => PerformanceSection::default(),
    }
}

#[derive(Resource)]
pub(super) struct SettingsPersistenceState {
    pub last_saved_app: AppSettingsFile,
    pub last_saved_graphics: GraphicsSettingsFile,
    pub dirty_since: Option<Instant>,
    pub pending_app: bool,
    pub pending_graphics: bool,
    worker: crate::BackgroundIoWorker,
}

#[derive(Debug, Clone)]
pub struct LoadedSettingsBundle {
    pub app: AppSettingsFile,
    pub graphics: GraphicsSettingsFile,
    pub warnings: Vec<String>,
}

fn atomic_write_toml<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let body = toml::to_string_pretty(value)
        .map_err(|err| format!("Failed encoding {}: {err}", path.display()))?;
    let tmp_path = path.with_extension("toml.tmp");
    crate::atomic_write_bytes(path, &tmp_path, body.as_bytes())
        .map_err(|err| format!("Failed saving {}: {err}", path.display()))
}

/// Loads `app.toml` and `graphics.toml` from `dir`, seeding missing files and recovering corrupt ones.
pub fn load_settings_from_dir(dir: &Path) -> LoadedSettingsBundle {
    let mut warnings = Vec::new();
    if let Err(err) = fs::create_dir_all(dir) {
        warnings.push(format!(
            "Could not create settings directory {}: {err}. Using temporary in-memory defaults.",
            dir.display()
        ));
        return LoadedSettingsBundle {
            app: AppSettingsFile::default(),
            graphics: GraphicsSettingsFile::default(),
            warnings,
        };
    }

    let app_path = dir.join("app.toml");
    let app = load_or_init_toml(
        &app_path,
        "settings/app.toml",
        |v| &v.version,
        AppSettingsFile::sanitized,
        &mut warnings,
    );

    let graphics_path = dir.join("graphics.toml");
    let graphics = load_or_init_toml(
        &graphics_path,
        "settings/graphics.toml",
        |v| &v.version,
        GraphicsSettingsFile::sanitized,
        &mut warnings,
    );

    LoadedSettingsBundle {
        app,
        graphics,
        warnings,
    }
}

fn load_or_init_toml<T, V, S>(
    path: &Path,
    label: &str,
    version_of: V,
    sanitize: S,
    warnings: &mut Vec<String>,
) -> T
where
    T: Default + Serialize + for<'de> Deserialize<'de>,
    V: Fn(&T) -> &str,
    S: FnOnce(T) -> T,
{
    match fs::read_to_string(path) {
        Ok(raw) => match toml::from_str::<T>(&raw) {
            Ok(parsed) => {
                let ver = version_of(&parsed).trim();
                if ver != SETTINGS_VERSION {
                    let msg = format!(
                        "{label} has unsupported version {ver:?} (expected {SETTINGS_VERSION:?}); using defaults without overwriting your file."
                    );
                    tracing::warn!("{msg}");
                    warnings.push(msg);
                    T::default()
                } else {
                    sanitize(parsed)
                }
            }
            Err(err) => {
                let msg = format!(
                    "{label} is corrupted ({err}); using defaults without overwriting your file."
                );
                tracing::warn!("{msg}");
                warnings.push(msg);
                T::default()
            }
        },
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            let defaults = T::default();
            if let Err(write_err) = atomic_write_toml(path, &defaults) {
                let msg = format!("{label} could not be created: {write_err}");
                tracing::warn!("{msg}");
                warnings.push(msg);
            }
            defaults
        }
        Err(err) => {
            let msg = format!("{label} could not be read ({err}); using defaults.");
            tracing::warn!("{msg}");
            warnings.push(msg);
            T::default()
        }
    }
}

/// Persists `app.toml` and `graphics.toml` atomically into `dir`.
pub fn save_settings_to_dir(
    dir: &Path,
    app: &AppSettingsFile,
    graphics: &GraphicsSettingsFile,
) -> Result<(), String> {
    atomic_write_toml(&dir.join("app.toml"), app)?;
    atomic_write_toml(&dir.join("graphics.toml"), graphics)?;
    Ok(())
}

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct StartupSettingsTargets<'w> {
    audio: ResMut<'w, AudioSettings>,
    crosshair: ResMut<'w, CrosshairConfig>,
    viewmodel: ResMut<'w, ViewmodelConfig>,
    frame: ResMut<'w, FrameLimitConfig>,
    session: ResMut<'w, SessionConfig>,
    perf: ResMut<'w, PerformanceSettings>,
    arena: ResMut<'w, ArenaCustomization>,
    runtime: ResMut<'w, AppRuntimeSettings>,
    win_sync: ResMut<'w, WindowSyncState>,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn load_and_apply_startup_settings(
    mut commands: Commands,
    bg_io: Option<Res<crate::BackgroundIoWorker>>,
    mut startup_bundle: Option<ResMut<StartupLoadedSettings>>,
    startup_perf: Option<Res<StartupAppliedPerf>>,
    crash_recovery: Option<Res<crate::CrashRecoveryNotice>>,
    mut profiles: ResMut<ProfileManager>,
    mut crosshair_profiles: ResMut<CrosshairProfileManager>,
    mut routines: ResMut<RoutineManager>,
    mut targets: StartupSettingsTargets,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    if let Some(applied) = startup_perf {
        targets.perf.applied_worker_threads = applied.worker_threads;
        targets.perf.applied_max_frame_latency = applied.max_frame_latency;
        targets.perf.applied_gpu_preference = applied.gpu_preference.clone();
    }

    let worker = bg_io
        .as_deref()
        .cloned()
        .unwrap_or_else(crate::BackgroundIoWorker::new);
    profiles.attach_io_worker(worker.clone());

    let base_dir = resolve_settings_directory();
    let mut loaded = startup_bundle
        .as_mut()
        .and_then(|b| b.0.take())
        .unwrap_or_else(|| load_settings_from_dir(&base_dir));
    commands.remove_resource::<StartupLoadedSettings>();
    let crash_notice = crash_recovery.and_then(|c| c.0.clone());
    if let Some(ref crash_msg) = crash_notice {
        loaded.warnings.insert(0, crash_msg.clone());
    }
    if !crosshair_profiles.was_loaded_from_disk() {
        *crosshair_profiles = CrosshairProfileManager::load_default();
    }
    crosshair_profiles.attach_io_worker(worker.clone());
    loaded
        .warnings
        .extend(crosshair_profiles.startup_warnings().iter().cloned());
    if !routines.was_loaded_from_disk() {
        *routines = RoutineManager::load_default();
    }
    routines.attach_io_worker(worker.clone());
    loaded
        .warnings
        .extend(routines.startup_warnings().iter().cloned());

    loaded
        .graphics
        .apply_to_resources(&mut targets.frame, &mut targets.runtime);
    loaded.app.apply_to_resources(
        &mut targets.audio,
        &mut targets.crosshair,
        &mut targets.viewmodel,
        &mut targets.session,
        &mut targets.perf,
        &mut profiles,
        Some(&mut crosshair_profiles),
        Some(&mut targets.arena),
    );
    apply_window_settings_inner(
        &mut windows,
        &targets.runtime,
        &targets.frame,
        false,
        &mut targets.win_sync,
        None,
        None,
    );

    let clean_load = loaded.warnings.is_empty();
    let post_app = AppSettingsFile::from_resources(
        &targets.audio,
        &targets.crosshair,
        &targets.viewmodel,
        &targets.session,
        &targets.perf,
        &profiles,
        Some(&crosshair_profiles),
        Some(&targets.arena),
    );
    let post_graphics = GraphicsSettingsFile::from_resources(&targets.frame, &targets.runtime);

    let app_toml_path = base_dir.join("app.toml");
    let graphics_toml_path = base_dir.join("graphics.toml");

    if clean_load && post_app != loaded.app {
        let _ = atomic_write_toml(&app_toml_path, &post_app);
    }

    commands.insert_resource(SettingsStorageStatus {
        app_toml_path,
        graphics_toml_path,
        base_dir,
        warnings: loaded.warnings,
        crash_notice,
        last_save_error: None,
    });
    commands.insert_resource(SettingsPersistenceState {
        last_saved_app: post_app,
        last_saved_graphics: post_graphics,
        dirty_since: None,
        pending_app: false,
        pending_graphics: false,
        worker,
    });

    tracing::info!(
        width = targets.runtime.resolution_width,
        height = targets.runtime.resolution_height,
        fullscreen = targets.runtime.fullscreen,
        ui_scale = targets.runtime.ui_scale_percent,
        "Loaded startup settings"
    );
}

const PERSIST_DEBOUNCE_MS: u64 = 350;

#[allow(clippy::too_many_arguments)]
pub(super) fn persist_settings_on_change(
    app_state: Res<State<AppState>>,
    mut exit_events: MessageReader<AppExit>,
    mut pending_restart: Option<ResMut<PendingAppRestart>>,
    audio: Res<AudioSettings>,
    crosshair: Res<CrosshairConfig>,
    viewmodel: Res<ViewmodelConfig>,
    frame: Res<FrameLimitConfig>,
    runtime: Res<AppRuntimeSettings>,
    session: Res<SessionConfig>,
    routine_run: Option<Res<RoutineRunState>>,
    perf: Res<PerformanceSettings>,
    profiles: Res<ProfileManager>,
    mut crosshair_profiles: ResMut<CrosshairProfileManager>,
    arena: Res<ArenaCustomization>,
    mut persist: ResMut<SettingsPersistenceState>,
    mut status: ResMut<SettingsStorageStatus>,
) {
    if let Some(worker_err) = persist.worker.poll_error()
        && status.last_save_error.as_deref() != Some(worker_err.as_str())
    {
        status.last_save_error = Some(worker_err);
    }

    let routine_active = routine_run.as_deref().is_some_and(|r| r.active);
    let app_resource_changed = audio.is_changed()
        || crosshair.is_changed()
        || viewmodel.is_changed()
        || (session.is_changed() && !routine_active)
        || perf.is_changed()
        || profiles.is_changed()
        || crosshair_profiles.is_changed()
        || crosshair_profiles.has_dirty_active_sync()
        || arena.is_changed();
    let gfx_resource_changed = frame.is_changed() || runtime.is_changed();

    if app_resource_changed {
        persist.pending_app = true;
        persist.dirty_since = Some(Instant::now());
    }
    if gfx_resource_changed {
        persist.pending_graphics = true;
        persist.dirty_since = Some(Instant::now());
    }

    let restarting = pending_restart.as_ref().is_some_and(|r| r.requested);
    let exiting = !exit_events.is_empty() || restarting;
    if !exit_events.is_empty() {
        exit_events.clear();
    }

    if !persist.pending_app
        && !persist.pending_graphics
        && !crosshair_profiles.has_dirty_active_sync()
    {
        if exiting {
            persist.worker.flush();
            if let Some(r) = pending_restart.as_deref_mut()
                && r.requested
            {
                r.requested = false;
                r.ready_to_spawn = true;
            }
        }
        return;
    }

    let flush_now = exiting
        || *app_state.get() == AppState::Training
        || persist
            .dirty_since
            .is_some_and(|t| t.elapsed() >= Duration::from_millis(PERSIST_DEBOUNCE_MS));
    if !flush_now {
        return;
    }

    if exiting {
        persist.worker.flush();
    }

    for (dirty_id, final_path, tmp_path, body) in crosshair_profiles.take_dirty_writes() {
        if exiting {
            if let Err(err) = crate::atomic_write_bytes(&final_path, &tmp_path, body.as_bytes()) {
                status.last_save_error =
                    Some(format!("Failed saving {}: {err}", final_path.display()));
            }
        } else {
            persist
                .worker
                .enqueue_keyed(format!("crosshair:{dirty_id}"), move || {
                    crate::atomic_write_bytes(&final_path, &tmp_path, body.as_bytes())
                        .map_err(|err| format!("Failed saving {}: {err}", final_path.display()))
                });
        }
    }

    if persist.pending_app {
        persist.pending_app = false;
        let persisted_session = routine_run
            .as_deref()
            .and_then(|r| {
                if r.active {
                    r.saved_single_config.as_ref()
                } else {
                    None
                }
            })
            .unwrap_or(&session);
        let current_app = AppSettingsFile::from_resources(
            &audio,
            &crosshair,
            &viewmodel,
            persisted_session,
            &perf,
            &profiles,
            Some(&crosshair_profiles),
            Some(&arena),
        );
        if current_app != persist.last_saved_app {
            let final_path = status.app_toml_path.clone();
            persist.last_saved_app = current_app.clone();
            if exiting {
                if let Err(err) = atomic_write_toml(&final_path, &current_app) {
                    status.last_save_error = Some(err);
                }
            } else {
                persist.worker.enqueue_keyed("app_toml", move || {
                    atomic_write_toml(&final_path, &current_app)
                });
            }
        }
    }

    if persist.pending_graphics {
        persist.pending_graphics = false;
        let current_graphics = GraphicsSettingsFile::from_resources(&frame, &runtime);
        if current_graphics != persist.last_saved_graphics {
            let final_path = status.graphics_toml_path.clone();
            persist.last_saved_graphics = current_graphics.clone();
            if exiting {
                if let Err(err) = atomic_write_toml(&final_path, &current_graphics) {
                    status.last_save_error = Some(err);
                }
            } else {
                persist.worker.enqueue_keyed("graphics_toml", move || {
                    atomic_write_toml(&final_path, &current_graphics)
                });
            }
        }
    }

    persist.dirty_since = None;
    if let Some(r) = pending_restart.as_deref_mut()
        && r.requested
    {
        r.requested = false;
        r.ready_to_spawn = true;
    }
    if !exiting && status.last_save_error.is_some() && !persist.worker.has_errors() {
        status.last_save_error = None;
    }
}

pub(super) fn execute_pending_app_restart(
    mut pending_restart: ResMut<PendingAppRestart>,
    mut status: ResMut<SettingsStorageStatus>,
    mut exit: MessageWriter<AppExit>,
) {
    if !pending_restart.ready_to_spawn {
        return;
    }
    pending_restart.ready_to_spawn = false;
    let Ok(exe) = std::env::current_exe() else {
        status.last_save_error = Some("Restart failed: could not locate executable.".to_string());
        return;
    };
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    match std::process::Command::new(&exe).args(args).spawn() {
        Ok(_child) => {
            tracing::info!(exe = %exe.display(), "Relaunching AimRituals after settings change");
            exit.write(AppExit::Success);
        }
        Err(err) => {
            let msg = format!("Failed to restart {}: {err}", exe.display());
            tracing::error!("{msg}");
            status.last_save_error = Some(msg);
        }
    }
}
