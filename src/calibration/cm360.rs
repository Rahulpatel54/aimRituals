/// Centimeters per inch conversion constant.
pub const CM_PER_INCH: f64 = 2.54;

/// Computes total mouse counts required for one full 360-degree rotation.
///
/// Formula: `C_360 = DPI * (cm_360 / 2.54)`
pub fn cm360_to_counts_per_360(dpi: u32, cm_360: f64) -> f64 {
    f64::from(dpi) * (cm_360 / CM_PER_INCH)
}

/// Computes degrees of camera rotation per single mouse count.
///
/// Formula: `DPC = 360.0 / C_360`
pub fn counts_per_360_to_dpc(counts_per_360: f64) -> f64 {
    360.0 / counts_per_360
}

/// Computes degrees per mouse count directly from DPI and `cm/360`.
pub fn cm360_to_dpc(dpi: u32, cm_360: f64) -> f64 {
    let c360 = cm360_to_counts_per_360(dpi, cm_360);
    counts_per_360_to_dpc(c360)
}

/// Computes radians per mouse count from DPI and `cm/360`.
pub fn cm360_to_radians_per_count(dpi: u32, cm_360: f64) -> f64 {
    cm360_to_dpc(dpi, cm_360).to_radians()
}

/// Computes `cm/360` for any game with a linear yaw scale (`deg_per_count` at sens = 1.0).
pub fn linear_yaw_to_cm360(dpi: u32, game_sensitivity: f64, yaw_deg_per_count: f64) -> f64 {
    let dpc = game_sensitivity * yaw_deg_per_count;
    let counts_per_360 = 360.0 / dpc;
    (counts_per_360 / f64::from(dpi)) * CM_PER_INCH
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cm360_and_dpc_match_reference_example() {
        // Reference: DPI = 800, cm/360 = 40 -> C_360 = 12598.425..., DPC = 0.028575...
        let c360 = cm360_to_counts_per_360(800, 40.0);
        assert!((c360 - 12_598.425_196_85).abs() < 1e-4);

        let dpc = cm360_to_dpc(800, 40.0);
        assert!((dpc - 0.028_575_0).abs() < 1e-5);

        // 100 counts should rotate ~2.858 degrees.
        assert!((100.0 * dpc - 2.857_5).abs() < 1e-3);
    }

    #[test]
    fn doubling_dpi_halves_dpc_for_same_cm360() {
        let dpc_400 = cm360_to_dpc(400, 35.0);
        let dpc_800 = cm360_to_dpc(800, 35.0);
        assert!((dpc_400 - 2.0 * dpc_800).abs() < 1e-9);
    }
}
