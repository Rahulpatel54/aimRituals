use std::collections::HashSet;
use std::fmt::Write;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use bevy::prelude::*;
use bevy::render::renderer::{RenderAdapterInfo, RenderInstance};
use bevy::render::settings::Backends;
use serde::Serialize;
use sysinfo::Pid;
#[cfg(not(target_os = "windows"))]
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

use crate::app::states::AppState;

use super::pacer::WindowActivityState;
use super::presets::{FpsDetailFields, FpsDisplayMode, FrameLimitConfig, PerformanceSettings};

/// Metadata for a physical GPU adapter detected on startup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DetectedGpuAdapter {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub label: String,
}

/// Lock-free registry of physical GPUs enumerated asynchronously during renderer startup.
#[derive(Resource, Clone, Default)]
pub struct DetectedGpuAdapters {
    pub shared: Arc<OnceLock<Arc<[DetectedGpuAdapter]>>>,
}

impl DetectedGpuAdapters {
    pub fn snapshot(&self) -> Arc<[DetectedGpuAdapter]> {
        self.shared.get().cloned().unwrap_or_else(|| Arc::from([]))
    }
}

/// One-shot `RenderStartup` system scheduling non-blocking GPU adapter enumeration.
pub fn discover_gpu_adapters_once(
    instance: Res<RenderInstance>,
    adapters: Res<DetectedGpuAdapters>,
) {
    if adapters.shared.get().is_some() {
        return;
    }
    let wgpu_instance = (**instance).clone();
    let target = Arc::clone(&adapters.shared);
    bevy::tasks::IoTaskPool::get()
        .spawn(async move {
            let enumerated = wgpu_instance.enumerate_adapters(Backends::PRIMARY).await;
            let mut found: Vec<DetectedGpuAdapter> = Vec::new();
            let mut seen: HashSet<String> = HashSet::new();

            for adapter in enumerated {
                let info = adapter.get_info();
                let clean_name = info.name.trim();
                if clean_name.is_empty() {
                    continue;
                }
                let key = clean_name.to_ascii_lowercase();
                if !seen.insert(key) {
                    continue;
                }
                let kind_dbg = format!("{:?}", info.device_type);
                let (kind, tag) = match kind_dbg.as_str() {
                    "IntegratedGpu" => ("integrated", "Integrated GPU"),
                    "DiscreteGpu" => ("discrete", "Dedicated GPU"),
                    "VirtualGpu" => ("virtual", "Virtual GPU"),
                    "Cpu" => continue,
                    _ => ("other", "GPU"),
                };
                found.push(DetectedGpuAdapter {
                    id: format!("adapter:{clean_name}"),
                    name: clean_name.to_string(),
                    kind: kind.to_string(),
                    label: format!("{clean_name} ({tag})"),
                });
            }

            found.sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.name.cmp(&b.name)));
            let _ = target.set(Arc::from(found));
        })
        .detach();
}

/// Fixed ring-buffer length for the 60-second FPS diagnostics history graph (1 sample/sec).
pub const FPS_HISTORY_LEN: usize = 60;

/// Live runtime diagnostics sampled across the entire AimRituals process tree
/// (including any child processes such as WebView2 renderers).
#[derive(Resource, Debug, Clone)]
pub struct LivePerfStats {
    pub display_mode: FpsDisplayMode,
    pub detail_fields: FpsDetailFields,
    pub fps: f64,
    pub min_fps: f64,
    pub max_fps: f64,
    pub avg_fps: f64,
    pub frame_ms: f64,
    pub input_latency_ms: f64,
    pub cpu_percent: f32,
    pub ram_mb: f64,
    pub process_count: usize,
    pub gpu_label: String,
    pub fps_history: [u16; FPS_HISTORY_LEN],
    pub fps_history_len: usize,
    pub fps_history_cursor: usize,
}

impl Default for LivePerfStats {
    fn default() -> Self {
        Self {
            display_mode: FpsDisplayMode::default(),
            detail_fields: FpsDetailFields::default(),
            fps: 0.0,
            min_fps: 0.0,
            max_fps: 0.0,
            avg_fps: 0.0,
            frame_ms: 0.0,
            input_latency_ms: 0.0,
            cpu_percent: 0.0,
            ram_mb: 0.0,
            process_count: 0,
            gpu_label: String::new(),
            fps_history: [0; FPS_HISTORY_LEN],
            fps_history_len: 0,
            fps_history_cursor: 0,
        }
    }
}

