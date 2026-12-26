//! Tokens visuales derivados del TOML y carga de tipografía nativa (Segoe UI).

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId};

use crate::config::{ThemeConfig, parse_hex_rgba};

/// Familia de egui para titulares y cifras (Semibold / display configurable).
pub const DISPLAY_FAMILY: &str = "tr-display";
const BODY_FONT_KEY: &str = "tr-body-font";
const DISPLAY_FONT_KEY: &str = "tr-display-font";

#[derive(Debug, Clone)]
pub struct Theme {
    pub background: Color32,
    pub acrylic_wash: f32,
    pub panel_opacity: f32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub border: Color32,
    pub surface_hover: Color32,
    pub corner_radius: f32,
    pub clock_size: f32,
    pub date_size: f32,
    pub volume_size: f32,
    pub label_size: f32,
    pub padding_x: f32,
    pub padding_y: f32,
    pub module_gap: f32,
}

impl Theme {
    pub fn from_config(cfg: &ThemeConfig) -> Self {
        let fallback = Self::from_defaults();
        Self {
            background: parse_color_or(&cfg.background, fallback.background),
            acrylic_wash: cfg.acrylic_wash.clamp(0.0, 1.0),
            panel_opacity: cfg.panel_opacity.clamp(0.0, 1.0),
            text: parse_color_or(&cfg.text, fallback.text),
            muted: parse_color_or(&cfg.muted, fallback.muted),
            accent: parse_color_or(&cfg.accent, fallback.accent),
            border: parse_color_or(&cfg.border, fallback.border),
            surface_hover: parse_color_or(&cfg.surface_hover, fallback.surface_hover),
            corner_radius: cfg.corner_radius.max(0.0),
            clock_size: cfg.clock_size.max(1.0),
            date_size: cfg.date_size.max(1.0),
            volume_size: cfg.volume_size.max(1.0),
            label_size: cfg.label_size.max(1.0),
            padding_x: cfg.padding_x.max(0.0),
            padding_y: cfg.padding_y.max(0.0),
            module_gap: cfg.module_gap.max(0.0),
        }
    }

    fn from_defaults() -> Self {
        let defaults = ThemeConfig::default();
        Self {
            background: parse_color_or(&defaults.background, Color32::from_rgb(8, 11, 16)),
            acrylic_wash: defaults.acrylic_wash,
            panel_opacity: defaults.panel_opacity,
            text: parse_color_or(&defaults.text, Color32::WHITE),
            muted: parse_color_or(&defaults.muted, Color32::GRAY),
            accent: parse_color_or(&defaults.accent, Color32::LIGHT_BLUE),
            border: parse_color_or(&defaults.border, Color32::from_white_alpha(31)),
            surface_hover: parse_color_or(&defaults.surface_hover, Color32::from_white_alpha(13)),
            corner_radius: defaults.corner_radius,
            clock_size: defaults.clock_size,
            date_size: defaults.date_size,
            volume_size: defaults.volume_size,
            label_size: defaults.label_size,
            padding_x: defaults.padding_x,
            padding_y: defaults.padding_y,
            module_gap: defaults.module_gap,
        }
    }

    /// Sustituye el alfa del color conservando su tinte RGB sin premultiplicar.
    pub fn with_alpha(color: Color32, alpha: f32) -> Color32 {
        let [r, g, b, _] = color.to_srgba_unmultiplied();
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        Color32::from_rgba_unmultiplied(r, g, b, a)
    }

    /// Multiplica el alfa existente del color por `factor` (0..=1).
    pub fn fade(color: Color32, factor: f32) -> Color32 {
        let [r, g, b, base_a] = color.to_srgba_unmultiplied();
        let a = ((base_a as f32) * factor.clamp(0.0, 1.0)).round() as u8;
        Color32::from_rgba_unmultiplied(r, g, b, a)
    }

    /// Relleno del panel: velo sobre el acrílico nativo o alfa RGBA real sin él.
    pub fn panel_fill(&self, acrylic_active: bool) -> Color32 {
        let base_alpha = self.background.a() as f32 / 255.0;
        let layer = if acrylic_active {
            self.acrylic_wash
        } else {
            self.panel_opacity
        };
        Self::with_alpha(self.background, base_alpha * layer)
    }

    /// Radio efectivo del panel. Con acrílico nativo la silueta la define DWM
    /// (≈ 8 px lógicos o esquinas rectas); sin acrílico se usa el valor del TOML.
    pub fn effective_corner_radius(&self, acrylic_active: bool) -> f32 {
        if !acrylic_active {
            self.corner_radius
        } else if self.corner_radius < 2.0 {
            0.0
        } else {
            8.0
        }
    }

