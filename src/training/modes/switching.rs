use bevy::prelude::*;

use crate::app::states::AppState;
use crate::camera::PlayerCamera;
use crate::targets::components::{TargetActive, TargetSpec};
use crate::targets::events::TargetHitEvent;
use crate::targets::spawning::{TargetSpawner, random_point_in_zone};
use crate::training::TrainingModeSet;
use crate::training::difficulty::{AdaptiveDifficultyState, build_movement_pattern};
use crate::training::modes::{
    SessionStatefulModeResource, camera_origin_and_forward, fill_active_positions,
    resolve_mode_params, sync_mode_resource_for_session, zone_for_distance_range,
};
use crate::training::session::{
    SessionConfig, SessionData, SessionStatus, TrainingMode, handle_enter_training, mode_is,
};
use crate::world::arena::ArenaConfig;

#[derive(Resource, Default, Debug)]
struct SwitchingSpawnSeq {
    seq: usize,
    session_gen: u64,
}

impl SessionStatefulModeResource for SwitchingSpawnSeq {
    fn session_generation(&self) -> u64 {
        self.session_gen
    }
    fn set_session_generation(&mut self, generation: u64) {
        self.session_gen = generation;
    }
}

/// Plugin implementing **Target Switching**: multiple simultaneous moving targets with transition timing.
pub struct TargetSwitchingPlugin;

impl Plugin for TargetSwitchingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SwitchingSpawnSeq>()
            .add_systems(
                OnEnter(AppState::Training),
                sync_mode_resource_for_session::<SwitchingSpawnSeq>.after(handle_enter_training),
            )
            .add_systems(
                Update,
                sync_mode_resource_for_session::<SwitchingSpawnSeq>
                    .before(TrainingModeSet)
                    .run_if(in_state(AppState::Training)),
            )
            .add_systems(
                Update,
                (record_switching_telemetry, maintain_switching_targets)
                    .chain()
                    .in_set(TrainingModeSet)
                    .run_if(in_state(AppState::Training))
                    .run_if(mode_is(TrainingMode::TargetSwitching)),
            );
    }
}

#[allow(clippy::too_many_arguments)]
fn maintain_switching_targets(
    config: Res<SessionConfig>,
    adaptive: Option<Res<AdaptiveDifficultyState>>,
    session: Res<SessionData>,
    arena: Res<ArenaConfig>,
    mut spawner: TargetSpawner,
    cam_q: Query<&Transform, With<PlayerCamera>>,
    active_q: Query<(&Transform, &TargetActive)>,
    mut scratch_positions: Local<Vec<Vec3>>,
    mut spawn_seq: ResMut<SwitchingSpawnSeq>,
) {
    if session.status != SessionStatus::Active {
        return;
    }

    let params = resolve_mode_params(&config, adaptive.as_deref());
    let desired = params.target_count.clamp(2, 8);
    fill_active_positions(&active_q, &mut scratch_positions);
    let current = scratch_positions.len();
    if current >= desired {
        return;
    }

    let (cam_pos, _) = camera_origin_and_forward(&cam_q, arena.eye_height);
    let ranged_zone = zone_for_distance_range(
        *spawner.zone,
        cam_pos,
        params.spawn_distance_min,
        params.spawn_distance_max,
    );

    let needed = desired - current;

    for _ in 0..needed {
        let pos = random_point_in_zone(
            ranged_zone,
            params.target_radius,
            &scratch_positions,
            1.9,
            &mut spawner.rng,
        );
        let sign = if (spawn_seq.seq & 1) == 0 { 1.0 } else { -1.0 };
        let alternate_color = (spawn_seq.seq & 1) == 1;
        spawn_seq.seq = spawn_seq.seq.wrapping_add(1);

        let pattern = build_movement_pattern(
            params.tracking_pattern,
            params.target_speed,
            params.direction_change_interval,
            spawner.rng.range_f32(0.0, std::f32::consts::TAU),
            sign,
        );

        spawner.spawn(TargetSpec {
            position: pos,
            radius: params.target_radius,
            lifetime: None,
            pattern,
            alternate_color,
            despawn_on_hit: true,
        });
        scratch_positions.push(pos);
    }
}

fn record_switching_telemetry(
    mut session: ResMut<SessionData>,
    mut hit_events: MessageReader<TargetHitEvent>,
) {
    if session.status != SessionStatus::Active {
        hit_events.clear();
        return;
    }

    for _ in hit_events.read() {
        let now = f64::from(session.elapsed_secs);
        if let Some(prev) = session.last_hit_elapsed_secs {
            let delta_ms = ((now - prev) * 1000.0).max(0.0);
            session.switch_time_sum_ms += delta_ms;
            session.switch_samples += 1;
        }
        session.last_hit_elapsed_secs = Some(now);
    }
}
