//! Panel de calendario mensual minimalista (semana de lunes a domingo).

use chrono::{Datelike, NaiveDate};
use eframe::egui::{Align2, Rect, Ui, pos2, vec2};

use crate::i18n::{Lang, tr};
use crate::ui::icons;
use crate::ui::panels;
use crate::ui::theme::{Theme, display_font};
use crate::ui::widgets::{self, BtnKind};

const MONTHS_ES: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];
const MONTHS_EN: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const WEEKDAYS_ES: [&str; 7] = [
    "lunes",
    "martes",
    "miércoles",
    "jueves",
    "viernes",
    "sábado",
    "domingo",
];
const WEEKDAYS_EN: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
const WEEKDAYS_SHORT_ES: [&str; 7] = ["L", "M", "X", "J", "V", "S", "D"];
const WEEKDAYS_SHORT_EN: [&str; 7] = ["M", "T", "W", "T", "F", "S", "S"];

#[derive(Debug, Default)]
pub struct CalendarActions {
    pub prev_month: bool,
    pub next_month: bool,
    pub go_today: bool,
}

pub fn month_title(year: i32, month: u32, lang: Lang) -> String {
    let index = month.clamp(1, 12) as usize - 1;
    match lang {
        Lang::Es => format!("{} {}", capitalize(MONTHS_ES[index]), year),
        Lang::En => format!("{} {}", MONTHS_EN[index], year),
    }
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    match (
        NaiveDate::from_ymd_opt(next_year, next_month, 1),
        NaiveDate::from_ymd_opt(year, month, 1),
    ) {
        (Some(next), Some(first)) => (next - first).num_days() as u32,
        _ => 30,
    }
}

pub fn show(
    ui: &mut Ui,
    panel_rect: Rect,
    theme: &Theme,
    lang: Lang,
    today: NaiveDate,
    shown_year: i32,
    shown_month: u32,
) -> (bool, CalendarActions) {
    let weekday_index = today.weekday().num_days_from_monday() as usize;
    let month_index = today.month0() as usize;
    let subtitle = match lang {
        Lang::Es => format!(
            "{}, {} de {} de {}",
            capitalize(WEEKDAYS_ES[weekday_index]),
            today.day(),
            MONTHS_ES[month_index],
            today.year()
        ),
        Lang::En => format!(
            "{}, {} {} {}",
            WEEKDAYS_EN[weekday_index],
            MONTHS_EN[month_index],
            today.day(),
            today.year()
        ),
    };
    let (close, content) = panels::shell(
        ui,
        panel_rect,
        theme,
        tr(lang, "Calendario", "Calendar"),
        &subtitle,
    );
    let actions = draw_body(ui, content, theme, lang, today, shown_year, shown_month);
    (close, actions)
}

