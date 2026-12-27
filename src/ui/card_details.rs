//! Fichas de detalle de cada caja del panel: se abren con doble clic en la caja.
//!
//! Cada ficha muestra información ampliada de esa caja y sus ajustes propios
//! (persistidos en el sidecar `config.ui.toml`).

use chrono::Local;
use eframe::egui::{
    Align2, CornerRadius, Id, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};

use crate::config::{Config, ModuleKind};
use crate::i18n::{Lang, tr};
use crate::state::{
    AudioDevice, AudioSnapshot, MediaSnapshot, NetworkAdapter, NetworkKind, NetworkSnapshot,
    TelemetrySnapshot,
};
use crate::ui::icons;
use crate::ui::panels::calendar;
use crate::ui::theme::{Theme, body_font, display_font};
use crate::ui::widgets::{self, BtnKind, draw_bar, format_speed, truncate_text};

const METRIC_KEYS: [&str; 4] = ["cpu", "ram", "gpu", "vram"];

/// Alturas de reloj y formatos ofrecidos en la ficha de Reloj.
const CLOCK_PRESETS: [(&str, &str); 4] = [
    ("%H:%M", "24 h"),
    ("%H:%M:%S", "24 h + s"),
    ("%I:%M %p", "12 h"),
    ("%I:%M:%S %p", "12 h + s"),
];

pub struct CardData<'a> {
    pub audio: &'a AudioSnapshot,
    pub network: &'a NetworkSnapshot,
    pub telemetry: &'a TelemetrySnapshot,
    pub media: &'a MediaSnapshot,
}

#[derive(Debug, Default)]
pub struct CardActions {
    pub content_height: f32,
    // Red
    pub copy_ip: Option<String>,
    pub toggle_network_details: bool,
    // Audio
    pub set_master: Option<f32>,
    pub toggle_mute: bool,
    pub set_output: Option<String>,
    pub set_input: Option<String>,
    pub session_volume: Vec<(String, f32)>,
    pub toggle_session_mute: Vec<String>,
    // Rendimiento
    pub toggle_metric: Option<&'static str>,
    pub kill_pid: Option<u32>,
    // Reloj
    pub set_clock_format: Option<&'static str>,
    pub toggle_show_date: bool,
    pub toggle_show_week: bool,
    pub cal_prev: bool,
    pub cal_next: bool,
    pub cal_today: bool,
    // Multimedia
    pub media_previous: bool,
    pub media_play_pause: bool,
    pub media_next: bool,
    pub toggle_show_when_paused: bool,
    // Perfiles
    pub apply_profile: Option<usize>,
}

/// Alto lógico del contenido de la ficha de una caja.
pub fn card_height(kind: ModuleKind, cfg: &Config) -> f32 {
    match kind {
        ModuleKind::Network => 364.0,
        ModuleKind::Telemetry => 524.0,
        ModuleKind::Audio => 580.0,
        ModuleKind::Clock => 456.0,
        ModuleKind::Media => 252.0,
        ModuleKind::Profiles => {
            if cfg.profiles.is_empty() {
                200.0
            } else {
                let rows = cfg.profiles.len().min(6) as f32;
                92.0 + rows * 44.0
            }
        }
    }
}

/// Subtítulo de la cabecera del drawer para la ficha de una caja.
pub fn subtitle(kind: ModuleKind, lang: Lang) -> &'static str {
    match kind {
        ModuleKind::Network => tr(
            lang,
            "Tráfico en vivo, adaptadores y copiar IP",
            "Live traffic, adapters and copy IP",
        ),
        ModuleKind::Telemetry => tr(
            lang,
            "Métricas de la caja y procesos con más consumo",
            "Box metrics and busiest processes",
        ),
        ModuleKind::Audio => tr(
            lang,
            "Volumen maestro, dispositivos y mezclador",
            "Master volume, devices and mixer",
        ),
        ModuleKind::Clock => tr(
            lang,
            "Formato, fecha, semana ISO y calendario",
            "Format, date, ISO week and calendar",
        ),
        ModuleKind::Media => tr(
            lang,
            "Controles grandes y visibilidad de la caja",
            "Large controls and box visibility",
        ),
        ModuleKind::Profiles => tr(
            lang,
            "Todos los perfiles; pulsa uno para aplicarlo",
            "All profiles; click one to apply it",
        ),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    area: Rect,
    theme: &Theme,
    lang: Lang,
    kind: ModuleKind,
    cfg: &Config,
    data: &CardData<'_>,
    scroll: f32,
    calendar_year: i32,
    calendar_month: u32,
    active_profile: Option<usize>,
) -> CardActions {
    let mut actions = CardActions {
        content_height: card_height(kind, cfg),
        ..CardActions::default()
    };
    match kind {
        ModuleKind::Network => draw_network(
            ui,
            area,
            theme,
            lang,
            cfg,
            data.network,
            scroll,
            &mut actions,
        ),
        ModuleKind::Telemetry => draw_telemetry(
            ui,
            area,
            theme,
            lang,
            cfg,
            data.telemetry,
            scroll,
            &mut actions,
        ),
        ModuleKind::Audio => draw_audio(ui, area, theme, lang, data.audio, scroll, &mut actions),
        ModuleKind::Clock => draw_clock(
            ui,
            area,
            theme,
            lang,
            cfg,
            scroll,
            calendar_year,
            calendar_month,
            &mut actions,
        ),
        ModuleKind::Media => {
            draw_media(ui, area, theme, lang, cfg, data.media, scroll, &mut actions)
        }
        ModuleKind::Profiles => draw_profiles(
            ui,
            area,
            theme,
            lang,
            cfg,
            active_profile,
            scroll,
            &mut actions,
        ),
    }
    actions
}

// ---------------------------------------------------------------------------
// Utilidades comunes
// ---------------------------------------------------------------------------

fn section(painter: &Painter, theme: &Theme, x: f32, y: f32, text: &str) {
    painter.text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        text,
        display_font((theme.label_size + 1.0).max(9.0)),
        Theme::fade(theme.muted, 0.95),
    );
}

