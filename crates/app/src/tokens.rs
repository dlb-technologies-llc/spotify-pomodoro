//! The design tokens: every colour, typeface, size, radius and timing the
//! app uses, in one place, the way a stylesheet keeps its variables in
//! `:root`. Change a value here and it changes everywhere.
//!
//! Nothing else in the app writes a colour, a font, a pixel size or a
//! duration by hand. `theme.rs` turns these into widget styles and
//! `app/ui.rs` turns those into controls.

use iced::Color;

const fn rgb(hex: u32) -> Color {
    Color::from_rgb8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Colours. Each palette has the same names.
pub mod color {
    use super::rgb;
    use iced::Color;

    /// The colours of one appearance.
    pub struct Palette {
        /// The window behind everything.
        pub background: Color,
        /// Cards and wells.
        pub surface: Color,
        /// Text.
        pub ink: Color,
        /// Quieter text.
        pub muted: Color,
        /// Something went wrong.
        pub danger: Color,
        /// Text on a filled main button.
        pub on_accent: Color,
        /// Focus: the main colour and its partner for gradients.
        pub focus: (Color, Color),
        /// A short break.
        pub rest: (Color, Color),
        /// A long break.
        pub long_rest: (Color, Color),
    }

    /// A night sky with cream ink. Sakura, mint and lilac.
    pub const DARK: Palette = Palette {
        background: rgb(0x1A_17_30),
        surface: rgb(0x2A_25_4B),
        ink: rgb(0xF7_EF_E5),
        muted: rgb(0xAB_A3_C8),
        danger: rgb(0xFF_8E_8E),
        on_accent: rgb(0x2A_17_30),
        focus: (rgb(0xFF_9D_BB), rgb(0xFF_C3_8B)),
        rest: (rgb(0x8D_E4_CF), rgb(0x8F_BF_FF)),
        long_rest: (rgb(0xC5_B3_FF), rgb(0x8D_E4_CF)),
    };

    /// Milk paper with plum ink, and deeper versions of the same three.
    pub const LIGHT: Palette = Palette {
        background: rgb(0xFB_F3_EC),
        surface: rgb(0xFF_FF_FF),
        ink: rgb(0x3A_2E_4D),
        muted: rgb(0x7B_6F_8E),
        danger: rgb(0xC2_3B_4A),
        on_accent: rgb(0xFF_FF_FF),
        focus: (rgb(0xDD_5C_89), rgb(0xE7_93_48)),
        rest: (rgb(0x2B_97_84), rgb(0x4A_7F_D0)),
        long_rest: (rgb(0x7A_5D_D4), rgb(0x2B_97_84)),
    };

    /// The knob of a switch or slider, in both appearances.
    pub const KNOB: Color = Color::WHITE;
}

/// How strongly one colour is laid over another, from 0 to 1.
pub mod tint {
    /// A card over the animated background.
    pub const CARD_DARK: f32 = 0.72;
    pub const CARD_LIGHT: f32 = 0.86;
    /// The track behind the tabs.
    pub const BAR_DARK: f32 = 0.62;
    pub const BAR_LIGHT: f32 = 0.80;
    /// The outline of a card, button or field.
    pub const LINE: f32 = 0.12;
    /// The fill of a quiet button or field.
    pub const FILL: f32 = 0.05;
    /// The same, with the pointer over it.
    pub const HOVER: f32 = 0.10;
    /// The fill of the chosen option, in the phase colour.
    pub const CHOSEN: f32 = 0.24;
    /// The track of a switch that is off, or the empty part of a slider.
    pub const TRACK: f32 = 0.16;
    /// The glow under the main button.
    pub const GLOW: f32 = 0.30;
}

/// Type: one family, Fredoka, round and friendly without being babyish.
pub mod font {
    use iced::Font;
    use iced::font::{Family, Weight};

    const fn fredoka(weight: Weight) -> Font {
        Font {
            family: Family::Name("Fredoka"),
            weight,
            ..Font::DEFAULT
        }
    }

    /// The clock and other large numbers.
    pub const LIGHT: Font = fredoka(Weight::Light);
    /// Everything that is read.
    pub const REGULAR: Font = fredoka(Weight::Normal);
    /// Buttons, headings and values.
    pub const MEDIUM: Font = fredoka(Weight::Medium);
}

/// Sizes, in pixels.
pub mod size {
    /// Notes and captions.
    pub const CAPTION: f32 = 12.5;
    /// Labels, buttons and values.
    pub const BODY: f32 = 14.5;
    /// Headings above a group, and the words on the main button.
    pub const HEADING: f32 = 16.0;
    /// The one large number on a screen.
    pub const DISPLAY: f32 = 34.0;
    /// The clock, and the clock in mini mode.
    pub const CLOCK: f32 = 76.0;
    pub const MINI_CLOCK: f32 = 28.0;

    /// The height of every button, field and drop-down.
    pub const CONTROL: f32 = 32.0;
    /// The height of the main action on the timer screen, and its width.
    pub const HERO: f32 = 46.0;
    pub const HERO_WIDE: f32 = 196.0;
    /// The height of a row holding a label and a control.
    pub const LINE: f32 = 38.0;
    /// The height of a row holding a label and a value.
    pub const FACT: f32 = 30.0;
    /// The width of drop-downs and volume controls, so their edges line up.
    pub const FIELD: f32 = 156.0;
    /// A switch, and the symbol inside a round button.
    pub const SWITCH: f32 = 24.0;
    pub const SYMBOL: f32 = 12.0;
    /// One tab in the top bar.
    pub const TAB: f32 = 82.0;
    pub const TAB_TALL: f32 = 30.0;
    /// The progress ring, and the square its halo is drawn in.
    pub const RING: f32 = 280.0;
    pub const HALO: f32 = 344.0;
    /// Cover art beside the track name.
    pub const ART: f32 = 48.0;
    /// One of the dots that count rounds.
    pub const DOT: f32 = 8.0;

    /// Space between the window edge and its contents, and between groups.
    pub const EDGE: f32 = 18.0;
    /// Space inside a card.
    pub const CARD: f32 = 16.0;
    /// Space between a heading and its card, and between small things.
    pub const GAP: f32 = 8.0;
    /// The widest a screen's contents grow.
    pub const PAGE: f32 = 560.0;

    /// The window: as it opens, at its smallest, and in mini mode.
    pub const WINDOW: (f32, f32) = (440.0, 720.0);
    pub const WINDOW_MIN: (f32, f32) = (380.0, 620.0);
    pub const WINDOW_MINI: (f32, f32) = (480.0, 54.0);
}

/// How round corners are.
pub mod radius {
    /// Buttons, fields, switches, tabs: fully round.
    pub const PILL: f32 = 999.0;
    /// Cards.
    pub const CARD: f32 = 22.0;
    /// Cover art and the list a drop-down opens.
    pub const SMALL: f32 = 14.0;
}

/// Movement. All of it answers something the person did.
pub mod motion {
    /// How many times a second anything that moves is redrawn.
    pub const FRAMES_PER_SECOND: u64 = 60;
    /// How long a newly chosen screen takes to settle, in milliseconds.
    pub const ARRIVE_MS: u64 = 320;
    /// How far it rises while doing so.
    pub const RISE: f32 = 14.0;
    /// The track name in mini mode: pixels a second, the pause before each
    /// lap in seconds, and the gap between laps.
    pub const DRIFT: f32 = 32.0;
    pub const DRIFT_REST: f32 = 1.6;
    pub const DRIFT_GAP: f32 = 48.0;
    /// How long the background takes to follow a change in the sound, in
    /// seconds. Longer is calmer.
    pub const SOUND_EASE: f32 = 0.35;
    /// How long the volume control trusts the hand over what Spotify
    /// reports, in milliseconds.
    pub const VOLUME_HOLD_MS: u64 = 900;
}
