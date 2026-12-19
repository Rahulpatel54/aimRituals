use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::statistics::history::SavedSessionRecord;
use crate::training::difficulty::{DifficultyPreset, ModeDifficultyParams, preset_params};
use crate::training::session::{SessionConfig, SessionData, TrainingMode};

/// Schema version embedded in `%APPDATA%/AimRituals/routines/*.json`.
pub const ROUTINE_SCHEMA_VERSION: u32 = 1;

const MAX_ROUTINE_STEPS: usize = 20;

#[derive(Debug, Error)]
pub enum RoutineError {
    #[error("routine with id '{0}' was not found")]
    NotFound(String),
    #[error("routine with id '{0}' already exists")]
    DuplicateId(String),
    #[error("cannot delete the last remaining routine")]
    CannotDeleteLast,
    #[error("routine must contain at least one training step")]
    EmptySteps,
    #[error("invalid routine JSON: {0}")]
    InvalidJson(String),
    #[error("unsupported routine format version: {0} (expected {ROUTINE_SCHEMA_VERSION})")]
    UnsupportedVersion(u32),
    #[error("routine storage error: {0}")]
    Io(String),
}

fn default_step_duration() -> f32 {
    45.0
}

fn default_target_size_scale() -> f32 {
    1.0
}

/// One ordered exercise step inside a [`TrainingRoutine`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RoutineStep {
    pub mode: TrainingMode,
    pub difficulty: DifficultyPreset,
    #[serde(default = "default_step_duration")]
    pub duration_secs: f32,
    #[serde(default = "default_target_size_scale")]
    pub target_size_scale: f32,
    #[serde(default)]
    pub valorant_bot_head_scale: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_params: Option<ModeDifficultyParams>,
}

impl Default for RoutineStep {
    fn default() -> Self {
        Self {
            mode: TrainingMode::StaticClicking,
            difficulty: DifficultyPreset::Medium,
            duration_secs: 45.0,
            target_size_scale: 1.0,
            valorant_bot_head_scale: false,
            custom_params: None,
        }
    }
}

impl RoutineStep {
    pub const fn preset(
        mode: TrainingMode,
        difficulty: DifficultyPreset,
        duration_secs: f32,
    ) -> Self {
        Self {
            mode,
            difficulty,
            duration_secs,
            target_size_scale: 1.0,
            valorant_bot_head_scale: false,
            custom_params: None,
        }
    }

    /// Clamps step duration, size scale, and optional custom parameters into valid bounds.
    pub fn sanitized(mut self) -> Self {
        self.duration_secs = if self.duration_secs.is_finite() {
            self.duration_secs.clamp(5.0, 600.0)
        } else {
            default_step_duration()
        };
        self.target_size_scale = if self.target_size_scale.is_finite() {
            self.target_size_scale.clamp(0.35, 1.50)
        } else {
            default_target_size_scale()
        };
        self.custom_params = self.custom_params.map(|p| p.sanitized(self.mode));
        self
    }

    /// Loads this step's mode, difficulty, duration, size scale, and params into [`SessionConfig`].
    pub fn apply_to_session_config(&self, cfg: &mut SessionConfig) {
        let clean = self.clone().sanitized();
        let tier = if clean.difficulty == DifficultyPreset::Custom {
            DifficultyPreset::Medium
        } else {
            clean.difficulty
        };
        cfg.mode = clean.mode;
        cfg.difficulty = clean.difficulty;
        cfg.duration_secs = clean.duration_secs;
        cfg.target_size_scale = clean.target_size_scale;
        cfg.valorant_bot_head_scale = clean.valorant_bot_head_scale;
        cfg.custom_params = clean
            .custom_params
            .unwrap_or_else(|| preset_params(clean.mode, tier));
    }
}

/// Persisted shareable multi-step aim training routine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrainingRoutine {
    pub id: String,
    pub name: String,
    pub description: String,
    pub steps: Vec<RoutineStep>,
}

impl Default for TrainingRoutine {
    fn default() -> Self {
        Self {
            id: "custom-routine".to_string(),
            name: "Custom Routine".to_string(),
            description: "Custom multi-step aim training sequence.".to_string(),
            steps: vec![RoutineStep::default()],
        }
    }
}

impl TrainingRoutine {
    /// Normalizes text fields and sanitizes up to [`MAX_ROUTINE_STEPS`] steps cleanly.
    pub fn sanitized(mut self) -> Self {
        let trimmed_name = self.name.trim();
        self.name = if trimmed_name.is_empty() {
            "Custom Routine".to_string()
        } else {
            trimmed_name.chars().take(48).collect()
        };
        self.description = self.description.trim().chars().take(180).collect();
        self.steps = self
            .steps
            .into_iter()
            .take(MAX_ROUTINE_STEPS)
            .map(RoutineStep::sanitized)
            .collect();
        if self.steps.is_empty() {
            self.steps.push(RoutineStep::default());
        }
        self
    }