fn panel(painter: &Painter, rect: Rect, theme: &Theme, radius: u8, fill_alpha: f32) {
    painter.rect_filled(
        rect,
        CornerRadius::same(radius),
        Theme::with_alpha(theme.text, fill_alpha),
    );
    painter.rect_stroke(
        rect.shrink(0.5),
        CornerRadius::same(radius),
        Stroke::new(1.0, Theme::with_alpha(theme.text, 0.07)),
        StrokeKind::Inside,
    );
}

#[allow(clippy::too_many_arguments)]
fn toggle_row<IdSrc: std::hash::Hash + std::fmt::Debug>(
    ui: &mut Ui,
    painter: &Painter,
    theme: &Theme,
    lang: Lang,
    id: IdSrc,
    left: f32,
    right: f32,
    y: f32,
    label: &str,
    on: bool,
) -> bool {
    painter.text(
        pos2(left, y + 13.0),
        Align2::LEFT_CENTER,
        label,
        body_font(12.0),
        theme.text,
    );
    let rect = Rect::from_min_size(pos2(right - 62.0, y), vec2(62.0, 26.0));
    let text = if on {
        tr(lang, "Sí", "Yes")
    } else {
        tr(lang, "No", "No")
    };
    let kind = if on {
        BtnKind::ChipActive
    } else {
        BtnKind::Chip
    };
    widgets::button(ui, id, rect, text, theme, kind).clicked()
}

#[allow(clippy::too_many_arguments)]
fn circle_button(
    ui: &mut Ui,
    id_source: &'static str,
    center: Pos2,
    radius: f32,
    theme: &Theme,
    primary: bool,
    enabled: bool,
) -> bool {
    let rect = Rect::from_center_size(center, vec2(radius * 2.0, radius * 2.0));
    let response = ui.interact(rect, Id::unique(("card-circle", id_source)), Sense::click());
    let hovered = ui.input(|i| i.pointer.hover_pos().is_some_and(|p| rect.contains(p)));
    let painter = ui.painter();
    if primary {
        let fill = if !enabled {
            Theme::fade(theme.accent, 0.35)
        } else if hovered {
            theme.accent
        } else {
            Theme::fade(theme.accent, 0.88)
        };
        painter.circle_filled(center, radius, fill);
    } else {
        let fill = if !enabled {
            Theme::with_alpha(theme.text, 0.03)
        } else if hovered {
            Theme::with_alpha(theme.text, 0.15)
        } else {
            Theme::with_alpha(theme.text, 0.08)
        };
        painter.circle_filled(center, radius, fill);
    }
    enabled && response.clicked()
}

