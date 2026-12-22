//! Loading the benchmark data into SQLite (spec 00, How, "Loading the data").

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rusqlite::types::{Value as SqlValue, ValueRef};
use rusqlite::{Connection, OpenFlags};
use tempfile::TempDir;

use super::clock::PinnedClock;
use super::error::BenchError;
use crate::schema::{parse_ddl, Column, Schema};

/// Path of the DDL inside `bench/acme/`.
pub const DDL_PATH: &str = "DDL/ACME_small.ddl";
/// Directory of the CSV files inside `bench/acme/`.
pub const DATA_DIR: &str = "data";

/// The benchmark data, loaded once and kept in a temporary SQLite file that every query
/// opens read-only.
#[derive(Debug)]
pub struct Database {
    /// Holds the temporary directory of the database file; removed on drop.
    _dir: TempDir,
    path: PathBuf,
    schema: Schema,
    ddl: String,
    loaded: Vec<(String, usize)>,
    unloaded: Vec<String>,
    empty_as_text: Vec<String>,
    clock: PinnedClock,
}

impl Database {
    /// Loads `acme_dir`'s DDL and the CSV files that match its tables. Every query connection
    /// reads `clock` as SQLite's "now" (build decision B2).
    ///
    /// The DDL statements run with their original text, with foreign keys off. A CSV file is
    /// loaded when its stem equals a table name (ASCII case ignored); its headers map to the
    /// table's columns, an empty field loads as `NULL`, or as `''` (empty text) when the DDL
    /// declares its column `NOT NULL` (build decision B1), and any other field as text left to
    /// SQLite's column affinity. The other CSV files are listed in [`unloaded_csv_files`](Self::unloaded_csv_files).
    ///
    /// # Errors
    ///
    /// [`BenchError::Schema`] if the DDL does not parse, [`BenchError::Load`] if SQLite rejects
    /// a statement, a header names no column or a row count differs from the CSV's, and
    /// [`BenchError::Io`] for a file that cannot be read.
    pub fn load(acme_dir: &Path, clock: PinnedClock) -> Result<Self, BenchError> {
        let ddl_path = acme_dir.join(DDL_PATH);
        let ddl = std::fs::read_to_string(&ddl_path).map_err(|e| BenchError::io(&ddl_path, e))?;
        let schema = parse_ddl(&ddl)?;

        let conn = Connection::open_in_memory().map_err(load_error)?;
        // The DDL's foreign keys name tables it does not define; do not rely on the
        // compile-time default.
        conn.execute_batch("PRAGMA foreign_keys = OFF;")
            .map_err(load_error)?;
        for table in &schema.tables {
            conn.execute(&table.statement, []).map_err(|e| {
                BenchError::Load(format!(
                    "SQLite rejects the DDL statement for `{}` (line {}): {e}",
                    table.name, table.line
                ))
            })?;
        }

        let data_dir = acme_dir.join(DATA_DIR);
        let mut csv_files = Vec::new();
        for entry in std::fs::read_dir(&data_dir).map_err(|e| BenchError::io(&data_dir, e))? {
            let path = entry.map_err(|e| BenchError::io(&data_dir, e))?.path();
            if path.extension().and_then(|e| e.to_str()) == Some("csv") {
                csv_files.push(path);
            }
        }
        csv_files.sort();

        let mut loaded = Vec::new();
        let mut unloaded = Vec::new();
        let mut empty_as_text = Vec::new();
        for path in csv_files {
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_owned();
            match schema.table(&stem) {
                Some(table) => {
                    let rows = load_csv(
                        &conn,
                        &table.name,
                        &table.columns,
                        &path,
                        &mut empty_as_text,
                    )?;
                    loaded.push((table.name.clone(), rows));
                }
                None => unloaded.push(stem),
            }
        }

        let dir = tempfile::tempdir().map_err(|e| BenchError::io(std::env::temp_dir(), e))?;
        let path = dir.path().join("acme.sqlite");
        let quoted = path.to_string_lossy().replace('\'', "''");
        conn.execute_batch(&format!("VACUUM INTO '{quoted}';"))
            .map_err(load_error)?;
        Ok(Self {
            _dir: dir,
            path,
            schema,
            ddl,
            loaded,
            unloaded,
            empty_as_text,
            clock,
        })
    }

