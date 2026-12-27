//! Orquestador de la aplicación: ventana, configuración en caliente, servicios y pintura.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use chrono::{Datelike, Local, Timelike as _};
use eframe::egui::{
    self, Color32, PointerButton, Rect, Stroke, StrokeKind, ViewportCommand, pos2, vec2,
};

use crate::APP_NAME;
use crate::config::{self, Config, Easing, HotZone, InitialConfig, ModuleKind, TrayMode};
use crate::config_watcher::{self, ConfigWatcher};
use crate::i18n::{Lang, tr};
use crate::platform::audio::{AudioCommand, AudioService};
use crate::platform::hotzones::{self, HotZoneService};
use crate::platform::media::{MediaCommand, MediaService};
use crate::platform::network::{NetworkCommand, NetworkService};
use crate::platform::telemetry::{TelemetryCommand, TelemetryService};
use crate::platform::tray::{self, TrayController};
use crate::platform::win32::{self, AcrylicBackdrop, DrawerCorner, MenuAction, Placement};
use crate::platform::{autostart, clipboard, display, foreground, locale};
use crate::state::{AudioFlow, AudioSnapshot, MediaSnapshot, NetworkSnapshot, TelemetrySnapshot};
use crate::ui::modules::{
    clock, media as media_module, network as network_module, profiles as profiles_module,
    telemetry as telemetry_module, volume,
};
use crate::ui::settings::SettingsActions;
use crate::ui::theme::{self, Theme};
use crate::ui::{card_details, drawer, panels, settings};

const WATCHER_DEBOUNCE: Duration = Duration::from_millis(180);
const ANCHOR_CHECK_INTERVAL: Duration = Duration::from_secs(2);
const TRAY_CHECK_INTERVAL: Duration = Duration::from_secs(1);
const CLOCK_WAKE_MARGIN: Duration = Duration::from_millis(12);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PanelKind {
    Mixer,
    Network,
    Calendar,
    Telemetry,
    Media,
}

