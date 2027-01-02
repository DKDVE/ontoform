//! Spec 07: the release workflow, the pins and permissions of every workflow, and the
//! placeholder SHA of the example workflow (plan decisions P6, P7, P9). Needs no feature.
//!
//! The YAML files are read as text with line checks, as `tests/ci.rs` and `tests/action.rs` do;
//! each check has a test that it rejects a broken variant.

mod workflow_text;

use std::path::{Path, PathBuf};
use std::process::Command;

use workflow_text::{
    check_no_expressions_in_run, first_pin_by_tag, indent, is_pinned, top_level_block, uses_lines,
};

/// The repository root.
const ROOT: &str = env!("CARGO_MANIFEST_DIR");

/// The release workflow's path from the root, the key `check_contents_write` looks for.
const RELEASE_PATH: &str = ".github/workflows/release.yml";

/// The release workflow (P6).
const RELEASE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/.github/workflows/release.yml");

/// The example workflow, whose `uses:` line pins the Action to a release (item 17, spec 19).
const EXAMPLE: &str = "examples/github-action/ontology-diff.yml";

/// The four targets of 07.3 with their runners, in the workflow's order.
const MATRIX: [(&str, &str); 4] = [
    ("x86_64-unknown-linux-gnu", "ubuntu-24.04"),
    ("x86_64-apple-darwin", "macos-15-intel"),
    ("aarch64-apple-darwin", "macos-15"),
    ("x86_64-pc-windows-msvc", "windows-2025"),
];

/// The file at `path`; panics with the path if it cannot be read.
fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// Every workflow file of this repository, the example workflows and `action.yml`, sorted.
fn workflow_files() -> Vec<PathBuf> {
    let root = Path::new(ROOT);
    let mut files = vec![root.join("action.yml")];
    for dir in [".github/workflows", "examples/github-action"] {
        for entry in std::fs::read_dir(root.join(dir)).unwrap_or_else(|e| panic!("{dir}: {e}")) {
            files.push(entry.unwrap_or_else(|e| panic!("{e}")).path());
        }
    }
    files.sort();
    files
}

/// Decision 3: every `uses:` other than `./` is pinned to a full SHA with its version.
fn check_pinned(text: &str) -> Result<(), String> {
    let unpinned: Vec<&str> = uses_lines(text)
        .into_iter()
        .filter(|line| {
            let value = line.replace('"', "");
            let value = value.split("uses:").nth(1).unwrap_or("").trim().to_string();
            value != "./" && !is_pinned(line)
        })
        .collect();
    if unpinned.is_empty() {
        Ok(())
    } else {
        Err(format!("not pinned to a SHA with a version: {unpinned:?}"))
    }
}

/// The lines of the job `name` under `jobs:`, up to the next job.
fn job<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    let header = format!("  {name}:");
    let mut lines = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        if inside {
            let other_job = indent(line) == 2 && line.trim_end().ends_with(':');
            if other_job || (!line.is_empty() && indent(line) == 0) {
                break;
            }
            lines.push(line);
        } else if line == header {
            inside = true;
        }
    }
    lines
}

/// Decision 3: across `files` (path from the root, text), nothing grants `write-all`,
/// `contents: write` appears exactly once, in `release.yml`'s `release` job, and
/// `release.yml`'s top-level permissions are exactly `contents: read`.
fn check_contents_write(files: &[(String, String)]) -> Result<(), String> {
    let mut writes = Vec::new();
    for (name, text) in files {
        let count = text
            .lines()
            .filter(|l| l.replace(['"', '\''], "").contains("contents: write"))
            .count();
        if count > 0 {
            writes.push((name.as_str(), count));
        }
        if text.contains("write-all") {
            return Err(format!("{name} grants write-all"));
        }
    }
    if writes != [(RELEASE_PATH, 1)] {
        return Err(format!("contents: write appears in {writes:?}"));
    }
    let Some((_, release)) = files.iter().find(|(n, _)| n == RELEASE_PATH) else {
        return Err("no release.yml".to_string());
    };
    if !job(release, "release")
        .iter()
        .any(|l| l.trim() == "contents: write")
    {
        return Err("contents: write is not in the release job".to_string());
    }
    let top = top_level_block(release, "permissions");
    if top != ["permissions:", "  contents: read"] {
        return Err(format!("release.yml's top-level permissions are {top:?}"));
    }
    Ok(())
}

