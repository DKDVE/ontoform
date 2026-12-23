//! `ontoform check` (spec 01): validating an ontology against the DDL.
//!
//! Deterministic and offline: diagnostics are a pure function of the ontology text and the
//! DDL. [`check_without_schema`] runs only the codes that need no DDL, for `serve` and `export`
//! (AC9).

mod code;
mod free;
mod sql;

pub use code::{Code, Severity};

use crate::ontology::{Parsed, Pos};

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

/// Sorts diagnostics by line, column, code name, then message (AC4).
fn sort(diagnostics: &mut [Diagnostic]) {
    diagnostics.sort_by(|a, b| {
        (a.pos, a.code.name(), &a.message).cmp(&(b.pos, b.code.name(), &b.message))
    });
}
