pub mod crosshairs;
pub mod persistence;
pub mod schema;

use std::time::{Duration, Instant};

use bevy::app::AppExit;
use bevy::prelude::*;
use bevy::window::{MonitorSelection, PrimaryWindow, RequestRedraw, WindowMode};
use crosshairs::CrosshairProfileManager;

use crate::app::states::AppState;
use crate::audio::AudioSettings;
use crate::camera::viewmodel::ViewmodelConfig;
use crate::core::performance::{
    FrameLimitConfig, PerformanceSettings, WindowActivityState, apply_vsync_for_state,
};
use crate::profiles::manager::ProfileManager;
use crate::training::session::SessionConfig;
use crate::ui::hud::CrosshairConfig;
use crate::world::arena::ArenaCustomization;

pub use persistence::{
    LoadedSettingsBundle, StartupLoadedSettings, load_settings_from_dir,
    load_startup_performance_section, resolve_settings_directory, save_settings_to_dir,
};
pub use schema::{
    AppRuntimeSettings, AppSettingsFile, ArenaSection, AudioSection, CrosshairSection,
    GraphicsSettingsFile, HudSection, LastSessionSection, PendingAppRestart, PerformanceSection,
    RESOLUTION_PRESETS, SETTINGS_VERSION, SettingsStorageStatus, StartupAppliedPerf,
    UI_SCALE_PRESETS, WindowSyncState, sanitize_ui_scale,
};

use persistence::{
    SettingsPersistenceState, execute_pending_app_restart, load_and_apply_startup_settings,
    persist_settings_on_change,
};

/// Resets user-facing settings resources cleanly to factory defaults while keeping active profile.
#[allow(clippy::too_many_arguments)]
pub fn reset_all_settings_to_defaults(
    audio: &mut AudioSettings,
    crosshair: &mut CrosshairConfig,
    viewmodel: &mut ViewmodelConfig,
    frame: &mut FrameLimitConfig,
    runtime: &mut AppRuntimeSettings,
    session: &mut SessionConfig,
    perf: &mut PerformanceSettings,
    profiles: &mut ProfileManager,
    crosshair_profiles: &mut CrosshairProfileManager,
    arena: Option<&mut ArenaCustomization>,
) {
    let gfx_def = GraphicsSettingsFile::default();
    let applied_threads = perf.applied_worker_threads;
    let applied_latency = perf.applied_max_frame_latency;
    let applied_gpu = perf.applied_gpu_preference.clone();
    *audio = AudioSettings::default();
    *crosshair = CrosshairConfig::default();
    *viewmodel = ViewmodelConfig::default();
    *perf = PerformanceSettings::default();
    perf.applied_worker_threads = applied_threads;
    perf.applied_max_frame_latency = applied_latency;
    perf.applied_gpu_preference = applied_gpu;
    gfx_def.apply_to_resources(frame, runtime);
    let _ = crosshair_profiles.select_active("xhair-cross-dot");
    let mut keep_profile = AppSettingsFile::default();
    keep_profile.session.active_profile_id = profiles.active_id().to_string();
    keep_profile.session.last_mode = session.mode.id().to_string();
    keep_profile.session.last_difficulty = session.difficulty.id().to_string();
    keep_profile.session.duration_secs = session.duration_secs;
    keep_profile.session.target_size_scale = session.target_size_scale;
    keep_profile.crosshair.active_profile_id = crosshair_profiles.active_id().to_string();
    keep_profile.apply_to_resources(
        audio,
        crosshair,
        viewmodel,
        session,
        perf,
        profiles,
        Some(crosshair_profiles),
        arena,
    );
}

/// Computes safe windowed dimensions so unwindowing from native fullscreen never clips off-screen.
pub fn safe_windowed_size(
    requested_w: u32,
    requested_h: u32,
    current_fs_w: u32,
    current_fs_h: u32,
) -> (u32, u32) {
    let w = requested_w.clamp(960, 7680);
    let h = requested_h.clamp(540, 4320);
    if current_fs_w >= 1600 && current_fs_h >= 900 && (w >= current_fs_w || h >= current_fs_h) {
        (
            ((current_fs_w * 3) / 4).clamp(1280, 2560),
            ((current_fs_h * 3) / 4).clamp(720, 1440),
        )
    } else {
        (w, h)
    }
}

