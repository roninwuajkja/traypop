//! Helpers visuales compartidos por módulos y paneles (sin estado global).

use eframe::egui::{
    Align2, Color32, CornerRadius, FontId, Id, Painter, Rect, Response, Sense, Stroke, StrokeKind,
    Ui, pos2, vec2,
};

use crate::ui::theme::{Theme, display_font};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BtnKind {
    Primary,
    Ghost,
    Danger,
    Chip,
    ChipActive,
}

/// Botón dibujado a mano con el tema de la app.
pub fn button(
    ui: &mut Ui,
    id_source: impl std::hash::Hash + std::fmt::Debug,
    rect: Rect,
    label: &str,
    theme: &Theme,
    kind: BtnKind,
) -> Response {
    let response = ui.interact(rect, Id::unique(("tr-btn", id_source)), Sense::click());
    let hovered = response.hovered() || response.has_focus();
    let painter = ui.painter();
    let radius = CornerRadius::same((rect.height() * 0.5).min(10.0).round() as u8);

    let (fill, stroke, text_color) = match kind {
        BtnKind::Primary => (
            Theme::fade(theme.accent, if hovered { 0.30 } else { 0.20 }),
            Theme::fade(theme.accent, 0.55),
            theme.accent,
        ),
        BtnKind::Ghost => (
            if hovered {
                Theme::with_alpha(theme.text, 0.10)
            } else {
                Color32::TRANSPARENT
            },
            Theme::with_alpha(theme.text, if hovered { 0.18 } else { 0.08 }),
            if hovered { theme.text } else { theme.muted },
        ),
        BtnKind::Danger => (
            if hovered {
                Color32::from_rgba_unmultiplied(255, 99, 99, 46)
            } else {
                Color32::from_rgba_unmultiplied(255, 99, 99, 18)
            },
            Color32::from_rgba_unmultiplied(255, 120, 120, if hovered { 150 } else { 70 }),
            Color32::from_rgb(255, 122, 122),
        ),
        BtnKind::Chip => (
            if hovered {
                Theme::with_alpha(theme.text, 0.11)
            } else {
                Theme::with_alpha(theme.text, 0.05)
            },
            Theme::with_alpha(theme.text, if hovered { 0.22 } else { 0.10 }),
            if hovered { theme.text } else { theme.muted },
        ),
        BtnKind::ChipActive => (
            Theme::fade(theme.accent, if hovered { 0.42 } else { 0.25 }),
            Theme::fade(theme.accent, 0.60),
            theme.accent,
        ),
    };

    if fill != Color32::TRANSPARENT {
        painter.rect_filled(rect, radius, fill);
    }
    if response.has_focus() {
        painter.rect_stroke(
            rect.expand(1.5),
            radius,
            Stroke::new(1.5, theme.accent),
            StrokeKind::Outside,
        );
    }
    if stroke != Color32::TRANSPARENT {
        painter.rect_stroke(
            rect.shrink(0.5),
            radius,
            Stroke::new(1.0, stroke),
            StrokeKind::Inside,
        );
    }
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        display_font(11.5_f32.min(rect.height() * 0.48).max(9.0)),
        text_color,
    );
    response
}

/// Ancho que ocuparía `text` con `font` (sin recortar).
pub fn text_width(painter: &Painter, text: &str, font: FontId) -> f32 {
    painter
        .layout_no_wrap(text.to_owned(), font, Color32::WHITE)
        .size()
        .x
}

