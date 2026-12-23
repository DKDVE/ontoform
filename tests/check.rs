//! Integration tests of `ontoform check` (spec 01). No test needs the `eval` feature, an API
//! key or the network.

use std::path::{Path, PathBuf};

use ontoform::check::{check, check_without_schema, Code, Diagnostic};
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
        if stem == "valid" {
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

/// Drops the abstract-concept warnings that fixtures with an abstract concept need.
fn without_abstract(diagnostics: Vec<Diagnostic>, code: Code) -> Vec<Diagnostic> {
    diagnostics
        .into_iter()
        .filter(|d| code == Code::AbstractConcept || d.code != Code::AbstractConcept)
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
        assert_eq!(found[0].pos, expected_pos(name), "{name}: {found:#?}");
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
fn refuses_newer_format_in_the_library() {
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
