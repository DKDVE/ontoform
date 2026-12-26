//! Errors of `export` (spec 05).

use std::path::PathBuf;

use thiserror::Error;

/// Why `export` wrote nothing, or could not finish writing.
#[derive(Debug, Error)]
pub enum ExportError {
    /// The `base_iri` of `ontology.toml` is not one `export` can mint IRIs from (plan
    /// decision P4).
    #[error("base_iri `{0}` is not an absolute IRI")]
    InvalidBaseIri(String),
    /// A name, table, column or key entry is empty (plan decision P4a); the message names the
    /// entry and the empty field.
    #[error("{0}")]
    Empty(String),
    /// An entry `check_without_schema` refuses reached `render` (a missing name or key,
    /// malformed values); never returned for a checked ontology.
    #[error("the ontology has not passed `check`: {0}")]
    Unchecked(String),
    /// Creating the directory or writing a file failed.
    #[error("writing {}: {source}", path.display())]
    Write {
        /// The directory or file.
        path: PathBuf,
        /// The I/O error.
        source: std::io::Error,
    },
}
