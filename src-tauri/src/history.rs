//! Dictation History and Pronunciation usage, in one SQLite file (ADR 0005).
//!
//! History is opt-in. It holds only the typed text and facts about it, never
//! audio, and nothing from it is logged.

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::functions::FunctionFlags;
use rusqlite::{params, Connection};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::cleanup::Change;
use crate::settings::{Retention, Store};

pub const FILE: &str = "history.sqlite";
const PAGE: i64 = 50;
const DAY_MS: i64 = 24 * 60 * 60 * 1000;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Entry {
    pub id: i64,
    /// Unix time in milliseconds.
    pub at: i64,
    /// The app the text was typed into.
    pub app: String,
    pub text: String,
    pub speech_ms: i64,
    /// Finishing → typed.
    pub process_ms: i64,
    pub changes: Vec<Change>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Use {
    pub uses: i64,
    pub last_at: i64,
}

pub struct History {
    db: Connection,
}

impl History {
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        Self::init(Connection::open(path).map_err(|e| e.to_string())?)
    }

    #[cfg(test)]
    fn in_memory() -> Self {
        Self::init(Connection::open_in_memory().unwrap()).unwrap()
    }

    fn init(db: Connection) -> Result<Self, String> {
        // The search index holds each text with letters that have no accent to strip folded to
        // plain ones, so "o" finds "ø" as "e" finds "é" (unicode61 already removes accents).
        db.create_scalar_function(
            "zpeak_fold",
            1,
            FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
            |ctx| Ok(fold(&ctx.get::<String>(0)?)),
        )
        .map_err(|e| e.to_string())?;
        db.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA secure_delete = ON;
             CREATE TABLE IF NOT EXISTS dictation (
                 id INTEGER PRIMARY KEY,
                 at INTEGER NOT NULL,
                 app TEXT NOT NULL,
                 text TEXT NOT NULL,
                 speech_ms INTEGER NOT NULL,
                 process_ms INTEGER NOT NULL,
                 changes TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS dictation_at ON dictation (at);
             CREATE VIRTUAL TABLE IF NOT EXISTS dictation_text USING fts5 (
                 text, content = 'dictation', content_rowid = 'id',
                 tokenize = 'unicode61 remove_diacritics 2'
             );
             CREATE TABLE IF NOT EXISTS pronunciation_use (
                 word TEXT PRIMARY KEY,
                 uses INTEGER NOT NULL,
                 last_at INTEGER NOT NULL
             );",
        )
        .map_err(|e| e.to_string())?;
        let version: i64 = db
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        if version < 1 {
            // Version 1 indexes folded text: replace the triggers and index every entry again.
            db.execute_batch(
                "BEGIN;
                 DROP TRIGGER IF EXISTS dictation_added;
                 DROP TRIGGER IF EXISTS dictation_removed;
                 CREATE TRIGGER dictation_added AFTER INSERT ON dictation BEGIN
                     INSERT INTO dictation_text (rowid, text) VALUES (new.id, zpeak_fold(new.text));
                 END;
                 CREATE TRIGGER dictation_removed AFTER DELETE ON dictation BEGIN
                     INSERT INTO dictation_text (dictation_text, rowid, text)
                         VALUES ('delete', old.id, zpeak_fold(old.text));
                 END;
                 INSERT INTO dictation_text (dictation_text) VALUES ('delete-all');
                 INSERT INTO dictation_text (rowid, text) SELECT id, zpeak_fold(text) FROM dictation;
                 PRAGMA user_version = 1;
                 COMMIT;",
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(Self { db })
    }

    pub fn add(&self, at: i64, app: &str, text: &str, speech_ms: i64, process_ms: i64, changes: &[Change]) {
        let changes = serde_json::to_string(changes).unwrap_or_else(|_| "[]".into());
        let result = self.db.execute(
            "INSERT INTO dictation (at, app, text, speech_ms, process_ms, changes) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![at, app, text, speech_ms, process_ms, changes],
        );
        if let Err(err) = result {
            log::error!("History: could not save a Dictation: {err}");
        }
    }

    /// The newest entries older than `before` (an id), matching every word of
    /// `search` as a prefix when given.
    pub fn page(&self, search: &str, before: Option<i64>) -> Vec<Entry> {
        let before = before.unwrap_or(i64::MAX);
        let query = fts_query(search);
        let result = if query.is_empty() {
            self.db
                .prepare_cached(
                    "SELECT id, at, app, text, speech_ms, process_ms, changes FROM dictation
                     WHERE id < ?1 ORDER BY id DESC LIMIT ?2",
                )
                .and_then(|mut s| s.query_map(params![before, PAGE], row)?.collect())
        } else {
            self.db
                .prepare_cached(
                    "SELECT d.id, d.at, d.app, d.text, d.speech_ms, d.process_ms, d.changes
                     FROM dictation_text JOIN dictation d ON d.id = dictation_text.rowid
                     WHERE dictation_text MATCH ?1 AND d.id < ?2 ORDER BY d.id DESC LIMIT ?3",
                )
                .and_then(|mut s| s.query_map(params![query, before, PAGE], row)?.collect())
        };
        result.unwrap_or_else(|err| {
            log::error!("History: search failed: {err}");
            Vec::new()
        })
    }

    pub fn count(&self) -> i64 {
        self.db
            .query_row("SELECT count(*) FROM dictation", [], |r| r.get(0))
            .unwrap_or(0)
    }

    pub fn delete(&self, id: i64) {
        let _ = self.db.execute("DELETE FROM dictation WHERE id = ?1", [id]);
    }

    /// Deletes every entry and leaves none of their text in the file.
    pub fn clear(&self) {
        let result = self.db.execute_batch(
            "DELETE FROM dictation;
             INSERT INTO dictation_text (dictation_text) VALUES ('delete-all');
             VACUUM;
             PRAGMA wal_checkpoint(TRUNCATE);",
        );
        if let Err(err) = result {
            log::error!("History: could not clear: {err}");
        }
    }

    /// Deletes entries from before `cutoff` (Unix ms); returns how many.
    pub fn prune(&self, cutoff: i64) -> usize {
        self.db
            .execute("DELETE FROM dictation WHERE at < ?1", [cutoff])
            .unwrap_or(0)
    }

    /// Writes every entry, oldest first, as plain text.
    pub fn export(&self, out: &mut impl Write) -> Result<usize, String> {
        let mut stmt = self
            .db
            .prepare("SELECT id, at, app, text, speech_ms, process_ms, changes FROM dictation ORDER BY id")
            .map_err(|e| e.to_string())?;
        let mut n = 0;
        for entry in stmt.query_map([], row).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            writeln!(out, "{} · {}\n{}\n", local_time(entry.at), entry.app, entry.text).map_err(|e| e.to_string())?;
            n += 1;
        }
        Ok(n)
    }

    pub fn note_use(&self, word: &str, times: usize, at: i64) {
        let _ = self.db.execute(
            "INSERT INTO pronunciation_use (word, uses, last_at) VALUES (?1, ?2, ?3)
             ON CONFLICT (word) DO UPDATE SET uses = uses + ?2, last_at = ?3",
            params![word, times as i64, at],
        );
    }

    pub fn uses(&self) -> HashMap<String, Use> {
        let mut stmt = match self.db.prepare("SELECT word, uses, last_at FROM pronunciation_use") {
            Ok(s) => s,
            Err(_) => return HashMap::new(),
        };
        stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                Use {
                    uses: r.get(1)?,
                    last_at: r.get(2)?,
                },
            ))
        })
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    #[cfg(test)]
    fn last_use(&self, word: &str) -> Option<Use> {
        use rusqlite::OptionalExtension;
        self.db
            .query_row(
                "SELECT uses, last_at FROM pronunciation_use WHERE word = ?1",
                [word],
                |r| {
                    Ok(Use {
                        uses: r.get(0)?,
                        last_at: r.get(1)?,
                    })
                },
            )
            .optional()
            .unwrap()
    }
}

