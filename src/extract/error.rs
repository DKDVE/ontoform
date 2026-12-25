//! Errors of `extract` (spec 02). [`ExtractError::exit_code`] maps each to the command's exit
//! code: 2 for a usage or input error found before any call, 1 for a failure during the run.

use std::path::PathBuf;

use dag_agent::engine::NodeError;
use thiserror::Error;

/// Reasons `extract` writes no draft.
#[derive(Debug, Error)]
pub enum ExtractError {
    /// A command-line value is not usable.
    #[error("{0}")]
    Usage(String),

    /// An input file cannot be read or does not parse.
    #[error("`{}`: {message}", path.display())]
    Input {
        /// The file or directory.
        path: PathBuf,
        /// What is wrong.
        message: String,
    },

    /// The model name is an alias, not an exact version (02.8, 02.11).
    #[error("model `{model}` is an alias; name an exact model version, or pass --allow-alias")]
    AliasModel {
        /// The refused model string.
        model: String,
    },

    /// A `--docs` file is one of the benchmark files `extract` must never see (02.2).
    #[error("`{}` is the benchmark's {of}; extract must never read it", path.display())]
    Leak {
        /// The refused file.
        path: PathBuf,
        /// Which benchmark file it is.
        of: &'static str,
    },

    /// The output file exists and `--force` was not given.
    #[error("`{}` exists; pass --force to overwrite it with a fresh draft", path.display())]
    OutputExists {
        /// The output file.
        path: PathBuf,
    },

    /// A replay (no `--record`) was asked for, but the cache file does not exist.
    #[error("cache `{}` does not exist; record it with --record", path.display())]
    NoCache {
        /// The cache file.
        path: PathBuf,
    },

    /// A node's context is longer than the limit (X3, 02.13).
    #[error("node `{node}`, attempt {attempt}: context is {bytes} bytes, over the limit of {limit} bytes")]
    ContextTooLarge {
        /// The node.
        node: String,
        /// The attempt, 0 for the first call.
        attempt: u32,
        /// The context's size in bytes.
        bytes: usize,
        /// The configured limit.
        limit: usize,
    },

    /// An earlier node's answer is still not valid after its last repair (P1): not JSON of its
    /// shape, or, for the `concepts` node, valid JSON that still repeats a name (P8) or leaves a
    /// sampled column without an attribute (02.30, P6). The name is historical and kept so the
    /// public API stays stable; `message` holds the shape error, or the P8 and P6 errors joined
    /// with `; `.
    #[error("node `{node}`, attempt {attempt}: the answer is not valid: {message}")]
    NotJson {
        /// The node.
        node: String,
        /// The last attempt.
        attempt: u32,
        /// What is wrong with the answer.
        message: String,
    },

    /// The reviewer's draft still has problems after the last repair (02.4, AC5).
    #[error("the draft still has problems after {} repairs:\n{}", super::MAX_REPAIRS, problems.join("\n"))]
    Refused {
        /// The last attempt's problems, one per line.
        problems: Vec<String>,
    },

    /// A model call failed, including a cache miss in replay mode.
    #[error("node `{node}`, attempt {attempt}: {source}")]
    Call {
        /// The node.
        node: String,
        /// The attempt, 0 for the first call.
        attempt: u32,
        /// The error of the call.
        source: NodeError,
    },

    /// The draft or the cache file could not be written or read after the calls.
    #[error("cannot access `{}`: {source}", path.display())]
    Output {
        /// The file.
        path: PathBuf,
        /// The underlying error.
        source: std::io::Error,
    },
}

impl ExtractError {
    /// The exit code of the command for this error: 2 for a refusal before any call, 1 for a
    /// failure during the run.
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::Usage(_)
            | Self::Input { .. }
            | Self::AliasModel { .. }
            | Self::Leak { .. }
            | Self::OutputExists { .. }
            | Self::NoCache { .. } => 2,
            Self::ContextTooLarge { .. }
            | Self::NotJson { .. }
            | Self::Refused { .. }
            | Self::Call { .. }
            | Self::Output { .. } => 1,
        }
    }

    pub(crate) fn input(path: impl Into<PathBuf>, message: impl Into<String>) -> Self {
        Self::Input {
            path: path.into(),
            message: message.into(),
        }
    }
}
