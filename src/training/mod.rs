pub mod difficulty;
pub mod modes;
pub mod routines;
pub mod session;

use bevy::prelude::*;

use crate::app::states::{AppState, TrainingEntrySet};
use crate::camera::CameraUpdateSet;
use crate::input::InputCollectionSet;
use crate::targets::hit_detection::handle_fire_input;
use crate::targets::lifecycle::expire_targets;
use crate::targets::movement::move_active_targets;
use difficulty::{
    AdaptiveDifficultyState, sync_adaptive_difficulty_for_session, update_adaptive_difficulty,
};
use modes::flick::FlickTrainingPlugin;
use modes::gridshot::GridshotPlugin;
use modes::hp_tracking::HpTrackingPlugin;
use modes::microshot::MicroshotPlugin;
use modes::random_chaos::RandomChaosPlugin;
use modes::reflex::ReflexShotPlugin;
use modes::spidershot::SpidershotPlugin;
use modes::static_clicking::StaticClickingPlugin;
use modes::strafeshot::StrafeshotPlugin;
use modes::switching::TargetSwitchingPlugin;
use modes::tracking::TrackingPlugin;
use routines::{RoutineManager, RoutineRunState};
use session::{
    SessionCompletedEvent, SessionConfig, SessionData, advance_routine_step_on_completion,
    collect_shared_session_events, handle_enter_training, handle_exit_training,
    mark_fresh_start_on_menu, tick_session_ready_gate, tick_session_timer,
};

/// Ordered execution set containing all 11 mode update systems inside [`AppState::Training`].
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct TrainingModeSet;

/// Execution set for recording completed sessions before advancing multi-step routines.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct SessionRecordSet;

/// Message emitted whenever an active multi-step routine advances to its next mode step.
#[derive(Message, Debug, Clone, Copy, Default)]
pub struct SessionStepResetEvent;

/// Root plugin managing shared session lifecycle, timer, event collection, routines, and mode plugins.
pub struct TrainingPlugin;

