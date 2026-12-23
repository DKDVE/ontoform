//! Integration tests of `ontoform check` (spec 01). No test needs the `eval` feature, an API
//! key or the network.

use std::path::{Path, PathBuf};

use ontoform::check::{check, check_without_schema, render_human, Code, Diagnostic};
use ontoform::ontology::{parse, Parsed, Pos};
use ontoform::schema::{parse_ddl, Schema};

/// The repository root.
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Reads a file relative to the repository root.
fn read(path: impl AsRef<Path>) -> String {
    let path = root().join(path);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The lines of `text` between `start` and `end` markers.
fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let from = text.find(start).unwrap_or_else(|| panic!("no {start}")) + start.len();
    let to = from + text[from..].find(end).unwrap_or_else(|| panic!("no {end}"));
    &text[from..to]
}

/// AC12: `Code::ALL`, `codes.txt` and the README list the same names.
#[test]
fn codes_are_stable_and_documented() {
    let names: Vec<&str> = Code::ALL.iter().map(|code| code.name()).collect();
    let listed = read("tests/fixtures/codes.txt");
    let listed: Vec<&str> = listed.lines().collect();
    assert_eq!(
        names, listed,
        "Code::ALL and tests/fixtures/codes.txt differ"
    );

    let readme = read("README.md");
    let table = between(&readme, "<!-- codes:start -->", "<!-- codes:end -->");
    let mut documented: Vec<&str> = table
        .lines()
        .filter_map(|line| line.strip_prefix("| `"))
        .filter_map(|rest| rest.split('`').next())
        .collect();
    documented.sort_unstable();
    let mut expected = names.clone();
    expected.sort_unstable();
    assert_eq!(
        documented, expected,
        "README's code list differs from Code::ALL"
    );
}

/// The fixtures of `tests/fixtures/check/`: `(code, file name)` for every `<code>[.<variant>].toml`.
fn code_fixtures() -> Vec<(Code, String)> {
    let mut fixtures = Vec::new();
    for entry in std::fs::read_dir(root().join("tests/fixtures/check")).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        let Some(stem) = name.strip_suffix(".toml") else {
            continue;
        };
        if stem == "valid" || stem == "output-sample" {
            continue;
        }
        let code_name = stem.split('.').next().unwrap();
        let code = Code::from_name(code_name)
            .unwrap_or_else(|| panic!("fixture {name} does not name a code"));
        fixtures.push((code, name));
    }
    fixtures.sort();
    fixtures
}

/// Parses a fixture of `tests/fixtures/check/`.
fn parse_fixture(name: &str) -> Parsed {
    let source = read(Path::new("tests/fixtures/check").join(name));
    parse(&source).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The position in a fixture's first line, `# expect: <line>:<column>`.
fn expected_pos(name: &str) -> Pos {
    let source = read(Path::new("tests/fixtures/check").join(name));
    let first = source.lines().next().unwrap_or_default();
    let rest = first
        .strip_prefix("# expect: ")
        .unwrap_or_else(|| panic!("{name} has no `# expect:` line"));
    let (line, column) = rest.split_once(':').unwrap();
    Pos {
        line: line.trim().parse().unwrap(),
        column: column.trim().parse().unwrap(),
    }
}

/// Drops the abstract-concept warning from the three fixtures that need an abstract concept;
/// every other fixture keeps all its diagnostics.
fn without_abstract(diagnostics: Vec<Diagnostic>, code: Code) -> Vec<Diagnostic> {
    let needs_abstract = [
        Code::MetricOnAbstractConcept,
        Code::KeyWithoutTable,
        Code::AttributeWithoutTable,
    ];
    diagnostics
        .into_iter()
        .filter(|d| !(needs_abstract.contains(&code) && d.code == Code::AbstractConcept))
        .collect()
}

/// The fixture schema, `tests/fixtures/check/schema.ddl`.
fn fixture_schema() -> Schema {
    parse_ddl(&read("tests/fixtures/check/schema.ddl")).unwrap()
}

/// AC2: every code has a fixture, and each fixture gives exactly its code at its position.
#[test]
fn each_code_has_a_fixture() {
    let schema = fixture_schema();
    let fixtures = code_fixtures();
    for code in Code::ALL {
        assert!(
            fixtures.iter().any(|(c, _)| *c == code),
            "no fixture for {}",
            code.name()
        );
        let name = code.name();
        assert!(
            name.split('-')
                .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase())),
            "{name} is not kebab-case"
        );
    }
    for (code, name) in &fixtures {
        let found = without_abstract(check(&parse_fixture(name), &schema), *code);
        assert_eq!(found.len(), 1, "{name}: {found:#?}");
        assert_eq!(found[0].code, *code, "{name}: {found:#?}");
        let pos = expected_pos(name);
        assert_eq!(found[0].pos, pos, "{name}: {found:#?}");
        // The human output names the file and line, and prints the code as `severity[code]`.
        let line = render_human(name, &found);
        let prefix = format!(
            "{name}:{}:{}: {}[{}]: ",
            pos.line,
            pos.column,
            code.severity().as_str(),
            code.name()
        );
        assert!(line.starts_with(&prefix), "{line}");
        assert!(
            line.contains(&format!("error[{}]", code.name()))
                || line.contains(&format!("warning[{}]", code.name())),
            "{line}"
        );
    }
    assert!(check(&parse_fixture("valid.toml"), &schema).is_empty());
}

