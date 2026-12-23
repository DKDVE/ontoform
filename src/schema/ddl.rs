//! Splitting and parsing the DDL (spec 00, How, answer 2).
//!
//! The benchmark's DDL has no statement terminators, so it does not parse as one script. It is
//! cut before every line whose first words are `CREATE TABLE` and each piece is parsed alone.

use sqlparser::ast::{ColumnOption, ObjectName, Statement};
use sqlparser::dialect::SQLiteDialect;
use sqlparser::parser::Parser;

use super::error::SchemaError;

/// A column declared by the DDL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Column {
    /// The column name as the DDL writes it.
    pub name: String,
    /// Whether the DDL declares the column `NOT NULL`.
    pub not_null: bool,
}

/// A table declared by the DDL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    /// The table name as the DDL writes it.
    pub name: String,
    /// The columns, in declaration order.
    pub columns: Vec<Column>,
    /// The statement's exact text.
    pub statement: String,
    /// The 1-based line where the statement starts.
    pub line: usize,
}

impl Table {
    /// Returns the column whose name equals `name`, ignoring ASCII case.
    pub fn column(&self, name: &str) -> Option<&Column> {
        self.columns
            .iter()
            .find(|column| column.name.eq_ignore_ascii_case(name))
    }
}

/// The tables of a DDL, in file order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Schema {
    /// The tables, in file order.
    pub tables: Vec<Table>,
}

impl Schema {
    /// Returns the table whose name equals `name`, ignoring ASCII case.
    pub fn table(&self, name: &str) -> Option<&Table> {
        self.tables
            .iter()
            .find(|table| table.name.eq_ignore_ascii_case(name))
    }

    /// The tables, in file order, that have a column named `name`, ignoring ASCII case.
    pub fn tables_with_column<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Table> {
        self.tables
            .iter()
            .filter(move |table| table.column(name).is_some())
    }
}

/// Splits `ddl` into its `CREATE TABLE` statements, keeping each one's exact text.
///
/// A statement starts at a line whose first two words are `CREATE` and `TABLE` (ASCII case
/// ignored) and runs to the next such line; trailing blank lines are dropped. Text before the
/// first statement may only be blank lines or `--` comments.
///
/// # Errors
///
/// [`SchemaError::TextBeforeFirstStatement`] with the line of the offending text, and
/// [`SchemaError::NoStatements`] if there is no `CREATE TABLE` at all.
pub fn split_ddl(ddl: &str) -> Result<Vec<&str>, SchemaError> {
    Ok(split_with_lines(ddl)?
        .into_iter()
        .map(|(_, text)| text)
        .collect())
}

/// Splits and parses `ddl`.
///
/// # Errors
///
/// The errors of [`split_ddl`], and [`SchemaError::Parse`] or [`SchemaError::NotCreateTable`]
/// for a statement that is not exactly one `CREATE TABLE` in `sqlparser`'s SQLite dialect.
pub fn parse_ddl(ddl: &str) -> Result<Schema, SchemaError> {
    let mut tables = Vec::new();
    for (line, text) in split_with_lines(ddl)? {
        let statements =
            Parser::parse_sql(&SQLiteDialect {}, text).map_err(|e| SchemaError::Parse {
                line,
                message: e.to_string(),
            })?;
        let [Statement::CreateTable(create)] = statements.as_slice() else {
            return Err(SchemaError::NotCreateTable { line });
        };
        tables.push(Table {
            name: last_part(&create.name),
            columns: create
                .columns
                .iter()
                .map(|column| Column {
                    name: column.name.value.clone(),
                    not_null: column
                        .options
                        .iter()
                        .any(|def| matches!(def.option, ColumnOption::NotNull)),
                })
                .collect(),
            statement: text.to_owned(),
            line,
        });
    }
    Ok(Schema { tables })
}

/// The last part of a possibly qualified name, without quotes.
fn last_part(name: &ObjectName) -> String {
    name.0
        .last()
        .and_then(|part| part.as_ident())
        .map(|ident| ident.value.clone())
        .unwrap_or_else(|| name.to_string())
}

