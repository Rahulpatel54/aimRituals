use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use bevy::app::SubApp;
use bevy::ecs::system::NonSendMarker;
use bevy::prelude::*;
use bevy::state::state::NextState;
use bevy::window::{
    PresentMode, PrimaryWindow, RequestRedraw, WindowFocused, WindowOccluded, WindowResized,
};
use bevy::winit::{UpdateMode, WINIT_WINDOWS, WinitSettings};

use crate::app::EntryFocusGrace;
use crate::app::states::AppState;

use super::presets::{FpsCap, FrameLimitConfig, PerformanceSettings};
use super::telemetry::PerfSampler;

/// Marker indicating frame pacing was installed post-extract on `RenderExtractApp`.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct PostExtractPacerInstalled;

/// Tracks whether the embedded WebView UI has painted and signaled `ready`.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct WebViewReadyState(pub bool);

/// Lock-free wakeup flag raised on incoming WebView IPC so the frame pacer skips idle menu sleep.
#[derive(Resource, Debug, Default, Clone)]
pub struct IpcWakeupFlag(pub Arc<AtomicBool>);

/// Tracks whether the game window is minimized, occluded, or running in the background.
#[derive(Resource, Debug, Clone, Copy)]
pub struct WindowActivityState {
    pub window_focused: bool,
    pub webview_focused: bool,
    pub occluded: bool,
    pub minimized: bool,
    pub reveal_pending: bool,
    webview_focus_grace_until: Option<Instant>,
    transition_boost_until: Option<Instant>,
    was_backgrounded: bool,
}

impl Default for WindowActivityState {
    fn default() -> Self {
        Self {
            window_focused: true,
            webview_focused: false,
            occluded: false,
            minimized: false,
            reveal_pending: false,
            webview_focus_grace_until: None,
            transition_boost_until: None,
            was_backgrounded: false,
        }
    }
}

impl WindowActivityState {
    /// Starts a brief focus-handoff grace window while Win32 transfers focus to child WebView2.
    #[inline]
    pub fn begin_webview_focus_grace(&mut self, duration: Duration) {
        self.webview_focus_grace_until = Some(Instant::now() + duration);
    }

    /// Clears any active child-WebView focus-handoff grace window.
    #[inline]
    pub fn clear_webview_focus_grace(&mut self) {
        self.webview_focus_grace_until = None;
    }

    /// Promotes menu scheduling to continuous high-responsiveness temporarily during UI/window transitions.
    #[inline]
    pub fn boost_transitions(&mut self, duration: Duration) {
        let target = Instant::now() + duration;
        self.transition_boost_until = Some(match self.transition_boost_until {
            Some(existing) if existing > target => existing,
            _ => target,
        });
    }

    #[inline]
    pub fn transition_boost_active(&self) -> bool {
        self.transition_boost_until
            .is_some_and(|until| Instant::now() < until)
    }

    #[inline]
    pub fn webview_focus_grace_active(&self) -> bool {
        self.webview_focus_grace_until
            .is_some_and(|until| Instant::now() < until)
    }

    /// Returns `true` when the game window is minimized, hidden, or inactive in another OS app.
    #[inline]
    pub fn is_backgrounded(&self) -> bool {
        self.minimized
            || self.occluded
            || (!self.window_focused && !self.webview_focused && !self.webview_focus_grace_active())
    }
}

/// Frame duration corresponding to the 15 FPS background power-saving cap.
pub const BACKGROUND_FPS_DURATION: Duration = Duration::from_nanos(66_666_667);

/// Computes active frame pacing duration from foreground cap and background state.
#[inline]
pub fn effective_target_frame_duration(
    foreground_cap: FpsCap,
    background_fps_cap_enabled: bool,
    is_backgrounded: bool,
) -> Option<Duration> {
    let fg = foreground_cap.target_frame_duration();
    if background_fps_cap_enabled && is_backgrounded {
        Some(match fg {
            Some(fg_dur) => fg_dur.max(BACKGROUND_FPS_DURATION),
            None => BACKGROUND_FPS_DURATION,
        })
    } else {
        fg
    }
}

#[cfg(target_os = "windows")]
mod win32_timer {
    use std::time::Duration;

