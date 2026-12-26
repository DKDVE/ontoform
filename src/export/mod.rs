//! `ontoform export` (spec 05): the ontology as RDF/OWL and its R2RML mapping, in Turtle.
//!
//! Output is a pure function of the parsed `ontology.toml` (05.6): no LLM, clock, randomness,
//! environment or hash-map iteration. Turtle is written directly; no RDF crate is a normal
//! dependency (AC8).

mod error;
mod iri;
mod owl;
mod r2rml;
mod turtle;

use std::path::{Path, PathBuf};

pub use error::ExportError;

use crate::ontology::{Attribute, Concept, Ontology};
use iri::Iris;

/// The ontology document's file name (05.11).
pub const ONTOLOGY_FILE: &str = "ontology.ttl";
/// The R2RML mapping's file name (05.11).
pub const MAPPING_FILE: &str = "mapping.r2rml.ttl";

/// Both documents, rendered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Documents {
    /// `ontology.ttl`.
    pub ontology: String,
    /// `mapping.r2rml.ttl`.
    pub mapping: String,
}

/// Renders both documents. `ontology` must have passed
/// [`check_without_schema`](crate::check::check_without_schema) with no error.
///
/// # Errors
///
/// [`ExportError::InvalidBaseIri`] for a `base_iri` P4 refuses, then [`ExportError::Empty`]
/// for the first empty name, table, column or key entry (P4a), in P9's order;
/// [`ExportError::Unchecked`] for an entry `check` would have refused.
pub fn render(ontology: &Ontology) -> Result<Documents, ExportError> {
    let base = iri::base_iri(ontology)?;
    refuse_empty(ontology)?;
    let iris = Iris::new(&base);
    Ok(Documents {
        ontology: owl::render(ontology, iris)?,
        mapping: r2rml::render(ontology, iris)?,
    })
}

/// Creates `out_dir` if needed and writes both files, each to a temporary file in `out_dir`
/// that is then renamed over the old one (P10).
///
/// # Errors
///
/// [`ExportError::Write`] naming the directory or file that failed. If the second file fails,
/// the first is already replaced.
pub fn write(documents: &Documents, out_dir: &Path) -> Result<(), ExportError> {
    std::fs::create_dir_all(out_dir).map_err(|source| ExportError::Write {
        path: out_dir.to_path_buf(),
        source,
    })?;
    write_one(out_dir, ONTOLOGY_FILE, &documents.ontology)?;
    write_one(out_dir, MAPPING_FILE, &documents.mapping)
}

/// Writes `text` to `.{name}.tmp` in `out_dir`, then renames it to `name`.
fn write_one(out_dir: &Path, name: &str, text: &str) -> Result<(), ExportError> {
    let temporary = out_dir.join(format!(".{name}.tmp"));
    let target = out_dir.join(name);
    if let Err(source) = std::fs::write(&temporary, text) {
        // Best effort: the write error is the one reported.
        let _ = std::fs::remove_file(&temporary);
        return Err(write_error(target, source));
    }
    std::fs::rename(&temporary, &target).map_err(|source| {
        let _ = std::fs::remove_file(&temporary);
        write_error(target, source)
    })
}

/// An [`ExportError::Write`] for `path`.
fn write_error(path: PathBuf, source: std::io::Error) -> ExportError {
    ExportError::Write { path, source }
}

