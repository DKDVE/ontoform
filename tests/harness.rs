//! Integration tests for the ACME harness (spec 00).

mod common;

use std::path::{Path, PathBuf};

use dag_agent::engine::{NodeError, NodeExecutor};
use ontoform::bench::{
    run_arm, verify_checksums, Arm, ArmResult, BenchError, ChecksumProblem, RunConfig, Slot,
};

/// The repository's `bench/` directory.
fn bench_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("bench")
}

/// The vendored `bench/acme/` directory.
fn acme_dir() -> PathBuf {
    bench_dir().join("acme")
}

/// AC3: every vendored file matches its checksum; a changed, missing or extra file is named,
/// and the library and the binary refuse the run before any call.
#[tokio::test]
async fn vendored_data_matches_checksums() {
    let acme = acme_dir();
    verify_checksums(&acme).expect("committed data matches SHA256SUMS");
    assert!(acme.join("LICENSE").is_file());
    assert!(acme.join("NOTICE").is_file());

    let cases: [(&str, ChecksumProblem); 3] = [
        ("DDL/ACME_small.ddl", ChecksumProblem::Changed),
        ("data/Claim.csv", ChecksumProblem::Missing),
        ("data/Extra.csv", ChecksumProblem::Extra),
    ];
    for (file, problem) in cases {
        let temp = common::copy_bench();
        let target = temp.path().join("acme").join(file);
        match problem {
            ChecksumProblem::Changed => {
                std::fs::write(&target, "CREATE TABLE x (a int)\n").unwrap()
            }
            ChecksumProblem::Missing => std::fs::remove_file(&target).unwrap(),
            ChecksumProblem::Extra => std::fs::write(&target, "a\n1\n").unwrap(),
        }
        let error = verify_checksums(&temp.path().join("acme")).unwrap_err();
        match &error {
            BenchError::Checksum { path, problem: p } => {
                assert_eq!(path, file);
                assert_eq!(*p, problem);
            }
            other => panic!("expected a checksum error, got {other:?}"),
        }
        assert_eq!(error.exit_code(), 2);
        assert!(error.to_string().contains(file));
    }

    // The library and the binary refuse the run before any call.
    let temp = common::copy_bench();
    std::fs::write(temp.path().join("acme/data/Claim.csv"), "changed\n").unwrap();
    let counting = common::CountingExecutor::new(Default::default(), "x");
    let error = run_with(&record_config(temp.path(), Some(1)), &counting)
        .await
        .unwrap_err();
    assert_eq!(error.exit_code(), 2);
    assert!(error.to_string().contains("data/Claim.csv"));
    assert_eq!(counting.calls(), 0);

    let bench = temp.path().to_str().unwrap();
    let out = ontoform(&[
        "eval",
        "--arm",
        "schema",
        "--record",
        "--model",
        MODEL,
        "--bench-dir",
        bench,
    ]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("data/Claim.csv"));
    assert!(out.stdout.is_empty());
    assert!(!temp.path().join("cache").exists());
}

/// The 16 CSV files with no DDL table (AC4).
const UNCOVERED: [&str; 16] = [
    "Agreement",
    "Agreement_Assessment",
    "Assesment_Party_Role",
    "Assessment",
    "Assessment_Result",
    "FireClaim",
    "Geographic_Location",
    "Insurable_Object",
    "Location_Address",
    "Occurrence",
    "Organization",
    "Party",
    "Party_Role",
    "Person",
    "Physical_Location",
    "Underwriting_Assessment",
];

/// AC4: the 13 statements parse and load; the 16 uncovered CSV files are listed, not loaded.
#[test]
fn ddl_parses_and_uncovered_csvs_are_reported() {
    let ddl = std::fs::read_to_string(acme_dir().join("DDL/ACME_small.ddl")).unwrap();
    assert_eq!(ontoform::schema::split_ddl(&ddl).unwrap().len(), 13);
    let schema = ontoform::schema::parse_ddl(&ddl).unwrap();
    assert_eq!(schema.tables.len(), 13);

    let db = ontoform::bench::Database::load(&acme_dir(), baseline_clock()).unwrap();
    assert_eq!(db.unloaded_csv_files(), UNCOVERED);
    assert_eq!(db.loaded_tables().len(), 13);
    // Build decision B1: exactly these columns load an empty field as ''.
    assert_eq!(
        db.empty_text_columns(),
        [
            "Agreement_Party_Role.Effective_Date",
            "Policy_Amount.Geographic_Location_Identifier",
            "Policy_Coverage_Detail.Coverage_Identifier",
            "Policy_Coverage_Detail.Coverage_Part_Code",
        ]
    );
    for (table, rows) in db.loaded_tables() {
        let csv =
            std::fs::read_to_string(acme_dir().join("data").join(format!("{table}.csv"))).unwrap();
        let data_rows = csv.lines().filter(|l| !l.trim().is_empty()).count() - 1;
        assert_eq!(*rows, data_rows, "row count of {table}");
    }
}

/// AC1: 44 questions, each in one quadrant, 13/11/10/10; one question has two gold queries.
#[test]
fn reads_44_questions_with_quadrants() {
    use ontoform::bench::{load_questions, Quadrant};
    let questions = load_questions(&acme_dir()).unwrap();
    assert_eq!(questions.len(), 44);
    let count = |q: Quadrant| questions.iter().filter(|x| x.quadrant == q).count();
    assert_eq!(count(Quadrant::Lqls), 13);
    assert_eq!(count(Quadrant::Hqls), 11);
    assert_eq!(count(Quadrant::Lqhs), 10);
    assert_eq!(count(Quadrant::Hqhs), 10);
    assert_eq!(questions.iter().filter(|q| q.gold.len() == 2).count(), 1);
    assert_eq!(questions.iter().map(|q| q.gold.len()).sum::<usize>(), 45);

    // Gold queries of one question with different quadrant prefixes fail.
    let temp = common::copy_bench();
    let path = temp
        .path()
        .join("acme")
        .join(ontoform::bench::QUESTIONS_PATH);
    let text = std::fs::read_to_string(&path).unwrap();
    let two = questions.iter().find(|q| q.gold.len() == 2).unwrap();
    let title = format!("\"{}\"", two.gold[1].title);
    let prefix = two.quadrant.as_str();
    let other = if prefix == "LQLS" { "HQHS" } else { "LQLS" };
    let changed = text.replacen(&title, &title.replacen(prefix, other, 1), 1);
    assert_ne!(changed, text);
    std::fs::write(&path, changed).unwrap();
    let error = load_questions(&temp.path().join("acme")).unwrap_err();
    assert!(
        error.to_string().contains("different quadrant prefixes"),
        "{error}"
    );
}

