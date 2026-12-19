pub mod app;
pub mod audio;
pub mod calibration;
pub mod camera;
pub mod core;
pub mod input;
pub mod profiles;
pub mod settings;
pub mod statistics;
pub mod targets;
pub mod training;
pub mod ui;
pub mod world;

use std::fs;
use std::io::Write;
use std::num::NonZero;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use anyhow::Result;
use bevy::app::{TaskPoolOptions, TaskPoolPlugin};
use bevy::log::LogPlugin;
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::settings::{RenderCreation, WgpuSettings};
use bevy::window::{CursorOptions, PresentMode};
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

use app::states::AppState;
use app::{AppStatePlugin, lock_and_center_cursor};
use audio::GameAudioPlugin;
use calibration::CalibrationPlugin;
use camera::CameraPlugin;
use core::CorePerformancePlugin;
use core::performance::{
    WindowActivityState, detected_logical_cores, effective_worker_threads, sanitize_gpu_preference,
    to_wgpu_power_and_name,
};
use input::InputPlugin;
use input::mouse::CursorCaptureState;
use profiles::ProfilesPlugin;
use settings::crosshairs::CrosshairProfileManager;
use settings::{
    AppRuntimeSettings, LoadedSettingsBundle, SettingsPlugin, StartupAppliedPerf,
    StartupLoadedSettings, WindowSyncState, load_settings_from_dir, resolve_settings_directory,
};
use statistics::StatisticsPlugin;
use targets::TargetPlugin;
use training::TrainingPlugin;
use training::routines::RoutineManager;
use ui::UiPlugin;
use world::WorldPlugin;

/// Application name used for window titles and OS data directories.
pub const APP_NAME: &str = "AimRituals";

/// Legacy data folder name preserved across the AimForge -> AimRituals upgrade.
pub const LEGACY_APP_NAME: &str = "AimForge";

/// Creator credit displayed in the application About panel.
pub const CREATOR_CREDIT: &str = "aaluMotaBhaalu";

/// Single swappable developer support URL (placeholder Ko-fi URL).
pub const SUPPORT_KOFI_URL: &str = "https://ko-fi.com/aimrituals";

/// Resolves `%APPDATA%/AimRituals` (or `./AimRituals` fallback) once cleanly across modules.
pub fn resolve_app_data_dir() -> PathBuf {
    let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join(APP_NAME)
}

/// Moves legacy user data from `legacy_dir` to `new_dir` once if only the legacy directory exists.
pub(crate) fn migrate_legacy_dir_if_needed(legacy_dir: &Path, new_dir: &Path) {
    if new_dir == legacy_dir || new_dir.exists() || !legacy_dir.is_dir() {
        return;
    }
    let _ = fs::rename(legacy_dir, new_dir);
}

/// Migrates `%APPDATA%/AimForge` to `%APPDATA%/AimRituals` once on first upgraded launch.
pub fn migrate_legacy_app_data_if_needed() {
    let Some(base) = dirs::data_dir() else {
        return;
    };
    migrate_legacy_dir_if_needed(&base.join(LEGACY_APP_NAME), &base.join(APP_NAME));
}

/// Resolves the log directory under `%APPDATA%/AimRituals/logs` (or `./logs` fallback).
pub fn resolve_log_directory() -> PathBuf {
    resolve_app_data_dir().join("logs")
}

const LAST_CRASH_MARKER: &str = "last_crash.txt";

/// Crash summary loaded once at startup if the previous launch ended in a panic.
#[derive(Resource, Debug, Default, Clone)]
pub struct CrashRecoveryNotice(pub Option<String>);