/// The `(target, os)` pairs of the build matrix, in order.
fn matrix(text: &str) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    let mut target: Option<String> = None;
    for line in text.lines() {
        let line = line.trim();
        if let Some(t) = line.strip_prefix("- target: ") {
            target = Some(t.to_string());
        } else if let Some(os) = line.strip_prefix("os: ") {
            if let Some(t) = target.take() {
                pairs.push((t, os.to_string()));
            }
        }
    }
    pairs
}

/// P6: the shape of `release.yml`.
fn check_release_shape(text: &str) -> Result<(), String> {
    let on = top_level_block(text, "on");
    if on != ["on:", "  push:", "    tags: ['v*']"] {
        return Err(format!(
            "the on: block is {on:?}, not the v* tag push alone"
        ));
    }
    let pairs = matrix(text);
    let expected: Vec<(String, String)> = MATRIX
        .iter()
        .map(|(t, o)| (t.to_string(), o.to_string()))
        .collect();
    if pairs != expected {
        return Err(format!("the matrix is {pairs:?}"));
    }
    let toolchains: Vec<&str> = text
        .lines()
        .filter_map(|l| l.trim().strip_prefix("toolchain:"))
        .map(str::trim)
        .collect();
    if toolchains != ["1.97.1"] {
        return Err(format!("the toolchain is {toolchains:?}, not 1.97.1"));
    }
    let required = [
        (
            "a tag-equals-version step",
            "if [ \"$TAG\" != \"v$version\" ]; then",
        ),
        (
            "the smoke step",
            "\"$bin\" check examples/acme/ontology.toml --ddl bench/acme/DDL/ACME_small.ddl",
        ),
        (
            "the --locked release build",
            "cargo build --locked --release --target \"$TARGET\"",
        ),
        ("SHA256SUMS", "sha256sum -- *.tar.gz *.zip >SHA256SUMS"),
        (
            "a draft release of an existing tag",
            "gh release create \"$TAG\" --verify-tag --draft --title \"$TAG\"",
        ),
        (
            "a checkout without a stored token",
            "persist-credentials: false",
        ),
    ];
    for (what, needle) in required {
        if !text.contains(needle) {
            return Err(format!("no {what} (`{needle}`)"));
        }
    }
    if uses_lines(text).iter().any(|l| l.contains("rust-cache")) {
        return Err("the release workflow restores a rust-cache".to_string());
    }
    check_no_expressions_in_run(text)
}

/// Decision 3, P7: every workflow, the examples and `action.yml` pin every action.
#[test]
fn every_workflow_pinned() {
    let files = workflow_files();
    assert!(files.len() >= 5, "{files:?}");
    for path in files {
        if let Err(e) = check_pinned(&read(&path)) {
            panic!("{}: {e}", path.display());
        }
    }
}

/// Decision 3, P7: only the release job may write the repository's contents.
#[test]
fn contents_write_only_in_release() {
    let files: Vec<(String, String)> = workflow_files()
        .iter()
        .map(|p| {
            let name = p.strip_prefix(ROOT).unwrap_or(p).to_string_lossy();
            (name.into_owned(), read(p))
        })
        .collect();
    if let Err(e) = check_contents_write(&files) {
        panic!("{e}");
    }
}

/// P6, P7: the release workflow's trigger, matrix, toolchain and steps.
#[test]
fn release_workflow_shape() {
    if let Err(e) = check_release_shape(&read(Path::new(RELEASE))) {
        panic!("{RELEASE}: {e}");
    }
}

