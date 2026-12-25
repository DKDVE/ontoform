//! `ontoform extract` (spec 02): drafts an `ontology.toml` from a DDL, optional docs and,
//! with `--sample-values`, the distinct values of low-cardinality text columns, through a
//! five-node dag-agent pipeline whose every call goes through one `ResponseCache`.
//!
//! [`prepare`] reads and checks every input before any call; [`extract`] runs the pipeline;
//! [`extract_to_file`] does both and writes the draft.

pub mod answer;
mod error;
mod inputs;
mod leak;
mod pipeline;
mod prompt;
pub mod quality;
mod sample;
mod toml_out;

use std::path::{Path, PathBuf};

use dag_agent::engine::NodeExecutor;

pub use error::ExtractError;
pub use leak::{QUESTION_FILE_SHA256, R2RML_MAPPING_SHA256, REFERENCE_ONTOLOGY_SHA256};
pub use pipeline::{attempt_of, extract, CallRecord, Extraction, Origin, ReplayOnly, Section};
pub use prompt::{preamble, BUSINESS_NAMES, NO_DOCS, NO_SAMPLED_COLUMNS, QUALITY_RULES};
pub use sample::{sample, SampledColumn, Sampling};
pub use toml_out::{header, to_toml, SAMPLE_VALUES_PREFIX, TODO_KEY};

use crate::model_name::is_alias;
use crate::schema::Schema;

/// The node IDs, in dependency order (02.1).
pub const NODE_IDS: [&str; 5] = ["concepts", "relationships", "metrics", "rules", "reviewer"];
/// Repairs per node after its first call (02.4, P1).
pub const MAX_REPAIRS: u32 = 3;
/// `max_tokens` of every call.
pub const MAX_TOKENS: u32 = 16_384;
/// Per-call timeout in milliseconds.
pub const TIMEOUT_MS: u64 = 300_000;
/// The default context limit per node, in bytes (02.13).
pub const DEFAULT_CONTEXT_LIMIT: usize = 65_536;
/// The default sampling threshold: a column is sampled only with fewer distinct non-empty
/// values than this (02.17).
pub const DEFAULT_SAMPLE_THRESHOLD: usize = 50;

/// How to run `extract`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractConfig {
    /// The DDL file.
    pub ddl: PathBuf,
    /// The `--docs` files, in the order given.
    pub docs: Vec<PathBuf>,
    /// `--sample-values <DIR>`, if given.
    pub sample_values: Option<PathBuf>,
    /// `--sample-threshold`, at least 1.
    pub sample_threshold: usize,
    /// The model string, `openai:<exact-version>`.
    pub model: String,
    /// `--allow-alias`.
    pub allow_alias: bool,
    /// The cache file every call goes through.
    pub cache: PathBuf,
    /// `--record`: a cache miss may call the model. Without it the cache file must exist.
    pub record: bool,
    /// The context limit per node, in bytes.
    pub context_limit: usize,
    /// The output file.
    pub output: PathBuf,
    /// `--force`: overwrite an existing output file.
    pub force: bool,
}

impl ExtractConfig {
    /// A configuration with the defaults: no docs, no sampling, no alias, replay only, the
    /// default context limit and `ontology.toml` as output.
    pub fn new(
        ddl: impl Into<PathBuf>,
        model: impl Into<String>,
        cache: impl Into<PathBuf>,
    ) -> Self {
        Self {
            ddl: ddl.into(),
            docs: Vec::new(),
            sample_values: None,
            sample_threshold: DEFAULT_SAMPLE_THRESHOLD,
            model: model.into(),
            allow_alias: false,
            cache: cache.into(),
            record: false,
            context_limit: DEFAULT_CONTEXT_LIMIT,
            output: PathBuf::from("ontology.toml"),
            force: false,
        }
    }
}

/// Every input, read and checked, before any call.
#[derive(Debug, Clone)]
pub struct Prepared {
    /// The parsed DDL.
    pub schema: Schema,
    /// The DDL file's text, verbatim.
    pub ddl_text: String,
    /// The docs' texts, in bytewise order of their paths (02.10).
    pub docs: Vec<String>,
    /// What `--sample-values` read; `None` exactly when it was not given, and then no file
    /// but the DDL and the docs was opened (02.17).
    pub sampling: Option<Sampling>,
    /// The configuration.
    pub config: ExtractConfig,
}

