//! Módulo compacto de multimedia (SMTC): nota, título y artista.

use eframe::egui::{Align2, Id, Rect, Sense, Ui, pos2};

use crate::i18n::{Lang, tr};
use crate::state::MediaSnapshot;
use crate::ui::icons;
use crate::ui::theme::{Theme, body_font, display_font};
use crate::ui::widgets::truncate_text;

pub fn show(
    ui: &mut Ui,
    rect: Rect,
    panel_radius: f32,
    theme: &Theme,
    lang: Lang,
    snapshot: &MediaSnapshot,
) -> bool {
    let response = ui.interact(rect, Id::unique("traypop-media"), Sense::click());
    let hovered = ui.input(|i| i.pointer.hover_pos().is_some_and(|p| rect.contains(p)));
    let painter = ui.painter();
    if hovered {
        painter.rect_filled(
            rect,
            theme.module_radius_for(panel_radius),
            theme.surface_hover,
        );
    }

    let compact = rect.width() < 112.0;
    let pad_left = if compact { 7.0 } else { 10.0 };
    let icon_size = if compact { 17.0 } else { 19.0 };
    let icon_center = pos2(rect.left() + pad_left + icon_size * 0.5, rect.center().y);
    let icon_color = if snapshot.playing {
        theme.accent
    } else {
        Theme::fade(theme.muted, 0.9)
    };
    icons::note(painter, icon_center, icon_size, icon_color);

    let text_left = icon_center.x + icon_size * 0.5 + 6.0;
    let max_text = (rect.right() - 6.0 - text_left).max(8.0);
    let title_font = display_font(if compact { 11.0 } else { 12.0 });
    let sub_font = body_font((theme.label_size + 1.0).clamp(8.5, 11.0));
    let title_y = rect.center().y - 7.5;
    let sub_y = rect.center().y + 8.0;

    let title = truncate_text(painter, &snapshot.title, title_font.clone(), max_text);
    painter.text(
        pos2(text_left, title_y),
        Align2::LEFT_CENTER,
        title,
        title_font,
        theme.text,
    );
    let subtitle = if snapshot.artist.is_empty() {
        if snapshot.playing {
            tr(lang, "Reproduciendo", "Playing")
        } else {
            tr(lang, "En pausa", "Paused")
        }
    } else {
        snapshot.artist.as_str()
    };
    let subtitle = truncate_text(painter, subtitle, sub_font.clone(), max_text);
    painter.text(
        pos2(text_left, sub_y),
        Align2::LEFT_CENTER,
        subtitle,
        sub_font,
        Theme::fade(theme.muted, 0.95),
    );

    response.clicked()
}