// ---------------------------------------------------------------------------
// Red
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn draw_network(
    ui: &mut Ui,
    area: Rect,
    theme: &Theme,
    lang: Lang,
    cfg: &Config,
    snap: &NetworkSnapshot,
    scroll: f32,
    actions: &mut CardActions,
) {
    let painter = ui.painter().clone();
    let left = area.left();
    let right = area.right();
    let width = area.width();
    let mut y = area.top() - scroll;

    section(
        &painter,
        theme,
        left,
        y + 8.0,
        tr(lang, "ESTA CONEXIÓN", "THIS CONNECTION"),
    );
    y += 24.0;

    let primary = snap.adapters.first();
    if snap.available {
        let small = body_font((theme.label_size + 1.5).max(9.5));
        painter.text(
            pos2(left, y + 12.0),
            Align2::LEFT_CENTER,
            format!("↓ {}", format_speed(snap.download_bps)),
            display_font(19.0),
            theme.text,
        );
        painter.text(
            pos2(left + 146.0, y + 12.0),
            Align2::LEFT_CENTER,
            format!("↑ {}", format_speed(snap.upload_bps)),
            display_font(19.0),
            theme.text,
        );
        if let Some(adapter) = primary {
            let badge = match adapter.kind {
                NetworkKind::Wifi => format!("Wi-Fi {}%", adapter.signal.unwrap_or(0)),
                kind => kind.label(lang).to_owned(),
            };
            painter.text(
                pos2(right, y + 12.0),
                Align2::RIGHT_CENTER,
                badge,
                small.clone(),
                theme.accent,
            );
        }
    } else {
        painter.text(
            pos2(left, y + 12.0),
            Align2::LEFT_CENTER,
            tr(lang, "Sin conexión activa", "No active connection"),
            display_font(14.0),
            Theme::fade(theme.muted, 0.9),
        );
    }
    y += 32.0;

    if let Some(adapter) = primary {
        let card_h = 98.0;
        let card = Rect::from_min_size(pos2(left, y), vec2(width, card_h));
        panel(&painter, card, theme, 11, 0.045);
        let name_font = display_font(13.0);
        painter.text(
            pos2(card.left() + 12.0, card.top() + 18.0),
            Align2::LEFT_CENTER,
            truncate_text(
                &painter,
                &adapter.name,
                name_font.clone(),
                card.width() - 110.0,
            ),
            name_font,
            theme.text,
        );
        let small = body_font((theme.label_size + 1.5).max(9.5));
        let badge = match adapter.kind {
            NetworkKind::Wifi => format!("Wi-Fi {}%", adapter.signal.unwrap_or(0)),
            _ if adapter.link_speed_mbps >= 1000 => {
                format!("{:.1} Gbps", adapter.link_speed_mbps as f32 / 1000.0)
            }
            _ if adapter.link_speed_mbps > 0 => format!("{} Mbps", adapter.link_speed_mbps),
            kind => kind.label(lang).to_owned(),
        };
        painter.text(
            pos2(card.right() - 12.0, card.top() + 18.0),
            Align2::RIGHT_CENTER,
            badge,
            small.clone(),
            theme.accent,
        );
        painter.text(
            pos2(card.left() + 12.0, card.top() + 37.0),
            Align2::LEFT_CENTER,
            truncate_text(
                &painter,
                &adapter.description,
                small.clone(),
                card.width() - 24.0,
            ),
            small.clone(),
            Theme::fade(theme.muted, 0.9),
        );
        match adapter.ipv4.as_deref() {
            Some(ip) => {
                let gw = adapter.gateway.as_deref().unwrap_or("—");
                let details = format!("IP {ip}   ·   {} {gw}", tr(lang, "Puerta", "Gateway"));
                painter.text(
                    pos2(card.left() + 12.0, card.top() + 68.0),
                    Align2::LEFT_CENTER,
                    truncate_text(&painter, &details, small.clone(), card.width() - 100.0),
                    small,
                    theme.text,
                );
                let copy_rect = Rect::from_min_size(
                    pos2(card.right() - 12.0 - 64.0, card.top() + 56.0),
                    vec2(64.0, 24.0),
                );
                if widgets::button(
                    ui,
                    "card-net-copy-primary",
                    copy_rect,
                    tr(lang, "Copiar IP", "Copy IP"),
                    theme,
                    BtnKind::Primary,
                )
                .clicked()
                {
                    actions.copy_ip = Some(ip.to_owned());
                }
            }
            None => {
                painter.text(
                    pos2(card.left() + 12.0, card.top() + 68.0),
                    Align2::LEFT_CENTER,
                    tr(lang, "Sin dirección IPv4", "No IPv4 address"),
                    small,
                    Theme::fade(theme.muted, 0.8),
                );
            }
        }
        y += card_h + 14.0;
    } else {
        y += 14.0;
    }

    // Otros adaptadores activos
    section(
        &painter,
        theme,
        left,
        y + 8.0,
        tr(lang, "OTROS ADAPTADORES ACTIVOS", "OTHER ACTIVE ADAPTERS"),
    );
    y += 22.0;
    let others: Vec<&NetworkAdapter> = snap.adapters.iter().skip(1).take(2).collect();
    if others.is_empty() {
        painter.text(
            pos2(left, y + 10.0),
            Align2::LEFT_CENTER,
            tr(
                lang,
                "No hay otros adaptadores activos",
                "No other active adapters",
            ),
            body_font(11.0),
            Theme::fade(theme.muted, 0.8),
        );
        y += 30.0;
    } else {
        for (index, adapter) in others.iter().enumerate() {
            let row = Rect::from_min_size(pos2(left, y), vec2(width, 46.0));
            panel(&painter, row, theme, 9, 0.035);
            let icon_center = pos2(row.left() + 20.0, row.center().y);
            match adapter.kind {
                NetworkKind::Wifi => icons::wifi(
                    &painter,
                    icon_center,
                    17.0,
                    adapter.signal.or(Some(0)),
                    theme.accent,
                ),
                _ => icons::ethernet(&painter, icon_center, 17.0, Theme::fade(theme.text, 0.9)),
            }
            let name_font = display_font(11.5);
            painter.text(
                pos2(row.left() + 38.0, row.center().y - 8.0),
                Align2::LEFT_CENTER,
                truncate_text(
                    &painter,
                    &adapter.name,
                    name_font.clone(),
                    row.width() - 140.0,
                ),
                name_font,
                theme.text,
            );
            let small = body_font((theme.label_size + 1.0).max(9.0));
            let sub = format!(
                "{}   ↓ {}  ↑ {}",
                adapter.ipv4.as_deref().unwrap_or("—"),
                format_speed(adapter.download_bps),
                format_speed(adapter.upload_bps)
            );
            painter.text(
                pos2(row.left() + 38.0, row.center().y + 8.5),
                Align2::LEFT_CENTER,
                truncate_text(&painter, &sub, small.clone(), row.width() - 136.0),
                small,
                Theme::fade(theme.muted, 0.9),
            );
            if let Some(ip) = adapter.ipv4.as_deref() {
                let copy_rect = Rect::from_center_size(
                    pos2(row.right() - 8.0 - 31.0, row.center().y),
                    vec2(62.0, 24.0),
                );
                if widgets::button(
                    ui,
                    ("card-net-copy", index),
                    copy_rect,
                    tr(lang, "Copiar", "Copy"),
                    theme,
                    BtnKind::Chip,
                )
                .clicked()
                {
                    actions.copy_ip = Some(ip.to_owned());
                }
            }
            y += 50.0;
        }
    }
    y += 6.0;

    if toggle_row(
        ui,
        &painter,
        theme,
        lang,
        "card-net-details",
        left,
        right,
        y,
        tr(
            lang,
            "Mostrar IP y puerta en la caja",
            "Show IP and gateway in the box",
        ),
        cfg.cards.network_details,
    ) {
        actions.toggle_network_details = true;
    }
}

