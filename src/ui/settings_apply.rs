//! ECS settings/profile patch application and clipboard/system diagnostic helpers.

use std::path::PathBuf;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::audio::AudioSettings;
use crate::calibration::converters::game_sens_to_cm360;
use crate::calibration::sensitivity::calibrate_from_profile;
use crate::camera::viewmodel::ViewmodelConfig;
use crate::core::performance::{
    DetectedGpuAdapters, FpsCap, FpsDisplayMode, FrameLimitConfig, LightingQuality, LivePerfStats,
    MsaaPreset, PerformanceSettings, TargetMeshQuality, apply_vsync_for_state,
    sanitize_gpu_preference, sanitize_render_scale,
};
use crate::profiles::game_definitions::find_game_definition;
use crate::profiles::manager::ProfileManager;
use crate::profiles::models::{GameId, UserProfile};
use crate::resolve_log_directory;
use crate::settings::crosshairs::CrosshairProfileManager;
use crate::settings::{
    AppRuntimeSettings, SettingsStorageStatus, WindowSyncState, sanitize_ui_scale,
};
use crate::training::session::SessionConfig;
use crate::world::arena::{
    ArenaCustomization, ArenaEnclosurePreset, ArenaPatternPreset, ArenaSkyPreset, ArenaThemePreset,
    TargetColorPreset,
};

use super::hud::{CrosshairConfig, CrosshairStyle, parse_hex_color};
use super::ipc::{SettingsPatchDto, StatusDto};
use super::webview::UiBridge;
#[allow(clippy::too_many_arguments)]
pub(super) fn apply_profile_submission(
    bridge: &mut UiBridge,
    profiles: &mut ProfileManager,
    id: String,
    name: String,
    game_id: GameId,
    game_sensitivity: f64,
    cm_360: f64,
    dpi_override: Option<u32>,
    fov_override: Option<f64>,
    use_direct_override: Option<bool>,
) -> bool {
    let existing = profiles.list().iter().find(|p| p.id == id);
    let draft_matching = bridge.draft.as_ref().filter(|d| d.id == id);
    let dpi = dpi_override
        .or_else(|| draft_matching.map(|d| d.dpi))
        .or_else(|| existing.map(|p| p.dpi))
        .unwrap_or(800);
    let fallback_name = existing
        .map(|p| p.name.clone())
        .unwrap_or_else(|| "Custom Profile".to_string());
    let trimmed_name = name.trim();
    let final_name = if trimmed_name.is_empty() {
        fallback_name
    } else {
        trimmed_name.to_string()
    };

    let horizontal_fov = fov_override
        .filter(|v| v.is_finite())
        .or_else(|| draft_matching.map(|d| d.horizontal_fov))
        .or_else(|| existing.map(|p| p.horizontal_fov))
        .or_else(|| find_game_definition(game_id).map(|d| d.default_fov_h))
        .unwrap_or(103.0);
    let use_direct_cm360 = use_direct_override.unwrap_or_else(|| game_id == GameId::GenericCm360)
        || game_id == GameId::GenericCm360;

    let mut updated = UserProfile {
        id: id.clone(),
        name: final_name,
        game_id,
        dpi,
        game_sensitivity,
        cm_360,
        horizontal_fov,
        use_direct_cm360,
    };

    let ok = match calibrate_from_profile(&updated) {
        Ok((cal, _)) => {
            updated.cm_360 = cal.cm_360;
            match profiles
                .edit(updated.clone())
                .and_then(|()| profiles.select_active(&id))
            {
                Ok(()) => {
                    bridge.selected_id = Some(id);
                    bridge.draft = Some(updated);
                    bridge.status = Some(StatusDto {
                        text: "Saved and activated profile.".to_string(),
                        is_error: false,
                    });
                    bridge.pending_sync_inputs = true;
                    true
                }
                Err(err) => {
                    bridge.status = Some(StatusDto {
                        text: format!("Save failed: {err}"),
                        is_error: true,
                    });
                    false
                }
            }
        }
        Err(err) => {
            bridge.status = Some(StatusDto {
                text: format!("Save failed: {err}"),
                is_error: true,
            });
            false
        }
    };
    bridge.needs_push = true;
    ok
}

