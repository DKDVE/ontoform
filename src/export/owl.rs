//! `ontology.ttl` (spec 05: 05.1, 05.2, 05.8, 05.10, 05.13, 05.14; plan P3, P5–P7, P9).

use crate::ontology::{Aggregation, Attribute, Concept, Located, Metric, Ontology, Values};

use super::iri::Iris;
use super::turtle::{iri, string, Block, HEADER};
use super::ExportError;

/// The prefixes of `ontology.ttl`, declared whether used or not (P9).
const PREFIXES: &str = "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n\
@prefix skos: <http://www.w3.org/2004/02/skos/core#> .\n\
@prefix ofm: <https://dkdve.github.io/ontoform/ns#> .\n";

/// The properties declared as `owl:AnnotationProperty` (P6), sorted by full IRI: the SKOS
/// namespace (`http://www.w3.org/…`) sorts before `https://dkdve…`.
const ANNOTATION_PROPERTIES: [&str; 12] = [
    "skos:definition",
    "skos:inScheme",
    "skos:notation",
    "skos:prefLabel",
    "ofm:aggregation",
    "ofm:concept",
    "ofm:filter",
    "ofm:grain",
    "ofm:measure",
    "ofm:predicate",
    "ofm:statement",
    "ofm:values",
];

/// Renders `ontology.ttl`. Entries come in P9's order whatever the file's order.
pub(crate) fn render(ontology: &Ontology, iris: Iris<'_>) -> Result<String, ExportError> {
    let mut out = String::new();
    out.push_str(HEADER);
    out.push('\n');
    out.push_str(PREFIXES);

    let name = ontology
        .name
        .as_ref()
        .ok_or_else(|| ExportError::Unchecked("the file has no `name`".to_owned()))?;
    let mut blocks = vec![Block::new(iri(iris.ontology()))
        .one("a", "owl:Ontology".to_owned())
        .one("rdfs:label", string(&name.value))
        .optional(
            "skos:definition",
            ontology.description.as_deref().map(string),
        )];
    for property in ANNOTATION_PROPERTIES {
        blocks.push(Block::new(property.to_owned()).one("a", "owl:AnnotationProperty".to_owned()));
    }

    let mut concepts: Vec<&Concept> = ontology.concepts.iter().collect();
    concepts.sort_by(|a, b| a.name.value.cmp(&b.name.value));
    for concept in concepts {
        blocks.push(entry(
            iris.concept(&concept.name.value),
            "owl:Class",
            &concept.name.value,
            concept.description.as_deref(),
        ));
        let mut attributes: Vec<&Attribute> = concept.attributes.iter().collect();
        attributes.sort_by(|a, b| a.name.value.cmp(&b.name.value));
        for attribute in attributes {
            attribute_blocks(&concept.name.value, attribute, iris, &mut blocks)?;
        }
    }

    let mut relationships: Vec<_> = ontology.relationships.iter().collect();
    relationships.sort_by(|a, b| a.name.value.cmp(&b.name.value));
    for relationship in relationships {
        blocks.push(
            entry(
                iris.relationship(&relationship.name.value),
                "owl:ObjectProperty",
                &relationship.name.value,
                relationship.description.as_deref(),
            )
            .one("rdfs:domain", iri(&iris.concept(&relationship.from.value)))
            .one("rdfs:range", iri(&iris.concept(&relationship.to.value))),
        );
    }

    let mut metrics: Vec<&Metric> = ontology.metrics.iter().collect();
    metrics.sort_by(|a, b| a.name.value.cmp(&b.name.value));
    for metric in metrics {
        blocks.push(metric_block(metric, iris)?);
    }

    let mut rules: Vec<_> = ontology.rules.iter().collect();
    rules.sort_by(|a, b| a.name.value.cmp(&b.name.value));
    for rule in rules {
        blocks.push(
            entry(
                iris.rule(&rule.name.value),
                "ofm:Rule",
                &rule.name.value,
                rule.description.as_deref(),
            )
            .one("ofm:statement", string(&rule.statement))
            .optional(
                "ofm:predicate",
                rule.predicate.as_ref().map(|p| string(&p.value)),
            ),
        );
    }

    for block in blocks {
        out.push('\n');
        block.write(&mut out);
    }
    Ok(out)
}

/// The start of every named entry's block: its type, `rdfs:label` and `skos:definition`
/// (05.1, 05.8).
fn entry(subject: String, class: &str, name: &str, description: Option<&str>) -> Block {
    Block::new(iri(&subject))
        .one("a", class.to_owned())
        .one("rdfs:label", string(name))
        .optional("skos:definition", description.map(string))
}