/// Returns `true` if the line's first two words are `CREATE` and `TABLE`.
fn starts_create_table(line: &str) -> bool {
    let mut words = line.split_whitespace();
    matches!(
        (words.next(), words.next()),
        (Some(a), Some(b)) if a.eq_ignore_ascii_case("CREATE") && b.eq_ignore_ascii_case("TABLE")
    )
}

/// The statements of `ddl`, each with its 1-based starting line.
fn split_with_lines(ddl: &str) -> Result<Vec<(usize, &str)>, SchemaError> {
    // Byte offset where each line starts, with its text.
    let mut lines = Vec::new();
    let mut offset = 0;
    for line in ddl.split_inclusive('\n') {
        lines.push((offset, line));
        offset += line.len();
    }

    let starts: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, (_, line))| starts_create_table(line))
        .map(|(index, _)| index)
        .collect();
    let Some(&first) = starts.first() else {
        return Err(SchemaError::NoStatements);
    };
    for (index, (_, line)) in lines.iter().enumerate().take(first) {
        let trimmed = line.trim();
        if !trimmed.is_empty() && !trimmed.starts_with("--") {
            return Err(SchemaError::TextBeforeFirstStatement { line: index + 1 });
        }
    }

    let mut statements = Vec::new();
    for (n, &start) in starts.iter().enumerate() {
        let end_line = starts.get(n + 1).copied().unwrap_or(lines.len());
        // Drop trailing blank lines, then the final line break.
        let last = (start..end_line)
            .rev()
            .find(|&i| !lines[i].1.trim().is_empty())
            .unwrap_or(start);
        let begin = lines[start].0;
        let end = lines[last].0 + lines[last].1.trim_end_matches(['\r', '\n']).len();
        statements.push((start + 1, &ddl[begin..end]));
    }
    Ok(statements)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DDL: &str = "\n-- a comment\nCREATE TABLE A\n( \n\tx int NULL ,\n\tPRIMARY KEY (x ASC)\n)\n\n  create   table B\n(\n\ty varchar(5) NULL\n)\n\n\n";

    #[test]
    fn split_keeps_text_and_drops_trailing_blank_lines() {
        let parts = split_ddl(DDL).unwrap();
        assert_eq!(
            parts,
            vec![
                "CREATE TABLE A\n( \n\tx int NULL ,\n\tPRIMARY KEY (x ASC)\n)",
                "  create   table B\n(\n\ty varchar(5) NULL\n)",
            ]
        );
    }

    #[test]
    fn parse_reads_names_columns_and_lines() {
        let schema = parse_ddl(DDL).unwrap();
        assert_eq!(schema.tables.len(), 2);
        assert_eq!(schema.tables[0].name, "A");
        assert_eq!(
            schema.tables[0].columns,
            vec![Column {
                name: "x".into(),
                not_null: false
            }]
        );
        let not_null = parse_ddl("CREATE TABLE C (z int NOT NULL)").unwrap();
        assert!(not_null.tables[0].columns[0].not_null);
        assert_eq!(schema.tables[0].line, 3);
        assert_eq!(schema.tables[1].name, "B");
        assert_eq!(schema.tables[1].line, 9);
        assert!(schema.table("b").is_some());
        assert!(schema.tables[0].column("X").is_some());
        assert!(schema.tables[0].column("y").is_none());
        let with_y: Vec<&str> = schema
            .tables_with_column("Y")
            .map(|t| t.name.as_str())
            .collect();
        assert_eq!(with_y, vec!["B"]);
    }

    #[test]
    fn leading_text_is_an_error_with_its_line() {
        let ddl = "\nDROP TABLE A\nCREATE TABLE A (x int)\n";
        assert_eq!(
            split_ddl(ddl),
            Err(SchemaError::TextBeforeFirstStatement { line: 2 })
        );
    }

    #[test]
    fn no_statement_is_an_error() {
        assert_eq!(split_ddl("-- nothing\n"), Err(SchemaError::NoStatements));
    }

    #[test]
    fn crlf_line_ends_are_kept_inside() {
        let parts = split_ddl("CREATE TABLE A (\r\n x int\r\n)\r\n").unwrap();
        assert_eq!(parts, vec!["CREATE TABLE A (\r\n x int\r\n)"]);
    }
}