fn write_crash_report_to_dir(
    log_dir: &Path,
    payload: &str,
    location: Option<&str>,
    thread_name: &str,
    backtrace: &str,
) -> std::io::Result<(PathBuf, String)> {
    fs::create_dir_all(log_dir)?;
    let unix_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let filename = format!("crash-{unix_secs}.log");
    let crash_path = log_dir.join(&filename);
    let version = env!("CARGO_PKG_VERSION");
    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;
    let loc_label = location.unwrap_or("unknown");

    let body = format!(
        "AimRituals Crash Report\nVersion: {version}\nOS/Arch: {os}/{arch}\nTimestamp (UTC unix): {unix_secs}\nThread: {thread_name}\nLocation: {loc_label}\nMessage: {payload}\n\nBacktrace:\n{backtrace}\n"
    );
    fs::write(&crash_path, body)?;

    let summary_first_line = payload.lines().next().unwrap_or("unexpected panic").trim();
    let short_msg: String = summary_first_line.chars().take(120).collect();
    let notice = format!("Previous run crashed ({filename}): {short_msg}");
    let _ = fs::write(log_dir.join(LAST_CRASH_MARKER), notice.as_bytes());
    Ok((crash_path, notice))
}

/// Reads and clears any pending crash notice from a prior terminated launch.
pub fn take_last_crash_notice() -> Option<String> {
    let marker = resolve_log_directory().join(LAST_CRASH_MARKER);
    let raw = fs::read_to_string(&marker).ok()?;
    let _ = fs::remove_file(&marker);
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// Installs a panic hook that writes crash diagnostics + backtraces to `%APPDATA%/AimRituals/logs/`.
pub fn install_panic_hook() {
    let log_dir = resolve_log_directory();
    let _ = fs::create_dir_all(&log_dir);
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            *s
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.as_str()
        } else {
            "non-string panic payload"
        };
        let loc_buf;
        let location = match info.location() {
            Some(loc) => {
                loc_buf = format!("{}:{}:{}", loc.file(), loc.line(), loc.column());
                Some(loc_buf.as_str())
            }
            None => None,
        };
        let thread = std::thread::current();
        let thread_name = thread.name().unwrap_or("unnamed");
        let bt = std::backtrace::Backtrace::force_capture();
        let bt_str = format!("{bt}");

        match write_crash_report_to_dir(&log_dir, payload, location, thread_name, &bt_str) {
            Ok((path, _)) => {
                tracing::error!(path = %path.display(), location = ?location, thread = thread_name, "Application panic captured");
            }
            Err(err) => {
                tracing::error!(?err, "Failed to write crash report file");
            }
        }
        prev(info);
    }));
}

/// Replaces characters unsafe for filenames with `_`, returning `fallback` when empty.
pub(crate) fn sanitize_filename_slug(raw: &str, fallback: &str) -> String {
    let clean: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if clean.is_empty() {
        fallback.to_string()
    } else {
        clean
    }
}

/// Converts arbitrary display text or IDs into lowercase kebab-case identifiers.
pub(crate) fn slugify_id(raw: &str, fallback: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in raw.chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_alphanumeric() {
            out.push(lower);
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_matches('-');
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

/// Writes `bytes` to `tmp_path` and atomically replaces `final_path` without deleting first.
pub(crate) fn atomic_write_bytes(
    final_path: &Path,
    tmp_path: &Path,
    bytes: &[u8],
) -> std::io::Result<()> {
    if let Some(parent) = final_path.parent() {
        fs::create_dir_all(parent)?;
    }
    {
        let mut file = fs::File::create(tmp_path)?;
        file.write_all(bytes)?;
    }
    if let Err(err) = fs::rename(tmp_path, final_path) {
        // Retry once briefly for Windows AV/indexer transient sharing violations before aborting.
        if err.kind() == std::io::ErrorKind::PermissionDenied {
            std::thread::sleep(std::time::Duration::from_millis(2));
            if fs::rename(tmp_path, final_path).is_ok() {
                return Ok(());
            }
        }
        let _ = fs::remove_file(tmp_path);
        return Err(err);
    }
    Ok(())
}

type IoTaskFn = Box<dyn FnOnce() -> std::result::Result<(), String> + Send>;

enum IoWorkerMsg {
    Task { key: String, job: IoTaskFn },
    Flush(Sender<()>),
    Shutdown,
}

struct BackgroundIoInner {
    tx: std::sync::OnceLock<Option<Sender<IoWorkerMsg>>>,
    join: Mutex<Option<JoinHandle<()>>>,
    errors: Arc<Mutex<std::collections::HashMap<String, String>>>,
    has_error: Arc<std::sync::atomic::AtomicBool>,
}

impl Drop for BackgroundIoInner {
    fn drop(&mut self) {
        if let Some(Some(tx)) = self.tx.get() {
            let _ = tx.send(IoWorkerMsg::Shutdown);
        }
        if let Ok(mut guard) = self.join.lock()
            && let Some(handle) = guard.take()
        {
            let _ = handle.join();
        }
    }
}

/// Shared lazy-started FIFO background worker offloading file serialization & atomic disk I/O off the main thread.
#[derive(Resource, Clone)]
pub struct BackgroundIoWorker {
    inner: Arc<BackgroundIoInner>,
}

impl std::fmt::Debug for BackgroundIoWorker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BackgroundIoWorker").finish_non_exhaustive()
    }
}

