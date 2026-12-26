//! Backend de audio: hilo dedicado con COM/WASAPI (Core Audio).
//!
//! La UI nunca toca COM: envía comandos por canal y recibe instantáneas inmutables.
//! El hilo se inicializa perezosamente y se recupera solo si cambia el dispositivo
//! predeterminado o si Windows devuelve un error transitorio.

use std::ffi::c_void;
use std::mem::size_of;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use eframe::egui;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    AudioSessionStateActive, DEVICE_STATE_ACTIVE, EDataFlow, IAudioSessionControl2,
    IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator,
    eCapture, eCommunications, eConsole, eMultimedia, eRender,
};
use windows::Win32::System::Com::StructuredStorage::{
    PROPVARIANT, PropVariantClear, PropVariantToStringAlloc,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize, STGM_READ,
};
use windows::core::{GUID, HRESULT, IUnknown, Interface, PCWSTR, PWSTR};

use crate::platform::process::process_name;
use crate::state::{AudioDevice, AudioFlow, AudioSession, AudioSnapshot};

#[derive(Debug, Clone)]
pub enum AudioCommand {
    /// Suma un delta al volumen maestro (se recorta a 0..=1).
    Adjust(f32),
    /// Fija el volumen maestro (0..=1).
    SetVolume(f32),
    ToggleMute,
    SetSessionVolume {
        session_id: String,
        volume: f32,
    },
    SetSessionMute {
        session_id: String,
        muted: bool,
    },
    SetDefaultDevice {
        flow: AudioFlow,
        query: String,
    },
    RefreshDetails,
    SetDetailsActive(bool),
    SetPollInterval(Duration),
    Shutdown,
}

/// Handle propiedad de la app. Al hacer Drop detiene el hilo limpiamente.
pub struct AudioService {
    commands: Sender<AudioCommand>,
    snapshots: Receiver<AudioSnapshot>,
    thread: Option<JoinHandle<()>>,
}

impl AudioService {
    pub fn spawn(ctx: egui::Context, poll_interval: Duration, paused: Arc<AtomicBool>) -> Self {
        let (command_tx, command_rx) = mpsc::channel::<AudioCommand>();
        let (snapshot_tx, snapshot_rx) = mpsc::channel::<AudioSnapshot>();

        let thread = thread::Builder::new()
            .name("traypop-audio".to_owned())
            .spawn(move || {
                audio_worker(ctx, command_rx, snapshot_tx, poll_interval, paused);
            })
            .ok();

        Self {
            commands: command_tx,
            snapshots: snapshot_rx,
            thread,
        }
    }

    pub fn send(&self, command: AudioCommand) {
        let _ = self.commands.send(command);
    }

    /// Devuelve la última instantánea recibida desde el último drenado.
    pub fn latest_snapshot(&self) -> Option<AudioSnapshot> {
        let mut latest = None;
        while let Ok(snapshot) = self.snapshots.try_recv() {
            latest = Some(snapshot);
        }
        latest
    }
}

