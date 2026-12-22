//! The ACME Insurance benchmark harness (spec 00): loads the vendored data into SQLite, asks
//! a model every benchmark question through dag-agent's response cache, scores its SQL and
//! renders the report.

mod clock;
mod data;
mod db;
mod error;
mod extract;
mod overrides;
mod prompt;
mod questions;
mod report;
mod run;
mod score;
mod stats;

pub use clock::PinnedClock;
pub use data::{verify_checksums, CHECKSUM_FILE};
pub use db::{
    Database, QueryConnection, QueryError, QueryLimits, QueryOutcome, ResultSet, Value, DATA_DIR,
    DDL_PATH, PROGRESS_STEP,
};
pub use error::{BenchError, ChecksumProblem};
pub use extract::{
    extract_sql, judge_reply, InvalidReason, NoAnswerReason, Outcome, CUT_OFF_MARKER,
};
pub use overrides::{
    gold_results, load_overrides, load_reviewed, scoring_queries, GoldResult, Override, Reviewed,
    ScoringQuery, OVERRIDES_PATH,
};
pub use prompt::{
    check_model, context_bytes, node_inputs, node_spec, run_context, Arm, DEFAULT_CONTEXT_LIMIT,
    MAX_TOKENS, NODE_ID, PREAMBLE, TIMEOUT_MS,
};
pub use questions::{load_questions, GoldQuery, Quadrant, Question, QUESTIONS_PATH};
pub use report::render_report;
pub use run::{
    run_arm, ArmResult, ExecutorFactory, QuestionResult, RecordCutOff, ReplayOnly, RunConfig,
    RunToml, Slot, DAG_AGENT_CUT_OFF_PREFIX, DEFAULT_RUNS, RIG_LENGTH_NO_ANSWER, RUN_TOML,
    TEMPERATURE,
};
pub use score::{is_ordered, results_equal, score, values_equal, RELATIVE_TOLERANCE};
pub use stats::{bootstrap_ci, Interval, SplitMix64, BOOTSTRAP_RESAMPLES, BOOTSTRAP_SEED};