impl Default for BackgroundIoWorker {
    fn default() -> Self {
        Self::new()
    }
}

impl BackgroundIoWorker {
    /// Creates an idle worker that spawns `"aimrituals-persist"` on the first queued task.
    pub fn new() -> Self {
        Self {
            inner: Arc::new(BackgroundIoInner {
                tx: std::sync::OnceLock::new(),
                join: Mutex::new(None),
                errors: Arc::new(Mutex::new(std::collections::HashMap::new())),
                has_error: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            }),
        }
    }

    fn ensure_started(&self) -> Option<&Sender<IoWorkerMsg>> {
        self.inner
            .tx
            .get_or_init(|| {
                let (tx, rx): (Sender<IoWorkerMsg>, Receiver<IoWorkerMsg>) = mpsc::channel();
                let errors = Arc::clone(&self.inner.errors);
                let has_error = Arc::clone(&self.inner.has_error);
                let handle = std::thread::Builder::new()
                    .name("aimrituals-persist".to_string())
                    .spawn(move || {
                        while let Ok(msg) = rx.recv() {
                            match msg {
                                IoWorkerMsg::Task { key, job } => match job() {
                                    Ok(()) => {
                                        if has_error.load(std::sync::atomic::Ordering::Acquire)
                                            && let Ok(mut guard) = errors.lock()
                                        {
                                            guard.remove(&key);
                                            has_error.store(
                                                !guard.is_empty(),
                                                std::sync::atomic::Ordering::Release,
                                            );
                                        }
                                    }
                                    Err(msg) => {
                                        tracing::error!("{msg}");
                                        if let Ok(mut guard) = errors.lock() {
                                            guard.insert(key, msg);
                                            has_error
                                                .store(true, std::sync::atomic::Ordering::Release);
                                        }
                                    }
                                },
                                IoWorkerMsg::Flush(ack) => {
                                    let _ = ack.send(());
                                }
                                IoWorkerMsg::Shutdown => break,
                            }
                        }
                    })
                    .ok()?;
                if let Ok(mut join_guard) = self.inner.join.lock() {
                    *join_guard = Some(handle);
                }
                Some(tx)
            })
            .as_ref()
    }

    fn record_error(&self, key: String, msg: String) {
        if let Ok(mut guard) = self.inner.errors.lock() {
            guard.insert(key, msg);
            self.inner
                .has_error
                .store(true, std::sync::atomic::Ordering::Release);
        }
    }

    /// Enqueues a write/delete task under `"default"` in FIFO order on the background worker.
    pub fn enqueue<F>(&self, task: F)
    where
        F: FnOnce() -> std::result::Result<(), String> + Send + 'static,
    {
        self.enqueue_keyed("default", task);
    }

    /// Enqueues a keyed write/delete task so successes/failures track per resource key without clobbering.
    pub fn enqueue_keyed<F>(&self, key: impl Into<String>, task: F)
    where
        F: FnOnce() -> std::result::Result<(), String> + Send + 'static,
    {
        let key = key.into();
        let boxed: IoTaskFn = Box::new(task);
        if let Some(tx) = self.ensure_started() {
            match tx.send(IoWorkerMsg::Task { key, job: boxed }) {
                Ok(()) => return,
                Err(mpsc::SendError(IoWorkerMsg::Task { key, job: fallback })) => {
                    if let Err(err) = fallback() {
                        tracing::error!("{err}");
                        self.record_error(key, err);
                    }
                    return;
                }
                Err(_) => return,
            }
        }
        tracing::warn!("Background I/O worker unavailable; write skipped");
    }

