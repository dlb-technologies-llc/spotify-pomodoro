//! The design system. Every button, field, switch, row and card in the app is
//! made here, from the sizes in [`size`], so the screens cannot drift apart.

use iced::widget::{
    Button, Text, button, canvas, column, container, pick_list, row, slider, space, text,
    text_input, toggler,
};
use iced::{Alignment, Color, Element, Length};

use super::{Change, Message};
use crate::ring::{Glyph, Icon};
use crate::theme::{LIGHT, Look, MEDIUM, alpha, size};

/// How much a button asks for attention.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The one thing to do next. Filled with the phase colour.
    Main,
    /// Everything else.
    Quiet,
    /// The option currently in effect, among several.
    Chosen,
}

/// Text that is read: labels and sentences.
pub fn body<'a>(look: Look, words: impl text::IntoFragment<'a>) -> Text<'a> {
    text(words).size(size::BODY).color(look.text)
}

/// A quieter line under or beside something.
pub fn caption<'a>(look: Look, words: impl text::IntoFragment<'a>) -> Text<'a> {
    text(words).size(size::CAPTION).color(look.muted)
}

/// A value, or anything else that should stand a little firmer than a label.
pub fn value<'a>(look: Look, words: impl text::IntoFragment<'a>) -> Text<'a> {
    text(words).size(size::BODY).font(MEDIUM).color(look.text)
}

/// A button. Every one in the app is this tall.
pub fn push<'a>(look: Look, label: &'a str, kind: Kind) -> Button<'a, Message> {
    let face = container(text(label).size(size::BODY).font(MEDIUM)).center_y(Length::Fill);
    let made = button(face).padding([0, 16]).height(size::CONTROL);
    match kind {
        Kind::Main => made.style(look.primary_button()),
        Kind::Quiet => made.style(look.chip(false)),
        Kind::Chosen => made.style(look.chip(true)),
    }
}

/// The main action on the timer screen, and the quiet one beside it: the
/// only buttons allowed to be taller than the rest.
pub fn hero<'a>(look: Look, label: &'a str, kind: Kind) -> Button<'a, Message> {
    let words = text(label).size(size::HEADING).font(MEDIUM);
    match kind {
        Kind::Main => button(words.center().width(Length::Fill).height(Length::Fill))
            .padding(0)
            .width(size::HERO_WIDE)
            .height(size::HERO)
            .style(look.primary_button()),
        _ => button(container(words).center_y(Length::Fill))
            .padding([0, 22])
            .height(size::HERO)
            .style(look.chip(false)),
    }
}

/// A round button holding one symbol. `None` shows it but turns it off.
pub fn symbol<'a>(look: Look, glyph: Glyph, message: Option<Message>) -> Element<'a, Message> {
    button(
        canvas(Icon {
            glyph,
            color: if message.is_some() {
                look.text
            } else {
                alpha(look.muted, 0.4)
            },
        })
        .width(size::SYMBOL)
        .height(size::SYMBOL),
    )
    .padding((size::CONTROL - size::SYMBOL) / 2.0)
    .style(look.chip(false))
    .on_press_maybe(message)
    .into()
}

/// A number you can type, in one rounded well with a button either side to
/// nudge it by `step`.
pub fn number(
    look: Look,
    value: u32,
    step: u32,
    (min, max): (u32, u32),
    change: fn(u32) -> Change,
) -> Element<'static, Message> {
    const SYMBOL: f32 = size::SYMBOL - 2.0;
    let nudge = |glyph: Glyph, target: Option<u32>| {
        button(
            canvas(Icon {
                glyph,
                color: if target.is_some() {
                    look.text
                } else {
                    alpha(look.muted, 0.4)
                },
            })
            .width(SYMBOL)
            .height(SYMBOL),
        )
        .padding((size::CONTROL - 2.0 - SYMBOL) / 2.0)
        .style(look.flat())
        .on_press_maybe(target.map(|next| Message::Change(change(next))))
    };
    // Buttons snap to multiples of the step, so 25 goes to 30, not 26.
    let down = (value > min).then(|| (value.saturating_sub(1) / step * step).max(min));
    let up = (value < max).then(|| ((value / step + 1) * step).min(max));
    container(
        row![
            nudge(Glyph::Minus, down),
            text_input("", &value.to_string())
                .on_input(move |typed| {
                    let digits: String =
                        typed.chars().filter(char::is_ascii_digit).take(3).collect();
                    digits.parse::<u32>().map_or(Message::Ignore, |number| {
                        Message::Change(change(number.clamp(min, max)))
                    })
                })
                .font(MEDIUM)
                .size(size::BODY)
                .padding(0)
                .width(40)
                .align_x(Alignment::Center)
                .style(look.bare_input()),
            nudge(Glyph::Plus, up),
        ]
        .align_y(Alignment::Center),
    )
    .padding(1)
    .height(size::CONTROL)
    .style(look.well())
    .into()
}