/// Days since 1970-01-01 of a `YYYY-MM-DD` date (proleptic Gregorian).
fn days(date: &str) -> i64 {
    let parts: Vec<i64> = date.split('-').map(|p| p.parse().unwrap()).collect();
    let (y, m, d) = (parts[0], parts[1], parts[2]);
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// AC2: every gold query runs or is overridden; every replacement runs; the DATE_DIFF
/// replacement keeps BigQuery's sign (00.20).
#[test]
fn gold_sql_runs_or_is_overridden() {
    use ontoform::bench::{
        gold_results, load_overrides, load_questions, Database, QueryLimits, QueryOutcome, Value,
    };
    let acme = acme_dir();
    let questions = load_questions(&acme).unwrap();
    let overrides = load_overrides(&acme, &questions).unwrap();
    assert!(!overrides.is_empty());
    for o in &overrides {
        assert!(!o.question.is_empty() && !o.reason.trim().is_empty() && !o.sql.trim().is_empty());
    }
    let db = Database::load(&acme, baseline_clock()).unwrap();
    let limits = QueryLimits::default();
    for question in &questions {
        for gold in &question.gold {
            let runs = matches!(
                db.query(&gold.sql, &limits).unwrap(),
                QueryOutcome::Rows { .. }
            );
            let overridden = overrides
                .iter()
                .any(|o| o.question == question.id && o.query == gold.id);
            assert!(
                runs || overridden,
                "gold query {} fails with no override",
                gold.id
            );
        }
    }
    let results = gold_results(&db, &questions, &overrides, &limits).unwrap();
    let largest = results
        .iter()
        .flatten()
        .map(|g| g.instructions)
        .max()
        .unwrap();
    println!("largest gold instruction count: {largest}");

    // DATE_DIFF(open, close, "day") = open - close in days, averaged per policy number.
    let (index, _) = questions
        .iter()
        .enumerate()
        .find(|(_, q)| q.gold.iter().any(|g| g.sql.contains("DATE_DIFF")))
        .unwrap();
    let replaced = results[index].iter().find(|g| g.query.overridden).unwrap();
    let raw = db
        .query(
            "select policy_number, claim_open_date, claim_close_date from claim \
             inner join claim_coverage on claim.claim_identifier = claim_coverage.claim_identifier \
             inner join policy_coverage_detail on claim_coverage.policy_coverage_detail_identifier = policy_coverage_detail.policy_coverage_detail_identifier \
             inner join policy on policy.policy_identifier = policy_coverage_detail.policy_identifier \
             where claim_close_date IS NOT NULL",
            &limits,
        )
        .unwrap();
    let QueryOutcome::Rows { result: raw, .. } = raw else {
        panic!("raw query failed")
    };
    let mut expected: std::collections::BTreeMap<String, (i64, i64)> = Default::default();
    for row in &raw.rows {
        let key = format!("{:?}", row[0]);
        let (Value::Text(open), Value::Text(close)) = (&row[1], &row[2]) else {
            panic!("dates are text: {row:?}")
        };
        let entry = expected.entry(key).or_default();
        entry.0 += days(open) - days(close);
        entry.1 += 1;
    }
    assert_eq!(replaced.result.rows.len(), expected.len());
    let mut negative = false;
    for row in &replaced.result.rows {
        let (sum, n) = expected[&format!("{:?}", row[0])];
        let mean = sum as f64 / n as f64;
        let Value::Real(got) = row[1] else {
            panic!("average is real: {row:?}")
        };
        assert!((got - mean).abs() < 1e-9, "{got} vs {mean}");
        assert!(got <= 0.0, "no value is positive");
        negative |= got < 0.0;
    }
    assert!(negative, "close after open gives negative values");
}

/// AC4: no gold query and no replacement names an unloaded table.
#[test]
fn gold_sql_uses_only_loaded_tables() {
    use ontoform::bench::{load_overrides, load_questions, scoring_queries};
    use sqlparser::dialect::SQLiteDialect;
    use sqlparser::parser::Parser;
    use std::ops::ControlFlow;

    let acme = acme_dir();
    let questions = load_questions(&acme).unwrap();
    let overrides = load_overrides(&acme, &questions).unwrap();
    let mut sqls: Vec<String> = Vec::new();
    for question in &questions {
        for gold in &question.gold {
            sqls.push(gold.sql.clone());
        }
        for query in scoring_queries(question, &overrides) {
            sqls.push(query.sql);
        }
    }
    // Every gold query without an override parses, so none goes unchecked.
    for question in &questions {
        for gold in &question.gold {
            let overridden = overrides
                .iter()
                .any(|o| o.question == question.id && o.query == gold.id);
            assert!(
                overridden || Parser::parse_sql(&SQLiteDialect {}, &gold.sql).is_ok(),
                "gold query {} does not parse and has no override",
                gold.id
            );
        }
    }
    let mut parsed = 0;
    for sql in &sqls {
        // A gold query sqlparser cannot read is checked through its replacement.
        let Ok(statements) = Parser::parse_sql(&SQLiteDialect {}, sql) else {
            continue;
        };
        parsed += 1;
        let _ = sqlparser::ast::visit_relations(&statements, |name| {
            let table = name.to_string();
            let table = table.rsplit('.').next().unwrap_or(&table);
            assert!(
                !UNCOVERED.iter().any(|u| u.eq_ignore_ascii_case(table)),
                "query names unloaded table {table}: {sql}"
            );
            ControlFlow::<()>::Continue(())
        });
    }
    // Every replacement parses, so every question is covered.
    for o in &overrides {
        assert!(
            Parser::parse_sql(&SQLiteDialect {}, &o.sql).is_ok(),
            "{}",
            o.sql
        );
    }
    assert!(parsed >= 45);
}

/// A result set from rows.
fn rs(rows: Vec<Vec<ontoform::bench::Value>>) -> ontoform::bench::ResultSet {
    ontoform::bench::ResultSet {
        columns: rows.first().map_or(0, Vec::len),
        rows,
    }
}

/// AC5: the scoring rules of 00.4 and 00.10, table-driven.
#[test]
fn scoring_rules() {
    use ontoform::bench::{is_ordered, results_equal, Value::*};
    let t = |s: &str| Text(s.to_owned());
    let gold = rs(vec![vec![Integer(1), t("a")], vec![Integer(2), t("b")]]);
    let reordered = rs(vec![vec![Integer(2), t("b")], vec![Integer(1), t("a")]]);
    let plain = "SELECT id, name FROM t";
    let top_order = "SELECT id, name FROM t ORDER BY id";
    let inner_order = "SELECT id, name FROM (SELECT id, name FROM t ORDER BY id)";
    let cases: Vec<(
        &str,
        ontoform::bench::ResultSet,
        ontoform::bench::ResultSet,
        &str,
        bool,
    )> = vec![
        (
            "reordered rows",
            reordered.clone(),
            gold.clone(),
            plain,
            true,
        ),
        (
            "reordered rows, top-level ORDER BY",
            reordered.clone(),
            gold.clone(),
            top_order,
            false,
        ),
        (
            "ORDER BY only in a subquery",
            reordered.clone(),
            gold.clone(),
            inner_order,
            true,
        ),
        // Column names are not part of a result set at all: a renamed column compares equal.
        (
            "renamed columns",
            gold.clone(),
            gold.clone(),
            "SELECT id AS x, name AS y FROM t",
            true,
        ),
        (
            "duplicated rows",
            rs(vec![vec![Integer(1), t("a")], vec![Integer(1), t("a")]]),
            rs(vec![vec![Integer(1), t("a")], vec![Integer(2), t("b")]]),
            plain,
            false,
        ),
        (
            "1e-7 relative",
            rs(vec![vec![Real(100.0 * (1.0 + 1e-7))]]),
            rs(vec![vec![Real(100.0)]]),
            plain,
            true,
        ),
        (
            "integers 1e-7 relative",
            rs(vec![vec![Integer(10_000_001)]]),
            rs(vec![vec![Integer(10_000_000)]]),
            plain,
            true,
        ),
        (
            "integers 1e-5 relative",
            rs(vec![vec![Integer(100_001)]]),
            rs(vec![vec![Integer(100_000)]]),
            plain,
            false,
        ),
        (
            "1e-5 relative",
            rs(vec![vec![Real(100.0 * (1.0 + 1e-5))]]),
            rs(vec![vec![Real(100.0)]]),
            plain,
            false,
        ),
    ];
    for (name, answer, gold, sql, expected) in cases {
        assert_eq!(
            results_equal(&answer, &gold, is_ordered(sql)),
            expected,
            "{name}"
        );
    }
    assert!(is_ordered(top_order));
    assert!(!is_ordered(inner_order));
}

/// AC15: either of two gold queries; permuted columns; a column more or fewer.
#[test]
fn two_gold_and_column_rules() {
    use ontoform::bench::{
        gold_results, load_overrides, load_questions, score, Database, QueryLimits, ResultSet,
    };
    let acme = acme_dir();
    let questions = load_questions(&acme).unwrap();
    let overrides = load_overrides(&acme, &questions).unwrap();
    let db = Database::load(&acme, baseline_clock()).unwrap();
    let results = gold_results(&db, &questions, &overrides, &QueryLimits::default()).unwrap();
    let (index, _) = questions
        .iter()
        .enumerate()
        .find(|(_, q)| q.gold.len() == 2)
        .unwrap();
    let gold = &results[index];
    for g in gold {
        assert!(score(&g.result, gold), "equal to one gold result");
    }
    // The two real gold results happen to be equal, so check "either" with a second entry
    // whose result differs: an answer equal only to it scores correct.
    let mut second = gold[0].clone();
    second.result.rows.truncate(1);
    assert_ne!(second.result, gold[0].result);
    let pair = [gold[0].clone(), second.clone()];
    assert!(score(&second.result, &pair));
    assert!(!score(&second.result, &pair[..1]));
    // Columns permuted.
    let first = &gold[0].result;
    assert!(first.columns >= 2 && !first.rows.is_empty());
    let permuted = ResultSet {
        columns: first.columns,
        rows: first
            .rows
            .iter()
            .map(|row| {
                let mut row = row.clone();
                row.reverse();
                row
            })
            .collect(),
    };
    assert!(score(&permuted, gold));
    // One column more and one fewer.
    let more = ResultSet {
        columns: first.columns + 1,
        rows: first
            .rows
            .iter()
            .map(|row| {
                let mut row = row.clone();
                row.push(ontoform::bench::Value::Integer(0));
                row
            })
            .collect(),
    };
    let fewer = ResultSet {
        columns: first.columns - 1,
        rows: first.rows.iter().map(|row| row[1..].to_vec()).collect(),
    };
    for other in &gold[1..] {
        assert_ne!(other.result.columns, more.columns);
        assert_ne!(other.result.columns, fewer.columns);
    }
    assert!(!score(&more, gold));
    assert!(!score(&fewer, gold));
}

/// AC14: a write scores invalid and leaves every gold result unchanged.
#[test]
fn model_sql_cannot_write() {
    use ontoform::bench::{
        gold_results, judge_reply, load_overrides, load_questions, Database, InvalidReason,
        Outcome, QueryLimits,
    };
    let acme = acme_dir();
    let questions = load_questions(&acme).unwrap();
    let overrides = load_overrides(&acme, &questions).unwrap();
    let db = Database::load(&acme, baseline_clock()).unwrap();
    let limits = QueryLimits::default();
    let before = gold_results(&db, &questions, &overrides, &limits).unwrap();
    for reply in [
        "```sql\nDELETE FROM claim\n```",
        "```sql\nCREATE TEMP TABLE claim AS SELECT * FROM main.claim LIMIT 0\n```",
        // A fenced DELETE scores invalid whatever the accepted fence tag.
        "```sqlite\nDELETE FROM claim\n```",
        "```\nDELETE FROM claim\n```",
    ] {
        let outcome = judge_reply(reply, &db, &before[0], &limits).unwrap();
        assert!(
            matches!(
                outcome,
                Outcome::Invalid(InvalidReason::Write | InvalidReason::Error)
            ),
            "{reply}: {outcome:?}"
        );
    }
    let after = gold_results(&db, &questions, &overrides, &limits).unwrap();
    assert_eq!(before, after);
}

const MODEL: &str = "openai:mock-model-2026-12-22";

/// A recording config for a temp bench directory.
fn record_config(bench: &Path, runs: Option<u32>) -> RunConfig {
    let mut config = RunConfig::new(Arm::Schema, bench);
    config.record = true;
    config.model = Some(MODEL.to_owned());
    config.runs = runs;
    config
}

/// Runs an arm with a clone of `executor` behind every cache file.
async fn run_with<E>(config: &RunConfig, executor: &E) -> Result<ArmResult, BenchError>
where
    E: NodeExecutor + Clone + 'static,
{
    let factory = |_: &Slot| -> Box<dyn NodeExecutor> { Box::new(executor.clone()) };
    run_arm(config, &factory).await
}

/// A replay that fails on any call.
async fn replay(config: &RunConfig) -> Result<ArmResult, BenchError> {
    let factory = |slot: &Slot| -> Box<dyn NodeExecutor> {
        Box::new(ontoform::bench::ReplayOnly::new(slot.clone()))
    };
    run_arm(config, &factory).await
}

/// The lines of a cache file, parsed.
fn entries(path: &Path) -> Vec<dag_agent::replay::CacheEntry> {
    std::fs::read(path)
        .unwrap()
        .split(|b| *b == b'\n')
        .filter(|l| !l.is_empty())
        .map(|l| dag_agent::replay::CacheEntry::from_json_line(l).unwrap())
        .collect()
}

/// The file, entry and `ts` checks of AC7 over an arm's cache directory.
fn check_cache_files(cache: &Path, questions: &[ontoform::bench::Question], runs: u32) {
    for q in questions {
        let dir = cache.join(&q.id);
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        let expected: Vec<String> = (1..=runs).map(|r| format!("run-{r:02}.jsonl")).collect();
        assert_eq!(names, expected, "files of {}", q.id);
        let mut ts = Vec::new();
        let mut input_hashes = Vec::new();
        for name in &names {
            let lines = entries(&dir.join(name));
            assert_eq!(lines.len(), 1, "{}/{name} holds one entry", q.id);
            ts.push(lines[0].ts.clone());
            input_hashes.push(lines[0].components.as_ref().unwrap().input_hash.clone());
        }
        let mut distinct = ts.clone();
        distinct.sort();
        distinct.dedup();
        assert_eq!(distinct.len(), ts.len(), "distinct ts for {}", q.id);
        assert!(input_hashes.iter().all(|h| *h == input_hashes[0]));
    }
}

/// AC7: one cache file per run, each one entry, distinct `ts`, same prompt.
#[tokio::test]
async fn one_cache_file_per_run() {
    let questions = ontoform::bench::load_questions(&acme_dir()).unwrap();
    for runs in [None, Some(3)] {
        let temp = common::copy_bench();
        let executor = common::CountingExecutor::new(common::mock_replies(&acme_dir()), "x");
        let result = run_with(&record_config(temp.path(), runs), &executor)
            .await
            .unwrap();
        let n = runs.unwrap_or(5);
        assert_eq!(result.run.runs, n);
        assert_eq!(executor.calls(), 44 * n as usize);
        check_cache_files(&temp.path().join("cache/schema"), &questions, n);
        // B2: a recording that starts a cache pins the clock to today's UTC date.
        let today = ontoform::bench::PinnedClock::today().to_string();
        assert_eq!(result.run.clock.as_deref(), Some(today.as_str()));
        ontoform::bench::PinnedClock::from_date(&today).unwrap();
        let written = std::fs::read_to_string(temp.path().join("cache/schema/run.toml")).unwrap();
        assert!(
            written.contains(&format!("clock = \"{today}\"")),
            "{written}"
        );
    }
    // The prompt: identical for every run, with no run number and no temperature.
    let spec = ontoform::bench::node_spec(MODEL);
    let inputs = ontoform::bench::node_inputs("DDL", &questions[0].prompt);
    let message =
        dag_agent::nodes::user_message(&spec, &inputs, &ontoform::bench::run_context()).unwrap();
    let all = format!("{}\n{message}", spec.agent.preamble).to_lowercase();
    assert!(!all.contains("temperature"));
    assert!(!all.contains("run-0") && !all.contains("run 1") && !all.contains("run 5"));

    // The committed baseline (recorded 2026-12-22, five runs).
    check_cache_files(&bench_dir().join("cache/schema"), &questions, 5);
}

/// AC10: a replay of the fixture caches and of the committed caches calls nothing.
#[tokio::test]
async fn no_call_bypasses_cache() {
    let temp = common::copy_bench();
    common::copy_fixture_cache(temp.path());
    let failing = common::FailingExecutor::always(NodeError::ProviderError("no".into()));
    let result = run_with(&RunConfig::new(Arm::Schema, temp.path()), &failing)
        .await
        .unwrap();
    assert_eq!(failing.calls(), 0);
    assert_eq!(result.questions.len(), 44);

    let failing = common::FailingExecutor::always(NodeError::ProviderError("no".into()));
    run_with(&RunConfig::new(Arm::Schema, bench_dir()), &failing)
        .await
        .unwrap();
    assert_eq!(failing.calls(), 0);
}

/// Writes the fixture caches from a mock. Run by hand when the prompt, the SQLite version or
/// the data change: `cargo test --features eval --test harness record_fixture_caches -- --ignored`.
#[tokio::test]
#[ignore = "writes tests/fixtures/harness; run by hand"]
async fn record_fixture_caches() {
    let temp = common::copy_bench();
    let executor = common::CountingExecutor::new(common::mock_replies(&acme_dir()), "x");
    run_with(&record_config(temp.path(), Some(1)), &executor)
        .await
        .unwrap();
    let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/harness/cache");
    let _ = std::fs::remove_dir_all(&target);
    let status = std::process::Command::new("cp")
        .arg("-r")
        .arg(temp.path().join("cache"))
        .arg(&target)
        .status()
        .unwrap();
    assert!(status.success());
}

/// AC16: a failed call stops the run naming question and run; a resume calls only for the
/// missing runs; a resume with other flags, or caches without run.toml, are refused.
#[tokio::test]
async fn failed_call_stops_and_resumes() {
    let temp = common::copy_bench();
    let config = record_config(temp.path(), Some(2));
    let failing =
        common::FailingExecutor::on_call(Some(7), NodeError::ProviderError("down".into()));
    let error = run_with(&config, &failing).await.unwrap_err();
    let questions = ontoform::bench::load_questions(&acme_dir()).unwrap();
    // Call 7 is question 4 (index 3), run 1.
    match &error {
        BenchError::CallFailed { question, run, .. } => {
            assert_eq!(question, &questions[3].id);
            assert_eq!(*run, 1);
        }
        other => panic!("expected CallFailed, got {other:?}"),
    }
    assert_eq!(error.exit_code(), 1);
    assert!(temp.path().join("cache/schema/run.toml").is_file());

    // A resume with other flags is refused before any call.
    for (model, runs) in [
        (Some("openai:other-model-1"), Some(2)),
        (Some(MODEL), Some(3)),
    ] {
        let mut other = config.clone();
        other.model = model.map(str::to_owned);
        other.runs = runs;
        let counting = common::CountingExecutor::new(Default::default(), "x");
        let error = run_with(&other, &counting).await.unwrap_err();
        assert_eq!(error.exit_code(), 2, "{error}");
        assert_eq!(counting.calls(), 0);
    }

    let counting = common::CountingExecutor::new(common::mock_replies(&acme_dir()), "x");
    run_with(&config, &counting).await.unwrap();
    assert_eq!(counting.calls(), 44 * 2 - 6);

    // Cache files without run.toml.
    std::fs::remove_file(temp.path().join("cache/schema/run.toml")).unwrap();
    for record in [true, false] {
        let mut c = config.clone();
        c.record = record;
        let counting = common::CountingExecutor::new(Default::default(), "x");
        let error = run_with(&c, &counting).await.unwrap_err();
        assert!(
            matches!(error, BenchError::CacheWithoutRunToml { .. }),
            "{error}"
        );
        assert_eq!(error.exit_code(), 2);
        assert_eq!(counting.calls(), 0);
    }
}

/// P2: cut-off replies are cached as a marker and replay as no_answer/cut_off.
#[tokio::test]
async fn cut_off_reply_is_recorded() {
    use ontoform::bench::{NoAnswerReason, Outcome, CUT_OFF_MARKER, RIG_LENGTH_NO_ANSWER};
    for message in ["reply was cut off at 2048 tokens", RIG_LENGTH_NO_ANSWER] {
        let temp = common::copy_bench();
        let config = record_config(temp.path(), Some(1));
        let failing = common::FailingExecutor::always(NodeError::BudgetExhausted(message.into()));
        let result = run_with(&config, &failing).await.unwrap();
        assert!(result
            .questions
            .iter()
            .all(|q| q.outcomes == [Outcome::NoAnswer(NoAnswerReason::CutOff)]));
        let first = config.cache_file(&result.questions[0].id, 1);
        assert!(entries(&first)[0].response.starts_with(CUT_OFF_MARKER));

        let mut replay_config = config.clone();
        replay_config.record = false;
        let replayed = replay(&replay_config).await.unwrap();
        assert_eq!(replayed.questions, result.questions);
    }
    // Other errors still stop the run.
    for error in [
        NodeError::ProviderError("down".into()),
        NodeError::BudgetExhausted("max turns reached".into()),
    ] {
        let temp = common::copy_bench();
        let failing = common::FailingExecutor::always(error);
        let error = run_with(&record_config(temp.path(), Some(1)), &failing)
            .await
            .unwrap_err();
        assert!(matches!(error, BenchError::CallFailed { .. }), "{error}");
    }
    // A live reply starting with the marker stops the run and is not cached.
    let temp = common::copy_bench();
    let config = record_config(temp.path(), Some(1));
    let marker = common::CountingExecutor::new(Default::default(), &format!("{CUT_OFF_MARKER}x"));
    let error = run_with(&config, &marker).await.unwrap_err();
    assert!(matches!(error, BenchError::CallFailed { .. }), "{error}");
    let questions = ontoform::bench::load_questions(&acme_dir()).unwrap();
    let file = config.cache_file(&questions[0].id, 1);
    assert!(!file.exists() || std::fs::read(&file).unwrap().is_empty());
}

/// Writes `SHA256SUMS` for a temp copy of `bench/acme/` after a test changed a file.
fn reseal(acme: &Path) {
    let mut files = Vec::new();
    fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(root, &p, out);
            } else {
                out.push(
                    p.strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                );
            }
        }
    }
    walk(acme, acme, &mut files);
    files.retain(|f| f != "SHA256SUMS");
    files.sort();
    let mut text = String::new();
    for f in files {
        use sha2::Digest;
        let digest = sha2::Sha256::digest(std::fs::read(acme.join(&f)).unwrap());
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        text.push_str(&format!("{hex}  {f}\n"));
    }
    std::fs::write(acme.join("SHA256SUMS"), text).unwrap();
}

