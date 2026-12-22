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
            ChecksumProblem::Changed => {
                std::fs::write(&target, "CREATE TABLE x (a int)\n").unwrap()
            }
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

/// The 16 CSV files with no DDL table (AC4).
const UNCOVERED: [&str; 16] = [
    "Agreement",
    "Agreement_Assessment",
    "Assesment_Party_Role",
    "Assessment",
    "Assessment_Result",
    "FireClaim",
    "Geographic_Location",
    "Insurable_Object",
    "Location_Address",
    "Occurrence",
    "Organization",
    "Party",
    "Party_Role",
    "Person",
    "Physical_Location",
    "Underwriting_Assessment",
];

/// AC4: the 13 statements parse and load; the 16 uncovered CSV files are listed, not loaded.
#[test]
fn ddl_parses_and_uncovered_csvs_are_reported() {
    let ddl = std::fs::read_to_string(acme_dir().join("DDL/ACME_small.ddl")).unwrap();
    assert_eq!(ontoform::schema::split_ddl(&ddl).unwrap().len(), 13);
    let schema = ontoform::schema::parse_ddl(&ddl).unwrap();
    assert_eq!(schema.tables.len(), 13);

    let db = ontoform::bench::Database::load(&acme_dir()).unwrap();
    assert_eq!(db.unloaded_csv_files(), UNCOVERED);
    assert_eq!(db.loaded_tables().len(), 13);
    // Build decision B1: exactly these columns load an empty field as ''.
    assert_eq!(
        db.empty_text_columns(),
        [
            "Agreement_Party_Role.Effective_Date",
            "Policy_Amount.Geographic_Location_Identifier",
            "Policy_Coverage_Detail.Coverage_Identifier",
            "Policy_Coverage_Detail.Coverage_Part_Code",
        ]
    );
    for (table, rows) in db.loaded_tables() {
        let csv =
            std::fs::read_to_string(acme_dir().join("data").join(format!("{table}.csv"))).unwrap();
        let data_rows = csv.lines().filter(|l| !l.trim().is_empty()).count() - 1;
        assert_eq!(*rows, data_rows, "row count of {table}");
    }
}

/// AC1: 44 questions, each in one quadrant, 13/11/10/10; one question has two gold queries.
#[test]
fn reads_44_questions_with_quadrants() {
    use ontoform::bench::{load_questions, Quadrant};
    let questions = load_questions(&acme_dir()).unwrap();
    assert_eq!(questions.len(), 44);
    let count = |q: Quadrant| questions.iter().filter(|x| x.quadrant == q).count();
    assert_eq!(count(Quadrant::Lqls), 13);
    assert_eq!(count(Quadrant::Hqls), 11);
    assert_eq!(count(Quadrant::Lqhs), 10);
    assert_eq!(count(Quadrant::Hqhs), 10);
    assert_eq!(questions.iter().filter(|q| q.gold.len() == 2).count(), 1);
    assert_eq!(questions.iter().map(|q| q.gold.len()).sum::<usize>(), 45);

    // Gold queries of one question with different quadrant prefixes fail.
    let temp = common::copy_bench();
    let path = temp
        .path()
        .join("acme")
        .join(ontoform::bench::QUESTIONS_PATH);
    let text = std::fs::read_to_string(&path).unwrap();
    let two = questions.iter().find(|q| q.gold.len() == 2).unwrap();
    let title = format!("\"{}\"", two.gold[1].title);
    let prefix = two.quadrant.as_str();
    let other = if prefix == "LQLS" { "HQHS" } else { "LQLS" };
    let changed = text.replacen(&title, &title.replacen(prefix, other, 1), 1);
    assert_ne!(changed, text);
    std::fs::write(&path, changed).unwrap();
    let error = load_questions(&temp.path().join("acme")).unwrap_err();
    assert!(
        error.to_string().contains("different quadrant prefixes"),
        "{error}"
    );
}
