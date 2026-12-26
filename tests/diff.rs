//! Spec 06: `ontoform diff`, through the built binary and the library. Needs no feature: `diff`
//! is in every build, including the one without default features the Action installs.

use std::path::{Path, PathBuf};
use std::process::Command;

use ontoform::diff::{
    diff, render_json, render_markdown, render_text, ChangeKind, Diff, FieldValue,
};
use ontoform::ontology::{parse, Ontology, Parsed};

/// The fixture directory of this spec.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/diff")
}

/// What one run of the binary gave.
struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

/// Runs `ontoform diff <old> <new> [args…]`.
fn run_diff(old: &Path, new: &Path, args: &[&str]) -> Run {
    let output = Command::new(env!("CARGO_BIN_EXE_ontoform"))
        .arg("diff")
        .arg(old)
        .arg(new)
        .args(args)
        .output()
        .unwrap_or_else(|e| panic!("running ontoform diff: {e}"));
    Run {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8(output.stdout).unwrap_or_else(|e| panic!("stdout: {e}")),
        stderr: String::from_utf8(output.stderr).unwrap_or_else(|e| panic!("stderr: {e}")),
    }
}

/// Runs the binary on `<dir>/old.toml` and `<dir>/new.toml`.
fn run_dir(dir: &str, args: &[&str]) -> Run {
    let dir = fixtures().join(dir);
    run_diff(&dir.join("old.toml"), &dir.join("new.toml"), args)
}

/// Reads a format-1 file.
fn load(path: &Path) -> Ontology {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    match parse(&text) {
        Ok(Parsed::Supported(o)) => o,
        other => panic!("{}: not a format-1 file: {other:?}", path.display()),
    }
}

/// The library's diff of a fixture directory.
fn diff_dir(dir: &str) -> Diff {
    let dir = fixtures().join(dir);
    diff(&load(&dir.join("old.toml")), &load(&dir.join("new.toml")))
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
}

/// The change kinds of a diff, by their JSON names.
fn kinds(diff: &Diff) -> Vec<&'static str> {
    diff.changes.iter().map(|c| c.kind.name()).collect()
}

/// AC1: every variant has a fixture giving exactly that change, and every fixture a variant.
#[test]
fn each_change_kind_has_a_fixture() {
    let root = fixtures().join("kinds");
    for kind in ChangeKind::ALL {
        let d = diff_dir(&format!("kinds/{}", kind.name()));
        assert_eq!(kinds(&d), [kind.name()], "kinds/{}", kind.name());
        assert!(d.notes.is_empty(), "{}: {:?}", kind.name(), d.notes);
    }
    let names: Vec<&str> = ChangeKind::ALL.iter().map(|k| k.name()).collect();
    for entry in std::fs::read_dir(&root).unwrap_or_else(|e| panic!("{e}")) {
        let name = entry
            .unwrap_or_else(|e| panic!("{e}"))
            .file_name()
            .to_string_lossy()
            .into_owned();
        assert!(
            names.contains(&name.as_str()),
            "kinds/{name} has no variant"
        );
    }
    // 06.22: the concept-renamed fixture has a relationship and a metric naming the concept.
    let old = std::fs::read_to_string(root.join("concept-renamed/old.toml")).unwrap_or_default();
    assert!(old.contains("from = \"claim\"") && old.contains("concept = \"claim\""));
    let d = diff_dir("kinds/concept-renamed");
    assert_eq!(d.changes[0].old_name.as_deref(), Some("claim"));
}

