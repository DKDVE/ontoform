//! Running one arm: per-run caches (X1), replay-only by default, cut-off replies recorded in
//! the cache (P2), and `run.toml` (spec 00, How, "Runs and caches").

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use dag_agent::config::NodeSpec;
use dag_agent::engine::{NodeError, NodeExecutor, NodeResponse};
use dag_agent::replay::{CacheEntry, CachedExecutor, ResponseCache};
use dag_agent::state::RunContext;
use serde::{Deserialize, Serialize};

use super::clock::PinnedClock;
use super::data::{sha256_hex, verify_checksums};
use super::db::{Database, QueryError, QueryLimits};
use super::error::BenchError;
use super::extract::{judge_reply, InvalidReason, Outcome, CUT_OFF_MARKER};
use super::overrides::{gold_results, load_overrides};
use super::prompt::{
    check_model, context_bytes, node_inputs, node_spec, run_context, Arm, DEFAULT_CONTEXT_LIMIT,
    MAX_TOKENS, NODE_ID, PREAMBLE,
};
use super::questions::{load_questions, Quadrant};

/// The default number of runs per question (00.6).
pub const DEFAULT_RUNS: u32 = 5;
/// Name of the file holding an arm's configuration, in its cache directory.
pub const RUN_TOML: &str = "run.toml";
/// The temperature setting recorded with the results: dag-agent 0.1.1 sends none.
pub const TEMPERATURE: &str = "not set (provider default; dag-agent 0.1.1 sends none)";
/// rig's message for a reply that hit `max_tokens` before any text, copied from rig 0.47.2
/// (`FinishReason::Length.no_answer_message()`); a unit test pins it.
pub const RIG_LENGTH_NO_ANSWER: &str = "the model produced no answer and stopped with \
finish_reason=Length; the turn ran out of output budget before producing one — raise \
max_tokens for this request";
/// Start of dag-agent's message for a reply cut off at `max_tokens`.
pub const DAG_AGENT_CUT_OFF_PREFIX: &str = "reply was cut off at ";

/// Which arm, question and run a call is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    /// The arm.
    pub arm: Arm,
    /// The question ID.
    pub question: String,
    /// The run number, from 1.
    pub run: u32,
}

/// Makes the executor behind the cache for one call: the live executor with `--record`,
/// [`ReplayOnly`] without, or a test executor.
pub type ExecutorFactory<'a> = &'a (dyn Fn(&Slot) -> Box<dyn NodeExecutor> + Sync);

/// The inner executor of a replay: fails every call, so a replay can never call a provider
/// or append to a committed cache.
#[derive(Debug, Clone)]
pub struct ReplayOnly {
    slot: Slot,
}

impl ReplayOnly {
    /// A replay-only executor for `slot`.
    pub fn new(slot: Slot) -> Self {
        Self { slot }
    }
}

#[async_trait]
impl NodeExecutor for ReplayOnly {
    async fn execute(
        &self,
        _spec: &NodeSpec,
        _inputs: &HashMap<String, String>,
        _ctx: &RunContext,
    ) -> Result<NodeResponse, NodeError> {
        Err(NodeError::ValidationError(format!(
            "cache miss in replay mode: arm `{}`, question `{}`, run {:02}",
            self.slot.arm, self.slot.question, self.slot.run
        )))
    }
}

/// Wraps the live executor inside `CachedExecutor` and turns a reply cut off at `max_tokens`
/// into a cached marker response (P2).
pub struct RecordCutOff {
    inner: Box<dyn NodeExecutor>,
}

impl RecordCutOff {
    /// Wraps `inner`.
    pub fn new(inner: Box<dyn NodeExecutor>) -> Self {
        Self { inner }
    }
}

