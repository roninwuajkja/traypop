//! Panel multimedia compacto: título/artista y controles anterior/play/next.

use eframe::egui::{Align2, Id, Rect, Sense, Stroke, Ui, pos2, vec2};

use crate::i18n::{Lang, tr};
use crate::state::MediaSnapshot;
use crate::ui::icons;
use crate::ui::panels;
use crate::ui::theme::{Theme, body_font, display_font};
use crate::ui::widgets::truncate_text;

#[derive(Debug, Default)]
pub struct MediaActions {
    pub previous: bool,
    pub play_pause: bool,
    pub next: bool,
}

pub fn show(
    ui: &mut Ui,
    panel_rect: Rect,
    theme: &Theme,
    lang: Lang,
    snapshot: &MediaSnapshot,
) -> (bool, MediaActions) {
    let mut actions = MediaActions::default();
    let subtitle = if snapshot.available {
        let state = if snapshot.playing {
            tr(lang, "Reproduciendo", "Playing")
        } else {
            tr(lang, "En pausa", "Paused")
        };
        if snapshot.source_app.is_empty() {
            format!("Windows Media Session · {state}")
        } else {
            format!("{} · {state}", snapshot.source_app)
        }
    } else {
        "Windows Media Session".to_owned()
    };
    let (close, content) = panels::shell(
        ui,
        panel_rect,
        theme,
        tr(lang, "Multimedia", "Media"),
        &subtitle,
    );
    let painter = ui.painter().clone();

    if !snapshot.available {
        painter.text(
            content.center(),
            Align2::CENTER_CENTER,
            tr(
                lang,
                "No hay ninguna sesión de medios activa",
                "No active media session",
            ),
            body_font(12.0),
            Theme::fade(theme.muted, 0.85),
        );
        return (close, actions);
    }

    let cx = content.center().x;
    let title_font = display_font((theme.clock_size * 0.72).clamp(16.0, 21.0));
    let artist_font = body_font(12.5);
    let meta_font = body_font((theme.label_size + 1.5).max(9.5));
    let max_text = content.width() - 60.0;

    painter.text(
        pos2(cx, content.top() + 16.0),
        Align2::CENTER_CENTER,
        truncate_text(&painter, &snapshot.title, title_font.clone(), max_text),
        title_font,
        theme.text,
    );
    let artist = if snapshot.artist.is_empty() {
        tr(lang, "Artista desconocido", "Unknown artist")
    } else {
        snapshot.artist.as_str()
    };
    painter.text(
        pos2(cx, content.top() + 40.0),
        Align2::CENTER_CENTER,
        truncate_text(&painter, artist, artist_font.clone(), max_text),
        artist_font,
        Theme::fade(theme.muted, 0.95),
    );
    if !snapshot.album.is_empty() {
        painter.text(
            pos2(cx, content.top() + 58.0),
            Align2::CENTER_CENTER,
            truncate_text(&painter, &snapshot.album, meta_font.clone(), max_text),
            meta_font.clone(),
            Theme::fade(theme.muted, 0.75),
        );
    }

    let controls_y = content.bottom() - 44.0;
    let main_radius = 26.0;
    let side_radius = 21.0;
    let spacing = 66.0;

    // Anterior
    if circle_button(
        ui,
        "media-prev",
        pos2(cx - spacing, controls_y),
        side_radius,
        theme,
        false,
        snapshot.can_previous,
    ) {
        actions.previous = true;
    }
    icons::skip(
        ui.painter(),
        pos2(cx - spacing, controls_y),
        17.0,
        false,
        if snapshot.can_previous {
            theme.text
        } else {
            Theme::fade(theme.muted, 0.45)
        },
    );

    // Play / Pausa
    if circle_button(
        ui,
        "media-play",
        pos2(cx, controls_y),
        main_radius,
        theme,
        true,
        snapshot.can_play_pause,
    ) {
        actions.play_pause = true;
    }
    icons::play_pause(
        ui.painter(),
        pos2(cx, controls_y),
        19.0,
        snapshot.playing,
        if snapshot.can_play_pause {
            theme.background
        } else {
            Theme::fade(theme.background, 0.6)
        },
    );

    // Siguiente
    if circle_button(
        ui,
        "media-next",
        pos2(cx + spacing, controls_y),
        side_radius,
        theme,
        false,
        snapshot.can_next,
    ) {
        actions.next = true;
    }
    icons::skip(
        ui.painter(),
        pos2(cx + spacing, controls_y),
        17.0,
        true,
        if snapshot.can_next {
            theme.text
        } else {
            Theme::fade(theme.muted, 0.45)
        },
    );

    (close, actions)
}

fn circle_button(
    ui: &mut Ui,
    id_source: &'static str,
    center: eframe::egui::Pos2,
    radius: f32,
    theme: &Theme,
    primary: bool,
    enabled: bool,
) -> bool {
    let rect = Rect::from_center_size(center, vec2(radius * 2.0, radius * 2.0));
    let response = ui.interact(rect, Id::unique(("tr-media", id_source)), Sense::click());
    let hovered = ui.input(|i| i.pointer.hover_pos().is_some_and(|p| rect.contains(p)));
    let painter = ui.painter();
    if primary {
        let fill = if !enabled {
            Theme::fade(theme.accent, 0.35)
        } else if hovered {
            theme.accent
        } else {
            Theme::fade(theme.accent, 0.88)
        };
        painter.circle_filled(center, radius, fill);
    } else {
        let fill = if !enabled {
            Theme::with_alpha(theme.text, 0.03)
        } else if hovered {
            Theme::with_alpha(theme.text, 0.14)
        } else {
            Theme::with_alpha(theme.text, 0.07)
        };
        painter.circle_filled(center, radius, fill);
        painter.circle_stroke(
            center,
            radius - 0.5,
            Stroke::new(
                1.0,
                Theme::with_alpha(theme.text, if enabled { 0.10 } else { 0.04 }),
            ),
        );
    }
    enabled && response.clicked()
}
