//! Everything drawn by hand: the progress ring, the year calendar, the
//! drifting track name and the small symbols.

use std::f32::consts::{FRAC_PI_2, TAU};

use chrono::{Datelike, NaiveDate};
use iced::widget::canvas::{self, Path, Stroke, path};
use iced::{Color, Point, Radians, Rectangle, Renderer, Size, Theme, mouse};
use pomodoro_core::stats::DailyActivity;

use crate::theme::{Look, REGULAR, alpha, mix};
use crate::tokens::motion;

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
/// colour the more focus time a day had. Pointing at a day says what it held.
#[derive(Clone, Copy, Debug)]
pub struct Calendar<'a> {
    /// Every active day on record, oldest first.
    pub days: &'a [DailyActivity],
    /// Keeps the drawn squares between frames. The owner clears it when
    /// anything they are drawn from changes.
    pub cache: &'a canvas::Cache,
    pub year: i32,
    pub today: NaiveDate,
    pub look: Look,
}

/// Columns needed for any year, the room above for month names and the
/// room below for the line about the day under the pointer.
pub const CALENDAR_WEEKS: u32 = 53;
const MONTH_ROW: f32 = 18.0;
const FOOT_ROW: f32 = 26.0;

/// The height the calendar needs at a given width.
pub fn calendar_height(width: f32) -> f32 {
    width / CALENDAR_WEEKS as f32 * 7.0 + MONTH_ROW + FOOT_ROW
}

impl Calendar<'_> {
    fn on(&self, date: NaiveDate) -> Option<&DailyActivity> {
        self.days
            .binary_search_by_key(&date, |day| day.date)
            .ok()
            .map(|found| &self.days[found])
    }
}

impl<Message> canvas::Program<Message> for Calendar<'_> {
    type State = ();

    fn update(
        &self,
        _state: &mut (),
        event: &iced::Event,
        _bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        // The day under the pointer is drawn, so moving it needs a new picture.
        matches!(event, iced::Event::Mouse(mouse::Event::CursorMoved { .. }))
            .then(canvas::Action::request_redraw)
    }

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let cell = (bounds.width / CALENDAR_WEEKS as f32)
            .min((bounds.height - MONTH_ROW - FOOT_ROW) / 7.0);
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
        let shade = |seconds: i64| {
            alpha(
                self.look.accent,
                0.30 + 0.70 * (seconds as f32 / busiest as f32).sqrt(),
            )
        };
        let square = |frame: &mut canvas::Frame, x: f32, y: f32, color: Color| {
            frame.fill(
                &Path::rounded_rectangle(
                    Point::new(x, y),
                    Size::new(cell - gap, cell - gap),
                    (cell * 0.28).into(),
                ),
                color,
            );
        };
        // Weeks start on Sunday; the first column may begin part-way down.
        let offset = first.weekday().num_days_from_sunday();
        let pointed = cursor.position_in(bounds).and_then(|at| {
            let (week, weekday) = ((at.x / cell).floor(), ((at.y - MONTH_ROW) / cell).floor());
            ((0.0..7.0).contains(&weekday) && week >= 0.0)
                .then(|| (week as u32 * 7 + weekday as u32).checked_sub(offset))
                .flatten()
                .and_then(|ordinal| NaiveDate::from_yo_opt(self.year, ordinal + 1))
        });

        // The squares only change with the data, so they are drawn once and
        // kept; only the outline under the pointer and the line below are
        // drawn afresh.
        let grid = self.cache.draw(renderer, bounds.size(), |frame| {
            let mut date = first;
            let mut month = 0;
            while date <= last {
                let index = date.ordinal0() + offset;
                let (week, weekday) = (index / 7, index % 7);
                let (x, y) = (week as f32 * cell, MONTH_ROW + weekday as f32 * cell);
                if date.month() != month && (date.day() <= 7 && weekday == 0 || date == first) {
                    month = date.month();
                    frame.fill_text(canvas::Text {
                        content: date.format("%b").to_string(),
                        position: Point::new(x, 0.0),
                        color: self.look.muted,
                        size: 10.0.into(),
                        font: REGULAR,
                        ..canvas::Text::default()
                    });
                }
                let seconds = self.on(date).map_or(0, |day| day.focus_seconds);
                let color = if date > self.today {
                    alpha(self.look.text, 0.03)
                } else if seconds == 0 {
                    alpha(self.look.text, 0.08)
                } else {
                    shade(seconds)
                };
                square(frame, x, y, color);
                let Some(next) = date.succ_opt() else { break };
                date = next;
            }
        });
        if let Some(date) = pointed {
            let index = date.ordinal0() + offset;
            let (x, y) = (
                (index / 7) as f32 * cell,
                MONTH_ROW + (index % 7) as f32 * cell,
            );
            frame.stroke(
                &Path::rounded_rectangle(
                    Point::new(x - 1.0, y - 1.0),
                    Size::new(cell - gap + 2.0, cell - gap + 2.0),
                    (cell * 0.28 + 1.0).into(),
                ),
                Stroke::default().with_color(self.look.text).with_width(1.0),
            );
        }

        let foot = bounds.height - FOOT_ROW + 10.0;
        let line = |frame: &mut canvas::Frame, content: String, x: f32, align| {
            frame.fill_text(canvas::Text {
                content,
                position: Point::new(x, foot),
                color: self.look.muted,
                size: 12.0.into(),
                font: REGULAR,
                align_x: align,
                ..canvas::Text::default()
            });
        };
        match pointed {
            Some(date) => {
                let day = date.format("%a %-d %b").to_string();
                let held = match self.on(date) {
                    _ if date > self.today => "still to come".to_string(),
                    Some(found) if found.focus_seconds > 0 => format!(
                        "{} of focus",
                        pomodoro_core::stats::format_duration(found.focus_seconds)
                    ),
                    _ => "a quiet day".to_string(),
                };
                line(
                    &mut frame,
                    format!("{day} · {held}"),
                    bounds.width / 2.0,
                    iced::alignment::Horizontal::Center.into(),
                );
            }
            None => {
                // A key: four squares from a little focus to a lot.
                let key = cell.max(8.0);
                let left = bounds.width / 2.0 - key * 2.0;
                line(
                    &mut frame,
                    "a little".into(),
                    left - 8.0,
                    iced::alignment::Horizontal::Right.into(),
                );
                for step in 0..4 {
                    frame.fill(
                        &Path::rounded_rectangle(
                            Point::new(left + step as f32 * key, foot + 2.0),
                            Size::new(key - 2.0, key - 2.0),
                            (key * 0.28).into(),
                        ),
                        shade(busiest * (step * step + 1) / 10),
                    );
                }
                line(
                    &mut frame,
                    "a lot".into(),
                    left + key * 4.0 + 6.0,
                    iced::alignment::Horizontal::Left.into(),
                );
            }
        }
        vec![grid, frame.into_geometry()]
    }
}

