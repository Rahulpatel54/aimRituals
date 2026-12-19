use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::targets::components::{
    ActiveTrainingClock, MovementPattern, MovementState, TargetActive, TargetData,
};
use crate::targets::events::{TargetExpiredEvent, TargetHitEvent, TargetMissEvent};
use crate::training::session::{SessionConfig, SessionData, SessionStatus, TrainingMode};

/// Selectable difficulty tier for any training mode.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DifficultyPreset {
    Easy,
    #[default]
    Medium,
    Hard,
    Custom,
}

impl DifficultyPreset {
    pub const ALL: [Self; 4] = [Self::Easy, Self::Medium, Self::Hard, Self::Custom];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Easy => "easy",
            Self::Medium => "medium",
            Self::Hard => "hard",
            Self::Custom => "custom",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Easy => "Easy",
            Self::Medium => "Medium",
            Self::Hard => "Hard",
            Self::Custom => "Custom",
        }
    }

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw {
            "easy" => Some(Self::Easy),
            "medium" => Some(Self::Medium),
            "hard" => Some(Self::Hard),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }
}

/// Movement behavior selector exposed in Tracking, HP Tracking, Strafeshot, and Switching setup.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TrackingMovementKind {
    Linear,
    SineWave,
    Circular,
    RandomDirection,
    #[default]
    SmoothRandom,
    ReactiveStrafe,
}

impl TrackingMovementKind {
    pub const ALL: [Self; 6] = [
        Self::Linear,
        Self::SineWave,
        Self::Circular,
        Self::RandomDirection,
        Self::SmoothRandom,
        Self::ReactiveStrafe,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::SineWave => "sine_wave",
            Self::Circular => "circular",
            Self::RandomDirection => "random_direction",
            Self::SmoothRandom => "smooth_random",
            Self::ReactiveStrafe => "reactive_strafe",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Linear => "Linear",
            Self::SineWave => "Sine Wave",
            Self::Circular => "Circular",
            Self::RandomDirection => "Random Direction",
            Self::SmoothRandom => "Smooth Random",
            Self::ReactiveStrafe => "Reactive Strafe (AD-AD)",
        }
    }

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw {
            "linear" => Some(Self::Linear),
            "sine_wave" => Some(Self::SineWave),
            "circular" => Some(Self::Circular),
            "random_direction" => Some(Self::RandomDirection),
            "smooth_random" => Some(Self::SmoothRandom),
            "reactive_strafe" => Some(Self::ReactiveStrafe),
            _ => None,
        }
    }
}

const fn default_grid_size() -> u8 {
    4
}

const fn default_grid_box_size() -> f32 {
    3.6
}

const fn default_hp_ttk_secs() -> f32 {
    0.90
}

const fn default_target_lifetime_secs() -> f32 {
    0.90
}

/// Concrete tuning and layout options applied by the active training mode plugin.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ModeDifficultyParams {
    pub target_radius: f32,
    pub target_speed: f32,
    pub spawn_distance_min: f32,
    pub spawn_distance_max: f32,
    pub angular_range_deg: f32,
    pub min_angular_offset_deg: f32,
    pub target_count: usize,
    pub direction_change_interval: f32,
    pub tracking_pattern: TrackingMovementKind,
    #[serde(default = "default_grid_size")]
    pub grid_size: u8,
    #[serde(default = "default_grid_box_size")]
    pub grid_box_size: f32,
    #[serde(default)]
    pub hp_hold_to_fire: bool,
    #[serde(default)]
    pub hp_regen_enabled: bool,
    #[serde(default = "default_hp_ttk_secs")]
    pub hp_ttk_secs: f32,
    #[serde(default = "default_target_lifetime_secs")]
    pub target_lifetime_secs: f32,
    #[serde(default)]
    pub strafe_vertical_bob: f32,
}

impl Default for ModeDifficultyParams {
    fn default() -> Self {
        preset_params(TrainingMode::StaticClicking, DifficultyPreset::Medium)
    }
}

impl ModeDifficultyParams {
    /// Clamps custom user-edited values into safe physical arena and mode bounds.
    pub fn sanitized(mut self, mode: TrainingMode) -> Self {
        self.target_radius = self.target_radius.clamp(0.095, 0.90);
        self.target_speed = self.target_speed.clamp(0.5, 9.0);
        self.spawn_distance_min = self.spawn_distance_min.clamp(7.0, 15.0);
        self.spawn_distance_max = self.spawn_distance_max.clamp(self.spawn_distance_min, 17.5);
        self.min_angular_offset_deg = self.min_angular_offset_deg.clamp(2.0, 25.0);
        self.angular_range_deg = self
            .angular_range_deg
            .clamp(self.min_angular_offset_deg + 2.0, 50.0);
        self.direction_change_interval = self.direction_change_interval.clamp(0.25, 3.0);
        self.grid_size = self.grid_size.clamp(4, 6);
        self.grid_box_size = self.grid_box_size.clamp(0.8, 7.5);
        self.hp_ttk_secs = self.hp_ttk_secs.clamp(0.35, 2.5);
        self.target_lifetime_secs = self.target_lifetime_secs.clamp(0.40, 2.20);
        self.strafe_vertical_bob = self.strafe_vertical_bob.clamp(0.0, 1.2);
        self.target_count = match mode {
            TrainingMode::StaticClicking | TrainingMode::RandomChaos => {
                self.target_count.clamp(1, 10)
            }
            TrainingMode::Gridshot | TrainingMode::Strafeshot => self.target_count.clamp(1, 6),
            TrainingMode::HpTracking => self.target_count.clamp(1, 5),
            TrainingMode::TargetSwitching => self.target_count.clamp(2, 8),
            TrainingMode::Microshot => self.target_count.clamp(1, 3),
            TrainingMode::Flick
            | TrainingMode::Tracking
            | TrainingMode::Spidershot
            | TrainingMode::ReflexShot => 1,
        };
        self
    }

