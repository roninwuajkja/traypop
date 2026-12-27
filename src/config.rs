//! Configuración tipada, validación y carga desde TOML.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

use crate::i18n::{Lang, tr};

/// Plantilla embebida: se usa como configuración por defecto y en el primer arranque.
pub const DEFAULT_CONFIG_TOML: &str = include_str!("../config.example.toml");

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Config {
    pub window: WindowConfig,
    pub theme: ThemeConfig,
    /// Idioma de la interfaz y otras preferencias de la app.
    pub ui: UiConfig,
    /// Convivencia con la bandeja del sistema de Windows.
    pub tray: TrayConfig,
    /// Opciones de las cajas del panel (se editan con doble clic en cada caja).
    pub cards: CardsConfig,
    pub modules: ModulesConfig,
    pub clock: ClockConfig,
    pub volume: VolumeConfig,
    pub network: NetworkConfig,
    pub telemetry: TelemetryConfig,
    pub media: MediaConfig,
    pub behavior: BehaviorConfig,
    /// Zonas sensibles en los bordes de la pantalla que abren el panel al pasar el ratón.
    pub hotzones: HotZonesConfig,
    pub animation: AnimationConfig,
    pub drawer: DrawerConfig,
    /// Presets de audio + pantalla (`[[profiles]]`). Vacío = módulo de perfiles oculto.
    pub profiles: Vec<ProfileConfig>,
}

impl Config {
    /// Parsea y valida una configuración. Ante cualquier error devuelve un mensaje legible.
    pub fn from_toml(source: &str) -> Result<Self, String> {
        let config: Self = toml::from_str(source).map_err(|e| e.to_string())?;
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), String> {
        let w = &self.window;
        check_range("window.width", w.width, 260.0, 1200.0)?;
        check_range("window.height", w.height, 44.0, 160.0)?;
        check_range("window.margin_x", w.margin_x, 0.0, 400.0)?;
        check_range("window.margin_y", w.margin_y, 0.0, 400.0)?;

        let t = &self.theme;
        check_range("theme.acrylic_wash", t.acrylic_wash, 0.0, 1.0)?;
        check_range("theme.panel_opacity", t.panel_opacity, 0.15, 1.0)?;
        check_range("theme.corner_radius", t.corner_radius, 0.0, w.height * 0.5)?;
        check_range("theme.clock_size", t.clock_size, 12.0, 40.0)?;
        check_range("theme.date_size", t.date_size, 8.0, 20.0)?;
        check_range("theme.volume_size", t.volume_size, 12.0, 36.0)?;
        check_range("theme.label_size", t.label_size, 7.0, 16.0)?;
        check_range("theme.padding_x", t.padding_x, 2.0, 28.0)?;
        check_range("theme.padding_y", t.padding_y, 2.0, 28.0)?;
        check_range("theme.module_gap", t.module_gap, 0.0, 20.0)?;
        if t.font_body.trim().is_empty() {
            return Err("theme.font_body no puede estar vacío".to_owned());
        }
        if t.font_display.trim().is_empty() {
            return Err("theme.font_display no puede estar vacío".to_owned());
        }
        for (key, value) in [
            ("theme.background", &t.background),
            ("theme.text", &t.text),
            ("theme.muted", &t.muted),
            ("theme.accent", &t.accent),
            ("theme.border", &t.border),
            ("theme.surface_hover", &t.surface_hover),
        ] {
            parse_hex_rgba(value).map_err(|e| format!("{key}: {e}"))?;
        }

        if self.effective_modules().is_empty() {
            return Err(
                "modules.order no contiene ningún módulo soportado (\"net\", \"telemetry\", \"audio\", \"clock\", \"media\" o \"profiles\")"
                    .to_owned(),
            );
        }

        validate_chrono_format("clock.format", &self.clock.format)?;
        validate_chrono_format("clock.date_format", &self.clock.date_format)?;

        check_range("volume.scroll_step", self.volume.scroll_step, 0.005, 0.10)?;
        check_poll_ms("volume.poll_ms", self.volume.poll_ms, 50, 5000)?;

        check_poll_ms("network.poll_ms", self.network.poll_ms, 250, 10_000)?;
        check_poll_ms("telemetry.poll_ms", self.telemetry.poll_ms, 250, 10_000)?;
        check_poll_ms(
            "telemetry.process_poll_ms",
            self.telemetry.process_poll_ms,
            500,
            30_000,
        )?;
        check_poll_ms("media.poll_ms", self.media.poll_ms, 250, 5000)?;
        check_poll_ms(
            "behavior.fullscreen_check_ms",
            self.behavior.fullscreen_check_ms,
            200,
            5000,
        )?;

        let h = &self.hotzones;
        check_range("hotzones.thickness", h.thickness, 1.0, 40.0)?;
        check_poll_ms("hotzones.open_delay_ms", h.open_delay_ms, 0, 2000)?;
        check_poll_ms("hotzones.close_delay_ms", h.close_delay_ms, 0, 5000)?;
        if h.enabled && h.zones.is_empty() {
            return Err(
                "hotzones.zones no puede estar vacío mientras hotzones.enabled = true".to_owned(),
            );
        }
        check_poll_ms("animation.duration_ms", self.animation.duration_ms, 0, 2000)?;
        check_range("drawer.width", self.drawer.width, 300.0, 640.0)?;
        check_range("drawer.margin", self.drawer.margin, 0.0, 80.0)?;

        if !(1..=5).contains(&self.telemetry.top_processes) {
            return Err(format!(
                "telemetry.top_processes = {} fuera de rango (1–5)",
                self.telemetry.top_processes
            ));
        }
        if self.telemetry.metrics.is_empty() {
            return Err("telemetry.metrics no puede estar vacío".to_owned());
        }
        for metric in &self.telemetry.metrics {
            if !matches!(metric.as_str(), "cpu" | "ram" | "gpu" | "vram") {
                return Err(format!(
                    "telemetry.metrics contiene {metric:?}; valores válidos: cpu, ram, gpu, vram"
                ));
            }
        }

        if self.profiles.len() > 12 {
            return Err("profiles admite como máximo 12 perfiles".to_owned());
        }
        for (index, profile) in self.profiles.iter().enumerate() {
            if profile.name.trim().is_empty() {
                return Err(format!("profiles[{index}].name no puede estar vacío"));
            }
            if profile
                .output_device
                .as_deref()
                .is_some_and(|s| s.trim().is_empty())
                || profile
                    .input_device
                    .as_deref()
                    .is_some_and(|s| s.trim().is_empty())
            {
                return Err(format!(
                    "profiles[{index}]: los filtros de dispositivo no pueden estar vacíos"
                ));
            }
            if profile.refresh_hz != 0 && !(24..=500).contains(&profile.refresh_hz) {
                return Err(format!(
                    "profiles[{index}].refresh_hz = {} fuera de rango (0 = no tocar; 24–500)",
                    profile.refresh_hz
                ));
            }
            if let Some(volume) = profile.volume
                && (!volume.is_finite() || !(0.0..=1.0).contains(&volume))
            {
                return Err(format!(
                    "profiles[{index}].volume = {volume} fuera de rango (0.0–1.0)"
                ));
            }
        }
        Ok(())
    }

