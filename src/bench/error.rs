//! Errors of the benchmark harness.

use std::path::PathBuf;

use dag_agent::engine::NodeError;
use thiserror::Error;

use crate::schema::SchemaError;

/// What is wrong with a vendored file (spec 00, AC3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChecksumProblem {
    /// The file's SHA-256 differs from the recorded one.
    Changed,
    /// The file is recorded but not present.
    Missing,
    /// The file is present but not recorded.
    Extra,
}

impl std::fmt::Display for ChecksumProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Changed => "changed",
            Self::Missing => "missing",
            Self::Extra => "not listed in SHA256SUMS",
        })
    }
}

/// Reasons a harness run fails. [`BenchError::exit_code`] maps each to the command's exit code.
#[derive(Debug, Error)]
pub enum BenchError {
    /// A vendored file does not match `SHA256SUMS` (AC3).
    #[error("vendored file `{path}` is {problem}")]
    Checksum {
        /// The file, relative to `bench/acme/`.
        path: String,
        /// What is wrong with it.
        problem: ChecksumProblem,
    },

    /// A file could not be read or written.
    #[error("cannot access `{}`: {source}", path.display())]
    Io {
        /// The file.
        path: PathBuf,
        /// The underlying error.
        source: std::io::Error,
    },

    /// A file has content the harness cannot read.
    #[error("`{}`: {message}", path.display())]
    Format {
        /// The file.
        path: PathBuf,
        /// What is wrong, with a line number where there is one.
        message: String,
    },

    /// The DDL could not be split or parsed.
    #[error(transparent)]
    Schema(#[from] SchemaError),

    /// SQLite failed while loading the data.
    #[error("loading the data: {0}")]
    Load(String),

    /// A gold query failed and has no override, or a replacement query failed (AC2).
    #[error("gold query of question `{question}` fails: {message}")]
    GoldQuery {
        /// The question ID.
        question: String,
        /// SQLite's message.
        message: String,
    },

    /// A gold query exceeded the instruction limit (plan decision P1).
    #[error("gold query of question `{question}` exceeds the SQLite instruction limit {limit}")]
    GoldOverLimit {
        /// The question ID.
        question: String,
        /// The limit.
        limit: u64,
    },

    /// The model name is an alias, not an exact version (00.12, AC9).
    #[error("model `{model}` is an alias; name an exact model version")]
    AliasModel {
        /// The refused model string.
        model: String,
    },

    /// An arm's context is longer than the limit (X3, 00.15, AC12).
    #[error("arm `{arm}`: context of question `{question}` is {bytes} bytes, over the limit of {limit} bytes")]
    ContextTooLarge {
        /// The arm.
        arm: String,
        /// The first question whose context is too large.
        question: String,
        /// Its size in bytes.
        bytes: usize,
        /// The configured limit.
        limit: usize,
    },

    /// The command's flags are wrong or contradict `run.toml`.
    #[error("{0}")]
    Config(String),

    /// The arm's cache directory holds cache files but no `run.toml`.
    #[error("`{}` holds cache files but no run.toml; their configuration is unknown", dir.display())]
    CacheWithoutRunToml {
        /// The arm's cache directory.
        dir: PathBuf,
    },

    /// A model call failed (00.18): not scored, the run stops.
    #[error("arm `{arm}`, question `{question}`, run {run:02}: {source}")]
    CallFailed {
        /// The arm.
        arm: String,
        /// The question ID.
        question: String,
        /// The run number, from 1.
        run: u32,
        /// The error of the call.
        source: NodeError,
    },

    /// A replay found no cache file for a run.
    #[error("cache miss in replay mode: arm `{arm}`, question `{question}`, run {run:02}")]
    ReplayMiss {
        /// The arm.
        arm: String,
        /// The question ID.
        question: String,
        /// The run number, from 1.
        run: u32,
    },

    /// A query ran past the wall-clock safety net (P1); a machine problem, never scored.
    #[error("query of {what} ran past the wall-clock safety net of {seconds} s")]
    WallClock {
        /// Which query: the question, and the run for a model query.
        what: String,
        /// The net in seconds.
        seconds: u64,
    },

    /// SQLite failed outside a scored query.
    #[error("sqlite: {0}")]
    Sqlite(String),

    /// The `generated` arm's draft does not exist (spec 03, AC6).
    #[error("arm `generated`: the draft `{path}` does not exist")]
    DraftMissing {
        /// The draft's path, as the report names it.
        path: String,
    },

    /// The draft's header has no `# sample-values:` line (spec 03, AC14): a draft from before
    /// item 02's Decision 02.18.
    #[error(
        "arm `generated`: the header of `{path}` has no `# sample-values:` line; \
         re-draft it with an ontoform that records sampling (item 02, Decision 02.18)"
    )]
    DraftWithoutSampling {
        /// The draft's path.
        path: String,
    },

    /// The draft's `# sample-values:` line has text the harness cannot read (spec 03, 03.11).
    #[error("arm `generated`: `{path}` has an unreadable header line `{line}`")]
    DraftHeader {
        /// The draft's path.
        path: String,
        /// The line, without its line ending.
        line: String,
    },

    /// The draft does not pass `ontoform check` against the vendored DDL (spec 03, AC6).
    #[error("arm `generated`: `{path}` does not pass `ontoform check`: {message}")]
    DraftFailsCheck {
        /// The draft's path.
        path: String,
        /// The first diagnostics, or the reason the draft or the DDL could not be read.
        message: String,
    },

    /// Two arms' `run.toml` files disagree on a field every arm must share (spec 03, plan
    /// decision D2).
    #[error("`{first}` and `{second}` disagree on `{field}`; every arm must share it")]
    ArmsDisagree {
        /// The first `run.toml`.
        first: String,
        /// The second `run.toml`.
        second: String,
        /// The field.
        field: String,
    },

    /// An arm's input differs from the one its cache was recorded with (spec 03, plan
    /// decision D3).
    #[error(
        "arm `{arm}`: the arm's input changed since it was recorded; re-record it: delete \
         bench/cache/{arm}/ and run `ontoform eval --arm {arm} --record`"
    )]
    InputChanged {
        /// The arm.
        arm: String,
    },
}

impl BenchError {
    /// The exit code of the command for this error: 2 when the run was refused before any
    /// call, 1 for any other failure.
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::Checksum { .. }
            | Self::GoldQuery { .. }
            | Self::GoldOverLimit { .. }
            | Self::AliasModel { .. }
            | Self::ContextTooLarge { .. }
            | Self::Config(_)
            | Self::CacheWithoutRunToml { .. }
            | Self::DraftMissing { .. }
            | Self::DraftWithoutSampling { .. }
            | Self::DraftHeader { .. }
            | Self::DraftFailsCheck { .. }
            | Self::ArmsDisagree { .. }
            | Self::InputChanged { .. } => 2,
            Self::Io { .. }
            | Self::Format { .. }
            | Self::Schema(_)
            | Self::Load(_)
            | Self::CallFailed { .. }
            | Self::ReplayMiss { .. }
            | Self::WallClock { .. }
            | Self::Sqlite(_) => 1,
        }
    }

    pub(crate) fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }

    pub(crate) fn format(path: impl Into<PathBuf>, message: impl Into<String>) -> Self {
        Self::Format {
            path: path.into(),
            message: message.into(),
        }
    }
}
