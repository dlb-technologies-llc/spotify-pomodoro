//! The stats screen: today at a glance, and one year as a calendar.

use chrono::{Datelike, Local};
use iced::widget::{button, canvas, column, container, row, scrollable, space, text};
use iced::{Alignment, Element, Length};
use pomodoro_core::stats::format_duration;

use super::{App, Message, Screen};
use crate::ring::{Calendar, calendar_height};
use crate::theme::{Look, MONO, MONO_LIGHT};

/// A big number with a caption under it.
fn tile<'a>(look: Look, value: String, caption: &'a str) -> Element<'a, Message> {
    container(
        column![
            text(value).size(24).font(MONO_LIGHT).color(look.text),
            text(caption).size(12).color(look.muted),
        ]
        .spacing(4),
    )
    .padding(14)
    .width(Length::Fill)
    .style(look.panel())
    .into()
}

impl App {
    pub(super) fn stats_view(&self) -> Element<'_, Message> {
        let look = self.look();
        let stats = &self.stats;
        let today = Local::now().date_naive();
        let this_year = today.year();
        let first_year = stats
            .daily_activity
            .first()
            .map_or(this_year, |day| day.date.year())
            .min(this_year);
        let year = self.year.clamp(first_year, this_year);

        let header = row![
            text("Stats").size(22).color(look.text),
            space().width(Length::Fill),
            button(text("Done").size(13))
                .padding([8, 14])
                .style(look.chip(false))
                .on_press(Message::Go(Screen::Timer)),
        ]
        .align_y(Alignment::Center);

        let today_tiles = column![
            text("TODAY").size(12).color(look.muted),
            row![
                tile(look, stats.today.pomodoros.to_string(), "sessions"),
                tile(look, format_duration(stats.today.focus_seconds), "of focus"),
            ]
            .spacing(10),
        ]
        .spacing(8);

        // Totals for the chosen year, from the same days the calendar draws.
        let in_year = stats
            .daily_activity
            .iter()
            .filter(|day| day.date.year() == year);
        let (sessions, seconds, days) =
            in_year.fold((0, 0, 0), |(sessions, seconds, days), day| {
                (sessions + day.count, seconds + day.focus_seconds, days + 1)
            });

        let arrow = |label: &'static str, target: i32| {
            button(text(label).size(16).center().width(Length::Fill))
                .padding(0)
                .width(30)
                .height(30)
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
        .spacing(12)
        .align_y(Alignment::Center);

        // The window is the only thing that sets the width here.
        let width = (self.normal_size.width.min(560.0 + 36.0) - 36.0 - 32.0).max(200.0);
        let note = if days == 0 {
            "Nothing here yet. Whenever you're ready.".to_string()
        } else if year == this_year && stats.current_streak > 1 {
            format!("{} days in a row. Lovely.", stats.current_streak)
        } else if days == 1 {
            "You showed up on 1 day.".to_string()
        } else {
            format!("You showed up on {days} days.")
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
                text(note).size(13).color(look.muted),
            ]
            .spacing(14)
            .align_x(Alignment::Center),
        )
        .padding(16)
        .width(Length::Fill)
        .style(look.panel());

        let year_tiles = column![
            text(format!("IN {year}")).size(12).color(look.muted),
            row![
                tile(look, sessions.to_string(), "sessions"),
                tile(look, format_duration(seconds), "of focus"),
            ]
            .spacing(10),
        ]
        .spacing(8);

        let page = column![header, today_tiles, calendar, year_tiles]
            .spacing(14)
            .max_width(560);
        scrollable(container(page).center_x(Length::Fill).padding(18))
            .height(Length::Fill)
            .into()
    }
}
