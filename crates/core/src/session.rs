//! The records kept for each pomodoro.
//!
//! A pomodoro is one focus session followed by one break session. Times are
//! milliseconds since the Unix epoch.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pomodoro {
    pub id: String,
    pub created_at: i64,
    #[serde(default)]
    pub completed_at: Option<i64>,
    #[serde(default)]
    pub label: Option<String>,
}

/// A focus or break session. Which one is decided by the list it is in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    pub pomodoro_id: String,
    pub configured_seconds: i64,
    pub elapsed_seconds: i64,
    pub started_at: i64,
    #[serde(default)]
    pub completed_at: Option<i64>,
    pub completed: bool,
    pub created_at: i64,
}

impl Session {
    /// Seconds spent past the configured length.
    pub fn overtime(&self) -> i64 {
        (self.elapsed_seconds - self.configured_seconds).max(0)
    }
}
/// Everything recorded, as loaded from storage.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Records {
    pub pomodoros: Vec<Pomodoro>,
    pub focus_sessions: Vec<Session>,
    pub break_sessions: Vec<Session>,
}

/// The longest label kept for a pomodoro.
pub const MAX_LABEL_LENGTH: usize = 120;

/// Trims a label and returns `None` when nothing is left.
pub fn clean_label(input: &str) -> Option<String> {
    let trimmed = input.trim();
    (!trimmed.is_empty()).then(|| trimmed.chars().take(MAX_LABEL_LENGTH).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_labels() {
        assert_eq!(clean_label("  write report "), Some("write report".into()));
        assert_eq!(clean_label("   "), None);
        assert_eq!(
            clean_label(&"x".repeat(500)).unwrap().len(),
            MAX_LABEL_LENGTH
        );
    }
}
