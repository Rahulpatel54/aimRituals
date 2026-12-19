use bevy::prelude::*;

use crate::app::states::AppState;
use crate::camera::PlayerCamera;
use crate::targets::components::{TargetActive, TargetSpec};
use crate::targets::spawning::{TargetSpawner, random_point_in_zone};
use crate::training::TrainingModeSet;
use crate::training::difficulty::{AdaptiveDifficultyState, build_movement_pattern_with_bob};
use crate::training::modes::{
    camera_origin_and_forward, fill_active_positions, resolve_mode_params, zone_for_distance_range,
};
use crate::training::session::{SessionConfig, SessionData, SessionStatus, TrainingMode, mode_is};
use crate::world::arena::ArenaConfig;

/// Strafeshot mode: dynamic clicking on dodging AD-AD strafing spheres (with optional vertical bob).
pub struct StrafeshotPlugin;

impl Plugin for StrafeshotPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            maintain_strafeshot_targets
                .in_set(TrainingModeSet)
                .run_if(in_state(AppState::Training))
                .run_if(mode_is(TrainingMode::Strafeshot)),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn maintain_strafeshot_targets(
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
    let needed = params.target_count.clamp(1, 6);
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
    let min_sep = (params.target_radius * 3.0).max(0.75);

    while occupied_scratch.len() < needed {
        let idx = occupied_scratch.len();
        let pos = random_point_in_zone(
            ranged_zone,
            params.target_radius,
            &occupied_scratch,
            min_sep,
            &mut spawner.rng,
        );
        let sign = if idx.is_multiple_of(2) { 1.0 } else { -1.0 };
        let phase = spawner.rng.range_f32(0.0, std::f32::consts::TAU);
        let pattern = build_movement_pattern_with_bob(
            params.tracking_pattern,
            params.target_speed,
            params.direction_change_interval,
            phase,
            sign,
            params.strafe_vertical_bob,
        );

        spawner.spawn(TargetSpec {
            position: pos,
            radius: params.target_radius,
            lifetime: None,
            pattern,
            alternate_color: !idx.is_multiple_of(2),
            despawn_on_hit: true,
        });
        occupied_scratch.push(pos);
    }
}