// ---------------------------------------------------------------------------
// Rendimiento
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn draw_telemetry(
    ui: &mut Ui,
    area: Rect,
    theme: &Theme,
    lang: Lang,
    cfg: &Config,
    snap: &TelemetrySnapshot,
    scroll: f32,
    actions: &mut CardActions,
) {
    let painter = ui.painter().clone();
    let left = area.left();
    let right = area.right();
    let width = area.width();
    let mut y = area.top() - scroll;

    section(
        &painter,
        theme,
        left,
        y + 8.0,
        tr(lang, "MÉTRICAS DE LA CAJA", "BOX METRICS"),
    );
    y += 22.0;

    // Chips para activar/quitar métricas de la caja (al menos una).
    let mut x = left;
    for key in METRIC_KEYS {
        let label = key.to_uppercase();
        let active = cfg.telemetry.metrics.iter().any(|m| m == key);
        let w = widgets::text_width(&painter, &label, display_font(11.0)) + 26.0;
        let rect = Rect::from_min_size(pos2(x, y), vec2(w, 26.0));
        let kind = if active {
            BtnKind::ChipActive
        } else {
            BtnKind::Chip
        };
        if widgets::button(ui, ("card-metric", key), rect, &label, theme, kind).clicked() {
            actions.toggle_metric = Some(key);
        }
        x += w + 6.0;
    }
    let hint_x = x + 4.0;
    if hint_x < right - 80.0 {
        painter.text(
            pos2(hint_x, y + 13.0),
            Align2::LEFT_CENTER,
            tr(lang, "elige las de la caja", "pick the box ones"),
            body_font(9.5),
            Theme::fade(theme.muted, 0.75),
        );
    }
    y += 36.0;

    // Tarjetas 2x2 con las métricas grandes.
    let gap = 8.0;
    let card_w = (width - gap) * 0.5;
    let card_h = 82.0;
    let unavailable = tr(lang, "no disponible", "unavailable");
    let cards: [(&str, String, String, Option<f32>); 4] = [
        (
            "CPU",
            format!("{:.0}%", snap.cpu_percent.clamp(0.0, 100.0)),
            tr(lang, "uso del sistema", "system usage").to_owned(),
            snap.available
                .then_some((snap.cpu_percent / 100.0).clamp(0.0, 1.0)),
        ),
        (
            "RAM",
            format!("{:.0}%", snap.ram_percent.clamp(0.0, 100.0)),
            format!("{:.1} / {:.1} GB", snap.ram_used_gb, snap.ram_total_gb),
            snap.available
                .then_some((snap.ram_percent / 100.0).clamp(0.0, 1.0)),
        ),
        (
            "GPU",
            snap.gpu_percent
                .map(|v| format!("{v:.0}%"))
                .unwrap_or_else(|| "—".to_owned()),
            if snap.gpu_percent.is_some() {
                tr(lang, "motor 3D / más activo", "busiest 3D engine").to_owned()
            } else {
                unavailable.to_owned()
            },
            snap.gpu_percent.map(|v| (v / 100.0).clamp(0.0, 1.0)),
        ),
        (
            "VRAM",
            snap.vram_used_gb
                .map(|gb| format!("{gb:.1} GB"))
                .unwrap_or_else(|| "—".to_owned()),
            if snap.vram_used_gb.is_some() {
                tr(lang, "memoria dedicada usada", "dedicated memory used").to_owned()
            } else {
                unavailable.to_owned()
            },
            snap.vram_used_gb.map(|gb| (gb / 16.0).clamp(0.0, 1.0)),
        ),
    ];
    for (index, (label, value, sub, frac)) in cards.iter().enumerate() {
        let col = (index % 2) as f32;
        let row_i = (index / 2) as f32;
        let rect = Rect::from_min_size(
            pos2(left + (card_w + gap) * col, y + (card_h + gap) * row_i),
            vec2(card_w, card_h),
        );
        panel(&painter, rect, theme, 10, 0.04);
        painter.text(
            pos2(rect.left() + 11.0, rect.top() + 13.0),
            Align2::LEFT_CENTER,
            *label,
            display_font((theme.label_size + 0.5).max(8.5)),
            Theme::fade(theme.muted, 0.95),
        );
        painter.text(
            pos2(rect.left() + 11.0, rect.top() + 37.0),
            Align2::LEFT_CENTER,
            value,
            display_font(21.0),
            if frac.is_some() {
                theme.text
            } else {
                Theme::fade(theme.muted, 0.8)
            },
        );
        let sub_font = body_font((theme.label_size + 0.8).max(8.8));
        painter.text(
            pos2(rect.left() + 11.0, rect.top() + 57.0),
            Align2::LEFT_CENTER,
            truncate_text(&painter, sub, sub_font.clone(), rect.width() - 22.0),
            sub_font,
            Theme::fade(theme.muted, 0.85),
        );
        let bar = Rect::from_min_size(
            pos2(rect.left() + 11.0, rect.bottom() - 11.0),
            vec2(rect.width() - 22.0, 3.5),
        );
        draw_bar(
            &painter,
            bar,
            frac.unwrap_or(0.0).clamp(0.0, 1.0),
            if frac.is_some() {
                theme.accent
            } else {
                Theme::fade(theme.muted, 0.4)
            },
            Theme::with_alpha(theme.text, 0.12),
        );
    }
    y += 2.0 * card_h + gap + 12.0;

    // Procesos con más consumo
    section(
        &painter,
        theme,
        left,
        y + 6.0,
        tr(lang, "PROCESOS CON MÁS CONSUMO", "BUSIEST PROCESSES"),
    );
    y += 18.0;
    let cpu_x = left + width * 0.66;
    let ram_x = left + width * 0.80;
    let header_font = display_font((theme.label_size - 0.2).max(7.8));
    painter.text(
        pos2(left + 10.0, y),
        Align2::LEFT_CENTER,
        tr(lang, "PROCESO", "PROCESS"),
        header_font.clone(),
        Theme::fade(theme.muted, 0.9),
    );
    painter.text(
        pos2(cpu_x, y),
        Align2::RIGHT_CENTER,
        "CPU",
        header_font.clone(),
        Theme::fade(theme.muted, 0.9),
    );
    painter.text(
        pos2(ram_x, y),
        Align2::RIGHT_CENTER,
        "RAM",
        header_font,
        Theme::fade(theme.muted, 0.9),
    );
    y += 12.0;

    let list_bottom = area.bottom() - if snap.notice.is_some() { 16.0 } else { 4.0 };
    if snap.processes.is_empty() {
        painter.text(
            pos2(area.center().x, y + 26.0),
            Align2::CENTER_CENTER,
            tr(lang, "Sin datos de procesos", "No process data"),
            body_font(11.5),
            Theme::fade(theme.muted, 0.85),
        );
    } else {
        let name_font = display_font(12.0);
        let pid_font = body_font((theme.label_size + 0.5).max(8.5));
        let value_font = display_font(12.0);
        for (index, process) in snap.processes.iter().take(5).enumerate() {
            let row_h = 36.0;
            if y + row_h > list_bottom + 14.0 {
                break;
            }
            let row = Rect::from_min_size(pos2(left, y), vec2(width, row_h));
            panel(&painter, row, theme, 8, 0.035);
            painter.text(
                pos2(row.left() + 10.0, row.center().y - 7.5),
                Align2::LEFT_CENTER,
                truncate_text(
                    &painter,
                    &process.name,
                    name_font.clone(),
                    row.width() * 0.46,
                ),
                name_font.clone(),
                theme.text,
            );
            painter.text(
                pos2(row.left() + 10.0, row.center().y + 8.0),
                Align2::LEFT_CENTER,
                format!("PID {}", process.pid),
                pid_font.clone(),
                Theme::fade(theme.muted, 0.8),
            );
            painter.text(
                pos2(cpu_x, row.center().y),
                Align2::RIGHT_CENTER,
                format!("{:.1}%", process.cpu_percent),
                value_font.clone(),
                if process.cpu_percent >= 1.0 {
                    theme.accent
                } else {
                    Theme::fade(theme.muted, 0.95)
                },
            );
            painter.text(
                pos2(ram_x, row.center().y),
                Align2::RIGHT_CENTER,
                if process.memory_mb >= 1024.0 {
                    format!("{:.2} GB", process.memory_mb / 1024.0)
                } else {
                    format!("{:.0} MB", process.memory_mb)
                },
                value_font.clone(),
                Theme::fade(theme.text, 0.92),
            );
            let kill_rect =
                Rect::from_center_size(pos2(row.right() - 18.0, row.center().y), vec2(28.0, 24.0));
            let response = widgets::button(
                ui,
                ("card-kill", index, process.pid),
                kill_rect,
                "",
                theme,
                BtnKind::Danger,
            );
            let hovered =
                ui.input(|i| i.pointer.hover_pos().is_some_and(|p| kill_rect.contains(p)));
            icons::trash(
                ui.painter(),
                kill_rect.center(),
                13.0,
                if hovered {
                    eframe::egui::Color32::from_rgb(255, 130, 130)
                } else {
                    Theme::fade(theme.muted, 0.9)
                },
            );
            if response.clicked() {
                actions.kill_pid = Some(process.pid);
            }
            y += row_h + 4.0;
        }
    }

    if let Some(notice) = snap.notice.as_deref() {
        let font = body_font((theme.label_size + 1.0).max(9.0));
        painter.text(
            pos2(left, area.bottom() - 8.0),
            Align2::LEFT_CENTER,
            truncate_text(&painter, notice, font.clone(), width),
            font,
            theme.accent,
        );
    }
}