/// An on/off switch.
pub fn switch<'a>(look: Look, on: bool, change: fn(bool) -> Change) -> Element<'a, Message> {
    toggler(on)
        .size(size::SWITCH)
        .style(look.switch())
        .on_toggle(move |value| Message::Change(change(value)))
        .into()
}

/// A drop-down.
pub fn choice<'a, T>(
    look: Look,
    options: &'a [T],
    chosen: T,
    change: fn(T) -> Change,
) -> Element<'a, Message>
where
    T: ToString + PartialEq + Clone + 'a,
{
    pick_list(options, Some(chosen), move |v| Message::Change(change(v)))
        .text_size(size::BODY)
        .padding([6, 14])
        .width(size::FIELD)
        .style(look.pick_list())
        .menu_style(look.menu())
        .into()
}

/// A volume from silent to full.
pub fn volume<'a>(
    look: Look,
    value: f32,
    width: impl Into<Length>,
    message: impl Fn(f32) -> Message + 'a,
) -> Element<'a, Message> {
    container(
        slider(0.0..=1.0, value, message)
            .step(0.002_f32)
            .style(look.slider()),
    )
    .width(width)
    .center_y(size::CONTROL)
    .into()
}

/// A field for pasting or typing a line of text.
pub fn field<'a>(
    look: Look,
    hint: &'a str,
    typed: &'a str,
    on_input: fn(String) -> Message,
) -> Element<'a, Message> {
    text_input(hint, typed)
        .on_input(on_input)
        .padding([6, 14])
        .size(size::BODY)
        .style(look.input())
        .into()
}

/// A label on the left and a control on the right.
pub fn line<'a>(
    look: Look,
    label: &'a str,
    control: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    row![
        body(look, label),
        space().width(Length::Fill),
        control.into()
    ]
    .spacing(12)
    .height(size::LINE)
    .align_y(Alignment::Center)
    .into()
}

/// A translucent card over the animated background.
pub fn card<'a>(look: Look, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .padding(size::CARD)
        .width(Length::Fill)
        .style(look.panel())
        .into()
}

/// A group: a heading, then its card of rows.
pub fn group<'a>(
    look: Look,
    title: &'a str,
    rows: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    column![
        container(
            text(title)
                .size(size::HEADING)
                .font(MEDIUM)
                .color(look.text)
        )
        .padding([0.0, size::CARD]),
        container(column(rows))
            .padding([size::GAP, size::CARD])
            .width(Length::Fill)
            .style(look.panel()),
    ]
    .spacing(size::GAP)
    .into()
}

/// A time such as `25:00`, each digit in a box of the same width so the
/// clock does not shuffle sideways as it counts.
pub fn digits<'a>(time: &str, height: f32, color: Color) -> Element<'a, Message> {
    row(time.chars().map(|character| {
        let wide = if character.is_ascii_digit() {
            0.64
        } else {
            0.30
        };
        text(character.to_string())
            .size(height)
            .font(LIGHT)
            .wrapping(text::Wrapping::None)
            .color(color)
            .width(wide * height)
            .align_x(Alignment::Center)
            .into()
    }))
    .into()
}
