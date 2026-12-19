//! Inbound IPC commands and settings patch payloads sent by the WebView UI.

use serde::Deserialize;

use crate::audio::UiSfxKind;
use crate::profiles::models::GameId;
use crate::training::difficulty::{DifficultyPreset, ModeDifficultyParams};
use crate::training::routines::TrainingRoutine;
use crate::training::session::TrainingMode;
/// Commands sent from the embedded WebView UI via `window.ipc.postMessage(...)`.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum IpcCommand {
    Ready,
    UiFrameReady {
        #[serde(rename = "gen", default)]
        reveal_gen: u64,
    },
    StartArena,
    OpenProfiles,
    OpenTrainingSetup,
    OpenHistory,
    OpenSettings,
    BackToMenu,
    BackFromScreen,
    Resume,
    RestartSession,
    RetrySession,
    Quit,
    SetHistoryFilters {
        mode: Option<TrainingMode>,
        profile_id: Option<String>,
    },
    SetTrainingSetup {
        mode: TrainingMode,
        difficulty: DifficultyPreset,
        duration_secs: f32,
        target_size_scale: f32,
        custom_params: Option<ModeDifficultyParams>,
        #[serde(default)]
        valorant_bot_head_scale: Option<bool>,
    },
    ImportLocalValorantConfig,
    SelectProfile {
        id: String,
    },
    CreateProfile,
    DuplicateProfile {
        id: String,
    },
    DeleteProfile {
        id: String,
    },
    UpdateProfileDraft {
        id: String,
        name: String,
        game_id: GameId,
        game_sensitivity: f64,
        cm_360: f64,
        #[serde(default)]
        dpi: Option<u32>,
        #[serde(default)]
        horizontal_fov: Option<f64>,
        #[serde(default)]
        use_direct_cm360: Option<bool>,
    },
    ApplyProfile {
        id: String,
        name: String,
        game_id: GameId,
        game_sensitivity: f64,
        cm_360: f64,
        #[serde(default)]
        dpi: Option<u32>,
        #[serde(default)]
        horizontal_fov: Option<f64>,
        #[serde(default)]
        use_direct_cm360: Option<bool>,
    },
    ApplyAndContinueProfile {
        id: String,
        name: String,
        game_id: GameId,
        game_sensitivity: f64,
        cm_360: f64,
        #[serde(default)]
        dpi: Option<u32>,
        #[serde(default)]
        horizontal_fov: Option<f64>,
        #[serde(default)]
        use_direct_cm360: Option<bool>,
    },
    ExportProfileJson {
        id: String,
    },
    ImportProfileJson {
        json: String,
    },
    SetProfilesTab {
        converter: bool,
    },
    UpdateConverter {
        src_game: GameId,
        dst_game: GameId,
        src_sens: Option<f64>,
        src_dpi: u32,
        dst_dpi: u32,
    },
    SwapConverterGames,
    ApplyConverterProfile {
        create_new: bool,
    },
    SelectCrosshairProfile {
        id: String,
    },
    CreateCrosshairProfile,
    DuplicateCrosshairProfile {
        id: String,
    },
    RenameCrosshairProfile {
        id: String,
        name: String,
    },
    DeleteCrosshairProfile {
        id: String,
    },
    ExportCrosshairProfileJson {
        id: String,
    },
    ImportCrosshairProfileJson {
        json: String,
    },
    SetTrainingSetupTab {
        routines: bool,
    },
    SelectRoutine {
        id: String,
    },
    CreateRoutine,
    DuplicateRoutine {
        id: String,
    },
    DeleteRoutine {
        id: String,
    },
    SaveRoutine {
        routine: TrainingRoutine,
    },
    StartRoutine {
        id: Option<String>,
    },
    ExportRoutineJson {
        id: String,
    },
    ImportRoutineJson {
        json: String,
    },
    CopyToClipboard {
        text: String,
    },
    OpenLogsFolder,
    CopySystemInfo,
    OpenSupportLink,
    DismissCrashNotice,
    PlayUiSfx {
        kind: UiSfxKind,
    },
    FixParityIssue {
        key: String,
    },
    DismissParityIssue {
        key: String,
    },
    UpdateSettings(Box<SettingsPatchDto>),
    ResetSettingsDefaults,
    RestartApp,
    CycleFpsMode,
    ToggleFullscreen,
    WebviewFocus {
        focused: bool,
    },
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct SettingsPatchDto {
    pub resolution_width: Option<u32>,
    pub resolution_height: Option<u32>,
    pub fullscreen: Option<bool>,
    pub vsync: Option<bool>,
    pub fps_cap: Option<String>,
    pub fps_display: Option<String>,
    pub fps_show_min_max_avg: Option<bool>,
    pub fps_show_frame_ms: Option<bool>,
    pub fps_show_input_ms: Option<bool>,
    pub fps_show_cpu: Option<bool>,
    pub fps_show_ram: Option<bool>,
    pub fps_show_gpu: Option<bool>,
    pub ui_scale_percent: Option<u16>,
    pub perf_background_fps_cap: Option<bool>,
    pub perf_webview_low_memory: Option<bool>,
    pub perf_process_telemetry: Option<bool>,
    pub perf_multithreading: Option<bool>,
    pub perf_worker_threads: Option<u16>,
    pub perf_gpu_preference: Option<String>,
    pub perf_msaa: Option<String>,
    pub perf_target_mesh_quality: Option<String>,
    pub perf_lighting_quality: Option<String>,
    pub perf_render_scale_percent: Option<u16>,
    pub perf_max_frame_latency: Option<u8>,
    pub session_require_lmb_start: Option<bool>,
    pub session_countdown_on_resume: Option<bool>,
    pub audio_master: Option<f32>,
    pub audio_hit: Option<f32>,
    pub audio_miss: Option<f32>,
    pub audio_spawn: Option<f32>,
    pub audio_ui_sfx: Option<f32>,
    pub audio_muted: Option<bool>,
    pub audio_play_spawn_cue: Option<bool>,
    pub audio_play_ui_sfx: Option<bool>,
    pub hud_visible: Option<bool>,
    pub hud_show_session_pill: Option<bool>,
    pub hud_clean_mode: Option<bool>,
    pub viewmodel_visible: Option<bool>,
    pub viewmodel_left_handed: Option<bool>,
    pub crosshair_style: Option<String>,
    pub crosshair_color: Option<String>,
    pub crosshair_length_px: Option<f32>,
    pub crosshair_thickness_px: Option<f32>,
    pub crosshair_gap_px: Option<f32>,
    pub crosshair_dot_size_px: Option<f32>,
    pub crosshair_show_center_dot: Option<bool>,
    pub crosshair_outline_enabled: Option<bool>,
    pub crosshair_outline_thickness_px: Option<f32>,
    pub crosshair_opacity: Option<f32>,
    pub arena_theme: Option<String>,
    pub arena_pattern: Option<String>,
    pub arena_enclosure: Option<String>,
    pub arena_sky: Option<String>,
    pub arena_target_color: Option<String>,
}
