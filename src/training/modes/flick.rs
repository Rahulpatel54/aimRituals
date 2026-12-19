use bevy::prelude::*;

use crate::app::states::AppState;
use crate::camera::PlayerCamera;
use crate::targets::components::{MovementPattern, TargetActive, TargetRng, TargetSpec};
use crate::targets::events::{TargetHitEvent, TargetMissEvent};
use crate::targets::spawning::{TargetSpawner, random_point_in_zone};
use crate::training::TrainingModeSet;
use crate::training::difficulty::{AdaptiveDifficultyState, ModeDifficultyParams};
use crate::training::modes::{
    SessionStatefulModeResource, any_active_target, camera_origin_and_forward, resolve_mode_params,
    sync_mode_resource_for_session, zone_for_distance_range,
};
use crate::training::session::{
    SessionConfig, SessionData, SessionStatus, TrainingMode, handle_enter_training, mode_is,
};
use crate::world::arena::{ArenaConfig, SpawnZone};

#[derive(Resource, Default, Debug, Clone, Copy)]
struct FlickActiveState {
    origin_aim_dir: Vec3,
    target_dir: Vec3,
    flick_angle_deg: f32,
    active: bool,
    session_gen: u64,
}

impl SessionStatefulModeResource for FlickActiveState {
    fn session_generation(&self) -> u64 {
        self.session_gen
    }
    fn set_session_generation(&mut self, generation: u64) {
        self.session_gen = generation;
    }
}

/// Plugin implementing **Flick Training**: targets spawn at controlled angular offsets from aim.
pub struct FlickTrainingPlugin;

impl Plugin for FlickTrainingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FlickActiveState>()
            .add_systems(
                OnEnter(AppState::Training),
                sync_mode_resource_for_session::<FlickActiveState>.after(handle_enter_training),
            )
            .add_systems(
                Update,
                sync_mode_resource_for_session::<FlickActiveState>
                    .before(TrainingModeSet)
                    .run_if(in_state(AppState::Training)),
            )
            .add_systems(
                Update,
                (record_flick_telemetry, maintain_flick_target)
                    .chain()
                    .in_set(TrainingModeSet)
                    .run_if(in_state(AppState::Training))
                    .run_if(mode_is(TrainingMode::Flick)),
            );
    }
}

/// Computes a valid arena spawn position at the configured angular offset from `cam_forward`.
pub fn compute_angular_offset_position(
    cam_pos: Vec3,
    cam_forward: Vec3,
    params: &ModeDifficultyParams,
    zone: SpawnZone,
    rng: &mut TargetRng,
) -> (Vec3, f32) {
    let fwd = cam_forward.normalize_or(Vec3::NEG_Z);
    let up_hint = if fwd.y.abs() < 0.92 { Vec3::Y } else { Vec3::X };
    let right = fwd.cross(up_hint).normalize_or(Vec3::X);
    let up = right.cross(fwd).normalize_or(Vec3::Y);

    let lo_deg = params.min_angular_offset_deg.clamp(2.0, 45.0);
    let hi_deg = params.angular_range_deg.max(lo_deg + 1.0).min(60.0);
    let radius = params.target_radius;
    let dist_min = params.spawn_distance_min;
    let dist_max = params.spawn_distance_max;
    let (inset_min, inset_max) = zone.inset(radius + 0.1);

    let mut fallback_pos = zone.center();
    let mut best_angle = 0.0_f32;

    for attempt in 0..24 {
        let angle_deg = rng.range_f32(lo_deg, hi_deg);
        let theta = angle_deg.to_radians();
        // Slight bias toward horizontal/diagonal flicks while covering vertical range cleanly.
        let phi = if attempt < 16 {
            let base = if (attempt & 1) == 0 {
                0.0
            } else {
                std::f32::consts::PI
            };
            base + rng.range_f32(-0.75, 0.75)
        } else {
            rng.range_f32(0.0, std::f32::consts::TAU)
        };

        let radial = right * phi.cos() + up * phi.sin();
        let dir = (fwd * theta.cos() + radial * theta.sin()).normalize_or(fwd);
        let dist = rng.range_f32(dist_min, dist_max);
        let candidate = cam_pos + dir * dist;

        let clamped = candidate.clamp(inset_min, inset_max);

        let actual_dir = (clamped - cam_pos).normalize_or(fwd);
        let actual_angle = fwd.dot(actual_dir).clamp(-1.0, 1.0).acos().to_degrees();

        if candidate == clamped {
            return (clamped, actual_angle);
        }
        if actual_angle > best_angle {
            best_angle = actual_angle;
            fallback_pos = clamped;
        }
    }

    if best_angle < lo_deg * 0.5 {
        let ranged = zone_for_distance_range(zone, cam_pos, dist_min, dist_max);
        let pos = random_point_in_zone(ranged, radius, &[], 0.0, rng);
        let actual_dir = (pos - cam_pos).normalize_or(fwd);
        let angle = fwd.dot(actual_dir).clamp(-1.0, 1.0).acos().to_degrees();
        return (pos, angle);
    }

    (fallback_pos, best_angle)
}

