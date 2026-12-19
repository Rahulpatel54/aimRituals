use std::time::Duration;

use bevy::prelude::*;
use bevy::render::settings::PowerPreference;
use serde::{Deserialize, Serialize};

/// Configurable frame-rate cap presets.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FpsCap {
    Fps30,
    Fps60,
    Fps120,
    Fps144,
    Fps240,
    #[default]
    Unlimited,
}

impl FpsCap {
    pub fn next(self) -> Self {
        match self {
            Self::Unlimited => Self::Fps30,
            Self::Fps30 => Self::Fps60,
            Self::Fps60 => Self::Fps120,
            Self::Fps120 => Self::Fps144,
            Self::Fps144 => Self::Fps240,
            Self::Fps240 => Self::Unlimited,
        }
    }

    pub fn target_frame_duration(self) -> Option<Duration> {
        let fps = match self {
            Self::Fps30 => 30.0,
            Self::Fps60 => 60.0,
            Self::Fps120 => 120.0,
            Self::Fps144 => 144.0,
            Self::Fps240 => 240.0,
            Self::Unlimited => return None,
        };
        Some(Duration::from_secs_f64(1.0 / fps))
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::Fps30 => "30",
            Self::Fps60 => "60",
            Self::Fps120 => "120",
            Self::Fps144 => "144",
            Self::Fps240 => "240",
            Self::Unlimited => "unlimited",
        }
    }

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw {
            "30" => Some(Self::Fps30),
            "60" => Some(Self::Fps60),
            "120" => Some(Self::Fps120),
            "144" => Some(Self::Fps144),
            "240" => Some(Self::Fps240),
            "unlimited" => Some(Self::Unlimited),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Fps30 => "30",
            Self::Fps60 => "60",
            Self::Fps120 => "120",
            Self::Fps144 => "144",
            Self::Fps240 => "240",
            Self::Unlimited => "Unlimited",
        }
    }
}

/// Configurable FPS & diagnostics display mode (controlled in Settings and toggled via `F3`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FpsDisplayMode {
    Off,
    #[default]
    LiveOnly,
    Detailed,
}

impl FpsDisplayMode {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::LiveOnly,
            Self::LiveOnly => Self::Detailed,
            Self::Detailed => Self::Off,
        }
    }

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw {
            "off" => Some(Self::Off),
            "live" => Some(Self::LiveOnly),
            "detailed" => Some(Self::Detailed),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::LiveOnly => "live",
            Self::Detailed => "detailed",
        }
    }
}

/// Individual field toggles for `FpsDisplayMode::Detailed` corner overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FpsDetailFields {
    pub show_min_max_avg: bool,
    pub show_frame_ms: bool,
    pub show_input_ms: bool,
    pub show_cpu: bool,
    pub show_ram: bool,
    pub show_gpu: bool,
}

impl Default for FpsDetailFields {
    fn default() -> Self {
        Self {
            show_min_max_avg: true,
            show_frame_ms: true,
            show_input_ms: true,
            show_cpu: true,
            show_ram: true,
            show_gpu: true,
        }
    }
}

/// Frame pacing, VSync, and FPS counter configuration.
#[derive(Resource, Debug, Clone, Copy)]
pub struct FrameLimitConfig {
    pub cap: FpsCap,
    pub vsync: bool,
    pub fps_display: FpsDisplayMode,
    pub detail_fields: FpsDetailFields,
}

impl Default for FrameLimitConfig {
    fn default() -> Self {
        Self {
            cap: FpsCap::Unlimited,
            vsync: false,
            fps_display: FpsDisplayMode::LiveOnly,
            detail_fields: FpsDetailFields::default(),
        }
    }
}

/// Configurable MSAA sample count applied live to [`crate::camera::PlayerCamera`].
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MsaaPreset {
    #[default]
    Off,
    Sample2,
    Sample4,
    Sample8,
}

impl MsaaPreset {
    pub const fn id(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Sample2 => "2x",
            Self::Sample4 => "4x",
            Self::Sample8 => "8x",
        }
    }

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "off" | "1" | "1x" => Some(Self::Off),
            "2x" | "2" => Some(Self::Sample2),
            "4x" | "4" => Some(Self::Sample4),
            "8x" | "8" => Some(Self::Sample8),
            _ => None,
        }
    }

    pub const fn to_bevy_msaa(self) -> Msaa {
        match self {
            Self::Off => Msaa::Off,
            Self::Sample2 => Msaa::Sample2,
            Self::Sample4 => Msaa::Sample4,
            Self::Sample8 => Msaa::Sample8,
        }
    }
}

