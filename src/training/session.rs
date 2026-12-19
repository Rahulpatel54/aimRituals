use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::app::states::AppState;
use crate::camera::PlayerCamera;
use crate::input::mouse::MouseFrameInput;
use crate::profiles::manager::ProfileManager;
use crate::statistics::LatestSessionReport;
use crate::targets::components::{ActiveTrainingClock, TargetEntityPool};
use crate::targets::events::{
    TargetExpiredEvent, TargetHitEvent, TargetMissEvent, TargetSpawnedEvent,
};
use crate::training::SessionStepResetEvent;
use crate::training::difficulty::{
    AdaptiveDifficultyState, DifficultyPreset, ModeDifficultyParams, apply_adaptive_pace,
    preset_params,
};
use crate::training::routines::{RoutineAdvanceOutcome, RoutineRunState};
use crate::world::arena::ArenaConfig;

/// All supported training modes built on the shared target & session framework.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TrainingMode {
    #[default]
    StaticClicking,
    Gridshot,
    Flick,
    Tracking,
    HpTracking,
    TargetSwitching,
    Strafeshot,
    Spidershot,
    Microshot,
    ReflexShot,
    RandomChaos,
}

impl TrainingMode {
    pub const ALL: [Self; 11] = [
        Self::StaticClicking,
        Self::Gridshot,
        Self::Flick,
        Self::Tracking,
        Self::HpTracking,
        Self::TargetSwitching,
        Self::Strafeshot,
        Self::Spidershot,
        Self::Microshot,
        Self::ReflexShot,
        Self::RandomChaos,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::StaticClicking => "static_clicking",
            Self::Gridshot => "gridshot",
            Self::Flick => "flick",
            Self::Tracking => "tracking",
            Self::HpTracking => "hp_tracking",
            Self::TargetSwitching => "target_switching",
            Self::Strafeshot => "strafeshot",
            Self::Spidershot => "spidershot",
            Self::Microshot => "microshot",
            Self::ReflexShot => "reflex_shot",
            Self::RandomChaos => "random_chaos",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::StaticClicking => "Static Clicking",
            Self::Gridshot => "Gridshot",
            Self::Flick => "Flick Training",
            Self::Tracking => "Tracking",
            Self::HpTracking => "HP Tracking",
            Self::TargetSwitching => "Target Switching",
            Self::Strafeshot => "Strafeshot",
            Self::Spidershot => "Spidershot",
            Self::Microshot => "Microshot",
            Self::ReflexShot => "Reflex Shot",
            Self::RandomChaos => "Random Chaos",
        }
    }

    pub const fn category(self) -> &'static str {
        match self {
            Self::StaticClicking | Self::Gridshot | Self::Microshot => "Clicking",
            Self::Flick | Self::Spidershot | Self::ReflexShot => "Flick & Speed",
            Self::Tracking | Self::HpTracking => "Tracking",
            Self::TargetSwitching | Self::Strafeshot => "Dynamic",
            Self::RandomChaos => "Mixed",
        }
    }

    pub const fn short_desc(self) -> &'static str {
        match self {
            Self::StaticClicking => "Stationary multi-target precision (1–10 orbs).",
            Self::Gridshot => "Configurable grid rhythmic dot clicking.",
            Self::Flick => "Fast wide-angle crosshair snaps.",
            Self::Tracking => "Smooth continuous moving-target aim.",
            Self::HpTracking => "Track moving orbs until their HP bar hits zero.",
            Self::TargetSwitching => "Rapid transitions across moving orbs.",
            Self::Strafeshot => "Click unpredictable AD-AD dodging targets.",
            Self::Spidershot => "Alternate center reset orbs with outer flicks.",
            Self::Microshot => "Tight cluster micro-adjustments near aim.",
            Self::ReflexShot => "Hit timed targets before they expire.",
            Self::RandomChaos => "Mixed sizes, speeds, and random motion.",
        }
    }

    /// Plain-English description shown in the dynamic Training Setup sidebar.
    pub const fn plain_guide(self) -> &'static str {
        match self {
            Self::StaticClicking => {
                "Several still targets sit in front of you at the same time (choose 1 to 10). Aim cleanly from dot to dot without rushing misses to sharpen raw precision and calm click timing."
            }
            Self::Gridshot => {
                "Dots appear inside fixed grid slots (4x4, 5x5, or 6x6) within your chosen box size. Clicking one pops up a new dot elsewhere on the grid so you can build fast speed and rhythm."
            }
            Self::Flick => {
                "One sphere spawns at a wide angle away from where you are aiming. Snap smoothly onto the target in one motion and click—great for practicing long turns and sudden threats."
            }
            Self::Tracking => {
                "Keep your crosshair glued to a single moving target as it glides, waves, or dodges with sharp AD-AD strafing. No clicking needed; you score continuously by staying inside the sphere."
            }
            Self::HpTracking => {
                "Hold your aim on moving orbs to drain the floating health bar above each target until it pops. Choose Hover or Hold Click to deal damage, pick 1 to 5 targets, and toggle HP Regen when off-target."
            }
            Self::TargetSwitching => {
                "Multiple moving orbs roam the arena together. Pop one target and immediately snap your aim onto the next moving sphere—trains fast mid-fight target switches."
            }
            Self::Strafeshot => {
                "Click moving targets that constantly snap left and right like real players AD-AD strafing. Read each direction change and click cleanly instead of trailing behind."
            }
            Self::Spidershot => {
                "Every round alternates: hit the center anchor sphere to reset your aim, then flick fast to an outer target anywhere around you, and repeat. Builds consistent center-to-edge flick distance."
            }
            Self::Microshot => {
                "Tiny targets spawn clustered closely around your current crosshair. Designed for small finger and wrist micro-corrections when your initial flick lands just off target."
            }
            Self::ReflexShot => {
                "Each target appears briefly and vanishes if you are too slow. React the instant it pops up and click accurately before its timer runs out."
            }
            Self::RandomChaos => {
                "Full unpredictability: every orb randomizes its size, distance, speed, and movement style (still, drifting, curving, or snappy AD-AD dodges) so you adapt on the fly."
            }
        }
    }

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw {
            "static_clicking" => Some(Self::StaticClicking),
            "gridshot" => Some(Self::Gridshot),
            "flick" => Some(Self::Flick),
            "tracking" => Some(Self::Tracking),
            "hp_tracking" => Some(Self::HpTracking),
            "target_switching" => Some(Self::TargetSwitching),
            "strafeshot" => Some(Self::Strafeshot),
            "spidershot" => Some(Self::Spidershot),
            "microshot" => Some(Self::Microshot),
            "reflex_shot" => Some(Self::ReflexShot),
            "random_chaos" => Some(Self::RandomChaos),
            _ => None,
        }
    }
}