/// P1: the instruction limit gives the same outcome every time; run.toml pins it and the
/// SQLite version; a gold query over the limit refuses the run.
#[tokio::test]
async fn instruction_limit_is_deterministic() {
    use ontoform::bench::{Database, QueryLimits, QueryOutcome};
    let db = Database::load(&acme_dir(), baseline_clock()).unwrap();
    let endless =
        "WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c) SELECT count(*) FROM c";
    let limits = QueryLimits::new(10_000);
    let first = db.query(endless, &limits).unwrap();
    assert!(matches!(first, QueryOutcome::OverLimit { .. }));
    for _ in 0..10 {
        assert_eq!(db.query(endless, &limits).unwrap(), first);
    }
    assert!(matches!(
        db.query("SELECT count(*) FROM claim", &limits).unwrap(),
        QueryOutcome::Rows { .. }
    ));

    // A replay with another limit, or a run.toml naming another SQLite version, exits 2.
    let temp = common::copy_bench();
    common::copy_fixture_cache(temp.path());
    let mut other = RunConfig::new(Arm::Schema, temp.path());
    other.query_instruction_limit = Some(5);
    assert_eq!(replay(&other).await.unwrap_err().exit_code(), 2);
    let run_toml = temp.path().join("cache/schema/run.toml");
    let text = std::fs::read_to_string(&run_toml).unwrap();
    let version = rusqlite::version();
    std::fs::write(&run_toml, text.replace(version, "3.0.0")).unwrap();
    let error = replay(&RunConfig::new(Arm::Schema, temp.path()))
        .await
        .unwrap_err();
    assert_eq!(error.exit_code(), 2);
    assert!(error.to_string().contains("SQLite version"), "{error}");

    // Every real gold query finishes within one progress step (spec, For the person), so a
    // replacement that never ends stands in for a gold query over the limit.
    let temp = common::copy_bench();
    let acme = temp.path().join("acme");
    let questions = ontoform::bench::load_questions(&acme).unwrap();
    let q = &questions[0];
    let overrides = std::fs::read_to_string(acme.join("gold-overrides.toml")).unwrap();
    std::fs::write(
        acme.join("gold-overrides.toml"),
        format!(
            "{overrides}\n[[override]]\nquestion = \"{}\"\nquery = \"{}\"\nreason = \"test\"\nsql = '''{endless}'''\n",
            q.id, q.gold[0].id
        ),
    )
    .unwrap();
    reseal(&acme);
    let counting = common::CountingExecutor::new(Default::default(), "x");
    let mut config = record_config(temp.path(), Some(1));
    config.query_instruction_limit = Some(10_000);
    let error = run_with(&config, &counting).await.unwrap_err();
    assert!(
        matches!(&error, BenchError::GoldOverLimit { question, .. } if *question == q.id),
        "{error}"
    );
    assert_eq!(error.exit_code(), 2);
    assert_eq!(counting.calls(), 0);
}

