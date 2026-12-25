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

/// AC1's checks on the three `run.toml` files of `bench`: every shared field agrees, and only
/// `generated` and `reference` pin their input. Returns them in [`Arm::ALL`] order.
fn assert_runs_agree(bench: &Path) -> Vec<RunToml> {
    let runs: Vec<RunToml> = Arm::ALL.iter().map(|a| read_run_toml(bench, *a)).collect();
    let at = bench.display();
    for (arm, run) in Arm::ALL.iter().zip(&runs).skip(1) {
        let m = format!("{at}: arm `{arm}` differs from `schema`");
        assert_eq!(run.model, runs[0].model, "{m}");
        assert_eq!(run.runs, runs[0].runs, "{m}");
        assert_eq!(run.node_id, runs[0].node_id, "{m}");
        assert_eq!(run.preamble_hash, runs[0].preamble_hash, "{m}");
        assert_eq!(run.max_tokens, runs[0].max_tokens, "{m}");
        assert_eq!(
            run.query_instruction_limit, runs[0].query_instruction_limit,
            "{m}"
        );
        assert_eq!(run.sqlite_version, runs[0].sqlite_version, "{m}");
        assert_eq!(run.clock, runs[0].clock, "{m}");
        assert_eq!(run.temperature, runs[0].temperature, "{m}");
    }
    assert_eq!(runs[0].input_sha256, None, "{at}: schema pins no input");
    assert!(
        runs[1].input_sha256.is_some() && runs[2].input_sha256.is_some(),
        "{at}: generated and reference pin their input"
    );
    runs
}

