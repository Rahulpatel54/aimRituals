//! Embedded WebView2 host lifecycle, window/DPI bounds sync, and JSON state pushes.

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant};

use bevy::app::AppExit;
use bevy::ecs::message::Messages;
use bevy::ecs::system::NonSendMarker;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowFocused};
use bevy::winit::{EventLoopProxy, EventLoopProxyWrapper, WINIT_WINDOWS, WinitUserEvent};
use wry::dpi::{PhysicalPosition, PhysicalSize};
use wry::raw_window_handle::{HasWindowHandle, RawWindowHandle};
#[cfg(target_os = "windows")]
use wry::{MemoryUsageLevel, Theme, WebViewBuilderExtWindows, WebViewExtWindows};
use wry::{Rect, WebContext, WebView, WebViewBuilder};

#[cfg(target_os = "windows")]
fn obsidian_bg_brush() -> isize {
    static BRUSH: OnceLock<isize> = OnceLock::new();
    *BRUSH.get_or_init(|| {
        const OBSIDIAN_BGR: u32 = 0x0012_080B;
        #[link(name = "gdi32")]
        unsafe extern "system" {
            fn CreateSolidBrush(color: u32) -> isize;
        }
        // SAFETY: creates a process-static solid `#0B0812` GDI brush shared by child HWND classes.
        unsafe { CreateSolidBrush(OBSIDIAN_BGR) }
    })
}

#[cfg(target_os = "windows")]
fn paint_dark_window_classes(parent_hwnd: isize) {
    const GCLP_HBRBACKGROUND: i32 = -10;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcessId() -> u32;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn EnumChildWindows(
            hwnd_parent: isize,
            lp_enum_func: unsafe extern "system" fn(isize, isize) -> i32,
            l_param: isize,
        ) -> i32;
        fn GetWindowThreadProcessId(hwnd: isize, lpdw_process_id: *mut u32) -> u32;
        fn SetClassLongPtrW(hwnd: isize, n_index: i32, dw_new_long: isize) -> isize;
    }

    unsafe extern "system" fn enum_child(hwnd: isize, packed_ctx: isize) -> i32 {
        let brush = obsidian_bg_brush();
        if brush == 0 {
            return 0;
        }
        let current_pid = packed_ctx as u32;
        let mut child_pid = 0u32;
        // SAFETY: valid HWND yielded by EnumChildWindows and stack-allocated u32 pointer.
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut child_pid);
            if child_pid == current_pid {
                SetClassLongPtrW(hwnd, GCLP_HBRBACKGROUND, brush);
            }
        }
        1
    }

    let brush = obsidian_bg_brush();
    if brush == 0 || parent_hwnd == 0 {
        return;
    }
    // SAFETY: `parent_hwnd` is the active Win32 PrimaryWindow handle created on this thread.
    unsafe {
        let current_pid = GetCurrentProcessId();
        SetClassLongPtrW(parent_hwnd, GCLP_HBRBACKGROUND, brush);
        EnumChildWindows(parent_hwnd, enum_child, current_pid as isize);
    }
}

use crate::app::states::AppState;
use crate::calibration::sensitivity::CalibratedSensitivity;
use crate::core::performance::{
    IpcWakeupFlag, LivePerfStats, PerformanceSettings, WindowActivityState,
};
use crate::profiles::manager::ProfileManager;
use crate::profiles::models::UserProfile;
use crate::resolve_log_directory;
use crate::statistics::LatestSessionReport;
use crate::statistics::history::SessionHistory;
use crate::training::routines::{RoutineManager, RoutineRunState};
use crate::training::session::{SessionConfig, SessionData, TrainingMode};

use super::ipc::{
    ConverterState, ExportedProfileDto, IpcCommand, SnapshotCatalogFlags, StatusDto,
    build_ui_snapshot_with_catalogs,
};
use super::settings_apply::SettingsRead;

pub(super) const UI_HTML: &str = concat!(
    include_str!("web/head.html"),
    "\n<style>\n",
    include_str!("web/styles.css"),
    "\n</style>\n</head>\n<body>\n",
    include_str!("web/body.html"),
    "\n<script>\n",
    include_str!("web/app_core.js"),
    "\n",
    include_str!("web/app_render.js"),
    "\n",
    include_str!("web/app_events.js"),
    "\n</script>\n</body>\n</html>\n",
);
/// Tracks an in-flight hidden-to-visible WebView transition so Windows waits until the new dark frame is ready.
pub(super) struct PendingReveal {
    pub(super) reveal_gen: u64,
    pub(super) move_focus: bool,
    pub(super) snapshot_pushed: bool,
    pub(super) wait_until: std::time::Instant,
}

