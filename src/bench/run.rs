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

use super::arms::{arm_input, ArmInput, ArmInputSummary};
use super::clock::PinnedClock;
use super::data::verify_checksums;
use super::db::{Database, QueryError, QueryLimits};
use super::error::BenchError;
use super::extract::{judge_reply, InvalidReason, Outcome, CUT_OFF_MARKER};
use super::overrides::{gold_results, load_overrides};
use super::prompt::{
    check_model, context_bytes, node_inputs, node_spec, run_context, Arm, DEFAULT_CONTEXT_LIMIT,
    MAX_TOKENS, NODE_ID, PREAMBLE,
};
use super::questions::{load_questions, Quadrant};
use crate::hash::sha256_hex;
pub use crate::model_name::TEMPERATURE;

/// The default number of runs per question (00.6).
pub const DEFAULT_RUNS: u32 = 5;
/// Name of the file holding an arm's configuration, in its cache directory.
pub const RUN_TOML: &str = "run.toml";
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
    /// The SHA-256 of the arm's input (spec 03, plan decision D3): of the whole draft for
    /// `generated`, of the context for `reference`; absent for `schema`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_sha256: Option<String>,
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

/// How to run several arms in one go (spec 03): [`RunConfig`] with a list of arms.
#[derive(Debug, Clone)]
pub struct EvalConfig {
    /// The arms; run in [`Arm::ALL`] order whatever the order here.
    pub arms: Vec<Arm>,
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
    /// The context limit in bytes (03.8).
    pub context_limit: usize,
    /// The wall-clock safety net (P1); 30 s except in tests.
    pub wall_clock_net: Duration,
}

impl EvalConfig {
    /// A replay of `arms` from `bench_dir` with the defaults.
    pub fn new(arms: Vec<Arm>, bench_dir: impl Into<PathBuf>) -> Self {
        Self {
            arms,
            bench_dir: bench_dir.into(),
            record: false,
            model: None,
            runs: None,
            query_instruction_limit: None,
            context_limit: DEFAULT_CONTEXT_LIMIT,
            wall_clock_net: QueryLimits::WALL_CLOCK_NET,
        }
    }

    /// `arm`'s cache directory, `bench/cache/<arm>`.
    pub fn cache_dir(&self, arm: Arm) -> PathBuf {
        self.bench_dir.join("cache").join(arm.as_str())
    }

    /// The cache file of one run, `bench/cache/<arm>/<question>/run-NN.jsonl`.
    pub fn cache_file(&self, arm: Arm, question: &str, run: u32) -> PathBuf {
        self.cache_dir(arm)
            .join(question)
            .join(format!("run-{run:02}.jsonl"))
    }

    /// The selected arms in [`Arm::ALL`] order, each once.
    fn selected(&self) -> Vec<Arm> {
        Arm::ALL
            .into_iter()
            .filter(|a| self.arms.contains(a))
            .collect()
    }
}

impl From<&RunConfig> for EvalConfig {
    fn from(config: &RunConfig) -> Self {
        Self {
            arms: vec![config.arm],
            bench_dir: config.bench_dir.clone(),
            record: config.record,
            model: config.model.clone(),
            runs: config.runs,
            query_instruction_limit: config.query_instruction_limit,
            context_limit: config.context_limit,
            wall_clock_net: config.wall_clock_net,
        }
    }
}

