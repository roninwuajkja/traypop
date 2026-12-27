//! Módulo de reloj y fecha, con formato configurable y número de semana ISO opcional.

use std::fmt::Write as _;

use chrono::{DateTime, Datelike as _, Local};
use eframe::egui::{Align2, CornerRadius, Id, Rect, Response, Sense, Ui, pos2, vec2};

use crate::config::ClockConfig;
use crate::i18n::{Lang, tr};
use crate::ui::theme::{Theme, body_font, display_font};

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    rect: Rect,
    panel_radius: f32,
    theme: &Theme,
    lang: Lang,
    cfg: &ClockConfig,
    now: &DateTime<Local>,
) -> Response {
    let response = ui.interact(rect, Id::unique("traypop-clock"), Sense::click());
    let hovered = ui.input(|i| i.pointer.hover_pos().is_some_and(|p| rect.contains(p)));
    let painter = ui.painter();

    if hovered {
        painter.rect_filled(
            rect,
            theme.module_radius_for(panel_radius),
            theme.surface_hover,
        );
    }

    let right = rect.right() - 16.0;
    let center_y = rect.center().y;

    let time_text = format_chrono(now, &cfg.format, "%H:%M");
    // Con fecha debajo, el bloque superior se desplaza ligeramente hacia arriba
    // para que el conjunto quede ópticamente centrado en la píldora.
    let time_y = if cfg.show_date {
        center_y - 8.0
    } else {
        center_y
    };

    painter.text(
        pos2(right, time_y),
        Align2::RIGHT_CENTER,
        &time_text,
        display_font(theme.clock_size),
        theme.text,
    );

    if cfg.show_date {
        let date_y = center_y + 15.0;
        let date_text = format_chrono(now, &cfg.date_format, "%d/%m/%Y");
        let date_rect = painter.text(
            pos2(right, date_y),
            Align2::RIGHT_CENTER,
            &date_text,
            body_font(theme.date_size),
            theme.muted,
        );

        if cfg.show_week {
            let label = format!("{}{:02}", tr(lang, "S", "W"), now.iso_week().week());
            let galley =
                painter.layout_no_wrap(label, display_font(theme.label_size), theme.accent);
            let chip_w = galley.size().x + 10.0;
            let chip_h = 15.0;
            let chip_right = date_rect.left() - 6.0;
            let chip_left = chip_right - chip_w;
            if chip_left > rect.left() + 4.0 {
                let chip = Rect::from_min_size(
                    pos2(chip_left, date_y - chip_h * 0.5),
                    vec2(chip_w, chip_h),
                );
                painter.rect_filled(chip, CornerRadius::same(5), Theme::fade(theme.accent, 0.15));
                painter.galley(
                    pos2(
                        chip.center().x - galley.size().x * 0.5,
                        chip.center().y - galley.size().y * 0.5,
                    ),
                    galley,
                    theme.accent,
                );
            }
        }
    }

    response
}

fn format_chrono(now: &DateTime<Local>, format: &str, fallback: &str) -> String {
    let mut out = String::with_capacity(32);
    if write!(&mut out, "{}", now.format(format)).is_ok() && !out.is_empty() {
        out
    } else {
        now.format(fallback).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone as _;

    #[test]
    fn formats_time_date_and_week() {
        let now = Local
            .with_ymd_and_hms(2026, 12, 26, 9, 5, 7)
            .single()
            .unwrap();
        assert_eq!(format_chrono(&now, "%H:%M", "%H:%M"), "09:05");
        assert_eq!(format_chrono(&now, "%H:%M:%S", "%H:%M"), "09:05:07");
        assert_eq!(format_chrono(&now, "%d/%m/%Y", "%d/%m/%Y"), "26/12/2026");
        assert_eq!(now.iso_week().week(), 52);
    }
}
