//! The stats screen: today at a glance, then one year to look back over.

use chrono::{Datelike, Local};
use iced::widget::{button, canvas, column, container, row, scrollable, space, text};
use iced::{Alignment, Element, Length, Padding};
use pomodoro_core::stats::format_duration;

use super::{App, Message};
use crate::ring::{Calendar, Hours, calendar_height};
use crate::theme::{Look, MONO, MONO_LIGHT, size};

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

/// A big number with a caption under it.
fn tile<'a>(look: Look, value: String, caption: &'a str) -> Element<'a, Message> {
    container(
        column![
            text(value).size(22).font(MONO_LIGHT).color(look.text),
            text(caption).size(size::SMALL).color(look.muted),
        ]
        .spacing(4),
    )
    .padding([12.0, size::CARD])
    .width(Length::Fill)
    .style(look.panel())
    .into()
}

fn heading<'a>(look: Look, title: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    container(text(title).size(size::SMALL).color(look.muted))
        .padding([0.0, size::CARD])
        .into()
}

impl App {
    pub(super) fn stats_view(&self) -> Element<'_, Message> {
        let look = self.look();
        let stats = &self.stats;
        let year_stats = &self.year_stats;
        let today = Local::now().date_naive();
        let this_year = today.year();
        let first_year = stats
            .daily_activity
            .first()
            .map_or(this_year, |day| day.date.year())
            .min(this_year);
        let year = self.year.clamp(first_year, this_year);
        let gap = size::ROW;

        let today_tiles = column![
            heading(look, "Today"),
            row![
                tile(look, stats.today.pomodoros.to_string(), "sessions"),
                tile(look, format_duration(stats.today.focus_seconds), "of focus"),
                tile(look, format_duration(stats.today.break_seconds), "of rest"),
            ]
            .spacing(gap),
        ]
        .spacing(8);

        let arrow = |label: &'static str, target: i32| {
            button(
                text(label)
                    .size(17)
                    .center()
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
            .padding(0)
            .width(size::CONTROL)
            .height(size::CONTROL)
            .style(look.chip(false))
            .on_press_maybe(
                (first_year..=this_year)
                    .contains(&target)
                    .then_some(Message::Year(target)),
            )
        };
        let picker = row![
            arrow("\u{2039}", year - 1),
            text(year.to_string()).size(18).font(MONO).color(look.text),
            arrow("\u{203A}", year + 1),
        ]
        .spacing(14)
        .align_y(Alignment::Center);

        // The window is the only thing that sets the width here.
        let width = (self.normal_size.width.min(560.0 + 2.0 * size::EDGE)
            - 2.0 * size::EDGE
            - 2.0 * size::CARD)
            .max(200.0);
        let note = match (year_stats.active_days, stats.current_streak) {
            (0, _) => "Nothing here yet. Whenever you're ready.".to_string(),
            (_, streak) if year == this_year && streak > 1 => {
                format!("{streak} days in a row. Lovely.")
            }
            (1, _) => "You showed up on 1 day.".to_string(),
            (days, _) => format!("You showed up on {days} days."),
        };
        let calendar = container(
            column![
                picker,
                canvas(Calendar {
                    days: stats.daily_activity.clone(),
                    year,
                    today,
                    look,
                })
                .width(width)
                .height(calendar_height(width)),
                text(note).size(13).color(look.text),
            ]
            .spacing(12)
            .align_x(Alignment::Center),
        )
        .padding(size::CARD)
        .width(Length::Fill)
        .style(look.panel());

        let mut page = column![
            today_tiles,
            column![heading(look, "Your year"), calendar].spacing(8)
        ]
        .spacing(size::EDGE)
        .max_width(560);

        if year_stats.active_days > 0 {
            page = page.push(
                column![
                    row![
                        tile(look, year_stats.sessions.to_string(), "sessions"),
                        tile(look, format_duration(year_stats.focus_seconds), "of focus"),
                        tile(look, format_duration(year_stats.break_seconds), "of rest"),
                    ]
                    .spacing(gap),
                    row![
                        tile(
                            look,
                            format_duration(year_stats.extra_focus_seconds),
                            "extra, in the flow"
                        ),
                        tile(
                            look,
                            format_duration(year_stats.longest_focus_seconds),
                            "longest focus"
                        ),
                        tile(look, year_stats.longest_run.to_string(), "days in a row"),
                    ]
                    .spacing(gap),
                ]
                .spacing(gap),
            );

            let rhythm = match (year_stats.favourite_hour(), year_stats.favourite_weekday()) {
                (Some(hour), Some(day)) => format!(
                    "You settle in best around {}, and {} are your favourite.",
                    hour_name(hour),
                    WEEKDAYS[day]
                ),
                _ => String::new(),
            };
            let chart_width = width;
            page = page.push(
                column![
                    heading(look, "When you focus"),
                    container(
                        column![
                            canvas(Hours {
                                seconds: year_stats.by_hour,
                                look,
                            })
                            .width(chart_width)
                            .height(84),
                            text(rhythm).size(13).color(look.text),
                        ]
                        .spacing(12)
                        .align_x(Alignment::Center),
                    )
                    .padding(size::CARD)
                    .width(Length::Fill)
                    .style(look.panel()),
                ]
                .spacing(8),
            );
        }
        page = page.push(space().height(0));

        scrollable(
            container(page)
                .center_x(Length::Fill)
                .padding(Padding::from([8.0, size::EDGE]).bottom(size::EDGE)),
        )
        .height(Length::Fill)
        .into()
    }
}
