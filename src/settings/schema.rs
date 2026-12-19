use std::path::PathBuf;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::audio::AudioSettings;
use crate::camera::viewmodel::ViewmodelConfig;
use crate::core::performance::{
    FpsCap, FpsDetailFields, FpsDisplayMode, FrameLimitConfig, LightingQuality, MsaaPreset,
    PerformanceSettings, TargetMeshQuality, sanitize_gpu_preference, sanitize_ignored_parity_keys,
    sanitize_render_scale,
};
use crate::profiles::manager::ProfileManager;
use crate::training::difficulty::DifficultyPreset;
use crate::training::session::{SessionConfig, TrainingMode};
use crate::ui::hud::{CrosshairConfig, CrosshairStyle, color_to_hex, parse_hex_color};
use crate::world::arena::{
    ArenaCustomization, ArenaEnclosurePreset, ArenaPatternPreset, ArenaSkyPreset, ArenaThemePreset,
    TargetColorPreset,
};

use super::crosshairs::CrosshairProfileManager;

/// Current schema version stamped in `settings/app.toml` and `settings/graphics.toml`.
pub const SETTINGS_VERSION: &str = "1";

/// Supported window resolution presets exposed in Graphics Settings.
pub const RESOLUTION_PRESETS: [(u32, u32, &str); 5] = [
    (1280, 720, "1280x720 (720p)"),
    (1600, 900, "1600x900 (900p)"),
    (1920, 1080, "1920x1080 (1080p)"),
    (2560, 1440, "2560x1440 (1440p)"),
    (3840, 2160, "3840x2160 (4K)"),
];

/// Supported WebView UI scale percentages (`0.5x`, `1x`, `1.5x`, `2x`, `3x`, `4x`).
pub const UI_SCALE_PRESETS: [u16; 6] = [50, 100, 150, 200, 300, 400];

/// Snaps any scale percentage cleanly to one of the supported multiplier presets.
pub fn sanitize_ui_scale(value: u16) -> u16 {
    if value >= 350 {
        400
    } else if value >= 250 {
        300
    } else if value >= 175 {
        200
    } else if value >= 125 {
        150
    } else if value >= 75 {
        100
    } else {
        50
    }
}

fn sanitize_unit_float(v: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        fallback
    }
}

fn sanitize_clamped_float(v: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v.clamp(min, max)
    } else {
        fallback
    }
}

/// Serializable schema for `settings/graphics.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GraphicsSettingsFile {
    pub version: String,
    pub resolution_width: u32,
    pub resolution_height: u32,
    pub fullscreen: bool,
    pub vsync: bool,
    pub fps_cap: String,
    pub fps_display: String,
    pub fps_show_min_max_avg: bool,
    pub fps_show_frame_ms: bool,
    pub fps_show_input_ms: bool,
    pub fps_show_cpu: bool,
    pub fps_show_ram: bool,
    pub fps_show_gpu: bool,
    pub ui_scale_percent: u16,
}

impl Default for GraphicsSettingsFile {
    fn default() -> Self {
        let frame = FrameLimitConfig::default();
        Self {
            version: SETTINGS_VERSION.to_string(),
            resolution_width: 1280,
            resolution_height: 720,
            fullscreen: false,
            vsync: frame.vsync,
            fps_cap: frame.cap.id().to_string(),
            fps_display: frame.fps_display.as_str().to_string(),
            fps_show_min_max_avg: frame.detail_fields.show_min_max_avg,
            fps_show_frame_ms: frame.detail_fields.show_frame_ms,
            fps_show_input_ms: frame.detail_fields.show_input_ms,
            fps_show_cpu: frame.detail_fields.show_cpu,
            fps_show_ram: frame.detail_fields.show_ram,
            fps_show_gpu: frame.detail_fields.show_gpu,
            ui_scale_percent: 100,
        }
    }
}