/// P4a: refuses the first empty name, table, column or key entry, in P9's order.
fn refuse_empty(ontology: &Ontology) -> Result<(), ExportError> {
    let empty = |message: String| Err(ExportError::Empty(message));
    let mut concepts: Vec<&Concept> = ontology.concepts.iter().collect();
    concepts.sort_by(|a, b| a.name.value.cmp(&b.name.value));
    for concept in concepts {
        let name = &concept.name.value;
        if name.is_empty() {
            return empty("a concept has an empty name".to_owned());
        }
        if concept.table.as_ref().is_some_and(|t| t.value.is_empty()) {
            return empty(format!("concept `{name}` has an empty table"));
        }
        if concept
            .key
            .as_ref()
            .is_some_and(|k| k.value.iter().any(String::is_empty))
        {
            return empty(format!("concept `{name}` has an empty key entry"));
        }
        let mut attributes: Vec<&Attribute> = concept.attributes.iter().collect();
        attributes.sort_by(|a, b| a.name.value.cmp(&b.name.value));
        for attribute in attributes {
            if attribute.name.value.is_empty() {
                return empty(format!(
                    "concept `{name}` has an attribute with an empty name"
                ));
            }
            if attribute.column.value.is_empty() {
                return empty(format!(
                    "attribute `{}` of concept `{name}` has an empty column",
                    attribute.name.value
                ));
            }
        }
    }
    let others = [
        (
            "relationship",
            ontology
                .relationships
                .iter()
                .map(|r| &r.name.value)
                .collect::<Vec<_>>(),
        ),
        (
            "metric",
            ontology.metrics.iter().map(|m| &m.name.value).collect(),
        ),
        (
            "rule",
            ontology.rules.iter().map(|r| &r.name.value).collect(),
        ),
    ];
    for (kind, names) in others {
        if names.iter().any(|n| n.is_empty()) {
            return empty(format!("a {kind} has an empty name"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::ontology::{parse, Parsed};

    fn render_source(source: &str) -> Result<Documents, ExportError> {
        let Ok(Parsed::Supported(ontology)) = parse(source) else {
            panic!("{source}");
        };
        render(&ontology)
    }

    fn empty_message(source: &str) -> String {
        match render_source(source) {
            Err(ExportError::Empty(message)) => message,
            other => panic!("{other:?}"),
        }
    }

    const HEAD: &str = "format = 1\nname = \"o\"\n";

    #[test]
    fn refuses_empty_fields() {
        assert_eq!(
            empty_message(&format!("{HEAD}[[concepts]]\nname = \"\"\n")),
            "a concept has an empty name"
        );
        assert_eq!(
            empty_message(&format!(
                "{HEAD}[[concepts]]\nname = \"c\"\ntable = \"\"\nkey = [\"K\"]\n"
            )),
            "concept `c` has an empty table"
        );
        assert_eq!(
            empty_message(&format!(
                "{HEAD}[[concepts]]\nname = \"c\"\ntable = \"T\"\nkey = [\"K\", \"\"]\n"
            )),
            "concept `c` has an empty key entry"
        );
        assert_eq!(
            empty_message(&format!("{HEAD}[[concepts]]\nname = \"c\"\ntable = \"T\"\nkey = [\"K\"]\n[[concepts.attributes]]\nname = \"s\"\ncolumn = \"\"\n")),
            "attribute `s` of concept `c` has an empty column"
        );
        assert_eq!(
            empty_message(&format!("{HEAD}[[concepts]]\nname = \"c\"\ntable = \"T\"\nkey = [\"K\"]\n[[concepts.attributes]]\nname = \"\"\ncolumn = \"S\"\n")),
            "concept `c` has an attribute with an empty name"
        );
        assert_eq!(
            empty_message(&format!(
                "{HEAD}[[rules]]\nname = \"\"\nstatement = \"s\"\n"
            )),
            "a rule has an empty name"
        );
        // The first in P9's order: concept `a` before concept `b`.
        assert_eq!(
            empty_message(&format!("{HEAD}[[concepts]]\nname = \"b\"\ntable = \"\"\nkey = [\"K\"]\n[[concepts]]\nname = \"a\"\ntable = \"T\"\nkey = [\"\"]\n")),
            "concept `a` has an empty key entry"
        );
    }

    #[test]
    fn base_iri_is_refused_before_empty_fields() {
        let result = render_source(&format!(
            "{HEAD}base_iri = \"nope\"\n[[concepts]]\nname = \"\"\n"
        ));
        assert!(matches!(result, Err(ExportError::InvalidBaseIri(_))));
    }

    #[test]
    fn writes_both_files_and_replaces_old_ones() {
        let temp = tempfile::tempdir().unwrap();
        let out = temp.path().join("a").join("b");
        let documents = Documents {
            ontology: "o\n".into(),
            mapping: "m\n".into(),
        };
        write(&documents, &out).unwrap();
        std::fs::write(out.join(ONTOLOGY_FILE), "old").unwrap();
        write(&documents, &out).unwrap();
        assert_eq!(
            std::fs::read_to_string(out.join(ONTOLOGY_FILE)).unwrap(),
            "o\n"
        );
        assert_eq!(
            std::fs::read_to_string(out.join(MAPPING_FILE)).unwrap(),
            "m\n"
        );
        let mut names: Vec<_> = std::fs::read_dir(&out)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, [MAPPING_FILE, ONTOLOGY_FILE]);
    }

    #[test]
    fn write_error_names_the_path() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("file");
        std::fs::write(&file, "").unwrap();
        let documents = Documents {
            ontology: String::new(),
            mapping: String::new(),
        };
        let error = write(&documents, &file.join("sub")).unwrap_err();
        assert!(error.to_string().contains("sub"), "{error}");
    }

    /// A generated concept: a table or not, and attributes `a0…`, some with values.
    #[derive(Debug, Clone)]
    struct GenConcept {
        table: bool,
        attributes: Vec<bool>,
    }

    /// Entries of a generated file, each as TOML text, in a chosen order.
    #[derive(Debug, Clone)]
    struct GenFile {
        concepts: Vec<GenConcept>,
        relationships: Vec<(usize, usize)>,
        metrics: Vec<(usize, Vec<usize>)>,
        rules: usize,
    }

    /// A deterministic permutation of `0..n` from `seed`.
    fn permutation(n: usize, seed: u64) -> Vec<usize> {
        let mut order: Vec<usize> = (0..n).collect();
        let mut state = seed | 1;
        for i in (1..n).rev() {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let j = usize::try_from(state >> 33).unwrap_or(0) % (i + 1);
            order.swap(i, j);
        }
        order
    }

    /// Renders `file` with every list in the order `seed` picks.
    fn render_file(file: &GenFile, seed: u64) -> String {
        let mut text = String::from("format = 1\nname = \"gen\"\nbase_iri = \"urn:g#\"\n");
        for c in permutation(file.concepts.len(), seed) {
            let concept = &file.concepts[c];
            text.push_str(&format!("\n[[concepts]]\nname = \"c{c}\"\n"));
            if concept.table {
                text.push_str(&format!("table = \"T{c}\"\nkey = [\"K1\", \"K2\"]\n"));
                for a in permutation(concept.attributes.len(), seed ^ 7) {
                    text.push_str(&format!(
                        "\n[[concepts.attributes]]\nname = \"a{a}\"\ncolumn = \"C{a}\"\n"
                    ));
                    if concept.attributes[a] {
                        let codes = permutation(3, seed ^ 11)
                            .iter()
                            .map(|v| format!("V{v} = \"m{v}\""))
                            .collect::<Vec<_>>()
                            .join(", ");
                        text.push_str(&format!("values = {{ {codes} }}\n"));
                    }
                }
            }
        }
        for r in permutation(file.relationships.len(), seed ^ 3) {
            let (from, to) = file.relationships[r];
            text.push_str(&format!(
                "\n[[relationships]]\nname = \"r{r}\"\nfrom = \"c{from}\"\nto = \"c{to}\"\ncardinality = \"many-to-one\"\njoin = [{{ from = \"K1\", to = \"K1\" }}]\n"
            ));
        }
        for m in permutation(file.metrics.len(), seed ^ 5) {
            let (concept, grain) = &file.metrics[m];
            let order = permutation(grain.len(), seed ^ 13);
            let grain: Vec<String> = order
                .iter()
                .map(|&g| format!("\"a{}\"", grain[g]))
                .collect();
            text.push_str(&format!(
                "\n[[metrics]]\nname = \"m{m}\"\nconcept = \"c{concept}\"\naggregation = \"sum\"\nmeasure = \"K1\"\ngrain = [{}]\n",
                grain.join(", ")
            ));
        }
        for r in permutation(file.rules, seed ^ 9) {
            text.push_str(&format!(
                "\n[[rules]]\nname = \"q{r}\"\nstatement = \"s{r}\"\n"
            ));
        }
        text
    }

    /// Files that pass `check`: relationships and metrics only touch tabled concepts, and a
    /// metric's grain only names attributes of its concept.
    fn files() -> impl Strategy<Value = GenFile> {
        prop::collection::vec(
            (any::<bool>(), prop::collection::vec(any::<bool>(), 0..3))
                .prop_map(|(table, attributes)| GenConcept { table, attributes }),
            1..5,
        )
        .prop_flat_map(|concepts| {
            let tabled: Vec<usize> = (0..concepts.len()).filter(|&c| concepts[c].table).collect();
            let pick = if tabled.is_empty() {
                vec![]
            } else {
                tabled.clone()
            };
            let pairs = if pick.is_empty() {
                Just(Vec::new()).boxed()
            } else {
                prop::collection::vec(
                    (
                        prop::sample::select(pick.clone()),
                        prop::sample::select(pick.clone()),
                    ),
                    0..3,
                )
                .boxed()
            };
            let metrics = if pick.is_empty() {
                Just(Vec::new()).boxed()
            } else {
                let attribute_counts: Vec<usize> =
                    concepts.iter().map(|c| c.attributes.len()).collect();
                prop::collection::vec(
                    (prop::sample::select(pick), any::<u64>()).prop_map(move |(c, bits)| {
                        let n = attribute_counts[c];
                        let mut grain: Vec<usize> = (0..n).filter(|a| bits >> a & 1 == 1).collect();
                        if let Some(&first) = grain.first() {
                            grain.push(first); // a repeated grain entry
                        }
                        (c, grain)
                    }),
                    0..3,
                )
                .boxed()
            };
            (Just(concepts), pairs, metrics, 0..3usize).prop_map(
                |(concepts, relationships, metrics, rules)| GenFile {
                    concepts,
                    relationships,
                    metrics,
                    rules,
                },
            )
        })
    }

    /// Parses a Turtle document, panicking with the document on error.
    fn parses(document: &str) {
        let result: Result<Vec<_>, _> = oxttl::TurtleParser::new()
            .for_slice(document.as_bytes())
            .collect();
        if let Err(error) = result {
            panic!("{error}\n{document}");
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(128))]

        #[test]
        fn any_order_renders_the_same_bytes(file in files(), seed in any::<u64>()) {
            let first = render_file(&file, 0);
            let other = render_file(&file, seed);
            let documents = |text: &str| {
                let Ok(Parsed::Supported(ontology)) = parse(text) else {
                    panic!("{text}");
                };
                let diagnostics = crate::check::check_without_schema(&Parsed::Supported(ontology.clone()));
                assert_eq!(crate::check::exit_code(&diagnostics, false), 0, "{diagnostics:?}\n{text}");
                render(&ontology).unwrap_or_else(|e| panic!("{e}\n{text}"))
            };
            let a = documents(&first);
            prop_assert_eq!(&a, &documents(&other));
            parses(&a.ontology);
            parses(&a.mapping);
        }
    }
}