/// True VALORANT Range bot-head radius (~0.105 m; ~0.48°-1.20° angular width at 10-25 m).
pub const VALORANT_BOT_HEAD_RADIUS_M: f32 = 0.105;

/// Active mode configuration chosen in Training Setup (or used by Quick Start).
#[derive(Resource, Debug, Clone)]
pub struct SessionConfig {
    pub mode: TrainingMode,
    pub difficulty: DifficultyPreset,
    pub duration_secs: f32,
    pub target_size_scale: f32,
    pub valorant_bot_head_scale: bool,
    pub require_lmb_start: bool,
    pub countdown_on_resume: bool,
    pub custom_params: ModeDifficultyParams,
}

impl Default for SessionConfig {
    fn default() -> Self {
        let mode = TrainingMode::StaticClicking;
        let difficulty = DifficultyPreset::Medium;
        Self {
            mode,
            difficulty,
            duration_secs: 60.0,
            target_size_scale: 1.0,
            valorant_bot_head_scale: false,
            require_lmb_start: true,
            countdown_on_resume: false,
            custom_params: preset_params(mode, difficulty),
        }
    }
}

impl SessionConfig {
    /// Resolves effective mode parameters after applying difficulty, interactive choices, & size scale.
    pub fn effective_params(&self) -> ModeDifficultyParams {
        let mut params = match self.difficulty {
            DifficultyPreset::Custom => self.custom_params.sanitized(self.mode),
            preset => preset_params(self.mode, preset)
                .with_interactive_overrides(self.custom_params, self.mode),
        };
        if self.valorant_bot_head_scale {
            params.target_radius = VALORANT_BOT_HEAD_RADIUS_M;
        } else {
            params.target_radius =
                (params.target_radius * self.target_size_scale.clamp(0.35, 1.5)).clamp(0.095, 1.15);
        }
        params
    }