    /// Preserves direct mode configurables when switching difficulty tiers (`Easy`/`Medium`/`Hard`).
    pub fn with_interactive_overrides(mut self, source: Self, mode: TrainingMode) -> Self {
        match mode {
            TrainingMode::StaticClicking
            | TrainingMode::TargetSwitching
            | TrainingMode::RandomChaos
            | TrainingMode::Microshot => {
                self.target_count = source.target_count;
            }
            TrainingMode::Gridshot => {
                self.target_count = source.target_count;
                self.grid_size = source.grid_size;
                self.grid_box_size = source.grid_box_size;
            }
            TrainingMode::Strafeshot => {
                self.target_count = source.target_count;
                self.strafe_vertical_bob = source.strafe_vertical_bob;
                self.tracking_pattern = source.tracking_pattern;
            }
            TrainingMode::Tracking => {
                self.tracking_pattern = source.tracking_pattern;
            }
            TrainingMode::HpTracking => {
                self.target_count = source.target_count;
                self.hp_hold_to_fire = source.hp_hold_to_fire;
                self.hp_regen_enabled = source.hp_regen_enabled;
                self.tracking_pattern = source.tracking_pattern;
            }
            TrainingMode::ReflexShot | TrainingMode::Flick | TrainingMode::Spidershot => {}
        }
        self.sanitized(mode)
    }
}

/// Concise builder keeping mode preset tables readable and uniform.
#[allow(clippy::too_many_arguments)]
const fn make_params(
    target_radius: f32,
    target_speed: f32,
    spawn_distance_min: f32,
    spawn_distance_max: f32,
    angular_range_deg: f32,
    min_angular_offset_deg: f32,
    target_count: usize,
    direction_change_interval: f32,
    tracking_pattern: TrackingMovementKind,
) -> ModeDifficultyParams {
    ModeDifficultyParams {
        target_radius,
        target_speed,
        spawn_distance_min,
        spawn_distance_max,
        angular_range_deg,
        min_angular_offset_deg,
        target_count,
        direction_change_interval,
        tracking_pattern,
        grid_size: default_grid_size(),
        grid_box_size: default_grid_box_size(),
        hp_hold_to_fire: false,
        hp_regen_enabled: false,
        hp_ttk_secs: default_hp_ttk_secs(),
        target_lifetime_secs: default_target_lifetime_secs(),
        strafe_vertical_bob: 0.0,
    }
}

