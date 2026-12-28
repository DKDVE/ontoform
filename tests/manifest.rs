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

/// Whether `line` (trimmed) declares a module, under any visibility, or is an `include!`.
fn declares_module(line: &str) -> bool {
    let rest = match line.strip_prefix("pub") {
        Some(after) if after.starts_with('(') => {
            after.split_once(") ").map_or("", |(_, item)| item)
        }
        Some(after) => after.trim_start(),
        None => line,
    };
    rest.starts_with("mod ") || line.starts_with("include!")
}

/// One piece of a source file, as `allow_problems` sees it.
enum Piece {
    /// An attribute, joined across its lines until its brackets balance.
    Attribute(String),
    /// A plain `//` comment line.
    Comment,
    /// A doc comment, a blank line or a line of a `/* … */` comment.
    Skipped,
    /// Any other line.
    Code(String),
}

/// The file's pieces, each with its first line number.
fn pieces(text: &str) -> Vec<(usize, Piece)> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let mut out = Vec::new();
    let mut i = 0;
    let mut in_block = false;
    while i < lines.len() {
        let line = lines[i];
        let start = i + 1;
        if in_block || line.starts_with("/*") {
            in_block = !line.contains("*/");
            out.push((start, Piece::Skipped));
        } else if line.starts_with("#[") || line.starts_with("#![") {
            let mut attribute = String::new();
            let mut depth = 0i32;
            loop {
                attribute.push_str(lines[i]);
                depth += lines[i].matches('[').count() as i32;
                depth -= lines[i].matches(']').count() as i32;
                if depth <= 0 || i + 1 == lines.len() {
                    break;
                }
                i += 1;
            }
            out.push((start, Piece::Attribute(attribute)));
        } else if is_plain_comment(line) {
            out.push((start, Piece::Comment));
        } else if line.is_empty() || line.starts_with("//") {
            out.push((start, Piece::Skipped));
        } else {
            out.push((start, Piece::Code(line.to_string())));
        }
        i += 1;
    }
    out
}

/// The problems 07.9 forbids in one file's text, one message per problem (spec 07, P1): a
/// crate- or module-wide `#![allow(` or `#![expect(`; an `#[allow(` or `#[expect(` on a `mod`
/// or an `include!`, looking past attributes (across their lines), doc, plain and block
/// comments and blank lines; and a `dead_code` or `unused_imports` allow or expect without a
/// `//` reason line directly above it.
fn allow_problems(file: &str, text: &str) -> Vec<String> {
    let pieces = pieces(text);
    let mut problems = Vec::new();
    for (k, (line, piece)) in pieces.iter().enumerate() {
        let Piece::Attribute(attribute) = piece else {
            continue;
        };
        let at = format!("{file}:{line}");
        let compact: String = attribute.split_whitespace().collect();
        if compact.starts_with("#![allow(") || compact.starts_with("#![expect(") {
            problems.push(format!("{at}: crate- or module-wide allow"));
            continue;
        }
        if !(compact.starts_with("#[allow(") || compact.starts_with("#[expect(")) {
            continue;
        }
        let next = pieces[k + 1..].iter().find_map(|(_, p)| match p {
            Piece::Code(code) => Some(code.as_str()),
            _ => None,
        });
        if next.is_some_and(declares_module) {
            problems.push(format!("{at}: allow on a module or an include!"));
        }
        let names_lint = compact.contains("dead_code") || compact.contains("unused_imports");
        let reasoned = k > 0 && matches!(pieces[k - 1].1, Piece::Comment);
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
        // An attribute over several lines is not taken for the item.
        "// Reason.\n#[allow(dead_code)]\n#[cfg(any(\n    feature = \"a\",\n))]\nmod m;\n",
        "/* A block\n   comment. */\n#[allow(\n    dead_code\n)]\npub fn f() {}\n",
        "// Reason.\n#[allow(dead_code)]\n/* note */\npub(super) mod m;\n",
        "// Reason.\n#[allow(dead_code)]\npub(in crate::a) mod m;\n",
        "#[expect(dead_code)]\npub fn f() {}\n",
        "#![expect(dead_code)]\n",
    ];
    for text in bad {
        assert!(
            !allow_problems("f.rs", text).is_empty(),
            "accepted:\n{text}"
        );
    }
}

/// The manifest as a table.
fn manifest() -> toml::Table {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
    let text = std::fs::read_to_string(path).expect("read Cargo.toml");
    toml::from_str(&text).expect("Cargo.toml parses")
}