#[derive(SystemParam)]
pub(super) struct SettingsWrite<'w> {
    pub(super) audio: ResMut<'w, AudioSettings>,
    pub(super) crosshair: ResMut<'w, CrosshairConfig>,
    pub(super) crosshair_profiles: ResMut<'w, CrosshairProfileManager>,
    pub(super) viewmodel: ResMut<'w, ViewmodelConfig>,
    pub(super) frame: ResMut<'w, FrameLimitConfig>,
    pub(super) runtime: ResMut<'w, AppRuntimeSettings>,
    pub(super) window_sync: ResMut<'w, WindowSyncState>,
    pub(super) perf: ResMut<'w, PerformanceSettings>,
    pub(super) arena: ResMut<'w, ArenaCustomization>,
    pub(super) detected_gpus: Res<'w, DetectedGpuAdapters>,
    pub(super) storage: ResMut<'w, SettingsStorageStatus>,
}

#[derive(SystemParam)]
pub(super) struct SettingsRead<'w> {
    pub(super) audio: Res<'w, AudioSettings>,
    pub(super) crosshair: Res<'w, CrosshairConfig>,
    pub(super) crosshair_profiles: Res<'w, CrosshairProfileManager>,
    pub(super) viewmodel: Res<'w, ViewmodelConfig>,
    pub(super) frame: Res<'w, FrameLimitConfig>,
    pub(super) runtime: Res<'w, AppRuntimeSettings>,
    pub(super) perf: Res<'w, PerformanceSettings>,
    pub(super) arena: Res<'w, ArenaCustomization>,
    pub(super) detected_gpus: Res<'w, DetectedGpuAdapters>,
    pub(super) storage: Res<'w, SettingsStorageStatus>,
}