/// An attribute's datatype property, then its values scheme and value concepts (05.13, 05.14).
fn attribute_blocks(
    concept: &str,
    attribute: &Attribute,
    iris: Iris<'_>,
    blocks: &mut Vec<Block>,
) -> Result<(), ExportError> {
    let name = &attribute.name.value;
    let values = match &attribute.values {
        None => None,
        Some(Located {
            value: Values::Map(map),
            ..
        }) => Some(map),
        Some(Located {
            value: Values::Malformed(reason),
            ..
        }) => {
            return Err(ExportError::Unchecked(format!(
                "attribute `{name}` of concept `{concept}` has malformed values: {reason}"
            )))
        }
    };
    let scheme = iris.scheme(concept, name);
    blocks.push(
        entry(
            iris.attribute(concept, name),
            "owl:DatatypeProperty",
            name,
            attribute.description.as_deref(),
        )
        .one("rdfs:domain", iri(&iris.concept(concept)))
        .optional("ofm:values", values.map(|_| iri(&scheme))),
    );
    if let Some(values) = values {
        blocks.push(Block::new(iri(&scheme)).one("a", "skos:ConceptScheme".to_owned()));
        // A BTreeMap: values come sorted by code.
        for (code, meaning) in values {
            blocks.push(
                Block::new(iri(&iris.value(concept, name, code)))
                    .one("a", "skos:Concept".to_owned())
                    .one("skos:notation", string(code))
                    .one("skos:prefLabel", string(meaning))
                    .one("skos:inScheme", iri(&scheme)),
            );
        }
    }
    Ok(())
}

