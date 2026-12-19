use bevy::prelude::*;

use crate::app::states::AppState;
use crate::camera::PlayerCamera;
use crate::targets::components::{MovementPattern, TargetActive, TargetSpec};
use crate::targets::spawning::{TargetSpawner, random_point_in_zone};
use crate::training::TrainingModeSet;
use crate::training::difficulty::AdaptiveDifficultyState;
use crate::training::modes::{
    camera_origin_and_forward, fill_active_positions, resolve_mode_params, zone_for_distance_range,
};
use crate::training::session::{SessionConfig, SessionData, SessionStatus, TrainingMode, mode_is};
use crate::world::arena::ArenaConfig;

/// Static Clicking mode: maintains 1-10 non-overlapping stationary spheres cleanly.
pub struct StaticClickingPlugin;

impl Plugin for StaticClickingPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            maintain_static_targets
                .in_set(TrainingModeSet)
                .run_if(in_state(AppState::Training))
                .run_if(mode_is(TrainingMode::StaticClicking)),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn maintain_static_targets(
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
    let min_sep = (params.target_radius * 3.0).max(0.5);

    while occupied_scratch.len() < needed {
        let pos = random_point_in_zone(
            ranged_zone,
            params.target_radius,
            &occupied_scratch,
            min_sep,
            &mut spawner.rng,
        );
        spawner.spawn(TargetSpec {
            position: pos,
            radius: params.target_radius,
            lifetime: None,
            pattern: MovementPattern::Static,
            alternate_color: false,
            despawn_on_hit: true,
        });
        occupied_scratch.push(pos);
    }
}
