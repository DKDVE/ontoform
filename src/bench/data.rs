//! The vendored benchmark files and their checksums (spec 00, Decision 00.1, AC3).

use std::path::{Path, PathBuf};

use super::error::{BenchError, ChecksumProblem};
use crate::hash::sha256_hex;

/// Name of the checksum file inside `bench/acme/`, in `sha256sum` format.
pub const CHECKSUM_FILE: &str = "SHA256SUMS";

/// Checks every file under `acme_dir` against `acme_dir/SHA256SUMS`.
///
/// Files are compared in path order; the first changed, missing or extra file is reported.
///
/// # Errors
///
/// [`BenchError::Checksum`] naming the file, [`BenchError::Io`] if a file cannot be read and
/// [`BenchError::Format`] if `SHA256SUMS` is malformed.
pub fn verify_checksums(acme_dir: &Path) -> Result<(), BenchError> {
    let sums_path = acme_dir.join(CHECKSUM_FILE);
    let sums = std::fs::read_to_string(&sums_path).map_err(|e| BenchError::io(&sums_path, e))?;
    let mut recorded = Vec::new();
    for (index, line) in sums.lines().enumerate() {
        let (hash, path) = line.split_once("  ").ok_or_else(|| {
            BenchError::format(
                &sums_path,
                format!("line {}: expected `<hash>  <path>`", index + 1),
            )
        })?;
        recorded.push((path.to_owned(), hash.to_owned()));
    }
    recorded.sort();

    let mut present = Vec::new();
    list_files(acme_dir, acme_dir, &mut present)?;
    present.retain(|path| path != CHECKSUM_FILE);
    present.sort();

    for path in &present {
        if recorded.binary_search_by(|(p, _)| p.cmp(path)).is_err() {
            return Err(BenchError::Checksum {
                path: path.clone(),
                problem: ChecksumProblem::Extra,
            });
        }
    }
    for (path, hash) in &recorded {
        let file = acme_dir.join(path);
        let bytes = match std::fs::read(&file) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(BenchError::Checksum {
                    path: path.clone(),
                    problem: ChecksumProblem::Missing,
                })
            }
            Err(e) => return Err(BenchError::io(file, e)),
        };
        if sha256_hex(&bytes) != *hash {
            return Err(BenchError::Checksum {
                path: path.clone(),
                problem: ChecksumProblem::Changed,
            });
        }
    }
    Ok(())
}

/// Appends the path of every file under `dir`, relative to `root` with `/` separators.
fn list_files(root: &Path, dir: &Path, out: &mut Vec<String>) -> Result<(), BenchError> {
    let entries = std::fs::read_dir(dir).map_err(|e| BenchError::io(dir, e))?;
    for entry in entries {
        let entry = entry.map_err(|e| BenchError::io(dir, e))?;
        let path: PathBuf = entry.path();
        let kind = entry.file_type().map_err(|e| BenchError::io(&path, e))?;
        if kind.is_dir() {
            list_files(root, &path, out)?;
        } else {
            let relative = path.strip_prefix(root).unwrap_or(&path);
            let parts: Vec<String> = relative
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect();
            out.push(parts.join("/"));
        }
    }
    Ok(())
}
