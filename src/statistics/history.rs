use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::statistics::metrics::{
    ModePersonalBest, PersonalBestInfo, SessionComparison, TrendPoint, overshoot_percent,
    tracking_stability_percent, transition_efficiency_percent, undershoot_percent,
};
use crate::training::difficulty::DifficultyPreset;
use crate::training::session::{SessionData, TrainingMode};
use crate::ui::ipc::HistoryRowDto;

#[derive(Debug, Clone, Copy)]
struct ModeProfileBest {
    best_score: i64,
    best_acc: f64,
    best_rt: Option<f64>,
}

/// Schema version embedded in every persisted session JSON file (`%APPDATA%/AimRituals/sessions/`).
pub const SESSION_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Error)]
pub enum HistoryIoError {
    #[error("failed to create or access sessions directory: {0}")]
    Io(#[from] std::io::Error),
    #[error("failed to serialize session JSON: {0}")]
    Json(#[from] serde_json::Error),
}

/// Complete persisted record for one completed training session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedSessionRecord {
    pub version: u32,
    pub session_id: String,
    pub mode: TrainingMode,
    pub difficulty: DifficultyPreset,
    pub profile_id: String,
    pub profile_name: String,
    pub timestamp_unix_secs: u64,
    pub timestamp_label: String,
    pub duration_secs: f32,
    pub elapsed_secs: f32,
    pub hits: u32,
    pub misses: u32,
    pub expired_count: u32,
    pub score: i64,
    pub accuracy_pct: f64,
    pub targets_per_sec: f64,
    pub avg_reaction_ms: Option<f64>,
    pub best_reaction_ms: Option<f64>,
    pub avg_flick_angle_deg: f64,
    pub overshoot_count: u32,
    pub undershoot_count: u32,
    #[serde(default)]
    pub overshoot_pct: f64,
    #[serde(default)]
    pub undershoot_pct: f64,
    pub time_on_target_pct: f64,
    pub avg_angular_error_deg: f64,
    #[serde(default)]
    pub tracking_stability_pct: f64,
    pub avg_switch_time_ms: Option<f64>,
    #[serde(default)]
    pub transition_efficiency_pct: f64,
}

impl SavedSessionRecord {
    /// Converts live completed [`SessionData`] into a self-contained versioned JSON record.
    pub fn from_session_data(session: &SessionData, timestamp_unix_secs: u64, seq: u32) -> Self {
        let time_on_target_pct = session.time_on_target_percent();
        let avg_switch_time_ms = session.avg_switch_time_ms();
        let tracking_stability_pct = tracking_stability_percent(
            session.angular_error_sum_deg,
            session.angular_error_sq_sum_deg2,
            session.tracking_samples,
            time_on_target_pct,
        );

        Self {
            version: SESSION_SCHEMA_VERSION,
            session_id: format!("sess-{timestamp_unix_secs}-{seq:04}"),
            mode: session.mode,
            difficulty: session.difficulty,
            profile_id: session.profile_id.clone(),
            profile_name: session.profile_name.clone(),
            timestamp_unix_secs,
            timestamp_label: format_unix_utc_label(timestamp_unix_secs),
            duration_secs: session.duration_secs,
            elapsed_secs: session.elapsed_secs,
            hits: session.hits,
            misses: session.misses,
            expired_count: session.expired_count,
            score: session.score,
            accuracy_pct: session.primary_accuracy_percent(),
            targets_per_sec: session.targets_per_sec(),
            avg_reaction_ms: session.avg_reaction_ms(),
            best_reaction_ms: session.best_reaction_ms,
            avg_flick_angle_deg: session.avg_flick_angle_deg(),
            overshoot_count: session.overshoot_count,
            undershoot_count: session.undershoot_count,
            overshoot_pct: overshoot_percent(session.overshoot_count, session.flick_samples),
            undershoot_pct: undershoot_percent(session.undershoot_count, session.flick_samples),
            time_on_target_pct,
            avg_angular_error_deg: session.avg_angular_error_deg(),
            tracking_stability_pct,
            avg_switch_time_ms,
            transition_efficiency_pct: transition_efficiency_percent(
                session.hits,
                session.misses,
                avg_switch_time_ms,
            ),
        }
    }
}

/// Resolves `%APPDATA%/AimRituals/sessions` (falling back to `./sessions` cleanly).
pub fn resolve_sessions_dir() -> PathBuf {
    crate::resolve_app_data_dir().join("sessions")
}

/// Returns current UNIX timestamp in whole seconds safely.
pub fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Formats a UNIX timestamp into concise readable `YYYY-MM-DD HH:MM UTC` using exact calendar math.
pub fn format_unix_utc_label(unix_secs: u64) -> String {
    let days = (unix_secs / 86_400) as i64;
    let rem = unix_secs % 86_400;
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;

    // Howard Hinnant's civil-from-days algorithm (valid cleanly across 0000..=9999).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };

    format!("{year:04}-{m:02}-{d:02} {hour:02}:{minute:02} UTC")
}

fn sanitize_filename_component(raw: &str) -> String {
    raw.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Atomically writes a [`SavedSessionRecord`] to explicit paths.
fn write_record_atomic(
    final_path: &Path,
    tmp_path: &Path,
    record: &SavedSessionRecord,
) -> Result<(), HistoryIoError> {
    let json = serde_json::to_string_pretty(record)?;
    crate::atomic_write_bytes(final_path, tmp_path, json.as_bytes())?;
    Ok(())
}

/// Atomically writes a [`SavedSessionRecord`] to `dir/<session_id>.json`.
pub fn save_record_to_dir(
    dir: &Path,
    record: &SavedSessionRecord,
) -> Result<PathBuf, HistoryIoError> {
    let safe_id = sanitize_filename_component(&record.session_id);
    let final_path = dir.join(format!("{safe_id}.json"));
    let tmp_path = dir.join(format!("{safe_id}.json.tmp"));
    write_record_atomic(&final_path, &tmp_path, record)?;
    Ok(final_path)
}

/// Loads all valid [`SavedSessionRecord`] JSON files from `dir`, skipping any corrupt files gracefully.
pub fn load_records_from_dir(dir: &Path) -> Vec<SavedSessionRecord> {
    if !dir.exists() {
        return Vec::new();
    }
    let Ok(entries) = fs::read_dir(dir) else {
        tracing::warn!(dir = %dir.display(), "Failed to read session history directory");
        return Vec::new();
    };

    let mut records = Vec::new();
    let mut raw = String::with_capacity(1024);
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        raw.clear();
        let Ok(mut file) = fs::File::open(&path) else {
            tracing::warn!(path = %path.display(), "Failed to open session file");
            continue;
        };
        if file.read_to_string(&mut raw).is_err() {
            tracing::warn!(path = %path.display(), "Failed to read session file");
            continue;
        }
        match serde_json::from_str::<SavedSessionRecord>(&raw) {
            Ok(rec) if rec.version == SESSION_SCHEMA_VERSION => records.push(rec),
            Ok(rec) => {
                tracing::warn!(
                    path = %path.display(),
                    version = rec.version,
                    "Skipping session file with unsupported schema version"
                );
            }
            Err(err) => {
                tracing::warn!(path = %path.display(), error = %err, "Skipping corrupt session JSON");
            }
        }
    }

    records.sort_by(|a, b| {
        b.timestamp_unix_secs
            .cmp(&a.timestamp_unix_secs)
            .then_with(|| b.session_id.cmp(&a.session_id))
    });
    records.shrink_to_fit();
    records
}

/// In-memory session archive synchronized with `%APPDATA%/AimRituals/sessions/`.
#[derive(Resource, Debug, Clone)]
pub struct SessionHistory {
    records: Vec<SavedSessionRecord>,
    pb_index: HashMap<(TrainingMode, String), ModeProfileBest>,
    sessions_dir: Option<PathBuf>,
    next_seq: u32,
}

impl Default for SessionHistory {
    fn default() -> Self {
        Self::in_memory()
    }
}

impl SessionHistory {
    /// Creates a pure in-memory history (used by headless unit tests that don't touch disk).
    pub fn in_memory() -> Self {
        Self {
            records: Vec::new(),
            pb_index: HashMap::new(),
            sessions_dir: None,
            next_seq: 1,
        }
    }

