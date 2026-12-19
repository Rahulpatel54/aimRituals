use bevy::prelude::*;

use crate::app::states::AppState;
use crate::camera::PlayerCamera;
use crate::input::mouse::MouseFrameInput;
use crate::targets::components::{
    ActiveTrainingClock, TargetActive, TargetData, TargetEntityPool, TargetHp, TargetSpec,
};
use crate::targets::events::TargetHitEvent;
use crate::targets::hit_detection::{construct_camera_ray, ray_sphere_intersect};
use crate::targets::spawning::{TargetSpawner, random_point_in_zone, release_or_despawn_target};
use crate::training::TrainingModeSet;
use crate::training::difficulty::{AdaptiveDifficultyState, build_movement_pattern};
use crate::training::modes::{
    camera_origin_and_forward, resolve_mode_params, zone_for_distance_range,
};
use crate::training::session::{SessionConfig, SessionData, SessionStatus, TrainingMode, mode_is};
use crate::world::arena::ArenaConfig;

const HP_MAX: f32 = 100.0;
const REGEN_GRACE_SECS: f32 = 0.22;
const REGEN_RATE_HP_PER_SEC: f32 = 38.0;

/// HP Tracking mode: Hover or Hold-Click continuous damage against 1-5 targets with optional HP Regen.
pub struct HpTrackingPlugin;

