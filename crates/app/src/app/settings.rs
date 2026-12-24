//! The settings screen.

use iced::widget::{
    column, container, pick_list, row, scrollable, slider, space, text, text_input, toggler,
};
use iced::{Alignment, Element, Length, Padding};
use pomodoro_core::settings::{AmbientSound, Appearance, BreakMusic, ChimeSound, Playlist, Visual};
use pomodoro_core::timer::Preset;

use super::view::pill_button;
use super::{App, Change, Message};
use crate::theme::{Look, MONO, size};

/// How wide a drop-down or a volume control is, so their edges line up.
const WIDE: f32 = 168.0;

/// A titled card of settings.
fn section<'a>(
    look: Look,
    title: &'a str,
    rows: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut body = column![].spacing(size::ROW);
    for item in rows {
        body = body.push(item);
    }
    column![
        container(text(title).size(size::SMALL).color(look.muted)).padding([0.0, size::CARD]),
        container(body)
            .padding(size::CARD)
            .width(Length::Fill)
            .style(look.panel()),
    ]
    .spacing(8)
    .into()
}

/// A label on the left and a control on the right, one control tall.
fn setting<'a>(
    look: Look,
    label: &'a str,
    control: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    row![
        text(label).size(size::TEXT).color(look.text),
        space().width(Length::Fill),
        control.into(),
    ]
    .spacing(12)
    .height(size::CONTROL)
    .align_y(Alignment::Center)
    .into()
}

fn switch<'a>(
    look: Look,
    label: &'a str,
    on: bool,
    change: fn(bool) -> Change,
) -> Element<'a, Message> {
    setting(
        look,
        label,
        toggler(on)
            .size(24)
            .style(look.switch())
            .on_toggle(move |value| Message::Change(change(value))),
    )
}

/// A drop-down, the same width and height wherever it appears.
fn choice<'a, T>(
    look: Look,
    label: &'a str,
    options: &'a [T],
    chosen: T,
    change: fn(T) -> Change,
) -> Element<'a, Message>
where
    T: ToString + PartialEq + Clone + 'a,
{
    setting(
        look,
        label,
        pick_list(options, Some(chosen), move |v| Message::Change(change(v)))
            .text_size(size::TEXT)
            .padding([7, 12])
            .width(WIDE)
            .style(look.pick_list()),
    )
}

/// A volume from quiet to full, with its value shown beside it.
fn volume<'a>(
    look: Look,
    label: &'a str,
    value: f32,
    change: fn(f32) -> Change,
) -> Element<'a, Message> {
    setting(
        look,
        label,
        row![
            slider(0.0..=1.0, value, move |v| Message::Change(change(v)))
                .step(0.01_f32)
                .style(look.slider()),
            text(format!("{:.0}%", value * 100.0))
                .size(size::SMALL)
                .font(MONO)
                .color(look.muted)
                .width(36)
                .align_x(Alignment::End),
        ]
        .spacing(8)
        .width(WIDE)
        .align_y(Alignment::Center),
    )
}

/// A place to paste a Spotify link, with a line saying how it was understood.
fn link<'a>(
    look: Look,
    label: &'a str,
    typed: &'a str,
    saved: &Option<Playlist>,
    on_input: fn(String) -> Message,
) -> Element<'a, Message> {
    let note = match (typed.trim().is_empty(), saved) {
        (true, _) => "Paste a playlist, album or artist link from Spotify.",
        (false, Some(playlist)) if Playlist::parse(typed).as_ref() == Some(playlist) => "Got it.",
        _ => "That doesn't look like a Spotify link yet.",
    };
    column![
        text(label).size(size::TEXT).color(look.text),
        text_input("https://open.spotify.com/playlist/…", typed)
            .on_input(on_input)
            .padding([8, 12])
            .size(13)
            .style(look.input()),
        text(note).size(size::SMALL).color(look.muted),
    ]
    .spacing(6)
    .into()
}

impl App {
    pub(super) fn settings_view(&self) -> Element<'_, Message> {
        let look = self.look();
        let settings = self.settings();
        let timer = settings.timer;
        let music = &settings.music;

        let presets = row(
            [Preset::Short, Preset::Classic, Preset::Long, Preset::Custom].map(|preset| {
                pill_button(
                    look,
                    preset.label(),
                    timer.preset == preset,
                    Message::Change(Change::Preset(preset)),
                )
                .into()
            }),
        )
        .spacing(6);

        let mut timer_rows: Vec<Element<'_, Message>> = vec![presets.into()];
        timer_rows.extend(self.timer_steppers());
        timer_rows.extend([
            switch(
                look,
                "Start breaks on their own",
                settings.auto_start_breaks,
                Change::AutoStartBreaks,
            ),
            switch(
                look,
                "Start focus on its own",
                settings.auto_start_focus,
                Change::AutoStartFocus,
            ),
        ]);
        let timer_section = section(look, "Your timer", timer_rows);