impl LivePerfStats {
    /// Pushes one FPS sample into the fixed 60-second ring buffer (zero heap allocations).
    pub fn push_fps_history(&mut self, fps_val: u16) {
        self.fps_history[self.fps_history_cursor] = fps_val;
        self.fps_history_cursor = (self.fps_history_cursor + 1) % FPS_HISTORY_LEN;
        if self.fps_history_len < FPS_HISTORY_LEN {
            self.fps_history_len += 1;
        }
    }

    /// Returns recorded FPS history ordered oldest-to-newest for WebView graphing.
    pub fn ordered_fps_history(&self) -> Vec<u16> {
        let mut out = Vec::with_capacity(self.fps_history_len);
        if self.fps_history_len < FPS_HISTORY_LEN {
            out.extend_from_slice(&self.fps_history[..self.fps_history_len]);
        } else {
            out.extend_from_slice(&self.fps_history[self.fps_history_cursor..]);
            out.extend_from_slice(&self.fps_history[..self.fps_history_cursor]);
        }
        out
    }

    /// Formats plain-text Minecraft-style F3 stats directly into `out` without extra heap allocations.
    pub fn format_overlay_into(&self, out: &mut String) -> bool {
        out.clear();
        match self.display_mode {
            FpsDisplayMode::Off => false,
            FpsDisplayMode::LiveOnly => {
                let _ = write!(out, "FPS: {:.0}", self.fps);
                true
            }
            FpsDisplayMode::Detailed => {
                if self.detail_fields.show_min_max_avg {
                    let _ = write!(
                        out,
                        "AimRituals {} | FPS: {:.0} (min {:.0} / avg {:.0} / max {:.0})",
                        env!("CARGO_PKG_VERSION"),
                        self.fps,
                        self.min_fps,
                        self.avg_fps,
                        self.max_fps,
                    );
                } else {
                    let _ = write!(
                        out,
                        "AimRituals {} | FPS: {:.0}",
                        env!("CARGO_PKG_VERSION"),
                        self.fps,
                    );
                }

                let mut wrote_mid = false;
                let push_sep = |buf: &mut String, wrote: &mut bool| {
                    buf.push_str(if *wrote { " | " } else { "\n" });
                    *wrote = true;
                };

                if self.detail_fields.show_frame_ms {
                    push_sep(out, &mut wrote_mid);
                    let _ = write!(out, "Frame: {:.2} ms", self.frame_ms);
                }
                if self.detail_fields.show_input_ms {
                    push_sep(out, &mut wrote_mid);
                    let _ = write!(out, "Input: {:.1} ms", self.input_latency_ms);
                }
                if self.detail_fields.show_cpu {
                    push_sep(out, &mut wrote_mid);
                    let _ = write!(out, "CPU: {:.1}%", self.cpu_percent);
                }
                if self.detail_fields.show_ram {
                    push_sep(out, &mut wrote_mid);
                    let _ = write!(
                        out,
                        "RAM: {:.1} MB ({} procs)",
                        self.ram_mb, self.process_count
                    );
                }

                if self.detail_fields.show_gpu {
                    let gpu = if self.gpu_label.is_empty() {
                        "Detecting..."
                    } else {
                        &self.gpu_label
                    };
                    let _ = write!(out, "\nGPU: {gpu}");
                }

                true
            }
        }
    }

    /// Formats plain-text Minecraft-style F3 stats according to [`FpsDisplayMode`] and configured field toggles.
    pub fn format_overlay(&self) -> Option<String> {
        let mut buf = String::with_capacity(128);
        self.format_overlay_into(&mut buf).then_some(buf)
    }
}

/// Number of 0.5-second buckets retained for rolling FPS min / avg / max (15 seconds).
const FPS_WINDOW_BUCKETS: usize = 30;
/// Number of 0.5-second telemetry ticks between child-process discovery scans (~15s).
const PROCESS_TREE_RESCAN_TICKS: u8 = 30;

#[derive(Debug, Clone, Copy, Default)]
struct FpsWindowBucket {
    min_fps: f64,
    max_fps: f64,
    frames: u32,
    elapsed_secs: f64,
}

