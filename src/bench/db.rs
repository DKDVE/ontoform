//! Loading the benchmark data into SQLite (spec 00, How, "Loading the data").

use std::path::{Path, PathBuf};

use rusqlite::types::Value as SqlValue;
use rusqlite::Connection;
use tempfile::TempDir;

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
}

impl Database {
    /// Loads `acme_dir`'s DDL and the CSV files that match its tables.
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
    pub fn load(acme_dir: &Path) -> Result<Self, BenchError> {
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