#[async_trait]
impl NodeExecutor for RecordCutOff {
    /// Runs `inner`. dag-agent's and rig's cut-off errors become `Ok` with [`CUT_OFF_MARKER`]
    /// followed by the message; a live reply that itself starts with the marker is a
    /// [`NodeError::ValidationError`], so it is never cached. Other errors pass through.
    async fn execute(
        &self,
        spec: &NodeSpec,
        inputs: &HashMap<String, String>,
        ctx: &RunContext,
    ) -> Result<NodeResponse, NodeError> {
        match self.inner.execute(spec, inputs, ctx).await {
            Ok(response) if response.output.starts_with(CUT_OFF_MARKER) => {
                Err(NodeError::ValidationError(
                    "the reply starts with ontoform's cut-off marker".into(),
                ))
            }
            Ok(response) => Ok(response),
            Err(NodeError::BudgetExhausted(message))
                if message.starts_with(DAG_AGENT_CUT_OFF_PREFIX)
                    || message == RIG_LENGTH_NO_ANSWER =>
            {
                Ok(NodeResponse::new(format!("{CUT_OFF_MARKER}{message}")))
            }
            Err(error) => Err(error),
        }
    }
}

/// The configuration that decides every score, stored in the arm's cache directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunToml {
    /// The exact model string.
    pub model: String,
    /// Runs per question.
    pub runs: u32,
    /// The node ID.
    pub node_id: String,
    /// SHA-256 of the preamble.
    pub preamble_hash: String,
    /// `max_tokens`.
    pub max_tokens: u32,
    /// The SQLite instruction limit (P1).
    pub query_instruction_limit: u64,
    /// The linked SQLite version.
    pub sqlite_version: String,
    /// The date SQLite's "now" is pinned to, `YYYY-MM-DD` at midnight UTC: the day the cache
    /// was started (build decision B2). Optional only so that a `run.toml` without it gets a
    /// clear refusal instead of a parse error.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clock: Option<String>,
    /// The provider's temperature setting.
    pub temperature: String,
    /// The ontoform version that recorded; recorded only, never refused.
    pub ontoform_version: String,
}

/// How to run an arm.
#[derive(Debug, Clone)]
pub struct RunConfig {
    /// The arm.
    pub arm: Arm,
    /// The `bench/` directory.
    pub bench_dir: PathBuf,
    /// Allow live calls on a cache miss (`--record`).
    pub record: bool,
    /// `--model`, if given.
    pub model: Option<String>,
    /// `--runs`, if given.
    pub runs: Option<u32>,
    /// `--query-instruction-limit`, if given.
    pub query_instruction_limit: Option<u64>,
    /// The context limit in bytes (00.15).
    pub context_limit: usize,
    /// The wall-clock safety net (P1); 30 s except in tests.
    pub wall_clock_net: Duration,
}

impl RunConfig {
    /// A replay of `arm` from `bench_dir` with the defaults.
    pub fn new(arm: Arm, bench_dir: impl Into<PathBuf>) -> Self {
        Self {
            arm,
            bench_dir: bench_dir.into(),
            record: false,
            model: None,
            runs: None,
            query_instruction_limit: None,
            context_limit: DEFAULT_CONTEXT_LIMIT,
            wall_clock_net: QueryLimits::WALL_CLOCK_NET,
        }
    }

    /// The arm's cache directory, `bench/cache/<arm>`.
    pub fn cache_dir(&self) -> PathBuf {
        self.bench_dir.join("cache").join(self.arm.as_str())
    }

    /// The cache file of one run, `bench/cache/<arm>/<question>/run-NN.jsonl`.
    pub fn cache_file(&self, question: &str, run: u32) -> PathBuf {
        self.cache_dir()
            .join(question)
            .join(format!("run-{run:02}.jsonl"))
    }
}

/// One question's replies.
#[derive(Debug, Clone, PartialEq)]
pub struct QuestionResult {
    /// The question ID.
    pub id: String,
    /// Its quadrant.
    pub quadrant: Quadrant,
    /// The outcome of each run, in run order.
    pub outcomes: Vec<Outcome>,
    /// Whether a gold query of the question is overridden.
    pub overridden: bool,
}

