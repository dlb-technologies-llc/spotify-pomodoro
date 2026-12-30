//! The settings screen. It only arranges things; every control comes from
//! [`ui`](super::ui).

use iced::widget::{column, container, row, scrollable};
use iced::{Alignment, Element, Length, Padding};
use pomodoro_core::settings::{
    AmbientSound, Appearance, BreakMusic, ChimeSound, Playlist, Shortcut, Visual,
};
use pomodoro_core::timer::Phase;

use super::ui::{self, Kind};
use super::{App, Change, Message};
use crate::ring::Glyph;
use crate::theme::{Look, size};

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
        ui::body(look, label),
        ui::field(look, "https://open.spotify.com/playlist/…", typed, on_input),
        ui::caption(look, note),
    ]
    .spacing(6)
    .padding(Padding::from([size::GAP, 0.0]))
    .into()
}

impl App {
    pub(super) fn settings_view(&self) -> Element<'_, Message> {
        let look = self.screen_look();
        let settings = self.settings();
        let music = &settings.music;
        let switch = |label: &'static str, on: bool, change: fn(bool) -> Change| {
            ui::line(look, label, ui::switch(look, on, change))
        };
        let level = |label: &'static str, value: f32, change: fn(f32) -> Change| {
            ui::line(
                look,
                label,
                ui::volume(look, value, size::FIELD, move |v| {
                    Message::Change(change(v))
                }),
            )
        };

        let timer = ui::group(
            look,
            "Timer",
            vec![
                switch(
                    "Start breaks on their own",
                    settings.auto_start_breaks,
                    Change::AutoStartBreaks,
                ),
                switch(
                    "Start focus on its own",
                    settings.auto_start_focus,
                    Change::AutoStartFocus,
                ),
                switch(
                    "Tell me when time is up",
                    settings.notifications,
                    Change::Notifications,
                ),
            ],
        );

        let sounds = ui::group(
            look,
            "Sounds",
            vec![
                ui::line(
                    look,
                    "Chime",
                    row![
                        ui::symbol(look, Glyph::Play, Some(Message::TestChime)),
                        ui::choice(look, &ChimeSound::ALL, settings.chime, Change::Chime),
                    ]
                    .spacing(size::GAP)
                    .align_y(Alignment::Center),
                ),
                level("Chime volume", settings.chime_volume, Change::ChimeVolume),
                ui::line(
                    look,
                    "Background sound",
                    ui::choice(look, &AmbientSound::ALL, settings.ambient, Change::Ambient),
                ),
                level(
                    "Background volume",
                    settings.ambient_volume,
                    Change::AmbientVolume,
                ),
                switch(
                    "Only while focusing",
                    settings.ambient_focus_only,
                    Change::AmbientFocusOnly,
                ),
            ],
        );

        let mut music_rows = vec![switch(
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
                ui::line(
                    look,
                    "During breaks",
                    ui::choice(look, &BreakMusic::ALL, music.on_break, Change::OnBreak),
                ),
            ]);
            match music.on_break {
                BreakMusic::Lower => {
                    music_rows.push(level(
                        "Break volume",
                        music.break_volume,
                        Change::BreakVolume,
                    ));
                }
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
                    "Play when I start",
                    music.play_on_start,
                    Change::PlayOnStart,
                ),
                switch(
                    "Pause when I wrap up",
                    music.pause_on_end,
                    Change::PauseOnEnd,
                ),
            ]);
        }
        let music_group = ui::group(look, "Music", music_rows);

        let shade = |label: &'static str, appearance: Appearance| {
            ui::push(
                look,
                label,
                if settings.appearance == appearance {
                    Kind::Chosen
                } else {
                    Kind::Quiet
                },
            )
            .on_press(Message::Change(Change::Appearance(appearance)))
        };
        let looks = ui::group(
            look,
            "Look",
            vec![
                ui::line(
                    look,
                    "Colours",
                    row![
                        shade("Dark", Appearance::Dark),
                        shade("Light", Appearance::Light)
                    ]
                    .spacing(6),
                ),
                ui::line(
                    look,
                    "Background",
                    ui::choice(look, &Visual::ALL, settings.visual, Change::Visual),
                ),
                switch(
                    "Move with the music",
                    settings.visual_reacts_to_audio,
                    Change::VisualReacts,
                ),
            ],
        );

        let location = self.data_file.as_ref().map_or_else(
            || "Your history isn't being saved right now.".to_string(),
            |path| format!("It all lives in one file on this PC: {}", path.display()),
        );
        let history = ui::group(
            look,
            "Your history",
            vec![
                ui::line(
                    look,
                    "Keep a copy somewhere safe",
                    ui::push(look, "Save a copy", Kind::Quiet).on_press(Message::Export),
                ),
                ui::line(
                    look,
                    "Add a copy you saved before",
                    ui::push(look, "Bring in", Kind::Quiet).on_press(Message::Import),
                ),
                container(ui::caption(look, location))
                    .padding(Padding::from([size::GAP, 0.0]))
                    .into(),
            ],
        );

        let mut app_rows = vec![
            switch(
                "Stay in the tray when closed",
                settings.close_to_tray,
                Change::CloseToTray,
            ),
            ui::line(
                look,
                "Close the app completely",
                ui::push(look, "Quit", Kind::Quiet).on_press(Message::Quit),
            ),
        ];
        // Restarting would end a session, so this is only offered between them.
        if self.new_version.is_some() && self.engine.state().phase == Phase::Idle {
            app_rows.insert(
                0,
                ui::line(
                    look,
                    "A new version is ready",
                    ui::push(look, "Restart", Kind::Quiet).on_press(Message::Update),
                ),
            );
        }
        let app = ui::group(look, "The app", app_rows);

        // Each shortcut shows its key; press the key's button, then the new key.
        let keys = ui::group(
            look,
            "Shortcuts",
            Shortcut::ALL
                .into_iter()
                .map(|shortcut| {
                    let waiting = self.rebinding == Some(shortcut);
                    ui::line(
                        look,
                        shortcut.label(),
                        if waiting {
                            ui::push(look, "Press a key", Kind::Chosen)
                                .on_press(Message::Rebind(None))
                        } else {
                            ui::push(look, settings.shortcuts.key(shortcut), Kind::Quiet)
                                .on_press(Message::Rebind(Some(shortcut)))
                        },
                    )
                })
                .collect(),
        );

        let footer = container(ui::caption(
            look,
            concat!("Spotify Pomodoro ", env!("CARGO_PKG_VERSION")),
        ))
        .center_x(Length::Fill);

        let page = column![
            timer,
            sounds,
            music_group,
            looks,
            keys,
            history,
            app,
            footer
        ]
        .spacing(size::EDGE)
        .max_width(size::PAGE);
        scrollable(
            container(page)
                .center_x(Length::Fill)
                .padding(Padding::from([size::GAP, size::EDGE]).bottom(size::EDGE)),
        )
        .height(Length::Fill)
        .into()
    }
}
