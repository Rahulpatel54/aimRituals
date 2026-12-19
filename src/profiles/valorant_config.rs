//! Parser and local discovery for Windows VALORANT `RiotUserSettings.ini` files.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const MAX_INI_BYTES: u64 = 512 * 1024;
const MAX_SCAN_DEPTH: usize = 4;
const INI_FILENAME: &str = "RiotUserSettings.ini";
const SENS_KEY: &str = "EAresFloatSettingName::MouseSensitivity";
const ZOOMED_SENS_KEY: &str = "EAresFloatSettingName::MouseSensitivityZoomed";

/// Sensitivity values extracted from a local VALORANT `RiotUserSettings.ini` file.
#[derive(Debug, Clone, PartialEq)]
pub struct ValorantLocalConfig {
    pub mouse_sensitivity: f64,
    pub zoomed_sensitivity: Option<f64>,
    pub source_path: PathBuf,
}

/// Parses `EAresFloatSettingName::MouseSensitivity` (and optional zoomed multiplier) from INI text.
pub fn parse_riot_user_settings_ini(contents: &str) -> Option<(f64, Option<f64>)> {
    let mut mouse_sens: Option<f64> = None;
    let mut zoomed_sens: Option<f64> = None;

    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty()
            || line.starts_with(';')
            || line.starts_with('#')
            || line.starts_with('[')
        {
            continue;
        }
        let Some((raw_key, raw_val)) = line.split_once('=') else {
            continue;
        };
        let key = raw_key.trim();
        let val_str = raw_val.trim();

        if key.eq_ignore_ascii_case(SENS_KEY) {
            if let Ok(parsed) = val_str.parse::<f64>()
                && parsed.is_finite()
                && (0.001..=100.0).contains(&parsed)
            {
                mouse_sens = Some(parsed);
            }
        } else if key.eq_ignore_ascii_case(ZOOMED_SENS_KEY)
            && let Ok(parsed) = val_str.parse::<f64>()
            && parsed.is_finite()
            && (0.01..=10.0).contains(&parsed)
        {
            zoomed_sens = Some(parsed);
        }
    }

    mouse_sens.map(|sens| (sens, zoomed_sens))
}

fn collect_ini_candidates(dir: &Path, depth: usize, out: &mut Vec<(SystemTime, PathBuf)>) {
    if depth > MAX_SCAN_DEPTH {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_dir() {
            collect_ini_candidates(&path, depth + 1, out);
        } else if ft.is_file()
            && path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case(INI_FILENAME))
        {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.len() > MAX_INI_BYTES {
                continue;
            }
            let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            out.push((modified, path));
        }
    }
}

/// Finds and parses the newest valid `RiotUserSettings.ini` under a given VALORANT `Config` root.
pub fn find_local_valorant_config_under(config_root: &Path) -> Option<ValorantLocalConfig> {
    if !config_root.is_dir() {
        return None;
    }

    let mut candidates = Vec::new();
    collect_ini_candidates(config_root, 0, &mut candidates);
    // Prefer the most recently modified RiotUserSettings.ini across Riot ID subfolders.
    candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

    for (_, path) in candidates {
        let Ok(contents) = fs::read_to_string(&path) else {
            continue;
        };
        if let Some((mouse_sensitivity, zoomed_sensitivity)) =
            parse_riot_user_settings_ini(&contents)
        {
            return Some(ValorantLocalConfig {
                mouse_sensitivity,
                zoomed_sensitivity,
                source_path: path,
            });
        }
    }

    None
}

fn resolve_valorant_config_root() -> Option<PathBuf> {
    let local_app_data = std::env::var_os("LOCALAPPDATA")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(dirs::data_local_dir)?;
    Some(local_app_data.join("VALORANT").join("Saved").join("Config"))
}

/// Searches `%LOCALAPPDATA%\VALORANT\Saved\Config` for the active `RiotUserSettings.ini`.
pub fn load_local_valorant_config() -> Result<ValorantLocalConfig, String> {
    let root = resolve_valorant_config_root().ok_or_else(|| {
        "Could not locate Windows %LOCALAPPDATA% directory on this system.".to_string()
    })?;
    find_local_valorant_config_under(&root).ok_or_else(|| {
        format!(
            "No local VALORANT config with {SENS_KEY} found under {}. Launch VALORANT once or enter sensitivity manually.",
            root.display()
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_exact_mouse_sensitivity_ignoring_ads_and_zoomed_keys() {
        let sample = r#"
[/Script/ShooterGame.ShooterGameUserSettings]
bShouldLetterbox=False

[ShooterGame.AresGameUserSettings]
; Commented setting should be ignored:
; EAresFloatSettingName::MouseSensitivity=9.999
EAresFloatSettingName::MouseSensitivityADS=1.000000
EAresFloatSettingName::MouseSensitivityZoomed=0.850000
EAresFloatSettingName::MouseSensitivity=0.353000
"#;
        let parsed = parse_riot_user_settings_ini(sample).expect("valid sensitivity line");
        assert!((parsed.0 - 0.353).abs() < 1e-9);
        assert_eq!(parsed.1, Some(0.85));
    }

    #[test]
    fn rejects_invalid_or_missing_sensitivity_entries() {
        assert!(parse_riot_user_settings_ini("[Empty]\nFoo=Bar\n").is_none());
        assert!(
            parse_riot_user_settings_ini("EAresFloatSettingName::MouseSensitivity=0.0\n").is_none()
        );
        assert!(
            parse_riot_user_settings_ini("EAresFloatSettingName::MouseSensitivity=nan\n").is_none()
        );
    }

    #[test]
    fn discovers_newest_valid_ini_under_config_tree() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!("aimrituals_valo_cfg_{nanos}"));
        let older_dir = root.join("1111-ap").join("Windows");
        let newer_dir = root.join("2222-na").join("WindowsClient");
        let empty_dir = root.join("3333-eu").join("GameUserSettings");
        fs::create_dir_all(&older_dir).unwrap();
        fs::create_dir_all(&newer_dir).unwrap();
        fs::create_dir_all(&empty_dir).unwrap();

        fs::write(
            older_dir.join(INI_FILENAME),
            "EAresFloatSettingName::MouseSensitivity=0.40\n",
        )
        .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(25));
        fs::write(
            newer_dir.join(INI_FILENAME),
            "EAresFloatSettingName::MouseSensitivity=0.285\n",
        )
        .unwrap();
        fs::write(empty_dir.join(INI_FILENAME), "[Other]\nFoo=1\n").unwrap();

        let found = find_local_valorant_config_under(&root).expect("should find newer valid ini");
        assert!((found.mouse_sensitivity - 0.285).abs() < 1e-9);
        assert_eq!(found.source_path, newer_dir.join(INI_FILENAME));

        let _ = fs::remove_dir_all(&root);
    }
}