/// AC1: the three arms share model, template, scoring, run count and channel; only the context
/// differs. A fresh arm with other flags than an existing arm's is refused.
#[tokio::test]
async fn arms_differ_only_in_context() {
    let temp = mock_recording(&Arm::ALL).await;
    let runs = assert_runs_agree(temp.path());

    // The committed recording (plan step 9): the same agreement, input pins equal to the
    // inputs built today, and every cache entry keyed with the same model, preamble and
    // max_tokens and no document.
    let committed = assert_runs_agree(&bench_dir());
    for (arm, run) in Arm::ALL.iter().zip(&committed).skip(1) {
        let input = arm_input(*arm, &bench_dir(), &ddl()).unwrap();
        assert_eq!(
            run.input_sha256.as_deref(),
            Some(input.sha256.as_str()),
            "{arm}"
        );
    }
    let questions = load_questions(&acme_dir()).unwrap();
    for arm in Arm::ALL {
        for q in &questions {
            for r in 1..=committed[0].runs {
                let path = bench_dir()
                    .join("cache")
                    .join(arm.as_str())
                    .join(&q.id)
                    .join(format!("run-{r:02}.jsonl"));
                let bytes = std::fs::read(&path).unwrap();
                let lines: Vec<&[u8]> = bytes
                    .split(|b| *b == b'\n')
                    .filter(|l| !l.is_empty())
                    .collect();
                assert_eq!(lines.len(), 1, "{} holds one entry", path.display());
                let entry = dag_agent::replay::CacheEntry::from_json_line(lines[0]).unwrap();
                let c = entry.components.unwrap();
                assert_eq!(c.model, committed[0].model, "{}", path.display());
                assert_eq!(c.max_tokens, committed[0].max_tokens, "{}", path.display());
                assert_eq!(
                    c.preamble_hash,
                    committed[0].preamble_hash,
                    "{}",
                    path.display()
                );
                assert_eq!(c.document_hash, None, "{}", path.display());
            }
        }
    }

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
    let markdown = ontoform::bench::render_eval_markdown(&result);
    assert!(markdown.contains(&format!("- SHA-256: `{}`", sha256(draft.as_bytes()))));
    assert_eq!(
        json_of(&result)["generated_input"]["sha256"],
        sha256(draft.as_bytes())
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
        assert!(error.to_string().contains(
            "delete bench/cache/generated/ and run `ontoform eval --arm generated --record`"
        ));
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

    // The committed caches of all three arms (plan step 9).
    let committed = replay_committed().await;
    assert_eq!(committed.arms.len(), 3);
    for (arm, expected) in committed.arms.iter().zip(Arm::ALL) {
        assert_eq!(arm.arm, expected);
        assert_eq!(arm.questions.len(), 44);
        let runs = arm.run.runs as usize;
        assert_eq!(runs, read_run_toml(&bench_dir(), expected).runs as usize);
        assert!(arm.questions.iter().all(|q| q.outcomes.len() == runs));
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
    let markdown = ontoform::bench::render_eval_markdown(&first);
    assert!(markdown.contains("seed 20261222, 10000 resamples"));
    let json = json_of(&first);
    assert_eq!(json["bootstrap_seed"], 20_261_222);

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

/// The comparison JSON of `result`, parsed.
fn json_of(result: &EvalResult) -> serde_json::Value {
    serde_json::from_str(&ontoform::bench::render_eval_json(result)).unwrap()
}

/// A temp bench directory whose draft has `sample_line` in place of its sampling line, with
/// `arms` mock-recorded from scratch, one run per question.
async fn mock_with_sampling_line(sample_line: &str, arms: &[Arm]) -> TempDir {
    let temp = common::copy_bench_with_generated();
    let path = temp.path().join(DRAFT_PATH);
    let draft = std::fs::read_to_string(&path).unwrap();
    let changed: String = draft
        .split_inclusive('\n')
        .map(|l| {
            if l.starts_with("# sample-values: ") {
                format!("{sample_line}\n")
            } else {
                l.to_owned()
            }
        })
        .collect();
    std::fs::write(&path, changed).unwrap();
    let executor = common::CountingExecutor::new(common::mock_replies(&acme_dir()), "x");
    run_with(&record_config(temp.path(), arms, Some(1)), &executor)
        .await
        .unwrap();
    temp
}

/// AC3: every required field is in both formats, per arm and set.
#[tokio::test]
async fn report_has_required_fields() {
    use ontoform::bench::{MODEL_NAME_STATEMENT, TOKEN_STATEMENT};
    let temp = mock_recording(&Arm::ALL).await;
    let result = replay(temp.path(), &Arm::ALL).await.0.unwrap();
    let markdown = ontoform::bench::render_eval_markdown(&result);
    let json = json_of(&result);
    let pct = |f: f64| format!("{:.1}%", f * 100.0);

    assert!(markdown.contains(MODEL_NAME_STATEMENT));
    assert_eq!(json["model_name"], MODEL_NAME_STATEMENT);
    assert!(markdown.contains(&format!("- Model: `{MODEL}`")));
    assert_eq!(json["model"], MODEL);
    assert!(markdown.contains(&format!(
        "- Temperature: {}",
        result.arms[0].run.temperature
    )));
    assert!(markdown.contains("- Runs per question: 1"));
    assert!(markdown.contains(&format!("- Token counts: {TOKEN_STATEMENT}")));

    let arms = json["arms"].as_array().unwrap();
    assert_eq!(arms.len(), 3);
    for (arm, row) in result.arms.iter().zip(arms) {
        let name = arm.arm.as_str();
        assert_eq!(row["arm"], name);
        assert_eq!(row["model"], MODEL);
        assert_eq!(row["temperature"], arm.run.temperature.as_str());
        assert_eq!(row["runs"], 1);
        assert_eq!(row["cache_dir"], format!("bench/cache/{name}"));
        assert_eq!(row["recorded"], arm.recorded.0.as_str());
        assert_eq!(row["context_bytes"], arm.context_bytes);
        assert_eq!(row["token_counts"], TOKEN_STATEMENT);
        assert!(arm.context_bytes > 0);
        // Markdown: the Arms row and the Summary row of this arm.
        assert!(markdown.contains(&format!(
            "| {name} | `bench/cache/{name}` | {} | {} | {} | {TOKEN_STATEMENT} |",
            arm.recorded.0, arm.context_bytes, arm.largest_prompt_bytes
        )));
        assert!(markdown.contains(&format!(
            "| {name} | `{MODEL}` | {} | {} | 1 | `bench/cache/{name}/` | {} |",
            arm.run.temperature, arm.recorded.0, arm.context_bytes
        )));

        let sets = row["sets"].as_array().unwrap();
        let names: Vec<&str> = sets.iter().map(|s| s["set"].as_str().unwrap()).collect();
        assert_eq!(names, ["Overall", "LQLS", "HQLS", "LQHS", "HQHS"]);
        let expected_questions = [44, 13, 11, 10, 10];
        for (set, questions) in sets.iter().zip(expected_questions) {
            assert_eq!(set["questions"], questions);
            let count = |k: &str| set[k].as_u64().unwrap();
            assert_eq!(
                count("correct") + count("wrong") + count("invalid") + count("no_answer"),
                count("replies")
            );
            let (mean, lower, upper) = (
                set["mean_accuracy"].as_f64().unwrap(),
                set["ci_lower"].as_f64().unwrap(),
                set["ci_upper"].as_f64().unwrap(),
            );
            assert!(lower <= mean && mean <= upper);
            let line = format!(
                "| {name} | {questions} | {} | {} | {} | {} | {} |",
                count("replies"),
                count("correct"),
                count("wrong"),
                count("invalid"),
                count("no_answer"),
            );
            assert!(markdown.contains(&line), "{line}");
            assert!(markdown.contains(&format!(
                "{} ({} – {}) |",
                pct(mean),
                pct(lower),
                pct(upper)
            )));
        }
    }
    for set in ["Overall", "LQLS", "HQLS", "LQHS", "HQHS"] {
        assert!(markdown.contains(&format!("\n### {set}\n")));
    }
}

/// The fixed sentences of AC9's paragraph.
const LIMITS_FIXED: [&str; 4] = [
    "This benchmark is small: 44 questions, 10–13 per quadrant",
    "may have seen the public ACME benchmark and its reference ontology in training",
    "Decisions 02.17 to 02.22 were designed after the schema arm's LQHS diagnosis of \
     2026-12-22, which summarises the LQHS questions and compares replies with their gold \
     results; `extract` itself never reads the questions or gold SQL (item 02, Decision 02.2)",
    "Decisions 02.23 to 02.25 and 02.27 to 02.30 (descriptions required, value meanings \
     that differ from their codes, a meaning for every sampled code, an attribute for every \
     sampled column) were added after seeing the first recorded ACME draft and before any \
     `eval` of the generated arm (item 02, Decision 02.26)",
];

/// AC9: the Limits paragraph has every statement; its one slot follows the draft's header,
/// or says the draft was not read.
#[tokio::test]
async fn report_states_limits() {
    let fixed = LIMITS_FIXED;
    let cases = [
        (
            "# sample-values: yes; threshold 50; columns A.B, C.D",
            "made from the DDL and sampled values of A.B, C.D.",
        ),
        (
            "# sample-values: yes; threshold 50; columns (none)",
            "made from the DDL, with `--sample-values` on but no column sampled.",
        ),
        ("# sample-values: no", "made from the DDL alone."),
    ];
    for (line, slot) in cases {
        let temp = mock_with_sampling_line(line, &[Arm::Generated]).await;
        let result = replay(temp.path(), &[Arm::Generated]).await.0.unwrap();
        let json = json_of(&result);
        let limits = json["limits"].as_str().unwrap();
        assert!(limits.contains(slot), "{limits}");
        let markdown = ontoform::bench::render_eval_markdown(&result);
        assert!(markdown.contains(&format!("## Limits\n\n{limits}\n")));
        for sentence in fixed {
            assert!(limits.contains(sentence), "{sentence}");
        }
    }
    // Without the generated arm: D5's sentence in the slot, the rest unchanged.
    let temp = mock_recording(&[Arm::Reference]).await;
    let result = replay(temp.path(), &[Arm::Reference]).await.0.unwrap();
    let limits = json_of(&result)["limits"].as_str().unwrap().to_owned();
    assert!(limits.contains(ontoform::bench::NO_GENERATED_ARM));
    for sentence in fixed {
        assert!(limits.contains(sentence), "{sentence}");
    }
}

/// AC14: the report states the draft's sampling as its header gives it; a draft without the
/// sampling line is refused in any run with the `generated` arm; `schema` never reads it.
#[tokio::test]
async fn report_states_sampled_values() {
    let cases = [
        (
            "# sample-values: yes; threshold 50; columns A.B, C.D",
            "Built with `--sample-values`: yes (threshold 50; columns A.B, C.D)",
            true,
            vec!["A.B", "C.D"],
        ),
        (
            "# sample-values: yes; threshold 9; columns (none)",
            "Built with `--sample-values`: yes (threshold 9; columns (none))",
            true,
            vec![],
        ),
        (
            "# sample-values: no",
            "Built with `--sample-values`: no",
            false,
            vec![],
        ),
    ];
    for (line, statement, sampled, columns) in cases {
        let temp = mock_with_sampling_line(line, &[Arm::Generated]).await;
        let result = replay(temp.path(), &[Arm::Generated]).await.0.unwrap();
        let markdown = ontoform::bench::render_eval_markdown(&result);
        assert!(markdown.contains(&format!("- {statement}\n")), "{markdown}");
        let json = json_of(&result);
        assert_eq!(json["sampling_statement"], statement);
        assert_eq!(json["generated_input"]["sample_values"], sampled);
        assert_eq!(
            json["generated_input"]["sampled_columns"],
            serde_json::json!(columns)
        );
    }

    // A draft from before item 02's Decision 02.18: refused before any call.
    let temp = common::copy_bench_with_generated();
    let path = temp.path().join(DRAFT_PATH);
    let draft = std::fs::read_to_string(&path).unwrap();
    let old: String = draft
        .split_inclusive('\n')
        .filter(|l| !l.starts_with("# sample-values:"))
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
    // `schema` alone never reads the draft.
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

/// AC2 before the person's recording: a mock recording replays twice, offline, to the same
/// bytes in both formats.
#[tokio::test]
async fn reports_replay_offline_on_mock() {
    let temp = mock_recording(&Arm::ALL).await;
    let (first, calls) = replay(temp.path(), &Arm::ALL).await;
    assert_eq!(calls, 0);
    let first = first.unwrap();
    let second = replay(temp.path(), &Arm::ALL).await.0.unwrap();
    assert_eq!(
        ontoform::bench::render_eval_markdown(&first),
        ontoform::bench::render_eval_markdown(&second)
    );
    assert_eq!(
        ontoform::bench::render_eval_json(&first),
        ontoform::bench::render_eval_json(&second)
    );
}

/// Replays the committed caches of every arm with an executor that fails on any call.
async fn replay_committed() -> EvalResult {
    let (result, calls) = replay(&bench_dir(), &Arm::ALL).await;
    assert_eq!(calls, 0);
    result.unwrap()
}

/// AC2: the committed caches replay offline to the committed reports, byte for byte.
#[tokio::test]
async fn reports_replay_offline() {
    let result = replay_committed().await;
    let results = bench_dir().join("results/eval");
    assert_eq!(
        ontoform::bench::render_eval_markdown(&result),
        std::fs::read_to_string(results.join("report.md")).unwrap()
    );
    assert_eq!(
        ontoform::bench::render_eval_json(&result),
        std::fs::read_to_string(results.join("report.json")).unwrap()
    );
    // Through the binary, with no API key: the printed reports, byte for byte.
    let bench = bench_dir();
    let bench = bench.to_str().unwrap();
    for (args, expected) in [
        (vec!["eval", "--bench-dir", bench], "report.md"),
        (
            vec!["eval", "--format", "json", "--bench-dir", bench],
            "report.json",
        ),
    ] {
        assert_eq!(
            stdout(&ontoform(&args)),
            std::fs::read_to_string(results.join(expected)).unwrap(),
            "{expected}"
        );
    }
}

/// AC11: every Summary row of the replayed report is in spec 03's Results table.
#[tokio::test]
async fn spec_results_match_replay() {
    let markdown = ontoform::bench::render_eval_markdown(&replay_committed().await);
    let summary = &markdown[markdown.find("## Summary").unwrap()..];
    let spec = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/specs/03-eval.md"),
    )
    .unwrap();
    let rows: Vec<&str> = summary
        .lines()
        .skip(4)
        .filter(|l| l.starts_with("| "))
        .collect();
    assert_eq!(rows.len(), 3);
    for row in rows {
        assert!(
            spec.contains(row),
            "spec 03 Results table lacks the row:\n{row}"
        );
    }
}

/// Runs the binary with no API key in the environment.
fn ontoform(args: &[&str]) -> std::process::Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_ontoform"))
        .args(args)
        .env_remove("OPENAI_API_KEY")
        .env_remove("DAG_AGENT_BASE_URL")
        .output()
        .unwrap()
}

fn stdout(out: &std::process::Output) -> String {
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout.clone()).unwrap()
}

/// AC8 through the binary: on a mock recording (so "nothing recorded" cannot fire), a limit
/// just below the generated arm's largest prompt exits 2 with the error naming the arm.
#[tokio::test]
async fn oversized_context_fails_in_binary() {
    let temp = mock_recording(&Arm::ALL).await;
    let limit = largest_prompt(Arm::Generated) - 1;
    let mut config = EvalConfig::new(Arm::ALL.to_vec(), temp.path());
    config.context_limit = limit;
    let failing = common::FailingExecutor::always(NodeError::ProviderError("no".into()));
    let error = run_with(&config, &failing).await.unwrap_err();
    assert!(matches!(&error, BenchError::ContextTooLarge { arm, .. } if arm == "generated"));
    assert_eq!(failing.calls(), 0);

    let limit = limit.to_string();
    let bench = temp.path().to_str().unwrap();
    let out = ontoform(&["eval", "--context-limit", &limit, "--bench-dir", bench]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        format!("error: {error}\n")
    );
    assert!(out.stdout.is_empty());
}

/// AC12 through the binary: an alias is refused with exit code 2 and nothing is written.
#[test]
fn refuses_alias_model_in_binary() {
    for model in ["openai:auto", "openai:latest", "openai:x-latest"] {
        let temp = common::copy_bench_with_generated();
        let bench = temp.path().to_str().unwrap();
        let out = ontoform(&["eval", "--record", "--model", model, "--bench-dir", bench]);
        assert_eq!(out.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&out.stderr).contains(model));
        assert!(!temp.path().join("cache/generated").exists());
        assert!(!temp.path().join("cache").exists());
    }
}

