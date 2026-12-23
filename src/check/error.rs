//! Errors of `check`: inputs it cannot read (exit code 2 in the CLI).

use std::path::Path;

use thiserror::Error;

use crate::ontology::{OntologyError, Pos};
use crate::schema::SchemaError;

/// Reasons `check` cannot run at all.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CheckError {
    /// The ontology or the DDL is missing, unreadable or does not parse. Prints as
    /// `<file>:<line>:<column>: <message>`, or `<file>: <message>` without a position.
    #[error("{file}:{} {message}", at(.pos))]
    Input {
        /// The file as given on the command line.
        file: String,
        /// Where in the file, when known.
        pos: Option<Pos>,
        /// What is wrong.
        message: String,
    },
}

impl CheckError {
    /// A file that cannot be read.
    pub fn unreadable(file: &Path, error: &std::io::Error) -> Self {
        CheckError::Input {
            file: file.display().to_string(),
            pos: None,
            message: error.to_string(),
        }
    }

    /// An ontology that does not parse.
    pub fn ontology(file: &Path, error: OntologyError) -> Self {
        let OntologyError::Toml {
            line,
            column,
            message,
        } = error;
        CheckError::Input {
            file: file.display().to_string(),
            pos: Some(Pos { line, column }),
            message,
        }
    }

    /// A DDL that does not parse.
    pub fn ddl(file: &Path, error: &SchemaError) -> Self {
        CheckError::Input {
            file: file.display().to_string(),
            pos: None,
            message: error.to_string(),
        }
    }
}

/// `<line>:<column>:` when there is a position, else nothing.
fn at(pos: &Option<Pos>) -> String {
    match pos {
        Some(pos) => format!("{}:{}:", pos.line, pos.column),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prints_with_and_without_a_position() {
        let with = CheckError::Input {
            file: "o.toml".into(),
            pos: Some(Pos { line: 2, column: 5 }),
            message: "unknown field".into(),
        };
        assert_eq!(with.to_string(), "o.toml:2:5: unknown field");
        let without = CheckError::Input {
            file: "o.toml".into(),
            pos: None,
            message: "not found".into(),
        };
        assert_eq!(without.to_string(), "o.toml: not found");
    }
}