#[allow(clippy::too_many_arguments)]
fn maintain_flick_target(
    config: Res<SessionConfig>,
    adaptive: Option<Res<AdaptiveDifficultyState>>,
    session: Res<SessionData>,
    arena: Res<ArenaConfig>,
    mut spawner: TargetSpawner,
    mut flick_state: ResMut<FlickActiveState>,
    cam_q: Query<&Transform, With<PlayerCamera>>,
    active_q: Query<&TargetActive>,
) {
    if session.status != SessionStatus::Active || any_active_target(&active_q) {
        return;
    }

    let params = resolve_mode_params(&config, adaptive.as_deref());
    let (cam_pos, cam_fwd) = camera_origin_and_forward(&cam_q, arena.eye_height);
    let zone = *spawner.zone;

    let (pos, angle_deg) =
        compute_angular_offset_position(cam_pos, cam_fwd, &params, zone, &mut spawner.rng);

    let target_dir = (pos - cam_pos).normalize_or(cam_fwd);
    *flick_state = FlickActiveState {
        origin_aim_dir: cam_fwd,
        target_dir,
        flick_angle_deg: angle_deg,
        active: true,
        session_gen: flick_state.session_gen,
    };

    spawner.spawn(TargetSpec {
        position: pos,
        radius: params.target_radius,
        lifetime: None,
        pattern: MovementPattern::Static,
        alternate_color: false,
        despawn_on_hit: true,
    });
}

fn record_flick_telemetry(
    mut flick_state: ResMut<FlickActiveState>,
    mut session: ResMut<SessionData>,
    mut hit_events: MessageReader<TargetHitEvent>,
    mut miss_events: MessageReader<TargetMissEvent>,
) {
    if !flick_state.active {
        hit_events.clear();
        miss_events.clear();
        return;
    }

    for ev in miss_events.read() {
        let sweep = flick_state.target_dir - flick_state.origin_aim_dir;
        if sweep.length_squared() > 1e-6 {
            let error_vec = ev.ray_direction - flick_state.target_dir;
            if error_vec.dot(sweep) > 0.0 {
                session.overshoot_count += 1;
            } else {
                session.undershoot_count += 1;
            }
        }
    }

    for _ in hit_events.read() {
        session.flick_angle_sum_deg += f64::from(flick_state.flick_angle_deg);
        session.flick_samples += 1;
        flick_state.active = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::arena::ArenaConfig;

    #[test]
    fn flick_target_spawns_within_requested_angular_range_and_bounds() {
        let zone = ArenaConfig::default().default_spawn_zone();
        let cam_pos = Vec3::new(0.0, 1.7, 6.0);
        let cam_fwd = Vec3::NEG_Z;
        let mut rng = TargetRng::new(98765);

        let params = ModeDifficultyParams {
            min_angular_offset_deg: 10.0,
            angular_range_deg: 30.0,
            spawn_distance_min: 10.0,
            spawn_distance_max: 15.0,
            target_radius: 0.4,
            ..default()
        };

        for _ in 0..30 {
            let (pos, angle) =
                compute_angular_offset_position(cam_pos, cam_fwd, &params, zone, &mut rng);
            assert!(zone.contains(pos), "flick spawn {pos} escaped arena bounds");
            assert!(
                (9.5..=30.5).contains(&angle),
                "unexpected flick angle {angle} deg"
            );
        }
    }
}
