//! Integration tests of `ontoform extract` (spec 02). Every test runs without an API key and
//! without the network.

mod common_extract;

use common_extract::{
    acme_ddl, code_and_stderr, fixture, fixture_schema, root, run_in, sampled_names,
};
use ontoform::extract::sample;

/// AC10: `extract` is in the default build.
#[test]
fn extract_in_default_build() {
    let manifest: toml::Table = toml::from_str(
        &std::fs::read_to_string(root().join("Cargo.toml")).expect("read Cargo.toml"),
    )
    .expect("parse Cargo.toml");
    let default = manifest["features"]["default"]
        .as_array()
        .expect("features.default");
    assert!(default.iter().any(|f| f.as_str() == Some("extract")));
    let temp = tempfile::tempdir().expect("temp dir");
    let output = run_in(temp.path(), &["extract", "--help"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
}

/// AC9: alias model names are refused with exit 2 before any call, unless --allow-alias.
#[test]
fn refuses_alias_model() {
    let temp = tempfile::tempdir().expect("temp dir");
    let ddl = acme_ddl();
    let ddl = ddl.to_str().expect("utf-8 path");
    let cache = temp.path().join("cache.jsonl");
    let cache = cache.to_str().expect("utf-8 path");
    for model in ["openai:auto", "openai:latest", "openai:gpt-x-latest"] {
        let output = run_in(
            temp.path(),
            &["extract", "--ddl", ddl, "--model", model, "--cache", cache],
        );
        let (code, stderr) = code_and_stderr(&output);
        assert_eq!(code, 2, "{model}: {stderr}");
        assert!(stderr.contains("is an alias"), "{model}: {stderr}");
        assert!(!std::path::Path::new(cache).exists());
    }
    // --allow-alias lets the alias past the check; the run then stops at the missing cache.
    let output = run_in(
        temp.path(),
        &[
            "extract",
            "--ddl",
            ddl,
            "--model",
            "openai:auto",
            "--cache",
            cache,
            "--allow-alias",
        ],
    );
    let (code, stderr) = code_and_stderr(&output);
    assert_eq!(code, 2, "{stderr}");
    assert!(!stderr.contains("is an alias"), "{stderr}");
    assert!(stderr.contains("does not exist"), "{stderr}");
    // An exact version passes the check, and also stops at the missing cache.
    let output = run_in(
        temp.path(),
        &[
            "extract",
            "--ddl",
            ddl,
            "--model",
            "openai:gpt-oss-120b",
            "--cache",
            cache,
        ],
    );
    let (code, stderr) = code_and_stderr(&output);
    assert_eq!(code, 2, "{stderr}");
    assert!(stderr.contains("does not exist"), "{stderr}");
    assert!(!std::path::Path::new(cache).exists());
}

/// AC7, the `--docs` half: the benchmark's reference ontology, R2RML mapping and question file
/// are refused with exit 2, and no cache file is created.
#[test]
fn leak_check() {
    let temp = tempfile::tempdir().expect("temp dir");
    let ddl = acme_ddl();
    let cache = temp.path().join("cache.jsonl");
    for (file, of) in [
        ("bench/acme/ontology/insurance.ttl", "reference ontology"),
        (
            "bench/acme/data/data.world_P&C_Insurance_Ontology_V1.r2rml",
            "R2RML mapping",
        ),
        (
            "bench/acme/investigation/acme-benchmark.ttl",
            "question file",
        ),
    ] {
        // A copy under another name: the check is by content, not by path.
        let copy = temp.path().join("notes.md");
        std::fs::copy(root().join(file), &copy).expect("copy");
        let output = run_in(
            temp.path(),
            &[
                "extract",
                "--ddl",
                ddl.to_str().expect("utf-8"),
                "--model",
                "openai:gpt-oss-120b",
                "--cache",
                cache.to_str().expect("utf-8"),
                "--record",
                "--docs",
                copy.to_str().expect("utf-8"),
            ],
        );
        let (code, stderr) = code_and_stderr(&output);
        assert_eq!(code, 2, "{file}: {stderr}");
        assert!(stderr.contains(of), "{file}: {stderr}");
        assert!(!cache.exists());
    }
}

/// AC18, the library half: exactly the four columns of AC18 are sampled, with their values in
/// bytewise order; only the DDL tables' `.csv` files are opened; threshold 4 keeps three.
#[test]
fn sample_values_under_threshold() {
    let schema = fixture_schema("mini");
    let dir = fixture("mini/data");
    let sampling = sample(&dir, &schema, 50).expect("sample");
    assert_eq!(
        sampled_names(&sampling),
        vec![
            "Ticket_Log.Status_Code",
            "Ticket_Log.Wide_Code",
            "Visit.Visit_Site",
            "Visit.Agent_Ref",
        ]
    );
    let status = &sampling.columns[0].values;
    assert_eq!(status, &["zqst-done", "zqst-hold", "zqst-open"]);
    let wide = &sampling.columns[1].values;
    assert_eq!(wide.len(), 49);
    let mut sorted = wide.clone();
    sorted.sort();
    assert_eq!(wide, &sorted);
    assert_eq!(sampling.columns[2].values, ["zqs-1", "zqs-2"]);
    assert_eq!(sampling.columns[3].values, ["zqa-1", "zqa-2"]);
    let opened: Vec<String> = sampling
        .opened
        .iter()
        .map(|p| p.file_name().expect("name").to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        opened,
        vec!["TICKET_LOG.csv", "agent.csv", "VISIT.csv", "note_item.csv"]
    );
    assert_eq!(sampling.missing_tables, vec!["Sales_Order", "Sales_Line"]);

    let four = sample(&dir, &schema, 4).expect("sample");
    assert_eq!(
        sampled_names(&four),
        vec![
            "Ticket_Log.Status_Code",
            "Visit.Visit_Site",
            "Visit.Agent_Ref"
        ]
    );
}

/// P5: a field of only whitespace is empty for the threshold, the repeat rule and the
/// all-empty rule; values that are not empty are kept untrimmed.
#[test]
fn whitespace_fields_are_empty() {
    let schema = fixture_schema("whitespace");
    let dir = fixture("whitespace/data");
    let values = |threshold: usize| -> Vec<(String, Vec<String>)> {
        sample(&dir, &schema, threshold)
            .expect("sample")
            .columns
            .into_iter()
            .map(|c| (c.table, c.values))
            .collect()
    };
    let owned = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    assert_eq!(
        values(50),
        vec![
            ("W_One".to_owned(), owned(&["AG", "PH"])),
            ("W_Four".to_owned(), owned(&["a", "b", "c"])),
            ("W_Five".to_owned(), owned(&[" x "])),
        ]
    );
    // Untrimmed, `W_Four` would have 4 distinct values and fail threshold 4.
    assert!(values(4)
        .iter()
        .any(|(t, v)| t == "W_Four" && *v == owned(&["a", "b", "c"])));
}

/// A table matched by two `.csv` files is an input error, before any call.
#[test]
fn two_csv_files_for_one_table_are_refused() {
    let temp = tempfile::tempdir().expect("temp dir");
    std::fs::write(temp.path().join("w_one.csv"), "Row_No,Code\n1,a\n").expect("write");
    std::fs::write(temp.path().join("W_ONE.csv"), "Row_No,Code\n1,a\n").expect("write");
    let error = sample(temp.path(), &fixture_schema("whitespace"), 50).expect_err("refused");
    assert_eq!(error.exit_code(), 2);
    assert!(
        error.to_string().contains("both match table `W_One`"),
        "{error}"
    );
}

/// AC6: the same JSON answer converted 100 times, and a copy with every object's keys in
/// reverse order, give byte-identical TOML.
#[test]
fn json_to_toml_is_deterministic() {
    use ontoform::extract::answer::read_reviewer;
    use ontoform::extract::{header, to_toml};

    let schema = fixture_schema("mini");
    let answer = r#"{
        "name": "tickets",
        "description": "Tickets and visits.",
        "concepts": [
            {"name": "ticket", "table": "Ticket_Log", "description": "A logged ticket.",
             "attributes": [
                {"name": "status", "column": "Status_Code", "description": "Where it is.",
                 "values": {"zqst-open": "Open", "zqst-done": "Done", "zqst-hold": "On hold"}}
             ]},
            {"name": "visit", "table": "Visit"}
        ],
        "relationships": [
            {"name": "visit_agent", "from": "visit", "to": "ticket", "cardinality": "many-to-one",
             "join": [{"from": "Agent_Ref", "to": "Log_Id"}], "description": "d"}
        ],
        "metrics": [
            {"name": "tickets", "concept": "ticket", "aggregation": "count", "measure": "Log_Id",
             "filter": "Level_Num > 1", "grain": ["status"]}
        ],
        "rules": [{"name": "r", "statement": "s", "predicate": "Level_Num >= 1"}]
    }"#;
    let reversed = r#"{
        "rules": [{"predicate": "Level_Num >= 1", "statement": "s", "name": "r"}],
        "metrics": [
            {"grain": ["status"], "filter": "Level_Num > 1", "measure": "Log_Id",
             "aggregation": "count", "concept": "ticket", "name": "tickets"}
        ],
        "relationships": [
            {"description": "d", "join": [{"to": "Log_Id", "from": "Agent_Ref"}],
             "cardinality": "many-to-one", "to": "ticket", "from": "visit", "name": "visit_agent"}
        ],
        "concepts": [
            {"attributes": [
                {"values": {"zqst-hold": "On hold", "zqst-done": "Done", "zqst-open": "Open"},
                 "description": "Where it is.", "column": "Status_Code", "name": "status"}
             ], "description": "A logged ticket.", "table": "Ticket_Log", "name": "ticket"},
            {"table": "Visit", "name": "visit"}
        ],
        "description": "Tickets and visits.",
        "name": "tickets"
    }"#;
    let head = header("openai:m-1", &"0".repeat(64), None);
    let convert = |text: &str| to_toml(&head, &read_reviewer(text).expect("read"), &schema);
    let first = convert(answer);
    for _ in 0..100 {
        assert_eq!(convert(answer), first);
    }
    assert_eq!(convert(reversed), first);
    assert!(first.contains(
        "values = { zqst-done = \"Done\", zqst-hold = \"On hold\", zqst-open = \"Open\" }"
    ));
    assert!(first.contains("key = [\"Visit_Site\", \"Visit_No\"]"));
}
