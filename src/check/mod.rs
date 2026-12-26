//! `ontoform check` (spec 01): validating an ontology against the DDL.
//!
//! Deterministic and offline: diagnostics are a pure function of the ontology text and the
//! DDL. [`check_without_schema`] runs only the codes that need no DDL, for `serve` and `export`
//! (AC9).

mod code;
mod ddl;
mod error;
mod free;
mod render;
mod sql;

use std::path::Path;

pub use code::{Code, Severity};
pub use error::CheckError;
pub use render::{render_human, render_json};

use crate::ontology::{parse, Parsed, Pos};
use crate::schema::{parse_ddl, Schema};

/// One problem found by `check`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// What kind of problem it is.
    pub code: Code,
    /// Where it is.
    pub pos: Pos,
    /// A sentence naming the entries involved, never their positions.
    pub message: String,
}

impl Diagnostic {
    /// A diagnostic of `code` at `pos`.
    pub fn new(code: Code, pos: Pos, message: String) -> Self {
        Diagnostic { code, pos, message }
    }

    /// The code's severity.
    pub fn severity(&self) -> Severity {
        self.code.severity()
    }
}

/// Runs every check that needs no DDL (AC9), sorted by line, column, code name and message.
///
/// For a file of an unsupported format, the only diagnostic is `unsupported-format-version`.
pub fn check_without_schema(parsed: &Parsed) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    match parsed {
        Parsed::Unsupported { .. } => out.extend(free::unsupported(parsed)),
        Parsed::Supported(ontology) => free::check(ontology, &mut out),
    }
    sort(&mut out);
    out
}

/// Runs every check: the schema-free ones and those against `schema`, sorted by line, column,
/// code name and message (AC4).
///
/// A DDL finding never suppresses a schema-free one, so the schema-free part of the result
/// always equals [`check_without_schema`] (AC9). For a file of an unsupported format, the only
/// diagnostic is `unsupported-format-version`.
pub fn check(parsed: &Parsed, schema: &Schema) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    match parsed {
        Parsed::Unsupported { .. } => out.extend(free::unsupported(parsed)),
        Parsed::Supported(ontology) => {
            free::check(ontology, &mut out);
            ddl::check(ontology, schema, &mut out);
        }
    }
    sort(&mut out);
    out
}

/// Reads and parses the ontology file and the DDL file.
///
/// # Errors
///
/// [`CheckError::Input`] if either file cannot be read or does not parse.
pub fn load(ontology_file: &Path, ddl_file: &Path) -> Result<(Parsed, Schema), CheckError> {
    let (_, parsed) = load_ontology(ontology_file)?;
    let ddl =
        std::fs::read_to_string(ddl_file).map_err(|e| CheckError::unreadable(ddl_file, &e))?;
    let schema = parse_ddl(&ddl).map_err(|e| CheckError::ddl(ddl_file, &e))?;
    Ok((parsed, schema))
}

/// Reads and parses the ontology file alone, returning its text and the parsed file (`serve`,
/// spec 04, which takes no DDL).
///
/// # Errors
///
/// [`CheckError::Input`] if the file cannot be read or does not parse.
pub fn load_ontology(ontology_file: &Path) -> Result<(String, Parsed), CheckError> {
    let source = std::fs::read_to_string(ontology_file)
        .map_err(|e| CheckError::unreadable(ontology_file, &e))?;
    let parsed = parse(&source).map_err(|e| CheckError::ontology(ontology_file, e))?;
    Ok((source, parsed))
}

/// The exit code for `diagnostics`: 1 if any is an error, or any is a warning and
/// `deny_warnings` is set (01.8); else 0.
pub fn exit_code(diagnostics: &[Diagnostic], deny_warnings: bool) -> u8 {
    let fails = diagnostics.iter().any(|d| match d.severity() {
        Severity::Error => true,
        Severity::Warning => deny_warnings,
    });
    u8::from(fails)
}

