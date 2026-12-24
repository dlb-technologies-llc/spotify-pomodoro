//! Export and import of the session history.
//!
//! One JSON file holds everything, and importing it never overwrites.

use serde::{Deserialize, Serialize};

use crate::session::{Pomodoro, Records, Session};

pub const EXPORT_FORMAT: &str = "spotify-pomodoro";
pub const EXPORT_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportFile {
    pub format: String,
    pub version: u32,
    pub exported_at: i64,
    pub pomodoros: Vec<Pomodoro>,
    pub focus_sessions: Vec<Session>,
    pub break_sessions: Vec<Session>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ImportError {
    /// The text is not JSON in the expected shape.
    Unreadable(String),
    /// The file is from something else, or from a newer version.
    WrongFormat,
}

impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImportError::Unreadable(reason) => write!(f, "The file could not be read: {reason}"),
            ImportError::WrongFormat => {
                write!(
                    f,
                    "This is not a Spotify Pomodoro export this version can read"
                )
            }
        }
    }
}

impl std::error::Error for ImportError {}

impl ExportFile {
    pub fn new(records: Records, exported_at: i64) -> Self {
        Self {
            format: EXPORT_FORMAT.into(),
            version: EXPORT_VERSION,
            exported_at,
            pomodoros: records.pomodoros,
            focus_sessions: records.focus_sessions,
            break_sessions: records.break_sessions,
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn from_json(text: &str) -> Result<Self, ImportError> {
        let file: Self = serde_json::from_str(text)
            .map_err(|error| ImportError::Unreadable(error.to_string()))?;
        if file.format != EXPORT_FORMAT || file.version != EXPORT_VERSION {
            return Err(ImportError::WrongFormat);
        }
        Ok(file)
    }

    pub fn into_records(self) -> Records {
        Records {
            pomodoros: self.pomodoros,
            focus_sessions: self.focus_sessions,
            break_sessions: self.break_sessions,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn records() -> Records {
        Records {
            pomodoros: vec![Pomodoro {
                id: "p1".into(),
                created_at: 1_700_000_000_000,
                completed_at: Some(1_700_000_001_000),
                label: Some("write, \"edit\"".into()),
            }],
            focus_sessions: vec![Session {
                id: "f1".into(),
                pomodoro_id: "p1".into(),
                configured_seconds: 1500,
                elapsed_seconds: 1530,
                started_at: 1_700_000_000_000,
                completed_at: Some(1_700_000_001_000),
                completed: true,
                created_at: 1_700_000_000_000,
            }],
            break_sessions: vec![],
        }
    }

    #[test]
    fn export_round_trips() {
        let file = ExportFile::new(records(), 5);
        let back = ExportFile::from_json(&file.to_json()).unwrap();
        assert_eq!(back.into_records(), records());
    }

    #[test]
    fn reads_an_export_written_by_hand() {
        let text = r#"{"format":"spotify-pomodoro","version":1,"exportedAt":1,
            "pomodoros":[{"id":"p","createdAt":1,"completedAt":null,"label":null}],
            "focusSessions":[{"id":"f","pomodoroId":"p","configuredSeconds":1500,
              "elapsedSeconds":10,"startedAt":1,"completedAt":2,"completed":true,"createdAt":1}],
            "breakSessions":[]}"#;
        let file = ExportFile::from_json(text).unwrap();
        assert_eq!(file.pomodoros.len(), 1);
        assert!(file.focus_sessions[0].completed);
    }

    #[test]
    fn rejects_other_files() {
        assert!(matches!(
            ExportFile::from_json("nope"),
            Err(ImportError::Unreadable(_))
        ));
        let other = ExportFile {
            version: 2,
            ..ExportFile::new(Records::default(), 0)
        };
        assert_eq!(
            ExportFile::from_json(&other.to_json()),
            Err(ImportError::WrongFormat)
        );
    }
}
