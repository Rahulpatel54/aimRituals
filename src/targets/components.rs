use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::world::entity_fast::EntityFastMaterial;

/// Active-training-only elapsed clock (pauses during menus, Pause, or Ready/Countdown gates).
///
/// Ensures reaction time and TTK measurements exclude time spent in `Paused` / `Profiles` / `Settings`
/// and prevents firing/motion while waiting for LMB or 3-second countdown.
#[derive(Resource, Debug, Clone, Copy)]
pub struct ActiveTrainingClock {
    pub elapsed_secs: f64,
    pub active: bool,
}

impl Default for ActiveTrainingClock {
    fn default() -> Self {
        Self {
            elapsed_secs: 0.0,
            active: true,
        }
    }
}

/// Configurable trajectory pattern for an aim-training target.
#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum MovementPattern {
    #[default]
    Static,
    Linear {
        velocity: Vec3,
    },
    SineWave {
        axis: Vec3,
        amplitude: f32,
        frequency_hz: f32,
        phase_offset: f32,
    },
    Circular {
        normal: Vec3,
        radius: f32,
        angular_speed: f32,
        phase_offset: f32,
    },
    RandomDirection {
        speed: f32,
        change_interval: f32,
    },
    SmoothRandom {
        speed: f32,
        change_interval: f32,
        turn_rate: f32,
    },
    ReactiveStrafe {
        speed: f32,
        change_interval: f32,
        vertical_bob: f32,
    },
}

impl MovementPattern {
    /// Human-readable short pattern identifier for logging and UI indicators.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Static => "Static",
            Self::Linear { .. } => "Linear",
            Self::SineWave { .. } => "SineWave",
            Self::Circular { .. } => "Circular",
            Self::RandomDirection { .. } => "RandomDirection",
            Self::SmoothRandom { .. } => "SmoothRandom",
            Self::ReactiveStrafe { .. } => "ReactiveStrafe",
        }
    }
}

/// Core immutable-per-lifetime specification stored on each spawned target entity.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct TargetData {
    pub radius: f32,
    pub spawn_origin: Vec3,
    pub lifetime: Option<f32>,
    pub pattern: MovementPattern,
    pub despawn_on_hit: bool,
    pub spawned_at_secs: f64,
}

/// Pool-aware active flag identifying targets eligible for ray-sphere hit detection and movement.
///
/// Toggled in-place (`TargetActive(false)` on pool release) so pooled target entities stay in
/// one fixed ECS archetype with zero table migrations per kill/spawn.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TargetActive(pub bool);

impl TargetActive {
    pub const ACTIVE: Self = Self(true);
    pub const INACTIVE: Self = Self(false);
}

/// Marker assigning an active Gridshot sphere to a fixed slot `[0, N*N)` so dots never collide.
#[derive(Component, Debug, Clone, Copy)]
pub struct GridCell(pub usize);

/// Optional target health pool attached by HP Tracking / Regen modes.
#[derive(Component, Debug, Clone, Copy)]
pub struct TargetHp {
    pub current: f32,
    pub max: f32,
    pub off_target_secs: f32,
}

impl TargetHp {
    pub const fn full(max: f32) -> Self {
        Self {
            current: max,
            max,
            off_target_secs: 0.0,
        }
    }

    #[inline]
    pub fn ratio(self) -> f32 {
        if self.max <= 0.0 {
            0.0
        } else {
            (self.current / self.max).clamp(0.0, 1.0)
        }
    }
}

/// Compact runtime state mutated by the movement system with zero heap allocations.
#[derive(Component, Debug, Clone, Copy)]
pub struct MovementState {
    pub elapsed: f32,
    pub velocity: Vec3,
    pub current_dir: Vec3,
    pub target_dir: Vec3,
    pub basis_right: Vec3,
    pub basis_up: Vec3,
    pub dir_timer: f32,
    pub rng_state: u64,
}

/// Value specification passed to [`crate::targets::spawning::spawn_target`].
#[derive(Debug, Clone, Copy)]
pub struct TargetSpec {
    pub position: Vec3,
    pub radius: f32,
    pub lifetime: Option<f32>,
    pub pattern: MovementPattern,
    pub alternate_color: bool,
    pub despawn_on_hit: bool,
}

impl Default for TargetSpec {
    fn default() -> Self {
        Self {
            position: Vec3::new(0.0, 1.7, -6.0),
            radius: 0.42,
            lifetime: None,
            pattern: MovementPattern::Static,
            alternate_color: false,
            despawn_on_hit: true,
        }
    }
}

/// Shared GPU handles reused across all spawned targets (zero per-target GPU buffer allocations).
#[derive(Resource, Debug, Clone)]
pub struct TargetAssets {
    pub unit_sphere_mesh: Handle<Mesh>,
    pub primary_material: Handle<EntityFastMaterial>,
    pub secondary_material: Handle<EntityFastMaterial>,
}

/// Per-session target entity pool reusing GPU/render-world target entities without churn.
#[derive(Resource, Debug, Default)]
pub struct TargetEntityPool {
    free: Vec<Entity>,
}

impl TargetEntityPool {
    /// Pops a previously released target entity for immediate reuse.
    #[inline]
    pub fn pop(&mut self) -> Option<Entity> {
        self.free.pop()
    }

    /// Marks `entity` as released for reuse; returns `false` if already released this tick.
    #[inline]
    pub fn release(&mut self, entity: Entity) -> bool {
        if self.free.contains(&entity) {
            return false;
        }
        self.free.push(entity);
        true
    }

    /// Returns `true` if `entity` is already queued in the pool.
    #[inline]
    pub fn is_released(&self, entity: Entity) -> bool {
        self.free.contains(&entity)
    }

    /// Drops all tracked pooled entity IDs (typically paired with [`clear_all_targets`]).
    #[inline]
    pub fn clear(&mut self) {
        self.free.clear();
    }
}

/// Lightweight deterministic XorShift64 PRNG so target spawning requires no external crate.
#[derive(Resource, Debug, Clone, Copy)]
pub struct TargetRng {
    state: u64,
}

impl Default for TargetRng {
    fn default() -> Self {
        Self::new(0xA1F0_9E37_79B9_7F4A)
    }
}

impl TargetRng {
    /// Creates a new PRNG seeded with a non-zero state.
    pub fn new(seed: u64) -> Self {
        let safe_seed = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        };
        Self { state: safe_seed }
    }

    /// Returns the internal PRNG state word without advancing it.
    #[inline]
    pub const fn state(self) -> u64 {
        self.state
    }

    /// Generates the next pseudo-random `u64`.
    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    /// Generates a float uniformly distributed in `[0.0, 1.0)`.
    #[inline]
    pub fn next_f32(&mut self) -> f32 {
        let bits = (self.next_u64() >> 40) as u32;
        (bits as f32) * (1.0 / 16_777_216.0)
    }

    /// Generates a float uniformly distributed in `[min, max]`.
    #[inline]
    pub fn range_f32(&mut self, min: f32, max: f32) -> f32 {
        if max <= min {
            return min;
        }
        min + (max - min) * self.next_f32()
    }

    /// Generates an approximately uniform unit direction vector in 3D space.
    pub fn random_unit_vec3(&mut self) -> Vec3 {
        let z = self.range_f32(-0.85, 0.85);
        let theta = self.range_f32(0.0, std::f32::consts::TAU);
        let r = (1.0 - z * z).max(0.0).sqrt();
        Vec3::new(r * theta.cos(), z, r * theta.sin()).normalize_or(Vec3::X)
    }
}