/// The field changes of AC1's second test: (what, old text, new text) on `base.toml`.
const FIELD_CHANGES: [(&str, &str, &str); 30] = [
    ("format", "format = 1\n", ""),
    ("ontology name", "name = \"base\"", "name = \"base2\""),
    (
        "base_iri",
        "base_iri = \"https://example.com/base#\"",
        "base_iri = \"https://example.com/b#\"",
    ),
    (
        "ontology description",
        "description = \"A small ontology",
        "description = \"The small ontology",
    ),
    ("concept name", "name = \"policy\"", "name = \"policy2\""),
    ("concept table", "table = \"Claim\"", "table = \"Claims\""),
    (
        "concept key",
        "key = [\"Claim_Id\"]",
        "key = [\"Claim_Id\", \"Line\"]",
    ),
    (
        "concept description",
        "description = \"A request",
        "description = \"Some request",
    ),
    (
        "attribute name",
        "name = \"reported\"",
        "name = \"reported2\"",
    ),
    (
        "attribute column",
        "column = \"Status_Code\"",
        "column = \"Status\"",
    ),
    ("attribute values", "C = \"Closed\"", "C = \"Shut\""),
    (
        "attribute description",
        "description = \"The claim's status.\"",
        "description = \"Status.\"",
    ),
    (
        "relationship name",
        "name = \"claim_policy\"",
        "name = \"claim_policy2\"",
    ),
    ("relationship from", "from = \"claim\"", "from = \"policy\""),
    (
        "relationship to",
        "to = \"policy\"\ncardinality",
        "to = \"claim\"\ncardinality",
    ),
    (
        "relationship cardinality",
        "cardinality = \"many-to-one\"",
        "cardinality = \"one-to-one\"",
    ),
    (
        "relationship join",
        "join = [{ from = \"Policy_Id\", to = \"Policy_Id\" }]",
        "join = []",
    ),
    (
        "relationship description",
        "description = \"The policy a claim",
        "description = \"A policy a claim",
    ),
    (
        "metric name",
        "name = \"open_claims\"",
        "name = \"open_claims2\"",
    ),
    (
        "metric concept",
        "concept = \"claim\"",
        "concept = \"policy\"",
    ),
    (
        "metric aggregation",
        "aggregation = \"count\"",
        "aggregation = \"count-distinct\"",
    ),
    (
        "metric measure",
        "measure = \"Claim_Id\"",
        "measure = \"Policy_Id\"",
    ),
    ("metric filter", "filter = \"Status_Code = 'O'\"\n", ""),
    (
        "metric grain",
        "grain = [\"status\"]",
        "grain = [\"status\", \"reported\"]",
    ),
    (
        "metric description",
        "description = \"Claims not yet closed",
        "description = \"Claims still open",
    ),
    (
        "rule name",
        "name = \"closed_has_date\"",
        "name = \"closed_has_date2\"",
    ),
    (
        "rule statement",
        "statement = \"A closed claim",
        "statement = \"Each closed claim",
    ),
    (
        "rule predicate",
        "predicate = \"Status_Code <> 'C' OR Close_Date IS NOT NULL\"\n",
        "",
    ),
    (
        "rule description",
        "description = \"Closure needs a date.\"",
        "description = \"Closure.\"",
    ),
    (
        "attribute values removed",
        "values = { O = \"Open\", C = \"Closed\" }\n",
        "",
    ),
];

/// AC1: one field at a time, every change is reported; adding `renamed_from` alone is not.
#[test]
fn every_field_change_is_reported() {
    let base_path = fixtures().join("base.toml");
    let base_text = std::fs::read_to_string(&base_path).unwrap_or_else(|e| panic!("{e}"));
    let base = load(&base_path);
    for (what, from, to) in FIELD_CHANGES {
        assert_eq!(
            base_text.matches(from).count(),
            1,
            "{what}: `{from}` must occur once"
        );
        let text = base_text.replacen(from, to, 1);
        let Ok(Parsed::Supported(changed)) = parse(&text) else {
            panic!("{what}: the changed file does not parse");
        };
        let d = diff(&base, &changed).unwrap_or_else(|e| panic!("{what}: {e}"));
        assert!(!d.changes.is_empty(), "{what}: no change reported");
    }
    for (what, entry) in [
        ("concept", "name = \"claim\"\n"),
        ("attribute", "name = \"status\"\n"),
        ("relationship", "name = \"claim_policy\"\n"),
        ("metric", "name = \"open_claims\"\n"),
        ("rule", "name = \"closed_has_date\"\n"),
    ] {
        let text = base_text.replacen(entry, &format!("{entry}renamed_from = \"gone\"\n"), 1);
        let Ok(Parsed::Supported(changed)) = parse(&text) else {
            panic!("{what}: the changed file does not parse");
        };
        let d = diff(&base, &changed).unwrap_or_else(|e| panic!("{what}: {e}"));
        assert!(
            d.changes.is_empty(),
            "{what}: renamed_from alone gave {:?}",
            d.changes
        );
        assert_eq!(d.notes.len(), 1, "{what}: {:?}", d.notes);
    }
}

