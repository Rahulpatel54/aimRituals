use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::calibration::sensitivity::calibrate_from_profile;
use crate::calibration::verification::CalibrationError;
use crate::profiles::models::{GameId, UserProfile};

/// Schema version embedded in every persisted `%APPDATA%/AimRituals/profiles/*.json` file.
pub const PROFILE_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedProfileFile {
    pub version: u32,
    pub profile: UserProfile,
}

#[derive(Serialize)]
struct SavedProfileFileRef<'a> {
    version: u32,
    profile: &'a UserProfile,
}

#[derive(Debug, Error)]
pub enum ProfileError {
    #[error("profile with id '{0}' already exists")]
    DuplicateId(String),
    #[error("profile with id '{0}' was not found")]
    NotFound(String),
    #[error("cannot delete the last remaining profile")]
    CannotDeleteLastProfile,
    #[error(transparent)]
    InvalidCalibration(#[from] CalibrationError),
    #[error("invalid profile JSON: {0}")]
    InvalidJson(String),
    #[error("unsupported profile format version: {0}")]
    UnsupportedVersion(u32),
    #[error("filesystem error: {0}")]
    Io(String),
}

/// Resolves `%APPDATA%/AimRituals/profiles` (falling back to `./profiles`).
pub fn resolve_profiles_dir() -> PathBuf {
    crate::resolve_app_data_dir().join("profiles")
}

fn default_preset_profiles() -> Vec<UserProfile> {
    vec![
        UserProfile::default_for_game(GameId::Valorant),
        UserProfile::default_for_game(GameId::CounterStrike2),
        UserProfile::default_for_game(GameId::ApexLegends),
        UserProfile::default_for_game(GameId::Overwatch2),
        UserProfile::default_for_game(GameId::KovaaksGeneric),
        UserProfile::default_for_game(GameId::AimlabsGeneric),
        UserProfile::default_for_game(GameId::RobloxGeneric),
        UserProfile::default_for_game(GameId::MinecraftJava),
        UserProfile::default_for_game(GameId::GenericCm360),
    ]
}

#[inline]
fn sanitize_profile_filename(raw: &str) -> String {
    crate::sanitize_filename_slug(raw, "profile")
}

#[inline]
fn slugify_id(raw: &str) -> String {
    crate::slugify_id(raw, "imported-profile")
}

fn write_profile_atomic(
    final_path: &Path,
    tmp_path: &Path,
    profile: &UserProfile,
) -> Result<(), ProfileError> {
    let wrapped = SavedProfileFileRef {
        version: PROFILE_SCHEMA_VERSION,
        profile,
    };
    let json =
        serde_json::to_string_pretty(&wrapped).map_err(|e| ProfileError::Io(e.to_string()))?;
    crate::atomic_write_bytes(final_path, tmp_path, json.as_bytes())
        .map_err(|e| ProfileError::Io(e.to_string()))
}

fn save_profile_to_dir(dir: &Path, profile: &UserProfile) -> Result<PathBuf, ProfileError> {
    let safe_id = sanitize_profile_filename(&profile.id);
    let final_path = dir.join(format!("{safe_id}.json"));
    let tmp_path = dir.join(format!("{safe_id}.json.tmp"));
    write_profile_atomic(&final_path, &tmp_path, profile)?;
    Ok(final_path)
}

fn remove_file_if_exists(path: &Path) -> Result<(), ProfileError> {
    if path.exists() {
        fs::remove_file(path).map_err(|e| ProfileError::Io(e.to_string()))?;
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ProfileJsonPayload {
    Wrapped(SavedProfileFile),
    Bare(UserProfile),
}

fn parse_profile_json_payload(raw: &str) -> Result<UserProfile, ProfileError> {
    match serde_json::from_str::<ProfileJsonPayload>(raw)
        .map_err(|e| ProfileError::InvalidJson(e.to_string()))?
    {
        ProfileJsonPayload::Wrapped(wrapped) => {
            if wrapped.version != PROFILE_SCHEMA_VERSION {
                return Err(ProfileError::UnsupportedVersion(wrapped.version));
            }
            Ok(wrapped.profile)
        }
        ProfileJsonPayload::Bare(profile) => Ok(profile),
    }
}

/// Manages user sensitivity profiles, persisted under `%APPDATA%/AimRituals/profiles/*.json`.
#[derive(Resource, Debug, Clone)]
pub struct ProfileManager {
    profiles: Vec<UserProfile>,
    active_id: String,
    profiles_dir: Option<PathBuf>,
    file_paths: HashMap<String, PathBuf>,
    startup_warnings: Vec<String>,
    io_worker: Option<crate::BackgroundIoWorker>,
}

impl Default for ProfileManager {
    fn default() -> Self {
        let default_profiles = default_preset_profiles();
        let active_id = default_profiles[0].id.clone();
        Self {
            profiles: default_profiles,
            active_id,
            profiles_dir: None,
            file_paths: HashMap::new(),
            startup_warnings: Vec::new(),
            io_worker: None,
        }
    }
}

impl ProfileManager {
    /// Loads profiles from `%APPDATA%/AimRituals/profiles/*.json`, seeding defaults if empty.
    pub fn load_default() -> Self {
        Self::from_dir(resolve_profiles_dir())
    }

    /// Loads profiles from an explicit directory (isolated for unit tests).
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
                        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
                        .collect();
                    paths.sort();

                    for path in paths {
                        match fs::read_to_string(&path) {
                            Ok(raw) => match parse_profile_json_payload(&raw) {
                                Ok(mut profile) => {
                                    if let Ok((cal, _)) = calibrate_from_profile(&profile)
                                        && seen_ids.insert(profile.id.clone())
                                    {
                                        profile.cm_360 = cal.cm_360;
                                        file_paths.insert(profile.id.clone(), path);
                                        loaded.push(profile);
                                    } else {
                                        let msg = format!(
                                            "Skipped invalid calibration or duplicate profile at {}",
                                            path.display()
                                        );
                                        tracing::warn!("{msg}");
                                        warnings.push(msg);
                                    }
                                }
                                Err(err) => {
                                    let msg = format!(
                                        "Skipped corrupt profile JSON {}: {err}",
                                        path.display()
                                    );
                                    tracing::error!("{msg}");
                                    warnings.push(msg);
                                }
                            },
                            Err(err) => {
                                let msg =
                                    format!("Failed reading profile {}: {err}", path.display());
                                tracing::error!("{msg}");
                                warnings.push(msg);
                            }
                        }
                    }
                }
                Err(err) => {
                    let msg = format!("Failed listing profiles in {}: {err}", dir.display());
                    tracing::error!("{msg}");
                    warnings.push(msg);
                }
            },
            Err(err) => {
                let msg = format!(
                    "Unable to initialize profiles folder {}: {err}",
                    dir.display()
                );
                tracing::error!("{msg}");
                warnings.push(msg);
            }
        }

