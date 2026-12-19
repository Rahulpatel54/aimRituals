use bevy::prelude::*;

use crate::calibration::cm360::{cm360_to_dpc, cm360_to_radians_per_count};
use crate::calibration::converters::game_sens_to_cm360;
use crate::calibration::verification::{
    CalibrationError, CalibrationWarnings, validate_calibration_inputs,
};
use crate::profiles::manager::ProfileManager;
use crate::profiles::models::UserProfile;

/// Active calibrated sensitivity resource consumed by the FPS camera controller.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct CalibratedSensitivity {
    pub dpi: u32,
    pub cm_360: f64,
    pub degrees_per_count: f64,
    pub radians_per_count: f32,
    pub radians_per_count_f64: f64,
    pub horizontal_fov_deg: f64,
}

impl Default for CalibratedSensitivity {
    fn default() -> Self {
        let dpi = 800;
        let cm_360 = 40.0;
        let radians_per_count_f64 = cm360_to_radians_per_count(dpi, cm_360);
        Self {
            dpi,
            cm_360,
            degrees_per_count: cm360_to_dpc(dpi, cm_360),
            radians_per_count: radians_per_count_f64 as f32,
            radians_per_count_f64,
            horizontal_fov_deg: 103.0,
        }
    }
}

/// Computes a [`CalibratedSensitivity`] from a [`UserProfile`], validating all inputs.
pub fn calibrate_from_profile(
    profile: &UserProfile,
) -> Result<(CalibratedSensitivity, CalibrationWarnings), CalibrationError> {
    let effective_cm_360 = if profile.use_direct_cm360 {
        profile.cm_360
    } else {
        game_sens_to_cm360(
            profile.game_id,
            profile.dpi,
            profile.game_sensitivity,
            profile.cm_360,
        )
    };

    let warnings = validate_calibration_inputs(
        profile.dpi,
        profile.game_sensitivity,
        effective_cm_360,
        profile.horizontal_fov,
        profile.use_direct_cm360,
    )?;

    let degrees_per_count = cm360_to_dpc(profile.dpi, effective_cm_360);
    let radians_per_count_f64 = degrees_per_count.to_radians();
    let radians_per_count = radians_per_count_f64 as f32;

    Ok((
        CalibratedSensitivity {
            dpi: profile.dpi,
            cm_360: effective_cm_360,
            degrees_per_count,
            radians_per_count,
            radians_per_count_f64,
            horizontal_fov_deg: profile.horizontal_fov,
        },
        warnings,
    ))
}

/// Synchronizes [`CalibratedSensitivity`] whenever [`ProfileManager`] changes.
pub fn sync_calibration_from_active_profile(
    profiles: Res<ProfileManager>,
    mut calibrated: ResMut<CalibratedSensitivity>,
) {
    if !profiles.is_changed() {
        return;
    }

    let Some(active) = profiles.active_profile() else {
        return;
    };

    match calibrate_from_profile(active) {
        Ok((next, warnings)) => {
            if *calibrated != next {
                *calibrated = next;
                for warning in warnings.iter() {
                    tracing::warn!(?warning, profile = %active.name, "Extreme calibration setting");
                }
                tracing::info!(
                    profile = %active.name,
                    dpi = next.dpi,
                    cm_360 = format_args!("{:.2}", next.cm_360),
                    dpc = format_args!("{:.5}", next.degrees_per_count),
                    fov_h = next.horizontal_fov_deg,
                    "Sensitivity calibration updated"
                );
            }
        }
        Err(err) => {
            tracing::error!(profile = %active.name, error = %err, "Failed to apply profile calibration");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::models::GameId;

    #[test]
    fn changing_fov_does_not_change_physical_dpc() {
        let mut p1 = UserProfile::default_for_game(GameId::Valorant);
        p1.horizontal_fov = 90.0;

        let mut p2 = p1.clone();
        p2.horizontal_fov = 120.0;

        let (cal1, _) = calibrate_from_profile(&p1).unwrap();
        let (cal2, _) = calibrate_from_profile(&p2).unwrap();

        assert!((cal1.degrees_per_count - cal2.degrees_per_count).abs() < 1e-12);
        assert!((cal1.radians_per_count - cal2.radians_per_count).abs() < 1e-12);
        assert!((cal1.radians_per_count_f64 - cal2.radians_per_count_f64).abs() < 1e-15);
    }

    #[test]
    fn valorant_035_at_800_dpi_matches_exact_degrees_and_cm360() {
        let profile = UserProfile::default_for_game(GameId::Valorant);
        let (cal, warnings) = calibrate_from_profile(&profile).unwrap();
        assert!(warnings.is_empty());
        assert!((cal.degrees_per_count - 0.0245).abs() < 1e-12);
        assert!((cal.cm_360 - (914.4 / (800.0 * 0.35 * 0.07))).abs() < 1e-12);
        assert!((cal.radians_per_count_f64 - 0.0245_f64.to_radians()).abs() < 1e-15);
    }
}