/// AC9: the schema-free entry point gives exactly the free part of `check`, on every fixture.
#[test]
fn schema_free_checks_run_alone() {
    let schema = fixture_schema();
    let mut ddl_only = 0;
    for (code, name) in code_fixtures() {
        let parsed = parse_fixture(&name);
        let free: Vec<Diagnostic> = check(&parsed, &schema)
            .into_iter()
            .filter(|d| !d.code.needs_ddl())
            .collect();
        let alone = check_without_schema(&parsed);
        assert_eq!(alone, free, "{name}");
        assert!(alone.iter().all(|d| !d.code.needs_ddl()), "{name}");
        if code.needs_ddl() {
            ddl_only += 1;
            assert!(alone.is_empty(), "{name}: {alone:#?}");
        }
    }
    assert!(ddl_only >= 8);
}

/// AC6: the ACME DDL, which has no statement terminators, is read as 13 tables.
#[test]
fn reads_acme_ddl() {
    let schema = parse_ddl(&read("bench/acme/DDL/ACME_small.ddl")).unwrap();
    assert_eq!(schema.tables.len(), 13);
    let columns = |table: &str| -> Vec<String> {
        schema
            .table(table)
            .unwrap()
            .columns
            .iter()
            .map(|c| c.name.clone())
            .collect()
    };
    assert_eq!(columns("Claim").len(), 14);
    assert_eq!(columns("Claim")[0], "Claim_Identifier");
    assert!(columns("Claim").contains(&"Claim_Status_Code".to_owned()));
    assert!(columns("Agreement_Party_Role").contains(&"Party_Role_Code".to_owned()));
}

/// Parses an ontology text that must be format 1 or unsupported, never a parse error.
fn parse_text(text: &str) -> Parsed {
    parse(text).unwrap_or_else(|e| panic!("{e}\n{text}"))
}

/// AC8 at library level: a newer format is refused alone, never misread.
#[test]
fn refuses_newer_format_through_the_library() {
    for format in ["2", "\"1\"", "1.0"] {
        let text = format!(
            "format = {format}\nname = \"x\"\n[[concepts]]\nname = \"a\"\nnot_in_format_1 = 3\n"
        );
        let found = check_without_schema(&parse_text(&text));
        assert_eq!(found.len(), 1, "{found:#?}");
        assert_eq!(found[0].code, Code::UnsupportedFormatVersion);
    }
    let found = check_without_schema(&parse_text("name = \"x\"\n"));
    assert_eq!(
        found.iter().map(|d| d.code).collect::<Vec<_>>(),
        vec![Code::MissingFormatVersion]
    );
}

/// The base text for small inline cases: one concept with a table and one attribute.
const SMALL: &str = "format = 1\nname = \"shop\"\n\n[[concepts]]\nname = \"customer\"\ntable = \"Customer\"\nkey = [\"Customer_Id\"]\n\n[[concepts.attributes]]\nname = \"segment\"\ncolumn = \"Segment_Code\"\n";