impl Plugin for HpTrackingPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (tick_hp_tracking, maintain_hp_tracking_targets)
                .chain()
                .in_set(TrainingModeSet)
                .run_if(in_state(AppState::Training))
                .run_if(mode_is(TrainingMode::HpTracking)),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn tick_hp_tracking(
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<ActiveTrainingClock>,
    config: Res<SessionConfig>,
    adaptive: Option<Res<AdaptiveDifficultyState>>,
    mouse: Res<MouseFrameInput>,
    mut pool: Option<ResMut<TargetEntityPool>>,
    mut session: ResMut<SessionData>,
    cam_q: Query<&Transform, With<PlayerCamera>>,
    mut targets_q: Query<(
        Entity,
        &Transform,
        &TargetData,
        &mut TargetHp,
        &TargetActive,
    )>,
    mut hit_events: MessageWriter<TargetHitEvent>,
) {
    if session.status != SessionStatus::Active {
        return;
    }

    let dt = time.delta_secs();
    if dt <= 0.0 || targets_q.is_empty() {
        return;
    }

    let Ok(cam_tf) = cam_q.single() else {
        return;
    };
    let params = resolve_mode_params(&config, adaptive.as_deref());
    let (ray_origin, ray_dir) = construct_camera_ray(cam_tf.translation, *cam_tf.forward());

    let mut focused: Option<(Entity, f32)> = None;
    let mut best_dot = -1.0_f32;
    let mut active_remaining = false;
    for (entity, tf, data, _, active) in &targets_q {
        if !active.0 || pool.as_ref().is_some_and(|p| p.is_released(entity)) {
            continue;
        }
        active_remaining = true;
        if let Some(dist) = ray_sphere_intersect(ray_origin, ray_dir, tf.translation, data.radius) {
            let closer = focused.is_none_or(|(_, best_t)| dist < best_t);
            if closer {
                focused = Some((entity, dist));
            }
        }
        let to_target = (tf.translation - ray_origin).normalize_or(ray_dir);
        best_dot = best_dot.max(ray_dir.dot(to_target));
    }
    if !active_remaining {
        return;
    }
    let best_err_deg = best_dot.clamp(-1.0, 1.0).acos().to_degrees();

    session.tracking_elapsed_secs += f64::from(dt);
    let err_f64 = f64::from(best_err_deg);
    session.angular_error_sum_deg += err_f64;
    session.angular_error_sq_sum_deg2 += err_f64 * err_f64;
    session.tracking_samples += 1;
    if focused.is_some() {
        session.tracking_on_target_secs += f64::from(dt);
    }

    let damage_rate = HP_MAX / params.hp_ttk_secs.clamp(0.35, 2.5);
    let fire_ready = !params.hp_hold_to_fire || mouse.left_pressed;
    let now_secs = clock.elapsed_secs;

    if !params.hp_regen_enabled {
        if let Some((entity, distance)) = focused
            && fire_ready
            && let Ok((_, tf, data, mut hp, _)) = targets_q.get_mut(entity)
        {
            hp.off_target_secs = 0.0;
            hp.current = (hp.current - damage_rate * dt).max(0.0);
            if hp.current <= 0.0 {
                release_or_despawn_target(&mut commands, pool.as_deref_mut(), entity);
                hit_events.write(TargetHitEvent {
                    entity,
                    position: tf.translation,
                    hit_point: ray_origin + ray_dir * distance,
                    distance,
                    reaction_time_secs: (now_secs - data.spawned_at_secs).max(0.0),
                    pattern: data.pattern,
                });
            }
        }
        return;
    }

    for (entity, tf, data, mut hp, active) in &mut targets_q {
        if !active.0 || pool.as_ref().is_some_and(|p| p.is_released(entity)) {
            continue;
        }
        if let Some((focused_entity, distance)) = focused
            && focused_entity == entity
            && fire_ready
        {
            hp.off_target_secs = 0.0;
            hp.current = (hp.current - damage_rate * dt).max(0.0);
            if hp.current <= 0.0 {
                release_or_despawn_target(&mut commands, pool.as_deref_mut(), entity);
                hit_events.write(TargetHitEvent {
                    entity,
                    position: tf.translation,
                    hit_point: ray_origin + ray_dir * distance,
                    distance,
                    reaction_time_secs: (now_secs - data.spawned_at_secs).max(0.0),
                    pattern: data.pattern,
                });
            }
        } else {
            hp.off_target_secs += dt;
            if hp.off_target_secs >= REGEN_GRACE_SECS && hp.current > 0.0 {
                hp.current = (hp.current + REGEN_RATE_HP_PER_SEC * dt).min(hp.max);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn maintain_hp_tracking_targets(
    config: Res<SessionConfig>,
    adaptive: Option<Res<AdaptiveDifficultyState>>,
    session: Res<SessionData>,
    arena: Res<ArenaConfig>,
    mut spawner: TargetSpawner,
    cam_q: Query<&Transform, With<PlayerCamera>>,
    alive_q: Query<(&Transform, &TargetHp, &TargetActive)>,
    mut occupied_scratch: Local<Vec<Vec3>>,
) {
    if session.status != SessionStatus::Active {
        return;
    }

    let params = resolve_mode_params(&config, adaptive.as_deref());
    let needed = params.target_count.clamp(1, 5);

    occupied_scratch.clear();
    for (tf, hp, active) in &alive_q {
        if active.0 && hp.current > 0.0 {
            occupied_scratch.push(tf.translation);
        }
    }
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
    let min_sep = (params.target_radius * 3.0).max(0.85);

    while occupied_scratch.len() < needed {
        let idx = occupied_scratch.len();
        let mut pos = random_point_in_zone(
            ranged_zone,
            params.target_radius,
            &occupied_scratch,
            min_sep,
            &mut spawner.rng,
        );
        // Keep the initial single-target HP tracking orb comfortably centered at eye level.
        if needed == 1 && idx == 0 {
            pos.x *= 0.4;
            pos.y = cam_pos.y;
        }
        let sign = if idx.is_multiple_of(2) { 1.0 } else { -1.0 };
        let phase = spawner.rng.range_f32(0.0, std::f32::consts::TAU);
        let pattern = build_movement_pattern(
            params.tracking_pattern,
            params.target_speed,
            params.direction_change_interval,
            phase,
            sign,
        );

        spawner.spawn_with(
            TargetSpec {
                position: pos,
                radius: params.target_radius,
                lifetime: None,
                pattern,
                alternate_color: needed == 1 || !idx.is_multiple_of(2),
                despawn_on_hit: false,
            },
            TargetHp::full(HP_MAX),
        );
        occupied_scratch.push(pos);
    }
}
