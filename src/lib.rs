//! ontoform: ontology as code.
//!
//! - [`schema`]: reads the database schema (DDL) that `check`, `extract` and the benchmark
//!   harness share (spec 00, Decision X2).
//! - [`ontology`]: the `ontology.toml` model and its reader (spec 01).
//! - [`check`]: validates an ontology, with or without the DDL (spec 01).
//! - `bench` (Cargo feature `eval`): the ACME Insurance benchmark harness (spec 00).

#![warn(missing_docs)]

#[cfg(feature = "eval")]
pub mod bench;
pub mod check;
pub mod ontology;
pub mod schema;