/// Everything the report is rendered from.
#[derive(Debug, Clone, PartialEq)]
pub struct ArmResult {
    /// The arm.
    pub arm: Arm,
    /// The configuration every reply was recorded with.
    pub run: RunToml,
    /// The cache directory relative to the bench directory's parent, e.g. `bench/cache/schema`.
    pub cache_dir: String,
    /// First and last recording date, `YYYY-MM-DD`, from the entries' `ts`.
    pub recorded: (String, String),
    /// Per question, in file order.
    pub questions: Vec<QuestionResult>,
    /// Stems of the CSV files not loaded (00.13).
    pub unloaded_csv_files: Vec<String>,
    /// Columns where an empty field loaded as `''` (build decision B1).
    pub empty_text_columns: Vec<String>,
    /// Overridden questions with the reason of each override (00.9).
    pub overrides: Vec<(String, String)>,
    /// Questions whose prompt the file writes as several literals; the first is used.
    pub duplicated_prompts: Vec<String>,
}

impl ArmResult {
    /// Every `(question, run)` whose query passed the instruction limit.
    pub fn over_limit(&self) -> Vec<(String, u32)> {
        let mut list = Vec::new();
        for q in &self.questions {
            for (index, outcome) in q.outcomes.iter().enumerate() {
                if *outcome == Outcome::Invalid(InvalidReason::OverLimit) {
                    list.push((q.id.clone(), index as u32 + 1));
                }
            }
        }
        list
    }
}

/// Reads `run.toml` if it exists.
fn read_run_toml(path: &Path) -> Result<Option<RunToml>, BenchError> {
    match std::fs::read_to_string(path) {
        Ok(text) => toml::from_str(&text)
            .map(Some)
            .map_err(|e| BenchError::format(path, e.to_string())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(BenchError::io(path, e)),
    }
}

/// Writes `run.toml` through a temporary file and a rename.
fn write_run_toml(path: &Path, run: &RunToml) -> Result<(), BenchError> {
    let text = toml::to_string(run).map_err(|e| BenchError::Config(format!("run.toml: {e}")))?;
    let dir = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir).map_err(|e| BenchError::io(dir, e))?;
    let temp = dir.join(format!("{RUN_TOML}.tmp"));
    std::fs::write(&temp, text).map_err(|e| BenchError::io(&temp, e))?;
    std::fs::rename(&temp, path).map_err(|e| BenchError::io(path, e))
}

