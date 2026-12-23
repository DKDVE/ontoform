//! Integration tests of `ontoform check` (spec 01). No test needs the `eval` feature, an API
//! key or the network.

use std::path::{Path, PathBuf};

use ontoform::check::Code;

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
