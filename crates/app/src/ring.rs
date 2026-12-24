//! The progress ring around the clock and the small charts on the stats screen.

use std::f32::consts::{FRAC_PI_2, TAU};

use chrono::{Datelike, Days, NaiveDate};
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

/// A calendar of small squares, one per day, darker for more focus time.
#[derive(Clone, Debug)]
pub struct Calendar {
    pub days: Vec<DailyActivity>,
    pub today: NaiveDate,
    pub look: Look,
}

/// Weeks shown by the calendar.
pub const CALENDAR_WEEKS: u32 = 20;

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
        let cell = (bounds.width / CALENDAR_WEEKS as f32).min(bounds.height / 7.0);
        let gap = (cell * 0.18).max(1.5);
        let busiest = self
            .days
            .iter()
            .map(|day| day.focus_seconds)
            .max()
            .unwrap_or(0)
            .max(1);
        // The last column is the current week; weeks start on Sunday.
        let week_start =
            self.today - Days::new(u64::from(self.today.weekday().num_days_from_sunday()));
        let first = week_start - Days::new(u64::from(7 * (CALENDAR_WEEKS - 1)));

        for week in 0..CALENDAR_WEEKS {
            for weekday in 0..7u32 {
                let date = first + Days::new(u64::from(week * 7 + weekday));
                if date > self.today {
                    continue;
                }
                let seconds = self
                    .days
                    .binary_search_by_key(&date, |day| day.date)
                    .map_or(0, |index| self.days[index].focus_seconds);
                let strength = if seconds == 0 {
                    0.0
                } else {
                    0.25 + 0.75 * (seconds as f32 / busiest as f32).sqrt()
                };
                let color = if seconds == 0 {
                    alpha(self.look.text, 0.07)
                } else {
                    alpha(self.look.accent, strength)
                };
                frame.fill(
                    &Path::rounded_rectangle(
                        Point::new(week as f32 * cell, weekday as f32 * cell),
                        Size::new(cell - gap, cell - gap),
                        (cell * 0.22).into(),
                    ),
                    color,
                );
            }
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
