//! Helpers for `tests/extract.rs` (spec 02): running the binary without any API key, and
//! (from step 6) the scripted executor.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The repository root.
pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The ACME DDL.
pub fn acme_ddl() -> PathBuf {
    root().join("bench/acme/DDL/ACME_small.ddl")
}

/// A fixture path under `tests/fixtures/extract/`.
pub fn fixture(path: &str) -> PathBuf {
    root().join("tests/fixtures/extract").join(path)
}

/// The `ontoform` binary with every provider key removed from its environment, so it can
/// never reach a provider.
pub fn ontoform() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ontoform"));
    for key in ["DAG_AGENT_API_KEY", "FREELLMAPI_API_KEY", "OPENAI_API_KEY"] {
        command.env_remove(key);
    }
    command
}

/// Runs `ontoform` with `args` in `dir`.
pub fn run_in(dir: &Path, args: &[&str]) -> Output {
    ontoform()
        .current_dir(dir)
        .args(args)
        .output()
        .expect("run ontoform")
}

/// The exit code and stderr of `output`.
pub fn code_and_stderr(output: &Output) -> (i32, String) {
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// The parsed DDL of a fixture directory's `schema.ddl`.
pub fn fixture_schema(dir: &str) -> ontoform::schema::Schema {
    let text = std::fs::read_to_string(fixture(dir).join("schema.ddl")).expect("read DDL");
    ontoform::schema::parse_ddl(&text).expect("parse DDL")
}

/// `Table.Column` of each sampled column.
pub fn sampled_names(sampling: &ontoform::extract::Sampling) -> Vec<String> {
    sampling
        .columns
        .iter()
        .map(|c| format!("{}.{}", c.table, c.column))
        .collect()
}
