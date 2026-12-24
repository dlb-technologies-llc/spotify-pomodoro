//! Ties the timer, the music rules and the settings together.
//!
//! Every action returns the list of things the app must now do. The engine
//! itself touches nothing outside its own state.

use crate::music::{MusicCommand, MusicDirector};
use crate::settings::Settings;
use crate::timer::{Phase, Timer, TimerSnapshot, TimerState};

/// A change to write to the session history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordOp {
    /// A new pomodoro began with a focus session of this configured length.
    BeginPomodoro { focus_seconds: u32 },
    /// Focus ended after `elapsed_seconds`; a break of `break_seconds` began.
    FocusToBreak {
        elapsed_seconds: u32,
        break_seconds: u32,
    },
    /// The break ended, completing the pomodoro, and a new one began.
    BreakToFocus {
        elapsed_seconds: u32,
        focus_seconds: u32,
    },
    /// The pomodoro was stopped during `phase`.
    End { phase: Phase, elapsed_seconds: u32 },
}

/// Something for the app to carry out.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    Record(RecordOp),
    Music(MusicCommand),
    /// Play the configured chime.
    Chime,
    /// Tell the user a phase has ended.
    Notify {
        title: &'static str,
        body: &'static str,
    },
    /// The timer changed in a way worth saving to disk.
    Persist,
}

pub struct Engine {
    timer: Timer,
    director: MusicDirector,
    settings: Settings,
}

impl Engine {
    pub fn new(settings: Settings, snapshot: Option<TimerSnapshot>) -> Self {
        let mut timer = snapshot.map_or_else(|| Timer::new(settings.timer), Timer::restore);
        timer.set_config(settings.timer);
        Self {
            timer,
            director: MusicDirector::default(),
            settings,
        }
    }

    pub fn state(&self) -> &TimerState {
        self.timer.state()
    }