    /// Módulos reconocidos por esta versión, en el orden configurado y sin duplicados.
    pub fn effective_modules(&self) -> Vec<ModuleKind> {
        let mut out = Vec::new();
        for raw in &self.modules.order {
            let kind = module_kind(raw);
            if let Some(kind) = kind
                && !out.contains(&kind)
            {
                out.push(kind);
            }
        }
        if out.is_empty() && self.modules.order.is_empty() {
            // `order` vacío se trata como "todos por defecto" en lugar de dejar la barra vacía.
            return vec![
                ModuleKind::Network,
                ModuleKind::Telemetry,
                ModuleKind::Audio,
                ModuleKind::Clock,
                ModuleKind::Media,
                ModuleKind::Profiles,
            ];
        }
        out
    }

    /// Claves de módulo desconocidas (se ignoran silenciosamente en runtime).
    pub fn pending_modules(&self) -> Vec<&str> {
        self.modules
            .order
            .iter()
            .map(String::as_str)
            .filter(|m| module_kind(m).is_none())
            .collect()
    }
}

fn module_kind(raw: &str) -> Option<ModuleKind> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "net" | "network" | "red" => Some(ModuleKind::Network),
        "telemetry" | "telemetria" | "telemetría" => Some(ModuleKind::Telemetry),
        "audio" | "volume" => Some(ModuleKind::Audio),
        "clock" | "reloj" => Some(ModuleKind::Clock),
        "media" | "multimedia" => Some(ModuleKind::Media),
        "profiles" | "profile" | "perfiles" => Some(ModuleKind::Profiles),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleKind {
    Network,
    Telemetry,
    Audio,
    Clock,
    Media,
    Profiles,
}

impl ModuleKind {
    /// Peso relativo dentro del ancho disponible.
    /// Clave TOML del módulo (`net`, `telemetry`, `audio`, `clock`, `media`, `profiles`).
    pub const fn key(self) -> &'static str {
        match self {
            Self::Network => "net",
            Self::Telemetry => "telemetry",
            Self::Audio => "audio",
            Self::Clock => "clock",
            Self::Media => "media",
            Self::Profiles => "profiles",
        }
    }

    pub const fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Network => tr(lang, "Red", "Network"),
            Self::Telemetry => tr(lang, "Rendimiento", "Performance"),
            Self::Audio => "Audio",
            Self::Clock => tr(lang, "Reloj y fecha", "Clock & date"),
            Self::Media => tr(lang, "Multimedia", "Media"),
            Self::Profiles => tr(lang, "Perfiles", "Profiles"),
        }
    }

    pub const ALL: [ModuleKind; 6] = [
        Self::Network,
        Self::Telemetry,
        Self::Audio,
        Self::Clock,
        Self::Media,
        Self::Profiles,
    ];
}

