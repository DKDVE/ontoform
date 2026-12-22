//! Integration tests for the ACME harness (spec 00).

mod common;

use std::path::{Path, PathBuf};

use ontoform::bench::{verify_checksums, BenchError, ChecksumProblem};

/// The repository's `bench/` directory.
fn bench_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("bench")
}

/// The vendored `bench/acme/` directory.
fn acme_dir() -> PathBuf {
    bench_dir().join("acme")
}

/// AC3: every vendored file matches its checksum; a changed, missing or extra file is named.
#[test]
fn vendored_data_matches_checksums() {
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

    let db = ontoform::bench::Database::load(&acme_dir()).unwrap();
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
    let db = Database::load(&acme).unwrap();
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
    let db = Database::load(&acme).unwrap();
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
    let db = Database::load(&acme).unwrap();
    let limits = QueryLimits::default();
    let before = gold_results(&db, &questions, &overrides, &limits).unwrap();
    for reply in [
        "```sql\nDELETE FROM claim\n```",
        "```sql\nCREATE TEMP TABLE claim AS SELECT * FROM main.claim LIMIT 0\n```",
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