/// Runs both entry points on `text` against the fixture schema.
fn both(text: &str) -> (Vec<Diagnostic>, Vec<Diagnostic>) {
    let parsed = parse_text(text);
    (
        check(&parsed, &fixture_schema()),
        check_without_schema(&parsed),
    )
}

/// AC11 (and P4, P5): fields later items need are accepted without a diagnostic.
#[test]
fn fields_for_later_items() {
    let text = r#"format = 1
name = "shop"
base_iri = "https://example.com/shop#"
description = "A shop."

[[concepts]]
name = "customer"
table = "Customer"
key = ["Customer_Id"]
description = "Someone who buys."
renamed_from = "client"

[[concepts.attributes]]
name = "segment"
column = "Segment_Code"
description = "Retail or wholesale."
renamed_from = "kind"

[[concepts]]
name = "order"
table = "Orders"
key = ["Order_Id"]

[[concepts.attributes]]
name = "status"
column = "Status_Code"

[[relationships]]
name = "order_customer"
from = "order"
to = "customer"
cardinality = "many-to-one"
join = [{ from = "Customer_Id", to = "Customer_Id" }]
description = "Who placed the order."
renamed_from = "placed_by"

[[relationships]]
name = "customer"
from = "order"
to = "customer"
cardinality = "many-to-one"
join = [{ from = "Customer_Id", to = "Customer_Id" }]

[[metrics]]
name = "revenue"
concept = "order"
aggregation = "sum"
measure = "Amount"
grain = ["status"]
description = "Sum of amounts."
renamed_from = "sales"

[[rules]]
name = "amount_not_negative"
statement = "An order's amount is never negative."
description = "A sanity rule."
renamed_from = "positive_amount"
"#;
    let (with_ddl, without) = both(text);
    assert!(with_ddl.is_empty(), "{with_ddl:#?}");
    assert!(without.is_empty(), "{without:#?}");

    // Two relationships with the same name: one `duplicate-name`, at the second.
    let renamed = text.replacen(
        "name = \"customer\"\nfrom",
        "name = \"order_customer\"\nfrom",
        1,
    );
    let second = renamed
        .lines()
        .enumerate()
        .filter(|(_, line)| *line == "name = \"order_customer\"")
        .map(|(index, _)| index + 1)
        .nth(1)
        .unwrap();
    for found in [both(&renamed).0, both(&renamed).1] {
        assert_eq!(found.len(), 1, "{found:#?}");
        assert_eq!(found[0].code, Code::DuplicateName);
        assert_eq!(
            found[0].pos,
            Pos {
                line: second,
                column: 8
            }
        );
    }

    // A concept with a table and no key is `missing-key` with and without the DDL.
    let keyless = text.replacen("key = [\"Order_Id\"]\n", "", 1);
    for found in [both(&keyless).0, both(&keyless).1] {
        let codes: Vec<Code> = found.iter().map(|d| d.code).collect();
        assert_eq!(codes, vec![Code::MissingKey], "{found:#?}");
    }
}

/// AC13: `values` syntax, with and without the DDL; values are never checked against data.
#[test]
fn attribute_values() {
    // `ZZ` occurs in no data: `check` reads no data, so it passes.
    let ok =
        format!("{SMALL}values = {{ AG = \"Agent\", PH = \"Policyholder\", ZZ = \"Unused\" }}\n");
    let (with_ddl, without) = both(&ok);
    assert!(with_ddl.is_empty(), "{with_ddl:#?}");
    assert!(without.is_empty(), "{without:#?}");
    for bad in [
        "\"AG\"",
        "{ AG = 1 }",
        "{ AG = \"\" }",
        "{ \"\" = \"Nothing\" }",
        "{}",
    ] {
        let text = format!("{SMALL}values = {bad}\n");
        let (with_ddl, without) = both(&text);
        assert_eq!(with_ddl, without, "{bad}");
        assert_eq!(with_ddl.len(), 1, "{bad}: {with_ddl:#?}");
        assert_eq!(with_ddl[0].code, Code::InvalidValues, "{bad}");
        assert_eq!(with_ddl[0].pos, Pos { line: 9, column: 1 }, "{bad}");
    }
    // An inline attribute table: its own start is the attribute's position.
    let inline = "format = 1\nname = \"shop\"\n\n[[concepts]]\nname = \"customer\"\ntable = \"Customer\"\nkey = [\"Customer_Id\"]\nattributes = [{ name = \"segment\", column = \"Segment_Code\", values = { R = 1 } }]\n";
    let (with_ddl, _) = both(inline);
    assert_eq!(with_ddl.len(), 1, "{with_ddl:#?}");
    assert_eq!(
        with_ddl[0].pos,
        Pos {
            line: 8,
            column: 15
        }
    );
}

