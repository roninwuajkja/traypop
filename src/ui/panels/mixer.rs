//! Panel mezclador: dispositivos de salida/entrada + volumen por aplicación.

use eframe::egui::{Align2, CornerRadius, Id, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::i18n::{Lang, tr};
use crate::state::{AudioDevice, AudioSnapshot};
use crate::ui::icons;
use crate::ui::panels::{self, section_label};
use crate::ui::theme::{Theme, body_font, display_font};
use crate::ui::widgets::{self, BtnKind, truncate_text};

#[derive(Debug, Default)]
pub struct MixerActions {
    pub set_output: Option<String>,
    pub set_input: Option<String>,
    pub session_volume: Vec<(String, f32)>,
    pub toggle_session_mute: Vec<String>,
}

pub fn show(
    ui: &mut Ui,
    panel_rect: Rect,
    theme: &Theme,
    lang: Lang,
    snapshot: &AudioSnapshot,
) -> (bool, MixerActions) {
    let mut actions = MixerActions::default();
    let subtitle = if snapshot.default_output_name.is_empty() {
        "Core Audio".to_owned()
    } else {
        format!(
            "{}: {}",
            tr(lang, "Salida predeterminada", "Default output"),
            snapshot.default_output_name
        )
    };
    let (close, content) = panels::shell(ui, panel_rect, theme, "Audio", &subtitle);
    let painter = ui.painter().clone();
    let left = content.left();
    let right = content.right();

    if let Some(notice) = snapshot.notice.as_deref() {
        let font = body_font((theme.label_size + 1.5).max(9.5));
        painter.text(
            pos2(left, content.bottom() - 7.0),
            Align2::LEFT_CENTER,
            truncate_text(&painter, notice, font.clone(), content.width()),
            font,
            theme.accent,
        );
    }
    let sessions_bottom = content.bottom() - 16.0;

    if !snapshot.available && snapshot.outputs.is_empty() {
        let font = body_font(12.0);
        painter.text(
            content.center(),
            Align2::CENTER_CENTER,
            tr(lang, "Core Audio no disponible", "Core Audio unavailable"),
            font,
            theme.muted,
        );
        return (close, actions);
    }

    let mut y = content.top();

    // --- Salida -------------------------------------------------------------
    section_label(
        &painter,
        pos2(left, y + 7.0),
        theme,
        tr(lang, "SALIDA", "OUTPUT"),
    );
    let default_out = snapshot.default_output_name.as_str();
    if !default_out.is_empty() {
        let sub = body_font((theme.label_size + 1.5).max(9.5));
        let shown = truncate_text(&painter, default_out, sub.clone(), (right - left) * 0.62);
        painter.text(
            pos2(right, y + 7.0),
            Align2::RIGHT_CENTER,
            shown,
            sub,
            theme.muted,
        );
    }
    y += 18.0;
    if let Some(id) = device_chips(
        ui,
        &painter,
        theme,
        lang,
        content,
        &mut y,
        &snapshot.outputs,
        "out",
    ) {
        actions.set_output = Some(id);
    }

    // --- Entrada ------------------------------------------------------------
    y += 4.0;
    section_label(
        &painter,
        pos2(left, y + 7.0),
        theme,
        tr(lang, "ENTRADA", "INPUT"),
    );
    if !snapshot.default_input_name.is_empty() {
        let sub = body_font((theme.label_size + 1.5).max(9.5));
        let shown = truncate_text(
            &painter,
            &snapshot.default_input_name,
            sub.clone(),
            (right - left) * 0.62,
        );
        painter.text(
            pos2(right, y + 7.0),
            Align2::RIGHT_CENTER,
            shown,
            sub,
            theme.muted,
        );
    }
    y += 18.0;
    if let Some(id) = device_chips(
        ui,
        &painter,
        theme,
        lang,
        content,
        &mut y,
        &snapshot.inputs,
        "in",
    ) {
        actions.set_input = Some(id);
    }

    // --- Mezclador ----------------------------------------------------------
    y += 10.0;
    section_label(
        &painter,
        pos2(left, y + 7.0),
        theme,
        tr(lang, "MEZCLADOR POR APLICACIÓN", "PER-APP MIXER"),
    );
    y += 22.0;

    if snapshot.sessions.is_empty() {
        let font = body_font(11.5);
        let area_mid = (y + sessions_bottom) * 0.5;
        painter.text(
            pos2(content.center().x, area_mid),
            Align2::CENTER_CENTER,
            tr(
                lang,
                "Sin aplicaciones reproduciendo audio",
                "No apps playing audio",
            ),
            font,
            Theme::fade(theme.muted, 0.85),
        );
    } else {
        let row_h = 44.0;
        let row_gap = 6.0;
        let name_font = display_font(12.5);
        let sub_font = body_font((theme.label_size + 1.5).max(9.0));
        for (index, session) in snapshot.sessions.iter().enumerate() {
            if y + row_h > sessions_bottom {
                break;
            }
            let row = Rect::from_min_size(pos2(left, y), vec2(content.width(), row_h));
            painter.rect_filled(
                row,
                CornerRadius::same(9),
                Theme::with_alpha(theme.text, 0.04),
            );
            painter.rect_stroke(
                row.shrink(0.5),
                CornerRadius::same(9),
                Stroke::new(1.0, Theme::with_alpha(theme.text, 0.06)),
                StrokeKind::Inside,
            );

            let max_name = (row.width() * 0.40).max(40.0);
            let name = truncate_text(&painter, &session.name, name_font.clone(), max_name);
            painter.text(
                pos2(row.left() + 12.0, row.center().y - 8.0),
                Align2::LEFT_CENTER,
                name,
                name_font.clone(),
                theme.text,
            );
            let sub = if session.process_name.is_empty() {
                tr(lang, "Aplicación", "App")
            } else {
                session.process_name.as_str()
            };
            painter.text(
                pos2(row.left() + 12.0, row.center().y + 8.5),
                Align2::LEFT_CENTER,
                truncate_text(&painter, sub, sub_font.clone(), max_name),
                sub_font.clone(),
                Theme::fade(theme.muted, 0.9),
            );

            let slider_left = row.left() + row.width() * 0.42;
            let slider_right = row.right() - 84.0;
            let slider_rect = Rect::from_min_size(
                pos2(slider_left, row.center().y - 8.0),
                vec2((slider_right - slider_left).max(36.0), 16.0),
            );
            if let Some(volume) = widgets::slider_row(
                ui,
                ("mixer", index, session.id.as_str()),
                slider_rect,
                session.volume,
                theme,
            ) {
                actions.session_volume.push((session.id.clone(), volume));
            }
            let percent_font = display_font(9.5);
            painter.text(
                pos2(row.right() - 48.0, row.center().y),
                Align2::RIGHT_CENTER,
                format!("{:.0}%", (session.volume * 100.0).round()),
                percent_font,
                Theme::fade(theme.muted, 0.95),
            );

            let mute_rect =
                Rect::from_center_size(pos2(row.right() - 18.0, row.center().y), vec2(28.0, 26.0));
            if mute_button(
                ui,
                ("mixer-mute", index, session.id.as_str()),
                mute_rect,
                theme,
                session.muted,
            ) {
                actions.toggle_session_mute.push(session.id.clone());
            }
            y += row_h + row_gap;
        }
    }

    (close, actions)
}

#[allow(clippy::too_many_arguments)]
fn device_chips(
    ui: &mut Ui,
    painter: &eframe::egui::Painter,
    theme: &Theme,
    lang: Lang,
    content: Rect,
    y: &mut f32,
    devices: &[AudioDevice],
    id_prefix: &'static str,
) -> Option<String> {
    if devices.is_empty() {
        painter.text(
            pos2(content.left() + 2.0, *y + 12.0),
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
    let max_label = (content.width() * 0.44).clamp(80.0, 250.0);
    let mut x = content.left();
    let mut row = 0usize;
    let mut chosen = None;

    for (index, device) in devices.iter().enumerate() {
        let label = truncate_text(painter, &device.name, font.clone(), max_label);
        let width = widgets::text_width(painter, &label, font.clone()) + 20.0;
        if x + width > content.right() && x > content.left() {
            row += 1;
            if row >= 2 {
                break;
            }
            x = content.left();
            *y += chip_h + gap;
        }
        let rect = Rect::from_min_size(pos2(x, *y), vec2(width, chip_h));
        let kind = if device.is_default {
            BtnKind::ChipActive
        } else {
            BtnKind::Chip
        };
        let response = widgets::button(ui, (id_prefix, index), rect, &label, theme, kind);
        if response.clicked() {
            chosen = Some(device.id.clone());
        }
        x += width + gap;
    }
    *y += chip_h;
    chosen
}

fn mute_button(
    ui: &mut Ui,
    id_source: impl std::hash::Hash + std::fmt::Debug,
    rect: Rect,
    theme: &Theme,
    muted: bool,
) -> bool {
    let response = ui.interact(rect, Id::unique(("tr-mute", id_source)), Sense::click());
    let hovered = ui.input(|i| i.pointer.hover_pos().is_some_and(|p| rect.contains(p)));
    let painter = ui.painter();
    if hovered || muted {
        let fill = if muted {
            Theme::fade(theme.accent, 0.16)
        } else {
            Theme::with_alpha(theme.text, 0.08)
        };
        painter.rect_filled(rect, CornerRadius::same(7), fill);
    }
    let color = if muted {
        theme.muted
    } else if hovered {
        theme.text
    } else {
        Theme::fade(theme.muted, 0.95)
    };
    icons::speaker(
        painter,
        rect.center(),
        15.0,
        if muted { 0.0 } else { 0.8 },
        muted,
        color,
        theme.accent,
    );
    response.clicked()
}