/// AC1: a renamed attribute's values are compared with its old values (06.19).
#[test]
fn renamed_attribute_values_compared() {
    let d = diff_dir("renamed-attribute-values");
    assert_eq!(kinds(&d), ["attribute-renamed", "value-meaning-changed"]);
    let value = &d.changes[1];
    assert_eq!(value.name, "C");
    assert_eq!(value.attribute.as_deref(), Some("state"));
    let run = run_dir("renamed-attribute-values", &[]);
    assert_eq!(
        run.stdout,
        "attribute `state` of concept `claim` renamed from `status`\n\
         value `C` of attribute `state` of concept `claim` meaning changed\n  \
         meaning: \"Closed\" -> \"Closed (paid or denied)\"\n"
    );
}

/// AC2: the six `renamed_from` cases, for a concept and for a relationship, and a rename of
/// each other kind.
#[test]
fn renames_need_renamed_from() {
    for kind in ["concept", "relationship"] {
        let old = if kind == "concept" { "c" } else { "r2" };
        let case = |name: &str| format!("renames/{kind}-{name}");

        let r = run_dir(&case("rename"), &[]);
        assert_eq!(r.code, 1, "{kind} rename: {}", r.stderr);
        assert_eq!(r.stdout, format!("{kind} `d` renamed from `{old}`\n"));

        let r = run_dir(&case("plain"), &["--format", "json"]);
        assert_eq!(r.code, 1);
        let mut lines: Vec<&str> = r.stdout.lines().collect();
        lines.sort_unstable();
        assert_eq!(
            lines,
            [
                format!("{{\"change\":\"{kind}-added\",\"name\":\"d\"}}"),
                format!("{{\"change\":\"{kind}-removed\",\"name\":\"{old}\"}}"),
            ]
        );

        let r = run_dir(&case("unknown"), &[]);
        assert_eq!(r.code, 2, "{kind} unknown");
        assert!(r.stdout.is_empty());
        assert!(
            r.stderr.contains(&format!(
                "error: {kind} `d`: `renamed_from = \"x\"` names no {kind}"
            )),
            "{}",
            r.stderr
        );

        let r = run_dir(&case("stale"), &[]);
        assert_eq!(
            (r.code, r.stdout.as_str()),
            (0, ""),
            "{kind} stale: {}",
            r.stderr
        );
        assert_eq!(
            r.stderr,
            format!(
                "note: {kind} `{old}`: `renamed_from = \"x\"` is stale, the old file already has \
                 {kind} `{old}`\n"
            )
        );

        let r = run_dir(&case("both"), &[]);
        assert_eq!(r.code, 1, "{kind} both");
        assert_eq!(r.stdout, format!("{kind} `{old}` removed\n"));
        assert!(r.stderr.contains("is stale"), "{}", r.stderr);

        let r = run_dir(&case("copy"), &[]);
        assert_eq!(r.code, 1, "{kind} copy: {}", r.stderr);
        assert_eq!(r.stdout, format!("{kind} `d` added\n"));
        assert_eq!(
            r.stderr,
            format!(
                "note: {kind} `d`: `renamed_from = \"{old}\"` ignored, {kind} `{old}` still exists\n"
            )
        );
    }
    for kind in ["attribute", "metric", "rule"] {
        let d = diff_dir(&format!("kinds/{kind}-renamed"));
        assert_eq!(kinds(&d), [format!("{kind}-renamed")]);
    }
}

