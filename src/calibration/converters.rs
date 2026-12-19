use crate::calibration::cm360::{cm360_to_dpc, linear_yaw_to_cm360};
use crate::profiles::models::GameId;

/// Valorant yaw scale: 0.07 degrees per mouse count at sensitivity 1.0.
pub const YAW_VALORANT: f64 = 0.07;
/// Counter-Strike 2 / Source engine yaw scale: 0.022 degrees per mouse count.
pub const YAW_CS2: f64 = 0.022;
/// Apex Legends yaw scale: 0.022 degrees per mouse count.
pub const YAW_APEX: f64 = 0.022;
/// Overwatch 2 yaw scale: 0.0066 degrees per mouse count.
pub const YAW_OVERWATCH2: f64 = 0.0066;
/// KovaaK's Quake/Source default yaw scale: 0.022 degrees per mouse count.
pub const YAW_KOVAAKS_GENERIC: f64 = 0.022;
/// Aimlabs generic base yaw scale: 0.05 degrees per mouse count.
pub const YAW_AIMLABS_GENERIC: f64 = 0.05;
/// Roblox generic camera yaw scale: 0.39783 degrees per mouse count (experience-dependent).
pub const YAW_ROBLOX_GENERIC: f64 = 0.39783;

/// Returns the linear yaw scale (`deg/count` at sensitivity `1.0`), or `None` for non-linear/direct scales.
pub const fn linear_yaw_for_game(game: GameId) -> Option<f64> {
    match game {
        GameId::Valorant => Some(YAW_VALORANT),
        GameId::CounterStrike2 => Some(YAW_CS2),
        GameId::ApexLegends => Some(YAW_APEX),
        GameId::Overwatch2 => Some(YAW_OVERWATCH2),
        GameId::KovaaksGeneric => Some(YAW_KOVAAKS_GENERIC),
        GameId::AimlabsGeneric => Some(YAW_AIMLABS_GENERIC),
        GameId::RobloxGeneric => Some(YAW_ROBLOX_GENERIC),
        GameId::MinecraftJava | GameId::GenericCm360 => None,
    }
}

pub fn valorant_to_cm360(dpi: u32, sensitivity: f64) -> f64 {
    linear_yaw_to_cm360(dpi, sensitivity, YAW_VALORANT)
}

pub fn cs2_to_cm360(dpi: u32, sensitivity: f64) -> f64 {
    linear_yaw_to_cm360(dpi, sensitivity, YAW_CS2)
}

pub fn apex_to_cm360(dpi: u32, sensitivity: f64) -> f64 {
    linear_yaw_to_cm360(dpi, sensitivity, YAW_APEX)
}

pub fn overwatch2_to_cm360(dpi: u32, sensitivity: f64) -> f64 {
    linear_yaw_to_cm360(dpi, sensitivity, YAW_OVERWATCH2)
}

pub fn kovaaks_to_cm360(dpi: u32, sensitivity: f64) -> f64 {
    linear_yaw_to_cm360(dpi, sensitivity, YAW_KOVAAKS_GENERIC)
}

pub fn aimlabs_to_cm360(dpi: u32, sensitivity: f64) -> f64 {
    linear_yaw_to_cm360(dpi, sensitivity, YAW_AIMLABS_GENERIC)
}

pub fn roblox_to_cm360(dpi: u32, sensitivity: f64) -> f64 {
    linear_yaw_to_cm360(dpi, sensitivity, YAW_ROBLOX_GENERIC)
}

/// Minecraft Java Edition cubic sensitivity curve:
/// `DPC = 1.2 * (0.003 * sensitivity + 0.2)^3` (where `sensitivity` is the 0..=200% slider).
pub fn minecraft_java_to_cm360(dpi: u32, sensitivity: f64) -> f64 {
    let f = 0.003 * sensitivity + 0.2;
    let dpc = 1.2 * f * f * f;
    let counts_per_360 = 360.0 / dpc;
    (counts_per_360 / f64::from(dpi)) * crate::calibration::cm360::CM_PER_INCH
}

