pub mod performance;

use bevy::prelude::*;
use bevy::render::pipelined_rendering::RenderExtractApp;
use bevy::render::{RenderApp, RenderStartup};

use crate::app::states::AppState;
use performance::{
    DetectedGpuAdapters, FpsCap, FrameLimitConfig, FramePacerState, IpcWakeupFlag, LivePerfStats,
    PerfSampler, PerformanceSettings, PostExtractPacerInstalled, WebViewReadyState,
    WindowActivityState, discover_gpu_adapters_once, enforce_fps_limit, handle_performance_hotkeys,
    install_post_extract_frame_pacer, reset_perf_fps_window_on_transition, track_window_activity,
    update_live_perf_stats,
};

/// Plugin providing FPS diagnostics, CPU/RAM process-tree telemetry, frame limiting, and VSync.
pub struct CorePerformancePlugin;

impl Plugin for CorePerformancePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FrameLimitConfig>()
            .init_resource::<FramePacerState>()
            .init_resource::<IpcWakeupFlag>()
            .init_resource::<LivePerfStats>()
            .init_resource::<PerfSampler>()
            .init_resource::<PerformanceSettings>()
            .init_resource::<DetectedGpuAdapters>()
            .init_resource::<WindowActivityState>()
            .init_resource::<WebViewReadyState>()
            .add_systems(
                OnEnter(AppState::Training),
                reset_perf_fps_window_on_transition,
            )
            .add_systems(
                OnExit(AppState::Training),
                reset_perf_fps_window_on_transition,
            )
            .add_systems(
                First,
                enforce_fps_limit.run_if(
                    |installed: Option<Res<PostExtractPacerInstalled>>,
                     cfg: Res<FrameLimitConfig>,
                     perf: Res<PerformanceSettings>,
                     act: Res<WindowActivityState>,
                     state: Option<Res<State<AppState>>>| {
                        if installed.is_some() {
                            return false;
                        }
                        let in_training = state.is_some_and(|s| *s.get() == AppState::Training);
                        (in_training && cfg.cap != FpsCap::Unlimited)
                            || (perf.background_fps_cap && act.is_backgrounded())
                    },
                ),
            )
            .add_systems(Update, (handle_performance_hotkeys, update_live_perf_stats))
            .add_systems(PostUpdate, track_window_activity);
    }

    fn finish(&self, app: &mut App) {
        if let Some(extract_app) = app.get_sub_app_mut(RenderExtractApp) {
            install_post_extract_frame_pacer(extract_app);
            app.insert_resource(PostExtractPacerInstalled);
        }

        let Some(shared) = app
            .world()
            .get_resource::<DetectedGpuAdapters>()
            .map(|r| r.shared.clone())
        else {
            return;
        };
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app
                .insert_resource(DetectedGpuAdapters { shared })
                .add_systems(RenderStartup, discover_gpu_adapters_once);
        }
    }
}
