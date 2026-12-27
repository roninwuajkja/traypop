//! Panel desplegable (drawer): cabecera común y "boxs" de información.

use chrono::{DateTime, Datelike, Local};
use eframe::egui::{Align2, CornerRadius, Id, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::config::{Config, ModuleKind, ProfileConfig, TelemetryConfig};
use crate::i18n::{Lang, tr};
use crate::state::{AudioSnapshot, MediaSnapshot, NetworkKind, NetworkSnapshot, TelemetrySnapshot};
use crate::ui::icons;
use crate::ui::theme::{Theme, body_font, display_font};
use crate::ui::widgets::{self, BtnKind, draw_bar, format_speed, truncate_text};

const WEEKDAYS_LONG_ES: [&str; 7] = [
    "Lunes",
    "Martes",
    "Miércoles",
    "Jueves",
    "Viernes",
    "Sábado",
    "Domingo",
];
const WEEKDAYS_LONG_EN: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
const MONTHS_ES: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];
const MONTHS_EN: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

pub struct DrawerData<'a> {
    pub audio: &'a AudioSnapshot,
    pub network: &'a NetworkSnapshot,
    pub telemetry: &'a TelemetrySnapshot,
    pub media: &'a MediaSnapshot,
}

#[derive(Debug)]
pub struct HeaderActions {
    pub close: bool,
    pub settings: bool,
    pub pin: bool,
    pub back: bool,
    pub content: Rect,
}

/// Cabecera del drawer con botones cerrar / ajustes / pin / volver y separador.
#[allow(clippy::too_many_arguments)]
pub fn shell(
    ui: &mut Ui,
    full_rect: Rect,
    theme: &Theme,
    lang: Lang,
    title: &str,
    subtitle: &str,
    show_settings: bool,
    show_back: bool,
    pinned: bool,
) -> HeaderActions {
    let left = full_rect.left() + 14.0;
    let right = full_rect.right() - 14.0;
    let top = full_rect.top() + 12.0;
    let painter = ui.painter().clone();

    let title_font = display_font(17.0);
    painter.text(
        pos2(left, top + 11.0),
        Align2::LEFT_CENTER,
        title,
        title_font,
        theme.text,
    );
    if !subtitle.is_empty() {
        let sub_font = body_font(11.0);
        let buttons_w = if show_settings { 132.0 } else { 80.0 };
        painter.text(
            pos2(left, top + 28.0),
            Align2::LEFT_CENTER,
            truncate_text(
                &painter,
                subtitle,
                sub_font.clone(),
                (right - left - buttons_w).max(60.0),
            ),
            sub_font,
            Theme::fade(theme.muted, 0.95),
        );
    }

    let mut actions = HeaderActions {
        close: false,
        settings: false,
        pin: false,
        back: false,
        content: Rect::from_min_size(pos2(0.0, 0.0), vec2(0.0, 0.0)),
    };

    // Cerrar (siempre)
    let close_rect = Rect::from_center_size(pos2(right - 13.0, top + 13.0), vec2(26.0, 26.0));
    let close = widgets::button(ui, "drawer-close", close_rect, "", theme, BtnKind::Ghost);
    let hover_close = ui.input(|i| {
        i.pointer
            .hover_pos()
            .is_some_and(|p| close_rect.contains(p))
    });
    icons::close(
        ui.painter(),
        close_rect.center(),
        10.5,
        if hover_close { theme.text } else { theme.muted },
    );
    actions.close = close.clicked();

    let mut next_right = right - 38.0;
    if show_settings {
        let rect = Rect::from_center_size(pos2(next_right - 13.0, top + 13.0), vec2(26.0, 26.0));
        let response = widgets::button(ui, "drawer-settings", rect, "", theme, BtnKind::Ghost);
        let hovered = ui.input(|i| i.pointer.hover_pos().is_some_and(|p| rect.contains(p)));
        icons::sliders(
            ui.painter(),
            rect.center(),
            14.0,
            if hovered { theme.text } else { theme.muted },
        );
        actions.settings = response.clicked();
        next_right -= 32.0;

        // Pin: mantiene el panel abierto aunque el ratón salga.
        let pin_rect =
            Rect::from_center_size(pos2(next_right - 13.0, top + 13.0), vec2(26.0, 26.0));
        let response = widgets::button(ui, "drawer-pin", pin_rect, "", theme, BtnKind::Ghost);
        let hovered = ui.input(|i| i.pointer.hover_pos().is_some_and(|p| pin_rect.contains(p)));
        if pinned {
            ui.painter().rect_filled(
                pin_rect,
                CornerRadius::same(8),
                Theme::fade(theme.accent, 0.16),
            );
        } else if hovered {
            ui.painter().rect_filled(
                pin_rect,
                CornerRadius::same(8),
                Theme::with_alpha(theme.text, 0.08),
            );
        }
        icons::pin(
            ui.painter(),
            pin_rect.center(),
            13.5,
            pinned,
            if pinned {
                theme.accent
            } else if hovered {
                theme.text
            } else {
                theme.muted
            },
        );
        actions.pin = response.clicked();
        next_right -= 32.0;
    }
    if show_back {
        let rect = Rect::from_min_size(pos2(next_right - 58.0, top + 1.0), vec2(58.0, 24.0));
        let response = widgets::button(
            ui,
            "drawer-back",
            rect,
            tr(lang, "Volver", "Back"),
            theme,
            BtnKind::Chip,
        );
        actions.back = response.clicked();
    }

    ui.painter().line_segment(
        [
            pos2(full_rect.left() + 12.0, full_rect.top() + 48.0),
            pos2(full_rect.right() - 12.0, full_rect.top() + 48.0),
        ],
        Stroke::new(1.0, Theme::with_alpha(theme.text, 0.08)),
    );
    actions.content = Rect::from_min_max(
        pos2(left, full_rect.top() + 56.0),
        pos2(right, full_rect.bottom() - 10.0),
    );
    actions
}