    const CREATE_WAITABLE_TIMER_HIGH_RESOLUTION: u32 = 0x0000_0002;
    const TIMER_ALL_ACCESS: u32 = 0x001F_0003;
    const INFINITE: u32 = 0xFFFF_FFFF;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateWaitableTimerExW(
            lp_timer_attributes: *const core::ffi::c_void,
            lp_timer_name: *const u16,
            dw_flags: u32,
            dw_desired_access: u32,
        ) -> isize;
        fn SetWaitableTimer(
            h_timer: isize,
            lp_due_time: *const i64,
            l_period: i32,
            pfn_completion_routine: *const core::ffi::c_void,
            lp_arg_to_completion_routine: *const core::ffi::c_void,
            f_resume: i32,
        ) -> i32;
        fn WaitForSingleObject(h_handle: isize, dw_milliseconds: u32) -> u32;
        fn CloseHandle(h_object: isize) -> i32;
    }

    pub struct HighResTimer {
        handle: isize,
    }

    impl HighResTimer {
        pub fn new() -> Self {
            // SAFETY: null security attributes and null name create a private anonymous timer handle.
            let mut handle = unsafe {
                CreateWaitableTimerExW(
                    core::ptr::null(),
                    core::ptr::null(),
                    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                    TIMER_ALL_ACCESS,
                )
            };
            if handle == 0 {
                // Fallback for pre-Windows 10 1803 without high-resolution flag.
                // SAFETY: standard anonymous waitable timer creation.
                handle = unsafe {
                    CreateWaitableTimerExW(
                        core::ptr::null(),
                        core::ptr::null(),
                        0,
                        TIMER_ALL_ACCESS,
                    )
                };
            }
            Self { handle }
        }

        pub fn sleep(&self, dur: Duration) {
            if dur.is_zero() {
                return;
            }
            if self.handle != 0 {
                let intervals_100ns = (dur.as_nanos() / 100).clamp(1, i64::MAX as u128) as i64;
                let due_time = -intervals_100ns;
                // SAFETY: valid waitable timer handle and aligned stack `i64` due_time pointer.
                let ok = unsafe {
                    SetWaitableTimer(
                        self.handle,
                        &due_time,
                        0,
                        core::ptr::null(),
                        core::ptr::null(),
                        0,
                    )
                };
                if ok != 0 {
                    // SAFETY: valid waitable timer handle.
                    unsafe {
                        WaitForSingleObject(self.handle, INFINITE);
                    }
                    return;
                }
            }
            std::thread::sleep(dur);
        }
    }

    impl Drop for HighResTimer {
        fn drop(&mut self) {
            if self.handle != 0 {
                // SAFETY: closes the private timer handle created in `new()`.
                unsafe {
                    CloseHandle(self.handle);
                }
                self.handle = 0;
            }
        }
    }
}

/// Tracks the timestamp of the previous frame and high-res sleep handle for low-power FPS limiting.
#[derive(Resource)]
pub struct FramePacerState {
    last_frame_end: Instant,
    #[cfg(target_os = "windows")]
    timer: win32_timer::HighResTimer,
}

impl Default for FramePacerState {
    fn default() -> Self {
        Self {
            last_frame_end: Instant::now(),
            #[cfg(target_os = "windows")]
            timer: win32_timer::HighResTimer::new(),
        }
    }
}

impl FramePacerState {
    #[inline]
    fn sleep_duration(&self, dur: Duration) {
        #[cfg(target_os = "windows")]
        {
            self.timer.sleep(dur);
        }
        #[cfg(not(target_os = "windows"))]
        {
            std::thread::sleep(dur);
        }
    }
}