fn row(r: &rusqlite::Row) -> rusqlite::Result<Entry> {
    Ok(Entry {
        id: r.get(0)?,
        at: r.get(1)?,
        app: r.get(2)?,
        text: r.get(3)?,
        speech_ms: r.get(4)?,
        process_ms: r.get(5)?,
        changes: serde_json::from_str(&r.get::<_, String>(6)?).unwrap_or_default(),
    })
}

/// Letters that are their own letter rather than an accented one, spelled with plain ones:
/// "ø" as "o", "æ" as "ae", "ß" as "ss". Accents (é, å, ü) are left to the index's tokenizer.
fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            'ø' | 'Ø' => out.push('o'),
            'æ' | 'Æ' => out.push_str("ae"),
            'œ' | 'Œ' => out.push_str("oe"),
            'ß' | 'ẞ' => out.push_str("ss"),
            'ł' | 'Ł' => out.push('l'),
            'đ' | 'Đ' | 'ð' | 'Ð' => out.push('d'),
            'þ' | 'Þ' => out.push_str("th"),
            'ı' => out.push('i'),
            _ => out.push(c),
        }
    }
    out
}

/// Each search word as a quoted prefix, so punctuation can't break the query.
fn fts_query(search: &str) -> String {
    fold(search)
        .split_whitespace()
        .map(|w| format!("\"{}\"*", w.replace('"', "")))
        .filter(|w| w != "\"\"*")
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// "2026-11-06 14:05" in the user's time zone.
fn local_time(ms: i64) -> String {
    let secs = (ms / 1000) as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&secs, &mut tm) };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min
    )
}

