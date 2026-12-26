//! Módulo compacto de telemetría: columnas CPU / RAM / GPU / VRAM configurables.

use eframe::egui::{Align2, Id, Rect, Sense, Stroke, Ui, pos2};

use crate::config::TelemetryConfig;
use crate::state::TelemetrySnapshot;
use crate::ui::theme::{Theme, display_font};
use crate::ui::widgets::truncate_text;

pub fn show(
    ui: &mut Ui,
    rect: Rect,
    panel_radius: f32,
    theme: &Theme,
    cfg: &TelemetryConfig,
    snapshot: &TelemetrySnapshot,
) -> bool {
    let response = ui.interact(rect, Id::unique("traypop-telemetry"), Sense::click());
    let hovered = ui.input(|i| i.pointer.hover_pos().is_some_and(|p| rect.contains(p)));
    let painter = ui.painter();
    if hovered {
        painter.rect_filled(
            rect,
            theme.module_radius_for(panel_radius),
            theme.surface_hover,
        );
    }

    let metrics: Vec<&str> = cfg.metrics.iter().map(String::as_str).take(4).collect();
    if metrics.is_empty() {
        return response.clicked();
    }
    let columns = metrics.len() as f32;
    let left = rect.left() + 4.0;
    let usable = (rect.width() - 8.0).max(20.0);
    let col_w = usable / columns;
    let value_size = (col_w * 0.43).clamp(10.5, 15.0);
    let label_size = (theme.label_size - 0.3).clamp(7.5, 10.0);
    let value_font = display_font(value_size);
    let label_font = display_font(label_size);
    let center_y = rect.center().y;

    for (index, metric) in metrics.iter().enumerate() {
        let (value, color, label) = match *metric {
            "cpu" => (
                format!("{:.0}%", snapshot.cpu_percent.clamp(0.0, 100.0)),
                theme.text,
                "CPU",
            ),
            "ram" => (
                format!("{:.0}%", snapshot.ram_percent.clamp(0.0, 100.0)),
                theme.text,
                "RAM",
            ),
            "gpu" => match snapshot.gpu_percent {
                Some(v) => (format!("{v:.0}%"), theme.text, "GPU"),
                None => ("—".to_owned(), Theme::fade(theme.muted, 0.8), "GPU"),
            },
            "vram" => match snapshot.vram_used_gb {
                Some(gb) => (
                    if gb < 9.95 {
                        format!("{gb:.1}G")
                    } else {
                        format!("{gb:.0}G")
                    },
                    theme.text,
                    "VRAM",
                ),
                None => ("—".to_owned(), Theme::fade(theme.muted, 0.8), "VRAM"),
            },
            _ => continue,
        };
        let cx = left + col_w * (index as f32 + 0.5);
        let max_w = col_w - 2.0;
        let shown = truncate_text(painter, &value, value_font.clone(), max_w);
        let value_color = if snapshot.available {
            color
        } else {
            Theme::fade(theme.muted, 0.8)
        };
        painter.text(
            pos2(cx, center_y - 7.5),
            Align2::CENTER_CENTER,
            shown,
            value_font.clone(),
            value_color,
        );
        painter.text(
            pos2(cx, center_y + 9.0),
            Align2::CENTER_CENTER,
            label,
            label_font.clone(),
            Theme::fade(theme.muted, 0.9),
        );
        if index > 0 {
            let x = left + col_w * index as f32;
            painter.line_segment(
                [pos2(x, center_y - 9.0), pos2(x, center_y + 9.0)],
                Stroke::new(1.0, Theme::with_alpha(theme.text, 0.07)),
            );
        }
    }

    response.clicked()
}