// ---------------------------------------------------------------------------
// Audio
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn device_chips(
    ui: &mut Ui,
    painter: &Painter,
    theme: &Theme,
    lang: Lang,
    left: f32,
    right: f32,
    y: &mut f32,
    devices: &[AudioDevice],
    id_prefix: &'static str,
) -> Option<String> {
    if devices.is_empty() {
        painter.text(
            pos2(left + 2.0, *y + 12.0),
            Align2::LEFT_CENTER,
            tr(lang, "Sin dispositivos activos", "No active devices"),
            body_font(10.5),
            Theme::fade(theme.muted, 0.75),
        );
        *y += 26.0;
        return None;
    }
    let font = display_font(11.0);
    let chip_h = 24.0;
    let gap = 6.0;
    let max_label = (right - left) * 0.44;
    let mut x = left;
    let mut row = 0usize;
    let mut chosen = None;
    for (index, device) in devices.iter().enumerate() {
        let label = truncate_text(painter, &device.name, font.clone(), max_label);
        let w = widgets::text_width(painter, &label, font.clone()) + 20.0;
        if x + w > right && x > left {
            row += 1;
            if row >= 2 {
                break;
            }
            x = left;
            *y += chip_h + gap;
        }
        let rect = Rect::from_min_size(pos2(x, *y), vec2(w, chip_h));
        let kind = if device.is_default {
            BtnKind::ChipActive
        } else {
            BtnKind::Chip
        };
        if widgets::button(ui, (id_prefix, index), rect, &label, theme, kind).clicked() {
            chosen = Some(device.id.clone());
        }
        x += w + gap;
    }
    *y += chip_h + 6.0;
    chosen
}