/// Tracks window minimization, occlusion, and focus to engage low-power idle & background caps cleanly.
#[allow(clippy::too_many_arguments)]
pub fn track_window_activity(
    _main_thread: NonSendMarker,
    perf: Res<PerformanceSettings>,
    app_state: Option<Res<State<AppState>>>,
    next_state: Option<Res<NextState<AppState>>>,
    webview_ready: Option<Res<WebViewReadyState>>,
    entry_grace: Option<Res<EntryFocusGrace>>,
    primary_windows: Query<(Entity, &Window), With<PrimaryWindow>>,
    mut occluded_events: MessageReader<WindowOccluded>,
    mut focused_events: MessageReader<WindowFocused>,
    mut resized_events: MessageReader<WindowResized>,
    mut activity: ResMut<WindowActivityState>,
    mut winit_settings: Option<ResMut<WinitSettings>>,
    mut redraw: MessageWriter<RequestRedraw>,
    mut sampler: ResMut<PerfSampler>,
    mut last_winit_poll: Local<Option<Instant>>,
    mut cached_winit_minimized: Local<bool>,
) {
    let mut occluded = activity.occluded;
    let mut had_window_event = false;
    for ev in occluded_events.read() {
        occluded = ev.occluded;
        had_window_event = true;
    }
    if focused_events.read().next().is_some() {
        had_window_event = true;
    }
    if resized_events.read().next().is_some() {
        had_window_event = true;
    }

    let (window_entity, raw_window_focused, zero_size) =
        if let Ok((entity, win)) = primary_windows.single() {
            (
                Some(entity),
                win.focused,
                win.resolution.physical_width() == 0 || win.resolution.physical_height() == 0,
            )
        } else {
            (None, false, false)
        };

    // Only touch WINIT_WINDOWS on OS window events or at most 4 Hz instead of polling every frame.
    let should_poll_minimized = had_window_event
        || last_winit_poll.is_none_or(|t| t.elapsed() >= Duration::from_millis(250));
    if should_poll_minimized {
        *last_winit_poll = Some(Instant::now());
        *cached_winit_minimized = window_entity
            .and_then(|e| {
                WINIT_WINDOWS.with_borrow(|ww| ww.get_window(e).and_then(|w| w.is_minimized()))
            })
            .unwrap_or(false);
    }
    let minimized = zero_size || *cached_winit_minimized;

    let in_training = app_state
        .as_ref()
        .is_some_and(|s| *s.get() == AppState::Training);
    let pending_transition = next_state
        .as_deref()
        .is_some_and(|n| !matches!(n, NextState::Unchanged));

    let training_handoff = in_training
        && entry_grace
            .as_deref()
            .is_some_and(EntryFocusGrace::is_active);
    let window_focused = raw_window_focused || training_handoff;
    let unminimized = activity.minimized && !minimized;

    if activity.window_focused != window_focused {
        activity.window_focused = window_focused;
    }
    // Clear stale occlusion if our own app/WebView2 is actively focused and no external window is foreground.
    if occluded
        && (window_focused || activity.webview_focused || activity.webview_focus_grace_active())
        && !crate::app::is_external_window_foreground()
    {
        occluded = false;
    }
    if activity.occluded != occluded {
        activity.occluded = occluded;
    }
    if activity.minimized != minimized {
        activity.minimized = minimized;
    }

    let backgrounded = activity.is_backgrounded();
    let returned_from_background = activity.was_backgrounded && !backgrounded;
    if returned_from_background {
        sampler.reset_fps_window(400);
        sampler.clear_published();
    }
    if activity.was_backgrounded != backgrounded {
        activity.was_backgrounded = backgrounded;
    }

    if pending_transition || had_window_event || returned_from_background || unminimized {
        redraw.write(RequestRedraw);
        if !backgrounded {
            activity.boost_transitions(Duration::from_millis(240));
        }
    }

    if let Some(ref mut ws) = winit_settings {
        let menu_ready = webview_ready.as_ref().is_some_and(|r| r.0);
        let fast_transition = pending_transition
            || activity.reveal_pending
            || training_handoff
            || activity.transition_boost_active();

        // Keep foreground menus in `UpdateMode::Continuous` (paced by `AutoVsync`):
        // `UpdateMode::ReactiveLowPower` skips `run_app_update()` on `WakeUp` whenever
        // `ran_update_since_last_redraw` is still true (child WebView2 covers the parent HWND,
        // so Windows suppresses parent `WM_PAINT` until Alt-Tab / focus change).
        let desired_mode = if in_training || !menu_ready || fast_transition || !backgrounded {
            UpdateMode::Continuous
        } else if perf.background_fps_cap {
            UpdateMode::reactive_low_power(BACKGROUND_FPS_DURATION)
        } else {
            UpdateMode::Continuous
        };
        if ws.as_ref().focused_mode != desired_mode {
            ws.focused_mode = desired_mode;
        }
        if ws.as_ref().unfocused_mode != desired_mode {
            ws.unfocused_mode = desired_mode;
        }
    }
}

/// Applies VSync present mode across primary windows cleanly without redundant `Changed<Window>` marks.
pub fn apply_vsync(vsync: bool, windows: &mut Query<&mut Window, With<PrimaryWindow>>) {
    let present_mode = if vsync {
        PresentMode::AutoVsync
    } else {
        PresentMode::AutoNoVsync
    };
    for mut window in windows.iter_mut() {
        if window.present_mode != present_mode {
            window.present_mode = present_mode;
        }
    }
}