impl GraphicsSettingsFile {
    pub fn from_resources(frame: &FrameLimitConfig, runtime: &AppRuntimeSettings) -> Self {
        Self {
            version: SETTINGS_VERSION.to_string(),
            resolution_width: runtime.resolution_width.clamp(960, 7680),
            resolution_height: runtime.resolution_height.clamp(540, 4320),
            fullscreen: runtime.fullscreen,
            vsync: frame.vsync,
            fps_cap: frame.cap.id().to_string(),
            fps_display: frame.fps_display.as_str().to_string(),
            fps_show_min_max_avg: frame.detail_fields.show_min_max_avg,
            fps_show_frame_ms: frame.detail_fields.show_frame_ms,
            fps_show_input_ms: frame.detail_fields.show_input_ms,
            fps_show_cpu: frame.detail_fields.show_cpu,
            fps_show_ram: frame.detail_fields.show_ram,
            fps_show_gpu: frame.detail_fields.show_gpu,
            ui_scale_percent: sanitize_ui_scale(runtime.ui_scale_percent),
        }
    }

    pub fn sanitized(mut self) -> Self {
        self.version = SETTINGS_VERSION.to_string();
        self.resolution_width = self.resolution_width.clamp(960, 7680);
        self.resolution_height = self.resolution_height.clamp(540, 4320);
        self.fps_cap = FpsCap::from_id(&self.fps_cap)
            .unwrap_or_default()
            .id()
            .to_string();
        self.fps_display = FpsDisplayMode::from_id(&self.fps_display)
            .unwrap_or_default()
            .as_str()
            .to_string();
        self.ui_scale_percent = sanitize_ui_scale(self.ui_scale_percent);
        self
    }

    pub fn apply_to_resources(
        &self,
        frame: &mut FrameLimitConfig,
        runtime: &mut AppRuntimeSettings,
    ) {
        frame.vsync = self.vsync;
        frame.cap = FpsCap::from_id(&self.fps_cap).unwrap_or_default();
        frame.fps_display = FpsDisplayMode::from_id(&self.fps_display).unwrap_or_default();
        frame.detail_fields = FpsDetailFields {
            show_min_max_avg: self.fps_show_min_max_avg,
            show_frame_ms: self.fps_show_frame_ms,
            show_input_ms: self.fps_show_input_ms,
            show_cpu: self.fps_show_cpu,
            show_ram: self.fps_show_ram,
            show_gpu: self.fps_show_gpu,
        };
        runtime.resolution_width = self.resolution_width.clamp(960, 7680);
        runtime.resolution_height = self.resolution_height.clamp(540, 4320);
        runtime.fullscreen = self.fullscreen;
        runtime.ui_scale_percent = sanitize_ui_scale(self.ui_scale_percent);
    }
}

/// `[audio]` table inside `settings/app.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSection {
    pub master_volume: f32,
    pub hit_volume: f32,
    pub miss_volume: f32,
    pub spawn_volume: f32,
    pub ui_sfx_volume: f32,
    pub muted: bool,
    pub play_spawn_cue: bool,
    pub play_ui_sfx: bool,
}

impl Default for AudioSection {
    fn default() -> Self {
        let def = AudioSettings::default();
        Self {
            master_volume: def.master_volume,
            hit_volume: def.hit_volume,
            miss_volume: def.miss_volume,
            spawn_volume: def.spawn_volume,
            ui_sfx_volume: def.ui_sfx_volume,
            muted: def.muted,
            play_spawn_cue: def.play_spawn_cue,
            play_ui_sfx: def.play_ui_sfx,
        }
    }
}

/// `[hud]` table inside `settings/app.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HudSection {
    pub visible: bool,
    pub show_session_pill: bool,
    pub clean_mode: bool,
    pub viewmodel_visible: bool,
    pub viewmodel_left_handed: bool,
}

impl Default for HudSection {
    fn default() -> Self {
        let xhair = CrosshairConfig::default();
        let vm = ViewmodelConfig::default();
        Self {
            visible: xhair.visible,
            show_session_pill: xhair.show_session_pill,
            clean_mode: xhair.clean_mode,
            viewmodel_visible: vm.visible,
            viewmodel_left_handed: vm.left_handed,
        }
    }
}

/// `[crosshair]` table inside `settings/app.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CrosshairSection {
    pub active_profile_id: String,
    pub style: String,
    pub color: String,
    pub length_px: f32,
    pub thickness_px: f32,
    pub gap_px: f32,
    pub dot_size_px: f32,
    pub show_center_dot: bool,
    pub outline_enabled: bool,
    pub outline_thickness_px: f32,
    pub opacity: f32,
}

