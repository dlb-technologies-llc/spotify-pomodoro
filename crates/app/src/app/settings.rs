//! The settings screen.

use iced::widget::{
    button, column, container, pick_list, row, scrollable, slider, space, text, text_input, toggler,
};
use iced::{Alignment, Element, Length};
use pomodoro_core::settings::{AmbientSound, Appearance, BreakMusic, ChimeSound, Playlist, Visual};
use pomodoro_core::timer::Preset;

use super::{App, Change, FileKind, Message, Screen};
use crate::theme::{Look, MONO};

/// A titled group of settings.
fn section<'a>(
    look: Look,
    title: &'a str,
    rows: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut body = column![text(title).size(12).color(look.muted)].spacing(14);
    for item in rows {
        body = body.push(item);
    }
    container(body)
        .padding(16)
        .width(Length::Fill)
        .style(look.panel())
        .into()
}

/// A label on the left and a control on the right.
fn setting<'a>(
    look: Look,
    label: &'a str,
    control: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    row![
        text(label)
            .size(14)
            .color(look.text)
            .width(Length::FillPortion(5)),
        container(control.into())
            .width(Length::FillPortion(6))
            .align_right(Length::FillPortion(6)),
    ]
    .spacing(12)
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
        toggler(on).on_toggle(move |value| Message::Change(change(value))),
    )
}

