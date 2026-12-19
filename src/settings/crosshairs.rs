use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::ui::hud::{CrosshairConfig, CrosshairStyle, color_to_hex, parse_hex_color};

/// Current JSON schema version for `%APPDATA%/AimRituals/crosshairs/*.json`.
pub const CROSSHAIR_PROFILE_VERSION: u32 = 1;

#[derive(Debug, Error)]
pub enum CrosshairProfileError {
    #[error("crosshair profile not found: {0}")]
    NotFound(String),
    #[error("crosshair profile id already exists: {0}")]
    DuplicateId(String),
    #[error("cannot delete the last remaining crosshair profile")]
    CannotDeleteLast,
    #[error("invalid crosshair JSON: {0}")]
    InvalidJson(String),
    #[error("unsupported crosshair profile version: {0} (expected {CROSSHAIR_PROFILE_VERSION})")]
    UnsupportedVersion(u32),
    #[error("crosshair storage error: {0}")]
    StorageIo(String),
}

/// Persisted custom crosshair preset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CrosshairProfile {
    pub id: String,
    pub name: String,
    pub style: CrosshairStyle,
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

impl Default for CrosshairProfile {
    fn default() -> Self {
        let def = CrosshairConfig::default();
        Self {
            id: "xhair-cross-dot".to_string(),
            name: "Crisp Cross + Dot".to_string(),
            style: def.style,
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

impl CrosshairProfile {
    const DEF_LENGTH_PX: f32 = 8.0;
    const DEF_THICKNESS_PX: f32 = 2.0;
    const DEF_GAP_PX: f32 = 4.0;
    const DEF_DOT_SIZE_PX: f32 = 2.0;
    const DEF_OUTLINE_THICKNESS_PX: f32 = 1.0;
    const DEF_OPACITY: f32 = 0.95;

    pub fn sanitized(mut self) -> Self {
        if self.name.trim().is_empty() {
            self.name = "Custom Crosshair".to_string();
        } else {
            self.name = self.name.trim().chars().take(48).collect();
        }
        self.color = color_to_hex(parse_hex_color(&self.color));
        self.length_px = sanitize_range(self.length_px, 2.0, 28.0, Self::DEF_LENGTH_PX);
        self.thickness_px = sanitize_range(self.thickness_px, 1.0, 8.0, Self::DEF_THICKNESS_PX);
        self.gap_px = sanitize_range(self.gap_px, 0.0, 24.0, Self::DEF_GAP_PX);
        self.dot_size_px = sanitize_range(self.dot_size_px, 1.0, 10.0, Self::DEF_DOT_SIZE_PX);
        self.outline_thickness_px = sanitize_range(
            self.outline_thickness_px,
            1.0,
            3.0,
            Self::DEF_OUTLINE_THICKNESS_PX,
        );
        self.opacity = sanitize_range(self.opacity, 0.1, 1.0, Self::DEF_OPACITY);
        self
    }

    pub fn apply_to_config(&self, cfg: &mut CrosshairConfig) {
        cfg.style = self.style;
        cfg.color = parse_hex_color(&self.color);
        cfg.length_px = self.length_px;
        cfg.thickness_px = self.thickness_px;
        cfg.gap_px = self.gap_px;
        cfg.dot_size_px = self.dot_size_px;
        cfg.show_center_dot = self.show_center_dot;
        cfg.outline_enabled = self.outline_enabled;
        cfg.outline_thickness_px = self.outline_thickness_px;
        cfg.opacity = self.opacity;
    }

    pub fn capture_from_config(&mut self, cfg: &CrosshairConfig) {
        self.style = cfg.style;
        self.color = color_to_hex(cfg.color);
        self.length_px = cfg.length_px;
        self.thickness_px = cfg.thickness_px;
        self.gap_px = cfg.gap_px;
        self.dot_size_px = cfg.dot_size_px;
        self.show_center_dot = cfg.show_center_dot;
        self.outline_enabled = cfg.outline_enabled;
        self.outline_thickness_px = cfg.outline_thickness_px;
        self.opacity = cfg.opacity;
    }
}

fn sanitize_range(v: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v.clamp(min, max)
    } else {
        fallback
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrosshairProfileFile {
    pub version: u32,
    pub profile: CrosshairProfile,
}

#[derive(Serialize)]
struct CrosshairProfileFileRef<'a> {
    version: u32,
    profile: &'a CrosshairProfile,
}

pub fn resolve_crosshairs_directory() -> PathBuf {
    crate::resolve_app_data_dir().join("crosshairs")
}

pub fn default_crosshair_presets() -> Vec<CrosshairProfile> {
    vec![
        CrosshairProfile::default(),
        CrosshairProfile {
            id: "xhair-precision-dot".to_string(),
            name: "Precision Dot".to_string(),
            style: CrosshairStyle::Dot,
            color: "#34D399".to_string(),
            length_px: 4.0,
            thickness_px: 2.0,
            gap_px: 0.0,
            dot_size_px: 4.0,
            show_center_dot: true,
            outline_enabled: true,
            outline_thickness_px: 1.0,
            opacity: 1.0,
        },
        CrosshairProfile {
            id: "xhair-pro-t".to_string(),
            name: "Pro T-Shape".to_string(),
            style: CrosshairStyle::TShape,
            color: "#22D3EE".to_string(),
            length_px: 7.0,
            thickness_px: 2.0,
            gap_px: 4.0,
            dot_size_px: 2.0,
            show_center_dot: false,
            outline_enabled: true,
            outline_thickness_px: 1.0,
            opacity: 0.95,
        },
        CrosshairProfile {
            id: "xhair-circle-cross".to_string(),
            name: "Neon Circle + Cross".to_string(),
            style: CrosshairStyle::CircleCross,
            color: "#D946EF".to_string(),
            length_px: 6.0,
            thickness_px: 2.0,
            gap_px: 5.0,
            dot_size_px: 3.0,
            show_center_dot: true,
            outline_enabled: true,
            outline_thickness_px: 1.0,
            opacity: 0.95,
        },
        CrosshairProfile {
            id: "xhair-chevron".to_string(),
            name: "Tactical Chevron".to_string(),
            style: CrosshairStyle::Chevron,
            color: "#FBBF24".to_string(),
            length_px: 8.0,
            thickness_px: 2.0,
            gap_px: 3.0,
            dot_size_px: 2.0,
            show_center_dot: false,
            outline_enabled: true,
            outline_thickness_px: 1.0,
            opacity: 0.95,
        },
        CrosshairProfile {
            id: "xhair-high-contrast".to_string(),
            name: "High-Contrast Tactical".to_string(),
            style: CrosshairStyle::Cross,
            color: "#FFFFFF".to_string(),
            length_px: 8.0,
            thickness_px: 3.0,
            gap_px: 4.0,
            dot_size_px: 3.0,
            show_center_dot: true,
            outline_enabled: true,
            outline_thickness_px: 3.0,
            opacity: 1.0,
        },
    ]
}

#[inline]
fn sanitize_filename_slug(raw: &str) -> String {
    crate::sanitize_filename_slug(raw, "crosshair")
}

fn crosshair_paths_for(dir: &Path, id: &str) -> (PathBuf, PathBuf) {
    let slug = sanitize_filename_slug(id);
    (
        dir.join(format!("{slug}.json")),
        dir.join(format!("{slug}.json.tmp")),
    )
}

fn serialize_crosshair_file(profile: &CrosshairProfile) -> Result<String, CrosshairProfileError> {
    let envelope = CrosshairProfileFileRef {
        version: CROSSHAIR_PROFILE_VERSION,
        profile,
    };
    serde_json::to_string_pretty(&envelope)
        .map_err(|e| CrosshairProfileError::StorageIo(e.to_string()))
}

fn write_crosshair_atomic(
    final_path: &Path,
    tmp_path: &Path,
    profile: &CrosshairProfile,
) -> Result<(), CrosshairProfileError> {
    let body = serialize_crosshair_file(profile)?;
    crate::atomic_write_bytes(final_path, tmp_path, body.as_bytes()).map_err(|e| {
        CrosshairProfileError::StorageIo(format!("save {}: {e}", final_path.display()))
    })
}

fn remove_crosshair_file_if_exists(path: &Path) -> Result<(), CrosshairProfileError> {
    if path.exists() {
        fs::remove_file(path).map_err(|e| {
            CrosshairProfileError::StorageIo(format!("remove {}: {e}", path.display()))
        })?;
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(untagged)]
enum CrosshairJsonPayload {
    Wrapped(CrosshairProfileFile),
    Bare(CrosshairProfile),
}

fn parse_crosshair_json(raw_json: &str) -> Result<CrosshairProfile, CrosshairProfileError> {
    match serde_json::from_str::<CrosshairJsonPayload>(raw_json)
        .map_err(|e| CrosshairProfileError::InvalidJson(e.to_string()))?
    {
        CrosshairJsonPayload::Wrapped(file) => {
            if file.version != CROSSHAIR_PROFILE_VERSION {
                return Err(CrosshairProfileError::UnsupportedVersion(file.version));
            }
            Ok(file.profile.sanitized())
        }
        CrosshairJsonPayload::Bare(profile) => Ok(profile.sanitized()),
    }
}

/// Manages saved custom crosshair presets in `%APPDATA%/AimRituals/crosshairs/*.json`.
#[derive(Resource, Debug, Clone)]
pub struct CrosshairProfileManager {
    dir: Option<PathBuf>,
    file_paths: HashMap<String, PathBuf>,
    profiles: Vec<CrosshairProfile>,
    active_id: String,
    dirty_ids: HashSet<String>,
    loaded_from_disk: bool,
    startup_warnings: Vec<String>,
    io_worker: Option<crate::BackgroundIoWorker>,
}

impl Default for CrosshairProfileManager {
    fn default() -> Self {
        let presets = default_crosshair_presets();
        let active_id = presets[0].id.clone();
        Self {
            dir: None,
            file_paths: HashMap::new(),
            profiles: presets,
            active_id,
            dirty_ids: HashSet::new(),
            loaded_from_disk: false,
            startup_warnings: Vec::new(),
            io_worker: None,
        }
    }
}

impl CrosshairProfileManager {
    pub fn load_default() -> Self {
        Self::load_from_dir(&resolve_crosshairs_directory())
    }

    pub fn load_from_dir(dir: &Path) -> Self {
        let mut profiles = Vec::new();
        let mut seen_ids = HashSet::new();
        let mut file_paths = HashMap::new();
        let mut warnings = Vec::new();

        match fs::create_dir_all(dir) {
            Ok(()) => match fs::read_dir(dir) {
                Ok(entries) => {
                    let mut paths: Vec<PathBuf> = entries
                        .filter_map(Result::ok)
                        .map(|e| e.path())
                        .filter(|p| p.extension().is_some_and(|ext| ext == "json"))
                        .collect();
                    paths.sort();

                    for path in paths {
                        match fs::read_to_string(&path) {
                            Ok(raw) => match parse_crosshair_json(&raw) {
                                Ok(prof)
                                    if !prof.id.trim().is_empty()
                                        && seen_ids.insert(prof.id.clone()) =>
                                {
                                    file_paths.insert(prof.id.clone(), path);
                                    profiles.push(prof);
                                }
                                Ok(_) => {
                                    let msg = format!(
                                        "Skipped invalid or duplicate crosshair profile {}",
                                        path.display()
                                    );
                                    tracing::warn!("{msg}");
                                    warnings.push(msg);
                                }
                                Err(err) => {
                                    let msg = format!(
                                        "Skipped corrupt crosshair file {}: {err}",
                                        path.display()
                                    );
                                    tracing::warn!("{msg}");
                                    warnings.push(msg);
                                }
                            },
                            Err(err) => {
                                let msg = format!("Could not read {}: {err}", path.display());
                                tracing::warn!("{msg}");
                                warnings.push(msg);
                            }
                        }
                    }
                }
                Err(err) => {
                    let msg = format!("Could not read {}: {err}", dir.display());
                    tracing::warn!("{msg}");
                    warnings.push(msg);
                }
            },
            Err(err) => {
                let msg = format!("Could not create {}: {err}", dir.display());
                tracing::warn!("{msg}");
                warnings.push(msg);
            }
        }

        if profiles.is_empty() {
            profiles = default_crosshair_presets();
            for prof in &profiles {
                let (saved, tmp) = crosshair_paths_for(dir, &prof.id);
                match write_crosshair_atomic(&saved, &tmp, prof) {
                    Ok(()) => {
                        file_paths.insert(prof.id.clone(), saved);
                    }
                    Err(err) => {
                        warnings.push(err.to_string());
                        break;
                    }
                }
            }
        }

        let active_id = profiles[0].id.clone();
        tracing::info!(dir = %dir.display(), count = profiles.len(), "Initialized crosshair profile manager");

        Self {
            dir: Some(dir.to_path_buf()),
            file_paths,
            profiles,
            active_id,
            dirty_ids: HashSet::new(),
            loaded_from_disk: true,
            startup_warnings: warnings,
            io_worker: None,
        }
    }

    pub fn was_loaded_from_disk(&self) -> bool {
        self.loaded_from_disk
    }

    pub fn list(&self) -> &[CrosshairProfile] {
        &self.profiles
    }

    pub fn active_id(&self) -> &str {
        &self.active_id
    }

    pub fn has_dirty_active_sync(&self) -> bool {
        !self.dirty_ids.is_empty()
    }

    pub fn take_dirty_writes(&mut self) -> Vec<(String, PathBuf, PathBuf, String)> {
        if self.dirty_ids.is_empty() {
            return Vec::new();
        }
        let ids: Vec<String> = self.dirty_ids.drain().collect();
        let Some(dir) = self.dir.clone() else {
            return Vec::new();
        };
        let mut writes = Vec::with_capacity(ids.len());
        for id in ids {
            let Some(profile) = self.profiles.iter().find(|p| p.id == id) else {
                continue;
            };
            let (final_path, tmp_path) = crosshair_paths_for(&dir, &profile.id);
            let Ok(body) = serialize_crosshair_file(profile) else {
                continue;
            };
            if let Some(prev_path) = self.file_paths.insert(id.clone(), final_path.clone())
                && prev_path != final_path
            {
                if let Some(ref worker) = self.io_worker {
                    let cleanup_key = format!("crosshair-cleanup:{id}");
                    worker.enqueue_keyed(cleanup_key, move || {
                        remove_crosshair_file_if_exists(&prev_path).map_err(|e| e.to_string())
                    });
                } else {
                    let _ = remove_crosshair_file_if_exists(&prev_path);
                }
            }
            writes.push((id, final_path, tmp_path, body));
        }
        writes
    }

    pub fn flush_dirty_profiles(&mut self) -> Result<(), CrosshairProfileError> {
        if self.dirty_ids.is_empty() {
            return Ok(());
        }
        let ids: Vec<String> = self.dirty_ids.drain().collect();
        let mut to_flush = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(found) = self.profiles.iter().find(|p| p.id == id).cloned() {
                to_flush.push(found);
            }
        }
        for prof in to_flush {
            self.persist_profile(&prof)?;
        }
        Ok(())
    }

    pub fn startup_warnings(&self) -> &[String] {
        &self.startup_warnings
    }

    pub fn active_profile(&self) -> Option<&CrosshairProfile> {
        self.profiles
            .iter()
            .find(|p| p.id == self.active_id)
            .or_else(|| self.profiles.first())
    }

    pub fn attach_io_worker(&mut self, worker: crate::BackgroundIoWorker) {
        self.io_worker = Some(worker);
    }

    fn persist_profile(&mut self, clean: &CrosshairProfile) -> Result<(), CrosshairProfileError> {
        if let Some(dir) = &self.dir {
            let (final_path, tmp_path) = crosshair_paths_for(dir, &clean.id);
            let prev_path = self.file_paths.get(&clean.id).cloned();
            if let Some(ref worker) = self.io_worker {
                let snapshot = clean.clone();
                let write_final = final_path.clone();
                let stale = prev_path.filter(|p| p != &final_path);
                worker.enqueue_keyed(format!("crosshair:{}", clean.id), move || {
                    write_crosshair_atomic(&write_final, &tmp_path, &snapshot)
                        .map_err(|e| e.to_string())?;
                    if let Some(old_path) = stale {
                        remove_crosshair_file_if_exists(&old_path).map_err(|e| e.to_string())?;
                    }
                    Ok(())
                });
                self.file_paths.insert(clean.id.clone(), final_path);
            } else {
                write_crosshair_atomic(&final_path, &tmp_path, clean)?;
                if let Some(old_path) = prev_path
                    && old_path != final_path
                {
                    let _ = remove_crosshair_file_if_exists(&old_path);
                }
                self.file_paths.insert(clean.id.clone(), final_path);
            }
        }
        Ok(())
    }

    pub fn select_active(&mut self, id: &str) -> Result<CrosshairProfile, CrosshairProfileError> {
        let Some(found) = self.profiles.iter().find(|p| p.id == id).cloned() else {
            return Err(CrosshairProfileError::NotFound(id.to_string()));
        };
        self.flush_dirty_profiles()?;
        self.active_id = found.id.clone();
        Ok(found)
    }

    pub fn create(
        &mut self,
        mut profile: CrosshairProfile,
    ) -> Result<CrosshairProfile, CrosshairProfileError> {
        if profile.id.trim().is_empty() {
            profile.id = self.next_available_id("custom-xhair");
        }
        if self.has_id_or_slug_collision(&profile.id) {
            return Err(CrosshairProfileError::DuplicateId(profile.id));
        }
        self.flush_dirty_profiles()?;
        let clean = profile.sanitized();
        self.persist_profile(&clean)?;
        self.dirty_ids.remove(&clean.id);
        self.active_id = clean.id.clone();
        self.profiles.push(clean.clone());
        Ok(clean)
    }

    pub fn update(
        &mut self,
        profile: CrosshairProfile,
    ) -> Result<CrosshairProfile, CrosshairProfileError> {
        let Some(idx) = self.profiles.iter().position(|p| p.id == profile.id) else {
            return Err(CrosshairProfileError::NotFound(profile.id));
        };
        let clean = profile.sanitized();
        self.persist_profile(&clean)?;
        self.dirty_ids.remove(&clean.id);
        self.profiles[idx] = clean.clone();
        Ok(clean)
    }

    pub fn sync_active_from_config(
        &mut self,
        cfg: &CrosshairConfig,
    ) -> Result<(), CrosshairProfileError> {
        let Some(idx) = self.profiles.iter().position(|p| p.id == self.active_id) else {
            return Ok(());
        };

        let hex = color_to_hex(cfg.color);
        let len = sanitize_range(cfg.length_px, 2.0, 28.0, CrosshairProfile::DEF_LENGTH_PX);
        let thick = sanitize_range(
            cfg.thickness_px,
            1.0,
            8.0,
            CrosshairProfile::DEF_THICKNESS_PX,
        );
        let gap = sanitize_range(cfg.gap_px, 0.0, 24.0, CrosshairProfile::DEF_GAP_PX);
        let dot_sz = sanitize_range(
            cfg.dot_size_px,
            1.0,
            10.0,
            CrosshairProfile::DEF_DOT_SIZE_PX,
        );
        let out_t = sanitize_range(
            cfg.outline_thickness_px,
            1.0,
            3.0,
            CrosshairProfile::DEF_OUTLINE_THICKNESS_PX,
        );
        let op = sanitize_range(cfg.opacity, 0.1, 1.0, CrosshairProfile::DEF_OPACITY);

        let cur = &mut self.profiles[idx];
        let unchanged = cur.style == cfg.style
            && cur.color == hex
            && cur.length_px == len
            && cur.thickness_px == thick
            && cur.gap_px == gap
            && cur.dot_size_px == dot_sz
            && cur.show_center_dot == cfg.show_center_dot
            && cur.outline_enabled == cfg.outline_enabled
            && cur.outline_thickness_px == out_t
            && cur.opacity == op;
        if unchanged {
            return Ok(());
        }

        cur.style = cfg.style;
        cur.color = hex;
        cur.length_px = len;
        cur.thickness_px = thick;
        cur.gap_px = gap;
        cur.dot_size_px = dot_sz;
        cur.show_center_dot = cfg.show_center_dot;
        cur.outline_enabled = cfg.outline_enabled;
        cur.outline_thickness_px = out_t;
        cur.opacity = op;

        // Defer disk write to Settings debouncer / background persistence worker.
        if self.dir.is_some() {
            self.dirty_ids.insert(cur.id.clone());
        }
        Ok(())
    }

    pub fn duplicate(
        &mut self,
        source_id: &str,
    ) -> Result<CrosshairProfile, CrosshairProfileError> {
        let Some(source) = self.profiles.iter().find(|p| p.id == source_id).cloned() else {
            return Err(CrosshairProfileError::NotFound(source_id.to_string()));
        };
        self.flush_dirty_profiles()?;
        let new_id = self.next_available_id(&format!("{source_id}-copy"));
        let mut idx = 2usize;
        let mut new_name = format!("{} (Copy)", source.name);
        while self.profiles.iter().any(|p| p.name == new_name) {
            new_name = format!("{} (Copy {idx})", source.name);
            idx += 1;
        }
        let cloned = CrosshairProfile {
            id: new_id,
            name: new_name,
            ..source
        }
        .sanitized();
        self.persist_profile(&cloned)?;
        self.dirty_ids.remove(&cloned.id);
        self.active_id = cloned.id.clone();
        self.profiles.push(cloned.clone());
        Ok(cloned)
    }

    pub fn rename_active(
        &mut self,
        id: &str,
        name: &str,
    ) -> Result<CrosshairProfile, CrosshairProfileError> {
        let Some(idx) = self.profiles.iter().position(|p| p.id == id) else {
            return Err(CrosshairProfileError::NotFound(id.to_string()));
        };
        let mut updated = self.profiles[idx].clone();
        updated.name = name.to_string();
        let clean = updated.sanitized();
        self.persist_profile(&clean)?;
        self.dirty_ids.remove(&clean.id);
        self.profiles[idx] = clean.clone();
        Ok(clean)
    }

    pub fn delete(&mut self, id: &str) -> Result<CrosshairProfile, CrosshairProfileError> {
        if self.profiles.len() <= 1 {
            return Err(CrosshairProfileError::CannotDeleteLast);
        }
        let Some(idx) = self.profiles.iter().position(|p| p.id == id) else {
            return Err(CrosshairProfileError::NotFound(id.to_string()));
        };
        self.dirty_ids.remove(id);
        if let Some(dir) = &self.dir {
            let (fallback, _) = crosshair_paths_for(dir, id);
            let path = self.file_paths.get(id).cloned().unwrap_or(fallback);
            if let Some(ref worker) = self.io_worker {
                worker.enqueue_keyed(format!("crosshair:{id}"), move || {
                    remove_crosshair_file_if_exists(&path).map_err(|e| e.to_string())
                });
            } else {
                remove_crosshair_file_if_exists(&path)?;
            }
        }
        self.file_paths.remove(id);
        self.profiles.remove(idx);
        if self.active_id == id {
            self.active_id = self.profiles[0].id.clone();
        }
        Ok(self.active_profile().cloned().unwrap_or_default())
    }

    pub fn export_json(&self, id: &str) -> Result<String, CrosshairProfileError> {
        let Some(found) = self.profiles.iter().find(|p| p.id == id) else {
            return Err(CrosshairProfileError::NotFound(id.to_string()));
        };
        let envelope = CrosshairProfileFileRef {
            version: CROSSHAIR_PROFILE_VERSION,
            profile: found,
        };
        serde_json::to_string_pretty(&envelope)
            .map_err(|e| CrosshairProfileError::InvalidJson(e.to_string()))
    }

    pub fn import_json(
        &mut self,
        raw_json: &str,
    ) -> Result<CrosshairProfile, CrosshairProfileError> {
        let mut prof = parse_crosshair_json(raw_json)?;
        self.flush_dirty_profiles()?;
        let base_id = if prof.id.trim().is_empty() {
            "imported-xhair".to_string()
        } else {
            sanitize_filename_slug(&prof.id)
        };
        prof.id = self.next_available_id(&base_id);
        let clean = prof.sanitized();
        self.persist_profile(&clean)?;
        self.dirty_ids.remove(&clean.id);
        self.active_id = clean.id.clone();
        self.profiles.push(clean.clone());
        Ok(clean)
    }

    fn has_id_or_slug_collision(&self, candidate_id: &str) -> bool {
        let candidate_slug = sanitize_filename_slug(candidate_id);
        self.profiles.iter().any(|p| {
            p.id.eq_ignore_ascii_case(candidate_id)
                || sanitize_filename_slug(&p.id).eq_ignore_ascii_case(&candidate_slug)
        })
    }

    fn next_available_id(&self, base: &str) -> String {
        let slug = sanitize_filename_slug(base);
        if !self.has_id_or_slug_collision(&slug) {
            return slug;
        }
        let mut suffix = 2usize;
        loop {
            let candidate = format!("{slug}-{suffix}");
            if !self.has_id_or_slug_collision(&candidate) {
                return candidate;
            }
            suffix += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!("aimrituals_xhair_{tag}_{nanos}"))
    }

    #[test]
    fn crosshair_profiles_crud_import_export_and_corrupt_recovery_work() {
        let dir = temp_dir("crud");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("broken.json"), "{ invalid json").unwrap();

        let mut mgr = CrosshairProfileManager::load_from_dir(&dir);
        assert_eq!(mgr.list().len(), 6);
        assert!(mgr.list().iter().any(|p| p.id == "xhair-high-contrast"));
        assert_eq!(mgr.startup_warnings().len(), 1);

        let dup = mgr.duplicate("xhair-chevron").expect("duplicate");
        assert!(dup.id.starts_with("xhair-chevron-copy"));
        assert_eq!(mgr.active_id(), dup.id);

        let renamed = mgr
            .rename_active(&dup.id, "My Gold Chevron")
            .expect("rename");
        assert_eq!(renamed.name, "My Gold Chevron");

        let exported = mgr.export_json(&renamed.id).expect("export");
        assert!(exported.contains("\"version\": 1"));
        assert!(exported.contains("My Gold Chevron"));

        let imported = mgr.import_json(&exported).expect("import deduplicates ID");
        assert_ne!(imported.id, renamed.id);

        assert!(mgr.import_json(r#"{"version":99,"profile":{}}"#).is_err());

        mgr.delete(&imported.id).expect("delete imported");
        let reloaded = CrosshairProfileManager::load_from_dir(&dir);
        assert!(reloaded.list().iter().any(|p| p.name == "My Gold Chevron"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn crosshair_manager_flushes_dirty_active_edits_before_switching_or_duplicating() {
        let dir = temp_dir("flush_switch");
        let worker = crate::BackgroundIoWorker::new();
        let mut mgr = CrosshairProfileManager::load_from_dir(&dir);
        mgr.attach_io_worker(worker.clone());

        let edited_id = mgr.active_id().to_string();
        let cfg = CrosshairConfig {
            color: Color::srgb_u8(0x12, 0x34, 0xAB),
            length_px: 19.0,
            ..Default::default()
        };
        mgr.sync_active_from_config(&cfg)
            .expect("sync active crosshair");
        assert!(mgr.has_dirty_active_sync());

        // Switching immediately (without waiting for debounce) must still persist Profile A safely.
        mgr.select_active("xhair-chevron").expect("switch active");
        assert!(!mgr.has_dirty_active_sync());
        worker.flush();

        let reloaded = CrosshairProfileManager::load_from_dir(&dir);
        let saved_a = reloaded
            .list()
            .iter()
            .find(|p| p.id == edited_id)
            .expect("edited profile exists on disk");
        assert_eq!(saved_a.color, "#1234AB");
        assert!((saved_a.length_px - 19.0).abs() < 1e-4);

        let _ = fs::remove_dir_all(&dir);
    }
}