impl Drop for AudioService {
    fn drop(&mut self) {
        let _ = self.commands.send(AudioCommand::Shutdown);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

// ---------------------------------------------------------------------------
// Worker (todo lo que hay aquí vive exclusivamente en el hilo de audio)
// ---------------------------------------------------------------------------

struct MasterState {
    available: bool,
    volume: f32,
    muted: bool,
}

impl Default for MasterState {
    fn default() -> Self {
        Self {
            available: false,
            volume: 0.0,
            muted: false,
        }
    }
}

#[derive(Debug, Clone, Default)]
struct AudioDetails {
    default_output_id: String,
    default_output_name: String,
    default_input_id: String,
    default_input_name: String,
    outputs: Vec<AudioDevice>,
    inputs: Vec<AudioDevice>,
    sessions: Vec<AudioSession>,
    notice: Option<String>,
}

enum CommandOutcome {
    Continue,
    Exit,
}

struct WorkerState {
    ctx: egui::Context,
    snapshots: Sender<AudioSnapshot>,
    last_published: Option<AudioSnapshot>,
    com: Option<ComApartment>,
    reader: Option<EndpointReader>,
    master: MasterState,
    details: AudioDetails,
    poll_interval: Duration,
    details_active: bool,
    details_dirty: bool,
    last_details: Instant,
}

impl WorkerState {
    fn new(ctx: egui::Context, snapshots: Sender<AudioSnapshot>, poll_interval: Duration) -> Self {
        Self {
            ctx,
            snapshots,
            last_published: None,
            com: None,
            reader: None,
            master: MasterState::default(),
            details: AudioDetails::default(),
            poll_interval,
            details_active: false,
            details_dirty: true,
            last_details: Instant::now() - Duration::from_secs(60),
        }
    }

    fn details_interval(&self) -> Duration {
        self.poll_interval.max(Duration::from_secs(1))
    }

    fn ensure_reader(&mut self) {
        if self.reader.is_some() {
            return;
        }
        if self.com.is_none() {
            self.com = ComApartment::init();
        }
        if self.com.is_some()
            && let Ok(reader) = EndpointReader::new()
        {
            self.reader = Some(reader);
        }
    }

    fn publish(&mut self) {
        let snapshot = AudioSnapshot {
            available: self.master.available,
            volume: self.master.volume,
            muted: self.master.muted,
            default_output_id: self.details.default_output_id.clone(),
            default_output_name: self.details.default_output_name.clone(),
            default_input_id: self.details.default_input_id.clone(),
            default_input_name: self.details.default_input_name.clone(),
            outputs: self.details.outputs.clone(),
            inputs: self.details.inputs.clone(),
            sessions: self.details.sessions.clone(),
            notice: self.details.notice.clone(),
        };
        if self.last_published.as_ref() != Some(&snapshot) {
            self.last_published = Some(snapshot.clone());
            if self.snapshots.send(snapshot).is_ok() {
                self.ctx.request_repaint();
            }
        }
    }

    fn refresh_details(&mut self) {
        self.ensure_reader();
        if let Some(reader) = self.reader.as_ref() {
            let notice = self.details.notice.take();
            match reader.read_details() {
                Ok(mut details) => {
                    details.notice = notice;
                    self.details = details;
                }
                Err(err) => {
                    self.details.notice = Some(format!("Audio: {err}"));
                }
            }
        } else {
            self.details.notice = Some("Audio: no se pudo inicializar Core Audio".to_owned());
        }
        self.details_dirty = false;
        self.last_details = Instant::now();
    }

    fn poll_master(&mut self) {
        self.ensure_reader();
        self.master = match self.reader.as_ref() {
            Some(reader) => match reader.snapshot() {
                Ok(snapshot) => MasterState {
                    available: true,
                    volume: snapshot.volume,
                    muted: snapshot.muted,
                },
                Err(_) => MasterState::default(),
            },
            None => MasterState::default(),
        };
        self.publish();
    }

    fn apply(&mut self, command: AudioCommand) -> CommandOutcome {
        match command {
            AudioCommand::Shutdown => return CommandOutcome::Exit,
            AudioCommand::SetPollInterval(interval) => self.poll_interval = interval,
            AudioCommand::RefreshDetails => {
                self.refresh_details();
            }
            AudioCommand::SetDetailsActive(active) => {
                self.details_active = active;
                if active {
                    self.details_dirty = true;
                }
            }
            AudioCommand::Adjust(delta) => {
                self.ensure_reader();
                if let Some(reader) = self.reader.as_ref() {
                    let _ = reader.adjust(delta);
                }
            }
            AudioCommand::SetVolume(volume) => {
                self.ensure_reader();
                if let Some(reader) = self.reader.as_ref() {
                    let _ = reader.set_volume(volume);
                }
            }
            AudioCommand::ToggleMute => {
                self.ensure_reader();
                if let Some(reader) = self.reader.as_ref() {
                    let _ = reader.toggle_mute();
                }
            }
            AudioCommand::SetSessionVolume { session_id, volume } => {
                self.ensure_reader();
                let result = self
                    .reader
                    .as_ref()
                    .ok_or_else(|| "Core Audio no disponible".to_owned())
                    .and_then(|reader| reader.set_session_volume(&session_id, volume));
                match result {
                    Ok(applied) => {
                        self.details.notice = None;
                        if let Some(session) = self
                            .details
                            .sessions
                            .iter_mut()
                            .find(|session| session.id == session_id)
                        {
                            session.volume = applied;
                        }
                    }
                    Err(err) => self.details.notice = Some(format!("Sesión: {err}")),
                }
            }
            AudioCommand::SetSessionMute { session_id, muted } => {
                self.ensure_reader();
                let result = self
                    .reader
                    .as_ref()
                    .ok_or_else(|| "Core Audio no disponible".to_owned())
                    .and_then(|reader| reader.set_session_mute(&session_id, muted));
                match result {
                    Ok(()) => {
                        self.details.notice = None;
                        if let Some(session) = self
                            .details
                            .sessions
                            .iter_mut()
                            .find(|session| session.id == session_id)
                        {
                            session.muted = muted;
                        }
                    }
                    Err(err) => self.details.notice = Some(format!("Sesión: {err}")),
                }
            }
            AudioCommand::SetDefaultDevice { flow, query } => {
                self.ensure_reader();
                let result = self
                    .reader
                    .as_ref()
                    .ok_or_else(|| "Core Audio no disponible".to_owned())
                    .and_then(|reader| reader.set_default_device(flow, &query));
                match result {
                    Ok(()) => {
                        self.details.notice = None;
                        self.details_dirty = true;
                    }
                    Err(err) => {
                        self.details.notice = Some(format!("Dispositivo: {err}"));
                        self.publish();
                    }
                }
            }
        }
        CommandOutcome::Continue
    }
}

fn audio_worker(
    ctx: egui::Context,
    commands: Receiver<AudioCommand>,
    snapshots: Sender<AudioSnapshot>,
    poll_interval: Duration,
    paused: Arc<AtomicBool>,
) {
    let mut state = WorkerState::new(ctx, snapshots, poll_interval);
    let mut last_poll = Instant::now() - Duration::from_secs(60);

    loop {
        if paused.load(Ordering::Relaxed) {
            // En modo juego/pantalla completa no se sondea Core Audio; sólo se atienden
            // comandos de apagado o cambio de configuración.
            match commands.recv_timeout(Duration::from_millis(200)) {
                Ok(AudioCommand::Shutdown) => break,
                Ok(cmd) => {
                    if matches!(state.apply(cmd), CommandOutcome::Exit) {
                        break;
                    }
                }
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => break,
            }
            continue;
        }

        let timeout = state.poll_interval.saturating_sub(last_poll.elapsed());
        let mut batch = Vec::new();
        match commands.recv_timeout(timeout) {
            Ok(first) => {
                batch.push(first);
                while let Ok(next) = commands.try_recv() {
                    batch.push(next);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }

        let had_commands = !batch.is_empty();
        let mut exit = false;
        for command in batch {
            if matches!(state.apply(command), CommandOutcome::Exit) {
                exit = true;
                break;
            }
        }
        if exit {
            break;
        }

        let details_due = state.details_dirty
            || (state.details_active && state.last_details.elapsed() >= state.details_interval());
        if details_due {
            state.refresh_details();
        }
        if had_commands || details_due || last_poll.elapsed() >= state.poll_interval {
            state.poll_master();
            last_poll = Instant::now();
        }
    }
}

struct ComApartment;

impl ComApartment {
    fn init() -> Option<Self> {
        // SAFETY: llamada COM estándar sin punteros; el hilo es propiedad de este worker.
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if hr.is_ok() { Some(Self) } else { None }
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        // SAFETY: solo se llega aquí si CoInitializeEx tuvo éxito en este mismo hilo.
        unsafe { CoUninitialize() };
    }
}

struct MasterSnapshot {
    volume: f32,
    muted: bool,
}

struct EndpointReader {
    enumerator: IMMDeviceEnumerator,
}

impl EndpointReader {
    fn new() -> windows::core::Result<Self> {
        // SAFETY: CLSID de MMDeviceEnumerator es un objeto COM registrado del sistema.
        let enumerator = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }?;
        Ok(Self { enumerator })
    }

    fn endpoint(&self) -> windows::core::Result<IAudioEndpointVolume> {
        // SAFETY: interfaces COM válidas obtenidas en este mismo apartamento.
        let device = unsafe { self.enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }?;
        // SAFETY: activación COM estándar de la interfaz de volumen del endpoint.
        unsafe { device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) }
    }

    fn snapshot(&self) -> windows::core::Result<MasterSnapshot> {
        let endpoint = self.endpoint()?;
        // SAFETY: llamadas sobre una interfaz COM válida.
        let volume = unsafe { endpoint.GetMasterVolumeLevelScalar() }?;
        let muted = unsafe { endpoint.GetMute() }?.as_bool();
        Ok(MasterSnapshot {
            volume: volume.clamp(0.0, 1.0),
            muted,
        })
    }

    fn adjust(&self, delta: f32) -> windows::core::Result<()> {
        let endpoint = self.endpoint()?;
        // SAFETY: idem.
        let current = unsafe { endpoint.GetMasterVolumeLevelScalar() }?;
        self.write_volume(&endpoint, current + delta)
    }

    fn set_volume(&self, volume: f32) -> windows::core::Result<()> {
        let endpoint = self.endpoint()?;
        self.write_volume(&endpoint, volume)
    }

    fn write_volume(
        &self,
        endpoint: &IAudioEndpointVolume,
        volume: f32,
    ) -> windows::core::Result<()> {
        let clamped = if volume.is_finite() {
            volume.clamp(0.0, 1.0)
        } else {
            0.0
        };
        // SAFETY: `pguideventcontext = null` es válido según la documentación de Core Audio.
        unsafe { endpoint.SetMasterVolumeLevelScalar(clamped, std::ptr::null()) }
    }

    fn toggle_mute(&self) -> windows::core::Result<()> {
        let endpoint = self.endpoint()?;
        // SAFETY: idem.
        let muted = unsafe { endpoint.GetMute() }?.as_bool();
        // SAFETY: idem.
        unsafe { endpoint.SetMute(!muted, std::ptr::null()) }
    }

    // -----------------------------------------------------------------------
    // Dispositivos y sesiones (se refrescan bajo demanda / cada 1 s con panel abierto)
    // -----------------------------------------------------------------------

    fn read_details(&self) -> Result<AudioDetails, String> {
        let mut details = AudioDetails::default();

        if let Ok((id, name)) = self.default_device(eRender) {
            details.default_output_id = id.clone();
            details.default_output_name = name;
        }
        if let Ok((id, name)) = self.default_device(eCapture) {
            details.default_input_id = id.clone();
            details.default_input_name = name;
        }
        details.outputs = self
            .enumerate_devices(eRender, &details.default_output_id)
            .unwrap_or_default();
        details.inputs = self
            .enumerate_devices(eCapture, &details.default_input_id)
            .unwrap_or_default();
        details.sessions = self.read_sessions().unwrap_or_default();
        Ok(details)
    }

    fn default_device(&self, flow: EDataFlow) -> Result<(String, String), String> {
        let flow = if flow == eCapture { eCapture } else { eRender };
        // SAFETY: enumerador COM válido.
        let device = unsafe { self.enumerator.GetDefaultAudioEndpoint(flow, eConsole) }
            .map_err(|e| e.to_string())?;
        let (id, name) = device_identity(&device).map_err(|e| e.to_string())?;
        Ok((
            id,
            if name.is_empty() {
                "Dispositivo".to_owned()
            } else {
                name
            },
        ))
    }

    fn enumerate_devices(
        &self,
        flow: EDataFlow,
        default_id: &str,
    ) -> windows::core::Result<Vec<AudioDevice>> {
        // SAFETY: enumerador COM válido.
        let collection = unsafe {
            self.enumerator
                .EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)
        }?;
        let count = unsafe { collection.GetCount() }?;
        let mut devices = Vec::with_capacity(count as usize);
        for index in 0..count {
            let Ok(device) = (unsafe { collection.Item(index) }) else {
                continue;
            };
            let Ok(id) = device_id(&device) else {
                continue;
            };
            let name = device_friendly_name(&device).unwrap_or_else(|_| id.clone());
            devices.push(AudioDevice {
                is_default: id == default_id,
                id,
                name,
            });
        }
        devices.sort_by_key(|d| (!d.is_default, d.name.to_lowercase()));
        Ok(devices)
    }

    fn read_sessions(&self) -> windows::core::Result<Vec<AudioSession>> {
        let device = unsafe { self.enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }?;
        let manager: IAudioSessionManager2 =
            unsafe { device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) }?;
        let enumerator = unsafe { manager.GetSessionEnumerator() }?;
        let count = unsafe { enumerator.GetCount() }?;
        let mut sessions = Vec::new();
        for index in 0..count.min(64) {
            let Ok(control) = (unsafe { enumerator.GetSession(index) }) else {
                continue;
            };
            let Ok(control) = control.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let state = unsafe { control.GetState() }.unwrap_or(Default::default());
            if state != AudioSessionStateActive {
                continue;
            }
            let pid = unsafe { control.GetProcessId() }.unwrap_or(0);
            if pid == 0 {
                continue; // sonidos del sistema
            }
            let Ok(simple) = control.cast::<ISimpleAudioVolume>() else {
                continue;
            };
            let volume = unsafe { simple.GetMasterVolume() }.unwrap_or(1.0);
            let muted = unsafe { simple.GetMute() }
                .map(|m| m.as_bool())
                .unwrap_or(false);
            let id = unsafe { control.GetSessionInstanceIdentifier() }
                .map(take_pwstr)
                .unwrap_or_default();
            let display = unsafe { control.GetDisplayName() }
                .map(take_pwstr)
                .unwrap_or_default()
                .trim()
                .to_owned();
            let process = process_name(pid).unwrap_or_default();
            let name = if !display.is_empty() {
                display
            } else if !process.is_empty() {
                process.clone()
            } else {
                format!("PID {pid}")
            };
            sessions.push(AudioSession {
                id,
                name,
                process_name: process,
                volume: volume.clamp(0.0, 1.0),
                muted,
            });
        }
        sessions.sort_by_key(|session| session.name.to_lowercase());
        Ok(sessions)
    }

