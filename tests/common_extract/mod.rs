//! Helpers for `tests/extract.rs` (spec 02): running the binary without any API key, the
//! scripted and failing executors, and replaying a recorded scenario through the binary.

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

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use dag_agent::config::NodeSpec;
use dag_agent::engine::{NodeError, NodeExecutor, NodeResponse};
use dag_agent::state::RunContext;
use ontoform::extract::{attempt_of, ExtractConfig, ExtractError, Extraction};

/// One call a [`Scripted`] executor saw: the call reached the model, so the cache missed.
#[derive(Debug, Clone)]
pub struct Seen {
    /// The node ID.
    pub node: String,
    /// The attempt, from the `repair` input.
    pub attempt: u32,
    /// The node's input IDs, in order.
    pub inputs: Vec<String>,
    /// The input texts by ID.
    pub texts: HashMap<String, String>,
}

/// A `NodeExecutor` that answers by node and attempt from a table, and records every call.
/// An answer given without an attempt serves every attempt that has none of its own.
#[derive(Clone, Default)]
pub struct Scripted {
    answers: Arc<Vec<(String, Option<u32>, String)>>,
    seen: Arc<Mutex<Vec<Seen>>>,
}

impl Scripted {
    /// An executor answering from `answers`: (node, attempt or `None` for any, reply).
    pub fn new(answers: Vec<(&str, Option<u32>, String)>) -> Self {
        Self {
            answers: Arc::new(
                answers
                    .into_iter()
                    .map(|(n, a, r)| (n.to_owned(), a, r))
                    .collect(),
            ),
            seen: Arc::default(),
        }
    }

    /// The calls seen so far, by this executor and its clones.
    pub fn seen(&self) -> Vec<Seen> {
        self.seen.lock().expect("lock").clone()
    }

    /// (node, attempt) of every call seen.
    pub fn nodes_seen(&self) -> Vec<(String, u32)> {
        self.seen()
            .into_iter()
            .map(|s| (s.node, s.attempt))
            .collect()
    }
}

#[async_trait]
impl NodeExecutor for Scripted {
    async fn execute(
        &self,
        spec: &NodeSpec,
        inputs: &HashMap<String, String>,
        _ctx: &RunContext,
    ) -> Result<NodeResponse, NodeError> {
        let attempt = attempt_of(inputs);
        self.seen.lock().expect("lock").push(Seen {
            node: spec.id.clone(),
            attempt,
            inputs: spec.inputs.clone(),
            texts: inputs.clone(),
        });
        let exact = self
            .answers
            .iter()
            .find(|(n, a, _)| *n == spec.id && *a == Some(attempt));
        let any = self
            .answers
            .iter()
            .find(|(n, a, _)| *n == spec.id && a.is_none());
        match exact.or(any) {
            Some((_, _, reply)) => Ok(NodeResponse::new(reply.clone())),
            None => Err(NodeError::ValidationError(format!(
                "no scripted answer for `{}` attempt {attempt}",
                spec.id
            ))),
        }
    }
}

/// A failing inner executor that counts the calls reaching it.
#[derive(Clone, Default)]
pub struct Failing {
    calls: Arc<Mutex<usize>>,
}

impl Failing {
    /// Calls that reached it.
    pub fn calls(&self) -> usize {
        *self.calls.lock().expect("lock")
    }
}

#[async_trait]
impl NodeExecutor for Failing {
    async fn execute(
        &self,
        spec: &NodeSpec,
        _inputs: &HashMap<String, String>,
        _ctx: &RunContext,
    ) -> Result<NodeResponse, NodeError> {
        *self.calls.lock().expect("lock") += 1;
        Err(NodeError::ValidationError(format!(
            "the test's inner executor fails: node `{}`",
            spec.id
        )))
    }
}

/// Runs `extract_to_file`.
pub async fn run_extract(
    config: &ExtractConfig,
    inner: Box<dyn NodeExecutor>,
) -> Result<Extraction, ExtractError> {
    ontoform::extract::extract_to_file(config, inner).await
}

/// The CLI arguments that replay `config` (no `--record`, `--force`).
pub fn cli_args(config: &ExtractConfig) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "extract".into(),
        "--ddl".into(),
        config.ddl.display().to_string(),
        "--model".into(),
        config.model.clone(),
        "--cache".into(),
        config.cache.display().to_string(),
        "--output".into(),
        config.output.display().to_string(),
        "--context-limit".into(),
        config.context_limit.to_string(),
        "--force".into(),
    ];
    for doc in &config.docs {
        args.push("--docs".into());
        args.push(doc.display().to_string());
    }
    if let Some(dir) = &config.sample_values {
        args.push("--sample-values".into());
        args.push(dir.display().to_string());
        args.push("--sample-threshold".into());
        args.push(config.sample_threshold.to_string());
    }
    if config.allow_alias {
        args.push("--allow-alias".into());
    }
    args
}

