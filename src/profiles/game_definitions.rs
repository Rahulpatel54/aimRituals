use crate::calibration::converters::{
    YAW_AIMLABS_GENERIC, YAW_APEX, YAW_CS2, YAW_KOVAAKS_GENERIC, YAW_OVERWATCH2,
    YAW_ROBLOX_GENERIC, YAW_VALORANT,
};
use crate::profiles::models::{GameDefinition, GameId};

/// Bundled game sensitivity definitions.
pub const GAME_DEFINITIONS: &[GameDefinition] = &[
    GameDefinition {
        id: GameId::Valorant,
        display_name: "Valorant",
        yaw_deg_per_count: Some(YAW_VALORANT),
        default_fov_h: 103.0,
        default_sensitivity: 0.35,
        notes: "Matches standard in-game VALORANT sensitivity.",
    },
    GameDefinition {
        id: GameId::CounterStrike2,
        display_name: "Counter-Strike 2",
        yaw_deg_per_count: Some(YAW_CS2),
        default_fov_h: 106.26,
        default_sensitivity: 1.0,
        notes: "Matches standard Counter-Strike 2 mouse sensitivity.",
    },
    GameDefinition {
        id: GameId::ApexLegends,
        display_name: "Apex Legends",
        yaw_deg_per_count: Some(YAW_APEX),
        default_fov_h: 110.0,
        default_sensitivity: 1.2,
        notes: "Matches standard Apex Legends hipfire sensitivity.",
    },
    GameDefinition {
        id: GameId::Overwatch2,
        display_name: "Overwatch 2",
        yaw_deg_per_count: Some(YAW_OVERWATCH2),
        default_fov_h: 103.0,
        default_sensitivity: 4.0,
        notes: "Matches in-game Overwatch 2 sensitivity percentage.",
    },
    GameDefinition {
        id: GameId::KovaaksGeneric,
        display_name: "KovaaK's",
        yaw_deg_per_count: Some(YAW_KOVAAKS_GENERIC),
        default_fov_h: 103.0,
        default_sensitivity: 1.0,
        notes: "Matches standard KovaaK's Quake/Source sensitivity scale.",
    },
    GameDefinition {
        id: GameId::AimlabsGeneric,
        display_name: "Aimlabs",
        yaw_deg_per_count: Some(YAW_AIMLABS_GENERIC),
        default_fov_h: 103.0,
        default_sensitivity: 0.5,
        notes: "Matches generic Aimlabs sensitivity scale.",
    },
    GameDefinition {
        id: GameId::RobloxGeneric,
        display_name: "Roblox (Generic)",
        yaw_deg_per_count: Some(YAW_ROBLOX_GENERIC),
        default_fov_h: 90.0,
        default_sensitivity: 0.1,
        notes: "Matches default Roblox camera sensitivity; custom experiences may differ.",
    },
    GameDefinition {
        id: GameId::MinecraftJava,
        display_name: "Minecraft (Java Edition)",
        yaw_deg_per_count: None,
        default_fov_h: 90.0,
        default_sensitivity: 50.0,
        notes: "Matches Minecraft Java Edition mouse slider (0-200%).",
    },
    GameDefinition {
        id: GameId::GenericCm360,
        display_name: "Direct Distance (cm/360)",
        yaw_deg_per_count: None,
        default_fov_h: 103.0,
        default_sensitivity: 1.0,
        notes: "Sets physical mouse travel distance for a full 360-degree turn.",
    },
];

/// Looks up a bundled [`GameDefinition`] by [`GameId`].
pub fn find_game_definition(id: GameId) -> Option<&'static GameDefinition> {
    GAME_DEFINITIONS.iter().find(|def| def.id == id)
}
