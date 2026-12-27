//! Iconografía vectorial dibujada con el painter de egui (sin fuentes de iconos).

use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};

/// Altavoz con ondas proporcionales al volumen. Si `muted`, dibuja una X en `accent`.
pub fn speaker(
    painter: &Painter,
    center: Pos2,
    size: f32,
    volume: f32,
    muted: bool,
    icon_color: Color32,
    accent: Color32,
) {
    let s = size;
    let p = |x: f32, y: f32| pos2(center.x + x * s, center.y + y * s);

    // Cuerpo trasero del altavoz.
    let body = Rect::from_min_max(p(-0.46, -0.14), p(-0.24, 0.14));
    painter.rect_filled(body, (s * 0.045).max(1.0), icon_color);

    // Cono (polígono convexo).
    painter.add(Shape::convex_polygon(
        vec![p(-0.29, -0.15), p(0.0, -0.43), p(0.0, 0.43), p(-0.29, 0.15)],
        icon_color,
        Stroke::NONE,
    ));

    if muted {
        let stroke = Stroke::new((s * 0.09).max(1.5), accent);
        painter.line_segment([p(0.20, -0.23), p(0.46, 0.23)], stroke);
        painter.line_segment([p(0.20, 0.23), p(0.46, -0.23)], stroke);
        return;
    }

    let waves = if volume > 0.66 {
        2
    } else if volume > 0.005 {
        1
    } else {
        0
    };
    let stroke = Stroke::new((s * 0.08).max(1.4), accent);
    for wave in 0..waves {
        let radius = (0.23 + wave as f32 * 0.185) * s;
        let cx = center.x + 0.01 * s;
        let cy = center.y;
        let spread = 0.72_f32; // ±41°
        let points: Vec<Pos2> = (0..=10)
            .map(|i| {
                let t = i as f32 / 10.0;
                let angle = -spread + 2.0 * spread * t;
                pos2(cx + radius * angle.cos(), cy + radius * angle.sin())
            })
            .collect();
        painter.line(points, stroke);
    }
}

fn fade_alpha(color: Color32, factor: f32) -> Color32 {
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, ((a as f32) * factor.clamp(0.0, 1.0)).round() as u8)
}

/// Icono Wi-Fi con arcos activos según la señal (0–100). `None` = sin señal (atenuado).
pub fn wifi(painter: &Painter, center: Pos2, size: f32, signal: Option<u8>, color: Color32) {
    let s = size;
    let base = pos2(center.x, center.y + 0.34 * s);
    let level = signal.unwrap_or(0);
    let arcs = if signal.is_none() {
        0
    } else if level < 34 {
        1
    } else if level < 67 {
        2
    } else {
        3
    };
    let dim = fade_alpha(color, 0.22);
    let stroke_width = (s * 0.10).max(1.5);
    for i in 0..3 {
        let radius = (0.28 + i as f32 * 0.22) * s;
        let active = i < arcs;
        let points: Vec<Pos2> = (0..=12)
            .map(|step| {
                let angle = (-135.0 + 90.0 * step as f32 / 12.0).to_radians();
                pos2(base.x + radius * angle.cos(), base.y + radius * angle.sin())
            })
            .collect();
        painter.line(
            points,
            Stroke::new(stroke_width, if active { color } else { dim }),
        );
    }
    painter.circle_filled(
        base,
        (s * 0.085).max(1.4),
        if arcs > 0 { color } else { dim },
    );
}

/// Icono Ethernet: monitor/plug minimalista.
pub fn ethernet(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let s = size;
    let p = |x: f32, y: f32| pos2(center.x + x * s, center.y + y * s);
    let stroke = Stroke::new((s * 0.09).max(1.5), color);
    painter.rect_stroke(
        Rect::from_min_max(p(-0.34, -0.30), p(0.34, 0.18)),
        (s * 0.07).max(1.0),
        stroke,
        StrokeKind::Inside,
    );
    painter.line_segment([p(0.0, 0.18), p(0.0, 0.32)], stroke);
    painter.line_segment([p(-0.20, 0.32), p(0.20, 0.32)], stroke);
    for x in [-0.17, 0.0, 0.17] {
        painter.line_segment([p(x, -0.10), p(x, 0.02)], stroke);
    }
}

/// Icono de nota musical.
pub fn note(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let s = size;
    let p = |x: f32, y: f32| pos2(center.x + x * s, center.y + y * s);
    let stroke = Stroke::new((s * 0.095).max(1.5), color);
    painter.line_segment([p(-0.20, 0.26), p(-0.20, -0.30)], stroke);
    painter.line_segment([p(0.22, 0.20), p(0.22, -0.36)], stroke);
    painter.line_segment([p(-0.20, -0.30), p(0.22, -0.36)], stroke);
    painter.circle_filled(p(-0.31, 0.30), s * 0.12, color);
    painter.circle_filled(p(0.11, 0.24), s * 0.12, color);
}

/// Icono de controles deslizantes (perfiles/ajustes).
pub fn sliders(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let s = size;
    let p = |x: f32, y: f32| pos2(center.x + x * s, center.y + y * s);
    let stroke = Stroke::new((s * 0.085).max(1.4), color);
    for (y, knob_x) in [(-0.26, -0.12), (0.0, 0.18), (0.26, -0.04)] {
        painter.line_segment([p(-0.36, y), p(0.36, y)], stroke);
        painter.circle_filled(p(knob_x, y), s * 0.105, color);
    }
}