impl PanelKind {
    /// Altura lógica del panel sobre la barra (la ventana crece hacia arriba).
    const fn height(self) -> f32 {
        match self {
            Self::Mixer => 430.0,
            Self::Network => 380.0,
            Self::Calendar => 360.0,
            Self::Telemetry => 430.0,
            Self::Media => 230.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DrawerScreen {
    Dashboard,
    Settings,
    /// Ficha ampliada de una caja (doble clic en la caja).
    Card(ModuleKind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DrawerSource {
    HotZone,
    Command,
}

#[derive(Debug, Clone, Copy)]
struct DrawerSession {
    zone: HotZone,
    source: DrawerSource,
    screen: DrawerScreen,
    /// 0.0 = cerrado, 1.0 = completamente abierto.
    progress: f32,
    closing: bool,
    /// `true` si el cierre fue pedido con la X (no se cancela al seguir dentro del panel).
    explicit_close: bool,
    left_since: Option<Instant>,
    scroll: f32,
    content_height: f32,
    max_scroll: f32,
    opacity: f32,
    /// Velo de transición del fondo durante el relevo al acrílico (1 = fondo sólido, 0 = acrílico).
    veil: f32,
    /// En Ajustes: se pidió restablecer el orden de las cajas y falta confirmar.
    reset_order_pending: bool,
    /// Último rectángulo aplicado a la ventana (evita SetWindowPos redundantes).
    applied: Option<Placement>,
    last_frame: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SlideDir {
    Top,
    Left,
    Right,
}

fn drawer_corner(zone: HotZone) -> DrawerCorner {
    match zone {
        HotZone::TopLeft | HotZone::LeftTop => DrawerCorner::TopLeft,
        HotZone::TopRight | HotZone::RightTop => DrawerCorner::TopRight,
        HotZone::LeftBottom => DrawerCorner::BottomLeft,
        HotZone::RightBottom => DrawerCorner::BottomRight,
    }
}

fn drawer_slide(zone: HotZone) -> SlideDir {
    match zone {
        HotZone::TopLeft | HotZone::TopRight => SlideDir::Top,
        HotZone::LeftTop | HotZone::LeftBottom => SlideDir::Left,
        HotZone::RightTop | HotZone::RightBottom => SlideDir::Right,
    }
}

fn ease_value(t: f32, easing: Easing) -> f32 {
    let t = t.clamp(0.0, 1.0);
    match easing {
        Easing::Linear => t,
        Easing::EaseOutCubic => {
            let inverse = 1.0 - t;
            1.0 - inverse * inverse * inverse
        }
        Easing::EaseInOutCubic => {
            if t < 0.5 {
                4.0 * t * t * t
            } else {
                let k = -2.0 * t + 2.0;
                1.0 - (k * k * k) / 2.0
            }
        }
        Easing::EaseOutBack => {
            const C1: f32 = 1.70158;
            const C3: f32 = C1 + 1.0;
            let k = t - 1.0;
            1.0 + C3 * k * k * k + C1 * k * k
        }
    }
}

fn point_in_placement(point: windows::Win32::Foundation::POINT, placement: &Placement) -> bool {
    point.x >= placement.x
        && point.x < placement.x + placement.width
        && point.y >= placement.y
        && point.y < placement.y + placement.height
}

/// Muescas de rueda crudas dentro del drawer (sin el suavizado de scroll de egui).
fn drawer_wheel_notches(ui: &egui::Ui) -> f32 {
    use eframe::egui::{Event, MouseWheelUnit};
    ui.input(|i| {
        i.events
            .iter()
            .filter_map(|event| match event {
                Event::MouseWheel { unit, delta, .. } => match unit {
                    MouseWheelUnit::Line => Some(delta.y),
                    MouseWheelUnit::Point => Some(delta.y / 40.0),
                    MouseWheelUnit::Page => Some(delta.y * 3.0),
                },
                _ => None,
            })
            .sum()
    })
}

pub struct TraypopApp {
    config: Config,
    theme: Theme,
    /// Idioma efectivo de la interfaz y el que usa Windows (para `language = "auto"`).
    lang: Lang,
    system_lang: Lang,
    /// Estado real del inicio automático con Windows (`HKCU\...\Run`).
    autostart: bool,
    config_path: PathBuf,
    hwnd: windows::Win32::Foundation::HWND,
    paused: Arc<AtomicBool>,
    sensors_idle: Arc<AtomicBool>,
    // Servicios de backend (cada uno con su hilo y su canal de instantáneas).
    audio: AudioService,
    audio_snapshot: AudioSnapshot,
    network: NetworkService,
    network_snapshot: NetworkSnapshot,
    telemetry: TelemetryService,
    telemetry_snapshot: TelemetrySnapshot,
    media: MediaService,
    media_snapshot: MediaSnapshot,
    hotzones_service: HotZoneService,
    // Estado de UI.
    panel: Option<PanelKind>,
    drawer: Option<DrawerSession>,
    pending_open: Option<(HotZone, Instant)>,
    calendar_year: i32,
    calendar_month: u32,
    profile_index: Option<usize>,
    installed_fonts: (String, String),
    // Ventana / configuración.
    watcher: Option<ConfigWatcher>,
    reload_due: Option<Instant>,
    last_anchor_check: Instant,
    last_fullscreen_check: Instant,
    last_tray_check: Instant,
    game_hidden: bool,
    backdrop: AcrylicBackdrop,
    placement: Option<Placement>,
    warmup_frames: u8,
    tray: TrayController,
    config_error: Option<String>,
    status_error: Option<String>,
    shut_down: bool,
}

impl TraypopApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        config_path: PathBuf,
        initial: InitialConfig,
    ) -> Result<Self, String> {
        let hwnd = win32::hwnd_from_creation_context(cc)
            .ok_or_else(|| "no se pudo obtener el HWND nativo de la ventana".to_owned())?;
        win32::install_overlay_subclass(hwnd);

        tray::set_app_window(hwnd);

        let pending = initial.config.pending_modules();
        if !pending.is_empty() {
            eprintln!(
                "{APP_NAME}: módulos desconocidos ignorados: {}",
                pending.join(", ")
            );
        }

        let config = initial.config;
        theme::install_fonts(&cc.egui_ctx, &config.theme);
        let installed_fonts = (
            config.theme.font_body.clone(),
            config.theme.font_display.clone(),
        );
        let theme = Theme::from_config(&config.theme);
        let system_lang = locale::cached_system_language();
        let lang = config.ui.language.resolve(system_lang);
        let autostart = autostart::is_enabled();

        let sensors_idle = Arc::new(AtomicBool::new(config.hotzones.enabled));
        let paused = Arc::new(AtomicBool::new(false));
        let audio = AudioService::spawn(
            cc.egui_ctx.clone(),
            config.volume.poll_interval(),
            sensors_idle.clone(),
        );
        let network = NetworkService::spawn(
            cc.egui_ctx.clone(),
            config.network.poll_interval(),
            sensors_idle.clone(),
        );
        let telemetry = TelemetryService::spawn(
            cc.egui_ctx.clone(),
            config.telemetry.poll_interval(),
            config.telemetry.process_poll_interval(),
            config.telemetry.top_processes,
            sensors_idle.clone(),
        );
        let media = MediaService::spawn(
            cc.egui_ctx.clone(),
            config.media.poll_interval(),
            sensors_idle.clone(),
        );
        let hotzones_service = HotZoneService::spawn(
            cc.egui_ctx.clone(),
            config.hotzones.enabled,
            config.hotzones.zones.clone(),
            config.hotzones.thickness,
            paused.clone(),
        );

        let (watcher, status_error) = match config_watcher::watch(&config_path, cc.egui_ctx.clone())
        {
            Ok(watcher) => (Some(watcher), None),
            Err(err) => (
                None,
                Some(format!("Recarga en caliente desactivada: {err}")),
            ),
        };

        let mut tray = TrayController::default();
        let mut backdrop = AcrylicBackdrop::new();
        let mut status_error = status_error;

        win32::configure_window(hwnd, config.window.no_activate);
        win32::apply_overlay_dwm(hwnd);
        let hotzone_mode = config.hotzones.enabled;
        let mut placement = None;
        if hotzone_mode {
            // Modo zonas: la app arranca oculta; el overlay se mostrará al activar una zona.
            win32::set_overlay_visible(hwnd, false);
        } else {
            match win32::place_window(hwnd, &config.window, 0.0) {
                Ok(p) => placement = Some(p),
                Err(err) => {
                    status_error = Some(format!("No se pudo anclar la ventana: {err}"));
                }
            }
            if config.window.acrylic
                && let Some(p) = placement.as_ref()
                && let Err(err) = backdrop.sync(hwnd, p, config.theme.corner_radius)
            {
                backdrop.log_error_once(&err);
                status_error = Some(format!("Acrílico nativo no disponible: {err}"));
            }
        }
        let hide_tray = config.window.hide_tray || config.tray.mode == TrayMode::TraypopOnly;
        if let Err(err) = tray.set_hidden(hide_tray) {
            status_error = Some(format!("No se pudo ocultar la bandeja: {err}"));
        }

        let today = Local::now().date_naive();
        Ok(Self {
            config,
            theme,
            lang,
            system_lang,
            autostart,
            config_path,
            hwnd,
            paused,
            sensors_idle,
            audio,
            audio_snapshot: AudioSnapshot::default(),
            network,
            network_snapshot: NetworkSnapshot::default(),
            telemetry,
            telemetry_snapshot: TelemetrySnapshot::default(),
            media,
            media_snapshot: MediaSnapshot::default(),
            hotzones_service,
            panel: None,
            drawer: None,
            pending_open: None,
            calendar_year: today.year(),
            calendar_month: today.month(),
            profile_index: None,
            installed_fonts,
            watcher,
            reload_due: None,
            last_anchor_check: Instant::now(),
            last_fullscreen_check: Instant::now() - Duration::from_secs(10),
            last_tray_check: Instant::now(),
            game_hidden: false,
            backdrop,
            placement,
            warmup_frames: 4,
            tray,
            config_error: initial.error,
            status_error,
            shut_down: false,
        })
    }

    fn panel_extra(&self) -> f32 {
        self.panel.map(PanelKind::height).unwrap_or(0.0)
    }

    // -----------------------------------------------------------------------
    // Servicios / configuración / ventana
    // -----------------------------------------------------------------------

    fn drain_services(&mut self) {
        if let Some(snapshot) = self.audio.latest_snapshot() {
            self.audio_snapshot = snapshot;
        }
        if let Some(snapshot) = self.network.latest_snapshot() {
            self.network_snapshot = snapshot;
        }
        if let Some(snapshot) = self.telemetry.latest_snapshot() {
            self.telemetry_snapshot = snapshot;
        }
        if let Some(snapshot) = self.media.latest_snapshot() {
            self.media_snapshot = snapshot;
        }
    }

    fn process_watcher(&mut self, ctx: &egui::Context, now: Instant) {
        if let Some(watcher) = &self.watcher {
            let mut saw_event = false;
            while watcher.events.try_recv().is_ok() {
                saw_event = true;
            }
            if saw_event {
                self.reload_due = Some(now + WATCHER_DEBOUNCE);
            }
        }
        if let Some(due) = self.reload_due {
            if now >= due {
                self.reload_due = None;
                self.reload_config(ctx);
            } else {
                ctx.request_repaint_after(due - now);
            }
        }
    }

    fn reload_config(&mut self, ctx: &egui::Context) {
        match config::load_existing(&self.config_path) {
            Ok(new_config) => {
                self.config_error = None;
                self.apply_config(new_config, ctx);
            }
            Err(err) => {
                self.config_error = Some(format!("{}: {err}", self.config_path.display()));
                ctx.request_repaint();
            }
        }
    }

    fn apply_config(&mut self, new_config: Config, ctx: &egui::Context) {
        let new_fonts = (
            new_config.theme.font_body.clone(),
            new_config.theme.font_display.clone(),
        );
        if new_fonts != self.installed_fonts {
            theme::install_fonts(ctx, &new_config.theme);
            self.installed_fonts = new_fonts;
        }

        self.audio.send(AudioCommand::SetPollInterval(
            new_config.volume.poll_interval(),
        ));
        self.network.send(NetworkCommand::SetPollInterval(
            new_config.network.poll_interval(),
        ));
        self.telemetry.send(TelemetryCommand::SetPollInterval(
            new_config.telemetry.poll_interval(),
        ));
        self.telemetry
            .send(TelemetryCommand::SetProcessPollInterval(
                new_config.telemetry.process_poll_interval(),
            ));
        self.telemetry.send(TelemetryCommand::SetTopProcesses(
            new_config.telemetry.top_processes,
        ));
        self.media.send(MediaCommand::SetPollInterval(
            new_config.media.poll_interval(),
        ));

        self.theme = Theme::from_config(&new_config.theme);
        let no_activate = new_config.window.no_activate;
        let hotzones_cfg = new_config.hotzones.clone();
        self.config = new_config;
        self.sync_sensors();
        self.lang = self.config.ui.language.resolve(self.system_lang);
        self.autostart = autostart::is_enabled();
        if let Some(index) = self.profile_index
            && index >= self.config.profiles.len()
        {
            self.profile_index = None;
        }
        self.hotzones_service.configure(
            hotzones_cfg.enabled,
            hotzones_cfg.zones.clone(),
            hotzones_cfg.thickness,
        );
        if !hotzones_cfg.enabled {
            self.pending_open = None;
        }

        win32::configure_window(self.hwnd, no_activate);
        win32::apply_overlay_dwm(self.hwnd);
        if self.drawer.is_some() {
            // El drawer abierto se recoloca/actualiza en el siguiente frame.
            ctx.request_repaint();
        } else if hotzones_cfg.enabled {
            self.panel = None;
            self.pending_open = None;
            self.placement = None;
            self.backdrop.hide();
            win32::set_overlay_visible(self.hwnd, false);
        } else {
            win32::set_overlay_visible(self.hwnd, true);
            self.reposition_window(ctx);
        }
        self.sync_system_tray();
        ctx.request_repaint();
    }

    fn system_tray_hidden(&self) -> bool {
        self.config.window.hide_tray || self.config.tray.mode == TrayMode::TraypopOnly
    }

    /// Aplica el modo de barra de tareas (`traypop + Windows` o `solo traypop`).
    fn sync_system_tray(&mut self) {
        let hide = self.system_tray_hidden();
        if let Err(err) = self.tray.set_hidden(hide) {
            self.status_error = Some(format!("No se pudo ocultar la bandeja: {err}"));
        }
    }

    /// Mantiene la bandeja oculta si Explorer la vuelve a mostrar o la recrea.
    fn maintain_system_tray(&mut self, ctx: &egui::Context, now: Instant) {
        if !self.system_tray_hidden() {
            return;
        }
        if now.duration_since(self.last_tray_check) >= TRAY_CHECK_INTERVAL {
            self.last_tray_check = now;
            self.tray.ensure();
        }
        ctx.request_repaint_after(TRAY_CHECK_INTERVAL);
    }

    fn sync_acrylic(&mut self) {
        if !self.config.window.acrylic {
            return;
        }
        let Some(placement) = self.placement.as_ref() else {
            return;
        };
        if let Err(err) = self
            .backdrop
            .sync(self.hwnd, placement, self.config.theme.corner_radius)
        {
            self.backdrop.log_error_once(&err);
            self.status_error = Some(format!("Acrílico nativo no disponible: {err}"));
        }
    }

    /// Recoloca la ventana con la altura extra del panel abierto (si lo hay) y reancla
    /// el material acrílico. El borde inferior permanece fijo.
    fn reposition_window(&mut self, ctx: &egui::Context) {
        let window = self.config.window.clone();
        let extra = self.panel_extra();
        match win32::place_window(self.hwnd, &window, extra) {
            Ok(placement) => {
                self.placement = Some(placement);
                if window.acrylic {
                    self.sync_acrylic();
                } else {
                    self.backdrop.hide();
                }
            }
            Err(err) => self.status_error = Some(format!("No se pudo anclar la ventana: {err}")),
        }
        ctx.request_repaint();
    }

    // -----------------------------------------------------------------------
    // Hot zones + drawer animado
    // -----------------------------------------------------------------------

    fn poll_hotzones(&mut self, ctx: &egui::Context, now: Instant) {
        if let Some((zone, due)) = self.pending_open {
            if now >= due {
                self.pending_open = None;
                let hz = &self.config.hotzones;
                if hz.enabled
                    && !self.game_hidden
                    && self.drawer.is_none()
                    && hotzones::cursor_in_hotzones(&hz.zones, hz.thickness)
                {
                    self.open_drawer(zone, DrawerSource::HotZone, DrawerScreen::Dashboard, ctx);
                }
            } else {
                ctx.request_repaint_after(due.saturating_duration_since(now));
            }
        }

        if self.drawer.is_none() && self.config.hotzones.enabled && !self.game_hidden {
            if let Some(zone) = self.hotzones_service.latest_event() {
                let delay = Duration::from_millis(self.config.hotzones.open_delay_ms);
                if delay.is_zero() {
                    self.open_drawer(zone, DrawerSource::HotZone, DrawerScreen::Dashboard, ctx);
                } else {
                    self.pending_open = Some((zone, now + delay));
                    ctx.request_repaint_after(delay);
                }
            }
        } else {
            let _ = self.hotzones_service.latest_event();
        }
    }

    // The edge detector stays awake while all data workers wait for commands.
    fn sync_sensors(&self) {
        let idle = self.game_hidden || (self.config.hotzones.enabled && self.drawer.is_none());
        if self.sensors_idle.swap(idle, Ordering::AcqRel) && !idle {
            self.refresh_dashboard_services();
        }
    }

    fn refresh_dashboard_services(&self) {
        self.audio.send(AudioCommand::RefreshDetails);
        self.network.send(NetworkCommand::Refresh);
        self.telemetry.send(TelemetryCommand::Refresh);
        self.media.send(MediaCommand::Refresh);
    }

    fn open_drawer(
        &mut self,
        zone: HotZone,
        source: DrawerSource,
        screen: DrawerScreen,
        ctx: &egui::Context,
    ) {
        if self.game_hidden {
            return;
        }
        if self.panel == Some(PanelKind::Mixer) {
            self.audio.send(AudioCommand::SetDetailsActive(false));
        }
        self.panel = None;
        self.pending_open = None;
        let now = Instant::now();
        self.drawer = Some(DrawerSession {
            zone,
            source,
            screen,
            progress: 0.0,
            closing: false,
            explicit_close: false,
            left_since: None,
            scroll: 0.0,
            content_height: 0.0,
            max_scroll: 0.0,
            opacity: 1.0,
            veil: 0.0,
            reset_order_pending: false,
            applied: None,
            last_frame: now,
        });
        self.sync_sensors();
        self.update_drawer(ctx, now);
        ctx.request_repaint();
    }

    fn open_settings(&mut self, ctx: &egui::Context) {
        if self.drawer.is_some() {
            self.switch_drawer_screen(DrawerScreen::Settings, ctx);
        } else {
            self.open_drawer(
                HotZone::RightTop,
                DrawerSource::Command,
                DrawerScreen::Settings,
                ctx,
            );
        }
    }

    /// Cambia la pantalla del drawer abierto aplicando los efectos laterales:
    /// los detalles de audio (dispositivos y sesiones) sólo se refrescan mientras
    /// está abierta la ficha de Audio.
    fn switch_drawer_screen(&mut self, screen: DrawerScreen, ctx: &egui::Context) {
        let Some(state) = self.drawer.as_mut() else {
            return;
        };
        let old = state.screen;
        if old == screen {
            return;
        }
        let was_audio = old == DrawerScreen::Card(ModuleKind::Audio);
        let is_audio = screen == DrawerScreen::Card(ModuleKind::Audio);
        state.screen = screen;
        state.scroll = 0.0;
        state.closing = false;
        state.left_since = None;
        state.reset_order_pending = false;
        state.last_frame = Instant::now();
        if is_audio && !was_audio {
            self.audio.send(AudioCommand::SetDetailsActive(true));
            self.audio.send(AudioCommand::RefreshDetails);
        } else if was_audio && !is_audio {
            self.audio.send(AudioCommand::SetDetailsActive(false));
        }
        ctx.request_repaint();
    }

    fn deactivate_card_details(&mut self, screen: DrawerScreen) {
        if screen == DrawerScreen::Card(ModuleKind::Audio) {
            self.audio.send(AudioCommand::SetDetailsActive(false));
        }
    }

    fn finish_close_drawer(&mut self, ctx: &egui::Context) {
        self.sync_sensors();
        self.backdrop.hide();
        if self.config.hotzones.enabled {
            self.placement = None;
            win32::set_overlay_visible(self.hwnd, false);
        } else {
            win32::set_overlay_visible(self.hwnd, true);
            self.reposition_window(ctx);
        }
        ctx.request_repaint();
    }

    /// Avanza la animación, recoloca overlay/acrílico y gestiona el autocierre por
    /// salida del ratón. Se llama una vez por frame mientras el drawer existe.
    fn update_drawer(&mut self, ctx: &egui::Context, now: Instant) {
        let Some(mut session) = self.drawer else {
            return;
        };
        let anim = self.config.animation.clone();
        let duration = if anim.enabled && anim.duration_ms > 0 {
            anim.duration_ms as f32 / 1000.0
        } else {
            0.0
        };
        let animated = duration > 0.0;
        let dt = now
            .saturating_duration_since(session.last_frame)
            .as_secs_f32()
            .clamp(0.0, 0.25);
        session.last_frame = now;
        let delta = if animated { dt / duration } else { 1.0 };
        if session.closing {
            session.progress = (session.progress - delta).max(0.0);
            if !animated {
                session.progress = 0.0;
            }
        } else {
            session.progress = (session.progress + delta).min(1.0);
            if !animated {
                session.progress = 1.0;
            }
        }
        if session.closing && session.progress <= 0.0001 {
            self.deactivate_card_details(session.screen);
            self.drawer = None;
            self.finish_close_drawer(ctx);
            return;
        }

        let progress = session.progress.clamp(0.0, 1.0);
        let eased = if animated {
            ease_value(progress, anim.easing)
        } else {
            1.0
        };
        let style = anim.style;

        // Altura deseada según el contenido actual.
        let desired_height = match session.screen {
            DrawerScreen::Dashboard => {
                let modules = drawer::dashboard_modules(
                    &self.config,
                    self.media_snapshot.available,
                    self.media_snapshot.playing,
                );
                56.0 + drawer::dashboard_content_height(&modules, &self.config) + 10.0
            }
            DrawerScreen::Settings => 940.0,
            DrawerScreen::Card(kind) => 56.0 + card_details::card_height(kind, &self.config) + 10.0,
        };
        let max_height = win32::max_drawer_height_points(self.hwnd, self.config.drawer.margin);
        let height = desired_height.min(max_height).max(160.0).min(max_height);
        let geom = match win32::drawer_geometry(
            self.hwnd,
            drawer_corner(session.zone),
            self.config.drawer.width,
            height,
            self.config.drawer.margin,
        ) {
            Ok(geom) => geom,
            Err(err) => {
                self.status_error = Some(format!("No se pudo calcular el panel: {err}"));
                self.drawer = None;
                self.finish_close_drawer(ctx);
                return;
            }
        };

        let mut placement = geom.placement;
        if animated && style.uses_slide() {
            let remaining = 1.0 - eased;
            match drawer_slide(session.zone) {
                SlideDir::Top => {
                    let dist =
                        placement.height as f32 + (placement.y - geom.work_area.top).max(0) as f32;
                    placement.y -= (remaining * dist).round() as i32;
                }
                SlideDir::Left => {
                    let dist =
                        placement.width as f32 + (placement.x - geom.work_area.left).max(0) as f32;
                    placement.x -= (remaining * dist).round() as i32;
                }
                SlideDir::Right => {
                    let dist = (geom.work_area.right - placement.x).max(0) as f32;
                    placement.x += (remaining * dist).round() as i32;
                }
            }
        }

        if progress > 0.0001 && session.applied != Some(placement) {
            if let Err(err) = win32::apply_placement(self.hwnd, &placement, true) {
                self.status_error = Some(format!("No se pudo colocar el panel: {err}"));
            } else {
                session.applied = Some(placement);
            }
        }
        let fade = animated && style.uses_fade();
        session.opacity = if fade { eased.clamp(0.0, 1.0) } else { 1.0 };

        // Relevo suave al acrílico nativo: el helper (que no puede fundirse con el overlay)
        // entra cuando el fundido ya está avanzado y, desde ese momento, el velo oscuro del
        // overlay se desvanece poco a poco hasta dejar ver el acrílico (sin salto brusco).
        const HANDOFF_START: f32 = 0.6;
        let helper_allowed = if fade {
            progress >= HANDOFF_START
        } else {
            true
        };
        let helper_visible = self.config.window.acrylic && helper_allowed && progress > 0.0001;
        if helper_visible {
            if let Err(err) =
                self.backdrop
                    .sync(self.hwnd, &placement, self.config.theme.corner_radius)
            {
                self.backdrop.log_error_once(&err);
                self.status_error = Some(format!("Acrílico nativo no disponible: {err}"));
            }
        } else {
            self.backdrop.hide();
        }
        session.veil = if fade && helper_visible {
            let t = ((progress - HANDOFF_START) / (1.0 - HANDOFF_START)).clamp(0.0, 1.0);
            let smooth = t * t * (3.0 - 2.0 * t);
            1.0 - smooth
        } else {
            0.0
        };

        // Autocierre: sólo para aperturas provocadas por una zona, en el dashboard, sin
        // el pin activo y una vez terminada la animación de apertura.
        let auto_close = session.source == DrawerSource::HotZone
            && session.screen == DrawerScreen::Dashboard
            && !self.config.drawer.pinned
            && self.config.hotzones.enabled
            && !self.game_hidden;
        if session.closing && !session.explicit_close && auto_close {
            // Si el ratón vuelve a entrar durante el cierre automático, se cancela.
            let pointer = hotzones::pointer_position();
            let inside_window = pointer.is_some_and(|p| point_in_placement(p, &placement));
            let inside_zone = hotzones::cursor_in_hotzones(
                &self.config.hotzones.zones,
                self.config.hotzones.thickness,
            );
            if inside_window || inside_zone {
                session.closing = false;
                session.left_since = None;
            }
        }
        if !session.closing && progress >= 0.999 && auto_close {
            let pointer = hotzones::pointer_position();
            let inside_window = pointer.is_some_and(|p| point_in_placement(p, &placement));
            let inside_zone = hotzones::cursor_in_hotzones(
                &self.config.hotzones.zones,
                self.config.hotzones.thickness,
            );
            if inside_window || inside_zone {
                session.left_since = None;
            } else {
                let start = *session.left_since.get_or_insert(now);
                if now.duration_since(start)
                    >= Duration::from_millis(self.config.hotzones.close_delay_ms)
                {
                    session.closing = true;
                    session.left_since = None;
                }
            }
        } else {
            session.left_since = None;
        }

        self.drawer = Some(session);
        if session.closing || progress < 0.999 {
            // Animación en curso: repintado continuo; el vsync de OpenGL marca el ritmo
            // (sin temporizador de 16 ms, que descuadra frames en pantallas de 60/144/360 Hz).
            ctx.request_repaint();
        } else if auto_close && let Some(start) = session.left_since {
            // Despertar justo al vencer el retardo de autocierre (sin sondear a 25 fps).
            let elapsed = now.saturating_duration_since(start);
            let wait =
                Duration::from_millis(self.config.hotzones.close_delay_ms).saturating_sub(elapsed);
            ctx.request_repaint_after(wait.max(Duration::from_millis(1)));
        } else {
            // En reposo: los snapshots de los workers y los eventos de puntero ya
            // despiertan a egui; este respaldo de 200 ms sólo cubre el caso de que se
            // pierda el evento de salida del ratón o de que el reloj deba avanzar.
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    }

    fn apply_dashboard_actions(
        &mut self,
        actions: drawer::DashboardActions,
        ctx: &egui::Context,
    ) -> f32 {
        if let Some(ip) = actions.copy_ip
            && let Err(err) = clipboard::copy_text(&ip)
        {
            self.status_error = Some(format!("Portapapeles: {err}"));
        }
        if let Some(volume) = actions.set_master {
            self.audio.send(AudioCommand::SetVolume(volume));
        }
        if actions.toggle_mute {
            self.audio.send(AudioCommand::ToggleMute);
        }
        if actions.media_previous {
            self.media.send(MediaCommand::Previous);
        }
        if actions.media_play_pause {
            self.media.send(MediaCommand::PlayPause);
        }
        if actions.media_next {
            self.media.send(MediaCommand::Next);
        }
        if let Some(index) = actions.apply_profile {
            self.apply_profile(index, ctx);
        }
        actions.content_height
    }

    fn save_ui_settings(&mut self) {
        if let Err(err) = config::save_ui_overrides(&self.config_path, &self.config) {
            self.status_error = Some(format!("No se pudieron guardar los ajustes: {err}"));
        }
    }

    /// Aplica las acciones de la ficha de una caja (doble clic en la caja).
    fn apply_card_actions(&mut self, actions: card_details::CardActions, ctx: &egui::Context) {
        let mut persist = false;
        if let Some(ip) = actions.copy_ip
            && let Err(err) = clipboard::copy_text(&ip)
        {
            self.status_error = Some(format!("Portapapeles: {err}"));
        }
        if actions.toggle_network_details {
            self.config.cards.network_details = !self.config.cards.network_details;
            persist = true;
        }
        // --- Audio ---
        if let Some(volume) = actions.set_master {
            self.audio.send(AudioCommand::SetVolume(volume));
        }
        if actions.toggle_mute {
            self.audio.send(AudioCommand::ToggleMute);
        }
        for (session_id, volume) in actions.session_volume {
            self.audio
                .send(AudioCommand::SetSessionVolume { session_id, volume });
        }
        for session_id in actions.toggle_session_mute {
            let muted = self
                .audio_snapshot
                .sessions
                .iter()
                .find(|session| session.id == session_id)
                .map(|session| !session.muted)
                .unwrap_or(true);
            self.audio
                .send(AudioCommand::SetSessionMute { session_id, muted });
        }
        if let Some(query) = actions.set_output {
            self.audio.send(AudioCommand::SetDefaultDevice {
                flow: AudioFlow::Render,
                query,
            });
        }
        if let Some(query) = actions.set_input {
            self.audio.send(AudioCommand::SetDefaultDevice {
                flow: AudioFlow::Capture,
                query,
            });
        }
        // --- Rendimiento ---
        if let Some(metric) = actions.toggle_metric {
            let current = self.config.telemetry.metrics.clone();
            let mut next: Vec<String> = ["cpu", "ram", "gpu", "vram"]
                .iter()
                .filter(|key| {
                    if **key == metric {
                        !current.iter().any(|m| m == *key)
                    } else {
                        current.iter().any(|m| m == *key)
                    }
                })
                .map(|key| (*key).to_owned())
                .collect();
            if next.is_empty() {
                // Al menos una métrica debe quedar en la caja.
                next.push(metric.to_owned());
            }
            if next != current {
                self.config.telemetry.metrics = next;
                persist = true;
            }
        }
        if let Some(pid) = actions.kill_pid {
            self.telemetry.send(TelemetryCommand::KillProcess(pid));
        }
        // --- Reloj ---
        if let Some(fmt) = actions.set_clock_format
            && self.config.clock.format != fmt
        {
            self.config.clock.format = fmt.to_owned();
            persist = true;
        }
        if actions.toggle_show_date {
            self.config.clock.show_date = !self.config.clock.show_date;
            persist = true;
        }
        if actions.toggle_show_week {
            self.config.clock.show_week = !self.config.clock.show_week;
            persist = true;
        }
        if actions.cal_prev {
            self.shift_calendar_month(-1);
        }
        if actions.cal_next {
            self.shift_calendar_month(1);
        }
        if actions.cal_today {
            let today = Local::now().date_naive();
            self.calendar_year = today.year();
            self.calendar_month = today.month();
        }
        // --- Multimedia ---
        if actions.media_previous {
            self.media.send(MediaCommand::Previous);
        }
        if actions.media_play_pause {
            self.media.send(MediaCommand::PlayPause);
        }
        if actions.media_next {
            self.media.send(MediaCommand::Next);
        }
        if actions.toggle_show_when_paused {
            self.config.media.show_when_paused = !self.config.media.show_when_paused;
            persist = true;
        }
        // --- Perfiles ---
        if let Some(index) = actions.apply_profile {
            self.apply_profile(index, ctx);
        }
        if persist {
            self.save_ui_settings();
            ctx.request_repaint();
        }
    }

    fn apply_settings_actions(&mut self, actions: SettingsActions, ctx: &egui::Context) {
        let mut persist = false;
        let mut hotzones_changed = false;
        let mut order_changed = false;

        if let Some(language) = actions.set_language
            && language != self.config.ui.language
        {
            self.config.ui.language = language;
            self.lang = language.resolve(self.system_lang);
            persist = true;
        }
        if let Some(mode) = actions.set_tray_mode {
            let mut changed = false;
            if self.config.tray.mode != mode {
                self.config.tray.mode = mode;
                changed = true;
            }
            // `[window] hide_tray` (barra clásica) es la otra vía para ocultar la
            // bandeja; al elegir "TrayPop + Windows" se desactiva también.
            if mode == TrayMode::Both && self.config.window.hide_tray {
                self.config.window.hide_tray = false;
                changed = true;
            }
            if changed {
                self.sync_system_tray();
                persist = true;
            }
        }
        if actions.toggle_autostart {
            let target = !self.autostart;
            match autostart::set_enabled(target) {
                Ok(()) => {
                    self.autostart = autostart::is_enabled();
                    if self.autostart != target {
                        self.status_error =
                            Some("Autostart: the registry entry did not stick".to_owned());
                    }
                }
                Err(err) => self.status_error = Some(format!("Autostart: {err}")),
            }
            ctx.request_repaint();
        }

        if actions.reset_order {
            if let Some(state) = self.drawer.as_mut() {
                state.reset_order_pending = true;
            }
            ctx.request_repaint();
        }
        if actions.cancel_reset {
            if let Some(state) = self.drawer.as_mut() {
                state.reset_order_pending = false;
            }
            ctx.request_repaint();
        }
        if actions.confirm_reset {
            if let Some(state) = self.drawer.as_mut() {
                state.reset_order_pending = false;
            }
            let default_order: Vec<String> = ModuleKind::ALL
                .iter()
                .map(|module| module.key().to_owned())
                .collect();
            if self.config.modules.order != default_order {
                self.config.modules.order = default_order;
                persist = true;
            }
            ctx.request_repaint();
        }

        if actions.toggle_hotzones {
            let enabling = !self.config.hotzones.enabled;
            if enabling && self.config.hotzones.zones.is_empty() {
                self.status_error =
                    Some("Añade al menos una zona antes de activar las zonas".to_owned());
            } else {
                self.config.hotzones.enabled = enabling;
                persist = true;
                hotzones_changed = true;
                if !enabling {
                    self.pending_open = None;
                }
            }
        }
        if let Some(zone) = actions.toggle_zone {
            if let Some(position) = self.config.hotzones.zones.iter().position(|z| *z == zone) {
                if self.config.hotzones.zones.len() > 1 || !self.config.hotzones.enabled {
                    self.config.hotzones.zones.remove(position);
                    persist = true;
                    hotzones_changed = true;
                } else {
                    self.status_error = Some(
                        "No puedes quitar la última zona mientras las zonas estén activas"
                            .to_owned(),
                    );
                }
            } else {
                self.config.hotzones.zones.push(zone);
                persist = true;
                hotzones_changed = true;
            }
        }
        if let Some(thickness) = actions.set_thickness {
            self.config.hotzones.thickness = thickness.clamp(1.0, 40.0);
            persist = true;
            hotzones_changed = true;
        }
        if actions.toggle_animation {
            self.config.animation.enabled = !self.config.animation.enabled;
            persist = true;
        }
        if let Some(duration) = actions.set_duration_ms {
            self.config.animation.duration_ms = u64::from(duration).min(2000);
            persist = true;
        }
        if let Some(style) = actions.set_style {
            self.config.animation.style = style;
            persist = true;
        }
        if let Some(easing) = actions.set_easing {
            self.config.animation.easing = easing;
            persist = true;
        }

        let mut modules = self.config.effective_modules();
        if let Some(index) = actions.move_up
            && index > 0
            && index < modules.len()
        {
            modules.swap(index, index - 1);
            order_changed = true;
        }
        if let Some(index) = actions.move_down
            && index + 1 < modules.len()
        {
            modules.swap(index, index + 1);
            order_changed = true;
        }
        if let Some(index) = actions.remove_index
            && index < modules.len()
            && modules.len() > 1
        {
            modules.remove(index);
            order_changed = true;
        }
        if let Some(module) = actions.add_module
            && !modules.contains(&module)
        {
            modules.push(module);
            order_changed = true;
        }
        if order_changed {
            self.config.modules.order = modules.iter().map(|m| m.key().to_owned()).collect();
            persist = true;
        }

        if hotzones_changed {
            let hz = &self.config.hotzones;
            self.hotzones_service
                .configure(hz.enabled, hz.zones.clone(), hz.thickness);
        }
        if persist {
            if let Err(err) = config::save_ui_overrides(&self.config_path, &self.config) {
                self.status_error = Some(format!("No se pudieron guardar los ajustes: {err}"));
            }
            ctx.request_repaint();
        }
    }

    fn draw_drawer(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(session) = self.drawer else {
            return;
        };
        if session.progress <= 0.0001 {
            return;
        }
        let full = ui.max_rect();
        let theme = self.theme.clone();

        // Fundido global del contenido egui (el fondo y todos los widgets).
        ui.multiply_opacity(session.opacity.clamp(0.0, 1.0));

        let painter = ui.painter().clone();
        let acrylic_active = self.config.window.acrylic && self.backdrop.is_visible();
        let panel_radius = theme.effective_corner_radius(acrylic_active);
        let panel_corner = theme.panel_radius_for(panel_radius);
        if acrylic_active {
            painter.rect_filled(full, panel_corner, theme.panel_fill(true));
            if session.veil > 0.002 {
                // Relevo suave del fundido: el fondo sólido se desvanece sobre el acrílico
                // que ya está visible debajo, en vez de saltar de golpe al terminar.
                let base = theme.panel_fill(false);
                let [r, g, b, a] = base.to_srgba_unmultiplied();
                let alpha = ((a as f32) * session.veil.clamp(0.0, 1.0)).round() as u8;
                painter.rect_filled(
                    full,
                    panel_corner,
                    Color32::from_rgba_unmultiplied(r, g, b, alpha),
                );
            }
        } else {
            painter.rect_filled(full, panel_corner, theme.panel_fill(false));
        }
        painter.rect_stroke(
            full.shrink(0.5),
            panel_corner,
            Stroke::new(1.0, theme.border),
            StrokeKind::Inside,
        );

        let lang = self.lang;
        let (title, subtitle, show_settings, show_back) = match session.screen {
            DrawerScreen::Dashboard => (
                "traypop",
                format!(
                    "{} · {}",
                    session.zone.label(lang),
                    tr(
                        lang,
                        "doble clic en una caja: opciones",
                        "double-click a box: options"
                    )
                ),
                true,
                false,
            ),
            DrawerScreen::Settings => (
                tr(lang, "Configuración", "Settings"),
                tr(
                    lang,
                    "Zonas, animación y boxs · se guarda al instante",
                    "Zones, animation and boxes · saved instantly",
                )
                .to_owned(),
                false,
                true,
            ),
            DrawerScreen::Card(kind) => (
                kind.label(lang),
                card_details::subtitle(kind, lang).to_owned(),
                false,
                true,
            ),
        };
        let pinned = self.config.drawer.pinned;
        let header = drawer::shell(
            ui,
            full,
            &theme,
            lang,
            title,
            &subtitle,
            show_settings,
            show_back,
            pinned,
        );
        let content_rect = header.content;

        if header.close
            && let Some(state) = self.drawer.as_mut()
        {
            state.closing = true;
            state.explicit_close = true;
            state.left_since = None;
            state.last_frame = Instant::now();
            ctx.request_repaint();
        }
        if header.pin {
            // El pin mantiene el panel abierto aunque el ratón salga (se guarda en el sidecar).
            self.config.drawer.pinned = !self.config.drawer.pinned;
            if let Some(state) = self.drawer.as_mut() {
                state.left_since = None;
            }
            self.save_ui_settings();
            ctx.request_repaint();
        }
        if header.settings {
            self.switch_drawer_screen(DrawerScreen::Settings, ctx);
        }
        if header.back {
            self.switch_drawer_screen(DrawerScreen::Dashboard, ctx);
        }

        // Rueda del ratón para desplazar el contenido si no cabe.
        let pointer_in_content = ui.input(|i| {
            i.pointer
                .hover_pos()
                .is_some_and(|p| content_rect.contains(p))
        });
        if pointer_in_content
            && self
                .drawer
                .as_ref()
                .is_some_and(|state| state.max_scroll > 0.5)
        {
            let notches = drawer_wheel_notches(ui);
            if notches.abs() > 0.001
                && let Some(state) = self.drawer.as_mut()
            {
                let max = state.max_scroll;
                state.scroll = (state.scroll - notches * 36.0).clamp(0.0, max);
            }
        }

        let Some(state) = self.drawer else {
            return;
        };
        let mut content_ui = ui.new_child(egui::UiBuilder::new().max_rect(content_rect));
        content_ui.set_clip_rect(content_rect);

        let mut open_card: Option<ModuleKind> = None;
        let content_height = match state.screen {
            DrawerScreen::Dashboard => {
                let actions = {
                    let data = drawer::DrawerData {
                        audio: &self.audio_snapshot,
                        network: &self.network_snapshot,
                        telemetry: &self.telemetry_snapshot,
                        media: &self.media_snapshot,
                    };
                    drawer::show_dashboard(
                        &mut content_ui,
                        content_rect,
                        &theme,
                        self.lang,
                        &self.config,
                        &data,
                        state.scroll,
                        self.profile_index,
                    )
                };
                open_card = actions.open_card;
                self.apply_dashboard_actions(actions, ctx)
            }
            DrawerScreen::Settings => {
                let actions = settings::show(
                    &mut content_ui,
                    content_rect,
                    &theme,
                    self.lang,
                    &self.config,
                    state.scroll,
                    self.autostart,
                    state.reset_order_pending,
                );
                let height = actions.content_height;
                self.apply_settings_actions(actions, ctx);
                height
            }
            DrawerScreen::Card(kind) => {
                let actions = {
                    let data = card_details::CardData {
                        audio: &self.audio_snapshot,
                        network: &self.network_snapshot,
                        telemetry: &self.telemetry_snapshot,
                        media: &self.media_snapshot,
                    };
                    card_details::show(
                        &mut content_ui,
                        content_rect,
                        &theme,
                        self.lang,
                        kind,
                        &self.config,
                        &data,
                        state.scroll,
                        self.calendar_year,
                        self.calendar_month,
                        self.profile_index,
                    )
                };
                let height = actions.content_height;
                self.apply_card_actions(actions, ctx);
                height
            }
        };

        if let Some(current) = self.drawer.as_mut() {
            let max_scroll = (content_height - content_rect.height()).max(0.0);
            current.content_height = content_height;
            current.max_scroll = max_scroll;
            current.scroll = current.scroll.clamp(0.0, max_scroll);
        }

        // Doble clic en una caja: abrir su ficha ampliada.
        if let Some(kind) = open_card {
            self.switch_drawer_screen(DrawerScreen::Card(kind), ctx);
        }

        let secondary = ctx.input(|i| {
            i.pointer.button_clicked(PointerButton::Secondary)
                && i.pointer
                    .interact_pos()
                    .is_some_and(|pointer| full.contains(pointer))
        });
        if secondary {
            self.handle_context_menu(ctx);
        }
    }

    fn maintain_anchor(&mut self, ctx: &egui::Context, now: Instant) {
        if now.duration_since(self.last_anchor_check) < ANCHOR_CHECK_INTERVAL {
            return;
        }
        self.last_anchor_check = now;
        let extra = self.panel_extra();
        let mut moved = false;
        if !win32::placement_is_current(self.hwnd, &self.config.window, extra) {
            match win32::place_window(self.hwnd, &self.config.window, extra) {
                Ok(placement) => self.placement = Some(placement),
                Err(err) => self.status_error = Some(format!("No se pudo reanclar: {err}")),
            }
            moved = true;
        }
        if self.config.window.acrylic {
            self.sync_acrylic();
        }
        if moved {
            ctx.request_repaint();
        }
    }

    fn fullscreen_interval(&self) -> Duration {
        Duration::from_millis(self.config.behavior.fullscreen_check_ms)
    }

    /// Modo juego: oculta el overlay + acrílico y pausa los workers mientras haya una
    /// app en pantalla completa en primer plano.
    fn maintain_fullscreen(&mut self, ctx: &egui::Context, now: Instant) {
        if !self.config.behavior.pause_on_fullscreen {
            if self.game_hidden {
                self.set_game_hidden(false, ctx);
            }
            return;
        }
        let interval = self.fullscreen_interval();
        if now.duration_since(self.last_fullscreen_check) < interval {
            return;
        }
        self.last_fullscreen_check = now;
        let fullscreen = foreground::is_fullscreen_app_foreground();
        if fullscreen != self.game_hidden {
            self.set_game_hidden(fullscreen, ctx);
        }
        if self.game_hidden {
            ctx.request_repaint_after(interval);
        }
    }

    fn set_game_hidden(&mut self, hidden: bool, ctx: &egui::Context) {
        if hidden == self.game_hidden {
            return;
        }
        self.game_hidden = hidden;
        self.sync_sensors();
        if hidden {
            self.paused.store(true, Ordering::SeqCst);
            if let Some(state) = self.drawer {
                self.deactivate_card_details(state.screen);
            }
            self.drawer = None;
            self.pending_open = None;
            self.backdrop.hide();
            win32::set_overlay_visible(self.hwnd, false);
            ctx.request_repaint_after(self.fullscreen_interval());
        } else {
            self.paused.store(false, Ordering::SeqCst);
            if self.config.hotzones.enabled {
                // Modo zonas: se queda oculta hasta que el ratón entre en una zona.
                self.backdrop.hide();
                self.placement = None;
                win32::set_overlay_visible(self.hwnd, false);
            } else {
                win32::set_overlay_visible(self.hwnd, true);
                self.reposition_window(ctx);
            }

            if self.panel == Some(PanelKind::Mixer) {
                self.audio.send(AudioCommand::SetDetailsActive(true));
            }
            ctx.request_repaint();
        }
    }

    fn toggle_panel(&mut self, kind: PanelKind, ctx: &egui::Context) {
        if self.panel == Some(kind) {
            self.close_panel(ctx);
            return;
        }
        if self.panel == Some(PanelKind::Mixer) {
            self.audio.send(AudioCommand::SetDetailsActive(false));
        }
        self.panel = Some(kind);
        match kind {
            PanelKind::Mixer => {
                self.audio.send(AudioCommand::SetDetailsActive(true));
                self.audio.send(AudioCommand::RefreshDetails);
            }
            PanelKind::Network => self.network.send(NetworkCommand::Refresh),
            PanelKind::Telemetry => self.telemetry.send(TelemetryCommand::Refresh),
            PanelKind::Media => self.media.send(MediaCommand::Refresh),
            PanelKind::Calendar => {
                let today = Local::now().date_naive();
                self.calendar_year = today.year();
                self.calendar_month = today.month();
            }
        }
        self.reposition_window(ctx);
    }

    fn close_panel(&mut self, ctx: &egui::Context) {
        if self.panel == Some(PanelKind::Mixer) {
            self.audio.send(AudioCommand::SetDetailsActive(false));
        }
        self.panel = None;
        self.reposition_window(ctx);
    }

    fn shift_calendar_month(&mut self, delta: i32) {
        let zero_based = self.calendar_month.saturating_sub(1) as i32 + delta;
        let year_delta = zero_based.div_euclid(12);
        let month = zero_based.rem_euclid(12) + 1;
        self.calendar_year += year_delta;
        self.calendar_month = month as u32;
    }

    fn cycle_profile(&mut self, ctx: &egui::Context) {
        if self.config.profiles.is_empty() {
            return;
        }
        let next = match self.profile_index {
            Some(index) if index + 1 < self.config.profiles.len() => index + 1,
            _ => 0,
        };
        self.apply_profile(next, ctx);
    }

    fn apply_profile(&mut self, index: usize, ctx: &egui::Context) {
        let Some(profile) = self.config.profiles.get(index).cloned() else {
            return;
        };
        self.profile_index = Some(index);
        if let Some(query) = profile.output_device.clone() {
            self.audio.send(AudioCommand::SetDefaultDevice {
                flow: AudioFlow::Render,
                query,
            });
        }
        if let Some(query) = profile.input_device.clone() {
            self.audio.send(AudioCommand::SetDefaultDevice {
                flow: AudioFlow::Capture,
                query,
            });
        }
        if let Some(volume) = profile.volume {
            self.audio.send(AudioCommand::SetVolume(volume));
        }
        let mut errors = Vec::new();
        if profile.refresh_hz != 0
            && let Err(err) = display::set_refresh_rate(profile.refresh_hz)
        {
            errors.push(format!("pantalla: {err}"));
        }
        if errors.is_empty() {
            self.status_error = None;
        } else {
            self.status_error = Some(format!("Perfil «{}»: {}", profile.name, errors.join("; ")));
        }
        ctx.request_repaint();
    }

    fn handle_context_menu(&mut self, ctx: &egui::Context) {
        match win32::show_context_menu(self.hwnd, self.lang) {
            Some(MenuAction::ReloadConfig) => self.reload_config(ctx),
            Some(MenuAction::OpenConfig) => win32::open_in_notepad(&self.config_path),
            Some(MenuAction::Configure) => self.open_settings(ctx),
            Some(MenuAction::Quit) => {
                self.tray.restore();
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            None => {}
        }
    }

    fn shutdown(&mut self) {
        if self.shut_down {
            return;
        }
        self.shut_down = true;
        self.paused.store(true, Ordering::SeqCst);
        self.backdrop.hide();
        self.tray.restore();
        tray::clear_app_window();
        tray::uninstall_console_handler();
    }

    fn schedule_next_frame(&self, ctx: &egui::Context, now: Instant) {
        let mut delay = ANCHOR_CHECK_INTERVAL;
        if self.config.behavior.pause_on_fullscreen {
            delay = delay.min(self.fullscreen_interval());
        }
        if let Some(due) = self.reload_due {
            delay = delay.min(due.saturating_duration_since(now));
        }
        let clock_delay = next_clock_delay(&Local::now(), self.config.clock.has_seconds());
        delay = delay.min(clock_delay);
        ctx.request_repaint_after(delay.max(Duration::from_millis(10)));
    }

    // -----------------------------------------------------------------------
    // Pintura
    // -----------------------------------------------------------------------

    fn draw(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let full = ui.max_rect();
        let painter = ui.painter().clone();
        let theme = self.theme.clone();
        let acrylic_active = self.config.window.acrylic && self.backdrop.is_visible();
        let panel_radius = theme.effective_corner_radius(acrylic_active);
        let panel_corner = theme.panel_radius_for(panel_radius);

        let bar_height = self.config.window.height.min(full.height());
        let bar_rect = Rect::from_min_size(
            pos2(full.left(), full.bottom() - bar_height),
            vec2(full.width(), bar_height),
        );
        let extra = self.panel_extra();
        let panel_ready = self.panel.is_some()
            && extra > 0.0
            && full.height() + 1.5 >= self.config.window.height + extra;

        if panel_ready {
            painter.rect_filled(full, panel_corner, theme.panel_fill(acrylic_active));
            painter.rect_stroke(
                full.shrink(0.5),
                panel_corner,
                Stroke::new(1.0, theme.border),
                StrokeKind::Inside,
            );
            let panel_rect = Rect::from_min_max(full.min, pos2(full.right(), bar_rect.top()));
            self.draw_panel(ui, panel_rect, &theme, ctx);
        } else {
            // Sin panel (o mientras el SO aplica el nuevo tamaño): sólo la barra.
            painter.rect_filled(bar_rect, panel_corner, theme.panel_fill(acrylic_active));
            painter.rect_stroke(
                bar_rect.shrink(0.5),
                panel_corner,
                Stroke::new(1.0, theme.border),
                StrokeKind::Inside,
            );
        }

        self.draw_bar(ui, bar_rect, &theme, panel_radius, ctx);

        // Aviso discreto de error de configuración / estado.
        if self.config_error.is_some() || self.status_error.is_some() {
            painter.circle_filled(
                pos2(bar_rect.right() - 19.0, bar_rect.top() + 10.0),
                2.4,
                Color32::from_rgb(0xFF, 0xB4, 0x54),
            );
        }

        // Clic derecho en cualquier punto de la ventana -> menú contextual nativo.
        let secondary = ctx.input(|i| {
            i.pointer.button_clicked(PointerButton::Secondary)
                && i.pointer
                    .interact_pos()
                    .is_some_and(|pointer| full.contains(pointer))
        });
        if secondary {
            self.handle_context_menu(ctx);
        }
    }

    fn draw_panel(
        &mut self,
        ui: &mut egui::Ui,
        panel_rect: Rect,
        theme: &Theme,
        ctx: &egui::Context,
    ) {
        let Some(kind) = self.panel else {
            return;
        };
        let lang = self.lang;
        let close;
        match kind {
            PanelKind::Mixer => {
                let (c, actions) =
                    panels::mixer::show(ui, panel_rect, theme, lang, &self.audio_snapshot);
                close = c;
                for (session_id, volume) in actions.session_volume {
                    self.audio
                        .send(AudioCommand::SetSessionVolume { session_id, volume });
                }
                for session_id in actions.toggle_session_mute {
                    let muted = self
                        .audio_snapshot
                        .sessions
                        .iter()
                        .find(|session| session.id == session_id)
                        .map(|session| !session.muted)
                        .unwrap_or(true);
                    self.audio
                        .send(AudioCommand::SetSessionMute { session_id, muted });
                }
                if let Some(query) = actions.set_output {
                    self.audio.send(AudioCommand::SetDefaultDevice {
                        flow: AudioFlow::Render,
                        query,
                    });
                }
                if let Some(query) = actions.set_input {
                    self.audio.send(AudioCommand::SetDefaultDevice {
                        flow: AudioFlow::Capture,
                        query,
                    });
                }
            }
            PanelKind::Network => {
                let (c, actions) =
                    panels::network::show(ui, panel_rect, theme, lang, &self.network_snapshot);
                close = c;
                if let Some(ip) = actions.copy_ip
                    && let Err(err) = clipboard::copy_text(&ip)
                {
                    self.status_error = Some(format!("Portapapeles: {err}"));
                }
            }
            PanelKind::Calendar => {
                let today = Local::now().date_naive();
                let (c, actions) = panels::calendar::show(
                    ui,
                    panel_rect,
                    theme,
                    lang,
                    today,
                    self.calendar_year,
                    self.calendar_month,
                );
                close = c;
                if actions.prev_month {
                    self.shift_calendar_month(-1);
                }
                if actions.next_month {
                    self.shift_calendar_month(1);
                }
                if actions.go_today {
                    self.calendar_year = today.year();
                    self.calendar_month = today.month();
                }
            }
            PanelKind::Telemetry => {
                let (c, actions) =
                    panels::telemetry::show(ui, panel_rect, theme, lang, &self.telemetry_snapshot);
                close = c;
                if let Some(pid) = actions.kill_pid {
                    self.telemetry.send(TelemetryCommand::KillProcess(pid));
                }
            }
            PanelKind::Media => {
                let (c, actions) =
                    panels::media::show(ui, panel_rect, theme, lang, &self.media_snapshot);
                close = c;
                if actions.previous {
                    self.media.send(MediaCommand::Previous);
                }
                if actions.play_pause {
                    self.media.send(MediaCommand::PlayPause);
                }
                if actions.next {
                    self.media.send(MediaCommand::Next);
                }
            }
        }
        if close {
            self.close_panel(ctx);
        }
    }

    fn draw_bar(
        &mut self,
        ui: &mut egui::Ui,
        bar_rect: Rect,
        theme: &Theme,
        panel_radius: f32,
        ctx: &egui::Context,
    ) {
        let painter = ui.painter().clone();
        let pad = vec2(theme.padding_x, theme.padding_y);
        let content = bar_rect.shrink2(pad);

        let modules: Vec<ModuleKind> = self
            .config
            .effective_modules()
            .into_iter()
            .filter(|module| match module {
                ModuleKind::Media => self.media_snapshot.available,
                ModuleKind::Profiles => !self.config.profiles.is_empty(),
                _ => true,
            })
            .collect();
        if modules.is_empty() {
            return;
        }
        let total_weight: f32 = modules.iter().map(|m| m.weight()).sum();
        let now_local = Local::now();
        let lang = self.lang;
        let half_gap = theme.module_gap * 0.5;
        let mut x = content.left();

        for (index, module) in modules.iter().enumerate() {
            let width = if index + 1 == modules.len() {
                (content.right() - x).max(1.0)
            } else {
                content.width() * module.weight() / total_weight
            };

            if index > 0 && theme.module_gap >= 1.0 {
                let center_y = content.center().y;
                painter.line_segment(
                    [pos2(x, center_y - 12.0), pos2(x, center_y + 12.0)],
                    Stroke::new(1.0, Theme::with_alpha(theme.text, 0.08)),
                );
            }

            let rect = Rect::from_min_size(
                pos2(x + half_gap, content.top()),
                vec2((width - theme.module_gap).max(1.0), content.height()),
            );

            match module {
                ModuleKind::Audio => {
                    let actions = volume::show(
                        ui,
                        rect,
                        panel_radius,
                        theme,
                        &self.config.volume,
                        &self.audio_snapshot,
                    );
                    if actions.toggle_mute {
                        self.audio.send(AudioCommand::ToggleMute);
                    }
                    if let Some(value) = actions.set_volume {
                        self.audio.send(AudioCommand::SetVolume(value));
                    }
                    if actions.adjust.abs() > f32::EPSILON {
                        self.audio.send(AudioCommand::Adjust(actions.adjust));
                    }
                    if actions.toggle_panel {
                        self.toggle_panel(PanelKind::Mixer, ctx);
                    }
                }
                ModuleKind::Clock => {
                    let response = clock::show(
                        ui,
                        rect,
                        panel_radius,
                        theme,
                        lang,
                        &self.config.clock,
                        &now_local,
                    );
                    if response.clicked() {
                        self.toggle_panel(PanelKind::Calendar, ctx);
                    }
                }
                ModuleKind::Network => {
                    if network_module::show(
                        ui,
                        rect,
                        panel_radius,
                        theme,
                        lang,
                        &self.network_snapshot,
                    ) {
                        self.toggle_panel(PanelKind::Network, ctx);
                    }
                }
                ModuleKind::Telemetry => {
                    if telemetry_module::show(
                        ui,
                        rect,
                        panel_radius,
                        theme,
                        &self.config.telemetry,
                        &self.telemetry_snapshot,
                    ) {
                        self.toggle_panel(PanelKind::Telemetry, ctx);
                    }
                }
                ModuleKind::Media => {
                    if media_module::show(ui, rect, panel_radius, theme, lang, &self.media_snapshot)
                    {
                        self.toggle_panel(PanelKind::Media, ctx);
                    }
                }
                ModuleKind::Profiles => {
                    if profiles_module::show(
                        ui,
                        rect,
                        panel_radius,
                        theme,
                        lang,
                        &self.config.profiles,
                        self.profile_index,
                    ) {
                        self.cycle_profile(ctx);
                    }
                }
            }

            x += width;
        }
    }
}

impl eframe::App for TraypopApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // eframe lo invoca antes de `ui` y también mientras la ventana está oculta.
        let now = Instant::now();
        self.process_watcher(ctx, now);
        self.maintain_system_tray(ctx, now);
        self.maintain_fullscreen(ctx, now);
        if self.game_hidden {
            let _ = self.hotzones_service.latest_event();
            ctx.request_repaint_after(self.fullscreen_interval());
            return;
        }
        if self.drawer.is_none() && self.config.hotzones.enabled {
            self.poll_hotzones(ctx, now);
        } else if self.drawer.is_some() {
            // Evita que eventos de zona acumulados durante la apertura disparen un
            // recierre/apertura inesperado al cerrar.
            let _ = self.hotzones_service.latest_event();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.game_hidden {
            ctx.request_repaint_after(self.fullscreen_interval());
            return;
        }
        let now = Instant::now();

        self.drain_services();

        if self.drawer.is_some() {
            self.update_drawer(&ctx, now);
            if self.game_hidden {
                return;
            }
            if self.drawer.is_some() {
                win32::configure_window(self.hwnd, self.config.window.no_activate);
                self.draw_drawer(ui, &ctx);
            }
            return;
        }

        if self.config.hotzones.enabled {
            // Modo zonas sin panel abierto: overlay oculto a la espera de una zona.
            self.poll_hotzones(&ctx, now);
            if self.drawer.is_some() {
                ctx.request_repaint();
                return;
            }
            if self.placement.is_some() || self.backdrop.is_visible() {
                self.placement = None;
                self.backdrop.hide();
            }
            win32::set_overlay_visible(self.hwnd, false);
            return;
        }

        // Modo barra clásica (hotzones.enabled = false).
        if self.panel == Some(PanelKind::Media) && !self.media_snapshot.available {
            self.close_panel(&ctx);
        }
        self.maintain_anchor(&ctx, now);
        win32::configure_window(self.hwnd, self.config.window.no_activate);
        if self.warmup_frames > 0 {
            self.warmup_frames -= 1;
            self.sync_acrylic();
        }
        self.draw(ui, &ctx);
        self.schedule_next_frame(&ctx, Instant::now());
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.shutdown();
    }
}

impl Drop for TraypopApp {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Tiempo hasta el próximo cambio visible del reloj (con 12 ms de margen).
fn next_clock_delay(now: &chrono::DateTime<Local>, include_seconds: bool) -> Duration {
    let subsec = now.timestamp_subsec_nanos() as u64;
    let until_next_second = (1_000_000_000u64 - subsec).min(1_000_000_000);
    let nanos = if include_seconds {
        until_next_second
    } else {
        let seconds_left = 59u64.saturating_sub(now.second() as u64);
        seconds_left * 1_000_000_000 + until_next_second
    };
    Duration::from_nanos(nanos).saturating_add(CLOCK_WAKE_MARGIN)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone as _;

    #[test]
    fn clock_delay_aligns_to_minute_and_second() {
        let now = Local.with_ymd_and_hms(2026, 12, 26, 23, 59, 59).unwrap();
        let minute_delay = next_clock_delay(&now, false);
        assert!(minute_delay >= Duration::from_millis(990));
        assert!(minute_delay <= Duration::from_millis(1_100));

        let now = Local.with_ymd_and_hms(2026, 12, 26, 23, 59, 30).unwrap();
        let sec_delay = next_clock_delay(&now, true);
        assert!(sec_delay <= Duration::from_millis(1_050));
    }

    #[test]
    fn clock_delay_without_seconds_waits_until_minute_boundary() {
        let now = Local.with_ymd_and_hms(2026, 12, 26, 12, 0, 20).unwrap();
        let delay = next_clock_delay(&now, false);
        assert!(delay >= Duration::from_secs(39));
        assert!(delay <= Duration::from_secs(41));
    }
}