/// Módulos visibles como boxs (mismo orden que `modules.order`).
/// Multimedia se oculta sin sesión (o en pausa si `media.show_when_paused = false`);
/// Perfiles se muestra siempre, con un aviso si aún no hay `[[profiles]]`.
pub fn dashboard_modules(
    cfg: &Config,
    media_available: bool,
    media_playing: bool,
) -> Vec<ModuleKind> {
    cfg.effective_modules()
        .into_iter()
        .filter(|module| match module {
            ModuleKind::Media => media_available && (cfg.media.show_when_paused || media_playing),
            _ => true,
        })
        .collect()
}

pub fn box_height(module: ModuleKind, cfg: &Config) -> f32 {
    match module {
        ModuleKind::Network => 104.0,
        ModuleKind::Telemetry => 126.0,
        ModuleKind::Audio => 108.0,
        ModuleKind::Clock => 126.0,
        ModuleKind::Media => 112.0,
        ModuleKind::Profiles => {
            let rows = cfg.profiles.len().min(3) as f32;
            74.0 + rows * 30.0
        }
    }
}

pub fn dashboard_content_height(modules: &[ModuleKind], cfg: &Config) -> f32 {
    if modules.is_empty() {
        return 60.0;
    }
    let gaps = (modules.len().saturating_sub(1)) as f32 * 8.0;
    modules.iter().map(|m| box_height(*m, cfg)).sum::<f32>() + gaps
}

#[derive(Debug, Default)]
pub struct DashboardActions {
    pub copy_ip: Option<String>,
    pub set_master: Option<f32>,
    pub toggle_mute: bool,
    pub media_previous: bool,
    pub media_play_pause: bool,
    pub media_next: bool,
    pub apply_profile: Option<usize>,
    /// Doble clic en una caja: abrir su ficha de detalle y ajustes.
    pub open_card: Option<ModuleKind>,
    pub content_height: f32,
}

