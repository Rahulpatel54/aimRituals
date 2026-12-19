use bevy::prelude::*;

use crate::camera::PlayerCamera;
use crate::input::mouse::MouseFrameInput;
use crate::targets::components::{ActiveTrainingClock, TargetActive, TargetData, TargetEntityPool};
use crate::targets::events::{ShotFiredEvent, TargetHitEvent, TargetMissEvent};
use crate::targets::spawning::release_or_despawn_target;

/// Constructs a normalized world-space shooting ray from camera eye position and forward axis.
#[inline]
pub fn construct_camera_ray(origin: Vec3, forward: Vec3) -> (Vec3, Vec3) {
    (origin, forward.normalize_or(Vec3::NEG_Z))
}

/// Tests intersection between a ray `(ray_origin, ray_dir)` and sphere `(center, radius)`.
///
/// Assumes `ray_dir` is unit length. Returns the closest non-negative hit distance `t`
/// along the ray, or `None` when the ray misses or the sphere sits behind the origin.
#[inline]
pub fn ray_sphere_intersect(
    ray_origin: Vec3,
    ray_dir: Vec3,
    sphere_center: Vec3,
    sphere_radius: f32,
) -> Option<f32> {
    if sphere_radius <= 0.0 {
        return None;
    }

    let oc = ray_origin - sphere_center;
    let r_sq = sphere_radius * sphere_radius;
    let c = oc.length_squared() - r_sq;

    // Origin is inside or on the sphere surface.
    if c <= 0.0 {
        return Some(0.0);
    }

    let b = oc.dot(ray_dir);
    // Sphere center lies behind the ray origin while origin is outside the sphere.
    if b > 0.0 {
        return None;
    }

    let discriminant = b * b - c;
    if discriminant < 0.0 {
        return None;
    }

    let t = -b - discriminant.sqrt();
    if t >= 0.0 { Some(t) } else { None }
}

/// Scans active candidate spheres without heap allocation and returns the closest hit.
pub fn select_nearest_hit(
    ray_origin: Vec3,
    ray_dir: Vec3,
    candidates: impl Iterator<Item = (Entity, Vec3, f32)>,
) -> Option<(Entity, f32, Vec3)> {
    let mut best: Option<(Entity, f32, Vec3)> = None;

    for (entity, center, radius) in candidates {
        if let Some(t) = ray_sphere_intersect(ray_origin, ray_dir, center, radius) {
            let is_closer = match best {
                Some((_, best_t, _)) => t < best_t,
                None => true,
            };
            if is_closer {
                best = Some((entity, t, ray_origin + ray_dir * t));
            }
        }
    }

    best
}

