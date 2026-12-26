//! Módulo de volumen maestro: altavoz vectorial, porcentaje, barra y interacción.

use eframe::egui::{
    CornerRadius, Event, Id, MouseWheelUnit, PointerButton, Rect, Sense, Ui, pos2, vec2,
};

use crate::config::VolumeConfig;
use crate::state::AudioSnapshot;
use crate::ui::icons;
use crate::ui::theme::{Theme, display_font};

#[derive(Debug, Clone, Copy, Default)]
pub struct VolumeActions {
    /// Delta ya escalado que debe sumarse al volumen maestro.
    pub adjust: f32,
    /// Volumen absoluto solicitado al hacer clic/arrastrar sobre la barra.
    pub set_volume: Option<f32>,
    pub toggle_mute: bool,
    /// Clic primario fuera de la barra: abrir/cerrar el mezclador.
    pub toggle_panel: bool,
}

pub fn show(
    ui: &mut Ui,
    rect: Rect,
    panel_radius: f32,
    theme: &Theme,
    cfg: &VolumeConfig,
    snapshot: &AudioSnapshot,
) -> VolumeActions {
    let mut actions = VolumeActions::default();
    let response = ui.interact(rect, Id::unique("traypop-volume"), Sense::click_and_drag());
    let hovered = pointer_inside(ui, rect);

    let painter = ui.painter();
    if hovered {
        painter.rect_filled(
            rect,
            theme.module_radius_for(panel_radius),
            theme.surface_hover,
        );
    }

    let center_y = rect.center().y;
    let left = rect.left();
    let right = rect.right();
    let available = snapshot.available;
    let compact = rect.width() < 152.0;
    let pad_left = if compact { 8.0 } else { 12.0 };
    let right_pad = if compact { 8.0 } else { 14.0 };
    let icon_size = if compact { 22.0 } else { 25.0 };

    // --- Icono -------------------------------------------------------------
    let icon_center = pos2(left + pad_left + icon_size * 0.5, center_y - 1.0);
    let (icon_color, muted_color) = if available {
        (
            if snapshot.muted {
                theme.muted
            } else {
                theme.text
            },
            theme.accent,
        )
    } else {
        (
            Theme::fade(theme.muted, 0.55),
            Theme::fade(theme.accent, 0.45),
        )
    };
    icons::speaker(
        painter,
        icon_center,
        icon_size,
        snapshot.volume,
        snapshot.muted,
        icon_color,
        muted_color,
    );

    // --- Porcentaje --------------------------------------------------------
    let text_left = icon_center.x + icon_size * 0.5 + 5.0;
    let text_center_y = center_y - 6.0;
    let percent_text = if available {
        format!("{:.0}%", (snapshot.volume * 100.0).round())
    } else {
        "--%".to_owned()
    };
    let percent_color = if !available {
        Theme::fade(theme.muted, 0.55)
    } else if snapshot.muted {
        theme.muted
    } else {
        theme.text
    };
    let percent_font = display_font(if compact {
        (theme.volume_size - 1.5).max(12.0)
    } else {
        theme.volume_size
    });
    let percent_galley = painter.layout_no_wrap(percent_text, percent_font, percent_color);
    let percent_width = percent_galley.size().x;
    painter.galley(
        pos2(text_left, text_center_y - percent_galley.size().y * 0.5),
        percent_galley,
        percent_color,
    );

    // Chip MUTE alineado a la derecha de la fila superior (sólo si cabe).
    if available && snapshot.muted {
        let label_font = display_font(theme.label_size);
        let galley = painter.layout_no_wrap("MUTE".to_owned(), label_font, theme.accent);
        let padding_x = 5.0;
        let height = 15.0;
        let width = galley.size().x + padding_x * 2.0;
        let space = right - right_pad - text_left;
        if percent_width + 6.0 + width <= space {
            let chip = Rect::from_min_size(
                pos2(right - right_pad - width, text_center_y - height * 0.5),
                vec2(width, height),
            );
            painter.rect_filled(chip, CornerRadius::same(5), Theme::fade(theme.accent, 0.16));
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

    // --- Barra de volumen ---------------------------------------------------
    let bar_left = text_left;
    let bar_right = (right - right_pad).max(bar_left + 20.0);
    let bar_height = 5.0;
    let bar_rect = Rect::from_min_size(
        pos2(bar_left, center_y + 10.0),
        vec2(bar_right - bar_left, bar_height),
    );

    painter.rect_filled(
        bar_rect,
        CornerRadius::same(3),
        Theme::with_alpha(theme.text, 0.14),
    );

    if available {
        let audible = snapshot.audible_volume().clamp(0.0, 1.0);
        let fill_width = bar_rect.width() * audible;
        if fill_width >= 1.0 {
            let fill = Rect::from_min_size(bar_rect.min, vec2(fill_width, bar_rect.height()));
            let fill_color = if snapshot.muted {
                Theme::fade(theme.muted, 0.55)
            } else {
                theme.accent
            };
            painter.rect_filled(
                fill,
                CornerRadius::same((fill_width * 0.5).min(bar_height * 0.5) as u8),
                fill_color,
            );
        }
    }

    // --- Interacción -------------------------------------------------------
    if response.middle_clicked()
        || (pointer_inside(ui, rect)
            && ui.input(|i| i.pointer.button_clicked(PointerButton::Middle)))
    {
        actions.toggle_mute = true;
    }

    let hit_area = Rect::from_min_max(
        pos2(bar_rect.left() - 4.0, bar_rect.center().y - 10.0),
        pos2(bar_rect.right() + 4.0, bar_rect.center().y + 10.0),
    );
    if available
        && response.is_pointer_button_down_on()
        && let Some(pointer) = response.interact_pointer_pos()
        && hit_area.contains(pointer)
    {
        let value = ((pointer.x - bar_rect.left()) / bar_rect.width()).clamp(0.0, 1.0);
        actions.set_volume = Some(value);
    }

    // Clic primario en icono/porcentaje (fuera de la barra): abre el mezclador.
    if response.clicked()
        && let Some(pointer) = response.interact_pointer_pos()
        && !hit_area.contains(pointer)
    {
        actions.toggle_panel = true;
    }

    if available && hovered {
        let notches = wheel_notches(ui);
        if notches.abs() > f32::EPSILON {
            actions.adjust = notches * cfg.scroll_step;
        }
    }

    actions
}

fn pointer_inside(ui: &Ui, rect: Rect) -> bool {
    ui.input(|i| i.pointer.hover_pos().is_some_and(|p| rect.contains(p)))
}

/// Convierte eventos de rueda/gesto en "muescas": 1.0 = una muesca de rueda estándar.
/// Se leen los eventos crudos para evitar el suavizado de scroll de egui y tener
/// respuesta inmediata (cada muesca aplica exactamente `scroll_step`).
fn wheel_notches(ui: &Ui) -> f32 {
    ui.input(|i| {
        i.events
            .iter()
            .filter_map(|event| match event {
                Event::MouseWheel { unit, delta, .. } => match unit {
                    MouseWheelUnit::Line => Some(delta.y),
                    // Trackpad/precisión: ~40 px de gesto equivalen a una muesca.
                    MouseWheelUnit::Point => Some(delta.y / 40.0),
                    MouseWheelUnit::Page => Some(delta.y * 3.0),
                },
                _ => None,
            })
            .sum()
    })
}