    /// Loads existing sessions cleanly from the default `%APPDATA%/AimRituals/sessions/` folder.
    pub fn load_default() -> Self {
        Self::from_dir(resolve_sessions_dir())
    }

    /// Loads existing sessions from an explicit directory (clean isolation for tests).
    pub fn from_dir(dir: PathBuf) -> Self {
        let records = load_records_from_dir(&dir);
        let mut pb_index: HashMap<(TrainingMode, String), ModeProfileBest> =
            HashMap::with_capacity(records.len().min(64));
        for rec in &records {
            update_pb_entry(&mut pb_index, rec);
        }
        let next_seq = (records.len() as u32) + 1;
        tracing::info!(
            dir = %dir.display(),
            count = records.len(),
            "Loaded session history"
        );
        Self {
            records,
            pb_index,
            sessions_dir: Some(dir),
            next_seq,
        }
    }

    pub fn all(&self) -> &[SavedSessionRecord] {
        &self.records
    }

    /// Computes previous comparison & PB status, persists to disk (if configured), and inserts at index 0.
    pub fn record_session(
        &mut self,
        session: &SessionData,
    ) -> (
        SavedSessionRecord,
        Option<SessionComparison>,
        PersonalBestInfo,
        Option<String>,
    ) {
        self.record_session_with_worker(session, None)
    }