/// A slider with its value shown beside it.
fn range<'a>(
    look: Look,
    label: &'a str,
    value: f32,
    (min, max, step): (f32, f32, f32),
    shown: String,
    change: impl Fn(f32) -> Change + 'a,
) -> Element<'a, Message> {
    setting(
        look,
        label,
        row![
            slider(min..=max, value, move |v| Message::Change(change(v)))
                .step(step)
                .style(look.slider()),
            text(shown)
                .size(12)
                .font(MONO)
                .color(look.muted)
                .width(54)
                .align_x(Alignment::End),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
}

impl App {
    pub(super) fn settings_view(&self) -> Element<'_, Message> {
        let look = self.look();
        let settings = self.settings();
        let timer = settings.timer;
        let music = &settings.music;
        let percent = |v: f32| format!("{:.0}%", v * 100.0);
        let minutes = |seconds: u32| format!("{} min", seconds / 60);
        let chip = |label: &'static str, selected: bool, message: Message| {
            button(text(label).size(13))
                .padding([6, 14])
                .style(look.chip(selected))
                .on_press(message)
        };
        let action = |label: &'static str, message: Message| {
            button(text(label).size(13))
                .padding([8, 14])
                .style(look.chip(false))
                .on_press(message)
        };
        let link_note = |text_value: &str, saved: &Option<Playlist>| -> String {
            match (text_value.trim().is_empty(), saved) {
                (true, _) => "Paste a playlist, album or artist link from Spotify.".into(),
                (false, Some(playlist))
                    if Playlist::parse(text_value).as_ref() == Some(playlist) =>
                {
                    "Saved.".into()
                }
                _ => "That doesn't look like a Spotify link.".into(),
            }
        };

        let presets = row(
            [Preset::Short, Preset::Classic, Preset::Long, Preset::Custom].map(|preset| {
                chip(
                    preset.label(),
                    timer.preset == preset,
                    Message::Change(Change::Preset(preset)),
                )
                .into()
            }),
        )
        .spacing(6);

        let timer_section = section(
            look,
            "TIMER",
            vec![
                presets.into(),
                range(
                    look,
                    "Focus",
                    timer.focus_seconds as f32 / 60.0,
                    (1.0, 120.0, 1.0),
                    minutes(timer.focus_seconds),
                    |v| Change::FocusMinutes(v as u32),
                ),
                range(
                    look,
                    "Break",
                    timer.break_seconds as f32 / 60.0,
                    (1.0, 60.0, 1.0),
                    minutes(timer.break_seconds),
                    |v| Change::BreakMinutes(v as u32),
                ),
                range(
                    look,
                    "Long break",
                    timer.long_break_seconds as f32 / 60.0,
                    (1.0, 90.0, 1.0),
                    minutes(timer.long_break_seconds),
                    |v| Change::LongBreakMinutes(v as u32),
                ),
                range(
                    look,
                    "Long break every",
                    timer.long_break_every as f32,
                    (2.0, 12.0, 1.0),
                    format!("{} focus", timer.long_break_every),
                    |v| Change::LongBreakEvery(v as u32),
                ),
                switch(
                    look,
                    "Start breaks automatically",
                    settings.auto_start_breaks,
                    Change::AutoStartBreaks,
                ),
                switch(
                    look,
                    "Start focus automatically",
                    settings.auto_start_focus,
                    Change::AutoStartFocus,
                ),
                range(
                    look,
                    "Daily goal",
                    settings.daily_goal as f32,
                    (0.0, 24.0, 1.0),
                    format!("{}", settings.daily_goal),
                    |v| Change::DailyGoal(v as u32),
                ),
            ],
        );

        let sound_section = section(
            look,
            "SOUND",
            vec![
                setting(
                    look,
                    "Chime",
                    row![
                        pick_list(ChimeSound::ALL, Some(settings.chime), |v| Message::Change(
                            Change::Chime(v)
                        ))
                        .text_size(14)
                        .style(look.pick_list()),
                        action("Test", Message::TestChime),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                ),
                range(
                    look,
                    "Chime volume",
                    settings.chime_volume,
                    (0.0, 1.0, 0.01),
                    percent(settings.chime_volume),
                    Change::ChimeVolume,
                ),
                setting(
                    look,
                    "Ambient sound",
                    pick_list(AmbientSound::ALL, Some(settings.ambient), |v| {
                        Message::Change(Change::Ambient(v))
                    })
                    .text_size(14)
                    .style(look.pick_list()),
                ),
                range(
                    look,
                    "Ambient volume",
                    settings.ambient_volume,
                    (0.0, 1.0, 0.01),
                    percent(settings.ambient_volume),
                    Change::AmbientVolume,
                ),
                switch(
                    look,
                    "Ambient only while focusing",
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
                column![
                    text("Focus playlist").size(14).color(look.text),
                    text_input("https://open.spotify.com/playlist/…", &self.focus_link)
                        .on_input(Message::FocusLink)
                        .padding([8, 12])
                        .size(13)
                        .style(look.input()),
                    text(link_note(&self.focus_link, &music.focus_playlist))
                        .size(12)
                        .color(look.muted),
                ]
                .spacing(6)
                .into(),
                setting(
                    look,
                    "During breaks",
                    pick_list(BreakMusic::ALL, Some(music.on_break), |v| {
                        Message::Change(Change::OnBreak(v))
                    })
                    .text_size(14)
                    .style(look.pick_list()),
                ),
            ]);
            match music.on_break {
                BreakMusic::Lower => music_rows.push(range(
                    look,
                    "Break volume",
                    music.break_volume,
                    (0.0, 1.0, 0.01),
                    percent(music.break_volume),
                    Change::BreakVolume,
                )),
                BreakMusic::Playlist => music_rows.push(
                    column![
                        text("Break playlist").size(14).color(look.text),
                        text_input("https://open.spotify.com/playlist/…", &self.break_link)
                            .on_input(Message::BreakLink)
                            .padding([8, 12])
                            .size(13)
                            .style(look.input()),
                        text(link_note(&self.break_link, &music.break_playlist))
                            .size(12)
                            .color(look.muted),
                    ]
                    .spacing(6)
                    .into(),
                ),
                BreakMusic::Keep | BreakMusic::Pause => {}
            }
            music_rows.extend([
                switch(
                    look,
                    "Press play when a pomodoro starts",
                    music.play_on_start,
                    Change::PlayOnStart,
                ),
                switch(
                    look,
                    "Pause when a pomodoro ends",
                    music.pause_on_end,
                    Change::PauseOnEnd,
                ),
            ]);
        }
        let music_section = section(look, "SPOTIFY", music_rows);

        let look_section = section(
            look,
            "LOOK",
            vec![
                setting(
                    look,
                    "Background",
                    pick_list(Visual::ALL, Some(settings.visual), |v| {
                        Message::Change(Change::Visual(v))
                    })
                    .text_size(14)
                    .style(look.pick_list()),
                ),
                switch(
                    look,
                    "React to what's playing",
                    settings.visual_reacts_to_audio,
                    Change::VisualReacts,
                ),
                setting(
                    look,
                    "Colours",
                    row![
                        chip(
                            "Dark",
                            settings.appearance == Appearance::Dark,
                            Message::Change(Change::Appearance(Appearance::Dark))
                        ),
                        chip(
                            "Light",
                            settings.appearance == Appearance::Light,
                            Message::Change(Change::Appearance(Appearance::Light))
                        ),
                    ]
                    .spacing(6),
                ),
            ],
        );

        let app_section = section(
            look,
            "APP",
            vec![
                switch(look, "Notify when a phase ends", settings.notifications, Change::Notifications),
                switch(look, "Keep running in the tray when closed", settings.close_to_tray, Change::CloseToTray),
                setting(look, "Close the app completely", action("Quit", Message::Quit)),
                text(concat!("Version ", env!("CARGO_PKG_VERSION"))).size(12).color(look.muted).into(),
                text("Shortcuts: Space starts or moves on, S ends, R restarts the phase, M mini mode, P play or pause, N next track.")
                    .size(12)
                    .color(look.muted)
                    .into(),
            ],
        );

        let location = self.data_file.as_ref().map_or_else(
            || "Not saved: the data file could not be opened.".to_string(),
            |path| format!("Kept in {}", path.display()),
        );
        let data_section = section(
            look,
            "DATA",
            vec![
                row![
                    action("Export history", Message::Export(FileKind::Json)),
                    action("Export CSV", Message::Export(FileKind::Csv)),
                    action("Back up", Message::Export(FileKind::Database)),
                ]
                .spacing(8)
                .wrap()
                .into(),
                row![
                    action("Import export file", Message::Import(FileKind::Json)),
                    action(
                        "Import web version database",
                        Message::Import(FileKind::Database)
                    ),
                ]
                .spacing(8)
                .wrap()
                .into(),
                text(location).size(12).color(look.muted).into(),
            ],
        );

        let header = row![
            text("Settings").size(22).color(look.text),
            space().width(Length::Fill),
            action("Done", Message::Go(Screen::Timer)),
        ]
        .align_y(Alignment::Center);
        let mut page = column![
            header,
            timer_section,
            sound_section,
            music_section,
            look_section,
            app_section,
            data_section
        ]
        .spacing(14)
        .max_width(560);
        if let Some((notice, _)) = &self.notice {
            page = page.push(
                container(text(notice.as_str()).size(13))
                    .padding([8, 14])
                    .style(look.panel()),
            );
        }
        scrollable(container(page).center_x(Length::Fill).padding(18))
            .height(Length::Fill)
            .into()
    }
}