#[allow(clippy::too_many_arguments)]
pub fn show_dashboard(
    ui: &mut Ui,
    content_rect: Rect,
    theme: &Theme,
    lang: Lang,
    cfg: &Config,
    data: &DrawerData<'_>,
    scroll: f32,
    active_profile: Option<usize>,
) -> DashboardActions {
    let mut actions = DashboardActions::default();
    let modules = dashboard_modules(cfg, data.media.available, data.media.playing);
    let total_h = dashboard_content_height(&modules, cfg);
    actions.content_height = total_h;
    let painter = ui.painter().clone();

    if modules.is_empty() {
        painter.text(
            content_rect.center(),
            Align2::CENTER_CENTER,
            tr(
                lang,
                "No hay boxs activas. Abre Ajustes para añadirlas.",
                "No active boxes. Open Settings to add some.",
            ),
            body_font(11.5),
            Theme::fade(theme.muted, 0.9),
        );
        return actions;
    }

    let now = Local::now();
    let mut y = content_rect.top() - scroll;
    for module in &modules {
        let h = box_height(*module, cfg);
        let rect = Rect::from_min_size(pos2(content_rect.left(), y), vec2(content_rect.width(), h));
        if rect.bottom() >= content_rect.top() - 1.0 && rect.top() <= content_rect.bottom() + 1.0 {
            // Doble clic en cualquier punto libre de la caja (los botones y deslizadores
            // internos se registran después y tienen prioridad sobre su zona).
            let card = ui.interact(
                rect,
                Id::unique(("drawer-card", module.key())),
                Sense::click(),
            );
            if card.hovered() || card.has_focus() {
                painter.rect_filled(
                    rect,
                    CornerRadius::same(11),
                    Theme::fade(theme.accent, 0.08),
                );
                painter.rect_stroke(
                    rect,
                    CornerRadius::same(11),
                    Stroke::new(1.0, Theme::fade(theme.accent, 0.55)),
                    StrokeKind::Inside,
                );
                card.clone().on_hover_text(tr(
                    lang,
                    "Doble clic para ver detalles",
                    "Double-click for details",
                ));
            }
            if card.double_clicked()
                || (card.has_focus() && ui.input(|i| i.key_pressed(eframe::egui::Key::Enter)))
            {
                actions.open_card = Some(*module);
            }
            match module {
                ModuleKind::Network => box_network(
                    ui,
                    &painter,
                    rect,
                    theme,
                    lang,
                    cfg.cards.network_details,
                    data.network,
                    &mut actions,
                ),
                ModuleKind::Telemetry => {
                    box_telemetry(&painter, rect, theme, lang, &cfg.telemetry, data.telemetry)
                }
                ModuleKind::Audio => box_audio(ui, &painter, rect, theme, data.audio, &mut actions),
                ModuleKind::Clock => box_clock(&painter, rect, theme, lang, cfg, &now),
                ModuleKind::Media => {
                    box_media(ui, &painter, rect, theme, lang, data.media, &mut actions)
                }
                ModuleKind::Profiles => box_profiles(
                    ui,
                    &painter,
                    rect,
                    theme,
                    lang,
                    &cfg.profiles,
                    active_profile,
                    &mut actions,
                ),
            }
        }
        y += h + 8.0;
    }

    // Barra de scroll discreta si el contenido no cabe.
    if total_h > content_rect.height() + 0.5 {
        let track = Rect::from_min_size(
            pos2(content_rect.right() - 3.0, content_rect.top()),
            vec2(3.0, content_rect.height()),
        );
        painter.rect_filled(
            track,
            CornerRadius::same(2),
            Theme::with_alpha(theme.text, 0.06),
        );
        let fraction = (content_rect.height() / total_h).clamp(0.08, 1.0);
        let thumb_h = (track.height() * fraction).max(18.0);
        let max_scroll = (total_h - content_rect.height()).max(1.0);
        let pos = (scroll / max_scroll).clamp(0.0, 1.0);
        let thumb_y = track.top() + (track.height() - thumb_h) * pos;
        let thumb = Rect::from_min_size(pos2(track.left(), thumb_y), vec2(track.width(), thumb_h));
        painter.rect_filled(
            thumb,
            CornerRadius::same(2),
            Theme::fade(theme.accent, 0.75),
        );
    }

    actions
}

fn draw_box(
    painter: &eframe::egui::Painter,
    rect: Rect,
    theme: &Theme,
    title: &str,
    right_text: Option<&str>,
) -> Rect {
    painter.rect_filled(
        rect,
        CornerRadius::same(11),
        Theme::with_alpha(theme.text, 0.065),
    );
    painter.rect_stroke(
        rect.shrink(0.5),
        CornerRadius::same(11),
        Stroke::new(1.0, theme.border),
        StrokeKind::Inside,
    );
    let title_font = display_font((theme.label_size + 1.5).max(10.0));
    painter.text(
        pos2(rect.left() + 12.0, rect.top() + 14.0),
        Align2::LEFT_CENTER,
        title,
        title_font,
        theme.accent,
    );
    if let Some(right) = right_text {
        let small = body_font((theme.label_size + 0.5).max(8.5));
        let max_w = rect.width() * 0.55;
        painter.text(
            pos2(rect.right() - 12.0, rect.top() + 14.0),
            Align2::RIGHT_CENTER,
            truncate_text(painter, right, small.clone(), max_w),
            small,
            Theme::fade(theme.muted, 0.85),
        );
    }
    Rect::from_min_max(
        pos2(rect.left() + 12.0, rect.top() + 26.0),
        pos2(rect.right() - 12.0, rect.bottom() - 8.0),
    )
}

