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

    fn timer_view(&self) -> Element<'_, Message> {
        let look = self.look();
        let state = self.engine.state();

        let presets = row(Preset::NAMED.map(|preset| {
            button(text(preset.label()).size(13))
                .padding([6, 14])
                .style(look.chip(state.config.preset == preset))
                .on_press(Message::Change(Change::Preset(preset)))
                .into()
        }))
        .spacing(6);
        let link = |label: &'static str, message: Message| {
            button(text(label).size(13))
                .padding([6, 10])
                .style(look.ghost())
                .on_press(message)
        };
        let top = row![
            presets,
            space().width(Length::Fill),
            link("Stats", Message::Go(Screen::Stats)),
            link("Settings", Message::Go(Screen::Settings)),
            link("Mini", Message::ToggleMini),
        ]
        .align_y(Alignment::Center);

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

        let phase_label = if state.is_overtime() {
            format!("{} · overtime", state.phase.label())
        } else if state.phase != Phase::Idle && !state.running {
            format!("{} · stopped", state.phase.label())
        } else {
            state.phase.label().to_string()
        };
        let clock = column![
            text(phase_label.to_uppercase()).size(12).color(look.muted),
            text(state.display_time())
                .size(68)
                .font(MONO_LIGHT)
                .color(look.text),
            dots,
        ]
        .spacing(10)
        .align_x(Alignment::Center);
        // The halo square is larger than the ring so its bars sit just outside it.
        let dial = canvas(Ring {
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
        let ring = stack![
            halo,
            container(dial).center(HALO),
            container(clock).center(HALO)
        ];

        let label = text_input("What are you working on?", &self.label)
            .on_input(Message::LabelChanged)
            .padding([9, 14])
            .size(14)
            .width(300)
            .align_x(Alignment::Center)
            .style(look.input());

        let primary = |label: &'static str, message: Message| {
            button(text(label).size(16).center().width(Length::Fill))
                .padding([12, 28])
                .width(170)
                .style(look.primary_button())
                .on_press(message)
        };
        let secondary = |label: &'static str, message: Message| {
            button(text(label).size(14))
                .padding([10, 18])
                .style(look.chip(false))
                .on_press(message)
        };
        let controls: Element<'_, Message> = match (state.phase, state.running) {
            (Phase::Idle, _) => primary("Start focus", Message::Start).into(),
            (_, false) => row![
                primary("Start again", Message::Start),
                secondary("End", Message::Stop),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .into(),
            (phase, true) => row![
                primary(
                    if phase == Phase::Focus {
                        "Take a break"
                    } else {
                        "Back to focus"
                    },
                    Message::Skip
                ),
                secondary("Restart", Message::Reset),
                secondary("End", Message::Stop),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .into(),
        };

        let goal = self.settings().daily_goal;
        let today = &self.stats.today;
        let mut summary = if goal > 0 {
            format!("{} of {goal} today", today.pomodoros)
        } else {
            format!("{} today", today.pomodoros)
        };
        if today.focus_seconds > 0 {
            summary.push_str(&format!(
                " · {} focused",
                format_duration(today.focus_seconds)
            ));
        }
        if self.stats.current_streak > 1 {
            summary.push_str(&format!(" · {} day streak", self.stats.current_streak));
        }

        let mut page = column![
            top,
            space().height(Length::FillPortion(1)),
            ring,
            space().height(0),
            label,
            controls,
            text(summary).size(13).color(look.muted),
            space().height(Length::FillPortion(1)),
        ]
        .spacing(16)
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
            button(text("End").size(13))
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