/// What one run of the binary printed and returned.
#[derive(Debug, PartialEq, Eq)]
struct Run {
    stdout: String,
    stderr: String,
    code: Option<i32>,
}

/// Runs `ontoform` with `args` from the repository root.
fn ontoform(args: &[&str]) -> Run {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_ontoform"))
        .args(args)
        .current_dir(root())
        .output()
        .unwrap();
    Run {
        stdout: String::from_utf8(output.stdout).unwrap(),
        stderr: String::from_utf8(output.stderr).unwrap(),
        code: output.status.code(),
    }
}

/// Writes `text` to a file of the test's scratch directory and returns its path.
fn scratch(name: &str, text: &str) -> String {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, text).unwrap();
    path.display().to_string()
}

const SCHEMA: &str = "tests/fixtures/check/schema.ddl";

/// P2: a file that does not deserialize exits 2 with `error: <file>:<line>:<column>: <message>`.
#[test]
fn parse_errors_have_positions() {
    let cases = [
        (
            "unknown-key.toml",
            format!("{SMALL}colour = \"red\"\n"),
            (12, 1),
        ),
        (
            "no-column.toml",
            "format = 1\nname = \"shop\"\n\n[[concepts]]\nname = \"customer\"\ntable = \"Customer\"\nkey = [\"Customer_Id\"]\n\n[[concepts.attributes]]\nname = \"segment\"\n".to_owned(),
            (9, 1),
        ),
        (
            "name-type.toml",
            "format = 1\nname = \"shop\"\n\n[[concepts]]\nname = 3\n".to_owned(),
            (5, 8),
        ),
        (
            "relationship-without-name.toml",
            format!("{SMALL}\n[[relationships]]\nfrom = \"customer\"\nto = \"customer\"\ncardinality = \"one-to-one\"\n"),
            (13, 1),
        ),
    ];
    for (name, text, (line, column)) in cases {
        let file = scratch(name, &text);
        let Err(ontoform::ontology::OntologyError::Toml { message, .. }) = parse(&text) else {
            panic!("{name} should not parse");
        };
        let run = ontoform(&["check", &file, "--ddl", SCHEMA]);
        assert_eq!(run.code, Some(2), "{name}: {run:?}");
        assert_eq!(run.stdout, "", "{name}");
        assert_eq!(
            run.stderr,
            format!("error: {file}:{line}:{column}: {message}\n"),
            "{name}"
        );
    }
}