/// What a replay through the binary gave.
#[derive(Debug)]
pub struct CliRun {
    /// The exit code.
    pub code: i32,
    /// Standard error.
    pub stderr: String,
    /// Whether the output file exists afterwards.
    pub output_exists: bool,
}

/// Replays `config` through the binary, in replay mode, on the cache a [`Scripted`] run
/// recorded, after removing any output file.
pub fn replay_cli(config: &ExtractConfig) -> CliRun {
    let _ = std::fs::remove_file(&config.output);
    let output = ontoform()
        .args(cli_args(config))
        .output()
        .expect("run ontoform");
    let (code, stderr) = code_and_stderr(&output);
    CliRun {
        code,
        stderr,
        output_exists: config.output.exists(),
    }
}

/// A recording configuration for the `mini` fixture under `dir`: its DDL, the given docs,
/// sampling of `mini/data` if `sample`, and the cache and output in `dir`.
pub fn mini_config(dir: &Path, docs: &[&str], sample: bool) -> ExtractConfig {
    let mini = fixture("mini");
    let mut config = ExtractConfig::new(
        mini.join("schema.ddl"),
        "openai:test-model-1",
        dir.join("cache.jsonl"),
    );
    config.docs = docs.iter().map(|d| mini.join("docs").join(d)).collect();
    config.sample_values = sample.then(|| mini.join("data"));
    config.output = dir.join("ontology.toml");
    config.record = true;
    config
}

/// The number of lines of a cache file.
pub fn cache_lines(path: &Path) -> usize {
    std::fs::read_to_string(path)
        .expect("read cache")
        .lines()
        .filter(|l| !l.is_empty())
        .count()
}

/// Every string literal that follows `predicate` in the Turtle `text`, `"..."` or
/// `"""..."""`, with the escapes `\n`, `\t`, `\"` and `\\` undone.
pub fn turtle_literals(text: &str, predicate: &str) -> Vec<String> {
    let mut literals = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(predicate) {
        rest = rest[at + predicate.len()..].trim_start();
        let (quote, body) = if let Some(body) = rest.strip_prefix("\"\"\"") {
            ("\"\"\"", body)
        } else if let Some(body) = rest.strip_prefix('"') {
            ("\"", body)
        } else {
            continue;
        };
        let mut value = String::new();
        let mut chars = body.char_indices();
        let mut end = body.len();
        while let Some((i, c)) = chars.next() {
            if c == '\\' {
                match chars.next().map(|(_, e)| e) {
                    Some('n') => value.push('\n'),
                    Some('t') => value.push('\t'),
                    Some('r') => value.push('\r'),
                    Some(other) => value.push(other),
                    None => {}
                }
            } else if body[i..].starts_with(quote) {
                end = i + quote.len();
                break;
            } else {
                value.push(c);
            }
        }
        literals.push(value);
        rest = &body[end.min(body.len())..];
    }
    literals
}

/// AC7's forbidden strings, read from `bench/acme/`: the question texts and gold queries, the
/// reference ontology's comments, its labels that do not occur (ASCII case ignored) in the
/// ACME DDL or in `allowed`, and the R2RML mapping's templates and table names.
pub fn acme_forbidden(allowed: &str) -> Vec<String> {
    let read = |path: &str| std::fs::read_to_string(root().join(path)).expect("read bench file");
    let questions = read("bench/acme/investigation/acme-benchmark.ttl");
    let ontology = read("bench/acme/ontology/insurance.ttl");
    let mapping = read("bench/acme/data/data.world_P&C_Insurance_Ontology_V1.r2rml");
    let known = format!(
        "{}\n{allowed}",
        std::fs::read_to_string(acme_ddl()).expect("read DDL")
    )
    .to_ascii_lowercase();
    let mut forbidden = Vec::new();
    forbidden.extend(turtle_literals(&questions, "QandA:prompt"));
    forbidden.extend(turtle_literals(&questions, "QandA:queryText"));
    forbidden.extend(turtle_literals(&ontology, "rdfs:comment"));
    forbidden.extend(
        turtle_literals(&ontology, "rdfs:label")
            .into_iter()
            .filter(|l| !known.contains(&l.to_ascii_lowercase())),
    );
    forbidden.extend(turtle_literals(&mapping, "rr:template"));
    forbidden.extend(turtle_literals(&mapping, "rr:tableName"));
    forbidden.retain(|s| !s.trim().is_empty());
    forbidden.sort();
    forbidden.dedup();
    forbidden
}