    /// Resolves effective parameters including real-time pace adaptation when [`DifficultyPreset::Custom`] is active.
    pub fn effective_params_with_adaptive(
        &self,
        adaptive: Option<&AdaptiveDifficultyState>,
    ) -> ModeDifficultyParams {
        let base = self.effective_params();
        if self.difficulty == DifficultyPreset::Custom
            && let Some(state) = adaptive
        {
            apply_adaptive_pace(
                base,
                self.mode,
                self.valorant_bot_head_scale,
                state.pace_factor,
            )
        } else {
            base
        }
    }

    /// Switches mode/difficulty cleanly while preserving user-chosen mode options across tiers.
    pub fn set_mode_and_difficulty(&mut self, mode: TrainingMode, difficulty: DifficultyPreset) {
        let mode_changed = self.mode != mode;
        let prev_difficulty = self.difficulty;
        let difficulty_changed = prev_difficulty != difficulty;
        self.mode = mode;
        self.difficulty = difficulty;
        let tier = if difficulty == DifficultyPreset::Custom {
            DifficultyPreset::Medium
        } else {
            difficulty
        };
        if mode_changed {
            self.custom_params = preset_params(mode, tier);
        } else if difficulty_changed && difficulty != DifficultyPreset::Custom {
            let untouched_preset = prev_difficulty != DifficultyPreset::Custom
                && self.custom_params == preset_params(mode, prev_difficulty);
            self.custom_params = if untouched_preset {
                preset_params(mode, tier)
            } else {
                preset_params(mode, tier).with_interactive_overrides(self.custom_params, mode)
            };
        }
    }
}

/// Lifecycle state of the current training session.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum SessionStatus {
    #[default]
    Idle,
    WaitingForLmb,
    Countdown,
    Active,
    Paused,
    Finished,
}

/// Shared session state & telemetry consumed uniformly across all training modes.
#[derive(Resource, Debug, Default, Clone)]
pub struct SessionData {
    pub status: SessionStatus,
    pub pending_fresh_start: bool,
    pub prestart_on_resume: bool,
    pub generation: u64,
    pub countdown_remaining_secs: f32,
    pub ready_arm_delay_secs: f32,
    pub mode: TrainingMode,
    pub difficulty: DifficultyPreset,
    pub profile_id: String,
    pub profile_name: String,
    pub duration_secs: f32,
    pub elapsed_secs: f32,
    pub hits: u32,
    pub misses: u32,
    pub spawned_count: u32,
    pub expired_count: u32,
    pub score: i64,
    pub reaction_time_sum_ms: f64,
    pub best_reaction_ms: Option<f64>,
    // Mode-specific telemetry populated cleanly via events / tracking sampler:
    pub flick_angle_sum_deg: f64,
    pub flick_samples: u32,
    pub overshoot_count: u32,
    pub undershoot_count: u32,
    pub tracking_elapsed_secs: f64,
    pub tracking_on_target_secs: f64,
    pub angular_error_sum_deg: f64,
    pub angular_error_sq_sum_deg2: f64,
    pub tracking_samples: u64,
    pub switch_time_sum_ms: f64,
    pub switch_samples: u32,
    pub last_hit_elapsed_secs: Option<f64>,
}

impl SessionData {
    /// Initializes a clean new session from [`SessionConfig`] and active profile identity.
    pub fn reset_for_new_session(
        &mut self,
        config: &SessionConfig,
        profile_id: &str,
        profile_name: &str,
    ) {
        let next_gen = self.generation.wrapping_add(1);
        *self = Self {
            status: SessionStatus::Active,
            pending_fresh_start: false,
            generation: next_gen,
            mode: config.mode,
            difficulty: config.difficulty,
            profile_id: profile_id.to_string(),
            profile_name: profile_name.to_string(),
            duration_secs: config.duration_secs.clamp(0.1, 600.0),
            elapsed_secs: 0.0,
            ..default()
        };
    }

