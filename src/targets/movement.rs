use bevy::prelude::*;

use crate::targets::components::{
    ActiveTrainingClock, MovementPattern, MovementState, TargetActive, TargetData, TargetRng,
};
use crate::world::arena::SpawnZone;

/// Computes an orthonormal `(right, up)` pair perpendicular to `normal`.
#[inline]
pub fn orthonormal_basis_for(normal: Vec3) -> (Vec3, Vec3) {
    let n = normal.normalize_or(Vec3::Z);
    let helper = if n.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let right = helper.cross(n).normalize_or(Vec3::X);
    let up = n.cross(right).normalize_or(Vec3::Y);
    (right, up)
}

/// Clamps `pos` inside pre-inset `(inset_min, inset_max)` bounds, reflecting `vel` along touched walls.
#[inline]
pub fn clamp_and_bounce_inset(pos: &mut Vec3, vel: &mut Vec3, inset_min: Vec3, inset_max: Vec3) {
    let min_x = inset_min.x;
    let max_x = inset_max.x;
    let min_y = inset_min.y;
    let max_y = inset_max.y;
    let min_z = inset_min.z;
    let max_z = inset_max.z;

    if pos.x < min_x {
        pos.x = min_x;
        vel.x = vel.x.abs();
    } else if pos.x > max_x {
        pos.x = max_x;
        vel.x = -vel.x.abs();
    }

    if pos.y < min_y {
        pos.y = min_y;
        vel.y = vel.y.abs();
    } else if pos.y > max_y {
        pos.y = max_y;
        vel.y = -vel.y.abs();
    }

    if pos.z < min_z {
        pos.z = min_z;
        vel.z = vel.z.abs();
    } else if pos.z > max_z {
        pos.z = max_z;
        vel.z = -vel.z.abs();
    }
}

/// Clamps `pos` inside `zone` inset by `radius`, reflecting `vel` components along any touched boundary.
#[inline]
pub fn clamp_and_bounce(pos: &mut Vec3, vel: &mut Vec3, zone: SpawnZone, radius: f32) {
    let (inset_min, inset_max) = zone.inset(radius);
    clamp_and_bounce_inset(pos, vel, inset_min, inset_max);
}

/// Pure deterministic movement update separated for unit testing and zero-alloc execution.
pub fn step_target_movement(
    data: &TargetData,
    state: &mut MovementState,
    pos: &mut Vec3,
    dt: f32,
    bounds: SpawnZone,
) {
    let (inset_min, inset_max) = bounds.inset(data.radius);
    step_target_movement_inset(data, state, pos, dt, inset_min, inset_max);
}