/// AC3: reordering and reformatting with no change in meaning is no change, in every format.
#[test]
fn formatting_only_is_empty() {
    let acme = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/acme/ontology.toml");
    let copy = fixtures().join("formatting/new.toml");
    let order = fixtures().join("order");
    for (old, new) in [
        (acme, copy),
        (order.join("old.toml"), order.join("new.toml")),
    ] {
        for format in ["text", "markdown", "json"] {
            let r = run_diff(&old, &new, &["--format", format]);
            assert_eq!(
                (r.code, r.stdout.as_str(), r.stderr.as_str()),
                (0, "", ""),
                "{} {format}",
                new.display()
            );
        }
    }
}

/// AC3: `key` keeps its order (06.23).
#[test]
fn key_order_is_a_change() {
    let r = run_dir("key-order", &[]);
    assert_eq!(r.code, 1);
    assert_eq!(
        r.stdout,
        "concept `claim` changed\n  key: [\"A\", \"B\", \"C\"] -> [\"B\", \"A\", \"C\"]\n"
    );
}

/// AC4: exit codes 0, 1 and 2.
#[test]
fn exit_codes() {
    let base = fixtures().join("base.toml");
    let errors = fixtures().join("errors");
    let r = run_diff(&base, &base, &[]);
    assert_eq!((r.code, r.stdout.as_str(), r.stderr.as_str()), (0, "", ""));
    assert_eq!(run_dir("kinds/rule-changed", &[]).code, 1);

    let missing = fixtures().join("no-such-file.toml");
    for (old, new, what) in [
        (&missing, &base, "missing old"),
        (&base, &missing, "missing new"),
        (&errors.join("not-toml.toml"), &base, "not TOML"),
        (&base, &errors.join("format-2.toml"), "format 2"),
        (&errors.join("format-2.toml"), &base, "format 2 old"),
    ] {
        for format in ["text", "json"] {
            let r = run_diff(old, new, &["--format", format]);
            assert_eq!(r.code, 2, "{what}: {}", r.stderr);
            assert!(r.stdout.is_empty(), "{what}");
            assert!(r.stderr.starts_with("error: "), "{what}: {}", r.stderr);
        }
    }
    let r = run_diff(&base, &errors.join("format-2.toml"), &[]);
    assert!(
        r.stderr.contains("format 2 is not supported"),
        "{}",
        r.stderr
    );

    let r = run_dir("renames/concept-unknown", &[]);
    assert_eq!(r.code, 2);
    assert!(r.stderr.contains("concept `d`"), "{}", r.stderr);
    assert_eq!(run_dir("renames/concept-stale", &[]).code, 0);
    assert_eq!(
        run_dir("renames/relationship-stale", &["--format", "json"]).code,
        0
    );

    // P5: two entries renamed from one.
    let r = run_dir("errors/two-renames", &[]);
    assert_eq!((r.code, r.stdout.as_str()), (2, ""));
    assert_eq!(
        r.stderr,
        "error: concepts `d` and `e` both have `renamed_from = \"c\"`\n"
    );
    let r = run_dir("errors/two-attribute-renames", &[]);
    assert_eq!((r.code, r.stdout.as_str()), (2, ""));
    assert_eq!(
        r.stderr,
        "error: attributes `a` and `b` of concept `c` both have `renamed_from = \"x\"`\n"
    );
    // P6: a name used twice within a kind, in either file.
    let r = run_dir("errors/duplicate-name", &[]);
    assert_eq!((r.code, r.stdout.as_str()), (2, ""));
    assert!(
        r.stderr
            .contains("relationship name `r1` is used more than once"),
        "{}",
        r.stderr
    );
    assert!(r.stderr.contains("new.toml"), "{}", r.stderr);
    let r = run_dir("errors/duplicate-attribute", &[]);
    assert_eq!((r.code, r.stdout.as_str()), (2, ""));
    assert!(
        r.stderr
            .contains("attribute name `status` of concept `claim` is used more than once"),
        "{}",
        r.stderr
    );
    assert!(r.stderr.contains("old.toml"), "{}", r.stderr);
}