#[allow(clippy::too_many_arguments)]
fn draw_audio(
    ui: &mut Ui,
    area: Rect,
    theme: &Theme,
    lang: Lang,
    snap: &AudioSnapshot,
    scroll: f32,
    actions: &mut CardActions,
) {
    let painter = ui.painter().clone();
    let left = area.left();
    let right = area.right();
    let width = area.width();
    let mut y = area.top() - scroll;

    if !snap.available && snap.outputs.is_empty() {
        painter.text(
            area.center(),
            Align2::CENTER_CENTER,
            tr(lang, "Core Audio no disponible", "Core Audio unavailable"),
            body_font(12.0),
            theme.muted,
        );
        return;
    }

    // --- Volumen maestro -----------------------------------------------------
    let master = Rect::from_min_size(pos2(left, y), vec2(width, 62.0));
    panel(&painter, master, theme, 11, 0.045);
    let available = snap.available;
    let mute_rect = Rect::from_min_size(
        pos2(master.left() + 8.0, master.top() + 11.0),
        vec2(36.0, 40.0),
    );
    let response = ui.interact(mute_rect, Id::unique("card-audio-mute"), Sense::click());
    let hovered = ui.input(|i| i.pointer.hover_pos().is_some_and(|p| mute_rect.contains(p)));
    if hovered {
        painter.rect_filled(
            mute_rect,
            CornerRadius::same(8),
            Theme::with_alpha(theme.text, 0.08),
        );
    }
    let (icon_color, accent) = if available {
        (
            if snap.muted { theme.muted } else { theme.text },
            theme.accent,
        )
    } else {
        (
            Theme::fade(theme.muted, 0.55),
            Theme::fade(theme.accent, 0.45),
        )
    };
    icons::speaker(
        &painter,
        mute_rect.center(),
        22.0,
        snap.volume,
        snap.muted,
        icon_color,
        accent,
    );
    if response.clicked() && available {
        actions.toggle_mute = true;
    }
    let percent = if available {
        format!("{:.0}%", (snap.volume * 100.0).round())
    } else {
        "--%".to_owned()
    };
    painter.text(
        pos2(master.left() + 52.0, master.center().y),
        Align2::LEFT_CENTER,
        percent,
        display_font(19.0),
        if snap.muted { theme.muted } else { theme.text },
    );
    let slider_rect = Rect::from_min_size(
        pos2(master.left() + 122.0, master.center().y - 10.0),
        vec2(
            (master.right() - 12.0 - (master.left() + 122.0)).max(60.0),
            20.0,
        ),
    );
    if available
        && let Some(volume) =
            widgets::slider_row(ui, "card-audio-master", slider_rect, snap.volume, theme)
    {
        actions.set_master = Some(volume);
    }
    y += 74.0;

    // --- Salida --------------------------------------------------------------
    section(&painter, theme, left, y + 8.0, tr(lang, "SALIDA", "OUTPUT"));
    if !snap.default_output_name.is_empty() {
        let small = body_font((theme.label_size + 1.5).max(9.5));
        let shown = truncate_text(
            &painter,
            &snap.default_output_name,
            small.clone(),
            width * 0.58,
        );
        painter.text(
            pos2(right, y + 8.0),
            Align2::RIGHT_CENTER,
            shown,
            small,
            theme.muted,
        );
    }
    y += 20.0;
    if let Some(id) = device_chips(
        ui,
        &painter,
        theme,
        lang,
        left,
        right,
        &mut y,
        &snap.outputs,
        "card-out",
    ) {
        actions.set_output = Some(id);
    }
    y += 6.0;

    // --- Entrada -------------------------------------------------------------
    section(&painter, theme, left, y + 8.0, tr(lang, "ENTRADA", "INPUT"));
    if !snap.default_input_name.is_empty() {
        let small = body_font((theme.label_size + 1.5).max(9.5));
        let shown = truncate_text(
            &painter,
            &snap.default_input_name,
            small.clone(),
            width * 0.58,
        );
        painter.text(
            pos2(right, y + 8.0),
            Align2::RIGHT_CENTER,
            shown,
            small,
            theme.muted,
        );
    }
    y += 20.0;
    if let Some(id) = device_chips(
        ui,
        &painter,
        theme,
        lang,
        left,
        right,
        &mut y,
        &snap.inputs,
        "card-in",
    ) {
        actions.set_input = Some(id);
    }
    y += 6.0;

    // --- Mezclador -----------------------------------------------------------
    section(
        &painter,
        theme,
        left,
        y + 8.0,
        tr(lang, "MEZCLADOR POR APLICACIÓN", "PER-APP MIXER"),
    );
    y += 22.0;

    if snap.sessions.is_empty() {
        painter.text(
            pos2(area.center().x, y + 40.0),
            Align2::CENTER_CENTER,
            tr(
                lang,
                "Sin aplicaciones reproduciendo audio",
                "No apps playing audio",
            ),
            body_font(11.5),
            Theme::fade(theme.muted, 0.85),
        );
        return;
    }

    let row_h = 44.0;
    let row_gap = 5.0;
    let limit = area.bottom() - 4.0;
    let name_font = display_font(12.0);
    let sub_font = body_font((theme.label_size + 1.0).max(9.0));
    let percent_font = display_font(9.5);
    for (index, session) in snap.sessions.iter().enumerate() {
        if y + row_h > limit {
            break;
        }
        let row = Rect::from_min_size(pos2(left, y), vec2(width, row_h));
        panel(&painter, row, theme, 9, 0.04);
        let max_name = row.width() * 0.36;
        painter.text(
            pos2(row.left() + 10.0, row.center().y - 8.0),
            Align2::LEFT_CENTER,
            truncate_text(&painter, &session.name, name_font.clone(), max_name),
            name_font.clone(),
            theme.text,
        );
        let sub = if session.process_name.is_empty() {
            tr(lang, "Aplicación", "App")
        } else {
            session.process_name.as_str()
        };
        painter.text(
            pos2(row.left() + 10.0, row.center().y + 8.5),
            Align2::LEFT_CENTER,
            truncate_text(&painter, sub, sub_font.clone(), max_name),
            sub_font.clone(),
            Theme::fade(theme.muted, 0.9),
        );
        let slider_left = row.left() + row.width() * 0.39;
        let slider_right = row.right() - 82.0;
        let slider_rect = Rect::from_min_size(
            pos2(slider_left, row.center().y - 8.0),
            vec2((slider_right - slider_left).max(36.0), 16.0),
        );
        if let Some(volume) = widgets::slider_row(
            ui,
            ("card-session", index, session.id.as_str()),
            slider_rect,
            session.volume,
            theme,
        ) {
            actions.session_volume.push((session.id.clone(), volume));
        }
        painter.text(
            pos2(row.right() - 46.0, row.center().y),
            Align2::RIGHT_CENTER,
            format!("{:.0}%", (session.volume * 100.0).round()),
            percent_font.clone(),
            Theme::fade(theme.muted, 0.95),
        );
        let mute_rect =
            Rect::from_center_size(pos2(row.right() - 16.0, row.center().y), vec2(28.0, 26.0));
        let response = ui.interact(
            mute_rect,
            Id::unique(("card-mute", index, session.id.as_str())),
            Sense::click(),
        );
        let hovered = ui.input(|i| i.pointer.hover_pos().is_some_and(|p| mute_rect.contains(p)));
        if hovered || session.muted {
            let fill = if session.muted {
                Theme::fade(theme.accent, 0.16)
            } else {
                Theme::with_alpha(theme.text, 0.08)
            };
            ui.painter()
                .rect_filled(mute_rect, CornerRadius::same(7), fill);
        }
        let color = if session.muted {
            theme.muted
        } else if hovered {
            theme.text
        } else {
            Theme::fade(theme.muted, 0.95)
        };
        icons::speaker(
            ui.painter(),
            mute_rect.center(),
            15.0,
            if session.muted { 0.0 } else { 0.8 },
            session.muted,
            color,
            theme.accent,
        );
        if response.clicked() {
            actions.toggle_session_mute.push(session.id.clone());
        }
        y += row_h + row_gap;
    }
}

