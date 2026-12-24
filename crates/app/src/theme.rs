//! Colours and widget styles.

use iced::widget::{button, container, pick_list, slider, text_input, toggler};
use iced::{Background, Border, Color, Font, Shadow, Theme, Vector, font};
use pomodoro_core::settings::Appearance;
use pomodoro_core::timer::Phase;

/// The font used for the clock digits.
pub const MONO_LIGHT: Font = Font {
    family: font::Family::Name("DM Mono"),
    weight: font::Weight::Light,
    ..Font::DEFAULT
};

/// The font used for small numbers.
pub const MONO: Font = Font {
    family: font::Family::Name("DM Mono"),
    ..Font::DEFAULT
};

/// The rounded font used for everything that is not a number on a clock.
pub const ROUND: Font = Font::with_name("Varela Round");

/// The sizes every screen shares, so things line up.
pub mod size {
    /// Section titles and captions.
    pub const SMALL: f32 = 12.0;
    /// Labels, buttons and values.
    pub const TEXT: f32 = 14.0;
    /// The height of one control, and of one settings row.
    pub const CONTROL: f32 = 34.0;
    /// Space between the window edge and its contents, and between cards.
    pub const EDGE: f32 = 18.0;
    /// Space inside a card.
    pub const CARD: f32 = 16.0;
    /// Space between rows inside a card.
    pub const ROW: f32 = 10.0;
    /// How round a card's corners are.
    pub const ROUND: f32 = 20.0;
}

