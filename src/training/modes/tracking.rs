use bevy::prelude::*;

use crate::app::states::AppState;
use crate::camera::PlayerCamera;
use crate::targets::components::{TargetActive, TargetData, TargetSpec};
use crate::targets::hit_detection::{construct_camera_ray, ray_sphere_intersect};
use crate::targets::spawning::{TargetSpawner, random_point_in_zone};
use crate::training::TrainingModeSet;
use crate::training::difficulty::{AdaptiveDifficultyState, build_movement_pattern};
use crate::training::modes::{
    SessionStatefulModeResource, any_active_target, camera_origin_and_forward, resolve_mode_params,
    sync_mode_resource_for_session, zone_for_distance_range,
};
use crate::training::session::{
    SessionConfig, SessionData, SessionStatus, TrainingMode, handle_enter_training, mode_is,
};
use crate::world::arena::ArenaConfig;

#[derive(Resource, Default, Debug)]
struct TrackingTickState {
    score_tick_accum: f32,
    session_gen: u64,
}

impl SessionStatefulModeResource for TrackingTickState {
    fn session_generation(&self) -> u64 {
        self.session_gen
    }
    fn set_session_generation(&mut self, generation: u64) {
        self.session_gen = generation;
    }
}

/// Plugin implementing **Tracking**: one continuous moving target with angular error & on-target % tracking.
pub struct TrackingPlugin;

impl Plugin for TrackingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TrackingTickState>()
            .add_systems(
                OnEnter(AppState::Training),
                sync_mode_resource_for_session::<TrackingTickState>.after(handle_enter_training),
            )
            .add_systems(
                Update,
                sync_mode_resource_for_session::<TrackingTickState>
                    .before(TrainingModeSet)
                    .run_if(in_state(AppState::Training)),
            )
            .add_systems(
                Update,
                (maintain_tracking_target, sample_tracking_accuracy)
                    .chain()
                    .in_set(TrainingModeSet)
                    .run_if(in_state(AppState::Training))
                    .run_if(mode_is(TrainingMode::Tracking)),
            );
    }
}

/// Computes angular error in degrees between aim ray center and target sphere, plus exact hit check.
#[inline]
pub fn compute_aim_angular_error(
    cam_pos: Vec3,
    cam_forward: Vec3,
    target_pos: Vec3,
    target_radius: f32,
) -> (f32, bool) {
    let (_, fwd) = construct_camera_ray(cam_pos, cam_forward);
    let to_target = (target_pos - cam_pos).normalize_or(fwd);
    let err_deg = fwd.dot(to_target).clamp(-1.0, 1.0).acos().to_degrees();
    let on_target = ray_sphere_intersect(cam_pos, fwd, target_pos, target_radius).is_some();
    (err_deg, on_target)
}

fn maintain_tracking_target(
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
    let (cam_pos, _) = camera_origin_and_forward(&cam_q, arena.eye_height);
    let ranged_zone = zone_for_distance_range(
        *spawner.zone,
        cam_pos,
        params.spawn_distance_min,
        params.spawn_distance_max,
    );

    // Spawn near the center horizontal arc so tracking engages smoothly right away.
    let mut pos = random_point_in_zone(
        ranged_zone,
        params.target_radius,
        &[],
        0.0,
        &mut spawner.rng,
    );
    pos.x *= 0.45;
    pos.y = cam_pos.y;

    let pattern = build_movement_pattern(
        params.tracking_pattern,
        params.target_speed,
        params.direction_change_interval,
        spawner.rng.range_f32(0.0, std::f32::consts::TAU),
        1.0,
    );

    spawner.spawn(TargetSpec {
        position: pos,
        radius: params.target_radius,
        lifetime: None,
        pattern,
        alternate_color: true,
        despawn_on_hit: false,
    });
}

fn sample_tracking_accuracy(
    time: Res<Time>,
    mut session: ResMut<SessionData>,
    cam_q: Query<&Transform, With<PlayerCamera>>,
    target_q: Query<(&Transform, &TargetData, &TargetActive)>,
    mut tick_state: ResMut<TrackingTickState>,
) {
    if session.status != SessionStatus::Active {
        return;
    }

    let Ok(cam_tf) = cam_q.single() else {
        return;
    };
    let Some((target_tf, target_data, _)) = target_q.iter().find(|(_, _, a)| a.0) else {
        return;
    };

    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }

    let (err_deg, on_target) = compute_aim_angular_error(
        cam_tf.translation,
        *cam_tf.forward(),
        target_tf.translation,
        target_data.radius,
    );

    let err_f64 = f64::from(err_deg);
    session.tracking_elapsed_secs += f64::from(dt);
    session.angular_error_sum_deg += err_f64;
    session.angular_error_sq_sum_deg2 += err_f64 * err_f64;
    session.tracking_samples += 1;

    if on_target {
        session.tracking_on_target_secs += f64::from(dt);
        tick_state.score_tick_accum += dt;
        while tick_state.score_tick_accum >= 0.10 {
            tick_state.score_tick_accum -= 0.10;
            session.hits += 1;
            session.score += 10;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angular_error_is_zero_on_center_and_detects_off_target() {
        let cam_pos = Vec3::new(0.0, 1.7, 6.0);
        let target_pos = Vec3::new(0.0, 1.7, -6.0);

        let (err_on, hit_on) = compute_aim_angular_error(cam_pos, Vec3::NEG_Z, target_pos, 0.45);
        assert!(hit_on);
        assert!(err_on < 1e-4);

        let off_dir = Quat::from_rotation_y(15.0_f32.to_radians()) * Vec3::NEG_Z;
        let (err_off, hit_off) = compute_aim_angular_error(cam_pos, off_dir, target_pos, 0.45);
        assert!(!hit_off);
        assert!((err_off - 15.0).abs() < 1e-2);
    }
}