/// Checks the model string: `openai:` and a non-empty name that is not an alias unless
/// `allow_alias` (02.8, 02.11).
///
/// # Errors
///
/// [`ExtractError::Usage`] for a string without `openai:` or with an empty name,
/// [`ExtractError::AliasModel`] for an alias.
pub fn check_model(model: &str, allow_alias: bool) -> Result<(), ExtractError> {
    let name = model.strip_prefix("openai:").ok_or_else(|| {
        ExtractError::Usage(format!(
            "model `{model}` must have the form openai:<exact-version>"
        ))
    })?;
    if name.trim().is_empty() {
        return Err(ExtractError::Usage("model name is empty".into()));
    }
    if is_alias(name) && !allow_alias {
        return Err(ExtractError::AliasModel {
            model: model.to_owned(),
        });
    }
    Ok(())
}

/// Reads and checks every input; makes no call. In order: the model, the threshold, the
/// output file, the DDL, the docs (with the leak check of 02.2), the sampled values and, for a
/// replay, the cache file.
///
/// # Errors
///
/// An [`ExtractError`] whose exit code is 2.
pub fn prepare(config: &ExtractConfig) -> Result<Prepared, ExtractError> {
    check_model(&config.model, config.allow_alias)?;
    if config.sample_threshold == 0 {
        return Err(ExtractError::Usage(
            "--sample-threshold must be at least 1".into(),
        ));
    }
    if !config.force && config.output.exists() {
        return Err(ExtractError::OutputExists {
            path: config.output.clone(),
        });
    }
    let (ddl_text, schema) = inputs::read_ddl(&config.ddl)?;
    let docs = inputs::read_docs(&config.docs)?;
    let sampling = match &config.sample_values {
        Some(dir) => Some(sample(dir, &schema, config.sample_threshold)?),
        None => None,
    };
    if !config.record && !config.cache.is_file() {
        return Err(ExtractError::NoCache {
            path: config.cache.clone(),
        });
    }
    Ok(Prepared {
        schema,
        ddl_text,
        docs,
        sampling,
        config: config.clone(),
    })
}

/// Prepares, runs the pipeline and writes the draft, only on success, through `<output>.tmp`
/// and a rename, so a failed run leaves no file and no partial file (AC5).
///
/// # Errors
///
/// The errors of [`prepare`] and [`extract`], and [`ExtractError::Output`] if the draft cannot
/// be written.
pub async fn extract_to_file(
    config: &ExtractConfig,
    inner: Box<dyn NodeExecutor>,
) -> Result<Extraction, ExtractError> {
    let prepared = prepare(config)?;
    let extraction = extract(&prepared, inner).await?;
    write_draft(&config.output, &extraction.draft)?;
    Ok(extraction)
}

/// Writes `text` to `output` through a temporary file in the same directory and a rename.
fn write_draft(output: &Path, text: &str) -> Result<(), ExtractError> {
    let mut temp = output.as_os_str().to_owned();
    temp.push(".tmp");
    let temp = PathBuf::from(temp);
    let written = std::fs::write(&temp, text)
        .map_err(|source| ExtractError::Output {
            path: temp.clone(),
            source,
        })
        .and_then(|()| {
            std::fs::rename(&temp, output).map_err(|source| ExtractError::Output {
                path: output.to_owned(),
                source,
            })
        });
    if written.is_err() {
        // No partial file is left behind (AC5).
        let _ = std::fs::remove_file(&temp);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_check() {
        assert!(check_model("openai:gpt-oss-120b", false).is_ok());
        assert!(matches!(
            check_model("openai:auto", false),
            Err(ExtractError::AliasModel { .. })
        ));
        assert!(check_model("openai:auto", true).is_ok());
        assert!(matches!(
            check_model("gpt-oss-120b", false),
            Err(ExtractError::Usage(_))
        ));
        assert!(matches!(
            check_model("openai: ", false),
            Err(ExtractError::Usage(_))
        ));
    }
}
