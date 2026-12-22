//! Errors of the schema reader.

use thiserror::Error;

/// Reasons a DDL text cannot be read.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SchemaError {
    /// Text before the first `CREATE TABLE` is neither blank nor a comment.
    #[error("line {line}: text before the first CREATE TABLE")]
    TextBeforeFirstStatement {
        /// The 1-based line of the text.
        line: usize,
    },

    /// The DDL holds no `CREATE TABLE` statement.
    #[error("no CREATE TABLE statement found")]
    NoStatements,

    /// A statement does not parse with the SQLite dialect.
    #[error("statement at line {line} does not parse: {message}")]
    Parse {
        /// The 1-based line where the statement starts.
        line: usize,
        /// sqlparser's message.
        message: String,
    },

    /// A statement parses but is not a single `CREATE TABLE`.
    #[error("statement at line {line} is not a single CREATE TABLE")]
    NotCreateTable {
        /// The 1-based line where the statement starts.
        line: usize,
    },
}
