//! Outbound Data Transfer Objects serialized into the WebView UiSnapshot.

use serde::Serialize;

use crate::profiles::models::GameId;
use crate::statistics::metrics::{
    ModePersonalBest, PersonalBestInfo, SessionComparison, TrendPoint,
};
use crate::training::difficulty::{DifficultyPreset, ModeDifficultyParams, TrackingMovementKind};
use crate::training::routines::{RoutineRunReport, TrainingRoutine};
use crate::training::session::TrainingMode;
/// Complete serialized UI snapshot pushed from Rust to JS via `evaluate_script`.
#[derive(Debug, Serialize)]
pub struct UiSnapshot {
    pub screen: &'static str,
    pub reveal_gen: u64,
    pub opened_from_pause: bool,
    pub active_id: String,
    pub active_profile: ActiveProfileDto,
    pub profiles: Vec<ProfileListItemDto>,
    pub games: Vec<GameDefDto>,
    pub selected_id: Option<String>,
    pub draft: Option<DraftDto>,
    pub validation: Option<ValidationDto>,
    pub status: Option<StatusDto>,
    pub exported_profile: Option<ExportedProfileDto>,
    pub exported_crosshair: Option<ExportedProfileDto>,
    pub exported_routine: Option<ExportedProfileDto>,
    pub sync_inputs: bool,
    pub converter: Option<ConverterDto>,
    pub parity_check: ParityCheckDto,
    pub training_setup: TrainingSetupDto,
    pub session: SessionSummaryDto,
    pub routine_active_banner: Option<String>,
    pub routine_report: Option<RoutineRunReport>,
    pub crash_notice: Option<String>,
    pub history: HistoryDto,
    pub settings: SettingsDto,
}

#[derive(Debug, Clone, Serialize)]
pub struct CrosshairProfileItemDto {
    pub id: String,
    pub name: String,
    pub style: &'static str,
    pub style_label: &'static str,
    pub color: String,
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExportedProfileDto {
    pub export_seq: u64,
    pub id: String,
    pub name: String,
    pub filename: String,
    pub json: String,
}

#[derive(Debug, Serialize)]
pub struct OptionLabelDto {
    pub id: &'static str,
    pub label: &'static str,
}

#[derive(Debug, Serialize)]
pub struct StringLabelDto {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Serialize)]
pub struct ResolutionPresetDto {
    pub width: u32,
    pub height: u32,
    pub label: &'static str,
}