/// Main-thread-only container owning the `wry::WebView` and its `WebContext`.
#[derive(Default)]
pub(super) struct WebViewState {
    pub(super) host: Option<WebViewHost>,
    pub(super) init_attempted: bool,
    pub(super) visible: bool,
    pub(super) pending_reveal: Option<PendingReveal>,
    pub(super) pending_hide_frames: u8,
}

/// Send+Sync initialization flag so `.run_if` never reads `NonSend` on worker threads.
#[derive(Resource, Default)]
pub(super) struct WebViewInitAttempted(pub(super) bool);

#[cfg(target_os = "windows")]
fn set_child_hwnd_visible(hwnd: isize, visible: bool, activate: bool) {
    const SW_HIDE: i32 = 0;
    const SW_SHOWNA: i32 = 8;
    const SW_SHOW: i32 = 5;

    if hwnd == 0 {
        return;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn ShowWindow(hwnd: isize, n_cmd_show: i32) -> i32;
    }
    let cmd = if !visible {
        SW_HIDE
    } else if activate {
        SW_SHOW
    } else {
        SW_SHOWNA
    };
    // SAFETY: `hwnd` is the live WebView2 child HWND created on this thread.
    unsafe {
        ShowWindow(hwnd, cmd);
    }
}

pub(super) struct WebViewHost {
    _context: WebContext,
    pub(super) webview: WebView,
    last_physical_size: (u32, u32),
    controller_visible: bool,
    #[cfg(target_os = "windows")]
    low_memory_mode: bool,
}

/// Send+Sync bridge connecting `wry`'s IPC callback to Bevy ECS state.
#[derive(Resource)]
pub(super) struct UiBridge {
    pub(super) ipc_tx: mpsc::Sender<IpcCommand>,
    pub(super) ipc_rx: Mutex<mpsc::Receiver<IpcCommand>>,
    pub(super) selected_id: Option<String>,
    pub(super) draft: Option<UserProfile>,
    pub(super) converter: ConverterState,
    pub(super) status: Option<StatusDto>,
    pub(super) exported_profile: Option<ExportedProfileDto>,
    pub(super) exported_crosshair: Option<ExportedProfileDto>,
    pub(super) exported_routine: Option<ExportedProfileDto>,
    pub(super) export_seq: u64,
    pub(super) page_ready: bool,
    pub(super) active_reveal_gen: u64,
    pub(super) acked_reveal_gen: u64,
    pub(super) needs_push: bool,
    pub(super) pending_sync_inputs: bool,
    pub(super) last_pushed_screen: Option<AppState>,
    pub(super) history_filter_mode: Option<TrainingMode>,
    pub(super) history_filter_profile: Option<String>,
    pub(super) profiles_from_pause: bool,
    pub(super) setup_from_pause: bool,
    pub(super) settings_from_pause: bool,
    pub(super) routines_tab: bool,
    pub(super) history_return_state: AppState,
    pub(super) sent_games: bool,
    pub(super) sent_modes: bool,
    pub(super) sent_patterns: bool,
    pub(super) sent_settings_catalogs: bool,
    pub(super) sent_gpu_count: Option<usize>,
}

impl UiBridge {
    pub(super) fn new(
        ipc_tx: mpsc::Sender<IpcCommand>,
        ipc_rx: mpsc::Receiver<IpcCommand>,
    ) -> Self {
        Self {
            ipc_tx,
            ipc_rx: Mutex::new(ipc_rx),
            selected_id: None,
            draft: None,
            converter: ConverterState::default(),
            status: None,
            exported_profile: None,
            exported_crosshair: None,
            exported_routine: None,
            export_seq: 0,
            page_ready: false,
            active_reveal_gen: 0,
            acked_reveal_gen: 0,
            needs_push: true,
            pending_sync_inputs: true,
            last_pushed_screen: None,
            history_filter_mode: None,
            history_filter_profile: None,
            profiles_from_pause: false,
            setup_from_pause: false,
            settings_from_pause: false,
            routines_tab: false,
            history_return_state: AppState::MainMenu,
            sent_games: false,
            sent_modes: false,
            sent_patterns: false,
            sent_settings_catalogs: false,
            sent_gpu_count: None,
        }
    }

    pub(super) fn reset_catalog_cache(&mut self) {
        self.sent_games = false;
        self.sent_modes = false;
        self.sent_patterns = false;
        self.sent_settings_catalogs = false;
        self.sent_gpu_count = None;
    }

    pub(super) fn current_opened_from_pause(&self, current: AppState) -> bool {
        match current {
            AppState::Profiles => self.profiles_from_pause,
            AppState::TrainingSetup => self.setup_from_pause,
            AppState::Settings => self.settings_from_pause,
            _ => false,
        }
    }