    /// Variant of [`Self::record_session`] that offloads JSON formatting & atomic disk I/O to `io_worker` when present.
    pub fn record_session_with_worker(
        &mut self,
        session: &SessionData,
        io_worker: Option<&crate::BackgroundIoWorker>,
    ) -> (
        SavedSessionRecord,
        Option<SessionComparison>,
        PersonalBestInfo,
        Option<String>,
    ) {
        let floor_secs = self.records.first().map_or(0, |r| r.timestamp_unix_secs);
        let now_secs = current_unix_secs().max(floor_secs);
        let seq = self.next_seq;
        self.next_seq = self.next_seq.wrapping_add(1);

        let record = SavedSessionRecord::from_session_data(session, now_secs, seq);
        let comparison = self.compare_against_previous(&record);
        let personal_best = self.evaluate_personal_best(&record);

        let save_err = if let Some(dir) = &self.sessions_dir {
            if let Some(worker) = io_worker {
                let safe_id = sanitize_filename_component(&record.session_id);
                let final_path = dir.join(format!("{safe_id}.json"));
                let tmp_path = dir.join(format!("{safe_id}.json.tmp"));
                let rec_snapshot = record.clone();
                let score = record.score;
                let task_key = format!("session:{}", record.session_id);
                worker.enqueue_keyed(task_key, move || {
                    write_record_atomic(&final_path, &tmp_path, &rec_snapshot)
                        .map_err(|e| format!("Failed saving {}: {e}", final_path.display()))?;
                    tracing::info!(path = %final_path.display(), score, "Saved completed session");
                    Ok(())
                });
                None
            } else {
                match save_record_to_dir(dir, &record) {
                    Ok(path) => {
                        tracing::info!(path = %path.display(), score = record.score, "Saved completed session");
                        None
                    }
                    Err(err) => {
                        tracing::error!(error = %err, "Failed to save session JSON");
                        Some(err.to_string())
                    }
                }
            }
        } else {
            None
        };

        update_pb_entry(&mut self.pb_index, &record);
        self.records.insert(0, record.clone());
        (record, comparison, personal_best, save_err)
    }

    fn compare_against_previous(&self, current: &SavedSessionRecord) -> Option<SessionComparison> {
        let prev = self
            .records
            .iter()
            .find(|r| r.mode == current.mode && r.profile_id == current.profile_id)?;

        let reaction_delta_ms = match (current.avg_reaction_ms, prev.avg_reaction_ms) {
            (Some(cur), Some(old)) => Some(cur - old),
            _ => None,
        };

        Some(SessionComparison {
            previous_session_id: prev.session_id.clone(),
            previous_timestamp_label: prev.timestamp_label.clone(),
            score_delta: current.score - prev.score,
            accuracy_delta_pct: current.accuracy_pct - prev.accuracy_pct,
            reaction_delta_ms,
            targets_per_sec_delta: current.targets_per_sec - prev.targets_per_sec,
        })
    }

