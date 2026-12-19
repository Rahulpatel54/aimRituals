pub mod pacer;
pub mod presets;
pub mod telemetry;

pub use pacer::{
    BACKGROUND_FPS_DURATION, FramePacerState, IpcWakeupFlag, PostExtractPacerInstalled,
    WebViewReadyState, WindowActivityState, apply_vsync, apply_vsync_for_state,
    effective_target_frame_duration, enforce_fps_limit, install_post_extract_frame_pacer,
    track_window_activity,
};
pub use presets::{
    AUTO_WORKER_THREAD_CAP, FpsCap, FpsDetailFields, FpsDisplayMode, FrameLimitConfig,
    LightingQuality, MsaaPreset, PerformanceSettings, RENDER_SCALE_PRESETS, TargetMeshQuality,
    detected_logical_cores, effective_worker_threads, sanitize_gpu_preference,
    sanitize_ignored_parity_keys, sanitize_render_scale, to_wgpu_power_and_name,
};
pub use telemetry::{
    DetectedGpuAdapter, DetectedGpuAdapters, FPS_HISTORY_LEN, LivePerfStats, PerfSampler,
    discover_gpu_adapters_once, handle_performance_hotkeys, reset_perf_fps_window_on_transition,
    update_live_perf_stats,
};

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use bevy::prelude::default;
    use bevy::render::settings::PowerPreference;
    use sysinfo::Pid;

    use super::telemetry::discover_process_tree_pids;
    use super::*;

    #[test]
    fn background_fps_cap_uses_15_fps_only_when_backgrounded_and_enabled() {
        assert_eq!(
            effective_target_frame_duration(FpsCap::Unlimited, true, false),
            None
        );
        let bg = effective_target_frame_duration(FpsCap::Unlimited, true, true)
            .expect("background cap applies even when foreground is Unlimited");
        assert!((bg.as_secs_f64() - (1.0 / 15.0)).abs() < 1e-4);

        let fg_30_bg = effective_target_frame_duration(FpsCap::Fps30, true, true).unwrap();
        assert!(fg_30_bg >= BACKGROUND_FPS_DURATION);

        assert_eq!(
            effective_target_frame_duration(FpsCap::Fps240, false, true),
            FpsCap::Fps240.target_frame_duration()
        );
    }

    #[test]
    fn performance_settings_preserve_igpu_defaults_and_thread_math() {
        let def = PerformanceSettings::default();
        assert!(def.background_fps_cap);
        assert!(!def.webview_low_memory);
        assert!(def.process_telemetry_enabled);
        assert!(def.multithreading_enabled);
        assert_eq!(def.worker_threads, 0);
        assert_eq!(def.gpu_preference, "auto");
        assert_eq!(def.msaa, MsaaPreset::Off);
        assert_eq!(def.target_mesh_quality, TargetMeshQuality::Medium);
        assert_eq!(def.lighting_quality, LightingQuality::Low);
        assert_eq!(def.render_scale_percent, 100);
        assert_eq!(def.max_frame_latency, 2);
        assert!(!def.requires_restart());

        assert_eq!(effective_worker_threads(false, 8, 12), 1);
        assert_eq!(
            effective_worker_threads(true, 0, 12),
            AUTO_WORKER_THREAD_CAP
        );
        assert_eq!(effective_worker_threads(true, 0, 2), 2);
        assert_eq!(effective_worker_threads(true, 4, 12), 4);
        assert_eq!(effective_worker_threads(true, 8, 12), 8);
        assert_eq!(effective_worker_threads(true, 99, 6), 6);

        assert_eq!(sanitize_render_scale(40), 50);
        assert_eq!(sanitize_render_scale(67), 67);
        assert_eq!(sanitize_render_scale(74), 75);
        assert_eq!(sanitize_render_scale(85), 85);
        assert_eq!(sanitize_render_scale(100), 100);

        assert!(!LightingQuality::VeryLow.is_lit());
        assert_eq!(LightingQuality::Low.fill_light_intensity(), 0.0);
        assert!(!LightingQuality::Medium.shadows_enabled());
        assert!(LightingQuality::High.shadows_enabled());
        assert_eq!(LightingQuality::VeryLow.entity_lighting_params().x, 0.0);
        assert_eq!(LightingQuality::Low.entity_lighting_params().x, 1.0);

        let (igpu_pow, igpu_name) = to_wgpu_power_and_name("integrated");
        assert_eq!(igpu_pow, PowerPreference::LowPower);
        assert!(igpu_name.is_none());

        let (custom_pow, custom_name) = to_wgpu_power_and_name("adapter:Intel(R) UHD Graphics");
        assert_eq!(custom_pow, PowerPreference::HighPerformance);
        assert_eq!(custom_name.as_deref(), Some("Intel(R) UHD Graphics"));

        let mut mod_perf = def.clone();
        mod_perf.gpu_preference = "integrated".to_string();
        assert!(mod_perf.requires_restart());
        assert_eq!(mod_perf.restart_reasons(), vec!["Graphics Card"]);
        mod_perf.max_frame_latency = 1;
        assert_eq!(
            mod_perf.restart_reasons(),
            vec!["Graphics Card", "Input Delay Balance"]
        );
    }

    #[test]
    fn fps_cap_cycles_and_computes_frame_duration() {
        let cap = FpsCap::Unlimited.next();
        assert_eq!(cap, FpsCap::Fps30);
        assert!(cap.target_frame_duration().is_some());
        assert!(FpsCap::Unlimited.target_frame_duration().is_none());

        let dur_60 = FpsCap::Fps60
            .target_frame_duration()
            .expect("60 FPS must have target duration");
        assert!((dur_60.as_secs_f64() - (1.0 / 60.0)).abs() < 1e-6);
    }

    #[test]
    fn fps_display_mode_cycles_and_formats() {
        assert_eq!(FpsDisplayMode::Off.next(), FpsDisplayMode::LiveOnly);
        assert_eq!(FpsDisplayMode::LiveOnly.next(), FpsDisplayMode::Detailed);
        assert_eq!(FpsDisplayMode::Detailed.next(), FpsDisplayMode::Off);

        let mut stats = LivePerfStats {
            display_mode: FpsDisplayMode::Off,
            fps: 240.0,
            min_fps: 190.0,
            max_fps: 260.0,
            avg_fps: 230.0,
            frame_ms: 4.1,
            input_latency_ms: 2.0,
            cpu_percent: 4.2,
            ram_mb: 610.0,
            process_count: 7,
            gpu_label: "Test GPU (Vulkan)".to_string(),
            ..default()
        };
        assert!(stats.format_overlay().is_none());

        stats.display_mode = FpsDisplayMode::LiveOnly;
        assert_eq!(stats.format_overlay().as_deref(), Some("FPS: 240"));

        stats.display_mode = FpsDisplayMode::Detailed;
        let detailed = stats.format_overlay().unwrap();
        assert!(detailed.contains("min 190"));
        assert!(detailed.contains("avg 230"));
        assert!(detailed.contains("max 260"));
        assert!(detailed.contains("Input: 2.0 ms"));
        assert!(detailed.contains("RAM: 610.0 MB"));
        assert!(detailed.contains("GPU: Test GPU (Vulkan)"));
    }

    #[test]
    fn perf_sampler_tracks_min_max_avg_and_60s_ring_buffer() {
        let mut sampler = PerfSampler::default();
        sampler.reset_fps_window(0);
        let mut stats = LivePerfStats::default();

        // Window 1: 100 FPS (0.01s x 50 frames = 0.5s)
        for _ in 0..50 {
            sampler.record_frame_delta(0.01);
        }
        sampler.publish_fps_window(&mut stats, false);

        // Window 2: 200 FPS (0.005s x 100 frames = 0.5s)
        for _ in 0..100 {
            sampler.record_frame_delta(0.005);
        }
        sampler.publish_fps_window(&mut stats, false);

        // True time-weighted average across 150 frames over 1.0s = 150 FPS.
        assert!((stats.min_fps - 100.0).abs() < 1e-4);
        assert!((stats.max_fps - 200.0).abs() < 1e-4);
        assert!((stats.avg_fps - 150.0).abs() < 1e-4);
        assert!((stats.fps - 200.0).abs() < 1e-4);

        for i in 1..=65_u16 {
            stats.push_fps_history(i);
        }
        let ordered = stats.ordered_fps_history();
        assert_eq!(ordered.len(), FPS_HISTORY_LEN);
        assert_eq!(ordered[0], 6);
        assert_eq!(ordered[59], 65);
    }

    #[test]
    fn process_tree_discovery_always_includes_current_pid() {
        let root_pid = Pid::from_u32(std::process::id());
        let mut tree_set = HashSet::new();
        let mut tree_pids = Vec::new();
        let mut scratch = Vec::new();
        discover_process_tree_pids(root_pid, &mut tree_set, &mut tree_pids, &mut scratch);
        assert!(tree_pids.contains(&root_pid));
    }

    #[test]
    fn webview_focus_grace_prevents_transient_background_throttling() {
        let mut activity = WindowActivityState::default();
        activity.window_focused = false;
        activity.webview_focused = false;
        assert!(activity.is_backgrounded());

        activity.begin_webview_focus_grace(std::time::Duration::from_secs(5));
        assert!(activity.webview_focus_grace_active());
        assert!(!activity.is_backgrounded());

        // True minimization or occlusion still overrides focus handoff grace.
        activity.minimized = true;
        assert!(activity.is_backgrounded());
        activity.minimized = false;

        activity.clear_webview_focus_grace();
        assert!(!activity.webview_focus_grace_active());
        assert!(activity.is_backgrounded());
    }

    #[test]
    fn transition_boost_extends_without_shrinking() {
        let mut activity = WindowActivityState::default();
        assert!(!activity.transition_boost_active());

        activity.boost_transitions(std::time::Duration::from_secs(5));
        assert!(activity.transition_boost_active());

        // Shorter boost never truncates a longer active window.
        activity.boost_transitions(std::time::Duration::from_millis(50));
        assert!(activity.transition_boost_active());
    }
}
