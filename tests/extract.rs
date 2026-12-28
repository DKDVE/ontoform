//! Integration tests of `ontoform extract` (spec 02). Every test runs without an API key and
//! without the network.

mod common_extract;

use std::path::Path;

use common_extract::{
    acme_ddl, acme_forbidden, cache_lines, cli_args, code_and_stderr, fixture, fixture_schema,
    mini_config, ontoform, replay_cli, root, run_extract, run_in, sampled_names, Failing, Scripted,
};
use ontoform::extract::{
    preamble, prepare, sample, ExtractError, Origin, BUSINESS_NAMES, NODE_IDS, NO_DOCS,
    NO_SAMPLED_COLUMNS, QUALITY_RULES,
};

/// The `concepts` answer of the mini scenario.
fn mini_concepts() -> String {
    r#"{"concepts": [
  {"name": "ticket", "table": "Ticket_Log", "description": "A logged ticket.", "attributes": [
    {"name": "status", "column": "Status_Code"},
    {"name": "wide", "column": "Wide_Code"},
    {"name": "level", "column": "Level_Num"}]},
  {"name": "agent", "table": "Agent"},
  {"name": "visit", "table": "Visit", "attributes": [
    {"name": "site", "column": "Visit_Site"},
    {"name": "agent_ref", "column": "Agent_Ref"}]},
  {"name": "order", "table": "Sales_Order", "attributes": [
    {"name": "ship_date", "column": "Ord_Ship_Dt"},
    {"name": "status", "column": "Ord_Status"}]},
  {"name": "order_line", "table": "Sales_Line", "attributes": [
    {"name": "quantity", "column": "Line_Qty"}]}
]}"#
    .to_owned()
}

fn mini_relationships() -> String {
    r#"{"relationships": [
  {"name": "visit_agent", "from": "visit", "to": "agent", "cardinality": "many-to-one",
   "join": [{"from": "Agent_Ref", "to": "Agent_Ref"}]},
  {"name": "line_order", "from": "order_line", "to": "order", "cardinality": "many-to-one",
   "join": [{"from": "Ord_Id", "to": "Ord_Id"}]}
]}"#
    .to_owned()
}