/// AC14 through the binary: a draft without the sampling line exits 2; `--arm schema` runs
/// with the draft deleted.
#[tokio::test]
async fn draft_header_in_binary() {
    let temp = mock_recording(&Arm::ALL).await;
    let bench = temp.path().to_str().unwrap();
    let path = temp.path().join(DRAFT_PATH);
    let draft = std::fs::read_to_string(&path).unwrap();
    let old: String = draft
        .split_inclusive('\n')
        .filter(|l| !l.starts_with("# sample-values:"))
        .collect();
    std::fs::write(&path, old).unwrap();
    for args in [
        vec!["eval", "--bench-dir", bench],
        vec!["eval", "--arm", "generated", "--bench-dir", bench],
    ] {
        let out = ontoform(&args);
        assert_eq!(out.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&out.stderr).contains("# sample-values:"));
    }
    std::fs::remove_file(&path).unwrap();
    stdout(&ontoform(&[
        "eval",
        "--arm",
        "schema",
        "--bench-dir",
        bench,
    ]));
}

/// D5: one `--arm` with JSON is the comparison JSON over that arm; one arm in Markdown is the
/// comparison report, except `--arm schema`, which is item 00's report.
#[tokio::test]
async fn single_arm_json_is_comparison_json() {
    use ontoform::bench::{NO_GENERATED_ARM, ONE_ARM, TOKEN_STATEMENT};
    let temp = mock_recording(&Arm::ALL).await;
    let bench = temp.path().to_str().unwrap();
    let parse = |text: &str| -> serde_json::Value { serde_json::from_str(text).unwrap() };

    let all = parse(&stdout(&ontoform(&[
        "eval",
        "--format",
        "json",
        "--bench-dir",
        bench,
    ])));
    let one = parse(&stdout(&ontoform(&[
        "eval",
        "--arm",
        "generated",
        "--format",
        "json",
        "--bench-dir",
        bench,
    ])));
    let arms = one["arms"].as_array().unwrap();
    assert_eq!(arms.len(), 1);
    assert_eq!(arms[0]["arm"], "generated");
    assert_eq!(arms[0], all["arms"][1]);
    assert_eq!(one["differences"], serde_json::json!([]));

    let markdown = stdout(&ontoform(&[
        "eval",
        "--arm",
        "generated",
        "--bench-dir",
        bench,
    ]));
    assert!(markdown.starts_with("# ACME Insurance benchmark: arms compared"));
    assert!(markdown.contains(ONE_ARM));
    assert!(markdown.contains(TOKEN_STATEMENT));
    assert!(markdown.contains("| generated | `bench/cache/generated` |"));
    assert!(markdown.contains("Built with `--sample-values`: yes (threshold 50;"));
    let bytes = arms[0]["context_bytes"].as_u64().unwrap();
    assert_eq!(bytes, all["arms"][1]["context_bytes"].as_u64().unwrap());
    assert!(markdown.contains(&format!(
        "| generated | `bench/cache/generated` | {} | {bytes} |",
        arms[0]["recorded"].as_str().unwrap()
    )));
    let limits = all["limits"].as_str().unwrap();
    assert!(markdown.contains(&format!("## Limits\n\n{limits}\n")));
    for sentence in LIMITS_FIXED {
        assert!(markdown.contains(sentence), "{sentence}");
    }

    // Without the draft: --arm reference (both formats) and --arm schema --format json.
    std::fs::remove_file(temp.path().join(DRAFT_PATH)).unwrap();
    for args in [
        vec!["eval", "--arm", "reference", "--bench-dir", bench],
        vec![
            "eval",
            "--arm",
            "reference",
            "--format",
            "json",
            "--bench-dir",
            bench,
        ],
        vec![
            "eval",
            "--arm",
            "schema",
            "--format",
            "json",
            "--bench-dir",
            bench,
        ],
    ] {
        let text = stdout(&ontoform(&args));
        assert!(text.contains(TOKEN_STATEMENT), "{args:?}");
        let arm = if args.contains(&"reference") { 2 } else { 0 };
        let bytes = all["arms"][arm]["context_bytes"].as_u64().unwrap();
        assert!(
            text.contains(&format!("\"context_bytes\": {bytes},"))
                || text.contains(&format!(
                    "` | {} | {bytes} |",
                    all["arms"][arm]["recorded"].as_str().unwrap()
                )),
            "{args:?}"
        );
        for sentence in LIMITS_FIXED {
            assert!(text.contains(sentence), "{sentence}");
        }
        assert!(text.contains(NO_GENERATED_ARM));
        if args.contains(&"json") {
            let json = parse(&text);
            assert_eq!(json["sampling_statement"], NO_GENERATED_ARM);
            assert!(json["limits"].as_str().unwrap().contains(NO_GENERATED_ARM));
            assert!(json["generated_input"].is_null());
        } else {
            assert!(text.contains(&format!(
                "## Generated arm input (03.11)\n\n{NO_GENERATED_ARM}\n"
            )));
        }
    }

    // --arm schema in Markdown is item 00's report.
    let schema = stdout(&ontoform(&[
        "eval",
        "--arm",
        "schema",
        "--bench-dir",
        bench,
    ]));
    let (result, _) = replay(temp.path(), &[Arm::Schema]).await;
    assert_eq!(
        schema,
        ontoform::bench::render_report(&result.unwrap().arms[0])
    );
}

