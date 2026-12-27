//! Ajustes editables desde la propia app (se aplican y guardan al instante).

use eframe::egui::{Align2, CornerRadius, Rect, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::config::{AnimationStyle, Config, Easing, HotZone, ModuleKind, TrayMode, UiLanguage};
use crate::i18n::{Lang, tr};
use crate::ui::theme::{Theme, body_font, display_font};
use crate::ui::widgets::{self, BtnKind, truncate_text};

#[derive(Debug, Default)]
pub struct SettingsActions {
    pub set_language: Option<UiLanguage>,
    pub set_tray_mode: Option<TrayMode>,
    pub toggle_autostart: bool,
    pub reset_order: bool,
    pub confirm_reset: bool,
    pub cancel_reset: bool,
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

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    content_rect: Rect,
    theme: &Theme,
    lang: Lang,
    cfg: &Config,
    scroll: f32,
    autostart: bool,
    reset_pending: bool,
) -> SettingsActions {
    let mut actions = SettingsActions::default();
    let painter = ui.painter().clone();
    let left = content_rect.left();
    let right = content_rect.right();
    let width = content_rect.width();
    let mut y = content_rect.top() - scroll;
    let small_font = body_font((theme.label_size + 1.5).max(9.5));
    let section_font = display_font((theme.label_size + 1.0).max(9.0));
    let yes_no = |on: bool| {
        if on {
            tr(lang, "Sí", "Yes")
        } else {
            tr(lang, "No", "No")
        }
    };

    // ---------------------------------------------------------------------
    // Aplicación: inicio con Windows e idioma
    // ---------------------------------------------------------------------
    painter.text(
        pos2(left, y + 8.0),
        Align2::LEFT_CENTER,
        tr(lang, "APLICACIÓN", "APPLICATION"),
        section_font.clone(),
        Theme::fade(theme.muted, 0.95),
    );
    y += 24.0;

    // Iniciar con Windows
    painter.text(
        pos2(left, y + 13.0),
        Align2::LEFT_CENTER,
        tr(lang, "Iniciar con Windows", "Start with Windows"),
        body_font(12.0),
        theme.text,
    );
    let startup_rect = Rect::from_min_size(pos2(right - 62.0, y), vec2(62.0, 26.0));
    if widgets::button(
        ui,
        "set-autostart",
        startup_rect,
        yes_no(autostart),
        theme,
        if autostart {
            BtnKind::ChipActive
        } else {
            BtnKind::Chip
        },
    )
    .clicked()
    {
        actions.toggle_autostart = true;
    }
    y += 32.0;

    // Idioma
    painter.text(
        pos2(left, y + 8.0),
        Align2::LEFT_CENTER,
        tr(lang, "Idioma", "Language"),
        small_font.clone(),
        Theme::fade(theme.muted, 0.95),
    );
    y += 18.0;
    let mut x = left;
    for (index, language) in UiLanguage::ALL.iter().enumerate() {
        let label = language.label(lang);
        let label_w = widgets::text_width(&painter, label, display_font(11.0)) + 20.0;
        if x + label_w > right && x > left {
            x = left;
            y += 30.0;
        }
        let rect = Rect::from_min_size(pos2(x, y), vec2(label_w, 26.0));
        let kind = if cfg.ui.language == *language {
            BtnKind::ChipActive
        } else {
            BtnKind::Chip
        };
        if widgets::button(ui, ("set-language", index), rect, label, theme, kind).clicked() {
            actions.set_language = Some(*language);
        }
        x += label_w + 6.0;
    }
    y += 30.0;
    let auto_note = format!(
        "{} ({})",
        tr(
            lang,
            "Automático sigue el idioma de pantalla de Windows",
            "Auto follows the Windows display language"
        ),
        lang.native_name()
    );
    painter.text(
        pos2(left, y + 4.0),
        Align2::LEFT_CENTER,
        auto_note,
        small_font.clone(),
        Theme::fade(theme.muted, 0.8),
    );
    y += 22.0;

    // ---------------------------------------------------------------------
    // Barra de tareas de Windows (y su bandeja)
    // ---------------------------------------------------------------------
    painter.text(
        pos2(left, y + 8.0),
        Align2::LEFT_CENTER,
        tr(lang, "BARRA DE TAREAS DE WINDOWS", "WINDOWS TASKBAR"),
        section_font.clone(),
        Theme::fade(theme.muted, 0.95),
    );
    y += 24.0;
    let tray_only = cfg.tray.mode == TrayMode::TraypopOnly || cfg.window.hide_tray;
    let mut x = left;
    for (index, mode) in TrayMode::ALL.iter().enumerate() {
        let label = mode.label(lang);
        let label_w = widgets::text_width(&painter, label, display_font(11.0)) + 20.0;
        if x + label_w > right && x > left {
            x = left;
            y += 30.0;
        }
        let rect = Rect::from_min_size(pos2(x, y), vec2(label_w, 26.0));
        let active = match mode {
            TrayMode::Both => !tray_only,
            TrayMode::TraypopOnly => tray_only,
        };
        let kind = if active {
            BtnKind::ChipActive
        } else {
            BtnKind::Chip
        };
        if widgets::button(ui, ("set-tray-mode", index), rect, label, theme, kind).clicked() {
            actions.set_tray_mode = Some(*mode);
        }
        x += label_w + 6.0;
    }
    y += 32.0;
    let tray_note_font = body_font((theme.label_size + 1.0).max(9.0));
    let tray_note_1 = tr(
        lang,
        "Solo traypop oculta la barra de tareas (Inicio, búsqueda, apps y bandeja)",
        "Only traypop hides the Windows taskbar (Start, search, apps and tray)",
    );
    let tray_note_2 = tr(
        lang,
        "mientras traypop está abierto; se restaura al salir.",
        "while traypop runs; restored when it exits.",
    );
    painter.text(
        pos2(left, y + 2.0),
        Align2::LEFT_CENTER,
        widgets::truncate_text(&painter, tray_note_1, tray_note_font.clone(), width),
        tray_note_font.clone(),
        Theme::fade(theme.muted, 0.8),
    );
    painter.text(
        pos2(left, y + 16.0),
        Align2::LEFT_CENTER,
        widgets::truncate_text(&painter, tray_note_2, tray_note_font.clone(), width),
        tray_note_font,
        Theme::fade(theme.muted, 0.8),
    );
    y += 32.0;

    // ---------------------------------------------------------------------
    // Zonas de apertura
    // ---------------------------------------------------------------------
    painter.text(
        pos2(left, y + 8.0),
        Align2::LEFT_CENTER,
        tr(
            lang,
            "ZONAS DE APERTURA (BORDES DE PANTALLA)",
            "HOT ZONES (SCREEN EDGES)",
        ),
        section_font.clone(),
        Theme::fade(theme.muted, 0.95),
    );
    y += 24.0;

    // Interruptor general
    painter.text(
        pos2(left, y + 13.0),
        Align2::LEFT_CENTER,
        tr(
            lang,
            "Abrir al pasar el ratón por las zonas",
            "Open when hovering the zones",
        ),
        body_font(12.0),
        theme.text,
    );
    let toggle_rect = Rect::from_min_size(pos2(right - 62.0, y), vec2(62.0, 26.0));
    if widgets::button(
        ui,
        "set-hotzones-enabled",
        toggle_rect,
        yes_no(cfg.hotzones.enabled),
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
        if widgets::button(ui, ("set-zone", index), rect, zone.label(lang), theme, kind).clicked() {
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
        tr(lang, "Grosor de la zona", "Zone thickness"),
        &format!("{:.0} px", cfg.hotzones.thickness),
        thickness_frac,
    ) {
        actions.set_thickness = Some(1.0 + frac * 19.0);
    }
    y += 44.0;
    painter.text(
        pos2(left, y + 2.0),
        Align2::LEFT_CENTER,
        tr(
            lang,
            "Ocultas la barra clásica; el panel se abre junto a la zona activada.",
            "Hides the classic bar; the panel opens next to the active zone.",
        ),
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
        tr(
            lang,
            "ANIMACIÓN DE APERTURA Y CIERRE",
            "OPEN / CLOSE ANIMATION",
        ),
        section_font.clone(),
        Theme::fade(theme.muted, 0.95),
    );
    y += 24.0;

    painter.text(
        pos2(left, y + 13.0),
        Align2::LEFT_CENTER,
        tr(lang, "Animación activada", "Animation enabled"),
        body_font(12.0),
        theme.text,
    );
    let anim_toggle = Rect::from_min_size(pos2(right - 62.0, y), vec2(62.0, 26.0));
    if widgets::button(
        ui,
        "set-anim-enabled",
        anim_toggle,
        yes_no(cfg.animation.enabled),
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
        tr(lang, "Duración", "Duration"),
        &format!("{} ms", cfg.animation.duration_ms),
        duration_frac,
    ) {
        actions.set_duration_ms = Some((frac * 600.0).round() as u32);
    }
    y += 44.0;

    painter.text(
        pos2(left, y + 8.0),
        Align2::LEFT_CENTER,
        tr(lang, "Estilo", "Style"),
        small_font.clone(),
        Theme::fade(theme.muted, 0.95),
    );
    y += 18.0;
    let mut x = left;
    for (index, style) in AnimationStyle::ALL.iter().enumerate() {
        let label = style.label(lang);
        let label_w = widgets::text_width(&painter, label, display_font(11.0)) + 20.0;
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
        if widgets::button(ui, ("set-style", index), rect, label, theme, kind).clicked() {
            actions.set_style = Some(*style);
        }
        x += label_w + 6.0;
    }
    y += 34.0;

    painter.text(
        pos2(left, y + 8.0),
        Align2::LEFT_CENTER,
        tr(lang, "Curva", "Easing"),
        small_font.clone(),
        Theme::fade(theme.muted, 0.95),
    );
    y += 18.0;
    let mut x = left;
    for (index, easing) in Easing::ALL.iter().enumerate() {
        let label = easing.label(lang);
        let label_w = widgets::text_width(&painter, label, display_font(11.0)) + 20.0;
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
        if widgets::button(ui, ("set-easing", index), rect, label, theme, kind).clicked() {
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
        tr(
            lang,
            "BOXS DE INFORMACIÓN (ORDEN Y VISIBILIDAD)",
            "INFO BOXES (ORDER AND VISIBILITY)",
        ),
        section_font.clone(),
        Theme::fade(theme.muted, 0.95),
    );
    if !reset_pending {
        let reset_label = tr(lang, "Restablecer orden", "Reset order");
        let reset_w = widgets::text_width(&painter, reset_label, display_font(10.0)) + 18.0;
        let reset_rect = Rect::from_min_size(pos2(right - reset_w, y - 1.0), vec2(reset_w, 22.0));
        if widgets::button(
            ui,
            "set-order-reset",
            reset_rect,
            reset_label,
            theme,
            BtnKind::Chip,
        )
        .clicked()
        {
            actions.reset_order = true;
        }
    }
    y += 26.0;

    if reset_pending {
        // Restablecimiento pendiente de confirmación: se muestra el orden por defecto.
        let banner = Rect::from_min_size(pos2(left, y), vec2(width, 36.0));
        painter.rect_filled(
            banner,
            CornerRadius::same(9),
            Theme::fade(theme.accent, 0.12),
        );
        painter.rect_stroke(
            banner.shrink(0.5),
            CornerRadius::same(9),
            Stroke::new(1.0, Theme::fade(theme.accent, 0.45)),
            StrokeKind::Inside,
        );
        let cancel_label = tr(lang, "Cancelar", "Cancel");
        let confirm_label = tr(lang, "Confirmar", "Confirm");
        let confirm_w = widgets::text_width(&painter, confirm_label, display_font(10.5)) + 20.0;
        let cancel_w = widgets::text_width(&painter, cancel_label, display_font(10.5)) + 20.0;
        let confirm_rect = Rect::from_center_size(
            pos2(banner.right() - 8.0 - confirm_w * 0.5, banner.center().y),
            vec2(confirm_w, 24.0),
        );
        let cancel_rect = Rect::from_center_size(
            pos2(
                confirm_rect.left() - 6.0 - cancel_w * 0.5,
                banner.center().y,
            ),
            vec2(cancel_w, 24.0),
        );
        if widgets::button(
            ui,
            "set-order-confirm",
            confirm_rect,
            confirm_label,
            theme,
            BtnKind::ChipActive,
        )
        .clicked()
        {
            actions.confirm_reset = true;
        }
        if widgets::button(
            ui,
            "set-order-cancel",
            cancel_rect,
            cancel_label,
            theme,
            BtnKind::Chip,
        )
        .clicked()
        {
            actions.cancel_reset = true;
        }
        let text_max = (cancel_rect.left() - banner.left() - 16.0).max(60.0);
        let small = body_font((theme.label_size + 1.3).max(9.3));
        painter.text(
            pos2(banner.left() + 10.0, banner.center().y),
            Align2::LEFT_CENTER,
            truncate_text(
                &painter,
                tr(
                    lang,
                    "¿Aplicar el orden por defecto?",
                    "Apply the default order?",
                ),
                small.clone(),
                text_max,
            ),
            small,
            theme.text,
        );
        y += 44.0;
    }

    let modules: Vec<ModuleKind> = if reset_pending {
        ModuleKind::ALL.to_vec()
    } else {
        cfg.effective_modules()
    };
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
            format!("{}. {}", index + 1, module.label(lang)),
            display_font(11.5),
            theme.text,
        );

        if reset_pending {
            let tag_font = body_font((theme.label_size + 1.0).max(9.0));
            painter.text(
                pos2(row.right() - 10.0, row.center().y),
                Align2::RIGHT_CENTER,
                tr(lang, "por defecto", "default"),
                tag_font,
                Theme::fade(theme.muted, 0.85),
            );
            y += 36.0;
            continue;
        }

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

    if !reset_pending {
        let missing: Vec<ModuleKind> = ModuleKind::ALL
            .iter()
            .copied()
            .filter(|module| !modules.contains(module))
            .collect();
        if missing.is_empty() {
            painter.text(
                pos2(left, y + 8.0),
                Align2::LEFT_CENTER,
                tr(
                    lang,
                    "Todas las boxs están añadidas.",
                    "All boxes are added.",
                ),
                small_font.clone(),
                Theme::fade(theme.muted, 0.8),
            );
            y += 24.0;
        } else {
            painter.text(
                pos2(left, y + 8.0),
                Align2::LEFT_CENTER,
                tr(lang, "Añadir box:", "Add box:"),
                small_font.clone(),
                Theme::fade(theme.muted, 0.95),
            );
            y += 20.0;
            let mut x = left;
            for (index, module) in missing.iter().enumerate() {
                let label = module.label(lang);
                let label_w = widgets::text_width(&painter, label, display_font(11.0)) + 22.0;
                if x + label_w > right && x > left {
                    x = left;
                    y += 30.0;
                }
                let rect = Rect::from_min_size(pos2(x, y), vec2(label_w, 26.0));
                if widgets::button(ui, ("set-add", index), rect, label, theme, BtnKind::Chip)
                    .clicked()
                {
                    actions.add_module = Some(*module);
                }
                x += label_w + 6.0;
            }
            y += 32.0;
        }
    }

    y += 4.0;
    painter.text(
        pos2(left, y + 8.0),
        Align2::LEFT_CENTER,
        tr(
            lang,
            "Los cambios se aplican y guardan al instante.",
            "Changes are applied and saved instantly.",
        ),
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
