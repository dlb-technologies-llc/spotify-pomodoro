//! The frame every screen shares, the timer screen, the now-playing card and
//! the mini mode.

use iced::widget::{
    button, canvas, column, container, image, mouse_area, pin, row, shader, space, stack, text,
};
use iced::{Alignment, Background, Border, Element, Length, Padding};
use pomodoro_core::settings::Visual;
use pomodoro_core::stats::format_duration;
use pomodoro_core::timer::{Phase, Preset};

use super::ui::{self, Kind};
use super::{App, Change, Message, Screen};
use crate::player::Command;
use crate::ring::{Glyph, Marquee, Ring};
use crate::theme::{alpha, size};
use crate::visual::{Backdrop, Halo, Scene};

/// Diameter of the progress ring, and the side of the square around it
/// that the sound-reactive halo is drawn in.
const RING: f32 = 280.0;
const HALO: f32 = 344.0;
/// The width of one tab in the top bar, and how far a screen rises into place.
const TAB: f32 = 82.0;
const RISE: f32 = 14.0;

/// `focus` becomes `Focus`.
fn capitalised(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

impl App {
    /// The window: the animated background, the bar of tabs, then one screen.
    pub(super) fn full_view(&self) -> Element<'_, Message> {
        let look = self.look();
        let screen: Element<'_, Message> = match self.screen {
            Screen::Timer => self.timer_view(),
            Screen::Settings => self.settings_view(),
            Screen::Stats => self.stats_view(),
        };
        // A screen that was just chosen fades in while rising into place.
        let rise = (1.0 - self.arrived()) * RISE;
        let mut page = column![
            self.top_bar(),
            container(screen)
                .padding(Padding::ZERO.top(rise))
                .width(Length::Fill)
                .height(Length::Fill)
        ];
        if let Some((notice, _)) = &self.notice {
            page = page.push(
                container(
                    container(ui::body(look, notice.as_str()))
                        .padding([10.0, size::CARD])
                        .style(look.panel()),
                )
                .center_x(Length::Fill)
                .padding(Padding::from([0.0, size::EDGE]).bottom(size::EDGE)),
            );
        }
        let content = container(page).width(Length::Fill).height(Length::Fill);

        if self.settings().visual == Visual::Off {
            return content.style(look.backdrop()).into();
        }
        let background = shader(Backdrop(self.scene()))
            .width(Length::Fill)
            .height(Length::Fill);
        stack![background, content].into()
    }

    /// The three screens as tabs, with a highlight that glides to the chosen
    /// one, and the way into mini mode.
    fn top_bar(&self) -> Element<'_, Message> {
        let look = self.look();
        const TALL: f32 = 30.0;
        let tab = |label: &'static str, screen: Screen| {
            button(
                text(label)
                    .size(size::BODY)
                    .center()
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
            .padding(0)
            .width(TAB)
            .height(TALL)
            .style(look.tab(self.screen == screen))
            .on_press(Message::Go(screen))
        };
        let glow = pin(container(space())
            .width(TAB)
            .height(TALL)
            .style(look.glow()))
        .x(self.tab_position() * TAB);
        let tabs = container(
            container(stack![
                glow,
                row![
                    tab("Timer", Screen::Timer),
                    tab("Stats", Screen::Stats),
                    tab("Settings", Screen::Settings),
                ]
            ])
            .width(3.0 * TAB)
            .height(TALL),
        )
        .padding(4)
        .style(look.pill());
        let bar = row![
            // Balances the button on the right so the tabs sit in the middle.
            space().width(size::CONTROL),
            space().width(Length::Fill),
            tabs,
            space().width(Length::Fill),
            ui::symbol(look, Glyph::Small, Some(Message::ToggleMini)),
        ]
        .align_y(Alignment::Center);
        container(container(bar).max_width(560))
            .center_x(Length::Fill)
            .padding(Padding::from([14.0, size::EDGE]).bottom(6.0))
            .into()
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
        let look = self.screen_look();
        let state = self.engine.state();
        let idle = state.phase == Phase::Idle;

        let middle: Element<'_, Message> = if self.builder {
            let timer = self.settings().timer;
            let minutes = (1, 240);
            let unit = |label: &'static str, unit: &'static str, control| {
                ui::line(
                    look,
                    label,
                    row![ui::caption(look, unit), control]
                        .spacing(10)
                        .align_y(Alignment::Center),
                )
            };
            container(
                column![
                    text("Make your own")
                        .size(size::HEADING)
                        .font(crate::theme::MEDIUM)
                        .color(look.text),
                    ui::caption(look, "Whatever rhythm suits you today."),
                    space().height(size::GAP),
                    unit(
                        "Focus",
                        "minutes",
                        ui::number(
                            look,
                            timer.focus_seconds / 60,
                            5,
                            minutes,
                            Change::FocusMinutes
                        )
                    ),
                    unit(
                        "Break",
                        "minutes",
                        ui::number(
                            look,
                            timer.break_seconds / 60,
                            1,
                            minutes,
                            Change::BreakMinutes
                        )
                    ),
                    unit(
                        "Long break",
                        "minutes",
                        ui::number(
                            look,
                            timer.long_break_seconds / 60,
                            5,
                            minutes,
                            Change::LongBreakMinutes
                        )
                    ),
                    unit(
                        "Long break after",
                        "rounds",
                        ui::number(
                            look,
                            timer.long_break_every,
                            1,
                            (2, 12),
                            Change::LongBreakEvery
                        )
                    ),
                ]
                .spacing(2),
            )
            .padding(20)
            .width(Length::Fill)
            .max_width(400)
            .style(look.panel())
            .into()
        } else {
            self.dial()
        };

        let controls: Element<'_, Message> = match (state.phase, state.running) {
            _ if self.builder => ui::hero(look, "Looks good", Kind::Main)
                .on_press(Message::Builder(false))
                .into(),
            (Phase::Idle, _) => ui::hero(look, "Start focus", Kind::Main)
                .on_press(Message::Start)
                .into(),
            (phase, running) => row![
                ui::hero(
                    look,
                    match (phase, running) {
                        (_, false) => "Start",
                        (Phase::Focus, true) => "Take a break",
                        (_, true) => "Back to focus",
                    },
                    Kind::Main
                )
                .on_press(if running {
                    Message::Skip
                } else {
                    Message::Start
                }),
                ui::hero(look, "Wrap up", Kind::Quiet).on_press(Message::Stop),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .into(),
        };

        // The rhythms are only offered while nothing is running, so a
        // session in progress has nothing to fiddle with.
        let below: Element<'_, Message> = if idle {
            let chosen = |on: bool| if on { Kind::Chosen } else { Kind::Quiet };
            row(Preset::NAMED
                .map(|preset| {
                    ui::push(
                        look,
                        preset.label(),
                        chosen(state.config.preset == preset && !self.builder),
                    )
                    .on_press(Message::Change(Change::Preset(preset)))
                    .into()
                })
                .into_iter()
                .chain([ui::push(
                    look,
                    "Custom",
                    chosen(state.config.preset == Preset::Custom || self.builder),
                )
                .on_press(Message::Builder(!self.builder))
                .into()]))
            .spacing(6)
            .into()
        } else {
            // A quiet note of what has been done, with nothing to measure up to.
            let today = &self.stats.today;
            let note = match today.pomodoros {
                0 => "Enjoy this one.".to_string(),
                1 => format!(
                    "1 session today, {} of focus",
                    format_duration(today.focus_seconds)
                ),
                n => format!(
                    "{n} sessions today, {} of focus",
                    format_duration(today.focus_seconds)
                ),
            };
            container(ui::caption(look, note))
                .center_y(size::CONTROL)
                .into()
        };

        let page = column![
            space().height(Length::FillPortion(2)),
            middle,
            below,
            space().height(6),
            controls,
            space().height(Length::FillPortion(3)),
            self.now_playing(),
        ]
        .spacing(10)
        .align_x(Alignment::Center);
        container(page.max_width(560))
            .center_x(Length::Fill)
            .padding(Padding::from([0.0, size::EDGE]).bottom(size::EDGE))
            .into()
    }

    /// The clock inside its progress ring, with the halo behind.
    fn dial(&self) -> Element<'_, Message> {
        let look = self.screen_look();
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

        let hour = chrono::Timelike::hour(&chrono::Local::now());
        let phase_label = match (state.phase, state.is_overtime()) {
            (Phase::Idle, _) => match hour {
                5..=11 => "Good morning".to_string(),
                12..=17 => "Good afternoon".to_string(),
                18..=22 => "Good evening".to_string(),
                _ => "Up late? Be kind to yourself".to_string(),
            },
            (phase, true) => format!("{}, take your time", capitalised(phase.label())),
            (phase, false) => capitalised(phase.label()),
        };
        let clock = column![
            text(phase_label).size(size::HEADING).color(look.muted),
            ui::digits(&state.display_time(), size::CLOCK, look.text),
            space().height(2),
            dots,
        ]
        .spacing(4)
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

    /// What Spotify is playing: the whole name, then the buttons and volume.
    fn now_playing(&self) -> Element<'_, Message> {
        let look = self.screen_look();
        if !self.settings().music.enabled {
            return space().height(0).into();
        }
        if !self.status.available {
            return ui::card(
                look,
                row![
                    ui::body(look, "Spotify isn't open").color(look.muted),
                    space().width(Length::Fill),
                    ui::push(look, "Open Spotify", Kind::Quiet).on_press(Message::OpenSpotify),
                ]
                .align_y(Alignment::Center),
            );
        }

        const ART: f32 = 48.0;
        let art: Element<'_, Message> = match &self.artwork {
            Some(handle) => image(handle.clone())
                .width(ART)
                .height(ART)
                .border_radius(14)
                .opacity(look.text.a)
                .into(),
            None => container(space().width(ART).height(ART))
                .style(move |_| container::Style {
                    background: Some(Background::Color(alpha(look.accent, 0.25))),
                    border: Border {
                        radius: 14.0.into(),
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
        // Long names wrap onto more lines instead of being cut off.
        let names = column![ui::value(look, title), ui::caption(look, artist)]
            .spacing(2)
            .width(Length::Fill);

        let mut controls = row![
            ui::symbol(
                look,
                Glyph::Previous,
                Some(Message::Player(Command::Previous))
            ),
            ui::symbol(
                look,
                if self.status.playing {
                    Glyph::Pause
                } else {
                    Glyph::Play
                },
                Some(Message::Player(Command::TogglePlay)),
            ),
            ui::symbol(look, Glyph::Next, Some(Message::Player(Command::Next))),
        ]
        .spacing(6)
        .align_y(Alignment::Center);
        if let Some(volume) = self.volume() {
            controls =
                controls
                    .push(space().width(8))
                    .push(ui::volume(look, volume, Length::Fill, |v| {
                        Message::Player(Command::SetVolume(v))
                    }));
        }
        ui::card(
            look,
            column![
                row![art, names].spacing(12).align_y(Alignment::Center),
                controls
            ]
            .spacing(12),
        )
    }

    /// The text mini mode shows beside the clock, and whether it has to drift
    /// to be read.
    pub(super) fn mini_line(&self) -> (String, bool) {
        let state = self.engine.state();
        let line = if !self.status.title.is_empty() && self.settings().music.enabled {
            format!("{}  ·  {}", self.status.title, self.status.artist)
        } else if state.phase == Phase::Idle {
            "Ready when you are".to_string()
        } else {
            capitalised(state.phase.label())
        };
        // The room left for it once the clock and buttons have theirs.
        let moves = Marquee::moves(&line, size::BODY, 150.0);
        (line, moves)
    }

    /// One always-on-top line: the clock, what is playing drifting past, and
    /// the buttons that matter.
    pub(super) fn mini_view(&self) -> Element<'_, Message> {
        let look = self.look();
        let state = self.engine.state();
        let action = match (state.phase, state.running) {
            (Phase::Idle, _) | (_, false) => ("Start", Message::Start),
            (Phase::Focus, true) => ("Break", Message::Skip),
            (_, true) => ("Focus", Message::Skip),
        };
        let (line, _) = self.mini_line();
        let drift = canvas(Marquee {
            text: line,
            time: self.time(),
            size: size::BODY,
            color: look.muted,
        })
        .width(Length::Fill)
        .height(size::CONTROL);

        let mut strip = row![
            ui::digits(&state.display_time(), 28.0, look.text),
            space().width(4),
            drift,
        ]
        .spacing(6)
        .align_y(Alignment::Center);
        if self.settings().music.enabled && self.status.available {
            strip = strip.push(ui::symbol(
                look,
                if self.status.playing {
                    Glyph::Pause
                } else {
                    Glyph::Play
                },
                Some(Message::Player(Command::TogglePlay)),
            ));
        }
        strip = strip.push(ui::push(look, action.0, Kind::Main).on_press(action.1));
        if state.phase != Phase::Idle {
            strip = strip.push(ui::push(look, "Wrap up", Kind::Quiet).on_press(Message::Stop));
        }
        strip = strip.push(ui::symbol(look, Glyph::Large, Some(Message::ToggleMini)));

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
                .style(fill(alpha(look.text, 0.10))),
        ];
        let card = container(column![
            container(strip)
                .padding([0, 14])
                .height(Length::Fill)
                .center_y(Length::Fill),
            bar
        ])
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style {
            text_color: Some(look.text),
            background: Some(Background::Color(look.surface)),
            ..container::Style::default()
        });
        // Dragging anywhere that is not a button moves the window.
        mouse_area(card).on_press(Message::DragWindow).into()
    }
}