/// One line of text that drifts from right to left when it is too long to
/// fit, so the whole of it can be read in a small space.
#[derive(Clone, Debug)]
pub struct Marquee {
    pub text: String,
    /// Seconds since the app started.
    pub time: f32,
    pub size: f32,
    pub color: Color,
}

impl Marquee {
    /// Roughly how wide the text is: wide scripts take a full square each.
    fn width(&self) -> f32 {
        self.text
            .chars()
            .map(|c| if (c as u32) < 0x2E80 { 0.54 } else { 1.0 })
            .sum::<f32>()
            * self.size
    }

    /// Whether the text needs to move to be read in `room`.
    pub fn moves(text: &str, size: f32, room: f32) -> bool {
        Marquee {
            text: text.to_string(),
            time: 0.0,
            size,
            color: Color::BLACK,
        }
        .width()
            > room
    }
}

impl<Message> canvas::Program<Message> for Marquee {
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
        let wide = self.width();
        let write = |frame: &mut canvas::Frame, x: f32| {
            frame.fill_text(canvas::Text {
                content: self.text.clone(),
                position: Point::new(x, bounds.height / 2.0),
                color: self.color,
                size: self.size.into(),
                font: REGULAR,
                align_y: iced::alignment::Vertical::Center,
                ..canvas::Text::default()
            });
        };
        if wide <= bounds.width {
            write(&mut frame, 0.0);
        } else {
            // Rest a moment at the start of each lap, then drift.
            let lap = wide + motion::DRIFT_GAP;
            let (speed, rest) = (motion::DRIFT, motion::DRIFT_REST);
            let through = (self.time % (lap / speed + rest) - rest).max(0.0) * speed;
            write(&mut frame, -through);
            write(&mut frame, lap - through);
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
    /// A small window tucked in the corner of a large one.
    Small,
    /// A small window growing back into a large one.
    Large,
    Minus,
    Plus,
    Left,
    Right,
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
        let lines: &[[(f32, f32); 2]] = match self.glyph {
            Glyph::Minus => &[[(0.18, 0.5), (0.82, 0.5)]],
            Glyph::Plus => &[[(0.18, 0.5), (0.82, 0.5)], [(0.5, 0.18), (0.5, 0.82)]],
            Glyph::Left => &[[(0.62, 0.16), (0.32, 0.5)], [(0.32, 0.5), (0.62, 0.84)]],
            Glyph::Right => &[[(0.38, 0.16), (0.68, 0.5)], [(0.68, 0.5), (0.38, 0.84)]],
            _ => &[],
        };
        if !lines.is_empty() {
            for [from, to] in lines {
                frame.stroke(
                    &Path::line(
                        Point::new(from.0 * w, from.1 * h),
                        Point::new(to.0 * w, to.1 * h),
                    ),
                    Stroke::default()
                        .with_color(self.color)
                        .with_width(1.8)
                        .with_line_cap(canvas::LineCap::Round),
                );
            }
            return vec![frame.into_geometry()];
        }
        if matches!(self.glyph, Glyph::Small | Glyph::Large) {
            let outline = Stroke::default().with_color(self.color).with_width(1.5);
            frame.stroke(
                &Path::rounded_rectangle(
                    Point::new(0.08 * w, 0.14 * h),
                    Size::new(0.84 * w, 0.72 * h),
                    (0.16 * w).into(),
                ),
                outline,
            );
            let inner = if self.glyph == Glyph::Small {
                (
                    Point::new(0.48 * w, 0.50 * h),
                    Size::new(0.32 * w, 0.24 * h),
                )
            } else {
                (
                    Point::new(0.22 * w, 0.28 * h),
                    Size::new(0.56 * w, 0.44 * h),
                )
            };
            frame.fill(
                &Path::rounded_rectangle(inner.0, inner.1, (0.06 * w).into()),
                self.color,
            );
            return vec![frame.into_geometry()];
        }
        let shapes = match self.glyph {
            Glyph::Play => vec![triangle(0.24, 0.86)],
            Glyph::Pause => vec![bar(0.20, 0.22), bar(0.58, 0.22)],
            Glyph::Next => vec![triangle(0.12, 0.70), bar(0.72, 0.14)],
            Glyph::Previous => vec![triangle(0.88, 0.30), bar(0.14, 0.14)],
            _ => vec![],
        };
        for shape in &shapes {
            frame.fill(shape, self.color);
        }
        vec![frame.into_geometry()]
    }
}