    /// Returns total scheduled training duration across all steps in seconds.
    pub fn total_duration_secs(&self) -> f32 {
        self.steps.iter().map(|s| s.duration_secs).sum()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedRoutineFile {
    pub version: u32,
    pub routine: TrainingRoutine,
}

#[derive(Serialize)]
struct SavedRoutineFileRef<'a> {
    version: u32,
    routine: &'a TrainingRoutine,
}

/// Resolves `%APPDATA%/AimRituals/routines` (falling back to `./routines`).
pub fn resolve_routines_dir() -> PathBuf {
    crate::resolve_app_data_dir().join("routines")
}

/// Returns the 5 curated routines bundled with AimRituals MVP.
pub fn default_bundled_routines() -> Vec<TrainingRoutine> {
    vec![
        TrainingRoutine {
            id: "routine-warmup".to_string(),
            name: "Warm-Up".to_string(),
            description: "30s Static Clicking -> 30s Flick -> 30s Tracking daily primer."
                .to_string(),
            steps: vec![
                RoutineStep::preset(TrainingMode::StaticClicking, DifficultyPreset::Medium, 30.0),
                RoutineStep::preset(TrainingMode::Flick, DifficultyPreset::Medium, 30.0),
                RoutineStep::preset(TrainingMode::Tracking, DifficultyPreset::Medium, 30.0),
            ],
        },
        TrainingRoutine {
            id: "routine-click-accuracy".to_string(),
            name: "Click Accuracy".to_string(),
            description: "60s Static Easy fundamentals followed by 60s Static Hard precision."
                .to_string(),
            steps: vec![
                RoutineStep::preset(TrainingMode::StaticClicking, DifficultyPreset::Easy, 60.0),
                RoutineStep::preset(TrainingMode::StaticClicking, DifficultyPreset::Hard, 60.0),
            ],
        },
        TrainingRoutine {
            id: "routine-speed-training".to_string(),
            name: "Speed Training".to_string(),
            description: "45s Flick snaps paired with 45s rapid Target Switching.".to_string(),
            steps: vec![
                RoutineStep::preset(TrainingMode::Flick, DifficultyPreset::Medium, 45.0),
                RoutineStep::preset(
                    TrainingMode::TargetSwitching,
                    DifficultyPreset::Medium,
                    45.0,
                ),
            ],
        },
        TrainingRoutine {
            id: "routine-tracking-focus".to_string(),
            name: "Tracking Focus".to_string(),
            description: "60s smooth Easy Tracking ramping into 60s fast Hard Tracking."
                .to_string(),
            steps: vec![
                RoutineStep::preset(TrainingMode::Tracking, DifficultyPreset::Easy, 60.0),
                RoutineStep::preset(TrainingMode::Tracking, DifficultyPreset::Hard, 60.0),
            ],
        },
        TrainingRoutine {
            id: "routine-full-workout".to_string(),
            name: "Full Workout".to_string(),
            description:
                "4x45s full-spectrum workout covering Static, Flick, Tracking, and Switching."
                    .to_string(),
            steps: vec![
                RoutineStep::preset(TrainingMode::StaticClicking, DifficultyPreset::Medium, 45.0),
                RoutineStep::preset(TrainingMode::Flick, DifficultyPreset::Medium, 45.0),
                RoutineStep::preset(TrainingMode::Tracking, DifficultyPreset::Medium, 45.0),
                RoutineStep::preset(
                    TrainingMode::TargetSwitching,
                    DifficultyPreset::Medium,
                    45.0,
                ),
            ],
        },
    ]
}

#[inline]
fn sanitize_filename_slug(raw: &str) -> String {
    crate::sanitize_filename_slug(raw, "routine")
}

#[inline]
fn slugify_id(raw: &str) -> String {
    crate::slugify_id(raw, "imported-routine")
}

fn routine_paths(dir: &Path, id: &str) -> (PathBuf, PathBuf) {
    let slug = sanitize_filename_slug(id);
    (
        dir.join(format!("{slug}.json")),
        dir.join(format!("{slug}.json.tmp")),
    )
}

fn serialize_routine_json(routine: &TrainingRoutine) -> Result<String, RoutineError> {
    let wrapped = SavedRoutineFileRef {
        version: ROUTINE_SCHEMA_VERSION,
        routine,
    };
    serde_json::to_string_pretty(&wrapped).map_err(|e| RoutineError::InvalidJson(e.to_string()))
}

fn write_routine_atomic(
    final_path: &Path,
    tmp_path: &Path,
    routine: &TrainingRoutine,
) -> Result<(), RoutineError> {
    let body = serialize_routine_json(routine)?;
    crate::atomic_write_bytes(final_path, tmp_path, body.as_bytes())
        .map_err(|e| RoutineError::Io(e.to_string()))
}

fn remove_routine_file_if_exists(path: &Path) -> Result<(), RoutineError> {
    if path.exists() {
        fs::remove_file(path).map_err(|e| RoutineError::Io(e.to_string()))?;
    }
    Ok(())
}

#[derive(Deserialize)]
struct RoutineWire {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: String,
    steps: Vec<RoutineStep>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RoutineJsonPayload {
    Wrapped(SavedRoutineFile),
    Bare(RoutineWire),
}

fn parse_routine_json_payload(raw: &str) -> Result<TrainingRoutine, RoutineError> {
    let parsed = match serde_json::from_str::<RoutineJsonPayload>(raw)
        .map_err(|e| RoutineError::InvalidJson(e.to_string()))?
    {
        RoutineJsonPayload::Wrapped(wrapped) => {
            if wrapped.version != ROUTINE_SCHEMA_VERSION {
                return Err(RoutineError::UnsupportedVersion(wrapped.version));
            }
            wrapped.routine
        }
        RoutineJsonPayload::Bare(wire) => TrainingRoutine {
            id: wire.id,
            name: wire.name,
            description: wire.description,
            steps: wire.steps,
        },
    };

    if parsed.steps.is_empty() {
        return Err(RoutineError::EmptySteps);
    }
    Ok(parsed.sanitized())
}

/// Manages bundled & user-created training routines under `%APPDATA%/AimRituals/routines/*.json`.
#[derive(Resource, Debug, Clone)]
pub struct RoutineManager {
    routines: Vec<TrainingRoutine>,
    active_id: String,
    routines_dir: Option<PathBuf>,
    file_paths: HashMap<String, PathBuf>,
    loaded_from_disk: bool,
    startup_warnings: Vec<String>,
    io_worker: Option<crate::BackgroundIoWorker>,
}

impl Default for RoutineManager {
    fn default() -> Self {
        let bundled = default_bundled_routines();
        let active_id = bundled[0].id.clone();
        Self {
            routines: bundled,
            active_id,
            routines_dir: None,
            file_paths: HashMap::new(),
            loaded_from_disk: false,
            startup_warnings: Vec::new(),
            io_worker: None,
        }
    }
}

impl RoutineManager {
    /// Loads routines from `%APPDATA%/AimRituals/routines/*.json`, seeding curated defaults if empty.
    pub fn load_default() -> Self {
        Self::from_dir(resolve_routines_dir())
    }