/// Returns tuned preset parameters for `(mode, preset)` (`Custom` falls back to `Medium` defaults).
pub fn preset_params(mode: TrainingMode, preset: DifficultyPreset) -> ModeDifficultyParams {
    let tier = match preset {
        DifficultyPreset::Custom => DifficultyPreset::Medium,
        other => other,
    };

    let base = match (mode, tier) {
        // Static Clicking (1-10 simultaneous targets; default 3)
        (TrainingMode::StaticClicking, DifficultyPreset::Easy) => make_params(
            0.42,
            0.0,
            8.5,
            12.0,
            22.0,
            8.0,
            3,
            1.0,
            TrackingMovementKind::SmoothRandom,
        ),
        (TrainingMode::StaticClicking, DifficultyPreset::Medium) => make_params(
            0.30,
            0.0,
            9.5,
            13.5,
            28.0,
            9.0,
            3,
            1.0,
            TrackingMovementKind::SmoothRandom,
        ),
        (TrainingMode::StaticClicking, DifficultyPreset::Hard) => make_params(
            0.21,
            0.0,
            10.5,
            15.0,
            34.0,
            10.0,
            3,
            1.0,
            TrackingMovementKind::SmoothRandom,
        ),

        // Flick Training
        (TrainingMode::Flick, DifficultyPreset::Easy) => make_params(
            0.44,
            0.0,
            9.0,
            12.5,
            22.0,
            10.0,
            1,
            1.0,
            TrackingMovementKind::SmoothRandom,
        ),
        (TrainingMode::Flick, DifficultyPreset::Medium) => make_params(
            0.32,
            0.0,
            10.0,
            13.5,
            32.0,
            15.0,
            1,
            1.0,
            TrackingMovementKind::SmoothRandom,
        ),
        (TrainingMode::Flick, DifficultyPreset::Hard) => make_params(
            0.22,
            0.0,
            10.5,
            15.0,
            44.0,
            22.0,
            1,
            1.0,
            TrackingMovementKind::SmoothRandom,
        ),

        // Tracking (Enhanced with ReactiveStrafe)
        (TrainingMode::Tracking, DifficultyPreset::Easy) => make_params(
            0.48,
            1.8,
            9.0,
            11.0,
            22.0,
            8.0,
            1,
            1.75,
            TrackingMovementKind::SineWave,
        ),
        (TrainingMode::Tracking, DifficultyPreset::Medium) => make_params(
            0.36,
            2.55,
            9.5,
            12.0,
            28.0,
            10.0,
            1,
            1.25,
            TrackingMovementKind::SmoothRandom,
        ),
        (TrainingMode::Tracking, DifficultyPreset::Hard) => make_params(
            0.26,
            3.24,
            10.0,
            13.0,
            34.0,
            12.0,
            1,
            0.92,
            TrackingMovementKind::ReactiveStrafe,
        ),

        // Target Switching
        (TrainingMode::TargetSwitching, DifficultyPreset::Easy) => make_params(
            0.45,
            1.5,
            9.0,
            12.0,
            24.0,
            8.0,
            3,
            1.75,
            TrackingMovementKind::Linear,
        ),
        (TrainingMode::TargetSwitching, DifficultyPreset::Medium) => make_params(
            0.34,
            2.1,
            9.5,
            13.0,
            32.0,
            11.0,
            4,
            1.35,
            TrackingMovementKind::SmoothRandom,
        ),
        (TrainingMode::TargetSwitching, DifficultyPreset::Hard) => make_params(
            0.25,
            2.7,
            10.0,
            14.0,
            40.0,
            14.0,
            6,
            1.08,
            TrackingMovementKind::RandomDirection,
        ),

        // HP Tracking (1-5 targets, Hover/Hold Click, HP Regen On/Off)
        (TrainingMode::HpTracking, DifficultyPreset::Easy) => {
            let mut p = make_params(
                0.44,
                1.8,
                8.5,
                11.5,
                22.0,
                8.0,
                1,
                1.45,
                TrackingMovementKind::SmoothRandom,
            );
            p.hp_ttk_secs = 0.70;
            p
        }
        (TrainingMode::HpTracking, DifficultyPreset::Medium) => {
            let mut p = make_params(
                0.35,
                2.45,
                9.0,
                12.5,
                28.0,
                10.0,
                1,
                1.05,
                TrackingMovementKind::ReactiveStrafe,
            );
            p.hp_ttk_secs = 0.90;
            p
        }
        (TrainingMode::HpTracking, DifficultyPreset::Hard) => {
            let mut p = make_params(
                0.27,
                3.06,
                9.5,
                13.5,
                34.0,
                12.0,
                3,
                0.80,
                TrackingMovementKind::ReactiveStrafe,
            );
            p.hp_ttk_secs = 1.05;
            p.hp_regen_enabled = true;
            p
        }

        // Gridshot (configurable 4x4 / 5x5 / 6x6 grid, box size 0.8-7.5 m, and 1-6 dots)
        (TrainingMode::Gridshot, DifficultyPreset::Easy) => {
            let mut p = make_params(
                0.44,
                0.0,
                9.5,
                9.5,
                24.0,
                6.0,
                3,
                1.0,
                TrackingMovementKind::SmoothRandom,
            );
            p.grid_size = 4;
            p.grid_box_size = 3.2;
            p
        }
        (TrainingMode::Gridshot, DifficultyPreset::Medium) => {
            let mut p = make_params(
                0.34,
                0.0,
                10.0,
                10.0,
                28.0,
                8.0,
                3,
                1.0,
                TrackingMovementKind::SmoothRandom,
            );
            p.grid_size = 4;
            p.grid_box_size = 3.6;
            p
        }
        (TrainingMode::Gridshot, DifficultyPreset::Hard) => {
            let mut p = make_params(
                0.25,
                0.0,
                10.5,
                10.5,
                34.0,
                10.0,
                4,
                1.0,
                TrackingMovementKind::SmoothRandom,
            );
            p.grid_size = 5;
            p.grid_box_size = 4.2;
            p
        }

        // Strafeshot (Dynamic AD-AD Clicking)
        (TrainingMode::Strafeshot, DifficultyPreset::Easy) => {
            let mut p = make_params(
                0.42,
                1.8,
                8.5,
                11.5,
                22.0,
                8.0,
                3,
                1.3,
                TrackingMovementKind::ReactiveStrafe,
            );
            p.strafe_vertical_bob = 0.0;
            p
        }
        (TrainingMode::Strafeshot, DifficultyPreset::Medium) => {
            let mut p = make_params(
                0.32,
                2.5,
                9.0,
                12.5,
                28.0,
                10.0,
                3,
                0.98,
                TrackingMovementKind::ReactiveStrafe,
            );
            p.strafe_vertical_bob = 0.20;
            p
        }
        (TrainingMode::Strafeshot, DifficultyPreset::Hard) => {
            let mut p = make_params(
                0.23,
                3.12,
                9.5,
                13.5,
                34.0,
                12.0,
                4,
                0.74,
                TrackingMovementKind::ReactiveStrafe,
            );
            p.strafe_vertical_bob = 0.33;
            p
        }

        // Spidershot (Center anchor reset <-> outer radial flick)
        (TrainingMode::Spidershot, DifficultyPreset::Easy) => make_params(
            0.44,
            0.0,
            8.5,
            10.5,
            22.0,
            10.0,
            1,
            1.0,
            TrackingMovementKind::SmoothRandom,
        ),
        (TrainingMode::Spidershot, DifficultyPreset::Medium) => make_params(
            0.32,
            0.0,
            9.0,
            11.5,
            32.0,
            15.0,
            1,
            1.0,
            TrackingMovementKind::SmoothRandom,
        ),
        (TrainingMode::Spidershot, DifficultyPreset::Hard) => make_params(
            0.22,
            0.0,
            9.5,
            12.5,
            44.0,
            22.0,
            1,
            1.0,
            TrackingMovementKind::SmoothRandom,
        ),

        // Microshot (Tight cluster precision micro-flicks)
        (TrainingMode::Microshot, DifficultyPreset::Easy) => make_params(
            0.28,
            0.0,
            9.5,
            11.5,
            12.0,
            4.0,
            3,
            1.0,
            TrackingMovementKind::SmoothRandom,
        ),
        (TrainingMode::Microshot, DifficultyPreset::Medium) => make_params(
            0.21,
            0.0,
            10.0,
            12.5,
            9.5,
            3.0,
            3,
            1.0,
            TrackingMovementKind::SmoothRandom,
        ),
        (TrainingMode::Microshot, DifficultyPreset::Hard) => make_params(
            0.15,
            0.0,
            10.5,
            13.5,
            7.5,
            2.5,
            3,
            1.0,
            TrackingMovementKind::SmoothRandom,
        ),

        // Reflex Shot (Timed fast-reaction orbs)
        (TrainingMode::ReflexShot, DifficultyPreset::Easy) => {
            let mut p = make_params(
                0.42,
                0.0,
                8.5,
                11.5,
                22.0,
                8.0,
                1,
                1.0,
                TrackingMovementKind::SmoothRandom,
            );
            p.target_lifetime_secs = 1.65;
            p
        }
        (TrainingMode::ReflexShot, DifficultyPreset::Medium) => {
            let mut p = make_params(
                0.32,
                0.0,
                9.0,
                12.5,
                30.0,
                12.0,
                1,
                1.0,
                TrackingMovementKind::SmoothRandom,
            );
            p.target_lifetime_secs = 1.30;
            p
        }
        (TrainingMode::ReflexShot, DifficultyPreset::Hard) => {
            let mut p = make_params(
                0.24,
                0.0,
                9.5,
                13.5,
                38.0,
                16.0,
                1,
                1.0,
                TrackingMovementKind::SmoothRandom,
            );
            p.target_lifetime_secs = 1.00;
            p
        }

        // Random Chaos Mode (Mixed sizes, patterns, speeds, and erratic movements)
        (TrainingMode::RandomChaos, DifficultyPreset::Easy) => {
            let mut p = make_params(
                0.42,
                1.8,
                8.0,
                12.5,
                26.0,
                8.0,
                3,
                1.35,
                TrackingMovementKind::RandomDirection,
            );
            p.target_lifetime_secs = 2.20;
            p
        }
        (TrainingMode::RandomChaos, DifficultyPreset::Medium) => {
            let mut p = make_params(
                0.32,
                2.45,
                8.0,
                14.0,
                34.0,
                10.0,
                4,
                1.05,
                TrackingMovementKind::RandomDirection,
            );
            p.target_lifetime_secs = 1.95;
            p
        }
        (TrainingMode::RandomChaos, DifficultyPreset::Hard) => {
            let mut p = make_params(
                0.24,
                3.12,
                8.5,
                15.5,
                42.0,
                12.0,
                6,
                0.83,
                TrackingMovementKind::ReactiveStrafe,
            );
            p.target_lifetime_secs = 1.75;
            p
        }

        (_, DifficultyPreset::Custom) => {
            unreachable!("custom tier is normalized to Medium above")
        }
    };

    base.sanitized(mode)
}

