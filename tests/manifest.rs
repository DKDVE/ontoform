//! Tests that read `Cargo.toml` and the sources as text. Need no feature.

use std::path::{Path, PathBuf};

/// Spec 04, AC8: `mcp` is in the default feature set.
#[test]
fn mcp_in_default_features() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
    let text = std::fs::read_to_string(path).expect("read Cargo.toml");
    let manifest: toml::Table = toml::from_str(&text).expect("Cargo.toml parses");
    let default = manifest["features"]["default"]
        .as_array()
        .expect("features.default is an array");
    assert!(
        default.iter().any(|f| f.as_str() == Some("mcp")),
        "features.default is {default:?}"
    );
}

/// Every `.rs` file under `dir`, sorted.
fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).expect("read a source directory") {
            let path = entry.expect("a directory entry").path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

/// Whether `line` (trimmed) is a plain `//` comment: not a `///` or `//!` doc comment.
fn is_plain_comment(line: &str) -> bool {
    line.starts_with("//") && !line.starts_with("///") && !line.starts_with("//!")
}

/// Whether `line` (trimmed) declares a module or is an `include!`.
fn declares_module(line: &str) -> bool {
    let rest = line
        .strip_prefix("pub(crate) ")
        .or_else(|| line.strip_prefix("pub "))
        .unwrap_or(line);
    rest.starts_with("mod ") || line.starts_with("include!")
}

/// The problems 07.9 forbids in one file's text, one message per problem (spec 07, P1): a
/// crate- or module-wide `#![allow(`; an `#[allow(` on a `mod` or an `include!`, looking past
/// attributes, doc and plain comments and blank lines; and a `dead_code` or `unused_imports`
/// allow without a `//` reason line directly above it.
fn allow_problems(file: &str, text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let mut problems = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let at = format!("{file}:{}", i + 1);
        if line.starts_with("#![allow(") {
            problems.push(format!("{at}: crate- or module-wide allow"));
            continue;
        }
        if !line.starts_with("#[allow(") {
            continue;
        }
        let next = lines[i + 1..]
            .iter()
            .find(|l| !(l.is_empty() || l.starts_with("#[") || l.starts_with("//")));
        if next.is_some_and(|l| declares_module(l)) {
            problems.push(format!("{at}: allow on a module or an include!"));
        }
        let names_lint = line.contains("dead_code") || line.contains("unused_imports");
        let reasoned = i > 0 && is_plain_comment(lines[i - 1]);
        if names_lint && !reasoned {
            problems.push(format!("{at}: allow without a `//` reason line above it"));
        }
    }
    problems
}

/// Spec 07, 07.9 and P1: no crate-wide or module-wide allow under `src/`, and every
/// `dead_code` or `unused_imports` allow sits on one item with a one-line reason.
#[test]
fn allows_are_per_item() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut problems = Vec::new();
    for path in rust_files(&root.join("src")) {
        let text = std::fs::read_to_string(&path).expect("read a source file");
        let name = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .display()
            .to_string();
        problems.extend(allow_problems(&name, &text));
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The check of `allows_are_per_item` rejects each forbidden shape and accepts the allowed one.
#[test]
fn allow_check_rejects_bad_variants() {
    let good = "// Used by the library's tests only.\n#[allow(dead_code)]\npub fn f() {}\n";
    assert!(allow_problems("f.rs", good).is_empty());
    // A plain comment between the allow and its item is skipped, not taken for the item.
    let commented = "// Reason.\n#[allow(dead_code)]\n// More.\npub fn f() {}\n";
    assert!(allow_problems("f.rs", commented).is_empty());
    let bad = [
        "#![allow(dead_code)]\n",
        "// Reason.\n#[allow(dead_code)]\nmod m;\n",
        "// Reason.\n#[allow(unused)]\n#[cfg(feature = \"x\")]\n/// Docs.\n\npub mod m;\n",
        "// Reason.\n#[allow(clippy::all)]\n// A note.\npub(crate) mod m {}\n",
        "// Reason.\n#[allow(dead_code)]\ninclude!(\"modules.rs\");\n",
        "#[allow(dead_code)]\npub fn f() {}\n",
        "/// Docs are not a reason.\n#[allow(unused_imports)]\npub use x::y;\n",
        "//! Nor are these.\n#[allow(dead_code)]\npub fn f() {}\n",
    ];
    for text in bad {
        assert!(
            !allow_problems("f.rs", text).is_empty(),
            "accepted:\n{text}"
        );
    }
}
