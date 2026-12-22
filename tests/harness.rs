//! Integration tests for the ACME harness (spec 00).

mod common;

use std::path::{Path, PathBuf};

use ontoform::bench::{verify_checksums, BenchError, ChecksumProblem};

/// The repository's `bench/` directory.
fn bench_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("bench")
}

/// The vendored `bench/acme/` directory.
fn acme_dir() -> PathBuf {
    bench_dir().join("acme")
}

/// AC3: every vendored file matches its checksum; a changed, missing or extra file is named.
#[test]
fn vendored_data_matches_checksums() {
    let acme = acme_dir();
    verify_checksums(&acme).expect("committed data matches SHA256SUMS");
    assert!(acme.join("LICENSE").is_file());
    assert!(acme.join("NOTICE").is_file());

    let cases: [(&str, ChecksumProblem); 3] = [
        ("DDL/ACME_small.ddl", ChecksumProblem::Changed),
        ("data/Claim.csv", ChecksumProblem::Missing),
        ("data/Extra.csv", ChecksumProblem::Extra),
    ];
    for (file, problem) in cases {
        let temp = common::copy_bench();
        let target = temp.path().join("acme").join(file);
        match problem {
            ChecksumProblem::Changed => std::fs::write(&target, "CREATE TABLE x (a int)\n").unwrap(),
            ChecksumProblem::Missing => std::fs::remove_file(&target).unwrap(),
            ChecksumProblem::Extra => std::fs::write(&target, "a\n1\n").unwrap(),
        }
        let error = verify_checksums(&temp.path().join("acme")).unwrap_err();
        match &error {
            BenchError::Checksum { path, problem: p } => {
                assert_eq!(path, file);
                assert_eq!(*p, problem);
            }
            other => panic!("expected a checksum error, got {other:?}"),
        }
        assert_eq!(error.exit_code(), 2);
        assert!(error.to_string().contains(file));
    }
}