/// Builds a concrete [`MovementPattern`] for dynamic Tracking / Switching / Strafeshot targets.
pub fn build_movement_pattern(
    kind: TrackingMovementKind,
    speed: f32,
    change_interval: f32,
    phase_offset: f32,
    sign: f32,
) -> MovementPattern {
    build_movement_pattern_with_bob(kind, speed, change_interval, phase_offset, sign, 0.0)
}

/// Variant of [`build_movement_pattern`] supporting vertical strafe bob (e.g. Pasu Strafeshot).
pub fn build_movement_pattern_with_bob(
    kind: TrackingMovementKind,
    speed: f32,
    change_interval: f32,
    phase_offset: f32,
    sign: f32,
    vertical_bob: f32,
) -> MovementPattern {
    let dir_sign = if sign < 0.0 { -1.0 } else { 1.0 };
    match kind {
        TrackingMovementKind::Linear => MovementPattern::Linear {
            velocity: Vec3::new(dir_sign * speed, 0.35 * dir_sign, 0.0),
        },
        TrackingMovementKind::SineWave => MovementPattern::SineWave {
            axis: Vec3::X,
            amplitude: (speed * 1.15).clamp(1.8, 5.0),
            frequency_hz: (speed / 5.5).clamp(0.35, 1.15),
            phase_offset,
        },
        TrackingMovementKind::Circular => MovementPattern::Circular {
            normal: Vec3::Z,
            radius: (speed * 0.48).clamp(1.0, 2.2),
            angular_speed: speed * 0.72 * dir_sign,
            phase_offset,
        },
        TrackingMovementKind::RandomDirection => MovementPattern::RandomDirection {
            speed,
            change_interval,
        },
        TrackingMovementKind::SmoothRandom => MovementPattern::SmoothRandom {
            speed,
            change_interval,
            turn_rate: (4.5 / change_interval.max(0.35)).clamp(3.0, 8.5),
        },
        TrackingMovementKind::ReactiveStrafe => MovementPattern::ReactiveStrafe {
            speed,
            change_interval,
            vertical_bob: vertical_bob.clamp(0.0, 1.2),
        },
    }
}

/// Minimum and maximum real-time pace multiplier applied by Adaptive Custom mode.
pub const ADAPTIVE_PACE_MIN: f32 = 0.65;
pub const ADAPTIVE_PACE_MAX: f32 = 1.65;
const ADAPTIVE_TRACKING_WINDOW_SECS: f32 = 0.30;

/// Live pace-adaptive controller active when [`DifficultyPreset::Custom`] is selected.
///
/// Instead of a fixed linear speed ramp over time, this tracks the player's actual speed,
/// hit accuracy, reaction/expiration rate, and continuous tracking accuracy in real time,
/// tightening speed, spread, size, and timing dynamically to match their pace.
#[derive(Resource, Debug, Clone)]
pub struct AdaptiveDifficultyState {
    pub session_gen: u64,
    pub pace_factor: f32,
    pub ema_accuracy: f32,
    pub ema_hit_interval_secs: f32,
    pub streak: u32,
    pub last_hit_at_secs: Option<f64>,
    pub eval_accum_secs: f32,
    pub prev_tracking_elapsed_secs: f64,
    pub prev_tracking_on_target_secs: f64,
    pub applied_move_scale: f32,
    pub applied_interval_scale: f32,
}

impl Default for AdaptiveDifficultyState {
    fn default() -> Self {
        Self {
            session_gen: 0,
            pace_factor: 1.0,
            ema_accuracy: 0.85,
            ema_hit_interval_secs: 0.65,
            streak: 0,
            last_hit_at_secs: None,
            eval_accum_secs: 0.0,
            prev_tracking_elapsed_secs: 0.0,
            prev_tracking_on_target_secs: 0.0,
            applied_move_scale: 1.0,
            applied_interval_scale: 1.0,
        }
    }
}

