//! `state.db`: the task index and run log of Mandor.
//!
//! The full record of a run stays in `runs/<task_id>/` (spec, prompt, events, stderr,
//! result). This database only indexes it, so that `mandor result`, `mandor workers`,
//! the MCP server and later the dashboard can find tasks across processes, and so that
//! token use can be summed. It holds three tables: `tasks`, `runs` and `usage`.
//!
//! The database is a helper: callers keep working when it cannot be opened. Every call
//! here is synchronous and short; async callers run it on a blocking thread.

use std::path::Path;
use std::time::Duration;

use mandor_core::event::{CostSource, Usage};
use mandor_core::{AuthMode, CliId, ErrorKind, RunStatus, TaskKind, WorkerResult};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};

/// Schema version stored in `PRAGMA user_version`.
pub const SCHEMA_VERSION: i32 = 1;

/// How many characters of the goal are kept in the database.
pub const GOAL_PREVIEW_CHARS: usize = 200;

/// A running task whose owner is alive but which has passed its own time limit by this
/// much is treated as orphaned (the owner's pid may have been reused).
pub const ORPHAN_GRACE_SECS: i64 = 3600;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("state.db: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("state.db is read-only (made by a newer Mandor)")]
    ReadOnly,
}

pub type Result<T> = std::result::Result<T, StoreError>;

/// Where a task came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Run,
    Mcp,
    /// The desktop app's window.
    App,
}

impl Origin {
    pub fn as_str(self) -> &'static str {
        match self {
            Origin::Run => "run",
            Origin::Mcp => "mcp",
            Origin::App => "app",
        }
    }
}

/// Status of a task in `state.db`: the two live states plus the final result statuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskState {
    Queued,
    Running,
    Done(RunStatus),
}

impl TaskState {
    pub fn as_str(self) -> &'static str {
        match self {
            TaskState::Queued => "queued",
            TaskState::Running => "running",
            TaskState::Done(s) => status_str(s),
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "queued" => TaskState::Queued,
            "running" => TaskState::Running,
            "ok" => TaskState::Done(RunStatus::Ok),
            "failed" => TaskState::Done(RunStatus::Failed),
            "timeout" => TaskState::Done(RunStatus::Timeout),
            "cancelled" => TaskState::Done(RunStatus::Cancelled),
            "denied" => TaskState::Done(RunStatus::Denied),
            "unavailable" => TaskState::Done(RunStatus::Unavailable),
            _ => return None,
        })
    }

    pub fn is_active(self) -> bool {
        matches!(self, TaskState::Queued | TaskState::Running)
    }
}

fn status_str(s: RunStatus) -> &'static str {
    match s {
        RunStatus::Ok => "ok",
        RunStatus::Failed => "failed",
        RunStatus::Timeout => "timeout",
        RunStatus::Cancelled => "cancelled",
        RunStatus::Denied => "denied",
        RunStatus::Unavailable => "unavailable",
    }
}

/// A task as it is first written (status `queued`).
#[derive(Debug, Clone)]
pub struct NewTask<'a> {
    pub task_id: &'a str,
    pub origin: Origin,
    pub created_at: &'a str,
    pub created_unix: i64,
    pub kind: TaskKind,
    pub cli: CliId,
    pub model: Option<&'a str>,
    pub auth_mode: AuthMode,
    pub cwd: &'a str,
    pub goal: &'a str,
    pub run_dir: &'a str,
    pub owner_pid: u32,
    pub timeout_ms: u64,
}

/// How the worker process ended, for the `runs` table.
#[derive(Debug, Clone, Default)]
pub struct RunRecord {
    pub worker_pid: Option<u32>,
    pub started_at: Option<String>,
    /// exited, timeout_total, timeout_idle or cancelled; `None` when no process started.
    pub stop: Option<&'static str>,
    pub hard_killed: bool,
}

/// One row of `tasks`, as read back.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskRow {
    pub task_id: String,
    pub origin: String,
    pub created_at: String,
    pub kind: String,
    pub cli: String,
    pub model: Option<String>,
    pub auth_mode: String,
    pub cwd: String,
    pub goal_preview: String,
    pub state: TaskState,
    pub error_kind: Option<String>,
    pub error_message: Option<String>,
    pub summary: Option<String>,
    pub run_dir: String,
    pub owner_pid: Option<u32>,
    pub cancel_requested: bool,
    pub finished_at: Option<String>,
    pub duration_ms: Option<u64>,
}

/// What one run used on one model: one row of `usage`.
#[derive(Debug, Clone, PartialEq)]
pub struct UsageRow {
    pub task_id: String,
    pub run_id: i64,
    /// Local day the run ended on, `YYYY-MM-DD`.
    pub day: String,
    pub cli: String,
    pub model: Option<String>,
    pub auth_mode: String,
    pub usage: Usage,
}

/// Token totals of one CLI over some period. `None` means nothing was reported.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TokenTotals {
    pub cli: String,
    pub runs: u64,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub cost_usd: Option<f64>,
}

