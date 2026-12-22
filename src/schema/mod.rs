//! Reading the database schema: the benchmark's DDL, split into statements and parsed with
//! `sqlparser`'s SQLite dialect (spec 00, Decision X2).

mod error;

pub use error::SchemaError;