#[derive(Debug, Clone, Copy, Default)]
struct ProcessTreeSnapshot {
    ram_mb: f64,
    cpu_percent: f32,
    process_count: usize,
}

#[derive(Default)]
struct TelemetryWorkerState {
    active: bool,
    shutdown: bool,
    updated: bool,
    snapshot: ProcessTreeSnapshot,
}

struct ProcessTreeWorkerHandle {
    shared: Arc<(Mutex<TelemetryWorkerState>, Condvar)>,
    join: Option<JoinHandle<()>>,
}

impl ProcessTreeWorkerHandle {
    fn spawn(root_pid: Pid, logical_cores: f32) -> Option<Self> {
        let shared = Arc::new((
            Mutex::new(TelemetryWorkerState {
                active: true,
                ..Default::default()
            }),
            Condvar::new(),
        ));
        let worker_shared = Arc::clone(&shared);

        let handle = std::thread::Builder::new()
            .name("aimrituals-telemetry".to_string())
            .spawn(move || {
                process_tree_worker_loop(root_pid, logical_cores, worker_shared);
            })
            .ok()?;

        Some(Self {
            shared,
            join: Some(handle),
        })
    }

    fn set_active(&self, active: bool) {
        let (lock, cvar) = &*self.shared;
        if let Ok(mut guard) = lock.lock()
            && guard.active != active
        {
            guard.active = active;
            cvar.notify_one();
        }
    }

    fn take_latest(&self) -> Option<ProcessTreeSnapshot> {
        let (lock, _) = &*self.shared;
        let Ok(mut guard) = lock.try_lock() else {
            return None;
        };
        if !guard.updated {
            return None;
        }
        guard.updated = false;
        Some(guard.snapshot)
    }
}

impl Drop for ProcessTreeWorkerHandle {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.shared;
        if let Ok(mut guard) = lock.lock() {
            guard.shutdown = true;
            cvar.notify_all();
        }
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

#[cfg(target_os = "windows")]
pub(super) fn discover_process_tree_pids(
    root_pid: Pid,
    tree_set: &mut HashSet<Pid>,
    tree_pids: &mut Vec<Pid>,
    scratch_links: &mut Vec<(u32, u32)>,
) {
    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    const INVALID_HANDLE_VALUE: isize = -1;

    #[repr(C)]
    struct ProcessEntry32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> isize;
        fn Process32FirstW(h_snapshot: isize, lppe: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(h_snapshot: isize, lppe: *mut ProcessEntry32W) -> i32;
        fn CloseHandle(h_object: isize) -> i32;
    }

    scratch_links.clear();
    // SAFETY: CreateToolhelp32Snapshot takes value flags and returns a handle or INVALID_HANDLE_VALUE.
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap != INVALID_HANDLE_VALUE && snap != 0 {
        let mut entry = ProcessEntry32W {
            dw_size: core::mem::size_of::<ProcessEntry32W>() as u32,
            cnt_usage: 0,
            th32_process_id: 0,
            th32_default_heap_id: 0,
            th32_module_id: 0,
            cnt_threads: 0,
            th32_parent_process_id: 0,
            pc_pri_class_base: 0,
            dw_flags: 0,
            sz_exe_file: [0; 260],
        };
        // SAFETY: `entry.dw_size` is initialized to exact struct size before calling Process32FirstW.
        let mut has_more = unsafe { Process32FirstW(snap, &mut entry) } != 0;
        while has_more {
            scratch_links.push((entry.th32_process_id, entry.th32_parent_process_id));
            // SAFETY: valid snapshot handle and initialized `entry`.
            has_more = unsafe { Process32NextW(snap, &mut entry) } != 0;
        }
        // SAFETY: closes the snapshot handle created above.
        unsafe {
            CloseHandle(snap);
        }
    }

    tree_set.clear();
    tree_set.insert(root_pid);
    loop {
        let mut added = false;
        for &(pid_raw, parent_raw) in scratch_links.iter() {
            let parent = Pid::from_u32(parent_raw);
            let pid = Pid::from_u32(pid_raw);
            if tree_set.contains(&parent) && tree_set.insert(pid) {
                added = true;
            }
        }
        if !added {
            break;
        }
    }

    tree_pids.clear();
    tree_pids.extend(tree_set.iter().copied());
    tree_set.clear();
    tree_set.shrink_to(16);
}

#[cfg(not(target_os = "windows"))]
pub(super) fn discover_process_tree_pids(
    root_pid: Pid,
    tree_set: &mut HashSet<Pid>,
    tree_pids: &mut Vec<Pid>,
    _scratch_links: &mut Vec<(u32, u32)>,
) {
    let mut discovery = System::new();
    discovery.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing(),
    );
    tree_set.clear();
    tree_set.insert(root_pid);