/// Applies the configured VSync present mode consistently across menus and `Training`
/// so DX12 swapchains do not toggle `ALLOW_TEARING` at runtime via `ResizeBuffers`.
pub fn apply_vsync_for_state(
    vsync: bool,
    _in_training: bool,
    windows: &mut Query<&mut Window, With<PrimaryWindow>>,
) {
    apply_vsync(vsync, windows);
}

fn pace_frame_budget(
    config: &FrameLimitConfig,
    perf: &PerformanceSettings,
    activity: &WindowActivityState,
    in_training: bool,
    pending_transition: bool,
    ipc_wake_pending: bool,
    pacer: &mut FramePacerState,
) {
    let backgrounded = activity.is_backgrounded();
    let _ = (pending_transition, ipc_wake_pending);
    // Menus already run on `PresentMode::AutoVsync`, so let VSync pace foreground menus
    // without blocking the Win32/WebView2 main thread in `HighResTimer::sleep`.
    let fg_cap = if in_training {
        config.cap
    } else {
        FpsCap::Unlimited
    };

    if let Some(target_duration) =
        effective_target_frame_duration(fg_cap, perf.background_fps_cap, backgrounded)
    {
        let elapsed = pacer.last_frame_end.elapsed();
        if elapsed < target_duration {
            let remaining = target_duration - elapsed;
            if backgrounded || !in_training {
                // Background/menu throttling never needs busy-wait precision; let the CPU sleep fully.
                pacer.sleep_duration(remaining);
            } else {
                const SPIN_MARGIN: Duration = Duration::from_micros(80);
                if remaining > SPIN_MARGIN {
                    pacer.sleep_duration(remaining - SPIN_MARGIN);
                }
                while pacer.last_frame_end.elapsed() < target_duration {
                    std::hint::spin_loop();
                }
            }
        }
    }
    pacer.last_frame_end = Instant::now();
}

/// Sleeps for the remainder of the target frame budget after `renderer_extract` sends the frame
/// to the render thread and BEFORE `winit` pumps fresh `WM_INPUT` for the next frame.
pub fn install_post_extract_frame_pacer(extract_app: &mut SubApp) {
    let mut default_extract = extract_app.take_extract();
    extract_app.set_extract(move |main_world, sub_world| {
        if let Some(extract_fn) = default_extract.as_mut() {
            extract_fn(main_world, sub_world);
        }
        main_world.resource_scope(|world, mut pacer: Mut<FramePacerState>| {
            let Some(config) = world.get_resource::<FrameLimitConfig>() else {
                return;
            };
            let Some(perf) = world.get_resource::<PerformanceSettings>() else {
                return;
            };
            let Some(activity) = world.get_resource::<WindowActivityState>() else {
                return;
            };
            let in_training = world
                .get_resource::<State<AppState>>()
                .is_some_and(|s| *s.get() == AppState::Training);
            let pending_transition = world
                .get_resource::<NextState<AppState>>()
                .is_some_and(|n| !matches!(n, NextState::Unchanged));
            let ipc_wake_pending = world
                .get_resource::<IpcWakeupFlag>()
                .is_some_and(|f| f.0.load(Ordering::Acquire));
            pace_frame_budget(
                config,
                perf,
                activity,
                in_training,
                pending_transition,
                ipc_wake_pending,
                &mut pacer,
            );
        });
    });
}

/// Fallback frame pacer for headless schedules without `RenderExtractApp`.
pub fn enforce_fps_limit(
    config: Res<FrameLimitConfig>,
    perf: Res<PerformanceSettings>,
    activity: Res<WindowActivityState>,
    ipc_wake: Option<Res<IpcWakeupFlag>>,
    app_state: Option<Res<State<AppState>>>,
    next_state: Option<Res<NextState<AppState>>>,
    mut pacer: ResMut<FramePacerState>,
) {
    let in_training = app_state
        .as_ref()
        .is_some_and(|s| *s.get() == AppState::Training);
    let pending_transition = next_state
        .as_deref()
        .is_some_and(|n| !matches!(n, NextState::Unchanged));
    let ipc_wake_pending = ipc_wake
        .as_ref()
        .is_some_and(|f| f.0.load(Ordering::Acquire));
    pace_frame_budget(
        &config,
        &perf,
        &activity,
        in_training,
        pending_transition,
        ipc_wake_pending,
        &mut pacer,
    );
}