/// Each check above rejects a file that breaks its rule (item 12's P3).
#[test]
fn checks_reject_bad_variants() {
    let release = read(Path::new(RELEASE));
    assert_eq!(check_release_shape(&release), Ok(()));
    let bad_shapes = [
        (
            "branch trigger",
            release.replace("    tags: ['v*']\n", "    tags: ['v*']\n    branches: [main]\n"),
        ),
        (
            "workflow_dispatch",
            release.replace("on:\n  push:\n", "on:\n  workflow_dispatch:\n  push:\n"),
        ),
        (
            "a target dropped",
            release.replace(
                "          - target: aarch64-apple-darwin\n            os: macos-15\n",
                "",
            ),
        ),
        ("stable toolchain", release.replace("toolchain: 1.97.1", "toolchain: stable")),
        (
            "no tag check",
            release.replace("if [ \"$TAG\" != \"v$version\" ]; then", "if false; then"),
        ),
        (
            "no smoke check",
            release.replace("\"$bin\" check examples/acme", "\"$bin\" --version # examples/acme"),
        ),
        ("no --locked", release.replace("cargo build --locked --release", "cargo build --release")),
        ("no checksums", release.replace("sha256sum -- ", "ls -- ")),
        ("no --verify-tag", release.replace("--verify-tag ", "")),
        ("no --draft", release.replace("--draft ", "")),
        (
            "stored token",
            release.replace("persist-credentials: false", "persist-credentials: true"),
        ),
        (
            "rust-cache",
            release.replace(
                "      - name: Build\n",
                "      - uses: Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0 # v2.9.3\n      - name: Build\n",
            ),
        ),
        (
            "expression in run",
            release.replace("cat SHA256SUMS", "echo ${{ github.ref_name }}"),
        ),
    ];
    for (what, bad) in bad_shapes {
        assert_ne!(bad, release, "{what}: the variant changes nothing");
        assert!(check_release_shape(&bad).is_err(), "{what}");
    }

    assert_eq!(check_pinned(&release), Ok(()));
    let by_tag = first_pin_by_tag(&release).expect("release.yml pins an action by SHA");
    assert_ne!(by_tag, release, "by tag: the variant changes nothing");
    assert!(check_pinned(&by_tag).is_err(), "by tag");

    let others = vec![
        (
            ".github/workflows/ci.yml".to_string(),
            "permissions:\n  contents: read\n".to_string(),
        ),
        (RELEASE_PATH.to_string(), release.clone()),
    ];
    assert_eq!(check_contents_write(&others), Ok(()));
    let bad_permissions = [
        (
            "write in another workflow",
            vec![
                (
                    ".github/workflows/ci.yml".to_string(),
                    "permissions:\n  contents: write\n".to_string(),
                ),
                (RELEASE_PATH.to_string(), release.clone()),
            ],
        ),
        (
            "another top-level permission",
            vec![(
                RELEASE_PATH.to_string(),
                release.replace(
                    "permissions:\n  contents: read\n",
                    "permissions:\n  contents: read\n  packages: read\n",
                ),
            )],
        ),
        (
            "write in the build job",
            vec![(
                RELEASE_PATH.to_string(),
                release
                    .replace("    permissions:\n      contents: write\n", "")
                    .replace(
                        "    runs-on: ${{ matrix.os }}\n",
                        "    runs-on: ${{ matrix.os }}\n    permissions:\n      contents: write\n",
                    ),
            )],
        ),
        (
            "write twice",
            vec![(
                RELEASE_PATH.to_string(),
                release.replace(
                    "    runs-on: ${{ matrix.os }}\n",
                    "    runs-on: ${{ matrix.os }}\n    permissions:\n      contents: write\n",
                ),
            )],
        ),
    ];
    let write_all = (
        "write-all in another workflow",
        vec![
            (
                ".github/workflows/ci.yml".to_string(),
                "permissions: write-all\n".to_string(),
            ),
            (RELEASE_PATH.to_string(), release.clone()),
        ],
    );
    let elsewhere = (
        "a release.yml outside .github/workflows",
        vec![(
            "examples/github-action/release.yml".to_string(),
            release.clone(),
        )],
    );
    for (what, files) in bad_permissions.into_iter().chain([write_all, elsewhere]) {
        assert!(check_contents_write(&files).is_err(), "{what}");
    }

    let tracked = vec![
        (EXAMPLE.to_string(), example_line(&"a".repeat(40))),
        ("README.md".to_string(), "text\n".to_string()),
    ];
    assert_eq!(placeholder_hits(&tracked), Vec::<String>::new());
    for (what, files) in [
        (
            "on the example's `uses:` line",
            vec![(EXAMPLE.to_string(), example_line(&"0".repeat(40)))],
        ),
        (
            "in another file",
            vec![("src/x.rs".to_string(), format!("// {}\n", "0".repeat(40)))],
        ),
        (
            "on another line of the example",
            vec![(
                EXAMPLE.to_string(),
                format!("{}# {}\n", example_line("a"), "0".repeat(40)),
            )],
        ),
    ] {
        assert!(!placeholder_hits(&files).is_empty(), "{what}");
    }
    // A longer hex run holding 40 zeros is not the placeholder.
    let hash = vec![("x.txt".to_string(), format!("{}a\n", "0".repeat(40)))];
    assert!(placeholder_hits(&hash).is_empty());
}