/// P1: the wall-clock net stops the run with an error naming question and run.
#[tokio::test]
async fn wall_clock_net_stops_the_run() {
    let temp = common::copy_bench();
    let mut config = record_config(temp.path(), Some(1));
    config.query_instruction_limit = Some(u64::MAX / 2);
    config.wall_clock_net = std::time::Duration::from_millis(1);
    let endless = "```sql\nWITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c) SELECT count(*) FROM c\n```";
    let executor = common::CountingExecutor::new(Default::default(), endless);
    let error = run_with(&config, &executor).await.unwrap_err();
    let questions = ontoform::bench::load_questions(&acme_dir()).unwrap();
    match &error {
        BenchError::WallClock { what, .. } => {
            assert!(
                what.contains(&questions[0].id) && what.contains("run 01"),
                "{what}"
            );
        }
        other => panic!("expected WallClock, got {other:?}"),
    }
    assert_eq!(error.exit_code(), 1);
}

/// AC8: the report has every required field, with one reply of each outcome.
#[tokio::test]
async fn report_has_required_fields() {
    use ontoform::bench::{
        load_overrides, load_questions, render_report, scoring_queries, InvalidReason,
        NoAnswerReason, Outcome,
    };
    let acme = acme_dir();
    let questions = load_questions(&acme).unwrap();
    let overrides = load_overrides(&acme, &questions).unwrap();
    let fence = |sql: &str| format!("```sql\n{sql}\n```");
    let mut replies = std::collections::HashMap::new();
    let plan = [
        fence(&scoring_queries(&questions[0], &overrides)[0].sql),
        fence("SELECT 1"),
        fence("SELECT * FROM no_such_table"),
        fence("WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c) SELECT count(*) FROM c"),
        fence("DELETE FROM claim"),
        "I do not know.".to_owned(),
    ];
    for (q, reply) in questions.iter().zip(plan) {
        replies.insert(q.prompt.clone(), reply);
    }
    // Question 7 (call 7 with one run) is cut off.
    let inner = common::CountingExecutor::new(replies, "I do not know.");
    let executor = common::FailingExecutor::with_inner(
        7,
        NodeError::BudgetExhausted("reply was cut off at 2048 tokens".into()),
        inner,
    );
    let temp = common::copy_bench();
    let mut config = record_config(temp.path(), Some(1));
    config.query_instruction_limit = Some(10_000);
    let result = run_with(&config, &executor).await.unwrap();
    let outcomes: Vec<Outcome> = result
        .questions
        .iter()
        .take(7)
        .map(|q| q.outcomes[0])
        .collect();
    assert_eq!(
        outcomes,
        [
            Outcome::Correct,
            Outcome::Wrong,
            Outcome::Invalid(InvalidReason::Error),
            Outcome::Invalid(InvalidReason::OverLimit),
            Outcome::Invalid(InvalidReason::Write),
            Outcome::NoAnswer(NoAnswerReason::NoSql),
            Outcome::NoAnswer(NoAnswerReason::CutOff),
        ]
    );

    let report = render_report(&result);
    let required = [
        "| Set | Questions | Replies | correct | wrong | invalid | no_answer |",
        "| Overall | 44 | 44 | 1 | 1 | 3 | 39 | 1 | 38 |",
        "| LQLS |",
        "| HQLS |",
        "| LQHS |",
        "| HQHS |",
        "Accuracy",
        "Mean accuracy (95% CI)",
        "seed 20261222, 10000 resamples",
        "## Overridden questions",
        "IQ_6da3f7fcefcdd7453548c0956632a211",
        "IQ_b4236934056faa683bbcded57fb3c8e7",
        "## CSV files not loaded",
        "`Underwriting_Assessment.csv`",
        "Agreement_Party_Role.Effective_Date",
        "Model name as requested; the provider-reported name is not available in dag-agent 0.1.1",
        &format!("- Model: `{MODEL}`"),
        "- Temperature: not set (provider default; dag-agent 0.1.1 sends none)",
        "- Recorded: 20",
        "- Runs per question: 1",
        "- Cache directory: `bench/cache/schema`",
        "SQLite instruction limit 10000",
        "- SQLite version: ",
        &format!("- `{}`, run 01", questions[3].id),
    ];
    for field in required {
        assert!(report.contains(field), "report lacks {field:?}:\n{report}");
    }
    for stem in UNCOVERED {
        assert!(report.contains(&format!("`{stem}.csv`")));
    }
    // The three questions whose prompt is written twice, and only those.
    assert_eq!(
        result.duplicated_prompts,
        [
            "IQ_7321ddad8d79429070bc9c116e2ef0f3",
            "IQ_205ac9d7d19a5142bec840952e9f6646",
            "IQ_6f7ead3b85413d6fcba8b08522dbda69",
        ]
    );
    assert!(report.contains("## Questions whose prompt is written twice"));
    for id in &result.duplicated_prompts {
        assert!(report.contains(&format!("- `{id}`")));
    }
    // The recorded date comes from the cache, never the replay clock: a replay prints the
    // same bytes.
    let mut replay_config = config.clone();
    replay_config.record = false;
    assert_eq!(
        render_report(&replay(&replay_config).await.unwrap()),
        report
    );
    assert!(!report.contains(&temp.path().to_string_lossy().into_owned()));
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

/// AC9: aliases are refused before any call; an exact version is accepted.
#[tokio::test]
async fn refuses_alias_model() {
    for model in ["openai:auto", "openai:latest", "openai:x-latest"] {
        let temp = common::copy_bench();
        let mut config = record_config(temp.path(), Some(1));
        config.model = Some(model.to_owned());
        let counting = common::CountingExecutor::new(Default::default(), "x");
        let error = run_with(&config, &counting).await.unwrap_err();
        assert!(matches!(error, BenchError::AliasModel { .. }), "{error}");
        assert_eq!(error.exit_code(), 2);
        assert_eq!(counting.calls(), 0);

        let bench = temp.path().to_str().unwrap();
        let out = ontoform(&[
            "eval",
            "--arm",
            "schema",
            "--record",
            "--model",
            model,
            "--bench-dir",
            bench,
        ]);
        assert_eq!(out.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&out.stderr).contains(model));
        assert!(!temp.path().join("cache").exists());
    }
    let temp = common::copy_bench();
    let counting = common::CountingExecutor::new(Default::default(), "x");
    run_with(&record_config(temp.path(), Some(1)), &counting)
        .await
        .unwrap();
    assert_eq!(counting.calls(), 44);
}

