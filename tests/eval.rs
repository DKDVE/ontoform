//! Integration tests for `ontoform eval` (spec 03).

mod common;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use dag_agent::engine::{NodeError, NodeExecutor};
use dag_agent::nodes::user_message;
use ontoform::bench::{
    arm_input, context_bytes, load_questions, node_inputs, node_spec, run_context, run_eval,
    strip_draft_header, Arm, ArmDetail, BenchError, DraftSampling, EvalConfig, EvalResult, RunToml,
    Slot, DDL_PATH, DRAFT_PATH,
};
use sha2::{Digest, Sha256};
use tempfile::TempDir;

const MODEL: &str = "openai:mock-model-2026-12-25";

/// The repository's `bench/` directory.
fn bench_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("bench")
}

/// The vendored `bench/acme/` directory.
fn acme_dir() -> PathBuf {
    bench_dir().join("acme")
}

fn ddl() -> String {
    std::fs::read_to_string(acme_dir().join(DDL_PATH)).unwrap()
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A recording config over `arms` in a temp bench directory.
fn record_config(bench: &Path, arms: &[Arm], runs: Option<u32>) -> EvalConfig {
    let mut config = EvalConfig::new(arms.to_vec(), bench);
    config.record = true;
    config.model = Some(MODEL.to_owned());
    config.runs = runs;
    config
}

/// Runs `config` with a clone of `executor` behind every cache file.
async fn run_with<E>(config: &EvalConfig, executor: &E) -> Result<EvalResult, BenchError>
where
    E: NodeExecutor + Clone + 'static,
{
    let factory = |_: &Slot| -> Box<dyn NodeExecutor> { Box::new(executor.clone()) };
    run_eval(config, &factory).await
}

/// A replay of `arms` from `bench` that fails on any call; returns the result and the calls.
async fn replay(bench: &Path, arms: &[Arm]) -> (Result<EvalResult, BenchError>, usize) {
    let failing = common::FailingExecutor::always(NodeError::ProviderError("no call".into()));
    let result = run_with(&EvalConfig::new(arms.to_vec(), bench), &failing).await;
    (result, failing.calls())
}

/// A temp bench directory with `arms` mock-recorded, one run per question.
async fn mock_recording(arms: &[Arm]) -> TempDir {
    let temp = common::copy_bench_with_generated();
    let executor = common::CountingExecutor::new(common::mock_replies(&acme_dir()), "x");
    run_with(&record_config(temp.path(), arms, Some(1)), &executor)
        .await
        .unwrap();
    assert_eq!(executor.calls(), 44 * arms.len());
    temp
}

fn read_run_toml(bench: &Path, arm: Arm) -> RunToml {
    let path = bench.join("cache").join(arm.as_str()).join("run.toml");
    toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The user message dag-agent builds for `context` and `question`.
fn message(context: &str, question: &str) -> String {
    user_message(
        &node_spec(MODEL),
        &node_inputs(context, question),
        &run_context(),
    )
    .unwrap()
}

/// AC1: the three arms share model, template, scoring, run count and channel; only the context
/// differs. A fresh arm with other flags than an existing arm's is refused.
#[tokio::test]
async fn arms_differ_only_in_context() {
    let temp = mock_recording(&Arm::ALL).await;
    let runs: Vec<RunToml> = Arm::ALL
        .iter()
        .map(|a| read_run_toml(temp.path(), *a))
        .collect();
    for run in &runs[1..] {
        assert_eq!(run.model, runs[0].model);
        assert_eq!(run.runs, runs[0].runs);
        assert_eq!(run.node_id, runs[0].node_id);
        assert_eq!(run.preamble_hash, runs[0].preamble_hash);
        assert_eq!(run.max_tokens, runs[0].max_tokens);
        assert_eq!(run.query_instruction_limit, runs[0].query_instruction_limit);
        assert_eq!(run.sqlite_version, runs[0].sqlite_version);
        assert_eq!(run.clock, runs[0].clock);
        assert_eq!(run.temperature, runs[0].temperature);
    }
    assert_eq!(runs[0].input_sha256, None);
    assert!(runs[1].input_sha256.is_some() && runs[2].input_sha256.is_some());

    // Same node spec, same message once the context section is removed, no document.
    assert_eq!(node_spec(&runs[0].model), node_spec(&runs[2].model));
    assert!(run_context().document.is_none());
    let contexts: Vec<String> = Arm::ALL
        .iter()
        .map(|a| arm_input(*a, temp.path(), &ddl()).unwrap().context)
        .collect();
    for question in load_questions(&acme_dir()).unwrap() {
        let rest: Vec<String> = contexts
            .iter()
            .map(|c| {
                let m = message(c, &question.prompt);
                let prefix = format!("## context\n\n{c}");
                assert!(m.starts_with(&prefix));
                m[prefix.len()..].to_owned()
            })
            .collect();
        assert_eq!(rest[0], rest[1]);
        assert_eq!(rest[0], rest[2]);
    }

    // A fresh arm with flags other than the existing arm's: exit 2, no call.
    let temp = mock_recording(&[Arm::Schema]).await;
    for (model, runs) in [("openai:other-model-1", Some(1)), (MODEL, Some(2))] {
        let mut config = record_config(temp.path(), &[Arm::Generated], runs);
        config.model = Some(model.to_owned());
        let counting = common::CountingExecutor::new(HashMap::new(), "x");
        let error = run_with(&config, &counting).await.unwrap_err();
        assert_eq!(error.exit_code(), 2, "{error}");
        assert_eq!(counting.calls(), 0);
        assert!(!temp.path().join("cache/generated").exists());
    }
    // Without flags, the fresh arm copies the existing one's configuration (D2).
    let mut config = record_config(temp.path(), &[Arm::Generated], None);
    config.model = None;
    let counting = common::CountingExecutor::new(HashMap::new(), "x");
    run_with(&config, &counting).await.unwrap();
    assert_eq!(counting.calls(), 44);
    let schema = read_run_toml(temp.path(), Arm::Schema);
    let generated = read_run_toml(temp.path(), Arm::Generated);
    assert_eq!(
        (&generated.model, generated.runs, &generated.clock),
        (&schema.model, schema.runs, &schema.clock)
    );

    // Two disagreeing run.toml files refuse any run that includes either arm.
    let path = temp.path().join("cache/generated/run.toml");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replace("runs = 1", "runs = 2")).unwrap();
    let (result, calls) = replay(temp.path(), &[Arm::Schema]).await;
    let error = result.unwrap_err();
    assert!(
        matches!(&error, BenchError::ArmsDisagree { field, .. } if field == "runs"),
        "{error}"
    );
    assert_eq!(error.exit_code(), 2);
    assert_eq!(calls, 0);
}

/// AC6: the `generated` arm's input is the committed, checked draft; a changed draft is
/// refused before any call.
#[tokio::test]
async fn generated_arm_uses_checked_draft() {
    let draft_path = bench_dir().join(DRAFT_PATH);
    let draft = std::fs::read_to_string(&draft_path).unwrap();
    let header: Vec<&str> = draft.lines().take_while(|l| l.starts_with('#')).collect();
    assert_eq!(header.len(), 5);
    for prefix in [
        "# Draft ontology generated by `ontoform extract`.",
        "# ontoform-version: ",
        "# model: ",
        "# cache-sha256: ",
        "# sample-values: ",
    ] {
        assert!(header.iter().any(|l| l.starts_with(prefix)), "{prefix}");
    }
    let readme = std::fs::read_to_string(bench_dir().join("generated/README.md")).unwrap();
    assert!(readme.contains("commit") && readme.contains("`1d55b1d`"));

    // It passes `check` against the vendored DDL.
    let (parsed, schema) = ontoform::check::load(&draft_path, &acme_dir().join(DDL_PATH)).unwrap();
    let diagnostics = ontoform::check::check(&parsed, &schema);
    assert_eq!(ontoform::check::exit_code(&diagnostics, false), 0);

    // It replays from a temp bench directory that has no `tests/` tree.
    let temp = mock_recording(&[Arm::Generated]).await;
    assert!(!temp.path().join("tests").exists());
    let (result, calls) = replay(temp.path(), &[Arm::Generated]).await;
    let result = result.unwrap();
    assert_eq!(calls, 0);
    assert_eq!(result.arms[0].input.sha256, sha256(draft.as_bytes()));
    assert_eq!(
        read_run_toml(temp.path(), Arm::Generated).input_sha256,
        Some(sha256(draft.as_bytes()))
    );

    // A draft that fails `check`: exit 2, no call.
    let fresh = common::copy_bench_with_generated();
    std::fs::write(
        fresh.path().join(DRAFT_PATH),
        draft.replace("table = \"Claim\"\n", "table = \"No_Such_Table\"\n"),
    )
    .unwrap();
    let counting = common::CountingExecutor::new(HashMap::new(), "x");
    let error = run_with(
        &record_config(fresh.path(), &[Arm::Generated], Some(1)),
        &counting,
    )
    .await
    .unwrap_err();
    assert!(
        matches!(error, BenchError::DraftFailsCheck { .. }),
        "{error}"
    );
    assert_eq!(error.exit_code(), 2);
    assert_eq!(counting.calls(), 0);

    // After recording: a one-letter change in the description, a header-only change, or a
    // run.toml without `input_sha256` is refused before any call.
    let description = draft.replace(
        "description = \"Ontology describing claims,",
        "description = \"Ontology describing clains,",
    );
    assert_ne!(description, draft);
    let header_only = draft.replace("# cache-sha256: 0", "# cache-sha256: 1");
    assert_ne!(header_only, draft);
    assert_eq!(strip_draft_header(&header_only), strip_draft_header(&draft));
    for changed in [description, header_only] {
        std::fs::write(temp.path().join(DRAFT_PATH), &changed).unwrap();
        let (result, calls) = replay(temp.path(), &[Arm::Generated]).await;
        let error = result.unwrap_err();
        assert!(
            matches!(&error, BenchError::InputChanged { arm } if arm == "generated"),
            "{error}"
        );
        assert_eq!(error.exit_code(), 2);
        assert_eq!(calls, 0);
    }
    std::fs::write(temp.path().join(DRAFT_PATH), &draft).unwrap();
    replay(temp.path(), &[Arm::Generated]).await.0.unwrap();
    let run_toml = temp.path().join("cache/generated/run.toml");
    let text = std::fs::read_to_string(&run_toml).unwrap();
    let without: String = text
        .lines()
        .filter(|l| !l.starts_with("input_sha256"))
        .map(|l| format!("{l}\n"))
        .collect();
    assert_ne!(without, text);
    std::fs::write(&run_toml, without).unwrap();
    let (result, calls) = replay(temp.path(), &[Arm::Generated]).await;
    assert!(matches!(
        result.unwrap_err(),
        BenchError::InputChanged { .. }
    ));
    assert_eq!(calls, 0);
}

/// D1: the `generated` arm's context is the draft without its five header lines and the empty
/// line after them, byte for byte.
#[tokio::test]
async fn generated_context_strips_header() {
    let draft = std::fs::read_to_string(bench_dir().join(DRAFT_PATH)).unwrap();
    let input = arm_input(Arm::Generated, &bench_dir(), &ddl()).unwrap();
    let after_six: String = draft.split_inclusive('\n').skip(6).collect();
    assert_eq!(input.context, after_six);
    assert_eq!(input.sha256, sha256(draft.as_bytes()));
    for question in load_questions(&acme_dir()).unwrap() {
        let m = message(&input.context, &question.prompt);
        for header in [
            "# ontoform-version:",
            "# model:",
            "# cache-sha256:",
            "# sample-values:",
        ] {
            assert!(!m.contains(header), "{header} in the prompt");
        }
    }
    // A body comment is kept; CRLF endings are kept in the body.
    let body = "# a\n# sample-values: no\n\nformat = 1\n# TODO: choose a key\n";
    assert_eq!(
        strip_draft_header(body),
        "format = 1\n# TODO: choose a key\n"
    );
    assert_eq!(strip_draft_header("# a\nformat = 1\n"), "format = 1\n");
    assert_eq!(
        strip_draft_header("# a\r\n\r\nformat = 1\r\nx = 2\r\n"),
        "format = 1\r\nx = 2\r\n"
    );
    let summary = match input.detail {
        ArmDetail::Generated { sampling, path } => (sampling, path),
        other => panic!("{other:?}"),
    };
    assert_eq!(summary.1, "bench/generated/acme-ontology.toml");
    assert_eq!(
        summary.0,
        DraftSampling::Yes {
            threshold: 50,
            columns: vec![
                "Policy_Amount.Amount_Type_Code".into(),
                "Agreement_Party_Role.Party_Role_Code".into()
            ],
        }
    );
}

/// AC7: the reference context holds both files whole, and the largest reference prompt fits
/// within the default limit.
#[test]
fn reference_context_is_complete() {
    let ttl = std::fs::read_to_string(acme_dir().join("ontology/insurance.ttl")).unwrap();
    let r2rml =
        std::fs::read_to_string(acme_dir().join("data/data.world_P&C_Insurance_Ontology_V1.r2rml"))
            .unwrap();
    let input = arm_input(Arm::Reference, &bench_dir(), &ddl()).unwrap();
    let spec = node_spec(MODEL);
    let mut largest = 0;
    for question in load_questions(&acme_dir()).unwrap() {
        let inputs = node_inputs(&input.context, &question.prompt);
        let m = user_message(&spec, &inputs, &run_context()).unwrap();
        assert!(m.contains(&ttl), "insurance.ttl cut for {}", question.id);
        assert!(m.contains(&r2rml), "R2RML cut for {}", question.id);
        largest = largest.max(context_bytes(&spec, &inputs).unwrap());
    }
    assert!(
        largest <= 65_536,
        "largest reference prompt is {largest} bytes"
    );
    match &input.detail {
        ArmDetail::Reference { files } => {
            assert_eq!(files.len(), 2);
            assert_eq!(files[0].sha256, sha256(ttl.as_bytes()));
            assert_eq!(files[1].sha256, sha256(r2rml.as_bytes()));
        }
        other => panic!("{other:?}"),
    }
}

/// The largest prompt of `arm` over the 44 questions.
fn largest_prompt(arm: Arm) -> usize {
    let input = arm_input(arm, &bench_dir(), &ddl()).unwrap();
    let spec = node_spec(MODEL);
    load_questions(&acme_dir())
        .unwrap()
        .iter()
        .map(|q| context_bytes(&spec, &node_inputs(&input.context, &q.prompt)).unwrap())
        .max()
        .unwrap()
}

/// AC8: a context over the limit fails before any call of any arm, naming the arm.
#[tokio::test]
async fn oversized_context_fails() {
    let limit = largest_prompt(Arm::Generated) - 1;
    assert!(largest_prompt(Arm::Schema) <= limit);
    let temp = common::copy_bench_with_generated();
    let mut config = record_config(temp.path(), &Arm::ALL, Some(1));
    config.context_limit = limit;
    let counting = common::CountingExecutor::new(HashMap::new(), "x");
    let error = run_with(&config, &counting).await.unwrap_err();
    assert!(
        matches!(&error, BenchError::ContextTooLarge { arm, limit: l, .. } if arm == "generated" && *l == limit),
        "{error}"
    );
    assert_eq!(error.exit_code(), 2);
    assert_eq!(counting.calls(), 0);
}

/// AC10: a full replay of a mock recording calls nothing.
#[tokio::test]
async fn no_call_bypasses_cache() {
    let temp = mock_recording(&Arm::ALL).await;
    let (result, calls) = replay(temp.path(), &Arm::ALL).await;
    let result = result.unwrap();
    assert_eq!(calls, 0);
    assert_eq!(result.arms.len(), 3);
    for (arm, expected) in result.arms.iter().zip(Arm::ALL) {
        assert_eq!(arm.arm, expected);
        assert_eq!(arm.questions.len(), 44);
    }
}

/// AC12: an alias model is refused before any call, and nothing is written.
#[tokio::test]
async fn refuses_alias_model() {
    for model in ["openai:auto", "openai:latest", "openai:x-latest"] {
        let temp = common::copy_bench_with_generated();
        let mut config = record_config(temp.path(), &Arm::ALL, Some(1));
        config.model = Some(model.to_owned());
        let counting = common::CountingExecutor::new(HashMap::new(), "x");
        let error = run_with(&config, &counting).await.unwrap_err();
        assert!(matches!(error, BenchError::AliasModel { .. }), "{error}");
        assert_eq!(error.exit_code(), 2);
        assert_eq!(counting.calls(), 0);
        assert!(!temp.path().join("cache").exists());
    }
}

/// AC13: a failed call stops the run naming arm, question and run; a resume calls only the
/// missing runs.
#[tokio::test]
async fn failed_call_stops_and_resumes() {
    let temp = common::copy_bench_with_generated();
    let config = record_config(temp.path(), &Arm::ALL, Some(1));
    // Calls 1–44 are the schema arm; call 49 is the generated arm's fifth question.
    let failing = common::FailingExecutor::with_inner(
        49,
        NodeError::ProviderError("down".into()),
        common::CountingExecutor::new(common::mock_replies(&acme_dir()), "x"),
    );
    let error = run_with(&config, &failing).await.unwrap_err();
    let questions = load_questions(&acme_dir()).unwrap();
    match &error {
        BenchError::CallFailed {
            arm, question, run, ..
        } => {
            assert_eq!(arm, "generated");
            assert_eq!(question, &questions[4].id);
            assert_eq!(*run, 1);
        }
        other => panic!("expected CallFailed, got {other:?}"),
    }
    assert_eq!(error.exit_code(), 1);
    let message = error.to_string();
    assert!(message.contains("generated") && message.contains(&questions[4].id));

    let counting = common::CountingExecutor::new(common::mock_replies(&acme_dir()), "x");
    run_with(&config, &counting).await.unwrap();
    assert_eq!(counting.calls(), 40 + 44);
    let (result, calls) = replay(temp.path(), &Arm::ALL).await;
    result.unwrap();
    assert_eq!(calls, 0);
}

/// AC14 (library part): a draft without the sampling line is refused in any run with the
/// `generated` arm; `schema` never reads the draft.
#[tokio::test]
async fn draft_without_sampling_line_is_refused() {
    let temp = common::copy_bench_with_generated();
    let path = temp.path().join(DRAFT_PATH);
    let draft = std::fs::read_to_string(&path).unwrap();
    let old: String = draft
        .lines()
        .filter(|l| !l.starts_with("# sample-values:"))
        .map(|l| format!("{l}\n"))
        .collect();
    std::fs::write(&path, old).unwrap();
    for arms in [vec![Arm::Generated], Arm::ALL.to_vec()] {
        let counting = common::CountingExecutor::new(HashMap::new(), "x");
        let error = run_with(&record_config(temp.path(), &arms, Some(1)), &counting)
            .await
            .unwrap_err();
        assert!(
            matches!(error, BenchError::DraftWithoutSampling { .. }),
            "{error}"
        );
        assert_eq!(error.exit_code(), 2);
        assert_eq!(counting.calls(), 0);
    }
    std::fs::remove_file(&path).unwrap();
    let counting = common::CountingExecutor::new(HashMap::new(), "x");
    run_with(
        &record_config(temp.path(), &[Arm::Schema], Some(1)),
        &counting,
    )
    .await
    .unwrap();
    assert_eq!(counting.calls(), 44);
}

/// AC4: the bootstrap is deterministic, and a difference is "real" only when the intervals are
/// strictly apart (D7).
#[tokio::test]
async fn bootstrap_and_real_difference_rule() {
    use ontoform::bench::{
        bootstrap_ci, intervals_overlap, Interval, BOOTSTRAP_RESAMPLES, BOOTSTRAP_SEED,
    };
    assert_eq!(BOOTSTRAP_SEED, 20_261_222);
    let temp = mock_recording(&Arm::ALL).await;
    let intervals = |result: &EvalResult| -> Vec<Interval> {
        result
            .arms
            .iter()
            .map(|arm| {
                let correct: Vec<Vec<bool>> = arm
                    .questions
                    .iter()
                    .map(|q| {
                        q.outcomes
                            .iter()
                            .map(|o| *o == ontoform::bench::Outcome::Correct)
                            .collect()
                    })
                    .collect();
                bootstrap_ci(&correct, BOOTSTRAP_RESAMPLES, BOOTSTRAP_SEED)
            })
            .collect()
    };
    let first = replay(temp.path(), &Arm::ALL).await.0.unwrap();
    let second = replay(temp.path(), &Arm::ALL).await.0.unwrap();
    assert_eq!(intervals(&first), intervals(&second));

    let ci = |lower: f64, upper: f64| Interval {
        mean: (lower + upper) / 2.0,
        lower,
        upper,
    };
    // Apart: real.
    assert!(!intervals_overlap(ci(0.10, 0.20), ci(0.30, 0.40)));
    // Overlapping and touching: not real.
    assert!(intervals_overlap(ci(0.10, 0.30), ci(0.25, 0.40)));
    assert!(intervals_overlap(ci(0.10, 0.25), ci(0.25, 0.40)));
}