impl ModuleKind {
    pub const fn weight(self) -> f32 {
        match self {
            Self::Network => 0.21,
            Self::Telemetry => 0.19,
            Self::Audio => 0.29,
            Self::Clock => 0.31,
            Self::Media => 0.24,
            Self::Profiles => 0.20,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct WindowConfig {
    pub anchor: Anchor,
    pub margin_x: f32,
    pub margin_y: f32,
    pub width: f32,
    pub height: f32,
    pub acrylic: bool,
    pub hide_tray: bool,
    pub no_activate: bool,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            anchor: Anchor::WorkArea,
            margin_x: 10.0,
            margin_y: 8.0,
            width: 640.0,
            height: 64.0,
            acrylic: true,
            hide_tray: false,
            no_activate: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Anchor {
    /// Esquina inferior derecha del área de trabajo (por encima de la barra de tareas).
    #[default]
    WorkArea,
    /// Esquina inferior derecha de la pantalla completa.
    Screen,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ThemeConfig {
    pub background: String,
    /// Velo oscuro del overlay sobre el acrílico nativo (0 = acrílico puro).
    pub acrylic_wash: f32,
    /// Opacidad del panel cuando `acrylic = false` (transparencia RGBA real).
    pub panel_opacity: f32,
    pub text: String,
    pub muted: String,
    pub accent: String,
    pub border: String,
    pub surface_hover: String,
    pub corner_radius: f32,
    /// Tipografía: preset (`segoe`, `segoe-semibold`, `cascadia`, `consolas`, `default`) o ruta a .ttf/.otf.
    pub font_body: String,
    pub font_display: String,
    pub clock_size: f32,
    pub date_size: f32,
    pub volume_size: f32,
    pub label_size: f32,
    pub padding_x: f32,
    pub padding_y: f32,
    pub module_gap: f32,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            background: "#080B10".to_owned(),
            acrylic_wash: 0.42,
            panel_opacity: 0.88,
            text: "#F4F7FB".to_owned(),
            muted: "#8D99A8".to_owned(),
            accent: "#4CC2FF".to_owned(),
            border: "#FFFFFF1F".to_owned(),
            surface_hover: "#FFFFFF0D".to_owned(),
            corner_radius: 12.0,
            font_body: "segoe".to_owned(),
            font_display: "segoe-semibold".to_owned(),
            clock_size: 24.0,
            date_size: 11.0,
            volume_size: 21.0,
            label_size: 9.0,
            padding_x: 6.0,
            padding_y: 5.0,
            module_gap: 4.0,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ModulesConfig {
    pub order: Vec<String>,
}

impl Default for ModulesConfig {
    fn default() -> Self {
        Self {
            order: vec![
                "net".to_owned(),
                "telemetry".to_owned(),
                "audio".to_owned(),
                "clock".to_owned(),
                "media".to_owned(),
                "profiles".to_owned(),
            ],
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ClockConfig {
    pub format: String,
    pub date_format: String,
    pub show_date: bool,
    pub show_week: bool,
}

impl Default for ClockConfig {
    fn default() -> Self {
        Self {
            format: "%H:%M".to_owned(),
            date_format: "%d/%m/%Y".to_owned(),
            show_date: true,
            show_week: false,
        }
    }
}

impl ClockConfig {
    /// `true` si el formato cambia cada segundo (para programar el repintado).
    pub fn has_seconds(&self) -> bool {
        const SECOND_TOKENS: [&str; 17] = [
            "%S", "%T", "%X", "%c", "%s", "%f", "%.f", "%.3f", "%.6f", "%.9f", "%3f", "%6f", "%9f",
            "%r", "%+", "%J", "%v",
        ];
        SECOND_TOKENS
            .iter()
            .any(|token| self.format.contains(token))
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct VolumeConfig {
    pub scroll_step: f32,
    pub poll_ms: u64,
}

impl Default for VolumeConfig {
    fn default() -> Self {
        Self {
            scroll_step: 0.02,
            poll_ms: 200,
        }
    }
}

impl VolumeConfig {
    pub fn poll_interval(&self) -> Duration {
        Duration::from_millis(self.poll_ms)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct NetworkConfig {
    pub poll_ms: u64,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self { poll_ms: 1000 }
    }
}

impl NetworkConfig {
    pub fn poll_interval(&self) -> Duration {
        Duration::from_millis(self.poll_ms)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct TelemetryConfig {
    /// Métricas del indicador compacto, en orden: `cpu`, `ram`, `gpu`, `vram`.
    pub metrics: Vec<String>,
    pub poll_ms: u64,
    /// Frecuencia de enumeración de procesos (más costosa que CPU/RAM/GPU).
    pub process_poll_ms: u64,
    pub top_processes: usize,
}

impl Default for TelemetryConfig {
    fn default() -> Self {
        Self {
            metrics: vec!["cpu".to_owned(), "ram".to_owned(), "gpu".to_owned()],
            poll_ms: 1000,
            process_poll_ms: 2000,
            top_processes: 5,
        }
    }
}

impl TelemetryConfig {
    pub fn poll_interval(&self) -> Duration {
        Duration::from_millis(self.poll_ms)
    }

    pub fn process_poll_interval(&self) -> Duration {
        Duration::from_millis(self.process_poll_ms)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct MediaConfig {
    pub poll_ms: u64,
    /// Si es true, la caja Multimedia sigue visible en pausa; si no, solo mientras suena.
    pub show_when_paused: bool,
}

impl Default for MediaConfig {
    fn default() -> Self {
        Self {
            poll_ms: 1000,
            show_when_paused: true,
        }
    }
}

impl MediaConfig {
    pub fn poll_interval(&self) -> Duration {
        Duration::from_millis(self.poll_ms)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct CardsConfig {
    /// Mostrar la línea con IP y puerta de enlace en la caja de Red.
    pub network_details: bool,
}

impl Default for CardsConfig {
    fn default() -> Self {
        Self {
            network_details: true,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct BehaviorConfig {
    /// Oculta el widget y pausa los workers cuando una app está en pantalla completa.
    pub pause_on_fullscreen: bool,
    pub fullscreen_check_ms: u64,
}

impl Default for BehaviorConfig {
    fn default() -> Self {
        Self {
            pause_on_fullscreen: true,
            fullscreen_check_ms: 1000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HotZone {
    TopLeft,
    TopRight,
    LeftTop,
    LeftBottom,
    RightTop,
    RightBottom,
}

impl HotZone {
    pub const ALL: [HotZone; 6] = [
        Self::TopLeft,
        Self::TopRight,
        Self::LeftTop,
        Self::LeftBottom,
        Self::RightTop,
        Self::RightBottom,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Self::TopLeft => "top_left",
            Self::TopRight => "top_right",
            Self::LeftTop => "left_top",
            Self::LeftBottom => "left_bottom",
            Self::RightTop => "right_top",
            Self::RightBottom => "right_bottom",
        }
    }

    pub const fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::TopLeft => tr(lang, "Superior izq.", "Top left"),
            Self::TopRight => tr(lang, "Superior der.", "Top right"),
            Self::LeftTop => tr(lang, "Izquierda arriba", "Left top"),
            Self::LeftBottom => tr(lang, "Izquierda abajo", "Left bottom"),
            Self::RightTop => tr(lang, "Derecha arriba", "Right top"),
            Self::RightBottom => tr(lang, "Derecha abajo", "Right bottom"),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct HotZonesConfig {
    /// Si es true, la app arranca oculta y se abre al pasar el ratón por una zona.
    pub enabled: bool,
    /// Grosor de la franja sensible en puntos lógicos.
    pub thickness: f32,
    pub zones: Vec<HotZone>,
    /// Retardo mínimo antes de abrir (evita aperturas por roces).
    pub open_delay_ms: u64,
    /// Tiempo que debe permanecer el ratón fuera del panel/zonas antes de cerrar.
    pub close_delay_ms: u64,
}

impl Default for HotZonesConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            thickness: 5.0,
            zones: HotZone::ALL.to_vec(),
            open_delay_ms: 80,
            close_delay_ms: 300,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnimationStyle {
    Slide,
    Fade,
    #[default]
    SlideFade,
}

impl AnimationStyle {
    pub const ALL: [AnimationStyle; 3] = [Self::Slide, Self::Fade, Self::SlideFade];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Slide => "slide",
            Self::Fade => "fade",
            Self::SlideFade => "slide_fade",
        }
    }

    pub const fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Slide => tr(lang, "Deslizar", "Slide"),
            Self::Fade => tr(lang, "Fundido", "Fade"),
            Self::SlideFade => tr(lang, "Deslizar + fundido", "Slide + fade"),
        }
    }

    pub const fn uses_slide(self) -> bool {
        matches!(self, Self::Slide | Self::SlideFade)
    }

    pub const fn uses_fade(self) -> bool {
        matches!(self, Self::Fade | Self::SlideFade)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Easing {
    Linear,
    #[default]
    EaseOutCubic,
    EaseInOutCubic,
    EaseOutBack,
}

impl Easing {
    pub const ALL: [Easing; 4] = [
        Self::Linear,
        Self::EaseOutCubic,
        Self::EaseInOutCubic,
        Self::EaseOutBack,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::EaseOutCubic => "ease_out_cubic",
            Self::EaseInOutCubic => "ease_in_out_cubic",
            Self::EaseOutBack => "ease_out_back",
        }
    }

    pub const fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Linear => tr(lang, "Lineal", "Linear"),
            Self::EaseOutCubic => tr(lang, "Suave", "Smooth"),
            Self::EaseInOutCubic => tr(lang, "Armónico", "Harmonic"),
            Self::EaseOutBack => tr(lang, "Rebote", "Bounce"),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct AnimationConfig {
    pub enabled: bool,
    pub duration_ms: u64,
    pub style: AnimationStyle,
    pub easing: Easing,
}

impl Default for AnimationConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            duration_ms: 220,
            style: AnimationStyle::SlideFade,
            easing: Easing::EaseOutCubic,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct DrawerConfig {
    /// Ancho lógico del panel desplegable.
    pub width: f32,
    /// Separación lógica con los bordes del área de trabajo.
    pub margin: f32,
    /// Si es true, el panel queda anclado y no se cierra solo al salir el ratón.
    pub pinned: bool,
}

impl Default for DrawerConfig {
    fn default() -> Self {
        Self {
            width: 420.0,
            margin: 12.0,
            pinned: false,
        }
    }
}

/// Idioma de la interfaz: `auto` sigue el idioma de pantalla de Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiLanguage {
    #[default]
    Auto,
    Es,
    En,
}

impl UiLanguage {
    pub const ALL: [UiLanguage; 3] = [Self::Auto, Self::Es, Self::En];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Es => "es",
            Self::En => "en",
        }
    }

    pub const fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Auto => tr(lang, "Automático (Windows)", "Auto (Windows)"),
            Self::Es => "Español",
            Self::En => "English",
        }
    }

    /// Idioma efectivo de la interfaz dado el idioma de pantalla del sistema.
    pub const fn resolve(self, system: Lang) -> Lang {
        match self {
            Self::Auto => system,
            Self::Es => Lang::Es,
            Self::En => Lang::En,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    pub language: UiLanguage,
}

/// Convivencia con la bandeja del sistema de Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrayMode {
    /// traypop + barra de tareas y bandeja del sistema de Windows (por defecto).
    #[default]
    Both,
    /// Solo traypop: oculta la barra de tareas de Windows mientras la app está abierta.
    TraypopOnly,
}

impl TrayMode {
    pub const ALL: [TrayMode; 2] = [Self::Both, Self::TraypopOnly];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Both => "both",
            Self::TraypopOnly => "traypop_only",
        }
    }

    pub const fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Both => tr(
                lang,
                "traypop + barra de tareas",
                "traypop + Windows taskbar",
            ),
            Self::TraypopOnly => tr(lang, "Solo traypop", "Only traypop"),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct TrayConfig {
    pub mode: TrayMode,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ProfileConfig {
    pub name: String,
    /// Subcadena (sin distinguir mayúsculas) o id del dispositivo de salida.
    pub output_device: Option<String>,
    /// Subcadena o id del dispositivo de entrada.
    pub input_device: Option<String>,
    /// Tasa de refresco en Hz; 0 o ausente = no tocar la pantalla.
    pub refresh_hz: u32,
    /// Volumen maestro 0.0–1.0; None = no tocar.
    pub volume: Option<f32>,
}

/// Resultado de cargar (o crear) el archivo de configuración al arrancar.
#[derive(Debug)]
pub struct InitialConfig {
    pub config: Config,
    pub error: Option<String>,
    pub created: bool,
}

/// Carga `path`; si no existe lo crea a partir de la plantilla embebida.
/// Después aplica el sidecar de ajustes de UI (`<config>.ui.toml`) si existe.
/// Nunca entra en pánico: ante un error devuelve la configuración por defecto.
pub fn load_or_create(path: &Path) -> InitialConfig {
    let created = if path.exists() {
        false
    } else if let Err(err) = create_default_file(path) {
        return InitialConfig {
            config: Config::default(),
            error: Some(format!("No se pudo crear {}: {err}", path.display())),
            created: false,
        };
    } else {
        true
    };

    let mut error = None;
    let config = match load_base(path) {
        Ok(mut base) => {
            if let Err(err) = apply_ui_overrides(&mut base, path) {
                error = Some(format!("{}: {err}", ui_overrides_path(path).display()));
            }
            base
        }
        Err(err) => {
            error = Some(format!("{}: {err}", path.display()));
            Config::default()
        }
    };
    InitialConfig {
        config,
        error,
        created,
    }
}

/// Recarga en caliente: lee y valida el archivo principal y aplica el sidecar de UI.
pub fn load_existing(path: &Path) -> Result<Config, String> {
    let mut config = load_base(path)?;
    apply_ui_overrides(&mut config, path)?;
    Ok(config)
}

fn load_base(path: &Path) -> Result<Config, String> {
    let source = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    Config::from_toml(&source)
}

/// Sidecar donde la UI de configuración persiste sus cambios sin reescribir el TOML
/// principal (que puede contener comentarios y claves ajenas a la UI).
pub fn ui_overrides_path(config_path: &Path) -> PathBuf {
    config_path.with_extension("ui.toml")
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct UiOverrides {
    ui: Option<UiConfig>,
    tray: Option<TrayConfig>,
    window: Option<WindowOverride>,
    cards: Option<CardsConfig>,
    clock: Option<ClockConfig>,
    hotzones: Option<HotZonesConfig>,
    animation: Option<AnimationConfig>,
    drawer: Option<DrawerConfig>,
    media: Option<MediaConfig>,
    telemetry: Option<TelemetryConfig>,
    modules: Option<ModulesConfig>,
}

/// Subconjunto de `[window]` que la UI puede guardar en el sidecar (sin tocar
/// anclaje, tamaño ni márgenes del TOML principal).
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct WindowOverride {
    hide_tray: Option<bool>,
}

/// Aplica el sidecar de UI sobre `config` (si no existe, no hace nada).
pub fn apply_ui_overrides(config: &mut Config, config_path: &Path) -> Result<(), String> {
    let sidecar = ui_overrides_path(config_path);
    if !sidecar.exists() {
        return Ok(());
    }
    let source = std::fs::read_to_string(&sidecar).map_err(|e| e.to_string())?;
    let overrides: UiOverrides = toml::from_str(&source).map_err(|e| e.to_string())?;
    // Se valida sobre una copia: si el sidecar es inválido, la configuración base
    // queda intacta y la app puede seguir funcionando con aviso.
    let mut merged = config.clone();
    if let Some(ui) = overrides.ui {
        merged.ui = ui;
    }
    if let Some(tray) = overrides.tray {
        merged.tray = tray;
    }
    if let Some(window) = overrides.window
        && let Some(hide_tray) = window.hide_tray
    {
        merged.window.hide_tray = hide_tray;
    }
    if let Some(cards) = overrides.cards {
        merged.cards = cards;
    }
    if let Some(clock) = overrides.clock {
        merged.clock = clock;
    }
    if let Some(hotzones) = overrides.hotzones {
        merged.hotzones = hotzones;
    }
    if let Some(animation) = overrides.animation {
        merged.animation = animation;
    }
    if let Some(drawer) = overrides.drawer {
        merged.drawer = drawer;
    }
    if let Some(media) = overrides.media {
        merged.media = media;
    }
    if let Some(telemetry) = overrides.telemetry {
        merged.telemetry = telemetry;
    }
    if let Some(modules) = overrides.modules {
        merged.modules = modules;
    }
    merged.validate()?;
    *config = merged;
    Ok(())
}

/// Guarda los ajustes editables desde la UI en el sidecar `<config>.ui.toml`.
pub fn save_ui_overrides(config_path: &Path, config: &Config) -> Result<(), String> {
    let sidecar = ui_overrides_path(config_path);
    if let Some(parent) = sidecar.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let mut out = String::new();
    out.push_str("# Ajustes guardados por la UI de traypop.\n");
    out.push_str(
        "# Se aplican encima de la configuración principal al arrancar y al recargarla.\n\n",
    );
    let h = &config.hotzones;
    out.push_str("[hotzones]\n");
    let _ = writeln!(&mut out, "enabled = {}", h.enabled);
    let _ = writeln!(&mut out, "thickness = {:.2}", h.thickness);
    let zones: Vec<String> = h
        .zones
        .iter()
        .map(|zone| format!("\"{}\"", zone.key()))
        .collect();
    let _ = writeln!(&mut out, "zones = [{}]", zones.join(", "));
    let _ = writeln!(&mut out, "open_delay_ms = {}", h.open_delay_ms);
    let _ = writeln!(&mut out, "close_delay_ms = {}", h.close_delay_ms);

    let a = &config.animation;
    out.push_str("\n[animation]\n");
    let _ = writeln!(&mut out, "enabled = {}", a.enabled);
    let _ = writeln!(&mut out, "duration_ms = {}", a.duration_ms);
    let _ = writeln!(&mut out, "style = \"{}\"", a.style.key());
    let _ = writeln!(&mut out, "easing = \"{}\"", a.easing.key());

    out.push_str("\n[drawer]\n");
    let _ = writeln!(&mut out, "width = {:.2}", config.drawer.width);
    let _ = writeln!(&mut out, "margin = {:.2}", config.drawer.margin);
    let _ = writeln!(&mut out, "pinned = {}", config.drawer.pinned);

    out.push_str("\n[ui]\n");
    let _ = writeln!(&mut out, "language = \"{}\"", config.ui.language.key());

    out.push_str("\n[tray]\n");
    let _ = writeln!(&mut out, "mode = \"{}\"", config.tray.mode.key());

    out.push_str("\n[window]\n");
    let _ = writeln!(&mut out, "hide_tray = {}", config.window.hide_tray);

    out.push_str("\n[cards]\n");
    let _ = writeln!(
        &mut out,
        "network_details = {}",
        config.cards.network_details
    );

    let c = &config.clock;
    out.push_str("\n[clock]\n");
    let _ = writeln!(
        &mut out,
        "format = \"{}\"",
        c.format.replace('\\', "\\\\").replace('"', "\\\"")
    );
    let _ = writeln!(
        &mut out,
        "date_format = \"{}\"",
        c.date_format.replace('\\', "\\\\").replace('"', "\\\"")
    );
    let _ = writeln!(&mut out, "show_date = {}", c.show_date);
    let _ = writeln!(&mut out, "show_week = {}", c.show_week);

    let m = &config.media;
    out.push_str("\n[media]\n");
    let _ = writeln!(&mut out, "poll_ms = {}", m.poll_ms);
    let _ = writeln!(&mut out, "show_when_paused = {}", m.show_when_paused);

    let t = &config.telemetry;
    out.push_str("\n[telemetry]\n");
    let metrics: Vec<String> = t
        .metrics
        .iter()
        .map(|metric| format!("\"{}\"", metric.replace('\\', "\\\\").replace('"', "\\\"")))
        .collect();
    let _ = writeln!(&mut out, "metrics = [{}]", metrics.join(", "));
    let _ = writeln!(&mut out, "poll_ms = {}", t.poll_ms);
    let _ = writeln!(&mut out, "process_poll_ms = {}", t.process_poll_ms);
    let _ = writeln!(&mut out, "top_processes = {}", t.top_processes);

    let order: Vec<String> = config
        .modules
        .order
        .iter()
        .map(|key| format!("\"{}\"", key.replace('\\', "\\\\").replace('"', "\\\"")))
        .collect();
    out.push_str("\n[modules]\n");
    let _ = writeln!(&mut out, "order = [{}]", order.join(", "));

    std::fs::write(&sidecar, out).map_err(|e| e.to_string())
}

fn create_default_file(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, DEFAULT_CONFIG_TOML).map_err(|e| e.to_string())
}

/// `%APPDATA%\traypop\config.toml`, con fallback junto al ejecutable.
pub fn default_config_path() -> PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return PathBuf::from(appdata).join("traypop").join("config.toml");
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("config.toml")
}

/// Color hexadecimal `#RRGGBB` (alfa 255) o `#RRGGBBAA` -> `[r, g, b, a]`.
pub fn parse_hex_rgba(input: &str) -> Result<[u8; 4], String> {
    let hex = input.trim().strip_prefix('#').unwrap_or(input.trim());
    if !matches!(hex.len(), 6 | 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("color inválido {input:?}; usa #RRGGBB o #RRGGBBAA"));
    }
    let mut out = [255u8; 4];
    for (i, slot) in out.iter_mut().take(hex.len() / 2).enumerate() {
        let start = i * 2;
        *slot = u8::from_str_radix(&hex[start..start + 2], 16)
            .map_err(|_| format!("color inválido {input:?}"))?;
    }
    Ok(out)
}

fn check_range(name: &str, value: f32, min: f32, max: f32) -> Result<(), String> {
    if value.is_finite() && (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(format!("{name} = {value} fuera de rango ({min}–{max})"))
    }
}

fn check_poll_ms(name: &str, value: u64, min: u64, max: u64) -> Result<(), String> {
    if (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(format!("{name} = {value} fuera de rango ({min}–{max} ms)"))
    }
}

fn validate_chrono_format(name: &str, format: &str) -> Result<(), String> {
    use chrono::format::{Item, StrftimeItems};

    if format.is_empty() {
        return Err(format!("{name} no puede estar vacío"));
    }
    if format.len() > 64 {
        return Err(format!("{name} es demasiado largo (máx. 64 bytes)"));
    }
    if StrftimeItems::new(format).any(|item| matches!(item, Item::Error)) {
        return Err(format!(
            "{name} contiene un especificador strftime inválido: {format:?}"
        ));
    }
    // Comprobación explícita de que chrono puede renderizar el formato.
    let now = chrono::Local::now();
    let mut buf = String::new();
    write!(&mut buf, "{}", now.format(format))
        .map_err(|_| format!("{name} no se puede formatear: {format:?}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_template_is_valid_and_matches_defaults() {
        let parsed = Config::from_toml(DEFAULT_CONFIG_TOML).expect("plantilla válida");
        assert_eq!(parsed.window.anchor, Anchor::WorkArea);
        assert_eq!(parsed.theme.background, "#080B10");
        assert_eq!(
            parsed.modules.order,
            ["net", "telemetry", "audio", "clock", "media", "profiles"]
        );
        assert_eq!(
            parsed.effective_modules(),
            [
                ModuleKind::Network,
                ModuleKind::Telemetry,
                ModuleKind::Audio,
                ModuleKind::Clock,
                ModuleKind::Media,
                ModuleKind::Profiles
            ]
        );
    }

    #[test]
    fn partial_toml_uses_defaults() {
        let cfg = Config::from_toml("[clock]\nformat = \"%H:%M:%S\"\n").unwrap();
        assert_eq!(cfg.clock.format, "%H:%M:%S");
        assert!(cfg.clock.show_date);
        assert!(cfg.clock.has_seconds());
        assert!(!Config::default().clock.has_seconds());
    }

    #[test]
    fn module_order_is_filtered_and_deduplicated() {
        let cfg = Config::from_toml(
            "[modules]\norder = [\"clock\", \"weather\", \"net\", \"telemetry\", \"audio\", \"clock\"]\n",
        )
        .unwrap();
        assert_eq!(
            cfg.effective_modules(),
            [
                ModuleKind::Clock,
                ModuleKind::Network,
                ModuleKind::Telemetry,
                ModuleKind::Audio
            ]
        );
        assert_eq!(cfg.pending_modules(), ["weather"]);
    }

    #[test]
    fn rejects_bad_color_size_and_format() {
        assert!(Config::from_toml("[theme]\naccent = \"azul\"\n").is_err());
        assert!(Config::from_toml("[window]\nwidth = 20.0\n").is_err());
        assert!(Config::from_toml("[clock]\nformat = \"%Q\"\n").is_err());
        assert!(Config::from_toml("[modules]\norder = [\"weather\"]\n").is_err());
        assert!(Config::from_toml("[modules]\norder = []\n").is_ok());
        assert!(Config::from_toml("[telemetry]\nmetrics = [\"disk\"]\n").is_err());
        assert!(Config::from_toml("[network]\npoll_ms = 10\n").is_err());
    }

    #[test]
    fn profiles_parse_and_validate() {
        let cfg = Config::from_toml(
            r#"
[[profiles]]
name = "Escritorio"
output_device = "Headset"
volume = 0.4

[[profiles]]
name = "TV"
refresh_hz = 60
"#,
        )
        .unwrap();
        assert_eq!(cfg.profiles.len(), 2);
        assert_eq!(cfg.profiles[0].name, "Escritorio");
        assert_eq!(cfg.profiles[0].output_device.as_deref(), Some("Headset"));
        assert_eq!(cfg.profiles[0].volume, Some(0.4));
        assert_eq!(cfg.profiles[1].refresh_hz, 60);

        let bad = "[[profiles]]\nname = \"X\"\nrefresh_hz = 5\n";
        assert!(Config::from_toml(bad).is_err());
        let bad_volume = "[[profiles]]\nname = \"X\"\nvolume = 2.0\n";
        assert!(Config::from_toml(bad_volume).is_err());
    }

    #[test]
    fn hex_rgba_parses_short_and_long_forms() {
        assert_eq!(parse_hex_rgba("#4CC2FF").unwrap(), [0x4C, 0xC2, 0xFF, 0xFF]);
        assert_eq!(
            parse_hex_rgba("#FFFFFF1F").unwrap(),
            [0xFF, 0xFF, 0xFF, 0x1F]
        );
        assert!(parse_hex_rgba("#12345").is_err());
        assert!(parse_hex_rgba("#GGGGGG").is_err());
    }

    #[test]
    fn hotzones_and_animation_validation() {
        assert!(Config::from_toml("[hotzones]\nenabled = true\nzones = []\n").is_err());
        let off = Config::from_toml("[hotzones]\nenabled = false\nzones = []\n").unwrap();
        assert!(!off.hotzones.enabled);
        assert!(Config::from_toml("[hotzones]\nthickness = 0.0\n").is_err());
        assert!(Config::from_toml("[animation]\nduration_ms = 5000\n").is_err());
        let cfg = Config::from_toml(
            "[hotzones]\nzones = [\"right_top\", \"top_left\"]\n[animation]\nstyle = \"fade\"\neasing = \"ease_in_out_cubic\"\n",
        )
        .unwrap();
        assert_eq!(cfg.hotzones.zones, [HotZone::RightTop, HotZone::TopLeft]);
        assert_eq!(cfg.animation.style, AnimationStyle::Fade);
        assert_eq!(cfg.animation.easing, Easing::EaseInOutCubic);
    }

    #[test]
    fn ui_language_resolution_and_defaults() {
        let cfg = Config::from_toml(DEFAULT_CONFIG_TOML).unwrap();
        assert_eq!(cfg.ui.language, UiLanguage::Auto);
        assert_eq!(cfg.tray.mode, TrayMode::Both);
        assert!(!cfg.drawer.pinned);
        assert!(cfg.cards.network_details);
        assert!(cfg.media.show_when_paused);
        assert_eq!(TrayMode::Both.key(), "both");
        assert_eq!(TrayMode::TraypopOnly.key(), "traypop_only");
        let only = Config::from_toml("[tray]\nmode = \"traypop_only\"\n").unwrap();
        assert_eq!(only.tray.mode, TrayMode::TraypopOnly);
        assert!(Config::from_toml("[tray]\nmode = \"windows\"\n").is_err());
        assert_eq!(UiLanguage::Auto.resolve(Lang::Es), Lang::Es);
        assert_eq!(UiLanguage::Auto.resolve(Lang::En), Lang::En);
        assert_eq!(UiLanguage::En.resolve(Lang::Es), Lang::En);
        assert_eq!(UiLanguage::Es.resolve(Lang::En), Lang::Es);
        let forced =
            Config::from_toml("[ui]\nlanguage = \"en\"\n[drawer]\npinned = true\n").unwrap();
        assert_eq!(forced.ui.language, UiLanguage::En);
        assert!(forced.drawer.pinned);
        assert!(Config::from_toml("[ui]\nlanguage = \"fr\"\n").is_err());
        // Etiquetas traducidas de zonas y módulos
        assert_eq!(HotZone::TopLeft.label(Lang::Es), "Superior izq.");
        assert_eq!(HotZone::TopLeft.label(Lang::En), "Top left");
        assert_eq!(ModuleKind::Telemetry.label(Lang::En), "Performance");
        assert_eq!(AnimationStyle::SlideFade.label(Lang::En), "Slide + fade");
    }

    fn temp_case_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("traypop-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn ui_sidecar_roundtrips_over_the_main_config() {
        let dir = temp_case_dir("sidecar");
        let main = dir.join("config.toml");
        std::fs::write(&main, DEFAULT_CONFIG_TOML).unwrap();

        let mut base = Config::from_toml(DEFAULT_CONFIG_TOML).unwrap();
        base.hotzones.enabled = false;
        base.hotzones.zones = vec![HotZone::RightTop, HotZone::LeftBottom];
        base.hotzones.thickness = 9.0;
        base.animation.enabled = true;
        base.animation.duration_ms = 350;
        base.animation.style = AnimationStyle::Fade;
        base.animation.easing = Easing::EaseOutBack;
        base.drawer.pinned = true;
        base.ui.language = UiLanguage::En;
        base.tray.mode = TrayMode::TraypopOnly;
        base.window.hide_tray = true;
        base.cards.network_details = false;
        base.clock.format = "%H:%M:%S".to_owned();
        base.clock.show_week = true;
        base.media.show_when_paused = false;
        base.telemetry.metrics = vec!["cpu".to_owned(), "vram".to_owned()];
        base.modules.order = vec!["clock".to_owned(), "audio".to_owned()];
        save_ui_overrides(&main, &base).unwrap();
        assert_eq!(ui_overrides_path(&main), dir.join("config.ui.toml"));
        // El TOML principal no se toca.
        assert_eq!(std::fs::read_to_string(&main).unwrap(), DEFAULT_CONFIG_TOML);
        let sidecar = std::fs::read_to_string(ui_overrides_path(&main)).unwrap();
        assert!(sidecar.contains("pinned = true"));
        assert!(sidecar.contains("language = \"en\""));
        assert!(sidecar.contains("mode = \"traypop_only\""));
        assert!(sidecar.contains("hide_tray = true"));
        assert!(sidecar.contains("network_details = false"));
        assert!(sidecar.contains("show_when_paused = false"));
        assert!(sidecar.contains("format = \"%H:%M:%S\""));

        let loaded = load_existing(&main).unwrap();
        assert!(!loaded.hotzones.enabled);
        assert_eq!(
            loaded.hotzones.zones,
            vec![HotZone::RightTop, HotZone::LeftBottom]
        );
        assert_eq!(loaded.hotzones.thickness, 9.0);
        assert_eq!(loaded.animation.duration_ms, 350);
        assert_eq!(loaded.animation.style, AnimationStyle::Fade);
        assert_eq!(loaded.animation.easing, Easing::EaseOutBack);
        assert!(loaded.drawer.pinned);
        assert_eq!(loaded.ui.language, UiLanguage::En);
        assert_eq!(loaded.tray.mode, TrayMode::TraypopOnly);
        assert!(loaded.window.hide_tray);
        assert!(!loaded.cards.network_details);
        assert_eq!(loaded.clock.format, "%H:%M:%S");
        assert!(loaded.clock.show_week);
        assert!(!loaded.media.show_when_paused);
        assert_eq!(loaded.telemetry.metrics, ["cpu", "vram"]);
        assert_eq!(
            loaded.effective_modules(),
            vec![ModuleKind::Clock, ModuleKind::Audio]
        );
        // El resto de secciones siguen viniendo del principal.
        assert_eq!(loaded.window.width, base.window.width);
        assert_eq!(loaded.clock.format, base.clock.format);

        let initial = load_or_create(&main);
        assert!(initial.error.is_none());
        assert!(!initial.created);
        assert_eq!(initial.config.animation.duration_ms, 350);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_ui_sidecar_is_reported_without_losing_defaults() {
        let dir = temp_case_dir("sidecar-bad");
        let main = dir.join("config.toml");
        std::fs::write(&main, DEFAULT_CONFIG_TOML).unwrap();
        std::fs::write(
            ui_overrides_path(&main),
            "[hotzones]\nenabled = true\nzones = []\n",
        )
        .unwrap();
        assert!(load_existing(&main).is_err());
        let initial = load_or_create(&main);
        assert!(
            initial
                .error
                .as_deref()
                .is_some_and(|e| e.contains("ui.toml"))
        );
        assert!(initial.config.hotzones.enabled);
        assert_eq!(initial.config.hotzones.zones.len(), 6);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sidecar_with_only_tray_keeps_language_from_main() {
        let dir = temp_case_dir("sidecar-tray");
        let main = dir.join("config.toml");
        std::fs::write(&main, "[ui]\nlanguage = \"en\"\n[tray]\nmode = \"both\"\n").unwrap();
        std::fs::write(
            ui_overrides_path(&main),
            "# instalador\n[tray]\nmode = \"traypop_only\"\n",
        )
        .unwrap();
        let loaded = load_existing(&main).unwrap();
        assert_eq!(loaded.ui.language, UiLanguage::En);
        assert_eq!(loaded.tray.mode, TrayMode::TraypopOnly);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clock_second_detection() {
        assert!(!ClockConfig::default().has_seconds());
        for fmt in ["%H:%M:%S", "%T", "%X", "%c", "%r", "%+", "%H:%M:%.3f"] {
            let c = ClockConfig {
                format: fmt.to_owned(),
                ..ClockConfig::default()
            };
            assert!(c.has_seconds(), "{fmt}");
        }
    }
}
