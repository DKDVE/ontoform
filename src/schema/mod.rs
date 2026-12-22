//! Reading the database schema: the benchmark's DDL, split into statements and parsed with
//! `sqlparser`'s SQLite dialect (spec 00, Decision X2).

mod ddl;
mod error;

pub use ddl::{parse_ddl, split_ddl, Column, Schema, Table};
pub use error::SchemaError;