        if loaded.is_empty() {
            loaded = default_preset_profiles();
            for prof in &loaded {
                match save_profile_to_dir(&dir, prof) {
                    Ok(saved_path) => {
                        file_paths.insert(prof.id.clone(), saved_path);
                    }
                    Err(err) => {
                        let msg = format!("Could not write default profile '{}': {err}", prof.id);
                        tracing::error!("{msg}");
                        warnings.push(msg);
                        break;
                    }
                }
            }
        } else {
            loaded.sort_by(|a, b| {
                let a_val = a.id == "valorant-default";
                let b_val = b.id == "valorant-default";
                b_val.cmp(&a_val).then_with(|| a.name.cmp(&b.name))
            });
        }

        let active_id = loaded[0].id.clone();
        tracing::info!(
            dir = %dir.display(),
            count = loaded.len(),
            "Initialized profile manager"
        );
        Self {
            profiles: loaded,
            active_id,
            profiles_dir: Some(dir),
            file_paths,
            startup_warnings: warnings,
            io_worker: None,
        }
    }

    pub fn list(&self) -> &[UserProfile] {
        &self.profiles
    }

    pub fn startup_warnings(&self) -> &[String] {
        &self.startup_warnings
    }

    pub fn active_id(&self) -> &str {
        &self.active_id
    }

    pub fn active_profile(&self) -> Option<&UserProfile> {
        self.profiles.iter().find(|p| p.id == self.active_id)
    }

    pub fn select_active(&mut self, id: &str) -> Result<(), ProfileError> {
        if !self.profiles.iter().any(|p| p.id == id) {
            return Err(ProfileError::NotFound(id.to_string()));
        }
        self.active_id = id.to_string();
        Ok(())
    }

    pub fn attach_io_worker(&mut self, worker: crate::BackgroundIoWorker) {
        self.io_worker = Some(worker);
    }

    fn has_id_or_slug_collision(&self, id: &str) -> bool {
        let slug = sanitize_profile_filename(id);
        self.profiles.iter().any(|p| {
            p.id.eq_ignore_ascii_case(id)
                || sanitize_profile_filename(&p.id).eq_ignore_ascii_case(&slug)
        })
    }

    fn persist_profile(&mut self, profile: &UserProfile) -> Result<(), ProfileError> {
        if let Some(dir) = &self.profiles_dir {
            let safe_id = sanitize_profile_filename(&profile.id);
            let final_path = dir.join(format!("{safe_id}.json"));
            let tmp_path = dir.join(format!("{safe_id}.json.tmp"));
            let prev_path = self.file_paths.get(&profile.id).cloned();
            if let Some(ref worker) = self.io_worker {
                let snapshot = profile.clone();
                let write_final = final_path.clone();
                let stale = prev_path.filter(|p| p != &final_path);
                worker.enqueue_keyed(format!("profile:{}", profile.id), move || {
                    write_profile_atomic(&write_final, &tmp_path, &snapshot)
                        .map_err(|e| format!("Failed saving {}: {e}", write_final.display()))?;
                    if let Some(old_path) = stale {
                        remove_file_if_exists(&old_path)
                            .map_err(|e| format!("Failed removing {}: {e}", old_path.display()))?;
                    }
                    Ok(())
                });
                self.file_paths.insert(profile.id.clone(), final_path);
            } else {
                write_profile_atomic(&final_path, &tmp_path, profile)?;
                if let Some(old_path) = prev_path
                    && old_path != final_path
                {
                    let _ = remove_file_if_exists(&old_path);
                }
                self.file_paths.insert(profile.id.clone(), final_path);
            }
        }
        Ok(())
    }

    pub fn create(&mut self, mut profile: UserProfile) -> Result<(), ProfileError> {
        if self.has_id_or_slug_collision(&profile.id) {
            return Err(ProfileError::DuplicateId(profile.id));
        }
        let (cal, _) = calibrate_from_profile(&profile)?;
        profile.cm_360 = cal.cm_360;
        self.persist_profile(&profile)?;
        self.profiles.push(profile);
        Ok(())
    }

    pub fn edit(&mut self, mut updated: UserProfile) -> Result<(), ProfileError> {
        let (cal, _) = calibrate_from_profile(&updated)?;
        updated.cm_360 = cal.cm_360;
        if !self.profiles.iter().any(|p| p.id == updated.id) {
            return Err(ProfileError::NotFound(updated.id));
        }
        self.persist_profile(&updated)?;
        if let Some(slot) = self.profiles.iter_mut().find(|p| p.id == updated.id) {
            *slot = updated;
        }
        Ok(())
    }

    pub fn duplicate(
        &mut self,
        source_id: &str,
        new_id: String,
        new_name: String,
    ) -> Result<(), ProfileError> {
        if self.has_id_or_slug_collision(&new_id) {
            return Err(ProfileError::DuplicateId(new_id));
        }
        let mut cloned = self
            .profiles
            .iter()
            .find(|p| p.id == source_id)
            .ok_or_else(|| ProfileError::NotFound(source_id.to_string()))?
            .clone();
        cloned.id = new_id;
        cloned.name = new_name;
        self.persist_profile(&cloned)?;
        self.profiles.push(cloned);
        Ok(())
    }

    pub fn delete(&mut self, id: &str) -> Result<(), ProfileError> {
        if self.profiles.len() <= 1 {
            return Err(ProfileError::CannotDeleteLastProfile);
        }
        let idx = self
            .profiles
            .iter()
            .position(|p| p.id == id)
            .ok_or_else(|| ProfileError::NotFound(id.to_string()))?;
        if let Some(dir) = &self.profiles_dir {
            let fallback = dir.join(format!("{}.json", sanitize_profile_filename(id)));
            let path = self.file_paths.get(id).cloned().unwrap_or(fallback);
            if let Some(ref worker) = self.io_worker {
                worker.enqueue_keyed(format!("profile:{id}"), move || {
                    remove_file_if_exists(&path)
                        .map_err(|e| format!("Failed removing {}: {e}", path.display()))
                });
            } else {
                remove_file_if_exists(&path)?;
            }
        }
        self.file_paths.remove(id);
        self.profiles.remove(idx);
        if self.active_id == id {
            self.active_id = self.profiles[0].id.clone();
        }
        Ok(())
    }

    /// Exports one profile as versioned pretty-printed JSON.
    pub fn export_profile_json(&self, id: &str) -> Result<String, ProfileError> {
        let prof = self
            .profiles
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| ProfileError::NotFound(id.to_string()))?;
        let wrapped = SavedProfileFileRef {
            version: PROFILE_SCHEMA_VERSION,
            profile: prof,
        };
        serde_json::to_string_pretty(&wrapped).map_err(|e| ProfileError::InvalidJson(e.to_string()))
    }

    /// Imports a profile from JSON (`SavedProfileFile` or bare `UserProfile`), deduplicating IDs cleanly.
    pub fn import_profile_json(&mut self, raw_json: &str) -> Result<UserProfile, ProfileError> {
        let mut prof = parse_profile_json_payload(raw_json)?;
        if prof.name.trim().is_empty() {
            prof.name = "Imported Profile".to_string();
        } else {
            prof.name = prof.name.trim().to_string();
        }
        let base_id = if prof.id.trim().is_empty() {
            slugify_id(&prof.name)
        } else {
            slugify_id(&prof.id)
        };
        let mut candidate_id = base_id.clone();
        let mut suffix = 2usize;
        while self.has_id_or_slug_collision(&candidate_id) {
            candidate_id = format!("{base_id}-{suffix}");
            suffix += 1;
        }
        prof.id = candidate_id;

        let (cal, _) = calibrate_from_profile(&prof)?;
        prof.cm_360 = cal.cm_360;
        self.persist_profile(&prof)?;
        self.profiles.push(prof.clone());
        Ok(prof)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn profile_crud_and_active_selection_work() {
        let mut mgr = ProfileManager::default();
        assert_eq!(mgr.active_profile().unwrap().game_id, GameId::Valorant);

        let mut custom = UserProfile::default_for_game(GameId::ApexLegends);
        custom.id = "my-apex".to_string();
        custom.name = "My Apex".to_string();
        mgr.create(custom.clone()).unwrap();
        mgr.select_active("my-apex").unwrap();
        assert_eq!(mgr.active_profile().unwrap().name, "My Apex");

        mgr.duplicate(
            "my-apex",
            "my-apex-copy".to_string(),
            "Apex Copy".to_string(),
        )
        .unwrap();
        assert!(mgr.list().iter().any(|p| p.id == "my-apex-copy"));

        let mut edited = custom;
        edited.dpi = 1600;
        mgr.edit(edited).unwrap();
        assert_eq!(mgr.active_profile().unwrap().dpi, 1600);

        mgr.delete("my-apex").unwrap();
        assert_ne!(mgr.active_id(), "my-apex");
    }

    #[test]
    fn profile_persistence_import_export_and_corrupt_recovery_work() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos());
        let dir = std::env::temp_dir().join(format!("aimrituals_prof_test_{nonce}"));
        let _ = fs::remove_dir_all(&dir);

        {
            let mut mgr = ProfileManager::from_dir(dir.clone());
            assert_eq!(mgr.list().len(), 9);
            let json = mgr.export_profile_json("valorant-default").unwrap();
            assert!(json.contains("\"version\": 1"));

            let imported = mgr.import_profile_json(&json).unwrap();
            assert_eq!(imported.id, "valorant-default-2");
            assert_eq!(mgr.list().len(), 10);

            assert!(mgr.import_profile_json("{ bad json").is_err());
        }

        // Write corrupt JSON file and confirm reload tolerates it cleanly.
        fs::write(dir.join("broken.json"), "{ invalid json").unwrap();
        let reloaded = ProfileManager::from_dir(dir.clone());
        assert_eq!(reloaded.list().len(), 10);
        assert!(!reloaded.startup_warnings().is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}