    /// Blocks until every previously queued task has finished writing to disk.
    pub fn flush(&self) {
        if let Some(Some(tx)) = self.inner.tx.get() {
            let (ack_tx, ack_rx) = mpsc::channel();
            if tx.send(IoWorkerMsg::Flush(ack_tx)).is_ok() {
                let _ = ack_rx.recv();
            }
        }
    }

    /// Returns `true` without blocking if any keyed background I/O error is active.
    pub fn has_errors(&self) -> bool {
        self.inner
            .has_error
            .load(std::sync::atomic::Ordering::Acquire)
    }

    /// Returns the latest non-fatal background write error without blocking.
    pub fn poll_error(&self) -> Option<String> {
        if !self.has_errors() {
            return None;
        }
        self.inner
            .errors
            .try_lock()
            .ok()
            .and_then(|g| g.iter().min_by_key(|(k, _)| *k).map(|(_, v)| v.clone()))
    }

    /// Consumes and clears the recorded error for `key` if present.
    pub fn take_keyed_error(&self, key: &str) -> Option<String> {
        if !self.has_errors() {
            return None;
        }
        let mut guard = self.inner.errors.try_lock().ok()?;
        let removed = guard.remove(key);
        self.inner
            .has_error
            .store(!guard.is_empty(), std::sync::atomic::Ordering::Release);
        removed
    }
}

/// Keeps both background logging writer threads flushed cleanly until process exit.
pub struct LoggingGuard {
    _file: WorkerGuard,
    _stderr: WorkerGuard,
}

/// Initializes `tracing` with non-blocking stderr output and daily rolling log files (max 7 kept).
///
/// The returned [`LoggingGuard`] must be kept alive for the duration of `main`
/// so buffered log records are flushed before exit.
pub fn init_logging() -> Result<LoggingGuard> {
    migrate_legacy_app_data_if_needed();
    let log_dir = resolve_log_directory();
    std::fs::create_dir_all(&log_dir).map_err(|e| {
        anyhow::anyhow!(
            "failed to create log directory at {}: {e}",
            log_dir.display()
        )
    })?;

    let file_appender = tracing_appender::rolling::RollingFileAppender::builder()
        .rotation(tracing_appender::rolling::Rotation::DAILY)
        .filename_prefix("aimrituals.log")
        .max_log_files(7)
        .build(&log_dir)
        .map_err(|e| anyhow::anyhow!("failed to initialize rolling log appender: {e}"))?;
    let (non_blocking_file, file_guard) = tracing_appender::non_blocking(file_appender);
    let (non_blocking_stderr, stderr_guard) = tracing_appender::non_blocking(std::io::stderr());

    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,wgpu_core=warn,wgpu_hal=warn,naga=warn"));

    let stderr_layer = tracing_subscriber::fmt::layer()
        .with_target(true)
        .with_writer(non_blocking_stderr);

    let file_layer = tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .with_target(true)
        .with_writer(non_blocking_file);

    tracing_subscriber::registry()
        .with(filter)
        .with(stderr_layer)
        .with(file_layer)
        .try_init()
        .map_err(|e| anyhow::anyhow!("failed to initialize global tracing subscriber: {e}"))?;

    tracing::info!(log_dir = %log_dir.display(), "Logging initialized");
    Ok(LoggingGuard {
        _file: file_guard,
        _stderr: stderr_guard,
    })
}

