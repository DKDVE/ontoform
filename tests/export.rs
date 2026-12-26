//! Integration tests of `ontoform export` (spec 05). No test needs a feature, an API key or
//! the network.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The repository root.
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// A fixture of `tests/fixtures/export/`.
fn fixture(name: &str) -> PathBuf {
    root().join("tests/fixtures/export").join(name)
}

/// What one run of the binary did.
struct Run {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

/// Runs `ontoform export <args>` in `dir`.
fn export(dir: &Path, args: &[&str]) -> Run {
    let output = Command::new(env!("CARGO_BIN_EXE_ontoform"))
        .arg("export")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run ontoform");
    Run {
        code: output.status.code(),
        stdout: String::from_utf8(output.stdout).expect("UTF-8 stdout"),
        stderr: String::from_utf8(output.stderr).expect("UTF-8 stderr"),
    }
}

/// Copies `file` into `dir` under `name` and returns the name.
fn copy_in(dir: &Path, file: &Path, name: &str) -> String {
    std::fs::copy(file, dir.join(name)).expect("copy fixture");
    name.to_owned()
}

/// AC7: refused files print diagnostics on stderr, exit 1 or 2, and write nothing; warnings
/// stop the export only under --deny-warnings.
#[test]
fn refuses_invalid_ontology() {
    let cases: [(&str, i32, &str); 4] = [
        ("missing-key.toml", 1, "error[missing-key]"),
        (
            "bad-base-iri.toml",
            1,
            "error: base_iri `example.com/acme#` is not an absolute IRI",
        ),
        (
            "empty-key-column.toml",
            1,
            "error: concept `claim` has an empty key entry",
        ),
        ("empty-code.toml", 1, "error[invalid-values]"),
    ];
    for (name, code, expected) in cases {
        let temp = tempfile::tempdir().expect("temp dir");
        let file = copy_in(temp.path(), &fixture(name), name);
        let run = export(temp.path(), &[&file]);
        assert_eq!(run.code, Some(code), "{name}: {}", run.stderr);
        assert!(run.stderr.contains(expected), "{name}: {}", run.stderr);
        assert_eq!(run.stdout, "", "{name}");
        assert!(!temp.path().join("export").exists(), "{name} wrote output");
    }

    // A missing file and a file that is not TOML exit 2.
    let temp = tempfile::tempdir().expect("temp dir");
    std::fs::write(
        temp.path().join("ontology.ttl"),
        "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n<urn:x> a owl:Class .\n",
    )
    .expect("write");
    for args in [&["missing.toml"][..], &[][..], &["ontology.ttl"][..]] {
        let run = export(temp.path(), args);
        assert_eq!(run.code, Some(2), "{args:?}: {}", run.stderr);
        assert_eq!(run.stdout, "", "{args:?}");
        assert!(
            !temp.path().join("export").exists(),
            "{args:?} wrote output"
        );
    }

    // A warning alone does not stop the export, unless --deny-warnings.
    let temp = tempfile::tempdir().expect("temp dir");
    let file = copy_in(
        temp.path(),
        &fixture("abstract-only.toml"),
        "abstract-only.toml",
    );
    let run = export(
        temp.path(),
        &[&file, "--deny-warnings", "--out-dir", "denied"],
    );
    assert_eq!(run.code, Some(1), "{}", run.stderr);
    assert!(
        run.stderr.contains("warning[abstract-concept]"),
        "{}",
        run.stderr
    );
    assert_eq!(run.stdout, "");
    assert!(!temp.path().join("denied").exists());
    let run = export(temp.path(), &[&file]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert!(
        run.stderr.contains("warning[abstract-concept]"),
        "{}",
        run.stderr
    );
    assert_eq!(run.stdout, "");
    for written in ["ontology.ttl", "mapping.r2rml.ttl"] {
        assert!(
            temp.path().join("export").join(written).is_file(),
            "{written}"
        );
    }
}
