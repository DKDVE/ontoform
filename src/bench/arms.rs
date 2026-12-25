//! Each arm's input (spec 03, plan decision D1): the text that goes into the `context` section
//! of every prompt, its SHA-256, and what the report says about where it came from.
//!
//! - `schema`: the vendored DDL, verbatim.
//! - `generated`: the committed draft `bench/generated/acme-ontology.toml` without its header.
//!   The header's `# sample-values:` line is read first (03.11), and the draft must pass
//!   `check` against the vendored DDL (AC6).
//! - `reference`: `insurance.ttl` and the R2RML mapping, whole, under two fixed labels (03.1,
//!   AC7).

use std::path::Path;

use super::db::DDL_PATH;
use super::error::BenchError;
use super::prompt::Arm;
use crate::hash::sha256_hex;

/// The draft of the `generated` arm, relative to the bench directory.
pub const DRAFT_PATH: &str = "generated/acme-ontology.toml";
/// The reference ontology, relative to `bench/acme/`.
pub const REFERENCE_ONTOLOGY_PATH: &str = "ontology/insurance.ttl";
/// The R2RML mapping, relative to `bench/acme/`.
pub const REFERENCE_MAPPING_PATH: &str = "data/data.world_P&C_Insurance_Ontology_V1.r2rml";
/// The label before the reference ontology in the `reference` arm's context. It names no path,
/// so the prompt does not depend on where `bench/` is.
pub const REFERENCE_ONTOLOGY_LABEL: &str = "### Reference ontology (Turtle)\n\n";
/// The label between the ontology and the mapping in the `reference` arm's context.
pub const REFERENCE_MAPPING_LABEL: &str = "\n\n### R2RML mapping\n\n";

/// The start of the draft's header line that states sampling (item 02, Decision 02.18).
const SAMPLE_VALUES_PREFIX: &str = "# sample-values: ";

/// Whether the draft was built with `--sample-values`, as its header states (03.11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DraftSampling {
    /// `# sample-values: no`.
    No,
    /// `# sample-values: yes; threshold <N>; columns ...`.
    Yes {
        /// The sampling threshold.
        threshold: usize,
        /// The sampled columns, `<table>.<column>`, exactly as the header writes them; empty
        /// for `columns (none)`.
        columns: Vec<String>,
    },
}

/// A file an arm's input is read from, as the report names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputFile {
    /// The path, e.g. `bench/acme/ontology/insurance.ttl`.
    pub path: String,
    /// The SHA-256 of the file's bytes.
    pub sha256: String,
}

/// Where an arm's input came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArmDetail {
    /// The vendored DDL.
    Schema,
    /// The committed draft.
    Generated {
        /// The draft's path, `bench/generated/acme-ontology.toml`.
        path: String,
        /// What its header says about sampling.
        sampling: DraftSampling,
    },
    /// The reference ontology and its mapping.
    Reference {
        /// The two files, in the order they appear in the context.
        files: Vec<InputFile>,
    },
}

/// An arm's input: the `context` text of every prompt and where it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArmInput {
    /// The arm.
    pub arm: Arm,
    /// The value of the `context` input.
    pub context: String,
    /// The SHA-256 the arm is pinned to (D3): of the whole draft file for `generated`, header
    /// included; of the context for `schema` and `reference`.
    pub sha256: String,
    /// Where the input came from.
    pub detail: ArmDetail,
}

/// What the report keeps of an [`ArmInput`]: everything but the context text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArmInputSummary {
    /// The arm.
    pub arm: Arm,
    /// See [`ArmInput::sha256`].
    pub sha256: String,
    /// Where the input came from.
    pub detail: ArmDetail,
}

impl ArmInput {
    /// The input without its context text.
    pub fn into_summary(self) -> ArmInputSummary {
        ArmInputSummary {
            arm: self.arm,
            sha256: self.sha256,
            detail: self.detail,
        }
    }
}

/// The draft's path as the report and the errors name it.
fn draft_display() -> String {
    format!("bench/{DRAFT_PATH}")
}

/// Builds `arm`'s input from `bench_dir`. `ddl` is the vendored DDL's text, the `schema` arm's
/// context. The `schema` arm never opens `bench/generated/` (AC14).
///
/// # Errors
///
/// For `generated`: [`BenchError::DraftMissing`], [`BenchError::DraftWithoutSampling`],
/// [`BenchError::DraftHeader`] or [`BenchError::DraftFailsCheck`], in that order. For
/// `reference`: [`BenchError::Io`] or, for a file that is not UTF-8, [`BenchError::Format`].
pub fn arm_input(arm: Arm, bench_dir: &Path, ddl: &str) -> Result<ArmInput, BenchError> {
    match arm {
        Arm::Schema => Ok(ArmInput {
            arm,
            context: ddl.to_owned(),
            sha256: sha256_hex(ddl.as_bytes()),
            detail: ArmDetail::Schema,
        }),
        Arm::Generated => generated_input(bench_dir),
        Arm::Reference => reference_input(bench_dir),
    }
}