/// AC3: exit codes.
#[test]
fn exit_codes() {
    let fixture = |name: &str| format!("tests/fixtures/check/{name}");
    // Any error-level diagnostic: 1.
    assert_eq!(
        ontoform(&["check", &fixture("unknown-column.toml"), "--ddl", SCHEMA]).code,
        Some(1)
    );
    assert_eq!(
        ontoform(&["check", &fixture("missing-key.toml"), "--ddl", SCHEMA]).code,
        Some(1)
    );
    // No problem: 0.
    assert_eq!(
        ontoform(&["check", &fixture("valid.toml"), "--ddl", SCHEMA]).code,
        Some(0)
    );
    // No --ddl: a usage error.
    assert_eq!(ontoform(&["check", &fixture("valid.toml")]).code, Some(2));
    // Missing, unreadable or unparsable inputs: 2.
    let invalid = scratch("invalid.toml", "format = \n");
    let unknown_key = scratch(
        "unknown-top-key.toml",
        "format = 1\nname = \"x\"\nextra = 1\n",
    );
    let bad_ddl = scratch("bad.ddl", "CREATE TABLE A (x int\n");
    let not_ddl = scratch("not.ddl", "DROP TABLE A\n");
    for args in [
        vec!["check", "tests/fixtures/check/absent.toml", "--ddl", SCHEMA],
        vec![
            "check",
            &fixture("valid.toml"),
            "--ddl",
            "tests/fixtures/check/absent.ddl",
        ],
        vec!["check", "tests/fixtures/check", "--ddl", SCHEMA],
        vec!["check", &invalid, "--ddl", SCHEMA],
        vec!["check", &unknown_key, "--ddl", SCHEMA],
        vec!["check", &fixture("valid.toml"), "--ddl", &bad_ddl],
        vec!["check", &fixture("valid.toml"), "--ddl", &not_ddl],
    ] {
        let run = ontoform(&args);
        assert_eq!(run.code, Some(2), "{args:?}: {run:?}");
        assert!(run.stderr.starts_with("error: "), "{args:?}: {run:?}");
        assert_eq!(run.stdout, "", "{args:?}");
    }
    // Only warnings: 0, or 1 with --deny-warnings.
    let warnings = fixture("abstract-concept.toml");
    let run = ontoform(&["check", &warnings, "--ddl", SCHEMA]);
    assert_eq!(run.code, Some(0), "{run:?}");
    assert!(run.stdout.contains("warning[abstract-concept]"));
    let run = ontoform(&["check", &warnings, "--ddl", SCHEMA, "--deny-warnings"]);
    assert_eq!(run.code, Some(1), "{run:?}");
    assert_eq!(run.stderr, "");
}

/// AC4: 100 runs give byte-identical output and exit code, and diagnostics are sorted.
#[test]
fn output_is_deterministic() {
    let text = format!(
        "{SMALL}values = {{}}\n\n[[concepts]]\nname = \"party\"\n\n[[concepts]]\nname = \"order\"\ntable = \"Orderz\"\n\n[[metrics]]\nname = \"m\"\nconcept = \"nobody\"\naggregation = \"total\"\nmeasure = \"x\"\nfilter = \"a =\"\n\n[[rules]]\nname = \"m\"\nstatement = \"s\"\npredicate = \"Nope.x = 1 AND y = 2\"\n"
    );
    let file = scratch("many-problems.toml", &text);
    for format in ["human", "json"] {
        let first = ontoform(&["check", &file, "--ddl", SCHEMA, "--format", format]);
        assert_eq!(first.code, Some(1), "{first:?}");
        assert!(first.stdout.lines().count() >= 8, "{}", first.stdout);
        for _ in 1..100 {
            assert_eq!(
                ontoform(&["check", &file, "--ddl", SCHEMA, "--format", format]),
                first
            );
        }
    }
    let diagnostics = check(&parse_text(&text), &fixture_schema());
    let keys: Vec<(Pos, &str, &str)> = diagnostics
        .iter()
        .map(|d| (d.pos, d.code.name(), d.message.as_str()))
        .collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted);
}

/// AC7: JSON Lines with exactly the six keys, in order, with the right types.
#[test]
fn json_output_fields() {
    let file = "tests/fixtures/check/output-sample.toml";
    let run = ontoform(&["check", file, "--ddl", SCHEMA, "--format", "json"]);
    assert_eq!(run.code, Some(1), "{run:?}");
    let expected = check(&parse_fixture("output-sample.toml"), &fixture_schema());
    let lines: Vec<&str> = run.stdout.lines().collect();
    assert_eq!(lines.len(), expected.len());
    assert!(lines.len() >= 2);
    for (line, diagnostic) in lines.iter().zip(&expected) {
        let value: serde_json::Value = serde_json::from_str(line).unwrap();
        let object = value.as_object().unwrap();
        let keys: Vec<&str> = line
            .trim_start_matches('{')
            .split(",\"")
            .map(|part| part.trim_start_matches('"').split('"').next().unwrap())
            .collect();
        assert_eq!(
            keys,
            ["code", "severity", "file", "line", "column", "message"],
            "{line}"
        );
        assert_eq!(object.len(), 6);
        assert_eq!(object["code"], diagnostic.code.name());
        assert_eq!(object["severity"], diagnostic.severity().as_str());
        assert_eq!(object["file"], file);
        assert_eq!(object["line"].as_u64(), Some(diagnostic.pos.line as u64));
        assert_eq!(
            object["column"].as_u64(),
            Some(diagnostic.pos.column as u64)
        );
        assert_eq!(object["message"], diagnostic.message.as_str());
    }
}