#[derive(Debug, Serialize)]
pub struct SettingsDto {
    pub resolution_width: u32,
    pub resolution_height: u32,
    pub resolution_presets: Vec<ResolutionPresetDto>,
    pub fullscreen: bool,
    pub vsync: bool,
    pub fps_cap: &'static str,
    pub fps_caps: Vec<OptionLabelDto>,
    pub fps_display: &'static str,
    pub fps_show_min_max_avg: bool,
    pub fps_show_frame_ms: bool,
    pub fps_show_input_ms: bool,
    pub fps_show_cpu: bool,
    pub fps_show_ram: bool,
    pub fps_show_gpu: bool,
    pub ui_scale_percent: u16,
    pub ui_scale_presets: Vec<u16>,
    pub perf_background_fps_cap: bool,
    pub perf_webview_low_memory: bool,
    pub perf_process_telemetry: bool,
    pub perf_multithreading: bool,
    pub perf_worker_threads: u16,
    pub perf_detected_cores: usize,
    pub perf_applied_threads: usize,
    pub perf_applied_frame_latency: u8,
    pub perf_requires_restart: bool,
    pub perf_restart_reasons: Vec<&'static str>,
    pub perf_gpu_preference: String,
    pub perf_gpu_options: Vec<StringLabelDto>,
    pub perf_msaa: &'static str,
    pub perf_target_mesh_quality: &'static str,
    pub perf_lighting_quality: &'static str,
    pub perf_render_scale_percent: u16,
    pub perf_render_scale_presets: Vec<u16>,
    pub perf_max_frame_latency: u8,
    pub perf_gpu_label: String,
    pub session_require_lmb_start: bool,
    pub session_countdown_on_resume: bool,
    pub audio_master: f32,
    pub audio_hit: f32,
    pub audio_miss: f32,
    pub audio_spawn: f32,
    pub audio_ui_sfx: f32,
    pub audio_muted: bool,
    pub audio_play_spawn_cue: bool,
    pub audio_play_ui_sfx: bool,
    pub hud_visible: bool,
    pub hud_show_session_pill: bool,
    pub hud_clean_mode: bool,
    pub viewmodel_visible: bool,
    pub viewmodel_left_handed: bool,
    pub crosshair_active_id: String,
    pub crosshair_active_name: String,
    pub crosshair_profiles: Vec<CrosshairProfileItemDto>,
    pub crosshair_style: &'static str,
    pub crosshair_styles: Vec<OptionLabelDto>,
    pub crosshair_color: String,
    pub crosshair_length_px: f32,
    pub crosshair_thickness_px: f32,
    pub crosshair_gap_px: f32,
    pub crosshair_dot_size_px: f32,
    pub crosshair_show_center_dot: bool,
    pub crosshair_outline_enabled: bool,
    pub crosshair_outline_thickness_px: f32,
    pub crosshair_opacity: f32,
    pub arena_theme: &'static str,
    pub arena_themes: Vec<OptionLabelDto>,
    pub arena_pattern: &'static str,
    pub arena_patterns: Vec<OptionLabelDto>,
    pub arena_enclosure: &'static str,
    pub arena_enclosures: Vec<OptionLabelDto>,
    pub arena_sky: &'static str,
    pub arena_skies: Vec<OptionLabelDto>,
    pub arena_target_color: &'static str,
    pub arena_target_colors: Vec<OptionLabelDto>,
    pub storage_warnings: Vec<String>,
    pub last_save_error: Option<String>,
    pub data_dir_label: String,
    pub app_version: &'static str,
    pub creator_credit: &'static str,
    pub support_url: &'static str,
    pub diagnostics: Option<DiagnosticsDto>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ParityIssueDto {
    pub severity: &'static str,
    pub title: &'static str,
    pub detail: &'static str,
    pub fix_key: &'static str,
    pub fix_label: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct ParityCheckDto {
    pub optimal: bool,
    pub ignored_count: usize,
    pub summary: String,
    pub issues: Vec<ParityIssueDto>,
}

#[derive(Debug, Serialize)]
pub struct ActiveProfileDto {
    pub id: String,
    pub name: String,
    pub game_id: GameId,
    pub game_name: &'static str,
    pub dpi: u32,
    pub game_sensitivity: f64,
    pub cm_360: f64,
    pub horizontal_fov: f64,
    pub use_direct_cm360: bool,
}

#[derive(Debug, Serialize)]
pub struct ProfileListItemDto {
    pub id: String,
    pub name: String,
    pub game_id: GameId,
    pub game_name: &'static str,
    pub is_active: bool,
}

#[derive(Debug, Serialize)]
pub struct GameDefDto {
    pub id: GameId,
    pub display_name: &'static str,
    pub default_sensitivity: f64,
    pub is_direct_cm360: bool,
    pub slider_max: f64,
}

#[derive(Debug, Serialize)]
pub struct DraftDto {
    pub id: String,
    pub name: String,
    pub game_id: GameId,
    pub dpi: u32,
    pub game_sensitivity: f64,
    pub cm_360: f64,
    pub horizontal_fov: f64,
    pub degrees_per_count: f64,
    pub edpi: f64,
    pub use_direct_cm360: bool,
    pub slider_max: f64,
}

#[derive(Debug, Serialize)]
pub struct ValidationDto {
    pub valid: bool,
    pub warnings: Vec<&'static str>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ConverterEquivDto {
    pub game_id: GameId,
    pub game_name: &'static str,
    pub sensitivity: f64,
    pub is_cubic_pct: bool,
    pub is_target: bool,
}

#[derive(Debug, Serialize)]
pub struct ConverterDto {
    pub tab_active: bool,
    pub src_game: GameId,
    pub dst_game: GameId,
    pub src_sens: f64,
    pub src_dpi: u32,
    pub dst_dpi: u32,
    pub dst_game_name: &'static str,
    pub dst_sens: f64,
    pub dst_is_cubic_pct: bool,
    pub cm_360: f64,
    pub in_360: f64,
    pub edpi: f64,
    pub dpc: f64,
    pub counts_360: f64,
    pub src_scale_tag: String,
    pub pace_label: &'static str,
    pub note: &'static str,
    pub warning: Option<String>,
    pub equivalents: Vec<ConverterEquivDto>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StatusDto {
    pub text: String,
    pub is_error: bool,
}

#[derive(Debug, Serialize)]
pub struct ModeInfoDto {
    pub id: TrainingMode,
    pub display_name: &'static str,
    pub category: &'static str,
    pub short_desc: &'static str,
    pub plain_guide: &'static str,
    pub easy_params: ModeDifficultyParams,
    pub medium_params: ModeDifficultyParams,
    pub hard_params: ModeDifficultyParams,
}

#[derive(Debug, Serialize)]
pub struct TrainingSetupDto {
    pub routines_tab: bool,
    pub mode: TrainingMode,
    pub mode_name: &'static str,
    pub difficulty: DifficultyPreset,
    pub difficulty_label: &'static str,
    pub duration_secs: f32,
    pub target_size_scale: f32,
    pub valorant_bot_head_scale: bool,
    pub custom_params: ModeDifficultyParams,
    pub effective_params: ModeDifficultyParams,
    pub modes: Vec<ModeInfoDto>,
    pub patterns: Vec<PatternOptionDto>,
    pub active_routine_id: String,
    pub routines: Vec<TrainingRoutine>,
}

#[derive(Debug, Serialize)]
pub struct PatternOptionDto {
    pub id: TrackingMovementKind,
    pub label: &'static str,
}

#[derive(Debug, Serialize)]
pub struct SessionSummaryDto {
    pub mode: TrainingMode,
    pub mode_name: &'static str,
    pub difficulty_label: &'static str,
    pub profile_name: String,
    pub duration_secs: f32,
    pub remaining_secs: f32,
    pub elapsed_secs: f32,
    pub hits: u32,
    pub misses: u32,
    pub expired_count: u32,
    pub accuracy_pct: f64,
    pub score: i64,
    pub targets_per_sec: f64,
    pub targets_per_min: f64,
    pub avg_reaction_ms: Option<f64>,
    pub best_reaction_ms: Option<f64>,
    pub avg_flick_angle_deg: f64,
    pub overshoot_count: u32,
    pub undershoot_count: u32,
    pub overshoot_pct: f64,
    pub undershoot_pct: f64,
    pub time_on_target_pct: f64,
    pub avg_angular_error_deg: f64,
    pub tracking_stability_pct: f64,
    pub avg_switch_time_ms: Option<f64>,
    pub transition_efficiency_pct: f64,
    pub comparison: Option<SessionComparison>,
    pub personal_best: Option<PersonalBestInfo>,
    pub mode_trend: Vec<TrendPoint>,
    pub save_error: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct DiagnosticsDto {
    pub fps: f64,
    pub min_fps: f64,
    pub max_fps: f64,
    pub avg_fps: f64,
    pub frame_ms: f64,
    pub input_latency_ms: f64,
    pub ram_mb: f64,
    pub cpu_percent: f32,
    pub gpu_label: String,
    pub display_mode: &'static str,
    pub fps_history: Vec<u16>,
}

#[derive(Debug, Serialize)]
pub struct HistoryRowDto {
    pub session_id: String,
    pub mode: TrainingMode,
    pub mode_name: &'static str,
    pub difficulty_label: &'static str,
    pub profile_name: String,
    pub timestamp_label: String,
    pub duration_secs: f32,
    pub score: i64,
    pub accuracy_pct: f64,
    pub avg_reaction_ms: Option<f64>,
    pub targets_per_sec: f64,
    pub is_pb: bool,
}

#[derive(Debug, Serialize)]
pub struct HistoryDto {
    pub filter_mode: Option<TrainingMode>,
    pub filter_profile_id: Option<String>,
    pub total_sessions: usize,
    pub personal_bests: Vec<ModePersonalBest>,
    pub trend: Vec<TrendPoint>,
    pub sessions: Vec<HistoryRowDto>,
    pub diagnostics: DiagnosticsDto,
}