    fn find_session(&self, session_id: &str) -> Result<ISimpleAudioVolume, String> {
        let device = unsafe { self.enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }
            .map_err(|e| e.to_string())?;
        let manager: IAudioSessionManager2 =
            unsafe { device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) }
                .map_err(|e| e.to_string())?;
        let enumerator = unsafe { manager.GetSessionEnumerator() }.map_err(|e| e.to_string())?;
        let count = unsafe { enumerator.GetCount() }.map_err(|e| e.to_string())?;
        for index in 0..count.min(64) {
            let Ok(control) = (unsafe { enumerator.GetSession(index) }) else {
                continue;
            };
            let Ok(control) = control.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let Ok(id_ptr) = (unsafe { control.GetSessionInstanceIdentifier() }) else {
                continue;
            };
            let id = take_pwstr(id_ptr);
            if id == session_id {
                return control
                    .cast::<ISimpleAudioVolume>()
                    .map_err(|e| format!("sesión sin volumen simple: {e}"));
            }
        }
        Err("la sesión ya no está activa".to_owned())
    }

    fn set_session_volume(&self, session_id: &str, volume: f32) -> Result<f32, String> {
        if !volume.is_finite() {
            return Err("volumen inválido".to_owned());
        }
        let clamped = volume.clamp(0.0, 1.0);
        let session = self.find_session(session_id)?;
        // SAFETY: interfaz COM válida.
        unsafe { session.SetMasterVolume(clamped, std::ptr::null()) }.map_err(|e| e.to_string())?;
        Ok(clamped)
    }

    fn set_session_mute(&self, session_id: &str, muted: bool) -> Result<(), String> {
        let session = self.find_session(session_id)?;
        // SAFETY: interfaz COM válida.
        unsafe { session.SetMute(muted, std::ptr::null()) }.map_err(|e| e.to_string())
    }

    fn set_default_device(&self, flow: AudioFlow, query: &str) -> Result<(), String> {
        let query = query.trim();
        if query.is_empty() {
            return Err("filtro de dispositivo vacío".to_owned());
        }
        let flow_windows = match flow {
            AudioFlow::Render => eRender,
            AudioFlow::Capture => eCapture,
        };
        let devices = self
            .enumerate_devices(flow_windows, "")
            .map_err(|e| e.to_string())?;
        let needle = query.to_lowercase();
        let found = devices
            .iter()
            .find(|d| d.id.eq_ignore_ascii_case(query))
            .or_else(|| {
                devices
                    .iter()
                    .find(|d| d.name.to_lowercase().contains(&needle))
            })
            .ok_or_else(|| format!("ningún dispositivo coincide con {query:?}"))?;
        policy_config_set_default(&found.id)
    }
}