/// Sphere triangle tessellation preset shared across all pooled targets.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TargetMeshQuality {
    Low,
    #[default]
    Medium,
    High,
}

impl TargetMeshQuality {
    pub const fn id(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "low" => Some(Self::Low),
            "medium" | "med" => Some(Self::Medium),
            "high" => Some(Self::High),
            _ => None,
        }
    }

    pub const fn ico_subdivisions(self) -> u32 {
        match self {
            Self::Low => 2,
            Self::Medium => 3,
            Self::High => 5,
        }
    }
}

/// Multi-level 3D arena & target dynamic lighting quality.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LightingQuality {
    VeryLow,
    #[default]
    Low,
    Medium,
    High,
}

impl LightingQuality {
    pub const fn id(self) -> &'static str {
        match self {
            Self::VeryLow => "very_low",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "very_low" | "verylow" | "off" | "unlit" => Some(Self::VeryLow),
            "low" => Some(Self::Low),
            "medium" | "med" => Some(Self::Medium),
            "high" => Some(Self::High),
            _ => None,
        }
    }

    #[inline]
    pub const fn is_lit(self) -> bool {
        !matches!(self, Self::VeryLow)
    }

    #[inline]
    pub const fn shadows_enabled(self) -> bool {
        matches!(self, Self::High)
    }

    #[inline]
    pub const fn dir_light_illuminance(self) -> f32 {
        match self {
            Self::VeryLow => 0.0,
            Self::Low => 6_500.0,
            Self::Medium => 8_000.0,
            Self::High => 9_500.0,
        }
    }

    #[inline]
    pub const fn fill_light_intensity(self) -> f32 {
        match self {
            Self::VeryLow | Self::Low => 0.0,
            Self::Medium => 14_000.0,
            Self::High => 16_000.0,
        }
    }

    #[inline]
    pub const fn ambient_brightness(self) -> f32 {
        match self {
            Self::VeryLow => 0.0,
            Self::Low => 360.0,
            Self::Medium => 320.0,
            Self::High => 280.0,
        }
    }

    #[inline]
    pub const fn primary_emissive(self) -> LinearRgba {
        match self {
            Self::VeryLow | Self::Low => LinearRgba::BLACK,
            Self::Medium => LinearRgba::rgb(0.55, 0.12, 0.65),
            Self::High => LinearRgba::rgb(0.72, 0.16, 0.84),
        }
    }

    #[inline]
    pub const fn secondary_emissive(self) -> LinearRgba {
        match self {
            Self::VeryLow | Self::Low => LinearRgba::BLACK,
            Self::Medium => LinearRgba::rgb(0.04, 0.42, 0.56),
            Self::High => LinearRgba::rgb(0.06, 0.54, 0.72),
        }
    }

    #[inline]
    pub const fn wall_base_color(self) -> Color {
        if self.is_lit() {
            Color::srgb(0.075, 0.063, 0.114)
        } else {
            Color::srgb(0.095, 0.078, 0.145)
        }
    }

    /// Returns `(lit_flag, sun_strength, ambient_strength, rim_strength)` for `EntityFastMaterial`.
    #[inline]
    pub const fn entity_lighting_params(self) -> Vec4 {
        match self {
            Self::VeryLow => Vec4::new(0.0, 0.0, 1.0, 0.0),
            Self::Low => Vec4::new(1.0, 0.52, 0.48, 0.14),
            Self::Medium => Vec4::new(1.0, 0.60, 0.44, 0.22),
            Self::High => Vec4::new(1.0, 0.68, 0.40, 0.30),
        }
    }
}

/// Supported internal 3D render-resolution scale presets (`%` of physical window dimensions).
pub const RENDER_SCALE_PRESETS: [u16; 5] = [50, 67, 75, 85, 100];

/// Snaps any requested 3D render scale percentage to the nearest supported preset.
pub fn sanitize_render_scale(value: u16) -> u16 {
    if value < 59 {
        50
    } else if value < 71 {
        67
    } else if value < 80 {
        75
    } else if value < 93 {
        85
    } else {
        100
    }
}

/// Maximum TaskPool worker threads allocated automatically when `worker_threads == 0`.
/// Keeps light ECS workloads from keeping 8–16 cores awake on iGPU laptops.
pub const AUTO_WORKER_THREAD_CAP: usize = 4;

/// Normalizes persisted GPU adapter preference identifiers (`auto`, `integrated`, `discrete`, or `adapter:<name>`).
pub fn sanitize_gpu_preference(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(name) = trimmed.strip_prefix("adapter:") {
        let clean = name.trim();
        if !clean.is_empty() {
            return format!("adapter:{clean}");
        }
    }
    match trimmed.to_ascii_lowercase().as_str() {
        "integrated" | "low_power" | "igpu" => "integrated".to_string(),
        "discrete" | "dedicated" | "high_performance" | "dgpu" => "discrete".to_string(),
        _ => "auto".to_string(),
    }
}