/// Expected baseline seconds per kill used as the neutral reference (`1.0x`) for click cadence adaptation.
pub fn baseline_hit_cadence_secs(mode: TrainingMode, base: &ModeDifficultyParams) -> f32 {
    match mode {
        TrainingMode::Gridshot => 0.42,
        TrainingMode::StaticClicking => 0.54,
        TrainingMode::Microshot => 0.50,
        TrainingMode::Spidershot => 0.58,
        TrainingMode::Flick => 0.66,
        TrainingMode::ReflexShot => (base.target_lifetime_secs * 0.64).clamp(0.38, 1.30),
        TrainingMode::Strafeshot => 0.66,
        TrainingMode::TargetSwitching => 0.68,
        TrainingMode::RandomChaos => 0.74,
        TrainingMode::HpTracking => (base.hp_ttk_secs + 0.35).clamp(0.65, 2.50),
        TrainingMode::Tracking => 0.65,
    }
}

impl AdaptiveDifficultyState {
    /// Resets adaptive pace back to the player's baseline for a fresh session or routine step.
    pub fn reset_for_session(
        &mut self,
        generation: u64,
        mode: TrainingMode,
        base: &ModeDifficultyParams,
    ) {
        *self = Self {
            session_gen: generation,
            ema_hit_interval_secs: baseline_hit_cadence_secs(mode, base),
            ..Self::default()
        };
    }

    /// Updates pace multiplier after a confirmed hit event cleanly without rewarding blind spam.
    pub fn record_hit(
        &mut self,
        mode: TrainingMode,
        base: &ModeDifficultyParams,
        clock_elapsed_secs: f64,
        reaction_time_secs: f64,
    ) {
        let single_target_mode = matches!(
            mode,
            TrainingMode::Flick | TrainingMode::Spidershot | TrainingMode::ReflexShot
        );
        let sample_dt = if single_target_mode {
            reaction_time_secs
        } else {
            match self.last_hit_at_secs {
                Some(prev) => (clock_elapsed_secs - prev).max(0.05),
                None => reaction_time_secs,
            }
        }
        .clamp(0.14, 2.8) as f32;

        self.last_hit_at_secs = Some(clock_elapsed_secs);
        self.ema_accuracy = (self.ema_accuracy * 0.82 + 0.18).clamp(0.0, 1.0);
        self.ema_hit_interval_secs =
            (self.ema_hit_interval_secs * 0.65 + sample_dt * 0.35).clamp(0.14, 2.8);
        self.streak = self.streak.saturating_add(1);

        let expected = baseline_hit_cadence_secs(mode, base).max(0.20);
        let speed_margin = ((expected - self.ema_hit_interval_secs) / expected).clamp(-0.65, 0.80);

        let delta = if self.ema_accuracy >= 0.72 && speed_margin >= -0.02 {
            let acc_weight = ((self.ema_accuracy - 0.60) / 0.40).clamp(0.30, 1.0);
            let streak_bonus = (self.streak.min(12) as f32) * 0.002;
            (0.018 + 0.048 * speed_margin.max(0.0) + streak_bonus) * acc_weight
        } else if self.ema_accuracy < 0.62 {
            -0.016
        } else if speed_margin < -0.18 {
            speed_margin * 0.032
        } else {
            0.004
        };

        self.pace_factor = (self.pace_factor + delta).clamp(ADAPTIVE_PACE_MIN, ADAPTIVE_PACE_MAX);
    }

    /// Eases challenge down smoothly when the player misses a shot.
    pub fn record_miss(&mut self) {
        self.streak = 0;
        self.ema_accuracy = (self.ema_accuracy * 0.80).clamp(0.0, 1.0);
        let penalty = if self.ema_accuracy < 0.70 {
            0.050
        } else {
            0.025
        };
        self.pace_factor = (self.pace_factor - penalty).clamp(ADAPTIVE_PACE_MIN, ADAPTIVE_PACE_MAX);
    }

    /// Eases speed and reaction windows when a timed orb expires before being hit.
    pub fn record_expiration(&mut self) {
        self.streak = 0;
        self.ema_accuracy = (self.ema_accuracy * 0.84).clamp(0.0, 1.0);
        self.pace_factor = (self.pace_factor - 0.055).clamp(ADAPTIVE_PACE_MIN, ADAPTIVE_PACE_MAX);
    }

    /// Updates pace dynamically from continuous tracking window on-target ratio (`0.0..=1.0`).
    pub fn record_tracking_window(&mut self, window_on_target_secs: f64, window_elapsed_secs: f64) {
        if window_elapsed_secs < 0.12 {
            return;
        }
        let ratio = (window_on_target_secs / window_elapsed_secs).clamp(0.0, 1.0) as f32;
        self.ema_accuracy = (self.ema_accuracy * 0.55 + ratio * 0.45).clamp(0.0, 1.0);

        let delta = if ratio >= 0.72 {
            0.020 + 0.042 * ((ratio - 0.72) / 0.28)
        } else if ratio < 0.50 {
            -(0.020 + 0.045 * ((0.50 - ratio) / 0.50))
        } else {
            0.0
        };
        self.pace_factor = (self.pace_factor + delta).clamp(ADAPTIVE_PACE_MIN, ADAPTIVE_PACE_MAX);
    }
}