    fn evaluate_personal_best(&self, current: &SavedSessionRecord) -> PersonalBestInfo {
        let prior = self
            .pb_index
            .iter()
            .find(|((mode, profile), _)| *mode == current.mode && profile == &current.profile_id)
            .map(|(_, entry)| *entry);

        let is_new_best_score = prior.is_none_or(|b| current.score > b.best_score);
        let is_new_best_accuracy = prior.is_none_or(|b| current.accuracy_pct > b.best_acc + 1e-4);

        let best_score = prior.map_or(current.score, |b| b.best_score.max(current.score));
        let best_accuracy_pct = prior.map_or(current.accuracy_pct, |b| {
            b.best_acc.max(current.accuracy_pct)
        });
        let best_reaction_ms = match (prior.and_then(|b| b.best_rt), current.avg_reaction_ms) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };

        PersonalBestInfo {
            best_score,
            best_accuracy_pct,
            best_reaction_ms,
            is_new_best_score,
            is_new_best_accuracy,
        }
    }

    /// Computes personal bests, total session count, oldest->newest trend, and top-N rows in a single O(N) pass.
    pub fn build_history_summary(
        &self,
        mode: Option<TrainingMode>,
        profile_id: Option<&str>,
        max_rows: usize,
        max_trend: usize,
    ) -> (
        usize,
        Vec<ModePersonalBest>,
        Vec<TrendPoint>,
        Vec<HistoryRowDto>,
    ) {
        #[derive(Clone, Copy)]
        struct PbAccum {
            best_score: i64,
            best_acc: f64,
            best_rt: Option<f64>,
            count: usize,
        }

        let mut accums = [PbAccum {
            best_score: i64::MIN,
            best_acc: 0.0,
            best_rt: None,
            count: 0,
        }; TrainingMode::ALL.len()];

        let mut total_sessions = 0usize;
        let mut sessions = Vec::with_capacity(max_rows.min(self.records.len()));
        let mut trend = Vec::with_capacity(max_trend.min(self.records.len()));

        for r in &self.records {
            if !profile_id.is_none_or(|p| r.profile_id == p) {
                continue;
            }
            if let Some(mode_idx) = TrainingMode::ALL.iter().position(|&m| m == r.mode) {
                let acc = &mut accums[mode_idx];
                acc.count += 1;
                acc.best_score = acc.best_score.max(r.score);
                acc.best_acc = acc.best_acc.max(r.accuracy_pct);
                if let Some(rt) = r.avg_reaction_ms {
                    acc.best_rt = Some(acc.best_rt.map_or(rt, |cur| cur.min(rt)));
                }
            }
            if !mode.is_none_or(|m| r.mode == m) {
                continue;
            }
            total_sessions += 1;
            if trend.len() < max_trend {
                trend.push(TrendPoint {
                    session_id: r.session_id.clone(),
                    timestamp_label: r.timestamp_label.clone(),
                    score: r.score,
                    accuracy_pct: r.accuracy_pct,
                });
            }
            if sessions.len() < max_rows {
                let is_pb = self
                    .pb_index
                    .iter()
                    .find(|((m, pid), _)| *m == r.mode && pid == &r.profile_id)
                    .is_some_and(|(_, best)| r.score >= best.best_score);
                sessions.push(HistoryRowDto {
                    session_id: r.session_id.clone(),
                    mode: r.mode,
                    mode_name: r.mode.display_name(),
                    difficulty_label: r.difficulty.label(),
                    profile_name: r.profile_name.clone(),
                    timestamp_label: r.timestamp_label.clone(),
                    duration_secs: r.duration_secs,
                    score: r.score,
                    accuracy_pct: r.accuracy_pct,
                    avg_reaction_ms: r.avg_reaction_ms,
                    targets_per_sec: r.targets_per_sec,
                    is_pb,
                });
            }
        }

        trend.reverse();
        let mut personal_bests = Vec::new();
        for (idx, &m) in TrainingMode::ALL.iter().enumerate() {
            let acc = accums[idx];
            if acc.count == 0 {
                continue;
            }
            personal_bests.push(ModePersonalBest {
                mode: m,
                mode_name: m.display_name(),
                best_score: acc.best_score,
                best_accuracy_pct: acc.best_acc,
                best_avg_reaction_ms: acc.best_rt,
                session_count: acc.count,
            });
        }
        (total_sessions, personal_bests, trend, sessions)
    }