/// A metric's individual (P7).
fn metric_block(metric: &Metric, iris: Iris<'_>) -> Result<Block, ExportError> {
    let name = &metric.name.value;
    let aggregation = Aggregation::parse(&metric.aggregation.value).ok_or_else(|| {
        ExportError::Unchecked(format!(
            "metric `{name}` has aggregation `{}`",
            metric.aggregation.value
        ))
    })?;
    let concept = &metric.concept.value;
    let grain = metric
        .grain
        .iter()
        .flatten()
        .map(|g| iri(&iris.attribute(concept, &g.value)))
        .collect();
    Ok(entry(
        iris.metric(name),
        "ofm:Metric",
        name,
        metric.description.as_deref(),
    )
    .one("ofm:concept", iri(&iris.concept(concept)))
    .one("ofm:aggregation", string(aggregation.as_str()))
    .one("ofm:measure", string(&metric.measure.value))
    .optional(
        "ofm:filter",
        metric.filter.as_ref().map(|f| string(&f.value)),
    )
    .many("ofm:grain", grain))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ontology::{parse, Parsed};

    const BASE: &str = "https://e.com/o#";

    fn render_source(source: &str) -> String {
        let Ok(Parsed::Supported(ontology)) = parse(source) else {
            panic!("{source}");
        };
        render(&ontology, Iris::new(BASE)).unwrap()
    }

    /// The block whose subject is `subject`.
    fn block<'a>(document: &'a str, subject: &str) -> &'a str {
        document
            .split("\n\n")
            .map(|b| b.trim_end_matches('\n'))
            .find(|b| b.starts_with(subject))
            .unwrap_or_else(|| panic!("no block for {subject} in\n{document}"))
    }

    #[test]
    fn header_prefixes_and_ontology() {
        let out = render_source("format = 1\nname = \"o\"\ndescription = \"An \\\"o\\\".\"\n");
        assert!(out.starts_with(&format!("{HEADER}\n{PREFIXES}\n")), "{out}");
        assert_eq!(
            block(&out, "<https://e.com/o#>"),
            "<https://e.com/o#> a owl:Ontology ;\n    rdfs:label \"o\" ;\n    skos:definition \"An \\\"o\\\".\" ."
        );
        assert_eq!(
            block(&out, "ofm:values"),
            "ofm:values a owl:AnnotationProperty ."
        );
        assert!(out.ends_with(" .\n") && !out.ends_with("\n\n"));
    }

    #[test]
    fn concepts_attributes_and_values() {
        let out = render_source(
            "format = 1\nname = \"o\"\n\n[[concepts]]\nname = \"c\"\ntable = \"T\"\nkey = [\"K\"]\n\n\
             [[concepts.attributes]]\nname = \"s\"\ncolumn = \"S\"\nvalues = { B = \"Bee\", A = \"Ay\" }\n\n\
             [[concepts.attributes]]\nname = \"plain\"\ncolumn = \"P\"\ndescription = \"P.\"\n",
        );
        assert_eq!(
            block(&out, "<https://e.com/o#concept/c>"),
            "<https://e.com/o#concept/c> a owl:Class ;\n    rdfs:label \"c\" ."
        );
        assert_eq!(
            block(&out, "<https://e.com/o#attribute/c/s>"),
            "<https://e.com/o#attribute/c/s> a owl:DatatypeProperty ;\n    rdfs:label \"s\" ;\n    rdfs:domain <https://e.com/o#concept/c> ;\n    ofm:values <https://e.com/o#attribute/c/s/values> ."
        );
        assert_eq!(
            block(&out, "<https://e.com/o#attribute/c/plain>"),
            "<https://e.com/o#attribute/c/plain> a owl:DatatypeProperty ;\n    rdfs:label \"plain\" ;\n    skos:definition \"P.\" ;\n    rdfs:domain <https://e.com/o#concept/c> ."
        );
        assert_eq!(
            block(&out, "<https://e.com/o#attribute/c/s/values/A>"),
            "<https://e.com/o#attribute/c/s/values/A> a skos:Concept ;\n    skos:notation \"A\" ;\n    skos:prefLabel \"Ay\" ;\n    skos:inScheme <https://e.com/o#attribute/c/s/values> ."
        );
        // Concept, then attributes by name, each followed by its scheme and values by code.
        let order: Vec<usize> = [
            "<https://e.com/o#concept/c> ",
            "<https://e.com/o#attribute/c/plain> ",
            "<https://e.com/o#attribute/c/s> ",
            "<https://e.com/o#attribute/c/s/values> a skos:ConceptScheme .",
            "<https://e.com/o#attribute/c/s/values/A> ",
            "<https://e.com/o#attribute/c/s/values/B> ",
        ]
        .iter()
        .map(|s| out.find(s).unwrap_or_else(|| panic!("{s}")))
        .collect();
        assert!(order.windows(2).all(|w| w[0] < w[1]), "{out}");
    }

    #[test]
    fn relationships_metrics_and_rules() {
        let out = render_source(
            "format = 1\nname = \"o\"\n\n[[concepts]]\nname = \"a\"\ntable = \"A\"\nkey = [\"K\"]\n\n\
             [[concepts.attributes]]\nname = \"s\"\ncolumn = \"S\"\n\n\
             [[concepts.attributes]]\nname = \"t\"\ncolumn = \"T\"\n\n\
             [[concepts]]\nname = \"b\"\n\n\
             [[relationships]]\nname = \"ab\"\nfrom = \"a\"\nto = \"b\"\ncardinality = \"many-to-one\"\n\n\
             [[metrics]]\nname = \"m\"\nconcept = \"a\"\naggregation = \"count-distinct\"\nmeasure = \"K\"\nfilter = \"S = 'x'\"\ngrain = [\"t\", \"s\", \"t\"]\n\n\
             [[metrics]]\nname = \"bare\"\nconcept = \"a\"\naggregation = \"sum\"\nmeasure = \"K\"\n\n\
             [[rules]]\nname = \"r\"\nstatement = \"S is set.\"\npredicate = \"S IS NOT NULL\"\ndescription = \"R.\"\n",
        );
        assert_eq!(
            block(&out, "<https://e.com/o#relationship/ab>"),
            "<https://e.com/o#relationship/ab> a owl:ObjectProperty ;\n    rdfs:label \"ab\" ;\n    rdfs:domain <https://e.com/o#concept/a> ;\n    rdfs:range <https://e.com/o#concept/b> ."
        );
        assert_eq!(
            block(&out, "<https://e.com/o#metric/m>"),
            "<https://e.com/o#metric/m> a ofm:Metric ;\n    rdfs:label \"m\" ;\n    ofm:concept <https://e.com/o#concept/a> ;\n    ofm:aggregation \"count-distinct\" ;\n    ofm:measure \"K\" ;\n    ofm:filter \"S = 'x'\" ;\n    ofm:grain <https://e.com/o#attribute/a/s> , <https://e.com/o#attribute/a/t> ."
        );
        assert_eq!(
            block(&out, "<https://e.com/o#metric/bare>"),
            "<https://e.com/o#metric/bare> a ofm:Metric ;\n    rdfs:label \"bare\" ;\n    ofm:concept <https://e.com/o#concept/a> ;\n    ofm:aggregation \"sum\" ;\n    ofm:measure \"K\" ."
        );
        assert_eq!(
            block(&out, "<https://e.com/o#rule/r>"),
            "<https://e.com/o#rule/r> a ofm:Rule ;\n    rdfs:label \"r\" ;\n    skos:definition \"R.\" ;\n    ofm:statement \"S is set.\" ;\n    ofm:predicate \"S IS NOT NULL\" ."
        );
        assert!(!out.contains("rdfs:comment"));
    }

    #[test]
    fn malformed_values_are_unchecked() {
        let Ok(Parsed::Supported(ontology)) = parse(
            "format = 1\nname = \"o\"\n[[concepts]]\nname = \"c\"\ntable = \"T\"\nkey = [\"K\"]\n[[concepts.attributes]]\nname = \"s\"\ncolumn = \"S\"\nvalues = { \"\" = \"x\" }\n",
        ) else {
            panic!()
        };
        assert!(matches!(
            render(&ontology, Iris::new(BASE)),
            Err(ExportError::Unchecked(_))
        ));
    }
}