impl Plugin for TrainingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<crate::targets::components::ActiveTrainingClock>()
            .init_resource::<SessionConfig>()
            .init_resource::<SessionData>()
            .init_resource::<AdaptiveDifficultyState>()
            .init_resource::<RoutineManager>()
            .init_resource::<RoutineRunState>()
            .add_message::<SessionCompletedEvent>()
            .add_message::<SessionStepResetEvent>()
            .add_plugins((
                StaticClickingPlugin,
                GridshotPlugin,
                FlickTrainingPlugin,
                TrackingPlugin,
                HpTrackingPlugin,
                TargetSwitchingPlugin,
                StrafeshotPlugin,
                SpidershotPlugin,
                MicroshotPlugin,
                ReflexShotPlugin,
                RandomChaosPlugin,
            ))
            .configure_sets(
                Update,
                TrainingModeSet
                    .after(InputCollectionSet)
                    .after(CameraUpdateSet)
                    .after(move_active_targets)
                    .after(handle_fire_input)
                    .after(expire_targets)
                    .after(tick_session_ready_gate)
                    .before(collect_shared_session_events),
            )
            .configure_sets(Update, SessionRecordSet.after(tick_session_timer))
            .add_systems(
                OnEnter(AppState::Training),
                (
                    handle_enter_training.in_set(TrainingEntrySet::ResetSession),
                    sync_adaptive_difficulty_for_session.after(handle_enter_training),
                ),
            )
            .add_systems(OnExit(AppState::Training), handle_exit_training)
            .add_systems(OnEnter(AppState::MainMenu), mark_fresh_start_on_menu)
            .add_systems(OnEnter(AppState::History), mark_fresh_start_on_menu)
            .add_systems(OnEnter(AppState::Results), mark_fresh_start_on_menu)
            .add_systems(
                Update,
                (
                    tick_session_ready_gate
                        .after(expire_targets)
                        .after(handle_fire_input),
                    update_adaptive_difficulty
                        .after(tick_session_ready_gate)
                        .before(TrainingModeSet),
                    collect_shared_session_events.after(TrainingModeSet),
                    tick_session_timer,
                )
                    .chain()
                    .run_if(in_state(AppState::Training)),
            )
            .add_systems(
                Update,
                advance_routine_step_on_completion
                    .after(SessionRecordSet)
                    .run_if(in_state(AppState::Training))
                    .run_if(on_message::<SessionCompletedEvent>),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::{CameraRotation, PlayerCamera};
    use crate::input::mouse::MouseFrameInput;
    use crate::profiles::manager::ProfileManager;
    use crate::targets::components::{
        TargetActive, TargetAssets, TargetData, TargetEntityPool, TargetHp, TargetRng,
    };
    use crate::targets::events::{
        ShotFiredEvent, TargetExpiredEvent, TargetHitEvent, TargetMissEvent, TargetSpawnedEvent,
    };
    use crate::targets::hit_detection::handle_fire_input;
    use crate::targets::lifecycle::{
        advance_active_training_clock, clear_all_targets, expire_targets,
    };
    use crate::targets::movement::move_active_targets;
    use crate::training::difficulty::DifficultyPreset;
    use crate::training::modes::gridshot::GridCell;
    use crate::training::session::TrainingMode;
    use crate::world::arena::ArenaConfig;
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;

    fn training_test_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin));
        let arena = ArenaConfig::default();
        app.insert_resource(arena)
            .insert_resource(arena.default_spawn_zone())
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(50),
            ))
            .insert_resource(MouseFrameInput::default())
            .insert_resource(ButtonInput::<KeyCode>::default())
            .insert_resource(ProfileManager::default())
            .insert_resource(TargetRng::new(2026))
            .init_resource::<TargetEntityPool>()
            .insert_resource(TargetAssets {
                unit_sphere_mesh: Handle::default(),
                primary_material: Handle::default(),
                secondary_material: Handle::default(),
            })
            .init_state::<AppState>()
            .add_message::<TargetHitEvent>()
            .add_message::<TargetMissEvent>()
            .add_message::<TargetSpawnedEvent>()
            .add_message::<TargetExpiredEvent>()
            .add_message::<ShotFiredEvent>()
            .add_plugins(TrainingPlugin)
            .add_systems(OnEnter(AppState::MainMenu), clear_all_targets)
            .add_systems(OnEnter(AppState::History), clear_all_targets)
            .add_systems(OnEnter(AppState::Results), clear_all_targets)
            .add_systems(
                Update,
                (
                    advance_active_training_clock,
                    move_active_targets,
                    expire_targets,
                    handle_fire_input,
                )
                    .chain()
                    .run_if(in_state(AppState::Training)),
            );

        let cam_pos = Vec3::new(0.0, arena.eye_height, 6.0);
        let look = Transform::from_translation(cam_pos)
            .looking_at(Vec3::new(0.0, arena.eye_height, -6.0), Vec3::Y);
        app.world_mut()
            .spawn((CameraRotation::default(), look, PlayerCamera));
        app.world_mut()
            .resource_mut::<SessionConfig>()
            .require_lmb_start = false;
        app
    }

    fn active_target_positions(app: &mut App) -> Vec<Vec3> {
        let world = app.world_mut();
        let mut q = world.query::<(&Transform, &TargetActive)>();
        q.iter(world)
            .filter(|(_, a)| a.0)
            .map(|(t, _)| t.translation)
            .collect()
    }

    #[test]
    fn all_eleven_modes_run_sessions_pause_resume_and_finish_to_results() {
        for mode in TrainingMode::ALL {
            let mut app = training_test_app();
            {
                let mut cfg = app.world_mut().resource_mut::<SessionConfig>();
                cfg.set_mode_and_difficulty(mode, DifficultyPreset::Medium);
                cfg.duration_secs = 0.25;
            }
            app.world_mut()
                .resource_mut::<NextState<AppState>>()
                .set(AppState::Training);
            app.update();
            app.update();

            assert_eq!(
                *app.world().resource::<State<AppState>>().get(),
                AppState::Training
            );

            let spawned_positions = active_target_positions(&mut app);
            let expected_count = match mode {
                TrainingMode::StaticClicking
                | TrainingMode::Gridshot
                | TrainingMode::Strafeshot
                | TrainingMode::Microshot => 3,
                TrainingMode::TargetSwitching | TrainingMode::RandomChaos => 4,
                TrainingMode::Flick
                | TrainingMode::Tracking
                | TrainingMode::HpTracking
                | TrainingMode::Spidershot
                | TrainingMode::ReflexShot => 1,
            };
            assert_eq!(
                spawned_positions.len(),
                expected_count,
                "mode {mode:?} should spawn {expected_count} initial targets"
            );

            // Aim camera directly at first active target and click to verify hit / tracking behavior.
            let target_pos = spawned_positions[0];
            {
                let world = app.world_mut();
                let mut q = world.query_filtered::<&mut Transform, With<PlayerCamera>>();
                if let Some(mut cam_tf) = q.iter_mut(world).next() {
                    let eye = cam_tf.translation;
                    *cam_tf = Transform::from_translation(eye).looking_at(target_pos, Vec3::Y);
                }
                world.resource_mut::<MouseFrameInput>().left_just_pressed = true;
            }
            app.update();

            if mode == TrainingMode::Tracking {
                // Continuous target remains alive on click.
                assert_eq!(active_target_positions(&mut app).len(), 1);
                let data = app.world().resource::<SessionData>();
                assert!(data.tracking_elapsed_secs > 0.0);
            } else if mode == TrainingMode::HpTracking {
                let data = app.world().resource::<SessionData>();
                assert!(data.tracking_elapsed_secs > 0.0);
                assert!(data.tracking_on_target_secs > 0.0);
                let world = app.world_mut();
                let mut hp_q = world.query::<&TargetHp>();
                let hp = hp_q
                    .iter(world)
                    .next()
                    .expect("HP Tracking spawns TargetHp");
                assert!(hp.current < hp.max, "hovering should drain TargetHp");
            } else {
                let data = app.world().resource::<SessionData>();
                assert!(
                    data.hits >= 1,
                    "mode {mode:?} should register aimed hit (got hits={})",
                    data.hits
                );
                assert_eq!(active_target_positions(&mut app).len(), expected_count);
            }

            // Pause & Resume should keep elapsed time & hits intact.
            let hits_before_pause = app.world().resource::<SessionData>().hits;
            app.world_mut()
                .resource_mut::<NextState<AppState>>()
                .set(AppState::Paused);
            app.update();
            assert_eq!(
                *app.world().resource::<State<AppState>>().get(),
                AppState::Paused
            );

            app.world_mut()
                .resource_mut::<NextState<AppState>>()
                .set(AppState::Training);
            app.update();
            assert_eq!(
                *app.world().resource::<State<AppState>>().get(),
                AppState::Training
            );
            assert!(app.world().resource::<SessionData>().hits >= hits_before_pause);

            // Advance until timer expires and automatically transitions to Results.
            for _ in 0..8 {
                app.update();
                if *app.world().resource::<State<AppState>>().get() == AppState::Results {
                    break;
                }
            }
            assert_eq!(
                *app.world().resource::<State<AppState>>().get(),
                AppState::Results,
                "mode {mode:?} should transition to Results on timer expiry"
            );
            let final_count = {
                let world = app.world_mut();
                let mut q = world.query_filtered::<Entity, With<TargetData>>();
                q.iter(world).count()
            };
            assert_eq!(final_count, 0);
        }
    }

    #[test]
    fn static_up_to_ten_and_gridshot_unique_cells_work() {
        let mut app = training_test_app();
        {
            let mut cfg = app.world_mut().resource_mut::<SessionConfig>();
            cfg.set_mode_and_difficulty(TrainingMode::StaticClicking, DifficultyPreset::Medium);
            cfg.custom_params.target_count = 10;
            cfg.duration_secs = 5.0;
        }
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Training);
        app.update();
        app.update();
        assert_eq!(active_target_positions(&mut app).len(), 10);

        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::MainMenu);
        app.update();

        {
            let mut cfg = app.world_mut().resource_mut::<SessionConfig>();
            cfg.set_mode_and_difficulty(TrainingMode::Gridshot, DifficultyPreset::Custom);
            cfg.custom_params.grid_size = 6;
            cfg.custom_params.grid_box_size = 0.8;
            cfg.custom_params.target_count = 6;
            cfg.duration_secs = 5.0;
        }
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Training);
        app.update();
        app.update();
        let world = app.world_mut();
        let mut q = world.query::<&GridCell>();
        let cells: Vec<usize> = q.iter(world).map(|c| c.0).collect();
        assert_eq!(cells.len(), 6);
        let mut sorted = cells.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), 6, "Gridshot cells must be distinct");
    }

    #[test]
    fn hp_tracking_kills_and_respects_hold_click_and_regen() {
        let mut app = training_test_app();
        {
            let mut cfg = app.world_mut().resource_mut::<SessionConfig>();
            cfg.set_mode_and_difficulty(TrainingMode::HpTracking, DifficultyPreset::Custom);
            cfg.custom_params.target_count = 1;
            cfg.custom_params.target_speed = 0.5;
            cfg.custom_params.hp_hold_to_fire = true;
            cfg.custom_params.hp_regen_enabled = true;
            cfg.custom_params.hp_ttk_secs = 0.35;
            cfg.duration_secs = 5.0;
        }
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Training);
        app.update();
        app.update();

        // Aim at sphere without holding left_pressed -> HP must stay at 100.
        let pos = active_target_positions(&mut app)[0];
        {
            let world = app.world_mut();
            let mut q = world.query_filtered::<&mut Transform, With<PlayerCamera>>();
            if let Some(mut cam_tf) = q.iter_mut(world).next() {
                let eye = cam_tf.translation;
                *cam_tf = Transform::from_translation(eye).looking_at(pos, Vec3::Y);
            }
            world.resource_mut::<MouseFrameInput>().left_pressed = false;
        }
        app.update();
        {
            let world = app.world_mut();
            let mut hp_q = world.query::<&TargetHp>();
            let hp = hp_q.iter(world).next().expect("TargetHp present");
            assert!((hp.current - hp.max).abs() < 1e-4);
        }

        // Now hold click & aim continuously until orb dies (>0.35s).
        for _ in 0..10 {
            let pos = active_target_positions(&mut app)[0];
            {
                let world = app.world_mut();
                let mut q = world.query_filtered::<&mut Transform, With<PlayerCamera>>();
                if let Some(mut cam_tf) = q.iter_mut(world).next() {
                    let eye = cam_tf.translation;
                    *cam_tf = Transform::from_translation(eye).looking_at(pos, Vec3::Y);
                }
                world.resource_mut::<MouseFrameInput>().left_pressed = true;
            }
            app.update();
            if app.world().resource::<SessionData>().hits >= 1 {
                break;
            }
        }
        assert!(app.world().resource::<SessionData>().hits >= 1);
    }

    #[test]
    fn reflex_shot_expires_missed_orb_and_respawns() {
        let mut app = training_test_app();
        {
            let mut cfg = app.world_mut().resource_mut::<SessionConfig>();
            cfg.set_mode_and_difficulty(TrainingMode::ReflexShot, DifficultyPreset::Custom);
            cfg.custom_params.target_lifetime_secs = 0.40;
            cfg.duration_secs = 5.0;
        }
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Training);
        app.update();
        app.update();

        for _ in 0..12 {
            app.update();
        }
        let data = app.world().resource::<SessionData>();
        assert!(data.expired_count >= 1);
        assert_eq!(active_target_positions(&mut app).len(), 1);
    }

    #[test]
    fn pause_into_profiles_preserves_flick_progress_freezes_reaction_clock_and_updates_profile() {
        let mut app = training_test_app();
        {
            let mut cfg = app.world_mut().resource_mut::<SessionConfig>();
            cfg.set_mode_and_difficulty(TrainingMode::Flick, DifficultyPreset::Medium);
            cfg.duration_secs = 20.0;
        }
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Training);
        app.update();
        app.update();

        let spawned_before_pause = active_target_positions(&mut app);
        assert_eq!(spawned_before_pause.len(), 1);

        // Pause -> enter Profiles -> spend 40 ticks (2.0s wall-clock) -> switch profile -> resume.
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Paused);
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Profiles);
        app.update();
        for _ in 0..40 {
            app.update();
        }

        // Select another profile cleanly while paused/in Profiles, then resume without pending_fresh_start.
        {
            let mut mgr = app.world_mut().resource_mut::<ProfileManager>();
            let second_id = mgr.list()[1].id.clone();
            mgr.select_active(&second_id)
                .expect("select second profile");
            app.world_mut()
                .resource_mut::<SessionData>()
                .pending_fresh_start = false;
        }
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Training);
        app.update();

        // Active orb was NOT reset; click it right after resuming.
        let pos = active_target_positions(&mut app)[0];
        assert!((pos - spawned_before_pause[0]).length() < 1e-4);
        {
            let world = app.world_mut();
            let mut q = world.query_filtered::<&mut Transform, With<PlayerCamera>>();
            if let Some(mut cam_tf) = q.iter_mut(world).next() {
                let eye = cam_tf.translation;
                *cam_tf = Transform::from_translation(eye).looking_at(pos, Vec3::Y);
            }
            world.resource_mut::<MouseFrameInput>().left_just_pressed = true;
        }
        app.update();

        let data = app.world().resource::<SessionData>();
        assert_eq!(data.hits, 1);
        assert_eq!(
            data.flick_samples, 1,
            "Flick telemetry must survive Pause->Profiles->Resume"
        );
        // 2.0s spent paused must NOT inflate reaction time (< 300ms active time, not > 2000ms).
        assert!(
            data.avg_reaction_ms().unwrap_or(9999.0) < 300.0,
            "reaction time leaked paused duration: {:?}",
            data.avg_reaction_ms()
        );
        let active_name = app
            .world()
            .resource::<ProfileManager>()
            .active_profile()
            .unwrap()
            .name
            .clone();
        assert_eq!(data.profile_name, active_name);
    }

    #[test]
    fn lmb_ready_gate_and_three_second_countdown_start_session_cleanly() {
        let mut app = training_test_app();
        {
            let mut cfg = app.world_mut().resource_mut::<SessionConfig>();
            cfg.set_mode_and_difficulty(TrainingMode::StaticClicking, DifficultyPreset::Medium);
            cfg.require_lmb_start = true;
            cfg.countdown_on_resume = false;
            cfg.duration_secs = 10.0;
        }
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Training);
        app.update();
        app.update();

        assert_eq!(
            app.world().resource::<SessionData>().status,
            crate::training::session::SessionStatus::WaitingForLmb
        );
        assert!(active_target_positions(&mut app).is_empty());

        // Let arm delay elapse (~150ms across 3 updates at 50ms/tick) and click LMB to start countdown.
        for _ in 0..3 {
            app.update();
        }
        app.world_mut()
            .resource_mut::<MouseFrameInput>()
            .left_just_pressed = true;
        app.update();
        app.world_mut()
            .resource_mut::<MouseFrameInput>()
            .left_just_pressed = false;

        let after_click = app.world().resource::<SessionData>();
        assert_eq!(
            after_click.status,
            crate::training::session::SessionStatus::Countdown
        );
        assert_eq!(
            after_click.misses, 0,
            "LMB to start must never register a miss"
        );
        assert!(active_target_positions(&mut app).is_empty());

        // Advance 3.0s countdown (60 x 50ms steps + 1 update for mode spawn).
        for _ in 0..61 {
            app.update();
        }
        assert_eq!(
            app.world().resource::<SessionData>().status,
            crate::training::session::SessionStatus::Active
        );
        assert_eq!(active_target_positions(&mut app).len(), 3);

        // Enable countdown_on_resume, pause, resume, and verify ready gate triggers without resetting hits/targets.
        app.world_mut()
            .resource_mut::<SessionConfig>()
            .countdown_on_resume = true;
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Paused);
        app.update();
        app.world_mut()
            .resource_mut::<SessionData>()
            .pending_fresh_start = false;
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Training);
        app.update();
        assert_eq!(
            app.world().resource::<SessionData>().status,
            crate::training::session::SessionStatus::WaitingForLmb
        );
        assert_eq!(active_target_positions(&mut app).len(), 3);
    }

    #[test]
    fn multi_step_routine_advances_cleanly_through_all_steps_and_finishes_with_report() {
        let mut app = training_test_app();
        let routine = routines::TrainingRoutine {
            id: "test-routine".to_string(),
            name: "Test Routine".to_string(),
            description: "Quick 3-step ECS verification.".to_string(),
            steps: vec![
                routines::RoutineStep::preset(
                    TrainingMode::StaticClicking,
                    DifficultyPreset::Medium,
                    0.2,
                ),
                routines::RoutineStep::preset(TrainingMode::Flick, DifficultyPreset::Medium, 0.2),
                routines::RoutineStep::preset(
                    TrainingMode::Tracking,
                    DifficultyPreset::Medium,
                    0.2,
                ),
            ],
        };
        app.world_mut()
            .resource_scope(|world, mut run: Mut<RoutineRunState>| {
                let mut cfg = world.resource_mut::<SessionConfig>();
                assert!(run.start_routine(&routine, &mut cfg, "val", "Valorant Default"));
                cfg.duration_secs = 0.15;
                // Override each step to fast 0.15s ticks for deterministic headless testing.
                for step in &mut run.steps {
                    step.duration_secs = 0.15;
                }
            });

        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Training);
        app.update();
        app.update();
        assert_eq!(active_target_positions(&mut app).len(), 3);

        // Advance until Step 1 (Static) finishes -> switches mid-Training to Step 2 (Flick).
        for _ in 0..10 {
            app.update();
            if app.world().resource::<SessionConfig>().mode == TrainingMode::Flick {
                break;
            }
        }
        assert_eq!(
            app.world().resource::<SessionConfig>().mode,
            TrainingMode::Flick
        );
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Training
        );
        assert_eq!(
            app.world().resource::<RoutineRunState>().current_step_index,
            1
        );

        // Step 2 (Flick) should spawn 1 target cleanly on next update.
        app.update();
        assert_eq!(active_target_positions(&mut app).len(), 1);

        // RoutineStep::sanitized clamps steps >= 5.0s (100 updates each at 50ms/tick).
        for _ in 0..250 {
            app.update();
            if *app.world().resource::<State<AppState>>().get() == AppState::Results {
                break;
            }
        }
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Results
        );
        let run = app.world().resource::<RoutineRunState>();
        assert!(!run.active);
        let report = run.last_report.as_ref().expect("routine report populated");
        assert_eq!(report.step_count, 3);
        assert_eq!(report.steps[0].mode, TrainingMode::StaticClicking);
        assert_eq!(report.steps[1].mode, TrainingMode::Flick);
        assert_eq!(report.steps[2].mode, TrainingMode::Tracking);
    }

    #[test]
    fn pause_then_setup_edit_resets_session_generation_targets_and_timer() {
        let mut app = training_test_app();
        {
            let mut cfg = app.world_mut().resource_mut::<SessionConfig>();
            cfg.set_mode_and_difficulty(TrainingMode::StaticClicking, DifficultyPreset::Medium);
            cfg.custom_params.target_count = 3;
            cfg.target_size_scale = 1.0;
            cfg.duration_secs = 20.0;
        }

        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Training);
        app.update();
        app.update();
        app.update();

        let initial_gen = app.world().resource::<SessionData>().generation;
        assert!(app.world().resource::<SessionData>().elapsed_secs > 0.0);
        assert_eq!(active_target_positions(&mut app).len(), 3);

        // Pause -> switch into TrainingSetup and edit target count & size scale while paused -> mark pending_fresh_start.
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Paused);
        app.update();
        assert_eq!(
            app.world().resource::<SessionData>().status,
            session::SessionStatus::Paused
        );

        {
            let world = app.world_mut();
            let mut cfg = world.resource_mut::<SessionConfig>();
            cfg.custom_params.target_count = 6;
            cfg.target_size_scale = 0.5;
            world.resource_mut::<SessionData>().pending_fresh_start = true;
        }

        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Training);
        app.update();
        app.update();

        let session = app.world().resource::<SessionData>();
        assert!(session.generation > initial_gen);
        assert_eq!(session.mode, TrainingMode::StaticClicking);
        assert!(!session.pending_fresh_start);
        assert!(session.elapsed_secs < 0.12);
        assert_eq!(active_target_positions(&mut app).len(), 6);
    }

    #[test]
    fn adaptive_custom_mode_modulates_live_tracking_speed_without_resets() {
        let mut app = training_test_app();
        {
            let mut cfg = app.world_mut().resource_mut::<SessionConfig>();
            cfg.set_mode_and_difficulty(TrainingMode::Tracking, DifficultyPreset::Custom);
            cfg.custom_params.target_speed = 2.6;
            cfg.duration_secs = 20.0;
        }

        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Training);
        app.update();
        app.update();

        // Simulate rapid on-target lock across multiple frames (0.30s+ adaptive tracking window).
        {
            let world = app.world_mut();
            let mut q = world.query::<(&Transform, &TargetData, &TargetActive)>();
            let target_pos = q
                .iter(world)
                .find(|(_, _, a)| a.0)
                .map(|(tf, _, _)| tf.translation)
                .expect("tracking sphere spawned");

            let mut cam_q = world.query_filtered::<&mut Transform, With<PlayerCamera>>();
            if let Ok(mut cam_tf) = cam_q.single_mut(world) {
                cam_tf.look_at(target_pos, Vec3::Y);
            }
        }

        // Run ~12 updates (600ms) while staying locked on target (re-aim cleanly each step).
        for _ in 0..12 {
            app.update();
            let world = app.world_mut();
            let target_pos = {
                let mut q = world.query::<(&Transform, &TargetActive)>();
                q.iter(world)
                    .find(|(_, a)| a.0)
                    .map(|(tf, _)| tf.translation)
            };
            if let Some(pos) = target_pos {
                let mut cam_q = world.query_filtered::<&mut Transform, With<PlayerCamera>>();
                if let Ok(mut cam_tf) = cam_q.single_mut(world) {
                    cam_tf.look_at(pos, Vec3::Y);
                }
            }
        }

        let adaptive = app.world().resource::<AdaptiveDifficultyState>();
        assert!(
            adaptive.pace_factor > 1.0,
            "expected adaptive pace_factor > 1.0 when locked on target, got {}",
            adaptive.pace_factor
        );
    }
}
