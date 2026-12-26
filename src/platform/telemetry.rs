//! Backend de telemetría: CPU, RAM, GPU/VRAM (PDH) y top de procesos.
//!
//! Todo el trabajo pesado (enumerar procesos, PDH) ocurre en un hilo propio.

use std::collections::HashMap;
use std::mem::size_of;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use eframe::egui;
use windows::Win32::Foundation::{CloseHandle, FILETIME};
use windows::Win32::System::Performance::{
    PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE,
    PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCloseQuery,
    PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
};
use windows::Win32::System::ProcessStatus::{
    K32EnumProcesses, K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, GetProcessTimes, GetSystemTimes, OpenProcess, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, PROCESS_VM_READ,
    QueryFullProcessImageNameW, TerminateProcess,
};
use windows::core::{PCWSTR, PWSTR, w};

use crate::state::{ProcessInfo, TelemetrySnapshot};

#[derive(Debug, Clone)]
pub enum TelemetryCommand {
    Refresh,
    SetPollInterval(Duration),
    SetProcessPollInterval(Duration),
    SetTopProcesses(usize),
    KillProcess(u32),
    Shutdown,
}

pub struct TelemetryService {
    commands: Sender<TelemetryCommand>,
    snapshots: Receiver<TelemetrySnapshot>,
    thread: Option<JoinHandle<()>>,
}

impl TelemetryService {
    pub fn spawn(
        ctx: egui::Context,
        poll_interval: Duration,
        process_interval: Duration,
        top_processes: usize,
        paused: Arc<AtomicBool>,
    ) -> Self {
        let (command_tx, command_rx) = mpsc::channel();
        let (snapshot_tx, snapshot_rx) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("traypop-telemetry".to_owned())
            .spawn(move || {
                telemetry_worker(
                    ctx,
                    command_rx,
                    snapshot_tx,
                    poll_interval,
                    process_interval,
                    top_processes,
                    paused,
                )
            })
            .ok();
        Self {
            commands: command_tx,
            snapshots: snapshot_rx,
            thread,
        }
    }

    pub fn send(&self, command: TelemetryCommand) {
        let _ = self.commands.send(command);
    }

    pub fn latest_snapshot(&self) -> Option<TelemetrySnapshot> {
        let mut latest = None;
        while let Ok(snapshot) = self.snapshots.try_recv() {
            latest = Some(snapshot);
        }
        latest
    }
}

