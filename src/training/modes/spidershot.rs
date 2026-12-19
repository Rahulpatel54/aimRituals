use bevy::prelude::*;

use crate::app::states::AppState;
use crate::camera::PlayerCamera;
use crate::targets::components::{MovementPattern, TargetActive, TargetSpec};
use crate::targets::events::TargetHitEvent;
use crate::targets::spawning::TargetSpawner;
use crate::training::TrainingModeSet;
use crate::training::difficulty::AdaptiveDifficultyState;
use crate::training::modes::flick::compute_angular_offset_position;
use crate::training::modes::{
    SessionStatefulModeResource, any_active_target, camera_origin_and_forward, resolve_mode_params,
    sync_mode_resource_for_session, zone_for_distance_range,
};
use crate::training::session::{
    SessionConfig, SessionData, SessionStatus, TrainingMode, handle_enter_training, mode_is,
};
use crate::world::arena::ArenaConfig;

/// Alternates Center Anchor Reset orb <-> Outer Radial Flick orb across kills.
#[derive(Resource, Debug)]
pub struct SpidershotState {
    pub next_is_center: bool,
    pub pending_outer_angle_deg: Option<f32>,
    session_gen: u64,
}

impl Default for SpidershotState {
    fn default() -> Self {
        Self {
            next_is_center: true,
            pending_outer_angle_deg: None,
            session_gen: 0,
        }
    }
}

impl SessionStatefulModeResource for SpidershotState {
    fn session_generation(&self) -> u64 {
        self.session_gen
    }
    fn set_session_generation(&mut self, generation: u64) {
        self.session_gen = generation;
    }
}

/// Spidershot mode: builds repeatable center-to-outer flick muscle memory.
pub struct SpidershotPlugin;

impl Plugin for SpidershotPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SpidershotState>()
            .add_systems(
                OnEnter(AppState::Training),
                sync_mode_resource_for_session::<SpidershotState>.after(handle_enter_training),
            )
            .add_systems(
                Update,
                sync_mode_resource_for_session::<SpidershotState>
                    .before(TrainingModeSet)
                    .run_if(in_state(AppState::Training)),
            )
            .add_systems(
                Update,
                (record_spidershot_metrics, maintain_spidershot_target)
                    .chain()
                    .in_set(TrainingModeSet)
                    .run_if(in_state(AppState::Training))
                    .run_if(mode_is(TrainingMode::Spidershot)),
            );
    }
}

fn record_spidershot_metrics(
    mut state: ResMut<SpidershotState>,
    mut session: ResMut<SessionData>,
    mut hit_events: MessageReader<TargetHitEvent>,
) {
    if session.status != SessionStatus::Active {
        hit_events.clear();
        return;
    }

    for _ in hit_events.read() {
        if let Some(angle) = state.pending_outer_angle_deg.take() {
            session.flick_angle_sum_deg += f64::from(angle);
            session.flick_samples += 1;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn maintain_spidershot_target(
    config: Res<SessionConfig>,
    adaptive: Option<Res<AdaptiveDifficultyState>>,
    session: Res<SessionData>,
    arena: Res<ArenaConfig>,
    mut spawner: TargetSpawner,
    mut state: ResMut<SpidershotState>,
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
    let center_anchor = Vec3::new(
        0.0,
        arena.eye_height,
        (cam_pos.z - params.spawn_distance_min).clamp(ranged_zone.min.z, ranged_zone.max.z),
    );

    let (pos, alternate_color) = if state.next_is_center {
        state.next_is_center = false;
        state.pending_outer_angle_deg = None;
        (center_anchor, false)
    } else {
        state.next_is_center = true;
        let anchor_forward = (center_anchor - cam_pos).normalize_or(Vec3::NEG_Z);
        let (outer_pos, flick_deg) = compute_angular_offset_position(
            cam_pos,
            anchor_forward,
            &params,
            ranged_zone,
            &mut spawner.rng,
        );
        state.pending_outer_angle_deg = Some(flick_deg);
        (outer_pos, true)
    };

    spawner.spawn(TargetSpec {
        position: pos,
        radius: params.target_radius,
        lifetime: None,
        pattern: MovementPattern::Static,
        alternate_color,
        despawn_on_hit: true,
    });
}
