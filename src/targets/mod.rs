pub mod components;
pub mod events;
pub mod hit_detection;
pub mod lifecycle;
pub mod movement;
pub mod spawning;

use bevy::prelude::*;

use crate::app::states::AppState;
use crate::camera::CameraUpdateSet;
use crate::core::performance::PerformanceSettings;
use crate::input::InputCollectionSet;
use components::{ActiveTrainingClock, TargetEntityPool, TargetRng};
use events::{
    ShotFiredEvent, TargetExpiredEvent, TargetHitEvent, TargetMissEvent, TargetSpawnedEvent,
};
use hit_detection::handle_fire_input;
use lifecycle::{advance_active_training_clock, clear_all_targets, expire_targets};
use movement::move_active_targets;
use spawning::{init_target_assets, sync_performance_render_settings};

/// Shared ECS plugin managing target spawning, movement patterns, lifecycle, and hit detection.
pub struct TargetPlugin;

impl Plugin for TargetPlugin {
    fn build(&self, app: &mut App) {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0xA1F0_9E37_79B9_7F4A, |d| d.as_nanos() as u64);

        app.insert_resource(TargetRng::new(seed))
            .init_resource::<TargetEntityPool>()
            .init_resource::<ActiveTrainingClock>()
            .add_message::<TargetHitEvent>()
            .add_message::<TargetMissEvent>()
            .add_message::<TargetSpawnedEvent>()
            .add_message::<TargetExpiredEvent>()
            .add_message::<ShotFiredEvent>()
            .add_systems(Startup, init_target_assets)
            .add_systems(OnEnter(AppState::MainMenu), clear_all_targets)
            .add_systems(OnEnter(AppState::History), clear_all_targets)
            .add_systems(OnEnter(AppState::Results), clear_all_targets)
            .add_systems(
                Update,
                (
                    sync_performance_render_settings.run_if(
                        |p: Res<PerformanceSettings>,
                         a: Option<Res<crate::world::arena::ArenaCustomization>>| {
                            p.is_changed() || a.is_some_and(|res| res.is_changed())
                        },
                    ),
                    (
                        advance_active_training_clock,
                        move_active_targets,
                        handle_fire_input
                            .after(InputCollectionSet)
                            .after(CameraUpdateSet),
                        expire_targets,
                    )
                        .chain()
                        .run_if(in_state(AppState::Training)),
                ),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::PlayerCamera;
    use crate::input::mouse::MouseFrameInput;
    use crate::targets::components::{MovementPattern, TargetActive, TargetAssets, TargetSpec};
    use crate::targets::spawning::spawn_target;
    use crate::world::arena::ArenaConfig;
    use bevy::ecs::message::Messages;

    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        let zone = ArenaConfig::default().default_spawn_zone();
        app.insert_resource(zone)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(50),
            ))
            .insert_resource(MouseFrameInput::default())
            .insert_resource(ButtonInput::<KeyCode>::default())
            .insert_resource(TargetRng::new(42))
            .insert_resource(TargetAssets {
                unit_sphere_mesh: Handle::default(),
                primary_material: Handle::default(),
                secondary_material: Handle::default(),
            })
            .init_resource::<ActiveTrainingClock>()
            .add_message::<TargetHitEvent>()
            .add_message::<TargetMissEvent>()
            .add_message::<TargetSpawnedEvent>()
            .add_message::<TargetExpiredEvent>()
            .add_message::<ShotFiredEvent>()
            .add_systems(
                Update,
                (
                    advance_active_training_clock,
                    move_active_targets,
                    handle_fire_input,
                    expire_targets,
                )
                    .chain(),
            );

        app.world_mut().spawn((
            Transform::from_translation(Vec3::new(0.0, 1.7, 6.0))
                .looking_at(Vec3::new(0.0, 1.7, -6.0), Vec3::Y),
            PlayerCamera,
        ));
        app
    }

    fn spawn_test_target(app: &mut App, spec: TargetSpec) -> Entity {
        let world = app.world_mut();
        let assets = world.resource::<TargetAssets>().clone();
        let mut entity = Entity::PLACEHOLDER;
        world.resource_scope(|world, mut rng: Mut<TargetRng>| {
            let mut system_state = bevy::ecs::system::SystemState::<(
                Commands,
                MessageWriter<TargetSpawnedEvent>,
            )>::new(world);
            let (mut commands, mut writer) = system_state
                .get_mut(world)
                .expect("valid target spawn system params");
            entity = spawn_target(&mut commands, &assets, &mut rng, &mut writer, 0.0, spec);
            system_state.apply(world);
        });
        entity
    }

    #[test]
    fn simultaneous_targets_hit_nearest_without_duplicates_and_miss_when_empty() {
        let mut app = test_app();

        // Spawn near and far collinear targets along camera forward ray.
        let near_entity = spawn_test_target(
            &mut app,
            TargetSpec {
                position: Vec3::new(0.0, 1.7, -4.0),
                radius: 0.45,
                ..default()
            },
        );
        let far_entity = spawn_test_target(
            &mut app,
            TargetSpec {
                position: Vec3::new(0.0, 1.7, -10.0),
                radius: 0.45,
                ..default()
            },
        );

        // Click 1: hits nearer target only.
        app.world_mut()
            .resource_mut::<MouseFrameInput>()
            .left_just_pressed = true;
        app.update();

        let hits: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<TargetHitEvent>>()
            .drain()
            .collect();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].entity, near_entity);
        assert!(
            !app.world()
                .get::<TargetActive>(near_entity)
                .is_some_and(|a| a.0)
        );
        assert!(
            app.world()
                .get::<TargetActive>(far_entity)
                .is_some_and(|a| a.0)
        );

        // Click 2: hits farther target cleanly, no duplicate hit on near target.
        app.world_mut()
            .resource_mut::<MouseFrameInput>()
            .left_just_pressed = true;
        app.update();

        let hits2: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<TargetHitEvent>>()
            .drain()
            .collect();
        assert_eq!(hits2.len(), 1);
        assert_eq!(hits2[0].entity, far_entity);

        // Click 3 (no active targets): emits miss event and zero hit events.
        app.world_mut()
            .resource_mut::<MouseFrameInput>()
            .left_just_pressed = true;
        app.update();

        assert!(
            app.world()
                .resource::<Messages<TargetHitEvent>>()
                .is_empty()
        );
        let misses = app
            .world_mut()
            .resource_mut::<Messages<TargetMissEvent>>()
            .drain()
            .count();
        assert_eq!(misses, 1);
    }

    #[test]
    fn moving_target_can_be_hit_after_motion_and_timed_target_expires() {
        let mut app = test_app();

        // Warm up frame 0 (initializes manual delta clock on frame 1+).
        app.update();

        // Spawn moving target offset to X=-1.0 moving +20 m/s toward center crosshair (after 50ms -> X=0.0).
        let moving_entity = spawn_test_target(
            &mut app,
            TargetSpec {
                position: Vec3::new(-1.0, 1.7, -6.0),
                radius: 0.45,
                lifetime: None,
                pattern: MovementPattern::Linear {
                    velocity: Vec3::new(20.0, 0.0, 0.0),
                },
                alternate_color: false,
                despawn_on_hit: true,
            },
        );
        // Also spawn a timed off-center target that should expire cleanly after 40ms.
        let timed_entity = spawn_test_target(
            &mut app,
            TargetSpec {
                position: Vec3::new(3.0, 1.7, -6.0),
                radius: 0.45,
                lifetime: Some(0.04),
                pattern: MovementPattern::Static,
                alternate_color: true,
                despawn_on_hit: true,
            },
        );

        // Step 50ms + click: moving_entity reaches center crosshair and gets hit; timed_entity expires.
        app.world_mut()
            .resource_mut::<MouseFrameInput>()
            .left_just_pressed = true;
        app.update();

        let hits: Vec<_> = app
            .world()
            .resource::<Messages<TargetHitEvent>>()
            .iter_current_update_messages()
            .copied()
            .collect();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].entity, moving_entity);

        let expired: Vec<_> = app
            .world()
            .resource::<Messages<TargetExpiredEvent>>()
            .iter_current_update_messages()
            .copied()
            .collect();
        assert_eq!(expired.len(), 1);
        assert_eq!(expired[0].entity, timed_entity);
    }
}