pub(super) fn apply_settings_patch(
    patch: SettingsPatchDto,
    s: &mut SettingsWrite<'_>,
    training_cfg: &mut SessionConfig,
    windows: &mut Query<&mut Window, With<PrimaryWindow>>,
) {
    if let Some(w) = patch.resolution_width {
        s.runtime.resolution_width = w.clamp(960, 7680);
        s.window_sync.needs_window_apply = true;
    }
    if let Some(h) = patch.resolution_height {
        s.runtime.resolution_height = h.clamp(540, 4320);
        s.window_sync.needs_window_apply = true;
    }
    if let Some(fs) = patch.fullscreen {
        s.runtime.fullscreen = fs;
        s.window_sync.needs_window_apply = true;
    }
    if let Some(vsync) = patch.vsync {
        s.frame.vsync = vsync;
        apply_vsync_for_state(vsync, false, windows);
    }
    if let Some(ref cap_id) = patch.fps_cap
        && let Some(cap) = FpsCap::from_id(cap_id)
    {
        s.frame.cap = cap;
    }
    if let Some(ref mode_id) = patch.fps_display
        && let Some(mode) = FpsDisplayMode::from_id(mode_id)
    {
        s.frame.fps_display = mode;
    }
    if let Some(v) = patch.fps_show_min_max_avg {
        s.frame.detail_fields.show_min_max_avg = v;
    }
    if let Some(v) = patch.fps_show_frame_ms {
        s.frame.detail_fields.show_frame_ms = v;
    }
    if let Some(v) = patch.fps_show_input_ms {
        s.frame.detail_fields.show_input_ms = v;
    }
    if let Some(v) = patch.fps_show_cpu {
        s.frame.detail_fields.show_cpu = v;
    }
    if let Some(v) = patch.fps_show_ram {
        s.frame.detail_fields.show_ram = v;
    }
    if let Some(v) = patch.fps_show_gpu {
        s.frame.detail_fields.show_gpu = v;
    }
    if let Some(scale) = patch.ui_scale_percent {
        s.runtime.ui_scale_percent = sanitize_ui_scale(scale);
    }
    if let Some(v) = patch.perf_background_fps_cap {
        s.perf.background_fps_cap = v;
    }
    if let Some(v) = patch.perf_webview_low_memory {
        s.perf.webview_low_memory = v;
    }
    if let Some(v) = patch.perf_process_telemetry {
        s.perf.process_telemetry_enabled = v;
    }
    if let Some(v) = patch.perf_multithreading {
        s.perf.multithreading_enabled = v;
    }
    if let Some(threads) = patch.perf_worker_threads {
        let max_cores = (s.perf.detected_logical_cores.min(256) as u16).max(1);
        s.perf.worker_threads = if threads == 0 {
            0
        } else {
            threads.clamp(1, max_cores)
        };
    }
    if let Some(ref gpu_pref) = patch.perf_gpu_preference {
        s.perf.gpu_preference = sanitize_gpu_preference(gpu_pref);
    }
    if let Some(ref msaa_id) = patch.perf_msaa
        && let Some(msaa) = MsaaPreset::from_id(msaa_id)
    {
        s.perf.msaa = msaa;
    }
    if let Some(ref qual_id) = patch.perf_target_mesh_quality
        && let Some(qual) = TargetMeshQuality::from_id(qual_id)
    {
        s.perf.target_mesh_quality = qual;
    }
    if let Some(ref light_id) = patch.perf_lighting_quality
        && let Some(lighting) = LightingQuality::from_id(light_id)
    {
        s.perf.lighting_quality = lighting;
    }
    if let Some(render_scale) = patch.perf_render_scale_percent {
        s.perf.render_scale_percent = sanitize_render_scale(render_scale);
    }
    if let Some(latency) = patch.perf_max_frame_latency {
        s.perf.max_frame_latency = latency.clamp(1, 3);
    }
    if let Some(v) = patch.session_require_lmb_start {
        training_cfg.require_lmb_start = v;
    }
    if let Some(v) = patch.session_countdown_on_resume {
        training_cfg.countdown_on_resume = v;
    }
    if let Some(v) = patch.audio_master.filter(|x| x.is_finite()) {
        s.audio.master_volume = v.clamp(0.0, 1.0);
    }
    if let Some(v) = patch.audio_hit.filter(|x| x.is_finite()) {
        s.audio.hit_volume = v.clamp(0.0, 1.0);
    }
    if let Some(v) = patch.audio_miss.filter(|x| x.is_finite()) {
        s.audio.miss_volume = v.clamp(0.0, 1.0);
    }
    if let Some(v) = patch.audio_spawn.filter(|x| x.is_finite()) {
        s.audio.spawn_volume = v.clamp(0.0, 1.0);
    }
    if let Some(v) = patch.audio_ui_sfx.filter(|x| x.is_finite()) {
        s.audio.ui_sfx_volume = v.clamp(0.0, 1.0);
    }
    if let Some(v) = patch.audio_muted {
        s.audio.muted = v;
    }
    if let Some(v) = patch.audio_play_spawn_cue {
        s.audio.play_spawn_cue = v;
    }
    if let Some(v) = patch.audio_play_ui_sfx {
        s.audio.play_ui_sfx = v;
    }
    if let Some(v) = patch.hud_visible {
        s.crosshair.visible = v;
    }
    if let Some(v) = patch.hud_show_session_pill {
        s.crosshair.show_session_pill = v;
    }
    if let Some(v) = patch.hud_clean_mode {
        s.crosshair.clean_mode = v;
    }
    if let Some(v) = patch.viewmodel_visible {
        s.viewmodel.visible = v;
    }
    if let Some(v) = patch.viewmodel_left_handed {
        s.viewmodel.left_handed = v;
    }

    let mut crosshair_edited = false;
    if let Some(ref style_id) = patch.crosshair_style
        && let Some(style) = CrosshairStyle::from_id(style_id)
    {
        s.crosshair.style = style;
        crosshair_edited = true;
    }
    if let Some(ref hex) = patch.crosshair_color {
        s.crosshair.color = parse_hex_color(hex);
        crosshair_edited = true;
    }
    if let Some(v) = patch.crosshair_length_px.filter(|x| x.is_finite()) {
        s.crosshair.length_px = v.clamp(2.0, 28.0);
        crosshair_edited = true;
    }
    if let Some(v) = patch.crosshair_thickness_px.filter(|x| x.is_finite()) {
        s.crosshair.thickness_px = v.clamp(1.0, 8.0);
        crosshair_edited = true;
    }
    if let Some(v) = patch.crosshair_gap_px.filter(|x| x.is_finite()) {
        s.crosshair.gap_px = v.clamp(0.0, 24.0);
        crosshair_edited = true;
    }
    if let Some(v) = patch.crosshair_dot_size_px.filter(|x| x.is_finite()) {
        s.crosshair.dot_size_px = v.clamp(1.0, 10.0);
        crosshair_edited = true;
    }
    if let Some(v) = patch.crosshair_show_center_dot {
        s.crosshair.show_center_dot = v;
        crosshair_edited = true;
    }
    if let Some(v) = patch.crosshair_outline_enabled {
        s.crosshair.outline_enabled = v;
        crosshair_edited = true;
    }
    if let Some(v) = patch
        .crosshair_outline_thickness_px
        .filter(|x| x.is_finite())
    {
        s.crosshair.outline_thickness_px = v.clamp(1.0, 3.0);
        crosshair_edited = true;
    }
    if let Some(v) = patch.crosshair_opacity.filter(|x| x.is_finite()) {
        s.crosshair.opacity = v.clamp(0.1, 1.0);
        crosshair_edited = true;
    }
    if crosshair_edited {
        let _ = s.crosshair_profiles.sync_active_from_config(&s.crosshair);
    }
    if let Some(ref theme_id) = patch.arena_theme
        && let Some(theme) = ArenaThemePreset::from_id(theme_id)
    {
        s.arena.theme = theme;
    }
    if let Some(ref pattern_id) = patch.arena_pattern
        && let Some(pattern) = ArenaPatternPreset::from_id(pattern_id)
    {
        s.arena.pattern = pattern;
    }
    if let Some(ref enclosure_id) = patch.arena_enclosure
        && let Some(enclosure) = ArenaEnclosurePreset::from_id(enclosure_id)
    {
        s.arena.enclosure = enclosure;
    }
    if let Some(ref sky_id) = patch.arena_sky
        && let Some(sky) = ArenaSkyPreset::from_id(sky_id)
    {
        s.arena.sky = sky;
        if s.arena.enclosure == ArenaEnclosurePreset::Enclosed
            && patch.arena_enclosure.is_none()
            && sky != ArenaSkyPreset::SolidTheme
        {
            s.arena.enclosure = ArenaEnclosurePreset::OpenCurb;
        }
    }
    if let Some(ref target_col_id) = patch.arena_target_color
        && let Some(target_col) = TargetColorPreset::from_id(target_col_id)
    {
        s.arena.target_color = target_col;
    }
}