/// Maps saved GPU preference string to Bevy [`PowerPreference`] and optional exact adapter filter.
pub fn to_wgpu_power_and_name(pref: &str) -> (PowerPreference, Option<String>) {
    let normalized = sanitize_gpu_preference(pref);
    if let Some(name) = normalized.strip_prefix("adapter:") {
        return (PowerPreference::HighPerformance, Some(name.to_string()));
    }
    match normalized.as_str() {
        "integrated" => (PowerPreference::LowPower, None),
        "discrete" => (PowerPreference::HighPerformance, None),
        _ => (PowerPreference::HighPerformance, None),
    }
}

/// Returns detected logical CPU core count on the host (at least `1`).
pub fn detected_logical_cores() -> usize {
    std::thread::available_parallelism()
        .map(std::num::NonZeroUsize::get)
        .unwrap_or(1)
}

/// Resolves effective worker pool threads given multithreading flag and core cap (`0` = auto, capped at 4).
pub fn effective_worker_threads(
    multithreading_enabled: bool,
    worker_threads: u16,
    logical_cores: usize,
) -> usize {
    let max_cores = logical_cores.max(1);
    if !multithreading_enabled {
        1
    } else if worker_threads == 0 {
        max_cores.min(AUTO_WORKER_THREAD_CAP)
    } else {
        usize::from(worker_threads).clamp(1, max_cores)
    }
}

/// Sanitizes ignored setup-parity check keys into unique known identifiers.
pub fn sanitize_ignored_parity_keys(keys: &[String]) -> Vec<String> {
    const KNOWN: [&str; 5] = ["vsync", "fps_cap", "gpu", "msaa", "valorant_fov"];
    let mut out = Vec::new();
    for raw in keys {
        let norm = raw.trim().to_ascii_lowercase();
        if KNOWN.contains(&norm.as_str()) && !out.contains(&norm) {
            out.push(norm);
        }
    }
    out
}

/// Hardware calibration settings controlling background saving, CPU threads, and 3D GPU load.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct PerformanceSettings {
    pub background_fps_cap: bool,
    pub webview_low_memory: bool,
    pub process_telemetry_enabled: bool,
    pub multithreading_enabled: bool,
    pub worker_threads: u16,
    pub gpu_preference: String,
    pub msaa: MsaaPreset,
    pub target_mesh_quality: TargetMeshQuality,
    pub lighting_quality: LightingQuality,
    pub render_scale_percent: u16,
    pub max_frame_latency: u8,
    pub detected_logical_cores: usize,
    pub applied_worker_threads: usize,
    pub applied_max_frame_latency: u8,
    pub applied_gpu_preference: String,
    pub ignored_parity_keys: Vec<String>,
}

impl Default for PerformanceSettings {
    fn default() -> Self {
        let cores = detected_logical_cores();
        let applied_threads = effective_worker_threads(true, 0, cores);
        Self {
            background_fps_cap: true,
            webview_low_memory: false,
            process_telemetry_enabled: true,
            multithreading_enabled: true,
            worker_threads: 0,
            gpu_preference: "auto".to_string(),
            msaa: MsaaPreset::Off,
            target_mesh_quality: TargetMeshQuality::Medium,
            lighting_quality: LightingQuality::Low,
            render_scale_percent: 100,
            max_frame_latency: 2,
            detected_logical_cores: cores,
            applied_worker_threads: applied_threads,
            applied_max_frame_latency: 2,
            applied_gpu_preference: "auto".to_string(),
            ignored_parity_keys: Vec::new(),
        }
    }
}

impl PerformanceSettings {
    pub fn configured_worker_threads(&self) -> usize {
        effective_worker_threads(
            self.multithreading_enabled,
            self.worker_threads,
            self.detected_logical_cores,
        )
    }

    pub fn restart_reasons(&self) -> Vec<&'static str> {
        let mut reasons = Vec::new();
        if self.gpu_preference != self.applied_gpu_preference {
            reasons.push("Graphics Card");
        }
        if self.configured_worker_threads() != self.applied_worker_threads {
            reasons.push("CPU Threads");
        }
        if self.max_frame_latency != self.applied_max_frame_latency {
            reasons.push("Input Delay Balance");
        }
        reasons
    }

    pub fn requires_restart(&self) -> bool {
        !self.restart_reasons().is_empty()
    }
}
