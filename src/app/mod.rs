pub mod states;

use bevy::math::DVec2;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow, RequestRedraw, WindowFocused};

use crate::audio::{UiSfxEvent, UiSfxKind};
use crate::input::mouse::CursorCaptureState;
use crate::training::session::{SessionData, SessionStatus, tick_session_timer};
use states::{AppState, TrainingEntrySet};

/// Brief handoff grace window after entering `Training` so async child-WebView
/// focus changes on Windows do not spuriously bounce the player back to `Paused`.
#[derive(Resource, Debug, Default)]
pub struct EntryFocusGrace {
    remaining_secs: f32,
    parent_confirmed: bool,
    needs_cursor_relock: bool,
}

impl EntryFocusGrace {
    #[inline]
    pub fn is_active(&self) -> bool {
        self.remaining_secs > 0.0
    }
}

#[cfg(target_os = "windows")]
pub fn is_external_window_foreground() -> bool {
    const GA_ROOTOWNER: u32 = 3;
    const GW_OWNER: u32 = 4;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetForegroundWindow() -> isize;
        fn GetWindowThreadProcessId(hwnd: isize, lpdw_process_id: *mut u32) -> u32;
        fn GetAncestor(hwnd: isize, ga_flags: u32) -> isize;
        fn GetWindow(hwnd: isize, u_cmd: u32) -> isize;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcessId() -> u32;
        fn OpenProcess(dw_desired_access: u32, b_inherit_handle: i32, dw_process_id: u32) -> isize;
        fn CloseHandle(h_object: isize) -> i32;
        fn QueryFullProcessImageNameW(
            h_process: isize,
            dw_flags: u32,
            lp_exe_name: *mut u16,
            lpdw_size: *mut u32,
        ) -> i32;
    }
    // SAFETY: read-only OS foreground window, owner, and process image queries.
    unsafe {
        let fg = GetForegroundWindow();
        if fg == 0 {
            return false;
        }
        let current_pid = GetCurrentProcessId();
        let mut fg_pid = 0u32;
        GetWindowThreadProcessId(fg, &mut fg_pid);
        if fg_pid == current_pid {
            return false;
        }
        for related in [GetAncestor(fg, GA_ROOTOWNER), GetWindow(fg, GW_OWNER)] {
            if related != 0 {
                let mut related_pid = 0u32;
                GetWindowThreadProcessId(related, &mut related_pid);
                if related_pid == current_pid {
                    return false;
                }
            }
        }
        if fg_pid != 0 {
            let proc_handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, fg_pid);
            if proc_handle != 0 {
                let mut buf = [0u16; 260];
                let mut len = buf.len() as u32;
                let ok = QueryFullProcessImageNameW(proc_handle, 0, buf.as_mut_ptr(), &mut len);
                CloseHandle(proc_handle);
                if ok != 0 && len > 0 {
                    let exe = String::from_utf16_lossy(&buf[..len as usize]);
                    let lower = exe.to_ascii_lowercase();
                    if lower.ends_with("\\msedgewebview2.exe") {
                        return false;
                    }
                }
            }
        }
        true
    }
}

#[cfg(not(target_os = "windows"))]
pub fn is_external_window_foreground() -> bool {
    true
}

/// Centers the OS pointer inside `window` and activates `CursorGrabMode::Locked`.
pub fn lock_and_center_cursor(
    window: &mut Window,
    cursor: &mut CursorOptions,
    capture: &mut CursorCaptureState,
) {
    let phys_w = window.resolution.physical_width();
    let phys_h = window.resolution.physical_height();
    if phys_w > 0 && phys_h > 0 {
        window.set_physical_cursor_position(Some(DVec2::new(
            f64::from(phys_w) * 0.5,
            f64::from(phys_h) * 0.5,
        )));
    }
    cursor.grab_mode = CursorGrabMode::Locked;
    cursor.visible = false;
    capture.captured = true;
    capture.skip_next_delta = true;
}

/// Plugin managing top-level [`AppState`] transitions and cursor lock policy.
pub struct AppStatePlugin;

impl Plugin for AppStatePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<AppState>()
            .init_resource::<EntryFocusGrace>()
            .configure_sets(
                OnEnter(AppState::Training),
                (
                    TrainingEntrySet::HideOverlay,
                    TrainingEntrySet::LockCursor,
                    TrainingEntrySet::ResetSession,
                )
                    .chain(),
            )
            .add_systems(
                OnEnter(AppState::Training),
                lock_cursor_for_training.in_set(TrainingEntrySet::LockCursor),
            )
            .add_systems(OnExit(AppState::Training), unlock_cursor_for_ui)
            .add_systems(
                Update,
                (
                    handle_training_pause_key
                        .before(tick_session_timer)
                        .run_if(in_state(AppState::Training)),
                    handle_paused_resume_key.run_if(in_state(AppState::Paused)),
                    pause_on_focus_loss
                        .before(tick_session_timer)
                        .run_if(in_state(AppState::Training)),
                    (relock_cursor_on_focus_regain, ensure_training_cursor_locked)
                        .run_if(in_state(AppState::Training)),
                ),
            );
    }
}