impl Default for CrosshairSection {
    fn default() -> Self {
        let def = CrosshairConfig::default();
        Self {
            active_profile_id: String::new(),
            style: def.style.id().to_string(),
            color: color_to_hex(def.color),
            length_px: def.length_px,
            thickness_px: def.thickness_px,
            gap_px: def.gap_px,
            dot_size_px: def.dot_size_px,
            show_center_dot: def.show_center_dot,
            outline_enabled: def.outline_enabled,
            outline_thickness_px: def.outline_thickness_px,
            opacity: def.opacity,
        }
    }
}

/// `[session]` table inside `settings/app.toml` for last-used mode & profile persistence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LastSessionSection {
    pub active_profile_id: String,
    pub last_mode: String,
    pub last_difficulty: String,
    pub duration_secs: f32,
    pub target_size_scale: f32,
    pub valorant_bot_head_scale: bool,
    pub require_lmb_start: bool,
    pub countdown_on_resume: bool,
}

impl Default for LastSessionSection {
    fn default() -> Self {
        let def = SessionConfig::default();
        Self {
            active_profile_id: String::new(),
            last_mode: def.mode.id().to_string(),
            last_difficulty: def.difficulty.id().to_string(),
            duration_secs: def.duration_secs,
            target_size_scale: def.target_size_scale,
            valorant_bot_head_scale: def.valorant_bot_head_scale,
            require_lmb_start: def.require_lmb_start,
            countdown_on_resume: def.countdown_on_resume,
        }
    }
}

fn unset_lighting_sentinel() -> String {
    "__unset__".to_string()
}

/// `[performance]` table inside `settings/app.toml` for hardware & resource calibration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PerformanceSection {
    pub background_fps_cap: bool,
    pub webview_low_memory: bool,
    pub process_telemetry_enabled: bool,
    pub multithreading_enabled: bool,
    pub worker_threads: u16,
    pub gpu_preference: String,
    pub msaa: String,
    pub target_mesh_quality: String,
    #[serde(default = "unset_lighting_sentinel")]
    pub lighting_quality: String,
    #[serde(default, skip_serializing)]
    pub arena_lighting: Option<bool>,
    pub render_scale_percent: u16,
    pub max_frame_latency: u8,
    #[serde(default)]
    pub ignored_parity_keys: Vec<String>,
}

impl Default for PerformanceSection {
    fn default() -> Self {
        let def = PerformanceSettings::default();
        Self {
            background_fps_cap: def.background_fps_cap,
            webview_low_memory: def.webview_low_memory,
            process_telemetry_enabled: def.process_telemetry_enabled,
            multithreading_enabled: def.multithreading_enabled,
            worker_threads: def.worker_threads,
            gpu_preference: def.gpu_preference,
            msaa: def.msaa.id().to_string(),
            target_mesh_quality: def.target_mesh_quality.id().to_string(),
            lighting_quality: def.lighting_quality.id().to_string(),
            arena_lighting: None,
            render_scale_percent: def.render_scale_percent,
            max_frame_latency: def.max_frame_latency,
            ignored_parity_keys: def.ignored_parity_keys,
        }
    }
}

/// Recorded startup-only performance parameters applied during `build_app()`.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct StartupAppliedPerf {
    pub worker_threads: usize,
    pub max_frame_latency: u8,
    pub gpu_preference: String,
}

/// Coordinates a synchronous settings flush followed by a clean process relaunch.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct PendingAppRestart {
    pub requested: bool,
    pub ready_to_spawn: bool,
}

/// Serialized `[arena]` customization table in `app.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArenaSection {
    pub theme: String,
    pub pattern: String,
    pub enclosure: String,
    pub sky: String,
    #[serde(default)]
    pub target_color: String,
}

impl Default for ArenaSection {
    fn default() -> Self {
        let defaults = ArenaCustomization::default();
        Self {
            theme: defaults.theme.id().to_string(),
            pattern: defaults.pattern.id().to_string(),
            enclosure: defaults.enclosure.id().to_string(),
            sky: defaults.sky.id().to_string(),
            target_color: defaults.target_color.id().to_string(),
        }
    }
}

