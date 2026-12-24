//! The frame every screen shares, the timer screen, the now-playing card and
//! the mini mode.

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
use crate::ring::{Buddy, Glyph, Icon, Ring};
use crate::theme::{Look, MONO, MONO_LIGHT, alpha, size};
use crate::visual::{Backdrop, Halo, Scene};

/// Diameter of the progress ring, and the side of the square around it
/// that the sound-reactive halo is drawn in.
const RING: f32 = 280.0;
const HALO: f32 = 344.0;

/// `focus` becomes `Focus`.
fn capitalised(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// A quiet pill button, the height of every other control.
pub(super) fn pill_button<'a>(
    look: Look,
    label: &'a str,
    selected: bool,
    message: Message,
) -> iced::widget::Button<'a, Message> {
    button(container(text(label).size(size::TEXT)).center_y(Length::Fill))
        .padding([0, 16])
        .height(size::CONTROL)
        .style(look.chip(selected))
        .on_press(message)
}

/// A number you can type, with a button either side to nudge it by `step`.
pub(super) fn stepper(
    look: Look,
    value: u32,
    step: u32,
    (min, max): (u32, u32),
    change: fn(u32) -> Change,
) -> Element<'static, Message> {
    let nudge = |label: &'static str, target: Option<u32>| {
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
            .padding([7, 4])
            .width(54)
            .align_x(Alignment::Center)
            .style(look.input()),
        nudge("+", up),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

