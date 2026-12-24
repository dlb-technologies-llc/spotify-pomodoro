//! Everything the app keeps on disk, in one SQLite file.
//!
//! The session tables match the web version's, so its database file can be
//! imported directly with [`Store::import_database`].

use std::path::Path;

use pomodoro_core::engine::RecordOp;
use pomodoro_core::session::{Pomodoro, Records, Session, clean_label};
use pomodoro_core::timer::Phase;
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

pub use rusqlite::Error;

pub type Result<T> = std::result::Result<T, Error>;

/// Key under which the settings are saved.
pub const SETTINGS_KEY: &str = "settings";
/// Key under which the running timer is saved.
pub const TIMER_KEY: &str = "timer";
const RECORDING_KEY: &str = "recording";

const MIGRATIONS: &[&str] = &["CREATE TABLE IF NOT EXISTS pomodoros (
        id TEXT PRIMARY KEY NOT NULL,
        created_at INTEGER NOT NULL,
        completed_at INTEGER,
        label TEXT
    );
    CREATE TABLE IF NOT EXISTS focus_sessions (
        id TEXT PRIMARY KEY NOT NULL,
        pomodoro_id TEXT NOT NULL REFERENCES pomodoros(id) ON DELETE CASCADE,
        configured_seconds INTEGER NOT NULL,
        elapsed_seconds INTEGER DEFAULT 0 NOT NULL,
        started_at INTEGER NOT NULL,
        completed_at INTEGER,
        completed INTEGER DEFAULT 0 NOT NULL,
        created_at INTEGER NOT NULL
    );
    CREATE TABLE IF NOT EXISTS break_sessions (
        id TEXT PRIMARY KEY NOT NULL,
        pomodoro_id TEXT NOT NULL REFERENCES pomodoros(id) ON DELETE CASCADE,
        configured_seconds INTEGER NOT NULL,
        elapsed_seconds INTEGER DEFAULT 0 NOT NULL,
        started_at INTEGER NOT NULL,
        completed_at INTEGER,
        completed INTEGER DEFAULT 0 NOT NULL,
        created_at INTEGER NOT NULL
    );
    CREATE INDEX IF NOT EXISTS focus_sessions_pomodoro_id ON focus_sessions (pomodoro_id);
    CREATE INDEX IF NOT EXISTS break_sessions_pomodoro_id ON break_sessions (pomodoro_id);
    CREATE INDEX IF NOT EXISTS pomodoros_created ON pomodoros (created_at);
    CREATE TABLE IF NOT EXISTS kv (
        key TEXT PRIMARY KEY NOT NULL,
        value TEXT NOT NULL
    );"];

/// The rows currently being written to, so a restart can carry on.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Recording {
    pomodoro: Option<String>,
    focus: Option<String>,
    rest: Option<String>,
    label: Option<String>,
}

/// How many rows an import added, and how many it already had.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImportResult {
    pub pomodoros: usize,
    pub focus_sessions: usize,
    pub break_sessions: usize,
    pub skipped: usize,
}

pub struct Store {
    conn: Connection,
    recording: Recording,
}

fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

fn pomodoro_row(row: &Row<'_>) -> Result<Pomodoro> {
    Ok(Pomodoro {
        id: row.get(0)?,
        created_at: row.get(1)?,
        completed_at: row.get(2)?,
        label: row.get(3)?,
    })
}

fn session_row(row: &Row<'_>) -> Result<Session> {
    Ok(Session {
        id: row.get(0)?,
        pomodoro_id: row.get(1)?,
        configured_seconds: row.get(2)?,
        elapsed_seconds: row.get(3)?,
        started_at: row.get(4)?,
        completed_at: row.get(5)?,
        completed: row.get(6)?,
        created_at: row.get(7)?,
    })
}

const SESSION_COLUMNS: &str = "id, pomodoro_id, configured_seconds, elapsed_seconds, started_at, completed_at, completed, created_at";

