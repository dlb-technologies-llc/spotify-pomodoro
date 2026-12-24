//! Export and import of the session history.
//!
//! The JSON format is the same one the web version wrote, so its export
//! files import directly.

use chrono::{DateTime, SecondsFormat, Utc};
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

fn quote(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn iso(millis: i64) -> String {
    DateTime::<Utc>::from_timestamp_millis(millis)
        .map(|t| t.to_rfc3339_opts(SecondsFormat::Millis, true))
        .unwrap_or_default()
}

/// One row per pomodoro, oldest first, for spreadsheets.
pub fn to_csv(records: &Records) -> String {
    let mut out = String::from(
        "pomodoro_id,label,created_at,completed_at,focus_seconds,focus_overtime_seconds,break_seconds,break_overtime_seconds\n",
    );
    let totals = |sessions: &[Session], id: &str| {
        sessions
            .iter()
            .filter(|s| s.completed && s.pomodoro_id == id)
            .fold((0, 0), |(elapsed, over), s| {
                (elapsed + s.elapsed_seconds, over + s.overtime())
            })
    };
    let mut pomodoros: Vec<&Pomodoro> = records.pomodoros.iter().collect();
    pomodoros.sort_by_key(|p| p.created_at);
    for pomodoro in pomodoros {
        let (focus, focus_over) = totals(&records.focus_sessions, &pomodoro.id);
        let (rest, rest_over) = totals(&records.break_sessions, &pomodoro.id);
        out.push_str(&format!(
            "{},{},{},{},{focus},{focus_over},{rest},{rest_over}\n",
            pomodoro.id,
            quote(pomodoro.label.as_deref().unwrap_or("")),
            iso(pomodoro.created_at),
            pomodoro.completed_at.map(iso).unwrap_or_default(),
        ));
    }
    out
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
    fn reads_a_web_version_export() {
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

    #[test]
    fn csv_quotes_labels_and_sums_sessions() {
        let csv = to_csv(&records());
        let row = csv.lines().nth(1).unwrap();
        assert_eq!(
            row,
            "p1,\"write, \"\"edit\"\"\",2023-11-14T22:13:20.000Z,2023-11-14T22:13:21.000Z,1530,30,0,0"
        );
    }
}
