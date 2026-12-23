//! Errors of the ontology reader.

use thiserror::Error;

/// Reasons `ontology.toml` cannot be read at all (exit code 2 in the CLI).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum OntologyError {
    /// The text is not valid TOML, has an unknown key, a value of the wrong type, or lacks a
    /// required field.
    #[error("{line}:{column}: {message}")]
    Toml {
        /// The 1-based line `toml` points at (line 1 when it gives no position).
        line: usize,
        /// The 1-based column, in characters.
        column: usize,
        /// `toml`'s message, without its source excerpt.
        message: String,
    },
}
