//! Integration tests of `ontoform extract` (spec 02). Every test runs without an API key and
//! without the network.

mod common_extract;

use common_extract::{acme_ddl, code_and_stderr, root, run_in};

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
#[test]
fn leak_check() {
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
}