impl ArenaSection {
    /// Parses `[arena]` string IDs into validated Option B arena presets.
    pub fn to_customization(&self) -> ArenaCustomization {
        ArenaCustomization {
            theme: ArenaThemePreset::from_id(&self.theme).unwrap_or_default(),
            pattern: ArenaPatternPreset::from_id(&self.pattern).unwrap_or_default(),
            enclosure: ArenaEnclosurePreset::from_id(&self.enclosure).unwrap_or_default(),
            sky: ArenaSkyPreset::from_id(&self.sky).unwrap_or_default(),
            target_color: TargetColorPreset::from_id(&self.target_color).unwrap_or_default(),
        }
    }

    /// Captures runtime `[arena]` presets into serialized string IDs.
    pub fn from_customization(arena: &ArenaCustomization) -> Self {
        Self {
            theme: arena.theme.id().to_string(),
            pattern: arena.pattern.id().to_string(),
            enclosure: arena.enclosure.id().to_string(),
            sky: arena.sky.id().to_string(),
            target_color: arena.target_color.id().to_string(),
        }
    }

    /// Returns a normalized copy replacing invalid IDs with defaults.
    pub fn sanitized(&self) -> Self {
        Self::from_customization(&self.to_customization())
    }
}

/// Serializable schema for `settings/app.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettingsFile {
    pub version: String,
    pub audio: AudioSection,
    pub hud: HudSection,
    pub crosshair: CrosshairSection,
    pub session: LastSessionSection,
    pub performance: PerformanceSection,
    pub arena: ArenaSection,
}

impl Default for AppSettingsFile {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION.to_string(),
            audio: AudioSection::default(),
            hud: HudSection::default(),
            crosshair: CrosshairSection::default(),
            session: LastSessionSection::default(),
            performance: PerformanceSection::default(),
            arena: ArenaSection::default(),
        }
    }
}

impl AppSettingsFile {
    #[allow(clippy::too_many_arguments)]
    pub fn from_resources(
        audio: &AudioSettings,
        crosshair: &CrosshairConfig,
        viewmodel: &ViewmodelConfig,
        session: &SessionConfig,
        perf: &PerformanceSettings,
        profiles: &ProfileManager,
        crosshair_profiles: Option<&CrosshairProfileManager>,
        arena: Option<&ArenaCustomization>,
    ) -> Self {
        let def_x = CrosshairConfig::default();
        Self {
            version: SETTINGS_VERSION.to_string(),
            audio: AudioSection {
                master_volume: sanitize_unit_float(audio.master_volume, 0.85),
                hit_volume: sanitize_unit_float(audio.hit_volume, 0.90),
                miss_volume: sanitize_unit_float(audio.miss_volume, 0.55),
                spawn_volume: sanitize_unit_float(audio.spawn_volume, 0.22),
                ui_sfx_volume: sanitize_unit_float(audio.ui_sfx_volume, 0.55),
                muted: audio.muted,
                play_spawn_cue: audio.play_spawn_cue,
                play_ui_sfx: audio.play_ui_sfx,
            },
            hud: HudSection {
                visible: crosshair.visible,
                show_session_pill: crosshair.show_session_pill,
                clean_mode: crosshair.clean_mode,
                viewmodel_visible: viewmodel.visible,
                viewmodel_left_handed: viewmodel.left_handed,
            },
            crosshair: CrosshairSection {
                active_profile_id: crosshair_profiles
                    .map(|m| m.active_id().to_string())
                    .unwrap_or_default(),
                style: crosshair.style.id().to_string(),
                color: color_to_hex(crosshair.color),
                length_px: sanitize_clamped_float(crosshair.length_px, 2.0, 28.0, def_x.length_px),
                thickness_px: sanitize_clamped_float(
                    crosshair.thickness_px,
                    1.0,
                    8.0,
                    def_x.thickness_px,
                ),
                gap_px: sanitize_clamped_float(crosshair.gap_px, 0.0, 24.0, def_x.gap_px),
                dot_size_px: sanitize_clamped_float(
                    crosshair.dot_size_px,
                    1.0,
                    10.0,
                    def_x.dot_size_px,
                ),
                show_center_dot: crosshair.show_center_dot,
                outline_enabled: crosshair.outline_enabled,
                outline_thickness_px: sanitize_clamped_float(
                    crosshair.outline_thickness_px,
                    1.0,
                    3.0,
                    def_x.outline_thickness_px,
                ),
                opacity: sanitize_clamped_float(crosshair.opacity, 0.1, 1.0, def_x.opacity),
            },
            session: LastSessionSection {
                active_profile_id: profiles.active_id().to_string(),
                last_mode: session.mode.id().to_string(),
                last_difficulty: session.difficulty.id().to_string(),
                duration_secs: sanitize_clamped_float(session.duration_secs, 10.0, 600.0, 60.0),
                target_size_scale: sanitize_clamped_float(
                    session.target_size_scale,
                    0.35,
                    1.5,
                    1.0,
                ),
                valorant_bot_head_scale: session.valorant_bot_head_scale,
                require_lmb_start: session.require_lmb_start,
                countdown_on_resume: session.countdown_on_resume,
            },
            performance: PerformanceSection {
                background_fps_cap: perf.background_fps_cap,
                webview_low_memory: perf.webview_low_memory,
                process_telemetry_enabled: perf.process_telemetry_enabled,
                multithreading_enabled: perf.multithreading_enabled,
                worker_threads: perf.worker_threads,
                gpu_preference: sanitize_gpu_preference(&perf.gpu_preference),
                msaa: perf.msaa.id().to_string(),
                target_mesh_quality: perf.target_mesh_quality.id().to_string(),
                lighting_quality: perf.lighting_quality.id().to_string(),
                arena_lighting: None,
                render_scale_percent: sanitize_render_scale(perf.render_scale_percent),
                max_frame_latency: perf.max_frame_latency.clamp(1, 3),
                ignored_parity_keys: sanitize_ignored_parity_keys(&perf.ignored_parity_keys),
            },
            arena: arena
                .map(ArenaSection::from_customization)
                .unwrap_or_default(),
        }
    }

