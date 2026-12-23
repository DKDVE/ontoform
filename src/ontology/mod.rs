//! The ontology file, `ontology.toml` (spec 01): its model and its reader.
//!
//! [`parse`] reads the file in two passes. Pass 1 reads only `format`; a file that declares a
//! format other than the integer `1` comes back as [`Parsed::Unsupported`] without being read
//! further, so a newer file is never misread (AC8). Pass 2 reads the whole file, refusing
//! unknown keys. Values that `check` validates (cardinality, aggregation, `values`) are kept as
//! written, so a bad one becomes a diagnostic rather than a parse error.

mod error;
mod model;
mod pos;
mod raw;

pub use error::OntologyError;
pub use model::{
    Aggregation, Attribute, Cardinality, Concept, JoinPair, Located, Metric, Ontology, Parsed,
    Relationship, Rule, Values,
};
pub use pos::Pos;

use pos::LineIndex;
use raw::{FormatProbe, RawFile};

/// The only format version this binary reads.
pub const FORMAT_VERSION: i64 = 1;

/// Reads the text of an `ontology.toml`.
///
/// # Errors
///
/// [`OntologyError::Toml`] if the text is not valid TOML, or (for a format-1 file) has an
/// unknown key, a value of the wrong type, or lacks a required field.
pub fn parse(source: &str) -> Result<Parsed, OntologyError> {
    let probe: FormatProbe = toml::from_str(source).map_err(|e| toml_error(source, &e))?;
    if let Some(format) = probe.format {
        let index = LineIndex::new(source);
        let pos = index.span_start(&format.span());
        let value = format.into_inner();
        if value.as_integer() != Some(FORMAT_VERSION) {
            return Ok(Parsed::Unsupported {
                found: value.to_string(),
                pos,
            });
        }
    }
    let raw: RawFile = toml::from_str(source).map_err(|e| toml_error(source, &e))?;
    Ok(Parsed::Supported(raw::into_model(source, raw)))
}

/// Converts a `toml` error into [`OntologyError::Toml`], with its position.
fn toml_error(source: &str, error: &toml::de::Error) -> OntologyError {
    let pos = error
        .span()
        .map(|span| LineIndex::new(source).span_start(&span))
        .unwrap_or(Pos::START);
    OntologyError::Toml {
        line: pos.line,
        column: pos.column,
        message: error.message().to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINIMAL: &str = "format = 1\nname = \"acme\"\n";

    fn supported(source: &str) -> Ontology {
        match parse(source).unwrap() {
            Parsed::Supported(ontology) => ontology,
            other => panic!("expected format 1, got {other:?}"),
        }
    }

    #[test]
    fn reads_a_minimal_file() {
        let ontology = supported(MINIMAL);
        assert_eq!(
            ontology.format,
            Some(Pos {
                line: 1,
                column: 10
            })
        );
        let name = ontology.name.unwrap();
        assert_eq!(name.value, "acme");
        assert_eq!(name.pos, Pos { line: 2, column: 8 });
    }

    #[test]
    fn other_formats_are_unsupported_without_reading_further() {
        for (format, found) in [("2", "2"), ("\"1\"", "\"1\""), ("1.0", "1.0")] {
            let source = format!("format = {format}\nname = \"x\"\nnot_in_format_1 = true\n");
            assert_eq!(
                parse(&source).unwrap(),
                Parsed::Unsupported {
                    found: found.to_owned(),
                    pos: Pos {
                        line: 1,
                        column: 10
                    },
                },
                "format = {format}"
            );
        }
    }

    #[test]
    fn missing_format_goes_on_to_pass_two() {
        let ontology = supported("name = \"acme\"\n");
        assert_eq!(ontology.format, None);
    }

    #[test]
    fn entries_point_at_their_headers_and_fields_at_their_values() {
        let source = "format = 1\nname = \"acme\"\n\n[[concepts]]\nname = \"claim\"\ntable = \"Claim\"\nkey = [\"Claim_Identifier\"]\n\n[[concepts.attributes]]\nname = \"status\"\ncolumn = \"Claim_Status_Code\"\nvalues = { O = \"Open\" }\n";
        let ontology = supported(source);
        let concept = &ontology.concepts[0];
        assert_eq!(concept.pos, Pos { line: 4, column: 1 });
        assert_eq!(concept.name.pos, Pos { line: 5, column: 8 });
        assert_eq!(
            concept.key.as_ref().unwrap().pos,
            Pos { line: 7, column: 7 }
        );
        let attribute = &concept.attributes[0];
        assert_eq!(attribute.pos, Pos { line: 9, column: 1 });
        assert_eq!(
            attribute.column.pos,
            Pos {
                line: 11,
                column: 10
            }
        );
        assert!(matches!(
            attribute.values.as_ref().unwrap().value,
            Values::Map(_)
        ));
    }

    #[test]
    fn unknown_key_is_an_error_at_the_key() {
        let source = "format = 1\nname = \"acme\"\n[[concepts]]\nname = \"c\"\ntabel = \"T\"\n";
        let OntologyError::Toml {
            line,
            column,
            message,
        } = parse(source).unwrap_err();
        assert_eq!((line, column), (5, 1));
        assert!(message.contains("tabel"), "{message}");
    }

    #[test]
    fn missing_field_points_at_the_entry() {
        let source = "format = 1\nname = \"acme\"\n\n[[relationships]]\nfrom = \"a\"\nto = \"b\"\ncardinality = \"one-to-one\"\n";
        let OntologyError::Toml {
            line,
            column,
            message,
        } = parse(source).unwrap_err();
        assert_eq!((line, column), (4, 1));
        assert!(message.contains("name"), "{message}");
    }

    #[test]
    fn invalid_toml_is_an_error() {
        assert!(parse("format = \n").is_err());
    }
}