/// A round button holding one symbol.
fn icon_button<'a>(glyph: Glyph, look: Look, message: Message) -> Element<'a, Message> {
    const SYMBOL: f32 = 14.0;
    button(
        canvas(Icon {
            glyph,
            color: look.text,
        })
        .width(SYMBOL)
        .height(SYMBOL),
    )
    .padding((size::CONTROL - SYMBOL) / 2.0)
    .style(look.chip(false))
    .on_press(message)
    .into()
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
        let mut page = column![
            self.top_bar(),
            container(screen).width(Length::Fill).height(Length::Fill)
        ];
        if let Some((notice, _)) = &self.notice {
            page = page.push(
                container(
                    container(text(notice.as_str()).size(13))
                        .padding([10, 16])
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

    /// The companion, the three screens as tabs, and the way into mini mode.
    fn top_bar(&self) -> Element<'_, Message> {
        let look = self.look();
        let tab = |label: &'static str, screen: Screen| {
            button(container(text(label).size(13)).center_y(Length::Fill))
                .padding([0, 16])
                .height(30)
                .style(look.tab(self.screen == screen))
                .on_press(Message::Go(screen))
        };
        let tabs = container(
            row![
                tab("Timer", Screen::Timer),
                tab("Stats", Screen::Stats),
                tab("Settings", Screen::Settings),
            ]
            .spacing(2),
        )
        .padding(4)
        .style(look.pill());
        let buddy = canvas(Buddy {
            resting: self.engine.state().phase.is_break(),
            time: self.time(),
            look,
        })
        .width(size::CONTROL)
        .height(size::CONTROL);
        let bar = row![
            buddy,
            space().width(Length::Fill),
            tabs,
            space().width(Length::Fill),
            icon_button(Glyph::Small, look, Message::ToggleMini),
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

    /// The durations of a hand-made timer, each a typeable number with
    /// buttons either side.
    pub(super) fn timer_steppers(&self) -> Vec<Element<'_, Message>> {
        let look = self.look();
        let timer = self.settings().timer;
        let line = |label: &'static str,
                    unit: &'static str,
                    control: Element<'static, Message>|
         -> Element<'_, Message> {
            row![
                text(label).size(size::TEXT).color(look.text),
                text(unit).size(size::SMALL).color(look.muted),
                space().width(Length::Fill),
                control
            ]
            .spacing(8)
            .height(size::CONTROL)
            .align_y(Alignment::Center)
            .into()
        };
        let minutes = (1, 240);
        vec![
            line(
                "Focus",
                "minutes",
                stepper(
                    look,
                    timer.focus_seconds / 60,
                    5,
                    minutes,
                    Change::FocusMinutes,
                ),
            ),
            line(
                "Break",
                "minutes",
                stepper(
                    look,
                    timer.break_seconds / 60,
                    1,
                    minutes,
                    Change::BreakMinutes,
                ),
            ),
            line(
                "Long break",
                "minutes",
                stepper(
                    look,
                    timer.long_break_seconds / 60,
                    5,
                    minutes,
                    Change::LongBreakMinutes,
                ),
            ),
            line(
                "Long break after",
                "rounds",
                stepper(
                    look,
                    timer.long_break_every,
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
        let idle = state.phase == Phase::Idle;

        let middle: Element<'_, Message> = if self.builder {
            let mut body = column![
                text("Make your own").size(18).color(look.text),
                text("Whatever rhythm suits you today.")
                    .size(13)
                    .color(look.muted),
                space().height(2),
            ]
            .spacing(size::ROW);
            for line in self.timer_steppers() {
                body = body.push(line);
            }
            container(body)
                .padding(20)
                .width(Length::Fill)
                .max_width(400)
                .style(look.panel())
                .into()
        } else {
            self.dial()
        };

        let primary = |label: &'static str, message: Message| {
            button(
                text(label)
                    .size(16)
                    .center()
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
            .padding(0)
            .width(190)
            .height(48)
            .style(look.primary_button())
            .on_press(message)
        };
        let controls: Element<'_, Message> = match (state.phase, state.running) {
            _ if self.builder => primary("Looks good", Message::Builder(false)).into(),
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
                button(container(text("Wrap up").size(size::TEXT)).center_y(Length::Fill))
                    .padding([0, 20])
                    .height(48)
                    .style(look.chip(false))
                    .on_press(Message::Stop),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .into(),
        };

        // The rhythms are only offered while nothing is running, so a
        // session in progress has nothing to fiddle with.
        let below: Element<'_, Message> = if idle {
            row(Preset::NAMED
                .map(|preset| {
                    pill_button(
                        look,
                        preset.label(),
                        state.config.preset == preset && !self.builder,
                        Message::Change(Change::Preset(preset)),
                    )
                    .into()
                })
                .into_iter()
                .chain([pill_button(
                    look,
                    "Custom",
                    state.config.preset == Preset::Custom || self.builder,
                    Message::Builder(!self.builder),
                )
                .into()]))
            .spacing(6)
            .into()
        } else {
            // A quiet note of what has been done, with nothing to measure up to.
            let today = &self.stats.today;
            let note = match today.pomodoros {
                0 => "Enjoy this one.".to_string(),
                1 => format!(
                    "1 session today · {} of focus",
                    format_duration(today.focus_seconds)
                ),
                n => format!(
                    "{n} sessions today · {} of focus",
                    format_duration(today.focus_seconds)
                ),
            };
            container(text(note).size(13).color(look.muted))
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
        .spacing(size::ROW)
        .align_x(Alignment::Center);
        container(page.max_width(560))
            .center_x(Length::Fill)
            .padding(Padding::from([0.0, size::EDGE]).bottom(size::EDGE))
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

        let hour = chrono::Timelike::hour(&chrono::Local::now());
        let phase_label = match (state.phase, state.is_overtime()) {
            (Phase::Idle, _) => match hour {
                5..=11 => "Good morning".to_string(),
                12..=17 => "Good afternoon".to_string(),
                18..=22 => "Good evening".to_string(),
                _ => "Up late? Be kind to yourself".to_string(),
            },
            (phase, true) => format!("{} · take your time", capitalised(phase.label())),
            (phase, false) => capitalised(phase.label()),
        };
        let clock = column![
            text(phase_label).size(14).color(look.muted),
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

    /// What Spotify is playing: the whole name, then the buttons and volume.
    fn now_playing(&self) -> Element<'_, Message> {
        let look = self.look();
        if !self.settings().music.enabled {
            return space().height(0).into();
        }
        if !self.status.available {
            return container(
                row![
                    text("Spotify isn't open")
                        .size(size::TEXT)
                        .color(look.muted),
                    space().width(Length::Fill),
                    pill_button(look, "Open Spotify", false, Message::OpenSpotify),
                ]
                .align_y(Alignment::Center),
            )
            .padding(size::CARD)
            .width(Length::Fill)
            .style(look.panel())
            .into();
        }

        const ART: f32 = 48.0;
        let art: Element<'_, Message> = match &self.artwork {
            Some(handle) => image(handle.clone())
                .width(ART)
                .height(ART)
                .border_radius(12)
                .into(),
            None => container(space().width(ART).height(ART))
                .style(move |_| container::Style {
                    background: Some(Background::Color(alpha(look.accent, 0.25))),
                    border: Border {
                        radius: 12.0.into(),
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
        let names = column![
            text(title).size(15).color(look.text),
            text(artist).size(13).color(look.muted),
        ]
        .spacing(3)
        .width(Length::Fill);

        let mut controls = row![
            icon_button(Glyph::Previous, look, Message::Player(Command::Previous)),
            icon_button(
                if self.status.playing {
                    Glyph::Pause
                } else {
                    Glyph::Play
                },
                look,
                Message::Player(Command::TogglePlay),
            ),
            icon_button(Glyph::Next, look, Message::Player(Command::Next)),
        ]
        .spacing(6)
        .align_y(Alignment::Center);
        if let Some(volume) = self.volume() {
            controls = controls
                .push(space().width(6))
                .push(
                    slider(0.0..=1.0, volume, |v| {
                        Message::Player(Command::SetVolume(v))
                    })
                    .step(0.002_f32)
                    .style(look.slider()),
                )
                .push(
                    text(format!("{:>3.0}", volume * 100.0))
                        .size(size::SMALL)
                        .font(MONO)
                        .color(look.muted),
                );
        }
        container(
            column![
                row![art, names].spacing(12).align_y(Alignment::Center),
                controls
            ]
            .spacing(12),
        )
        .padding(size::CARD)
        .width(Length::Fill)
        .style(look.panel())
        .into()
    }

    /// A small always-on-top card: the clock and main action, with what is
    /// playing written out in full underneath.
    pub(super) fn mini_view(&self) -> Element<'_, Message> {
        let look = self.look();
        let state = self.engine.state();
        let action = match (state.phase, state.running) {
            (Phase::Idle, _) | (_, false) => ("Start", Message::Start),
            (Phase::Focus, true) => ("Break", Message::Skip),
            (_, true) => ("Focus", Message::Skip),
        };
        let phase = if state.phase == Phase::Idle {
            "Ready when you are".to_string()
        } else {
            capitalised(state.phase.label())
        };
        let playing = !self.status.title.is_empty() && self.settings().music.enabled;
        let under = if playing {
            format!("{} · {}", self.status.title, self.status.artist)
        } else {
            phase
        };
        let top = row![
            text(state.display_time())
                .size(32)
                .font(MONO_LIGHT)
                .color(look.text),
            space().width(Length::Fill),
            button(container(text(action.0).size(13)).center_y(Length::Fill))
                .padding([0, 16])
                .height(size::CONTROL)
                .style(look.primary_button())
                .on_press(action.1),
            button(container(text("Wrap up").size(13)).center_y(Length::Fill))
                .padding([0, 12])
                .height(size::CONTROL)
                .style(look.chip(false))
                .on_press_maybe((state.phase != Phase::Idle).then_some(Message::Stop)),
            icon_button(Glyph::Large, look, Message::ToggleMini),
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
        let card = container(column![
            container(
                column![
                    top,
                    // Room for two lines, so a long name is still all there.
                    container(text(under).size(size::SMALL).color(look.muted))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .clip(true),
                ]
                .spacing(6)
            )
            .padding(Padding::from([10, 14]).bottom(6))
            .height(Length::Fill),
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
        mouse_area(card).on_press(Message::DragWindow).into()
    }
}
