//! The timer screen, the now-playing panel and the mini mode.

use iced::widget::{
    button, canvas, column, container, image, mouse_area, row, shader, slider, space, stack, text,
    text_input,
};
use iced::{Alignment, Background, Border, Element, Length, Padding};
use pomodoro_core::settings::Visual;
use pomodoro_core::stats::format_duration;
use pomodoro_core::timer::{Phase, Preset};

use super::{App, Change, Message, Screen};
use crate::player::Command;
use crate::ring::{Glyph, Icon, Ring};
use crate::theme::{Look, MONO, MONO_LIGHT, alpha};
use crate::visual::{Backdrop, Halo, Scene};

/// Diameter of the progress ring, and the side of the square around it
/// that the sound-reactive halo is drawn in.
const RING: f32 = 280.0;
const HALO: f32 = 344.0;

/// A number you can type, with a button either side to nudge it by `step`.
pub(super) fn stepper(
    look: Look,
    value: u32,
    unit: &'static str,
    step: u32,
    (min, max): (u32, u32),
    change: fn(u32) -> Change,
) -> Element<'static, Message> {
    let nudge = |label: &'static str, target: Option<u32>| {
        button(text(label).size(16).center().width(Length::Fill))
            .padding(0)
            .width(30)
            .height(30)
            .style(look.chip(false))
            .on_press_maybe(target.map(|next| Message::Change(change(next))))
    };
    // Buttons snap to multiples of the step, so 25 goes to 30, not 26.
    let down = (value > min).then(|| (value.saturating_sub(1) / step * step).max(min));
    let up = (value < max).then(|| ((value / step + 1) * step).min(max));
    row![
        nudge("\u{2212}", down),
        text_input("", &value.to_string())
            .on_input(move |typed| {
                let digits: String = typed.chars().filter(char::is_ascii_digit).take(3).collect();
                digits.parse::<u32>().map_or(Message::Ignore, |number| {
                    Message::Change(change(number.clamp(min, max)))
                })
            })
            .font(MONO)
            .size(15)
            .padding([6, 4])
            .width(48)
            .align_x(Alignment::Center)
            .style(look.input()),
        nudge("+", up),
        text(unit).size(12).color(look.muted).width(44),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

/// A round button holding one transport symbol.
fn icon_button<'a>(glyph: Glyph, look: Look, size: f32, message: Message) -> Element<'a, Message> {
    button(
        canvas(Icon {
            glyph,
            color: look.text,
        })
        .width(size)
        .height(size),
    )
    .padding(9)
    .style(look.chip(false))
    .on_press(message)
    .into()
}

impl App {
    /// The window contents with the animated background behind them.
    pub(super) fn full_view(&self) -> Element<'_, Message> {
        let look = self.look();
        let content: Element<'_, Message> = match self.screen {
            Screen::Timer => self.timer_view(),
            Screen::Settings => self.settings_view(),
            Screen::Stats => self.stats_view(),
        };
        let content = container(content).width(Length::Fill).height(Length::Fill);

        if self.settings().visual == Visual::Off {
            return content.style(look.backdrop()).into();
        }
        let background = shader(Backdrop(self.scene()))
            .width(Length::Fill)
            .height(Length::Fill);
        stack![background, content].into()
    }

    /// What the shaders draw from this frame.
    fn scene(&self) -> Scene {
        Scene {
            visual: self.settings().visual,
            time: self.time(),
            spectrum: self.levels.get(),
            progress: self.engine.state().progress(),
            look: self.look(),
        }
    }

    /// The durations of a hand-made timer, each a typeable number with
    /// buttons either side.
    pub(super) fn timer_steppers(&self) -> Vec<Element<'_, Message>> {
        let look = self.look();
        let timer = self.settings().timer;
        let line =
            |label: &'static str, control: Element<'static, Message>| -> Element<'_, Message> {
                row![
                    text(label).size(14).color(look.text).width(Length::Fill),
                    control
                ]
                .align_y(Alignment::Center)
                .into()
            };
        vec![
            line(
                "Focus",
                stepper(
                    look,
                    timer.focus_seconds / 60,
                    "min",
                    5,
                    (1, 240),
                    Change::FocusMinutes,
                ),
            ),
            line(
                "Break",
                stepper(
                    look,
                    timer.break_seconds / 60,
                    "min",
                    1,
                    (1, 240),
                    Change::BreakMinutes,
                ),
            ),
            line(
                "Long break",
                stepper(
                    look,
                    timer.long_break_seconds / 60,
                    "min",
                    5,
                    (1, 240),
                    Change::LongBreakMinutes,
                ),
            ),
            line(
                "Long break after",
                stepper(
                    look,
                    timer.long_break_every,
                    "rounds",
                    1,
                    (2, 12),
                    Change::LongBreakEvery,
                ),
            ),
        ]
    }

    fn timer_view(&self) -> Element<'_, Message> {
        let look = self.look();
        let state = self.engine.state();

        let link = |label: &'static str, message: Message| {
            button(text(label).size(13))
                .padding([6, 10])
                .style(look.ghost())
                .on_press(message)
        };
        let hour = chrono::Timelike::hour(&chrono::Local::now());
        let greeting = match hour {
            5..=11 => "Good morning",
            12..=17 => "Good afternoon",
            18..=22 => "Good evening",
            _ => "Up late? Be kind to yourself",
        };
        let top = row![
            text(greeting).size(13).color(look.muted),
            space().width(Length::Fill),
            link("Stats", Message::Go(Screen::Stats)),
            link("Settings", Message::Go(Screen::Settings)),
            link("Mini", Message::ToggleMini),
        ]
        .align_y(Alignment::Center);

        let chip =
            |label: &'static str, selected: bool, message: Message| -> Element<'_, Message> {
                button(text(label).size(13))
                    .padding([6, 14])
                    .style(look.chip(selected))
                    .on_press(message)
                    .into()
            };
        let presets = row(Preset::NAMED
            .map(|preset| {
                chip(
                    preset.label(),
                    state.config.preset == preset,
                    Message::Change(Change::Preset(preset)),
                )
            })
            .into_iter()
            .chain([chip(
                "Custom",
                state.config.preset == Preset::Custom,
                Message::Builder(!self.builder || state.config.preset != Preset::Custom),
            )]))
        .spacing(6);

        let middle: Element<'_, Message> = if self.builder {
            let mut body = column![
                text("Make your own").size(18).color(look.text),
                text("Whatever rhythm suits you today.")
                    .size(13)
                    .color(look.muted),
            ]
            .spacing(14);
            for line in self.timer_steppers() {
                body = body.push(line);
            }
            body = body.push(
                container(
                    button(text("Looks good").size(15).center().width(Length::Fill))
                        .padding([10, 24])
                        .width(160)
                        .style(look.primary_button())
                        .on_press(Message::Builder(false)),
                )
                .center_x(Length::Fill),
            );
            container(body)
                .padding(20)
                .width(HALO)
                .style(look.panel())
                .into()
        } else {
            self.dial()
        };

        let primary = |label: &'static str, message: Message| {
            button(text(label).size(16).center().width(Length::Fill))
                .padding([12, 28])
                .width(180)
                .style(look.primary_button())
                .on_press(message)
        };
        let wrap_up = button(text("Wrap up").size(14))
            .padding([10, 18])
            .style(look.chip(false))
            .on_press(Message::Stop);
        let controls: Element<'_, Message> = match (state.phase, state.running) {
            (Phase::Idle, _) => primary("Start focus", Message::Start).into(),
            (phase, running) => row![
                primary(
                    match (phase, running) {
                        (_, false) => "Start",
                        (Phase::Focus, true) => "Take a break",
                        (_, true) => "Back to focus",
                    },
                    if running {
                        Message::Skip
                    } else {
                        Message::Start
                    },
                ),
                wrap_up,
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .into(),
        };

        // A quiet note of what has been done, with nothing to measure up to.
        let today = &self.stats.today;
        let summary = match today.pomodoros {
            0 => String::new(),
            1 => format!(
                "1 session today · {} of focus",
                format_duration(today.focus_seconds)
            ),
            n => format!(
                "{n} sessions today · {} of focus",
                format_duration(today.focus_seconds)
            ),
        };

        let mut page = column![
            top,
            presets,
            space().height(Length::FillPortion(1)),
            middle,
            controls,
            text(summary).size(13).color(look.muted),
            space().height(Length::FillPortion(1)),
        ]
        .spacing(14)
        .align_x(Alignment::Center);
        if let Some((notice, _)) = &self.notice {
            page = page.push(
                container(text(notice.as_str()).size(13))
                    .padding([8, 14])
                    .style(look.panel()),
            );
        }
        page = page.push(self.now_playing());
        container(page.max_width(520))
            .center_x(Length::Fill)
            .padding(18)
            .into()
    }

    /// The clock inside its progress ring, with the halo behind.
    fn dial(&self) -> Element<'_, Message> {
        let look = self.look();
        let state = self.engine.state();

        let dots = row((0..state.config.long_break_every).map(|index| {
            let done = index < state.cycle_progress()
                || (index == state.cycle_progress() && state.phase.is_break());
            let current = index == state.cycle_progress() && state.phase == Phase::Focus;
            container(space().width(8).height(8))
                .style(move |_| container::Style {
                    background: Some(Background::Color(if done {
                        look.accent
                    } else if current {
                        alpha(look.accent, 0.45)
                    } else {
                        alpha(look.text, 0.14)
                    })),
                    border: Border {
                        radius: 4.0.into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                })
                .into()
        }))
        .spacing(7);

        let phase_label = match (state.phase, state.is_overtime()) {
            (Phase::Idle, _) => "ready when you are".to_string(),
            (phase, true) => format!("{} · take your time", phase.label()),
            (phase, false) => phase.label().to_string(),
        };
        let clock = column![
            text(phase_label.to_uppercase()).size(12).color(look.muted),
            text(state.display_time())
                .size(64)
                .font(MONO_LIGHT)
                .color(look.text),
            dots,
        ]
        .spacing(10)
        .align_x(Alignment::Center);

        // The halo square is larger than the ring so its bars sit just outside it.
        let ring = canvas(Ring {
            progress: state.progress(),
            overtime: state.is_overtime(),
            time: self.time(),
            look,
        })
        .width(RING)
        .height(RING);
        let halo: Element<'_, Message> = if self.settings().visual == Visual::Off {
            space().width(HALO).height(HALO).into()
        } else {
            shader(Halo(self.scene())).width(HALO).height(HALO).into()
        };
        stack![
            halo,
            container(ring).center(HALO),
            container(clock).center(HALO)
        ]
        .into()
    }

    /// What Spotify is playing, with transport and volume controls.
    fn now_playing(&self) -> Element<'_, Message> {
        let look = self.look();
        if !self.settings().music.enabled {
            return space().height(0).into();
        }
        if !self.status.available {
            return container(
                row![
                    text("Spotify isn't open").size(14).color(look.muted),
                    space().width(Length::Fill),
                    button(text("Open Spotify").size(13))
                        .padding([7, 14])
                        .style(look.chip(false))
                        .on_press(Message::OpenSpotify),
                ]
                .align_y(Alignment::Center),
            )
            .padding(14)
            .width(Length::Fill)
            .style(look.panel())
            .into();
        }

        let art: Element<'_, Message> = match &self.artwork {
            Some(handle) => image(handle.clone())
                .width(52)
                .height(52)
                .border_radius(8)
                .into(),
            None => container(space().width(52).height(52))
                .style(move |_| container::Style {
                    background: Some(Background::Color(alpha(look.accent, 0.25))),
                    border: Border {
                        radius: 8.0.into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                })
                .into(),
        };
        let (title, artist) = if self.status.title.is_empty() {
            ("Nothing playing", "Pick something in Spotify")
        } else {
            (self.status.title.as_str(), self.status.artist.as_str())
        };
        let names = column![
            text(title)
                .size(15)
                .color(look.text)
                .wrapping(text::Wrapping::None),
            text(artist)
                .size(13)
                .color(look.muted)
                .wrapping(text::Wrapping::None),
        ]
        .spacing(3)
        .width(Length::Fill)
        .clip(true);
        let transport = row![
            icon_button(
                Glyph::Previous,
                look,
                14.0,
                Message::Player(Command::Previous)
            ),
            icon_button(
                if self.status.playing {
                    Glyph::Pause
                } else {
                    Glyph::Play
                },
                look,
                16.0,
                Message::Player(Command::TogglePlay),
            ),
            icon_button(Glyph::Next, look, 14.0, Message::Player(Command::Next)),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let mut panel = column![
            row![art, names, transport]
                .spacing(12)
                .align_y(Alignment::Center)
        ]
        .spacing(10);
        if let Some(volume) = self.status.volume {
            panel = panel.push(
                row![
                    text("Volume").size(12).color(look.muted),
                    slider(0.0..=1.0, volume, |v| Message::Player(Command::SetVolume(
                        v
                    )))
                    .step(0.01_f32)
                    .style(look.slider()),
                    text(format!("{:>3.0}", volume * 100.0))
                        .size(12)
                        .font(MONO)
                        .color(look.muted),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            );
        }
        container(panel)
            .padding(12)
            .width(Length::Fill)
            .style(look.panel())
            .into()
    }

    /// A small always-on-top strip: the clock and the main action.
    pub(super) fn mini_view(&self) -> Element<'_, Message> {
        let look = self.look();
        let state = self.engine.state();
        let action = match (state.phase, state.running) {
            (Phase::Idle, _) | (_, false) => ("Start", Message::Start),
            (Phase::Focus, true) => ("Break", Message::Skip),
            (_, true) => ("Focus", Message::Skip),
        };
        let track = if self.status.title.is_empty() {
            state.phase.label().to_uppercase()
        } else {
            format!(
                "{} · {}",
                state.phase.label().to_uppercase(),
                self.status.title
            )
        };
        let content = row![
            column![
                text(state.display_time())
                    .size(30)
                    .font(MONO_LIGHT)
                    .color(look.text),
                text(track)
                    .size(11)
                    .color(look.muted)
                    .wrapping(text::Wrapping::None),
            ]
            .spacing(2)
            .width(Length::Fill)
            .clip(true),
            button(text(action.0).size(13))
                .padding([7, 14])
                .style(look.primary_button())
                .on_press(action.1),
            button(text("Wrap up").size(13))
                .padding([7, 10])
                .style(look.ghost())
                .on_press_maybe((state.phase != Phase::Idle).then_some(Message::Stop)),
            button(text("Open").size(13))
                .padding([7, 10])
                .style(look.ghost())
                .on_press(Message::ToggleMini),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        // A thin bar along the bottom shows progress through the phase.
        let done = (state.progress() * 1000.0) as u16;
        let fill = |color| {
            move |_: &iced::Theme| container::Style {
                background: Some(Background::Color(color)),
                ..container::Style::default()
            }
        };
        let bar = row![
            container(space())
                .width(Length::FillPortion(done.max(1)))
                .height(3)
                .style(fill(look.accent)),
            container(space())
                .width(Length::FillPortion((1000 - done).max(1)))
                .height(3)
                .style(fill(alpha(look.text, 0.12))),
        ];
        let strip = container(column![
            container(content)
                .padding(Padding::from([10, 14]))
                .height(Length::Fill)
                .center_y(Length::Fill),
            bar
        ])
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style {
            text_color: Some(look.text),
            background: Some(Background::Color(look.surface)),
            border: Border {
                color: alpha(look.accent, 0.5),
                width: 1.0,
                radius: 0.0.into(),
            },
            ..container::Style::default()
        });
        // Dragging anywhere that is not a button moves the window.
        mouse_area(strip).on_press(Message::DragWindow).into()
    }
}
