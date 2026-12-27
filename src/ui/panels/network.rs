//! Panel de red: adaptadores activos, IP local, puerta de enlace y copiar IP.

use eframe::egui::{Align2, CornerRadius, Rect, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::i18n::{Lang, tr};
use crate::state::{NetworkKind, NetworkSnapshot};
use crate::ui::icons;
use crate::ui::panels;
use crate::ui::theme::{Theme, body_font, display_font};
use crate::ui::widgets::{self, BtnKind, format_speed, truncate_text};

#[derive(Debug, Default)]
pub struct NetworkActions {
    pub copy_ip: Option<String>,
}

pub fn show(
    ui: &mut Ui,
    panel_rect: Rect,
    theme: &Theme,
    lang: Lang,
    snapshot: &NetworkSnapshot,
) -> (bool, NetworkActions) {
    let mut actions = NetworkActions::default();
    let subtitle = if snapshot.available {
        format!(
            "↓ {}   ↑ {}",
            format_speed(snapshot.download_bps),
            format_speed(snapshot.upload_bps)
        )
    } else {
        tr(lang, "Sin conexión activa", "No active connection").to_owned()
    };
    let (close, content) =
        panels::shell(ui, panel_rect, theme, tr(lang, "Red", "Network"), &subtitle);
    let painter = ui.painter().clone();

    if snapshot.adapters.is_empty() {
        let font = body_font(12.0);
        painter.text(
            content.center(),
            Align2::CENTER_CENTER,
            tr(
                lang,
                "No hay adaptadores de red activos",
                "No active network adapters",
            ),
            font,
            theme.muted,
        );
        return (close, actions);
    }

    let row_h = 96.0;
    let gap = 8.0;
    let mut y = content.top();
    for (index, adapter) in snapshot.adapters.iter().enumerate() {
        if y + row_h > content.bottom() + 0.5 || index >= 3 {
            break;
        }
        let row = Rect::from_min_size(pos2(content.left(), y), vec2(content.width(), row_h));
        painter.rect_filled(
            row,
            CornerRadius::same(11),
            Theme::with_alpha(theme.text, 0.04),
        );
        painter.rect_stroke(
            row.shrink(0.5),
            CornerRadius::same(11),
            Stroke::new(1.0, Theme::with_alpha(theme.text, 0.06)),
            StrokeKind::Inside,
        );

        let icon_center = pos2(row.left() + 22.0, row.top() + 24.0);
        match adapter.kind {
            NetworkKind::Wifi => icons::wifi(
                &painter,
                icon_center,
                19.0,
                adapter.signal.or(Some(0)),
                theme.accent,
            ),
            NetworkKind::Ethernet | NetworkKind::Other => {
                icons::ethernet(&painter, icon_center, 19.0, theme.text)
            }
        }

        let name_font = display_font(13.0);
        let name = truncate_text(
            &painter,
            &adapter.name,
            name_font.clone(),
            row.width() - 160.0,
        );
        painter.text(
            pos2(row.left() + 42.0, row.top() + 18.0),
            Align2::LEFT_CENTER,
            name,
            name_font,
            theme.text,
        );
        let right_badge = match adapter.kind {
            NetworkKind::Wifi => {
                format!("Wi-Fi {}%", adapter.signal.unwrap_or(0))
            }
            _ if adapter.link_speed_mbps >= 1000 => {
                format!("{:.1} Gbps", adapter.link_speed_mbps as f32 / 1000.0)
            }
            _ if adapter.link_speed_mbps > 0 => format!("{} Mbps", adapter.link_speed_mbps),
            _ => adapter.kind.label(lang).to_owned(),
        };
        let small = body_font((theme.label_size + 1.5).max(9.5));
        painter.text(
            pos2(row.right() - 12.0, row.top() + 18.0),
            Align2::RIGHT_CENTER,
            right_badge,
            small.clone(),
            theme.accent,
        );

        painter.text(
            pos2(row.left() + 42.0, row.top() + 36.0),
            Align2::LEFT_CENTER,
            truncate_text(
                &painter,
                &adapter.description,
                small.clone(),
                row.width() - 60.0,
            ),
            small.clone(),
            Theme::fade(theme.muted, 0.9),
        );

        let label_font = display_font(9.0);
        let value_font = display_font(12.5);
        match adapter.ipv4.as_deref() {
            Some(ip) => {
                painter.text(
                    pos2(row.left() + 14.0, row.top() + 58.0),
                    Align2::LEFT_CENTER,
                    tr(lang, "IP LOCAL", "LOCAL IP"),
                    label_font.clone(),
                    Theme::fade(theme.muted, 0.95),
                );
                painter.text(
                    pos2(row.left() + 72.0, row.top() + 58.0),
                    Align2::LEFT_CENTER,
                    ip,
                    value_font.clone(),
                    theme.text,
                );
                let copy_rect = Rect::from_min_size(
                    pos2(row.right() - 96.0, row.top() + 45.0),
                    vec2(84.0, 26.0),
                );
                let response = widgets::button(
                    ui,
                    ("net-copy", adapter.if_index),
                    copy_rect,
                    tr(lang, "Copiar IP", "Copy IP"),
                    theme,
                    BtnKind::Primary,
                );
                if response.clicked() {
                    actions.copy_ip = Some(ip.to_owned());
                }
            }
            None => {
                painter.text(
                    pos2(row.left() + 14.0, row.top() + 58.0),
                    Align2::LEFT_CENTER,
                    tr(lang, "Sin dirección IPv4", "No IPv4 address"),
                    small.clone(),
                    Theme::fade(theme.muted, 0.8),
                );
            }
        }

        painter.text(
            pos2(row.left() + 14.0, row.top() + 80.0),
            Align2::LEFT_CENTER,
            tr(lang, "PUERTA DE ENLACE", "GATEWAY"),
            label_font,
            Theme::fade(theme.muted, 0.95),
        );
        painter.text(
            pos2(row.left() + 112.0, row.top() + 80.0),
            Align2::LEFT_CENTER,
            adapter.gateway.as_deref().unwrap_or("—"),
            display_font(11.5),
            theme.text,
        );
        let rates = format!(
            "↓ {}  ↑ {}",
            format_speed(adapter.download_bps),
            format_speed(adapter.upload_bps)
        );
        painter.text(
            pos2(row.right() - 12.0, row.top() + 80.0),
            Align2::RIGHT_CENTER,
            truncate_text(&painter, &rates, small.clone(), row.width() * 0.42),
            small,
            Theme::fade(theme.muted, 0.95),
        );

        y += row_h + gap;
    }

    (close, actions)
}
