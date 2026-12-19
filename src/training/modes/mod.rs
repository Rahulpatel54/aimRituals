pub mod flick;
pub mod gridshot;
pub mod hp_tracking;
pub mod microshot;
pub mod random_chaos;
pub mod reflex;
pub mod spidershot;
pub mod static_clicking;
pub mod strafeshot;
pub mod switching;
pub mod tracking;

use bevy::prelude::*;

use crate::camera::PlayerCamera;
use crate::targets::components::TargetActive;
use crate::training::difficulty::{AdaptiveDifficultyState, ModeDifficultyParams};
use crate::training::session::{SessionConfig, SessionData};
use crate::world::arena::SpawnZone;

/// Resolves active session parameters including Adaptive Custom pace when enabled.
#[inline]
pub fn resolve_mode_params(
    config: &SessionConfig,
    adaptive: Option<&AdaptiveDifficultyState>,
) -> ModeDifficultyParams {
    config.effective_params_with_adaptive(adaptive)
}

/// Mode-specific stateful resource tracked against `SessionData.generation` so routine advances
/// and modified reloads always start cleanly while pause resumes preserve exact mode state.
pub trait SessionStatefulModeResource:
    Resource<Mutability = bevy::ecs::component::Mutable> + Default
{
    fn session_generation(&self) -> u64;
    fn set_session_generation(&mut self, generation: u64);
}

/// Resets `T` to default whenever `SessionData.generation` advances (fresh entry or routine step).
pub fn sync_mode_resource_for_session<T: SessionStatefulModeResource>(
    session: Res<SessionData>,
    mut res: ResMut<T>,
) {
    if res.session_generation() != session.generation {
        *res = T::default();
        res.set_session_generation(session.generation);
    }
}

/// Narrows `zone` along the Z-depth axis so targets spawn within `[dist_min, dist_max]` of `cam_pos`.
pub fn zone_for_distance_range(
    zone: SpawnZone,
    cam_pos: Vec3,
    dist_min: f32,
    dist_max: f32,
) -> SpawnZone {
    let min_z = (cam_pos.z - dist_max).clamp(zone.min.z, zone.max.z);
    let max_z = (cam_pos.z - dist_min)
        .max(min_z + 0.5)
        .clamp(min_z, zone.max.z);
    SpawnZone {
        min: Vec3::new(zone.min.x, zone.min.y, min_z),
        max: Vec3::new(zone.max.x, zone.max.y, max_z),
    }
}

/// Returns player camera position & forward vector, falling back cleanly for headless tests.
pub fn camera_origin_and_forward(
    cam_q: &Query<&Transform, With<PlayerCamera>>,
    eye_height: f32,
) -> (Vec3, Vec3) {
    cam_q
        .single()
        .map_or((Vec3::new(0.0, eye_height, 6.0), Vec3::NEG_Z), |tf| {
            (tf.translation, *tf.forward())
        })
}

/// Returns `true` if any target entity in `targets_q` currently has `TargetActive(true)`.
#[inline]
pub fn any_active_target(targets_q: &Query<&TargetActive>) -> bool {
    targets_q.iter().any(|t| t.0)
}

/// Fills a caller-owned scratch buffer with active target world positions (zero per-frame heap allocs).
pub fn fill_active_positions(targets_q: &Query<(&Transform, &TargetActive)>, out: &mut Vec<Vec3>) {
    out.clear();
    out.extend(
        targets_q
            .iter()
            .filter(|(_, active)| active.0)
            .map(|(tf, _)| tf.translation),
    );
}
