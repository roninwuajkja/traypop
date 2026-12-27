//! Panel de rendimiento: CPU/RAM/GPU/VRAM y top de procesos con finalización.

use eframe::egui::{Align2, CornerRadius, Rect, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::i18n::{Lang, tr};
use crate::state::TelemetrySnapshot;
use crate::ui::icons;
use crate::ui::panels::{self, section_label};
use crate::ui::theme::{Theme, body_font, display_font};
use crate::ui::widgets::{self, BtnKind, draw_bar, truncate_text};

#[derive(Debug, Default)]
pub struct TelemetryActions {
    pub kill_pid: Option<u32>,
}

pub fn show(
    ui: &mut Ui,
    panel_rect: Rect,
    theme: &Theme,
    lang: Lang,
    snapshot: &TelemetrySnapshot,
) -> (bool, TelemetryActions) {
    let mut actions = TelemetryActions::default();
    let (close, content) = panels::shell(
        ui,
        panel_rect,
        theme,
        tr(lang, "Rendimiento", "Performance"),
        tr(
            lang,
            "CPU, memoria y GPU · procesos con más consumo",
            "CPU, memory and GPU · busiest processes",
        ),
    );
    let painter = ui.painter().clone();

    // --- Tarjetas de métricas ------------------------------------------------
    let card_gap = 8.0;
    let card_w = (content.width() - card_gap * 3.0) / 4.0;
    let card_h = 72.0;
    let unavailable = tr(lang, "no disponible", "unavailable");
    let cards: [(&str, String, String, Option<f32>); 4] = [
        (
            "CPU",
            format!("{:.0}%", snapshot.cpu_percent.clamp(0.0, 100.0)),
            tr(lang, "uso del sistema", "system usage").to_owned(),
            snapshot.available.then_some(snapshot.cpu_percent / 100.0),
        ),
        (
            "RAM",
            format!("{:.0}%", snapshot.ram_percent.clamp(0.0, 100.0)),
            format!(
                "{:.1} / {:.1} GB",
                snapshot.ram_used_gb, snapshot.ram_total_gb
            ),
            snapshot.available.then_some(snapshot.ram_percent / 100.0),
        ),
        (
            "GPU",
            snapshot
                .gpu_percent
                .map(|v| format!("{v:.0}%"))
                .unwrap_or_else(|| "—".to_owned()),
            if snapshot.gpu_percent.is_some() {
                tr(lang, "motor 3D / más activo", "busiest 3D engine").to_owned()
            } else {
                unavailable.to_owned()
            },
            snapshot.gpu_percent.map(|v| v / 100.0),
        ),
        (
            "VRAM",
            snapshot
                .vram_used_gb
                .map(|gb| format!("{gb:.1} GB"))
                .unwrap_or_else(|| "—".to_owned()),
            if snapshot.vram_used_gb.is_some() {
                tr(lang, "memoria dedicada usada", "dedicated memory used").to_owned()
            } else {
                unavailable.to_owned()
            },
            snapshot.vram_used_gb.map(|gb| (gb / 16.0).clamp(0.0, 1.0)),
        ),
    ];

    for (index, (label, value, sub, fraction)) in cards.iter().enumerate() {
        let x = content.left() + (card_w + card_gap) * index as f32;
        let card = Rect::from_min_size(pos2(x, content.top()), vec2(card_w, card_h));
        painter.rect_filled(
            card,
            CornerRadius::same(10),
            Theme::with_alpha(theme.text, 0.04),
        );
        painter.rect_stroke(
            card.shrink(0.5),
            CornerRadius::same(10),
            Stroke::new(1.0, Theme::with_alpha(theme.text, 0.06)),
            StrokeKind::Inside,
        );
        painter.text(
            pos2(card.left() + 10.0, card.top() + 12.0),
            Align2::LEFT_CENTER,
            *label,
            display_font((theme.label_size + 0.5).max(8.5)),
            Theme::fade(theme.muted, 0.95),
        );
        let value_color = if value == "—" {
            Theme::fade(theme.muted, 0.8)
        } else {
            theme.text
        };
        painter.text(
            pos2(card.left() + 10.0, card.top() + 32.0),
            Align2::LEFT_CENTER,
            value,
            display_font(18.5),
            value_color,
        );
        let sub_font = body_font((theme.label_size + 0.8).max(8.8));
        painter.text(
            pos2(card.left() + 10.0, card.top() + 51.0),
            Align2::LEFT_CENTER,
            truncate_text(&painter, sub, sub_font.clone(), card.width() - 20.0),
            sub_font,
            Theme::fade(theme.muted, 0.85),
        );
        let bar = Rect::from_min_size(
            pos2(card.left() + 10.0, card.bottom() - 9.0),
            vec2(card.width() - 20.0, 3.0),
        );
        draw_bar(
            &painter,
            bar,
            fraction.unwrap_or(0.0).clamp(0.0, 1.0),
            if fraction.is_some() {
                theme.accent
            } else {
                Theme::fade(theme.muted, 0.4)
            },
            Theme::with_alpha(theme.text, 0.12),
        );
    }

    // --- Top procesos --------------------------------------------------------
    let processes_top = content.top() + card_h + 14.0;
    section_label(
        &painter,
        pos2(content.left(), processes_top),
        theme,
        tr(lang, "PROCESOS CON MÁS CONSUMO", "BUSIEST PROCESSES"),
    );
    let table_top = processes_top + 14.0;
    let header_font = display_font((theme.label_size - 0.2).max(7.8));
    let row_width = content.width();
    let cpu_x = content.left() + row_width * 0.68;
    let ram_x = content.left() + row_width * 0.84;
    painter.text(
        pos2(content.left() + 10.0, table_top),
        Align2::LEFT_CENTER,
        tr(lang, "PROCESO", "PROCESS"),
        header_font.clone(),
        Theme::fade(theme.muted, 0.9),
    );
    painter.text(
        pos2(cpu_x, table_top),
        Align2::RIGHT_CENTER,
        "CPU",
        header_font.clone(),
        Theme::fade(theme.muted, 0.9),
    );
    painter.text(
        pos2(ram_x, table_top),
        Align2::RIGHT_CENTER,
        "RAM",
        header_font,
        Theme::fade(theme.muted, 0.9),
    );

    let notice_h = if snapshot.notice.is_some() { 18.0 } else { 0.0 };
    let rows_top = table_top + 10.0;
    let rows_bottom = content.bottom() - notice_h;
    let row_h = 35.0;
    let row_gap = 4.0;
    let mut y = rows_top;

    if snapshot.processes.is_empty() {
        painter.text(
            pos2(content.center().x, (rows_top + rows_bottom) * 0.5),
            Align2::CENTER_CENTER,
            tr(lang, "Sin datos de procesos", "No process data"),
            body_font(11.5),
            Theme::fade(theme.muted, 0.85),
        );
    } else {
        let name_font = display_font(12.0);
        let pid_font = body_font((theme.label_size + 0.5).max(8.5));
        let value_font = display_font(12.0);
        for (index, process) in snapshot.processes.iter().enumerate() {
            if y + row_h > rows_bottom {
                break;
            }
            let row = Rect::from_min_size(pos2(content.left(), y), vec2(row_width, row_h));
            painter.rect_filled(
                row,
                CornerRadius::same(8),
                Theme::with_alpha(theme.text, 0.035),
            );

            let max_name = row.width() * 0.46;
            let name = truncate_text(&painter, &process.name, name_font.clone(), max_name);
            painter.text(
                pos2(row.left() + 10.0, row.center().y - 7.0),
                Align2::LEFT_CENTER,
                name,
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
            let cpu_color = if process.cpu_percent >= 1.0 {
                theme.accent
            } else {
                Theme::fade(theme.muted, 0.95)
            };
            painter.text(
                pos2(cpu_x, row.center().y),
                Align2::RIGHT_CENTER,
                format!("{:.1}%", process.cpu_percent),
                value_font.clone(),
                cpu_color,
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
                Rect::from_center_size(pos2(row.right() - 20.0, row.center().y), vec2(28.0, 24.0));
            let response = widgets::button(
                ui,
                ("tele-kill", index, process.pid),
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
            y += row_h + row_gap;
        }
    }

    if let Some(notice) = snapshot.notice.as_deref() {
        let font = body_font((theme.label_size + 1.5).max(9.5));
        painter.text(
            pos2(content.left(), content.bottom() - 6.0),
            Align2::LEFT_CENTER,
            truncate_text(&painter, notice, font.clone(), content.width()),
            font,
            theme.accent,
        );
    }

    (close, actions)
}