fn generated_input(bench_dir: &Path) -> Result<ArmInput, BenchError> {
    let path = bench_dir.join(DRAFT_PATH);
    let display = draft_display();
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(BenchError::DraftMissing { path: display })
        }
        Err(e) => return Err(BenchError::io(&path, e)),
    };
    let text = String::from_utf8(bytes).map_err(|_| BenchError::DraftFailsCheck {
        path: display.clone(),
        message: "the file is not UTF-8".into(),
    })?;
    let sampling = read_draft_sampling(&text)?;

    // `check` runs on the same text that is hashed and sent, read once.
    let fails = |e: crate::check::CheckError| BenchError::DraftFailsCheck {
        path: display.clone(),
        message: e.to_string(),
    };
    let parsed = crate::ontology::parse(&text)
        .map_err(|e| fails(crate::check::CheckError::ontology(&path, e)))?;
    let ddl_path = bench_dir.join("acme").join(DDL_PATH);
    let ddl = std::fs::read_to_string(&ddl_path).map_err(|e| BenchError::io(&ddl_path, e))?;
    let schema = crate::schema::parse_ddl(&ddl)
        .map_err(|e| fails(crate::check::CheckError::ddl(&ddl_path, &e)))?;
    let diagnostics = crate::check::check(&parsed, &schema);
    if crate::check::exit_code(&diagnostics, false) != 0 {
        let first: Vec<String> = diagnostics
            .iter()
            .take(3)
            .map(|d| format!("{}: {}", d.code.name(), d.message))
            .collect();
        return Err(BenchError::DraftFailsCheck {
            path: display,
            message: first.join("; "),
        });
    }

    Ok(ArmInput {
        arm: Arm::Generated,
        context: strip_draft_header(&text).to_owned(),
        sha256: sha256_hex(text.as_bytes()),
        detail: ArmDetail::Generated {
            path: display,
            sampling,
        },
    })
}

fn reference_input(bench_dir: &Path) -> Result<ArmInput, BenchError> {
    let acme = bench_dir.join("acme");
    let mut texts = Vec::new();
    let mut files = Vec::new();
    for relative in [REFERENCE_ONTOLOGY_PATH, REFERENCE_MAPPING_PATH] {
        let path = acme.join(relative);
        let bytes = std::fs::read(&path).map_err(|e| BenchError::io(&path, e))?;
        files.push(InputFile {
            path: format!("bench/acme/{relative}"),
            sha256: sha256_hex(&bytes),
        });
        texts.push(String::from_utf8(bytes).map_err(|_| BenchError::format(&path, "not UTF-8"))?);
    }
    let mut context = String::from(REFERENCE_ONTOLOGY_LABEL);
    context.push_str(&texts[0]);
    context.push_str(REFERENCE_MAPPING_LABEL);
    context.push_str(&texts[1]);
    Ok(ArmInput {
        arm: Arm::Reference,
        sha256: sha256_hex(context.as_bytes()),
        context,
        detail: ArmDetail::Reference { files },
    })
}

/// The byte length of the draft's header: the leading run of lines that start with `#`.
fn header_len(draft: &str) -> usize {
    let mut end = 0;
    for line in draft.split_inclusive('\n') {
        if !line.starts_with('#') {
            break;
        }
        end += line.len();
    }
    end
}

/// The draft without its header (D1): removes the leading run of lines that start with `#`,
/// then at most one following empty line (`\n` or `\r\n`), and returns the rest byte for byte.
/// A `#` comment later in the file, such as `# TODO: choose a key`, is kept.
pub fn strip_draft_header(draft: &str) -> &str {
    let rest = &draft[header_len(draft)..];
    rest.strip_prefix("\r\n")
        .or_else(|| rest.strip_prefix('\n'))
        .unwrap_or(rest)
}