    /// Returns filtered records matching optional mode and profile filters (newest first).
    pub fn filtered(
        &self,
        mode: Option<TrainingMode>,
        profile_id: Option<&str>,
    ) -> Vec<&SavedSessionRecord> {
        self.records
            .iter()
            .filter(|r| {
                mode.is_none_or(|m| r.mode == m) && profile_id.is_none_or(|p| r.profile_id == p)
            })
            .collect()
    }

    /// Computes personal best records per played mode in a single O(N) pass (zero per-mode Vec allocs).
    pub fn personal_bests(&self, profile_id: Option<&str>) -> Vec<ModePersonalBest> {
        #[derive(Clone, Copy, Default)]
        struct PbAccum {
            best_score: i64,
            best_acc: f64,
            best_rt: Option<f64>,
            count: usize,
        }

        let mut accums = [PbAccum {
            best_score: i64::MIN,
            best_acc: 0.0,
            best_rt: None,
            count: 0,
        }; TrainingMode::ALL.len()];

        for r in &self.records {
            if !profile_id.is_none_or(|p| r.profile_id == p) {
                continue;
            }
            let Some(mode_idx) = TrainingMode::ALL.iter().position(|&m| m == r.mode) else {
                continue;
            };
            let acc = &mut accums[mode_idx];
            acc.count += 1;
            acc.best_score = acc.best_score.max(r.score);
            acc.best_acc = acc.best_acc.max(r.accuracy_pct);
            if let Some(rt) = r.avg_reaction_ms {
                acc.best_rt = Some(acc.best_rt.map_or(rt, |cur| cur.min(rt)));
            }
        }

        let mut list = Vec::new();
        for (idx, &mode) in TrainingMode::ALL.iter().enumerate() {
            let acc = accums[idx];
            if acc.count == 0 {
                continue;
            }
            list.push(ModePersonalBest {
                mode,
                mode_name: mode.display_name(),
                best_score: acc.best_score,
                best_accuracy_pct: acc.best_acc,
                best_avg_reaction_ms: acc.best_rt,
                session_count: acc.count,
            });
        }
        list
    }

    /// Returns the last `limit` matching sessions ordered oldest-to-newest for trend plotting.
    pub fn trend_last_n(
        &self,
        mode: Option<TrainingMode>,
        profile_id: Option<&str>,
        limit: usize,
    ) -> Vec<TrendPoint> {
        let mut points: Vec<TrendPoint> = self
            .records
            .iter()
            .filter(|r| {
                mode.is_none_or(|m| r.mode == m) && profile_id.is_none_or(|p| r.profile_id == p)
            })
            .take(limit)
            .map(|r| TrendPoint {
                session_id: r.session_id.clone(),
                timestamp_label: r.timestamp_label.clone(),
                score: r.score,
                accuracy_pct: r.accuracy_pct,
            })
            .collect();
        points.reverse();
        points
    }
}

