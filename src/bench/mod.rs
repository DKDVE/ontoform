//! The ACME Insurance benchmark harness (spec 00): loads the vendored data into SQLite, asks
//! a model every benchmark question through dag-agent's response cache, scores its SQL and
//! renders the report.

mod data;
mod db;
mod error;
mod questions;

pub use data::{verify_checksums, CHECKSUM_FILE};
pub use db::{Database, DATA_DIR, DDL_PATH};
pub use error::{BenchError, ChecksumProblem};
pub use questions::{load_questions, GoldQuery, Quadrant, Question, QUESTIONS_PATH};
