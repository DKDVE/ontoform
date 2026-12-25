//! The leak check of Decision 02.2: `extract` refuses, as a `--docs` file, any of the
//! benchmark files it must never see. It reads nothing under `bench/` at run time; the hashes
//! are those of `bench/acme/SHA256SUMS`, and a unit test keeps them equal.

use std::path::Path;

use super::error::ExtractError;
use crate::hash::sha256_hex;

/// SHA-256 of `bench/acme/ontology/insurance.ttl`, the reference ontology.
pub const REFERENCE_ONTOLOGY_SHA256: &str =
    "0ac05bf6a9a57e0df002c441ac8bf8f57fd1568befa742521485fc9064fec20d";
/// SHA-256 of `bench/acme/data/data.world_P&C_Insurance_Ontology_V1.r2rml`, the R2RML mapping.
pub const R2RML_MAPPING_SHA256: &str =
    "b071b78f80639a391162dbd0bbca107555fdb4d52fcffdd77747640e2195c1f5";
/// SHA-256 of `bench/acme/investigation/acme-benchmark.ttl`, the questions and gold queries.
pub const QUESTION_FILE_SHA256: &str =
    "a29a10dad7666723ccdd91831e7261cffd0847a567a1bf2dee612d7fa7844a34";

/// The refused files: hash and what the file is.
const REFUSED: [(&str, &str); 3] = [
    (REFERENCE_ONTOLOGY_SHA256, "reference ontology"),
    (R2RML_MAPPING_SHA256, "R2RML mapping"),
    (QUESTION_FILE_SHA256, "question file"),
];

/// Refuses `bytes`, read from `path`, if it is one of the refused benchmark files.
///
/// # Errors
///
/// [`ExtractError::Leak`] naming the file and what it is.
pub fn check_doc(path: &Path, bytes: &[u8]) -> Result<(), ExtractError> {
    let hash = sha256_hex(bytes);
    match REFUSED.iter().find(|(refused, _)| *refused == hash) {
        Some((_, of)) => Err(ExtractError::Leak {
            path: path.to_owned(),
            of,
        }),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_match_the_vendored_checksums() {
        let sums = include_str!("../../bench/acme/SHA256SUMS");
        let recorded = |path: &str| {
            sums.lines()
                .find_map(|line| {
                    let (hash, p) = line.split_once("  ")?;
                    (p == path).then_some(hash)
                })
                .unwrap_or_else(|| panic!("{path} is not in SHA256SUMS"))
        };
        assert_eq!(
            recorded("ontology/insurance.ttl"),
            REFERENCE_ONTOLOGY_SHA256
        );
        assert_eq!(
            recorded("data/data.world_P&C_Insurance_Ontology_V1.r2rml"),
            R2RML_MAPPING_SHA256
        );
        assert_eq!(
            recorded("investigation/acme-benchmark.ttl"),
            QUESTION_FILE_SHA256
        );
    }

    #[test]
    fn other_bytes_pass() {
        assert!(check_doc(Path::new("a.md"), b"# notes").is_ok());
    }
}
