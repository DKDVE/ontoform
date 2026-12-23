//! `ontoform check` (spec 01): validating an ontology against the DDL.
//!
//! Deterministic and offline: diagnostics are a pure function of the ontology text and the
//! DDL. [`check_without_schema`] runs only the codes that need no DDL, for `serve` and `export`
//! (AC9).

mod code;
mod ddl;
mod free;
mod sql;

pub use code::{Code, Severity};

use crate::ontology::{Parsed, Pos};
use crate::schema::Schema;

/// One problem found by `check`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// What kind of problem it is.
    pub code: Code,
    /// Where it is.
    pub pos: Pos,
    /// A sentence naming the entries involved, never their positions.
    pub message: String,
}

impl Diagnostic {
    /// A diagnostic of `code` at `pos`.
    pub fn new(code: Code, pos: Pos, message: String) -> Self {
        Diagnostic { code, pos, message }
    }

    /// The code's severity.
    pub fn severity(&self) -> Severity {
        self.code.severity()
    }
}

/// Runs every check that needs no DDL (AC9), sorted by line, column, code name and message.
///
/// For a file of an unsupported format, the only diagnostic is `unsupported-format-version`.
pub fn check_without_schema(parsed: &Parsed) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    match parsed {
        Parsed::Unsupported { .. } => out.extend(free::unsupported(parsed)),
        Parsed::Supported(ontology) => free::check(ontology, &mut out),
    }
    sort(&mut out);
    out
}

/// Runs every check: the schema-free ones and those against `schema`, sorted by line, column,
/// code name and message (AC4).
///
/// A DDL finding never suppresses a schema-free one, so the schema-free part of the result
/// always equals [`check_without_schema`] (AC9). For a file of an unsupported format, the only
/// diagnostic is `unsupported-format-version`.
pub fn check(parsed: &Parsed, schema: &Schema) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    match parsed {
        Parsed::Unsupported { .. } => out.extend(free::unsupported(parsed)),
        Parsed::Supported(ontology) => {
            free::check(ontology, &mut out);
            ddl::check(ontology, schema, &mut out);
        }
    }
    sort(&mut out);
    out
}

/// Sorts diagnostics by line, column, code name, then message (AC4), and drops exact repeats.
fn sort(diagnostics: &mut Vec<Diagnostic>) {
    diagnostics.sort_by(|a, b| {
        (a.pos, a.code.name(), &a.message).cmp(&(b.pos, b.code.name(), &b.message))
    });
    diagnostics.dedup();
}
