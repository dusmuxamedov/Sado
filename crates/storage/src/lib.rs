#![forbid(unsafe_code)]
//! Local-only SQLite storage for Sado.
//!
//! No network, no cloud sync. The database lives under the user's application
//! data directory on Windows and inside the app's private files directory on
//! Android. History is opt-in (`history_enabled = false` by default).

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use text_pipeline::{DictionaryEntry, Snippet};
use thiserror::Error;

/// Errors produced by storage.
#[derive(Debug, Error)]
pub enum StorageError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("file system error: {0}")]
    Io(#[from] std::io::Error),
    #[error("storage lock poisoned")]
    Poisoned,
}

/// User-facing settings, shared by Windows and Android.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// UI language: `uz` (default), `ru`, `en`.
    pub ui_language: String,
    /// Output script: `latin_new`, `latin_old`, `cyrillic`.
    pub script: String,
    /// History storage is opt-in.
    pub history_enabled: bool,
    /// Maximum retained history rows.
    pub history_limit: u32,
    /// Remove hesitation/filler words before insertion.
    pub filler_removal: bool,
    /// Windows hold-to-talk hotkey.
    pub hotkey_hold: String,
    /// Windows toggle-recording hotkey.
    pub hotkey_toggle: String,
    /// Windows cancel-recording hotkey.
    pub hotkey_cancel: String,
    /// Windows "paste last dictation again" hotkey.
    pub hotkey_paste_last: String,
    /// Default Windows hotkey mode: `hold` or `toggle`.
    pub hotkey_mode: String,
    /// Temporarily disable global hotkeys.
    pub hotkeys_paused: bool,
    /// Start Sado when the user logs in (Windows, off by default).
    pub launch_on_login: bool,
    /// Text insertion method: `auto`, `sendinput`, or `clipboard`.
    pub insert_method: String,
    /// Save/restore clipboard around clipboard-based insertion.
    pub clipboard_fallback: bool,
    /// Unload language models after this many seconds of inactivity (0 = never).
    pub idle_unload_secs: u64,
    /// Lower CPU mode for live partial re-decodes.
    pub low_cpu: bool,
    /// Full-context beam width (1..=8).
    pub beam: u32,
    /// Last successfully used output script for the onboarding hint.
    pub onboarded: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            ui_language: "uz".to_string(),
            script: "latin_new".to_string(),
            history_enabled: false,
            history_limit: 500,
            filler_removal: false,
            hotkey_hold: "Ctrl+Alt+Space".to_string(),
            hotkey_toggle: "Ctrl+Alt+Shift+Space".to_string(),
            hotkey_cancel: "Ctrl+Alt+X".to_string(),
            hotkey_paste_last: "Ctrl+Alt+V".to_string(),
            hotkey_mode: "hold".to_string(),
            hotkeys_paused: false,
            launch_on_login: false,
            insert_method: "auto".to_string(),
            clipboard_fallback: true,
            idle_unload_secs: 300,
            low_cpu: false,
            beam: 4,
            onboarded: false,
        }
    }
}

impl Settings {
    /// Clamps values to safe ranges and falls back to defaults for unknown
    /// enum-like strings.
    pub fn normalized(mut self) -> Self {
        let d = Settings::default();
        if !matches!(self.ui_language.as_str(), "uz" | "ru" | "en") {
            self.ui_language = d.ui_language;
        }
        if !matches!(self.script.as_str(), "latin_new" | "latin_old" | "cyrillic") {
            self.script = d.script;
        }
        if !matches!(self.hotkey_mode.as_str(), "hold" | "toggle") {
            self.hotkey_mode = d.hotkey_mode;
        }
        if !matches!(
            self.insert_method.as_str(),
            "auto" | "sendinput" | "clipboard"
        ) {
            self.insert_method = d.insert_method;
        }
        self.history_limit = self.history_limit.clamp(1, 5000);
        self.beam = self.beam.clamp(1, 8);
        self.idle_unload_secs = self.idle_unload_secs.min(86_400);
        if self.hotkey_hold.trim().is_empty() {
            self.hotkey_hold = d.hotkey_hold;
        }
        if self.hotkey_toggle.trim().is_empty() {
            self.hotkey_toggle = d.hotkey_toggle;
        }
        if self.hotkey_cancel.trim().is_empty() {
            self.hotkey_cancel = d.hotkey_cancel;
        }
        if self.hotkey_paste_last.trim().is_empty() {
            self.hotkey_paste_last = d.hotkey_paste_last;
        }
        self
    }
}

/// One stored history row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: i64,
    pub text: String,
    /// Unix seconds.
    pub created_at: i64,
}

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Thread-safe SQLite handle.
pub struct Storage {
    conn: Mutex<Connection>,
    in_memory: bool,
}

