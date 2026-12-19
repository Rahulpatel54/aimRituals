use bevy::prelude::*;

use crate::app::states::AppState;
use crate::camera::PlayerCamera;
use crate::targets::components::{MovementPattern, TargetActive, TargetSpec};
use crate::targets::spawning::TargetSpawner;
use crate::training::TrainingModeSet;
use crate::training::difficulty::AdaptiveDifficultyState;
use crate::training::modes::flick::compute_angular_offset_position;
use crate::training::modes::{
    any_active_target, camera_origin_and_forward, resolve_mode_params, zone_for_distance_range,
};
use crate::training::session::{SessionConfig, SessionData, SessionStatus, TrainingMode, mode_is};
use crate::world::arena::ArenaConfig;

/// Reflex Shot mode: spawns timed reaction orbs that expire if missed too long.
pub struct ReflexShotPlugin;

impl Plugin for ReflexShotPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            maintain_reflex_target
                .in_set(TrainingModeSet)
                .run_if(in_state(AppState::Training))
                .run_if(mode_is(TrainingMode::ReflexShot)),
        );
    }
}

fn maintain_reflex_target(
    config: Res<SessionConfig>,
    adaptive: Option<Res<AdaptiveDifficultyState>>,
    session: Res<SessionData>,
    arena: Res<ArenaConfig>,
    mut spawner: TargetSpawner,
    cam_q: Query<&Transform, With<PlayerCamera>>,
    active_q: Query<&TargetActive>,
) {
    if session.status != SessionStatus::Active || any_active_target(&active_q) {
        return;
    }

    let params = resolve_mode_params(&config, adaptive.as_deref());
    let (cam_pos, cam_forward) = camera_origin_and_forward(&cam_q, arena.eye_height);
    let ranged_zone = zone_for_distance_range(
        *spawner.zone,
        cam_pos,
        params.spawn_distance_min,
        params.spawn_distance_max,
    );
    let (pos, _) = compute_angular_offset_position(
        cam_pos,
        cam_forward,
        &params,
        ranged_zone,
        &mut spawner.rng,
    );

    spawner.spawn(TargetSpec {
        position: pos,
        radius: params.target_radius,
        lifetime: Some(params.target_lifetime_secs.clamp(0.40, 2.20)),
        pattern: MovementPattern::Static,
        alternate_color: true,
        despawn_on_hit: true,
    });
}
