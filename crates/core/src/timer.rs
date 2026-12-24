//! The pomodoro timer as a state machine driven by wall-clock time.

use serde::{Deserialize, Serialize};

/// Shortest allowed phase, in seconds.
pub const MIN_PHASE_SECONDS: u32 = 60;
/// Longest allowed phase, in seconds.
pub const MAX_PHASE_SECONDS: u32 = 4 * 60 * 60;

/// Where the timer is in the focus/break cycle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    #[default]
    Idle,
    Focus,
    Break,
    LongBreak,
}

impl Phase {
    pub fn is_break(self) -> bool {
        matches!(self, Phase::Break | Phase::LongBreak)
    }

    pub fn label(self) -> &'static str {
        match self {
            Phase::Idle => "ready",
            Phase::Focus => "focus",
            Phase::Break => "break",
            Phase::LongBreak => "long break",
        }
    }
}

/// Which set of durations is in use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Preset {
    Short,
    #[default]
    Classic,
    Long,
    Custom,
}

impl Preset {
    pub const NAMED: [Preset; 3] = [Preset::Short, Preset::Classic, Preset::Long];

    pub fn label(self) -> &'static str {
        match self {
            Preset::Short => "Short",
            Preset::Classic => "Classic",
            Preset::Long => "Long",
            Preset::Custom => "Custom",
        }
    }
}

/// Phase durations and how often a long break comes round.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerConfig {
    pub preset: Preset,
    pub focus_seconds: u32,
    pub break_seconds: u32,
    pub long_break_seconds: u32,
    pub long_break_every: u32,
}

impl Default for TimerConfig {
    fn default() -> Self {
        Self::preset(Preset::Classic)
    }
}

impl TimerConfig {
    /// The durations for a named preset. `Custom` starts from Classic.
    pub fn preset(preset: Preset) -> Self {
        let (focus, short, long) = match preset {
            Preset::Short => (15, 3, 10),
            Preset::Classic | Preset::Custom => (25, 5, 15),
            Preset::Long => (50, 10, 30),
        };
        Self {
            preset,
            focus_seconds: focus * 60,
            break_seconds: short * 60,
            long_break_seconds: long * 60,
            long_break_every: 4,
        }
    }

    /// Forces every field into its allowed range.
    pub fn clamped(self) -> Self {
        let phase = |s: u32| s.clamp(MIN_PHASE_SECONDS, MAX_PHASE_SECONDS);
        Self {
            preset: self.preset,
            focus_seconds: phase(self.focus_seconds),
            break_seconds: phase(self.break_seconds),
            long_break_seconds: phase(self.long_break_seconds),
            long_break_every: self.long_break_every.clamp(2, 12),
        }
    }

    pub fn duration_of(&self, phase: Phase) -> u32 {
        match phase {
            Phase::Break => self.break_seconds,
            Phase::LongBreak => self.long_break_seconds,
            Phase::Idle | Phase::Focus => self.focus_seconds,
        }
    }
}

/// Everything the interface needs to draw the timer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerState {
    pub phase: Phase,
    pub running: bool,
    pub remaining_seconds: u32,
    pub overtime_seconds: u32,
    pub config: TimerConfig,
    /// Focus phases finished since the app's cycle count began.
    pub focus_completed: u32,
}

impl TimerState {
    pub fn idle(config: TimerConfig, focus_completed: u32) -> Self {
        Self {
            phase: Phase::Idle,
            running: false,
            remaining_seconds: config.focus_seconds,
            overtime_seconds: 0,
            config,
            focus_completed,
        }
    }

    /// The phase has run past its configured length and is counting up.
    pub fn is_overtime(&self) -> bool {
        self.phase != Phase::Idle && self.remaining_seconds == 0
    }

    pub fn elapsed_seconds(&self) -> u32 {
        if self.phase == Phase::Idle {
            return 0;
        }
        self.config.duration_of(self.phase) - self.remaining_seconds + self.overtime_seconds
    }

    /// The break that follows the current focus phase.
    pub fn next_break(&self) -> Phase {
        if (self.focus_completed + 1).is_multiple_of(self.config.long_break_every) {
            Phase::LongBreak
        } else {
            Phase::Break
        }
    }