pub fn close(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let s = size * 0.5;
    let stroke = Stroke::new((size * 0.10).max(1.4), color);
    painter.line_segment(
        [
            pos2(center.x - s, center.y - s),
            pos2(center.x + s, center.y + s),
        ],
        stroke,
    );
    painter.line_segment(
        [
            pos2(center.x - s, center.y + s),
            pos2(center.x + s, center.y - s),
        ],
        stroke,
    );
}

pub fn play_pause(painter: &Painter, center: Pos2, size: f32, playing: bool, color: Color32) {
    let s = size;
    if playing {
        let bar_w = s * 0.20;
        let bar_h = s * 0.78;
        for dx in [-s * 0.20, s * 0.20] {
            let rect = Rect::from_min_size(
                pos2(center.x + dx - bar_w * 0.5, center.y - bar_h * 0.5),
                vec2(bar_w, bar_h),
            );
            painter.rect_filled(rect, (s * 0.06).max(1.0), color);
        }
    } else {
        painter.add(Shape::convex_polygon(
            vec![
                pos2(center.x - s * 0.28, center.y - s * 0.42),
                pos2(center.x + s * 0.42, center.y),
                pos2(center.x - s * 0.28, center.y + s * 0.42),
            ],
            color,
            Stroke::NONE,
        ));
    }
}

pub fn skip(painter: &Painter, center: Pos2, size: f32, next: bool, color: Color32) {
    let s = size;
    let dir = if next { 1.0 } else { -1.0 };
    let tri = |offset: f32| {
        vec![
            pos2(center.x + offset - dir * s * 0.26, center.y - s * 0.34),
            pos2(center.x + offset + dir * s * 0.24, center.y),
            pos2(center.x + offset - dir * s * 0.26, center.y + s * 0.34),
        ]
    };
    painter.add(Shape::convex_polygon(
        tri(-dir * s * 0.10),
        color,
        Stroke::NONE,
    ));
    painter.add(Shape::convex_polygon(
        tri(dir * s * 0.22),
        color,
        Stroke::NONE,
    ));
    let bar_x = center.x + dir * s * 0.42;
    let bar = Rect::from_min_size(
        pos2(bar_x - s * 0.055, center.y - s * 0.36),
        vec2(s * 0.11, s * 0.72),
    );
    painter.rect_filled(bar, s * 0.04, color);
}

pub fn chevron(painter: &Painter, center: Pos2, size: f32, right: bool, color: Color32) {
    let dir = if right { 1.0 } else { -1.0 };
    let stroke = Stroke::new((size * 0.14).max(1.5), color);
    painter.line_segment(
        [
            pos2(center.x - dir * size * 0.22, center.y - size * 0.38),
            pos2(center.x + dir * size * 0.22, center.y),
        ],
        stroke,
    );
    painter.line_segment(
        [
            pos2(center.x + dir * size * 0.22, center.y),
            pos2(center.x - dir * size * 0.22, center.y + size * 0.38),
        ],
        stroke,
    );
}

pub fn trash(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let s = size;
    let stroke = Stroke::new((s * 0.09).max(1.3), color);
    let p = |x: f32, y: f32| pos2(center.x + x * s, center.y + y * s);
    painter.line_segment([p(-0.36, -0.24), p(0.36, -0.24)], stroke);
    painter.line_segment([p(-0.14, -0.24), p(-0.10, -0.36)], stroke);
    painter.line_segment([p(0.14, -0.24), p(0.10, -0.36)], stroke);
    painter.line_segment([p(-0.10, -0.36), p(0.10, -0.36)], stroke);
    let body = Rect::from_min_max(p(-0.26, -0.16), p(0.26, 0.36));
    painter.rect_stroke(body, s * 0.06, stroke, StrokeKind::Inside);
    for x in [-0.10, 0.10] {
        painter.line_segment([p(x, -0.02), p(x, 0.22)], stroke);
    }
}

/// Icono de chincheta ("pin"): relleno cuando el panel está anclado, contorno si no.
pub fn pin(painter: &Painter, center: Pos2, size: f32, filled: bool, color: Color32) {
    let s = size;
    let p = |x: f32, y: f32| pos2(center.x + x * s, center.y + y * s);
    let stroke_w = (s * 0.085).max(1.4);
    let head = Rect::from_min_max(p(-0.40, -0.44), p(0.40, -0.26));
    let body = vec![
        p(-0.17, -0.26),
        p(0.17, -0.26),
        p(0.36, 0.16),
        p(-0.36, 0.16),
    ];
    if filled {
        painter.rect_filled(head, s * 0.06, color);
        painter.add(Shape::convex_polygon(body, color, Stroke::NONE));
    } else {
        painter.rect_stroke(
            head,
            s * 0.06,
            Stroke::new(stroke_w, color),
            StrokeKind::Inside,
        );
        let mut outline = body.clone();
        outline.push(body[0]);
        painter.line(outline, Stroke::new(stroke_w, color));
    }
    painter.line_segment([p(0.0, 0.16), p(0.0, 0.46)], Stroke::new(stroke_w, color));
}