// ---------------------------------------------------------------------------
// Reloj y calendario
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn draw_clock(
    ui: &mut Ui,
    area: Rect,
    theme: &Theme,
    lang: Lang,
    cfg: &Config,
    scroll: f32,
    calendar_year: i32,
    calendar_month: u32,
    actions: &mut CardActions,
) {
    let painter = ui.painter().clone();
    let left = area.left();
    let right = area.right();
    let mut y = area.top() - scroll;

    section(
        &painter,
        theme,
        left,
        y + 8.0,
        tr(lang, "OPCIONES DEL RELOJ", "CLOCK OPTIONS"),
    );
    y += 22.0;

    // Formatos de hora
    let mut x = left;
    for (index, (fmt, label)) in CLOCK_PRESETS.iter().enumerate() {
        let w = widgets::text_width(&painter, label, display_font(11.0)) + 22.0;
        let rect = Rect::from_min_size(pos2(x, y), vec2(w, 26.0));
        let kind = if cfg.clock.format == *fmt {
            BtnKind::ChipActive
        } else {
            BtnKind::Chip
        };
        if widgets::button(ui, ("card-clock-fmt", index), rect, label, theme, kind).clicked() {
            actions.set_clock_format = Some(fmt);
        }
        x += w + 6.0;
    }
    y += 34.0;

    if toggle_row(
        ui,
        &painter,
        theme,
        lang,
        "card-clock-date",
        left,
        right,
        y,
        tr(lang, "Mostrar fecha", "Show date"),
        cfg.clock.show_date,
    ) {
        actions.toggle_show_date = true;
    }
    y += 30.0;
    if toggle_row(
        ui,
        &painter,
        theme,
        lang,
        "card-clock-week",
        left,
        right,
        y,
        tr(lang, "Mostrar semana ISO", "Show ISO week"),
        cfg.clock.show_week,
    ) {
        actions.toggle_show_week = true;
    }
    y += 34.0;

    section(
        &painter,
        theme,
        left,
        y + 6.0,
        tr(lang, "CALENDARIO", "CALENDAR"),
    );
    y += 16.0;
    let body = Rect::from_min_max(pos2(left, y), pos2(right, area.bottom().max(y + 260.0)));
    let cal = calendar::draw_body(
        ui,
        body,
        theme,
        lang,
        Local::now().date_naive(),
        calendar_year,
        calendar_month,
    );
    actions.cal_prev = cal.prev_month;
    actions.cal_next = cal.next_month;
    actions.cal_today = cal.go_today;
}

// ---------------------------------------------------------------------------
// Multimedia
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn draw_media(
    ui: &mut Ui,
    area: Rect,
    theme: &Theme,
    lang: Lang,
    cfg: &Config,
    snap: &MediaSnapshot,
    scroll: f32,
    actions: &mut CardActions,
) {
    let painter = ui.painter().clone();
    let left = area.left();
    let right = area.right();
    let width = area.width();
    let mut y = area.top() - scroll;

    let card_h = 168.0;
    let card = Rect::from_min_size(pos2(left, y), vec2(width, card_h));
    if !snap.available {
        panel(&painter, card, theme, 12, 0.035);
        painter.text(
            pos2(card.center().x, card.center().y - 10.0),
            Align2::CENTER_CENTER,
            tr(
                lang,
                "No hay ninguna sesión de medios activa",
                "No active media session",
            ),
            body_font(12.0),
            Theme::fade(theme.muted, 0.9),
        );
        painter.text(
            pos2(card.center().x, card.center().y + 12.0),
            Align2::CENTER_CENTER,
            tr(
                lang,
                "Reproduce algo en cualquier app y aparecerá aquí",
                "Play something in any app and it shows up here",
            ),
            body_font(10.0),
            Theme::fade(theme.muted, 0.7),
        );
    } else {
        panel(&painter, card, theme, 12, 0.045);
        let max_text = card.width() - 40.0;
        let source = if snap.source_app.is_empty() {
            "Windows Media Session".to_owned()
        } else {
            snap.source_app.clone()
        };
        let small = body_font((theme.label_size + 1.5).max(9.5));
        painter.text(
            pos2(card.center().x, card.top() + 18.0),
            Align2::CENTER_CENTER,
            truncate_text(&painter, &source, small.clone(), max_text),
            small.clone(),
            theme.accent,
        );
        painter.text(
            pos2(card.center().x, card.top() + 47.0),
            Align2::CENTER_CENTER,
            truncate_text(&painter, &snap.title, display_font(18.0), max_text),
            display_font(18.0),
            theme.text,
        );
        let artist = if snap.artist.is_empty() {
            tr(lang, "Artista desconocido", "Unknown artist")
        } else {
            snap.artist.as_str()
        };
        painter.text(
            pos2(card.center().x, card.top() + 72.0),
            Align2::CENTER_CENTER,
            truncate_text(&painter, artist, body_font(12.5), max_text),
            body_font(12.5),
            Theme::fade(theme.muted, 0.95),
        );
        if !snap.album.is_empty() {
            painter.text(
                pos2(card.center().x, card.top() + 90.0),
                Align2::CENTER_CENTER,
                truncate_text(&painter, &snap.album, small, max_text),
                body_font((theme.label_size + 1.5).max(9.5)),
                Theme::fade(theme.muted, 0.75),
            );
        }

        // Controles grandes
        let cy = card.top() + 128.0;
        let cx = card.center().x;
        let prev = pos2(cx - 72.0, cy);
        let play = pos2(cx, cy);
        let next = pos2(cx + 72.0, cy);
        if circle_button(
            ui,
            "card-media-prev",
            prev,
            20.0,
            theme,
            false,
            snap.can_previous,
        ) {
            actions.media_previous = true;
        }
        icons::skip(
            ui.painter(),
            prev,
            16.0,
            false,
            if snap.can_previous {
                theme.text
            } else {
                Theme::fade(theme.muted, 0.45)
            },
        );
        if circle_button(
            ui,
            "card-media-play",
            play,
            27.0,
            theme,
            true,
            snap.can_play_pause,
        ) {
            actions.media_play_pause = true;
        }
        icons::play_pause(
            ui.painter(),
            play,
            20.0,
            snap.playing,
            if snap.can_play_pause {
                theme.background
            } else {
                Theme::fade(theme.background, 0.6)
            },
        );
        if circle_button(
            ui,
            "card-media-next",
            next,
            20.0,
            theme,
            false,
            snap.can_next,
        ) {
            actions.media_next = true;
        }
        icons::skip(
            ui.painter(),
            next,
            16.0,
            true,
            if snap.can_next {
                theme.text
            } else {
                Theme::fade(theme.muted, 0.45)
            },
        );
    }
    y += card_h + 14.0;

    if toggle_row(
        ui,
        &painter,
        theme,
        lang,
        "card-media-paused",
        left,
        right,
        y,
        tr(
            lang,
            "Mostrar la caja en pausa",
            "Show the box while paused",
        ),
        cfg.media.show_when_paused,
    ) {
        actions.toggle_show_when_paused = true;
    }
}