fn lock_cursor_for_training(
    mut windows: Query<(&mut Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut capture: ResMut<CursorCaptureState>,
    mut grace: ResMut<EntryFocusGrace>,
) {
    let mut parent_focused = true;
    for (mut window, mut cursor) in &mut windows {
        if window.focused {
            lock_and_center_cursor(&mut window, &mut cursor, &mut capture);
        } else {
            // Defer `CursorGrabMode::Locked` until Win32 parent focus arrives so winit
            // does not cache a skipped `ClipCursor` into `CachedCursorOptions`.
            let phys_w = window.resolution.physical_width();
            let phys_h = window.resolution.physical_height();
            if phys_w > 0 && phys_h > 0 {
                window.set_physical_cursor_position(Some(DVec2::new(
                    f64::from(phys_w) * 0.5,
                    f64::from(phys_h) * 0.5,
                )));
            }
            cursor.grab_mode = CursorGrabMode::None;
            cursor.visible = false;
            capture.captured = true;
            capture.skip_next_delta = true;
            parent_focused = false;
        }
    }
    grace.remaining_secs = if parent_focused { 0.25 } else { 0.65 };
    grace.parent_confirmed = parent_focused;
    grace.needs_cursor_relock = !parent_focused;
    tracing::debug!(
        parent_focused,
        "Entered Training state; cursor centered & lock armed"
    );
}

fn ensure_training_cursor_locked(
    mut windows: Query<(&mut Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut capture: ResMut<CursorCaptureState>,
    mut grace: ResMut<EntryFocusGrace>,
) {
    if !grace.needs_cursor_relock {
        return;
    }
    for (mut window, mut cursor) in &mut windows {
        if window.focused {
            lock_and_center_cursor(&mut window, &mut cursor, &mut capture);
            grace.needs_cursor_relock = false;
            grace.parent_confirmed = true;
            grace.remaining_secs = 0.0;
        }
    }
}

fn relock_cursor_on_focus_regain(
    mut focus_events: MessageReader<WindowFocused>,
    mut windows: Query<(&mut Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut capture: ResMut<CursorCaptureState>,
    mut grace: ResMut<EntryFocusGrace>,
) {
    if focus_events.read().any(|ev| ev.focused) {
        for (mut window, mut cursor) in &mut windows {
            lock_and_center_cursor(&mut window, &mut cursor, &mut capture);
        }
        grace.parent_confirmed = true;
        grace.needs_cursor_relock = false;
    }
}

fn unlock_cursor_for_ui(
    mut windows: Query<&mut CursorOptions, With<PrimaryWindow>>,
    mut capture: ResMut<CursorCaptureState>,
    mut grace: ResMut<EntryFocusGrace>,
) {
    for mut cursor in &mut windows {
        cursor.grab_mode = CursorGrabMode::None;
        cursor.visible = true;
    }
    capture.captured = false;
    capture.skip_next_delta = false;
    grace.remaining_secs = 0.0;
    grace.parent_confirmed = false;
    grace.needs_cursor_relock = false;
    tracing::debug!("Exited Training state; cursor unlocked");
}

fn handle_training_pause_key(
    keys: Res<ButtonInput<KeyCode>>,
    session: Res<SessionData>,
    mut next_state: ResMut<NextState<AppState>>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    if session.status == SessionStatus::Finished {
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
        next_state.set(AppState::Paused);
        redraw.write(RequestRedraw);
    }
}

fn handle_paused_resume_key(
    keys: Res<ButtonInput<KeyCode>>,
    primary_windows: Query<&Window, With<PrimaryWindow>>,
    mut next_state: ResMut<NextState<AppState>>,
    mut redraw: MessageWriter<RequestRedraw>,
    mut ui_sfx: MessageWriter<UiSfxEvent>,
) {
    // Only act if the parent window itself holds OS focus (WebView handles Escape via IPC when focused).
    if primary_windows.single().is_ok_and(|w| w.focused) && keys.just_pressed(KeyCode::Escape) {
        ui_sfx.write(UiSfxEvent(UiSfxKind::Launch));
        next_state.set(AppState::Training);
        redraw.write(RequestRedraw);
    }
}

fn pause_on_focus_loss(
    time: Res<Time>,
    session: Res<SessionData>,
    primary_windows: Query<&Window, With<PrimaryWindow>>,
    mut grace: ResMut<EntryFocusGrace>,
    mut focus_events: MessageReader<WindowFocused>,
    mut next_state: ResMut<NextState<AppState>>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    if session.status == SessionStatus::Finished {
        focus_events.clear();
        return;
    }

    let parent_currently_focused = primary_windows.single().is_ok_and(|w| w.focused);
    if parent_currently_focused && !grace.parent_confirmed {
        grace.parent_confirmed = true;
    }

    if grace.remaining_secs > 0.0 {
        // Cap per-tick decay so a single state-transition frame hitch cannot expire the whole grace window.
        grace.remaining_secs = (grace.remaining_secs - time.delta_secs().min(0.05)).max(0.0);
        focus_events.clear();
        return;
    }

    if !grace.parent_confirmed && parent_currently_focused {
        focus_events.clear();
        return;
    }

    for event in focus_events.read() {
        if !event.focused && !parent_currently_focused && is_external_window_foreground() {
            next_state.set(AppState::Paused);
            redraw.write(RequestRedraw);
            tracing::debug!("Window lost focus to external app during training; pausing");
            break;
        }
    }
}