/// The example's `uses:` line pinned to `sha`.
fn example_line(sha: &str) -> String {
    format!("      - uses: DKDVE/ontoform@{sha} # v0.1.0\n")
}

/// Every place in `files` (path, text) with a run of exactly 40 `0` characters bounded by
/// non-hex characters (P9; item 17's AC4), the example's `uses:` line included.
fn placeholder_hits(files: &[(String, String)]) -> Vec<String> {
    // Built at run time, so this file never holds the run it looks for.
    let zeros = "0".repeat(40);
    let mut hits = Vec::new();
    for (path, text) in files {
        for (i, line) in text.lines().enumerate() {
            let bytes = line.as_bytes();
            let mut from = 0;
            while let Some(found) = line[from..].find(&zeros) {
                let start = from + found;
                let end = start + zeros.len();
                let before = start.checked_sub(1).map(|j| bytes[j]);
                let after = bytes.get(end).copied();
                let bounded = |b: Option<u8>| !b.is_some_and(|b| b.is_ascii_hexdigit());
                if bounded(before) && bounded(after) {
                    hits.push(format!("{path}:{}", i + 1));
                }
                from = start + 1;
            }
        }
    }
    hits
}

/// Every tracked file that reads as text, with its path relative to the root.
fn tracked_text_files() -> Vec<(String, String)> {
    let output = Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(ROOT)
        .output()
        .unwrap_or_else(|e| panic!("git ls-files: {e}"));
    assert!(output.status.success(), "git ls-files failed");
    String::from_utf8_lossy(&output.stdout)
        .split('\0')
        .filter(|p| !p.is_empty())
        .filter_map(|p| {
            let text = std::fs::read_to_string(Path::new(ROOT).join(p)).ok()?;
            Some((p.to_string(), text))
        })
        .collect()
}

/// Open question 5, P9, and item 17's AC4: no 40-zero SHA in any tracked text file. Item 17's
/// pin commit replaced the last one, on the example's `uses:` line.
#[test]
fn no_placeholder_sha_outside_example() {
    let files = tracked_text_files();
    assert!(
        files.iter().any(|(p, _)| p == EXAMPLE),
        "{EXAMPLE} is not tracked"
    );
    let hits = placeholder_hits(&files);
    assert!(hits.is_empty(), "a 40-zero SHA in: {hits:?}");
}

/// `X.Y.Z` as numbers; `None` for any other form.
fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let mut parts = text.split('.');
    let mut next = || -> Option<u64> {
        let part = parts.next()?;
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        part.parse().ok()
    };
    let version = (next()?, next()?, next()?);
    parts.next().is_none().then_some(version)
}

