//! Módulo compacto de red: icono (Wi-Fi/Ethernet), señal y tráfico ↑/↓.

use eframe::egui::{Id, Rect, Sense, Ui, pos2};

use crate::i18n::{Lang, tr};
use crate::state::{NetworkKind, NetworkSnapshot};
use crate::ui::icons;
use crate::ui::theme::{Theme, display_font};
use crate::ui::widgets::{format_speed_short, truncate_text};

pub fn show(
    ui: &mut Ui,
    rect: Rect,
    panel_radius: f32,
    theme: &Theme,
    lang: Lang,
    snapshot: &NetworkSnapshot,
) -> bool {
    let response = ui.interact(rect, Id::unique("traypop-network"), Sense::click());
    let hovered = ui.input(|i| i.pointer.hover_pos().is_some_and(|p| rect.contains(p)));
    let painter = ui.painter();
    if hovered {
        painter.rect_filled(
            rect,
            theme.module_radius_for(panel_radius),
            theme.surface_hover,
        );
    }

    let width = rect.width();
    let compact = width < 128.0;
    let pad_left = if compact { 8.0 } else { 11.0 };
    let icon_size = if compact { 19.0 } else { 21.0 };
    let icon_center = pos2(rect.left() + pad_left + icon_size * 0.5, rect.center().y);
    let text_left = icon_center.x + icon_size * 0.5 + 6.0;
    let max_text = (rect.right() - 6.0 - text_left).max(10.0);
    let color = if snapshot.available {
        theme.text
    } else {
        Theme::fade(theme.muted, 0.7)
    };

    match snapshot.primary_kind {
        NetworkKind::Wifi => {
            icons::wifi(
                painter,
                icon_center,
                icon_size,
                if snapshot.available {
                    snapshot.primary_signal
                } else {
                    None
                },
                color,
            );
        }
        NetworkKind::Ethernet | NetworkKind::Other => {
            icons::ethernet(painter, icon_center, icon_size, Theme::fade(color, 0.9));
        }
    }

    let font = display_font(if compact { 11.5 } else { 12.5 });
    let line1_y = rect.center().y - 8.0;
    let line2_y = rect.center().y + 8.0;
    if snapshot.available {
        let down = format!("↓ {}", format_speed_short(snapshot.download_bps));
        let up = format!("↑ {}", format_speed_short(snapshot.upload_bps));
        let down_color = if snapshot.download_bps > 0 {
            theme.text
        } else {
            Theme::fade(theme.muted, 0.85)
        };
        painter.text(
            pos2(text_left, line1_y),
            eframe::egui::Align2::LEFT_CENTER,
            truncate_text(painter, &down, font.clone(), max_text),
            font.clone(),
            down_color,
        );
        painter.text(
            pos2(text_left, line2_y),
            eframe::egui::Align2::LEFT_CENTER,
            truncate_text(painter, &up, font.clone(), max_text),
            font,
            Theme::fade(theme.muted, 0.95),
        );
    } else {
        painter.text(
            pos2(text_left, rect.center().y),
            eframe::egui::Align2::LEFT_CENTER,
            tr(lang, "Sin red", "No network"),
            font,
            Theme::fade(theme.muted, 0.8),
        );
    }

    response.clicked()
}
