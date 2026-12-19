//! Standalone interactive cm/360 sensitivity converter state and DTO builder.

use crate::calibration::cm360::{CM_PER_INCH, cm360_to_counts_per_360, cm360_to_dpc};
use crate::calibration::converters::{cm360_to_game_sens, game_sens_to_cm360, linear_yaw_for_game};
use crate::calibration::verification::{MAX_DPI, MIN_DPI};
use crate::profiles::game_definitions::{GAME_DEFINITIONS, find_game_definition};
use crate::profiles::models::{GameId, UserProfile};

use super::dtos::{ConverterDto, ConverterEquivDto};
/// Rust-side interactive state for the built-in `cm/360` Sensitivity Converter.
#[derive(Debug, Clone)]
pub struct ConverterState {
    pub tab_active: bool,
    pub src_game: GameId,
    pub dst_game: GameId,
    pub src_sens: f64,
    pub src_dpi: u32,
    pub dst_dpi: u32,
}

impl Default for ConverterState {
    fn default() -> Self {
        Self {
            tab_active: false,
            src_game: GameId::Valorant,
            dst_game: GameId::RobloxGeneric,
            src_sens: 0.35,
            src_dpi: 800,
            dst_dpi: 800,
        }
    }
}

impl ConverterState {
    pub fn sync_from_profile(&mut self, profile: &UserProfile) {
        self.src_dpi = profile.dpi.clamp(MIN_DPI, MAX_DPI);
        self.dst_dpi = self.src_dpi;
        if profile.use_direct_cm360 || profile.game_id == GameId::GenericCm360 {
            self.src_game = GameId::GenericCm360;
            self.src_sens = profile.cm_360.clamp(0.5, 500.0);
        } else {
            self.src_game = profile.game_id;
            self.src_sens = profile.game_sensitivity.clamp(0.0001, 500.0);
        }
        if self.dst_game == GameId::GenericCm360 || self.dst_game == self.src_game {
            self.dst_game = if self.src_game == GameId::Valorant {
                GameId::CounterStrike2
            } else {
                GameId::Valorant
            };
        }
    }

    pub fn compute_cm360(&self) -> f64 {
        let dpi = self.src_dpi.clamp(MIN_DPI, MAX_DPI);
        let sens = if self.src_sens.is_finite() {
            self.src_sens.clamp(0.0001, 500.0)
        } else {
            0.35
        };
        game_sens_to_cm360(self.src_game, dpi, sens, sens).clamp(0.1, 2_000.0)
    }

    pub fn resolved_target_sens(&self) -> (f64, f64) {
        let cm = self.compute_cm360();
        let dst_dpi = self.dst_dpi.clamp(MIN_DPI, MAX_DPI);
        let dst_game = if self.dst_game == GameId::GenericCm360 {
            GameId::Valorant
        } else {
            self.dst_game
        };
        (cm, cm360_to_game_sens(dst_game, dst_dpi, cm))
    }
}

fn pace_class_label(cm: f64) -> &'static str {
    if cm < 20.0 {
        "Very Fast"
    } else if cm < 30.0 {
        "Fast / Agile"
    } else if cm < 45.0 {
        "Balanced"
    } else if cm < 65.0 {
        "Tactical Precision"
    } else {
        "Low-Sens Arm Aim"
    }
}

pub fn build_converter_dto(state: &ConverterState) -> ConverterDto {
    let dst_game = if state.dst_game == GameId::GenericCm360 {
        GameId::Valorant
    } else {
        state.dst_game
    };
    let src_dpi = state.src_dpi.clamp(MIN_DPI, MAX_DPI);
    let dst_dpi = state.dst_dpi.clamp(MIN_DPI, MAX_DPI);
    let src_sens = if state.src_sens.is_finite() {
        state.src_sens.clamp(0.0001, 500.0)
    } else {
        0.35
    };
    let cm_360 =
        game_sens_to_cm360(state.src_game, src_dpi, src_sens, src_sens).clamp(0.1, 2_000.0);
    let in_360 = cm_360 / CM_PER_INCH;
    let dst_sens = cm360_to_game_sens(dst_game, dst_dpi, cm_360);
    let dpc = cm360_to_dpc(dst_dpi, cm_360);
    let counts_360 = cm360_to_counts_per_360(dst_dpi, cm_360);
    let edpi = if state.src_game == GameId::GenericCm360 {
        f64::from(dst_dpi) * dst_sens
    } else {
        f64::from(src_dpi) * src_sens
    };

    let src_scale_tag = match linear_yaw_for_game(state.src_game) {
        Some(yaw) => format!("yaw = {yaw}"),
        None if state.src_game == GameId::MinecraftJava => "cubic curve".to_string(),
        None => "direct cm/360".to_string(),
    };

    let src_def = find_game_definition(state.src_game);
    let dst_def = find_game_definition(dst_game);
    let note = if dst_game == GameId::RobloxGeneric || state.src_game == GameId::RobloxGeneric {
        dst_def
            .filter(|_| dst_game == GameId::RobloxGeneric)
            .or(src_def)
            .map(|d| d.notes)
            .unwrap_or("")
    } else {
        src_def.map(|d| d.notes).unwrap_or("")
    };

    let mut warnings = Vec::new();
    if dst_game == GameId::MinecraftJava && !(0.0..=200.0).contains(&dst_sens) {
        warnings.push(format!(
            "Equivalent Minecraft Java slider ({dst_sens:.1}%) sits outside vanilla 0–200% at {dst_dpi} DPI."
        ));
    }
    if !(5.0..=120.0).contains(&cm_360) {
        warnings.push(format!(
            "Extreme turn distance ({cm_360:.1} cm/360) sits outside common 5–120 cm/360 ranges."
        ));
    }
    let warning = (!warnings.is_empty()).then(|| warnings.join(" "));

    let equivalents = GAME_DEFINITIONS
        .iter()
        .filter(|g| g.id != GameId::GenericCm360)
        .map(|g| ConverterEquivDto {
            game_id: g.id,
            game_name: g.display_name,
            sensitivity: cm360_to_game_sens(g.id, dst_dpi, cm_360),
            is_cubic_pct: g.id == GameId::MinecraftJava,
            is_target: g.id == dst_game,
        })
        .collect();

    ConverterDto {
        tab_active: state.tab_active,
        src_game: state.src_game,
        dst_game,
        src_sens,
        src_dpi,
        dst_dpi,
        dst_game_name: dst_def.map(|d| d.display_name).unwrap_or("Unknown"),
        dst_sens,
        dst_is_cubic_pct: dst_game == GameId::MinecraftJava,
        cm_360,
        in_360,
        edpi,
        dpc,
        counts_360,
        src_scale_tag,
        pace_label: pace_class_label(cm_360),
        note,
        warning,
        equivalents,
    }
}
