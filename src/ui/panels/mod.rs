//! Paneles desplegables dentro de la misma ventana (crecen hacia arriba).

pub mod calendar;
pub mod media;
pub mod mixer;
pub mod network;
pub mod telemetry;

use eframe::egui::{Align2, Painter, Rect, Stroke, Ui, pos2, vec2};

use crate::ui::icons;
use crate::ui::theme::{Theme, body_font, display_font};
use crate::ui::widgets::{self, BtnKind, truncate_text};

pub const PANEL_PADDING_X: f32 = 14.0;
pub const PANEL_PADDING_TOP: f32 = 12.0;
pub const PANEL_HEADER_H: f32 = 44.0;

/// Dibuja la cabecera común (título, subtítulo, botón cerrar y separador inferior).
/// Devuelve `(close_clicked, content_rect)`.
pub fn shell(
    ui: &mut Ui,
    panel_rect: Rect,
    theme: &Theme,
    title: &str,
    subtitle: &str,
) -> (bool, Rect) {
    let painter: &Painter = ui.painter();
    let left = panel_rect.left() + PANEL_PADDING_X;
    let right = panel_rect.right() - PANEL_PADDING_X;
    let top = panel_rect.top() + PANEL_PADDING_TOP;

    painter.text(
        pos2(left, top + 11.0),
        Align2::LEFT_CENTER,
        title,
        display_font(16.0),
        theme.text,
    );
    if !subtitle.is_empty() {
        let sub_font = body_font(10.5);
        let max_w = (right - left - 40.0).max(20.0);
        painter.text(
            pos2(left, top + 29.0),
            Align2::LEFT_CENTER,
            truncate_text(painter, subtitle, sub_font.clone(), max_w),
            sub_font,
            Theme::fade(theme.muted, 0.95),
        );
    }

    let close_rect = Rect::from_center_size(pos2(right - 13.0, top + 13.0), vec2(26.0, 26.0));
    let response = widgets::button(ui, "panel-close", close_rect, "", theme, BtnKind::Ghost);
    let hovered = ui.input(|i| {
        i.pointer
            .hover_pos()
            .is_some_and(|p| close_rect.contains(p))
    });
    icons::close(
        ui.painter(),
        close_rect.center(),
        10.5,
        if hovered { theme.text } else { theme.muted },
    );

    // Separador entre panel y barra principal.
    ui.painter().line_segment(
        [
            pos2(panel_rect.left() + 12.0, panel_rect.bottom() - 0.5),
            pos2(panel_rect.right() - 12.0, panel_rect.bottom() - 0.5),
        ],
        Stroke::new(1.0, Theme::with_alpha(theme.text, 0.08)),
    );

    let content = Rect::from_min_max(
        pos2(left, top + PANEL_HEADER_H),
        pos2(right, panel_rect.bottom() - 10.0),
    );
    (response.clicked(), content)
}

/// Etiqueta de sección en mayúsculas pequeñas.
pub fn section_label(painter: &Painter, pos: eframe::egui::Pos2, theme: &Theme, text: &str) {
    painter.text(
        pos,
        Align2::LEFT_CENTER,
        text,
        display_font((theme.label_size + 0.5).max(8.5)),
        Theme::fade(theme.muted, 0.95),
    );
}
