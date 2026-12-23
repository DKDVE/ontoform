//! Integration tests of `ontoform check` (spec 01). No test needs the `eval` feature, an API
//! key or the network.

use std::path::{Path, PathBuf};

use ontoform::check::{check_without_schema, Code, Diagnostic};
use ontoform::ontology::{parse, Parsed, Pos};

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

/// AC2, schema-free half: each free fixture gives exactly its code, at its expected position.
#[test]
fn free_fixtures_give_their_code() {
    let fixtures = code_fixtures();
    for code in Code::ALL.into_iter().filter(|c| !c.needs_ddl()) {
        assert!(
            fixtures.iter().any(|(c, _)| *c == code),
            "no fixture for {}",
            code.name()
        );
    }
    for (code, name) in fixtures.iter().filter(|(c, _)| !c.needs_ddl()) {
        let found = without_abstract(check_without_schema(&parse_fixture(name)), *code);
        assert_eq!(found.len(), 1, "{name}: {found:#?}");
        assert_eq!(found[0].code, *code, "{name}: {found:#?}");
        assert_eq!(found[0].pos, expected_pos(name), "{name}: {found:#?}");
    }
    assert!(check_without_schema(&parse_fixture("valid.toml")).is_empty());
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

/// AC13: `values` syntax, schema-free.
#[test]
fn attribute_values_without_schema() {
    let ok = format!("{SMALL}values = {{ AG = \"Agent\", PH = \"Policyholder\" }}\n");
    assert!(check_without_schema(&parse_text(&ok)).is_empty());
    for bad in [
        "\"AG\"",
        "{ AG = 1 }",
        "{ AG = \"\" }",
        "{ \"\" = \"Nothing\" }",
        "{}",
    ] {
        let text = format!("{SMALL}values = {bad}\n");
        let found = check_without_schema(&parse_text(&text));
        assert_eq!(found.len(), 1, "{bad}: {found:#?}");
        assert_eq!(found[0].code, Code::InvalidValues, "{bad}");
        assert_eq!(found[0].pos, Pos { line: 9, column: 1 }, "{bad}");
    }
}
