//! User settings. Every field has a default so older saved files still load.

use serde::{Deserialize, Serialize};

use crate::timer::{Preset, TimerConfig};

/// The sound played when a phase reaches zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChimeSound {
    #[default]
    Bell,
    Soft,
    Digital,
    None,
}

impl ChimeSound {
    pub const ALL: [ChimeSound; 4] = [
        ChimeSound::Bell,
        ChimeSound::Soft,
        ChimeSound::Digital,
        ChimeSound::None,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ChimeSound::Bell => "Bell",
            ChimeSound::Soft => "Soft",
            ChimeSound::Digital => "Digital",
            ChimeSound::None => "None",
        }
    }
}

/// What the music does during a break.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BreakMusic {
    #[default]
    Keep,
    Playlist,
    Pause,
    Lower,
}

impl BreakMusic {
    pub const ALL: [BreakMusic; 4] = [
        BreakMusic::Keep,
        BreakMusic::Lower,
        BreakMusic::Pause,
        BreakMusic::Playlist,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BreakMusic::Keep => "Keep playing",
            BreakMusic::Lower => "Lower the volume",
            BreakMusic::Pause => "Pause",
            BreakMusic::Playlist => "Switch playlist",
        }
    }
}

/// Something Spotify can play: a playlist, album, artist or show.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    /// A `spotify:playlist:…` style URI.
    pub uri: String,
    pub name: String,
}

impl Playlist {
    /// Reads a link copied from Spotify (`https://open.spotify.com/playlist/…`)
    /// or a `spotify:` URI. Returns `None` for anything else.
    pub fn parse(input: &str) -> Option<Self> {
        const KINDS: [&str; 5] = ["playlist", "album", "artist", "show", "track"];
        let input = input.trim();
        let valid_id = |id: &str| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric());

        let (kind, id) = if let Some(rest) = input.strip_prefix("spotify:") {
            let mut parts = rest.split(':');
            (parts.next()?, parts.next()?)
        } else {
            let rest = input
                .strip_prefix("https://")
                .or_else(|| input.strip_prefix("http://"))
                .unwrap_or(input);
            let path = rest.strip_prefix("open.spotify.com/")?;
            let path = path.split(['?', '#']).next()?;
            let mut parts = path.split('/').filter(|part| !part.is_empty()).peekable();
            // Links may carry a locale first, as in `/intl-de/playlist/…`.
            if parts.peek().is_some_and(|part| part.starts_with("intl-")) {
                parts.next();
            }
            (parts.next()?, parts.next()?)
        };
        if !KINDS.contains(&kind) || !valid_id(id) {
            return None;
        }
        Some(Self {
            uri: format!("spotify:{kind}:{id}"),
            name: format!(
                "{}{} {}",
                kind[..1].to_uppercase(),
                &kind[1..],
                &id[..id.len().min(6)]
            ),
        })
    }
}

/// How Spotify follows the timer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MusicSettings {
    /// Whether the app controls Spotify at all.
    pub enabled: bool,
    pub focus_playlist: Option<Playlist>,
    pub break_playlist: Option<Playlist>,
    pub on_break: BreakMusic,
    /// Volume during a break when `on_break` is `Lower`, from 0 to 1,
    /// as a share of the volume before the break.
    pub break_volume: f32,
    /// Press play when a pomodoro starts and no focus playlist is set.
    pub play_on_start: bool,
    pub pause_on_end: bool,
}

impl Default for MusicSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            focus_playlist: None,
            break_playlist: None,
            on_break: BreakMusic::Keep,
            break_volume: 0.3,
            play_on_start: true,
            pause_on_end: false,
        }
    }
}

/// A looping background sound made by the app itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AmbientSound {
    #[default]
    Off,
    Rain,
    Brown,
    Pink,
    Vinyl,
}

impl AmbientSound {
    pub const ALL: [AmbientSound; 5] = [
        AmbientSound::Off,
        AmbientSound::Rain,
        AmbientSound::Brown,
        AmbientSound::Pink,
        AmbientSound::Vinyl,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AmbientSound::Off => "Off",
            AmbientSound::Rain => "Rain",
            AmbientSound::Brown => "Brown noise",
            AmbientSound::Pink => "Pink noise",
            AmbientSound::Vinyl => "Vinyl crackle",
        }
    }
}