// ---------------------------------------------------------------------------
// Perfiles
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn draw_profiles(
    ui: &mut Ui,
    area: Rect,
    theme: &Theme,
    lang: Lang,
    cfg: &Config,
    active_profile: Option<usize>,
    scroll: f32,
    actions: &mut CardActions,
) {
    let painter = ui.painter().clone();
    let left = area.left();
    let width = area.width();
    let mut y = area.top() - scroll;

    if cfg.profiles.is_empty() {
        painter.text(
            pos2(left, y + 12.0),
            Align2::LEFT_CENTER,
            tr(
                lang,
                "Aún no hay perfiles configurados",
                "No profiles configured yet",
            ),
            display_font(13.0),
            theme.text,
        );
        y += 28.0;
        let small = body_font((theme.label_size + 1.5).max(9.5));
        painter.text(
            pos2(left, y + 8.0),
            Align2::LEFT_CENTER,
            tr(
                lang,
                "Añade bloques [[profiles]] en config.toml (se recarga solo):",
                "Add [[profiles]] blocks to config.toml (live-reloaded):",
            ),
            small.clone(),
            Theme::fade(theme.muted, 0.9),
        );
        y += 20.0;
        let code_h = 92.0;
        let code = Rect::from_min_size(pos2(left, y), vec2(width, code_h));
        panel(&painter, code, theme, 9, 0.04);
        let code_font = display_font((theme.label_size + 1.8).max(10.0));
        for (index, line) in [
            "[[profiles]]",
            "name = \"Desktop\"",
            "output_device = \"G733\"",
            "volume = 0.40",
        ]
        .iter()
        .enumerate()
        {
            painter.text(
                pos2(code.left() + 12.0, code.top() + 14.0 + index as f32 * 20.0),
                Align2::LEFT_CENTER,
                *line,
                code_font.clone(),
                if index == 0 {
                    theme.accent
                } else {
                    Theme::fade(theme.text, 0.92)
                },
            );
        }
        y += code_h + 12.0;
        painter.text(
            pos2(left, y + 8.0),
            Align2::LEFT_CENTER,
            tr(
                lang,
                "Cada perfil puede cambiar salida, entrada, volumen y refresco de pantalla.",
                "Each profile can switch output, input, volume and display refresh rate.",
            ),
            small,
            Theme::fade(theme.muted, 0.8),
        );
        return;
    }

    let small = body_font((theme.label_size + 1.5).max(9.5));
    painter.text(
        pos2(left, y + 8.0),
        Align2::LEFT_CENTER,
        tr(
            lang,
            "Pulsa un perfil para aplicarlo al momento:",
            "Click a profile to apply it right now:",
        ),
        small.clone(),
        Theme::fade(theme.muted, 0.9),
    );
    y += 22.0;

    for (index, profile) in cfg.profiles.iter().take(6).enumerate() {
        let row = Rect::from_min_size(pos2(left, y), vec2(width, 38.0));
        let active = active_profile == Some(index);
        panel(&painter, row, theme, 9, if active { 0.07 } else { 0.035 });
        if active {
            painter.rect_stroke(
                row.shrink(0.5),
                CornerRadius::same(9),
                Stroke::new(1.0, Theme::fade(theme.accent, 0.55)),
                StrokeKind::Inside,
            );
        }
        let name_font = display_font(12.5);
        let max_name = row.width() - 100.0;
        painter.text(
            pos2(row.left() + 12.0, row.center().y - 8.0),
            Align2::LEFT_CENTER,
            truncate_text(&painter, &profile.name, name_font.clone(), max_name),
            name_font,
            theme.text,
        );
        let mut extras = Vec::new();
        if let Some(device) = profile.output_device.as_deref() {
            extras.push(format!("{} {device}", tr(lang, "Salida", "Output")));
        }
        if profile.refresh_hz != 0 {
            extras.push(format!("{} Hz", profile.refresh_hz));
        }
        if let Some(volume) = profile.volume {
            extras.push(format!("{:.0}%", volume * 100.0));
        }
        let sub = if extras.is_empty() {
            tr(lang, "Sin cambios", "No changes").to_owned()
        } else {
            extras.join("  ·  ")
        };
        painter.text(
            pos2(row.left() + 12.0, row.center().y + 8.5),
            Align2::LEFT_CENTER,
            truncate_text(&painter, &sub, small.clone(), max_name),
            small.clone(),
            Theme::fade(theme.muted, 0.9),
        );
        let btn_rect = Rect::from_center_size(
            pos2(row.right() - 8.0 - 34.0, row.center().y),
            vec2(68.0, 24.0),
        );
        let label = if active {
            tr(lang, "Activo", "Active")
        } else {
            tr(lang, "Aplicar", "Apply")
        };
        let kind = if active {
            BtnKind::ChipActive
        } else {
            BtnKind::Chip
        };
        if widgets::button(ui, ("card-profile", index), btn_rect, label, theme, kind).clicked() {
            actions.apply_profile = Some(index);
        }
        y += 44.0;
    }
    if cfg.profiles.len() > 6 {
        painter.text(
            pos2(left, y + 8.0),
            Align2::LEFT_CENTER,
            format!(
                "+{} {}",
                cfg.profiles.len() - 6,
                tr(lang, "más en config.toml", "more in config.toml")
            ),
            small,
            Theme::fade(theme.muted, 0.75),
        );
    }
}
