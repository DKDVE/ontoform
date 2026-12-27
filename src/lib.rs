//! ontoform: ontology as code.
//!
//! - [`schema`]: reads the database schema (DDL) that `check`, `extract` and the benchmark
//!   harness share (spec 00, Decision X2).
//! - [`ontology`]: the `ontology.toml` model and its reader (spec 01).
//! - [`check`]: validates an ontology, with or without the DDL (spec 01).
//! - [`diff`]: what changed between two ontology files, in business terms (spec 06).
//! - [`export`]: the ontology as RDF/OWL and its R2RML mapping, in Turtle (spec 05).
//! - [`model_name`]: the alias deny-list shared by `eval` and `extract` (00.12, 02.11).
//! - `bench` (Cargo feature `eval`): the ACME Insurance benchmark harness (spec 00).
//! - `extract` (Cargo feature `extract`, on by default): drafts an ontology (spec 02).
//! - `serve` (Cargo feature `mcp`): serves an ontology over MCP on stdio (spec 04).

#![warn(missing_docs)]

#[cfg(feature = "eval")]
pub mod bench;
pub mod check;
pub mod diff;
pub mod export;
#[cfg(feature = "extract")]
pub mod extract;
#[cfg(any(feature = "eval", feature = "extract"))]
mod hash;
mod json;
pub mod model_name;
pub mod ontology;
pub mod schema;
#[cfg(feature = "mcp")]
pub mod serve;