/// Converts a game-specific sensitivity + DPI into `cm/360`.
/// For [`GameId::GenericCm360`], `direct_cm_360` is returned unchanged.
pub fn game_sens_to_cm360(
    game: GameId,
    dpi: u32,
    game_sensitivity: f64,
    direct_cm_360: f64,
) -> f64 {
    if let Some(yaw) = linear_yaw_for_game(game) {
        return linear_yaw_to_cm360(dpi, game_sensitivity, yaw);
    }
    match game {
        GameId::MinecraftJava => minecraft_java_to_cm360(dpi, game_sensitivity),
        GameId::GenericCm360 => direct_cm_360,
        _ => direct_cm_360,
    }
}

/// Converts physical `cm/360` + target DPI back into a game's native sensitivity value.
/// For [`GameId::GenericCm360`], `cm_360` is returned unchanged.
pub fn cm360_to_game_sens(game: GameId, dpi: u32, cm_360: f64) -> f64 {
    let safe_dpi = dpi.max(1);
    let safe_cm = if cm_360.is_finite() {
        cm_360.max(0.01)
    } else {
        40.0
    };
    if game == GameId::GenericCm360 {
        return safe_cm;
    }
    let dpc = cm360_to_dpc(safe_dpi, safe_cm);
    if let Some(yaw) = linear_yaw_for_game(game) {
        return dpc / yaw;
    }
    match game {
        GameId::MinecraftJava => ((dpc / 1.2).cbrt() - 0.2) / 0.003,
        _ => safe_cm,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verified_game_conversions_match_expected_cm360() {
        // Valorant: 800 DPI, 0.35 sens -> ~46.653 cm/360
        let val_cm = valorant_to_cm360(800, 0.35);
        assert!((val_cm - 46.6531).abs() < 1e-2);

        // CS2 / Apex: 800 DPI, 1.0 sens -> ~51.955 cm/360
        let cs_cm = cs2_to_cm360(800, 1.0);
        assert!((cs_cm - 51.9545).abs() < 1e-2);
        assert!((apex_to_cm360(800, 1.0) - cs_cm).abs() < 1e-9);

        // Overwatch 2: 800 DPI, 4.0 sens -> ~43.295 cm/360
        let ow_cm = overwatch2_to_cm360(800, 4.0);
        assert!((ow_cm - 43.2955).abs() < 1e-2);

        // Aimlabs generic: 800 DPI, 1.0 sens -> ~22.86 cm/360
        let al_cm = aimlabs_to_cm360(800, 1.0);
        assert!((al_cm - 22.86).abs() < 1e-2);

        // Roblox generic: 800 DPI, 0.1 sens -> ~28.73 cm/360
        let rbx_cm = roblox_to_cm360(800, 0.1);
        assert!((rbx_cm - 28.7309).abs() < 1e-2);

        // Minecraft Java: 800 DPI, 100% slider -> DPC = 1.2 * (0.5)^3 = 0.15 -> ~7.62 cm/360
        let mc_cm = minecraft_java_to_cm360(800, 100.0);
        assert!((mc_cm - 7.62).abs() < 1e-2);
    }

    #[test]
    fn round_trip_cm360_to_game_sens_matches_all_games() {
        let games = [
            (GameId::Valorant, 0.35),
            (GameId::CounterStrike2, 1.0),
            (GameId::ApexLegends, 1.2),
            (GameId::Overwatch2, 4.0),
            (GameId::KovaaksGeneric, 1.0),
            (GameId::AimlabsGeneric, 0.5),
            (GameId::RobloxGeneric, 0.1),
            (GameId::MinecraftJava, 100.0),
            (GameId::GenericCm360, 42.5),
        ];

        for (game, sens) in games {
            let cm = game_sens_to_cm360(game, 800, sens, sens);
            let inv = cm360_to_game_sens(game, 800, cm);
            assert!(
                (inv - sens).abs() < 1e-5,
                "round-trip failed for {game:?}: expected {sens}, got {inv}"
            );
        }

        // Cross-game conversion check: Valorant 0.35 @ 800 DPI -> Roblox @ 800 DPI
        let val_cm = valorant_to_cm360(800, 0.35);
        let rbx_sens = cm360_to_game_sens(GameId::RobloxGeneric, 800, val_cm);
        assert!((roblox_to_cm360(800, rbx_sens) - val_cm).abs() < 1e-6);
    }
}