/// AC12: a context over the limit fails naming the arm, before any call; the limit is
/// configurable.
#[tokio::test]
async fn oversized_context_fails() {
    // The default limit admits the schema arm.
    let temp = common::copy_bench();
    let counting = common::CountingExecutor::new(Default::default(), "x");
    let config = record_config(temp.path(), Some(1));
    assert_eq!(config.context_limit, 65_536);
    run_with(&config, &counting).await.unwrap();

    let temp = common::copy_bench();
    let mut config = record_config(temp.path(), Some(1));
    config.context_limit = 1_000;
    let counting = common::CountingExecutor::new(Default::default(), "x");
    let error = run_with(&config, &counting).await.unwrap_err();
    assert!(
        matches!(&error, BenchError::ContextTooLarge { arm, limit: 1_000, .. } if arm == "schema"),
        "{error}"
    );
    assert_eq!(error.exit_code(), 2);
    assert_eq!(counting.calls(), 0);

    let bench = temp.path().to_str().unwrap();
    let out = ontoform(&[
        "eval",
        "--arm",
        "schema",
        "--record",
        "--model",
        MODEL,
        "--context-limit",
        "1000",
        "--bench-dir",
        bench,
    ]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("arm `schema`"));
}

/// The binary replays the fixtures offline and prints the report.
#[test]
fn binary_replays_fixtures_offline() {
    let temp = common::copy_bench();
    common::copy_fixture_cache(temp.path());
    let bench = temp.path().to_str().unwrap();
    let first = ontoform(&["eval", "--arm", "schema", "--bench-dir", bench]);
    assert_eq!(
        first.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let second = ontoform(&["eval", "--arm", "schema", "--bench-dir", bench]);
    assert_eq!(first.stdout, second.stdout);
    assert!(String::from_utf8_lossy(&first.stdout).starts_with("# ACME Insurance benchmark"));
}

/// Total size in bytes of the files under `dir` (0 if it does not exist).
fn dir_size(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .map(|e| {
            let p = e.unwrap().path();
            if p.is_dir() {
                dir_size(&p)
            } else {
                std::fs::metadata(&p).unwrap().len()
            }
        })
        .sum()
}

/// AC11: `bench/cache/` stays within 10 MB.
#[test]
fn cache_within_size_limit() {
    assert!(dir_size(&bench_dir().join("cache")) <= 10_000_000);
}

/// Replays the committed caches with an executor that fails on any call.
async fn replay_committed() -> (ArmResult, usize) {
    let failing = common::FailingExecutor::always(NodeError::ProviderError("no call".into()));
    let result = run_with(&RunConfig::new(Arm::Schema, bench_dir()), &failing)
        .await
        .unwrap();
    (result, failing.calls())
}

/// AC6: the committed caches replay offline to the committed report, byte for byte.
#[tokio::test]
async fn baseline_replays_offline() {
    let (result, calls) = replay_committed().await;
    assert_eq!(calls, 0);
    let expected = std::fs::read_to_string(bench_dir().join("results/schema/report.md")).unwrap();
    assert_eq!(ontoform::bench::render_report(&result), expected);
}

/// AC13: the Results table of spec 00 matches the replayed report.
#[tokio::test]
async fn spec_results_match_replay() {
    use ontoform::bench::{bootstrap_ci, Outcome, Quadrant, BOOTSTRAP_RESAMPLES, BOOTSTRAP_SEED};
    let (result, _) = replay_committed().await;
    let pct = |f: f64| format!("{:.1}%", f * 100.0);
    let accuracy = |keep: &dyn Fn(Quadrant) -> bool| {
        let outcomes: Vec<&Outcome> = result
            .questions
            .iter()
            .filter(|q| keep(q.quadrant))
            .flat_map(|q| &q.outcomes)
            .collect();
        outcomes.iter().filter(|o| ***o == Outcome::Correct).count() as f64 / outcomes.len() as f64
    };
    let correct: Vec<Vec<bool>> = result
        .questions
        .iter()
        .map(|q| q.outcomes.iter().map(|o| *o == Outcome::Correct).collect())
        .collect();
    let ci = bootstrap_ci(&correct, BOOTSTRAP_RESAMPLES, BOOTSTRAP_SEED);
    let (first, last) = &result.recorded;
    let date = if first == last {
        first.clone()
    } else {
        format!("{first} to {last}")
    };
    let quadrants: Vec<String> = Quadrant::ALL
        .iter()
        .map(|q| pct(accuracy(&|x| x == *q)))
        .collect();
    let row = format!(
        "| `{}` | {} | {date} | {} | `{}` | {} ({} – {}) | {} |",
        result.run.model,
        result.run.temperature,
        result.run.runs,
        result.cache_dir,
        pct(ci.mean),
        pct(ci.lower),
        pct(ci.upper),
        quadrants.join(" | "),
    );
    let spec = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/specs/00-acme-harness.md"),
    )
    .unwrap();
    assert!(
        spec.contains(&row),
        "spec 00 Results table lacks the row:\n{row}"
    );
}