impl Store {
    /// Opens the database file, creating it and its tables if needed.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::prepare(Connection::open(path)?)
    }

    /// A database that lives only as long as the `Store`. For tests.
    pub fn open_in_memory() -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(conn: Connection) -> Result<Self> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", true)?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        let version = usize::try_from(version).unwrap_or(0);
        for (index, migration) in MIGRATIONS.iter().enumerate().skip(version) {
            conn.execute_batch(&format!(
                "BEGIN; {migration} PRAGMA user_version = {}; COMMIT;",
                index + 1
            ))?;
        }
        let mut store = Self {
            conn,
            recording: Recording::default(),
        };
        store.recording = store.get(RECORDING_KEY).unwrap_or_default();
        Ok(store)
    }

    /// Reads a saved value. Missing or unreadable values give `None`.
    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        let text: Option<String> = self
            .conn
            .query_row("SELECT value FROM kv WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()
            .ok()?;
        serde_json::from_str(&text?).ok()
    }

    /// Saves a value under a key, replacing any earlier one.
    pub fn set<T: Serialize>(&self, key: &str, value: &T) -> Result<()> {
        let text = serde_json::to_string(value)
            .map_err(|error| Error::ToSqlConversionFailure(Box::new(error)))?;
        self.conn.execute(
            "INSERT INTO kv (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, text],
        )?;
        Ok(())
    }

    fn save_recording(&self) -> Result<()> {
        self.set(RECORDING_KEY, &self.recording)
    }

    /// The label given to the current and following pomodoros.
    pub fn label(&self) -> Option<&str> {
        self.recording.label.as_deref()
    }

    /// Sets the label, also on the pomodoro in progress.
    pub fn relabel(&mut self, label: &str) -> Result<()> {
        self.recording.label = clean_label(label);
        if let Some(id) = &self.recording.pomodoro {
            self.conn.execute(
                "UPDATE pomodoros SET label = ?1 WHERE id = ?2",
                params![self.recording.label, id],
            )?;
        }
        self.save_recording()
    }

    /// Writes one history change. `now_ms` is the moment it happened.
    pub fn apply(&mut self, op: &RecordOp, now_ms: i64) -> Result<()> {
        let tx = self.conn.transaction()?;
        let rec = &mut self.recording;

        let begin = |rec: &mut Recording, focus_seconds: u32| -> Result<()> {
            let (pomodoro, focus) = (new_id(), new_id());
            tx.execute(
                "INSERT INTO pomodoros (id, created_at, label) VALUES (?1, ?2, ?3)",
                params![pomodoro, now_ms, rec.label],
            )?;
            tx.execute(
                "INSERT INTO focus_sessions (id, pomodoro_id, configured_seconds, started_at, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?4)",
                params![focus, pomodoro, focus_seconds, now_ms],
            )?;
            rec.pomodoro = Some(pomodoro);
            rec.focus = Some(focus);
            rec.rest = None;
            Ok(())
        };
        let finish_session = |table: &str, id: Option<String>, elapsed: u32| -> Result<()> {
            if let Some(id) = id {
                tx.execute(
                    &format!(
                        "UPDATE {table} SET elapsed_seconds = ?1, completed = 1, completed_at = ?2 WHERE id = ?3"
                    ),
                    params![elapsed, now_ms, id],
                )?;
            }
            Ok(())
        };
        let finish_pomodoro = |rec: &mut Recording| -> Result<()> {
            if let Some(id) = rec.pomodoro.take() {
                tx.execute(
                    "UPDATE pomodoros SET completed_at = ?1 WHERE id = ?2",
                    params![now_ms, id],
                )?;
            }
            rec.focus = None;
            rec.rest = None;
            Ok(())
        };

        match *op {
            RecordOp::BeginPomodoro { focus_seconds } => begin(rec, focus_seconds)?,
            RecordOp::FocusToBreak {
                elapsed_seconds,
                break_seconds,
            } => {
                finish_session("focus_sessions", rec.focus.take(), elapsed_seconds)?;
                if let Some(pomodoro) = &rec.pomodoro {
                    let id = new_id();
                    tx.execute(
                        "INSERT INTO break_sessions (id, pomodoro_id, configured_seconds, started_at, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?4)",
                        params![id, pomodoro, break_seconds, now_ms],
                    )?;
                    rec.rest = Some(id);
                }
            }
            RecordOp::BreakToFocus {
                elapsed_seconds,
                focus_seconds,
            } => {
                finish_session("break_sessions", rec.rest.take(), elapsed_seconds)?;
                finish_pomodoro(rec)?;
                begin(rec, focus_seconds)?;
            }
            RecordOp::End {
                phase,
                elapsed_seconds,
            } => {
                if phase == Phase::Focus {
                    finish_session("focus_sessions", rec.focus.take(), elapsed_seconds)?;
                } else if phase.is_break() {
                    finish_session("break_sessions", rec.rest.take(), elapsed_seconds)?;
                }
                finish_pomodoro(rec)?;
            }
        }
        tx.commit()?;
        self.save_recording()
    }

    /// Loads the whole history.
    pub fn records(&self) -> Result<Records> {
        let sessions = |table: &str| -> Result<Vec<Session>> {
            self.conn
                .prepare(&format!(
                    "SELECT {SESSION_COLUMNS} FROM {table} ORDER BY started_at"
                ))?
                .query_map([], session_row)?
                .collect()
        };
        Ok(Records {
            pomodoros: self
                .conn
                .prepare(
                    "SELECT id, created_at, completed_at, label FROM pomodoros ORDER BY created_at",
                )?
                .query_map([], pomodoro_row)?
                .collect::<Result<_>>()?,
            focus_sessions: sessions("focus_sessions")?,
            break_sessions: sessions("break_sessions")?,
        })
    }

    /// Removes one pomodoro and its sessions.
    pub fn delete_pomodoro(&mut self, id: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM pomodoros WHERE id = ?1", [id])?;
        if self.recording.pomodoro.as_deref() == Some(id) {
            self.recording = Recording {
                label: self.recording.label.take(),
                ..Recording::default()
            };
            self.save_recording()?;
        }
        Ok(())
    }

    /// Adds records from an export file. Rows already present are left as
    /// they are and counted as skipped.
    pub fn import(&mut self, records: &Records) -> Result<ImportResult> {
        let tx = self.conn.transaction()?;
        let mut result = ImportResult::default();
        for pomodoro in &records.pomodoros {
            let added = tx.execute(
                "INSERT OR IGNORE INTO pomodoros (id, created_at, completed_at, label) VALUES (?1, ?2, ?3, ?4)",
                params![pomodoro.id, pomodoro.created_at, pomodoro.completed_at, pomodoro.label],
            )?;
            result.pomodoros += added;
            result.skipped += 1 - added;
        }
        for (table, sessions, count) in [
            (
                "focus_sessions",
                &records.focus_sessions,
                &mut result.focus_sessions,
            ),
            (
                "break_sessions",
                &records.break_sessions,
                &mut result.break_sessions,
            ),
        ] {
            for session in sessions {
                // A session whose pomodoro is missing cannot be kept.
                let added = tx.execute(
                    &format!(
                        "INSERT OR IGNORE INTO {table} ({SESSION_COLUMNS})
                         SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8
                         WHERE EXISTS (SELECT 1 FROM pomodoros WHERE id = ?2)"
                    ),
                    params![
                        session.id,
                        session.pomodoro_id,
                        session.configured_seconds,
                        session.elapsed_seconds,
                        session.started_at,
                        session.completed_at,
                        session.completed,
                        session.created_at
                    ],
                )?;
                *count += added;
                result.skipped += 1 - added;
            }
        }
        tx.commit()?;
        Ok(result)
    }

    /// Adds the history from another database file, such as the web
    /// version's `data.db`. That file is only read.
    pub fn import_database(&mut self, path: impl AsRef<Path>) -> Result<ImportResult> {
        let other = Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI,
        )?;
        let has_label = other
            .prepare("SELECT 1 FROM pragma_table_info('pomodoros') WHERE name = 'label'")?
            .exists([])?;
        let label = if has_label { "label" } else { "NULL" };
        let sessions = |table: &str| -> Result<Vec<Session>> {
            other
                .prepare(&format!("SELECT {SESSION_COLUMNS} FROM {table}"))?
                .query_map([], session_row)?
                .collect()
        };
        let records = Records {
            pomodoros: other
                .prepare(&format!(
                    "SELECT id, created_at, completed_at, {label} FROM pomodoros"
                ))?
                .query_map([], pomodoro_row)?
                .collect::<Result<_>>()?,
            focus_sessions: sessions("focus_sessions")?,
            break_sessions: sessions("break_sessions")?,
        };
        self.import(&records)
    }

    /// Writes a complete copy of the database to `path`, which must not exist.
    pub fn backup(&self, path: impl AsRef<Path>) -> Result<()> {
        self.conn.execute(
            "VACUUM INTO ?1",
            [path.as_ref().to_string_lossy().into_owned()],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pomodoro_core::settings::Settings;

    fn full_pomodoro(store: &mut Store, at: i64) {
        store
            .apply(
                &RecordOp::BeginPomodoro {
                    focus_seconds: 1500,
                },
                at,
            )
            .unwrap();
        store
            .apply(
                &RecordOp::FocusToBreak {
                    elapsed_seconds: 1560,
                    break_seconds: 300,
                },
                at + 10,
            )
            .unwrap();
        store
            .apply(
                &RecordOp::End {
                    phase: Phase::Break,
                    elapsed_seconds: 280,
                },
                at + 20,
            )
            .unwrap();
    }

    #[test]
    fn records_a_pomodoro_from_start_to_end() {
        let mut store = Store::open_in_memory().unwrap();
        store.relabel("  deep work ").unwrap();
        full_pomodoro(&mut store, 1000);

        let records = store.records().unwrap();
        assert_eq!(records.pomodoros.len(), 1);
        let pomodoro = &records.pomodoros[0];
        assert_eq!(pomodoro.completed_at, Some(1020));
        assert_eq!(pomodoro.label.as_deref(), Some("deep work"));
        let focus = &records.focus_sessions[0];
        assert!(focus.completed);
        assert_eq!((focus.elapsed_seconds, focus.overtime()), (1560, 60));
        let rest = &records.break_sessions[0];
        assert_eq!((rest.elapsed_seconds, rest.completed_at), (280, Some(1020)));
        assert_eq!(rest.pomodoro_id, pomodoro.id);
    }

    #[test]
    fn a_break_ending_starts_the_next_pomodoro() {
        let mut store = Store::open_in_memory().unwrap();
        store
            .apply(
                &RecordOp::BeginPomodoro {
                    focus_seconds: 1500,
                },
                0,
            )
            .unwrap();
        store
            .apply(
                &RecordOp::FocusToBreak {
                    elapsed_seconds: 1500,
                    break_seconds: 300,
                },
                1,
            )
            .unwrap();
        store
            .apply(
                &RecordOp::BreakToFocus {
                    elapsed_seconds: 300,
                    focus_seconds: 1500,
                },
                2,
            )
            .unwrap();
        let records = store.records().unwrap();
        assert_eq!(records.pomodoros.len(), 2);
        assert_eq!(records.pomodoros[0].completed_at, Some(2));
        assert_eq!(records.pomodoros[1].completed_at, None);
        assert_eq!(records.focus_sessions.len(), 2);
        assert!(!records.focus_sessions[1].completed);
    }

    #[test]
    fn relabel_reaches_the_pomodoro_in_progress() {
        let mut store = Store::open_in_memory().unwrap();
        store
            .apply(
                &RecordOp::BeginPomodoro {
                    focus_seconds: 1500,
                },
                0,
            )
            .unwrap();
        store.relabel("emails").unwrap();
        assert_eq!(
            store.records().unwrap().pomodoros[0].label.as_deref(),
            Some("emails")
        );
        store.relabel(" ").unwrap();
        assert_eq!(store.records().unwrap().pomodoros[0].label, None);
        assert_eq!(store.label(), None);
    }

    #[test]
    fn saves_and_loads_values() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.get::<Settings>(SETTINGS_KEY), None);
        let settings = Settings {
            daily_goal: 3,
            ..Settings::default()
        };
        store.set(SETTINGS_KEY, &settings).unwrap();
        store.set(SETTINGS_KEY, &settings).unwrap();
        assert_eq!(store.get::<Settings>(SETTINGS_KEY), Some(settings));
    }

    #[test]
    fn import_adds_once_and_skips_orphans() {
        let mut source = Store::open_in_memory().unwrap();
        full_pomodoro(&mut source, 1000);
        let mut records = source.records().unwrap();
        let mut orphan = records.focus_sessions[0].clone();
        orphan.id = "orphan".into();
        orphan.pomodoro_id = "missing".into();
        records.focus_sessions.push(orphan);

        let mut store = Store::open_in_memory().unwrap();
        let first = store.import(&records).unwrap();
        assert_eq!(
            first,
            ImportResult {
                pomodoros: 1,
                focus_sessions: 1,
                break_sessions: 1,
                skipped: 1
            }
        );
        let second = store.import(&records).unwrap();
        assert_eq!(
            second.pomodoros + second.focus_sessions + second.break_sessions,
            0
        );
        assert_eq!(second.skipped, 4);
        assert_eq!(store.records().unwrap().pomodoros.len(), 1);
    }

    #[test]
    fn survives_reopening_and_imports_another_database() {
        let dir = std::env::temp_dir().join(format!("pomodoro-store-{}", new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (main, copy, legacy) = (
            dir.join("main.db"),
            dir.join("copy.db"),
            dir.join("legacy.db"),
        );

        {
            let mut store = Store::open(&main).unwrap();
            store
                .apply(
                    &RecordOp::BeginPomodoro {
                        focus_seconds: 1500,
                    },
                    5,
                )
                .unwrap();
        }
        let mut store = Store::open(&main).unwrap();
        store
            .apply(
                &RecordOp::End {
                    phase: Phase::Focus,
                    elapsed_seconds: 90,
                },
                9,
            )
            .unwrap();
        assert_eq!(store.records().unwrap().pomodoros[0].completed_at, Some(9));
        store.backup(&copy).unwrap();
        assert_eq!(
            Store::open(&copy).unwrap().records().unwrap(),
            store.records().unwrap()
        );

        // The web version's schema: no label column on very old files, plus a user column.
        let old = Connection::open(&legacy).unwrap();
        old.execute_batch(
            "CREATE TABLE pomodoros (id TEXT PRIMARY KEY, created_at INTEGER, completed_at INTEGER, user_id TEXT DEFAULT 'admin');
             CREATE TABLE focus_sessions (id TEXT PRIMARY KEY, pomodoro_id TEXT, configured_seconds INTEGER, elapsed_seconds INTEGER, started_at INTEGER, completed_at INTEGER, completed INTEGER, created_at INTEGER);
             CREATE TABLE break_sessions (id TEXT PRIMARY KEY, pomodoro_id TEXT, configured_seconds INTEGER, elapsed_seconds INTEGER, started_at INTEGER, completed_at INTEGER, completed INTEGER, created_at INTEGER);
             INSERT INTO pomodoros (id, created_at, completed_at) VALUES ('old', 1, 2);
             INSERT INTO focus_sessions VALUES ('old-f', 'old', 1500, 1500, 1, 2, 1, 1);",
        )
        .unwrap();
        drop(old);
        let result = store.import_database(&legacy).unwrap();
        assert_eq!((result.pomodoros, result.focus_sessions), (1, 1));
        assert_eq!(store.records().unwrap().pomodoros.len(), 2);

        drop(store);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn deleting_a_pomodoro_removes_its_sessions() {
        let mut store = Store::open_in_memory().unwrap();
        full_pomodoro(&mut store, 0);
        let id = store.records().unwrap().pomodoros[0].id.clone();
        store.delete_pomodoro(&id).unwrap();
        assert_eq!(store.records().unwrap(), Records::default());
    }
}