    /// Loads routines from a specific folder (cleanly isolated for unit tests).
    pub fn from_dir(dir: PathBuf) -> Self {
        let mut warnings = Vec::new();
        let mut loaded = Vec::new();
        let mut seen_ids = HashSet::new();
        let mut file_paths = HashMap::new();

        match fs::create_dir_all(&dir) {
            Ok(()) => match fs::read_dir(&dir) {
                Ok(entries) => {
                    let mut paths: Vec<PathBuf> = entries
                        .filter_map(Result::ok)
                        .map(|e| e.path())
                        .filter(|p| p.extension().and_then(|ext| ext.to_str()) == Some("json"))
                        .collect();
                    paths.sort();

                    for path in paths {
                        match fs::read_to_string(&path) {
                            Ok(raw) => match parse_routine_json_payload(&raw) {
                                Ok(routine)
                                    if !routine.id.trim().is_empty()
                                        && seen_ids.insert(routine.id.clone()) =>
                                {
                                    file_paths.insert(routine.id.clone(), path);
                                    loaded.push(routine);
                                }
                                Ok(_) => {
                                    let msg = format!(
                                        "Skipped invalid or duplicate routine {}",
                                        path.display()
                                    );
                                    tracing::warn!("{msg}");
                                    warnings.push(msg);
                                }
                                Err(err) => {
                                    let msg = format!(
                                        "Skipped corrupt routine file {}: {err}",
                                        path.display()
                                    );
                                    tracing::warn!("{msg}");
                                    warnings.push(msg);
                                }
                            },
                            Err(err) => {
                                let msg =
                                    format!("Failed reading routine {}: {err}", path.display());
                                tracing::warn!("{msg}");
                                warnings.push(msg);
                            }
                        }
                    }
                }
                Err(err) => {
                    let msg = format!("Failed listing routines in {}: {err}", dir.display());
                    tracing::warn!("{msg}");
                    warnings.push(msg);
                }
            },
            Err(err) => {
                let msg = format!(
                    "Unable to initialize routines folder {}: {err}",
                    dir.display()
                );
                tracing::warn!("{msg}");
                warnings.push(msg);
            }
        }

        if loaded.is_empty() {
            loaded = default_bundled_routines();
            for routine in &loaded {
                let (saved_path, tmp_path) = routine_paths(&dir, &routine.id);
                match write_routine_atomic(&saved_path, &tmp_path, routine) {
                    Ok(()) => {
                        file_paths.insert(routine.id.clone(), saved_path);
                    }
                    Err(err) => {
                        warnings.push(err.to_string());
                        break;
                    }
                }
            }
        } else {
            const BUNDLED_ORDER: [&str; 5] = [
                "routine-warmup",
                "routine-click-accuracy",
                "routine-speed-training",
                "routine-tracking-focus",
                "routine-full-workout",
            ];
            loaded.sort_by(|a, b| {
                let ai = BUNDLED_ORDER
                    .iter()
                    .position(|&id| id == a.id)
                    .unwrap_or(usize::MAX);
                let bi = BUNDLED_ORDER
                    .iter()
                    .position(|&id| id == b.id)
                    .unwrap_or(usize::MAX);
                ai.cmp(&bi).then_with(|| a.name.cmp(&b.name))
            });
        }

        let active_id = loaded[0].id.clone();
        tracing::info!(
            dir = %dir.display(),
            count = loaded.len(),
            "Initialized routine manager"
        );
        Self {
            routines: loaded,
            active_id,
            routines_dir: Some(dir),
            file_paths,
            loaded_from_disk: true,
            startup_warnings: warnings,
            io_worker: None,
        }
    }