#[allow(clippy::too_many_arguments)]
fn box_network(
    ui: &mut Ui,
    painter: &eframe::egui::Painter,
    rect: Rect,
    theme: &Theme,
    lang: Lang,
    show_details: bool,
    snapshot: &NetworkSnapshot,
    actions: &mut DashboardActions,
) {
    let primary = snapshot.adapters.first();
    let right = match primary {
        Some(adapter) => match adapter.kind {
            NetworkKind::Wifi => format!("Wi-Fi {}%", adapter.signal.unwrap_or(0)),
            kind => kind.label(lang).to_owned(),
        },
        None => tr(lang, "Sin conexión", "No connection").to_owned(),
    };
    let inner = draw_box(
        painter,
        rect,
        theme,
        tr(lang, "RED", "NETWORK"),
        Some(&right),
    );
    if !snapshot.available {
        painter.text(
            inner.center(),
            Align2::CENTER_CENTER,
            tr(lang, "Sin conexión activa", "No active connection"),
            body_font(11.5),
            Theme::fade(theme.muted, 0.85),
        );
        return;
    }
    let rates = format!(
        "↓ {}   ↑ {}",
        format_speed(snapshot.download_bps),
        format_speed(snapshot.upload_bps)
    );
    painter.text(
        pos2(inner.left(), inner.top() + 13.0),
        Align2::LEFT_CENTER,
        rates,
        display_font(14.0),
        theme.text,
    );
    if let Some(adapter) = primary {
        let small = body_font((theme.label_size + 1.5).max(9.5));
        let name_w = if show_details {
            inner.width() * 0.62
        } else {
            inner.width() - 76.0
        };
        painter.text(
            pos2(inner.left(), inner.top() + 32.0),
            Align2::LEFT_CENTER,
            truncate_text(painter, &adapter.name, small.clone(), name_w),
            small.clone(),
            Theme::fade(theme.muted, 0.92),
        );
        if show_details {
            let ip_text = adapter.ipv4.as_deref().unwrap_or("—");
            let gw_text = adapter.gateway.as_deref().unwrap_or("—");
            let details = format!(
                "IP {ip_text}   ·   {} {gw_text}",
                tr(lang, "Puerta", "Gateway")
            );
            painter.text(
                pos2(inner.left(), inner.top() + 51.0),
                Align2::LEFT_CENTER,
                truncate_text(painter, &details, small.clone(), inner.width() - 74.0),
                small,
                theme.text,
            );
        }
        if let Some(ip) = adapter.ipv4.as_deref() {
            let copy_y = if show_details {
                inner.top() + 39.0
            } else {
                inner.top() + 24.0
            };
            let copy_rect =
                Rect::from_min_size(pos2(inner.right() - 64.0, copy_y), vec2(64.0, 24.0));
            let clicked = widgets::button(
                ui,
                ("drawer-copy-ip", adapter.if_index),
                copy_rect,
                tr(lang, "Copiar IP", "Copy IP"),
                theme,
                BtnKind::Primary,
            )
            .clicked();
            if clicked {
                actions.copy_ip = Some(ip.to_owned());
            }
        }
    }
}