/// Toggles between borderless fullscreen and windowed cleanly with double-trigger debouncing.
pub fn toggle_primary_window_fullscreen(
    window: &mut Window,
    runtime: Option<&mut AppRuntimeSettings>,
    win_sync: Option<&mut WindowSyncState>,
    activity: Option<&mut WindowActivityState>,
    redraw: &mut MessageWriter<RequestRedraw>,
) -> Option<bool> {
    let now = Instant::now();
    if let Some(sync) = win_sync.as_ref()
        && sync
            .last_fullscreen_toggle
            .is_some_and(|prev| now.duration_since(prev) < Duration::from_millis(160))
    {
        return None;
    }

    let (req_w, req_h) = runtime.as_ref().map_or((1280, 720), |rt| {
        (rt.resolution_width, rt.resolution_height)
    });
    let is_fullscreen = match window.mode {
        WindowMode::Windowed => {
            tracing::info!("Switching to borderless fullscreen");
            window.mode = WindowMode::BorderlessFullscreen(MonitorSelection::Current);
            true
        }
        _ => {
            let (win_w, win_h) = safe_windowed_size(
                req_w,
                req_h,
                window.resolution.physical_width(),
                window.resolution.physical_height(),
            );
            tracing::info!(width = win_w, height = win_h, "Switching to windowed mode");
            window.mode = WindowMode::Windowed;
            window.resolution.set_physical_resolution(win_w, win_h);
            false
        }
    };

    if let Some(rt) = runtime
        && rt.fullscreen != is_fullscreen
    {
        rt.fullscreen = is_fullscreen;
    }
    if let Some(sync) = win_sync {
        sync.needs_window_apply = false;
        sync.last_fullscreen_toggle = Some(now);
    }
    if let Some(act) = activity {
        act.boost_transitions(Duration::from_millis(300));
    }
    redraw.write(RequestRedraw);
    Some(is_fullscreen)
}

pub(super) fn apply_window_settings_inner(
    windows: &mut Query<&mut Window, With<PrimaryWindow>>,
    runtime: &AppRuntimeSettings,
    frame: &FrameLimitConfig,
    in_training: bool,
    win_sync: &mut WindowSyncState,
    activity: Option<&mut WindowActivityState>,
    redraw: Option<&mut MessageWriter<RequestRedraw>>,
) {
    let target_mode = if runtime.fullscreen {
        WindowMode::BorderlessFullscreen(MonitorSelection::Current)
    } else {
        WindowMode::Windowed
    };

    for mut window in windows.iter_mut() {
        let cur_w = window.resolution.physical_width();
        let cur_h = window.resolution.physical_height();
        let was_fullscreen = !matches!(window.mode, WindowMode::Windowed);
        let mode_changed = window.mode != target_mode;
        if mode_changed {
            window.mode = target_mode;
        }
        if !runtime.fullscreen {
            let (win_w, win_h) = if was_fullscreen {
                safe_windowed_size(
                    runtime.resolution_width,
                    runtime.resolution_height,
                    cur_w,
                    cur_h,
                )
            } else {
                (
                    runtime.resolution_width.clamp(960, 7680),
                    runtime.resolution_height.clamp(540, 4320),
                )
            };
            if cur_w != win_w || cur_h != win_h || mode_changed {
                window.resolution.set_physical_resolution(win_w, win_h);
            }
        }
    }
    apply_vsync_for_state(frame.vsync, in_training, windows);
    win_sync.needs_window_apply = false;
    if let Some(act) = activity {
        act.boost_transitions(Duration::from_millis(300));
    }
    if let Some(rw) = redraw {
        rw.write(RequestRedraw);
    }
}

fn apply_window_settings(
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    app_state: Option<Res<State<AppState>>>,
    runtime: Res<AppRuntimeSettings>,
    frame: Res<FrameLimitConfig>,
    mut win_sync: ResMut<WindowSyncState>,
    mut activity: Option<ResMut<WindowActivityState>>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let in_training = app_state
        .as_ref()
        .is_some_and(|s| *s.get() == AppState::Training);
    if win_sync.needs_window_apply {
        apply_window_settings_inner(
            &mut windows,
            &runtime,
            &frame,
            in_training,
            &mut win_sync,
            activity.as_deref_mut(),
            Some(&mut redraw),
        );
    } else if frame.is_changed() || app_state.is_some_and(|s| s.is_changed()) {
        apply_vsync_for_state(frame.vsync, in_training, &mut windows);
    }
}

