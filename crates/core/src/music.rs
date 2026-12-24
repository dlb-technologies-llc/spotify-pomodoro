//! Decides what Spotify should do when the timer changes phase.

use crate::settings::{BreakMusic, MusicSettings};
use crate::timer::Phase;

/// An instruction for the music player.
#[derive(Clone, Debug, PartialEq)]
pub enum MusicCommand {
    /// Start playing this `spotify:` URI.
    StartPlaylist(String),
    Pause,
    Resume,
    /// Fade the player down to this share of its current volume, and
    /// remember where it was.
    Duck(f32),
    /// Fade back to the volume remembered by the last `Duck`.
    Restore,
}

/// Remembers what it did at the last break so it can undo it.
#[derive(Clone, Debug, Default)]
pub struct MusicDirector {
    ducked: bool,
    paused_for_break: bool,
}

impl MusicDirector {
    /// The commands for moving from one phase to another.
    ///
    /// - Focus starts or returns to the focus playlist, resumes music that
    ///   was paused for the break, or brings the volume back up.
    /// - A break switches playlist, pauses, lowers the volume, or does
    ///   nothing, as set.
    /// - Ending the pomodoro undoes a lowered volume and optionally pauses.
    pub fn on_transition(
        &mut self,
        from: Phase,
        to: Phase,
        music: &MusicSettings,
    ) -> Vec<MusicCommand> {
        if from == to || !music.enabled {
            return Vec::new();
        }
        let mut commands = Vec::new();
        match to {
            Phase::Focus => {
                if std::mem::take(&mut self.ducked) {
                    commands.push(MusicCommand::Restore);
                }
                if std::mem::take(&mut self.paused_for_break) {
                    commands.push(MusicCommand::Resume);
                    return commands;
                }
                let switching_back = from.is_break() && music.on_break == BreakMusic::Playlist;
                match &music.focus_playlist {
                    Some(playlist) if from == Phase::Idle || switching_back => {
                        commands.push(MusicCommand::StartPlaylist(playlist.uri.clone()));
                    }
                    None if from == Phase::Idle && music.play_on_start => {
                        commands.push(MusicCommand::Resume);
                    }
                    _ => {}
                }
            }
            Phase::Break | Phase::LongBreak => match music.on_break {
                BreakMusic::Playlist => {
                    if let Some(playlist) = &music.break_playlist {
                        commands.push(MusicCommand::StartPlaylist(playlist.uri.clone()));
                    }
                }
                BreakMusic::Pause => {
                    commands.push(MusicCommand::Pause);
                    self.paused_for_break = true;
                }
                BreakMusic::Lower => {
                    if !self.ducked {
                        commands.push(MusicCommand::Duck(music.break_volume));
                        self.ducked = true;
                    }
                }
                BreakMusic::Keep => {}
            },
            Phase::Idle => {
                if std::mem::take(&mut self.ducked) {
                    commands.push(MusicCommand::Restore);
                }
                self.paused_for_break = false;
                if music.pause_on_end {
                    commands.push(MusicCommand::Pause);
                }
            }
        }
        commands
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Playlist;

    fn playlist(id: &str) -> Option<Playlist> {
        Playlist::parse(&format!("spotify:playlist:{id}"))
    }

    fn settings(on_break: BreakMusic) -> MusicSettings {
        MusicSettings {
            on_break,
            ..MusicSettings::default()
        }
    }

    #[test]
    fn starting_presses_play_when_no_playlist_is_set() {
        let mut director = MusicDirector::default();
        let music = settings(BreakMusic::Keep);
        assert_eq!(
            director.on_transition(Phase::Idle, Phase::Focus, &music),
            [MusicCommand::Resume]
        );
        assert!(
            director
                .on_transition(Phase::Focus, Phase::Break, &music)
                .is_empty()
        );
        assert!(
            director
                .on_transition(Phase::Break, Phase::Focus, &music)
                .is_empty()
        );
    }

    #[test]
    fn starting_plays_the_focus_playlist() {
        let mut director = MusicDirector::default();
        let music = MusicSettings {
            focus_playlist: playlist("focus"),
            ..settings(BreakMusic::Keep)
        };
        assert_eq!(
            director.on_transition(Phase::Idle, Phase::Focus, &music),
            [MusicCommand::StartPlaylist("spotify:playlist:focus".into())]
        );
    }

    #[test]
    fn pause_on_break_resumes_on_focus() {
        let mut director = MusicDirector::default();
        let music = settings(BreakMusic::Pause);
        assert_eq!(
            director.on_transition(Phase::Focus, Phase::Break, &music),
            [MusicCommand::Pause]
        );
        assert_eq!(
            director.on_transition(Phase::Break, Phase::Focus, &music),
            [MusicCommand::Resume]
        );
    }

    #[test]
    fn lowered_volume_is_restored_on_focus_or_stop() {
        let music = settings(BreakMusic::Lower);
        let mut director = MusicDirector::default();
        assert_eq!(
            director.on_transition(Phase::Focus, Phase::LongBreak, &music),
            [MusicCommand::Duck(0.3)]
        );
        assert_eq!(
            director.on_transition(Phase::LongBreak, Phase::Focus, &music),
            [MusicCommand::Restore]
        );

        director.on_transition(Phase::Focus, Phase::Break, &music);
        assert_eq!(
            director.on_transition(Phase::Break, Phase::Idle, &music),
            [MusicCommand::Restore]
        );
    }

    #[test]
    fn playlists_switch_both_ways() {
        let mut director = MusicDirector::default();
        let music = MusicSettings {
            focus_playlist: playlist("focus"),
            break_playlist: playlist("chill"),
            ..settings(BreakMusic::Playlist)
        };
        assert_eq!(
            director.on_transition(Phase::Focus, Phase::Break, &music),
            [MusicCommand::StartPlaylist("spotify:playlist:chill".into())]
        );
        assert_eq!(
            director.on_transition(Phase::Break, Phase::Focus, &music),
            [MusicCommand::StartPlaylist("spotify:playlist:focus".into())]
        );
    }

    #[test]
    fn stopping_can_pause() {
        let mut director = MusicDirector::default();
        let music = MusicSettings {
            pause_on_end: true,
            ..settings(BreakMusic::Keep)
        };
        assert_eq!(
            director.on_transition(Phase::Focus, Phase::Idle, &music),
            [MusicCommand::Pause]
        );
    }

    #[test]
    fn does_nothing_when_turned_off() {
        let mut director = MusicDirector::default();
        let music = MusicSettings {
            enabled: false,
            ..settings(BreakMusic::Pause)
        };
        assert!(
            director
                .on_transition(Phase::Idle, Phase::Focus, &music)
                .is_empty()
        );
        assert!(
            director
                .on_transition(Phase::Focus, Phase::Break, &music)
                .is_empty()
        );
    }
}