    pub fn remaining_secs(&self) -> f32 {
        (self.duration_secs - self.elapsed_secs).max(0.0)
    }

    /// Click accuracy (`hits / (hits + misses) * 100`), or `100.0` if no clicks fired yet.
    pub fn click_accuracy_percent(&self) -> f64 {
        let attempts = self.hits + self.misses;
        if attempts == 0 {
            100.0
        } else {
            (f64::from(self.hits) / f64::from(attempts)) * 100.0
        }
    }

    /// Headline accuracy percentage (`Time on target %` for Tracking / HP Tracking, click accuracy for click modes).
    pub fn primary_accuracy_percent(&self) -> f64 {
        match self.mode {
            TrainingMode::Tracking | TrainingMode::HpTracking => self.time_on_target_percent(),
            _ => self.click_accuracy_percent(),
        }
    }

    pub fn avg_reaction_ms(&self) -> Option<f64> {
        if self.hits == 0 {
            None
        } else {
            Some(self.reaction_time_sum_ms / f64::from(self.hits))
        }
    }

    pub fn targets_per_sec(&self) -> f64 {
        let denom = f64::from(self.elapsed_secs).max(0.1);
        f64::from(self.hits) / denom
    }

    pub fn time_on_target_percent(&self) -> f64 {
        if self.tracking_elapsed_secs <= 0.0 {
            0.0
        } else {
            ((self.tracking_on_target_secs / self.tracking_elapsed_secs) * 100.0).clamp(0.0, 100.0)
        }
    }

    pub fn avg_angular_error_deg(&self) -> f64 {
        if self.tracking_samples == 0 {
            0.0
        } else {
            self.angular_error_sum_deg / (self.tracking_samples as f64)
        }
    }

    pub fn avg_flick_angle_deg(&self) -> f64 {
        if self.flick_samples == 0 {
            0.0
        } else {
            self.flick_angle_sum_deg / f64::from(self.flick_samples)
        }
    }

    pub fn avg_switch_time_ms(&self) -> Option<f64> {
        if self.switch_samples == 0 {
            None
        } else {
            Some(self.switch_time_sum_ms / f64::from(self.switch_samples))
        }
    }
}

/// Emitted when the shared session timer completes and state transitions to [`AppState::Results`].
#[derive(Message, Debug, Clone, Copy)]
pub struct SessionCompletedEvent {
    pub mode: TrainingMode,
    pub difficulty: DifficultyPreset,
    pub score: i64,
}

/// Bevy run condition gating a mode plugin strictly to its own active [`TrainingMode`].
pub fn mode_is(mode: TrainingMode) -> impl Fn(Res<SessionConfig>) -> bool {
    move |config: Res<SessionConfig>| config.mode == mode
}

#[allow(clippy::too_many_arguments)]
fn reset_training_arena_and_session(
    commands: &mut Commands,
    config: &SessionConfig,
    profiles: &ProfileManager,
    arena: &ArenaConfig,
    clock: &mut ActiveTrainingClock,
    session: &mut SessionData,
    pool: Option<&mut TargetEntityPool>,
    targets_q: &Query<Entity, With<crate::targets::components::TargetData>>,
    cam_q: &mut Query<(&mut crate::camera::CameraRotation, &mut Transform), With<PlayerCamera>>,
) {
    for entity in targets_q {
        commands.entity(entity).despawn();
    }
    if let Some(pool) = pool {
        pool.clear();
    }
    clock.elapsed_secs = 0.0;

    // Center camera forward at eye height so every new session or routine step starts cleanly aligned.
    let player_pos = Vec3::new(0.0, arena.eye_height, 6.0);
    let look_target = Vec3::new(0.0, arena.eye_height, -6.0);
    let reset_tf = Transform::from_translation(player_pos).looking_at(look_target, Vec3::Y);
    let (yaw, pitch, _) = reset_tf.rotation.to_euler(EulerRot::YXZ);
    for (mut rot, mut tf) in cam_q.iter_mut() {
        rot.yaw = f64::from(yaw);
        rot.pitch = f64::from(pitch);
        *tf = reset_tf;
    }

    let (profile_id, profile_name) = profiles
        .active_profile()
        .map(|p| (p.id.as_str(), p.name.as_str()))
        .unwrap_or(("default", "Default"));

    session.reset_for_new_session(config, profile_id, profile_name);
    if config.require_lmb_start {
        session.status = SessionStatus::WaitingForLmb;
        session.countdown_remaining_secs = 3.0;
        session.ready_arm_delay_secs = 0.12;
        clock.active = false;
    } else {
        clock.active = true;
    }
}

