use bevy::prelude::*;

use crate::targets::components::MovementPattern;

/// Emitted when a shot intersects an active target sphere.
#[derive(Message, Debug, Clone, Copy)]
pub struct TargetHitEvent {
    pub entity: Entity,
    pub position: Vec3,
    pub hit_point: Vec3,
    pub distance: f32,
    pub reaction_time_secs: f64,
    pub pattern: MovementPattern,
}

/// Emitted when a player shot fires and hits no active target.
#[derive(Message, Debug, Clone, Copy)]
pub struct TargetMissEvent {
    pub ray_origin: Vec3,
    pub ray_direction: Vec3,
}

/// Emitted whenever a target entity is spawned and becomes active.
#[derive(Message, Debug, Clone, Copy)]
pub struct TargetSpawnedEvent {
    pub entity: Entity,
    pub position: Vec3,
    pub radius: f32,
    pub pattern: MovementPattern,
}

/// Emitted when a timed target reaches its configured lifetime without being hit.
#[derive(Message, Debug, Clone, Copy)]
pub struct TargetExpiredEvent {
    pub entity: Entity,
    pub position: Vec3,
    pub lifetime_secs: f64,
}

/// Emitted on every primary fire input in `AppState::Training` for viewmodel recoil feedback.
#[derive(Message, Debug, Clone, Copy)]
pub struct ShotFiredEvent {
    pub hit: bool,
}
