//! Helpers and test executors shared by the integration tests.

#![allow(dead_code)]

use async_trait::async_trait;
use dag_agent::config::NodeSpec;
use dag_agent::engine::{NodeError, NodeExecutor, NodeResponse};
use dag_agent::state::RunContext;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tempfile::TempDir;

/// Copies `bench/acme/` into a fresh temporary `bench/` directory and returns it.
pub fn copy_bench() -> TempDir {
    let temp = tempfile::tempdir().expect("temp dir");
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("bench")
        .join("acme");
    copy_dir(&source, &temp.path().join("acme"));
    temp
}

/// Copies `bench/acme/` and `bench/generated/` into a fresh temporary `bench/` directory.
pub fn copy_bench_with_generated() -> TempDir {
    let temp = copy_bench();
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("bench")
        .join("generated");
    copy_dir(&source, &temp.path().join("generated"));
    temp
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("create dir");
    for entry in std::fs::read_dir(from).expect("read dir") {
        let entry = entry.expect("dir entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("file type").is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).expect("copy file");
        }
    }
}

/// Counts calls and answers each from a map of question text to reply, else `default`.
#[derive(Clone)]
pub struct CountingExecutor {
    calls: Arc<AtomicUsize>,
    replies: Arc<HashMap<String, String>>,
    default: String,
}

impl CountingExecutor {
    /// An executor answering from `replies`, else with `default`.
    pub fn new(replies: HashMap<String, String>, default: &str) -> Self {
        Self {
            calls: Arc::new(AtomicUsize::new(0)),
            replies: Arc::new(replies),
            default: default.to_owned(),
        }
    }

    /// Calls made so far, by this executor and its clones.
    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl NodeExecutor for CountingExecutor {
    async fn execute(
        &self,
        _spec: &NodeSpec,
        inputs: &HashMap<String, String>,
        _ctx: &RunContext,
    ) -> Result<NodeResponse, NodeError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let question = inputs.get("question").cloned().unwrap_or_default();
        Ok(NodeResponse::new(
            self.replies
                .get(&question)
                .cloned()
                .unwrap_or_else(|| self.default.clone()),
        ))
    }
}

/// Returns `error` on call `on_call` (1-based), or on every call when `None`; otherwise
/// answers like `inner`. Counts calls.
#[derive(Clone)]
pub struct FailingExecutor {
    calls: Arc<AtomicUsize>,
    on_call: Option<usize>,
    error: NodeError,
    inner: CountingExecutor,
}

impl FailingExecutor {
    /// Fails on every call with `error`.
    pub fn always(error: NodeError) -> Self {
        Self::on_call(None, error)
    }

    /// Fails on call `on_call` (1-based) with `error`, or on every call when `None`.
    pub fn on_call(on_call: Option<usize>, error: NodeError) -> Self {
        Self {
            calls: Arc::new(AtomicUsize::new(0)),
            on_call,
            error,
            inner: CountingExecutor::new(HashMap::new(), "```sql\nSELECT 1\n```"),
        }
    }

    /// Fails on call `on_call` with `error`; answers every other call like `inner`.
    pub fn with_inner(on_call: usize, error: NodeError, inner: CountingExecutor) -> Self {
        Self {
            calls: Arc::new(AtomicUsize::new(0)),
            on_call: Some(on_call),
            error,
            inner,
        }
    }

    /// Calls made so far.
    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl NodeExecutor for FailingExecutor {
    async fn execute(
        &self,
        spec: &NodeSpec,
        inputs: &HashMap<String, String>,
        ctx: &RunContext,
    ) -> Result<NodeResponse, NodeError> {
        let call = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
        match self.on_call {
            None => Err(self.error.clone()),
            Some(k) if k == call => Err(self.error.clone()),
            Some(_) => self.inner.execute(spec, inputs, ctx).await,
        }
    }
}

/// Replies for every question: the first scoring query in a fenced block for even-numbered
/// questions, prose for odd ones.
pub fn mock_replies(acme: &Path) -> HashMap<String, String> {
    use ontoform::bench::{load_overrides, load_questions, scoring_queries};
    let questions = load_questions(acme).expect("questions");
    let overrides = load_overrides(acme, &questions).expect("overrides");
    questions
        .iter()
        .enumerate()
        .map(|(index, q)| {
            let reply = if index % 2 == 0 {
                format!("```sql\n{}\n```", scoring_queries(q, &overrides)[0].sql)
            } else {
                "I cannot answer that.".to_owned()
            };
            (q.prompt.clone(), reply)
        })
        .collect()
}

/// Copies the fixture caches into `bench`'s `cache/` directory.
pub fn copy_fixture_cache(bench: &Path) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("harness")
        .join("cache");
    copy_dir(&source, &bench.join("cache"));
}