    pub fn was_loaded_from_disk(&self) -> bool {
        self.loaded_from_disk
    }

    pub fn list(&self) -> &[TrainingRoutine] {
        &self.routines
    }

    pub fn startup_warnings(&self) -> &[String] {
        &self.startup_warnings
    }

    pub fn active_id(&self) -> &str {
        &self.active_id
    }

    pub fn active_routine(&self) -> Option<&TrainingRoutine> {
        self.routines
            .iter()
            .find(|r| r.id == self.active_id)
            .or_else(|| self.routines.first())
    }

    pub fn select_active(&mut self, id: &str) -> Result<TrainingRoutine, RoutineError> {
        let Some(found) = self.routines.iter().find(|r| r.id == id).cloned() else {
            return Err(RoutineError::NotFound(id.to_string()));
        };
        self.active_id = found.id.clone();
        Ok(found)
    }

    pub fn attach_io_worker(&mut self, worker: crate::BackgroundIoWorker) {
        self.io_worker = Some(worker);
    }

    fn has_id_or_slug_collision(&self, id: &str) -> bool {
        let slug = sanitize_filename_slug(id);
        self.routines.iter().any(|r| {
            r.id.eq_ignore_ascii_case(id)
                || sanitize_filename_slug(&r.id).eq_ignore_ascii_case(&slug)
        })
    }

    fn persist_routine(&mut self, routine: &TrainingRoutine) -> Result<(), RoutineError> {
        if let Some(dir) = &self.routines_dir {
            let (final_path, tmp_path) = routine_paths(dir, &routine.id);
            let prev_path = self.file_paths.get(&routine.id).cloned();
            if let Some(ref worker) = self.io_worker {
                let snapshot = routine.clone();
                let write_final = final_path.clone();
                let stale = prev_path.filter(|p| p != &final_path);
                worker.enqueue_keyed(format!("routine:{}", routine.id), move || {
                    write_routine_atomic(&write_final, &tmp_path, &snapshot)
                        .map_err(|e| format!("Failed saving {}: {e}", write_final.display()))?;
                    if let Some(old_path) = stale {
                        remove_routine_file_if_exists(&old_path)
                            .map_err(|e| format!("Failed removing {}: {e}", old_path.display()))?;
                    }
                    Ok(())
                });
                self.file_paths.insert(routine.id.clone(), final_path);
            } else {
                write_routine_atomic(&final_path, &tmp_path, routine)?;
                if let Some(old_path) = prev_path
                    && old_path != final_path
                {
                    let _ = remove_routine_file_if_exists(&old_path);
                }
                self.file_paths.insert(routine.id.clone(), final_path);
            }
        }
        Ok(())
    }

