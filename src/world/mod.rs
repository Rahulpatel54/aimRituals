pub mod arena;
pub mod entity_fast;

use bevy::asset::load_internal_asset;
use bevy::prelude::*;
use bevy::shader::Shader;

use crate::app::states::AppState;
use crate::core::performance::PerformanceSettings;
use arena::{
    ARENA_FAST_SHADER_HANDLE, ArenaConfig, ArenaCustomization, ArenaFastMaterial,
    SKY_BACKDROP_SHADER_HANDLE, SkyBackdropMaterial, handle_training_arena_hotkeys, setup_arena,
    sync_arena_appearance, sync_arena_enclosure_layout, sync_sky_position,
};
use entity_fast::{ENTITY_FAST_SHADER_HANDLE, EntityFastMaterial};

/// Plugin responsible for the lightweight Option B analytical arena, solid skybox, and entity materials.
pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        let config = ArenaConfig::default();
        let spawn_zone = config.default_spawn_zone();

        load_internal_asset!(
            app,
            ARENA_FAST_SHADER_HANDLE,
            "arena_fast.wesl",
            Shader::from_wesl
        );
        load_internal_asset!(
            app,
            SKY_BACKDROP_SHADER_HANDLE,
            "sky_backdrop.wesl",
            Shader::from_wesl
        );
        load_internal_asset!(
            app,
            ENTITY_FAST_SHADER_HANDLE,
            "entity_fast.wesl",
            Shader::from_wesl
        );

        app.add_plugins((
            MaterialPlugin::<ArenaFastMaterial>::default(),
            MaterialPlugin::<SkyBackdropMaterial>::default(),
            MaterialPlugin::<EntityFastMaterial>::default(),
        ))
        .insert_resource(config)
        .insert_resource(spawn_zone)
        .init_resource::<ArenaCustomization>()
        .add_systems(Startup, setup_arena)
        .add_systems(
            Update,
            (
                handle_training_arena_hotkeys.run_if(in_state(AppState::Training)),
                sync_arena_appearance.run_if(
                    |c: Res<ArenaCustomization>,
                     cfg: Res<ArenaConfig>,
                     p: Res<PerformanceSettings>| {
                        c.is_changed() || cfg.is_changed() || p.is_changed()
                    },
                ),
                sync_arena_enclosure_layout.run_if(
                    |c: Res<ArenaCustomization>, cfg: Res<ArenaConfig>| {
                        c.is_changed() || cfg.is_changed()
                    },
                ),
                sync_sky_position.run_if(in_state(AppState::Training)),
            )
                .chain(),
        );
    }
}