/// How the finished tasks of one kind went for one CLI, model and login.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryRow {
    pub cli: String,
    /// The model asked for, `None` for the CLI's default.
    pub model: Option<String>,
    pub auth_mode: String,
    pub passed: u64,
    pub failed: u64,
    /// Sum over the tasks whose cost is known, and how many those are.
    pub cost_usd: Option<f64>,
    pub cost_tasks: u64,
}

#[derive(Debug)]
pub struct Store {
    conn: Connection,
    read_only: bool,
}

const MIGRATION_1: &str = r"
CREATE TABLE tasks (
    task_id          TEXT PRIMARY KEY,
    origin           TEXT NOT NULL,
    created_at       TEXT NOT NULL,
    created_unix     INTEGER NOT NULL,
    updated_at       TEXT NOT NULL,
    kind             TEXT NOT NULL,
    cli              TEXT NOT NULL,
    model            TEXT,
    auth_mode        TEXT NOT NULL,
    cwd              TEXT NOT NULL,
    goal_preview     TEXT NOT NULL,
    status           TEXT NOT NULL,
    error_kind       TEXT,
    error_message    TEXT,
    summary          TEXT,
    summary_source   TEXT,
    warnings         TEXT NOT NULL DEFAULT '[]',
    run_dir          TEXT NOT NULL,
    owner_pid        INTEGER,
    timeout_ms       INTEGER NOT NULL,
    cancel_requested INTEGER NOT NULL DEFAULT 0,
    started_at       TEXT,
    finished_at      TEXT,
    duration_ms      INTEGER,
    session_id       TEXT
);
CREATE INDEX tasks_status ON tasks(status);
CREATE INDEX tasks_created ON tasks(created_at);