    loop {
        let mut added = false;
        for (&pid, proc_info) in discovery.processes() {
            if let Some(parent) = proc_info.parent()
                && tree_set.contains(&parent)
                && tree_set.insert(pid)
            {
                added = true;
            }
        }
        if !added {
            break;
        }
    }

    tree_pids.clear();
    tree_pids.extend(tree_set.iter().copied());
    tree_set.clear();
    tree_set.shrink_to(16);
}

#[cfg(target_os = "windows")]
mod win_telemetry {
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const PROCESS_VM_READ: u32 = 0x0010;
    const STILL_ACTIVE: u32 = 259;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct FileTime {
        dw_low_date_time: u32,
        dw_high_date_time: u32,
    }

    impl FileTime {
        #[inline]
        fn to_u64(self) -> u64 {
            (u64::from(self.dw_high_date_time) << 32) | u64::from(self.dw_low_date_time)
        }
    }

    #[repr(C)]
    #[derive(Default)]
    struct ProcessMemoryCounters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(dw_desired_access: u32, b_inherit_handle: i32, dw_process_id: u32) -> isize;
        fn CloseHandle(h_object: isize) -> i32;
        fn GetExitCodeProcess(h_process: isize, lp_exit_code: *mut u32) -> i32;
        fn GetProcessTimes(
            h_process: isize,
            lp_creation_time: *mut FileTime,
            lp_exit_time: *mut FileTime,
            lp_kernel_time: *mut FileTime,
            lp_user_time: *mut FileTime,
        ) -> i32;
        fn GetSystemTimes(
            lp_idle_time: *mut FileTime,
            lp_kernel_time: *mut FileTime,
            lp_user_time: *mut FileTime,
        ) -> i32;
        fn K32GetProcessMemoryInfo(
            h_process: isize,
            ppsmem_counters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
    }

    struct CachedProcHandle {
        pid: u32,
        handle: isize,
        last_proc_100ns: Option<u64>,
    }

    impl Drop for CachedProcHandle {
        fn drop(&mut self) {
            if self.handle != 0 && self.handle != -1 {
                // SAFETY: `self.handle` is a valid process handle owned exclusively by this struct.
                unsafe {
                    CloseHandle(self.handle);
                }
            }
        }
    }

    pub(super) struct WinProcessTreeSampler {
        cached: Vec<CachedProcHandle>,
        last_sys_total_100ns: Option<u64>,
    }

    impl WinProcessTreeSampler {
        pub(super) fn new() -> Self {
            Self {
                cached: Vec::with_capacity(16),
                last_sys_total_100ns: None,
            }
        }

        pub(super) fn reset_cpu_baseline(&mut self) {
            self.last_sys_total_100ns = None;
            for entry in &mut self.cached {
                entry.last_proc_100ns = None;
            }
        }