/// The animated background.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Visual {
    /// Large glows wandering slowly.
    #[default]
    Aurora,
    /// Swells along the lower half.
    Waves,
    /// Rings easing outward from the clock.
    #[serde(alias = "rings")]
    Ripples,
    /// A still night sky.
    Stars,
    /// Columns along the bottom that rise with the sound.
    Bars,
    Off,
}

impl Visual {
    pub const ALL: [Visual; 6] = [
        Visual::Aurora,
        Visual::Waves,
        Visual::Ripples,
        Visual::Stars,
        Visual::Bars,
        Visual::Off,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Visual::Aurora => "Aurora",
            Visual::Waves => "Waves",
            Visual::Ripples => "Ripples",
            Visual::Stars => "Stars",
            Visual::Bars => "Bars",
            Visual::Off => "Off",
        }
    }
}

/// Light or dark colours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Appearance {
    #[default]
    Dark,
    Light,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub timer: TimerConfig,
    pub auto_start_breaks: bool,
    pub auto_start_focus: bool,
    /// The durations last set by hand, kept so choosing Custom brings them back.
    pub custom_timer: TimerConfig,
    pub chime: ChimeSound,
    pub chime_volume: f32,
    pub music: MusicSettings,
    pub ambient: AmbientSound,
    pub ambient_volume: f32,
    /// Play the ambient sound only while a focus phase is running.
    pub ambient_focus_only: bool,
    pub visual: Visual,
    /// Let the visual react to whatever the PC is playing.
    pub visual_reacts_to_audio: bool,
    pub appearance: Appearance,
    /// Show a Windows notification when a phase ends.
    pub notifications: bool,
    /// Closing the window keeps the app running in the tray.
    pub close_to_tray: bool,
    /// The key for each keyboard shortcut.
    pub shortcuts: Shortcuts,
}

/// Something a single key press can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    /// Start, or move on to the next phase.
    StartOrMoveOn,
    WrapUp,
    MiniMode,
    PlayPause,
    NextTrack,
}

impl Shortcut {
    pub const ALL: [Shortcut; 5] = [
        Shortcut::StartOrMoveOn,
        Shortcut::WrapUp,
        Shortcut::MiniMode,
        Shortcut::PlayPause,
        Shortcut::NextTrack,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Shortcut::StartOrMoveOn => "Start or move on",
            Shortcut::WrapUp => "Wrap up",
            Shortcut::MiniMode => "Mini mode",
            Shortcut::PlayPause => "Play or pause",
            Shortcut::NextTrack => "Next track",
        }
    }
}

/// The key for each [`Shortcut`], by name: `Space`, `Enter`, or one
/// character in upper case.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Shortcuts {
    pub start_or_move_on: String,
    pub wrap_up: String,
    pub mini_mode: String,
    pub play_pause: String,
    pub next_track: String,
}

impl Default for Shortcuts {
    fn default() -> Self {
        Self {
            start_or_move_on: "Space".into(),
            wrap_up: "S".into(),
            mini_mode: "M".into(),
            play_pause: "P".into(),
            next_track: "N".into(),
        }
    }
}

impl Shortcuts {
    pub fn key(&self, shortcut: Shortcut) -> &str {
        match shortcut {
            Shortcut::StartOrMoveOn => &self.start_or_move_on,
            Shortcut::WrapUp => &self.wrap_up,
            Shortcut::MiniMode => &self.mini_mode,
            Shortcut::PlayPause => &self.play_pause,
            Shortcut::NextTrack => &self.next_track,
        }
    }

    fn slot(&mut self, shortcut: Shortcut) -> &mut String {
        match shortcut {
            Shortcut::StartOrMoveOn => &mut self.start_or_move_on,
            Shortcut::WrapUp => &mut self.wrap_up,
            Shortcut::MiniMode => &mut self.mini_mode,
            Shortcut::PlayPause => &mut self.play_pause,
            Shortcut::NextTrack => &mut self.next_track,
        }
    }