impl Drop for TelemetryService {
    fn drop(&mut self) {
        let _ = self.commands.send(TelemetryCommand::Shutdown);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Sampler {
    prev_cpu: Option<CpuTimes>,
    prev_proc_cpu: HashMap<u32, u64>,
    last_proc_sample: Option<Instant>,
    last_proc_attempt: Option<Instant>,
    processes: Vec<ProcessInfo>,
    force_processes: bool,
    gpu: Option<GpuCounters>,
    gpu_initialized: bool,
    logical_cpus: f64,
    notice: Option<String>,
}

fn telemetry_worker(
    ctx: egui::Context,
    commands: Receiver<TelemetryCommand>,
    snapshots: Sender<TelemetrySnapshot>,
    mut poll_interval: Duration,
    mut process_interval: Duration,
    mut top_processes: usize,
    paused: Arc<AtomicBool>,
) {
    let mut sampler = Sampler::new();
    let mut last_published: Option<TelemetrySnapshot> = None;
    let mut last_poll = Instant::now() - Duration::from_secs(60);

    loop {
        if paused.load(Ordering::Relaxed) {
            match commands.recv_timeout(Duration::from_millis(200)) {
                Ok(TelemetryCommand::Shutdown) => break,
                Ok(TelemetryCommand::SetPollInterval(i)) => poll_interval = i,
                Ok(TelemetryCommand::SetProcessPollInterval(i)) => process_interval = i,
                Ok(TelemetryCommand::SetTopProcesses(n)) => top_processes = n,
                Ok(_) | Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }

        let timeout = poll_interval.saturating_sub(last_poll.elapsed());
        let mut force = false;
        let mut exit = false;
        match commands.recv_timeout(timeout) {
            Ok(cmd) => {
                process_command(
                    cmd,
                    &mut poll_interval,
                    &mut process_interval,
                    &mut top_processes,
                    &mut sampler,
                    &mut force,
                    &mut exit,
                );
                while !exit {
                    match commands.try_recv() {
                        Ok(cmd) => process_command(
                            cmd,
                            &mut poll_interval,
                            &mut process_interval,
                            &mut top_processes,
                            &mut sampler,
                            &mut force,
                            &mut exit,
                        ),
                        Err(_) => break,
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if exit {
            break;
        }

        if force || last_poll.elapsed() >= poll_interval {
            let snapshot = sampler.sample(top_processes, process_interval);
            if last_published.as_ref() != Some(&snapshot) {
                last_published = Some(snapshot.clone());
                if snapshots.send(snapshot).is_ok() {
                    ctx.request_repaint();
                }
            }
            last_poll = Instant::now();
        }
    }
}

fn process_command(
    command: TelemetryCommand,
    poll_interval: &mut Duration,
    process_interval: &mut Duration,
    top_processes: &mut usize,
    sampler: &mut Sampler,
    force: &mut bool,
    exit: &mut bool,
) {
    match command {
        TelemetryCommand::Shutdown => *exit = true,
        TelemetryCommand::SetPollInterval(interval) => *poll_interval = interval,
        TelemetryCommand::SetProcessPollInterval(interval) => *process_interval = interval,
        TelemetryCommand::SetTopProcesses(count) => {
            *top_processes = count;
            sampler.force_processes = true;
            *force = true;
        }
        TelemetryCommand::Refresh => {
            sampler.force_processes = true;
            *force = true;
        }
        TelemetryCommand::KillProcess(pid) => {
            let outcome = kill_process(pid);
            sampler.notice = Some(outcome);
            sampler.force_processes = true;
            *force = true;
        }
    }
}

impl Sampler {
    fn new() -> Self {
        let logical_cpus = thread::available_parallelism()
            .map(|n| n.get() as f64)
            .unwrap_or(1.0);
        Self {
            prev_cpu: None,
            prev_proc_cpu: HashMap::new(),
            last_proc_sample: None,
            last_proc_attempt: None,
            processes: Vec::new(),
            force_processes: false,
            gpu: None,
            gpu_initialized: false,
            logical_cpus,
            notice: None,
        }
    }

    fn sample(&mut self, top_processes: usize, process_interval: Duration) -> TelemetrySnapshot {
        let cpu_percent = sample_cpu(&mut self.prev_cpu);
        let (ram_percent, ram_used_gb, ram_total_gb) = sample_memory();
        if !self.gpu_initialized {
            self.gpu = GpuCounters::new();
            self.gpu_initialized = true;
        }
        let (gpu_percent, vram_used_gb) = match self.gpu.as_ref() {
            Some(gpu) => gpu.sample(),
            None => (None, None),
        };
        let process_due = self.force_processes
            || self
                .last_proc_attempt
                .is_none_or(|last| last.elapsed() >= process_interval);
        if process_due {
            self.processes = sample_processes(
                top_processes,
                &mut self.prev_proc_cpu,
                &mut self.last_proc_sample,
                self.logical_cpus,
            );
            self.last_proc_attempt = Some(Instant::now());
            self.force_processes = false;
        } else if self.processes.len() > top_processes {
            self.processes.truncate(top_processes);
        }
        TelemetrySnapshot {
            available: true,
            cpu_percent,
            ram_percent,
            ram_used_gb,
            ram_total_gb,
            gpu_percent,
            vram_used_gb,
            processes: self.processes.clone(),
            notice: self.notice.clone(),
        }
    }
}

// ---------------------------------------------------------------------------
// CPU / RAM
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct CpuTimes {
    idle: u64,
    kernel: u64,
    user: u64,
}

fn filetime_to_u64(ft: &FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | ft.dwLowDateTime as u64
}

fn sample_cpu(prev: &mut Option<CpuTimes>) -> f32 {
    let (mut idle, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: locales válidos; GetSystemTimes escribe en ellos.
    if unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.is_err() {
        return 0.0;
    }
    let now = CpuTimes {
        idle: filetime_to_u64(&idle),
        kernel: filetime_to_u64(&kernel),
        user: filetime_to_u64(&user),
    };
    let Some(previous) = *prev else {
        *prev = Some(now);
        return 0.0;
    };
    *prev = Some(now);
    let idle_delta = now.idle.saturating_sub(previous.idle) as f64;
    // El tiempo de kernel incluye el idle.
    let total = now.kernel.saturating_sub(previous.kernel) as f64
        + now.user.saturating_sub(previous.user) as f64;
    if total <= 0.0 {
        return 0.0;
    }
    (((total - idle_delta) / total) * 100.0).clamp(0.0, 100.0) as f32
}

fn sample_memory() -> (f32, f32, f32) {
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: estructura inicializada con su tamaño.
    if unsafe { GlobalMemoryStatusEx(&mut status) }.is_err() {
        return (0.0, 0.0, 0.0);
    }
    let gb = 1024.0 * 1024.0 * 1024.0;
    let used = status.ullTotalPhys.saturating_sub(status.ullAvailPhys);
    (
        (status.dwMemoryLoad as f32).clamp(0.0, 100.0),
        (used as f64 / gb) as f32,
        (status.ullTotalPhys as f64 / gb) as f32,
    )
}

// ---------------------------------------------------------------------------
// GPU / VRAM vía PDH (contadores en inglés)
// ---------------------------------------------------------------------------

struct GpuCounters {
    query: PDH_HQUERY,
    utilization: Option<PDH_HCOUNTER>,
    dedicated_memory: Option<PDH_HCOUNTER>,
}

impl GpuCounters {
    fn new() -> Option<Self> {
        // SAFETY: query y contadores propios; se cierran en Drop.
        unsafe {
            let mut query = PDH_HQUERY::default();
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != 0 {
                return None;
            }
            let mut utilization = PDH_HCOUNTER::default();
            let util_status = PdhAddEnglishCounterW(
                query,
                w!("\\GPU Engine(*)\\Utilization Percentage"),
                0,
                &mut utilization,
            );
            let mut dedicated_memory = PDH_HCOUNTER::default();
            let mem_status = PdhAddEnglishCounterW(
                query,
                w!("\\GPU Adapter Memory(*)\\Dedicated Usage"),
                0,
                &mut dedicated_memory,
            );
            let counters = Self {
                query,
                utilization: (util_status == 0 && !utilization.0.is_null()).then_some(utilization),
                dedicated_memory: (mem_status == 0 && !dedicated_memory.0.is_null())
                    .then_some(dedicated_memory),
            };
            if counters.utilization.is_none() && counters.dedicated_memory.is_none() {
                let _ = PdhCloseQuery(query);
                return None;
            }
            let _ = PdhCollectQueryData(query);
            Some(counters)
        }
    }

    fn sample(&self) -> (Option<f32>, Option<f32>) {
        // SAFETY: handles PDH válidos mientras viva la estructura.
        if unsafe { PdhCollectQueryData(self.query) } != 0 {
            return (None, None);
        }
        let gpu = self
            .utilization
            .and_then(pdh_counter_items)
            .and_then(|items| gpu_utilization_from_items(&items));
        let vram = self
            .dedicated_memory
            .and_then(pdh_counter_items)
            .and_then(|items| vram_gb_from_items(&items));
        (gpu, vram)
    }
}

impl Drop for GpuCounters {
    fn drop(&mut self) {
        // SAFETY: cierra la query y todos sus contadores.
        unsafe {
            let _ = PdhCloseQuery(self.query);
        }
    }
}

/// Devuelve los ítems de un contador con wildcard. El buffer crudo se devuelve junto
/// al recuento para que las cadenas `szName` sigan siendo válidas mientras se lean.
struct PdhItems {
    _raw: Vec<u64>,
    count: usize,
}

impl PdhItems {
    fn as_slice(&self) -> &[PDH_FMT_COUNTERVALUE_ITEM_W] {
        // SAFETY: `_raw` está alineado a 8 bytes y contiene `count` elementos escritos por PDH.
        unsafe {
            std::slice::from_raw_parts(
                self._raw.as_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>(),
                self.count,
            )
        }
    }
}

fn pdh_counter_items(counter: PDH_HCOUNTER) -> Option<PdhItems> {
    let mut size = 0u32;
    let mut count = 0u32;
    // SAFETY: primera llamada para consultar el tamaño necesario.
    let status = unsafe {
        PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, None)
    };
    if status != PDH_MORE_DATA && status != 0 {
        return None;
    }
    if size == 0 || count == 0 {
        return None;
    }
    let mut raw: Vec<u64> = vec![0; (size as usize).div_ceil(8) + 2];
    let mut size2 = (raw.len() * 8) as u32;
    let mut count2 = 0u32;
    // SAFETY: buffer alineado y con capacidad suficiente.
    let status = unsafe {
        PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &mut size2,
            &mut count2,
            Some(raw.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>()),
        )
    };
    if status != 0 || count2 == 0 {
        return None;
    }
    Some(PdhItems {
        _raw: raw,
        count: count2 as usize,
    })
}

/// Lee el valor double de un ítem si PDH lo marca como válido.
fn pdh_item_value(item: &PDH_FMT_COUNTERVALUE_ITEM_W) -> Option<f64> {
    let status = item.FmtValue.CStatus;
    if status != PDH_CSTATUS_VALID_DATA && status != PDH_CSTATUS_NEW_DATA {
        return None;
    }
    // SAFETY: el formato solicitado fue PDH_FMT_DOUBLE, así que la unión contiene doubleValue.
    let value = unsafe { item.FmtValue.Anonymous.doubleValue };
    value.is_finite().then_some(value)
}

fn gpu_utilization_from_items(items: &PdhItems) -> Option<f32> {
    let mut max_3d: Option<f64> = None;
    let mut max_all: Option<f64> = None;
    for item in items.as_slice() {
        let Some(value) = pdh_item_value(item) else {
            continue;
        };
        let value = value.clamp(0.0, 100.0);
        max_all = Some(max_all.map_or(value, |current| current.max(value)));
        if !item.szName.is_null() {
            let name = unsafe { pwstr_to_string(item.szName) };
            if name.to_ascii_lowercase().contains("engtype_3d") {
                max_3d = Some(max_3d.map_or(value, |current| current.max(value)));
            }
        }
    }
    max_3d.or(max_all).map(|v| v as f32)
}

fn vram_gb_from_items(items: &PdhItems) -> Option<f32> {
    let mut total_bytes = 0.0f64;
    let mut any = false;
    for item in items.as_slice() {
        if let Some(value) = pdh_item_value(item) {
            total_bytes += value.max(0.0);
            any = true;
        }
    }
    any.then_some((total_bytes / (1024.0 * 1024.0 * 1024.0)) as f32)
}

unsafe fn pwstr_to_string(ptr: PWSTR) -> String {
    // SAFETY: cadena terminada en NUL válida mientras viva el buffer PDH.
    unsafe {
        let mut len = 0usize;
        while *ptr.0.add(len) != 0 {
            len += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(ptr.0, len))
    }
}

// ---------------------------------------------------------------------------
// Procesos
// ---------------------------------------------------------------------------

fn sample_processes(
    limit: usize,
    prev_cpu: &mut HashMap<u32, u64>,
    last_sample: &mut Option<Instant>,
    logical_cpus: f64,
) -> Vec<ProcessInfo> {
    let now = Instant::now();
    let elapsed_secs = last_sample
        .map(|previous| now.duration_since(previous).as_secs_f64())
        .unwrap_or(0.0);
    *last_sample = Some(now);
    let has_delta = elapsed_secs > 0.05;

    let mut pids = vec![0u32; 4096];
    let mut needed = 0u32;
    // SAFETY: buffer de salida con su tamaño en bytes.
    let ok = unsafe {
        K32EnumProcesses(
            pids.as_mut_ptr(),
            (pids.len() * size_of::<u32>()) as u32,
            &mut needed,
        )
    };
    if !ok.as_bool() {
        return Vec::new();
    }
    let count = ((needed as usize) / size_of::<u32>()).min(pids.len());
    pids.truncate(count);

    let mut next_cpu = HashMap::with_capacity(pids.len());
    let mut processes = Vec::with_capacity(pids.len());

    for pid in pids {
        if pid == 0 || pid == 4 {
            continue;
        }
        // SAFETY: handle propio; se cierra al final de la iteración.
        let handle = match unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ,
                false,
                pid,
            )
        } {
            Ok(handle) => handle,
            Err(_) => continue,
        };

        let mut creation = FILETIME::default();
        let mut exit = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        let cpu_time =
            if unsafe { GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user) }
                .is_ok()
            {
                filetime_to_u64(&kernel).saturating_add(filetime_to_u64(&user))
            } else {
                0
            };
        next_cpu.insert(pid, cpu_time);

        let mut memory = PROCESS_MEMORY_COUNTERS {
            cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            ..Default::default()
        };
        let memory_ok = unsafe {
            K32GetProcessMemoryInfo(
                handle,
                &mut memory,
                size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            )
        }
        .as_bool();
        let memory_mb = if memory_ok {
            memory.WorkingSetSize as f32 / (1024.0 * 1024.0)
        } else {
            0.0
        };

        let mut path = [0u16; 512];
        let mut len = path.len() as u32;
        let name = if unsafe {
            QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(path.as_mut_ptr()),
                &mut len,
            )
        }
        .is_ok()
        {
            let full = String::from_utf16_lossy(&path[..len as usize]);
            full.rsplit(['\\', '/']).next().unwrap_or(&full).to_owned()
        } else {
            format!("PID {pid}")
        };
        let _ = unsafe { CloseHandle(handle) };

        let cpu_percent = if has_delta {
            prev_cpu
                .get(&pid)
                .map(|previous| {
                    let delta = cpu_time.saturating_sub(*previous) as f64;
                    let percent = delta / (elapsed_secs * 10_000_000.0 * logical_cpus) * 100.0;
                    percent.clamp(0.0, 100.0) as f32
                })
                .unwrap_or(0.0)
        } else {
            0.0
        };

        processes.push(ProcessInfo {
            pid,
            name,
            cpu_percent,
            memory_mb,
        });
    }

    *prev_cpu = next_cpu;
    processes.sort_by(|a, b| {
        b.cpu_percent
            .partial_cmp(&a.cpu_percent)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                b.memory_mb
                    .partial_cmp(&a.memory_mb)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });
    processes.truncate(limit);
    processes
}

fn kill_process(pid: u32) -> String {
    if pid <= 4 || pid == unsafe { GetCurrentProcessId() } {
        return format!("PID {pid} protegido: no se finaliza");
    }
    // SAFETY: handle con sólo PROCESS_TERMINATE; se cierra antes de volver.
    unsafe {
        match OpenProcess(PROCESS_TERMINATE, false, pid) {
            Ok(handle) => {
                let result = TerminateProcess(handle, 1);
                let _ = CloseHandle(handle);
                match result {
                    Ok(()) => format!("Proceso {pid} finalizado"),
                    Err(err) => format!("No se pudo finalizar PID {pid}: {err}"),
                }
            }
            Err(err) => format!("No se pudo abrir PID {pid}: {err}"),
        }
    }
}