/// AC5: the `schema` arm replays item 00's committed caches to item 00's numbers, and leaves
/// its run.toml untouched.
#[tokio::test]
async fn schema_arm_matches_baseline() {
    let run_toml = bench_dir().join("cache/schema/run.toml");
    let before = std::fs::read(&run_toml).unwrap();
    let report = std::fs::read_to_string(bench_dir().join("results/schema/report.md")).unwrap();
    let bench = bench_dir();
    let json: serde_json::Value = serde_json::from_str(&stdout(&ontoform(&[
        "eval",
        "--arm",
        "schema",
        "--format",
        "json",
        "--bench-dir",
        bench.to_str().unwrap(),
    ])))
    .unwrap();
    let (library, calls) = replay(&bench, &[Arm::Schema]).await;
    assert_eq!(calls, 0);
    let library_json = json_of(&library.unwrap());
    assert_eq!(json, library_json);

    let pct = |v: &serde_json::Value| format!("{:.1}%", v.as_f64().unwrap() * 100.0);
    let sets = json["arms"][0]["sets"].as_array().unwrap();
    assert_eq!(sets.len(), 5);
    for set in sets {
        let row = format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} ({} – {}) |",
            set["set"].as_str().unwrap(),
            set["questions"],
            set["replies"],
            set["correct"],
            set["wrong"],
            set["invalid"],
            set["no_answer"],
            set["no_answer_cut_off"],
            set["no_answer_no_sql"],
            pct(&set["accuracy"]),
            pct(&set["mean_accuracy"]),
            pct(&set["ci_lower"]),
            pct(&set["ci_upper"]),
        );
        assert!(report.contains(&row), "item 00's report lacks:\n{row}");
    }
    assert_eq!(std::fs::read(&run_toml).unwrap(), before);
}