/// Handles fresh-start vs resume when entering `AppState::Training`.
#[allow(clippy::too_many_arguments)]
pub fn handle_enter_training(
    mut commands: Commands,
    config: Res<SessionConfig>,
    profiles: Res<ProfileManager>,
    arena: Res<ArenaConfig>,
    mut clock: ResMut<ActiveTrainingClock>,
    mut session: ResMut<SessionData>,
    mut pool: Option<ResMut<TargetEntityPool>>,
    targets_q: Query<Entity, With<crate::targets::components::TargetData>>,
    mut cam_q: Query<(&mut crate::camera::CameraRotation, &mut Transform), With<PlayerCamera>>,
) {
    let resuming_pause = session.status == SessionStatus::Paused
        && !session.pending_fresh_start
        && session.mode == config.mode;
    if resuming_pause {
        if let Some(active) = profiles.active_profile() {
            session.profile_id = active.id.clone();
            session.profile_name = active.name.clone();
        }
        if session.prestart_on_resume || config.countdown_on_resume {
            session.prestart_on_resume = false;
            session.status = SessionStatus::WaitingForLmb;
            session.countdown_remaining_secs = 3.0;
            session.ready_arm_delay_secs = 0.12;
            clock.active = false;
        } else {
            session.status = SessionStatus::Active;
            clock.active = true;
        }
        tracing::info!(
            mode = session.mode.id(),
            remaining_secs = session.remaining_secs(),
            profile = %session.profile_name,
            waiting_lmb = session.status == SessionStatus::WaitingForLmb,
            "Resumed training session"
        );
        return;
    }

    reset_training_arena_and_session(
        &mut commands,
        &config,
        &profiles,
        &arena,
        &mut clock,
        &mut session,
        pool.as_deref_mut(),
        &targets_q,
        &mut cam_q,
    );
    tracing::info!(
        mode = session.mode.id(),
        difficulty = session.difficulty.id(),
        duration_secs = session.duration_secs,
        profile = %session.profile_name,
        waiting_lmb = session.status == SessionStatus::WaitingForLmb,
        "Initialized training session"
    );
}

/// Marks active or pre-start sessions paused when leaving `Training` cleanly.
pub fn handle_exit_training(
    mut session: ResMut<SessionData>,
    mut clock: ResMut<ActiveTrainingClock>,
) {
    clock.active = false;
    match session.status {
        SessionStatus::Active => {
            session.status = SessionStatus::Paused;
            session.prestart_on_resume = false;
        }
        SessionStatus::WaitingForLmb | SessionStatus::Countdown => {
            session.status = SessionStatus::Paused;
            session.prestart_on_resume = true;
        }
        _ => {}
    }
}

/// Drives the `"Press LMB to Start" -> 3..2..1 -> Active` readiness gate inside the 3D arena.
pub fn tick_session_ready_gate(
    time: Res<Time>,
    mouse: Res<MouseFrameInput>,
    mut clock: ResMut<ActiveTrainingClock>,
    mut session: ResMut<SessionData>,
) {
    match session.status {
        SessionStatus::WaitingForLmb => {
            clock.active = false;
            if session.ready_arm_delay_secs > 0.0 {
                session.ready_arm_delay_secs =
                    (session.ready_arm_delay_secs - time.delta_secs()).max(0.0);
                return;
            }
            if mouse.left_just_pressed {
                session.status = SessionStatus::Countdown;
                session.countdown_remaining_secs = 3.0;
            }
        }
        SessionStatus::Countdown => {
            clock.active = false;
            session.countdown_remaining_secs =
                (session.countdown_remaining_secs - time.delta_secs()).max(0.0);
            if session.countdown_remaining_secs <= 0.0 {
                session.status = SessionStatus::Active;
                clock.active = true;
            }
        }
        SessionStatus::Active => {
            clock.active = true;
        }
        _ => {
            clock.active = false;
        }
    }
}

