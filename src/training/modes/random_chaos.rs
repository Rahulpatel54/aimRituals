use bevy::prelude::*;

use crate::app::states::AppState;
use crate::camera::PlayerCamera;
use crate::targets::components::{MovementPattern, TargetActive, TargetSpec};
use crate::targets::spawning::{TargetSpawner, random_point_in_zone};
use crate::training::TrainingModeSet;
use crate::training::difficulty::{
    AdaptiveDifficultyState, TrackingMovementKind, build_movement_pattern_with_bob,
};
use crate::training::modes::{
    camera_origin_and_forward, fill_active_positions, resolve_mode_params, zone_for_distance_range,
};
use crate::training::session::{SessionConfig, SessionData, SessionStatus, TrainingMode, mode_is};
use crate::world::arena::ArenaConfig;

/// Random Chaos mode: randomizes pattern, size, speed, and occasional timed expiry per orb.
pub struct RandomChaosPlugin;

impl Plugin for RandomChaosPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            maintain_random_chaos_targets
                .in_set(TrainingModeSet)
                .run_if(in_state(AppState::Training))
                .run_if(mode_is(TrainingMode::RandomChaos)),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn maintain_random_chaos_targets(
    config: Res<SessionConfig>,
    adaptive: Option<Res<AdaptiveDifficultyState>>,
    session: Res<SessionData>,
    arena: Res<ArenaConfig>,
    mut spawner: TargetSpawner,
    cam_q: Query<&Transform, With<PlayerCamera>>,
    active_q: Query<(&Transform, &TargetActive)>,
    mut occupied_scratch: Local<Vec<Vec3>>,
) {
    if session.status != SessionStatus::Active {
        return;
    }

    let params = resolve_mode_params(&config, adaptive.as_deref());
    let needed = params.target_count.clamp(1, 10);
    fill_active_positions(&active_q, &mut occupied_scratch);
    if occupied_scratch.len() >= needed {
        return;
    }

    let (cam_pos, _) = camera_origin_and_forward(&cam_q, arena.eye_height);
    let ranged_zone = zone_for_distance_range(
        *spawner.zone,
        cam_pos,
        params.spawn_distance_min,
        params.spawn_distance_max,
    );

    while occupied_scratch.len() < needed {
        let radius = (params.target_radius * spawner.rng.range_f32(0.72, 1.32)).clamp(0.14, 0.85);
        let min_sep = (radius * 3.0).max(0.65);
        let pos = random_point_in_zone(
            ranged_zone,
            radius,
            &occupied_scratch,
            min_sep,
            &mut spawner.rng,
        );

        let kind_roll = (spawner.rng.next_u64() as usize) % 7;
        let pattern = if kind_roll == 0 {
            MovementPattern::Static
        } else {
            let kinds = TrackingMovementKind::ALL;
            let kind = kinds[(kind_roll - 1) % kinds.len()];
            let speed = (params.target_speed * spawner.rng.range_f32(0.65, 1.35)).clamp(0.8, 9.0);
            let interval = (params.direction_change_interval * spawner.rng.range_f32(0.75, 1.35))
                .clamp(0.25, 3.0);
            let phase = spawner.rng.range_f32(0.0, std::f32::consts::TAU);
            let sign = if spawner.rng.next_u64().is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
            let bob = spawner.rng.range_f32(0.0, 0.65);
            build_movement_pattern_with_bob(kind, speed, interval, phase, sign, bob)
        };

        let lifetime = if spawner.rng.next_u64().is_multiple_of(4) {
            Some(params.target_lifetime_secs.clamp(0.8, 3.0))
        } else {
            None
        };

        let alternate_color = spawner.rng.next_u64().is_multiple_of(2);

        spawner.spawn(TargetSpec {
            position: pos,
            radius,
            lifetime,
            pattern,
            alternate_color,
            despawn_on_hit: true,
        });
        occupied_scratch.push(pos);
    }
}
