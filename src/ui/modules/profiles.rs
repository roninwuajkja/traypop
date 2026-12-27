//! Módulo compacto de perfiles: muestra el perfil activo y cicla con un clic.

use eframe::egui::{Align2, Id, Rect, Sense, Ui, pos2};

use crate::config::ProfileConfig;
use crate::i18n::{Lang, tr};
use crate::ui::icons;
use crate::ui::theme::{Theme, body_font, display_font};
use crate::ui::widgets::truncate_text;

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    rect: Rect,
    panel_radius: f32,
    theme: &Theme,
    lang: Lang,
    profiles: &[ProfileConfig],
    active: Option<usize>,
) -> bool {
    let response = ui.interact(rect, Id::unique("traypop-profiles"), Sense::click());
    let hovered = ui.input(|i| i.pointer.hover_pos().is_some_and(|p| rect.contains(p)));
    let painter = ui.painter();
    if hovered {
        painter.rect_filled(
            rect,
            theme.module_radius_for(panel_radius),
            theme.surface_hover,
        );
    }
    if profiles.is_empty() {
        return response.clicked();
    }

    let compact = rect.width() < 100.0;
    let pad_left = if compact { 7.0 } else { 10.0 };
    let icon_size = if compact { 16.0 } else { 18.0 };
    let icon_center = pos2(rect.left() + pad_left + icon_size * 0.5, rect.center().y);
    icons::sliders(
        painter,
        icon_center,
        icon_size,
        if active.is_some() {
            theme.accent
        } else {
            theme.muted
        },
    );

    let text_left = icon_center.x + icon_size * 0.5 + 6.0;
    let max_text = (rect.right() - 6.0 - text_left).max(8.0);
    let active_index = active.filter(|index| *index < profiles.len());
    let name = active_index
        .map(|index| profiles[index].name.as_str())
        .unwrap_or_else(|| tr(lang, "Perfiles", "Profiles"));
    let sub = match active_index {
        Some(index) => format!(
            "{} {}/{}",
            tr(lang, "Perfil", "Profile"),
            index + 1,
            profiles.len()
        ),
        None => format!("{} {}", profiles.len(), tr(lang, "presets", "presets")),
    };
    let title_font = display_font(if compact { 11.0 } else { 12.0 });
    let sub_font = body_font((theme.label_size + 1.0).clamp(8.5, 11.0));

    painter.text(
        pos2(text_left, rect.center().y - 7.5),
        Align2::LEFT_CENTER,
        truncate_text(painter, name, title_font.clone(), max_text),
        title_font,
        theme.text,
    );
    painter.text(
        pos2(text_left, rect.center().y + 8.0),
        Align2::LEFT_CENTER,
        truncate_text(painter, &sub, sub_font.clone(), max_text),
        sub_font,
        if active_index.is_some() {
            theme.accent
        } else {
            Theme::fade(theme.muted, 0.9)
        },
    );

    response.clicked()
}