    fn next_unique_id(&self, base_raw: &str) -> String {
        let base = slugify_id(base_raw);
        let mut candidate = base.clone();
        let mut suffix = 2usize;
        while self.has_id_or_slug_collision(&candidate) {
            candidate = format!("{base}-{suffix}");
            suffix += 1;
        }
        candidate
    }

    pub fn create(
        &mut self,
        mut routine: TrainingRoutine,
    ) -> Result<TrainingRoutine, RoutineError> {
        if routine.steps.is_empty() {
            return Err(RoutineError::EmptySteps);
        }
        if routine.id.trim().is_empty() {
            routine.id = self.next_unique_id(&routine.name);
        }
        if self.has_id_or_slug_collision(&routine.id) {
            return Err(RoutineError::DuplicateId(routine.id));
        }
        let clean = routine.sanitized();
        self.persist_routine(&clean)?;
        self.active_id = clean.id.clone();
        self.routines.push(clean.clone());
        Ok(clean)
    }

    pub fn update(&mut self, routine: TrainingRoutine) -> Result<TrainingRoutine, RoutineError> {
        if routine.steps.is_empty() {
            return Err(RoutineError::EmptySteps);
        }
        let Some(idx) = self.routines.iter().position(|r| r.id == routine.id) else {
            return Err(RoutineError::NotFound(routine.id));
        };
        let clean = routine.sanitized();
        self.persist_routine(&clean)?;
        self.routines[idx] = clean.clone();
        Ok(clean)
    }

    pub fn duplicate(&mut self, id: &str) -> Result<TrainingRoutine, RoutineError> {
        let source = self
            .routines
            .iter()
            .find(|r| r.id == id)
            .ok_or_else(|| RoutineError::NotFound(id.to_string()))?
            .clone();
        let mut copy = source;
        copy.id = self.next_unique_id(&format!("{}-copy", copy.id));
        copy.name = format!("{} (Copy)", copy.name).chars().take(48).collect();
        let clean = copy.sanitized();
        self.persist_routine(&clean)?;
        self.active_id = clean.id.clone();
        self.routines.push(clean.clone());
        Ok(clean)
    }

    pub fn delete(&mut self, id: &str) -> Result<TrainingRoutine, RoutineError> {
        if self.routines.len() <= 1 {
            return Err(RoutineError::CannotDeleteLast);
        }
        let idx = self
            .routines
            .iter()
            .position(|r| r.id == id)
            .ok_or_else(|| RoutineError::NotFound(id.to_string()))?;
        if let Some(dir) = &self.routines_dir {
            let (fallback, _) = routine_paths(dir, id);
            let path = self.file_paths.get(id).cloned().unwrap_or(fallback);
            if let Some(ref worker) = self.io_worker {
                worker.enqueue_keyed(format!("routine:{id}"), move || {
                    remove_routine_file_if_exists(&path)
                        .map_err(|e| format!("Failed removing {}: {e}", path.display()))
                });
            } else {
                remove_routine_file_if_exists(&path)?;
            }
        }
        self.file_paths.remove(id);
        self.routines.remove(idx);
        if self.active_id == id {
            self.active_id = self.routines[0].id.clone();
        }
        self.active_routine()
            .cloned()
            .ok_or(RoutineError::EmptySteps)
    }

    /// Exports one routine as versioned pretty-printed JSON.
    pub fn export_routine_json(&self, id: &str) -> Result<String, RoutineError> {
        let routine = self
            .routines
            .iter()
            .find(|r| r.id == id)
            .ok_or_else(|| RoutineError::NotFound(id.to_string()))?;
        serialize_routine_json(routine)
    }