fn box_telemetry(
    painter: &eframe::egui::Painter,
    rect: Rect,
    theme: &Theme,
    lang: Lang,
    cfg: &TelemetryConfig,
    snapshot: &TelemetrySnapshot,
) {
    let inner = draw_box(
        painter,
        rect,
        theme,
        tr(lang, "RENDIMIENTO", "PERFORMANCE"),
        None,
    );
    let metrics: Vec<&str> = cfg.metrics.iter().map(String::as_str).take(4).collect();
    if metrics.is_empty() {
        return;
    }
    let col_w = inner.width() / metrics.len() as f32;
    for (index, metric) in metrics.iter().enumerate() {
        let (label, value, fraction) = match *metric {
            "cpu" => (
                "CPU",
                format!("{:.0}%", snapshot.cpu_percent.clamp(0.0, 100.0)),
                Some(snapshot.cpu_percent / 100.0),
            ),
            "ram" => (
                "RAM",
                format!("{:.0}%", snapshot.ram_percent.clamp(0.0, 100.0)),
                Some(snapshot.ram_percent / 100.0),
            ),
            "gpu" => (
                "GPU",
                snapshot
                    .gpu_percent
                    .map(|v| format!("{v:.0}%"))
                    .unwrap_or_else(|| "—".to_owned()),
                snapshot.gpu_percent.map(|v| v / 100.0),
            ),
            "vram" => (
                "VRAM",
                snapshot
                    .vram_used_gb
                    .map(|gb| format!("{gb:.1} GB"))
                    .unwrap_or_else(|| "—".to_owned()),
                snapshot.vram_used_gb.map(|gb| (gb / 16.0).clamp(0.0, 1.0)),
            ),
            _ => continue,
        };
        let x = inner.left() + col_w * index as f32;
        let label_font = display_font((theme.label_size + 0.3).max(8.3));
        painter.text(
            pos2(x, inner.top() + 8.0),
            Align2::LEFT_CENTER,
            label,
            label_font,
            Theme::fade(theme.muted, 0.95),
        );
        painter.text(
            pos2(x, inner.top() + 30.0),
            Align2::LEFT_CENTER,
            value,
            display_font(17.0),
            if fraction.is_some() {
                theme.text
            } else {
                Theme::fade(theme.muted, 0.8)
            },
        );
        let bar = Rect::from_min_size(
            pos2(x, inner.top() + 45.0),
            vec2((col_w - 14.0).max(10.0), 4.0),
        );
        draw_bar(
            painter,
            bar,
            fraction.unwrap_or(0.0).clamp(0.0, 1.0),
            if fraction.is_some() {
                theme.accent
            } else {
                Theme::fade(theme.muted, 0.35)
            },
            Theme::with_alpha(theme.text, 0.12),
        );
    }
}

fn box_audio(
    ui: &mut Ui,
    painter: &eframe::egui::Painter,
    rect: Rect,
    theme: &Theme,
    snapshot: &AudioSnapshot,
    actions: &mut DashboardActions,
) {
    let inner = draw_box(
        painter,
        rect,
        theme,
        "AUDIO",
        Some(if snapshot.default_output_name.is_empty() {
            "Core Audio"
        } else {
            snapshot.default_output_name.as_str()
        }),
    );
    let available = snapshot.available;

    // Botón de mute (altavoz) a la izquierda.
    let mute_rect = Rect::from_min_size(inner.min, vec2(30.0, 34.0));
    let response = ui.interact(mute_rect, Id::unique("drawer-mute"), Sense::click());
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
            if snapshot.muted {
                theme.muted
            } else {
                theme.text
            },
            theme.accent,
        )
    } else {
        (
            Theme::fade(theme.muted, 0.55),
            Theme::fade(theme.accent, 0.45),
        )
    };
    icons::speaker(
        painter,
        mute_rect.center(),
        21.0,
        snapshot.volume,
        snapshot.muted,
        icon_color,
        accent,
    );
    if response.clicked() && available {
        actions.toggle_mute = true;
    }

    let text_left = inner.left() + 38.0;
    let percent = if available {
        format!("{:.0}%", (snapshot.volume * 100.0).round())
    } else {
        "--%".to_owned()
    };
    painter.text(
        pos2(text_left, inner.top() + 12.0),
        Align2::LEFT_CENTER,
        percent,
        display_font(18.0),
        if snapshot.muted {
            theme.muted
        } else {
            theme.text
        },
    );
    if available && snapshot.muted {
        let chip = Rect::from_min_size(pos2(text_left + 58.0, inner.top() + 4.0), vec2(38.0, 16.0));
        painter.rect_filled(chip, CornerRadius::same(6), Theme::fade(theme.accent, 0.16));
        painter.text(
            chip.center(),
            Align2::CENTER_CENTER,
            "MUTE",
            display_font((theme.label_size).max(8.5)),
            theme.accent,
        );
    }

    let slider_rect = Rect::from_min_size(
        pos2(text_left, inner.top() + 28.0),
        vec2((inner.right() - text_left).max(60.0), 20.0),
    );
    if available
        && let Some(volume) =
            widgets::slider_row(ui, "drawer-master", slider_rect, snapshot.volume, theme)
    {
        actions.set_master = Some(volume);
    }
}

