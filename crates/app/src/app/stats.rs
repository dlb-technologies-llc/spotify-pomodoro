//! The stats screen: today in a sentence, one year as a calendar, and a
//! short list of what that year held.

use chrono::{Datelike, Local};
use iced::widget::{canvas, column, container, row, scrollable, space, text};
use iced::{Alignment, Element, Length, Padding};
use pomodoro_core::stats::format_duration;

use super::ui;
use super::{App, Message};
use crate::ring::{Calendar, Glyph, calendar_height};
use crate::theme::{LIGHT, MEDIUM, size};

const WEEKDAYS: [&str; 7] = [
    "Sundays",
    "Mondays",
    "Tuesdays",
    "Wednesdays",
    "Thursdays",
    "Fridays",
    "Saturdays",
];

/// `9am`, `noon`, `3pm`.
fn hour_name(hour: usize) -> String {
    match hour {
        0 => "midnight".into(),
        12 => "noon".into(),
        1..=11 => format!("{hour}am"),
        _ => format!("{}pm", hour - 12),
    }
}

fn plural(count: u32, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

impl App {
    pub(super) fn stats_view(&self) -> Element<'_, Message> {
        let look = self.screen_look();
        let stats = &self.stats;
        let held = &self.year_stats;
        let today = Local::now().date_naive();
        let this_year = today.year();
        let first_year = stats
            .daily_activity
            .first()
            .map_or(this_year, |day| day.date.year())
            .min(this_year);
        let year = self.year.clamp(first_year, this_year);

        // Today: one number, and a sentence for the rest.
        let now = &stats.today;
        let today_card: Element<'_, Message> = if now.pomodoros == 0 {
            ui::card(
                look,
                column![
                    ui::value(look, "A fresh day"),
                    ui::caption(look, "Nothing yet. Whenever you're ready."),
                ]
                .spacing(2),
            )
        } else {
            ui::card(
                look,
                row![
                    text(format_duration(now.focus_seconds))
                        .size(size::DISPLAY)
                        .font(LIGHT)
                        .color(look.accent),
                    column![
                        ui::value(look, "of focus today"),
                        ui::caption(
                            look,
                            format!(
                                "{}, with {} of rest",
                                plural(now.pomodoros, "session", "sessions"),
                                format_duration(now.break_seconds)
                            )
                        ),
                    ]
                    .spacing(2),
                ]
                .spacing(size::CARD)
                .align_y(Alignment::Center),
            )
        };

        let step = |glyph: Glyph, target: i32| {
            ui::symbol(
                look,
                glyph,
                (first_year..=this_year)
                    .contains(&target)
                    .then_some(Message::Year(target)),
            )
        };
        let picker = row![
            step(Glyph::Left, year - 1),
            text(year.to_string())
                .size(size::HEADING)
                .font(MEDIUM)
                .color(look.text)
                .width(64)
                .center(),
            step(Glyph::Right, year + 1),
        ]
        .align_y(Alignment::Center);

        // The window is the only thing that sets the width here.
        let width = (self.normal_size.width.min(size::PAGE + 2.0 * size::EDGE)
            - 2.0 * size::EDGE
            - 2.0 * size::CARD)
            .max(200.0);
        let calendar = ui::card(
            look,
            column![
                picker,
                canvas(Calendar {
                    days: &stats.daily_activity,
                    cache: self.calendar_cache(year, today, look),
                    year,
                    today,
                    look,
                })
                .width(width)
                .height(calendar_height(width)),
            ]
            .spacing(size::GAP)
            .align_x(Alignment::Center),
        );

        let mut page = column![today_card, calendar]
            .spacing(size::EDGE)
            .max_width(size::PAGE);

        if held.active_days == 0 {
            page = page.push(
                container(ui::caption(
                    look,
                    "Nothing here yet. Whenever you're ready.",
                ))
                .center_x(Length::Fill),
            );
        } else {
            let fact = |label: &'static str, amount: String| -> Element<'_, Message> {
                row![
                    ui::body(look, label),
                    space().width(Length::Fill),
                    ui::value(look, amount)
                ]
                .height(size::FACT)
                .align_y(Alignment::Center)
                .into()
            };
            let mut facts = vec![
                fact("Focus", format_duration(held.focus_seconds)),
                fact("Rest", format_duration(held.break_seconds)),
                fact("Sessions", held.sessions.to_string()),
                fact("Days you showed up", held.active_days.to_string()),
            ];
            // Only worth a line when there is something to say.
            if held.extra_focus_seconds >= 60 {
                facts.push(fact(
                    "Extra time in the flow",
                    format_duration(held.extra_focus_seconds),
                ));
            }
            if held.longest_run > 1 {
                facts.push(fact("Most days in a row", held.longest_run.to_string()));
            }
            page = page.push(ui::card(look, column(facts)));

            if let (Some(hour), Some(day)) = (held.favourite_hour(), held.favourite_weekday()) {
                page = page.push(
                    container(
                        ui::caption(
                            look,
                            format!(
                                "You settle in best around {}, and {} are your favourite.",
                                hour_name(hour),
                                WEEKDAYS[day]
                            ),
                        )
                        .center(),
                    )
                    .center_x(Length::Fill),
                );
            }
        }

        scrollable(
            container(page)
                .center_x(Length::Fill)
                .padding(Padding::from([size::GAP, size::EDGE]).bottom(size::EDGE)),
        )
        .height(Length::Fill)
        .into()
    }
}