/// Whether `dir` holds any `.jsonl` file, at any depth.
fn has_cache_files(dir: &Path) -> Result<bool, BenchError> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(BenchError::io(dir, e)),
    };
    for entry in entries {
        let path = entry.map_err(|e| BenchError::io(dir, e))?.path();
        if path.is_dir() {
            if has_cache_files(&path)? {
                return Ok(true);
            }
        } else if path.extension().and_then(|e| e.to_str()) == Some("jsonl") {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The pinned clock `run.toml` records (B2).
fn run_clock(run: &RunToml) -> Result<PinnedClock, BenchError> {
    let date = run.clock.as_deref().ok_or_else(|| {
        BenchError::Config(format!(
            "{RUN_TOML} has no `clock`: add the date the cache was recorded, as \
             clock = \"YYYY-MM-DD\" (build decision B2)"
        ))
    })?;
    PinnedClock::from_date(date)
}

/// The configuration the run uses: from `run.toml` when it exists, checked against the flags
/// and the build; otherwise from the flags (record only).
fn resolve_run(config: &RunConfig, existing: Option<RunToml>) -> Result<RunToml, BenchError> {
    let preamble_hash = sha256_hex(PREAMBLE.as_bytes());
    let sqlite_version = rusqlite::version().to_owned();
    let Some(run) = existing else {
        if !config.record {
            return Err(BenchError::Config(format!(
                "nothing recorded: `{}` has no {RUN_TOML}; record with --record",
                config.cache_dir().display()
            )));
        }
        let model = config.model.clone().ok_or_else(|| {
            BenchError::Config("--record needs --model openai:<exact-version>".into())
        })?;
        check_model(&model)?;
        return Ok(RunToml {
            model,
            runs: config.runs.unwrap_or(DEFAULT_RUNS),
            node_id: NODE_ID.to_owned(),
            preamble_hash,
            max_tokens: MAX_TOKENS,
            query_instruction_limit: config
                .query_instruction_limit
                .unwrap_or(QueryLimits::DEFAULT_INSTRUCTIONS),
            sqlite_version,
            clock: Some(PinnedClock::today().to_string()),
            temperature: TEMPERATURE.to_owned(),
            ontoform_version: env!("CARGO_PKG_VERSION").to_owned(),
        });
    };
    check_model(&run.model)?;
    if let Some(model) = &config.model {
        check_model(model)?;
    }
    let differs = |field: &str, given: String, recorded: String| {
        BenchError::Config(format!(
            "{field} {given} differs from {recorded} in {RUN_TOML}"
        ))
    };
    if let Some(model) = config.model.as_ref().filter(|m| **m != run.model) {
        return Err(differs("--model", model.clone(), run.model.clone()));
    }
    if let Some(runs) = config.runs.filter(|r| *r != run.runs) {
        return Err(differs("--runs", runs.to_string(), run.runs.to_string()));
    }
    if let Some(limit) = config
        .query_instruction_limit
        .filter(|l| *l != run.query_instruction_limit)
    {
        return Err(differs(
            "--query-instruction-limit",
            limit.to_string(),
            run.query_instruction_limit.to_string(),
        ));
    }
    if run.node_id != NODE_ID {
        return Err(differs("node ID", NODE_ID.into(), run.node_id.clone()));
    }
    if run.preamble_hash != preamble_hash {
        return Err(differs(
            "preamble hash",
            preamble_hash,
            run.preamble_hash.clone(),
        ));
    }
    if run.max_tokens != MAX_TOKENS {
        return Err(differs(
            "max_tokens",
            MAX_TOKENS.to_string(),
            run.max_tokens.to_string(),
        ));
    }
    if run.sqlite_version != sqlite_version {
        return Err(differs(
            "SQLite version",
            sqlite_version,
            run.sqlite_version.clone(),
        ));
    }
    Ok(run)
}

/// The `YYYY-MM-DD` dates of the entries of one cache file.
fn entry_dates(path: &Path) -> Result<Vec<String>, BenchError> {
    let bytes = std::fs::read(path).map_err(|e| BenchError::io(path, e))?;
    let mut dates = Vec::new();
    for line in bytes.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
        let entry = CacheEntry::from_json_line(line)
            .map_err(|e| BenchError::format(path, e.to_string()))?;
        dates.push(entry.ts.chars().take(10).collect());
    }
    Ok(dates)
}

/// Runs `config.arm` over every question and run, and returns what the report needs.
///
/// Checks run in this order, all before any call: vendored checksums, `run.toml` against the
/// flags and the build (or the model's alias check when recording afresh), gold queries, and
/// every question's context size. A recording writes `run.toml` before its first call. Calls
/// are sequential, one fresh `CachedExecutor` per cache file; the executor behind it comes from
/// `executor_factory`, wrapped in [`RecordCutOff`].
///
/// # Errors
///
/// A [`BenchError`]; [`BenchError::exit_code`] is 2 for a refusal before any call.
pub async fn run_arm(
    config: &RunConfig,
    executor_factory: ExecutorFactory<'_>,
) -> Result<ArmResult, BenchError> {
    let acme = config.bench_dir.join("acme");
    verify_checksums(&acme)?;

    let cache_dir = config.cache_dir();
    let run_toml_path = cache_dir.join(RUN_TOML);
    let existing = read_run_toml(&run_toml_path)?;
    if existing.is_none() && has_cache_files(&cache_dir)? {
        return Err(BenchError::CacheWithoutRunToml { dir: cache_dir });
    }
    let fresh = existing.is_none();
    let run = resolve_run(config, existing)?;
    let clock = run_clock(&run)?;
    let limits = QueryLimits {
        instructions: run.query_instruction_limit,
        wall_clock: config.wall_clock_net,
    };

    let questions = load_questions(&acme)?;
    let overrides = load_overrides(&acme, &questions)?;
    let db = Database::load(&acme, clock)?;
    let gold = gold_results(&db, &questions, &overrides, &limits)?;

    let spec = node_spec(&run.model);
    let context = match config.arm {
        Arm::Schema => db.ddl(),
    };
    let inputs: Vec<HashMap<String, String>> = questions
        .iter()
        .map(|q| node_inputs(context, &q.prompt))
        .collect();
    for (question, inputs) in questions.iter().zip(&inputs) {
        let bytes = context_bytes(&spec, inputs)?;
        if bytes > config.context_limit {
            return Err(BenchError::ContextTooLarge {
                arm: config.arm.to_string(),
                question: question.id.clone(),
                bytes,
                limit: config.context_limit,
            });
        }
    }

    if fresh {
        write_run_toml(&run_toml_path, &run)?;
    }

    let ctx = run_context();
    let mut results = Vec::with_capacity(questions.len());
    let mut dates: Vec<String> = Vec::new();
    for ((question, inputs), gold) in questions.iter().zip(&inputs).zip(&gold) {
        let mut outcomes = Vec::new();
        for run_number in 1..=run.runs {
            let slot = Slot {
                arm: config.arm,
                question: question.id.clone(),
                run: run_number,
            };
            let path = config.cache_file(&question.id, run_number);
            if !config.record && !path.is_file() {
                return Err(BenchError::ReplayMiss {
                    arm: config.arm.to_string(),
                    question: question.id.clone(),
                    run: run_number,
                });
            }
            let executor = CachedExecutor::new(
                Box::new(RecordCutOff::new(executor_factory(&slot))),
                ResponseCache::new(path.clone()),
            );
            let reply = executor
                .execute(&spec, inputs, &ctx)
                .await
                .map_err(|source| BenchError::CallFailed {
                    arm: config.arm.to_string(),
                    question: question.id.clone(),
                    run: run_number,
                    source,
                })?;
            let outcome = judge_reply(&reply.output, &db, gold, &limits).map_err(|e| match e {
                QueryError::NetFired => BenchError::WallClock {
                    what: format!(
                        "arm `{}`, question `{}`, run {run_number:02}",
                        config.arm, question.id
                    ),
                    seconds: limits.wall_clock.as_secs(),
                },
                QueryError::Bench(e) => e,
            })?;
            outcomes.push(outcome);
            dates.extend(entry_dates(&path)?);
        }
        results.push(QuestionResult {
            id: question.id.clone(),
            quadrant: question.quadrant,
            outcomes,
            overridden: overrides.iter().any(|o| o.question == question.id),
        });
    }
    dates.sort();
    let recorded = (
        dates.first().cloned().unwrap_or_default(),
        dates.last().cloned().unwrap_or_default(),
    );
    Ok(ArmResult {
        arm: config.arm,
        run,
        cache_dir: format!("bench/cache/{}", config.arm),
        recorded,
        questions: results,
        unloaded_csv_files: db.unloaded_csv_files().to_vec(),
        empty_text_columns: db.empty_text_columns().to_vec(),
        duplicated_prompts: questions
            .iter()
            .filter(|q| q.duplicated_prompt)
            .map(|q| q.id.clone())
            .collect(),
        overrides: overrides
            .iter()
            .map(|o| (o.question.clone(), o.reason.clone()))
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rig_length_message_is_pinned() {
        assert_eq!(
            RIG_LENGTH_NO_ANSWER,
            rig::completion::FinishReason::Length.no_answer_message()
        );
    }
}