/// Sorts diagnostics by line, column, code name, then message (AC4), and drops exact repeats.
fn sort(diagnostics: &mut Vec<Diagnostic>) {
    diagnostics.sort_by(|a, b| {
        (a.pos, a.code.name(), &a.message).cmp(&(b.pos, b.code.name(), &b.message))
    });
    diagnostics.dedup();
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use proptest::prelude::*;

    use super::*;

    fn schema() -> Schema {
        parse_ddl(include_str!("../../tests/fixtures/check/schema.ddl")).unwrap_or_default()
    }

    /// A generated concept: unique name `c<index>`, an optional table and key.
    #[derive(Debug, Clone)]
    struct GenConcept {
        table: Option<&'static str>,
        key: bool,
    }

    /// A generated relationship: a name from a small pool, so names repeat.
    #[derive(Debug, Clone)]
    struct GenRelationship {
        name: usize,
        from: usize,
        to: usize,
        cardinality: &'static str,
        join: bool,
    }

    fn concept() -> impl Strategy<Value = GenConcept> {
        (
            prop::option::of(prop::sample::select(vec![
                "Customer",
                "Orders",
                "Order_Line",
                "Missing",
            ])),
            any::<bool>(),
        )
            .prop_map(|(table, key)| GenConcept { table, key })
    }

    fn relationship() -> impl Strategy<Value = GenRelationship> {
        (
            0..3usize,
            0..5usize,
            0..5usize,
            prop::sample::select(vec!["many-to-one", "one-to-one", "sideways"]),
            any::<bool>(),
        )
            .prop_map(|(name, from, to, cardinality, join)| GenRelationship {
                name,
                from,
                to,
                cardinality,
                join,
            })
    }

    /// Renders a file; concept indexes past the end name no concept.
    fn render(
        concepts: &[(usize, GenConcept)],
        relationships: &[GenRelationship],
        names: &[String],
    ) -> String {
        let mut text = String::from("format = 1\nname = \"gen\"\n");
        for (index, c) in concepts {
            text.push_str(&format!("\n[[concepts]]\nname = \"c{index}\"\n"));
            if let Some(table) = c.table {
                text.push_str(&format!("table = \"{table}\"\n"));
            }
            if c.key {
                text.push_str("key = [\"Customer_Id\"]\n");
            }
        }
        for r in relationships {
            text.push_str(&format!(
                "\n[[relationships]]\nname = \"{}\"\nfrom = \"c{}\"\nto = \"c{}\"\ncardinality = \"{}\"\n",
                names[r.name], r.from, r.to, r.cardinality
            ));
            if r.join {
                text.push_str("join = [{ from = \"Customer_Id\", to = \"Customer_Id\" }]\n");
            }
        }
        text
    }

    fn pairs(text: &str) -> BTreeSet<(Code, String)> {
        let parsed = parse(text).unwrap_or_else(|e| panic!("{e}\n{text}"));
        check(&parsed, &schema())
            .into_iter()
            .map(|d| (d.code, d.message))
            .collect()
    }

    fn files() -> impl Strategy<Value = (Vec<(usize, GenConcept)>, Vec<GenRelationship>)> {
        (
            prop::collection::vec(concept(), 0..5),
            prop::collection::vec(relationship(), 0..6),
        )
            .prop_map(|(concepts, relationships)| {
                (concepts.into_iter().enumerate().collect(), relationships)
            })
    }

    fn pool() -> Vec<String> {
        vec!["r0".into(), "r1".into(), "r2".into()]
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(256))]

        #[test]
        fn any_text_never_panics(text in "\\PC*") {
            if let Ok(parsed) = parse(&text) {
                let _ = check(&parsed, &schema());
                let _ = check_without_schema(&parsed);
            }
        }

        #[test]
        fn fragment_files_never_panic(parts in prop::collection::vec(prop::sample::select(vec![
            "format = 1\n", "format = 2\n", "name = \"x\"\n", "name = \"\"\n",
            "\n[[concepts]]\nname = \"a\"\n", "table = \"Orders\"\n", "table = \"Nope\"\n",
            "key = []\n", "key = [\"Order_Id\", \"Q\"]\n",
            "\n[[concepts.attributes]]\nname = \"s\"\ncolumn = \"Status_Code\"\n",
            "values = { A = \"a\" }\n", "values = { \"\" = 1 }\n",
            "\n[[relationships]]\nname = \"r\"\nfrom = \"a\"\nto = \"a\"\ncardinality = \"one-to-one\"\n",
            "join = [{ from = \"Order_Id\", to = \"x\" }]\n",
            "\n[[metrics]]\nname = \"m\"\nconcept = \"a\"\naggregation = \"sum\"\nmeasure = \"Amount\"\n",
            "filter = \"Amount > (SELECT max(Quantity) FROM Order_Line l WHERE l.Order_Id = Orders.Order_Id)\"\n",
            "grain = [\"s\", \"t\"]\n",
            "\n[[rules]]\nname = \"q\"\nstatement = \"s\"\n", "predicate = \"y.z = 1 OR \\\"w\\\" IS NULL\"\n",
        ]), 0..12)) {
            let text: String = parts.concat();
            if let Ok(parsed) = parse(&text) {
                let lines = text.lines().count().max(1);
                for d in check(&parsed, &schema()) {
                    prop_assert!(d.pos.line >= 1 && d.pos.line <= lines, "{d:?}");
                }
                let _ = check_without_schema(&parsed);
            }
        }

        #[test]
        fn lines_are_inside_the_file((concepts, relationships) in files()) {
            let text = render(&concepts, &relationships, &pool());
            let lines = text.lines().count().max(1);
            let parsed = parse(&text).unwrap_or_else(|e| panic!("{e}"));
            for d in check(&parsed, &schema()) {
                prop_assert!(d.pos.line >= 1 && d.pos.line <= lines, "{d:?}");
            }
        }

        #[test]
        fn entry_order_does_not_change_findings((concepts, relationships) in files()) {
            let names = pool();
            let original = pairs(&render(&concepts, &relationships, &names));
            let mut reversed_concepts = concepts.clone();
            reversed_concepts.reverse();
            prop_assert_eq!(&pairs(&render(&reversed_concepts, &relationships, &names)), &original);
            let mut reversed_relationships = relationships.clone();
            reversed_relationships.reverse();
            prop_assert_eq!(&pairs(&render(&concepts, &reversed_relationships, &names)), &original);
        }

        #[test]
        fn relationship_duplicates_count_repeated_names((concepts, relationships) in files()) {
            let count = |names: &[String]| {
                let text = render(&concepts, &relationships, names);
                let parsed = parse(&text).unwrap_or_else(|e| panic!("{e}"));
                check(&parsed, &schema())
                    .into_iter()
                    .filter(|d| d.code == Code::DuplicateName && d.message.contains("this relationship"))
                    .count()
            };
            let distinct: BTreeSet<usize> = relationships.iter().map(|r| r.name).collect();
            prop_assert_eq!(count(&pool()), relationships.len() - distinct.len());
            // Every name unique, however many share `from` and `to`: no duplicate.
            let renamed: Vec<GenRelationship> = relationships
                .iter()
                .enumerate()
                .map(|(i, r)| GenRelationship { name: i, ..r.clone() })
                .collect();
            let names: Vec<String> = (0..renamed.len()).map(|i| format!("rel{i}")).collect();
            let text = render(&concepts, &renamed, &names);
            let parsed = parse(&text).unwrap_or_else(|e| panic!("{e}"));
            prop_assert!(check(&parsed, &schema())
                .iter()
                .all(|d| d.code != Code::DuplicateName));
        }
    }
}