// ---------------------------------------------------------------------------
// Helpers COM / cadenas
// ---------------------------------------------------------------------------

fn device_id(device: &IMMDevice) -> windows::core::Result<String> {
    // SAFETY: interfaz COM válida.
    let ptr = unsafe { device.GetId() }?;
    Ok(take_pwstr(ptr))
}

fn device_friendly_name(device: &IMMDevice) -> windows::core::Result<String> {
    // SAFETY: property store de sólo lectura; PROPVARIANT liberado con PropVariantClear.
    unsafe {
        let store = device.OpenPropertyStore(STGM_READ)?;
        let mut value: PROPVARIANT = store.GetValue(&PKEY_Device_FriendlyName)?;
        let name = match PropVariantToStringAlloc(&value) {
            Ok(ptr) => take_pwstr(ptr),
            Err(_) => String::new(),
        };
        let _ = PropVariantClear(&mut value);
        Ok(name)
    }
}

fn device_identity(device: &IMMDevice) -> windows::core::Result<(String, String)> {
    let id = device_id(device)?;
    let name = device_friendly_name(device).unwrap_or_default();
    Ok((id, name))
}

/// Toma posesión de una cadena `PWSTR` asignada con `CoTaskMemAlloc`.
fn take_pwstr(ptr: PWSTR) -> String {
    if ptr.0.is_null() {
        return String::new();
    }
    // SAFETY: cadena Unicode terminada en NUL propiedad del llamador.
    unsafe {
        let mut len = 0usize;
        while *ptr.0.add(len) != 0 {
            len += 1;
        }
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(ptr.0, len));
        CoTaskMemFree(Some(ptr.0.cast::<c_void>()));
        text
    }
}

