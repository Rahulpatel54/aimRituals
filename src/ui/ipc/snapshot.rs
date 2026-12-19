//! Builders for complete UiSnapshot state pushed from Bevy ECS into WebView2.

use crate::audio::AudioSettings;
use crate::calibration::cm360::cm360_to_dpc;
use crate::calibration::converters::game_sens_to_cm360;
use crate::calibration::sensitivity::{CalibratedSensitivity, calibrate_from_profile};
use crate::calibration::verification::CalibrationWarning;
use crate::camera::viewmodel::ViewmodelConfig;
use crate::core::performance::{
    DetectedGpuAdapter, DetectedGpuAdapters, FpsCap, FrameLimitConfig, LivePerfStats, MsaaPreset,
    PerformanceSettings, RENDER_SCALE_PRESETS,
};
use crate::profiles::game_definitions::{GAME_DEFINITIONS, find_game_definition};
use crate::profiles::manager::ProfileManager;
use crate::profiles::models::{GameId, UserProfile};
use crate::settings::crosshairs::CrosshairProfileManager;
use crate::settings::{
    AppRuntimeSettings, RESOLUTION_PRESETS, SettingsStorageStatus, UI_SCALE_PRESETS,
};
use crate::statistics::LatestSessionReport;
use crate::statistics::history::SessionHistory;
use crate::statistics::metrics::{
    overshoot_percent, targets_per_minute, tracking_stability_percent,
    transition_efficiency_percent, undershoot_percent,
};
use crate::training::difficulty::{DifficultyPreset, TrackingMovementKind, preset_params};
use crate::training::routines::{RoutineManager, RoutineRunState};
use crate::training::session::{SessionConfig, SessionData, TrainingMode};
use crate::ui::hud::{CrosshairConfig, CrosshairStyle, color_to_hex};
use crate::world::arena::{
    ArenaCustomization, ArenaEnclosurePreset, ArenaPatternPreset, ArenaSkyPreset, ArenaThemePreset,
    TargetColorPreset,
};

use super::converter::{ConverterState, build_converter_dto};
use super::dtos::*;
pub fn build_diagnostics_dto(stats: &LivePerfStats) -> DiagnosticsDto {
    DiagnosticsDto {
        fps: stats.fps,
        min_fps: stats.min_fps,
        max_fps: stats.max_fps,
        avg_fps: stats.avg_fps,
        frame_ms: stats.frame_ms,
        input_latency_ms: stats.input_latency_ms,
        ram_mb: stats.ram_mb,
        cpu_percent: stats.cpu_percent,
        gpu_label: if stats.gpu_label.is_empty() {
            "Detecting GPU...".to_string()
        } else {
            stats.gpu_label.clone()
        },
        display_mode: stats.display_mode.as_str(),
        fps_history: stats.ordered_fps_history(),
    }
}

pub fn slider_max_for_game(game_id: GameId) -> f64 {
    match game_id {
        GameId::MinecraftJava => 200.0,
        GameId::Overwatch2 => 20.0,
        _ => 5.0,
    }
}

pub fn game_display_name(game_id: GameId) -> &'static str {
    find_game_definition(game_id)
        .map(|d| d.display_name)
        .unwrap_or("Unknown")
}

#[allow(clippy::too_many_arguments)]
fn preset_options<T: Copy>(
    items: &[T],
    id_fn: fn(T) -> &'static str,
    label_fn: fn(T) -> &'static str,
    include: bool,
) -> Vec<OptionLabelDto> {
    if !include {
        return Vec::new();
    }
    items
        .iter()
        .copied()
        .map(|item| OptionLabelDto {
            id: id_fn(item),
            label: label_fn(item),
        })
        .collect()
}

#[derive(Debug, Clone, Copy)]
pub struct SnapshotCatalogFlags {
    pub games: bool,
    pub modes: bool,
    pub patterns: bool,
    pub settings_lists: bool,
    pub gpu_options: bool,
}

impl Default for SnapshotCatalogFlags {
    fn default() -> Self {
        Self::all()
    }
}