/// Processes primary clicks in `AppState::Training`, resolving nearest target hit or miss.
#[allow(clippy::too_many_arguments)]
pub fn handle_fire_input(
    mut commands: Commands,
    mouse: Res<MouseFrameInput>,
    clock: Res<ActiveTrainingClock>,
    mut pool: Option<ResMut<TargetEntityPool>>,
    camera_q: Query<&Transform, With<PlayerCamera>>,
    targets_q: Query<(Entity, &Transform, &TargetData, &TargetActive)>,
    mut hit_events: MessageWriter<TargetHitEvent>,
    mut miss_events: MessageWriter<TargetMissEvent>,
    mut shot_events: MessageWriter<ShotFiredEvent>,
) {
    if !clock.active || !mouse.left_just_pressed {
        return;
    }

    let Ok(cam_tf) = camera_q.single() else {
        return;
    };

    let (ray_origin, ray_dir) = construct_camera_ray(cam_tf.translation, *cam_tf.forward());

    let mut has_active_targets = false;
    let mut has_clickable_targets = false;
    let mut best: Option<(Entity, f32, Vec3, Vec3, &TargetData)> = None;
    for (entity, tf, data, active) in &targets_q {
        if !active.0 || pool.as_ref().is_some_and(|p| p.is_released(entity)) {
            continue;
        }
        has_active_targets = true;
        if data.despawn_on_hit {
            has_clickable_targets = true;
        }
        if let Some(t) = ray_sphere_intersect(ray_origin, ray_dir, tf.translation, data.radius) {
            let is_closer = match best {
                Some((_, best_t, ..)) => t < best_t,
                None => true,
            };
            if is_closer {
                let hit_point = ray_origin + ray_dir * t;
                best = Some((entity, t, tf.translation, hit_point, data));
            }
        }
    }

    if let Some((entity, distance, position, hit_point, data)) = best {
        if !data.despawn_on_hit {
            // Continuous-tracking targets (Tracking, HP Tracking) are scored by tracking/kill systems,
            // never by raw click events.
            shot_events.write(ShotFiredEvent { hit: true });
            return;
        }

        release_or_despawn_target(&mut commands, pool.as_deref_mut(), entity);

        let reaction_time_secs = (clock.elapsed_secs - data.spawned_at_secs).max(0.0);
        hit_events.write(TargetHitEvent {
            entity,
            position,
            hit_point,
            distance,
            reaction_time_secs,
            pattern: data.pattern,
        });
        shot_events.write(ShotFiredEvent { hit: true });

        tracing::debug!(
            ?entity,
            distance,
            reaction_ms = reaction_time_secs * 1000.0,
            pattern = data.pattern.label(),
            "Target hit"
        );
    } else if !has_active_targets || has_clickable_targets {
        miss_events.write(TargetMissEvent {
            ray_origin,
            ray_direction: ray_dir,
        });
        shot_events.write(ShotFiredEvent { hit: false });
        tracing::debug!("Shot missed");
    } else {
        // Tracking / HP Tracking off-target clicks trigger viewmodel recoil cleanly without miss penalties.
        shot_events.write(ShotFiredEvent { hit: false });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_hit_and_miss_are_exact() {
        let origin = Vec3::new(0.0, 1.7, 6.0);
        let forward = Vec3::NEG_Z;
        let center = Vec3::new(0.0, 1.7, -6.0);
        let radius = 0.5;

        let t = ray_sphere_intersect(origin, forward, center, radius)
            .expect("center shot should hit sphere");
        assert!((t - 11.5).abs() < 1e-4);

        let miss_dir = Vec3::new(0.1, 0.0, -1.0).normalize();
        assert!(ray_sphere_intersect(origin, miss_dir, center, radius).is_none());
    }

    #[test]
    fn grazing_edge_respects_radius_precision() {
        let origin = Vec3::ZERO;
        let forward = Vec3::NEG_Z;
        let radius = 0.5;

        let just_inside = Vec3::new(0.499, 0.0, -10.0);
        let just_outside = Vec3::new(0.501, 0.0, -10.0);

        assert!(ray_sphere_intersect(origin, forward, just_inside, radius).is_some());
        assert!(ray_sphere_intersect(origin, forward, just_outside, radius).is_none());
    }

    #[test]
    fn behind_camera_sphere_is_ignored_and_inside_origin_hits() {
        let origin = Vec3::ZERO;
        let forward = Vec3::NEG_Z;

        let behind = Vec3::new(0.0, 0.0, 5.0);
        assert!(ray_sphere_intersect(origin, forward, behind, 1.0).is_none());

        let enclosing = Vec3::new(0.2, 0.0, 0.0);
        assert_eq!(
            ray_sphere_intersect(origin, forward, enclosing, 1.0),
            Some(0.0)
        );
    }

    #[test]
    fn extreme_wide_angle_edge_of_screen_hits_accurately() {
        // Rotate camera 62 deg left and 42 deg up aiming directly at a far corner sphere.
        let cam_pos = Vec3::new(0.0, 1.7, 6.0);
        let edge_target = Vec3::new(-9.5, 6.0, -9.5);
        let cam_rot = Transform::from_translation(cam_pos).looking_at(edge_target, Vec3::Y);
        let (origin, dir) = construct_camera_ray(cam_rot.translation, *cam_rot.forward());

        let expected_dist = cam_pos.distance(edge_target) - 0.35;
        let t = ray_sphere_intersect(origin, dir, edge_target, 0.35)
            .expect("extreme corner target must register hit when aimed");
        assert!((t - expected_dist).abs() < 1e-3);
    }

    #[test]
    fn nearest_overlapping_target_wins() {
        let far = Entity::from_raw_u32(2).expect("valid entity index");
        let near = Entity::from_raw_u32(1).expect("valid entity index");

        let hit = select_nearest_hit(
            Vec3::ZERO,
            Vec3::NEG_Z,
            [
                (far, Vec3::new(0.0, 0.0, -12.0), 0.5),
                (near, Vec3::new(0.0, 0.0, -5.0), 0.5),
            ]
            .into_iter(),
        )
        .expect("should hit near sphere");

        assert_eq!(hit.0, near);
        assert!((hit.1 - 4.5).abs() < 1e-4);
    }
}