    /// Imports a routine from JSON (`SavedRoutineFile` or bare `TrainingRoutine`), deduplicating IDs.
    pub fn import_routine_json(&mut self, raw_json: &str) -> Result<TrainingRoutine, RoutineError> {
        let mut routine = parse_routine_json_payload(raw_json)?;
        let base_hint = if routine.id.trim().is_empty() {
            routine.name.clone()
        } else {
            routine.id.clone()
        };
        routine.id = self.next_unique_id(&base_hint);
        self.persist_routine(&routine)?;
        self.active_id = routine.id.clone();
        self.routines.push(routine.clone());
        Ok(routine)
    }
}

/// Completed per-step metrics stored while executing a multi-step routine.
#[derive(Debug, Clone, Serialize)]
pub struct RoutineStepResult {
    pub step_index: usize,
    pub mode: TrainingMode,
    pub mode_name: &'static str,
    pub difficulty: DifficultyPreset,
    pub difficulty_label: &'static str,
    pub duration_secs: f32,
    pub elapsed_secs: f32,
    pub hits: u32,
    pub misses: u32,
    pub score: i64,
    pub accuracy_pct: f64,
    pub avg_reaction_ms: Option<f64>,
    pub best_reaction_ms: Option<f64>,
    pub avg_angular_error_deg: f64,
    pub targets_per_sec: f64,
    pub session_id: String,
}

/// Combined summary produced after all steps of a routine finish cleanly.
#[derive(Debug, Clone, Serialize)]
pub struct RoutineRunReport {
    pub routine_id: String,
    pub routine_name: String,
    pub profile_id: String,
    pub profile_name: String,
    pub step_count: usize,
    pub total_duration_secs: f32,
    pub total_score: i64,
    pub total_hits: u32,
    pub total_misses: u32,
    pub overall_accuracy_pct: f64,
    pub avg_reaction_ms: Option<f64>,
    pub best_reaction_ms: Option<f64>,
    pub steps: Vec<RoutineStepResult>,
}

/// Result of finishing one step inside [`RoutineRunState`].
#[derive(Debug, Clone)]
pub enum RoutineAdvanceOutcome {
    Inactive,
    NextStep(RoutineStep),
    Completed(RoutineRunReport),
}

/// Active multi-step routine execution state and latest aggregate report.
#[derive(Resource, Debug, Default, Clone)]
pub struct RoutineRunState {
    pub active: bool,
    pub routine_id: String,
    pub routine_name: String,
    pub steps: Vec<RoutineStep>,
    pub current_step_index: usize,
    pub step_results: Vec<RoutineStepResult>,
    pub profile_id: String,
    pub profile_name: String,
    pub last_report: Option<RoutineRunReport>,
    pub saved_single_config: Option<SessionConfig>,
}

impl RoutineRunState {
    /// Clears both any active sequence and the stored routine results summary (used for Single Mode).
    pub fn clear_all(&mut self) {
        *self = Self::default();
    }

    /// Restores the user's pre-routine single-mode [`SessionConfig`] if one was snapshotted, then clears routine state.
    pub fn clear_and_restore(&mut self, cfg: &mut SessionConfig) {
        self.restore_single_config(cfg);
        *self = Self::default();
    }

    /// Cancels an active routine run without wiping history on disk.
    pub fn cancel_active(&mut self) {
        self.active = false;
        self.steps.clear();
        self.step_results.clear();
        self.current_step_index = 0;
    }

    /// Cancels an active routine run and restores the user's pre-routine single-mode [`SessionConfig`].
    pub fn cancel_with_restore(&mut self, cfg: &mut SessionConfig) {
        self.cancel_active();
        self.restore_single_config(cfg);
    }

    /// Restores the snapshotted pre-routine [`SessionConfig`] cleanly when returning to idle/results/single mode.
    pub fn restore_single_config(&mut self, cfg: &mut SessionConfig) {
        if let Some(saved) = self.saved_single_config.take() {
            *cfg = saved;
        }
    }

    /// Initializes and begins executing `routine` at Step 0 cleanly.
    pub fn start_routine(
        &mut self,
        routine: &TrainingRoutine,
        session_cfg: &mut SessionConfig,
        profile_id: &str,
        profile_name: &str,
    ) -> bool {
        let clean = routine.clone().sanitized();
        let Some(first) = clean.steps.first().cloned() else {
            return false;
        };
        if self.saved_single_config.is_none() {
            self.saved_single_config = Some(session_cfg.clone());
        }
        first.apply_to_session_config(session_cfg);
        self.active = true;
        self.routine_id = clean.id;
        self.routine_name = clean.name;
        self.steps = clean.steps;
        self.current_step_index = 0;
        self.step_results.clear();
        self.profile_id = profile_id.to_string();
        self.profile_name = profile_name.to_string();
        self.last_report = None;
        true
    }

    /// Human-readable banner for the active step (`Step 2/3 · Flick Training`), if active.
    pub fn active_step_banner(&self) -> Option<String> {
        if !self.active || self.steps.is_empty() {
            return None;
        }
        let step_num = self.current_step_index + 1;
        let total = self.steps.len();
        let step = self.steps.get(self.current_step_index)?;
        Some(format!(
            "Step {step_num}/{total} - {} ({})",
            step.mode.display_name(),
            step.difficulty.label()
        ))
    }

