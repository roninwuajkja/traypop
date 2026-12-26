//! Ajustes editables desde la propia app (se aplican y guardan al instante).

use eframe::egui::{Align2, CornerRadius, Rect, Ui, pos2, vec2};

use crate::config::{AnimationStyle, Config, Easing, HotZone, ModuleKind};
use crate::ui::theme::{Theme, body_font, display_font};
use crate::ui::widgets::{self, BtnKind};

#[derive(Debug, Default)]
pub struct SettingsActions {
    pub toggle_hotzones: bool,
    pub toggle_zone: Option<HotZone>,
    pub set_thickness: Option<f32>,
    pub toggle_animation: bool,
    pub set_duration_ms: Option<u32>,
    pub set_style: Option<AnimationStyle>,
    pub set_easing: Option<Easing>,
    pub move_up: Option<usize>,
    pub move_down: Option<usize>,
    pub remove_index: Option<usize>,
    pub add_module: Option<ModuleKind>,
    pub content_height: f32,
}

pub fn show(
    ui: &mut Ui,
    content_rect: Rect,
    theme: &Theme,
    cfg: &Config,
    scroll: f32,
) -> SettingsActions {
    let mut actions = SettingsActions::default();
    let painter = ui.painter().clone();
    let left = content_rect.left();
    let right = content_rect.right();
    let width = content_rect.width();
    let mut y = content_rect.top() - scroll;
    let small_font = body_font((theme.label_size + 1.5).max(9.5));
    let section_font = display_font((theme.label_size + 1.0).max(9.0));

    // ---------------------------------------------------------------------
    // Zonas de apertura
    // ---------------------------------------------------------------------
    painter.text(
        pos2(left, y + 8.0),
        Align2::LEFT_CENTER,
        "ZONAS DE APERTURA (BORDES DE PANTALLA)",
        section_font.clone(),
        Theme::fade(theme.muted, 0.95),
    );
    y += 24.0;

    // Interruptor general
    painter.text(
        pos2(left, y + 13.0),
        Align2::LEFT_CENTER,
        "Abrir al pasar el ratón por las zonas",
        body_font(12.0),
        theme.text,
    );
    let toggle_rect = Rect::from_min_size(pos2(right - 62.0, y), vec2(62.0, 26.0));
    if widgets::button(
        ui,
        "set-hotzones-enabled",
        toggle_rect,
        if cfg.hotzones.enabled { "Sí" } else { "No" },
        theme,
        if cfg.hotzones.enabled {
            BtnKind::ChipActive
        } else {
            BtnKind::Chip
        },
    )
    .clicked()
    {
        actions.toggle_hotzones = true;
    }
    y += 32.0;

    // Zonas (2 columnas x 3 filas)
    let cell_gap = 8.0;
    let cell_w = (width - cell_gap) * 0.5;
    for (index, zone) in HotZone::ALL.iter().enumerate() {
        let col = index % 2;
        let row = index / 2;
        let rect = Rect::from_min_size(
            pos2(
                left + (cell_w + cell_gap) * col as f32,
                y + row as f32 * 32.0,
            ),
            vec2(cell_w, 26.0),
        );
        let active = cfg.hotzones.zones.contains(zone);
        let kind = if active {
            BtnKind::ChipActive
        } else {
            BtnKind::Chip
        };
        if widgets::button(ui, ("set-zone", index), rect, zone.label(), theme, kind).clicked() {
            actions.toggle_zone = Some(*zone);
        }
    }
    y += 3.0 * 32.0;

    // Grosor
    let thickness_frac = ((cfg.hotzones.thickness - 1.0) / 19.0).clamp(0.0, 1.0);
    if let Some(frac) = slider_setting(
        ui,
        &painter,
        "set-thickness",
        left,
        right,
        y,
        theme,
        "Grosor de la zona",
        &format!("{:.0} px", cfg.hotzones.thickness),
        thickness_frac,
    ) {
        actions.set_thickness = Some(1.0 + frac * 19.0);
    }
    y += 44.0;
    painter.text(
        pos2(left, y + 2.0),
        Align2::LEFT_CENTER,
        "Ocultas la barra clásica; el panel se abre junto a la zona activada.",
        small_font.clone(),
        Theme::fade(theme.muted, 0.8),
    );
    y += 24.0;

    // ---------------------------------------------------------------------
    // Animación
    // ---------------------------------------------------------------------
    painter.text(
        pos2(left, y + 8.0),
        Align2::LEFT_CENTER,
        "ANIMACIÓN DE APERTURA Y CIERRE",
        section_font.clone(),
        Theme::fade(theme.muted, 0.95),
    );
    y += 24.0;

    painter.text(
        pos2(left, y + 13.0),
        Align2::LEFT_CENTER,
        "Animación activada",
        body_font(12.0),
        theme.text,
    );
    let anim_toggle = Rect::from_min_size(pos2(right - 62.0, y), vec2(62.0, 26.0));
    if widgets::button(
        ui,
        "set-anim-enabled",
        anim_toggle,
        if cfg.animation.enabled { "Sí" } else { "No" },
        theme,
        if cfg.animation.enabled {
            BtnKind::ChipActive
        } else {
            BtnKind::Chip
        },
    )
    .clicked()
    {
        actions.toggle_animation = true;
    }
    y += 32.0;

    let duration_frac = (cfg.animation.duration_ms as f32 / 600.0).clamp(0.0, 1.0);
    if let Some(frac) = slider_setting(
        ui,
        &painter,
        "set-duration",
        left,
        right,
        y,
        theme,
        "Duración",
        &format!("{} ms", cfg.animation.duration_ms),
        duration_frac,
    ) {
        actions.set_duration_ms = Some((frac * 600.0).round() as u32);
    }
    y += 44.0;

    painter.text(
        pos2(left, y + 8.0),
        Align2::LEFT_CENTER,
        "Estilo",
        small_font.clone(),
        Theme::fade(theme.muted, 0.95),
    );
    y += 18.0;
    let mut x = left;
    for (index, style) in AnimationStyle::ALL.iter().enumerate() {
        let label_w = widgets::text_width(&painter, style.label(), display_font(11.0)) + 20.0;
        if x + label_w > right && x > left {
            x = left;
            y += 30.0;
        }
        let rect = Rect::from_min_size(pos2(x, y), vec2(label_w, 26.0));
        let kind = if cfg.animation.style == *style {
            BtnKind::ChipActive
        } else {
            BtnKind::Chip
        };
        if widgets::button(ui, ("set-style", index), rect, style.label(), theme, kind).clicked() {
            actions.set_style = Some(*style);
        }
        x += label_w + 6.0;
    }
    y += 34.0;

    painter.text(
        pos2(left, y + 8.0),
        Align2::LEFT_CENTER,
        "Curva",
        small_font.clone(),
        Theme::fade(theme.muted, 0.95),
    );
    y += 18.0;
    let mut x = left;
    for (index, easing) in Easing::ALL.iter().enumerate() {
        let label_w = widgets::text_width(&painter, easing.label(), display_font(11.0)) + 20.0;
        if x + label_w > right && x > left {
            x = left;
            y += 30.0;
        }
        let rect = Rect::from_min_size(pos2(x, y), vec2(label_w, 26.0));
        let kind = if cfg.animation.easing == *easing {
            BtnKind::ChipActive
        } else {
            BtnKind::Chip
        };
        if widgets::button(ui, ("set-easing", index), rect, easing.label(), theme, kind).clicked() {
            actions.set_easing = Some(*easing);
        }
        x += label_w + 6.0;
    }
    y += 36.0;

    // ---------------------------------------------------------------------
    // Boxs de información
    // ---------------------------------------------------------------------
    painter.text(
        pos2(left, y + 8.0),
        Align2::LEFT_CENTER,
        "BOXS DE INFORMACIÓN (ORDEN Y VISIBILIDAD)",
        section_font.clone(),
        Theme::fade(theme.muted, 0.95),
    );
    y += 24.0;

    let modules = cfg.effective_modules();
    let can_remove = modules.len() > 1;
    for (index, module) in modules.iter().enumerate() {
        let row = Rect::from_min_size(pos2(left, y), vec2(width, 32.0));
        painter.rect_filled(
            row,
            CornerRadius::same(8),
            Theme::with_alpha(theme.text, 0.04),
        );
        painter.text(
            pos2(row.left() + 10.0, row.center().y),
            Align2::LEFT_CENTER,
            format!("{}. {}", index + 1, module.label()),
            display_font(11.5),
            theme.text,
        );

        let btn = 26.0;
        let gap = 4.0;
        let remove_x = row.right() - 6.0 - btn;
        let down_x = remove_x - gap - btn;
        let up_x = down_x - gap - btn;

        let up_rect =
            Rect::from_center_size(pos2(up_x + btn * 0.5, row.center().y), vec2(btn, 24.0));
        let down_rect =
            Rect::from_center_size(pos2(down_x + btn * 0.5, row.center().y), vec2(btn, 24.0));
        let remove_rect =
            Rect::from_center_size(pos2(remove_x + btn * 0.5, row.center().y), vec2(btn, 24.0));

        if widgets::button(ui, ("set-up", index), up_rect, "↑", theme, BtnKind::Ghost).clicked()
            && index > 0
        {
            actions.move_up = Some(index);
        }
        if widgets::button(
            ui,
            ("set-down", index),
            down_rect,
            "↓",
            theme,
            BtnKind::Ghost,
        )
        .clicked()
            && index + 1 < modules.len()
        {
            actions.move_down = Some(index);
        }
        if widgets::button(
            ui,
            ("set-remove", index),
            remove_rect,
            "×",
            theme,
            BtnKind::Danger,
        )
        .clicked()
            && can_remove
        {
            actions.remove_index = Some(index);
        }
        y += 36.0;
    }

    let missing: Vec<ModuleKind> = ModuleKind::ALL
        .iter()
        .copied()
        .filter(|module| !modules.contains(module))
        .collect();
    if missing.is_empty() {
        painter.text(
            pos2(left, y + 8.0),
            Align2::LEFT_CENTER,
            "Todas las boxs están añadidas.",
            small_font.clone(),
            Theme::fade(theme.muted, 0.8),
        );
        y += 24.0;
    } else {
        painter.text(
            pos2(left, y + 8.0),
            Align2::LEFT_CENTER,
            "Añadir box:",
            small_font.clone(),
            Theme::fade(theme.muted, 0.95),
        );
        y += 20.0;
        let mut x = left;
        for (index, module) in missing.iter().enumerate() {
            let label_w = widgets::text_width(&painter, module.label(), display_font(11.0)) + 22.0;
            if x + label_w > right && x > left {
                x = left;
                y += 30.0;
            }
            let rect = Rect::from_min_size(pos2(x, y), vec2(label_w, 26.0));
            if widgets::button(
                ui,
                ("set-add", index),
                rect,
                module.label(),
                theme,
                BtnKind::Chip,
            )
            .clicked()
            {
                actions.add_module = Some(*module);
            }
            x += label_w + 6.0;
        }
        y += 32.0;
    }

    y += 4.0;
    painter.text(
        pos2(left, y + 8.0),
        Align2::LEFT_CENTER,
        "Los cambios se aplican y guardan al instante.",
        small_font.clone(),
        Theme::fade(theme.muted, 0.75),
    );
    y += 24.0;

    actions.content_height = (y + scroll) - content_rect.top();
    actions
}

/// Fila de ajuste con etiqueta, valor a la derecha y deslizador debajo.
#[allow(clippy::too_many_arguments)]
fn slider_setting(
    ui: &mut Ui,
    painter: &eframe::egui::Painter,
    id_source: &'static str,
    left: f32,
    right: f32,
    y: f32,
    theme: &Theme,
    label: &str,
    value: &str,
    fraction: f32,
) -> Option<f32> {
    painter.text(
        pos2(left, y + 8.0),
        Align2::LEFT_CENTER,
        label,
        body_font(12.0),
        theme.text,
    );
    painter.text(
        pos2(right, y + 8.0),
        Align2::RIGHT_CENTER,
        value,
        display_font(11.5),
        theme.accent,
    );
    let rect = Rect::from_min_size(pos2(left, y + 20.0), vec2((right - left).max(60.0), 18.0));
    widgets::slider_row(ui, ("set-slider", id_source), rect, fraction, theme)
}