/// The History file, opened on first use.
#[derive(Default)]
pub struct Db(Mutex<Option<History>>);

pub fn path(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_data_dir().ok().map(|d| d.join(FILE))
}

/// Runs `f` with the History file, opening it if needed.
pub fn with<T>(app: &AppHandle, f: impl FnOnce(&History) -> T) -> Option<T> {
    let db = app.state::<Db>();
    let mut slot = db.0.lock().unwrap();
    if slot.is_none() {
        match path(app)
            .ok_or("no app data folder".to_string())
            .and_then(|p| History::open(&p))
        {
            Ok(h) => *slot = Some(h),
            Err(err) => {
                log::error!("History: could not open: {err}");
                return None;
            }
        }
    }
    slot.as_ref().map(f)
}

/// Saves a finished Dictation when History is on.
pub fn record(app: &AppHandle, typed_into: &str, text: &str, speech_ms: i64, process_ms: i64, changes: &[Change]) {
    if !app.state::<Store>().get().history {
        return;
    }
    with(app, |h| {
        h.add(now_ms(), typed_into, text, speech_ms, process_ms, changes)
    });
}

/// Drops entries past the retention; run at launch and daily.
pub fn prune(app: &AppHandle) {
    let settings = app.state::<Store>().get();
    let Some(days) = settings.retention.days() else { return };
    if !settings.history && path(app).is_none_or(|p| !p.exists()) {
        return;
    }
    let cutoff = now_ms() - days as i64 * DAY_MS;
    if let Some(n) = with(app, |h| h.prune(cutoff)).filter(|&n| n > 0) {
        log::info!("History: pruned {n} entries older than {days} days");
    }
}

#[tauri::command]
pub fn history_page(app: AppHandle, search: String, before: Option<i64>) -> Vec<Entry> {
    with(&app, |h| h.page(&search, before)).unwrap_or_default()
}

#[tauri::command]
pub fn history_count(app: AppHandle) -> i64 {
    with(&app, History::count).unwrap_or(0)
}

#[tauri::command]
pub fn history_delete(app: AppHandle, id: i64) {
    with(&app, |h| h.delete(id));
}

#[tauri::command]
pub fn history_clear(app: AppHandle) {
    with(&app, History::clear);
}