    /// Radio interior para los fondos de hover de cada módulo, concéntrico con el panel.
    pub fn module_radius_for(&self, panel_radius: f32) -> CornerRadius {
        if panel_radius < 2.0 {
            CornerRadius::ZERO
        } else {
            CornerRadius::same((panel_radius - 5.5).max(4.0).round().clamp(0.0, 255.0) as u8)
        }
    }

    pub fn panel_radius_for(&self, panel_radius: f32) -> CornerRadius {
        CornerRadius::same(panel_radius.round().clamp(0.0, 255.0) as u8)
    }
}

pub fn display_family() -> FontFamily {
    FontFamily::Name(DISPLAY_FAMILY.into())
}

pub fn display_font(size: f32) -> FontId {
    FontId::new(size, display_family())
}

pub fn body_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

fn parse_color_or(input: &str, fallback: Color32) -> Color32 {
    match parse_hex_rgba(input) {
        Ok([r, g, b, a]) => Color32::from_rgba_unmultiplied(r, g, b, a),
        Err(_) => fallback,
    }
}

/// Instala las tipografías configuradas (`theme.font_body` / `theme.font_display`)
/// manteniendo las fuentes de egui como fallback. Presets disponibles:
/// `segoe`, `segoe-semibold`, `cascadia`, `cascadia-mono`, `consolas`, `consolas-bold`,
/// `default`, o una ruta directa a un `.ttf`/`.otf`.
pub fn install_fonts(ctx: &egui::Context, cfg: &ThemeConfig) {
    let mut fonts = FontDefinitions::default();

    let fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let mut body = Vec::new();
    if let Some(name) = load_font_spec(&mut fonts, BODY_FONT_KEY, &cfg.font_body) {
        body.push(name);
    }
    body.extend(fallback.iter().cloned());

    let mut display = Vec::new();
    if let Some(name) = load_font_spec(&mut fonts, DISPLAY_FONT_KEY, &cfg.font_display) {
        display.push(name);
    }
    // Si el display no carga, cae al cuerpo (que ya empieza por la fuente de texto).
    display.extend(body.iter().cloned());

    fonts.families.insert(FontFamily::Proportional, body);
    fonts.families.insert(display_family(), display);
    ctx.set_fonts(fonts);

    // La app pinta todo a mano; evitamos que el estilo por defecto introduzca fondos.
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_fill = Color32::TRANSPARENT;
    ctx.set_visuals(visuals);
}

fn load_font_spec(fonts: &mut FontDefinitions, key: &str, spec: &str) -> Option<String> {
    let path = resolve_font_spec(spec)?;
    let bytes = std::fs::read(&path).ok()?;
    fonts
        .font_data
        .insert(key.to_owned(), Arc::new(FontData::from_owned(bytes)));
    Some(key.to_owned())
}

fn resolve_font_spec(spec: &str) -> Option<PathBuf> {
    let trimmed = spec.trim();
    let lower = trimmed.to_lowercase();
    let windir = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let fonts_dir = windir.join("Fonts");

    let file = match lower.as_str() {
        "default" | "egui" | "builtin" => return None,
        "segoe" => Some("segoeui.ttf"),
        "segoe-semibold" | "segoe-sb" => Some("seguisb.ttf"),
        "cascadia" => Some("CascadiaCode.ttf"),
        "cascadia-mono" => Some("CascadiaMono.ttf"),
        "consolas" => Some("consola.ttf"),
        "consolas-bold" => Some("consolab.ttf"),
        _ => None,
    };
    if let Some(file) = file {
        let candidate = fonts_dir.join(file);
        if candidate.exists() {
            return Some(candidate);
        }
        return None;
    }

    // Ruta explícita a un .ttf/.otf (absoluta o relativa al directorio de trabajo).
    let explicit = PathBuf::from(trimmed);
    let candidate: PathBuf = if explicit.is_absolute() {
        explicit
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(explicit)
    };
    candidate.is_file().then_some(candidate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_alpha_helpers() {
        let c = Color32::from_rgb(10, 20, 30);
        let half = Theme::with_alpha(c, 0.5);
        assert_eq!(half.to_srgba_unmultiplied(), [10, 20, 30, 128]);
        let faded = Theme::fade(Color32::from_rgba_unmultiplied(10, 20, 20, 100), 0.5);
        assert_eq!(faded.to_srgba_unmultiplied(), [10, 20, 20, 50]);
    }

    #[test]
    fn fallback_colors_keep_working() {
        let cfg = ThemeConfig {
            accent: "no-es-un-color".to_owned(),
            ..ThemeConfig::default()
        };
        let theme = Theme::from_config(&cfg);
        assert_eq!(theme.accent, Theme::from_defaults().accent);
    }
}