/// Applies adaptive `pace_factor` cleanly on top of resolved baseline `ModeDifficultyParams`.
///
/// NOTE: `params.target_radius` should already have `target_size_scale` applied before passing here
/// so shrunk small targets stay accurate without being clamped back to `0.14m`.
pub fn apply_adaptive_pace(
    mut params: ModeDifficultyParams,
    mode: TrainingMode,
    bot_head_locked: bool,
    pace_factor: f32,
) -> ModeDifficultyParams {
    let pace = pace_factor.clamp(ADAPTIVE_PACE_MIN, ADAPTIVE_PACE_MAX);
    if (pace - 1.0).abs() < 1e-4 {
        return params;
    }

    let preserved_radius = params.target_radius;
    params.target_speed = (params.target_speed * pace).clamp(0.5, 9.0);
    params.direction_change_interval =
        (params.direction_change_interval / pace.powf(0.75)).clamp(0.25, 3.0);
    params.strafe_vertical_bob = (params.strafe_vertical_bob * pace.powf(0.50)).clamp(0.0, 1.2);
    params.target_lifetime_secs = (params.target_lifetime_secs / pace.powf(0.65)).clamp(0.40, 2.20);
    params.hp_ttk_secs = (params.hp_ttk_secs * pace.powf(0.35)).clamp(0.35, 2.5);
    params.angular_range_deg *= pace.powf(0.45).clamp(0.80, 1.30);
    params.min_angular_offset_deg *= pace.powf(0.35).clamp(0.80, 1.25);
    params.grid_box_size *= pace.powf(0.30).clamp(0.85, 1.20);

    let dist_shift = ((pace - 1.0) * 1.2).clamp(-0.8, 1.0);
    params.spawn_distance_min += dist_shift;
    params.spawn_distance_max += dist_shift;

    params = params.sanitized(mode);
    params.target_radius = if bot_head_locked {
        preserved_radius
    } else {
        let radius_scale = (1.0 / pace.powf(0.42)).clamp(0.72, 1.24);
        (preserved_radius * radius_scale).clamp(0.095, 1.15)
    };
    params
}

/// Rescales an in-flight target trajectory cleanly while maintaining phase continuity for wave/orbit paths.
pub fn scale_target_pattern_in_place(
    pattern: &mut MovementPattern,
    state: &mut MovementState,
    move_ratio: f32,
    interval_ratio: f32,
) {
    let tau = std::f32::consts::TAU;
    match pattern {
        MovementPattern::Static => {}
        MovementPattern::Linear { velocity } => {
            let cur_len = velocity.length();
            if cur_len > 1e-4 {
                let target_len = (cur_len * move_ratio).clamp(0.5, 9.0);
                *velocity = (*velocity / cur_len) * target_len;
                state.velocity = *velocity;
            }
        }
        MovementPattern::SineWave {
            frequency_hz,
            phase_offset,
            ..
        } => {
            let old_freq = *frequency_hz;
            let new_freq = (old_freq * move_ratio).clamp(0.25, 1.35);
            let old_angle = state.elapsed * old_freq * tau + *phase_offset;
            *phase_offset = (old_angle - state.elapsed * new_freq * tau).rem_euclid(tau);
            *frequency_hz = new_freq;
        }
        MovementPattern::Circular {
            angular_speed,
            phase_offset,
            ..
        } => {
            let old_w = *angular_speed;
            let sign = if old_w < 0.0 { -1.0 } else { 1.0 };
            let new_w = (old_w.abs() * move_ratio).clamp(0.4, 6.5) * sign;
            let old_angle = state.elapsed * old_w + *phase_offset;
            *phase_offset = (old_angle - state.elapsed * new_w).rem_euclid(tau);
            *angular_speed = new_w;
        }
        MovementPattern::RandomDirection {
            speed,
            change_interval,
        } => {
            let new_speed = (*speed * move_ratio).clamp(0.5, 9.0);
            let ratio = if *speed > 1e-4 {
                new_speed / *speed
            } else {
                move_ratio
            };
            *speed = new_speed;
            *change_interval = (*change_interval * interval_ratio).clamp(0.25, 3.0);
            state.velocity *= ratio;
        }
        MovementPattern::SmoothRandom {
            speed,
            change_interval,
            turn_rate,
        } => {
            let new_speed = (*speed * move_ratio).clamp(0.5, 9.0);
            let ratio = if *speed > 1e-4 {
                new_speed / *speed
            } else {
                move_ratio
            };
            *speed = new_speed;
            *change_interval = (*change_interval * interval_ratio).clamp(0.25, 3.0);
            *turn_rate = (4.5 / change_interval.max(0.35)).clamp(3.0, 8.5);
            state.velocity *= ratio;
        }
        MovementPattern::ReactiveStrafe {
            speed,
            change_interval,
            ..
        } => {
            let new_speed = (*speed * move_ratio).clamp(0.5, 9.0);
            let ratio = if *speed > 1e-4 {
                new_speed / *speed
            } else {
                move_ratio
            };
            *speed = new_speed;
            *change_interval = (*change_interval * interval_ratio).clamp(0.25, 3.0);
            state.velocity *= ratio;
        }
    }
}

/// Resets [`AdaptiveDifficultyState`] cleanly whenever a new session/routine step begins.
pub fn sync_adaptive_difficulty_for_session(
    config: Res<SessionConfig>,
    session: Res<SessionData>,
    mut adaptive: ResMut<AdaptiveDifficultyState>,
) {
    if adaptive.session_gen != session.generation {
        let base = config.effective_params();
        adaptive.reset_for_session(session.generation, config.mode, &base);
    }
}