/// Writes History to ~/Downloads as a text file and shows it in Finder.
#[tauri::command]
pub fn history_export(app: AppHandle) -> Result<String, String> {
    let dir = app.path().download_dir().map_err(|e| e.to_string())?;
    let file = dir.join(format!("Zpeak History {}.txt", &local_time(now_ms())[..10]));
    let mut out = std::io::BufWriter::new(std::fs::File::create(&file).map_err(|e| e.to_string())?);
    let n = with(&app, |h| h.export(&mut out)).ok_or("History is unavailable")??;
    out.flush().map_err(|e| e.to_string())?;
    log::info!("History: exported {n} entries");
    crate::console::reveal(&file);
    Ok(file.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn set_history(app: AppHandle, on: bool, delete: bool) {
    app.state::<Store>().update(|s| s.history = on);
    if delete {
        with(&app, History::clear);
    }
    log::info!("History: {}", if on { "on" } else { "off" });
    if on {
        prune(&app);
    }
}

#[tauri::command]
pub fn set_retention(app: AppHandle, retention: Retention) {
    app.state::<Store>().update(|s| s.retention = retention);
    prune(&app);
}

#[tauri::command]
pub fn pronunciation_uses(app: AppHandle) -> HashMap<String, Use> {
    with(&app, History::uses).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled(n: i64) -> History {
        let h = History::in_memory();
        for i in 1..=n {
            h.add(i * 1000, "Notes", &format!("note number {i}"), 1500, 200, &[]);
        }
        h
    }

    #[test]
    fn pages_newest_first_without_overlap() {
        let h = filled(120);
        let first = h.page("", None);
        assert_eq!(first.len() as i64, PAGE);
        assert_eq!(first[0].text, "note number 120");
        let second = h.page("", first.last().map(|e| e.id));
        assert_eq!(second[0].text, "note number 70");
        let third = h.page("", second.last().map(|e| e.id));
        assert_eq!(third.len(), 20);
        assert!(h.page("", third.last().map(|e| e.id)).is_empty());
    }

    #[test]
    fn searches_by_word_prefix_and_ignores_accents() {
        let h = History::in_memory();
        h.add(1, "Slack", "Deploy the café release", 1, 1, &[]);
        h.add(2, "Mail", "Lunch on Friday", 1, 1, &[]);
        let hits = |q: &str| h.page(q, None).into_iter().map(|e| e.app).collect::<Vec<_>>();
        assert_eq!(hits("cafe"), ["Slack"]);
        assert_eq!(hits("rel dep"), ["Slack"]);
        assert_eq!(hits("fri"), ["Mail"]);
        assert!(hits("\"unbalanced").is_empty());
        assert_eq!(hits("").len(), 2);
    }

    #[test]
    fn letters_of_their_own_match_their_plain_spelling() {
        let h = History::in_memory();
        h.add(1, "Notes", "Møte med Ærlend i Tromsø", 1, 1, &[]);
        h.add(2, "Mail", "Grüße aus der Straße", 1, 1, &[]);
        let hits = |q: &str| h.page(q, None).into_iter().map(|e| e.app).collect::<Vec<_>>();
        assert_eq!(hits("mote"), ["Notes"]);
        assert_eq!(hits("møte"), ["Notes"]);
        assert_eq!(hits("aerlend troms"), ["Notes"]);
        assert_eq!(hits("Ærlend"), ["Notes"]);
        assert_eq!(hits("strasse"), ["Mail"]);
        assert_eq!(hits("grusse"), ["Mail"]);
        h.delete(1);
        assert!(hits("mote").is_empty());
    }

    #[test]
    fn an_index_from_before_folding_is_rebuilt() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE dictation (id INTEGER PRIMARY KEY, at INTEGER NOT NULL, app TEXT NOT NULL,
                 text TEXT NOT NULL, speech_ms INTEGER NOT NULL, process_ms INTEGER NOT NULL,
                 changes TEXT NOT NULL);
             CREATE VIRTUAL TABLE dictation_text USING fts5 (
                 text, content = 'dictation', content_rowid = 'id',
                 tokenize = 'unicode61 remove_diacritics 2');
             CREATE TRIGGER dictation_added AFTER INSERT ON dictation BEGIN
                 INSERT INTO dictation_text (rowid, text) VALUES (new.id, new.text);
             END;
             INSERT INTO dictation VALUES (1, 1, 'Notes', 'Tromsø', 1, 1, '[]');",
        )
        .unwrap();
        let h = History::init(db).unwrap();
        assert_eq!(h.page("tromso", None).len(), 1);
        h.add(2, "Mail", "Tromsø again", 1, 1, &[]);
        assert_eq!(h.page("tromso", None).len(), 2);
        h.delete(1);
        assert_eq!(h.page("tromso", None).len(), 1);
    }

    #[test]
    fn searches_page_too() {
        let h = filled(80);
        let first = h.page("note", None);
        assert_eq!(first.len() as i64, PAGE);
        assert_eq!(h.page("note", first.last().map(|e| e.id)).len(), 30);
    }

    #[test]
    fn keeps_cleanup_changes() {
        let h = History::in_memory();
        let changes = [Change::Filler { word: "um".into() }];
        h.add(1, "Notes", "Hi", 1, 1, &changes);
        assert_eq!(h.page("", None)[0].changes, changes);
    }

    #[test]
    fn deletes_prunes_and_clears_including_the_search_index() {
        let h = filled(10);
        h.delete(h.page("", None)[0].id);
        assert_eq!(h.count(), 9);
        assert_eq!(h.prune(5000), 4);
        assert_eq!(h.count(), 5);
        assert!(h.page("4", None).is_empty());
        h.clear();
        assert_eq!(h.count(), 0);
        assert!(h.page("note", None).is_empty());
    }

    #[test]
    fn exports_oldest_first() {
        let h = filled(2);
        let mut out = Vec::new();
        assert_eq!(h.export(&mut out).unwrap(), 2);
        let text = String::from_utf8(out).unwrap();
        assert!(text.find("note number 1").unwrap() < text.find("note number 2").unwrap());
        assert!(text.contains(" · Notes\n"));
    }

    #[test]
    fn counts_pronunciation_uses() {
        let h = History::in_memory();
        h.note_use("Zpeak", 2, 10);
        h.note_use("Zpeak", 1, 20);
        assert_eq!(h.last_use("Zpeak"), Some(Use { uses: 3, last_at: 20 }));
        assert_eq!(h.uses().len(), 1);
    }
}