/// The results of every arm of one `eval` run, in [`Arm::ALL`] order.
#[derive(Debug, Clone, PartialEq)]
pub struct EvalResult {
    /// One result per selected arm.
    pub arms: Vec<ArmResult>,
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
    /// Bytes of the arm's `context` value (spec 03, 03.5).
    pub context_bytes: usize,
    /// The largest preamble plus user message over the questions: what the context limit is
    /// checked against (X3).
    pub largest_prompt_bytes: usize,
    /// The arm's input, without its context text.
    pub input: ArmInputSummary,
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

/// The flags `run.toml`'s values must match: `--model`, `--runs` and
/// `--query-instruction-limit`. `source` names where the recorded values come from.
fn check_flags(config: &EvalConfig, run: &RunToml, source: &str) -> Result<(), BenchError> {
    let differs = |field: &str, given: String, recorded: String| {
        BenchError::Config(format!(
            "{field} {given} differs from {recorded} in {source}"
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
    Ok(())
}

/// Another arm's configuration a fresh arm copies (spec 03, plan decision D2).
struct Template<'a> {
    run: &'a RunToml,
    /// Where it comes from, for error messages.
    source: String,
}

/// The configuration an arm uses: from its `run.toml` when it exists, checked against the
/// flags and the build. Otherwise (record only) a fresh one: copied from `template`, another
/// arm's, when there is one (D2), else from the flags.
fn resolve_run(
    config: &EvalConfig,
    cache_dir: &Path,
    existing: Option<RunToml>,
    template: Option<&Template<'_>>,
) -> Result<RunToml, BenchError> {
    let preamble_hash = sha256_hex(PREAMBLE.as_bytes());
    let sqlite_version = rusqlite::version().to_owned();
    let Some(run) = existing else {
        if !config.record {
            return Err(BenchError::Config(format!(
                "nothing recorded: `{}` has no {RUN_TOML}; record with --record",
                cache_dir.display()
            )));
        }
        if let Some(template) = template {
            if let Some(model) = &config.model {
                check_model(model)?;
            }
            check_model(&template.run.model)?;
            check_flags(config, template.run, &template.source)?;
            let run = RunToml {
                model: template.run.model.clone(),
                runs: template.run.runs,
                node_id: NODE_ID.to_owned(),
                preamble_hash,
                max_tokens: MAX_TOKENS,
                query_instruction_limit: template.run.query_instruction_limit,
                sqlite_version,
                clock: template.run.clock.clone(),
                temperature: TEMPERATURE.to_owned(),
                ontoform_version: env!("CARGO_PKG_VERSION").to_owned(),
                input_sha256: None,
            };
            // The fields taken from this build must agree with the copied arm's (D2), or the
            // new run.toml would disagree with it after live calls were paid for.
            if let Some(field) = disagreement(template.run, &run) {
                return Err(BenchError::ArmsDisagree {
                    first: template.source.clone(),
                    second: cache_dir.join(RUN_TOML).display().to_string(),
                    field: field.to_owned(),
                });
            }
            return Ok(run);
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
            input_sha256: None,
        });
    };
    check_model(&run.model)?;
    if let Some(model) = &config.model {
        check_model(model)?;
    }
    check_flags(config, &run, RUN_TOML)?;
    let differs = |field: &str, given: String, recorded: String| {
        BenchError::Config(format!(
            "{field} {given} differs from {recorded} in {RUN_TOML}"
        ))
    };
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

/// The first field of D2 on which `a` and `b` disagree, if any.
fn disagreement(a: &RunToml, b: &RunToml) -> Option<&'static str> {
    let fields: [(&'static str, bool); 9] = [
        ("model", a.model == b.model),
        ("runs", a.runs == b.runs),
        ("node_id", a.node_id == b.node_id),
        ("preamble_hash", a.preamble_hash == b.preamble_hash),
        ("max_tokens", a.max_tokens == b.max_tokens),
        (
            "query_instruction_limit",
            a.query_instruction_limit == b.query_instruction_limit,
        ),
        ("sqlite_version", a.sqlite_version == b.sqlite_version),
        ("clock", a.clock == b.clock),
        ("temperature", a.temperature == b.temperature),
    ];
    fields.into_iter().find(|(_, same)| !same).map(|(f, _)| f)
}

/// An arm's existing `run.toml`, if any, with its path.
struct Recorded {
    arm: Arm,
    path: PathBuf,
    run: Option<RunToml>,
}

/// D2: every pair of existing `run.toml` files of which at least one arm is selected must
/// agree on every shared field.
fn check_agreement(recorded: &[Recorded], selected: &[Arm]) -> Result<(), BenchError> {
    for (i, a) in recorded.iter().enumerate() {
        for b in &recorded[i + 1..] {
            if !selected.contains(&a.arm) && !selected.contains(&b.arm) {
                continue;
            }
            let (Some(run_a), Some(run_b)) = (&a.run, &b.run) else {
                continue;
            };
            if let Some(field) = disagreement(run_a, run_b) {
                return Err(BenchError::ArmsDisagree {
                    first: a.path.display().to_string(),
                    second: b.path.display().to_string(),
                    field: field.to_owned(),
                });
            }
        }
    }
    Ok(())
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

/// Runs `config.arm` over every question and run, and returns what the report needs: a
/// [`run_eval`] over one arm.
///
/// # Errors
///
/// A [`BenchError`]; [`BenchError::exit_code`] is 2 for a refusal before any call.
pub async fn run_arm(
    config: &RunConfig,
    executor_factory: ExecutorFactory<'_>,
) -> Result<ArmResult, BenchError> {
    let mut result = run_eval(&EvalConfig::from(config), executor_factory).await?;
    result
        .arms
        .pop()
        .ok_or_else(|| BenchError::Config("no arm ran".into()))
}

/// One arm ready to be asked: its configuration, input and per-question node inputs.
struct Prepared {
    arm: Arm,
    run: RunToml,
    fresh: bool,
    input: ArmInput,
    inputs: Vec<HashMap<String, String>>,
    largest_prompt_bytes: usize,
}

/// Runs the selected arms over every question and run, and returns what the reports need.
///
/// Every refusal comes before the first call of any arm, in this order: vendored checksums;
/// cache files without `run.toml`, and disagreeing `run.toml` files (D2); each arm's
/// configuration against the flags and the build (or the model's alias check when recording
/// afresh); gold queries; each arm's input (the draft's header and `check`); every prompt's size
/// against the context limit (X3); each arm's input against the one it was recorded with (D3).
/// A recording writes each fresh arm's `run.toml` before the first call. Calls are sequential,
/// arm by arm in [`Arm::ALL`] order, one fresh `CachedExecutor` per cache file; the executor
/// behind it comes from `executor_factory`, wrapped in [`RecordCutOff`]. The first failed call
/// stops the run (03.10).
///
/// # Errors
///
/// A [`BenchError`]; [`BenchError::exit_code`] is 2 for a refusal before any call.
pub async fn run_eval(
    config: &EvalConfig,
    executor_factory: ExecutorFactory<'_>,
) -> Result<EvalResult, BenchError> {
    let arms = config.selected();
    if arms.is_empty() {
        return Err(BenchError::Config("no arm selected".into()));
    }
    let acme = config.bench_dir.join("acme");
    verify_checksums(&acme)?;

    // 1. Existing configurations.
    let mut recorded = Vec::with_capacity(Arm::ALL.len());
    for arm in Arm::ALL {
        let path = config.cache_dir(arm).join(RUN_TOML);
        let run = read_run_toml(&path)?;
        if run.is_none() && arms.contains(&arm) && has_cache_files(&config.cache_dir(arm))? {
            return Err(BenchError::CacheWithoutRunToml {
                dir: config.cache_dir(arm),
            });
        }
        recorded.push(Recorded { arm, path, run });
    }
    check_agreement(&recorded, &arms)?;

    // 2. Each selected arm's configuration (D2).
    let first_existing = recorded.iter().find_map(|r| {
        r.run.as_ref().map(|run| Template {
            run,
            source: r.path.display().to_string(),
        })
    });
    let any_fresh = arms
        .iter()
        .any(|arm| recorded.iter().any(|r| r.arm == *arm && r.run.is_none()));
    let shared_fresh = match (&first_existing, any_fresh) {
        (None, true) => Some(resolve_run(config, &config.cache_dir(arms[0]), None, None)?),
        _ => None,
    };
    let template = first_existing.or(shared_fresh.as_ref().map(|run| Template {
        run,
        source: "this run".to_owned(),
    }));
    let mut runs = Vec::with_capacity(arms.len());
    for arm in &arms {
        let existing = recorded
            .iter()
            .find(|r| r.arm == *arm)
            .and_then(|r| r.run.clone());
        let fresh = existing.is_none();
        let run = resolve_run(config, &config.cache_dir(*arm), existing, template.as_ref())?;
        let clock = run_clock(&run)?;
        runs.push((*arm, run, fresh, clock));
    }
    let (_, first_run, _, clock) = &runs[0];
    let limits = QueryLimits {
        instructions: first_run.query_instruction_limit,
        wall_clock: config.wall_clock_net,
    };

    // 3. Questions, database and gold results, once.
    let questions = load_questions(&acme)?;
    let overrides = load_overrides(&acme, &questions)?;
    let db = Database::load(&acme, *clock)?;
    let gold = gold_results(&db, &questions, &overrides, &limits)?;

    // 4. Inputs, sizes (X3), then pins (D3); all before any call.
    let mut built = Vec::with_capacity(runs.len());
    for (arm, run, fresh, _) in runs {
        let input = arm_input(arm, &config.bench_dir, db.ddl())?;
        built.push((arm, run, fresh, input));
    }
    let mut prepared = Vec::with_capacity(built.len());
    for (arm, run, fresh, input) in built {
        let spec = node_spec(&run.model);
        let inputs: Vec<HashMap<String, String>> = questions
            .iter()
            .map(|q| node_inputs(&input.context, &q.prompt))
            .collect();
        let mut largest = 0;
        for (question, inputs) in questions.iter().zip(&inputs) {
            let bytes = context_bytes(&spec, inputs)?;
            if bytes > config.context_limit {
                return Err(BenchError::ContextTooLarge {
                    arm: arm.to_string(),
                    question: question.id.clone(),
                    bytes,
                    limit: config.context_limit,
                });
            }
            largest = largest.max(bytes);
        }
        prepared.push(Prepared {
            arm,
            run,
            fresh,
            input,
            inputs,
            largest_prompt_bytes: largest,
        });
    }
    for arm in &mut prepared {
        if arm.arm == Arm::Schema {
            continue;
        }
        if arm.fresh {
            arm.run.input_sha256 = Some(arm.input.sha256.clone());
        } else if arm.run.input_sha256.as_deref() != Some(arm.input.sha256.as_str()) {
            return Err(BenchError::InputChanged {
                arm: arm.arm.to_string(),
            });
        }
    }

    // 5. Fresh arms' run.toml, before the first call.
    for arm in prepared.iter().filter(|a| a.fresh) {
        write_run_toml(&config.cache_dir(arm.arm).join(RUN_TOML), &arm.run)?;
    }

    // 6. The calls.
    let mut results = Vec::with_capacity(prepared.len());
    for arm in prepared {
        let (answers, recorded) = ask_arm(
            config,
            &arm,
            &questions,
            &gold,
            &db,
            &limits,
            executor_factory,
        )
        .await?;
        results.push(ArmResult {
            arm: arm.arm,
            cache_dir: format!("bench/cache/{}", arm.arm),
            recorded,
            questions: answers
                .into_iter()
                .zip(&questions)
                .map(|(outcomes, question)| QuestionResult {
                    id: question.id.clone(),
                    quadrant: question.quadrant,
                    outcomes,
                    overridden: overrides.iter().any(|o| o.question == question.id),
                })
                .collect(),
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
            context_bytes: arm.input.context.len(),
            largest_prompt_bytes: arm.largest_prompt_bytes,
            input: arm.input.into_summary(),
            run: arm.run,
        });
    }
    Ok(EvalResult { arms: results })
}

/// Asks one arm every question and run (item 00's loop): the outcomes per question, in run
/// order, and the first and last recording date.
async fn ask_arm(
    config: &EvalConfig,
    arm: &Prepared,
    questions: &[super::questions::Question],
    gold: &[Vec<super::overrides::GoldResult>],
    db: &Database,
    limits: &QueryLimits,
    executor_factory: ExecutorFactory<'_>,
) -> Result<(Vec<Vec<Outcome>>, (String, String)), BenchError> {
    let spec = node_spec(&arm.run.model);
    let ctx = run_context();
    let mut answers = Vec::with_capacity(questions.len());
    let mut dates: Vec<String> = Vec::new();
    for ((question, inputs), gold) in questions.iter().zip(&arm.inputs).zip(gold) {
        let mut outcomes = Vec::new();
        for run_number in 1..=arm.run.runs {
            let slot = Slot {
                arm: arm.arm,
                question: question.id.clone(),
                run: run_number,
            };
            let path = config.cache_file(arm.arm, &question.id, run_number);
            if !config.record && !path.is_file() {
                return Err(BenchError::ReplayMiss {
                    arm: arm.arm.to_string(),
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
                    arm: arm.arm.to_string(),
                    question: question.id.clone(),
                    run: run_number,
                    source,
                })?;
            let outcome = judge_reply(&reply.output, db, gold, limits).map_err(|e| match e {
                QueryError::NetFired => BenchError::WallClock {
                    what: format!(
                        "arm `{}`, question `{}`, run {run_number:02}",
                        arm.arm, question.id
                    ),
                    seconds: limits.wall_clock.as_secs(),
                },
                QueryError::Bench(e) => e,
            })?;
            outcomes.push(outcome);
            dates.extend(entry_dates(&path)?);
        }
        answers.push(outcomes);
    }
    dates.sort();
    let recorded = (
        dates.first().cloned().unwrap_or_default(),
        dates.last().cloned().unwrap_or_default(),
    );
    Ok((answers, recorded))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_toml() -> RunToml {
        RunToml {
            model: "openai:m-1".into(),
            runs: 5,
            node_id: NODE_ID.into(),
            preamble_hash: "p".into(),
            max_tokens: MAX_TOKENS,
            query_instruction_limit: 1,
            sqlite_version: "3".into(),
            clock: Some("2026-12-22".into()),
            temperature: TEMPERATURE.into(),
            ontoform_version: "0.0.0".into(),
            input_sha256: None,
        }
    }

    /// D2: disagreeing run.toml files name both files and the field; the ontoform version and
    /// the input hash are not compared; a pair with no selected arm is not checked.
    #[test]
    fn disagreeing_run_toml_files_are_named() {
        let recorded = |arm: Arm, run: RunToml| Recorded {
            arm,
            path: PathBuf::from(format!("cache/{arm}/run.toml")),
            run: Some(run),
        };
        let mut other = run_toml();
        other.ontoform_version = "9.9.9".into();
        other.input_sha256 = Some("x".into());
        let same = [
            recorded(Arm::Schema, run_toml()),
            recorded(Arm::Generated, other),
        ];
        assert!(check_agreement(&same, &Arm::ALL).is_ok());

        let mut other = run_toml();
        other.clock = Some("2026-12-25".into());
        let differ = [
            recorded(Arm::Schema, run_toml()),
            recorded(Arm::Reference, other),
        ];
        let error = check_agreement(&differ, &[Arm::Reference]).unwrap_err();
        match &error {
            BenchError::ArmsDisagree {
                first,
                second,
                field,
            } => {
                assert_eq!(first, "cache/schema/run.toml");
                assert_eq!(second, "cache/reference/run.toml");
                assert_eq!(field, "clock");
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(error.exit_code(), 2);
        assert!(check_agreement(&differ, &[Arm::Generated]).is_ok());
    }

    #[test]
    fn rig_length_message_is_pinned() {
        assert_eq!(
            RIG_LENGTH_NO_ANSWER,
            rig::completion::FinishReason::Length.no_answer_message()
        );
    }
}