/// The text of every old and new value in `all-kinds`, as each format must show it.
fn values_shown(d: &Diff) -> Vec<String> {
    let text = render_text(d);
    let mut values = Vec::new();
    for line in text.lines().filter(|l| l.starts_with("  ")) {
        let (_, rest) = line.split_once(": ").unwrap_or_else(|| panic!("{line}"));
        let rest = rest.split(" (still").next().unwrap_or(rest);
        let (old, new) = rest.split_once(" -> ").unwrap_or_else(|| panic!("{line}"));
        for v in [old, new] {
            values.push(v.trim_matches('"').to_string());
        }
    }
    values
}

/// A field value as the JSON of P9 must write it.
fn expected_json(value: &FieldValue) -> serde_json::Value {
    use serde_json::{json, Value};
    match value {
        FieldValue::Absent => Value::Null,
        FieldValue::Text(t) => json!(t),
        FieldValue::List(items) => json!(items),
        FieldValue::Join(pairs) => Value::Array(
            pairs
                .iter()
                .map(|(from, to)| json!({ "from": from, "to": to }))
                .collect(),
        ),
        FieldValue::Values(map) => json!(map),
        FieldValue::Malformed(reason) => json!(format!("malformed: {reason}")),
    }
}

/// AC5: three formats, deterministic, LF only, old and new values shown, JSON valid.
#[test]
fn outputs_are_deterministic_and_json_schema() {
    let d = diff_dir("all-kinds");
    let mut seen: Vec<ChangeKind> = d.changes.iter().map(|c| c.kind).collect();
    seen.sort();
    seen.dedup();
    assert_eq!(seen, ChangeKind::ALL, "all-kinds must hold every kind");
    assert!(d
        .changes
        .iter()
        .any(|c| c.fields.iter().any(|f| f.note.is_some())));

    let values = values_shown(&d);
    assert!(values.len() > 15, "{values:?}");
    for format in ["text", "markdown", "json"] {
        let first = run_dir("all-kinds", &["--format", format]);
        assert_eq!(first.code, 1, "{format}: {}", first.stderr);
        for _ in 1..100 {
            let again = run_dir("all-kinds", &["--format", format]);
            assert_eq!(again.stdout, first.stdout, "{format}");
            assert_eq!(again.code, 1);
        }
        assert!(!first.stdout.contains('\r'), "{format}");
        assert!(
            first.stdout.ends_with('\n') && !first.stdout.ends_with("\n\n"),
            "{format}"
        );
        if format == "json" {
            continue; // Compared value by value below.
        }
        for value in &values {
            if value == "(none)" {
                continue;
            }
            assert!(
                first.stdout.contains(value.as_str()),
                "{format}: `{value}` missing"
            );
        }
    }
    let library = [render_text(&d), render_markdown(&d), render_json(&d)];
    assert_eq!(library[0], run_dir("all-kinds", &[]).stdout);

    // JSON: one line per change, each valid against the committed schema.
    let schema_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/diff.schema.json");
    let schema_text = std::fs::read_to_string(&schema_path).unwrap_or_else(|e| panic!("{e}"));
    let schema: serde_json::Value =
        serde_json::from_str(&schema_text).unwrap_or_else(|e| panic!("schema: {e}"));
    let mut schemas = boon::Schemas::new();
    let mut compiler = boon::Compiler::new();
    let location = "file:///diff.schema.json";
    compiler
        .add_resource(location, schema)
        .unwrap_or_else(|e| panic!("{e}"));
    let index = compiler
        .compile(location, &mut schemas)
        .unwrap_or_else(|e| panic!("{e}"));
    let json = &library[2];
    assert_eq!(json.lines().count(), d.changes.len());
    let mut with_note = 0;
    for line in json.lines() {
        let value: serde_json::Value =
            serde_json::from_str(line).unwrap_or_else(|e| panic!("{line}: {e}"));
        if let Err(e) = schemas.validate(&value, index) {
            panic!("{line}: {e:#}");
        }
        with_note += usize::from(line.contains("\"note\":"));
    }
    assert!(with_note > 0, "no line with a note was validated");
    // Every old and new value, of every shape, is in the JSON as the library has it.
    let mut shapes = std::collections::HashSet::new();
    for (line, change) in json.lines().zip(&d.changes) {
        let value: serde_json::Value =
            serde_json::from_str(line).unwrap_or_else(|e| panic!("{line}: {e}"));
        let fields = value["fields"].as_array().cloned().unwrap_or_default();
        assert_eq!(fields.len(), change.fields.len(), "{line}");
        for (got, want) in fields.iter().zip(&change.fields) {
            assert_eq!(got["old"], expected_json(&want.old), "{line}");
            assert_eq!(got["new"], expected_json(&want.new), "{line}");
            for v in [&want.old, &want.new] {
                shapes.insert(std::mem::discriminant(v));
            }
        }
    }
    assert_eq!(
        shapes.len(),
        6,
        "all-kinds must hold every shape of FieldValue"
    );
    // The schema rejects what P9 does not allow.
    for bad in [
        r#"{"change":"concept-added"}"#,
        r#"{"change":"concept-renamed","name":"a"}"#,
        r#"{"change":"ontology-changed","name":"a","fields":[{"field":"name","old":null,"new":"a"}]}"#,
        r#"{"change":"concept-added","name":"a","extra":1}"#,
        r#"{"change":"value-added","name":"A","concept":"c","fields":[{"field":"meaning","old":null,"new":"x"}]}"#,
    ] {
        let value: serde_json::Value = serde_json::from_str(bad).unwrap_or_else(|e| panic!("{e}"));
        assert!(schemas.validate(&value, index).is_err(), "accepted {bad}");
    }

    // Markdown: text from the file is a code span, never Markdown, HTML or a mention.
    let r = run_dir("markdown", &["--format", "markdown"]);
    assert_eq!(
        r.stdout,
        "**1 change to the ontology**\n\n- rule `r` changed\n  - statement: `\"plain\"` -> \
         ```\"uses `code` and ``two``\\nthen @someone <b>\"```\n"
    );
}