    /// Focus phases done in the current cycle, from 0 up to `long_break_every - 1`.
    pub fn cycle_progress(&self) -> u32 {
        self.focus_completed % self.config.long_break_every
    }

    /// Share of the current phase that has passed, from 0 to 1.
    pub fn progress(&self) -> f32 {
        let duration = self.config.duration_of(self.phase).max(1) as f32;
        if self.phase == Phase::Idle {
            0.0
        } else {
            (1.0 - self.remaining_seconds as f32 / duration).clamp(0.0, 1.0)
        }
    }

    /// `MM:SS`, with a leading `+` while in overtime.
    pub fn display_time(&self) -> String {
        let overtime = self.is_overtime();
        let total = if overtime {
            self.overtime_seconds
        } else {
            self.remaining_seconds
        };
        format!(
            "{}{:02}:{:02}",
            if overtime { "+" } else { "" },
            total / 60,
            total % 60
        )
    }
}

/// What is saved so a running timer survives a restart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerSnapshot {
    pub state: TimerState,
    /// Epoch milliseconds at which the current phase started running.
    pub running_since: Option<i64>,
}

/// The timer. Call [`Timer::tick`] regularly with the current time.
#[derive(Clone, Debug)]
pub struct Timer {
    state: TimerState,
    running_since: Option<i64>,
}

impl Timer {
    pub fn new(config: TimerConfig) -> Self {
        Self {
            state: TimerState::idle(config, 0),
            running_since: None,
        }
    }

    pub fn restore(snapshot: TimerSnapshot) -> Self {
        Self {
            state: snapshot.state,
            running_since: snapshot.running_since,
        }
    }

    pub fn snapshot(&self) -> TimerSnapshot {
        TimerSnapshot {
            state: self.state,
            running_since: self.running_since,
        }
    }

    pub fn state(&self) -> &TimerState {
        &self.state
    }

    /// Starts the current phase from its full length. Idle becomes focus.
    pub fn start(&mut self, now_ms: i64) {
        if self.state.running {
            return;
        }
        if self.state.phase == Phase::Idle {
            self.state.phase = Phase::Focus;
        }
        self.state.running = true;
        self.state.remaining_seconds = self.state.config.duration_of(self.state.phase);
        self.state.overtime_seconds = 0;
        self.running_since = Some(now_ms);
    }

    /// Stops the clock and rewinds the current phase, without leaving it.
    pub fn reset(&mut self) {
        self.running_since = None;
        self.state.running = false;
        self.state.remaining_seconds = self.state.config.duration_of(self.state.phase);
        self.state.overtime_seconds = 0;
    }

    /// Moves from focus to the next break, or from a break to focus, and runs.
    pub fn switch_phase(&mut self, now_ms: i64) {
        let next = match self.state.phase {
            Phase::Idle => return,
            Phase::Focus => self.state.next_break(),
            Phase::Break | Phase::LongBreak => Phase::Focus,
        };
        if self.state.phase == Phase::Focus {
            self.state.focus_completed += 1;
        }
        self.state.phase = next;
        self.state.running = true;
        self.state.remaining_seconds = self.state.config.duration_of(next);
        self.state.overtime_seconds = 0;
        self.running_since = Some(now_ms);
    }

    /// Ends the pomodoro and returns to idle.
    pub fn stop(&mut self) {
        let done = self.state.focus_completed + u32::from(self.state.phase == Phase::Focus);
        self.running_since = None;
        self.state = TimerState::idle(self.state.config, done);
    }

    /// Applies new durations. A running phase keeps the time it has left.
    pub fn set_config(&mut self, config: TimerConfig) {
        self.state.config = config;
        if !self.state.running {
            self.state.remaining_seconds = config.duration_of(self.state.phase);
        }
    }