        pub(super) fn sync_pids(&mut self, pids: &[sysinfo::Pid]) {
            self.cached
                .retain(|entry| pids.iter().any(|p| p.as_u32() == entry.pid));
            for &pid in pids {
                let raw_pid = pid.as_u32();
                if self.cached.iter().any(|c| c.pid == raw_pid) {
                    continue;
                }
                // SAFETY: `OpenProcess` takes plain integer flags and PID, returning NULL on failure.
                let mut h = unsafe {
                    OpenProcess(
                        PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ,
                        0,
                        raw_pid,
                    )
                };
                if h == 0 || h == -1 {
                    // SAFETY: fallback query-only handle for protected child processes.
                    h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, raw_pid) };
                }
                if h != 0 && h != -1 {
                    self.cached.push(CachedProcHandle {
                        pid: raw_pid,
                        handle: h,
                        last_proc_100ns: None,
                    });
                }
            }
        }

        pub(super) fn sample(&mut self) -> super::ProcessTreeSnapshot {
            let mut idle = FileTime::default();
            let mut sys_k = FileTime::default();
            let mut sys_u = FileTime::default();
            // SAFETY: Pointers refer to stack-allocated `FileTime` structs.
            let sys_ok = unsafe { GetSystemTimes(&mut idle, &mut sys_k, &mut sys_u) } != 0;
            let cur_sys_100ns = sys_k.to_u64().saturating_add(sys_u.to_u64());
            let delta_sys = if sys_ok {
                self.last_sys_total_100ns
                    .map_or(0, |prev| cur_sys_100ns.saturating_sub(prev))
            } else {
                0
            };
            if sys_ok {
                self.last_sys_total_100ns = Some(cur_sys_100ns);
            }

            let mut total_bytes: u64 = 0;
            let mut total_delta_proc_100ns: u64 = 0;
            let mut alive_count: usize = 0;

            self.cached.retain_mut(|proc_entry| {
                let mut exit_code: u32 = 0;
                // SAFETY: valid handle & initialized u32 stack pointer.
                if unsafe { GetExitCodeProcess(proc_entry.handle, &mut exit_code) } != 0
                    && exit_code != STILL_ACTIVE
                {
                    return false;
                }

                let mut pmc = ProcessMemoryCounters {
                    cb: core::mem::size_of::<ProcessMemoryCounters>() as u32,
                    ..Default::default()
                };
                // SAFETY: valid handle and initialized `pmc` with exact `cb`.
                if unsafe { K32GetProcessMemoryInfo(proc_entry.handle, &mut pmc, pmc.cb) } != 0 {
                    total_bytes = total_bytes.saturating_add(pmc.working_set_size as u64);
                }

                let mut create = FileTime::default();
                let mut exit = FileTime::default();
                let mut kernel = FileTime::default();
                let mut user = FileTime::default();
                // SAFETY: valid handle and stack-allocated `FileTime` structs.
                if unsafe {
                    GetProcessTimes(
                        proc_entry.handle,
                        &mut create,
                        &mut exit,
                        &mut kernel,
                        &mut user,
                    )
                } != 0
                {
                    let proc_100ns = kernel.to_u64().saturating_add(user.to_u64());
                    if let Some(prev) = proc_entry.last_proc_100ns
                        && delta_sys > 0
                    {
                        total_delta_proc_100ns =
                            total_delta_proc_100ns.saturating_add(proc_100ns.saturating_sub(prev));
                    }
                    proc_entry.last_proc_100ns = Some(proc_100ns);
                }

                alive_count += 1;
                true
            });

            let cpu_percent = if delta_sys > 0 {
                ((total_delta_proc_100ns as f64 / delta_sys as f64) * 100.0).clamp(0.0, 100.0)
                    as f32
            } else {
                0.0
            };

            super::ProcessTreeSnapshot {
                ram_mb: total_bytes as f64 / (1024.0 * 1024.0),
                cpu_percent,
                process_count: alive_count.max(1),
            }
        }
    }
}