/// Manages `%APPDATA%/AimRituals/settings/*.toml` persistence and startup hydration.
pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AppRuntimeSettings>()
            .init_resource::<WindowSyncState>()
            .init_resource::<CrosshairProfileManager>()
            .init_resource::<SettingsStorageStatus>()
            .init_resource::<PendingAppRestart>()
            .add_systems(PreStartup, load_and_apply_startup_settings)
            .add_systems(
                Update,
                (
                    apply_window_settings
                        .after(crate::ui::commands::process_ipc_commands)
                        .run_if(
                            |sync: Res<WindowSyncState>,
                             f: Res<FrameLimitConfig>,
                             state: Option<Res<State<AppState>>>| {
                                sync.needs_window_apply
                                    || f.is_changed()
                                    || state.is_some_and(|s| s.is_changed())
                            },
                        ),
                    persist_settings_on_change.run_if(
                        |state: Res<State<AppState>>,
                         persist: Option<Res<SettingsPersistenceState>>,
                         restart: Option<Res<PendingAppRestart>>,
                         cp: Res<CrosshairProfileManager>,
                         exit: MessageReader<AppExit>| {
                            *state.get() != AppState::Training
                                || !exit.is_empty()
                                || restart.is_some_and(|r| r.requested)
                                || cp.has_dirty_active_sync()
                                || persist.is_some_and(|s| {
                                    s.pending_app || s.pending_graphics || s.dirty_since.is_some()
                                })
                        },
                    ),
                    execute_pending_app_restart
                        .run_if(|r: Res<PendingAppRestart>| r.ready_to_spawn),
                )
                    .chain(),
            );
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use crate::world::arena::{
        ArenaCustomization, ArenaEnclosurePreset, ArenaPatternPreset, ArenaSkyPreset,
        ArenaThemePreset,
    };

    use super::*;

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!("aimrituals_settings_{label}_{nanos}"))
    }

    #[test]
    fn missing_files_creates_versioned_defaults_cleanly() {
        let dir = unique_temp_dir("missing_defaults");
        let loaded = load_settings_from_dir(&dir);

        assert!(loaded.warnings.is_empty());
        assert_eq!(loaded.app.version, SETTINGS_VERSION);
        assert_eq!(loaded.graphics.version, SETTINGS_VERSION);
        assert!(dir.join("app.toml").exists());
        assert!(dir.join("graphics.toml").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_and_reload_round_trips_all_sections_cleanly() {
        let dir = unique_temp_dir("round_trip");
        let mut app = AppSettingsFile::default();
        app.audio.master_volume = 0.42;
        app.audio.muted = true;
        app.hud.clean_mode = true;
        app.hud.viewmodel_visible = false;
        app.hud.viewmodel_left_handed = true;
        app.crosshair.style = "circle_dot".to_string();
        app.crosshair.color = "#00FFAA".to_string();
        app.crosshair.opacity = 0.75;
        app.session.last_mode = "hp_tracking".to_string();
        app.session.last_difficulty = "hard".to_string();
        app.session.active_profile_id = "cs2_100".to_string();

        let gfx = GraphicsSettingsFile {
            resolution_width: 2560,
            resolution_height: 1440,
            fullscreen: true,
            vsync: true,
            fps_cap: "240".to_string(),
            fps_display: "detailed".to_string(),
            fps_show_gpu: false,
            ui_scale_percent: 200,
            ..Default::default()
        };

        save_settings_to_dir(&dir, &app, &gfx).expect("save succeeds");
        let reloaded = load_settings_from_dir(&dir);

        assert!(reloaded.warnings.is_empty());
        assert_eq!(reloaded.app, app);
        assert_eq!(reloaded.graphics, gfx);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_toml_falls_back_to_defaults_with_warning_without_crashing() {
        let dir = unique_temp_dir("corrupt_toml");
        fs::create_dir_all(&dir).unwrap();
        let broken_body = "this is not = [valid toml";
        fs::write(dir.join("app.toml"), broken_body).unwrap();

        let loaded = load_settings_from_dir(&dir);
        assert_eq!(loaded.app, AppSettingsFile::default());
        assert!(!loaded.warnings.is_empty());
        // Leaves user's corrupt file intact on startup so nothing is silently discarded.
        assert_eq!(
            fs::read_to_string(dir.join("app.toml")).unwrap(),
            broken_body
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unsupported_version_falls_back_to_defaults_with_warning() {
        let dir = unique_temp_dir("bad_version");
        fs::create_dir_all(&dir).unwrap();
        let future_gfx = GraphicsSettingsFile {
            version: "99".to_string(),
            ..Default::default()
        };
        let body = toml::to_string_pretty(&future_gfx).unwrap();
        fs::write(dir.join("graphics.toml"), body).unwrap();

        let loaded = load_settings_from_dir(&dir);
        assert_eq!(loaded.graphics, GraphicsSettingsFile::default());
        assert!(loaded.warnings.iter().any(|w| w.contains("version")));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unwritable_directory_returns_clear_error_without_panicking() {
        let dir = unique_temp_dir("unwritable_path");
        fs::create_dir_all(&dir).unwrap();
        let blocking_file = dir.join("not_a_directory");
        fs::write(&blocking_file, "blocker").unwrap();

        let err = save_settings_to_dir(
            &blocking_file,
            &AppSettingsFile::default(),
            &GraphicsSettingsFile::default(),
        )
        .expect_err("saving inside a regular file path must fail cleanly");
        assert!(err.contains("Failed"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sanitize_clamps_ui_scale_and_audio_crosshair_bounds() {
        assert_eq!(sanitize_ui_scale(40), 50);
        assert_eq!(sanitize_ui_scale(100), 100);
        assert_eq!(sanitize_ui_scale(145), 150);
        assert_eq!(sanitize_ui_scale(190), 200);
        assert_eq!(sanitize_ui_scale(295), 300);
        assert_eq!(sanitize_ui_scale(500), 400);

        let mut app = AppSettingsFile::default();
        app.audio.master_volume = f32::NAN;
        app.audio.hit_volume = 5.0;
        app.crosshair.opacity = 0.0;
        app.crosshair.style = "invalid".to_string();
        let clean = app.sanitized();

        assert!((clean.audio.master_volume - 0.85).abs() < 1e-6);
        assert!((clean.audio.hit_volume - 1.0).abs() < 1e-6);
        assert!((clean.crosshair.opacity - 0.1).abs() < 1e-6);
        assert_eq!(clean.crosshair.style, "cross_dot");
    }

    #[test]
    fn performance_section_round_trips_and_loads_backwards_compatibly() {
        let dir = unique_temp_dir("perf_compat");
        let legacy_toml = r#"
version = "1"
[audio]
master_volume = 0.7
"#;
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("app.toml"), legacy_toml).unwrap();

        let loaded = load_settings_from_dir(&dir);
        assert!(loaded.warnings.is_empty());
        assert_eq!(loaded.app.performance, PerformanceSection::default());

        // Legacy boolean `arena_lighting = false` migrates cleanly to `"very_low"`.
        let legacy_lit_toml = r#"
version = "1"
[performance]
arena_lighting = false
"#;
        fs::write(dir.join("app.toml"), legacy_lit_toml).unwrap();
        let migrated = load_settings_from_dir(&dir);
        assert_eq!(migrated.app.performance.lighting_quality, "very_low");

        let mut app = AppSettingsFile::default();
        app.performance.background_fps_cap = false;
        app.performance.multithreading_enabled = false;
        app.performance.worker_threads = 2;
        app.performance.gpu_preference = "integrated".to_string();
        app.performance.msaa = "2x".to_string();
        app.performance.target_mesh_quality = "low".to_string();
        app.performance.lighting_quality = "high".to_string();
        app.performance.render_scale_percent = 75;
        app.performance.max_frame_latency = 1;
        save_settings_to_dir(&dir, &app, &GraphicsSettingsFile::default()).unwrap();

        let reloaded = load_settings_from_dir(&dir);
        assert_eq!(reloaded.app.performance, app.performance);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn arena_section_roundtrips_and_sanitizes_presets() {
        let dir = unique_temp_dir("arena_persist");
        fs::create_dir_all(&dir).unwrap();

        let app = AppSettingsFile {
            arena: ArenaSection {
                theme: "graybox_warm".to_string(),
                pattern: "concrete_tiles".to_string(),
                enclosure: "enclosed".to_string(),
                sky: "solid_warm_dusk".to_string(),
                target_color: "crimson_cobalt".to_string(),
            },
            ..Default::default()
        };
        save_settings_to_dir(&dir, &app, &GraphicsSettingsFile::default()).unwrap();

        let reloaded = load_settings_from_dir(&dir);
        assert!(reloaded.warnings.is_empty());
        assert_eq!(reloaded.app.arena, app.arena);
        assert_eq!(
            reloaded.app.arena.to_customization(),
            ArenaCustomization {
                theme: ArenaThemePreset::GrayboxWarm,
                pattern: ArenaPatternPreset::ConcreteTiles,
                enclosure: ArenaEnclosurePreset::Enclosed,
                sky: ArenaSkyPreset::SolidWarmDusk,
                target_color: crate::world::arena::TargetColorPreset::CrimsonCobalt,
            }
        );

        let invalid = ArenaSection {
            theme: "unknown".to_string(),
            pattern: "missing".to_string(),
            enclosure: "void_bad".to_string(),
            sky: "png_sky_removed".to_string(),
            target_color: "invalid_target".to_string(),
        };
        assert_eq!(invalid.sanitized(), ArenaSection::default());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn safe_windowed_size_avoids_clipping_fullscreen_4k() {
        assert_eq!(safe_windowed_size(3840, 2160, 3840, 2160), (2560, 1440));
        assert_eq!(safe_windowed_size(1280, 720, 3840, 2160), (1280, 720));
        assert_eq!(safe_windowed_size(1920, 1080, 1920, 1080), (1440, 810));
    }
}
