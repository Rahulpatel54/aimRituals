use bevy::prelude::*;

use crate::targets::components::{
    ActiveTrainingClock, MovementState, TargetActive, TargetData, TargetEntityPool,
};
use crate::targets::events::TargetExpiredEvent;
use crate::targets::spawning::release_or_despawn_target;

/// Advances the active-training-only clock while `AppState::Training` is active and started.
pub fn advance_active_training_clock(time: Res<Time>, mut clock: ResMut<ActiveTrainingClock>) {
    if !clock.active {
        return;
    }
    clock.elapsed_secs += time.delta_secs_f64();
}

/// Expires timed targets cleanly, pooling/despawning them and emitting [`TargetExpiredEvent`].
pub fn expire_targets(
    mut commands: Commands,
    clock: Res<ActiveTrainingClock>,
    mut pool: Option<ResMut<TargetEntityPool>>,
    query: Query<(
        Entity,
        &Transform,
        &TargetData,
        &MovementState,
        &TargetActive,
    )>,
    mut expired_events: MessageWriter<TargetExpiredEvent>,
) {
    if !clock.active {
        return;
    }
    let now_secs = clock.elapsed_secs;
    for (entity, tf, data, state, active) in &query {
        let Some(limit_secs) = data.lifetime else {
            continue;
        };
        if !active.0 || pool.as_ref().is_some_and(|p| p.is_released(entity)) {
            continue;
        }
        if state.elapsed >= limit_secs {
            release_or_despawn_target(&mut commands, pool.as_deref_mut(), entity);
            expired_events.write(TargetExpiredEvent {
                entity,
                position: tf.translation,
                lifetime_secs: (now_secs - data.spawned_at_secs).max(0.0),
            });
            tracing::debug!(?entity, limit_secs, "Target expired");
        }
    }
}

/// Clears active and pooled arena targets when exiting back to menus or results.
pub fn clear_all_targets(
    mut commands: Commands,
    query: Query<Entity, With<TargetData>>,
    mut pool: Option<ResMut<TargetEntityPool>>,
) {
    for entity in &query {
        commands.entity(entity).despawn();
    }
    if let Some(ref mut pool) = pool {
        pool.clear();
    }
}
