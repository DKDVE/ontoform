//! The ACME Insurance benchmark harness (spec 00): loads the vendored data into SQLite, asks
//! a model every benchmark question through dag-agent's response cache, scores its SQL and
//! renders the report.

mod data;
mod error;

pub use data::{verify_checksums, CHECKSUM_FILE};
pub use error::{BenchError, ChecksumProblem};