    /// Records completion of the current step, either returning the next step or finalizing [`RoutineRunReport`].
    pub fn advance_on_step_completed(
        &mut self,
        session: &SessionData,
        saved_record: Option<&SavedSessionRecord>,
    ) -> RoutineAdvanceOutcome {
        if !self.active || self.steps.is_empty() {
            return RoutineAdvanceOutcome::Inactive;
        }

        let avg_reaction_ms = session.avg_reaction_ms();
        let step_result = RoutineStepResult {
            step_index: self.current_step_index,
            mode: session.mode,
            mode_name: session.mode.display_name(),
            difficulty: session.difficulty,
            difficulty_label: session.difficulty.label(),
            duration_secs: session.duration_secs,
            elapsed_secs: session.elapsed_secs,
            hits: session.hits,
            misses: session.misses,
            score: session.score,
            accuracy_pct: session.primary_accuracy_percent(),
            avg_reaction_ms,
            best_reaction_ms: session.best_reaction_ms,
            avg_angular_error_deg: session.avg_angular_error_deg(),
            targets_per_sec: session.targets_per_sec(),
            session_id: saved_record
                .map(|r| r.session_id.clone())
                .unwrap_or_default(),
        };
        self.step_results.push(step_result);

        if self.current_step_index + 1 < self.steps.len() {
            self.current_step_index += 1;
            return RoutineAdvanceOutcome::NextStep(self.steps[self.current_step_index].clone());
        }

        self.active = false;
        let report = self.build_aggregate_report(session);
        self.last_report = Some(report.clone());
        RoutineAdvanceOutcome::Completed(report)
    }

    fn build_aggregate_report(&self, final_session: &SessionData) -> RoutineRunReport {
        let count = self.step_results.len().max(1);
        let total_score: i64 = self.step_results.iter().map(|s| s.score).sum();
        let total_hits: u32 = self.step_results.iter().map(|s| s.hits).sum();
        let total_misses: u32 = self.step_results.iter().map(|s| s.misses).sum();
        let total_duration_secs: f32 = self.step_results.iter().map(|s| s.elapsed_secs).sum();
        let acc_sum: f64 = self.step_results.iter().map(|s| s.accuracy_pct).sum();
        let overall_accuracy_pct = acc_sum / (count as f64);

        let rt_vals: Vec<f64> = self
            .step_results
            .iter()
            .filter_map(|s| s.avg_reaction_ms)
            .collect();
        let avg_reaction_ms = if rt_vals.is_empty() {
            None
        } else {
            Some(rt_vals.iter().sum::<f64>() / (rt_vals.len() as f64))
        };
        let best_reaction_ms = self
            .step_results
            .iter()
            .filter_map(|s| s.best_reaction_ms)
            .reduce(f64::min);

        RoutineRunReport {
            routine_id: self.routine_id.clone(),
            routine_name: self.routine_name.clone(),
            profile_id: if final_session.profile_id.is_empty() {
                self.profile_id.clone()
            } else {
                final_session.profile_id.clone()
            },
            profile_name: if final_session.profile_name.is_empty() {
                self.profile_name.clone()
            } else {
                final_session.profile_name.clone()
            },
            step_count: self.step_results.len(),
            total_duration_secs,
            total_score,
            total_hits,
            total_misses,
            overall_accuracy_pct,
            avg_reaction_ms,
            best_reaction_ms,
            steps: self.step_results.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!("aimrituals_routines_{label}_{nanos}"))
    }

    #[test]
    fn default_bundled_routines_match_all_five_curated_sequences() {
        let bundled = default_bundled_routines();
        assert_eq!(bundled.len(), 5);
        assert_eq!(bundled[0].name, "Warm-Up");
        assert_eq!(bundled[0].steps.len(), 3);
        assert_eq!(bundled[1].name, "Click Accuracy");
        assert_eq!(bundled[2].name, "Speed Training");
        assert_eq!(bundled[3].name, "Tracking Focus");
        assert_eq!(bundled[4].name, "Full Workout");
        assert_eq!(bundled[4].steps.len(), 4);
    }