/// Reads the draft header's `# sample-values:` line (03.11, AC14). Only the leading `#` lines
/// are looked at.
///
/// # Errors
///
/// [`BenchError::DraftWithoutSampling`] if no header line starts with `# sample-values: `,
/// [`BenchError::DraftHeader`] if its text is not one of the forms item 02 writes.
pub fn read_draft_sampling(draft: &str) -> Result<DraftSampling, BenchError> {
    let header = &draft[..header_len(draft)];
    let line = header
        .lines()
        .find(|l| l.starts_with(SAMPLE_VALUES_PREFIX))
        .ok_or_else(|| BenchError::DraftWithoutSampling {
            path: draft_display(),
        })?;
    let unreadable = || BenchError::DraftHeader {
        path: draft_display(),
        line: line.to_owned(),
    };
    let value = &line[SAMPLE_VALUES_PREFIX.len()..];
    if value == "no" {
        return Ok(DraftSampling::No);
    }
    let rest = value
        .strip_prefix("yes; threshold ")
        .ok_or_else(unreadable)?;
    let (threshold, columns) = rest.split_once("; columns ").ok_or_else(unreadable)?;
    if threshold.is_empty() || !threshold.bytes().all(|b| b.is_ascii_digit()) {
        return Err(unreadable());
    }
    let threshold: usize = threshold.parse().map_err(|_| unreadable())?;
    let columns = if columns == "(none)" {
        Vec::new()
    } else {
        let list: Vec<String> = columns.split(", ").map(str::to_owned).collect();
        if list.iter().any(|c| c.is_empty()) {
            return Err(unreadable());
        }
        list
    };
    Ok(DraftSampling::Yes { threshold, columns })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str =
        "# Draft ontology generated by `ontoform extract`. Review it before merging.\n\
# ontoform-version: 0.0.0\n\
# model: openai:m-1\n\
# cache-sha256: abc\n";

    fn draft(sample_line: &str) -> String {
        format!("{HEADER}{sample_line}\n\nformat = 1\n")
    }

    #[test]
    fn reads_each_sampling_form() {
        assert_eq!(
            read_draft_sampling(&draft("# sample-values: no")).unwrap(),
            DraftSampling::No
        );
        assert_eq!(
            read_draft_sampling(&draft(
                "# sample-values: yes; threshold 50; columns A.B, C.D"
            ))
            .unwrap(),
            DraftSampling::Yes {
                threshold: 50,
                columns: vec!["A.B".into(), "C.D".into()],
            }
        );
        assert_eq!(
            read_draft_sampling(&draft("# sample-values: yes; threshold 7; columns (none)"))
                .unwrap(),
            DraftSampling::Yes {
                threshold: 7,
                columns: Vec::new(),
            }
        );
        // CRLF line endings.
        let crlf = draft("# sample-values: no").replace('\n', "\r\n");
        assert_eq!(read_draft_sampling(&crlf).unwrap(), DraftSampling::No);
    }

    #[test]
    fn malformed_or_missing_line_is_refused() {
        for bad in [
            "# sample-values: maybe",
            "# sample-values: yes; threshold x; columns A.B",
            "# sample-values: yes; threshold 5",
            "# sample-values: yes; threshold 5; columns A.B, ",
        ] {
            assert!(
                matches!(
                    read_draft_sampling(&draft(bad)),
                    Err(BenchError::DraftHeader { .. })
                ),
                "{bad}"
            );
        }
        // The line after the first non-comment line is not part of the header.
        let late = format!("{HEADER}\n# sample-values: no\nformat = 1\n");
        assert!(matches!(
            read_draft_sampling(&late),
            Err(BenchError::DraftWithoutSampling { .. })
        ));
        assert!(matches!(
            read_draft_sampling(&format!("{HEADER}\nformat = 1\n")),
            Err(BenchError::DraftWithoutSampling { .. })
        ));
    }

    #[test]
    fn strips_header_and_one_empty_line() {
        let text = draft("# sample-values: no");
        assert_eq!(strip_draft_header(&text), "format = 1\n");
        // A body comment is kept.
        let body = format!("{HEADER}\nformat = 1\n# TODO: choose a key\n[x]\n");
        assert_eq!(
            strip_draft_header(&body),
            "format = 1\n# TODO: choose a key\n[x]\n"
        );
        // No empty line after the header: only the `#` lines go.
        let tight = format!("{HEADER}format = 1\n");
        assert_eq!(strip_draft_header(&tight), "format = 1\n");
        // Only one empty line goes.
        let two = format!("{HEADER}\n\nformat = 1\n");
        assert_eq!(strip_draft_header(&two), "\nformat = 1\n");
        // CRLF: the `\r\n` line after the header is the empty line; body endings are kept.
        let crlf = format!("{HEADER}\nformat = 1\nname = \"x\"\n").replace('\n', "\r\n");
        assert_eq!(strip_draft_header(&crlf), "format = 1\r\nname = \"x\"\r\n");
        // No header at all.
        assert_eq!(strip_draft_header("format = 1\n"), "format = 1\n");
    }

    #[cfg(feature = "extract")]
    #[test]
    fn reads_every_form_extract_writes() {
        use crate::extract::{header, SampledColumn, Sampling};
        let column = |table: &str, column: &str| SampledColumn {
            table: table.into(),
            column: column.into(),
            values: Vec::new(),
        };
        let cases = [
            (None, DraftSampling::No),
            (
                Some(Sampling {
                    threshold: 50,
                    columns: vec![
                        column("Policy_Amount", "Amount_Type_Code"),
                        column("A", "B"),
                    ],
                    opened: Vec::new(),
                    missing_tables: Vec::new(),
                }),
                DraftSampling::Yes {
                    threshold: 50,
                    columns: vec!["Policy_Amount.Amount_Type_Code".into(), "A.B".into()],
                },
            ),
            (
                Some(Sampling {
                    threshold: 3,
                    columns: Vec::new(),
                    opened: Vec::new(),
                    missing_tables: Vec::new(),
                }),
                DraftSampling::Yes {
                    threshold: 3,
                    columns: Vec::new(),
                },
            ),
        ];
        for (sampling, expected) in cases {
            let text = format!(
                "{}\nformat = 1\n",
                header("openai:m-1", "abc", sampling.as_ref())
            );
            assert_eq!(read_draft_sampling(&text).unwrap(), expected);
            assert_eq!(strip_draft_header(&text), "format = 1\n");
        }
    }
}
