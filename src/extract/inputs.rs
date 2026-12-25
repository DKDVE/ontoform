//! Reading the DDL and the docs, and rendering them as node inputs (02.10, AC13).

use std::path::{Path, PathBuf};

use super::error::ExtractError;
use super::leak;
use crate::schema::{parse_ddl, Schema};

/// Reads and parses the DDL file.
///
/// # Errors
///
/// [`ExtractError::Input`] if it cannot be read or does not parse.
pub fn read_ddl(path: &Path) -> Result<(String, Schema), ExtractError> {
    let text =
        std::fs::read_to_string(path).map_err(|e| ExtractError::input(path, e.to_string()))?;
    let schema = parse_ddl(&text).map_err(|e| ExtractError::input(path, e.to_string()))?;
    Ok((text, schema))
}

/// The docs paths in bytewise order of the paths as given (02.10).
pub fn sorted_docs(docs: &[PathBuf]) -> Vec<PathBuf> {
    let mut sorted = docs.to_vec();
    sorted.sort_by(|a, b| {
        a.as_os_str()
            .as_encoded_bytes()
            .cmp(b.as_os_str().as_encoded_bytes())
    });
    sorted
}

/// Reads every `--docs` file, in bytewise order of the paths (02.10), refusing the benchmark
/// files of 02.2 before anything else is done with them.
///
/// # Errors
///
/// [`ExtractError::Leak`] for a refused file; [`ExtractError::Input`] for a file that cannot
/// be read or is not UTF-8.
pub fn read_docs(docs: &[PathBuf]) -> Result<Vec<String>, ExtractError> {
    let mut texts = Vec::with_capacity(docs.len());
    for path in sorted_docs(docs) {
        let bytes = std::fs::read(&path).map_err(|e| ExtractError::input(&path, e.to_string()))?;
        leak::check_doc(&path, &bytes)?;
        let text = String::from_utf8(bytes)
            .map_err(|_| ExtractError::input(&path, "the file is not UTF-8 text"))?;
        texts.push(text);
    }
    Ok(texts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn docs_sort_by_path_bytes() {
        let sorted = sorted_docs(&[
            PathBuf::from("b.md"),
            PathBuf::from("B.md"),
            PathBuf::from("a/z.md"),
        ]);
        assert_eq!(
            sorted,
            vec![
                PathBuf::from("B.md"),
                PathBuf::from("a/z.md"),
                PathBuf::from("b.md")
            ]
        );
    }
}