impl SnapshotCatalogFlags {
    #[inline]
    pub const fn all() -> Self {
        Self {
            games: true,
            modes: true,
            patterns: true,
            settings_lists: true,
            gpu_options: true,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_ui_snapshot(
    screen: &'static str,
    opened_from_pause: bool,
    profiles: &ProfileManager,
    crosshair_profiles: &CrosshairProfileManager,
    calibrated: &CalibratedSensitivity,
    selected_id: Option<&str>,
    draft: Option<&UserProfile>,
    converter: &ConverterState,
    status: Option<&StatusDto>,
    exported_profile: Option<&ExportedProfileDto>,
    exported_crosshair: Option<&ExportedProfileDto>,
    exported_routine: Option<&ExportedProfileDto>,
    sync_inputs: bool,
    training_cfg: &SessionConfig,
    routines: &RoutineManager,
    routine_run: &RoutineRunState,
    routines_tab: bool,
    session_data: &SessionData,
    latest_report: &LatestSessionReport,
    history: &SessionHistory,
    filter_mode: Option<TrainingMode>,
    filter_profile_id: Option<&str>,
    perf_stats: &LivePerfStats,
    audio: &AudioSettings,
    crosshair: &CrosshairConfig,
    viewmodel: &ViewmodelConfig,
    frame_cfg: &FrameLimitConfig,
    runtime_settings: &AppRuntimeSettings,
    perf_settings: &PerformanceSettings,
    detected_gpus: &DetectedGpuAdapters,
    settings_status: &SettingsStorageStatus,
    arena: &ArenaCustomization,
) -> UiSnapshot {
    build_ui_snapshot_with_catalogs(
        screen,
        opened_from_pause,
        profiles,
        crosshair_profiles,
        calibrated,
        selected_id,
        draft,
        converter,
        status,
        exported_profile,
        exported_crosshair,
        exported_routine,
        sync_inputs,
        training_cfg,
        routines,
        routine_run,
        routines_tab,
        session_data,
        latest_report,
        history,
        filter_mode,
        filter_profile_id,
        perf_stats,
        audio,
        crosshair,
        viewmodel,
        frame_cfg,
        runtime_settings,
        perf_settings,
        detected_gpus,
        settings_status,
        arena,
        SnapshotCatalogFlags::all(),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_ui_snapshot_with_catalogs(
    screen: &'static str,
    opened_from_pause: bool,
    profiles: &ProfileManager,
    crosshair_profiles: &CrosshairProfileManager,
    calibrated: &CalibratedSensitivity,
    selected_id: Option<&str>,
    draft: Option<&UserProfile>,
    converter: &ConverterState,
    status: Option<&StatusDto>,
    exported_profile: Option<&ExportedProfileDto>,
    exported_crosshair: Option<&ExportedProfileDto>,
    exported_routine: Option<&ExportedProfileDto>,
    sync_inputs: bool,
    training_cfg: &SessionConfig,
    routines: &RoutineManager,
    routine_run: &RoutineRunState,
    routines_tab: bool,
    session_data: &SessionData,
    latest_report: &LatestSessionReport,
    history: &SessionHistory,
    filter_mode: Option<TrainingMode>,
    filter_profile_id: Option<&str>,
    perf_stats: &LivePerfStats,
    audio: &AudioSettings,
    crosshair: &CrosshairConfig,
    viewmodel: &ViewmodelConfig,
    frame_cfg: &FrameLimitConfig,
    runtime_settings: &AppRuntimeSettings,
    perf_settings: &PerformanceSettings,
    detected_gpus: &DetectedGpuAdapters,
    settings_status: &SettingsStorageStatus,
    arena: &ArenaCustomization,
    catalogs: SnapshotCatalogFlags,
) -> UiSnapshot {
    let include_parity = matches!(screen, "main_menu" | "profiles" | "settings");
    let skip_active_recal = matches!(screen, "paused" | "results");

    let active = profiles.active_profile();
    let active_cm_360 = active
        .map(|p| {
            if skip_active_recal {
                if calibrated.cm_360.is_finite() && calibrated.cm_360 > 0.0 {
                    calibrated.cm_360
                } else {
                    p.cm_360
                }
            } else {
                calibrate_from_profile(p)
                    .map(|(cal, _)| cal.cm_360)
                    .unwrap_or(p.cm_360)
            }
        })
        .unwrap_or(calibrated.cm_360);
    let active_profile = ActiveProfileDto {
        id: active.map(|p| p.id.clone()).unwrap_or_default(),
        name: active
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "None".to_string()),
        game_id: active.map(|p| p.game_id).unwrap_or(GameId::Valorant),
        game_name: active
            .map(|p| game_display_name(p.game_id))
            .unwrap_or("Valorant"),
        dpi: active.map(|p| p.dpi).unwrap_or(800),
        game_sensitivity: active.map(|p| p.game_sensitivity).unwrap_or(0.35),
        cm_360: active_cm_360,
        horizontal_fov: active.map(|p| p.horizontal_fov).unwrap_or(103.0),
        use_direct_cm360: active.is_some_and(|p| p.use_direct_cm360),
    };

    let include_profiles_list = matches!(screen, "profiles" | "history");
    let include_games = screen == "profiles" && catalogs.games;
    let include_draft = screen == "profiles";
    let include_converter = screen == "profiles";
    let include_modes = matches!(screen, "training_setup" | "history") && catalogs.modes;
    let include_patterns = screen == "training_setup" && catalogs.patterns;
    let include_routines = screen == "training_setup";
    let include_session_summary = matches!(screen, "paused" | "results");
    let include_results = screen == "results";
    let include_settings_lists = matches!(screen, "settings" | "profiles");
    let include_static_settings_catalog = include_settings_lists && catalogs.settings_lists;
    let include_gpu_options = include_settings_lists && catalogs.gpu_options;

    let active_id = profiles.active_id().to_string();
    let profile_items = if include_profiles_list {
        profiles
            .list()
            .iter()
            .map(|p| ProfileListItemDto {
                id: p.id.clone(),
                name: p.name.clone(),
                game_id: p.game_id,
                game_name: game_display_name(p.game_id),
                is_active: p.id == active_id,
            })
            .collect()
    } else {
        Vec::new()
    };

    let games = if include_games {
        GAME_DEFINITIONS
            .iter()
            .map(|d| GameDefDto {
                id: d.id,
                display_name: d.display_name,
                default_sensitivity: d.default_sensitivity,
                is_direct_cm360: d.id == GameId::GenericCm360,
                slider_max: slider_max_for_game(d.id),
            })
            .collect()
    } else {
        Vec::new()
    };

    let draft_dto = if include_draft {
        draft.map(|d| {
            let eff_cm = if d.use_direct_cm360 || d.game_id == GameId::GenericCm360 {
                d.cm_360
            } else {
                game_sens_to_cm360(d.game_id, d.dpi.max(1), d.game_sensitivity, d.cm_360)
            };
            let degrees_per_count = if eff_cm.is_finite() && eff_cm > 0.0 {
                cm360_to_dpc(d.dpi.max(1), eff_cm)
            } else {
                0.0
            };
            let edpi = if d.use_direct_cm360 || d.game_id == GameId::GenericCm360 {
                0.0
            } else {
                f64::from(d.dpi) * d.game_sensitivity
            };
            DraftDto {
                id: d.id.clone(),
                name: d.name.clone(),
                game_id: d.game_id,
                dpi: d.dpi,
                game_sensitivity: d.game_sensitivity,
                cm_360: eff_cm,
                horizontal_fov: d.horizontal_fov,
                degrees_per_count,
                edpi,
                use_direct_cm360: d.use_direct_cm360,
                slider_max: slider_max_for_game(d.game_id),
            }
        })
    } else {
        None
    };

    let validation = if include_draft {
        draft.map(build_validation)
    } else {
        None
    };

    let converter_dto = if include_converter {
        Some(build_converter_dto(converter))
    } else {
        None
    };

    let setup_cfg = routine_run
        .saved_single_config
        .as_ref()
        .filter(|_| routine_run.active)
        .unwrap_or(training_cfg);
    let training_setup = TrainingSetupDto {
        routines_tab,
        mode: setup_cfg.mode,
        mode_name: setup_cfg.mode.display_name(),
        difficulty: setup_cfg.difficulty,
        difficulty_label: setup_cfg.difficulty.label(),
        duration_secs: setup_cfg.duration_secs,
        target_size_scale: setup_cfg.target_size_scale,
        valorant_bot_head_scale: setup_cfg.valorant_bot_head_scale,
        custom_params: setup_cfg.custom_params,
        effective_params: setup_cfg.effective_params(),
        modes: if include_modes {
            TrainingMode::ALL
                .iter()
                .map(|m| ModeInfoDto {
                    id: *m,
                    display_name: m.display_name(),
                    category: m.category(),
                    short_desc: m.short_desc(),
                    plain_guide: m.plain_guide(),
                    easy_params: preset_params(*m, DifficultyPreset::Easy),
                    medium_params: preset_params(*m, DifficultyPreset::Medium),
                    hard_params: preset_params(*m, DifficultyPreset::Hard),
                })
                .collect()
        } else {
            Vec::new()
        },
        patterns: if include_patterns {
            TrackingMovementKind::ALL
                .iter()
                .copied()
                .map(|p| PatternOptionDto {
                    id: p,
                    label: p.label(),
                })
                .collect()
        } else {
            Vec::new()
        },
        active_routine_id: if include_routines {
            routines.active_id().to_string()
        } else {
            String::new()
        },
        routines: if include_routines {
            routines.list().to_vec()
        } else {
            Vec::new()
        },
    };

    let session = if include_session_summary {
        let avg_switch_time_ms = session_data.avg_switch_time_ms();
        let time_on_target_pct = session_data.time_on_target_percent();
        SessionSummaryDto {
            mode: session_data.mode,
            mode_name: session_data.mode.display_name(),
            difficulty_label: session_data.difficulty.label(),
            profile_name: if session_data.profile_name.is_empty() {
                active_profile.name.clone()
            } else {
                session_data.profile_name.clone()
            },
            duration_secs: session_data.duration_secs,
            remaining_secs: session_data.remaining_secs(),
            elapsed_secs: session_data.elapsed_secs,
            hits: session_data.hits,
            misses: session_data.misses,
            expired_count: session_data.expired_count,
            accuracy_pct: session_data.primary_accuracy_percent(),
            score: session_data.score,
            targets_per_sec: session_data.targets_per_sec(),
            targets_per_min: targets_per_minute(session_data.hits, session_data.elapsed_secs),
            avg_reaction_ms: session_data.avg_reaction_ms(),
            best_reaction_ms: session_data.best_reaction_ms,
            avg_flick_angle_deg: session_data.avg_flick_angle_deg(),
            overshoot_count: session_data.overshoot_count,
            undershoot_count: session_data.undershoot_count,
            overshoot_pct: overshoot_percent(
                session_data.overshoot_count,
                session_data.flick_samples,
            ),
            undershoot_pct: undershoot_percent(
                session_data.undershoot_count,
                session_data.flick_samples,
            ),
            time_on_target_pct,
            avg_angular_error_deg: session_data.avg_angular_error_deg(),
            tracking_stability_pct: tracking_stability_percent(
                session_data.angular_error_sum_deg,
                session_data.angular_error_sq_sum_deg2,
                session_data.tracking_samples,
                time_on_target_pct,
            ),
            avg_switch_time_ms,
            transition_efficiency_pct: transition_efficiency_percent(
                session_data.hits,
                session_data.misses,
                avg_switch_time_ms,
            ),
            comparison: if include_results {
                latest_report.comparison.clone()
            } else {
                None
            },
            personal_best: if include_results {
                latest_report.personal_best.clone()
            } else {
                None
            },
            mode_trend: if include_results {
                history.trend_last_n(
                    Some(session_data.mode),
                    (!session_data.profile_id.is_empty())
                        .then_some(session_data.profile_id.as_str()),
                    10,
                )
            } else {
                Vec::new()
            },
            save_error: if include_results {
                latest_report.save_error.clone()
            } else {
                None
            },
        }
    } else {
        SessionSummaryDto {
            mode: session_data.mode,
            mode_name: session_data.mode.display_name(),
            difficulty_label: session_data.difficulty.label(),
            profile_name: String::new(),
            duration_secs: session_data.duration_secs,
            remaining_secs: session_data.remaining_secs(),
            elapsed_secs: session_data.elapsed_secs,
            hits: 0,
            misses: 0,
            expired_count: 0,
            accuracy_pct: 0.0,
            score: 0,
            targets_per_sec: 0.0,
            targets_per_min: 0.0,
            avg_reaction_ms: None,
            best_reaction_ms: None,
            avg_flick_angle_deg: 0.0,
            overshoot_count: 0,
            undershoot_count: 0,
            overshoot_pct: 0.0,
            undershoot_pct: 0.0,
            time_on_target_pct: 0.0,
            avg_angular_error_deg: 0.0,
            tracking_stability_pct: 0.0,
            avg_switch_time_ms: None,
            transition_efficiency_pct: 0.0,
            comparison: None,
            personal_best: None,
            mode_trend: Vec::new(),
            save_error: None,
        }
    };

    let include_history = screen == "history";
    let history_dto = if include_history {
        let (total_sessions, personal_bests, trend, sessions) =
            history.build_history_summary(filter_mode, filter_profile_id, 100, 10);

        HistoryDto {
            filter_mode,
            filter_profile_id: filter_profile_id.map(str::to_string),
            total_sessions,
            personal_bests,
            trend,
            sessions,
            diagnostics: build_diagnostics_dto(perf_stats),
        }
    } else {
        HistoryDto {
            filter_mode,
            filter_profile_id: filter_profile_id.map(str::to_string),
            total_sessions: 0,
            personal_bests: Vec::new(),
            trend: Vec::new(),
            sessions: Vec::new(),
            diagnostics: DiagnosticsDto {
                fps: perf_stats.fps,
                min_fps: perf_stats.min_fps,
                max_fps: perf_stats.max_fps,
                avg_fps: perf_stats.avg_fps,
                frame_ms: perf_stats.frame_ms,
                input_latency_ms: perf_stats.input_latency_ms,
                ram_mb: perf_stats.ram_mb,
                cpu_percent: perf_stats.cpu_percent,
                gpu_label: String::new(),
                display_mode: perf_stats.display_mode.as_str(),
                fps_history: Vec::new(),
            },
        }
    };

    let storage_warnings: Vec<String> = if include_settings_lists {
        let mut warnings = profiles.startup_warnings().to_vec();
        warnings.extend(settings_status.warnings.iter().cloned());
        warnings
    } else {
        Vec::new()
    };

    let crosshair_active_id = if include_settings_lists {
        crosshair_profiles.active_id().to_string()
    } else {
        String::new()
    };
    let crosshair_active_name = if include_settings_lists {
        crosshair_profiles
            .active_profile()
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "Custom Crosshair".to_string())
    } else {
        String::new()
    };
    let crosshair_profile_items = if include_settings_lists {
        crosshair_profiles
            .list()
            .iter()
            .map(|p| CrosshairProfileItemDto {
                id: p.id.clone(),
                name: p.name.clone(),
                style: p.style.id(),
                style_label: p.style.label(),
                color: p.color.clone(),
                is_active: p.id == crosshair_active_id,
            })
            .collect()
    } else {
        Vec::new()
    };

    let data_dir_label = if include_settings_lists {
        "Saved locally on this PC".to_string()
    } else {
        String::new()
    };

    let settings = SettingsDto {
        resolution_width: runtime_settings.resolution_width,
        resolution_height: runtime_settings.resolution_height,
        resolution_presets: if include_static_settings_catalog {
            RESOLUTION_PRESETS
                .iter()
                .map(|(width, height, label)| ResolutionPresetDto {
                    width: *width,
                    height: *height,
                    label,
                })
                .collect()
        } else {
            Vec::new()
        },
        fullscreen: runtime_settings.fullscreen,
        vsync: frame_cfg.vsync,
        fps_cap: frame_cfg.cap.id(),
        fps_caps: if include_static_settings_catalog {
            [
                FpsCap::Unlimited,
                FpsCap::Fps240,
                FpsCap::Fps144,
                FpsCap::Fps120,
                FpsCap::Fps60,
                FpsCap::Fps30,
            ]
            .iter()
            .map(|c| OptionLabelDto {
                id: c.id(),
                label: c.label(),
            })
            .collect()
        } else {
            Vec::new()
        },
        fps_display: frame_cfg.fps_display.as_str(),
        fps_show_min_max_avg: frame_cfg.detail_fields.show_min_max_avg,
        fps_show_frame_ms: frame_cfg.detail_fields.show_frame_ms,
        fps_show_input_ms: frame_cfg.detail_fields.show_input_ms,
        fps_show_cpu: frame_cfg.detail_fields.show_cpu,
        fps_show_ram: frame_cfg.detail_fields.show_ram,
        fps_show_gpu: frame_cfg.detail_fields.show_gpu,
        ui_scale_percent: runtime_settings.ui_scale_percent,
        ui_scale_presets: if include_static_settings_catalog {
            UI_SCALE_PRESETS.to_vec()
        } else {
            Vec::new()
        },
        perf_background_fps_cap: perf_settings.background_fps_cap,
        perf_webview_low_memory: perf_settings.webview_low_memory,
        perf_process_telemetry: perf_settings.process_telemetry_enabled,
        perf_multithreading: perf_settings.multithreading_enabled,
        perf_worker_threads: perf_settings.worker_threads,
        perf_detected_cores: perf_settings.detected_logical_cores,
        perf_applied_threads: perf_settings.applied_worker_threads,
        perf_applied_frame_latency: perf_settings.applied_max_frame_latency,
        perf_requires_restart: perf_settings.requires_restart(),
        perf_restart_reasons: perf_settings.restart_reasons(),
        perf_gpu_preference: perf_settings.gpu_preference.clone(),
        perf_gpu_options: if include_gpu_options {
            let mut opts = vec![
                StringLabelDto {
                    id: "auto".to_string(),
                    label: "Auto (Best Available)".to_string(),
                },
                StringLabelDto {
                    id: "integrated".to_string(),
                    label: "Power Saving (Integrated)".to_string(),
                },
                StringLabelDto {
                    id: "discrete".to_string(),
                    label: "High Performance (Dedicated)".to_string(),
                },
            ];
            let discovered = detected_gpus.snapshot();
            for gpu in discovered.iter() {
                opts.push(StringLabelDto {
                    id: gpu.id.clone(),
                    label: gpu.label.clone(),
                });
            }
            if let Some(saved_name) = perf_settings.gpu_preference.strip_prefix("adapter:")
                && !opts.iter().any(|o| o.id == perf_settings.gpu_preference)
            {
                opts.push(StringLabelDto {
                    id: perf_settings.gpu_preference.clone(),
                    label: format!("{saved_name} (Saved)"),
                });
            }
            opts
        } else {
            Vec::new()
        },
        perf_msaa: perf_settings.msaa.id(),
        perf_target_mesh_quality: perf_settings.target_mesh_quality.id(),
        perf_lighting_quality: perf_settings.lighting_quality.id(),
        perf_render_scale_percent: perf_settings.render_scale_percent,
        perf_render_scale_presets: if include_static_settings_catalog {
            RENDER_SCALE_PRESETS.to_vec()
        } else {
            Vec::new()
        },
        perf_max_frame_latency: perf_settings.max_frame_latency,
        perf_gpu_label: if include_settings_lists {
            if perf_stats.gpu_label.is_empty() {
                "Detecting GPU...".to_string()
            } else {
                perf_stats.gpu_label.clone()
            }
        } else {
            String::new()
        },
        session_require_lmb_start: training_cfg.require_lmb_start,
        session_countdown_on_resume: training_cfg.countdown_on_resume,
        audio_master: audio.master_volume,
        audio_hit: audio.hit_volume,
        audio_miss: audio.miss_volume,
        audio_spawn: audio.spawn_volume,
        audio_ui_sfx: audio.ui_sfx_volume,
        audio_muted: audio.muted,
        audio_play_spawn_cue: audio.play_spawn_cue,
        audio_play_ui_sfx: audio.play_ui_sfx,
        hud_visible: crosshair.visible,
        hud_show_session_pill: crosshair.show_session_pill,
        hud_clean_mode: crosshair.clean_mode,
        viewmodel_visible: viewmodel.visible,
        viewmodel_left_handed: viewmodel.left_handed,
        crosshair_active_id,
        crosshair_active_name,
        crosshair_profiles: crosshair_profile_items,
        crosshair_style: crosshair.style.id(),
        crosshair_styles: if include_static_settings_catalog {
            CrosshairStyle::ALL
                .iter()
                .map(|s| OptionLabelDto {
                    id: s.id(),
                    label: s.label(),
                })
                .collect()
        } else {
            Vec::new()
        },
        crosshair_color: if include_settings_lists {
            color_to_hex(crosshair.color)
        } else {
            String::new()
        },
        crosshair_length_px: crosshair.length_px,
        crosshair_thickness_px: crosshair.thickness_px,
        crosshair_gap_px: crosshair.gap_px,
        crosshair_dot_size_px: crosshair.dot_size_px,
        crosshair_show_center_dot: crosshair.show_center_dot,
        crosshair_outline_enabled: crosshair.outline_enabled,
        crosshair_outline_thickness_px: crosshair.outline_thickness_px,
        crosshair_opacity: crosshair.opacity,
        arena_theme: arena.theme.id(),
        arena_themes: preset_options(
            &ArenaThemePreset::ALL,
            ArenaThemePreset::id,
            ArenaThemePreset::label,
            include_static_settings_catalog,
        ),
        arena_pattern: arena.pattern.id(),
        arena_patterns: preset_options(
            &ArenaPatternPreset::ALL,
            ArenaPatternPreset::id,
            ArenaPatternPreset::label,
            include_static_settings_catalog,
        ),
        arena_enclosure: arena.enclosure.id(),
        arena_enclosures: preset_options(
            &ArenaEnclosurePreset::ALL,
            ArenaEnclosurePreset::id,
            ArenaEnclosurePreset::label,
            include_static_settings_catalog,
        ),
        arena_sky: arena.sky.id(),
        arena_skies: preset_options(
            &ArenaSkyPreset::ALL,
            ArenaSkyPreset::id,
            ArenaSkyPreset::label,
            include_static_settings_catalog,
        ),
        arena_target_color: arena.target_color.id(),
        arena_target_colors: preset_options(
            &TargetColorPreset::ALL,
            TargetColorPreset::id,
            TargetColorPreset::label,
            include_static_settings_catalog,
        ),
        storage_warnings,
        last_save_error: if include_settings_lists {
            settings_status.last_save_error.clone()
        } else {
            None
        },
        data_dir_label,
        app_version: env!("CARGO_PKG_VERSION"),
        creator_credit: crate::CREATOR_CREDIT,
        support_url: crate::SUPPORT_KOFI_URL,
        diagnostics: (screen == "settings").then(|| build_diagnostics_dto(perf_stats)),
    };

    let parity_check = if include_parity {
        let detected_list = detected_gpus.snapshot();
        build_parity_check(
            &active_profile,
            draft,
            frame_cfg,
            perf_stats,
            perf_settings,
            &detected_list,
        )
    } else {
        ParityCheckDto {
            optimal: true,
            ignored_count: 0,
            summary: String::new(),
            issues: Vec::new(),
        }
    };

    let routine_active_banner = if screen == "paused" && routine_run.active {
        routine_run
            .active_step_banner()
            .map(|step| format!("{} - {step}", routine_run.routine_name))
    } else {
        None
    };
    let routine_report = if include_results {
        routine_run.last_report.clone()
    } else {
        None
    };

    UiSnapshot {
        screen,
        reveal_gen: 0,
        opened_from_pause,
        active_id,
        active_profile,
        profiles: profile_items,
        games,
        selected_id: selected_id.map(str::to_string),
        draft: draft_dto,
        validation,
        status: status.cloned(),
        exported_profile: exported_profile.cloned(),
        exported_crosshair: exported_crosshair.cloned(),
        exported_routine: exported_routine.cloned(),
        sync_inputs,
        converter: converter_dto,
        parity_check,
        training_setup,
        session,
        routine_active_banner,
        routine_report,
        crash_notice: settings_status.crash_notice.clone(),
        history: history_dto,
        settings,
    }
}

fn build_validation(profile: &UserProfile) -> ValidationDto {
    match calibrate_from_profile(profile) {
        Ok((_cal, warnings)) => {
            let warning_texts = warnings
                .iter()
                .map(|w| match w {
                    CalibrationWarning::VeryHighSensitivity => {
                        "Very high sensitivity: micro-adjustments may feel fast."
                    }
                    CalibrationWarning::VeryLowSensitivity => {
                        "Very low sensitivity: wide mouse sweeps required."
                    }
                })
                .collect();

            ValidationDto {
                valid: true,
                warnings: warning_texts,
                error: None,
            }
        }
        Err(err) => ValidationDto {
            valid: false,
            warnings: Vec::new(),
            error: Some(err.to_string()),
        },
    }
}

fn active_gpu_is_integrated(
    perf_stats: &LivePerfStats,
    perf_settings: &PerformanceSettings,
    adapters: &[DetectedGpuAdapter],
) -> bool {
    if perf_settings.applied_gpu_preference == "integrated" {
        return true;
    }
    let active = perf_stats.gpu_label.trim();
    if !active.is_empty() {
        let active_lc = active.to_ascii_lowercase();
        if let Some(matched) = adapters
            .iter()
            .find(|a| active_lc.contains(&a.name.to_ascii_lowercase()))
        {
            return matched.kind == "integrated";
        }
    }
    !adapters.is_empty() && adapters.iter().all(|a| a.kind == "integrated")
}

/// Evaluates frame timing, GPU preference, MSAA, and VALORANT FOV alignment for latency parity.
pub fn build_parity_check(
    active_profile: &ActiveProfileDto,
    draft: Option<&UserProfile>,
    frame_cfg: &FrameLimitConfig,
    perf_stats: &LivePerfStats,
    perf_settings: &PerformanceSettings,
    adapters: &[DetectedGpuAdapter],
) -> ParityCheckDto {
    let mut issues = Vec::new();

    if frame_cfg.vsync {
        issues.push(ParityIssueDto {
            severity: "warn",
            title: "VSync is ON",
            detail: "Turn off VSync in Display settings to reduce mouse delay.",
            fix_key: "vsync",
            fix_label: "Turn Off VSync",
        });
    }

    if matches!(frame_cfg.cap, FpsCap::Fps30 | FpsCap::Fps60) {
        issues.push(ParityIssueDto {
            severity: "warn",
            title: "Low FPS Cap (<120 FPS)",
            detail: "Capping below 120 FPS increases input delay. Use 144, 240, or Unlimited in Display settings.",
            fix_key: "fps_cap",
            fix_label: "Set 144 FPS",
        });
    }

    let has_discrete = adapters.iter().any(|a| a.kind == "discrete");
    if perf_settings.applied_gpu_preference == "integrated" && has_discrete {
        issues.push(ParityIssueDto {
            severity: "warn",
            title: "Using Power-Saving Graphics",
            detail: "A faster dedicated graphics card is available. Switch Graphics Card to Auto in Performance.",
            fix_key: "gpu",
            fix_label: "Use Auto",
        });
    }

    if matches!(
        perf_settings.msaa,
        MsaaPreset::Sample4 | MsaaPreset::Sample8
    ) && active_gpu_is_integrated(perf_stats, perf_settings, adapters)
    {
        issues.push(ParityIssueDto {
            severity: "warn",
            title: "High Edge Smoothing",
            detail: "4x/8x Anti-Aliasing can lower FPS on integrated graphics. Try Off or 2x in Performance.",
            fix_key: "msaa",
            fix_label: "Set Off",
        });
    }

    let valorant_fov = if let Some(d) = draft.filter(|p| p.game_id == GameId::Valorant) {
        Some(d.horizontal_fov)
    } else if active_profile.game_id == GameId::Valorant {
        Some(active_profile.horizontal_fov)
    } else {
        None
    };
    if let Some(fov) = valorant_fov
        && (fov - 103.0).abs() > 0.1
    {
        issues.push(ParityIssueDto {
            severity: "warn",
            title: "VALORANT Sensitivity Match",
            detail: "Your saved VALORANT profile differs from standard VALORANT scaling. Click Fix to match in-game target sizing.",
            fix_key: "valorant_fov",
            fix_label: "Match VALORANT",
        });
    }

    let total_found = issues.len();
    issues.retain(|issue| {
        !perf_settings
            .ignored_parity_keys
            .iter()
            .any(|ignored| ignored == issue.fix_key)
    });
    let ignored_count = total_found.saturating_sub(issues.len());

    let optimal = issues.is_empty();
    let summary = if optimal && ignored_count > 0 {
        format!("No active warnings ({ignored_count} ignored).")
    } else if optimal {
        "Setup Check OK — Low-latency frame pacing & game calibration verified.".to_string()
    } else {
        format!(
            "{} Setup Notice{} — Fix for lowest latency or ignore below.",
            issues.len(),
            if issues.len() == 1 { "" } else { "s" }
        )
    };

    ParityCheckDto {
        optimal,
        ignored_count,
        summary,
        issues,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::UiSfxKind;
    use crate::ui::ipc::*;

    #[test]
    fn update_settings_and_json_profile_ipc_deserialize_cleanly() {
        let cmd: IpcCommand = serde_json::from_str(
            r#"{"type":"update_settings","fullscreen":true,"ui_scale_percent":200,"crosshair_style":"circle_dot","perf_msaa":"2x","perf_worker_threads":4,"perf_gpu_preference":"integrated","perf_lighting_quality":"high","perf_render_scale_percent":75,"arena_theme":"graybox_warm","arena_pattern":"concrete_tiles","arena_enclosure":"open_void","arena_sky":"solid_daylight"}"#,
        )
        .expect("update_settings parses");
        match cmd {
            IpcCommand::UpdateSettings(patch) => {
                assert_eq!(patch.fullscreen, Some(true));
                assert_eq!(patch.ui_scale_percent, Some(200));
                assert_eq!(patch.crosshair_style.as_deref(), Some("circle_dot"));
                assert_eq!(patch.perf_msaa.as_deref(), Some("2x"));
                assert_eq!(patch.perf_worker_threads, Some(4));
                assert_eq!(patch.perf_gpu_preference.as_deref(), Some("integrated"));
                assert_eq!(patch.perf_lighting_quality.as_deref(), Some("high"));
                assert_eq!(patch.perf_render_scale_percent, Some(75));
                assert_eq!(patch.arena_theme.as_deref(), Some("graybox_warm"));
                assert_eq!(patch.arena_pattern.as_deref(), Some("concrete_tiles"));
                assert_eq!(patch.arena_enclosure.as_deref(), Some("open_void"));
                assert_eq!(patch.arena_sky.as_deref(), Some("solid_daylight"));
                assert_eq!(patch.vsync, None);
            }
            other => panic!("unexpected variant: {other:?}"),
        }

        let restart_cmd: IpcCommand =
            serde_json::from_str(r#"{"type":"restart_app"}"#).expect("restart_app parses");
        assert!(matches!(restart_cmd, IpcCommand::RestartApp));

        let wf: IpcCommand = serde_json::from_str(r#"{"type":"webview_focus","focused":false}"#)
            .expect("webview_focus parses");
        assert!(matches!(wf, IpcCommand::WebviewFocus { focused: false }));

        let imp: IpcCommand = serde_json::from_str(r#"{"type":"import_profile_json","json":"{}"}"#)
            .expect("import_profile_json parses");
        assert!(matches!(imp, IpcCommand::ImportProfileJson { .. }));

        let clip: IpcCommand =
            serde_json::from_str(r#"{"type":"copy_to_clipboard","text":"{\"version\":1}"}"#)
                .expect("copy_to_clipboard parses");
        assert!(matches!(clip, IpcCommand::CopyToClipboard { .. }));

        let conv_cmd: IpcCommand = serde_json::from_str(
            r#"{"type":"update_converter","src_game":"Valorant","dst_game":"RobloxGeneric","src_sens":0.35,"src_dpi":800,"dst_dpi":800}"#,
        )
        .expect("update_converter parses");
        assert!(matches!(conv_cmd, IpcCommand::UpdateConverter { .. }));

        let routine_start: IpcCommand =
            serde_json::from_str(r#"{"type":"start_routine","id":"routine-warmup"}"#)
                .expect("start_routine parses");
        assert!(matches!(routine_start, IpcCommand::StartRoutine { .. }));

        let routine_imp: IpcCommand =
            serde_json::from_str(r#"{"type":"import_routine_json","json":"{}"}"#)
                .expect("import_routine_json parses");
        assert!(matches!(routine_imp, IpcCommand::ImportRoutineJson { .. }));

        for cmd_json in [
            r#"{"type":"open_logs_folder"}"#,
            r#"{"type":"copy_system_info"}"#,
            r#"{"type":"open_support_link"}"#,
            r#"{"type":"dismiss_crash_notice"}"#,
            r#"{"type":"import_local_valorant_config"}"#,
        ] {
            let parsed: IpcCommand = serde_json::from_str(cmd_json).expect("diag IPC parses");
            assert!(matches!(
                parsed,
                IpcCommand::OpenLogsFolder
                    | IpcCommand::CopySystemInfo
                    | IpcCommand::OpenSupportLink
                    | IpcCommand::DismissCrashNotice
                    | IpcCommand::ImportLocalValorantConfig
            ));
        }

        let setup_cmd: IpcCommand = serde_json::from_str(
            r#"{"type":"set_training_setup","mode":"StaticClicking","difficulty":"Medium","duration_secs":60,"target_size_scale":1.0,"custom_params":null,"valorant_bot_head_scale":true}"#,
        )
        .expect("set_training_setup parses");
        assert!(matches!(
            setup_cmd,
            IpcCommand::SetTrainingSetup {
                valorant_bot_head_scale: Some(true),
                ..
            }
        ));
    }

    #[test]
    fn converter_dto_computes_exact_cm360_and_all_game_equivalents() {
        let state = ConverterState::default();
        let dto = build_converter_dto(&state);
        assert_eq!(dto.src_game, GameId::Valorant);
        assert_eq!(dto.dst_game, GameId::RobloxGeneric);
        assert!((dto.cm_360 - 46.6531).abs() < 1e-2);
        assert!((dto.dst_sens - 0.06158).abs() < 1e-3);
        assert_eq!(dto.equivalents.len(), 8);
        assert!(dto.warning.is_none());
    }

    #[test]
    fn direct_cm360_converter_and_profile_ipc_fields_stay_consistent() {
        let state = ConverterState {
            tab_active: true,
            src_game: GameId::GenericCm360,
            dst_game: GameId::Valorant,
            src_sens: 46.653_061_224_489_8,
            src_dpi: 800,
            dst_dpi: 1600,
        };
        let dto = build_converter_dto(&state);
        // 1600 DPI @ 46.65306 cm/360 -> 0.175 Valorant sens -> 280 eDPI at dst_dpi
        assert!((dto.dst_sens - 0.175).abs() < 1e-6);
        assert!((dto.edpi - 280.0).abs() < 1e-4);
        assert!((dto.dpc * dto.counts_360 - 360.0).abs() < 1e-9);

        // Minecraft Java exact default cm/360 check (not stale 26.67)
        let mc = UserProfile::default_for_game(GameId::MinecraftJava);
        assert!((mc.cm_360 - 22.215_743).abs() < 1e-3);

        // ApplyProfile backwards-compatible JSON without new optional fields + with new fields
        let legacy: IpcCommand = serde_json::from_str(
            r#"{"type":"apply_profile","id":"valorant-default","name":"Val","game_id":"Valorant","game_sensitivity":0.35,"cm_360":46.65}"#,
        )
        .expect("legacy apply_profile parses");
        assert!(matches!(
            legacy,
            IpcCommand::ApplyProfile {
                dpi: None,
                horizontal_fov: None,
                use_direct_cm360: None,
                ..
            }
        ));

        let modern: IpcCommand = serde_json::from_str(
            r#"{"type":"apply_profile","id":"valorant-default","name":"Val","game_id":"Valorant","game_sensitivity":0.175,"cm_360":46.6531,"dpi":1600,"horizontal_fov":103.0,"use_direct_cm360":false}"#,
        )
        .expect("modern apply_profile parses");
        assert!(matches!(
            modern,
            IpcCommand::ApplyProfile {
                dpi: Some(1600),
                horizontal_fov: Some(103.0),
                use_direct_cm360: Some(false),
                ..
            }
        ));
    }

    #[test]
    fn parity_check_flags_latency_gpu_msaa_and_valorant_fov_mismatches() {
        let active = ActiveProfileDto {
            id: "val".to_string(),
            name: "Valorant Default".to_string(),
            game_id: GameId::Valorant,
            game_name: "Valorant",
            dpi: 800,
            game_sensitivity: 0.35,
            cm_360: 46.65,
            horizontal_fov: 103.0,
            use_direct_cm360: false,
        };
        let frame_ok = FrameLimitConfig::default();
        let perf_ok = PerformanceSettings::default();
        let stats_ok = LivePerfStats::default();
        let discrete = DetectedGpuAdapter {
            id: "adapter:NVIDIA RTX".to_string(),
            name: "NVIDIA RTX".to_string(),
            kind: "discrete".to_string(),
            label: "NVIDIA RTX (Dedicated GPU)".to_string(),
        };
        let integrated = DetectedGpuAdapter {
            id: "adapter:Intel UHD".to_string(),
            name: "Intel UHD".to_string(),
            kind: "integrated".to_string(),
            label: "Intel UHD (Integrated GPU)".to_string(),
        };

        let clean = build_parity_check(
            &active,
            None,
            &frame_ok,
            &stats_ok,
            &perf_ok,
            std::slice::from_ref(&discrete),
        );
        assert!(clean.optimal);
        assert!(clean.issues.is_empty());

        let mut frame_bad = frame_ok;
        frame_bad.vsync = true;
        frame_bad.cap = FpsCap::Fps60;
        let mut perf_bad = perf_ok;
        perf_bad.applied_gpu_preference = "integrated".to_string();
        perf_bad.msaa = MsaaPreset::Sample8;
        let mut draft_bad = UserProfile::default_for_game(GameId::Valorant);
        draft_bad.horizontal_fov = 90.0;

        let adapters = [integrated, discrete];
        let warned = build_parity_check(
            &active,
            Some(&draft_bad),
            &frame_bad,
            &LivePerfStats {
                gpu_label: "Intel UHD".to_string(),
                ..Default::default()
            },
            &perf_bad,
            &adapters,
        );
        assert!(!warned.optimal);
        assert_eq!(warned.issues.len(), 5);
        assert_eq!(
            warned.issues.iter().map(|i| i.fix_key).collect::<Vec<_>>(),
            vec!["vsync", "fps_cap", "gpu", "msaa", "valorant_fov"]
        );
        assert_eq!(warned.ignored_count, 0);
        assert!(warned.issues.iter().all(|i| !i.fix_label.is_empty()));

        perf_bad.ignored_parity_keys = vec!["vsync".to_string(), "msaa".to_string()];
        let filtered = build_parity_check(
            &active,
            Some(&draft_bad),
            &frame_bad,
            &LivePerfStats {
                gpu_label: "Intel UHD".to_string(),
                ..Default::default()
            },
            &perf_bad,
            &adapters,
        );
        assert!(!filtered.optimal);
        assert_eq!(filtered.ignored_count, 2);
        assert_eq!(filtered.issues.len(), 3);
    }

    #[test]
    fn ui_sfx_and_parity_fix_ipc_commands_parse_cleanly() {
        for (raw, expected) in [
            (r#"{"type":"play_ui_sfx","kind":"click"}"#, UiSfxKind::Click),
            (
                r#"{"type":"play_ui_sfx","kind":"toggle_on"}"#,
                UiSfxKind::ToggleOn,
            ),
            (
                r#"{"type":"play_ui_sfx","kind":"toggle_off"}"#,
                UiSfxKind::ToggleOff,
            ),
            (
                r#"{"type":"play_ui_sfx","kind":"confirm"}"#,
                UiSfxKind::Confirm,
            ),
            (r#"{"type":"play_ui_sfx","kind":"error"}"#, UiSfxKind::Error),
            (
                r#"{"type":"play_ui_sfx","kind":"launch"}"#,
                UiSfxKind::Launch,
            ),
        ] {
            let cmd: IpcCommand = serde_json::from_str(raw).expect("play_ui_sfx parses");
            assert!(matches!(cmd, IpcCommand::PlayUiSfx { kind } if kind == expected));
        }

        let fix_one: IpcCommand =
            serde_json::from_str(r#"{"type":"fix_parity_issue","key":"vsync"}"#)
                .expect("fix_parity_issue parses");
        assert!(matches!(fix_one, IpcCommand::FixParityIssue { ref key } if key == "vsync"));

        let fix_all: IpcCommand =
            serde_json::from_str(r#"{"type":"fix_parity_issue","key":"all"}"#)
                .expect("fix_parity_issue all parses");
        assert!(matches!(fix_all, IpcCommand::FixParityIssue { ref key } if key == "all"));

        let dismiss: IpcCommand =
            serde_json::from_str(r#"{"type":"dismiss_parity_issue","key":"vsync"}"#)
                .expect("dismiss_parity_issue parses");
        assert!(matches!(dismiss, IpcCommand::DismissParityIssue { ref key } if key == "vsync"));

        let patch: IpcCommand = serde_json::from_str(
            r#"{"type":"update_settings","audio_ui_sfx":0.42,"audio_play_ui_sfx":false}"#,
        )
        .expect("update_settings ui sfx patch parses");
        match patch {
            IpcCommand::UpdateSettings(p) => {
                assert_eq!(p.audio_ui_sfx, Some(0.42));
                assert_eq!(p.audio_play_ui_sfx, Some(false));
            }
            other => panic!("unexpected command: {other:?}"),
        }
    }
}
