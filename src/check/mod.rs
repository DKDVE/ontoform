//! `ontoform check` (spec 01): validating an ontology against the DDL.
//!
//! Deterministic and offline: diagnostics are a pure function of the ontology text and the
//! DDL. [`check_without_schema`] runs only the codes that need no DDL, for `serve` and `export`
//! (AC9).

mod code;

pub use code::{Code, Severity};