    /// Updates the remaining time. Returns the phase that just reached zero,
    /// once, at the moment it does.
    pub fn tick(&mut self, now_ms: i64) -> Option<Phase> {
        let since = self.running_since?;
        if self.state.phase == Phase::Idle {
            return None;
        }
        let elapsed = ((now_ms - since).max(0) / 1000).min(i64::from(u32::MAX)) as u32;
        let duration = self.state.config.duration_of(self.state.phase);
        let remaining = duration.saturating_sub(elapsed);
        let overtime = elapsed.saturating_sub(duration);
        let reached_zero = self.state.remaining_seconds > 0 && remaining == 0;
        self.state.remaining_seconds = remaining;
        self.state.overtime_seconds = overtime;
        reached_zero.then_some(self.state.phase)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: i64 = 1000;

    fn classic() -> Timer {
        Timer::new(TimerConfig::default())
    }

    #[test]
    fn starts_in_focus_with_full_time() {
        let mut timer = classic();
        timer.start(0);
        assert_eq!(timer.state().phase, Phase::Focus);
        assert!(timer.state().running);
        assert_eq!(timer.state().display_time(), "25:00");
    }

    #[test]
    fn counts_down_then_into_overtime_and_reports_zero_once() {
        let mut timer = classic();
        timer.start(0);
        assert_eq!(timer.tick(10 * S), None);
        assert_eq!(timer.state().remaining_seconds, 25 * 60 - 10);
        assert_eq!(timer.tick(25 * 60 * S), Some(Phase::Focus));
        assert_eq!(timer.tick(25 * 60 * S + 500), None);
        assert_eq!(timer.tick((25 * 60 + 75) * S), None);
        assert!(timer.state().is_overtime());
        assert_eq!(timer.state().display_time(), "+01:15");
        assert_eq!(timer.state().elapsed_seconds(), 25 * 60 + 75);
    }

    #[test]
    fn fourth_focus_leads_to_a_long_break() {
        let mut timer = classic();
        timer.start(0);
        let mut breaks = Vec::new();
        for _ in 0..4 {
            timer.switch_phase(0);
            breaks.push(timer.state().phase);
            timer.switch_phase(0);
        }
        assert_eq!(
            breaks,
            [Phase::Break, Phase::Break, Phase::Break, Phase::LongBreak]
        );
        assert_eq!(timer.state().focus_completed, 4);
        assert_eq!(timer.state().cycle_progress(), 0);
    }

    #[test]
    fn stop_counts_an_unfinished_focus_and_goes_idle() {
        let mut timer = classic();
        timer.start(0);
        timer.stop();
        assert_eq!(timer.state().phase, Phase::Idle);
        assert_eq!(timer.state().focus_completed, 1);
        assert_eq!(timer.tick(99 * S), None);
    }

    #[test]
    fn reset_keeps_the_phase_and_rewinds() {
        let mut timer = classic();
        timer.start(0);
        timer.switch_phase(0);
        timer.tick(60 * S);
        timer.reset();
        assert_eq!(timer.state().phase, Phase::Break);
        assert!(!timer.state().running);
        assert_eq!(timer.state().remaining_seconds, 5 * 60);
    }

    #[test]
    fn config_change_leaves_a_running_phase_alone() {
        let mut timer = classic();
        timer.start(0);
        timer.tick(60 * S);
        timer.set_config(TimerConfig::preset(Preset::Long));
        assert_eq!(timer.state().remaining_seconds, 24 * 60);
        timer.reset();
        assert_eq!(timer.state().remaining_seconds, 50 * 60);
    }

    #[test]
    fn restored_timer_catches_up_with_the_clock() {
        let mut timer = classic();
        timer.start(0);
        let mut restored = Timer::restore(timer.snapshot());
        assert_eq!(restored.tick(30 * 60 * S), Some(Phase::Focus));
        assert_eq!(restored.state().overtime_seconds, 5 * 60);
    }

    #[test]
    fn clamps_out_of_range_durations() {
        let config = TimerConfig {
            preset: Preset::Custom,
            focus_seconds: 5,
            break_seconds: 99_999,
            long_break_seconds: 600,
            long_break_every: 40,
        }
        .clamped();
        assert_eq!(config.focus_seconds, 60);
        assert_eq!(config.break_seconds, MAX_PHASE_SECONDS);
        assert_eq!(config.long_break_every, 12);
    }
}
