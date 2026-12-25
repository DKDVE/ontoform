//! `--sample-values` (02.17, 02.20, P5): the distinct non-empty values of the text columns
//! that have few of them, read from the CSV files named after the DDL's tables.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::error::ExtractError;
use crate::schema::{Schema, Table};

/// One sampled column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampledColumn {
    /// The table, spelled as in the DDL.
    pub table: String,
    /// The column, spelled as in the DDL.
    pub column: String,
    /// The distinct non-empty values, written as the CSV writes them, in bytewise order.
    pub values: Vec<String>,
}

/// What sampling read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sampling {
    /// The threshold used.
    pub threshold: usize,
    /// The sampled columns, in DDL order: tables in file order, then columns in declaration
    /// order.
    pub columns: Vec<SampledColumn>,
    /// Every file opened, in DDL order of their tables.
    pub opened: Vec<PathBuf>,
    /// The DDL tables with no CSV in the directory, in DDL order.
    pub missing_tables: Vec<String>,
}

impl Sampling {
    /// The sampled column `table.column`, ASCII case ignored.
    pub fn column(&self, table: &str, column: &str) -> Option<&SampledColumn> {
        self.columns
            .iter()
            .find(|c| c.table.eq_ignore_ascii_case(table) && c.column.eq_ignore_ascii_case(column))
    }
}

/// Whether a field counts as empty: empty after trimming Unicode whitespace (P5).
fn is_empty_field(field: &str) -> bool {
    field.trim().is_empty()
}

/// Samples the CSV files of `dir` (02.20).
///
/// Only files with the exact extension `csv` whose stem equals a DDL table name, ASCII case
/// ignored, are opened. A text column is sampled when it is not, on its own, the table's whole
/// primary key, and its distinct non-empty values are at least one, fewer than `threshold` and
/// fewer than its non-empty fields.
///
/// # Errors
///
/// [`ExtractError::Input`] if the directory cannot be listed, two files match one table, or a
/// file cannot be read, does not parse, or has a header that names no column of its table.
pub fn sample(dir: &Path, schema: &Schema, threshold: usize) -> Result<Sampling, ExtractError> {
    let entries = std::fs::read_dir(dir).map_err(|e| ExtractError::input(dir, e.to_string()))?;
    let mut files: Vec<Option<PathBuf>> = vec![None; schema.tables.len()];
    for entry in entries {
        let path = entry
            .map_err(|e| ExtractError::input(dir, e.to_string()))?
            .path();
        if path.extension().and_then(|e| e.to_str()) != Some("csv") || !path.is_file() {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let Some(index) = schema
            .tables
            .iter()
            .position(|t| t.name.eq_ignore_ascii_case(stem))
        else {
            continue;
        };
        if let Some(other) = &files[index] {
            let (first, second) = if other.as_os_str() < path.as_os_str() {
                (other, &path)
            } else {
                (&path, other)
            };
            return Err(ExtractError::input(
                dir,
                format!(
                    "`{}` and `{}` both match table `{}`",
                    file_name(first),
                    file_name(second),
                    schema.tables[index].name
                ),
            ));
        }
        files[index] = Some(path);
    }

    let mut sampling = Sampling {
        threshold,
        columns: Vec::new(),
        opened: Vec::new(),
        missing_tables: Vec::new(),
    };
    for (table, file) in schema.tables.iter().zip(files) {
        match file {
            Some(path) => {
                let columns = sample_table(table, &path, threshold)?;
                sampling.opened.push(path);
                sampling.columns.extend(columns);
            }
            None => sampling.missing_tables.push(table.name.clone()),
        }
    }
    Ok(sampling)
}

/// The file name of `path`, for messages.
fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Samples one table's CSV file.
fn sample_table(
    table: &Table,
    path: &Path,
    threshold: usize,
) -> Result<Vec<SampledColumn>, ExtractError> {
    let csv_error = |e: csv::Error| ExtractError::input(path, e.to_string());
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_path(path)
        .map_err(csv_error)?;
    let headers = reader.headers().map_err(csv_error)?;
    // For each CSV field, the index of its DDL column.
    let mut targets = Vec::with_capacity(headers.len());
    for header in headers {
        let index = table
            .columns
            .iter()
            .position(|c| c.name.eq_ignore_ascii_case(header.trim()))
            .ok_or_else(|| {
                ExtractError::input(
                    path,
                    format!(
                        "header `{header}` names no column of table `{}`",
                        table.name
                    ),
                )
            })?;
        targets.push(index);
    }
    let whole_key = match table.primary_key.as_slice() {
        [only] => Some(only.as_str()),
        _ => None,
    };
    // Only text columns that are not, on their own, the whole primary key can be sampled.
    let candidate: Vec<bool> = table
        .columns
        .iter()
        .map(|c| c.is_text() && !whole_key.is_some_and(|k| k.eq_ignore_ascii_case(&c.name)))
        .collect();
    let mut distinct: Vec<BTreeSet<String>> = vec![BTreeSet::new(); table.columns.len()];
    let mut non_empty = vec![0usize; table.columns.len()];
    for record in reader.records() {
        let record = record.map_err(csv_error)?;
        for (field, &index) in record.iter().zip(&targets) {
            if !candidate[index] || is_empty_field(field) {
                continue;
            }
            non_empty[index] += 1;
            // A column with `threshold` distinct values is never sampled: stop collecting, but
            // keep counting its rows.
            let values = &mut distinct[index];
            if values.len() < threshold && !values.contains(field) {
                values.insert(field.to_owned());
            }
        }
    }
    let mut columns = Vec::new();
    for (((column, values), rows), candidate) in table
        .columns
        .iter()
        .zip(distinct)
        .zip(non_empty)
        .zip(candidate)
    {
        if candidate && !values.is_empty() && values.len() < threshold && values.len() < rows {
            columns.push(SampledColumn {
                table: table.name.clone(),
                column: column.name.clone(),
                values: values.into_iter().collect(),
            });
        }
    }
    Ok(columns)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whitespace_is_empty_but_values_are_not_trimmed() {
        assert!(is_empty_field(""));
        assert!(is_empty_field(" \t"));
        assert!(is_empty_field("\u{a0}\u{3000}"));
        assert!(!is_empty_field(" x "));
    }
}
