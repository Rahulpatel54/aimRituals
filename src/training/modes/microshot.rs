use bevy::prelude::*;

use crate::app::states::AppState;
use crate::camera::PlayerCamera;
use crate::targets::components::{MovementPattern, TargetActive, TargetSpec};
use crate::targets::spawning::TargetSpawner;
use crate::training::TrainingModeSet;
use crate::training::difficulty::AdaptiveDifficultyState;
use crate::training::modes::flick::compute_angular_offset_position;
use crate::training::modes::{
    camera_origin_and_forward, fill_active_positions, resolve_mode_params, zone_for_distance_range,
};
use crate::training::session::{SessionConfig, SessionData, SessionStatus, TrainingMode, mode_is};
use crate::world::arena::ArenaConfig;

/// Microshot mode: spawns 1-3 tiny targets tightly clustered around current aim.
pub struct MicroshotPlugin;

impl Plugin for MicroshotPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            maintain_microshot_targets
                .in_set(TrainingModeSet)
                .run_if(in_state(AppState::Training))
                .run_if(mode_is(TrainingMode::Microshot)),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn maintain_microshot_targets(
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
    let needed = params.target_count.clamp(1, 3);
    fill_active_positions(&active_q, &mut occupied_scratch);
    if occupied_scratch.len() >= needed {
        return;
    }

    let (cam_pos, cam_forward) = camera_origin_and_forward(&cam_q, arena.eye_height);
    let ranged_zone = zone_for_distance_range(
        *spawner.zone,
        cam_pos,
        params.spawn_distance_min,
        params.spawn_distance_max,
    );
    let min_sep = (params.target_radius * 3.0).max(0.38);
    let min_sep_sq = min_sep * min_sep;

    while occupied_scratch.len() < needed {
        let mut best_pos = ranged_zone.center();
        let mut best_clearance_sq = -1.0_f32;
        for _ in 0..16 {
            let (candidate, _) = compute_angular_offset_position(
                cam_pos,
                cam_forward,
                &params,
                ranged_zone,
                &mut spawner.rng,
            );
            let nearest_sq = occupied_scratch
                .iter()
                .map(|p| p.distance_squared(candidate))
                .fold(f32::MAX, f32::min);
            if occupied_scratch.is_empty() || nearest_sq >= min_sep_sq {
                best_pos = candidate;
                break;
            }
            if nearest_sq > best_clearance_sq {
                best_clearance_sq = nearest_sq;
                best_pos = candidate;
            }
        }

        spawner.spawn(TargetSpec {
            position: best_pos,
            radius: params.target_radius,
            lifetime: None,
            pattern: MovementPattern::Static,
            alternate_color: false,
            despawn_on_hit: true,
        });
        occupied_scratch.push(best_pos);
    }
}