/// Spec 19, 19.6: the example pins the highest `vX.Y.Z` tag of `tags` (name, commit) that is not
/// above `version`, by that tag's commit, with ` # <tag>` after the SHA and `version: X.Y.Z`
/// as its input. Any `v*` tag of another form is an error.
fn check_example_pin(
    example: &str,
    version: &str,
    tags: &[(String, String)],
) -> Result<(), String> {
    let want = parse_version(version).ok_or(format!("the version {version} is not X.Y.Z"))?;
    let mut chosen: Option<((u64, u64, u64), &str, &str)> = None;
    for (name, commit) in tags {
        let v = name
            .strip_prefix('v')
            .and_then(parse_version)
            .ok_or(format!("the tag {name} is not vX.Y.Z"))?;
        if v <= want && chosen.is_none_or(|(best, _, _)| v > best) {
            chosen = Some((v, name, commit));
        }
    }
    let Some((_, tag, commit)) = chosen else {
        return Err(format!(
            "no v* tag at or below {version}; fetch tags with git fetch --tags"
        ));
    };
    let line = example
        .lines()
        .find(|l| l.trim_start().starts_with("- uses: DKDVE/ontoform@"))
        .ok_or("the example has no `uses: DKDVE/ontoform@` line")?;
    let after = line.split_once('@').map_or("", |(_, a)| a);
    let sha = after.get(..40).unwrap_or("");
    if !(sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit())) {
        return Err(format!("no 40-hex SHA: {line}"));
    }
    if sha.bytes().all(|b| b == b'0') {
        return Err(format!("still the placeholder: {line}"));
    }
    if sha != commit {
        return Err(format!(
            "the example pins {sha}, not {commit}, the commit of {tag} (the newest tag at or below {version}): {line}"
        ));
    }
    let comment = &after[40..];
    if comment != format!(" # {tag}") {
        return Err(format!(
            "the pin's comment is `{comment}`, expected ` # {tag}`"
        ));
    }
    let input = example
        .lines()
        .find_map(|l| l.trim().strip_prefix("version:"))
        .map(str::trim)
        .ok_or("the example has no `version:` input")?;
    let tag_version = tag.trim_start_matches('v');
    if input != tag_version {
        return Err(format!(
            "the example's version input is {input}, expected {tag_version}"
        ));
    }
    Ok(())
}

/// Every local `v*` tag with its commit. Local only: tests use no network (spec 19, answer 5).
fn local_tags() -> Vec<(String, String)> {
    let git = |args: &[&str]| -> String {
        let output = Command::new("git")
            .args(args)
            .current_dir(ROOT)
            .output()
            .unwrap_or_else(|e| panic!("git {args:?}: {e}"));
        assert!(output.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&output.stdout).trim().to_string()
    };
    git(&["tag", "--list", "v*"])
        .lines()
        .map(|tag| {
            (
                tag.to_string(),
                git(&["rev-parse", &format!("{tag}^{{commit}}")]),
            )
        })
        .collect()
}

/// Open question 5, P9, and spec 19, 19.6: the example pins the commit of the newest release not
/// above `Cargo.toml`'s version. Between a version bump and its tag that is the previous release;
/// once the tag exists, the pin must move. A clone must fetch tags after the pin commit.
#[test]
fn example_pinned_to_release() {
    let manifest = read(&Path::new(ROOT).join("Cargo.toml"));
    let version = manifest
        .lines()
        .find_map(|l| l.strip_prefix("version = \""))
        .and_then(|v| v.strip_suffix('"'))
        .unwrap_or_else(|| panic!("no version in Cargo.toml"));
    let example = read(&Path::new(ROOT).join(EXAMPLE));
    if let Err(e) = check_example_pin(&example, version, &local_tags()) {
        panic!("{EXAMPLE}: {e}");
    }
}