/// Replies that answer every question with its first scoring query.
fn all_correct_replies() -> HashMap<String, String> {
    use ontoform::bench::{load_overrides, scoring_queries};
    let questions = load_questions(&acme_dir()).unwrap();
    let overrides = load_overrides(&acme_dir(), &questions).unwrap();
    questions
        .iter()
        .map(|q| {
            (
                q.prompt.clone(),
                format!("```sql\n{}\n```", scoring_queries(q, &overrides)[0].sql),
            )
        })
        .collect()
}

/// AC4 in the report: with arms that reply differently, each difference is labelled "real"
/// only when its intervals are apart, in pair order, with the sign of first − second.
#[tokio::test]
async fn report_labels_differences() {
    use ontoform::bench::{NOT_REAL, REAL};
    let temp = common::copy_bench_with_generated();
    // schema and reference: half the questions right; generated: all of them.
    for (arm, replies) in [
        (Arm::Schema, common::mock_replies(&acme_dir())),
        (Arm::Generated, all_correct_replies()),
        (Arm::Reference, common::mock_replies(&acme_dir())),
    ] {
        let executor = common::CountingExecutor::new(replies, "x");
        run_with(&record_config(temp.path(), &[arm], Some(1)), &executor)
            .await
            .unwrap();
    }
    let result = replay(temp.path(), &Arm::ALL).await.0.unwrap();
    let json = json_of(&result);
    let diffs = json["differences"].as_array().unwrap();
    assert_eq!(diffs.len(), 15);
    let overall: Vec<(&str, &str, f64, bool, &str)> = diffs[..3]
        .iter()
        .map(|d| {
            assert_eq!(d["set"], "Overall");
            (
                d["arm"].as_str().unwrap(),
                d["baseline"].as_str().unwrap(),
                d["percentage_points"].as_f64().unwrap(),
                d["real"].as_bool().unwrap(),
                d["verdict"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        overall,
        [
            ("generated", "schema", 50.0, true, REAL),
            ("reference", "schema", 0.0, false, NOT_REAL),
            ("reference", "generated", -50.0, true, REAL),
        ]
    );
    let markdown = ontoform::bench::render_eval_markdown(&result);
    assert!(markdown.contains("| Overall | generated − schema | +50.0 | real |"));
    assert!(
        markdown.contains("| Overall | reference − schema | +0.0 | not real (intervals overlap) |")
    );
    assert!(markdown.contains("| Overall | reference − generated | -50.0 | real |"));
    // Every row of the table agrees with its interval rule.
    for d in diffs {
        assert_eq!(d["real"].as_bool().unwrap(), d["verdict"] == REAL);
    }
}