pub(super) fn copy_text_to_clipboard(bridge: &mut UiBridge, text: String, success_msg: String) {
    match arboard::Clipboard::new().and_then(|mut cb| cb.set_text(text)) {
        Ok(()) => {
            bridge.status = Some(StatusDto {
                text: success_msg,
                is_error: false,
            });
        }
        Err(err) => {
            tracing::warn!(?err, "Native clipboard copy failed");
            bridge.status = Some(StatusDto {
                text: format!("Clipboard error: {err}"),
                is_error: true,
            });
        }
    }
    bridge.needs_push = true;
}

fn open_shell_target(target: &std::ffi::OsStr) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    std::process::Command::new("explorer").arg(target).spawn()?;
    #[cfg(target_os = "macos")]
    std::process::Command::new("open").arg(target).spawn()?;
    #[cfg(all(unix, not(target_os = "macos")))]
    std::process::Command::new("xdg-open").arg(target).spawn()?;
    Ok(())
}

pub(super) fn open_logs_directory() -> std::io::Result<PathBuf> {
    let dir = resolve_log_directory();
    std::fs::create_dir_all(&dir)?;
    open_shell_target(dir.as_os_str())?;
    Ok(dir)
}

pub(super) fn open_external_url(url: &str) -> std::io::Result<()> {
    if !url.starts_with("https://") {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Only HTTPS URLs are permitted",
        ));
    }
    open_shell_target(std::ffi::OsStr::new(url))
}