    /// What `key` does, if anything.
    pub fn action(&self, key: &str) -> Option<Shortcut> {
        Shortcut::ALL
            .into_iter()
            .find(|shortcut| self.key(*shortcut) == key)
    }

    /// Gives `shortcut` the key `key`. A shortcut that already had that key
    /// takes the old one in exchange, so no two ever share.
    pub fn bind(&mut self, shortcut: Shortcut, key: &str) {
        let old = self.key(shortcut).to_string();
        if let Some(other) = self.action(key) {
            *self.slot(other) = old;
        }
        *self.slot(shortcut) = key.to_string();
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            timer: TimerConfig::default(),
            auto_start_breaks: false,
            auto_start_focus: false,
            custom_timer: TimerConfig::preset(Preset::Custom),
            chime: ChimeSound::Bell,
            chime_volume: 0.8,
            music: MusicSettings::default(),
            ambient: AmbientSound::Off,
            ambient_volume: 0.4,
            ambient_focus_only: true,
            visual: Visual::Aurora,
            visual_reacts_to_audio: true,
            appearance: Appearance::Dark,
            notifications: true,
            close_to_tray: true,
            shortcuts: Shortcuts::default(),
        }
    }
}

impl Settings {
    /// Forces numeric fields into their allowed ranges.
    pub fn clamped(mut self) -> Self {
        self.timer = self.timer.clamped();
        self.custom_timer = self.custom_timer.clamped();
        self.chime_volume = self.chime_volume.clamp(0.0, 1.0);
        self.ambient_volume = self.ambient_volume.clamp(0.0, 1.0);
        self.music.break_volume = self.music.break_volume.clamp(0.0, 1.0);
        self
    }
}

macro_rules! display_as_label {
    ($($name:ty),*) => {$(
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.label())
            }
        }
    )*};
}

display_as_label!(ChimeSound, BreakMusic, AmbientSound, Visual);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_spotify_links_and_uris() {
        let uri = "spotify:playlist:37i9dQZF1DX8Uebhn9wzrS";
        for input in [
            "https://open.spotify.com/playlist/37i9dQZF1DX8Uebhn9wzrS?si=abc123",
            "open.spotify.com/intl-de/playlist/37i9dQZF1DX8Uebhn9wzrS",
            "  spotify:playlist:37i9dQZF1DX8Uebhn9wzrS  ",
        ] {
            assert_eq!(Playlist::parse(input).map(|p| p.uri).as_deref(), Some(uri));
        }
        assert_eq!(
            Playlist::parse("https://open.spotify.com/album/4aawyAB9vmqN3uQ7FjRGTy")
                .map(|p| p.uri)
                .as_deref(),
            Some("spotify:album:4aawyAB9vmqN3uQ7FjRGTy")
        );
    }

    #[test]
    fn rejects_other_text() {
        for input in [
            "",
            "lofi beats",
            "https://example.com/playlist/abc",
            "spotify:user:someone",
            "spotify:playlist:bad id!",
            "https://open.spotify.com/playlist/",
        ] {
            assert_eq!(Playlist::parse(input), None, "{input}");
        }
    }

    #[test]
    fn missing_fields_fall_back_to_defaults() {
        let settings: Settings = serde_json::from_str(r#"{"chimeVolume": 0.5}"#).unwrap();
        assert_eq!(settings.chime_volume, 0.5);
        assert_eq!(settings.timer, TimerConfig::default());
        assert!(settings.music.enabled);
    }

    #[test]
    fn round_trips_through_json() {
        let settings = Settings::default();
        let json = serde_json::to_string(&settings).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), settings);
    }

    #[test]
    fn rebinding_a_shortcut_swaps_rather_than_shares() {
        let mut keys = Shortcuts::default();
        assert_eq!(keys.action("Space"), Some(Shortcut::StartOrMoveOn));
        keys.bind(Shortcut::WrapUp, "Space");
        assert_eq!(keys.action("Space"), Some(Shortcut::WrapUp));
        assert_eq!(keys.action("S"), Some(Shortcut::StartOrMoveOn));
        keys.bind(Shortcut::NextTrack, "J");
        assert_eq!(keys.action("N"), None);
        assert_eq!(keys.action("J"), Some(Shortcut::NextTrack));
    }
}
