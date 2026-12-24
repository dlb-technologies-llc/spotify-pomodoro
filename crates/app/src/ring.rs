//! The progress ring around the clock and the small charts on the stats screen.

use std::f32::consts::{FRAC_PI_2, TAU};

use chrono::{Datelike, NaiveDate};
use iced::widget::canvas::{self, Path, Stroke, path};
use iced::{Color, Point, Radians, Rectangle, Renderer, Size, Theme, mouse};
use pomodoro_core::stats::DailyActivity;

use crate::theme::{Look, alpha, mix};

/// A circular track with an arc showing how much of the phase has passed.
#[derive(Clone, Copy, Debug)]
pub struct Ring {
    pub progress: f32,
    pub overtime: bool,
    /// Seconds since the app started, for the gentle overtime pulse.
    pub time: f32,
    pub look: Look,
}

impl<Message> canvas::Program<Message> for Ring {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let centre = frame.center();
        let radius = bounds.width.min(bounds.height) / 2.0 - 8.0;
        let stroke = |color: Color, width: f32| {
            Stroke::default()
                .with_color(color)
                .with_width(width)
                .with_line_cap(canvas::LineCap::Round)
        };

        frame.stroke(
            &Path::circle(centre, radius),
            stroke(
                alpha(self.look.text, if self.look.dark { 0.10 } else { 0.12 }),
                4.0,
            ),
        );

        let progress = if self.overtime { 1.0 } else { self.progress };
        if progress > 0.001 {
            let pulse = if self.overtime {
                0.65 + 0.35 * (self.time * 2.2).sin()
            } else {
                1.0
            };
            // Draw the arc as short pieces so its colour can shift along its length.
            let pieces = 48;
            for piece in 0..pieces {
                let from = piece as f32 / pieces as f32;
                if from >= progress {
                    break;
                }
                let to = ((piece + 1) as f32 / pieces as f32).min(progress);
                let arc = Path::new(|builder| {
                    builder.arc(path::Arc {
                        center: centre,
                        radius,
                        start_angle: Radians(from * TAU - FRAC_PI_2),
                        end_angle: Radians(to * TAU - FRAC_PI_2 + 0.01),
                    });
                });
                let color = mix(self.look.accent, self.look.accent_alt, from);
                frame.stroke(&arc, stroke(alpha(color, pulse), 6.0));
            }
        }
        vec![frame.into_geometry()]
    }
}

/// One year as a grid of small squares, a column per week, deeper in
/// colour the more focus time a day had.
#[derive(Clone, Debug)]
pub struct Calendar {
    /// Every active day on record, oldest first.
    pub days: Vec<DailyActivity>,
    pub year: i32,
    pub today: NaiveDate,
    pub look: Look,
}

/// Columns needed for any year, and the room left above for month names.
pub const CALENDAR_WEEKS: u32 = 53;
const MONTH_ROW: f32 = 16.0;

/// The height the calendar needs at a given width.
pub fn calendar_height(width: f32) -> f32 {
    width / CALENDAR_WEEKS as f32 * 7.0 + MONTH_ROW
}

impl<Message> canvas::Program<Message> for Calendar {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let cell = (bounds.width / CALENDAR_WEEKS as f32).min((bounds.height - MONTH_ROW) / 7.0);
        let gap = (cell * 0.18).max(1.0);
        let (Some(first), Some(last)) = (
            NaiveDate::from_ymd_opt(self.year, 1, 1),
            NaiveDate::from_ymd_opt(self.year, 12, 31),
        ) else {
            return vec![frame.into_geometry()];
        };
        let busiest = self
            .days
            .iter()
            .filter(|day| day.date.year() == self.year)
            .map(|day| day.focus_seconds)
            .max()
            .unwrap_or(0)
            .max(1);
        // Weeks start on Sunday; the first column may begin part-way down.
        let offset = first.weekday().num_days_from_sunday();

        let mut date = first;
        let mut month = 0;
        while date <= last {
            let index = date.ordinal0() + offset;
            let (week, weekday) = (index / 7, index % 7);
            if date.month() != month && date.day() <= 7 && weekday == 0 || date == first {
                month = date.month();
                frame.fill_text(canvas::Text {
                    content: date.format("%b").to_string(),
                    position: Point::new(week as f32 * cell, 0.0),
                    color: self.look.muted,
                    size: 10.0.into(),
                    ..canvas::Text::default()
                });
            }
            let seconds = self
                .days
                .binary_search_by_key(&date, |day| day.date)
                .map_or(0, |found| self.days[found].focus_seconds);
            let color = if date > self.today {
                alpha(self.look.text, 0.03)
            } else if seconds == 0 {
                alpha(self.look.text, 0.08)
            } else {
                alpha(
                    self.look.accent,
                    0.30 + 0.70 * (seconds as f32 / busiest as f32).sqrt(),
                )
            };
            frame.fill(
                &Path::rounded_rectangle(
                    Point::new(week as f32 * cell, MONTH_ROW + weekday as f32 * cell),
                    Size::new(cell - gap, cell - gap),
                    (cell * 0.22).into(),
                ),
                color,
            );
            let Some(next) = date.succ_opt() else { break };
            date = next;
        }
        vec![frame.into_geometry()]
    }
}

/// Small transport symbols, drawn as shapes so they look the same everywhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Play,
    Pause,
    Next,
    Previous,
}

/// A [`Glyph`] in one colour.
#[derive(Clone, Copy, Debug)]
pub struct Icon {
    pub glyph: Glyph,
    pub color: Color,
}

impl<Message> canvas::Program<Message> for Icon {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let (w, h) = (bounds.width, bounds.height);
        let triangle = |left: f32, right: f32| {
            Path::new(|builder| {
                builder.move_to(Point::new(left * w, 0.15 * h));
                builder.line_to(Point::new(right * w, 0.5 * h));
                builder.line_to(Point::new(left * w, 0.85 * h));
                builder.close();
            })
        };
        let bar = |left: f32, width: f32| {
            Path::rounded_rectangle(
                Point::new(left * w, 0.15 * h),
                Size::new(width * w, 0.7 * h),
                (0.06 * w).into(),
            )
        };
        let shapes = match self.glyph {
            Glyph::Play => vec![triangle(0.24, 0.86)],
            Glyph::Pause => vec![bar(0.20, 0.22), bar(0.58, 0.22)],
            Glyph::Next => vec![triangle(0.12, 0.70), bar(0.72, 0.14)],
            Glyph::Previous => vec![triangle(0.88, 0.30), bar(0.14, 0.14)],
        };
        for shape in &shapes {
            frame.fill(shape, self.color);
        }
        vec![frame.into_geometry()]
    }
}