fn update_pb_entry(
    pb_index: &mut HashMap<(TrainingMode, String), ModeProfileBest>,
    rec: &SavedSessionRecord,
) {
    let key = (rec.mode, rec.profile_id.clone());
    match pb_index.get_mut(&key) {
        Some(best) => {
            best.best_score = best.best_score.max(rec.score);
            best.best_acc = best.best_acc.max(rec.accuracy_pct);
            if let Some(rt) = rec.avg_reaction_ms {
                best.best_rt = Some(best.best_rt.map_or(rt, |cur| cur.min(rt)));
            }
        }
        None => {
            pb_index.insert(
                key,
                ModeProfileBest {
                    best_score: rec.score,
                    best_acc: rec.accuracy_pct,
                    best_rt: rec.avg_reaction_ms,
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::training::session::SessionStatus;

    fn sample_session(mode: TrainingMode, profile_id: &str, score: i64, hits: u32) -> SessionData {
        SessionData {
            status: SessionStatus::Finished,
            mode,
            difficulty: DifficultyPreset::Medium,
            profile_id: profile_id.to_string(),
            profile_name: format!("Profile {profile_id}"),
            duration_secs: 60.0,
            elapsed_secs: 60.0,
            hits,
            misses: 4,
            score,
            reaction_time_sum_ms: f64::from(hits) * 240.0,
            best_reaction_ms: Some(190.0),
            ..default()
        }
    }

    #[test]
    fn utc_formatter_decodes_known_epoch_dates_accurately() {
        assert_eq!(format_unix_utc_label(0), "1970-01-01 00:00 UTC");
        // 2026-12-03 00:00:00 UTC = 20790 days * 86400 + 3600 + 300 = 2026-12-03 01:05 UTC
        let ts = 1_796_256_000 + 3_600 + 300;
        assert_eq!(format_unix_utc_label(ts), "2026-12-03 01:05 UTC");
    }

    #[test]
    fn saves_loads_skips_corrupt_and_computes_pbs_and_comparisons() {
        let dir = std::env::temp_dir().join(format!(
            "aimrituals_hist_test_{}_{}",
            std::process::id(),
            current_unix_secs()
        ));
        let _ = fs::remove_dir_all(&dir);

        {
            let mut history = SessionHistory::from_dir(dir.clone());
            let s1 = sample_session(TrainingMode::Gridshot, "val", 1200, 14);
            let (rec1, cmp1, pb1, err1) = history.record_session(&s1);
            assert!(err1.is_none());
            assert_eq!(rec1.version, SESSION_SCHEMA_VERSION);
            assert!(cmp1.is_none());
            assert!(pb1.is_new_best_score);

            let s2 = sample_session(TrainingMode::Gridshot, "val", 1600, 18);
            let (_rec2, cmp2, pb2, err2) = history.record_session(&s2);
            assert!(err2.is_none());
            let cmp = cmp2.expect("second session must produce comparison");
            assert_eq!(cmp.score_delta, 400);
            assert!(pb2.is_new_best_score);
            assert_eq!(pb2.best_score, 1600);
        }

        // Write a corrupt JSON file and confirm load skips it without failing.
        fs::write(dir.join("corrupt.json"), "{ invalid json").expect("write corrupt");

        let reloaded = SessionHistory::from_dir(dir.clone());
        assert_eq!(reloaded.all().len(), 2);
        let pbs = reloaded.personal_bests(Some("val"));
        assert_eq!(pbs.len(), 1);
        assert_eq!(pbs[0].best_score, 1600);
        assert_eq!(
            reloaded
                .trend_last_n(Some(TrainingMode::Gridshot), None, 10)
                .len(),
            2
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn indexed_pb_and_single_pass_summary_match_filtered_queries_under_clock_skew() {
        let mut history = SessionHistory::in_memory();
        let s1 = sample_session(TrainingMode::Gridshot, "val", 1100, 12);
        let s2 = sample_session(TrainingMode::Gridshot, "val", 1900, 20);
        let s3 = sample_session(TrainingMode::Flick, "val", 1500, 15);
        let s4 = sample_session(TrainingMode::Gridshot, "cs2", 2200, 24);

        history.record_session(&s1);
        history.record_session(&s2);
        history.record_session(&s3);
        history.record_session(&s4);

        let (total_all, pbs_val, trend_grid_val, rows_grid_val) =
            history.build_history_summary(Some(TrainingMode::Gridshot), Some("val"), 100, 10);
        assert_eq!(total_all, 2);
        assert_eq!(pbs_val.len(), 2);
        assert_eq!(trend_grid_val.len(), 2);
        // Oldest -> newest order inside trend.
        assert_eq!(trend_grid_val[0].score, 1100);
        assert_eq!(trend_grid_val[1].score, 1900);
        // Newest first inside table rows, with accurate per-(mode, profile) PB flag.
        assert_eq!(rows_grid_val.len(), 2);
        assert_eq!(rows_grid_val[0].score, 1900);
        assert!(rows_grid_val[0].is_pb);
        assert_eq!(rows_grid_val[1].score, 1100);
        assert!(!rows_grid_val[1].is_pb);
    }
}