/// Fast path taking precomputed `zone.inset(data.radius)` bounds cleanly.
#[inline]
pub fn step_target_movement_inset(
    data: &TargetData,
    state: &mut MovementState,
    pos: &mut Vec3,
    dt: f32,
    inset_min: Vec3,
    inset_max: Vec3,
) {
    if dt <= 0.0 {
        return;
    }

    state.elapsed += dt;

    match data.pattern {
        MovementPattern::Static => {}
        MovementPattern::Linear { .. } => {
            *pos += state.velocity * dt;
            clamp_and_bounce_inset(pos, &mut state.velocity, inset_min, inset_max);
        }
        MovementPattern::SineWave {
            axis,
            amplitude,
            frequency_hz,
            phase_offset,
        } => {
            let dir = if state.basis_right.length_squared() > 0.5 {
                state.basis_right
            } else {
                axis.normalize_or(Vec3::X)
            };
            let angle = state.elapsed * frequency_hz * std::f32::consts::TAU + phase_offset;
            *pos = data.spawn_origin + dir * (amplitude * angle.sin());
            let mut dummy_vel = Vec3::ZERO;
            clamp_and_bounce_inset(pos, &mut dummy_vel, inset_min, inset_max);
        }
        MovementPattern::Circular {
            normal,
            radius,
            angular_speed,
            phase_offset,
        } => {
            let (right, up) = if state.basis_right.length_squared() > 0.5
                && state.basis_up.length_squared() > 0.5
            {
                (state.basis_right, state.basis_up)
            } else {
                orthonormal_basis_for(normal)
            };
            let angle = state.elapsed * angular_speed + phase_offset;
            let (sin_a, cos_a) = angle.sin_cos();
            *pos = data.spawn_origin + (right * cos_a + up * sin_a) * radius;
            let mut dummy_vel = Vec3::ZERO;
            clamp_and_bounce_inset(pos, &mut dummy_vel, inset_min, inset_max);
        }
        MovementPattern::RandomDirection {
            speed,
            change_interval,
        } => {
            state.dir_timer += dt;
            if state.dir_timer >= change_interval.max(0.05) {
                state.dir_timer = 0.0;
                let mut rng = TargetRng::new(state.rng_state);
                let next_dir = rng.random_unit_vec3();
                state.rng_state = rng.state();
                state.current_dir = next_dir;
                state.velocity = next_dir * speed;
            }
            *pos += state.velocity * dt;
            clamp_and_bounce_inset(pos, &mut state.velocity, inset_min, inset_max);
            if state.velocity.length_squared() > 1e-6 {
                state.current_dir = state.velocity.normalize_or(Vec3::X);
            }
        }
        MovementPattern::SmoothRandom {
            speed,
            change_interval,
            turn_rate,
        } => {
            state.dir_timer += dt;
            if state.dir_timer >= change_interval.max(0.05) {
                state.dir_timer = 0.0;
                let mut rng = TargetRng::new(state.rng_state);
                state.target_dir = rng.random_unit_vec3();
                state.rng_state = rng.state();
            }

            let alpha = (turn_rate.max(0.1) * dt).min(1.0);
            state.current_dir = state
                .current_dir
                .lerp(state.target_dir, alpha)
                .normalize_or(Vec3::X);
            state.velocity = state.current_dir * speed;
            *pos += state.velocity * dt;
            clamp_and_bounce_inset(pos, &mut state.velocity, inset_min, inset_max);
            if state.velocity.length_squared() > 1e-6 {
                state.current_dir = state.velocity.normalize_or(Vec3::X);
                // Keep target direction oriented away from walls after bounce.
                if state.current_dir.dot(state.target_dir) < 0.0 {
                    state.target_dir = state.current_dir;
                }
            }
        }
        MovementPattern::ReactiveStrafe {
            speed,
            change_interval,
            vertical_bob,
        } => {
            state.dir_timer += dt;
            let mut rng = TargetRng::new(state.rng_state);
            let jitter_factor = 0.65 + (state.rng_state % 71) as f32 * 0.01;
            let threshold = (change_interval * jitter_factor).max(0.14);
            if state.dir_timer >= threshold {
                state.dir_timer = 0.0;
                let next_sign_x = if state.velocity.x >= 0.0 { -1.0 } else { 1.0 };
                let vy = if vertical_bob > 0.01 {
                    rng.range_f32(-vertical_bob, vertical_bob) * speed * 0.5
                } else {
                    0.0
                };
                state.rng_state = rng.state();
                state.velocity = Vec3::new(next_sign_x * speed, vy, 0.0);
                state.current_dir = state.velocity.normalize_or(Vec3::X);
            }
            *pos += state.velocity * dt;
            clamp_and_bounce_inset(pos, &mut state.velocity, inset_min, inset_max);
            if state.velocity.length_squared() > 1e-6 {
                state.current_dir = state.velocity.normalize_or(Vec3::X);
            }
        }
    }
}