/// Dibuja solo la cuadrícula del calendario (navegación, cabecera de días y días)
/// dentro de `content`. La usan el panel clásico y la ficha de la caja Reloj.
pub fn draw_body(
    ui: &mut Ui,
    content: Rect,
    theme: &Theme,
    lang: Lang,
    today: NaiveDate,
    shown_year: i32,
    shown_month: u32,
) -> CalendarActions {
    let mut actions = CalendarActions::default();
    let painter = ui.painter().clone();

    let grid_w = content.width().min(448.0);
    let grid_left = content.center().x - grid_w * 0.5;
    let col_w = grid_w / 7.0;

    // --- Barra de navegación -------------------------------------------------
    let mut y = content.top();
    let prev_rect = Rect::from_min_size(pos2(grid_left, y), vec2(30.0, 28.0));
    let next_rect = Rect::from_min_size(pos2(grid_left + 34.0, y), vec2(30.0, 28.0));
    let prev = widgets::button(ui, "cal-prev", prev_rect, "", theme, BtnKind::Ghost);
    let next = widgets::button(ui, "cal-next", next_rect, "", theme, BtnKind::Ghost);
    let hover_prev = ui.input(|i| i.pointer.hover_pos().is_some_and(|p| prev_rect.contains(p)));
    let hover_next = ui.input(|i| i.pointer.hover_pos().is_some_and(|p| next_rect.contains(p)));
    icons::chevron(
        ui.painter(),
        prev_rect.center(),
        11.0,
        false,
        if hover_prev { theme.text } else { theme.muted },
    );
    icons::chevron(
        ui.painter(),
        next_rect.center(),
        11.0,
        true,
        if hover_next { theme.text } else { theme.muted },
    );
    actions.prev_month = prev.clicked();
    actions.next_month = next.clicked();

    painter.text(
        pos2(grid_left + 78.0, y + 14.0),
        Align2::LEFT_CENTER,
        month_title(shown_year, shown_month, lang),
        display_font(15.0),
        theme.text,
    );

    let today_rect = Rect::from_min_size(pos2(grid_left + grid_w - 58.0, y), vec2(58.0, 26.0));
    let today_btn = widgets::button(
        ui,
        "cal-today",
        today_rect,
        tr(lang, "Hoy", "Today"),
        theme,
        BtnKind::Chip,
    );
    actions.go_today = today_btn.clicked();

    // --- Cabecera de días de la semana --------------------------------------
    y += 34.0;
    let weekday_font = display_font((theme.label_size + 0.5).max(9.0));
    let weekday_short = match lang {
        Lang::Es => WEEKDAYS_SHORT_ES,
        Lang::En => WEEKDAYS_SHORT_EN,
    };
    for (col, label) in weekday_short.iter().enumerate() {
        let x = grid_left + col_w * (col as f32 + 0.5);
        painter.text(
            pos2(x, y + 8.0),
            Align2::CENTER_CENTER,
            *label,
            weekday_font.clone(),
            if col >= 5 {
                Theme::fade(theme.muted, 0.70)
            } else {
                Theme::fade(theme.muted, 0.95)
            },
        );
    }
    y += 20.0;

    // --- Matriz de días ------------------------------------------------------
    let Some(first_day) = NaiveDate::from_ymd_opt(shown_year, shown_month, 1) else {
        return actions;
    };
    let offset = first_day.weekday().num_days_from_monday();
    let days = days_in_month(shown_year, shown_month);
    let rows = ((offset + days).div_ceil(7)).clamp(4, 6);
    let cell_h = ((content.bottom() - y) / rows as f32).clamp(24.0, 38.0);
    let day_font = display_font((theme.clock_size * 0.52).clamp(12.0, 15.0));
    let today_serial = today.num_days_from_ce();

    for day in 1..=days {
        let index = offset + day - 1;
        let col = (index % 7) as usize;
        let row = (index / 7) as usize;
        let cx = grid_left + col_w * (col as f32 + 0.5);
        let cy = y + cell_h * (row as f32 + 0.5);
        let date_serial = NaiveDate::from_ymd_opt(shown_year, shown_month, day)
            .map(|d| d.num_days_from_ce())
            .unwrap_or(-1);
        let is_today = date_serial == today_serial;

        if is_today {
            let center = pos2(cx, cy);
            painter.circle_filled(
                center,
                cell_h.min(col_w) * 0.40,
                Theme::fade(theme.accent, 0.22),
            );
            painter.circle_stroke(
                center,
                cell_h.min(col_w) * 0.40,
                eframe::egui::Stroke::new(1.2, Theme::fade(theme.accent, 0.85)),
            );
        }
        let color = if is_today {
            theme.accent
        } else if col >= 5 {
            Theme::fade(theme.muted, 0.80)
        } else {
            theme.text
        };
        painter.text(
            pos2(cx, cy),
            Align2::CENTER_CENTER,
            day.to_string(),
            day_font.clone(),
            color,
        );
    }

    actions
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn month_lengths_and_titles() {
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2026, 2), 28);
        assert_eq!(days_in_month(2026, 12), 31);
        assert_eq!(month_title(2026, 12, Lang::Es), "Diciembre 2026");
        assert_eq!(month_title(2026, 12, Lang::En), "December 2026");
    }
}