/// AC8: a newer format is refused with its own code, exit 1, not a parse error.
#[test]
fn refuses_newer_format() {
    for format in ["2", "\"1\""] {
        let file = scratch(
            &format!("format-{}.toml", format.len()),
            &format!("format = {format}\nname = \"x\"\n\n[[concepts]]\nname = \"a\"\nshape = \"new in format 2\"\n"),
        );
        let run = ontoform(&["check", &file, "--ddl", SCHEMA]);
        assert_eq!(run.code, Some(1), "{run:?}");
        assert_eq!(run.stderr, "");
        assert_eq!(run.stdout.lines().count(), 1, "{run:?}");
        assert!(
            run.stdout.contains("error[unsupported-format-version]"),
            "{run:?}"
        );
    }
    let file = scratch("no-format.toml", "name = \"x\"\n");
    let run = ontoform(&["check", &file, "--ddl", SCHEMA]);
    assert_eq!(run.code, Some(1));
    assert_eq!(
        run.stdout,
        format!("{file}:1:1: error[missing-format-version]: the file has no `format`; add `format = 1`\n")
    );
}

const ACME_DDL: &str = "bench/acme/DDL/ACME_small.ddl";

/// AC1: the committed ACME example passes with only the abstract-concept warning.
#[test]
fn acme_example_passes() {
    let example = "examples/acme/ontology.toml";
    let run = ontoform(&["check", example, "--ddl", ACME_DDL]);
    assert_eq!(run.code, Some(0), "{run:?}");
    assert_eq!(run.stderr, "");
    let lines: Vec<&str> = run.stdout.lines().collect();
    assert_eq!(lines.len(), 1, "{run:?}");
    assert!(
        lines[0].starts_with(&format!("{example}:"))
            && lines[0].contains(": warning[abstract-concept]: concept `party`"),
        "{run:?}"
    );
    let denied = ontoform(&["check", example, "--ddl", ACME_DDL, "--deny-warnings"]);
    assert_eq!(denied.code, Some(1), "{denied:?}");
    assert_eq!(denied.stdout, run.stdout);

    let Parsed::Supported(ontology) = parse(&read(example)).unwrap() else {
        panic!("the example is format 1");
    };
    let tabled: Vec<_> = ontology
        .concepts
        .iter()
        .filter(|c| c.table.is_some())
        .collect();
    assert!(tabled
        .iter()
        .all(|c| c.key.as_ref().is_some_and(|k| !k.value.is_empty())));
    assert!(tabled
        .iter()
        .any(|c| c.key.as_ref().is_some_and(|k| k.value.len() > 1)));
    assert!(ontology.concepts.iter().any(|c| c.table.is_none()));
    assert!(!ontology.relationships.is_empty());
    assert!(ontology
        .metrics
        .iter()
        .any(|m| m.filter.is_some() && m.grain.as_ref().is_some_and(|g| !g.is_empty())));
    assert!(ontology.rules.iter().any(|r| r.predicate.is_some()));
}

/// The README's example passes `check` against the ACME DDL, so it cannot drift.
#[test]
fn readme_example_parses() {
    let readme = read("README.md");
    let block = between(&readme, "<!-- example:start -->", "<!-- example:end -->");
    let toml = between(block, "```toml\n", "```");
    let parsed = parse_text(toml);
    let schema = parse_ddl(&read(ACME_DDL)).unwrap();
    let found = check(&parsed, &schema);
    assert!(found.is_empty(), "{found:#?}");
}