/// Constructs the full AimRituals Bevy application.
pub fn build_app() -> App {
    let startup_bundle: LoadedSettingsBundle =
        load_settings_from_dir(&resolve_settings_directory());
    let startup_perf = &startup_bundle.app.performance;
    let logical_cores = detected_logical_cores();
    let applied_worker_threads = effective_worker_threads(
        startup_perf.multithreading_enabled,
        startup_perf.worker_threads,
        logical_cores,
    );
    let task_pool_options =
        if !startup_perf.multithreading_enabled || startup_perf.worker_threads > 0 {
            TaskPoolOptions::with_num_threads(applied_worker_threads)
        } else {
            TaskPoolOptions::default()
        };
    let applied_max_frame_latency = startup_perf.max_frame_latency.clamp(1, 3);
    let frame_latency = NonZero::new(u32::from(applied_max_frame_latency));
    let initial_present_mode = if startup_bundle.graphics.vsync {
        PresentMode::AutoVsync
    } else {
        PresentMode::AutoNoVsync
    };
    let applied_gpu_preference = sanitize_gpu_preference(&startup_perf.gpu_preference);
    let (power_preference, adapter_name) = to_wgpu_power_and_name(&applied_gpu_preference);

    let backends = bevy::render::settings::Backends::from_env().unwrap_or_else(|| {
        if cfg!(target_os = "windows") {
            bevy::render::settings::Backends::DX12
        } else {
            bevy::render::settings::Backends::all()
        }
    });

    let mut app = App::new();

    app.init_resource::<BackgroundIoWorker>()
        .insert_resource(StartupLoadedSettings(Some(startup_bundle)))
        .insert_resource(CrosshairProfileManager::load_default())
        .insert_resource(RoutineManager::load_default())
        .insert_resource(CrashRecoveryNotice(take_last_crash_notice()))
        .insert_resource(StartupAppliedPerf {
            worker_threads: applied_worker_threads,
            max_frame_latency: applied_max_frame_latency,
            gpu_preference: applied_gpu_preference,
        })
        .add_plugins(
            DefaultPlugins
                .set(TaskPoolPlugin { task_pool_options })
                .set(RenderPlugin {
                    render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
                        backends: Some(backends),
                        power_preference,
                        adapter_name,
                        ..default()
                    })),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: APP_NAME.to_string(),
                        resolution: (1280, 720).into(),
                        resizable: true,
                        present_mode: initial_present_mode,
                        desired_maximum_frame_latency: frame_latency,
                        ..default()
                    }),
                    ..default()
                })
                .disable::<LogPlugin>(),
        )
        .add_plugins((
            AppStatePlugin,
            WorldPlugin,
            ProfilesPlugin,
            CalibrationPlugin,
            InputPlugin,
            CameraPlugin,
            TargetPlugin,
            TrainingPlugin,
            StatisticsPlugin,
            GameAudioPlugin,
            CorePerformancePlugin,
            UiPlugin,
            SettingsPlugin,
        ))
        .add_systems(Update, toggle_fullscreen);

    app
}