/// Ensures entering Pause doesn't drop current session state, while menu/setup/results marks fresh start.
pub fn mark_fresh_start_on_menu(mut session: ResMut<SessionData>) {
    session.pending_fresh_start = true;
}

/// Advances the shared session timer and finishes cleanly into [`AppState::Results`] (or next routine step).
#[allow(clippy::too_many_arguments)]
pub fn tick_session_timer(
    time: Res<Time>,
    profiles: Res<ProfileManager>,
    routine_run: Option<Res<RoutineRunState>>,
    mut clock: ResMut<ActiveTrainingClock>,
    mut session: ResMut<SessionData>,
    mut next_state: ResMut<NextState<AppState>>,
    mut completed_events: MessageWriter<SessionCompletedEvent>,
) {
    if session.status != SessionStatus::Active
        || !matches!(next_state.as_ref(), NextState::Unchanged)
    {
        return;
    }

    session.elapsed_secs += time.delta_secs();
    if session.elapsed_secs >= session.duration_secs {
        session.elapsed_secs = session.duration_secs;
        clock.active = false;
        if let Some(active) = profiles.active_profile() {
            session.profile_id = active.id.clone();
            session.profile_name = active.name.clone();
        }
        session.status = SessionStatus::Finished;
        session.pending_fresh_start = true;

        completed_events.write(SessionCompletedEvent {
            mode: session.mode,
            difficulty: session.difficulty,
            score: session.score,
        });

        let in_routine = routine_run.as_ref().is_some_and(|r| r.active);
        if !in_routine {
            next_state.set(AppState::Results);
        }

        tracing::info!(
            mode = session.mode.id(),
            score = session.score,
            hits = session.hits,
            misses = session.misses,
            accuracy_pct = session.primary_accuracy_percent(),
            in_routine,
            "Training session completed"
        );
    }
}

/// Advances [`RoutineRunState`] after a routine step completes & statistics have been recorded.
#[allow(clippy::too_many_arguments)]
pub fn advance_routine_step_on_completion(
    mut commands: Commands,
    mut events: MessageReader<SessionCompletedEvent>,
    mut config: ResMut<SessionConfig>,
    profiles: Res<ProfileManager>,
    arena: Res<ArenaConfig>,
    latest_report: Option<Res<LatestSessionReport>>,
    mut clock: ResMut<ActiveTrainingClock>,
    mut session: ResMut<SessionData>,
    mut routine_run: ResMut<RoutineRunState>,
    mut pool: Option<ResMut<TargetEntityPool>>,
    targets_q: Query<Entity, With<crate::targets::components::TargetData>>,
    mut cam_q: Query<(&mut crate::camera::CameraRotation, &mut Transform), With<PlayerCamera>>,
    mut step_reset_events: MessageWriter<SessionStepResetEvent>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    let mut had_completion = false;
    for _ in events.read() {
        had_completion = true;
    }
    if !had_completion || !routine_run.active {
        return;
    }

    let saved_record = latest_report.as_ref().and_then(|r| r.record.as_ref());
    match routine_run.advance_on_step_completed(&session, saved_record) {
        RoutineAdvanceOutcome::NextStep(next_step) => {
            next_step.apply_to_session_config(&mut config);
            reset_training_arena_and_session(
                &mut commands,
                &config,
                &profiles,
                &arena,
                &mut clock,
                &mut session,
                pool.as_deref_mut(),
                &targets_q,
                &mut cam_q,
            );
            step_reset_events.write(SessionStepResetEvent);
            tracing::info!(
                routine = %routine_run.routine_name,
                step = routine_run.current_step_index + 1,
                total = routine_run.steps.len(),
                mode = config.mode.id(),
                "Advanced to next routine step"
            );
        }
        RoutineAdvanceOutcome::Completed(report) => {
            routine_run.restore_single_config(&mut config);
            tracing::info!(
                routine = %report.routine_name,
                steps = report.step_count,
                total_score = report.total_score,
                overall_accuracy = report.overall_accuracy_pct,
                "Completed full training routine"
            );
            next_state.set(AppState::Results);
        }
        RoutineAdvanceOutcome::Inactive => {}
    }
}

