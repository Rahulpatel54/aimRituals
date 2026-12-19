pub mod game_definitions;
pub mod manager;
pub mod models;
pub mod valorant_config;

use bevy::prelude::*;

use manager::ProfileManager;

/// Plugin providing game sensitivity definitions and user profile management.
pub struct ProfilesPlugin;

impl Plugin for ProfilesPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ProfileManager::load_default());
    }
}