        let sound_section = section(
            look,
            "Sounds",
            vec![
                setting(
                    look,
                    "Chime",
                    row![
                        pill_button(look, "Try it", false, Message::TestChime),
                        pick_list(ChimeSound::ALL, Some(settings.chime), |v| Message::Change(
                            Change::Chime(v)
                        ))
                        .text_size(size::TEXT)
                        .padding([7, 12])
                        .width(WIDE - 84.0)
                        .style(look.pick_list()),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                ),
                volume(
                    look,
                    "Chime volume",
                    settings.chime_volume,
                    Change::ChimeVolume,
                ),
                choice(
                    look,
                    "Background sound",
                    &AmbientSound::ALL,
                    settings.ambient,
                    Change::Ambient,
                ),
                volume(
                    look,
                    "Background volume",
                    settings.ambient_volume,
                    Change::AmbientVolume,
                ),
                switch(
                    look,
                    "Only while focusing",
                    settings.ambient_focus_only,
                    Change::AmbientFocusOnly,
                ),
            ],
        );

        let mut music_rows = vec![switch(
            look,
            "Control Spotify",
            music.enabled,
            Change::MusicEnabled,
        )];
        if music.enabled {
            music_rows.extend([
                link(
                    look,
                    "Focus playlist",
                    &self.focus_link,
                    &music.focus_playlist,
                    Message::FocusLink,
                ),
                choice(
                    look,
                    "During breaks",
                    &BreakMusic::ALL,
                    music.on_break,
                    Change::OnBreak,
                ),
            ]);
            match music.on_break {
                BreakMusic::Lower => music_rows.push(volume(
                    look,
                    "Break volume",
                    music.break_volume,
                    Change::BreakVolume,
                )),
                BreakMusic::Playlist => music_rows.push(link(
                    look,
                    "Break playlist",
                    &self.break_link,
                    &music.break_playlist,
                    Message::BreakLink,
                )),
                BreakMusic::Keep | BreakMusic::Pause => {}
            }
            music_rows.extend([
                switch(
                    look,
                    "Play when I start",
                    music.play_on_start,
                    Change::PlayOnStart,
                ),
                switch(
                    look,
                    "Pause when I wrap up",
                    music.pause_on_end,
                    Change::PauseOnEnd,
                ),
            ]);
        }
        let music_section = section(look, "Music", music_rows);

        let look_section = section(
            look,
            "Look",
            vec![
                setting(
                    look,
                    "Colours",
                    row![
                        pill_button(
                            look,
                            "Dark",
                            settings.appearance == Appearance::Dark,
                            Message::Change(Change::Appearance(Appearance::Dark))
                        ),
                        pill_button(
                            look,
                            "Light",
                            settings.appearance == Appearance::Light,
                            Message::Change(Change::Appearance(Appearance::Light))
                        ),
                    ]
                    .spacing(6),
                ),
                choice(
                    look,
                    "Background",
                    &Visual::ALL,
                    settings.visual,
                    Change::Visual,
                ),
                switch(
                    look,
                    "Move with the music",
                    settings.visual_reacts_to_audio,
                    Change::VisualReacts,
                ),
            ],
        );

        let app_section = section(
            look,
            "The app",
            vec![
                switch(
                    look,
                    "Tell me when time is up",
                    settings.notifications,
                    Change::Notifications,
                ),
                switch(
                    look,
                    "Stay in the tray when closed",
                    settings.close_to_tray,
                    Change::CloseToTray,
                ),
                setting(
                    look,
                    "Close the app completely",
                    pill_button(look, "Quit", false, Message::Quit),
                ),
            ],
        );

        let location = self.data_file.as_ref().map_or_else(
            || "Your history isn't being saved right now.".to_string(),
            |path| format!("It all lives in one file on this PC: {}", path.display()),
        );
        let data_section = section(
            look,
            "Your history",
            vec![
                row![
                    pill_button(look, "Save a copy", false, Message::Export),
                    pill_button(look, "Bring in a copy", false, Message::Import),
                ]
                .spacing(8)
                .into(),
                text(location).size(size::SMALL).color(look.muted).into(),
            ],
        );

        let footer = column![
            text("Space starts or moves on · S wraps up · M mini · P play or pause · N next track")
                .size(size::SMALL)
                .color(look.muted)
                .center(),
            text(concat!("Spotify Pomodoro ", env!("CARGO_PKG_VERSION")))
                .size(size::SMALL)
                .color(look.muted),
        ]
        .spacing(4)
        .width(Length::Fill)
        .align_x(Alignment::Center);

        let page = column![
            timer_section,
            sound_section,
            music_section,
            look_section,
            app_section,
            data_section,
            footer,
        ]
        .spacing(size::EDGE)
        .max_width(560);
        scrollable(
            container(page)
                .center_x(Length::Fill)
                .padding(Padding::from([8.0, size::EDGE]).bottom(size::EDGE)),
        )
        .height(Length::Fill)
        .into()
    }
}