    pub fn snapshot(&self) -> TimerSnapshot {
        self.timer.snapshot()
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn set_settings(&mut self, settings: Settings) {
        let settings = settings.clamped();
        self.timer.set_config(settings.timer);
        self.settings = settings;
    }

    /// Runs `action` on the timer and adds the music commands for any phase
    /// change it caused.
    fn transition(&mut self, effects: &mut Vec<Effect>, action: impl FnOnce(&mut Timer)) {
        let from = self.timer.state().phase;
        action(&mut self.timer);
        let to = self.timer.state().phase;
        effects.extend(
            self.director
                .on_transition(from, to, &self.settings.music)
                .into_iter()
                .map(Effect::Music),
        );
        effects.push(Effect::Persist);
    }

    /// Starts the timer. From idle this begins a new pomodoro.
    pub fn start(&mut self, now_ms: i64) -> Vec<Effect> {
        let before = *self.timer.state();
        let mut effects = Vec::new();
        if before.running {
            return effects;
        }
        if before.phase == Phase::Idle {
            effects.push(Effect::Record(RecordOp::BeginPomodoro {
                focus_seconds: before.config.focus_seconds,
            }));
        }
        self.transition(&mut effects, |timer| timer.start(now_ms));
        effects
    }

    /// Moves on to the next phase now.
    pub fn skip(&mut self, now_ms: i64) -> Vec<Effect> {
        let before = *self.timer.state();
        let mut effects = Vec::new();
        let op = match before.phase {
            Phase::Idle => return effects,
            Phase::Focus => RecordOp::FocusToBreak {
                elapsed_seconds: before.elapsed_seconds(),
                break_seconds: before.config.duration_of(before.next_break()),
            },
            Phase::Break | Phase::LongBreak => RecordOp::BreakToFocus {
                elapsed_seconds: before.elapsed_seconds(),
                focus_seconds: before.config.focus_seconds,
            },
        };
        effects.push(Effect::Record(op));
        self.transition(&mut effects, |timer| timer.switch_phase(now_ms));
        effects
    }

    /// Ends the pomodoro and returns to idle.
    pub fn stop(&mut self) -> Vec<Effect> {
        let before = *self.timer.state();
        let mut effects = Vec::new();
        if before.phase == Phase::Idle {
            return effects;
        }
        effects.push(Effect::Record(RecordOp::End {
            phase: before.phase,
            elapsed_seconds: before.elapsed_seconds(),
        }));
        self.transition(&mut effects, Timer::stop);
        effects
    }

    /// Rewinds the current phase and stops the clock.
    pub fn reset(&mut self) -> Vec<Effect> {
        self.timer.reset();
        vec![Effect::Persist]
    }

    /// Advances the clock. When a phase reaches zero this chimes, notifies
    /// and, if set, moves straight on to the next phase.
    pub fn tick(&mut self, now_ms: i64) -> Vec<Effect> {
        let Some(finished) = self.timer.tick(now_ms) else {
            return Vec::new();
        };
        let (title, body) = match finished {
            Phase::Break => ("Break's done", "Ready when you are."),
            Phase::LongBreak => ("Hope that was restful", "Ready when you are."),
            Phase::Focus | Phase::Idle => ("Nice work", "Time for a little break?"),
        };
        let mut effects = vec![
            Effect::Chime,
            Effect::Notify { title, body },
            Effect::Persist,
        ];
        let auto_start = if finished == Phase::Focus {
            self.settings.auto_start_breaks
        } else {
            self.settings.auto_start_focus
        };
        if auto_start {
            effects.extend(self.skip(now_ms));
        }
        effects
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::BreakMusic;

    const MIN: i64 = 60_000;

    fn records(effects: &[Effect]) -> Vec<RecordOp> {
        effects
            .iter()
            .filter_map(|effect| match effect {
                Effect::Record(op) => Some(op.clone()),
                _ => None,
            })
            .collect()
    }

    fn music(effects: &[Effect]) -> Vec<MusicCommand> {
        effects
            .iter()
            .filter_map(|effect| match effect {
                Effect::Music(command) => Some(command.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_full_pomodoro_is_recorded() {
        let mut engine = Engine::new(Settings::default(), None);
        let started = engine.start(0);
        assert_eq!(
            records(&started),
            [RecordOp::BeginPomodoro {
                focus_seconds: 1500
            }]
        );
        assert_eq!(music(&started), [MusicCommand::Resume]);

        engine.tick(26 * MIN);
        assert_eq!(
            records(&engine.skip(26 * MIN)),
            [RecordOp::FocusToBreak {
                elapsed_seconds: 1560,
                break_seconds: 300
            }]
        );
        engine.tick(28 * MIN);
        assert_eq!(
            records(&engine.skip(28 * MIN)),
            [RecordOp::BreakToFocus {
                elapsed_seconds: 120,
                focus_seconds: 1500
            }]
        );
        engine.tick(29 * MIN);
        assert_eq!(
            records(&engine.stop()),
            [RecordOp::End {
                phase: Phase::Focus,
                elapsed_seconds: 60
            }]
        );
        assert_eq!(engine.state().phase, Phase::Idle);
        assert_eq!(engine.state().focus_completed, 2);
    }

    #[test]
    fn reaching_zero_chimes_and_waits_by_default() {
        let mut engine = Engine::new(Settings::default(), None);
        engine.start(0);
        let effects = engine.tick(25 * MIN);
        assert!(effects.contains(&Effect::Chime));
        assert!(records(&effects).is_empty());
        assert_eq!(engine.state().phase, Phase::Focus);
        assert!(engine.tick(25 * MIN + 1000).is_empty());
    }

    #[test]
    fn auto_start_moves_on_and_applies_the_break_music() {
        let mut settings = Settings {
            auto_start_breaks: true,
            ..Settings::default()
        };
        settings.music.on_break = BreakMusic::Pause;
        let mut engine = Engine::new(settings, None);
        engine.start(0);
        let effects = engine.tick(25 * MIN);
        assert_eq!(engine.state().phase, Phase::Break);
        assert_eq!(music(&effects), [MusicCommand::Pause]);
        assert_eq!(
            records(&effects),
            [RecordOp::FocusToBreak {
                elapsed_seconds: 1500,
                break_seconds: 300
            }]
        );
        // Focus does not auto-start, so the break runs into overtime.
        let effects = engine.tick(31 * MIN);
        assert!(effects.contains(&Effect::Chime));
        assert_eq!(engine.state().phase, Phase::Break);
    }

    #[test]
    fn actions_that_do_not_apply_do_nothing() {
        let mut engine = Engine::new(Settings::default(), None);
        assert!(engine.skip(0).is_empty());
        assert!(engine.stop().is_empty());
        engine.start(0);
        assert!(engine.start(5).is_empty());
    }

    #[test]
    fn new_settings_reach_the_timer() {
        let mut engine = Engine::new(Settings::default(), None);
        let mut settings = Settings::default();
        settings.timer.focus_seconds = 10;
        engine.set_settings(settings);
        assert_eq!(engine.state().remaining_seconds, 60);
    }
}