/// Runs `bash scripts/release/<script> <args>` with `stdin` and, if given, `stub_dir` first on
/// `PATH`; returns the exit code and stdout and stderr together.
fn run_release_script(
    script: &str,
    args: &[&str],
    stdin: &str,
    stub_dir: Option<&Path>,
    env: &[(&str, &str)],
) -> (i32, String) {
    use std::io::Write;
    let mut command = Command::new("bash");
    command
        .arg(Path::new(ROOT).join("scripts/release").join(script))
        .args(args)
        .current_dir(ROOT)
        .envs(env.iter().copied())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    if let Some(dir) = stub_dir {
        let host = std::env::var_os("PATH").unwrap_or_default();
        let path = std::env::join_paths(
            std::iter::once(dir.to_path_buf()).chain(std::env::split_paths(&host)),
        )
        .unwrap_or_else(|e| panic!("PATH: {e}"));
        command.env("PATH", path);
    }
    let mut child = command
        .spawn()
        .unwrap_or_else(|e| panic!("running {script}: {e}"));
    if let Some(mut pipe) = child.stdin.take() {
        pipe.write_all(stdin.as_bytes())
            .unwrap_or_else(|e| panic!("stdin: {e}"));
    }
    let output = child
        .wait_with_output()
        .unwrap_or_else(|e| panic!("{script}: {e}"));
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    (output.status.code().unwrap_or(-1), text)
}

/// Spec 19, 19.7 and AC8a: the version must be strictly higher than the newest `v*` tag, by
/// numbers per component; no tag yet passes; any malformed tag or version fails.
#[test]
fn version_newer_cases() {
    let cases: [(&str, &str, bool); 15] = [
        ("v0.1.0\n", "0.1.1", true),
        ("v0.1.0\n", "0.2.0", true),
        ("v0.1.0\n", "1.0.0", true),
        ("v0.1.0\n", "0.1.0", false),
        ("v0.1.0\n", "0.0.9", false),
        // A string comparison would put 0.10.0 below 0.9.0.
        ("v0.9.0\n", "0.10.0", true),
        ("v0.1.0\nv0.10.0\nv0.9.0\n", "0.10.1", true),
        ("v0.1.0\nv0.10.0\nv0.9.0\n", "0.10.0", false),
        ("v0.1.0\nv0.10.0\nv0.9.0\n", "0.9.1", false),
        ("", "0.1.1", true),
        ("vnext\n", "0.1.1", false),
        ("v0.1.0\nv1.0\n", "1.0.1", false),
        ("v0.1.0\n", "0.1.1-rc.1", false),
        ("v0.1.0\n", "", false),
        ("v0.1.0\n", "0.1.1234567890", false),
    ];
    for (tags, version, passes) in cases {
        let (code, out) = run_release_script("version-newer.sh", &[version], tags, None, &[]);
        assert_eq!(
            code == 0,
            passes,
            "tags {tags:?}, version {version:?}: exit {code}\n{out}"
        );
        if tags.is_empty() && passes {
            assert!(out.contains("no v* tag yet"), "{out}");
        }
    }
}

/// The stub `curl` of `crates_io_check_cases`: logs its arguments, one per line, and answers as
/// `STUB_CODE` says; `network` fails as curl does with no answer.
const STUB_CRATES_CURL: &str = r#"#!/usr/bin/env bash
for a in "$@"; do printf '%s\n' "$a" >>"$STUB_LOG"; done
case $STUB_CODE in
  network) echo 'curl: (6) Could not resolve host: crates.io' >&2; exit 6 ;;
  *) printf '%s' "$STUB_CODE" ;;
esac
"#;

/// Spec 19, 19.7 and AC8a: the crates.io check passes only on HTTP 404 for this version, sent
/// with an identifying User-Agent; any other answer, or none, fails it. No network: a stub curl.
#[test]
fn crates_io_check_cases() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let stub = dir.path().join("curl");
    std::fs::write(&stub, STUB_CRATES_CURL).unwrap_or_else(|e| panic!("{e}"));
    let status = Command::new("chmod")
        .arg("+x")
        .arg(&stub)
        .status()
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(status.success());
    for (answer, passes, shown) in [
        ("404", true, ""),
        ("200", false, "HTTP 200"),
        ("500", false, "HTTP 500"),
        ("network", false, "HTTP 000"),
    ] {
        let log = dir.path().join(format!("log-{answer}"));
        let log_text = log.display().to_string();
        let (code, out) = run_release_script(
            "crates-io-version-free.sh",
            &["0.1.1"],
            "",
            Some(dir.path()),
            &[("STUB_CODE", answer), ("STUB_LOG", log_text.as_str())],
        );
        assert_eq!(code == 0, passes, "{answer}: exit {code}\n{out}");
        assert!(out.contains(shown), "{answer}: {out}");
        let args = std::fs::read_to_string(&log).unwrap_or_else(|e| panic!("{answer}: {e}"));
        let args: Vec<&str> = args.lines().collect();
        assert!(
            args.contains(&"https://crates.io/api/v1/crates/ontoform/0.1.1"),
            "{answer}: {args:?}"
        );
        assert!(
            args.contains(
                &"User-Agent: ontoform-release-preflight (https://github.com/DKDVE/ontoform)"
            ),
            "{answer}: {args:?}"
        );
    }
}