/// Uniformly aggregates shared Phase 4 target events across ALL training modes.
pub fn collect_shared_session_events(
    mut session: ResMut<SessionData>,
    mut hit_events: MessageReader<TargetHitEvent>,
    mut miss_events: MessageReader<TargetMissEvent>,
    mut spawn_events: MessageReader<TargetSpawnedEvent>,
    mut expired_events: MessageReader<TargetExpiredEvent>,
) {
    if session.status != SessionStatus::Active {
        hit_events.clear();
        miss_events.clear();
        spawn_events.clear();
        expired_events.clear();
        return;
    }

    for ev in hit_events.read() {
        // Tracking mode uses continuous aim scoring in TrackingPlugin rather than single-click kill score.
        if session.mode != TrainingMode::Tracking {
            session.hits += 1;
            let rt_ms = (ev.reaction_time_secs * 1000.0).max(0.0);
            session.reaction_time_sum_ms += rt_ms;
            session.best_reaction_ms = Some(match session.best_reaction_ms {
                Some(best) => best.min(rt_ms),
                None => rt_ms,
            });
            session.score += 100;
        }
    }

    for _ in miss_events.read() {
        if !matches!(
            session.mode,
            TrainingMode::Tracking | TrainingMode::HpTracking
        ) {
            session.misses += 1;
            session.score = (session.score - 25).max(0);
        }
    }

    for _ in spawn_events.read() {
        session.spawned_count += 1;
    }

    for _ in expired_events.read() {
        session.expired_count += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_data_tracks_timer_and_accuracy_uniformly() {
        let cfg = SessionConfig {
            mode: TrainingMode::StaticClicking,
            difficulty: DifficultyPreset::Hard,
            duration_secs: 30.0,
            target_size_scale: 1.0,
            ..default()
        };
        let mut data = SessionData::default();
        data.reset_for_new_session(&cfg, "val", "Valorant Default");

        assert_eq!(data.status, SessionStatus::Active);
        assert_eq!(data.remaining_secs(), 30.0);

        data.hits = 9;
        data.misses = 1;
        data.reaction_time_sum_ms = 2_250.0;
        data.elapsed_secs = 10.0;

        assert!((data.click_accuracy_percent() - 90.0).abs() < 1e-6);
        assert!((data.avg_reaction_ms().unwrap_or(0.0) - 250.0).abs() < 1e-6);
        assert!((data.targets_per_sec() - 0.9).abs() < 1e-6);
        assert!((data.remaining_secs() - 20.0).abs() < 1e-6);
    }

    #[test]
    fn tracking_mode_uses_time_on_target_for_primary_accuracy() {
        let mut data = SessionData {
            mode: TrainingMode::Tracking,
            tracking_elapsed_secs: 20.0,
            tracking_on_target_secs: 15.0,
            tracking_samples: 100,
            angular_error_sum_deg: 240.0,
            ..default()
        };

        assert!((data.primary_accuracy_percent() - 75.0).abs() < 1e-6);
        assert!((data.avg_angular_error_deg() - 2.4).abs() < 1e-6);

        data.mode = TrainingMode::HpTracking;
        assert!((data.primary_accuracy_percent() - 75.0).abs() < 1e-6);

        data.mode = TrainingMode::Flick;
        data.hits = 4;
        data.misses = 1;
        assert!((data.primary_accuracy_percent() - 80.0).abs() < 1e-6);
    }

    #[test]
    fn valorant_bot_head_scale_locks_exact_105mm_radius() {
        let mut cfg = SessionConfig {
            mode: TrainingMode::StaticClicking,
            difficulty: DifficultyPreset::Easy,
            valorant_bot_head_scale: true,
            ..default()
        };
        let head_params = cfg.effective_params();
        assert!((head_params.target_radius - VALORANT_BOT_HEAD_RADIUS_M).abs() < 1e-6);

        cfg.mode = TrainingMode::Microshot;
        cfg.difficulty = DifficultyPreset::Hard;
        assert!((cfg.effective_params().target_radius - VALORANT_BOT_HEAD_RADIUS_M).abs() < 1e-6);

        cfg.valorant_bot_head_scale = false;
        cfg.target_size_scale = 0.35;
        assert!(cfg.effective_params().target_radius >= 0.095);
    }
}