impl Storage {
    /// Opens (or creates) the database at `path`.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        Self::init(conn, false)
    }

    /// Opens an in-memory database (tests and ephemeral previews).
    pub fn open_in_memory() -> Result<Self, StorageError> {
        let conn = Connection::open_in_memory()?;
        Self::init(conn, true)
    }

    fn init(conn: Connection, in_memory: bool) -> Result<Self, StorageError> {
        conn.busy_timeout(std::time::Duration::from_millis(5000))?;
        if !in_memory {
            let _ = conn.pragma_update(None, "journal_mode", "WAL");
        }
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS settings (
                 id INTEGER PRIMARY KEY CHECK (id = 1),
                 json TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS dictionary (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 src TEXT NOT NULL,
                 dst TEXT NOT NULL,
                 case_sensitive INTEGER NOT NULL DEFAULT 0
             );
             CREATE TABLE IF NOT EXISTS snippets (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 trigger TEXT NOT NULL,
                 expansion TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS history (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 text TEXT NOT NULL,
                 created_at INTEGER NOT NULL
             );",
        )?;
        Ok(Self {
            conn: Mutex::new(conn),
            in_memory,
        })
    }

    pub fn is_in_memory(&self) -> bool {
        self.in_memory
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>, StorageError> {
        self.conn.lock().map_err(|_| StorageError::Poisoned)
    }

    /// Loads settings (or defaults if not saved yet).
    pub fn get_settings(&self) -> Result<Settings, StorageError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare("SELECT json FROM settings WHERE id = 1")?;
        let mut rows = stmt.query([])?;
        if let Some(row) = rows.next()? {
            let json: String = row.get(0)?;
            let parsed: Settings = serde_json::from_str(&json).unwrap_or_default();
            Ok(parsed.normalized())
        } else {
            Ok(Settings::default())
        }
    }

    /// Saves settings atomically.
    pub fn save_settings(&self, settings: &Settings) -> Result<(), StorageError> {
        let s = settings.clone().normalized();
        let json = serde_json::to_string(&s)?;
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO settings (id, json) VALUES (1, ?1)
             ON CONFLICT(id) DO UPDATE SET json = excluded.json",
            params![json],
        )?;
        Ok(())
    }

    /// Lists dictionary entries in insertion order.
    pub fn list_dictionary(&self) -> Result<Vec<DictionaryEntry>, StorageError> {
        let conn = self.lock()?;
        let mut stmt =
            conn.prepare("SELECT src, dst, case_sensitive FROM dictionary ORDER BY id ASC")?;
        let rows = stmt.query_map([], |row| {
            Ok(DictionaryEntry {
                from: row.get::<_, String>(0)?,
                to: row.get::<_, String>(1)?,
                case_sensitive: row.get::<_, i64>(2)? != 0,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Replaces the whole dictionary in one transaction.
    pub fn replace_dictionary(&self, entries: &[DictionaryEntry]) -> Result<(), StorageError> {
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM dictionary", [])?;
        {
            let mut stmt = tx
                .prepare("INSERT INTO dictionary (src, dst, case_sensitive) VALUES (?1, ?2, ?3)")?;
            for e in entries {
                if e.from.trim().is_empty() {
                    continue;
                }
                stmt.execute(params![e.from, e.to, if e.case_sensitive { 1 } else { 0 }])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Lists snippets in insertion order.
    pub fn list_snippets(&self) -> Result<Vec<Snippet>, StorageError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare("SELECT trigger, expansion FROM snippets ORDER BY id ASC")?;
        let rows = stmt.query_map([], |row| {
            Ok(Snippet {
                trigger: row.get(0)?,
                expansion: row.get(1)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Replaces all snippets in one transaction.
    pub fn replace_snippets(&self, snippets: &[Snippet]) -> Result<(), StorageError> {
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM snippets", [])?;
        {
            let mut stmt =
                tx.prepare("INSERT INTO snippets (trigger, expansion) VALUES (?1, ?2)")?;
            for s in snippets {
                if s.trigger.trim().is_empty() {
                    continue;
                }
                stmt.execute(params![s.trigger, s.expansion])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Adds a history entry only when history is enabled. Old rows beyond the
    /// configured limit are pruned. Returns the new row id, or `None` when
    /// history is disabled or the text is empty.
    pub fn add_history(&self, text: &str) -> Result<Option<i64>, StorageError> {
        let clean = text.trim();
        if clean.is_empty() {
            return Ok(None);
        }
        let settings = self.get_settings()?;
        if !settings.history_enabled {
            return Ok(None);
        }
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO history (text, created_at) VALUES (?1, ?2)",
            params![clean, now_unix()],
        )?;
        let id = tx.last_insert_rowid();
        tx.execute(
            "DELETE FROM history WHERE id NOT IN (SELECT id FROM history ORDER BY id DESC LIMIT ?1)",
            params![settings.history_limit as i64],
        )?;
        tx.commit()?;
        Ok(Some(id))
    }

    /// Lists history newest-first. `limit <= 0` returns all rows.
    pub fn list_history(&self, limit: i64) -> Result<Vec<HistoryEntry>, StorageError> {
        let conn = self.lock()?;
        let sql = if limit > 0 {
            "SELECT id, text, created_at FROM history ORDER BY id DESC LIMIT ?1"
        } else {
            "SELECT id, text, created_at FROM history ORDER BY id DESC"
        };
        let mut out = Vec::new();
        if limit > 0 {
            let mut stmt = conn.prepare(sql)?;
            let rows = stmt.query_map(params![limit], |row| {
                Ok(HistoryEntry {
                    id: row.get(0)?,
                    text: row.get(1)?,
                    created_at: row.get(2)?,
                })
            })?;
            for r in rows {
                out.push(r?);
            }
        } else {
            let mut stmt = conn.prepare(sql)?;
            let rows = stmt.query_map([], |row| {
                Ok(HistoryEntry {
                    id: row.get(0)?,
                    text: row.get(1)?,
                    created_at: row.get(2)?,
                })
            })?;
            for r in rows {
                out.push(r?);
            }
        }
        Ok(out)
    }

    /// Deletes all history rows.
    pub fn clear_history(&self) -> Result<(), StorageError> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM history", [])?;
        Ok(())
    }

    /// Returns the number of history rows.
    pub fn history_count(&self) -> Result<i64, StorageError> {
        let conn = self.lock()?;
        Ok(conn.query_row("SELECT COUNT(*) FROM history", [], |r| r.get(0))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_settings_are_private_and_uzbek() {
        let s = Settings::default();
        assert_eq!(s.ui_language, "uz");
        assert_eq!(s.script, "latin_new");
        assert!(!s.history_enabled);
        assert!(!s.launch_on_login);
        assert!(!s.filler_removal);
        assert_eq!(s.idle_unload_secs, 300);
    }

    #[test]
    fn settings_roundtrip_and_clamping() {
        let st = Storage::open_in_memory().unwrap();
        let mut s = st.get_settings().unwrap();
        assert_eq!(s, Settings::default());
        s.ui_language = "ru".into();
        s.script = "cyrillic".into();
        s.history_limit = 99_999;
        s.beam = 0;
        st.save_settings(&s).unwrap();
        let loaded = st.get_settings().unwrap();
        assert_eq!(loaded.ui_language, "ru");
        assert_eq!(loaded.script, "cyrillic");
        assert_eq!(loaded.history_limit, 5000);
        assert_eq!(loaded.beam, 1);
    }

    #[test]
    fn dictionary_and_snippets_roundtrip() {
        let st = Storage::open_in_memory().unwrap();
        let dict = vec![
            DictionaryEntry {
                from: "sado".into(),
                to: "Sado".into(),
                case_sensitive: true,
            },
            DictionaryEntry {
                from: " ".into(),
                to: "skip".into(),
                case_sensitive: false,
            },
        ];
        st.replace_dictionary(&dict).unwrap();
        let got = st.list_dictionary().unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].from, "sado");
        let sn = vec![Snippet {
            trigger: "salom".into(),
            expansion: "Assalomu alaykum".into(),
        }];
        st.replace_snippets(&sn).unwrap();
        assert_eq!(st.list_snippets().unwrap(), sn);
        st.replace_snippets(&[]).unwrap();
        assert!(st.list_snippets().unwrap().is_empty());
    }

    #[test]
    fn history_is_opt_in_and_pruned() {
        let st = Storage::open_in_memory().unwrap();
        assert_eq!(st.add_history("salom").unwrap(), None);
        let mut s = st.get_settings().unwrap();
        s.history_enabled = true;
        s.history_limit = 2;
        st.save_settings(&s).unwrap();
        st.add_history("bir").unwrap();
        st.add_history("ikki").unwrap();
        st.add_history("uch").unwrap();
        let h = st.list_history(0).unwrap();
        assert_eq!(h.len(), 2);
        assert_eq!(h[0].text, "uch");
        assert_eq!(h[1].text, "ikki");
        st.clear_history().unwrap();
        assert_eq!(st.history_count().unwrap(), 0);
        st.add_history("   ").unwrap();
        assert_eq!(st.history_count().unwrap(), 0);
    }
}
