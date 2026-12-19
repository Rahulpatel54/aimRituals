use serde::{Deserialize, Serialize};

/// Supported game sensitivity scales.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GameId {
    Valorant,
    CounterStrike2,
    ApexLegends,
    Overwatch2,
    KovaaksGeneric,
    AimlabsGeneric,
    RobloxGeneric,
    MinecraftJava,
    GenericCm360,
}

/// Static definition of a supported game's sensitivity and FOV convention.
#[derive(Debug, Clone)]
pub struct GameDefinition {
    pub id: GameId,
    pub display_name: &'static str,
    /// Degrees of yaw per mouse count at `sensitivity = 1.0` (`None` for direct cm/360).
    pub yaw_deg_per_count: Option<f64>,
    pub default_fov_h: f64,
    pub default_sensitivity: f64,
    pub notes: &'static str,
}

/// Player-configured sensitivity and FOV profile.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UserProfile {
    pub id: String,
    pub name: String,
    pub game_id: GameId,
    pub dpi: u32,
    pub game_sensitivity: f64,
    pub cm_360: f64,
    pub horizontal_fov: f64,
    pub use_direct_cm360: bool,
}

impl UserProfile {
    /// Creates a calibrated default profile for a given game with exact `cm/360`.
    pub fn default_for_game(game_id: GameId) -> Self {
        let dpi = 800;
        let (id, name, game_sensitivity, horizontal_fov, use_direct_cm360) = match game_id {
            GameId::Valorant => ("valorant-default", "Valorant Default", 0.35, 103.0, false),
            GameId::CounterStrike2 => ("cs2-default", "CS2 Default", 1.0, 106.26, false),
            GameId::ApexLegends => ("apex-default", "Apex Legends Default", 1.2, 110.0, false),
            GameId::Overwatch2 => ("ow2-default", "Overwatch 2 Default", 4.0, 103.0, false),
            GameId::KovaaksGeneric => (
                "kovaaks-default",
                "KovaaK's (Quake/Source)",
                1.0,
                103.0,
                false,
            ),
            GameId::AimlabsGeneric => ("aimlabs-default", "Aimlabs (Generic)", 0.5, 103.0, false),
            GameId::RobloxGeneric => ("roblox-default", "Roblox (Generic)", 0.1, 90.0, false),
            GameId::MinecraftJava => (
                "minecraft-java-default",
                "Minecraft (Java)",
                50.0,
                90.0,
                false,
            ),
            GameId::GenericCm360 => ("generic-40cm", "Generic 40 cm/360", 1.0, 103.0, true),
        };
        let cm_360 = if use_direct_cm360 {
            40.0
        } else {
            crate::calibration::converters::game_sens_to_cm360(game_id, dpi, game_sensitivity, 40.0)
        };
        Self {
            id: id.to_string(),
            name: name.to_string(),
            game_id,
            dpi,
            game_sensitivity,
            cm_360,
            horizontal_fov,
            use_direct_cm360,
        }
    }
}