    /// The parsed DDL.
    pub fn schema(&self) -> &Schema {
        &self.schema
    }

    /// The DDL text, verbatim: the schema arm's context.
    pub fn ddl(&self) -> &str {
        &self.ddl
    }

    /// Each loaded table with its row count, in CSV file order.
    pub fn loaded_tables(&self) -> &[(String, usize)] {
        &self.loaded
    }

    /// Stems of the CSV files that match no DDL table and were not loaded, sorted.
    pub fn unloaded_csv_files(&self) -> &[String] {
        &self.unloaded
    }

    /// Every `Table.Column` where an empty CSV field was loaded as `''` because the DDL
    /// declares the column `NOT NULL` (build decision B1), in load order.
    pub fn empty_text_columns(&self) -> &[String] {
        &self.empty_as_text
    }

    /// Path of the database file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The date SQLite's "now" is pinned to in every query (B2).
    pub fn clock(&self) -> PinnedClock {
        self.clock
    }

    /// Opens a new read-only connection to the database (00.19), with SQLite's clock pinned
    /// to [`clock`](Self::clock) (B2).
    ///
    /// # Errors
    ///
    /// [`BenchError::Sqlite`] if the file cannot be opened.
    pub fn connect(&self) -> Result<QueryConnection, BenchError> {
        let vfs = self.clock.vfs_name()?;
        let conn = Connection::open_with_flags_and_vfs(
            &self.path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
            vfs.as_str(),
        )
        .map_err(|e| BenchError::Sqlite(e.to_string()))?;
        // As when loading: the DDL's foreign keys name tables it does not define, and the
        // bundled SQLite turns them on by default, which makes a DELETE fail to prepare
        // instead of being refused as a write.
        conn.execute_batch("PRAGMA foreign_keys = OFF;")
            .map_err(|e| BenchError::Sqlite(e.to_string()))?;
        Ok(QueryConnection { conn })
    }

    /// Runs `sql` on a fresh read-only connection that is closed afterwards, as every model
    /// query is run.
    ///
    /// # Errors
    ///
    /// [`NetFired`] if the query ran past the wall-clock safety net; never a score.
    pub fn query(&self, sql: &str, limits: &QueryLimits) -> Result<QueryOutcome, QueryError> {
        let mut conn = self.connect().map_err(QueryError::Bench)?;
        conn.run(sql, limits)
    }
}

/// How often the progress handler runs, in SQLite virtual-machine instructions.
pub const PROGRESS_STEP: u64 = 1_000;

/// Limits on one query (plan decision P1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueryLimits {
    /// SQLite virtual-machine instructions after which the query is aborted and scores
    /// `invalid`. Enforced to within [`PROGRESS_STEP`].
    pub instructions: u64,
    /// Wall-clock safety net: past it the run stops with an error and nothing is scored.
    pub wall_clock: Duration,
}

impl QueryLimits {
    /// The default instruction limit.
    pub const DEFAULT_INSTRUCTIONS: u64 = 100_000_000;
    /// The wall-clock safety net.
    pub const WALL_CLOCK_NET: Duration = Duration::from_secs(30);

    /// Limits with `instructions` and the 30 s wall-clock net.
    pub fn new(instructions: u64) -> Self {
        Self {
            instructions,
            wall_clock: Self::WALL_CLOCK_NET,
        }
    }
}

impl Default for QueryLimits {
    fn default() -> Self {
        Self::new(Self::DEFAULT_INSTRUCTIONS)
    }
}

