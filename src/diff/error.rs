//! Errors of `diff`: every one exits with code 2 in the CLI (spec 06, AC4).

use thiserror::Error;

/// Reasons `diff` gives no result.
#[derive(Debug, Error)]
pub enum DiffError {
    /// One or more `renamed_from`, duplicate-rename or duplicate-name problems (plan decisions
    /// P4 to P6), sorted. Displayed joined by `; `; the CLI prints one per line.
    #[error("{}", .0.join("; "))]
    Invalid(Vec<String>),
    /// A file of a format other than 1 (P6), which counts as failing to parse (AC4).
    #[error("{file}: format {found} is not supported; this ontoform reads format 1")]
    Unsupported {
        /// The file as given on the command line.
        file: String,
        /// The `format` value as the file wrote it.
        found: String,
    },
    /// Writing the output failed. Exit code 2, not 1, which means "changes".
    #[error("writing the diff: {0}")]
    Output(#[from] std::io::Error),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_joins_its_messages() {
        let e = DiffError::Invalid(vec!["a".into(), "b".into()]);
        assert_eq!(e.to_string(), "a; b");
    }
}