pub(super) fn format_system_info_summary(
    settings: &SettingsWrite<'_>,
    perf_stats: &LivePerfStats,
    applied_perf: Option<&crate::StartupAppliedPerf>,
) -> String {
    let cores = crate::core::performance::detected_logical_cores();
    let applied_threads = applied_perf
        .map(|a| a.worker_threads)
        .unwrap_or(settings.perf.applied_worker_threads);
    let latency = applied_perf
        .map(|a| a.max_frame_latency)
        .unwrap_or(settings.perf.applied_max_frame_latency);
    let gpu_pref = applied_perf
        .map(|a| a.gpu_preference.as_str())
        .unwrap_or(settings.perf.applied_gpu_preference.as_str());
    let detected = settings.detected_gpus.snapshot();
    let adapters = if detected.is_empty() {
        "none enumerated".to_string()
    } else {
        detected
            .iter()
            .map(|g| g.label.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let active_gpu = if perf_stats.gpu_label.is_empty() {
        "Detecting GPU...".to_string()
    } else {
        perf_stats.gpu_label.clone()
    };
    let log_dir = resolve_log_directory();

    format!(
        "AimRituals v{} ({}/{})\nCPU: {} logical cores (Workers: {}, MT: {})\nGPU Active: {} (Preference: {}, Adapters: [{}])\nDisplay: {}x{} Fullscreen={} VSync={} Cap={} MSAA={} Mesh={} Lighting={} RenderScale={}% FrameLatency={} UIScale={}%\nPerf: {:.0} avg FPS | {:.2} ms frame | {:.0} MB RAM\nLogs Folder: {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        cores,
        applied_threads,
        settings.perf.multithreading_enabled,
        active_gpu,
        gpu_pref,
        adapters,
        settings.runtime.resolution_width,
        settings.runtime.resolution_height,
        settings.runtime.fullscreen,
        settings.frame.vsync,
        settings.frame.cap.id(),
        settings.perf.msaa.id(),
        settings.perf.target_mesh_quality.id(),
        settings.perf.lighting_quality.id(),
        settings.perf.render_scale_percent,
        latency,
        settings.runtime.ui_scale_percent,
        perf_stats.avg_fps,
        perf_stats.frame_ms,
        perf_stats.ram_mb,
        log_dir.display(),
    )
}

/// Applies targeted or bulk Setup Parity fixes across graphics, GPU/MSAA, and active VALORANT FOV.
pub(super) fn apply_parity_fix(
    key: &str,
    bridge: &mut UiBridge,
    profiles: &mut ProfileManager,
    s: &mut SettingsWrite<'_>,
    windows: &mut Query<&mut Window, With<PrimaryWindow>>,
) -> Result<String, String> {
    let fix_all = key == "all";
    let mut actions: Vec<&'static str> = Vec::new();
    let mut restart_needed = false;

    if (fix_all || key == "vsync") && s.frame.vsync {
        s.frame.vsync = false;
        apply_vsync_for_state(false, false, windows);
        actions.push("VSync OFF");
    }

    if (fix_all || key == "fps_cap") && matches!(s.frame.cap, FpsCap::Fps30 | FpsCap::Fps60) {
        s.frame.cap = FpsCap::Fps144;
        actions.push("FPS Cap 144");
    }

    let has_discrete = s
        .detected_gpus
        .snapshot()
        .iter()
        .any(|g| g.kind == "discrete");
    if (fix_all || key == "gpu") && s.perf.applied_gpu_preference == "integrated" && has_discrete {
        s.perf.gpu_preference = "auto".to_string();
        actions.push("GPU Auto (restart app to apply)");
        restart_needed = true;
    }

    if (fix_all || key == "msaa")
        && matches!(s.perf.msaa, MsaaPreset::Sample4 | MsaaPreset::Sample8)
    {
        s.perf.msaa = MsaaPreset::Off;
        actions.push("MSAA Off");
    }

    if fix_all || key == "valorant_fov" {
        let target_profile = bridge
            .draft
            .clone()
            .filter(|p| p.game_id == GameId::Valorant)
            .or_else(|| {
                profiles
                    .active_profile()
                    .filter(|p| p.game_id == GameId::Valorant)
                    .cloned()
            });
        if let Some(mut valo) = target_profile
            && (valo.horizontal_fov - 103.0).abs() > 0.1
        {
            valo.horizontal_fov = 103.0;
            valo.cm_360 = game_sens_to_cm360(
                valo.game_id,
                valo.dpi.max(1),
                valo.game_sensitivity,
                valo.cm_360,
            );
            profiles.edit(valo.clone()).map_err(|e| e.to_string())?;
            if bridge.draft.as_ref().is_some_and(|d| d.id == valo.id) {
                bridge.draft = Some(valo);
                bridge.pending_sync_inputs = true;
            }
            actions.push("VALORANT Calibration Restored");
        }
    }

    if fix_all {
        s.perf.ignored_parity_keys.clear();
    } else {
        s.perf.ignored_parity_keys.retain(|k| k != key);
    }

    if actions.is_empty() {
        return Ok("Setup checks are already optimal.".to_string());
    }

    let prefix = if restart_needed {
        "Applied parity fix"
    } else {
        "Fixed"
    };
    Ok(format!("{prefix}: {}.", actions.join(", ")))
}

/// Ignores one setup parity warning (`vsync`, `fps_cap`, `gpu`, `msaa`, `valorant_fov`), all warnings (`all`), or clears ignores (`reset`).
pub(super) fn apply_parity_dismiss(key: &str, perf: &mut PerformanceSettings) -> String {
    const ALL_KEYS: [&str; 5] = ["vsync", "fps_cap", "gpu", "msaa", "valorant_fov"];
    let norm = key.trim().to_ascii_lowercase();
    if norm == "reset" {
        perf.ignored_parity_keys.clear();
        return "Restored setup check warnings.".to_string();
    }
    if norm == "all" {
        for known in ALL_KEYS {
            if !perf.ignored_parity_keys.iter().any(|k| k == known) {
                perf.ignored_parity_keys.push(known.to_string());
            }
        }
        return "Ignored setup check warnings.".to_string();
    }
    if ALL_KEYS.contains(&norm.as_str()) {
        if !perf.ignored_parity_keys.iter().any(|k| k == &norm) {
            perf.ignored_parity_keys.push(norm);
        }
        return "Ignored warning.".to_string();
    }
    "No matching check warning to ignore.".to_string()
}