/// Recorta `text` con puntos suspensivos para que quepa en `max_width`.
pub fn truncate_text(painter: &Painter, text: &str, font: FontId, max_width: f32) -> String {
    if max_width <= 0.0 {
        return String::new();
    }
    if text_width(painter, text, font.clone()) <= max_width {
        return text.to_owned();
    }
    if text_width(painter, "…", font.clone()) > max_width {
        return String::new();
    }
    // Measure logarithmically many prefixes, always at UTF-8 boundaries.
    let mut low = 0;
    let mut high = text.len();
    let mut candidate = String::with_capacity(high + 3);
    while high > low + 1 {
        let mid = text.ceil_char_boundary(low + (high - low) / 2);
        let mid = if mid == high {
            text.floor_char_boundary(high - 1)
        } else {
            mid
        };
        if mid == low {
            break;
        }
        candidate.clear();
        candidate.push_str(&text[..mid]);
        candidate.push('…');
        if text_width(painter, &candidate, font.clone()) <= max_width {
            low = mid;
        } else {
            high = mid;
        }
    }
    candidate.clear();
    candidate.push_str(&text[..low]);
    candidate.push('…');
    candidate
}
/// Barra de progreso redondeada no interactiva.
pub fn draw_bar(painter: &Painter, rect: Rect, fraction: f32, fill: Color32, track: Color32) {
    let radius = CornerRadius::same((rect.height() * 0.5).round().clamp(0.0, 255.0) as u8);
    painter.rect_filled(rect, radius, track);
    let fraction = fraction.clamp(0.0, 1.0);
    if fraction <= 0.001 {
        return;
    }
    let width = (rect.width() * fraction).max(rect.height());
    let fill_rect = Rect::from_min_size(rect.min, vec2(width.min(rect.width()), rect.height()));
    painter.rect_filled(
        fill_rect,
        CornerRadius::same((rect.height() * 0.5).round().clamp(0.0, 255.0) as u8),
        fill,
    );
}

/// Deslizador horizontal con etiqueta y porcentaje; devuelve `Some(valor)` si el usuario lo movió.
pub fn slider_row(
    ui: &mut Ui,
    id_source: impl std::hash::Hash + std::fmt::Debug,
    rect: Rect,
    value: f32,
    theme: &Theme,
) -> Option<f32> {
    let response = ui.interact(
        rect,
        Id::unique(("tr-slider", id_source)),
        Sense::click_and_drag(),
    );
    let hovered =
        ui.input(|i| i.pointer.hover_pos().is_some_and(|p| rect.contains(p))) || response.dragged();
    let painter = ui.painter();
    let track_h = if hovered { 6.0 } else { 5.0 };
    let track = Rect::from_min_size(
        pos2(rect.left(), rect.center().y - track_h * 0.5),
        vec2(rect.width(), track_h),
    );
    let value = value.clamp(0.0, 1.0);
    let fill_color = if hovered {
        theme.accent
    } else {
        Theme::fade(theme.accent, 0.85)
    };
    draw_bar(
        painter,
        track,
        value,
        fill_color,
        Theme::with_alpha(theme.text, 0.14),
    );
    // Pulgar
    let thumb = pos2(rect.left() + rect.width() * value, rect.center().y);
    painter.circle_filled(thumb, if hovered { 6.5 } else { 5.5 }, theme.text);
    painter.circle_stroke(
        thumb,
        if hovered { 6.5 } else { 5.5 },
        Stroke::new(1.5, theme.accent),
    );

    if response.is_pointer_button_down_on()
        && let Some(pointer) = response.interact_pointer_pos()
    {
        let fraction = ((pointer.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
        return Some(fraction);
    }
    None
}

pub fn format_speed(bytes_per_second: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    let value = bytes_per_second as f64;
    if value < KIB {
        format!("{bytes_per_second} B/s")
    } else if value < MIB {
        let k = value / KIB;
        if k < 10.0 {
            format!("{k:.1} KB/s")
        } else {
            format!("{k:.0} KB/s")
        }
    } else if value < GIB {
        let m = value / MIB;
        if m < 10.0 {
            format!("{m:.1} MB/s")
        } else {
            format!("{m:.0} MB/s")
        }
    } else {
        format!("{:.1} GB/s", value / GIB)
    }
}

pub fn format_speed_short(bytes_per_second: u64) -> String {
    let full = format_speed(bytes_per_second);
    full.trim_end_matches("/s").to_owned()
}
