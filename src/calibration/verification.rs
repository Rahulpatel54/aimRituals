use thiserror::Error;

pub const MIN_DPI: u32 = 100;
pub const MAX_DPI: u32 = 25_600;
pub const MIN_CM360: f64 = 5.0;
pub const MAX_CM360: f64 = 200.0;
pub const WARN_LOW_CM360: f64 = 10.0;
pub const WARN_HIGH_CM360: f64 = 100.0;
pub const MIN_FOV_H: f64 = 60.0;
pub const MAX_FOV_H: f64 = 130.0;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum CalibrationError {
    #[error("DPI {0} is out of valid range ({MIN_DPI}..={MAX_DPI})")]
    InvalidDpi(u32),
    #[error("cm/360 {0:.2} is out of valid range ({MIN_CM360}..={MAX_CM360})")]
    InvalidCm360(f64),
    #[error("game sensitivity {0} must be finite and greater than 0")]
    InvalidSensitivity(f64),
    #[error("horizontal FOV {0:.1} is out of valid range ({MIN_FOV_H}..={MAX_FOV_H})")]
    InvalidFov(f64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalibrationWarning {
    VeryHighSensitivity,
    VeryLowSensitivity,
}

/// Zero-allocation stack flag set of extreme sensitivity warnings.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CalibrationWarnings {
    pub very_high_sensitivity: bool,
    pub very_low_sensitivity: bool,
}

impl CalibrationWarnings {
    #[inline]
    pub const fn is_empty(self) -> bool {
        !self.very_high_sensitivity && !self.very_low_sensitivity
    }

    #[inline]
    pub const fn len(self) -> usize {
        self.very_high_sensitivity as usize + self.very_low_sensitivity as usize
    }

    #[inline]
    pub fn iter(self) -> impl Iterator<Item = CalibrationWarning> {
        self.very_high_sensitivity
            .then_some(CalibrationWarning::VeryHighSensitivity)
            .into_iter()
            .chain(
                self.very_low_sensitivity
                    .then_some(CalibrationWarning::VeryLowSensitivity),
            )
    }
}

/// Validates calibration inputs and returns any non-fatal extreme-value warnings.
pub fn validate_calibration_inputs(
    dpi: u32,
    game_sensitivity: f64,
    cm_360: f64,
    horizontal_fov: f64,
    use_direct_cm360: bool,
) -> Result<CalibrationWarnings, CalibrationError> {
    if !(MIN_DPI..=MAX_DPI).contains(&dpi) {
        return Err(CalibrationError::InvalidDpi(dpi));
    }

    if !use_direct_cm360 && (!game_sensitivity.is_finite() || game_sensitivity <= 0.0) {
        return Err(CalibrationError::InvalidSensitivity(game_sensitivity));
    }

    if !cm_360.is_finite() || !(MIN_CM360..=MAX_CM360).contains(&cm_360) {
        return Err(CalibrationError::InvalidCm360(cm_360));
    }

    if !horizontal_fov.is_finite() || !(MIN_FOV_H..=MAX_FOV_H).contains(&horizontal_fov) {
        return Err(CalibrationError::InvalidFov(horizontal_fov));
    }

    let mut warnings = CalibrationWarnings::default();
    if cm_360 < WARN_LOW_CM360 {
        warnings.very_high_sensitivity = true;
    } else if cm_360 > WARN_HIGH_CM360 {
        warnings.very_low_sensitivity = true;
    }

    Ok(warnings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_inputs_and_warns_on_extremes() {
        assert_eq!(
            validate_calibration_inputs(0, 1.0, 40.0, 103.0, false),
            Err(CalibrationError::InvalidDpi(0))
        );
        assert_eq!(
            validate_calibration_inputs(800, 0.0, 40.0, 103.0, false),
            Err(CalibrationError::InvalidSensitivity(0.0))
        );
        assert_eq!(
            validate_calibration_inputs(800, 1.0, 2.0, 103.0, true),
            Err(CalibrationError::InvalidCm360(2.0))
        );
        assert_eq!(
            validate_calibration_inputs(800, 1.0, 40.0, 150.0, false),
            Err(CalibrationError::InvalidFov(150.0))
        );

        let warn_fast = validate_calibration_inputs(800, 1.0, 7.5, 103.0, true).unwrap();
        assert_eq!(
            warn_fast.iter().collect::<Vec<_>>(),
            vec![CalibrationWarning::VeryHighSensitivity]
        );

        let warn_slow = validate_calibration_inputs(800, 1.0, 120.0, 103.0, true).unwrap();
        assert_eq!(
            warn_slow.iter().collect::<Vec<_>>(),
            vec![CalibrationWarning::VeryLowSensitivity]
        );
    }
}