/// Evaluates real-time player pace when [`DifficultyPreset::Custom`] is active and modulates both
/// live target trajectories and future spawns cleanly with zero per-frame allocations.
#[allow(clippy::too_many_arguments)]
pub fn update_adaptive_difficulty(
    time: Res<Time>,
    clock: Res<ActiveTrainingClock>,
    config: Res<SessionConfig>,
    session: Res<SessionData>,
    mut adaptive: ResMut<AdaptiveDifficultyState>,
    mut hit_events: MessageReader<TargetHitEvent>,
    mut miss_events: MessageReader<TargetMissEvent>,
    mut expired_events: MessageReader<TargetExpiredEvent>,
    mut targets_q: Query<(&mut TargetData, &mut MovementState, &TargetActive)>,
) {
    if adaptive.session_gen != session.generation {
        let base = config.effective_params();
        adaptive.reset_for_session(session.generation, config.mode, &base);
    }

    if config.difficulty != DifficultyPreset::Custom || session.status != SessionStatus::Active {
        hit_events.clear();
        miss_events.clear();
        expired_events.clear();
        return;
    }

    let base = config.effective_params();

    for ev in hit_events.read() {
        if session.mode != TrainingMode::Tracking {
            adaptive.record_hit(
                session.mode,
                &base,
                clock.elapsed_secs,
                ev.reaction_time_secs,
            );
        }
    }

    for _ in miss_events.read() {
        if !matches!(
            session.mode,
            TrainingMode::Tracking | TrainingMode::HpTracking
        ) {
            adaptive.record_miss();
        }
    }

    for _ in expired_events.read() {
        adaptive.record_expiration();
    }

    if matches!(
        session.mode,
        TrainingMode::Tracking | TrainingMode::HpTracking
    ) {
        adaptive.eval_accum_secs += time.delta_secs();
        if adaptive.eval_accum_secs >= ADAPTIVE_TRACKING_WINDOW_SECS {
            adaptive.eval_accum_secs -= ADAPTIVE_TRACKING_WINDOW_SECS;
            let window_dt = session.tracking_elapsed_secs - adaptive.prev_tracking_elapsed_secs;
            let window_on = session.tracking_on_target_secs - adaptive.prev_tracking_on_target_secs;
            adaptive.prev_tracking_elapsed_secs = session.tracking_elapsed_secs;
            adaptive.prev_tracking_on_target_secs = session.tracking_on_target_secs;
            adaptive.record_tracking_window(window_on, window_dt);
        }
    }

    let desired_move_scale = adaptive
        .pace_factor
        .clamp(ADAPTIVE_PACE_MIN, ADAPTIVE_PACE_MAX);
    if (desired_move_scale - adaptive.applied_move_scale).abs() >= 0.015 {
        let desired_interval_scale = (1.0 / desired_move_scale.powf(0.75)).clamp(0.65, 1.50);
        let move_ratio = desired_move_scale / adaptive.applied_move_scale.max(0.1);
        let interval_ratio = desired_interval_scale / adaptive.applied_interval_scale.max(0.1);

        for (mut data, mut mov, active) in &mut targets_q {
            if active.0 {
                scale_target_pattern_in_place(
                    &mut data.pattern,
                    &mut mov,
                    move_ratio,
                    interval_ratio,
                );
            }
        }
        adaptive.applied_move_scale = desired_move_scale;
        adaptive.applied_interval_scale = desired_interval_scale;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn difficulty_tiers_scale_radius_speed_angle_and_count() {
        let s_easy = preset_params(TrainingMode::StaticClicking, DifficultyPreset::Easy);
        let s_med = preset_params(TrainingMode::StaticClicking, DifficultyPreset::Medium);
        let s_hard = preset_params(TrainingMode::StaticClicking, DifficultyPreset::Hard);
        assert!(s_easy.target_radius > s_med.target_radius);
        assert!(s_med.target_radius > s_hard.target_radius);

        let f_easy = preset_params(TrainingMode::Flick, DifficultyPreset::Easy);
        let f_hard = preset_params(TrainingMode::Flick, DifficultyPreset::Hard);
        assert!(f_hard.angular_range_deg > f_easy.angular_range_deg);

        let t_easy = preset_params(TrainingMode::Tracking, DifficultyPreset::Easy);
        let t_hard = preset_params(TrainingMode::Tracking, DifficultyPreset::Hard);
        assert!(t_hard.target_speed > t_easy.target_speed);
        assert!(t_hard.direction_change_interval < t_easy.direction_change_interval);

        let w_easy = preset_params(TrainingMode::TargetSwitching, DifficultyPreset::Easy);
        let w_hard = preset_params(TrainingMode::TargetSwitching, DifficultyPreset::Hard);
        assert!(w_hard.target_count > w_easy.target_count);

        let r_easy = preset_params(TrainingMode::ReflexShot, DifficultyPreset::Easy);
        let r_hard = preset_params(TrainingMode::ReflexShot, DifficultyPreset::Hard);
        assert!(r_hard.target_lifetime_secs < r_easy.target_lifetime_secs);
    }

    #[test]
    fn sanitized_clamps_extreme_custom_values_across_modes() {
        let mut raw = preset_params(TrainingMode::StaticClicking, DifficultyPreset::Medium);
        raw.target_radius = 0.01;
        raw.target_speed = 99.0;
        raw.spawn_distance_min = 1.0;
        raw.spawn_distance_max = 200.0;
        raw.angular_range_deg = 2.0;
        raw.min_angular_offset_deg = 40.0;
        raw.target_count = 50;
        raw.direction_change_interval = 0.01;
        raw.grid_size = 9;
        raw.grid_box_size = 15.0;
        raw.hp_ttk_secs = 0.01;
        raw.target_lifetime_secs = 99.0;

        let clamped_switch = raw.sanitized(TrainingMode::TargetSwitching);
        assert!(clamped_switch.target_radius >= 0.095);
        assert!(clamped_switch.target_speed <= 9.0);
        assert_eq!(clamped_switch.target_count, 8);
        assert!(clamped_switch.angular_range_deg > clamped_switch.min_angular_offset_deg);
        assert_eq!(clamped_switch.grid_size, 6);
        assert!((clamped_switch.grid_box_size - 7.5).abs() < 1e-6);
        assert!((clamped_switch.hp_ttk_secs - 0.35).abs() < 1e-6);
        assert!((clamped_switch.target_lifetime_secs - 2.20).abs() < 1e-6);

        let mut min_raw = raw;
        min_raw.grid_size = 2;
        min_raw.grid_box_size = 0.1;
        let clamped_grid_min = min_raw.sanitized(TrainingMode::Gridshot);
        assert_eq!(clamped_grid_min.grid_size, 4);
        assert!((clamped_grid_min.grid_box_size - 0.8).abs() < 1e-6);

        let clamped_static = raw.sanitized(TrainingMode::StaticClicking);
        assert_eq!(clamped_static.target_count, 10);

        let clamped_hp = raw.sanitized(TrainingMode::HpTracking);
        assert_eq!(clamped_hp.target_count, 5);

        let clamped_micro = raw.sanitized(TrainingMode::Microshot);
        assert_eq!(clamped_micro.target_count, 3);
    }

    #[test]
    fn reactive_strafe_builder_sets_vertical_bob() {
        let pat = build_movement_pattern_with_bob(
            TrackingMovementKind::ReactiveStrafe,
            4.2,
            0.5,
            0.0,
            1.0,
            0.65,
        );
        match pat {
            MovementPattern::ReactiveStrafe {
                speed,
                change_interval,
                vertical_bob,
            } => {
                assert!((speed - 4.2).abs() < 1e-6);
                assert!((change_interval - 0.5).abs() < 1e-6);
                assert!((vertical_bob - 0.65).abs() < 1e-6);
            }
            _ => panic!("expected ReactiveStrafe"),
        }
    }

    #[test]
    fn hard_mode_moving_and_timed_presets_are_slowed_and_monotonic() {
        for mode in [
            TrainingMode::Tracking,
            TrainingMode::TargetSwitching,
            TrainingMode::HpTracking,
            TrainingMode::Strafeshot,
            TrainingMode::RandomChaos,
        ] {
            let easy = preset_params(mode, DifficultyPreset::Easy);
            let med = preset_params(mode, DifficultyPreset::Medium);
            let hard = preset_params(mode, DifficultyPreset::Hard);
            assert!(
                easy.target_speed < med.target_speed && med.target_speed < hard.target_speed,
                "{mode:?} speed order violated"
            );
            assert!(
                hard.target_speed <= 3.25,
                "{mode:?} hard speed {:?} exceeded slowed cap",
                hard.target_speed
            );
            assert!(
                easy.direction_change_interval > med.direction_change_interval
                    && med.direction_change_interval > hard.direction_change_interval,
                "{mode:?} direction interval order violated"
            );
            assert!(
                hard.direction_change_interval >= 0.72,
                "{mode:?} hard interval {:?} too twitchy",
                hard.direction_change_interval
            );
        }

        let r_easy = preset_params(TrainingMode::ReflexShot, DifficultyPreset::Easy);
        let r_med = preset_params(TrainingMode::ReflexShot, DifficultyPreset::Medium);
        let r_hard = preset_params(TrainingMode::ReflexShot, DifficultyPreset::Hard);
        assert!(r_easy.target_lifetime_secs > r_med.target_lifetime_secs);
        assert!(r_med.target_lifetime_secs > r_hard.target_lifetime_secs);
        assert!((r_hard.target_lifetime_secs - 1.00).abs() < 1e-5);
    }

    #[test]
    fn adaptive_custom_scales_up_on_fast_accurate_pace_and_relaxes_on_struggle() {
        let base = preset_params(TrainingMode::StaticClicking, DifficultyPreset::Medium);
        let mut adaptive = AdaptiveDifficultyState::default();
        adaptive.reset_for_session(1, TrainingMode::StaticClicking, &base);

        for i in 0..8 {
            adaptive.record_hit(
                TrainingMode::StaticClicking,
                &base,
                (i as f64 + 1.0) * 0.30,
                0.30,
            );
        }
        assert!(adaptive.pace_factor > 1.15);

        let tightened = apply_adaptive_pace(
            base,
            TrainingMode::StaticClicking,
            false,
            adaptive.pace_factor,
        );
        assert!(tightened.target_radius < base.target_radius);
        assert!(tightened.angular_range_deg > base.angular_range_deg);

        for _ in 0..10 {
            adaptive.record_miss();
        }
        assert!(adaptive.pace_factor < 1.0);

        let eased = apply_adaptive_pace(
            base,
            TrainingMode::StaticClicking,
            false,
            adaptive.pace_factor,
        );
        assert!(eased.target_radius > base.target_radius);

        // Bot-head lock preserves exact radius while still adapting distance & spread.
        let head_locked = apply_adaptive_pace(base, TrainingMode::Flick, true, 1.35);
        assert!((head_locked.target_radius - base.target_radius).abs() < 1e-6);
        assert!(head_locked.angular_range_deg > base.angular_range_deg);
    }

    #[test]
    fn adaptive_tracking_and_wave_rescaling_keep_continuous_position() {
        let mut adaptive = AdaptiveDifficultyState::default();
        let track_base = preset_params(TrainingMode::Tracking, DifficultyPreset::Medium);
        adaptive.reset_for_session(2, TrainingMode::Tracking, &track_base);
        adaptive.record_tracking_window(0.29, 0.30);
        assert!(adaptive.pace_factor > 1.0);
        let fast_pace = adaptive.pace_factor;
        adaptive.record_tracking_window(0.05, 0.30);
        assert!(adaptive.pace_factor < fast_pace);

        let mut pat = MovementPattern::SineWave {
            axis: Vec3::X,
            amplitude: 3.0,
            frequency_hz: 0.5,
            phase_offset: 0.8,
        };
        let mut mov = MovementState {
            elapsed: 11.25,
            velocity: Vec3::ZERO,
            current_dir: Vec3::X,
            target_dir: Vec3::X,
            basis_right: Vec3::X,
            basis_up: Vec3::Y,
            dir_timer: 0.0,
            rng_state: 1,
        };
        let before_angle = mov.elapsed * 0.5 * std::f32::consts::TAU + 0.8;
        scale_target_pattern_in_place(&mut pat, &mut mov, 1.25, 0.85);
        let MovementPattern::SineWave {
            frequency_hz,
            phase_offset,
            ..
        } = pat
        else {
            panic!("expected SineWave");
        };
        let after_angle = mov.elapsed * frequency_hz * std::f32::consts::TAU + phase_offset;
        assert!((before_angle.sin() - after_angle.sin()).abs() < 1e-4);
    }
}