/// The clock of the committed baseline and the fixture cache (build decision B2).
fn baseline_clock() -> ontoform::bench::PinnedClock {
    ontoform::bench::PinnedClock::from_date("2026-12-22").unwrap()
}

/// B2: every form of SQLite's "now" reads the pinned date, at midnight UTC; run.toml records it
/// and a run.toml without it is refused.
#[tokio::test]
async fn clock_is_pinned() {
    use ontoform::bench::{Database, PinnedClock, QueryLimits, QueryOutcome, Value};
    let limits = QueryLimits::default();
    let one = |db: &Database, sql: &str| match db.query(sql, &limits).unwrap() {
        QueryOutcome::Rows { result, .. } => result.rows[0][0].clone(),
        other => panic!("{sql}: {other:?}"),
    };
    let text = |s: &str| Value::Text(s.to_owned());

    // A date that is not today, so a passing test cannot be the real clock.
    let db = Database::load(&acme_dir(), PinnedClock::from_date("2010-06-15").unwrap()).unwrap();
    let forms = [
        ("SELECT CURRENT_DATE", text("2010-06-15")),
        ("SELECT CURRENT_TIME", text("00:00:00")),
        ("SELECT CURRENT_TIMESTAMP", text("2010-06-15 00:00:00")),
        ("SELECT date('now')", text("2010-06-15")),
        ("SELECT date('NOW')", text("2010-06-15")),
        ("SELECT time('now')", text("00:00:00")),
        ("SELECT datetime('now')", text("2010-06-15 00:00:00")),
        ("SELECT julianday('now')", Value::Real(2_455_362.5)),
        ("SELECT unixepoch('now')", Value::Integer(1_276_560_000)),
        (
            "SELECT strftime('%Y-%m-%d %H:%M:%S', 'now')",
            text("2010-06-15 00:00:00"),
        ),
        (
            "SELECT timediff('now', '2010-06-14')",
            text("+0000-00-01 00:00:00.000"),
        ),
        ("SELECT date()", text("2010-06-15")),
        ("SELECT time()", text("00:00:00")),
        ("SELECT datetime()", text("2010-06-15 00:00:00")),
        ("SELECT julianday()", Value::Real(2_455_362.5)),
        ("SELECT unixepoch()", Value::Integer(1_276_560_000)),
        ("SELECT strftime('%s')", text("1276560000")),
        ("SELECT date('now', '+1 day')", text("2010-06-16")),
    ];
    for (sql, expected) in &forms {
        assert_eq!(&one(&db, sql), expected, "{sql}");
    }
    // Every connection of the database, and a second clock in the same process.
    assert_eq!(one(&db, "SELECT CURRENT_DATE"), text("2010-06-15"));
    let baseline = Database::load(&acme_dir(), baseline_clock()).unwrap();
    assert_eq!(
        one(&baseline, "SELECT CURRENT_TIMESTAMP"),
        text("2026-12-22 00:00:00")
    );
    assert_eq!(one(&db, "SELECT CURRENT_DATE"), text("2010-06-15"));

    // Malformed dates are refused.
    for bad in [
        "",
        "2026-02-30",
        "2026-12-22T00:00:00Z",
        "26-12-22",
        "2026-13-01",
    ] {
        assert!(PinnedClock::from_date(bad).is_err(), "{bad}");
    }

    // run.toml records the clock; without it a replay is refused before any call.
    let committed = std::fs::read_to_string(bench_dir().join("cache/schema/run.toml")).unwrap();
    assert!(committed.contains("clock = \"2026-12-22\""), "{committed}");
    let temp = common::copy_bench();
    common::copy_fixture_cache(temp.path());
    let run_toml = temp.path().join("cache/schema/run.toml");
    let fixture = std::fs::read_to_string(&run_toml).unwrap();
    assert!(fixture.contains("clock = \"2026-12-22\""), "{fixture}");
    let without: String = fixture
        .lines()
        .filter(|l| !l.starts_with("clock"))
        .map(|l| format!("{l}\n"))
        .collect();
    std::fs::write(&run_toml, without).unwrap();
    let error = replay(&RunConfig::new(Arm::Schema, temp.path()))
        .await
        .unwrap_err();
    assert_eq!(error.exit_code(), 2);
    assert!(error.to_string().contains("clock"), "{error}");
}