#[cfg(target_os = "windows")]
fn process_tree_worker_loop(
    root_pid: Pid,
    _logical_cores: f32,
    shared: Arc<(Mutex<TelemetryWorkerState>, Condvar)>,
) {
    let mut sampler = win_telemetry::WinProcessTreeSampler::new();
    let mut tree_pids: Vec<Pid> = Vec::with_capacity(16);
    let mut tree_set: HashSet<Pid> = HashSet::with_capacity(16);
    let mut scratch_links: Vec<(u32, u32)> = Vec::with_capacity(256);
    let mut rescan_countdown: u8 = 0;

    loop {
        {
            let (lock, cvar) = &*shared;
            let Ok(mut guard) = lock.lock() else {
                return;
            };
            if !guard.active && !guard.shutdown {
                // Keep warm containers & cached handles alive across tab switches; reset only CPU delta baseline.
                sampler.reset_cpu_baseline();
            }
            while !guard.active && !guard.shutdown {
                let Ok(next) = cvar.wait(guard) else {
                    return;
                };
                guard = next;
            }
            if guard.shutdown {
                return;
            }
        }

        if tree_pids.is_empty() || rescan_countdown == 0 {
            discover_process_tree_pids(root_pid, &mut tree_set, &mut tree_pids, &mut scratch_links);
            sampler.sync_pids(&tree_pids);
            rescan_countdown = PROCESS_TREE_RESCAN_TICKS;
        } else {
            rescan_countdown = rescan_countdown.saturating_sub(1);
        }

        let snapshot = sampler.sample();

        let (lock, cvar) = &*shared;
        let Ok(mut guard) = lock.lock() else {
            return;
        };
        guard.snapshot = snapshot;
        guard.updated = true;

        if guard.shutdown {
            return;
        }
        let Ok((next, _)) = cvar.wait_timeout_while(guard, Duration::from_millis(500), |s| {
            s.active && !s.shutdown
        }) else {
            return;
        };
        if next.shutdown {
            return;
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn process_tree_worker_loop(
    root_pid: Pid,
    logical_cores: f32,
    shared: Arc<(Mutex<TelemetryWorkerState>, Condvar)>,
) {
    let mut system: Option<System> = None;
    let mut tree_pids: Vec<Pid> = Vec::with_capacity(16);
    let mut tree_set: HashSet<Pid> = HashSet::with_capacity(16);
    let mut scratch_links: Vec<(u32, u32)> = Vec::with_capacity(256);
    let mut rescan_countdown: u8 = 0;

    loop {
        {
            let (lock, cvar) = &*shared;
            let Ok(mut guard) = lock.lock() else {
                return;
            };
            while !guard.active && !guard.shutdown {
                let Ok(next) = cvar.wait(guard) else {
                    return;
                };
                guard = next;
            }
            if guard.shutdown {
                return;
            }
        }

        let needs_discovery = tree_pids.is_empty() || rescan_countdown == 0;
        let metrics_kind = ProcessRefreshKind::nothing().with_memory().with_cpu();

        if needs_discovery {
            discover_process_tree_pids(root_pid, &mut tree_set, &mut tree_pids, &mut scratch_links);
            rescan_countdown = PROCESS_TREE_RESCAN_TICKS;
        } else {
            rescan_countdown = rescan_countdown.saturating_sub(1);
        }

        let sys = system.get_or_insert_with(System::new);
        sys.refresh_processes_specifics(ProcessesToUpdate::Some(&tree_pids), true, metrics_kind);

        let mut total_bytes: u64 = 0;
        let mut total_cpu: f32 = 0.0;
        let mut alive_count: usize = 0;
        for &pid in &tree_pids {
            if let Some(proc_info) = sys.process(pid) {
                total_bytes = total_bytes.saturating_add(proc_info.memory());
                total_cpu += proc_info.cpu_usage();
                alive_count += 1;
            }
        }

        let snapshot = ProcessTreeSnapshot {
            ram_mb: total_bytes as f64 / (1024.0 * 1024.0),
            cpu_percent: (total_cpu / logical_cores).clamp(0.0, 100.0),
            process_count: alive_count.max(1),
        };

        let (lock, cvar) = &*shared;
        let Ok(mut guard) = lock.lock() else {
            return;
        };
        guard.snapshot = snapshot;
        guard.updated = true;

        if guard.shutdown {
            return;
        }
        let Ok((next, _)) = cvar.wait_timeout_while(guard, Duration::from_millis(500), |s| {
            s.active && !s.shutdown
        }) else {
            return;
        };
        if next.shutdown {
            return;
        }
    }
}

/// Internal raw-frame FPS sampler and lazy background `sysinfo` worker throttled to 2 Hz (0.5s).
#[derive(Resource)]
pub struct PerfSampler {
    settle_until: Instant,
    last_publish: Instant,
    last_history_sample: Instant,
    has_published: bool,
    root_pid: Pid,
    logical_cores: f32,
    telemetry_active: bool,
    worker: Option<ProcessTreeWorkerHandle>,
    cur_min_fps: f64,
    cur_max_fps: f64,
    cur_frames: u32,
    cur_elapsed_secs: f64,
    buckets: [FpsWindowBucket; FPS_WINDOW_BUCKETS],
    bucket_len: usize,
    bucket_cursor: usize,
}

impl Default for PerfSampler {
    fn default() -> Self {
        let logical_cores = std::thread::available_parallelism()
            .map(|n| n.get() as f32)
            .unwrap_or(1.0);
        let now = Instant::now();

        Self {
            settle_until: now + Duration::from_millis(600),
            last_publish: now,
            last_history_sample: now,
            has_published: false,
            root_pid: Pid::from_u32(std::process::id()),
            logical_cores,
            telemetry_active: false,
            worker: None,
            cur_min_fps: f64::MAX,
            cur_max_fps: 0.0,
            cur_frames: 0,
            cur_elapsed_secs: 0.0,
            buckets: [FpsWindowBucket::default(); FPS_WINDOW_BUCKETS],
            bucket_len: 0,
            bucket_cursor: 0,
        }
    }
}

impl PerfSampler {
    pub(super) fn clear_published(&mut self) {
        self.has_published = false;
    }

    fn set_process_telemetry_active(&mut self, active: bool) {
        if self.telemetry_active == active {
            return;
        }
        self.telemetry_active = active;
        if active {
            if let Some(worker) = &self.worker {
                worker.set_active(true);
            } else {
                self.worker = ProcessTreeWorkerHandle::spawn(self.root_pid, self.logical_cores);
            }
        } else if let Some(worker) = &self.worker {
            worker.set_active(false);
        }
    }

    /// Clears rolling min/avg/max FPS buckets cleanly on state transitions (e.g. entering arena).
    pub fn reset_fps_window(&mut self, settle_ms: u64) {
        let now = Instant::now();
        self.settle_until = now + Duration::from_millis(settle_ms);
        self.cur_min_fps = f64::MAX;
        self.cur_max_fps = 0.0;
        self.cur_frames = 0;
        self.cur_elapsed_secs = 0.0;
        self.bucket_len = 0;
        self.bucket_cursor = 0;
    }

    /// Accumulates raw frame delta in O(1) without allocations or mutating UI resources.
    pub fn record_frame_delta(&mut self, dt_secs: f64) {
        if !dt_secs.is_finite() || dt_secs <= 0.0001 {
            return;
        }
        let clamped_dt = dt_secs.min(10.0);
        let inst_fps = 1.0 / clamped_dt;
        self.cur_min_fps = self.cur_min_fps.min(inst_fps);
        self.cur_max_fps = self.cur_max_fps.max(inst_fps);
        self.cur_frames = self.cur_frames.saturating_add(1);
        self.cur_elapsed_secs += clamped_dt;
    }

    /// Publishes accurate rolling min/avg/max and current 0.5s window FPS to `stats` at 2 Hz.
    pub(super) fn publish_fps_window(&mut self, stats: &mut LivePerfStats, vsync: bool) {
        if self.cur_frames == 0 || self.cur_elapsed_secs <= 0.0 {
            return;
        }

        let live_fps = f64::from(self.cur_frames) / self.cur_elapsed_secs;
        let cur_min = if self.cur_min_fps.is_finite() {
            self.cur_min_fps
        } else {
            live_fps
        };
        let cur_max = self.cur_max_fps.max(live_fps);

        stats.fps = live_fps;
        stats.frame_ms = if live_fps > 0.0 {
            1000.0 / live_fps
        } else {
            0.0
        };
        stats.input_latency_ms = if vsync {
            stats.frame_ms * 1.5
        } else {
            stats.frame_ms * 0.5
        };

        if live_fps > 1.0 && self.last_history_sample.elapsed() >= Duration::from_secs(1) {
            self.last_history_sample = Instant::now();
            stats.push_fps_history(live_fps.round().clamp(0.0, f64::from(u16::MAX)) as u16);
        }

        let settled = Instant::now() >= self.settle_until;
        if settled && live_fps > 1.0 {
            self.buckets[self.bucket_cursor] = FpsWindowBucket {
                min_fps: cur_min,
                max_fps: cur_max,
                frames: self.cur_frames,
                elapsed_secs: self.cur_elapsed_secs,
            };
            self.bucket_cursor = (self.bucket_cursor + 1) % FPS_WINDOW_BUCKETS;
            if self.bucket_len < FPS_WINDOW_BUCKETS {
                self.bucket_len += 1;
            }
        }

        self.cur_min_fps = f64::MAX;
        self.cur_max_fps = 0.0;
        self.cur_frames = 0;
        self.cur_elapsed_secs = 0.0;

        if self.bucket_len > 0 {
            let mut roll_min = f64::MAX;
            let mut roll_max = 0.0_f64;
            let mut total_frames = 0_u64;
            let mut total_elapsed = 0.0_f64;
            for b in &self.buckets[..self.bucket_len] {
                roll_min = roll_min.min(b.min_fps);
                roll_max = roll_max.max(b.max_fps);
                total_frames += u64::from(b.frames);
                total_elapsed += b.elapsed_secs;
            }
            stats.min_fps = roll_min;
            stats.max_fps = roll_max;
            stats.avg_fps = if total_elapsed > 0.0 {
                (total_frames as f64) / total_elapsed
            } else {
                live_fps
            };
        } else {
            stats.min_fps = live_fps;
            stats.max_fps = live_fps;
            stats.avg_fps = live_fps;
        }
    }

    fn take_process_snapshot(&self) -> Option<ProcessTreeSnapshot> {
        self.worker.as_ref().and_then(|w| w.take_latest())
    }
}

/// Samples raw FPS every frame and publishes corner telemetry + async tree CPU/RAM at 2 Hz (0.5s).
#[allow(clippy::too_many_arguments)]
pub fn update_live_perf_stats(
    time: Res<Time>,
    config: Res<FrameLimitConfig>,
    perf: Res<PerformanceSettings>,
    activity: Res<WindowActivityState>,
    app_state: Option<Res<State<AppState>>>,
    adapter_info: Option<Res<RenderAdapterInfo>>,
    mut sampler: ResMut<PerfSampler>,
    mut stats: ResMut<LivePerfStats>,
) {
    let in_settings = app_state
        .as_ref()
        .is_some_and(|s| *s.get() == AppState::Settings);
    let in_training = app_state
        .as_ref()
        .is_some_and(|s| *s.get() == AppState::Training);
    let backgrounded = activity.is_backgrounded();

    if in_training && !backgrounded {
        sampler.record_frame_delta(time.delta_secs_f64());
    }

    let wants_process_telemetry = perf.process_telemetry_enabled
        && !backgrounded
        && (in_settings
            || (in_training
                && config.fps_display == FpsDisplayMode::Detailed
                && (config.detail_fields.show_cpu || config.detail_fields.show_ram)));
    sampler.set_process_telemetry_active(wants_process_telemetry);

    let gpu_pending = stats.gpu_label.is_empty() && adapter_info.is_some();
    let mode_changed = stats.display_mode != config.fps_display;
    let fields_changed = stats.detail_fields != config.detail_fields;

    if gpu_pending || mode_changed || fields_changed {
        if gpu_pending && let Some(info) = adapter_info {
            stats.gpu_label = format!("{} ({:?})", info.name, info.backend);
        }
        stats.display_mode = config.fps_display;
        stats.detail_fields = config.detail_fields;
    }

    if wants_process_telemetry && let Some(snap) = sampler.take_process_snapshot() {
        stats.ram_mb = snap.ram_mb;
        stats.cpu_percent = snap.cpu_percent;
        stats.process_count = snap.process_count;
    }

    if backgrounded || !in_training {
        return;
    }

    if sampler.has_published && sampler.last_publish.elapsed() < Duration::from_millis(500) {
        return;
    }
    sampler.has_published = true;
    sampler.last_publish = Instant::now();

    sampler.publish_fps_window(&mut stats, config.vsync);
}

/// Handles `F3` FPS overlay display cycling (`Off` -> `LiveOnly` -> `Detailed`).
pub fn handle_performance_hotkeys(
    keys: Res<ButtonInput<KeyCode>>,
    mut config: ResMut<FrameLimitConfig>,
) {
    if keys.just_pressed(KeyCode::F3) {
        config.fps_display = config.fps_display.next();
        tracing::info!(
            mode = config.fps_display.as_str(),
            "FPS overlay mode changed"
        );
    }
}

/// Resets FPS rolling min/avg/max telemetry window cleanly on Training entry/exit.
pub fn reset_perf_fps_window_on_transition(
    mut sampler: ResMut<PerfSampler>,
    mut stats: ResMut<LivePerfStats>,
) {
    sampler.reset_fps_window(500);
    sampler.clear_published();
    if stats.fps != 0.0
        || stats.min_fps != 0.0
        || stats.max_fps != 0.0
        || stats.avg_fps != 0.0
        || stats.frame_ms != 0.0
        || stats.input_latency_ms != 0.0
    {
        stats.fps = 0.0;
        stats.min_fps = 0.0;
        stats.max_fps = 0.0;
        stats.avg_fps = 0.0;
        stats.frame_ms = 0.0;
        stats.input_latency_ms = 0.0;
    }
}
