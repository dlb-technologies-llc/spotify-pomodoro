//! The statistics and history screen.

use chrono::{Local, TimeZone};
use iced::widget::{button, canvas, column, container, row, scrollable, space, text};
use iced::{Alignment, Element, Length};
use pomodoro_core::stats::format_duration;

use super::{App, Message, Period, Screen};
use crate::ring::{CALENDAR_WEEKS, Calendar};
use crate::theme::{Look, MONO_LIGHT};

/// A big number with a caption under it.
fn tile<'a>(look: Look, value: String, caption: &'a str) -> Element<'a, Message> {
    container(
        column![
            text(value).size(26).font(MONO_LIGHT).color(look.text),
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
        let period = match self.period {
            Period::Today => stats.today,
            Period::Week => stats.week,
            Period::Month => stats.month,
            Period::Year => stats.year,
            Period::All => stats.all,
        };

        let header = row![
            text("Stats").size(22).color(look.text),
            space().width(Length::Fill),
            button(text("Done").size(13))
                .padding([8, 14])
                .style(look.chip(false))
                .on_press(Message::Go(Screen::Timer)),
        ]
        .align_y(Alignment::Center);

        let periods = row(Period::ALL.map(|option| {
            button(text(option.label()).size(13))
                .padding([6, 12])
                .style(look.chip(self.period == option))
                .on_press(Message::Period(option))
                .into()
        }))
        .spacing(6)
        .wrap();

        let tiles = column![
            row![
                tile(look, period.pomodoros.to_string(), "pomodoros"),
                tile(look, format_duration(period.focus_seconds), "focused"),
            ]
            .spacing(10),
            row![
                tile(look, format_duration(period.break_seconds), "on breaks"),
                tile(
                    look,
                    format_duration(period.focus_overtime_seconds + period.break_overtime_seconds),
                    "overtime",
                ),
            ]
            .spacing(10),
        ]
        .spacing(10);

        let streak = if stats.streak_at_risk {
            format!(
                "{} day streak. Finish a pomodoro today to keep it. Longest: {} days.",
                stats.current_streak, stats.longest_streak
            )
        } else {
            format!(
                "Current streak: {} days. Longest: {} days.",
                stats.current_streak, stats.longest_streak
            )
        };
        let calendar_width = 400.0;
        let calendar = container(
            column![
                text(format!("LAST {CALENDAR_WEEKS} WEEKS"))
                    .size(12)
                    .color(look.muted),
                canvas(Calendar {
                    days: stats.daily_activity.clone(),
                    today: Local::now().date_naive(),
                    look,
                })
                .width(calendar_width)
                .height(calendar_width / CALENDAR_WEEKS as f32 * 7.0),
                text(streak).size(13).color(look.muted),
            ]
            .spacing(12),
        )
        .padding(16)
        .width(Length::Fill)
        .style(look.panel());

        let mut list = column![text("HISTORY").size(12).color(look.muted)].spacing(10);
        if self.history.is_empty() {
            list = list.push(
                text("Finished pomodoros will show up here.")
                    .size(14)
                    .color(look.muted),
            );
        }
        for entry in self.history.iter().take(40) {
            let when = Local
                .timestamp_millis_opt(entry.created_at)
                .single()
                .map(|time| time.format("%a %-d %b, %H:%M").to_string())
                .unwrap_or_default();
            let mut detail = format!("{when} · {} focus", format_duration(entry.focus_seconds));
            if entry.break_seconds > 0 {
                detail.push_str(&format!(
                    " · {} break",
                    format_duration(entry.break_seconds)
                ));
            }
            if entry.completed_at.is_none() {
                detail.push_str(" · in progress");
            }
            list = list.push(
                row![
                    column![
                        text(entry.label.as_deref().unwrap_or("Untitled"))
                            .size(14)
                            .color(look.text),
                        text(detail).size(12).color(look.muted),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    button(text("Delete").size(12))
                        .padding([5, 10])
                        .style(look.ghost())
                        .on_press(Message::DeletePomodoro(entry.id.clone())),
                ]
                .align_y(Alignment::Center),
            );
        }
        if self.history.len() > 40 {
            list = list.push(
                text(format!(
                    "{} older pomodoros are in the export.",
                    self.history.len() - 40
                ))
                .size(12)
                .color(look.muted),
            );
        }
        let history = container(list)
            .padding(16)
            .width(Length::Fill)
            .style(look.panel());

        let page = column![header, periods, tiles, calendar, history]
            .spacing(14)
            .max_width(560);
        scrollable(container(page).center_x(Length::Fill).padding(18))
            .height(Length::Fill)
            .into()
    }
}