fn box_clock(
    painter: &eframe::egui::Painter,
    rect: Rect,
    theme: &Theme,
    lang: Lang,
    cfg: &Config,
    now: &DateTime<Local>,
) {
    let inner = draw_box(painter, rect, theme, tr(lang, "RELOJ", "CLOCK"), None);
    let time = now.format(&cfg.clock.format).to_string();
    let time_y = if cfg.clock.show_date { 20.0 } else { 30.0 };
    painter.text(
        pos2(inner.left(), inner.top() + time_y),
        Align2::LEFT_CENTER,
        time,
        display_font((theme.clock_size * 1.12).clamp(22.0, 34.0)),
        theme.text,
    );
    let small = body_font((theme.label_size + 1.5).max(9.5));
    if cfg.clock.show_week {
        painter.text(
            pos2(inner.left(), inner.top() + 48.0),
            Align2::LEFT_CENTER,
            format!("{} {}", tr(lang, "Semana", "Week"), now.iso_week().week()),
            small.clone(),
            Theme::fade(theme.muted, 0.9),
        );
    }
    if !cfg.clock.show_date {
        return;
    }
    let date = now.format(&cfg.clock.date_format).to_string();
    let day_index = now.weekday().num_days_from_monday() as usize;
    let month_index = now.month0() as usize;
    let weekday = match lang {
        Lang::Es => WEEKDAYS_LONG_ES[day_index],
        Lang::En => WEEKDAYS_LONG_EN[day_index],
    };
    painter.text(
        pos2(inner.right(), inner.top() + 15.0),
        Align2::RIGHT_CENTER,
        weekday,
        display_font(14.0),
        theme.text,
    );
    let long_date = match lang {
        Lang::Es => format!(
            "{} de {} de {}",
            now.day(),
            MONTHS_ES[month_index],
            now.year()
        ),
        Lang::En => format!("{} {}, {}", MONTHS_EN[month_index], now.day(), now.year()),
    };
    painter.text(
        pos2(inner.right(), inner.top() + 34.0),
        Align2::RIGHT_CENTER,
        truncate_text(painter, &long_date, small.clone(), inner.width() * 0.55),
        small.clone(),
        Theme::fade(theme.muted, 0.92),
    );
    let date_short = truncate_text(painter, &date, small.clone(), inner.width() * 0.38);
    painter.text(
        pos2(inner.right(), inner.top() + 51.0),
        Align2::RIGHT_CENTER,
        date_short,
        small,
        Theme::fade(theme.muted, 0.80),
    );
}