/// One value of a result row.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// SQL `NULL`.
    Null,
    /// An integer.
    Integer(i64),
    /// A floating-point number.
    Real(f64),
    /// Text.
    Text(String),
    /// A blob.
    Blob(Vec<u8>),
}

/// The rows of a query result, all with `columns` values.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ResultSet {
    /// Number of columns.
    pub columns: usize,
    /// The rows, in the order SQLite returned them.
    pub rows: Vec<Vec<Value>>,
}

/// What running one query gave.
#[derive(Debug, Clone, PartialEq)]
pub enum QueryOutcome {
    /// The query ran.
    Rows {
        /// Its result.
        result: ResultSet,
        /// Instructions counted, a multiple of [`PROGRESS_STEP`].
        instructions: u64,
    },
    /// The query failed to prepare or execute (00.11 `invalid`).
    Failed(String),
    /// The statement is not read-only and was not run (00.19 `invalid`).
    NotReadOnly,
    /// The query passed the instruction limit (P1 `invalid`).
    OverLimit {
        /// Instructions counted when it was aborted.
        instructions: u64,
    },
}

/// Why a query produced no outcome at all.
#[derive(Debug)]
pub enum QueryError {
    /// The wall-clock safety net fired (P1): a machine problem, never scored.
    NetFired,
    /// The connection could not be opened.
    Bench(BenchError),
}

/// A read-only connection that runs queries under [`QueryLimits`].
#[derive(Debug)]
pub struct QueryConnection {
    conn: Connection,
}

impl QueryConnection {
    /// Runs one statement under `limits`.
    ///
    /// A statement that SQLite does not report as read-only is not stepped. A second statement
    /// in `sql` makes `prepare` fail. The progress handler counts instructions every
    /// [`PROGRESS_STEP`] and aborts past the instruction limit or the wall-clock net.
    ///
    /// # Errors
    ///
    /// [`QueryError::NetFired`] if the wall-clock net fired.
    pub fn run(&mut self, sql: &str, limits: &QueryLimits) -> Result<QueryOutcome, QueryError> {
        let counted = Arc::new(AtomicU64::new(0));
        let over_limit = Arc::new(AtomicBool::new(false));
        let net_fired = Arc::new(AtomicBool::new(false));
        let handler = {
            let counted = Arc::clone(&counted);
            let over_limit = Arc::clone(&over_limit);
            let net_fired = Arc::clone(&net_fired);
            let start = Instant::now();
            let limit = limits.instructions;
            let net = limits.wall_clock;
            move || {
                let total = counted.fetch_add(PROGRESS_STEP, Ordering::Relaxed) + PROGRESS_STEP;
                if start.elapsed() > net {
                    net_fired.store(true, Ordering::Relaxed);
                    return true;
                }
                if total > limit {
                    over_limit.store(true, Ordering::Relaxed);
                    return true;
                }
                false
            }
        };
        let step = i32::try_from(PROGRESS_STEP).unwrap_or(i32::MAX);
        self.conn
            .progress_handler(step, Some(handler))
            .map_err(|e| QueryError::Bench(BenchError::Sqlite(e.to_string())))?;
        let outcome = run_statement(&self.conn, sql);
        // Remove the handler; nothing to report if this fails.
        let _ = self.conn.progress_handler(step, None::<fn() -> bool>);
        if net_fired.load(Ordering::Relaxed) {
            return Err(QueryError::NetFired);
        }
        let instructions = counted.load(Ordering::Relaxed);
        if over_limit.load(Ordering::Relaxed) {
            return Ok(QueryOutcome::OverLimit { instructions });
        }
        Ok(match outcome {
            Ok(Some(result)) => QueryOutcome::Rows {
                result,
                instructions,
            },
            Ok(None) => QueryOutcome::NotReadOnly,
            Err(message) => QueryOutcome::Failed(message),
        })
    }
}

