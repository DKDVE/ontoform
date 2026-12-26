//! `mapping.r2rml.ttl` (spec 05: 05.3, 05.7; plan P8, P9).

use crate::ontology::{Attribute, Concept, Ontology};

use super::iri::Iris;
use super::turtle::{iri, string, HEADER};
use super::ExportError;

/// The prefix of `mapping.r2rml.ttl` (P9).
const PREFIXES: &str = "@prefix rr: <http://www.w3.org/ns/r2rml#> .\n";

/// Renders `mapping.r2rml.ttl`: one anonymous triples map per concept with a table, by
/// concept name (P8, P9). Abstract concepts have none.
pub(crate) fn render(ontology: &Ontology, iris: Iris<'_>) -> Result<String, ExportError> {
    let mut out = String::new();
    out.push_str(HEADER);
    out.push('\n');
    out.push_str(PREFIXES);
    let mut concepts: Vec<&Concept> = ontology
        .concepts
        .iter()
        .filter(|c| c.table.is_some())
        .collect();
    concepts.sort_by(|a, b| a.name.value.cmp(&b.name.value));
    for concept in concepts {
        out.push('\n');
        triples_map(concept, iris, &mut out)?;
    }
    Ok(out)
}

/// One `rr:TriplesMap`, written as a blank-node property list so no blank-node label exists.
fn triples_map(concept: &Concept, iris: Iris<'_>, out: &mut String) -> Result<(), ExportError> {
    let name = &concept.name.value;
    let (Some(table), Some(key)) = (&concept.table, &concept.key) else {
        return Err(ExportError::Unchecked(format!(
            "concept `{name}` has a table but no `key`"
        )));
    };
    if key.value.is_empty() {
        return Err(ExportError::Unchecked(format!(
            "concept `{name}` has an empty `key`"
        )));
    }
    let class = iri(&iris.concept(name));
    let mut lines = vec![
        "[ a rr:TriplesMap".to_owned(),
        format!("rr:logicalTable [ rr:tableName {} ]", string(&table.value)),
        format!(
            "rr:subjectMap [ rr:template {} ;\n        rr:class {class} ]",
            string(&iris.subject_template(name, &key.value))
        ),
    ];
    let mut attributes: Vec<&Attribute> = concept.attributes.iter().collect();
    attributes.sort_by(|a, b| a.name.value.cmp(&b.name.value));
    for attribute in attributes {
        lines.push(format!(
            "rr:predicateObjectMap [ rr:predicate {} ;\n        rr:objectMap [ rr:column {} ] ]",
            iri(&iris.attribute(name, &attribute.name.value)),
            string(&attribute.column.value)
        ));
    }
    out.push_str(&lines.join(" ;\n    "));
    out.push_str(" ] .\n");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ontology::{parse, Parsed};

    fn ontology(source: &str) -> Ontology {
        let Ok(Parsed::Supported(ontology)) = parse(source) else {
            panic!("{source}");
        };
        ontology
    }

    #[test]
    fn one_triples_map_per_tabled_concept() {
        let out = render(
            &ontology(
                "format = 1\nname = \"o\"\n\n[[concepts]]\nname = \"z\"\n\n\
                 [[concepts]]\nname = \"Claim Line\"\ntable = \"Claim_Line\"\nkey = [\"K1\", \"K{2}\"]\n\n\
                 [[concepts.attributes]]\nname = \"s\"\ncolumn = \"S\"\n\n\
                 [[concepts.attributes]]\nname = \"a\"\ncolumn = \"A\"\n\n\
                 [[concepts]]\nname = \"b\"\ntable = \"B\"\nkey = [\"Id\"]\n",
            ),
            Iris::new("https://e.com/o#"),
        )
        .unwrap();
        assert_eq!(
            out,
            format!(
                "{HEADER}\n{PREFIXES}\n\
[ a rr:TriplesMap ;\n    rr:logicalTable [ rr:tableName \"Claim_Line\" ] ;\n    \
rr:subjectMap [ rr:template \"https://e.com/o#concept/Claim%20Line/{{K1}}/{{K\\\\{{2\\\\}}}}\" ;\n        \
rr:class <https://e.com/o#concept/Claim%20Line> ] ;\n    \
rr:predicateObjectMap [ rr:predicate <https://e.com/o#attribute/Claim%20Line/a> ;\n        rr:objectMap [ rr:column \"A\" ] ] ;\n    \
rr:predicateObjectMap [ rr:predicate <https://e.com/o#attribute/Claim%20Line/s> ;\n        rr:objectMap [ rr:column \"S\" ] ] ] .\n\
\n\
[ a rr:TriplesMap ;\n    rr:logicalTable [ rr:tableName \"B\" ] ;\n    \
rr:subjectMap [ rr:template \"https://e.com/o#concept/b/{{Id}}\" ;\n        \
rr:class <https://e.com/o#concept/b> ] ] .\n"
            )
        );
    }

    #[test]
    fn tabled_concept_without_key_is_unchecked() {
        let result = render(
            &ontology("format = 1\nname = \"o\"\n[[concepts]]\nname = \"c\"\ntable = \"T\"\n"),
            Iris::new("urn:o#"),
        );
        assert!(matches!(result, Err(ExportError::Unchecked(_))));
    }
}