pub const fn rgb(hex: u32) -> Color {
    Color::from_rgb8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub fn alpha(color: Color, a: f32) -> Color {
    Color { a, ..color }
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

/// The colours in use for one appearance and timer phase.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub background: Color,
    pub surface: Color,
    pub text: Color,
    pub muted: Color,
    /// The phase colour: warm for focus, cool for breaks.
    pub accent: Color,
    /// A second phase colour for gradients.
    pub accent_alt: Color,
    pub danger: Color,
    pub dark: bool,
}

impl Look {
    pub fn new(appearance: Appearance, phase: Phase) -> Self {
        let dark = appearance == Appearance::Dark;
        let (accent, accent_alt) = match (phase, dark) {
            (Phase::Idle | Phase::Focus, true) => (rgb(0xF0_8F_B4), rgb(0xF4_B5_7C)),
            (Phase::Idle | Phase::Focus, false) => (rgb(0xB8_3F_74), rgb(0xC9_70_2E)),
            (Phase::Break, true) => (rgb(0x7F_D8_C4), rgb(0x7C_AC_F2)),
            (Phase::Break, false) => (rgb(0x1F_80_70), rgb(0x2F_62_B8)),
            (Phase::LongBreak, true) => (rgb(0xB8_9E_F6), rgb(0x7F_D8_C4)),
            (Phase::LongBreak, false) => (rgb(0x6A_4B_C4), rgb(0x1F_80_70)),
        };
        if dark {
            Self {
                background: rgb(0x14_11_1A),
                surface: rgb(0x21_1B_2B),
                text: rgb(0xEE_E9_F3),
                muted: rgb(0xA4_9B_B1),
                accent,
                accent_alt,
                danger: rgb(0xF0_7F_7F),
                dark,
            }
        } else {
            Self {
                background: rgb(0xF4_F1_F7),
                surface: rgb(0xFF_FF_FF),
                text: rgb(0x22_1C_2A),
                muted: rgb(0x63_5B_6E),
                accent,
                accent_alt,
                danger: rgb(0xB4_2F_3A),
                dark,
            }
        }
    }

    /// The iced theme, which built-in widget styles draw from.
    pub fn theme(&self) -> Theme {
        Theme::custom(
            if self.dark { "Dusk" } else { "Day" },
            iced::theme::Palette {
                background: self.background,
                text: self.text,
                primary: self.accent,
                success: self.accent,
                warning: self.accent_alt,
                danger: self.danger,
            },
        )
    }

    /// A translucent panel that lets the animated background show through.
    pub fn panel(self) -> impl Fn(&Theme) -> container::Style {
        move |_| container::Style {
            text_color: Some(self.text),
            background: Some(Background::Color(alpha(
                self.surface,
                if self.dark { 0.72 } else { 0.86 },
            ))),
            border: Border {
                color: alpha(self.text, 0.08),
                width: 1.0,
                radius: size::ROUND.into(),
            },
            shadow: Shadow {
                color: alpha(Color::BLACK, if self.dark { 0.22 } else { 0.07 }),
                offset: Vector::new(0.0, 4.0),
                blur_radius: 18.0,
            },
            snap: false,
        }
    }

    /// The plain window background, used when the animated one is off.
    pub fn backdrop(self) -> impl Fn(&Theme) -> container::Style {
        move |_| container::Style {
            text_color: Some(self.text),
            background: Some(Background::Color(self.background)),
            ..container::Style::default()
        }
    }

    /// The main action: a filled pill in the phase colour.
    pub fn primary_button(self) -> impl Fn(&Theme, button::Status) -> button::Style {
        move |_, status| {
            let base = match status {
                button::Status::Hovered => mix(self.accent, self.text, 0.15),
                button::Status::Pressed => mix(self.accent, self.background, 0.15),
                button::Status::Disabled => alpha(self.accent, 0.35),
                button::Status::Active => self.accent,
            };
            button::Style {
                background: Some(Background::Color(base)),
                text_color: if self.dark {
                    rgb(0x1B_12_1C)
                } else {
                    Color::WHITE
                },
                border: Border {
                    radius: 999.0.into(),
                    ..Border::default()
                },
                shadow: Shadow {
                    color: alpha(self.accent, 0.35),
                    offset: Vector::new(0.0, 4.0),
                    blur_radius: 18.0,
                },
                snap: false,
            }
        }
    }

    /// A quiet outlined pill. `selected` fills it lightly.
    pub fn chip(self, selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
        move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            let fill = match (selected, hovered) {
                (true, _) => alpha(self.accent, 0.22),
                (false, true) => alpha(self.text, 0.10),
                (false, false) => alpha(self.text, 0.04),
            };
            button::Style {
                background: Some(Background::Color(fill)),
                text_color: if selected {
                    self.accent
                } else if matches!(status, button::Status::Disabled) {
                    alpha(self.muted, 0.5)
                } else {
                    self.text
                },
                border: Border {
                    color: if selected {
                        alpha(self.accent, 0.6)
                    } else {
                        alpha(self.text, 0.12)
                    },
                    width: 1.0,
                    radius: 999.0.into(),
                },
                shadow: Shadow::default(),
                snap: false,
            }
        }
    }

    /// The rounded track that holds the screen tabs.
    pub fn pill(self) -> impl Fn(&Theme) -> container::Style {
        move |_| container::Style {
            text_color: Some(self.text),
            background: Some(Background::Color(alpha(
                self.surface,
                if self.dark { 0.62 } else { 0.80 },
            ))),
            border: Border {
                color: alpha(self.text, 0.07),
                width: 1.0,
                radius: 999.0.into(),
            },
            ..container::Style::default()
        }
    }

    /// One screen tab inside the [`pill`](Self::pill).
    pub fn tab(self, selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
        move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: match (selected, hovered) {
                    (true, _) => Some(Background::Color(alpha(self.accent, 0.24))),
                    (false, true) => Some(Background::Color(alpha(self.text, 0.07))),
                    (false, false) => None,
                },
                text_color: if selected { self.accent } else { self.muted },
                border: Border {
                    radius: 999.0.into(),
                    ..Border::default()
                },
                shadow: Shadow::default(),
                snap: false,
            }
        }
    }

    /// An on/off switch, as tall as the text beside it deserves.
    pub fn switch(self) -> impl Fn(&Theme, toggler::Status) -> toggler::Style {
        move |_, status| {
            let (on, hovered) = match status {
                toggler::Status::Active { is_toggled } => (is_toggled, false),
                toggler::Status::Hovered { is_toggled } => (is_toggled, true),
                toggler::Status::Disabled { is_toggled } => (is_toggled, false),
            };
            let track = match (on, hovered) {
                (true, false) => self.accent,
                (true, true) => mix(self.accent, self.text, 0.12),
                (false, false) => alpha(self.text, 0.16),
                (false, true) => alpha(self.text, 0.24),
            };
            toggler::Style {
                background: Background::Color(track),
                background_border_width: 0.0,
                background_border_color: Color::TRANSPARENT,
                foreground: Background::Color(if self.dark && !on {
                    self.text
                } else {
                    Color::WHITE
                }),
                foreground_border_width: 0.0,
                foreground_border_color: Color::TRANSPARENT,
                text_color: Some(self.text),
                border_radius: None,
                padding_ratio: 0.14,
            }
        }
    }

    pub fn input(self) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
        move |_, status| text_input::Style {
            background: Background::Color(alpha(self.text, 0.05)),
            border: Border {
                color: if matches!(status, text_input::Status::Focused { .. }) {
                    self.accent
                } else {
                    alpha(self.text, 0.12)
                },
                width: 1.0,
                radius: 12.0.into(),
            },
            icon: self.muted,
            placeholder: alpha(self.muted, 0.7),
            value: self.text,
            selection: alpha(self.accent, 0.35),
        }
    }

    pub fn slider(self) -> impl Fn(&Theme, slider::Status) -> slider::Style {
        move |_, status| {
            let held = !matches!(status, slider::Status::Active);
            slider::Style {
                rail: slider::Rail {
                    backgrounds: (
                        Background::Color(self.accent),
                        Background::Color(alpha(self.text, 0.14)),
                    ),
                    width: 6.0,
                    border: Border {
                        radius: 3.0.into(),
                        ..Border::default()
                    },
                },
                handle: slider::Handle {
                    shape: slider::HandleShape::Circle {
                        radius: if held { 9.0 } else { 8.0 },
                    },
                    background: Background::Color(Color::WHITE),
                    border_width: 2.0,
                    border_color: self.accent,
                },
            }
        }
    }

    pub fn pick_list(self) -> impl Fn(&Theme, pick_list::Status) -> pick_list::Style {
        move |_, _| pick_list::Style {
            text_color: self.text,
            placeholder_color: self.muted,
            handle_color: self.muted,
            background: Background::Color(alpha(self.text, 0.05)),
            border: Border {
                color: alpha(self.text, 0.12),
                width: 1.0,
                radius: 12.0.into(),
            },
        }
    }
}