/// Advances all active target trajectories while in `AppState::Training`.
pub fn move_active_targets(
    time: Res<Time>,
    clock: Option<Res<ActiveTrainingClock>>,
    bounds: Res<SpawnZone>,
    mut query: Query<(
        &TargetData,
        &mut MovementState,
        &mut Transform,
        &TargetActive,
    )>,
) {
    if clock.is_some_and(|c| !c.active) {
        return;
    }
    let dt = time.delta_secs();
    let zone = *bounds;
    let mut cached_radius: Option<f32> = None;
    let mut cached_inset = (Vec3::ZERO, Vec3::ZERO);
    for (data, mut state, mut transform, active) in &mut query {
        if !active.0 {
            continue;
        }
        // Avoid invoking Mut<Transform>::deref_mut() for stationary orbs (zero false Changed<Transform>).
        if matches!(data.pattern, MovementPattern::Static) {
            if data.lifetime.is_some() && dt > 0.0 {
                state.elapsed += dt;
            }
            continue;
        }
        if cached_radius.is_none_or(|r| (r - data.radius).abs() > 1e-6) {
            cached_radius = Some(data.radius);
            cached_inset = zone.inset(data.radius);
        }
        step_target_movement_inset(
            data,
            &mut state,
            &mut transform.translation,
            dt,
            cached_inset.0,
            cached_inset.1,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_bounds() -> SpawnZone {
        SpawnZone {
            min: Vec3::new(-10.0, 0.8, -10.0),
            max: Vec3::new(10.0, 6.5, -2.0),
        }
    }

    fn base_state(velocity: Vec3) -> MovementState {
        MovementState {
            elapsed: 0.0,
            velocity,
            current_dir: velocity.normalize_or(Vec3::X),
            target_dir: Vec3::Y,
            basis_right: Vec3::X,
            basis_up: Vec3::Y,
            dir_timer: 0.0,
            rng_state: 0x1234_5678_9ABC_DEF0,
        }
    }

    #[test]
    fn static_target_does_not_move() {
        let origin = Vec3::new(1.0, 2.0, -5.0);
        let data = TargetData {
            radius: 0.4,
            spawn_origin: origin,
            lifetime: None,
            pattern: MovementPattern::Static,
            despawn_on_hit: true,
            ..default()
        };
        let mut state = base_state(Vec3::ZERO);
        let mut pos = origin;

        step_target_movement(&data, &mut state, &mut pos, 0.5, test_bounds());
        assert!((pos - origin).length() < 1e-6);
    }

    #[test]
    fn linear_target_moves_and_bounces_inside_bounds() {
        let bounds = test_bounds();
        let data = TargetData {
            radius: 0.5,
            spawn_origin: Vec3::new(9.0, 2.0, -5.0),
            lifetime: None,
            pattern: MovementPattern::Linear {
                velocity: Vec3::new(4.0, 0.0, 0.0),
            },
            despawn_on_hit: true,
            ..default()
        };
        let mut state = base_state(Vec3::new(4.0, 0.0, 0.0));
        let mut pos = data.spawn_origin;

        step_target_movement(&data, &mut state, &mut pos, 0.5, bounds);
        assert!(pos.x <= bounds.max.x - data.radius + 1e-5);
        assert!(state.velocity.x < 0.0, "velocity should reflect off max X");
    }

    #[test]
    fn sine_wave_reaches_amplitude_at_quarter_period() {
        let origin = Vec3::new(0.0, 3.0, -6.0);
        let data = TargetData {
            radius: 0.4,
            spawn_origin: origin,
            lifetime: None,
            pattern: MovementPattern::SineWave {
                axis: Vec3::X,
                amplitude: 2.0,
                frequency_hz: 1.0,
                phase_offset: 0.0,
            },
            despawn_on_hit: true,
            ..default()
        };
        let mut state = base_state(Vec3::ZERO);
        let mut pos = origin;

        step_target_movement(&data, &mut state, &mut pos, 0.25, test_bounds());
        assert!((pos.x - 2.0).abs() < 1e-4);
        assert!((pos.y - origin.y).abs() < 1e-4);
    }

    #[test]
    fn circular_pattern_maintains_configured_radius() {
        let origin = Vec3::new(0.0, 3.5, -6.0);
        let radius = 1.5;
        let data = TargetData {
            radius: 0.4,
            spawn_origin: origin,
            lifetime: None,
            pattern: MovementPattern::Circular {
                normal: Vec3::Z,
                radius,
                angular_speed: 2.0,
                phase_offset: 0.0,
            },
            despawn_on_hit: true,
            ..default()
        };
        let mut state = base_state(Vec3::ZERO);
        let mut pos = origin;

        for _ in 0..20 {
            step_target_movement(&data, &mut state, &mut pos, 0.05, test_bounds());
            assert!((pos.distance(origin) - radius).abs() < 1e-4);
        }
    }

    #[test]
    fn random_and_smooth_random_stay_within_bounds_and_change_direction() {
        let bounds = test_bounds();
        for pattern in [
            MovementPattern::RandomDirection {
                speed: 5.0,
                change_interval: 0.2,
            },
            MovementPattern::SmoothRandom {
                speed: 5.0,
                change_interval: 0.2,
                turn_rate: 4.0,
            },
            MovementPattern::ReactiveStrafe {
                speed: 5.0,
                change_interval: 0.2,
                vertical_bob: 0.35,
            },
        ] {
            let origin = bounds.center();
            let data = TargetData {
                radius: 0.4,
                spawn_origin: origin,
                lifetime: None,
                pattern,
                despawn_on_hit: true,
                ..default()
            };
            let initial_vel = Vec3::new(5.0, 0.0, 0.0);
            let mut state = base_state(initial_vel);
            let mut pos = origin;

            for _ in 0..60 {
                step_target_movement(&data, &mut state, &mut pos, 0.05, bounds);
                assert!(bounds.contains(pos), "position {pos} escaped bounds");
            }
            assert!(
                state.velocity != initial_vel,
                "randomized pattern direction did not evolve"
            );
        }
    }
}