/// The version requirement of one dependency entry: a string, or a table's `version`.
fn requirement(entry: &toml::Value) -> Option<&str> {
    match entry {
        toml::Value::String(v) => Some(v),
        toml::Value::Table(t) => t.get("version").and_then(toml::Value::as_str),
        _ => None,
    }
}

/// Whether `requirement` is `MAJOR.MINOR`: no patch, no operator, no wildcard.
fn is_minor_pin(requirement: &str) -> bool {
    let parts: Vec<&str> = requirement.split('.').collect();
    parts.len() == 2
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

/// The features that name `dep:<name>`.
fn features_naming(manifest: &toml::Table, name: &str) -> Vec<String> {
    let dep = format!("dep:{name}");
    let mut found: Vec<String> = manifest["features"]
        .as_table()
        .expect("[features] is a table")
        .iter()
        .filter(|(_, list)| {
            list.as_array()
                .is_some_and(|l| l.iter().any(|f| f.as_str() == Some(dep.as_str())))
        })
        .map(|(feature, _)| feature.clone())
        .collect();
    found.sort();
    found
}

/// Spec 07, AC3 and AC8's manifest half, and plan decision P2: the package metadata, the
/// default features, minor-version pins, the optional dependencies, the package allowlist and
/// both licences.
#[test]
fn metadata_features_licences() {
    let manifest = manifest();
    let package = manifest["package"].as_table().expect("[package]");
    let field = |key: &str| package.get(key).and_then(toml::Value::as_str);
    assert_eq!(field("license"), Some("MIT"));
    assert_eq!(
        field("repository"),
        Some("https://github.com/DKDVE/ontoform")
    );
    assert!(field("description").is_some_and(|d| !d.is_empty()));
    assert_eq!(field("rust-version"), Some("1.97.1"));
    assert_eq!(field("readme"), Some("README.md"));
    assert!(package.get("publish").is_none(), "publish must be absent");
    let include: Vec<&str> = package["include"]
        .as_array()
        .expect("include is an array")
        .iter()
        .filter_map(toml::Value::as_str)
        .collect();
    assert_eq!(
        include,
        [
            "/Cargo.toml",
            "/Cargo.lock",
            "/README.md",
            "/LICENSE",
            "/src/**",
            "!/src/lib.rs"
        ]
    );

    let default: Vec<&str> = manifest["features"]["default"]
        .as_array()
        .expect("features.default is an array")
        .iter()
        .filter_map(toml::Value::as_str)
        .collect();
    assert_eq!(default, ["extract", "mcp"]);

    for section in ["dependencies", "dev-dependencies"] {
        for (name, entry) in manifest[section].as_table().expect("a table") {
            let version = requirement(entry).unwrap_or("");
            assert!(
                is_minor_pin(version),
                "[{section}] {name} = {version:?} is not pinned to MAJOR.MINOR"
            );
        }
    }

    let deps = manifest["dependencies"].as_table().expect("[dependencies]");
    let dag = deps["dag-agent"].as_table().expect("dag-agent is a table");
    assert_eq!(
        dag.get("optional").and_then(toml::Value::as_bool),
        Some(true)
    );
    assert_eq!(
        dag.get("default-features").and_then(toml::Value::as_bool),
        Some(false)
    );
    assert_eq!(features_naming(&manifest, "dag-agent"), ["eval", "extract"]);
    let rmcp = deps["rmcp"].as_table().expect("rmcp is a table");
    assert_eq!(
        rmcp.get("optional").and_then(toml::Value::as_bool),
        Some(true)
    );
    assert_eq!(features_naming(&manifest, "rmcp"), ["mcp"]);

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |path: &str| std::fs::read_to_string(root.join(path)).unwrap_or_default();
    assert!(read("LICENSE").starts_with("MIT License"), "LICENSE");
    let apache = read("bench/acme/LICENSE");
    assert!(
        apache.contains("Apache License") && apache.contains("Version 2.0"),
        "bench/acme/LICENSE"
    );
    assert!(
        root.join("bench/acme/NOTICE").is_file(),
        "bench/acme/NOTICE"
    );
}

/// The pin rule rejects what it must.
#[test]
fn minor_pin_rejects_bad_variants() {
    assert!(is_minor_pin("0.1") && is_minor_pin("1.54"));
    for bad in ["1", "1.2.3", "=0.1", "^0.1", "0.*", "*", "", "~1.2"] {
        assert!(!is_minor_pin(bad), "{bad}");
    }
}