    #[test]
    fn routine_manager_persists_imports_exports_and_deduplicates_ids() {
        let dir = unique_temp_dir("crud_io");
        let mut mgr = RoutineManager::from_dir(dir.clone());
        assert_eq!(mgr.list().len(), 5);

        let exported = mgr
            .export_routine_json("routine-warmup")
            .expect("export bundled warmup");
        assert!(exported.contains("\"version\": 1"));

        let imported = mgr
            .import_routine_json(&exported)
            .expect("import valid routine JSON");
        assert_eq!(imported.id, "routine-warmup-2");
        assert_eq!(imported.name, "Warm-Up");
        assert_eq!(mgr.list().len(), 6);

        assert!(mgr.import_routine_json("{\"version\": 99}").is_err());
        assert!(
            mgr.import_routine_json(
                r#"{"version":1,"routine":{"id":"bad","name":"Empty","steps":[]}}"#
            )
            .is_err()
        );

        let reloaded = RoutineManager::from_dir(dir.clone());
        assert_eq!(reloaded.list().len(), 6);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn routine_run_state_advances_steps_and_aggregates_combined_results() {
        let warmup = &default_bundled_routines()[0];
        let mut cfg = SessionConfig::default();
        let mut run = RoutineRunState::default();
        assert!(run.start_routine(warmup, &mut cfg, "val", "Valorant Default"));
        assert_eq!(cfg.mode, TrainingMode::StaticClicking);
        assert_eq!(run.current_step_index, 0);

        let mut s1 = SessionData::default();
        s1.reset_for_new_session(&cfg, "val", "Valorant Default");
        s1.elapsed_secs = 30.0;
        s1.hits = 40;
        s1.misses = 4;
        s1.score = 3900;
        s1.reaction_time_sum_ms = 9_600.0;
        s1.best_reaction_ms = Some(190.0);

        let next = match run.advance_on_step_completed(&s1, None) {
            RoutineAdvanceOutcome::NextStep(step) => step,
            other => panic!("expected NextStep, got {other:?}"),
        };
        assert_eq!(next.mode, TrainingMode::Flick);
        next.apply_to_session_config(&mut cfg);

        let mut s2 = SessionData::default();
        s2.reset_for_new_session(&cfg, "val", "Valorant Default");
        s2.elapsed_secs = 30.0;
        s2.hits = 25;
        s2.misses = 5;
        s2.score = 2375;
        s2.reaction_time_sum_ms = 7_500.0;
        s2.best_reaction_ms = Some(210.0);

        let third = match run.advance_on_step_completed(&s2, None) {
            RoutineAdvanceOutcome::NextStep(step) => step,
            other => panic!("expected NextStep, got {other:?}"),
        };
        assert_eq!(third.mode, TrainingMode::Tracking);
        third.apply_to_session_config(&mut cfg);

        let mut s3 = SessionData::default();
        s3.reset_for_new_session(&cfg, "val", "Valorant Default");
        s3.elapsed_secs = 30.0;
        s3.tracking_elapsed_secs = 30.0;
        s3.tracking_on_target_secs = 24.0;
        s3.score = 2400;
        s3.hits = 240;

        let report = match run.advance_on_step_completed(&s3, None) {
            RoutineAdvanceOutcome::Completed(rep) => rep,
            other => panic!("expected Completed report, got {other:?}"),
        };
        assert!(!run.active);
        assert_eq!(report.step_count, 3);
        assert_eq!(report.total_score, 3900 + 2375 + 2400);
        assert!((report.total_duration_secs - 90.0).abs() < 1e-4);
        assert!(report.overall_accuracy_pct > 80.0);
        assert_eq!(report.best_reaction_ms, Some(190.0));
    }

    #[test]
    fn routine_isolates_custom_params_and_restores_single_config() {
        let mut cfg = SessionConfig::default();
        cfg.set_mode_and_difficulty(TrainingMode::StaticClicking, DifficultyPreset::Custom);
        cfg.duration_secs = 95.0;
        cfg.target_size_scale = 0.85;
        cfg.custom_params.target_count = 9;

        let routine = TrainingRoutine {
            id: "isolated-test".to_string(),
            name: "Isolated Test".to_string(),
            description: String::new(),
            steps: vec![
                RoutineStep::preset(TrainingMode::StaticClicking, DifficultyPreset::Medium, 30.0),
                RoutineStep::preset(TrainingMode::Flick, DifficultyPreset::Hard, 25.0),
            ],
        };

        let mut run = RoutineRunState::default();
        assert!(run.start_routine(&routine, &mut cfg, "val", "Valorant Default"));

        // Step 0 must not inherit custom target_count = 9 from the user's pre-routine single config.
        assert_eq!(cfg.mode, TrainingMode::StaticClicking);
        assert_eq!(cfg.difficulty, DifficultyPreset::Medium);
        assert_eq!(cfg.duration_secs, 30.0);
        assert_eq!(cfg.custom_params.target_count, 3);
        let snap = run
            .saved_single_config
            .as_ref()
            .expect("single-mode config snapshotted while routine runs");
        assert_eq!(snap.custom_params.target_count, 9);
        assert_eq!(snap.duration_secs, 95.0);

        run.clear_and_restore(&mut cfg);
        assert!(!run.active);
        assert!(run.saved_single_config.is_none());
        assert_eq!(cfg.difficulty, DifficultyPreset::Custom);
        assert_eq!(cfg.duration_secs, 95.0);
        assert_eq!(cfg.custom_params.target_count, 9);
    }
}