    pub(super) fn reset_draft_to_active(&mut self, profiles: &ProfileManager) {
        if let Some(active) = profiles.active_profile().cloned() {
            self.selected_id = Some(active.id.clone());
            self.draft = Some(active);
        } else {
            self.selected_id = None;
            self.draft = None;
        }
        self.status = None;
        self.pending_sync_inputs = true;
        self.needs_push = true;
    }
}

fn resolve_webview_data_dir() -> PathBuf {
    resolve_log_directory()
        .parent()
        .map(|base| base.join("webview2"))
        .unwrap_or_else(|| PathBuf::from("webview2"))
}

pub(super) fn app_state_screen_key(state: AppState) -> &'static str {
    match state {
        AppState::MainMenu => "main_menu",
        AppState::Profiles => "profiles",
        AppState::TrainingSetup => "training_setup",
        AppState::History => "history",
        AppState::Settings => "settings",
        AppState::Training => "training",
        AppState::Paused => "paused",
        AppState::Results => "results",
    }
}

fn show_webview2_missing_dialog(detail: &str) {
    const WEBVIEW2_DOWNLOAD_URL: &str = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::ffi::OsStrExt;

        #[link(name = "user32")]
        unsafe extern "system" {
            fn MessageBoxW(hwnd: isize, text: *const u16, caption: *const u16, u_type: u32) -> i32;
        }

        const MB_YESNO: u32 = 0x0000_0004;
        const MB_ICONERROR: u32 = 0x0000_0010;
        const IDYES: i32 = 6;

        let caption: Vec<u16> =
            std::ffi::OsStr::new("AimRituals - Microsoft Edge WebView2 Required")
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
        let message = format!(
            "AimRituals could not initialize Microsoft Edge WebView2 Runtime.\n\nWindows 11 includes it automatically, while older Windows 10 installations may require the free Microsoft Edge WebView2 Evergreen Runtime.\n\nDetails: {detail}\n\nClick YES to open Microsoft's official WebView2 download page, or NO to exit."
        );
        let text: Vec<u16> = std::ffi::OsStr::new(&message)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: null-terminated UTF-16 buffers stay alive for the synchronous MessageBoxW call.
        let choice =
            unsafe { MessageBoxW(0, text.as_ptr(), caption.as_ptr(), MB_YESNO | MB_ICONERROR) };
        if choice == IDYES {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let _ = std::process::Command::new("cmd")
                .args(["/C", "start", "", WEBVIEW2_DOWNLOAD_URL])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        tracing::error!(
            url = WEBVIEW2_DOWNLOAD_URL,
            detail,
            "Embedded WebView runtime unavailable"
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn ensure_webview_created(
    mut web_state: NonSendMut<WebViewState>,
    mut init_attempted: ResMut<WebViewInitAttempted>,
    bridge: Res<UiBridge>,
    ipc_wake: Option<Res<IpcWakeupFlag>>,
    app_state: Res<State<AppState>>,
    event_loop_proxy: Option<Res<EventLoopProxyWrapper>>,
    mut exit: MessageWriter<AppExit>,
    primary_windows: Query<(Entity, &Window), With<PrimaryWindow>>,
) {
    if web_state.host.is_some() || web_state.init_attempted {
        init_attempted.0 = true;
        return;
    }

    let Ok((window_entity, window)) = primary_windows.single() else {
        return;
    };

    let width = window.resolution.physical_width();
    let height = window.resolution.physical_height();
    if width == 0 || height == 0 {
        return;
    }

    web_state.init_attempted = true;
    init_attempted.0 = true;

    let webview_version = match wry::webview_version() {
        Ok(ver) => ver,
        Err(err) => {
            tracing::error!(
                ?err,
                "Microsoft Edge WebView2 Runtime not detected; prompting user and exiting"
            );
            show_webview2_missing_dialog(&err.to_string());
            exit.write(AppExit::error());
            return;
        }
    };

    let data_dir = resolve_webview_data_dir();
    if let Err(err) = std::fs::create_dir_all(&data_dir) {
        tracing::warn!(?err, path = %data_dir.display(), "Failed to prepare WebView2 data directory");
    }

    let mut context = WebContext::new(Some(data_dir));
    let ipc_tx = bridge.ipc_tx.clone();
    let ipc_wake_flag = ipc_wake.map(|f| f.0.clone());
    let wakeup_proxy: Option<EventLoopProxy<WinitUserEvent>> =
        event_loop_proxy.map(|p| (**p).clone());
    let visible = *app_state.get() != AppState::Training;

    let build_result = WINIT_WINDOWS.with_borrow(|winit_windows| {
        let Some(winit_window) = winit_windows.get_window(window_entity) else {
            return Err(anyhow::anyhow!("Primary winit window handle unavailable"));
        };
        #[cfg(target_os = "windows")]
        let parent_hwnd: Option<isize> = winit_window
            .window_handle()
            .ok()
            .and_then(|h| match h.as_raw() {
                RawWindowHandle::Win32(win32) => Some(win32.hwnd.get()),
                _ => None,
            });

        let mut builder = WebViewBuilder::new_with_web_context(&mut context)
            .with_html(UI_HTML)
            .with_transparent(false)
            .with_background_color((11, 8, 18, 255))
            .with_visible(visible)
            .with_bounds(Rect {
                position: PhysicalPosition::new(0, 0).into(),
                size: PhysicalSize::new(width, height).into(),
            })
            .with_hotkeys_zoom(false)
            .with_back_forward_navigation_gestures(false)
            .with_navigation_handler(|url| url == "about:blank" || url.starts_with("data:"))
            .with_ipc_handler(move |request| {
                let body = request.body();
                match serde_json::from_str::<IpcCommand>(body) {
                    Ok(cmd) => {
                        if let Some(flag) = &ipc_wake_flag {
                            flag.store(true, Ordering::Release);
                        }
                        if let Err(err) = ipc_tx.send(cmd) {
                            tracing::warn!(?err, "Failed to forward WebView IPC command");
                        } else {
                            if let Some(proxy) = &wakeup_proxy {
                                let _ = proxy.send_event(WinitUserEvent::WakeUp);
                            }
                            // Force a real parent WM_PAINT so `bevy_winit` resets
                            // `ran_update_since_last_redraw` even when child WebView2 covers it.
                            #[cfg(target_os = "windows")]
                            if let Some(hwnd) = parent_hwnd {
                                #[link(name = "user32")]
                                unsafe extern "system" {
                                    fn InvalidateRect(
                                        hwnd: isize,
                                        lp_rect: *const core::ffi::c_void,
                                        b_erase: i32,
                                    ) -> i32;
                                }
                                // SAFETY: `parent_hwnd` is the live primary window; null rect invalidates without erase.
                                unsafe {
                                    InvalidateRect(hwnd, std::ptr::null(), 0);
                                }
                            }
                        }
                    }
                    Err(err) => {
                        tracing::warn!(?err, payload = %body, "Ignoring malformed WebView IPC payload");
                    }
                }
            });

        #[cfg(target_os = "windows")]
        {
            builder = builder
                .with_theme(Theme::Dark)
                .with_browser_accelerator_keys(false)
                .with_default_context_menus(false);
        }

        let built = builder
            .build_as_child(&**winit_window)
            .map_err(anyhow::Error::from)?;

        #[cfg(target_os = "windows")]
        if let Ok(handle) = winit_window.window_handle()
            && let RawWindowHandle::Win32(win32) = handle.as_raw()
        {
            paint_dark_window_classes(win32.hwnd.get());
        }

        Ok(built)
    });

    match build_result {
        Ok(webview) => {
            tracing::info!(
                webview_version = %webview_version,
                width,
                height,
                "Embedded wry WebView initialized as child of PrimaryWindow"
            );
            web_state.host = Some(WebViewHost {
                _context: context,
                webview,
                last_physical_size: (width, height),
                controller_visible: visible,
                #[cfg(target_os = "windows")]
                low_memory_mode: false,
            });
            web_state.visible = visible;
            web_state.pending_reveal = None;
        }
        Err(err) => {
            tracing::error!(?err, "Failed to build wry WebView");
            show_webview2_missing_dialog(&err.to_string());
            exit.write(AppExit::error());
        }
    }
}

fn sync_host_bounds(host: &mut WebViewHost, window: &Window) {
    let width = window.resolution.physical_width();
    let height = window.resolution.physical_height();
    if width == 0 || height == 0 || host.last_physical_size == (width, height) {
        return;
    }

    let bounds = Rect {
        position: PhysicalPosition::new(0, 0).into(),
        size: PhysicalSize::new(width, height).into(),
    };
    if let Err(err) = host.webview.set_bounds(bounds) {
        tracing::warn!(?err, width, height, "Failed to resize child WebView bounds");
    } else {
        host.last_physical_size = (width, height);
        #[cfg(target_os = "windows")]
        unsafe {
            let _ = host
                .webview
                .controller()
                .NotifyParentWindowPositionChanged();
        }
    }
}

pub(super) fn sync_webview_bounds(
    mut web_state: NonSendMut<WebViewState>,
    primary_windows: Query<&Window, With<PrimaryWindow>>,
) {
    let Some(host) = web_state.host.as_mut() else {
        return;
    };
    let Ok(window) = primary_windows.single() else {
        return;
    };
    sync_host_bounds(host, window);
}

fn apply_webview_hide(host: &mut WebViewHost, perf: &PerformanceSettings) {
    #[cfg(target_os = "windows")]
    {
        if perf.webview_low_memory {
            if host.controller_visible {
                if let Err(err) = host.webview.set_visible(false) {
                    tracing::warn!(?err, "Failed to hide WebView");
                } else {
                    host.controller_visible = false;
                }
            } else {
                set_child_hwnd_visible(host.webview.hwnd().0 as isize, false, false);
            }
            if !host.low_memory_mode {
                if let Err(err) = host.webview.set_memory_usage_level(MemoryUsageLevel::Low) {
                    tracing::debug!(?err, "Failed to set WebView2 low memory level");
                } else {
                    host.low_memory_mode = true;
                }
            }
        } else {
            // Keep WebView2's Chromium compositor warm (`IsVisible = true`) and hide only the Win32 child HWND
            // so DWM removes it cleanly without forcing a 1-2s 4K surface teardown/rebuild on next menu open.
            set_child_hwnd_visible(host.webview.hwnd().0 as isize, false, false);
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = perf;
        if let Err(err) = host.webview.set_visible(false) {
            tracing::warn!(?err, "Failed to hide WebView");
        } else {
            host.controller_visible = false;
        }
    }
}

fn hide_webview_inner(
    web_state: &mut WebViewState,
    focused_messages: &mut Messages<WindowFocused>,
    bridge: &mut UiBridge,
    perf: &PerformanceSettings,
    activity: &mut WindowActivityState,
    primary_window: Option<&Window>,
    defer_hide: bool,
) {
    activity.clear_webview_focus_grace();
    activity.webview_focused = false;
    activity.reveal_pending = false;
    web_state.pending_reveal = None;
    web_state.visible = false;
    web_state.pending_hide_frames = if defer_hide { 1 } else { 0 };
    bridge.active_reveal_gen = bridge.active_reveal_gen.wrapping_add(1);
    bridge.acked_reveal_gen = 0;

    if let Some(host) = web_state.host.as_mut() {
        // Run DOM cleanup while the WebView controller is still active so Chromium does not defer it,
        // then transfer Win32 focus to PrimaryWindow BEFORE SW_HIDE so focus stays on the parent HWND.
        if let Err(err) = host.webview.evaluate_script(
            "window.__aimritualsEnterTraining && window.__aimritualsEnterTraining();",
        ) {
            tracing::debug!(?err, "Failed to run __aimritualsEnterTraining script");
        }
        if let Err(err) = host.webview.focus_parent() {
            tracing::debug!(?err, "focus_parent returned error while hiding WebView");
        }

        if !defer_hide {
            apply_webview_hide(host, perf);
        }
    }

    // Drop any focus-loss events generated synchronously while handing focus out of the child WebView
    // and sync ECS OS focus state accurately without fabricating focus when unconfirmed.
    focused_messages.clear();
    activity.window_focused = primary_window.is_some_and(|w| w.focused);
    bridge.needs_push = false;
}

pub(super) fn flush_pending_training_hide(
    mut web_state: NonSendMut<WebViewState>,
    perf: Res<PerformanceSettings>,
) {
    if web_state.pending_hide_frames == 0 {
        return;
    }
    web_state.pending_hide_frames -= 1;
    if web_state.pending_hide_frames == 0
        && let Some(host) = web_state.host.as_mut()
    {
        apply_webview_hide(host, &perf);
    }
}

pub(super) fn hide_webview_on_enter_training(
    mut web_state: NonSendMut<WebViewState>,
    mut focused_messages: ResMut<Messages<WindowFocused>>,
    mut bridge: ResMut<UiBridge>,
    perf: Res<PerformanceSettings>,
    mut activity: ResMut<WindowActivityState>,
    primary_windows: Query<&Window, With<PrimaryWindow>>,
) {
    bridge.draft = None;
    bridge.status = None;
    bridge.profiles_from_pause = false;
    bridge.setup_from_pause = false;
    bridge.settings_from_pause = false;
    hide_webview_inner(
        &mut web_state,
        &mut focused_messages,
        &mut bridge,
        &perf,
        &mut activity,
        primary_windows.single().ok(),
        true,
    );
}

pub(super) fn hide_webview_on_enter_paused(
    mut web_state: NonSendMut<WebViewState>,
    mut focused_messages: ResMut<Messages<WindowFocused>>,
    mut bridge: ResMut<UiBridge>,
    perf: Res<PerformanceSettings>,
    mut activity: ResMut<WindowActivityState>,
    primary_windows: Query<&Window, With<PrimaryWindow>>,
) {
    if !web_state.visible && web_state.pending_reveal.is_none() {
        return;
    }
    hide_webview_inner(
        &mut web_state,
        &mut focused_messages,
        &mut bridge,
        &perf,
        &mut activity,
        primary_windows.single().ok(),
        false,
    );
}

pub(super) fn show_webview_on_enter_menu(
    mut web_state: NonSendMut<WebViewState>,
    primary_windows: Query<&Window, With<PrimaryWindow>>,
    mut bridge: ResMut<UiBridge>,
    mut activity: ResMut<WindowActivityState>,
) {
    show_webview(
        &mut web_state,
        &mut bridge,
        &mut activity,
        primary_windows.single().ok(),
        false,
    );
    bridge.needs_push = true;
}

pub(super) fn show_webview_on_enter_menu_or_setup(
    mut web_state: NonSendMut<WebViewState>,
    primary_windows: Query<&Window, With<PrimaryWindow>>,
    mut bridge: ResMut<UiBridge>,
    mut activity: ResMut<WindowActivityState>,
) {
    show_webview(
        &mut web_state,
        &mut bridge,
        &mut activity,
        primary_windows.single().ok(),
        true,
    );
    bridge.needs_push = true;
}

pub(super) fn show_webview_on_enter_profiles(
    mut web_state: NonSendMut<WebViewState>,
    primary_windows: Query<&Window, With<PrimaryWindow>>,
    profiles: Res<ProfileManager>,
    mut bridge: ResMut<UiBridge>,
    mut activity: ResMut<WindowActivityState>,
) {
    if bridge.draft.is_none() {
        bridge.reset_draft_to_active(&profiles);
    }
    show_webview(
        &mut web_state,
        &mut bridge,
        &mut activity,
        primary_windows.single().ok(),
        true,
    );
    bridge.needs_push = true;
}

fn show_webview(
    web_state: &mut WebViewState,
    bridge: &mut UiBridge,
    activity: &mut WindowActivityState,
    primary_window: Option<&Window>,
    move_focus: bool,
) {
    web_state.pending_hide_frames = 0;
    let Some(host) = web_state.host.as_mut() else {
        return;
    };
    let mut was_low_mem = false;
    #[cfg(target_os = "windows")]
    if host.low_memory_mode {
        was_low_mem = true;
        if let Err(err) = host
            .webview
            .set_memory_usage_level(MemoryUsageLevel::Normal)
        {
            tracing::debug!(?err, "Failed to restore WebView2 normal memory level");
        } else {
            host.low_memory_mode = false;
        }
    }
    if let Some(window) = primary_window {
        sync_host_bounds(host, window);
    }
    let app_foreground = !crate::app::is_external_window_foreground();
    let can_focus = move_focus && app_foreground;
    if app_foreground {
        activity.begin_webview_focus_grace(Duration::from_millis(450));
    }
    if web_state.visible {
        web_state.pending_reveal = None;
        activity.reveal_pending = false;
        if can_focus && let Err(err) = host.webview.focus() {
            tracing::debug!(?err, "Failed to focus WebView");
        }
        return;
    }

    bridge.active_reveal_gen = bridge.active_reveal_gen.wrapping_add(1).max(1);
    bridge.acked_reveal_gen = 0;
    activity.reveal_pending = true;
    let fallback_ms = if was_low_mem {
        110
    } else if host.controller_visible {
        18
    } else {
        42
    };
    web_state.pending_reveal = Some(PendingReveal {
        reveal_gen: bridge.active_reveal_gen,
        move_focus: can_focus,
        snapshot_pushed: false,
        wait_until: Instant::now() + Duration::from_millis(fallback_ms),
    });
}

pub(super) fn flush_pending_webview_reveal(
    mut web_state: NonSendMut<WebViewState>,
    bridge: Res<UiBridge>,
    mut activity: ResMut<WindowActivityState>,
) {
    let Some(pending) = web_state.pending_reveal.as_ref() else {
        if activity.reveal_pending {
            activity.reveal_pending = false;
        }
        return;
    };
    let timed_out = Instant::now() >= pending.wait_until;
    let gen_ready = bridge.acked_reveal_gen == pending.reveal_gen;
    if !(pending.snapshot_pushed && gen_ready) && !timed_out {
        return;
    }
    let Some(pending) = web_state.pending_reveal.take() else {
        return;
    };
    activity.reveal_pending = false;
    let mut revealed = false;
    let allow_focus = pending.move_focus && !crate::app::is_external_window_foreground();
    {
        let Some(host) = web_state.host.as_mut() else {
            return;
        };
        #[cfg(target_os = "windows")]
        {
            if host.controller_visible {
                set_child_hwnd_visible(host.webview.hwnd().0 as isize, true, allow_focus);
                revealed = true;
            } else if let Err(err) = host.webview.set_visible(true) {
                tracing::warn!(?err, "Failed to reveal WebView");
            } else {
                host.controller_visible = true;
                revealed = true;
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            if let Err(err) = host.webview.set_visible(true) {
                tracing::warn!(?err, "Failed to reveal WebView");
            } else {
                host.controller_visible = true;
                revealed = true;
            }
        }
        if allow_focus {
            activity.begin_webview_focus_grace(Duration::from_millis(450));
            if let Err(err) = host.webview.focus() {
                tracing::debug!(?err, "Failed to focus WebView");
            }
        }
        #[cfg(target_os = "windows")]
        if revealed {
            // SAFETY: controller belongs to the live child WebView2 on the main Win32 thread.
            unsafe {
                let _ = host
                    .webview
                    .controller()
                    .NotifyParentWindowPositionChanged();
            }
        }
    }
    if revealed {
        web_state.visible = true;
    }
}

pub(super) fn eval_json_hook<T: serde::Serialize>(
    webview: &WebView,
    hook_prefix: &str,
    value: &T,
    json_bytes: &mut Vec<u8>,
    script_buf: &mut String,
    label: &str,
) -> bool {
    json_bytes.clear();
    if let Err(err) = serde_json::to_writer(&mut *json_bytes, value) {
        tracing::error!(?err, "Failed to serialize {label}");
        return false;
    }
    let Ok(json) = std::str::from_utf8(json_bytes) else {
        tracing::error!("Non-UTF8 JSON generated for {label}");
        return false;
    };

    script_buf.clear();
    script_buf.push_str(hook_prefix);
    if json.contains('\u{2028}') || json.contains('\u{2029}') {
        for ch in json.chars() {
            match ch {
                '\u{2028}' => script_buf.push_str("\\u2028"),
                '\u{2029}' => script_buf.push_str("\\u2029"),
                _ => script_buf.push(ch),
            }
        }
    } else {
        script_buf.push_str(json);
    }
    script_buf.push_str(");");
    if let Err(err) = webview.evaluate_script(script_buf) {
        tracing::warn!(?err, "Failed to evaluate {label} script in WebView");
        return false;
    }
    true
}

#[allow(clippy::too_many_arguments)]
pub(super) fn push_state_to_webview(
    mut web_state: NonSendMut<WebViewState>,
    app_state: Res<State<AppState>>,
    profiles: Res<ProfileManager>,
    calibrated: Res<CalibratedSensitivity>,
    training_cfg: Res<SessionConfig>,
    routines: Res<RoutineManager>,
    routine_run: Res<RoutineRunState>,
    session_data: Res<SessionData>,
    latest_report: Res<LatestSessionReport>,
    history: Res<SessionHistory>,
    perf_stats: Res<LivePerfStats>,
    settings: SettingsRead,
    mut bridge: ResMut<UiBridge>,
    mut json_bytes: Local<Vec<u8>>,
    mut script_buf: Local<String>,
) {
    let Some(host) = &web_state.host else {
        return;
    };
    if !bridge.page_ready {
        return;
    }

    let current = *app_state.get();
    if matches!(current, AppState::Training | AppState::Paused) {
        bridge.last_pushed_screen = Some(current);
        bridge.needs_push = false;
        return;
    }

    let screen_dirty = bridge.needs_push || bridge.last_pushed_screen != Some(current);
    let dirty = if screen_dirty {
        true
    } else {
        match current {
            AppState::Paused => {
                session_data.is_changed()
                    || profiles.is_changed()
                    || routine_run.is_changed()
                    || settings.runtime.is_changed()
            }
            AppState::MainMenu => {
                profiles.is_changed()
                    || calibrated.is_changed()
                    || training_cfg.is_changed()
                    || routines.is_changed()
                    || settings.frame.is_changed()
                    || settings.perf.is_changed()
                    || settings.runtime.is_changed()
                    || settings.storage.is_changed()
            }
            AppState::Profiles => {
                profiles.is_changed()
                    || calibrated.is_changed()
                    || settings.crosshair.is_changed()
                    || settings.crosshair_profiles.is_changed()
                    || settings.arena.is_changed()
                    || settings.frame.is_changed()
                    || settings.perf.is_changed()
                    || settings.runtime.is_changed()
                    || settings.storage.is_changed()
            }
            AppState::TrainingSetup => {
                profiles.is_changed()
                    || calibrated.is_changed()
                    || training_cfg.is_changed()
                    || routines.is_changed()
                    || settings.frame.is_changed()
                    || settings.perf.is_changed()
                    || settings.runtime.is_changed()
            }
            AppState::History => {
                profiles.is_changed() || history.is_changed() || settings.runtime.is_changed()
            }
            AppState::Results => {
                profiles.is_changed()
                    || routine_run.is_changed()
                    || latest_report.is_changed()
                    || settings.runtime.is_changed()
            }
            AppState::Settings => {
                profiles.is_changed()
                    || training_cfg.is_changed()
                    || settings.audio.is_changed()
                    || settings.crosshair.is_changed()
                    || settings.crosshair_profiles.is_changed()
                    || settings.viewmodel.is_changed()
                    || settings.frame.is_changed()
                    || settings.runtime.is_changed()
                    || settings.perf.is_changed()
                    || settings.arena.is_changed()
                    || settings.storage.is_changed()
            }
            AppState::Training => false,
        }
    };
    if !dirty {
        return;
    }

    if current == AppState::Profiles && bridge.draft.is_none() {
        bridge.reset_draft_to_active(&profiles);
    }

    let screen_key = app_state_screen_key(current);
    let gpu_len = if matches!(current, AppState::Settings | AppState::Profiles) {
        Some(settings.detected_gpus.snapshot().len())
    } else {
        None
    };
    let send_gpu_options = gpu_len.is_some_and(|n| bridge.sent_gpu_count != Some(n));
    let catalogs = SnapshotCatalogFlags {
        games: current == AppState::Profiles && !bridge.sent_games,
        modes: matches!(current, AppState::TrainingSetup | AppState::History) && !bridge.sent_modes,
        patterns: current == AppState::TrainingSetup && !bridge.sent_patterns,
        settings_lists: matches!(current, AppState::Settings | AppState::Profiles)
            && !bridge.sent_settings_catalogs,
        gpu_options: send_gpu_options,
    };

    let mut snapshot = build_ui_snapshot_with_catalogs(
        screen_key,
        bridge.current_opened_from_pause(current),
        &profiles,
        &settings.crosshair_profiles,
        &calibrated,
        bridge.selected_id.as_deref(),
        bridge.draft.as_ref(),
        &bridge.converter,
        bridge.status.as_ref(),
        bridge.exported_profile.as_ref(),
        bridge.exported_crosshair.as_ref(),
        bridge.exported_routine.as_ref(),
        bridge.pending_sync_inputs,
        &training_cfg,
        &routines,
        &routine_run,
        bridge.routines_tab,
        &session_data,
        &latest_report,
        &history,
        bridge.history_filter_mode,
        bridge.history_filter_profile.as_deref(),
        &perf_stats,
        &settings.audio,
        &settings.crosshair,
        &settings.viewmodel,
        &settings.frame,
        &settings.runtime,
        &settings.perf,
        &settings.detected_gpus,
        &settings.storage,
        &settings.arena,
        catalogs,
    );
    snapshot.reveal_gen = web_state
        .pending_reveal
        .as_ref()
        .map_or(0, |pending| pending.reveal_gen);

    if catalogs.games {
        bridge.sent_games = true;
    }
    if catalogs.modes {
        bridge.sent_modes = true;
    }
    if catalogs.patterns {
        bridge.sent_patterns = true;
    }
    if catalogs.settings_lists {
        bridge.sent_settings_catalogs = true;
    }
    if catalogs.gpu_options
        && let Some(n) = gpu_len
    {
        bridge.sent_gpu_count = Some(n);
    }

    let pushed = eval_json_hook(
        &host.webview,
        "window.__aimritualsUpdate && window.__aimritualsUpdate(",
        &snapshot,
        &mut json_bytes,
        &mut script_buf,
        "UI snapshot",
    );
    if pushed {
        if let Some(pending) = web_state.pending_reveal.as_mut() {
            pending.snapshot_pushed = true;
        }
        bridge.exported_profile = None;
        bridge.exported_crosshair = None;
        bridge.exported_routine = None;
        bridge.last_pushed_screen = Some(current);
        bridge.needs_push = false;
        bridge.pending_sync_inputs = false;
    }
}

pub(super) fn cleanup_webview_on_exit(
    mut exit_events: MessageReader<AppExit>,
    mut web_state: NonSendMut<WebViewState>,
    _main_thread: NonSendMarker,
) {
    if !exit_events.is_empty() {
        exit_events.clear();
        if web_state.host.take().is_some() {
            tracing::debug!("Dropped embedded wry WebView before window teardown");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::UI_HTML;

    #[test]
    fn ui_html_concat_preserves_document_structure() {
        assert!(UI_HTML.starts_with("<!DOCTYPE html>"));
        assert!(UI_HTML.contains("<style>"));
        assert!(UI_HTML.contains("</style>\n</head>\n<body>"));
        assert!(UI_HTML.contains("<script>"));
        assert!(UI_HTML.contains("window.__aimritualsUpdate"));
        assert!(UI_HTML.ends_with("</script>\n</body>\n</html>\n"));
    }
}