    pub fn sanitized(mut self) -> Self {
        const DEF_MASTER: f32 = 0.85;
        const DEF_HIT: f32 = 0.90;
        const DEF_MISS: f32 = 0.55;
        const DEF_SPAWN: f32 = 0.22;
        const DEF_LEN: f32 = 8.0;
        const DEF_THICK: f32 = 2.0;
        const DEF_GAP: f32 = 4.0;
        const DEF_DOT: f32 = 2.0;
        const DEF_OUTLINE: f32 = 1.0;
        const DEF_OPACITY: f32 = 0.95;
        const DEF_DURATION: f32 = 60.0;
        const DEF_TARGET_SCALE: f32 = 1.0;

        self.version = SETTINGS_VERSION.to_string();
        self.audio.master_volume = sanitize_unit_float(self.audio.master_volume, DEF_MASTER);
        self.audio.hit_volume = sanitize_unit_float(self.audio.hit_volume, DEF_HIT);
        self.audio.miss_volume = sanitize_unit_float(self.audio.miss_volume, DEF_MISS);
        self.audio.spawn_volume = sanitize_unit_float(self.audio.spawn_volume, DEF_SPAWN);
        self.audio.ui_sfx_volume = sanitize_unit_float(self.audio.ui_sfx_volume, 0.55);

        self.crosshair.style = CrosshairStyle::from_id(&self.crosshair.style)
            .unwrap_or_default()
            .id()
            .to_string();
        self.crosshair.color = color_to_hex(parse_hex_color(&self.crosshair.color));
        self.crosshair.length_px =
            sanitize_clamped_float(self.crosshair.length_px, 2.0, 28.0, DEF_LEN);
        self.crosshair.thickness_px =
            sanitize_clamped_float(self.crosshair.thickness_px, 1.0, 8.0, DEF_THICK);
        self.crosshair.gap_px = sanitize_clamped_float(self.crosshair.gap_px, 0.0, 24.0, DEF_GAP);
        self.crosshair.dot_size_px =
            sanitize_clamped_float(self.crosshair.dot_size_px, 1.0, 10.0, DEF_DOT);
        self.crosshair.outline_thickness_px =
            sanitize_clamped_float(self.crosshair.outline_thickness_px, 1.0, 3.0, DEF_OUTLINE);
        self.crosshair.opacity =
            sanitize_clamped_float(self.crosshair.opacity, 0.1, 1.0, DEF_OPACITY);

        self.session.last_mode = TrainingMode::from_id(&self.session.last_mode)
            .unwrap_or_default()
            .id()
            .to_string();
        self.session.last_difficulty = DifficultyPreset::from_id(&self.session.last_difficulty)
            .unwrap_or_default()
            .id()
            .to_string();
        self.session.duration_secs =
            sanitize_clamped_float(self.session.duration_secs, 10.0, 600.0, DEF_DURATION);
        self.session.target_size_scale =
            sanitize_clamped_float(self.session.target_size_scale, 0.35, 1.5, DEF_TARGET_SCALE);

        let max_cores = crate::core::performance::detected_logical_cores().min(256) as u16;
        if self.performance.worker_threads > 0 {
            self.performance.worker_threads =
                self.performance.worker_threads.clamp(1, max_cores.max(1));
        }
        self.performance.gpu_preference = sanitize_gpu_preference(&self.performance.gpu_preference);
        self.performance.msaa = MsaaPreset::from_id(&self.performance.msaa)
            .unwrap_or_default()
            .id()
            .to_string();
        self.performance.target_mesh_quality =
            TargetMeshQuality::from_id(&self.performance.target_mesh_quality)
                .unwrap_or_default()
                .id()
                .to_string();
        if self.performance.lighting_quality == "__unset__" {
            self.performance.lighting_quality = if self.performance.arena_lighting == Some(false) {
                LightingQuality::VeryLow.id().to_string()
            } else {
                LightingQuality::default().id().to_string()
            };
        } else {
            self.performance.lighting_quality =
                LightingQuality::from_id(&self.performance.lighting_quality)
                    .unwrap_or_default()
                    .id()
                    .to_string();
        }
        self.performance.arena_lighting = None;
        self.performance.render_scale_percent =
            sanitize_render_scale(self.performance.render_scale_percent);
        self.performance.max_frame_latency = self.performance.max_frame_latency.clamp(1, 3);
        self.performance.ignored_parity_keys =
            sanitize_ignored_parity_keys(&self.performance.ignored_parity_keys);
        self.arena = self.arena.sanitized();
        self
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_to_resources(
        &self,
        audio: &mut AudioSettings,
        crosshair: &mut CrosshairConfig,
        viewmodel: &mut ViewmodelConfig,
        session: &mut SessionConfig,
        perf: &mut PerformanceSettings,
        profiles: &mut ProfileManager,
        crosshair_profiles: Option<&mut CrosshairProfileManager>,
        arena: Option<&mut ArenaCustomization>,
    ) {
        audio.master_volume = self.audio.master_volume;
        audio.hit_volume = self.audio.hit_volume;
        audio.miss_volume = self.audio.miss_volume;
        audio.spawn_volume = self.audio.spawn_volume;
        audio.ui_sfx_volume = self.audio.ui_sfx_volume;
        audio.muted = self.audio.muted;
        audio.play_spawn_cue = self.audio.play_spawn_cue;
        audio.play_ui_sfx = self.audio.play_ui_sfx;

        crosshair.visible = self.hud.visible;
        crosshair.show_session_pill = self.hud.show_session_pill;
        crosshair.clean_mode = self.hud.clean_mode;
        crosshair.style = CrosshairStyle::from_id(&self.crosshair.style).unwrap_or_default();
        crosshair.color = parse_hex_color(&self.crosshair.color);
        crosshair.length_px = self.crosshair.length_px;
        crosshair.thickness_px = self.crosshair.thickness_px;
        crosshair.gap_px = self.crosshair.gap_px;
        crosshair.dot_size_px = self.crosshair.dot_size_px;
        crosshair.show_center_dot = self.crosshair.show_center_dot;
        crosshair.outline_enabled = self.crosshair.outline_enabled;
        crosshair.outline_thickness_px = self.crosshair.outline_thickness_px;
        crosshair.opacity = self.crosshair.opacity;

        if let Some(mgr) = crosshair_profiles {
            if !self.crosshair.active_profile_id.trim().is_empty()
                && mgr
                    .select_active(self.crosshair.active_profile_id.trim())
                    .is_ok()
                && let Some(active) = mgr.active_profile().cloned()
            {
                active.apply_to_config(crosshair);
            } else if let Some(active) = mgr.active_profile().cloned() {
                // First run or fallback: seed active preset unless TOML had custom overrides.
                if self.crosshair.active_profile_id.trim().is_empty() {
                    active.apply_to_config(crosshair);
                }
            }
        }

        viewmodel.visible = self.hud.viewmodel_visible;
        viewmodel.left_handed = self.hud.viewmodel_left_handed;

        if !self.session.active_profile_id.trim().is_empty() {
            let _ = profiles.select_active(self.session.active_profile_id.trim());
        }
        let mode = TrainingMode::from_id(&self.session.last_mode).unwrap_or_default();
        let difficulty =
            DifficultyPreset::from_id(&self.session.last_difficulty).unwrap_or_default();
        session.set_mode_and_difficulty(mode, difficulty);
        session.duration_secs = self.session.duration_secs;
        session.target_size_scale = self.session.target_size_scale;
        session.valorant_bot_head_scale = self.session.valorant_bot_head_scale;
        session.require_lmb_start = self.session.require_lmb_start;
        session.countdown_on_resume = self.session.countdown_on_resume;

        perf.background_fps_cap = self.performance.background_fps_cap;
        perf.webview_low_memory = self.performance.webview_low_memory;
        perf.process_telemetry_enabled = self.performance.process_telemetry_enabled;
        perf.multithreading_enabled = self.performance.multithreading_enabled;
        perf.worker_threads = if self.performance.worker_threads == 0 {
            0
        } else {
            self.performance
                .worker_threads
                .clamp(1, (perf.detected_logical_cores.min(256) as u16).max(1))
        };
        perf.gpu_preference = sanitize_gpu_preference(&self.performance.gpu_preference);
        perf.msaa = MsaaPreset::from_id(&self.performance.msaa).unwrap_or_default();
        perf.target_mesh_quality =
            TargetMeshQuality::from_id(&self.performance.target_mesh_quality).unwrap_or_default();
        perf.lighting_quality = if self.performance.lighting_quality == "__unset__" {
            if self.performance.arena_lighting == Some(false) {
                LightingQuality::VeryLow
            } else {
                LightingQuality::default()
            }
        } else {
            LightingQuality::from_id(&self.performance.lighting_quality).unwrap_or_default()
        };
        perf.render_scale_percent = sanitize_render_scale(self.performance.render_scale_percent);
        perf.max_frame_latency = self.performance.max_frame_latency.clamp(1, 3);
        perf.ignored_parity_keys =
            sanitize_ignored_parity_keys(&self.performance.ignored_parity_keys);
        if let Some(target_arena) = arena {
            *target_arena = self.arena.to_customization();
        }
    }
}

/// Live runtime settings synchronized between TOML storage, Window, and WebView UI.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct AppRuntimeSettings {
    pub resolution_width: u32,
    pub resolution_height: u32,
    pub fullscreen: bool,
    pub ui_scale_percent: u16,
}

impl Default for AppRuntimeSettings {
    fn default() -> Self {
        Self {
            resolution_width: 1280,
            resolution_height: 720,
            fullscreen: false,
            ui_scale_percent: 100,
        }
    }
}

/// Ephemeral flag tracking pending OS window mode/size updates outside serialized settings.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct WindowSyncState {
    pub needs_window_apply: bool,
    pub last_fullscreen_toggle: Option<std::time::Instant>,
}

/// Surfaces disk load/save status and non-fatal recovery warnings to the Settings UI.
#[derive(Resource, Debug, Clone, Default)]
pub struct SettingsStorageStatus {
    pub base_dir: PathBuf,
    pub app_toml_path: PathBuf,
    pub graphics_toml_path: PathBuf,
    pub warnings: Vec<String>,
    pub crash_notice: Option<String>,
    pub last_save_error: Option<String>,
}