/// Prepares and steps `sql`; `Ok(None)` if it is not read-only.
fn run_statement(conn: &Connection, sql: &str) -> Result<Option<ResultSet>, String> {
    let mut statement = conn.prepare(sql).map_err(|e| e.to_string())?;
    if !statement.readonly() {
        return Ok(None);
    }
    let columns = statement.column_count();
    let mut rows = statement.query([]).map_err(|e| e.to_string())?;
    let mut result = ResultSet {
        columns,
        rows: Vec::new(),
    };
    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        let mut values = Vec::with_capacity(columns);
        for index in 0..columns {
            let value = row.get_ref(index).map_err(|e| e.to_string())?;
            values.push(match value {
                ValueRef::Null => Value::Null,
                ValueRef::Integer(i) => Value::Integer(i),
                ValueRef::Real(r) => Value::Real(r),
                ValueRef::Text(t) => Value::Text(String::from_utf8_lossy(t).into_owned()),
                ValueRef::Blob(b) => Value::Blob(b.to_vec()),
            });
        }
        result.rows.push(values);
    }
    Ok(Some(result))
}

/// Loads one CSV file into `table` and returns its row count. Appends to `empty_as_text`
/// each `Table.Column` where an empty field loaded as `''`.
fn load_csv(
    conn: &Connection,
    table: &str,
    columns: &[Column],
    path: &Path,
    empty_as_text: &mut Vec<String>,
) -> Result<usize, BenchError> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_path(path)
        .map_err(|e| BenchError::format(path, e.to_string()))?;
    let headers = reader
        .headers()
        .map_err(|e| BenchError::format(path, e.to_string()))?;
    let mut names = Vec::new();
    let mut targets: Vec<&Column> = Vec::new();
    for header in headers {
        let column = columns
            .iter()
            .find(|c| c.name.eq_ignore_ascii_case(header.trim()))
            .ok_or_else(|| {
                BenchError::Load(format!(
                    "`{}`: header `{header}` names no column of table `{table}`",
                    path.display()
                ))
            })?;
        names.push(format!("\"{}\"", column.name));
        targets.push(column);
    }
    let mut used_empty_text = vec![false; targets.len()];
    let placeholders = vec!["?"; names.len()].join(", ");
    let sql = format!(
        "INSERT INTO \"{table}\" ({}) VALUES ({placeholders})",
        names.join(", ")
    );
    let mut insert = conn.prepare(&sql).map_err(load_error)?;
    let mut rows = 0;
    for record in reader.records() {
        let record = record.map_err(|e| BenchError::format(path, e.to_string()))?;
        let mut values = Vec::with_capacity(targets.len());
        for (index, field) in record.iter().enumerate() {
            let not_null = targets.get(index).is_some_and(|c| c.not_null);
            values.push(match (field.is_empty(), not_null) {
                (false, _) => SqlValue::Text(field.to_owned()),
                (true, false) => SqlValue::Null,
                (true, true) => {
                    if let Some(used) = used_empty_text.get_mut(index) {
                        *used = true;
                    }
                    SqlValue::Text(String::new())
                }
            });
        }
        insert
            .execute(rusqlite::params_from_iter(values))
            .map_err(load_error)?;
        rows += 1;
    }
    let count: i64 = conn
        .query_row(&format!("SELECT COUNT(*) FROM \"{table}\""), [], |row| {
            row.get(0)
        })
        .map_err(load_error)?;
    for (column, used) in targets.iter().zip(&used_empty_text) {
        if *used {
            empty_as_text.push(format!("{table}.{}", column.name));
        }
    }
    if usize::try_from(count).ok() != Some(rows) {
        return Err(BenchError::Load(format!(
            "table `{table}` has {count} rows, its CSV has {rows}"
        )));
    }
    Ok(rows)
}

fn load_error(error: rusqlite::Error) -> BenchError {
    BenchError::Load(error.to_string())
}