fn mini_metrics() -> String {
    r#"```json
{"metrics": [{"name": "ticket_count", "concept": "ticket", "aggregation": "count", "measure": "Log_Id"}]}
```"#
        .to_owned()
}

fn mini_rules() -> String {
    r#"{"rules": [{"name": "level_positive", "statement": "Levels start at 1.", "predicate": "Level_Num >= 1"}]}"#
        .to_owned()
}

/// The `values` of the wide column: its 49 sampled codes.
fn wide_values() -> String {
    (1..=49)
        .map(|i| format!("\"zqw{i:02}\": \"Code {i}\""))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The reviewer's answer of the mini scenario, with `values` on the four sampled columns and a
/// description on every concept, attribute, relationship and metric (02.23).
fn mini_reviewer() -> String {
    format!(
        r#"{{"name": "mini", "description": "Tickets, agents and visits.",
"concepts": [
  {{"name": "ticket", "table": "Ticket_Log", "description": "A logged ticket.", "attributes": [
    {{"name": "status", "column": "Status_Code",
      "values": {{"zqst-open": "Open", "zqst-hold": "On hold", "zqst-done": "Done"}}, "description": "Where the ticket stands."}},
    {{"name": "wide", "column": "Wide_Code", "values": {{{}}}, "description": "A broad grouping."}},
    {{"name": "level", "column": "Level_Num", "description": "How urgent the ticket is."}}]}},
  {{"name": "agent", "table": "Agent", "description": "A person who makes visits."}},
  {{"name": "visit", "table": "Visit", "description": "A visit to a site.", "attributes": [
    {{"name": "site", "column": "Visit_Site", "values": {{"zqs-1": "North", "zqs-2": "South"}}, "description": "Where the visit took place."}},
    {{"name": "agent_ref", "column": "Agent_Ref", "values": {{"zqa-1": "First", "zqa-2": "Second"}}, "description": "Who made the visit."}}]}},
  {{"name": "order", "table": "Sales_Order", "description": "A sales order.", "attributes": [
    {{"name": "ship_date", "column": "Ord_Ship_Dt", "description": "When the order shipped."}},
    {{"name": "status", "column": "Ord_Status", "description": "Where the order stands."}}]}},
  {{"name": "order_line", "table": "Sales_Line", "description": "One line of an order.", "attributes": [
    {{"name": "quantity", "column": "Line_Qty", "description": "How many units."}}]}}
],
"relationships": [
  {{"name": "visit_agent", "from": "visit", "to": "agent", "cardinality": "many-to-one",
   "join": [{{"from": "Agent_Ref", "to": "Agent_Ref"}}], "description": "The agent who made the visit."}},
  {{"name": "line_order", "from": "order_line", "to": "order", "cardinality": "many-to-one",
   "join": [{{"from": "Ord_Id", "to": "Ord_Id"}}], "description": "The order a line belongs to."}}
],
"metrics": [{{"name": "ticket_count", "concept": "ticket", "aggregation": "count", "measure": "Log_Id", "description": "How many tickets were logged."}}],
"rules": [{{"name": "level_positive", "statement": "Levels start at 1.", "predicate": "Level_Num >= 1"}}]}}"#,
        wide_values()
    )
}

/// The mini scenario's answers, with `reviewer` as the reviewer's answer at every attempt.
fn mini_answers(reviewer: String) -> Vec<(&'static str, Option<u32>, String)> {
    vec![
        ("concepts", None, mini_concepts()),
        ("relationships", None, mini_relationships()),
        ("metrics", None, mini_metrics()),
        ("rules", None, mini_rules()),
        ("reviewer", None, reviewer),
    ]
}

/// Every distinctive string of `mini/data`: the fields that start with `zq` or `zz`.
fn mini_data_strings() -> Vec<String> {
    let mut strings = Vec::new();
    for entry in std::fs::read_dir(fixture("mini/data")).expect("read dir") {
        let text = std::fs::read_to_string(entry.expect("entry").path()).expect("read");
        for field in text.split([',', '\n', '"', ' ']) {
            if field.starts_with("zq") || field.starts_with("zz") {
                strings.push(field.to_owned());
            }
        }
    }
    strings.sort();
    strings.dedup();
    strings
}

/// `check`'s exit code for `draft` against the DDL at `ddl`.
fn check_exit(draft: &Path, ddl: &Path) -> (u8, Vec<String>) {
    let (parsed, schema) = ontoform::check::load(draft, ddl).expect("load");
    let diagnostics = ontoform::check::check(&parsed, &schema);
    let lines = diagnostics
        .iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect();
    (ontoform::check::exit_code(&diagnostics, false), lines)
}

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
#[tokio::test]
async fn leak_check() {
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

    // The text ontoform supplies to each node in a replay of the committed ACME cache: no
    // question, gold query, comment, unknown label or mapping value. Labels are allowed when
    // they occur in the DDL or the sampled values (there are no docs).
    let (extraction, _temp) = acme_replay().await;
    let sampled: String = extraction
        .calls
        .iter()
        .flat_map(|c| &c.sections)
        .filter(|s| s.id == "sampled_values")
        .map(|s| s.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(sampled.contains("\"AG\""), "{sampled}");
    let forbidden = acme_forbidden(&sampled);
    for call in &extraction.calls {
        let supplied = call
            .sections
            .iter()
            .filter(|s| s.origin == Origin::Supplied)
            .map(|s| s.text.as_str());
        for text in std::iter::once(call.preamble.as_str()).chain(supplied) {
            for string in &forbidden {
                assert!(
                    !text.contains(string.as_str()),
                    "`{string}` in node {}",
                    call.node
                );
            }
        }
    }

    // The fixed wordings ontoform supplies: preambles, input templates and the problem
    // templates of `quality`.
    let forbidden = acme_forbidden("");
    assert!(forbidden.len() > 100, "{}", forbidden.len());
    for text in fixed_texts() {
        for string in &forbidden {
            assert!(!text.contains(string.as_str()), "`{string}` in {text}");
        }
    }
}

/// AC18, the library half: exactly the four columns of AC18 are sampled, with their values in
/// bytewise order; only the DDL tables' `.csv` files are opened; threshold 4 keeps three.
#[tokio::test]
async fn sample_values_under_threshold() {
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

    // Through the pipeline: the values reach every prompt; the unread files' strings reach no
    // prompt and no draft; the draft carries the values, passes `check` and names exactly the
    // sampled columns.
    let temp = tempfile::tempdir().expect("temp dir");
    let config = mini_config(temp.path(), &[], true);
    let extraction = run_extract(
        &config,
        Box::new(Scripted::new(mini_answers(mini_reviewer()))),
    )
    .await
    .expect("run");
    for call in &extraction.calls {
        let sampled = call
            .sections
            .iter()
            .find(|s| s.id == "sampled_values")
            .expect("sampled_values section");
        assert_eq!(sampled.origin, Origin::Supplied);
        let lines: Vec<&str> = sampled.text.lines().collect();
        assert_eq!(lines.len(), 4);
        assert!(lines[1].starts_with("Ticket_Log.Wide_Code: [\"zqw01\",\"zqw02\","));
        for probe in [
            "zz-stray-probe",
            "zz-r2rml-probe",
            "zz-upper-csv-probe",
            "zqref-1",
            "zqx01",
            "zqagent-1",
            "zqnote-a",
        ] {
            assert!(!call.message.contains(probe), "{probe}");
        }
    }
    for probe in ["zz-stray-probe", "zz-r2rml-probe", "zz-upper-csv-probe"] {
        assert!(!extraction.draft.contains(probe));
    }
    assert!(extraction
        .draft
        .contains("values = { zqa-1 = \"First\", zqa-2 = \"Second\" }"));
    assert!(extraction.draft.contains("zqw49 = \"Code 49\""));
    let line = extraction
        .draft
        .lines()
        .find(|l| l.starts_with(ontoform::extract::SAMPLE_VALUES_PREFIX))
        .expect("sampling line");
    assert_eq!(
        line,
        "# sample-values: yes; threshold 50; columns Ticket_Log.Status_Code, Ticket_Log.Wide_Code, Visit.Visit_Site, Visit.Agent_Ref"
    );
    let (code, diagnostics) = check_exit(&config.output, &config.ddl);
    assert_eq!(code, 0, "{diagnostics:?}");

    // Sampled values that push `concepts` past the limit fail naming `concepts`.
    let mut plain = mini_config(temp.path(), &[], false);
    plain.cache = temp.path().join("plain.jsonl");
    plain.output = temp.path().join("plain.toml");
    let without = run_extract(
        &plain,
        Box::new(Scripted::new(mini_answers(mini_reviewer()))),
    )
    .await
    .expect("run");
    let first = &without.calls[0];
    let mut tight = mini_config(temp.path(), &[], true);
    tight.cache = temp.path().join("tight.jsonl");
    tight.output = temp.path().join("tight.toml");
    tight.context_limit = first.preamble.len() + first.message.len() + 100;
    let scripted = Scripted::new(mini_answers(mini_reviewer()));
    match run_extract(&tight, Box::new(scripted.clone())).await {
        Err(ExtractError::ContextTooLarge { node, .. }) => assert_eq!(node, "concepts"),
        other => panic!("expected ContextTooLarge, got {other:?}"),
    }
    assert!(scripted.seen().is_empty());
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

/// AC3: five nodes in the order of 02.1; each node's inputs are the DDL, the docs, the sampled
/// values and every earlier node's answer (02.12, 02.17), and its message contains them all.
#[tokio::test]
async fn pipeline_has_five_nodes() {
    let temp = tempfile::tempdir().expect("temp dir");
    let config = mini_config(temp.path(), &["b-guide.md", "a-intro.txt"], true);
    let scripted = Scripted::new(mini_answers(mini_reviewer()));
    let extraction = run_extract(&config, Box::new(scripted.clone()))
        .await
        .expect("extract");
    let nodes: Vec<&str> = extraction.calls.iter().map(|c| c.node.as_str()).collect();
    assert_eq!(nodes, NODE_IDS);
    let base = ["ddl", "docs", "sampled_values"];
    for (index, seen) in scripted.seen().iter().enumerate() {
        let mut expected: Vec<&str> = base.to_vec();
        expected.extend(&NODE_IDS[..index]);
        assert_eq!(seen.inputs, expected, "node {}", seen.node);
    }
    let ddl = std::fs::read_to_string(&config.ddl).expect("ddl");
    let docs: Vec<String> = config
        .docs
        .iter()
        .map(|d| std::fs::read_to_string(d).expect("doc"))
        .collect();
    let answers = [
        mini_concepts(),
        mini_relationships(),
        mini_metrics(),
        mini_rules(),
    ];
    for (index, call) in extraction.calls.iter().enumerate() {
        assert!(call.message.contains(&ddl));
        for doc in &docs {
            assert!(call.message.contains(doc.as_str()), "{}", call.node);
        }
        assert!(call
            .message
            .contains("Ticket_Log.Status_Code: [\"zqst-done\",\"zqst-hold\",\"zqst-open\"]"));
        assert!(call
            .message
            .contains("Visit.Agent_Ref: [\"zqa-1\",\"zqa-2\"]"));
        for answer in &answers[..index] {
            assert!(call.message.contains(answer.as_str()), "{}", call.node);
        }
        assert_eq!(call.preamble, preamble(index));
    }
}

/// AC4: a library replay of the committed ACME cache with a failing inner executor sees no
/// call and gives the committed draft; and a run recorded with `Scripted`, with one
/// earlier-node repair and one reviewer repair, replays with a failing inner executor to the
/// same draft.
#[tokio::test]
async fn no_call_bypasses_cache() {
    let before = std::fs::read(acme_fixture("cache.jsonl")).expect("read cache");
    let failing = Failing::default();
    let temp = tempfile::tempdir().expect("temp dir");
    let config = acme_config(temp.path());
    let extraction = run_extract(&config, Box::new(failing.clone()))
        .await
        .expect("replay");
    assert_eq!(failing.calls(), 0);
    assert_eq!(extraction.live_calls, 0);
    assert_matches_acme_draft(extraction.draft.as_bytes());
    assert_eq!(
        std::fs::read(acme_fixture("cache.jsonl")).expect("read cache"),
        before
    );

    let temp = tempfile::tempdir().expect("temp dir");
    let config = mini_config(temp.path(), &["a-intro.txt"], true);
    let bad_reviewer = mini_reviewer().replace("\"table\": \"Agent\"", "\"table\": \"Agents\"");
    let mut answers = mini_answers(mini_reviewer());
    answers.push(("metrics", Some(0), "not json".to_owned()));
    answers.push(("reviewer", Some(0), bad_reviewer));
    let scripted = Scripted::new(answers);
    let recorded = run_extract(&config, Box::new(scripted.clone()))
        .await
        .expect("record");
    assert_eq!(
        scripted.nodes_seen(),
        [
            ("concepts", 0),
            ("relationships", 0),
            ("metrics", 0),
            ("metrics", 1),
            ("rules", 0),
            ("reviewer", 0),
            ("reviewer", 1)
        ]
        .map(|(n, a)| (n.to_owned(), a))
    );
    assert_eq!(recorded.live_calls, 7);
    assert_eq!(cache_lines(&config.cache), 7);

    let mut replay = config.clone();
    replay.record = false;
    replay.force = true;
    let failing = Failing::default();
    let replayed = run_extract(&replay, Box::new(failing.clone()))
        .await
        .expect("replay");
    assert_eq!(failing.calls(), 0);
    assert_eq!(replayed.live_calls, 0);
    assert_eq!(replayed.draft, recorded.draft);
    assert_eq!(replayed.calls, recorded.calls);
    assert_eq!(cache_lines(&config.cache), 7);
}

/// AC11: a context over the limit fails before that node's call, naming the node; no later
/// node is called.
#[tokio::test]
async fn oversized_context_fails() {
    let temp = tempfile::tempdir().expect("temp dir");
    let config = mini_config(temp.path(), &[], false);
    let long = format!(
        "{{\"relationships\": [{{\"name\": \"r\", \"from\": \"a\", \"to\": \"b\", \"cardinality\": \"one-to-one\", \"description\": \"{}\"}}]}}",
        "x".repeat(70_000)
    );
    let mut answers = mini_answers(mini_reviewer());
    answers[1] = ("relationships", None, long);
    let scripted = Scripted::new(answers);
    let error = run_extract(&config, Box::new(scripted.clone()))
        .await
        .expect_err("too large");
    match &error {
        ExtractError::ContextTooLarge {
            node,
            attempt,
            limit,
            ..
        } => {
            assert_eq!(node, "metrics");
            assert_eq!(*attempt, 0);
            assert_eq!(*limit, 65_536);
        }
        other => panic!("expected ContextTooLarge, got {other:?}"),
    }
    assert_eq!(error.exit_code(), 1);
    assert_eq!(
        scripted.nodes_seen(),
        [("concepts".to_owned(), 0), ("relationships".to_owned(), 0)]
    );
    assert!(!config.output.exists());
}

/// Copies the `mini` fixture under `root`.
fn copy_mini(root: &Path) {
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).expect("mkdir");
        for entry in std::fs::read_dir(from).expect("read dir") {
            let entry = entry.expect("entry");
            let target = to.join(entry.file_name());
            if entry.file_type().expect("type").is_dir() {
                copy(&entry.path(), &target);
            } else {
                std::fs::copy(entry.path(), &target).expect("copy");
            }
        }
    }
    copy(&fixture("mini"), &root.join("mini"));
}

/// AC13: moving the inputs to another root, giving `--docs` in another order and running from
/// another directory changes neither the cache keys nor the draft; no prompt holds a path.
#[tokio::test]
async fn machine_independent() {
    let one = tempfile::tempdir().expect("temp dir");
    let two = tempfile::tempdir().expect("temp dir");
    copy_mini(one.path());
    copy_mini(two.path());
    let config_at = |root: &Path, docs: [&str; 2]| {
        let mini = root.join("mini");
        let mut config = ontoform::extract::ExtractConfig::new(
            mini.join("schema.ddl"),
            "openai:test-model-1",
            one.path().join("cache.jsonl"),
        );
        config.docs = docs.iter().map(|d| mini.join("docs").join(d)).collect();
        config.sample_values = Some(mini.join("data"));
        config.output = root.join("ontology.toml");
        config
    };
    let mut first = config_at(one.path(), ["b-guide.md", "a-intro.txt"]);
    first.record = true;
    let recorded = run_extract(
        &first,
        Box::new(Scripted::new(mini_answers(mini_reviewer()))),
    )
    .await
    .expect("record");
    let second = config_at(two.path(), ["a-intro.txt", "b-guide.md"]);
    let failing = Failing::default();
    let replayed = run_extract(&second, Box::new(failing.clone()))
        .await
        .expect("replay");
    assert_eq!(failing.calls(), 0);
    assert_eq!(replayed.draft, recorded.draft);
    let alpha = "zz-doc-alpha";
    let beta = "zz-doc-beta";
    for call in &replayed.calls {
        for root in [one.path(), two.path()] {
            assert!(!call.message.contains(&root.display().to_string()));
        }
        let (a, b) = (call.message.find(alpha), call.message.find(beta));
        assert!(a.is_some() && b.is_some() && a < b, "docs in path order");
        assert!(call.message.contains("### Document 1\n\nzz-doc-alpha"));
    }

    // The binary replays the same cache with relative paths from another working directory.
    let cache = one.path().join("cache.jsonl");
    let output = ontoform()
        .current_dir(two.path())
        .args([
            "extract",
            "--ddl",
            "mini/schema.ddl",
            "--model",
            "openai:test-model-1",
            "--cache",
            cache.to_str().expect("utf-8"),
            "--docs",
            "mini/docs/b-guide.md",
            "--docs",
            "mini/docs/a-intro.txt",
            "--sample-values",
            "mini/data",
            "--output",
            "cli.toml",
        ])
        .output()
        .expect("run");
    let (code, stderr) = code_and_stderr(&output);
    assert_eq!(code, 0, "{stderr}");
    let written = std::fs::read_to_string(two.path().join("cli.toml")).expect("draft");
    assert_eq!(written, recorded.draft);
}

/// AC8: the header gives the version, the model, the cache's SHA-256 and the sampling, and
/// nothing that depends on the machine or the clock.
#[tokio::test]
async fn header_names_version_model_cache() {
    let version = env!("CARGO_PKG_VERSION");
    for sample in [false, true] {
        let temp = tempfile::tempdir().expect("temp dir");
        let config = mini_config(temp.path(), &[], sample);
        let extraction = run_extract(
            &config,
            Box::new(Scripted::new(mini_answers(mini_reviewer()))),
        )
        .await
        .expect("record");
        let sampling = if sample {
            "yes; threshold 50; columns Ticket_Log.Status_Code, Ticket_Log.Wide_Code, Visit.Visit_Site, Visit.Agent_Ref"
        } else {
            "no"
        };
        let expected = format!(
            "# Draft ontology generated by `ontoform extract`. Review it before merging.\n\
             # ontoform-version: {version}\n\
             # model: openai:test-model-1\n\
             # cache-sha256: {}\n\
             # sample-values: {sampling}\n\nformat = 1\n",
            sha256_of(&config.cache)
        );
        assert!(
            extraction.draft.starts_with(&expected),
            "{}",
            extraction.draft
        );
        let written = std::fs::read_to_string(&config.output).expect("draft");
        assert_eq!(written, extraction.draft);

        // Two replays from different directories, time zones and homes give the same file.
        let mut drafts = Vec::new();
        for (dir, tz, home) in [
            (temp.path().to_owned(), "UTC", "/nonexistent-a"),
            (root(), "Asia/Kolkata", "/nonexistent-b"),
        ] {
            let _ = std::fs::remove_file(&config.output);
            let output = ontoform()
                .current_dir(&dir)
                .env("TZ", tz)
                .env("HOME", home)
                .args(cli_args(&config))
                .output()
                .expect("run");
            let (code, stderr) = code_and_stderr(&output);
            assert_eq!(code, 0, "{stderr}");
            drafts.push(std::fs::read_to_string(&config.output).expect("draft"));
        }
        assert_eq!(drafts[0], drafts[1]);
        assert_eq!(drafts[0], extraction.draft);
        let header: Vec<&str> = drafts[0]
            .lines()
            .take_while(|l| l.starts_with('#'))
            .collect();
        assert_eq!(header.len(), 5);
        for line in header {
            assert!(!line.contains('/') && !line.contains('\\'), "{line}");
            let digits: Vec<char> = line.chars().collect();
            let dated = digits
                .windows(5)
                .any(|w| w[..4].iter().all(char::is_ascii_digit) && (w[4] == '-' || w[4] == '/'));
            assert!(!dated, "{line}");
        }
    }
}

/// Splits `text` into identifiers: runs of ASCII letters, digits and `_`.
fn identifiers(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

/// The table and column names of the ACME DDL that contain `_`.
fn acme_multiword_names() -> Vec<String> {
    let text = std::fs::read_to_string(acme_ddl()).expect("ddl");
    let schema = ontoform::schema::parse_ddl(&text).expect("parse");
    let mut names: Vec<String> = Vec::new();
    for table in &schema.tables {
        names.push(table.name.to_ascii_lowercase());
        names.extend(table.columns.iter().map(|c| c.name.to_ascii_lowercase()));
    }
    names.retain(|n| n.contains('_'));
    names.sort();
    names.dedup();
    names
}

/// AC19: every preamble asks for business names; no template names a multi-word ACME table or
/// column.
#[test]
fn prompt_asks_for_business_names() {
    let names = acme_multiword_names();
    assert!(names.contains(&"company_claim_number".to_owned()));
    assert!(names.contains(&"agreement_party_role".to_owned()));
    for text in (0..5).map(preamble) {
        assert!(text.contains(BUSINESS_NAMES));
        assert!(text.contains(QUALITY_RULES));
    }
    assert!(preamble(0).contains(
        "When a column is listed in `sampled_values`, give it an attribute on the concept of its table."
    ));
    assert!(preamble(4).contains(
        "An attribute whose column is listed in `sampled_values` must stay, on the same concept, under the same name, with the same column, and its concept keeps its table."
    ));
    for text in &fixed_texts() {
        for word in identifiers(text) {
            assert!(!names.contains(&word), "template names `{word}`");
        }
    }
}

/// AC17: without `--sample-values`, no data file is opened and no prompt holds a value of the
/// fixture's data.
#[tokio::test]
async fn no_data_without_sample_values() {
    let temp = tempfile::tempdir().expect("temp dir");
    let config = mini_config(temp.path(), &["a-intro.txt"], false);
    let prepared = prepare(&config).expect("prepare");
    assert!(prepared.sampling.is_none());
    let extraction = run_extract(
        &config,
        Box::new(Scripted::new(mini_answers(mini_reviewer()))),
    )
    .await
    .expect("run");
    let strings = mini_data_strings();
    assert!(strings.len() > 60, "{strings:?}");
    for call in &extraction.calls {
        assert!(call.sections.iter().all(|s| s.id != "sampled_values"));
        for value in &strings {
            assert!(
                !call.message.contains(value.as_str()),
                "{value} in {}",
                call.node
            );
        }
    }
    assert!(!extraction.draft.contains("values ="));
}

/// The lower-case hex SHA-256 of a file, computed with the `sha2` crate.
fn sha256_of(path: &Path) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(std::fs::read(path).expect("read"))
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The mini answers, with the reviewer answering `reviewer[n]` at attempt `n` and the last of
/// them at every later attempt.
fn reviewer_script(reviewer: &[String]) -> Scripted {
    let mut answers = mini_answers(reviewer.last().cloned().unwrap_or_default());
    for (attempt, answer) in reviewer.iter().enumerate() {
        answers.push(("reviewer", Some(attempt as u32), answer.clone()));
    }
    Scripted::new(answers)
}

/// The `problems` section of each reviewer repair `scripted` saw.
fn problems_seen(scripted: &Scripted) -> Vec<String> {
    scripted
        .seen()
        .into_iter()
        .filter(|s| s.node == "reviewer" && s.attempt > 0)
        .map(|s| s.texts.get("problems").cloned().unwrap_or_default())
        .collect()
}

/// The mini reviewer answer with `table: "Agent"` misspelt, which `check` reports.
fn unknown_table_reviewer() -> String {
    mini_reviewer().replace("\"table\": \"Agent\"", "\"table\": \"Agents\"")
}

/// AC5: a draft that fails `check` is sent back at most 3 times; then exit 1, the diagnostics
/// on stderr and no file.
#[tokio::test]
async fn invalid_draft_is_repaired_then_refused() {
    let temp = tempfile::tempdir().expect("temp dir");
    let config = mini_config(temp.path(), &[], true);
    let scripted = reviewer_script(&[unknown_table_reviewer()]);
    let error = run_extract(&config, Box::new(scripted.clone()))
        .await
        .expect_err("refused");
    let reviewer_calls: Vec<u32> = scripted
        .nodes_seen()
        .into_iter()
        .filter(|(n, _)| n == "reviewer")
        .map(|(_, a)| a)
        .collect();
    assert_eq!(reviewer_calls, [0, 1, 2, 3]);
    for problems in problems_seen(&scripted) {
        assert!(problems.contains("error[unknown-table]"), "{problems}");
    }
    assert_eq!(cache_lines(&config.cache), 8);
    let ExtractError::Refused { problems } = &error else {
        panic!("expected Refused, got {error:?}");
    };
    assert!(problems
        .iter()
        .any(|p| p.starts_with("error[unknown-table]")));
    assert_eq!(error.exit_code(), 1);
    assert!(error.to_string().contains("error[unknown-table]"));
    assert!(!config.output.exists());
    assert!(!temp.path().join("ontology.toml.tmp").exists());

    let cli = replay_cli(&config);
    assert_eq!(cli.code, 1, "{}", cli.stderr);
    for problem in problems {
        assert!(cli.stderr.contains(problem.as_str()), "{}", cli.stderr);
    }
    assert!(!cli.output_exists);

    // Repaired at attempt 2: the draft is written.
    let temp = tempfile::tempdir().expect("temp dir");
    let config = mini_config(temp.path(), &[], true);
    let bad = unknown_table_reviewer();
    let scripted = reviewer_script(&[bad.clone(), bad, mini_reviewer()]);
    let extraction = run_extract(&config, Box::new(scripted.clone()))
        .await
        .expect("repaired");
    assert_eq!(extraction.calls.last().map(|c| c.attempt), Some(2));
    assert!(config.output.exists());
}

/// P1: an earlier node's answer that is not JSON of its shape is repaired up to 3 times, each a
/// fresh call; the repair line never quotes the model's text.
#[tokio::test]
async fn intermediate_answer_is_repaired_then_refused() {
    let temp = tempfile::tempdir().expect("temp dir");
    let config = mini_config(temp.path(), &[], false);
    let mut answers = mini_answers(mini_reviewer());
    answers.push(("metrics", Some(0), "zq-leak-probe {".to_owned()));
    answers.push((
        "metrics",
        Some(1),
        r#"{"metrics": [{"label": "zq-leak-probe"}]}"#.to_owned(),
    ));
    let scripted = Scripted::new(answers);
    let extraction = run_extract(&config, Box::new(scripted.clone()))
        .await
        .expect("repaired");
    let metrics: Vec<_> = scripted
        .seen()
        .into_iter()
        .filter(|s| s.node == "metrics")
        .collect();
    assert_eq!(metrics.len(), 3);
    let repair = |n: usize| metrics[n].texts.get("repair").cloned().unwrap_or_default();
    assert!(repair(1)
        .starts_with("Repair attempt 1 of 3. Your previous answer is not valid: expected value"));
    assert_eq!(
        repair(2),
        "Repair attempt 2 of 3. Your previous answer is not valid: item 1 of \"metrics\" has no string \"name\"."
    );
    for seen in &metrics[1..] {
        assert!(seen.texts["previous_answer"].contains("zq-leak-probe"));
        assert!(!seen.texts["repair"].contains("zq-leak-probe"));
    }
    assert_eq!(cache_lines(&config.cache), 7);
    for later in scripted
        .seen()
        .into_iter()
        .filter(|s| s.node == "rules" || s.node == "reviewer")
    {
        assert_eq!(later.texts["metrics"], mini_metrics());
        assert!(!later.texts.values().any(|t| t.contains("zq-leak-probe")));
    }
    let mut replay = config.clone();
    replay.record = false;
    replay.force = true;
    let failing = Failing::default();
    let replayed = run_extract(&replay, Box::new(failing.clone()))
        .await
        .expect("replay");
    assert_eq!(failing.calls(), 0);
    assert_eq!(replayed.draft, extraction.draft);

    // Never valid: 4 calls, then NotJson, exit 1, no later node and no file.
    let temp = tempfile::tempdir().expect("temp dir");
    let config = mini_config(temp.path(), &[], false);
    let mut answers = mini_answers(mini_reviewer());
    answers[2] = ("metrics", None, "{\"metrics\": 1}".to_owned());
    let scripted = Scripted::new(answers);
    let error = run_extract(&config, Box::new(scripted.clone()))
        .await
        .expect_err("refused");
    match &error {
        ExtractError::NotJson { node, attempt, .. } => {
            assert_eq!(node, "metrics");
            assert_eq!(*attempt, 3);
        }
        other => panic!("expected NotJson, got {other:?}"),
    }
    assert_eq!(error.exit_code(), 1);
    let nodes: Vec<String> = scripted.nodes_seen().into_iter().map(|(n, _)| n).collect();
    assert_eq!(nodes.iter().filter(|n| *n == "metrics").count(), 4);
    assert!(!nodes.iter().any(|n| n == "rules" || n == "reviewer"));
    let cli = replay_cli(&config);
    assert_eq!(cli.code, 1, "{}", cli.stderr);
    assert!(
        cli.stderr.contains("node `metrics`, attempt 3"),
        "{}",
        cli.stderr
    );
    assert!(!cli.output_exists);
}

/// AC16: a reviewer answer that adds a concept, relationship, metric or rule is repaired; one
/// that only corrects or removes entries is accepted.
#[tokio::test]
async fn reviewer_cannot_add() {
    let agent = "{\"name\": \"agent\", \"table\": \"Agent\", \"description\": \"A person who makes visits.\"}";
    assert!(mini_reviewer().contains(agent), "fixture text changed");
    let added_concept = mini_reviewer().replace(
        agent,
        &format!("{agent}, {{\"name\": \"ghost\", \"table\": \"Agent\"}}"),
    );
    let added_others = mini_reviewer()
        .replace(
            "\"relationships\": [",
            "\"relationships\": [{\"name\": \"ghost_rel\", \"from\": \"visit\", \"to\": \"agent\", \"cardinality\": \"many-to-one\", \"join\": [{\"from\": \"Agent_Ref\", \"to\": \"Agent_Ref\"}]}, ",
        )
        .replace(
            "\"metrics\": [",
            "\"metrics\": [{\"name\": \"ghost_metric\", \"concept\": \"ticket\", \"aggregation\": \"count\", \"measure\": \"Log_Id\"}, ",
        )
        .replace(
            "\"rules\": [",
            "\"rules\": [{\"name\": \"ghost_rule\", \"statement\": \"s\"}, ",
        );
    for (bad, expected) in [
        (added_concept, vec!["reviewer added concept `ghost`"]),
        (
            added_others,
            vec![
                "reviewer added relationship `ghost_rel`",
                "reviewer added metric `ghost_metric`",
                "reviewer added rule `ghost_rule`",
            ],
        ),
    ] {
        let temp = tempfile::tempdir().expect("temp dir");
        let config = mini_config(temp.path(), &[], true);
        let scripted = reviewer_script(&[bad, mini_reviewer()]);
        run_extract(&config, Box::new(scripted.clone()))
            .await
            .expect("repaired");
        let problems = problems_seen(&scripted);
        assert_eq!(problems.len(), 1);
        for text in expected {
            assert!(problems[0].contains(text), "{}", problems[0]);
        }
    }

    // Dropping a metric and fixing a description is accepted without a repair.
    let metrics = "\"metrics\": [{\"name\": \"ticket_count\", \"concept\": \"ticket\", \"aggregation\": \"count\", \"measure\": \"Log_Id\", \"description\": \"How many tickets were logged.\"}]";
    assert!(mini_reviewer().contains(metrics), "fixture text changed");
    let corrected = mini_reviewer()
        .replace(metrics, "\"metrics\": []")
        .replace("A logged ticket.", "A support ticket.");
    let temp = tempfile::tempdir().expect("temp dir");
    let config = mini_config(temp.path(), &[], true);
    let scripted = reviewer_script(&[corrected]);
    let extraction = run_extract(&config, Box::new(scripted.clone()))
        .await
        .expect("accepted");
    assert!(problems_seen(&scripted).is_empty());
    assert!(extraction.draft.contains("A support ticket."));
    assert!(!extraction.draft.contains("[[metrics]]"));

    // With sampling on, an attribute of a sampled column may not be removed or moved (02.28);
    // with sampling off, removing it is accepted.
    let (_temp, _config, scripted, result) =
        run_reviewer(true, &[no_site(), mini_reviewer()]).await;
    result.expect("repaired");
    assert_eq!(problems_seen(&scripted), [REMOVED_SITE]);
    let (_temp, _config, scripted, result) = run_reviewer(false, &[no_site()]).await;
    result.expect("accepted");
    assert!(problems_seen(&scripted).is_empty());
    let (_temp, _config, scripted, result) =
        run_reviewer(true, &[status_on_ref_number(), mini_reviewer()]).await;
    result.expect("repaired");
    assert_eq!(problems_seen(&scripted), [CHANGED_STATUS]);
}

/// P4: an attribute absent from the reviewer's input, as the pair (concept, attribute), is an
/// addition and goes to the repair loop.
#[tokio::test]
async fn reviewer_cannot_add_attributes() {
    let order = "{\"name\": \"order\", \"table\": \"Sales_Order\", \"description\": \"A sales order.\", \"attributes\": [\n    {\"name\": \"ship_date\", \"column\": \"Ord_Ship_Dt\", \"description\": \"When the order shipped.\"},\n    {\"name\": \"status\", \"column\": \"Ord_Status\", \"description\": \"Where the order stands.\"}]}";
    let line = "{\"name\": \"order_line\", \"table\": \"Sales_Line\", \"description\": \"One line of an order.\", \"attributes\": [\n    {\"name\": \"quantity\", \"column\": \"Line_Qty\", \"description\": \"How many units.\"}]}";
    assert!(mini_reviewer().contains(order), "fixture text changed");
    assert!(mini_reviewer().contains(line), "fixture text changed");
    let with_total = mini_reviewer().replace(
        order,
        "{\"name\": \"order\", \"table\": \"Sales_Order\", \"description\": \"A sales order.\", \"attributes\": [{\"name\": \"ship_date\", \"column\": \"Ord_Ship_Dt\", \"description\": \"When the order shipped.\"}, {\"name\": \"status\", \"column\": \"Ord_Status\", \"description\": \"Where the order stands.\"}, {\"name\": \"total\", \"column\": \"Ord_Id\", \"description\": \"The order's number.\"}]}",
    );
    let moved = mini_reviewer()
        .replace(
            order,
            "{\"name\": \"order\", \"table\": \"Sales_Order\", \"description\": \"A sales order.\", \"attributes\": [{\"name\": \"ship_date\", \"column\": \"Ord_Ship_Dt\", \"description\": \"When the order shipped.\"}]}",
        )
        .replace(
            line,
            "{\"name\": \"order_line\", \"table\": \"Sales_Line\", \"description\": \"One line of an order.\", \"attributes\": [{\"name\": \"quantity\", \"column\": \"Line_Qty\", \"description\": \"How many units.\"}, {\"name\": \"status\", \"column\": \"Ord_Id\", \"description\": \"Where the order stands.\"}]}",
        );
    for (bad, expected) in [
        (
            with_total.clone(),
            "reviewer added attribute `total` to concept `order`",
        ),
        (
            moved,
            "reviewer added attribute `status` to concept `order_line`",
        ),
    ] {
        let temp = tempfile::tempdir().expect("temp dir");
        let config = mini_config(temp.path(), &[], true);
        let scripted = reviewer_script(&[bad, mini_reviewer()]);
        run_extract(&config, Box::new(scripted.clone()))
            .await
            .expect("repaired");
        let problems = problems_seen(&scripted);
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains(expected), "{}", problems[0]);
    }

    let dropped = mini_reviewer().replace(
        order,
        "{\"name\": \"order\", \"table\": \"Sales_Order\", \"description\": \"A sales order.\", \"attributes\": [{\"name\": \"ship_date\", \"column\": \"Ord_Ship_Dt\", \"description\": \"When it shipped.\"}]}",
    );
    let temp = tempfile::tempdir().expect("temp dir");
    let config = mini_config(temp.path(), &[], true);
    let scripted = reviewer_script(&[dropped]);
    let extraction = run_extract(&config, Box::new(scripted.clone()))
        .await
        .expect("accepted");
    assert!(problems_seen(&scripted).is_empty());
    assert!(extraction.draft.contains("When it shipped."));

    let temp = tempfile::tempdir().expect("temp dir");
    let config = mini_config(temp.path(), &[], true);
    let error = run_extract(&config, Box::new(reviewer_script(&[with_total])))
        .await
        .expect_err("refused");
    assert!(matches!(error, ExtractError::Refused { .. }), "{error:?}");
    assert_eq!(error.exit_code(), 1);
}

/// AC20: with sampling on, a `values` key that was not sampled is repaired, and dropped after
/// the third repair; with sampling off, `values` are dropped without a repair.
#[tokio::test]
async fn unsampled_values_are_repaired_or_dropped() {
    let status = "\"zqst-open\": \"Open\", \"zqst-hold\": \"On hold\", \"zqst-done\": \"Done\"";
    assert!(mini_reviewer().contains(status), "fixture text changed");
    let ghost = mini_reviewer().replace(status, &format!("{status}, \"zqst-ghost\": \"Ghost\""));

    // Repaired at attempt 1.
    let temp = tempfile::tempdir().expect("temp dir");
    let config = mini_config(temp.path(), &[], true);
    let scripted = reviewer_script(&[ghost.clone(), mini_reviewer()]);
    let extraction = run_extract(&config, Box::new(scripted.clone()))
        .await
        .expect("repaired");
    let problems = problems_seen(&scripted);
    assert_eq!(problems.len(), 1);
    assert!(
        problems[0].contains("attribute `status` of concept `ticket` has the value `zqst-ghost`"),
        "{}",
        problems[0]
    );
    assert!(extraction.dropped_values.is_empty());

    // Still there after the third repair: dropped, listed, exit 0.
    let temp = tempfile::tempdir().expect("temp dir");
    let config = mini_config(temp.path(), &[], true);
    let scripted = reviewer_script(&[ghost]);
    let extraction = run_extract(&config, Box::new(scripted.clone()))
        .await
        .expect("dropped");
    assert_eq!(problems_seen(&scripted).len(), 3);
    assert_eq!(extraction.dropped_values, ["ticket.status"]);
    assert!(extraction.draft.contains(
        "values = { zqst-done = \"Done\", zqst-hold = \"On hold\", zqst-open = \"Open\" }"
    ));
    assert!(!extraction.draft.contains("zqst-ghost"));
    assert!(extraction.draft.contains("zqa-1 = \"First\""));
    let (code, diagnostics) = check_exit(&config.output, &config.ddl);
    assert_eq!(code, 0, "{diagnostics:?}");
    let cli = replay_cli(&config);
    assert_eq!(cli.code, 0, "{}", cli.stderr);
    assert!(
        cli.stderr
            .contains("note: dropped values of ticket.status whose codes were not sampled"),
        "{}",
        cli.stderr
    );
    assert!(cli.output_exists);

    // Values on an integer column, and on a text column at the threshold (49 values, threshold
    // 49): every key counts as not sampled.
    let level_text = "{\"name\": \"level\", \"column\": \"Level_Num\", \"description\": \"How urgent the ticket is.\"}";
    assert!(mini_reviewer().contains(level_text), "fixture text changed");
    let level = mini_reviewer().replace(
        level_text,
        "{\"name\": \"level\", \"column\": \"Level_Num\", \"values\": {\"1\": \"Low\"}, \"description\": \"How urgent the ticket is.\"}",
    );
    let temp = tempfile::tempdir().expect("temp dir");
    let mut config = mini_config(temp.path(), &[], true);
    config.sample_threshold = 49;
    let scripted = reviewer_script(&[level]);
    let extraction = run_extract(&config, Box::new(scripted.clone()))
        .await
        .expect("dropped");
    let problems = problems_seen(&scripted);
    assert!(problems[0].contains(
        "attribute `level` of concept `ticket` has the value `1`, but its column was not sampled"
    ));
    assert!(problems[0].contains("attribute `wide` of concept `ticket` has the value `zqw01`, but its column was not sampled"));
    assert_eq!(extraction.dropped_values, ["ticket.wide", "ticket.level"]);
    assert!(!extraction.draft.contains("\"Low\""));

    // An empty `values` is `check`'s error, repaired and, kept, refused.
    let empty = mini_reviewer().replace(
        level_text,
        "{\"name\": \"level\", \"column\": \"Level_Num\", \"values\": {}, \"description\": \"How urgent the ticket is.\"}",
    );
    let temp = tempfile::tempdir().expect("temp dir");
    let config = mini_config(temp.path(), &[], true);
    let scripted = reviewer_script(&[empty]);
    let error = run_extract(&config, Box::new(scripted.clone()))
        .await
        .expect_err("refused");
    let problems = problems_seen(&scripted);
    assert_eq!(problems.len(), 3);
    assert!(
        problems[0].contains("error[invalid-values]"),
        "{}",
        problems[0]
    );
    assert!(matches!(error, ExtractError::Refused { .. }), "{error:?}");
    assert_eq!(error.exit_code(), 1);
    assert!(!config.output.exists());

    // Sampling off: dropped, no repair, noted.
    let temp = tempfile::tempdir().expect("temp dir");
    let config = mini_config(temp.path(), &[], false);
    let scripted = reviewer_script(&[mini_reviewer()]);
    let extraction = run_extract(&config, Box::new(scripted.clone()))
        .await
        .expect("run");
    assert!(problems_seen(&scripted).is_empty());
    assert!(!extraction.draft.contains("values ="));
    assert_eq!(
        extraction.dropped_values,
        [
            "ticket.status",
            "ticket.wide",
            "visit.site",
            "visit.agent_ref"
        ]
    );
    let cli = replay_cli(&config);
    assert_eq!(cli.code, 0, "{}", cli.stderr);
    assert!(cli
        .stderr
        .contains("note: dropped values of visit.site: --sample-values was not given"));
}

/// The mini answers with a concept on `Note_Item`, the table without a primary key.
fn note_answers(reviewer: String) -> Vec<(&'static str, Option<u32>, String)> {
    let mut answers = mini_answers(reviewer);
    answers[0].2 = mini_concepts().replace(
        "{\"name\": \"agent\", \"table\": \"Agent\"}",
        "{\"name\": \"agent\", \"table\": \"Agent\"}, {\"name\": \"note\", \"table\": \"Note_Item\"}",
    );
    answers
}

/// AC15: a table without a primary key gives a concept with no `key` and a TODO comment above
/// it, is named on stderr, makes no repair, and exits 0; `check` then reports `missing-key`.
#[tokio::test]
async fn table_without_primary_key() {
    let agent = "{\"name\": \"agent\", \"table\": \"Agent\", \"description\": \"A person who makes visits.\"}";
    assert!(mini_reviewer().contains(agent), "fixture text changed");
    let reviewer = mini_reviewer().replace(
        agent,
        &format!("{agent}, {{\"name\": \"note\", \"table\": \"Note_Item\", \"description\": \"A free-text note.\"}}"),
    );
    let temp = tempfile::tempdir().expect("temp dir");
    let config = mini_config(temp.path(), &[], true);
    let scripted = Scripted::new(note_answers(reviewer));
    let extraction = run_extract(&config, Box::new(scripted.clone()))
        .await
        .expect("run");
    assert!(extraction.draft.contains(
        "\n\n# TODO: choose a key\n[[concepts]]\nname = \"note\"\ntable = \"Note_Item\"\ndescription = \"A free-text note.\"\n\n"
    ));
    assert_eq!(extraction.tables_without_key, ["Note_Item"]);
    assert_eq!(
        scripted
            .nodes_seen()
            .iter()
            .filter(|(n, _)| n == "reviewer")
            .count(),
        1
    );
    let (code, diagnostics) = check_exit(&config.output, &config.ddl);
    assert_eq!(code, 1);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert!(diagnostics[0].starts_with("missing-key: concept `note`"));
    let cli = replay_cli(&config);
    assert_eq!(cli.code, 0, "{}", cli.stderr);
    assert!(cli.stderr.contains("Note_Item"), "{}", cli.stderr);
}

/// AC14: every concept with a table gets its table's primary key, in DDL order, whatever key
/// the model sent; the composite key is checked.
#[tokio::test]
async fn draft_writes_ddl_keys() {
    let reviewer = mini_reviewer().replace(
        "{{\"name\": \"visit\", \"table\": \"Visit\","
            .replace("{{", "{")
            .as_str(),
        "{\"name\": \"visit\", \"table\": \"Visit\", \"key\": [\"Agent_Ref\"],",
    );
    assert!(
        reviewer.contains("\"key\": [\"Agent_Ref\"]"),
        "fixture text changed"
    );
    let temp = tempfile::tempdir().expect("temp dir");
    let config = mini_config(temp.path(), &[], true);
    let extraction = run_extract(&config, Box::new(reviewer_script(&[reviewer])))
        .await
        .expect("run");
    let schema = fixture_schema("mini");
    let ontoform::ontology::Parsed::Supported(ontology) =
        ontoform::ontology::parse(&extraction.draft).expect("parse")
    else {
        panic!("unsupported");
    };
    for concept in &ontology.concepts {
        let table = concept.table.as_ref().expect("table");
        let expected = &schema.table(&table.value).expect("ddl table").primary_key;
        assert_eq!(concept.key.as_ref().map(|k| &k.value), Some(expected));
    }
    assert!(extraction
        .draft
        .contains("name = \"visit\"\ntable = \"Visit\"\nkey = [\"Visit_Site\", \"Visit_No\"]\n"));
}

/// An existing output is refused with exit 2 before any call unless `--force`, which writes a
/// fresh draft; `--sample-threshold 0` is a usage error; tables without a CSV are named on
/// stderr.
#[tokio::test]
async fn output_threshold_and_missing_csv_refusals() {
    let temp = tempfile::tempdir().expect("temp dir");
    let config = mini_config(temp.path(), &[], true);
    run_extract(
        &config,
        Box::new(Scripted::new(mini_answers(mini_reviewer()))),
    )
    .await
    .expect("record");
    let draft = std::fs::read_to_string(&config.output).expect("draft");

    std::fs::write(&config.output, "hand-edited").expect("write");
    let mut args = cli_args(&config);
    args.retain(|a| a != "--force");
    let output = ontoform().args(&args).output().expect("run");
    let (code, stderr) = code_and_stderr(&output);
    assert_eq!(code, 2, "{stderr}");
    assert!(stderr.contains("pass --force"), "{stderr}");
    assert_eq!(
        std::fs::read_to_string(&config.output).expect("read"),
        "hand-edited"
    );

    let output = ontoform().args(cli_args(&config)).output().expect("run");
    let (code, stderr) = code_and_stderr(&output);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        std::fs::read_to_string(&config.output).expect("read"),
        draft
    );
    for table in ["Sales_Order", "Sales_Line"] {
        assert!(
            stderr.contains(&format!("note: no CSV for table {table} in ")),
            "{stderr}"
        );
    }
    assert!(
        stderr.contains("extract: 5 model calls, 0 live, "),
        "{stderr}"
    );

    let mut zero = config.clone();
    zero.sample_threshold = 0;
    let output = ontoform().args(cli_args(&zero)).output().expect("run");
    let (code, stderr) = code_and_stderr(&output);
    assert_eq!(code, 2, "{stderr}");
    assert!(
        stderr.contains("--sample-threshold must be at least 1"),
        "{stderr}"
    );
}

/// `mini_reviewer()` with `from` replaced by `to`; `from` must occur exactly once.
fn edited(reviewer: &str, edits: &[(&str, &str)]) -> String {
    let mut text = reviewer.to_owned();
    for (from, to) in edits {
        assert_eq!(
            text.matches(from).count(),
            1,
            "fixture text changed: {from}"
        );
        text = text.replace(from, to);
    }
    text
}

/// The four description edits of AC21.
fn thin_reviewer() -> String {
    edited(
        &mini_reviewer(),
        &[
            (
                "\"table\": \"Ticket_Log\", \"description\": \"A logged ticket.\",",
                "\"table\": \"Ticket_Log\",",
            ),
            (
                "\"description\": \"Where the ticket stands.\"",
                "\"description\": \"   \"",
            ),
            (", \"description\": \"The agent who made the visit.\"", ""),
            (
                "\"description\": \"How many tickets were logged.\"",
                "\"description\": \"\\t\"",
            ),
        ],
    )
}

/// The four problems of [`thin_reviewer`], in order.
const THIN_PROBLEMS: [&str; 4] = [
    "concept `ticket` has no description",
    "attribute `status` of concept `ticket` has no description",
    "relationship `visit_agent` has no description",
    "metric `ticket_count` has no description",
];

/// AC21: missing or blank descriptions of concepts, attributes, relationships and metrics are
/// repaired, one problem per entry; rules and the top-level description are not checked.
#[tokio::test]
async fn missing_descriptions_are_repaired_then_refused() {
    for sample in [true, false] {
        let temp = tempfile::tempdir().expect("temp dir");
        let config = mini_config(temp.path(), &[], sample);
        let scripted = reviewer_script(&[thin_reviewer(), thin_reviewer(), mini_reviewer()]);
        let extraction = run_extract(&config, Box::new(scripted.clone()))
            .await
            .expect("repaired");
        let problems = problems_seen(&scripted);
        assert_eq!(problems.len(), 2);
        assert_eq!(problems[0], THIN_PROBLEMS.join("\n"), "sample {sample}");
        assert_eq!(extraction.calls.last().map(|c| c.attempt), Some(2));
        assert!(config.output.exists());
    }

    // No top-level description, and a rule without one: no problem.
    let bare = edited(
        &mini_reviewer(),
        &[(" \"description\": \"Tickets, agents and visits.\",", "")],
    );
    let temp = tempfile::tempdir().expect("temp dir");
    let config = mini_config(temp.path(), &[], true);
    let scripted = reviewer_script(&[bare]);
    run_extract(&config, Box::new(scripted.clone()))
        .await
        .expect("accepted");
    assert!(problems_seen(&scripted).is_empty());

    // Never fixed: refused, exit 1, no file; the same through the binary.
    let temp = tempfile::tempdir().expect("temp dir");
    let config = mini_config(temp.path(), &[], true);
    let error = run_extract(&config, Box::new(reviewer_script(&[thin_reviewer()])))
        .await
        .expect_err("refused");
    let ExtractError::Refused { problems } = &error else {
        panic!("expected Refused, got {error:?}");
    };
    assert_eq!(problems, &THIN_PROBLEMS);
    assert_eq!(error.exit_code(), 1);
    assert!(!config.output.exists());
    let cli = replay_cli(&config);
    assert_eq!(cli.code, 1, "{}", cli.stderr);
    for line in THIN_PROBLEMS {
        assert!(cli.stderr.contains(line), "{}", cli.stderr);
    }
    assert!(!cli.output_exists);
}

/// The `values` of `ticket.status` in `mini_reviewer()`.
const STATUS_VALUES: &str =
    "\"zqst-open\": \"Open\", \"zqst-hold\": \"On hold\", \"zqst-done\": \"Done\"";

/// `mini_reviewer()` with `ticket.status`'s values replaced by `values`.
fn status_reviewer(values: &str) -> String {
    edited(&mini_reviewer(), &[(STATUS_VALUES, values)])
}

/// The line of 02.22 for a key of `ticket.status` that was not sampled.
fn unsampled_status(code: &str) -> String {
    format!(
        "attribute `status` of concept `ticket` has the value `{code}`, which is not among the \
         sampled values of its column"
    )
}

/// Runs the mini scenario with sampling as given and `reviewer` answering per attempt.
async fn run_reviewer(
    sample: bool,
    reviewer: &[String],
) -> (
    tempfile::TempDir,
    ontoform::extract::ExtractConfig,
    Scripted,
    Result<ontoform::extract::Extraction, ExtractError>,
) {
    let temp = tempfile::tempdir().expect("temp dir");
    let config = mini_config(temp.path(), &[], sample);
    let scripted = reviewer_script(reviewer);
    let result = run_extract(&config, Box::new(scripted.clone())).await;
    (temp, config, scripted, result)
}

/// Asserts that `result` is a refusal with exit 1 holding every line of `lines`, that no file
/// was written, and that the binary replaying the cache does the same.
fn assert_refused(
    result: &Result<ontoform::extract::Extraction, ExtractError>,
    config: &ontoform::extract::ExtractConfig,
    lines: &[&str],
) {
    let Err(error @ ExtractError::Refused { problems }) = result else {
        panic!("expected Refused, got {result:?}");
    };
    assert_eq!(error.exit_code(), 1);
    for line in lines {
        assert!(
            problems.iter().any(|p| p == line),
            "{line} not in {problems:?}"
        );
    }
    assert!(!config.output.exists());
    let cli = replay_cli(config);
    assert_eq!(cli.code, 1, "{}", cli.stderr);
    for line in lines {
        assert!(cli.stderr.contains(line), "{}", cli.stderr);
    }
    assert!(!cli.output_exists);
}

/// Splits `text` into identifiers, case kept.
fn identifiers_kept(text: &str) -> Vec<&str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
        .collect()
}

/// Every fixed text ontoform supplies: the preambles, the input templates and the quality
/// templates.
fn fixed_texts() -> Vec<String> {
    let mut texts: Vec<String> = (0..5).map(preamble).collect();
    texts.push(NO_DOCS.to_owned());
    texts.push(NO_SAMPLED_COLUMNS.to_owned());
    texts.extend(
        ontoform::extract::quality::TEMPLATES
            .iter()
            .map(|t| (*t).to_owned()),
    );
    texts
}

/// AC22: a meaning that repeats its sampled code, with case and surrounding spaces ignored, is
/// repaired and, kept, refused; an unsampled key that echoes itself gets only 02.22's problem.
#[tokio::test]
async fn echoed_meanings_are_repaired_then_refused() {
    let echo = "attribute `status` of concept `ticket`: meaning for code `zqst-open` repeats the code; say what it means";
    let echoed = status_reviewer(
        "\"zqst-open\": \" ZQST-OPEN \", \"zqst-hold\": \"On hold\", \"zqst-done\": \"Done\"",
    );
    let (_temp, config, scripted, result) =
        run_reviewer(true, &[echoed.clone(), mini_reviewer()]).await;
    result.expect("repaired");
    assert_eq!(problems_seen(&scripted), [echo]);
    assert!(config.output.exists());

    let site = edited(
        &mini_reviewer(),
        &[("\"zqs-1\": \"North\"", "\"zqs-1\": \"Zqs-1\"")],
    );
    let (_temp, _config, scripted, result) = run_reviewer(true, &[site, mini_reviewer()]).await;
    result.expect("repaired");
    assert_eq!(
        problems_seen(&scripted),
        ["attribute `site` of concept `visit`: meaning for code `zqs-1` repeats the code; say what it means"]
    );

    // Kept with a key that was not sampled: refused, not dropped.
    let kept = status_reviewer(
        "\"zqst-open\": \" ZQST-OPEN \", \"zqst-hold\": \"On hold\", \"zqst-done\": \"Done\", \"zqst-x\": \"Other\"",
    );
    let (_temp, config, _scripted, result) = run_reviewer(true, &[kept]).await;
    assert_refused(&result, &config, &[echo, &unsampled_status("zqst-x")]);

    // An unsampled key echoing itself on a column that was not sampled: 02.22 only, dropped.
    let level = edited(
        &mini_reviewer(),
        &[(
            "\"column\": \"Level_Num\", \"description\"",
            "\"column\": \"Level_Num\", \"values\": {\"Zz\": \"zz\"}, \"description\"",
        )],
    );
    let (_temp, config, scripted, result) = run_reviewer(true, &[level]).await;
    let extraction = result.expect("dropped");
    assert_eq!(problems_seen(&scripted).len(), 3);
    for problems in problems_seen(&scripted) {
        assert_eq!(
            problems,
            "attribute `level` of concept `ticket` has the value `Zz`, but its column was not sampled"
        );
    }
    assert_eq!(extraction.dropped_values, ["ticket.level"]);
    assert!(config.output.exists());

    // Sampling off: no repair.
    let (_temp, _config, scripted, result) = run_reviewer(false, &[echoed]).await;
    result.expect("accepted");
    assert!(problems_seen(&scripted).is_empty());

    // No fixed text holds ACME's sampled codes as a whole identifier, case kept.
    for text in fixed_texts() {
        for word in identifiers_kept(&text) {
            assert!(!["AG", "PH", "Year"].contains(&word), "`{word}` in {text}");
        }
    }
}

/// AC24: a blank meaning of a sampled code is an echo (02.29), never a missing one; a blank
/// meaning of a key that was not sampled gets only 02.22's problem.
#[tokio::test]
async fn blank_meanings_are_echoes() {
    let blank = "attribute `status` of concept `ticket`: meaning for code `zqst-hold` is blank; say what it means";
    let hold = |meaning: &str| {
        status_reviewer(&format!(
            "\"zqst-open\": \"Open\", \"zqst-hold\": \"{meaning}\", \"zqst-done\": \"Done\""
        ))
    };
    for meaning in [" ", "\\t"] {
        let (_temp, _config, scripted, result) =
            run_reviewer(true, &[hold(meaning), mini_reviewer()]).await;
        result.expect("repaired");
        assert_eq!(problems_seen(&scripted), [blank], "{meaning:?}");
    }
    let (_temp, _config, scripted, result) = run_reviewer(true, &[hold(""), mini_reviewer()]).await;
    result.expect("repaired");
    let problems = problems_seen(&scripted);
    let lines: Vec<&str> = problems[0].lines().collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0], blank);
    assert!(lines[1].starts_with("error[invalid-values]"), "{lines:?}");

    let (_temp, config, _scripted, result) = run_reviewer(true, &[hold(" ")]).await;
    assert_refused(&result, &config, &[blank]);

    // Keys that were not sampled: only 02.22's problem.
    for extra in [" ", "ZQST-X"] {
        let reply = status_reviewer(&format!("{STATUS_VALUES}, \"zqst-x\": \"{extra}\""));
        let (_temp, _config, scripted, result) =
            run_reviewer(true, &[reply, mini_reviewer()]).await;
        result.expect("repaired");
        assert_eq!(problems_seen(&scripted), [unsampled_status("zqst-x")]);
    }
    let empty = status_reviewer(&format!("{STATUS_VALUES}, \"zqst-x\": \"\""));
    let (_temp, config, scripted, result) = run_reviewer(true, &[empty]).await;
    let extraction = result.expect("dropped");
    assert_eq!(problems_seen(&scripted).len(), 3);
    for problems in problems_seen(&scripted) {
        assert_eq!(problems, unsampled_status("zqst-x"));
    }
    assert_eq!(extraction.dropped_values, ["ticket.status"]);
    assert!(extraction.draft.contains(
        "values = { zqst-done = \"Done\", zqst-hold = \"On hold\", zqst-open = \"Open\" }"
    ));
    assert!(config.output.exists());

    // Sampling off: no repair.
    let (_temp, _config, scripted, result) = run_reviewer(false, &[hold(" ")]).await;
    result.expect("accepted");
    assert!(problems_seen(&scripted).is_empty());
}

/// AC23: every sampled code of a sampled column's attribute needs a meaning (02.27), and the
/// reviewer may not remove or move such an attribute (02.28).
#[tokio::test]
async fn sampled_codes_need_meanings() {
    let missing = |code: &str| {
        format!("attribute `status` of concept `ticket` has no meaning for code `{code}`")
    };
    let only_open = status_reviewer("\"zqst-open\": \"Open\"");
    let (_temp, _config, scripted, result) =
        run_reviewer(true, &[only_open.clone(), mini_reviewer()]).await;
    result.expect("repaired");
    assert_eq!(
        problems_seen(&scripted),
        [format!(
            "{}\n{}",
            missing("zqst-done"),
            missing("zqst-hold")
        )]
    );

    let no_site_values = edited(
        &mini_reviewer(),
        &[(
            "\"values\": {\"zqs-1\": \"North\", \"zqs-2\": \"South\"}, ",
            "",
        )],
    );
    let (_temp, _config, scripted, result) =
        run_reviewer(true, &[no_site_values.clone(), mini_reviewer()]).await;
    result.expect("repaired");
    assert_eq!(
        problems_seen(&scripted),
        [
            "attribute `site` of concept `visit` has no meaning for code `zqs-1`\n\
          attribute `site` of concept `visit` has no meaning for code `zqs-2`"
        ]
    );

    // Refused after the third repair: the missing code kept, and an unsampled key in place of
    // a sampled code, which is not dropped to let the draft through.
    let (_temp, config, _scripted, result) =
        run_reviewer(true, std::slice::from_ref(&only_open)).await;
    assert_refused(
        &result,
        &config,
        &[&missing("zqst-done"), &missing("zqst-hold")],
    );
    let upper = status_reviewer(
        "\"zqst-OPEN\": \"Open\", \"zqst-hold\": \"On hold\", \"zqst-done\": \"Done\"",
    );
    let (_temp, config, _scripted, result) = run_reviewer(true, &[upper]).await;
    assert_refused(
        &result,
        &config,
        &[&unsampled_status("zqst-OPEN"), &missing("zqst-open")],
    );

    // Protected attributes (02.28).
    let (_temp, _config, scripted, result) =
        run_reviewer(true, &[no_site(), mini_reviewer()]).await;
    result.expect("repaired");
    assert_eq!(problems_seen(&scripted), [REMOVED_SITE]);
    let no_visit = edited(
        &mini_reviewer(),
        &[(VISIT_REVIEWED, ""), (VISIT_AGENT_REVIEWED, "")],
    );
    let (_temp, _config, scripted, result) = run_reviewer(true, &[no_visit, mini_reviewer()]).await;
    result.expect("repaired");
    assert_eq!(
        problems_seen(&scripted),
        [format!(
            "{REMOVED_SITE}\nreviewer removed attribute `agent_ref` of concept `visit`, whose column was sampled"
        )]
    );
    let (_temp, _config, scripted, result) =
        run_reviewer(true, &[status_on_ref_number(), mini_reviewer()]).await;
    result.expect("repaired");
    assert_eq!(problems_seen(&scripted), [CHANGED_STATUS]);
    let untabled = edited(
        &mini_reviewer(),
        &[(
            "{\"name\": \"visit\", \"table\": \"Visit\", ",
            "{\"name\": \"visit\", ",
        )],
    );
    let (_temp, _config, scripted, result) = run_reviewer(true, &[untabled, mini_reviewer()]).await;
    result.expect("repaired");
    let problems = problems_seen(&scripted);
    for attribute in ["site", "agent_ref"] {
        let line = format!("reviewer changed the column or table of attribute `{attribute}` of concept `visit`, whose column was sampled");
        assert!(problems[0].lines().any(|l| l == line), "{}", problems[0]);
    }

    // Accepted: removing an attribute of a column that was not sampled, and writing a protected
    // column in other ASCII case.
    let no_order_status = edited(
        &mini_reviewer(),
        &[(
            ",\n    {\"name\": \"status\", \"column\": \"Ord_Status\", \"description\": \"Where the order stands.\"}",
            "",
        )],
    );
    let lower = edited(
        &mini_reviewer(),
        &[("\"column\": \"Status_Code\"", "\"column\": \"status_code\"")],
    );
    for reply in [no_order_status, lower] {
        let (_temp, config, scripted, result) = run_reviewer(true, &[reply]).await;
        result.expect("accepted");
        assert!(problems_seen(&scripted).is_empty());
        assert!(config.output.exists());
    }

    // Two copies of `visit` under one table, merged by the reviewer: accepted.
    let visit_concepts = "{\"name\": \"visit\", \"table\": \"Visit\", \"attributes\": [\n    {\"name\": \"site\", \"column\": \"Visit_Site\"},\n    {\"name\": \"agent_ref\", \"column\": \"Agent_Ref\"}]}";
    let copies = edited(
        &mini_concepts(),
        &[(
            visit_concepts,
            "{\"name\": \"visit\", \"table\": \"Visit\", \"attributes\": [{\"name\": \"site\", \"column\": \"Visit_Site\"}]},\n  {\"name\": \"visit\", \"table\": \"Visit\", \"attributes\": [{\"name\": \"agent_ref\", \"column\": \"Agent_Ref\"}]}",
        )],
    );
    let (_temp, config, scripted, result) = run_concepts(true, &[copies]).await;
    result.expect("accepted");
    assert!(concepts_repairs(&scripted).is_empty());
    assert!(problems_seen(&scripted).is_empty());
    assert!(config.output.exists());

    // The removal kept to the last repair: refused.
    let (_temp, config, _scripted, result) = run_reviewer(true, &[no_site()]).await;
    assert_refused(&result, &config, &[REMOVED_SITE]);

    // Sampling off: none of these is a problem.
    for reply in [only_open, no_site_values, no_site(), status_on_ref_number()] {
        let (_temp, _config, scripted, result) = run_reviewer(false, &[reply]).await;
        result.expect("accepted");
        assert!(problems_seen(&scripted).is_empty());
    }
}

/// The mini answers with the `concepts` node answering `concepts[n]` at attempt `n` and the
/// last of them at every later attempt.
fn concepts_script(concepts: &[String]) -> Scripted {
    let mut answers = mini_answers(mini_reviewer());
    answers[0].2 = concepts.last().cloned().unwrap_or_default();
    for (attempt, answer) in concepts.iter().enumerate() {
        answers.push(("concepts", Some(attempt as u32), answer.clone()));
    }
    Scripted::new(answers)
}

/// `mini_concepts()` with `items` appended to its array.
fn concepts_with(items: &str) -> String {
    let text = mini_concepts();
    let body = text.strip_suffix("\n]}").expect("fixture text changed");
    format!("{body},\n  {items}\n]}}")
}

/// The `repair` section of each `concepts` repair `scripted` saw.
fn concepts_repairs(scripted: &Scripted) -> Vec<String> {
    scripted
        .seen()
        .into_iter()
        .filter(|s| s.node == "concepts" && s.attempt > 0)
        .map(|s| s.texts.get("repair").cloned().unwrap_or_default())
        .collect()
}

/// Runs the mini scenario with sampling as given and `concepts` answering per attempt.
async fn run_concepts(
    sample: bool,
    concepts: &[String],
) -> (
    tempfile::TempDir,
    ontoform::extract::ExtractConfig,
    Scripted,
    Result<ontoform::extract::Extraction, ExtractError>,
) {
    let temp = tempfile::tempdir().expect("temp dir");
    let config = mini_config(temp.path(), &[], sample);
    let scripted = concepts_script(concepts);
    let result = run_extract(&config, Box::new(scripted.clone())).await;
    (temp, config, scripted, result)
}

/// The `repair` line of attempt 1 for `error`.
fn repair_line(error: &str) -> String {
    format!("Repair attempt 1 of 3. Your previous answer is not valid: {error}.")
}

/// P8: in the `concepts` answer, an attribute name repeated on one concept and a concept name
/// under two tables are repaired at that node; the errors name no text of the answer.
#[tokio::test]
async fn concepts_repeats_are_repaired() {
    let site = "{\"name\": \"site\", \"column\": \"Visit_Site\"}";
    let repeated_attribute = edited(
        &mini_concepts(),
        &[(
            site,
            &format!("{{\"name\": \"site\", \"column\": \"Visit_No\"}},\n    {site}"),
        )],
    );
    let copy_with_site = concepts_with(&format!(
        "{{\"name\": \"visit\", \"table\": \"Visit\", \"attributes\": [{site}]}}"
    ));
    let other_table = concepts_with("{\"name\": \"visit\", \"table\": \"Ticket_Log\"}");
    let no_table = concepts_with("{\"name\": \"visit\"}");
    let number_table = concepts_with("{\"name\": \"visit\", \"table\": 5}");
    let other_table_site = concepts_with(&format!(
        "{{\"name\": \"visit\", \"table\": \"Ticket_Log\", \"attributes\": [{site}]}}"
    ));
    let another = "item 6 of \"concepts\" has the same name as item 3 but another table";
    let cases = [
        (true, repeated_attribute.clone(), "item 3 of \"concepts\" has attribute 2 with the same name as attribute 1 of item 3".to_owned()),
        (true, copy_with_site, "item 6 of \"concepts\" has attribute 1 with the same name as attribute 1 of item 3".to_owned()),
        (true, other_table.clone(), another.to_owned()),
        (true, no_table, another.to_owned()),
        (true, number_table, another.to_owned()),
        (true, other_table_site, format!("{another}; item 6 of \"concepts\" has attribute 1 with the same name as attribute 1 of item 3")),
        (false, repeated_attribute.clone(), "item 3 of \"concepts\" has attribute 2 with the same name as attribute 1 of item 3".to_owned()),
        (false, other_table, another.to_owned()),
    ];
    for (sample, bad, error) in cases {
        let (_temp, config, scripted, result) = run_concepts(sample, &[bad, mini_concepts()]).await;
        result.expect("repaired");
        assert_eq!(
            concepts_repairs(&scripted),
            [repair_line(&error)],
            "sample {sample}"
        );
        assert!(config.output.exists());
    }

    // A copy under the same table, ASCII case ignored, with another attribute: accepted.
    let same_table = concepts_with("{\"name\": \"visit\", \"table\": \"VISIT\", \"attributes\": [{\"name\": \"extra\", \"column\": \"Visit_No\"}]}");
    let (_temp, _config, scripted, result) = run_concepts(true, &[same_table]).await;
    result.expect("accepted");
    assert!(concepts_repairs(&scripted).is_empty());

    // Sampling off: two copies without a table have the same table.
    let visit = "{\"name\": \"visit\", \"table\": \"Visit\", \"attributes\": [\n    {\"name\": \"site\", \"column\": \"Visit_Site\"},\n    {\"name\": \"agent_ref\", \"column\": \"Agent_Ref\"}]}";
    let untabled = edited(
        &mini_concepts(),
        &[(
            visit,
            "{\"name\": \"visit\", \"attributes\": [{\"name\": \"site\", \"column\": \"Visit_Site\"}]},\n  {\"name\": \"visit\", \"attributes\": [{\"name\": \"agent_ref\", \"column\": \"Agent_Ref\"}]}",
        )],
    );
    let (_temp, _config, scripted, result) = run_concepts(false, &[untabled]).await;
    result.expect("accepted");
    assert!(concepts_repairs(&scripted).is_empty());

    // A repeat and a missing sampled column: the P8 error, then the P6 error.
    let both = edited(
        &mini_concepts(),
        &[(
            "\n    {\"name\": \"site\", \"column\": \"Visit_Site\"},",
            "\n    {\"name\": \"agent_ref\", \"column\": \"Visit_No\"},",
        )],
    );
    let (_temp, _config, scripted, result) = run_concepts(true, &[both, mini_concepts()]).await;
    result.expect("repaired");
    assert_eq!(
        concepts_repairs(&scripted),
        [repair_line(
            "item 3 of \"concepts\" has attribute 2 with the same name as attribute 1 of item 3; sampled column `Visit.Visit_Site` has no attribute"
        )]
    );

    // The model's text never reaches the `repair` line.
    let probe = concepts_with("{\"name\": \"zq-leak-probe\", \"table\": \"Agent\"},\n  {\"name\": \"zq-leak-probe\", \"table\": \"Visit\"}");
    let (_temp, _config, scripted, result) = run_concepts(true, &[probe, mini_concepts()]).await;
    result.expect("repaired");
    let seen: Vec<_> = scripted
        .seen()
        .into_iter()
        .filter(|s| s.node == "concepts" && s.attempt == 1)
        .collect();
    assert!(seen[0].texts["previous_answer"].contains("zq-leak-probe"));
    assert_eq!(
        seen[0].texts["repair"],
        repair_line("item 7 of \"concepts\" has the same name as item 6 but another table")
    );

    // Never fixed: 4 calls, no later node, NotJson, exit 1, no file; the same through the binary.
    let (_temp, config, scripted, result) = run_concepts(true, &[repeated_attribute]).await;
    match &result {
        Err(error @ ExtractError::NotJson { node, attempt, .. }) => {
            assert_eq!(node, "concepts");
            assert_eq!(*attempt, 3);
            assert_eq!(error.exit_code(), 1);
        }
        other => panic!("expected NotJson, got {other:?}"),
    }
    assert_eq!(
        scripted
            .nodes_seen()
            .iter()
            .filter(|(n, _)| n == "concepts")
            .count(),
        4
    );
    assert!(scripted.nodes_seen().iter().all(|(n, _)| n == "concepts"));
    assert!(!config.output.exists());
    let cli = replay_cli(&config);
    assert_eq!(cli.code, 1, "{}", cli.stderr);
    assert!(
        cli.stderr
            .contains("has attribute 2 with the same name as attribute 1 of item 3"),
        "{}",
        cli.stderr
    );
    assert!(!cli.output_exists);
}

/// 02.28's line for `visit.site`.
const REMOVED_SITE: &str =
    "reviewer removed attribute `site` of concept `visit`, whose column was sampled";
/// 02.28's line for `ticket.status` on another column.
const CHANGED_STATUS: &str = "reviewer changed the column or table of attribute `status` of concept `ticket`, whose column was sampled";
/// The `visit` concept of `mini_reviewer()`, with the comma before the next concept.
const VISIT_REVIEWED: &str = "  {\"name\": \"visit\", \"table\": \"Visit\", \"description\": \"A visit to a site.\", \"attributes\": [\n    {\"name\": \"site\", \"column\": \"Visit_Site\", \"values\": {\"zqs-1\": \"North\", \"zqs-2\": \"South\"}, \"description\": \"Where the visit took place.\"},\n    {\"name\": \"agent_ref\", \"column\": \"Agent_Ref\", \"values\": {\"zqa-1\": \"First\", \"zqa-2\": \"Second\"}, \"description\": \"Who made the visit.\"}]},\n";
/// The `visit_agent` relationship of `mini_reviewer()`, with the comma after it.
const VISIT_AGENT_REVIEWED: &str = "  {\"name\": \"visit_agent\", \"from\": \"visit\", \"to\": \"agent\", \"cardinality\": \"many-to-one\",\n   \"join\": [{\"from\": \"Agent_Ref\", \"to\": \"Agent_Ref\"}], \"description\": \"The agent who made the visit.\"},\n";

/// `mini_reviewer()` without the attribute `visit.site`.
fn no_site() -> String {
    edited(
        &mini_reviewer(),
        &[(
            "\n    {\"name\": \"site\", \"column\": \"Visit_Site\", \"values\": {\"zqs-1\": \"North\", \"zqs-2\": \"South\"}, \"description\": \"Where the visit took place.\"},",
            "",
        )],
    )
}

/// `mini_reviewer()` with `ticket.status` on `Ref_Number` and without `values`.
fn status_on_ref_number() -> String {
    edited(
        &mini_reviewer(),
        &[(
            &format!("\"column\": \"Status_Code\",\n      \"values\": {{{STATUS_VALUES}}},"),
            "\"column\": \"Ref_Number\",",
        )],
    )
}

/// 02.30's line for a column, as the `repair` section of attempt 1 quotes it.
fn uncovered(columns: &[&str]) -> String {
    let errors: Vec<String> = columns
        .iter()
        .map(|c| format!("sampled column `{c}` has no attribute"))
        .collect();
    repair_line(&errors.join("; "))
}

/// AC25 (02.30, P6): with sampling on, every sampled column needs an attribute in the
/// `concepts` answer, else that node is repaired; names are compared with ASCII case ignored
/// and written as the DDL spells them.
#[tokio::test]
async fn sampled_columns_need_attributes() {
    let site_first = "\n    {\"name\": \"site\", \"column\": \"Visit_Site\"},";
    let wide = "\n    {\"name\": \"wide\", \"column\": \"Wide_Code\"},";
    let no_site = edited(&mini_concepts(), &[(site_first, "")]);
    let no_site_wide = edited(&mini_concepts(), &[(site_first, ""), (wide, "")]);
    let visit_table = "{\"name\": \"visit\", \"table\": \"Visit\", ";
    let no_table = edited(&mini_concepts(), &[(visit_table, "{\"name\": \"visit\", ")]);
    let upper_no_site = edited(
        &no_site,
        &[(visit_table, "{\"name\": \"visit\", \"table\": \"VISIT\", ")],
    );
    let cases = [
        (no_site.clone(), uncovered(&["Visit.Visit_Site"])),
        (
            no_site_wide,
            uncovered(&["Ticket_Log.Wide_Code", "Visit.Visit_Site"]),
        ),
        (
            no_table,
            uncovered(&["Visit.Visit_Site", "Visit.Agent_Ref"]),
        ),
        (upper_no_site, uncovered(&["Visit.Visit_Site"])),
        (
            edited(&no_site, &[("\"name\": \"agent\"", "\"nom\": \"agent\"")]),
            repair_line("item 2 of \"concepts\" has no string \"name\""),
        ),
    ];
    for (bad, repair) in cases {
        let (_temp, config, scripted, result) = run_concepts(true, &[bad, mini_concepts()]).await;
        result.expect("repaired");
        assert_eq!(concepts_repairs(&scripted), [repair]);
        assert!(config.output.exists());
    }

    // Other ASCII case: covered.
    let case = edited(
        &mini_concepts(),
        &[
            (visit_table, "{\"name\": \"visit\", \"table\": \"VISIT\", "),
            ("\"column\": \"Visit_Site\"", "\"column\": \"visit_site\""),
        ],
    );
    let (_temp, _config, scripted, result) = run_concepts(true, &[case]).await;
    result.expect("accepted");
    assert!(concepts_repairs(&scripted).is_empty());

    // Never fixed: refused before any later node, through the library and the binary.
    let (_temp, config, scripted, result) =
        run_concepts(true, std::slice::from_ref(&no_site)).await;
    match &result {
        Err(
            error @ ExtractError::NotJson {
                node,
                attempt,
                message,
            },
        ) => {
            assert_eq!(node, "concepts");
            assert_eq!(*attempt, 3);
            assert_eq!(
                message,
                "sampled column `Visit.Visit_Site` has no attribute"
            );
            assert_eq!(error.exit_code(), 1);
        }
        other => panic!("expected NotJson, got {other:?}"),
    }
    assert!(scripted.nodes_seen().iter().all(|(n, _)| n == "concepts"));
    assert_eq!(scripted.nodes_seen().len(), 4);
    assert!(!config.output.exists());
    let cli = replay_cli(&config);
    assert_eq!(cli.code, 1, "{}", cli.stderr);
    assert!(
        cli.stderr
            .contains("sampled column `Visit.Visit_Site` has no attribute"),
        "{}",
        cli.stderr
    );
    assert!(!cli.output_exists);

    // Threshold 4: `Wide_Code` is not sampled, so it needs no attribute.
    let no_wide = edited(&mini_concepts(), &[(wide, "")]);
    let temp = tempfile::tempdir().expect("temp dir");
    let mut config = mini_config(temp.path(), &[], true);
    config.sample_threshold = 4;
    let reviewer = edited(
        &mini_reviewer(),
        &[(
            &format!(
                "\n    {{\"name\": \"wide\", \"column\": \"Wide_Code\", \"values\": {{{}}}, \"description\": \"A broad grouping.\"}},",
                wide_values()
            ),
            "",
        )],
    );
    let mut answers = mini_answers(reviewer);
    answers[0].2 = no_wide;
    let scripted = Scripted::new(answers);
    run_extract(&config, Box::new(scripted.clone()))
        .await
        .expect("accepted");
    assert!(concepts_repairs(&scripted).is_empty());

    // Sampling off: no repair.
    let temp = tempfile::tempdir().expect("temp dir");
    let config = mini_config(temp.path(), &[], false);
    let mut answers = mini_answers(self::no_site());
    answers[0].2 = no_site;
    let scripted = Scripted::new(answers);
    run_extract(&config, Box::new(scripted.clone()))
        .await
        .expect("accepted");
    assert!(concepts_repairs(&scripted).is_empty());

    // The fixed wording names no ACME table, column or sampled code.
    let template = ontoform::extract::quality::NO_ATTRIBUTE_FOR_SAMPLED;
    let names = acme_multiword_names();
    for word in identifiers(template) {
        assert!(!names.contains(&word), "`{word}`");
    }
    for word in identifiers_kept(template) {
        assert!(!["AG", "PH", "Year"].contains(&word), "`{word}`");
    }
}

/// A file of the committed ACME recording.
fn acme_fixture(name: &str) -> std::path::PathBuf {
    fixture("acme").join(name)
}

/// The committed ACME draft's bytes: the only read of that fixture used for comparing (spec 18,
/// AC2).
fn acme_draft_bytes() -> Vec<u8> {
    std::fs::read(acme_fixture("expected.toml")).expect("read draft")
}

/// The start of the draft's line 2, before the version value.
const VERSION_PREFIX: &[u8] = b"# ontoform-version: ";

/// `text` with the version value on line 2 replaced by `<version>`, or an error naming `side`
/// when line 2 is not exactly the prefix, a non-empty value of SemVer bytes and `\n`.
fn without_version(text: &[u8], side: &str) -> Result<Vec<u8>, String> {
    let mut lines = text.split_inclusive(|&b| b == b'\n');
    let (Some(first), Some(second)) = (lines.next(), lines.next()) else {
        return Err(format!("{side}: fewer than two lines"));
    };
    let value = second
        .strip_prefix(VERSION_PREFIX)
        .and_then(|rest| rest.strip_suffix(b"\n"))
        .filter(|value| {
            !value.is_empty()
                && value
                    .iter()
                    .all(|&b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'+' | b'-'))
        });
    if value.is_none() {
        return Err(format!(
            "{side}: line 2 is not a version line: {:?}",
            String::from_utf8_lossy(second)
        ));
    }
    let rest: Vec<u8> = lines.flatten().copied().collect();
    Ok([first, VERSION_PREFIX, b"<version>\n", &rest].concat())
}

/// Spec 18, 18.1: `actual` equals `expected` byte for byte, except for the version value on
/// line 2. On a difference, the error names the first differing line and quotes both.
fn same_but_version(actual: &[u8], expected: &[u8]) -> Result<(), String> {
    let actual = without_version(actual, "actual")?;
    let expected = without_version(expected, "expected")?;
    if actual == expected {
        return Ok(());
    }
    let (a, e) = (byte_lines(&actual), byte_lines(&expected));
    let index = (0..a.len().max(e.len()))
        .find(|&i| a.get(i) != e.get(i))
        .unwrap_or(0);
    let quote = |line: Option<&Vec<u8>>| {
        line.map_or("(none)".to_owned(), |l| {
            format!("{:?}", String::from_utf8_lossy(l))
        })
    };
    Err(format!(
        "line {} differs: actual {}, expected {}",
        index + 1,
        quote(a.get(index)),
        quote(e.get(index))
    ))
}

/// Panics unless `actual` is the committed ACME draft but for the version value on line 2.
fn assert_matches_acme_draft(actual: &[u8]) {
    if let Err(difference) = same_but_version(actual, &acme_draft_bytes()) {
        panic!("the draft differs from the committed ACME draft: {difference}");
    }
}

/// The draft's lines, each with its `\n`.
fn byte_lines(text: &[u8]) -> Vec<Vec<u8>> {
    text.split_inclusive(|&b| b == b'\n')
        .map(<[u8]>::to_vec)
        .collect()
}

/// Spec 18, AC3: the shared comparison ignores only the version value on line 2. Every other
/// byte, the rest of line 2 and every line ending included, is compared.
#[test]
fn only_the_version_value_is_ignored() {
    let fixture = acme_draft_bytes();
    let lines = byte_lines(&fixture);
    assert!(lines.len() > 6);
    let join = |lines: &[Vec<u8>]| lines.concat();
    let with_line = |index: usize, line: &[u8]| {
        let mut changed = lines.clone();
        changed[index] = line.to_vec();
        join(&changed)
    };
    let mut failing: Vec<(String, Vec<u8>)> = Vec::new();

    // A middle byte of each header line other than line 2.
    for index in [0, 2, 3, 4] {
        let mut line = lines[index].clone();
        let middle = line.len() / 2;
        line[middle] = if line[middle] == b'x' { b'y' } else { b'x' };
        failing.push((
            format!("line {} changed", index + 1),
            with_line(index, &line),
        ));
    }
    // One body byte: the last byte before the final `\n`.
    let mut body = fixture.clone();
    let last = body.len() - 2;
    body[last] = if body[last] == b'x' { b'y' } else { b'x' };
    failing.push(("body byte changed".to_owned(), body));
    // Line 2 outside the version value.
    let version_line = String::from_utf8(lines[1].clone()).expect("utf-8");
    failing.push((
        "prefix misspelled".to_owned(),
        with_line(1, version_line.replace("version", "verison").as_bytes()),
    ));
    failing.push((
        "space after the colon removed".to_owned(),
        with_line(1, version_line.replacen(": ", ":", 1).as_bytes()),
    ));
    failing.push((
        "empty version value".to_owned(),
        with_line(1, b"# ontoform-version: \n"),
    ));
    // Line 2 removed, doubled, and an extra header line.
    let mut removed = lines.clone();
    removed.remove(1);
    failing.push(("line 2 removed".to_owned(), join(&removed)));
    let mut doubled = lines.clone();
    doubled.insert(2, b"# ontoform-version: 0.0.0\n".to_vec());
    failing.push(("version line doubled".to_owned(), join(&doubled)));
    let mut extra = lines.clone();
    extra.insert(5, b"# extra\n".to_vec());
    failing.push(("extra header line".to_owned(), join(&extra)));
    // CRLF on each line in turn.
    for (index, line) in lines.iter().enumerate() {
        let Some(stripped) = line.strip_suffix(b"\n") else {
            continue;
        };
        let crlf = [stripped, b"\r\n"].concat();
        failing.push((
            format!("CRLF on line {}", index + 1),
            with_line(index, &crlf),
        ));
    }

    for (case, text) in &failing {
        assert!(
            same_but_version(text, &fixture).is_err(),
            "{case}: compared as equal"
        );
        // A malformed line 2 is refused on either side.
        assert!(
            same_but_version(&fixture, text).is_err(),
            "{case}, swapped: compared as equal"
        );
    }
    // Each kind of case fails for its own reason.
    let reason = |case: &str| {
        let (_, text) = failing
            .iter()
            .find(|(name, _)| name == case)
            .unwrap_or_else(|| panic!("no case {case}"));
        same_but_version(text, &fixture).expect_err(case)
    };
    for case in ["prefix misspelled", "line 2 removed", "CRLF on line 2"] {
        assert!(
            reason(case).starts_with("actual: line 2 is not a version line"),
            "{case}: {}",
            reason(case)
        );
    }
    assert!(
        same_but_version(&fixture, &with_line(1, b"# ontoform-version: \n"))
            .expect_err("empty value, expected side")
            .starts_with("expected: line 2 is not a version line")
    );
    assert!(reason("version line doubled").starts_with("line 3 differs"));
    assert!(reason("extra header line").starts_with("line 6 differs"));
    assert!(reason("line 1 changed").starts_with("line 1 differs"));

    assert_eq!(same_but_version(&fixture, &fixture), Ok(()));
    for version in ["0.1.1", "10.20.30-rc.1+build.5"] {
        let bumped = with_line(1, format!("# ontoform-version: {version}\n").as_bytes());
        assert_eq!(same_but_version(&bumped, &fixture), Ok(()), "{version}");
        if version == "0.1.1" {
            assert_eq!(same_but_version(&fixture, &bumped), Ok(()), "swapped");
        }
    }
}

/// The model named in the committed ACME draft's header.
fn acme_model() -> String {
    let draft = std::fs::read_to_string(acme_fixture("expected.toml")).expect("read draft");
    draft
        .lines()
        .find_map(|l| l.strip_prefix("# model: "))
        .expect("model line")
        .to_owned()
}

/// A replay configuration of the committed ACME recording, writing into `dir`.
fn acme_config(dir: &Path) -> ontoform::extract::ExtractConfig {
    let mut config = ontoform::extract::ExtractConfig::new(
        acme_ddl(),
        acme_model(),
        acme_fixture("cache.jsonl"),
    );
    config.sample_values = Some(root().join("bench/acme/data"));
    config.output = dir.join("ontology.toml");
    config
}

/// A library replay of the committed ACME recording with a failing inner executor.
async fn acme_replay() -> (ontoform::extract::Extraction, tempfile::TempDir) {
    let temp = tempfile::tempdir().expect("temp dir");
    let config = acme_config(temp.path());
    let extraction = run_extract(&config, Box::new(Failing::default()))
        .await
        .expect("replay");
    (extraction, temp)
}

/// AC1: the binary, with no API key and no `--record`, replays the committed ACME cache to a
/// draft byte-identical to the committed one but for the version value on line 2 (spec 18),
/// which names the running version and exactly the two sampled columns; the cache is unchanged.
#[test]
fn acme_draft_replays_offline() {
    let before = std::fs::read(acme_fixture("cache.jsonl")).expect("read cache");
    let temp = tempfile::tempdir().expect("temp dir");
    let output = temp.path().join("ontology.toml");
    let run = ontoform()
        .current_dir(temp.path())
        .args([
            "extract",
            "--ddl",
            acme_ddl().to_str().expect("utf-8"),
            "--sample-values",
            root().join("bench/acme/data").to_str().expect("utf-8"),
            "--model",
            &acme_model(),
            "--cache",
            acme_fixture("cache.jsonl").to_str().expect("utf-8"),
            "--output",
            output.to_str().expect("utf-8"),
        ])
        .output()
        .expect("run");
    let (code, stderr) = code_and_stderr(&run);
    assert_eq!(code, 0, "{stderr}");
    let written = std::fs::read(&output).expect("draft");
    assert_matches_acme_draft(&written);
    let text = String::from_utf8(written).expect("utf-8");
    // Spec 18, AC4: line 2 names the running version. After the byte comparison, which rules
    // out a CRLF that `lines()` would drop.
    assert_eq!(
        text.lines().nth(1),
        Some(concat!("# ontoform-version: ", env!("CARGO_PKG_VERSION")))
    );
    let line = text
        .lines()
        .find_map(|l| l.strip_prefix(ontoform::extract::SAMPLE_VALUES_PREFIX))
        .expect("sampling line");
    let columns = line.split_once("; columns ").expect("columns").1;
    let mut columns: Vec<&str> = columns.split(", ").collect();
    columns.sort_unstable();
    assert_eq!(
        columns,
        [
            "Agreement_Party_Role.Party_Role_Code",
            "Policy_Amount.Amount_Type_Code"
        ]
    );
    assert_eq!(
        std::fs::read(acme_fixture("cache.jsonl")).expect("read cache"),
        before
    );
}

/// AC2: the committed ACME draft passes `ontoform check` against the ACME DDL.
#[test]
fn acme_draft_passes_check() {
    let run = ontoform()
        .args([
            "check",
            acme_fixture("expected.toml").to_str().expect("utf-8"),
            "--ddl",
            acme_ddl().to_str().expect("utf-8"),
        ])
        .output()
        .expect("run");
    let (code, stderr) = code_and_stderr(&run);
    assert_eq!(
        code,
        0,
        "{stderr}\n{}",
        String::from_utf8_lossy(&run.stdout)
    );
}

/// AC12: the recording block of the spec matches the committed cache: its model is every cache
/// line's model, its call count is the number of lines, its cache is the fixture, and it
/// counts one live run.
#[test]
fn spec_record_matches_cache() {
    let spec = std::fs::read_to_string(root().join("docs/specs/02-extract.md")).expect("spec");
    let block = spec
        .split_once("\n<!-- recording:start -->\n")
        .and_then(|(_, rest)| rest.split_once("\n<!-- recording:end -->\n"))
        .expect("recording block")
        .0;
    let field = |name: &str| -> String {
        block
            .lines()
            .find_map(|l| l.strip_prefix(&format!("- {name}: ")))
            .unwrap_or_else(|| panic!("no `{name}` in the recording block"))
            .trim()
            .to_owned()
    };
    let cache = std::fs::read_to_string(acme_fixture("cache.jsonl")).expect("read cache");
    let lines: Vec<&str> = cache.lines().filter(|l| !l.is_empty()).collect();
    for line in &lines {
        let value: serde_json::Value = serde_json::from_str(line).expect("json line");
        assert_eq!(
            value["components"]["model"].as_str(),
            Some(field("model").as_str())
        );
    }
    assert_eq!(field("model calls"), lines.len().to_string());
    assert_eq!(field("cache"), "tests/fixtures/extract/acme/cache.jsonl");
    assert_eq!(field("live runs"), "1");
    assert_eq!(field("model"), acme_model());
}
