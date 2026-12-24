//! Colours and widget styles.

use iced::widget::overlay::menu;
use iced::widget::{button, container, pick_list, slider, text_input, toggler};
use iced::{Background, Border, Color, Font, Shadow, Theme, Vector, font};
use pomodoro_core::settings::Appearance;
use pomodoro_core::timer::Phase;

/// One family in three weights carries the whole app: Fredoka, round and
/// friendly without being babyish.
const fn fredoka(weight: font::Weight) -> Font {
    Font {
        family: font::Family::Name("Fredoka"),
        weight,
        ..Font::DEFAULT
    }
}

/// The clock and other large numbers.
pub const LIGHT: Font = fredoka(font::Weight::Light);
/// Everything that is read.
pub const REGULAR: Font = fredoka(font::Weight::Normal);
/// Buttons, headings and values.
pub const MEDIUM: Font = fredoka(font::Weight::Medium);

/// The sizes every screen shares. Nothing outside this module picks its own.
pub mod size {
    /// Notes and captions.
    pub const CAPTION: f32 = 12.5;
    /// Labels, buttons and values.
    pub const BODY: f32 = 14.5;
    /// Headings above a group.
    pub const HEADING: f32 = 16.0;
    /// The one large number on a screen.
    pub const DISPLAY: f32 = 34.0;
    /// The clock.
    pub const CLOCK: f32 = 76.0;
    /// The height of every button, field and drop-down.
    pub const CONTROL: f32 = 32.0;
    /// The height of the one main action on the timer screen.
    pub const HERO: f32 = 46.0;
    /// The height of a row holding a label and a control.
    pub const LINE: f32 = 38.0;
    /// The width of drop-downs and volume controls, so their edges line up.
    pub const FIELD: f32 = 156.0;
    /// Space between the window edge and its contents, and between groups.
    pub const EDGE: f32 = 18.0;
    /// Space inside a card.
    pub const CARD: f32 = 16.0;
    /// Space between a heading and its card, and between small things.
    pub const GAP: f32 = 8.0;
    /// How round a card's corners are. Controls are fully round.
    pub const ROUND: f32 = 22.0;
}

pub const fn rgb(hex: u32) -> Color {
    Color::from_rgb8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// `color` at `a` times its own opacity, so a faded palette stays faded.
pub fn alpha(color: Color, a: f32) -> Color {
    Color {
        a: color.a * a,
        ..color
    }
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
        // A night sky with cream ink, or milk paper with plum ink. Focus is
        // sakura pink, a break is mint, a long break is lilac.
        let (accent, accent_alt) = match (phase, dark) {
            (Phase::Idle | Phase::Focus, true) => (rgb(0xFF_9D_BB), rgb(0xFF_C3_8B)),
            (Phase::Idle | Phase::Focus, false) => (rgb(0xDD_5C_89), rgb(0xE7_93_48)),
            (Phase::Break, true) => (rgb(0x8D_E4_CF), rgb(0x8F_BF_FF)),
            (Phase::Break, false) => (rgb(0x2B_97_84), rgb(0x4A_7F_D0)),
            (Phase::LongBreak, true) => (rgb(0xC5_B3_FF), rgb(0x8D_E4_CF)),
            (Phase::LongBreak, false) => (rgb(0x7A_5D_D4), rgb(0x2B_97_84)),
        };
        if dark {
            Self {
                background: rgb(0x1A_17_30),
                surface: rgb(0x2A_25_4B),
                text: rgb(0xF7_EF_E5),
                muted: rgb(0xAB_A3_C8),
                accent,
                accent_alt,
                danger: rgb(0xFF_8E_8E),
                dark,
            }
        } else {
            Self {
                background: rgb(0xFB_F3_EC),
                surface: rgb(0xFF_FF_FF),
                text: rgb(0x3A_2E_4D),
                muted: rgb(0x7B_6F_8E),
                accent,
                accent_alt,
                danger: rgb(0xC2_3B_4A),
                dark,
            }
        }
    }

    /// The same colours at `opacity`, for a screen that is still arriving.
    pub fn faded(self, opacity: f32) -> Self {
        let fade = |color: Color| alpha(color, opacity);
        Self {
            surface: fade(self.surface),
            text: fade(self.text),
            muted: fade(self.muted),
            accent: fade(self.accent),
            accent_alt: fade(self.accent_alt),
            ..self
        }
    }

    /// A fixed colour that fades along with the rest.
    fn ink(self, color: Color) -> Color {
        alpha(color, self.text.a)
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
            shadow: Shadow::default(),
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
                text_color: self.ink(if self.dark {
                    rgb(0x2A_17_30)
                } else {
                    Color::WHITE
                }),
                border: Border {
                    radius: 999.0.into(),
                    ..Border::default()
                },
                shadow: Shadow {
                    color: alpha(self.accent, 0.30),
                    offset: Vector::new(0.0, 4.0),
                    blur_radius: 16.0,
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
                background: (!selected && hovered)
                    .then(|| Background::Color(alpha(self.text, 0.07))),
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
                foreground: Background::Color(self.ink(Color::WHITE)),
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
                radius: 999.0.into(),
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
                    background: Background::Color(self.ink(Color::WHITE)),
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
                radius: 999.0.into(),
            },
        }
    }

    /// The list a drop-down opens.
    pub fn menu(self) -> impl Fn(&Theme) -> menu::Style {
        move |_| menu::Style {
            background: Background::Color(mix(self.surface, self.text, 0.04)),
            border: Border {
                color: alpha(self.text, 0.12),
                width: 1.0,
                radius: 14.0.into(),
            },
            text_color: self.text,
            selected_text_color: self.accent,
            selected_background: Background::Color(alpha(self.accent, 0.18)),
            shadow: Shadow {
                color: alpha(Color::BLACK, 0.25),
                offset: Vector::new(0.0, 6.0),
                blur_radius: 18.0,
            },
        }
    }

    /// The rounded well a number sits in, with its buttons inside.
    pub fn well(self) -> impl Fn(&Theme) -> container::Style {
        move |_| container::Style {
            text_color: Some(self.text),
            background: Some(Background::Color(alpha(self.text, 0.05))),
            border: Border {
                color: alpha(self.text, 0.12),
                width: 1.0,
                radius: 999.0.into(),
            },
            ..container::Style::default()
        }
    }

    /// A button with no outline of its own, for use inside a well.
    pub fn flat(self) -> impl Fn(&Theme, button::Status) -> button::Style {
        move |_, status| button::Style {
            background: matches!(status, button::Status::Hovered | button::Status::Pressed)
                .then(|| Background::Color(alpha(self.text, 0.10))),
            text_color: self.text,
            border: Border {
                radius: 999.0.into(),
                ..Border::default()
            },
            shadow: Shadow::default(),
            snap: false,
        }
    }

    /// A text field with no outline of its own, for use inside a well.
    pub fn bare_input(self) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
        move |_, _| text_input::Style {
            background: Background::Color(Color::TRANSPARENT),
            border: Border::default(),
            icon: self.muted,
            placeholder: self.muted,
            value: self.text,
            selection: alpha(self.accent, 0.35),
        }
    }

    /// The highlight that glides behind the chosen tab.
    pub fn glow(self) -> impl Fn(&Theme) -> container::Style {
        move |_| container::Style {
            background: Some(Background::Color(alpha(self.accent, 0.24))),
            border: Border {
                radius: 999.0.into(),
                ..Border::default()
            },
            ..container::Style::default()
        }
    }
}
