use crate::models::{DailyBar, MacroPoint};
use rusqlite::{params, Connection};
use std::path::Path;

/// Ultra-fast bundled SQLite WAL + WITHOUT ROWID market store.
pub struct SqliteMarketStore {
    conn: Connection,
}

impl SqliteMarketStore {
    pub fn open<P: AsRef<Path>>(db_path: P) -> rusqlite::Result<Self> {
        if let Some(parent) = db_path.as_ref().parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(db_path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA temp_store = MEMORY;
             PRAGMA mmap_size = 134217728;

             CREATE TABLE IF NOT EXISTS daily_bars (
                 symbol     TEXT    NOT NULL,
                 date       INTEGER NOT NULL,
                 open       REAL    NOT NULL,
                 high       REAL    NOT NULL,
                 low        REAL    NOT NULL,
                 close      REAL    NOT NULL,
                 adj_close  REAL    NOT NULL,
                 volume     INTEGER NOT NULL,
                 PRIMARY KEY (symbol, date)
             ) WITHOUT ROWID;

             CREATE TABLE IF NOT EXISTS macro_series (
                 series_id  TEXT    NOT NULL,
                 date       INTEGER NOT NULL,
                 value      REAL    NOT NULL,
                 PRIMARY KEY (series_id, date)
             ) WITHOUT ROWID;

             CREATE TABLE IF NOT EXISTS sync_state (
                 source_key     TEXT PRIMARY KEY,
                 last_date      INTEGER NOT NULL,
                 last_adj_close REAL    NOT NULL,
                 updated_utc    INTEGER NOT NULL
             ) WITHOUT ROWID;",
        )?;
        Ok(Self { conn })
    }

    pub fn get_sync_state(&self, key: &str) -> rusqlite::Result<Option<(i32, f64)>> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT last_date, last_adj_close FROM sync_state WHERE source_key = ?1")?;
        let mut rows = stmt.query(params![key])?;
        if let Some(row) = rows.next()? {
            Ok(Some((row.get(0)?, row.get(1)?)))
        } else {
            Ok(None)
        }
    }

    pub fn get_adj_close_on_date(&self, symbol: &str, date_int: i32) -> rusqlite::Result<Option<f64>> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT adj_close FROM daily_bars WHERE symbol = ?1 AND date = ?2")?;
        let mut rows = stmt.query(params![symbol, date_int])?;
        if let Some(row) = rows.next()? {
            Ok(Some(row.get(0)?))
        } else {
            Ok(None)
        }
    }

    pub fn upsert_bars(&mut self, symbol: &str, bars: &[DailyBar], replace_all: bool) -> rusqlite::Result<()> {
        if bars.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        if replace_all {
            tx.execute("DELETE FROM daily_bars WHERE symbol = ?1", params![symbol])?;
        }
        {
            let mut stmt = tx.prepare_cached(
                "INSERT OR REPLACE INTO daily_bars (symbol, date, open, high, low, close, adj_close, volume)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            for b in bars {
                stmt.execute(params![
                    symbol, b.date_int, b.open, b.high, b.low, b.close, b.adj_close, b.volume
                ])?;
            }
        }
        let last = bars.iter().max_by_key(|b| b.date_int).unwrap();
        let now_utc = chrono::Utc::now().timestamp();
        tx.execute(
            "INSERT OR REPLACE INTO sync_state (source_key, last_date, last_adj_close, updated_utc)
             VALUES (?1, ?2, ?3, ?4)",
            params![symbol, last.date_int, last.adj_close, now_utc],
        )?;
        tx.commit()
    }

    pub fn upsert_macro(&mut self, series_id: &str, pts: &[MacroPoint]) -> rusqlite::Result<()> {
        if pts.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare_cached(
                "INSERT OR REPLACE INTO macro_series (series_id, date, value) VALUES (?1, ?2, ?3)",
            )?;
            for p in pts {
                stmt.execute(params![series_id, p.date_int, p.value])?;
            }
        }
        let last = pts.iter().max_by_key(|p| p.date_int).unwrap();
        let now_utc = chrono::Utc::now().timestamp();
        tx.execute(
            "INSERT OR REPLACE INTO sync_state (source_key, last_date, last_adj_close, updated_utc)
             VALUES (?1, ?2, ?3, ?4)",
            params![format!("MACRO:{series_id}"), last.date_int, last.value, now_utc],
        )?;
        tx.commit()
    }

    pub fn load_bars(&self, symbol: &str) -> rusqlite::Result<Vec<DailyBar>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT date, open, high, low, close, adj_close, volume
             FROM daily_bars WHERE symbol = ?1 ORDER BY date ASC",
        )?;
        let iter = stmt.query_map(params![symbol], |r| {
            Ok(DailyBar {
                date_int: r.get(0)?,
                open: r.get(1)?,
                high: r.get(2)?,
                low: r.get(3)?,
                close: r.get(4)?,
                adj_close: r.get(5)?,
                volume: r.get(6)?,
            })
        })?;
        let mut out = Vec::with_capacity(3000);
        for item in iter {
            out.push(item?);
        }
        Ok(out)
    }

    pub fn load_macro(&self, series_id: &str) -> rusqlite::Result<Vec<MacroPoint>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT date, value FROM macro_series WHERE series_id = ?1 ORDER BY date ASC",
        )?;
        let iter = stmt.query_map(params![series_id], |r| {
            Ok(MacroPoint {
                date_int: r.get(0)?,
                value: r.get(1)?,
            })
        })?;
        let mut out = Vec::with_capacity(1000);
        for item in iter {
            out.push(item?);
        }
        Ok(out)
    }
}