// ---------------------------------------------------------------------------
// IPolicyConfig (COM no documentado pero estable): cambiar dispositivo predeterminado
// ---------------------------------------------------------------------------

const CLSID_POLICY_CONFIG_CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

#[repr(C)]
struct IPolicyConfigVtbl {
    query_interface: usize,
    add_ref: usize,
    release: usize,
    get_mix_format: usize,
    get_device_format: usize,
    reset_device_format: usize,
    set_device_format: usize,
    get_processing_period: usize,
    set_processing_period: usize,
    get_share_mode: usize,
    set_share_mode: usize,
    get_property_value: usize,
    set_property_value: usize,
    set_default_endpoint: unsafe extern "system" fn(*mut c_void, PCWSTR, i32) -> HRESULT,
    set_endpoint_visibility: usize,
}

fn policy_config_set_default(device_id: &str) -> Result<(), String> {
    let _ = size_of::<IPolicyConfigVtbl>();
    // SAFETY: CLSID estable de Windows 7–11; se invoca el slot 13 documentado por ingeniería inversa.
    unsafe {
        let unknown: IUnknown = CoCreateInstance(&CLSID_POLICY_CONFIG_CLIENT, None, CLSCTX_ALL)
            .map_err(|e| format!("CoCreateInstance(IPolicyConfig): {e}"))?;
        let raw = unknown.as_raw();
        let vtable_ptr = *(raw as *const *const IPolicyConfigVtbl);
        let vtable = &*vtable_ptr;
        let wide: Vec<u16> = device_id.encode_utf16().chain(std::iter::once(0)).collect();
        let id = PCWSTR(wide.as_ptr());
        for role in [eConsole.0, eMultimedia.0, eCommunications.0] {
            (vtable.set_default_endpoint)(raw, id, role)
                .ok()
                .map_err(|e| format!("SetDefaultEndpoint(role {}): {e}", role))?;
        }
    }
    Ok(())
}
