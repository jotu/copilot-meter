use std::path::Path;

use time::{Date, OffsetDateTime};

use crate::usage::ModelUsage;

pub type Result<T> = rusqlite::Result<T>;

/// A month-to-date reading taken at a point in time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Snapshot {
    pub at: OffsetDateTime,
    pub month_total: f64,
}

/// The credit total for one UTC day.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DayTotal {
    pub date: Date,
    pub credits: f64,
    /// True when the total was fetched after the day had settled, so it never needs refetching.
    pub is_final: bool,
}

/// Local SQLite persistence for snapshots and finished-day totals.
pub struct Store {
    conn: rusqlite::Connection,
}

const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS snapshots (
        at_unix     INTEGER NOT NULL,
        month_total REAL    NOT NULL
    );
    CREATE INDEX IF NOT EXISTS snapshots_at ON snapshots (at_unix);
    CREATE TABLE IF NOT EXISTS days (
        date     TEXT PRIMARY KEY,
        credits  REAL NOT NULL,
        is_final INTEGER NOT NULL,
        models_saved INTEGER NOT NULL DEFAULT 0
    );
    CREATE TABLE IF NOT EXISTS day_models (
        date    TEXT NOT NULL,
        model   TEXT NOT NULL,
        credits REAL NOT NULL,
        PRIMARY KEY (date, model)
    );
";

/// `~/Library/Application Support/copilot-meter/data.sqlite`, creating the directory.
pub fn default_db_path() -> std::io::Result<std::path::PathBuf> {
    let home = std::env::var_os("HOME").ok_or_else(|| std::io::Error::other("HOME is not set"))?;
    let dir = std::path::PathBuf::from(home).join("Library/Application Support/copilot-meter");
    std::fs::create_dir_all(&dir)?;
    Ok(dir.join("data.sqlite"))
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        Self::init(rusqlite::Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(rusqlite::Connection::open_in_memory()?)
    }

    fn init(conn: rusqlite::Connection) -> Result<Self> {
        conn.execute_batch(SCHEMA)?;
        // Databases from before per-model data existed lack this column.
        let has_column = conn
            .prepare("SELECT 1 FROM pragma_table_info('days') WHERE name = 'models_saved'")?
            .exists([])?;
        if !has_column {
            conn.execute_batch(
                "ALTER TABLE days ADD COLUMN models_saved INTEGER NOT NULL DEFAULT 0",
            )?;
        }
        Ok(Self { conn })
    }

    pub fn record_snapshot(&self, at: OffsetDateTime, month_total: f64) -> Result<()> {
        self.conn.execute(
            "INSERT INTO snapshots (at_unix, month_total) VALUES (?1, ?2)",
            (at.unix_timestamp(), month_total),
        )?;
        Ok(())
    }

    /// Snapshots with `from <= at < to`, oldest first.
    pub fn snapshots_between(
        &self,
        from: OffsetDateTime,
        to: OffsetDateTime,
    ) -> Result<Vec<Snapshot>> {
        let mut stmt = self.conn.prepare(
            "SELECT at_unix, month_total FROM snapshots
             WHERE at_unix >= ?1 AND at_unix < ?2 ORDER BY at_unix",
        )?;
        let rows = stmt.query_map((from.unix_timestamp(), to.unix_timestamp()), |row| {
            let at: i64 = row.get(0)?;
            Ok(Snapshot {
                at: OffsetDateTime::from_unix_timestamp(at).expect("stored timestamp is valid"),
                month_total: row.get(1)?,
            })
        })?;
        rows.collect()
    }

    /// Insert or replace the credit total for one UTC day.
    pub fn save_day(&self, date: Date, credits: f64, is_final: bool) -> Result<()> {
        self.conn.execute(
            "INSERT INTO days (date, credits, is_final) VALUES (?1, ?2, ?3)
             ON CONFLICT(date) DO UPDATE SET credits = excluded.credits, is_final = excluded.is_final,
                                             models_saved = 0",
            (iso(date), credits, is_final),
        )?;
        Ok(())
    }

    /// Replace the per-model usage of a day. Call after [`Store::save_day`] for that day.
    pub fn save_day_models(&self, date: Date, models: &[ModelUsage]) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        let date = iso(date);
        tx.execute("DELETE FROM day_models WHERE date = ?1", [&date])?;
        for m in models {
            tx.execute(
                "INSERT INTO day_models (date, model, credits) VALUES (?1, ?2, ?3)",
                (&date, &m.model, m.credits),
            )?;
        }
        tx.execute("UPDATE days SET models_saved = 1 WHERE date = ?1", [&date])?;
        tx.commit()
    }

    /// Per-model credits for days with `from <= date < to`, largest first.
    pub fn models_between(&self, from: Date, to: Date) -> Result<Vec<ModelUsage>> {
        let mut stmt = self.conn.prepare(
            "SELECT model, SUM(credits) AS total FROM day_models
             WHERE date >= ?1 AND date < ?2 GROUP BY model ORDER BY total DESC, model",
        )?;
        let rows = stmt.query_map((iso(from), iso(to)), |row| {
            Ok(ModelUsage {
                model: row.get(0)?,
                credits: row.get(1)?,
            })
        })?;
        rows.collect()
    }

    /// Settled days of a month whose models are stored too: the ones that never need refetching.
    pub fn complete_days(&self, year: i32, month: time::Month) -> Result<Vec<DayTotal>> {
        Ok(self.days_where(year, month, "AND is_final = 1 AND models_saved = 1")?)
    }

    /// Stored day totals for a month, oldest first.
    pub fn days_in_month(&self, year: i32, month: time::Month) -> Result<Vec<DayTotal>> {
        self.days_where(year, month, "")
    }

    fn days_where(&self, year: i32, month: time::Month, extra: &str) -> Result<Vec<DayTotal>> {
        let prefix = format!("{year:04}-{:02}-%", u8::from(month));
        let mut stmt = self.conn.prepare(&format!(
            "SELECT date, credits, is_final FROM days WHERE date LIKE ?1 {extra} ORDER BY date"
        ))?;
        let rows = stmt.query_map([prefix], |row| {
            let text: String = row.get(0)?;
            Ok(DayTotal {
                date: parse_iso(&text),
                credits: row.get(1)?,
                is_final: row.get(2)?,
            })
        })?;
        rows.collect()
    }
}

fn iso(date: Date) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
}

fn parse_iso(text: &str) -> Date {
    let mut parts = text
        .split('-')
        .map(|p| p.parse::<u32>().expect("stored date is numeric"));
    let (y, m, d) = (
        parts.next().unwrap(),
        parts.next().unwrap(),
        parts.next().unwrap(),
    );
    Date::from_calendar_date(y as i32, time::Month::try_from(m as u8).unwrap(), d as u8)
        .expect("stored date is valid")
}