CREATE TABLE runs (
    run_id      INTEGER PRIMARY KEY AUTOINCREMENT,
    task_id     TEXT NOT NULL REFERENCES tasks(task_id) ON DELETE CASCADE,
    attempt     INTEGER NOT NULL,
    worker_pid  INTEGER,
    started_at  TEXT,
    finished_at TEXT,
    stop        TEXT,
    exit_code   INTEGER,
    signal      INTEGER,
    hard_killed INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX runs_task ON runs(task_id);

CREATE TABLE usage (
    id                 INTEGER PRIMARY KEY AUTOINCREMENT,
    task_id            TEXT NOT NULL REFERENCES tasks(task_id) ON DELETE CASCADE,
    run_id             INTEGER REFERENCES runs(run_id) ON DELETE CASCADE,
    recorded_at        TEXT NOT NULL,
    day                TEXT NOT NULL,
    cli                TEXT NOT NULL,
    model              TEXT,
    auth_mode          TEXT NOT NULL,
    input_tokens       INTEGER,
    output_tokens      INTEGER,
    cache_read_tokens  INTEGER,
    cache_write_tokens INTEGER,
    reasoning_tokens   INTEGER,
    cost_usd           REAL,
    cost_source        TEXT NOT NULL
);
CREATE INDEX usage_day_cli ON usage(day, cli);
";

impl Store {
    /// Opens (and creates or migrates) `state.db` at `path`.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let conn = Connection::open(path)?;
        Self::setup(conn, true)
    }

    /// An in-memory database, for tests.
    pub fn open_in_memory() -> Result<Self> {
        Self::setup(Connection::open_in_memory()?, false)
    }

    fn setup(conn: Connection, wal: bool) -> Result<Self> {
        conn.busy_timeout(Duration::from_secs(5))?;
        if wal {
            // Returns the new mode as a row, so it is read with query_row.
            let _: String = conn.query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))?;
        }
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA synchronous = NORMAL;")?;
        let mut store = Self {
            conn,
            read_only: false,
        };
        store.migrate()?;
        Ok(store)
    }

    fn migrate(&mut self) -> Result<()> {
        let version: i32 = self
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version > SCHEMA_VERSION {
            // A newer Mandor made this file. Reading still works for the columns we know.
            self.read_only = true;
            return Ok(());
        }
        if version < 1 {
            let tx = self.conn.transaction()?;
            tx.execute_batch(MIGRATION_1)?;
            tx.execute_batch("PRAGMA user_version = 1")?;
            tx.commit()?;
        }
        Ok(())
    }

    /// True when the file was made by a newer Mandor and is not written to.
    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    fn writable(&self) -> Result<()> {
        if self.read_only {
            Err(StoreError::ReadOnly)
        } else {
            Ok(())
        }
    }

    /// Opens a database file without migrating it, read-only. Used to check that a
    /// newer schema is refused for writes.
    pub fn open_read_only(path: &Path) -> Result<Self> {
        let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        conn.busy_timeout(Duration::from_secs(5))?;
        Ok(Self {
            conn,
            read_only: true,
        })
    }

    pub fn insert_task(&self, t: &NewTask<'_>) -> Result<()> {
        self.writable()?;
        let preview: String = t.goal.chars().take(GOAL_PREVIEW_CHARS).collect();
        self.conn.execute(
            "INSERT INTO tasks (task_id, origin, created_at, created_unix, updated_at, kind, cli, model,
                auth_mode, cwd, goal_preview, status, run_dir, owner_pid, timeout_ms)
             VALUES (?1, ?2, ?3, ?4, ?3, ?5, ?6, ?7, ?8, ?9, ?10, 'queued', ?11, ?12, ?13)",
            params![
                t.task_id,
                t.origin.as_str(),
                t.created_at,
                t.created_unix,
                t.kind.as_str(),
                t.cli.as_str(),
                t.model,
                t.auth_mode.as_str(),
                t.cwd,
                preview,
                t.run_dir,
                t.owner_pid,
                i64::try_from(t.timeout_ms).unwrap_or(i64::MAX),
            ],
        )?;
        Ok(())
    }

    /// Marks a queued task as running.
    pub fn set_running(&self, task_id: &str, now: &str) -> Result<()> {
        self.writable()?;
        self.conn.execute(
            "UPDATE tasks SET status = 'running', started_at = ?2, updated_at = ?2
             WHERE task_id = ?1 AND status = 'queued'",
            params![task_id, now],
        )?;
        Ok(())
    }

    /// Writes the final result: the task row, one `runs` row and one `usage` row per model
    /// (or one for the run when the CLI reports no per-model usage).
    pub fn finish(&mut self, r: &WorkerResult, run: &RunRecord) -> Result<()> {
        self.writable()?;
        let tx = self.conn.transaction()?;
        let warnings = serde_json::to_string(&r.warnings).unwrap_or_else(|_| "[]".into());
        let summary_source = serde_json::to_value(r.summary_source)
            .ok()
            .and_then(|v| v.as_str().map(str::to_string));
        // `tasks.model` stays as requested; the model the CLI reported goes to `usage` only.
        tx.execute(
            "UPDATE tasks SET status = ?2, error_kind = ?3, error_message = ?4, summary = ?5,
                summary_source = ?6, warnings = ?7, finished_at = ?8, updated_at = ?8,
                duration_ms = ?9, session_id = ?10,
                started_at = COALESCE(started_at, ?11)
             WHERE task_id = ?1",
            params![
                r.task_id,
                status_str(r.status),
                r.error.as_ref().map(|e| e.kind.as_str()),
                r.error.as_ref().map(|e| e.message.as_str()),
                r.summary,
                summary_source,
                warnings,
                r.finished_at,
                i64::try_from(r.duration_ms).unwrap_or(i64::MAX),
                r.session_id,
                r.started_at,
            ],
        )?;

        if run.stop.is_some() {
            tx.execute(
                "INSERT INTO runs (task_id, attempt, worker_pid, started_at, finished_at, stop,
                    exit_code, signal, hard_killed)
                 VALUES (?1, 1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    r.task_id,
                    run.worker_pid,
                    run.started_at.as_deref().unwrap_or(&r.started_at),
                    r.finished_at,
                    run.stop,
                    r.exit.and_then(|e| e.code),
                    r.exit.and_then(|e| e.signal),
                    run.hard_killed,
                ],
            )?;
            let run_id = tx.last_insert_rowid();

            let mut rows: Vec<(Option<&str>, &Usage)> = r
                .usage_by_model
                .iter()
                .map(|m| (Some(m.model.as_str()), &m.usage))
                .collect();
            if rows.is_empty() {
                rows.push((r.model.as_deref(), &r.usage));
            }
            for (model, u) in rows {
                let cost_source = serde_json::to_value(u.cost_source)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_string))
                    .unwrap_or_else(|| "unknown".into());
                tx.execute(
                    "INSERT INTO usage (task_id, run_id, recorded_at, day, cli, model, auth_mode,
                        input_tokens, output_tokens, cache_read_tokens, cache_write_tokens,
                        reasoning_tokens, cost_usd, cost_source)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                    params![
                        r.task_id,
                        run_id,
                        r.finished_at,
                        day_of(&r.finished_at),
                        r.cli.as_str(),
                        model,
                        r.auth_mode.as_str(),
                        to_i64(u.input_tokens),
                        to_i64(u.output_tokens),
                        to_i64(u.cache_read_tokens),
                        to_i64(u.cache_write_tokens),
                        to_i64(u.reasoning_tokens),
                        u.cost_usd,
                        cost_source,
                    ],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn get_task(&self, task_id: &str) -> Result<Option<TaskRow>> {
        Ok(self
            .conn
            .query_row(
                "SELECT task_id, origin, created_at, kind, cli, model, auth_mode, cwd, goal_preview,
                    status, error_kind, error_message, summary, run_dir, owner_pid,
                    cancel_requested, finished_at, duration_ms
                 FROM tasks WHERE task_id = ?1",
                params![task_id],
                |row| {
                    let status: String = row.get(9)?;
                    Ok(TaskRow {
                        task_id: row.get(0)?,
                        origin: row.get(1)?,
                        created_at: row.get(2)?,
                        kind: row.get(3)?,
                        cli: row.get(4)?,
                        model: row.get(5)?,
                        auth_mode: row.get(6)?,
                        cwd: row.get(7)?,
                        goal_preview: row.get(8)?,
                        state: TaskState::parse(&status)
                            .unwrap_or(TaskState::Done(RunStatus::Failed)),
                        error_kind: row.get(10)?,
                        error_message: row.get(11)?,
                        summary: row.get(12)?,
                        run_dir: row.get(13)?,
                        owner_pid: row.get::<_, Option<i64>>(14)?.and_then(|p| u32::try_from(p).ok()),
                        cancel_requested: row.get::<_, i64>(15)? != 0,
                        finished_at: row.get(16)?,
                        duration_ms: row
                            .get::<_, Option<i64>>(17)?
                            .and_then(|d| u64::try_from(d).ok()),
                    })
                },
            )
            .optional()?)
    }

    /// Asks the owner of an active task to cancel it. Returns false when the task does
    /// not exist or has already ended.
    pub fn request_cancel(&self, task_id: &str, now: &str) -> Result<bool> {
        self.writable()?;
        let n = self.conn.execute(
            "UPDATE tasks SET cancel_requested = 1, updated_at = ?2
             WHERE task_id = ?1 AND status IN ('queued', 'running')",
            params![task_id, now],
        )?;
        Ok(n > 0)
    }

    pub fn cancel_requested(&self, task_id: &str) -> Result<bool> {
        Ok(self
            .conn
            .query_row(
                "SELECT cancel_requested FROM tasks WHERE task_id = ?1",
                params![task_id],
                |r| r.get::<_, i64>(0),
            )
            .optional()?
            .is_some_and(|v| v != 0))
    }

    /// Marks active tasks whose owner is gone as failed with `orphaned`. `owner_alive`
    /// answers whether a pid is still running. Returns the task ids that were marked.
    pub fn sweep_orphans(
        &self,
        now: &str,
        now_unix: i64,
        owner_alive: impl Fn(u32) -> bool,
    ) -> Result<Vec<String>> {
        if self.read_only {
            return Ok(vec![]);
        }
        let mut stmt = self.conn.prepare(
            "SELECT task_id, owner_pid, created_unix, timeout_ms FROM tasks
             WHERE status IN ('queued', 'running')",
        )?;
        let rows: Vec<(String, Option<i64>, i64, i64)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<std::result::Result<_, _>>()?;
        drop(stmt);
        let mut marked = Vec::new();
        for (task_id, pid, created, timeout_ms) in rows {
            let dead = pid
                .and_then(|p| u32::try_from(p).ok())
                .is_none_or(|p| !owner_alive(p));
            let overdue = now_unix > created + timeout_ms / 1000 + ORPHAN_GRACE_SECS;
            if dead || overdue {
                let why = if dead {
                    "the process that owned this task stopped before the task ended"
                } else {
                    "the task ran far past its time limit; its owner is gone or stuck"
                };
                let n = self.conn.execute(
                    "UPDATE tasks SET status = 'failed', error_kind = 'orphaned', error_message = ?2,
                        finished_at = ?3, updated_at = ?3
                     WHERE task_id = ?1 AND status IN ('queued', 'running')",
                    params![task_id, why, now],
                )?;
                if n > 0 {
                    marked.push(task_id);
                }
            }
        }
        Ok(marked)
    }

    /// Usage rows of runs that ended on or after a local day (all of them when `None`),
    /// oldest first.
    pub fn usage_rows(&self, since_day: Option<&str>) -> Result<Vec<UsageRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT task_id, COALESCE(run_id, -id),
                COALESCE(date(recorded_at, 'localtime'), day), cli, model, auth_mode, input_tokens, output_tokens, cache_read_tokens, cache_write_tokens,
                reasoning_tokens, cost_usd, cost_source
             FROM usage
             WHERE ?1 IS NULL OR (day >= date(?1, '-1 day')
                AND date(recorded_at, 'localtime') >= ?1)
             ORDER BY id",
        )?;
        let rows = stmt
            .query_map(params![since_day], |r| {
                let cost_source = match r.get::<_, String>(12)?.as_str() {
                    "reported" => CostSource::Reported,
                    "catalog" => CostSource::Catalog,
                    _ => CostSource::Unknown,
                };
                Ok(UsageRow {
                    task_id: r.get(0)?,
                    run_id: r.get(1)?,
                    day: r.get(2)?,
                    cli: r.get(3)?,
                    model: r.get(4)?,
                    auth_mode: r.get(5)?,
                    usage: Usage {
                        input_tokens: opt_u64(r.get(6)?),
                        output_tokens: opt_u64(r.get(7)?),
                        cache_read_tokens: opt_u64(r.get(8)?),
                        cache_write_tokens: opt_u64(r.get(9)?),
                        reasoning_tokens: opt_u64(r.get(10)?),
                        cost_usd: r.get(11)?,
                        cost_source,
                    },
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(rows)
    }

    /// The local day (`YYYY-MM-DD`) of a time in seconds since the Unix epoch.
    pub fn local_day(&self, unix_secs: i64) -> Result<String> {
        Ok(self.conn.query_row(
            "SELECT date(?1, 'unixepoch', 'localtime')",
            params![unix_secs],
            |r| r.get(0),
        )?)
    }

    /// Token totals per CLI for one local day (`YYYY-MM-DD`). A run counts once, even
    /// when it has one usage row per model.
    pub fn tokens_for_day(&self, day: &str) -> Result<Vec<TokenTotals>> {
        let mut stmt = self.conn.prepare(
            "SELECT cli, COUNT(DISTINCT run_id), SUM(input_tokens), SUM(output_tokens),
                SUM(cost_usd)
             FROM usage
             WHERE date(recorded_at, 'localtime') = ?1
                AND day BETWEEN date(?1, '-1 day') AND date(?1, '+1 day')
             GROUP BY cli ORDER BY cli",
        )?;
        let rows = stmt
            .query_map(params![day], |r| {
                Ok(TokenTotals {
                    cli: r.get(0)?,
                    runs: r.get::<_, i64>(1).map(|n| u64::try_from(n).unwrap_or(0))?,
                    input_tokens: r
                        .get::<_, Option<i64>>(2)?
                        .and_then(|n| u64::try_from(n).ok()),
                    output_tokens: r
                        .get::<_, Option<i64>>(3)?
                        .and_then(|n| u64::try_from(n).ok()),
                    cost_usd: r.get(4)?,
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(rows)
    }

    /// Number of active (queued or running) tasks per CLI.
    pub fn active_counts(&self) -> Result<Vec<(String, u64)>> {
        let mut stmt = self.conn.prepare(
            "SELECT cli, COUNT(*) FROM tasks WHERE status IN ('queued', 'running') GROUP BY cli",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    u64::try_from(r.get::<_, i64>(1)?).unwrap_or(0),
                ))
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(rows)
    }

    /// The finished tasks of one kind that were created at or after `since_unix`, per CLI,
    /// model and login. `ok` counts as passed; `failed` and `timeout` count as failed when
    /// the error says something about the worker. Other tasks are left out.
    pub fn worker_history(&self, kind: TaskKind, since_unix: i64) -> Result<Vec<HistoryRow>> {
        let against: Vec<String> = ErrorKind::ALL
            .iter()
            .copied()
            .filter(|k| k.counts_against_worker())
            .map(|k| format!("'{}'", k.as_str()))
            .collect();
        let sql = format!(
            "SELECT t.cli, t.model, t.auth_mode,
                SUM(CASE WHEN t.status = 'ok' THEN 1 ELSE 0 END),
                SUM(CASE WHEN t.status = 'ok' THEN 0 ELSE 1 END),
                SUM(c.cost_usd), COUNT(c.cost_usd)
             FROM tasks t
             LEFT JOIN (
                SELECT task_id,
                    CASE WHEN COUNT(*) = COUNT(cost_usd) THEN SUM(cost_usd) END AS cost_usd
                FROM usage GROUP BY task_id
             ) c ON c.task_id = t.task_id
             WHERE t.kind = ?1 AND t.created_unix >= ?2
                AND (t.status = 'ok'
                    OR (t.status IN ('failed', 'timeout') AND t.error_kind IN ({})))
             GROUP BY t.cli, t.model, t.auth_mode",
            against.join(", ")
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt
            .query_map(params![kind.as_str(), since_unix], |r| {
                Ok(HistoryRow {
                    cli: r.get(0)?,
                    model: r.get(1)?,
                    auth_mode: r.get(2)?,
                    passed: u64::try_from(r.get::<_, i64>(3)?).unwrap_or(0),
                    failed: u64::try_from(r.get::<_, i64>(4)?).unwrap_or(0),
                    cost_usd: r.get(5)?,
                    cost_tasks: u64::try_from(r.get::<_, i64>(6)?).unwrap_or(0),
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(rows)
    }
}

fn to_i64(v: Option<u64>) -> Option<i64> {
    v.and_then(|n| i64::try_from(n).ok())
}

fn opt_u64(v: Option<i64>) -> Option<u64> {
    v.and_then(|n| u64::try_from(n).ok())
}

/// `2026-12-21T16:41:15Z` -> `2026-12-21`.
fn day_of(rfc3339: &str) -> &str {
    rfc3339.get(..10).unwrap_or(rfc3339)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mandor_core::event::CostSource;
    use mandor_core::result::RESULT_SCHEMA;
    use mandor_core::{ErrorInfo, ErrorKind, ExitInfo, SummarySource, Usage};

    fn new_task(id: &str, pid: u32) -> NewTask<'_> {
        NewTask {
            task_id: id,
            origin: Origin::Mcp,
            created_at: "2026-12-21T10:00:00Z",
            created_unix: 1_000_000,
            kind: TaskKind::Review,
            cli: CliId::Codex,
            model: None,
            auth_mode: AuthMode::ApiKey,
            cwd: "/repo",
            goal: "Review the auth module",
            run_dir: "/data/runs/x",
            owner_pid: pid,
            timeout_ms: 900_000,
        }
    }

    fn result(id: &str) -> WorkerResult {
        WorkerResult {
            schema: RESULT_SCHEMA.into(),
            task_id: id.into(),
            cli: CliId::Codex,
            model: Some("gpt-x".into()),
            auth_mode: AuthMode::ApiKey,
            status: RunStatus::Ok,
            error: None,
            summary: "Looks fine".into(),
            summary_source: SummarySource::Block,
            final_text: None,
            session_id: Some("thr_1".into()),
            files_changed: vec![],
            warnings: vec!["w".into()],
            usage: Usage {
                input_tokens: Some(100),
                output_tokens: Some(20),
                cache_read_tokens: None,
                cache_write_tokens: None,
                reasoning_tokens: Some(5),
                cost_usd: None,
                cost_source: CostSource::Unknown,
            },
            exit: Some(ExitInfo {
                code: Some(0),
                signal: None,
            }),
            started_at: "2026-12-21T10:00:01Z".into(),
            finished_at: "2026-12-21T10:01:00Z".into(),
            duration_ms: 59_000,
            usage_by_model: vec![],
            write: None,
            route: None,
        }
    }

    #[test]
    fn task_life_cycle() {
        let mut s = Store::open_in_memory().expect("open");
        s.insert_task(&new_task("T1", 42)).expect("insert");
        let row = s.get_task("T1").expect("get").expect("row");
        assert_eq!(row.state, TaskState::Queued);
        assert_eq!(row.goal_preview, "Review the auth module");

        s.set_running("T1", "2026-12-21T10:00:01Z")
            .expect("running");
        assert_eq!(
            s.get_task("T1").expect("get").expect("row").state,
            TaskState::Running
        );

        s.finish(
            &result("T1"),
            &RunRecord {
                worker_pid: Some(7),
                started_at: None,
                stop: Some("exited"),
                hard_killed: false,
            },
        )
        .expect("finish");
        let row = s.get_task("T1").expect("get").expect("row");
        assert_eq!(row.state, TaskState::Done(RunStatus::Ok));
        assert_eq!(row.summary.as_deref(), Some("Looks fine"));
        // The task was asked without a model, so it stays NULL; the reported "gpt-x" is in usage.
        assert_eq!(row.model, None);
        assert_eq!(row.duration_ms, Some(59_000));

        let totals = s.tokens_for_day("2026-12-21").expect("totals");
        assert_eq!(totals.len(), 1);
        assert_eq!(totals[0].cli, "codex");
        assert_eq!(totals[0].input_tokens, Some(100));
        assert_eq!(totals[0].output_tokens, Some(20));
        assert_eq!(totals[0].cost_usd, None);
    }

    #[test]
    fn denied_task_has_no_run_row() {
        let mut s = Store::open_in_memory().expect("open");
        s.insert_task(&new_task("T2", 42)).expect("insert");
        let mut r = result("T2");
        r.status = RunStatus::Denied;
        r.error = Some(ErrorInfo {
            kind: ErrorKind::TosDenied,
            message: "no".into(),
        });
        s.finish(&r, &RunRecord::default()).expect("finish");
        let row = s.get_task("T2").expect("get").expect("row");
        assert_eq!(row.state, TaskState::Done(RunStatus::Denied));
        assert_eq!(row.error_kind.as_deref(), Some("tos_denied"));
        assert!(s.tokens_for_day("2026-12-21").expect("totals").is_empty());
    }

    #[test]
    fn long_goals_are_cut() {
        let s = Store::open_in_memory().expect("open");
        let goal = "é".repeat(500);
        let mut t = new_task("T3", 1);
        t.goal = &goal;
        s.insert_task(&t).expect("insert");
        let row = s.get_task("T3").expect("get").expect("row");
        assert_eq!(row.goal_preview.chars().count(), GOAL_PREVIEW_CHARS);
    }

    #[test]
    fn cancel_requests_only_reach_active_tasks() {
        let mut s = Store::open_in_memory().expect("open");
        s.insert_task(&new_task("T4", 1)).expect("insert");
        assert!(!s.cancel_requested("T4").expect("flag"));
        assert!(s.request_cancel("T4", "now").expect("cancel"));
        assert!(s.cancel_requested("T4").expect("flag"));
        s.finish(&result("T4"), &RunRecord::default())
            .expect("finish");
        assert!(!s.request_cancel("T4", "now").expect("cancel"));
        assert!(!s.request_cancel("missing", "now").expect("cancel"));
        assert!(!s.cancel_requested("missing").expect("flag"));
    }

    #[test]
    fn orphans_are_marked() {
        let s = Store::open_in_memory().expect("open");
        s.insert_task(&new_task("dead", 100)).expect("insert");
        s.insert_task(&new_task("alive", 200)).expect("insert");
        s.insert_task(&new_task("overdue", 200)).expect("insert");
        // Make "overdue" old enough to pass its limit plus the grace hour.
        s.conn
            .execute(
                "UPDATE tasks SET created_unix = 0 WHERE task_id = 'overdue'",
                [],
            )
            .expect("update");
        let marked = s
            .sweep_orphans("later", 1_000_100, |pid| pid == 200)
            .expect("sweep");
        assert_eq!(marked, vec!["dead".to_string(), "overdue".to_string()]);
        let row = s.get_task("dead").expect("get").expect("row");
        assert_eq!(row.state, TaskState::Done(RunStatus::Failed));
        assert_eq!(row.error_kind.as_deref(), Some("orphaned"));
        assert_eq!(
            s.get_task("alive").expect("get").expect("row").state,
            TaskState::Queued
        );
    }

    #[test]
    fn file_database_survives_reopen() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("state.db");
        {
            let s = Store::open(&path).expect("open");
            s.insert_task(&new_task("T5", 1)).expect("insert");
        }
        let s = Store::open(&path).expect("reopen");
        assert!(s.get_task("T5").expect("get").is_some());
        assert!(!s.is_read_only());
    }

    #[test]
    fn each_model_gets_a_row_and_the_run_counts_once() {
        let mut s = Store::open_in_memory().expect("open");
        s.insert_task(&new_task("T6", 42)).expect("insert");
        let mut r = result("T6");
        r.finished_at = "2026-12-21T12:00:00Z".into();
        r.usage_by_model = vec![
            mandor_core::ModelUsage {
                model: "claude-sonnet-4-5".into(),
                usage: Usage {
                    input_tokens: Some(1200),
                    output_tokens: Some(210),
                    cache_read_tokens: Some(9000),
                    cache_write_tokens: Some(300),
                    reasoning_tokens: None,
                    cost_usd: Some(0.0123),
                    cost_source: CostSource::Reported,
                },
            },
            mandor_core::ModelUsage {
                model: "claude-haiku-4-5".into(),
                usage: Usage {
                    input_tokens: Some(2500),
                    output_tokens: Some(100),
                    cache_read_tokens: Some(0),
                    cache_write_tokens: Some(0),
                    reasoning_tokens: None,
                    cost_usd: Some(0.0030),
                    cost_source: CostSource::Reported,
                },
            },
        ];
        s.finish(
            &r,
            &RunRecord {
                stop: Some("exited"),
                ..RunRecord::default()
            },
        )
        .expect("finish");

        let rows = s.usage_rows(None).expect("rows");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].run_id, rows[1].run_id);
        assert_eq!(rows[0].model.as_deref(), Some("claude-sonnet-4-5"));
        assert_eq!(rows[1].model.as_deref(), Some("claude-haiku-4-5"));
        assert_eq!(rows[0].day, "2026-12-21");
        assert_eq!(rows[0].usage.cost_source, CostSource::Reported);

        let totals = s.tokens_for_day("2026-12-21").expect("totals");
        assert_eq!(totals.len(), 1);
        assert_eq!(totals[0].runs, 1);
        assert_eq!(totals[0].input_tokens, Some(3700));
        assert_eq!(totals[0].output_tokens, Some(310));
    }

    #[test]
    fn usage_rows_leave_out_earlier_days() {
        let mut s = Store::open_in_memory().expect("open");
        for (id, finished) in [
            ("T7", "2026-12-19T12:00:00Z"),
            ("T8", "2026-12-21T12:00:00Z"),
        ] {
            s.insert_task(&new_task(id, 42)).expect("insert");
            let mut r = result(id);
            r.finished_at = finished.into();
            s.finish(
                &r,
                &RunRecord {
                    stop: Some("exited"),
                    ..RunRecord::default()
                },
            )
            .expect("finish");
        }
        let since = s.usage_rows(Some("2026-12-21")).expect("rows");
        assert_eq!(since.len(), 1);
        assert_eq!(since[0].task_id, "T8");
        assert_eq!(s.usage_rows(None).expect("rows").len(), 2);
    }

    #[test]
    fn local_day_of_a_unix_time() {
        let s = Store::open_in_memory().expect("open");
        assert_eq!(s.local_day(1_797_854_400).expect("day"), "2026-12-21");
    }

    #[test]
    fn newer_schema_is_not_written() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("state.db");
        {
            let s = Store::open(&path).expect("open");
            s.conn
                .execute_batch("PRAGMA user_version = 99")
                .expect("bump");
        }
        let s = Store::open(&path).expect("reopen");
        assert!(s.is_read_only());
        assert!(matches!(
            s.insert_task(&new_task("T6", 1)),
            Err(StoreError::ReadOnly)
        ));
        let ro = Store::open_read_only(&path).expect("read only");
        assert!(ro.is_read_only());
    }

    #[test]
    fn active_counts_per_cli() {
        let s = Store::open_in_memory().expect("open");
        s.insert_task(&new_task("a", 1)).expect("insert");
        s.insert_task(&new_task("b", 1)).expect("insert");
        assert_eq!(
            s.active_counts().expect("counts"),
            vec![("codex".to_string(), 2)]
        );
    }

    fn store_task(s: &Store, id: &str, kind: TaskKind, created_unix: i64, model: Option<&str>) {
        s.insert_task(&NewTask {
            task_id: id,
            origin: Origin::Mcp,
            created_at: "2026-12-21T10:00:00Z",
            created_unix,
            kind,
            cli: CliId::Codex,
            model,
            auth_mode: AuthMode::ApiKey,
            cwd: "/repo",
            goal: "Review the auth module",
            run_dir: "/data/runs/x",
            owner_pid: 42,
            timeout_ms: 900_000,
        })
        .expect("insert");
    }

    fn finish_task(
        s: &mut Store,
        id: &str,
        status: RunStatus,
        error: Option<ErrorKind>,
        usage_by_model: Vec<mandor_core::ModelUsage>,
    ) {
        let mut r = result(id);
        r.status = status;
        r.error = error.map(|kind| ErrorInfo {
            kind,
            message: "failed".into(),
        });
        r.usage_by_model = usage_by_model;
        s.finish(
            &r,
            &RunRecord {
                stop: Some("exited"),
                ..RunRecord::default()
            },
        )
        .expect("finish");
    }

    fn model_usage(model: &str, cost_usd: Option<f64>) -> mandor_core::ModelUsage {
        mandor_core::ModelUsage {
            model: model.into(),
            usage: Usage {
                input_tokens: Some(10),
                output_tokens: Some(5),
                cache_read_tokens: None,
                cache_write_tokens: None,
                reasoning_tokens: None,
                cost_usd,
                cost_source: if cost_usd.is_some() {
                    CostSource::Reported
                } else {
                    CostSource::Unknown
                },
            },
        }
    }

    #[test]
    fn worker_history_counts_only_finished_tasks_of_one_kind() {
        let mut s = Store::open_in_memory().expect("open");
        let now = 1_000_500;
        store_task(&s, "ok1", TaskKind::Review, now, None);
        finish_task(&mut s, "ok1", RunStatus::Ok, None, vec![]);
        store_task(&s, "ok2", TaskKind::Review, now, None);
        finish_task(&mut s, "ok2", RunStatus::Ok, None, vec![]);
        store_task(&s, "f1", TaskKind::Review, now, None);
        finish_task(
            &mut s,
            "f1",
            RunStatus::Failed,
            Some(ErrorKind::WorkerError),
            vec![],
        );
        store_task(&s, "t1", TaskKind::Review, now, None);
        finish_task(
            &mut s,
            "t1",
            RunStatus::Timeout,
            Some(ErrorKind::TimeoutTotal),
            vec![],
        );
        // Left out: failed for another reason, cancelled, orphaned, still active.
        store_task(&s, "f2", TaskKind::Review, now, None);
        finish_task(
            &mut s,
            "f2",
            RunStatus::Failed,
            Some(ErrorKind::SetupFailed),
            vec![],
        );
        store_task(&s, "c1", TaskKind::Review, now, None);
        finish_task(&mut s, "c1", RunStatus::Cancelled, None, vec![]);
        store_task(&s, "o1", TaskKind::Review, now, None);
        finish_task(
            &mut s,
            "o1",
            RunStatus::Failed,
            Some(ErrorKind::Orphaned),
            vec![],
        );
        store_task(&s, "r1", TaskKind::Review, now, None);
        s.set_running("r1", "2026-12-21T10:00:01Z")
            .expect("running");
        store_task(&s, "q1", TaskKind::Review, now, None);
        // Left out: another kind, and a task before the window.
        store_task(&s, "x1", TaskKind::Explore, now, None);
        finish_task(&mut s, "x1", RunStatus::Ok, None, vec![]);
        store_task(&s, "old", TaskKind::Review, 999_000, None);
        finish_task(&mut s, "old", RunStatus::Ok, None, vec![]);

        let rows = s
            .worker_history(TaskKind::Review, 1_000_000)
            .expect("history");
        assert_eq!(
            rows,
            vec![HistoryRow {
                cli: "codex".into(),
                model: None,
                auth_mode: AuthMode::ApiKey.as_str().into(),
                passed: 2,
                failed: 2,
                cost_usd: None,
                cost_tasks: 0,
            }]
        );
    }

    #[test]
    fn worker_history_sums_known_costs_and_keeps_requested_models_apart() {
        let mut s = Store::open_in_memory().expect("open");
        let now = 1_000_500;
        // Two usage rows with known costs: 0.01 + 0.02.
        store_task(&s, "a1", TaskKind::Review, now, Some("gpt-x"));
        finish_task(
            &mut s,
            "a1",
            RunStatus::Ok,
            None,
            vec![
                model_usage("m-a", Some(0.01)),
                model_usage("m-b", Some(0.02)),
            ],
        );
        // One usage row without a cost: the task has no known cost.
        store_task(&s, "a2", TaskKind::Review, now, Some("gpt-x"));
        finish_task(
            &mut s,
            "a2",
            RunStatus::Ok,
            None,
            vec![model_usage("m-a", Some(0.01)), model_usage("m-b", None)],
        );
        // Same reported model, but the default model was asked for.
        store_task(&s, "b1", TaskKind::Review, now, None);
        finish_task(
            &mut s,
            "b1",
            RunStatus::Ok,
            None,
            vec![model_usage("gpt-x", Some(0.5))],
        );

        let rows = s
            .worker_history(TaskKind::Review, 1_000_000)
            .expect("history");
        assert_eq!(rows.len(), 2);
        let requested = rows
            .iter()
            .find(|r| r.model.as_deref() == Some("gpt-x"))
            .expect("requested model row");
        assert_eq!(requested.passed, 2);
        assert_eq!(requested.cost_tasks, 1);
        assert!((requested.cost_usd.expect("known cost") - 0.03).abs() < 1e-9);
        let default = rows
            .iter()
            .find(|r| r.model.is_none())
            .expect("default model row");
        assert_eq!(default.passed, 1);
        assert_eq!(default.cost_tasks, 1);
        assert!((default.cost_usd.expect("known cost") - 0.5).abs() < 1e-9);
    }
}