/// AC8: relationships are matched by name (06.20).
#[test]
fn relationships_matched_by_name() {
    let r = run_dir("relationships-by-name", &[]);
    assert_eq!(r.code, 1);
    assert_eq!(
        r.stdout,
        "relationship `party_as_agent` changed\n  cardinality: \"many-to-one\" -> \"many-to-many\"\n"
    );
}

/// AC9: matching is per kind (06.21, 06.24).
#[test]
fn matching_is_per_kind() {
    let r = run_dir("per-kind/relationship-from-concept", &[]);
    assert_eq!((r.code, r.stdout.as_str()), (2, ""));
    assert!(
        r.stderr.contains("relationship `claim_link`"),
        "{}",
        r.stderr
    );

    let r = run_dir("per-kind/metric-from-concept", &[]);
    assert_eq!((r.code, r.stdout.as_str()), (2, ""));
    assert!(r.stderr.contains("metric `claim_count`"), "{}", r.stderr);

    let r = run_dir("per-kind/attribute-moved", &[]);
    assert_eq!(r.code, 1);
    assert_eq!(
        r.stdout,
        "attribute `status` of concept `claim` removed\nattribute `status` of concept `policy` added\n"
    );

    let r = run_dir("per-kind/attribute-moved-renamed", &[]);
    assert_eq!((r.code, r.stdout.as_str()), (2, ""));
    assert!(r.stderr.contains("attribute `state`"), "{}", r.stderr);
}

/// AC10: references follow renames (06.22).
#[test]
fn references_follow_renames() {
    let d = diff_dir("references/concept-renamed");
    assert_eq!(kinds(&d), ["concept-renamed"]);

    let d = diff_dir("references/attribute-renamed");
    assert_eq!(kinds(&d), ["attribute-renamed"]);

    let r = run_dir("references/concept-renamed-other-to", &[]);
    assert_eq!(
        r.stdout,
        "concept `contract` renamed from `policy`\n\
         relationship `claim_policy` changed\n  to: \"policy\" -> \"agent\"\n"
    );

    let r = run_dir("references/attribute-renamed-other-grain", &[]);
    assert_eq!(
        r.stdout,
        "attribute `state` of concept `policy` renamed from `status`\n\
         metric `policies` changed\n  grain: [\"status\"] -> [\"kind\"]\n"
    );
}