/// IQ_b4454e71's gold query is on file as reviewed and unchanged; replies are scored against
/// it as written. A gold query cannot be both overridden and reviewed.
#[test]
fn reviewed_gold_is_recorded() {
    use ontoform::bench::{load_overrides, load_questions, load_reviewed, scoring_queries};
    let acme = acme_dir();
    let questions = load_questions(&acme).unwrap();
    let reviewed = load_reviewed(&acme, &questions).unwrap();
    let pairs: Vec<(&str, &str)> = reviewed
        .iter()
        .map(|r| (r.question.as_str(), r.query.as_str()))
        .collect();
    assert_eq!(
        pairs,
        [(
            "IQ_b4454e71f05c688d787b89ad8d71e9b9",
            "query-4c609bb3-bc39-4c47-9e66-860e3e4598f4"
        )]
    );
    let question = questions
        .iter()
        .find(|q| q.id == "IQ_b4454e71f05c688d787b89ad8d71e9b9")
        .unwrap();
    let overrides = load_overrides(&acme, &questions).unwrap();
    let scoring = scoring_queries(question, &overrides);
    assert_eq!(scoring.len(), 1);
    assert_eq!(scoring[0].sql, question.gold[0].sql);

    // Reviewing an overridden gold query is refused.
    let temp = common::copy_bench();
    let path = temp.path().join("acme/gold-overrides.toml");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(
        &path,
        format!(
            "{text}\n[[reviewed]]\nquestion = \"{}\"\nquery = \"{}\"\nreason = \"test\"\n",
            overrides[0].question, overrides[0].query
        ),
    )
    .unwrap();
    let error = load_reviewed(&temp.path().join("acme"), &questions).unwrap_err();
    assert!(
        error.to_string().contains("both overridden and reviewed"),
        "{error}"
    );
}