/// An example `uses:` block pinning `sha` with the comment `tag` and the `version:` input `v`.
fn example_text(sha: &str, tag: &str, v: &str) -> String {
    format!(
        "    steps:\n      - uses: DKDVE/ontoform@{sha} # {tag}\n        with:\n          version: {v}\n          ddl: schema.sql\n"
    )
}

/// Spec 19, 19.6 and AC16a: the rule's cases, with given tag lists (name, commit).
#[test]
fn example_pin_rule_cases() {
    let a = "a".repeat(40);
    let b = "b".repeat(40);
    let c = "c".repeat(40);
    let d = "d".repeat(40);
    let tags = |list: &[(&str, &str)]| -> Vec<(String, String)> {
        list.iter()
            .map(|(n, s)| (n.to_string(), s.to_string()))
            .collect()
    };
    let only_v010 = tags(&[("v0.1.0", &a)]);
    let both = tags(&[("v0.1.0", &a), ("v0.1.1", &b)]);
    let higher = tags(&[("v0.1.0", &a), ("v0.2.0", &d)]);
    let cases = [
        (
            "R: 0.1.1, newest tag v0.1.0, v0.1.0 pin",
            example_text(&a, "v0.1.0", "0.1.0"),
            "0.1.1",
            only_v010.clone(),
            true,
        ),
        (
            "v0.1.1 exists, pin not moved",
            example_text(&a, "v0.1.0", "0.1.0"),
            "0.1.1",
            both.clone(),
            false,
        ),
        (
            "the pin commit",
            example_text(&b, "v0.1.1", "0.1.1"),
            "0.1.1",
            both,
            true,
        ),
        (
            "SHA not the tag's commit",
            example_text(&c, "v0.1.0", "0.1.0"),
            "0.1.1",
            only_v010.clone(),
            false,
        ),
        (
            "comment names another tag",
            example_text(&a, "v0.1.1", "0.1.0"),
            "0.1.1",
            only_v010.clone(),
            false,
        ),
        (
            "version input differs",
            example_text(&a, "v0.1.0", "0.1.1"),
            "0.1.1",
            only_v010,
            false,
        ),
        (
            "no tag at or below the version",
            example_text(&d, "v0.2.0", "0.2.0"),
            "0.1.1",
            tags(&[("v0.2.0", &d)]),
            false,
        ),
        (
            "no tag at all",
            example_text(&a, "v0.1.0", "0.1.0"),
            "0.1.1",
            Vec::new(),
            false,
        ),
        (
            "a tag above the version is ignored",
            example_text(&a, "v0.1.0", "0.1.0"),
            "0.1.1",
            higher,
            true,
        ),
    ];
    for (what, example, version, list, passes) in cases {
        let result = check_example_pin(&example, version, &list);
        assert_eq!(result.is_ok(), passes, "{what}: {result:?}");
        if what.starts_with("no tag") {
            let message = result.err().unwrap_or_default();
            assert!(message.contains("git fetch --tags"), "{what}: {message}");
        }
    }
    let malformed = tags(&[("v0.1.0", &a), ("vnext", &b)]);
    assert!(
        check_example_pin(&example_text(&a, "v0.1.0", "0.1.0"), "0.1.1", &malformed).is_err(),
        "a malformed v* tag"
    );
}