/// Toggles borderless fullscreen when `F11` or `Alt+Enter` is pressed.
#[allow(clippy::too_many_arguments)]
fn toggle_fullscreen(
    keys: Res<ButtonInput<KeyCode>>,
    app_state: Option<Res<State<AppState>>>,
    mut windows: Query<
        (&mut Window, Option<&mut CursorOptions>),
        With<bevy::window::PrimaryWindow>,
    >,
    capture: Option<ResMut<CursorCaptureState>>,
    mut runtime: Option<ResMut<AppRuntimeSettings>>,
    mut win_sync: Option<ResMut<WindowSyncState>>,
    mut activity: Option<ResMut<WindowActivityState>>,
    mut redraw: MessageWriter<bevy::window::RequestRedraw>,
) {
    let triggered = keys.just_pressed(KeyCode::F11)
        || (keys.just_pressed(KeyCode::Enter)
            && (keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight)));

    if !triggered {
        return;
    }

    let Ok((mut window, cursor_opt)) = windows.single_mut() else {
        return;
    };
    if crate::settings::toggle_primary_window_fullscreen(
        &mut window,
        runtime.as_deref_mut(),
        win_sync.as_deref_mut(),
        activity.as_deref_mut(),
        &mut redraw,
    )
    .is_some()
        && app_state.is_some_and(|s| *s.get() == AppState::Training)
        && let (Some(mut cursor), Some(mut cap)) = (cursor_opt, capture)
    {
        lock_and_center_cursor(&mut window, &mut cursor, &mut cap);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_directory_ends_with_aimrituals_logs() {
        let dir = resolve_log_directory();
        let components: Vec<_> = dir
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        assert!(components.len() >= 2);
        assert_eq!(components[components.len() - 2], APP_NAME);
        assert_eq!(components[components.len() - 1], "logs");
    }

    #[test]
    fn crash_report_writer_creates_log_and_recovery_marker() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("aimrituals_crash_{nanos}"));
        let (path, notice) = write_crash_report_to_dir(
            &dir,
            "simulated rendering panic",
            Some("src/main.rs:9:5"),
            "main",
            "frame 0",
        )
        .expect("crash report writes cleanly");

        assert!(path.exists());
        assert!(notice.contains("crash-"));
        assert!(notice.contains("simulated rendering panic"));

        let body = fs::read_to_string(&path).expect("crash log readable");
        assert!(body.contains("AimRituals Crash Report"));
        assert!(body.contains("src/main.rs:9:5"));
        assert!(body.contains("frame 0"));

        let marker = dir.join(LAST_CRASH_MARKER);
        assert_eq!(fs::read_to_string(&marker).unwrap().trim(), notice);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn slug_helpers_sanitize_filenames_and_ids_uniformly() {
        assert_eq!(
            sanitize_filename_slug("pro/file:1", "fallback"),
            "pro_file_1"
        );
        assert_eq!(sanitize_filename_slug("", "fallback"), "fallback");
        assert_eq!(slugify_id("My Cool Profile!", "default"), "my-cool-profile");
        assert_eq!(slugify_id("---", "default"), "default");
    }

    #[test]
    fn legacy_dir_migration_moves_only_when_destination_is_absent() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!("aimrituals_mig_{nanos}"));
        let old_dir = root.join("AimForge");
        let new_dir = root.join("AimRituals");
        fs::create_dir_all(&old_dir).unwrap();
        fs::write(old_dir.join("marker.txt"), "user-data").unwrap();

        migrate_legacy_dir_if_needed(&old_dir, &new_dir);
        assert!(!old_dir.exists());
        assert_eq!(
            fs::read_to_string(new_dir.join("marker.txt")).unwrap(),
            "user-data"
        );

        // If a legacy dir appears later while new_dir already exists, new_dir is never overwritten.
        fs::create_dir_all(&old_dir).unwrap();
        fs::write(old_dir.join("marker.txt"), "stale").unwrap();
        migrate_legacy_dir_if_needed(&old_dir, &new_dir);
        assert_eq!(
            fs::read_to_string(new_dir.join("marker.txt")).unwrap(),
            "user-data"
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn background_io_worker_executes_tasks_in_fifo_order_and_flushes() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("aimrituals_bg_io_{nanos}"));
        let final_path = dir.join("ordered.txt");
        let tmp_path = dir.join("ordered.txt.tmp");

        let worker = BackgroundIoWorker::new();
        {
            let fp = final_path.clone();
            let tp = tmp_path.clone();
            worker
                .enqueue(move || atomic_write_bytes(&fp, &tp, b"first").map_err(|e| e.to_string()));
        }
        {
            let fp = final_path.clone();
            let tp = tmp_path.clone();
            worker.enqueue(move || {
                atomic_write_bytes(&fp, &tp, b"second").map_err(|e| e.to_string())
            });
        }
        worker.flush();
        assert_eq!(fs::read_to_string(&final_path).unwrap(), "second");
        assert!(worker.poll_error().is_none());

        worker.enqueue(|| Err("simulated write error".to_string()));
        worker.flush();
        assert_eq!(
            worker.poll_error().as_deref(),
            Some("simulated write error")
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn background_io_worker_preserves_keyed_errors_until_that_key_succeeds() {
        let worker = BackgroundIoWorker::new();
        worker.enqueue_keyed("app_toml", || Err("disk full on app.toml".to_string()));
        worker.enqueue_keyed("crosshair:dot", || Ok(()));
        worker.flush();

        // Succeeding on an unrelated key must NEVER clobber the prior failure.
        assert!(worker.has_errors());
        assert_eq!(
            worker.poll_error().as_deref(),
            Some("disk full on app.toml")
        );

        // Retrying the failed key and succeeding clears its keyed error cleanly.
        worker.enqueue_keyed("app_toml", || Ok(()));
        worker.flush();
        assert!(!worker.has_errors());
        assert!(worker.poll_error().is_none());
    }
}
