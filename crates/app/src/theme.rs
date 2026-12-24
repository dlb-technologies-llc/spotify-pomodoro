//! Widget styles, built from the values in `tokens.rs`.

use iced::widget::overlay::menu;
use iced::widget::{button, container, pick_list, slider, text_input, toggler};
use iced::{Background, Border, Color, Shadow, Theme, Vector};
use pomodoro_core::settings::Appearance;
use pomodoro_core::timer::Phase;

pub use crate::tokens::font::{LIGHT, MEDIUM, REGULAR};
pub use crate::tokens::size;
use crate::tokens::{color, radius, tint};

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
        let palette = if dark { &color::DARK } else { &color::LIGHT };
        let (accent, accent_alt) = match phase {
            Phase::Idle | Phase::Focus => palette.focus,
            Phase::Break => palette.rest,
            Phase::LongBreak => palette.long_rest,
        };
        Self {
            background: palette.background,
            surface: palette.surface,
            text: palette.ink,
            muted: palette.muted,
            accent,
            accent_alt,
            danger: palette.danger,
            dark,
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
                if self.dark {
                    tint::CARD_DARK
                } else {
                    tint::CARD_LIGHT
                },
            ))),
            border: Border {
                color: alpha(self.text, 0.08),
                width: 1.0,
                radius: radius::CARD.into(),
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
                    color::DARK.on_accent
                } else {
                    color::LIGHT.on_accent
                }),
                border: Border {
                    radius: radius::PILL.into(),
                    ..Border::default()
                },
                shadow: Shadow {
                    color: alpha(self.accent, tint::GLOW),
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
                (true, _) => alpha(self.accent, tint::CHOSEN),
                (false, true) => alpha(self.text, tint::HOVER),
                (false, false) => alpha(self.text, tint::FILL),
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
                        alpha(self.text, tint::LINE)
                    },
                    width: 1.0,
                    radius: radius::PILL.into(),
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
                if self.dark {
                    tint::BAR_DARK
                } else {
                    tint::BAR_LIGHT
                },
            ))),
            border: Border {
                color: alpha(self.text, 0.07),
                width: 1.0,
                radius: radius::PILL.into(),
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
                    radius: radius::PILL.into(),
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
                (false, false) => alpha(self.text, tint::TRACK),
                (false, true) => alpha(self.text, 0.24),
            };
            toggler::Style {
                background: Background::Color(track),
                background_border_width: 0.0,
                background_border_color: Color::TRANSPARENT,
                foreground: Background::Color(self.ink(color::KNOB)),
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
            background: Background::Color(alpha(self.text, tint::FILL)),
            border: Border {
                color: if matches!(status, text_input::Status::Focused { .. }) {
                    self.accent
                } else {
                    alpha(self.text, tint::LINE)
                },
                width: 1.0,
                radius: radius::PILL.into(),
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
                        Background::Color(alpha(self.text, tint::TRACK)),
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
                    background: Background::Color(self.ink(color::KNOB)),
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
            background: Background::Color(alpha(self.text, tint::FILL)),
            border: Border {
                color: alpha(self.text, tint::LINE),
                width: 1.0,
                radius: radius::PILL.into(),
            },
        }
    }

    /// The list a drop-down opens.
    pub fn menu(self) -> impl Fn(&Theme) -> menu::Style {
        move |_| menu::Style {
            background: Background::Color(mix(self.surface, self.text, 0.04)),
            border: Border {
                color: alpha(self.text, tint::LINE),
                width: 1.0,
                radius: radius::SMALL.into(),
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
            background: Some(Background::Color(alpha(self.text, tint::FILL))),
            border: Border {
                color: alpha(self.text, tint::LINE),
                width: 1.0,
                radius: radius::PILL.into(),
            },
            ..container::Style::default()
        }
    }

    /// A button with no outline of its own, for use inside a well.
    pub fn flat(self) -> impl Fn(&Theme, button::Status) -> button::Style {
        move |_, status| button::Style {
            background: matches!(status, button::Status::Hovered | button::Status::Pressed)
                .then(|| Background::Color(alpha(self.text, tint::HOVER))),
            text_color: self.text,
            border: Border {
                radius: radius::PILL.into(),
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
            background: Some(Background::Color(alpha(self.accent, tint::CHOSEN))),
            border: Border {
                radius: radius::PILL.into(),
                ..Border::default()
            },
            ..container::Style::default()
        }
    }
}