fn box_media(
    ui: &mut Ui,
    painter: &eframe::egui::Painter,
    rect: Rect,
    theme: &Theme,
    lang: Lang,
    snapshot: &MediaSnapshot,
    actions: &mut DashboardActions,
) {
    let source = if snapshot.source_app.is_empty() {
        if snapshot.playing {
            tr(lang, "Reproduciendo", "Playing")
        } else {
            tr(lang, "En pausa", "Paused")
        }
    } else {
        snapshot.source_app.as_str()
    };
    let inner = draw_box(
        painter,
        rect,
        theme,
        tr(lang, "MULTIMEDIA", "MEDIA"),
        Some(source),
    );
    let text_w = (inner.width() - 108.0).max(60.0);
    painter.text(
        pos2(inner.left(), inner.top() + 14.0),
        Align2::LEFT_CENTER,
        truncate_text(painter, &snapshot.title, display_font(13.5), text_w),
        display_font(13.5),
        theme.text,
    );
    let artist = if snapshot.artist.is_empty() {
        tr(lang, "Artista desconocido", "Unknown artist")
    } else {
        snapshot.artist.as_str()
    };
    let small = body_font((theme.label_size + 1.5).max(9.5));
    painter.text(
        pos2(inner.left(), inner.top() + 34.0),
        Align2::LEFT_CENTER,
        truncate_text(painter, artist, small.clone(), text_w),
        small.clone(),
        Theme::fade(theme.muted, 0.92),
    );
    if !snapshot.album.is_empty() {
        painter.text(
            pos2(inner.left(), inner.top() + 51.0),
            Align2::LEFT_CENTER,
            truncate_text(painter, &snapshot.album, small.clone(), text_w),
            small,
            Theme::fade(theme.muted, 0.75),
        );
    }

    let center_y = inner.top() + 34.0;
    let prev_center = pos2(inner.right() - 82.0, center_y);
    let play_center = pos2(inner.right() - 48.0, center_y);
    let next_center = pos2(inner.right() - 14.0, center_y);

    if drawer_circle_button(
        ui,
        "drawer-media-prev",
        prev_center,
        14.0,
        theme,
        false,
        snapshot.can_previous,
    ) {
        actions.media_previous = true;
    }
    icons::skip(
        ui.painter(),
        prev_center,
        12.0,
        false,
        if snapshot.can_previous {
            theme.text
        } else {
            Theme::fade(theme.muted, 0.45)
        },
    );
    if drawer_circle_button(
        ui,
        "drawer-media-play",
        play_center,
        17.0,
        theme,
        true,
        snapshot.can_play_pause,
    ) {
        actions.media_play_pause = true;
    }
    icons::play_pause(
        ui.painter(),
        play_center,
        13.0,
        snapshot.playing,
        if snapshot.can_play_pause {
            theme.background
        } else {
            Theme::fade(theme.background, 0.6)
        },
    );
    if drawer_circle_button(
        ui,
        "drawer-media-next",
        next_center,
        14.0,
        theme,
        false,
        snapshot.can_next,
    ) {
        actions.media_next = true;
    }
    icons::skip(
        ui.painter(),
        next_center,
        12.0,
        true,
        if snapshot.can_next {
            theme.text
        } else {
            Theme::fade(theme.muted, 0.45)
        },
    );
}

fn drawer_circle_button(
    ui: &mut Ui,
    id_source: &'static str,
    center: eframe::egui::Pos2,
    radius: f32,
    theme: &Theme,
    primary: bool,
    enabled: bool,
) -> bool {
    let rect = Rect::from_center_size(center, vec2(radius * 2.0, radius * 2.0));
    let response = ui.interact(
        rect,
        Id::unique(("tr-drawer-media", id_source)),
        Sense::click(),
    );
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

#[allow(clippy::too_many_arguments)]
fn box_profiles(
    ui: &mut Ui,
    painter: &eframe::egui::Painter,
    rect: Rect,
    theme: &Theme,
    lang: Lang,
    profiles: &[ProfileConfig],
    active: Option<usize>,
    actions: &mut DashboardActions,
) {
    let inner = draw_box(painter, rect, theme, tr(lang, "PERFILES", "PROFILES"), None);
    if profiles.is_empty() {
        let small = body_font((theme.label_size + 1.5).max(9.5));
        let hint = tr(
            lang,
            "Añade [[profiles]] en config.toml · doble clic para más info",
            "Add [[profiles]] in config.toml · double-click for info",
        );
        painter.text(
            pos2(inner.left(), inner.top() + 12.0),
            Align2::LEFT_CENTER,
            truncate_text(painter, hint, small.clone(), inner.width()),
            small,
            Theme::fade(theme.muted, 0.9),
        );
        return;
    }
    let max_rows = ((inner.height() + 5.0) / 30.0).floor().max(0.0) as usize;
    let mut y = inner.top();
    for (index, profile) in profiles.iter().enumerate().take(max_rows.min(3)) {
        let row = Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), 26.0));
        let kind = if active == Some(index) {
            BtnKind::ChipActive
        } else {
            BtnKind::Chip
        };
        let mut summary = profile.name.clone();
        let mut extras = Vec::new();
        if profile.refresh_hz != 0 {
            extras.push(format!("{} Hz", profile.refresh_hz));
        }
        if let Some(volume) = profile.volume {
            extras.push(format!("{:.0}%", volume * 100.0));
        }
        if !extras.is_empty() {
            summary.push_str("  ·  ");
            summary.push_str(&extras.join(" / "));
        }
        if widgets::button(ui, ("drawer-profile", index), row, &summary, theme, kind).clicked() {
            actions.apply_profile = Some(index);
        }
        y += 30.0;
    }
}
