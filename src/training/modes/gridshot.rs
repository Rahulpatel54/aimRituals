use bevy::prelude::*;

use crate::app::states::AppState;
use crate::camera::PlayerCamera;
pub use crate::targets::components::GridCell;
use crate::targets::components::{MovementPattern, TargetActive, TargetSpec};
use crate::targets::spawning::TargetSpawner;
use crate::training::TrainingModeSet;
use crate::training::difficulty::AdaptiveDifficultyState;
use crate::training::modes::{camera_origin_and_forward, resolve_mode_params};
use crate::training::session::{SessionConfig, SessionData, SessionStatus, TrainingMode, mode_is};
use crate::world::arena::ArenaConfig;

/// Gridshot mode: spawns N simultaneous dots across a configurable 4x4 / 5x5 / 6x6 grid box.
pub struct GridshotPlugin;

impl Plugin for GridshotPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            maintain_gridshot_targets
                .in_set(TrainingModeSet)
                .run_if(in_state(AppState::Training))
                .run_if(mode_is(TrainingMode::Gridshot)),
        );
    }
}

fn maintain_gridshot_targets(
    config: Res<SessionConfig>,
    adaptive: Option<Res<AdaptiveDifficultyState>>,
    session: Res<SessionData>,
    arena: Res<ArenaConfig>,
    mut spawner: TargetSpawner,
    cam_q: Query<&Transform, With<PlayerCamera>>,
    active_q: Query<(&TargetActive, Option<&GridCell>)>,
) {
    if session.status != SessionStatus::Active {
        return;
    }

    let params = resolve_mode_params(&config, adaptive.as_deref());
    let grid_n = usize::from(params.grid_size.clamp(4, 6));
    let total_cells = grid_n * grid_n;
    let needed = params.target_count.clamp(1, 6).min(total_cells);

    let mut active_count = 0usize;
    let mut occupied = [false; 36];
    for (active, maybe_cell) in &active_q {
        if !active.0 {
            continue;
        }
        active_count += 1;
        if let Some(cell) = maybe_cell
            && cell.0 < total_cells
        {
            occupied[cell.0] = true;
        }
    }
    if active_count >= needed {
        return;
    }

    let zone = *spawner.zone;
    let (cam_pos, _) = camera_origin_and_forward(&cam_q, arena.eye_height);
    let box_size = params.grid_box_size.clamp(0.8, 7.5);
    let span_cells = (grid_n - 1).max(1) as f32;
    let (rough_min, rough_max) = zone.inset(params.target_radius.clamp(0.08, 2.5));
    let max_step_x = (rough_max.x - rough_min.x).max(0.1) / span_cells;
    let max_step_y = (rough_max.y - rough_min.y).max(0.1) / span_cells;
    let cell_step = (box_size / (grid_n as f32)).min(max_step_x).min(max_step_y);
    let radius = params.target_radius.min(cell_step * 0.42).max(0.08);
    let (inset_min, inset_max) = zone.inset(radius);
    let half_span = 0.5 * span_cells * cell_step;
    let min_y = (inset_min.y + half_span).min(inset_max.y);
    let max_y = (inset_max.y - half_span).clamp(min_y, inset_max.y);
    let center_y = (arena.eye_height + 0.55).clamp(min_y, max_y);
    let center_z = (cam_pos.z - params.spawn_distance_min).clamp(inset_min.z, inset_max.z);

    let mut free_slots = [0usize; 36];
    let mut free_len = 0usize;
    for (idx, &taken) in occupied[..total_cells].iter().enumerate() {
        if !taken {
            free_slots[free_len] = idx;
            free_len += 1;
        }
    }

    while active_count < needed && free_len > 0 {
        let choice_idx = (spawner.rng.next_u64() as usize) % free_len;
        let pick = free_slots[choice_idx];
        free_len -= 1;
        free_slots[choice_idx] = free_slots[free_len];

        let col = pick % grid_n;
        let row = pick / grid_n;
        let offset_x = (col as f32 - 0.5 * ((grid_n - 1) as f32)) * cell_step;
        let offset_y = (row as f32 - 0.5 * ((grid_n - 1) as f32)) * cell_step;
        let pos = Vec3::new(
            offset_x.clamp(inset_min.x, inset_max.x),
            (center_y + offset_y).clamp(inset_min.y, inset_max.y),
            center_z,
        );

        spawner.spawn_with(
            TargetSpec {
                position: pos,
                radius,
                lifetime: None,
                pattern: MovementPattern::Static,
                alternate_color: false,
                despawn_on_hit: true,
            },
            GridCell(pick),
        );
        active_count += 1;
    }
}
