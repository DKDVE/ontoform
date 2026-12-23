//! The checks that need no DDL (spec 01, AC9): every code whose `needs_ddl` is `false`.

use std::collections::BTreeMap;

use crate::ontology::{Aggregation, Cardinality, Concept, Located, Ontology, Parsed, Pos, Values};

use super::sql::parse_expression;
use super::{Code, Diagnostic};

/// Runs every schema-free check on `ontology`, unsorted.
pub(crate) fn check(ontology: &Ontology, out: &mut Vec<Diagnostic>) {
    file(ontology, out);
    names(ontology, out);
    for concept in &ontology.concepts {
        concept_shape(concept, out);
    }
    for relationship in &ontology.relationships {
        let name = &relationship.name.value;
        let from = side(ontology, "from", name, &relationship.from, out);
        let to = side(ontology, "to", name, &relationship.to, out);
        if Cardinality::parse(&relationship.cardinality.value).is_none() {
            out.push(Diagnostic::new(
                Code::InvalidCardinality,
                relationship.cardinality.pos,
                format!(
                    "relationship `{name}` has cardinality `{}`; expected one-to-one, one-to-many, many-to-one or many-to-many",
                    relationship.cardinality.value
                ),
            ));
        }
        if let (Some(from), Some(to)) = (from, to) {
            if from.table.is_some() && to.table.is_some() && relationship.join.is_empty() {
                out.push(Diagnostic::new(
                    Code::MissingJoin,
                    relationship.pos,
                    format!(
                        "relationship `{name}` links two concepts with tables but has no `join`"
                    ),
                ));
            }
        }
    }
    for metric in &ontology.metrics {
        let name = &metric.name.value;
        let concept = find_concept(ontology, &metric.concept.value);
        match concept {
            None => out.push(Diagnostic::new(
                Code::UnknownConcept,
                metric.concept.pos,
                format!(
                    "metric `{name}` belongs to `{}`, which is not a concept",
                    metric.concept.value
                ),
            )),
            Some(concept) if concept.table.is_none() => out.push(Diagnostic::new(
                Code::MetricOnAbstractConcept,
                metric.concept.pos,
                format!(
                    "metric `{name}` belongs to `{}`, an abstract concept with no table",
                    metric.concept.value
                ),
            )),
            Some(concept) => {
                for grain in metric.grain.iter().flatten() {
                    if !concept
                        .attributes
                        .iter()
                        .any(|a| a.name.value == grain.value)
                    {
                        out.push(Diagnostic::new(
                            Code::UnknownGrain,
                            grain.pos,
                            format!(
                                "metric `{name}` groups by `{}`, which is not an attribute of concept `{}`",
                                grain.value, concept.name.value
                            ),
                        ));
                    }
                }
            }
        }
        if Aggregation::parse(&metric.aggregation.value).is_none() {
            out.push(Diagnostic::new(
                Code::UnknownAggregation,
                metric.aggregation.pos,
                format!(
                    "metric `{name}` has aggregation `{}`; expected count, count-distinct, sum, avg, min or max",
                    metric.aggregation.value
                ),
            ));
        }
        if let Some(filter) = &metric.filter {
            if let Err(error) = parse_expression(&filter.value) {
                out.push(Diagnostic::new(
                    Code::InvalidFilter,
                    filter.pos,
                    format!("the filter of metric `{name}` is not one SQLite expression: {error}"),
                ));
            }
        }
    }
    for rule in &ontology.rules {
        if let Some(predicate) = &rule.predicate {
            if let Err(error) = parse_expression(&predicate.value) {
                out.push(Diagnostic::new(
                    Code::InvalidPredicate,
                    predicate.pos,
                    format!(
                        "the predicate of rule `{}` is not one SQLite expression: {error}",
                        rule.name.value
                    ),
                ));
            }
        }
    }
}

/// The diagnostics for a file of a format this binary does not read.
pub(crate) fn unsupported(parsed: &Parsed) -> Option<Diagnostic> {
    match parsed {
        Parsed::Supported(_) => None,
        Parsed::Unsupported { found, pos } => Some(Diagnostic::new(
            Code::UnsupportedFormatVersion,
            *pos,
            format!("format {found} is not supported; this ontoform reads format 1"),
        )),
    }
}

/// The first concept named `name`.
pub(crate) fn find_concept<'a>(ontology: &'a Ontology, name: &str) -> Option<&'a Concept> {
    ontology.concepts.iter().find(|c| c.name.value == name)
}

/// Top-level keys: `format` and `name`.
fn file(ontology: &Ontology, out: &mut Vec<Diagnostic>) {
    if ontology.format.is_none() {
        out.push(Diagnostic::new(
            Code::MissingFormatVersion,
            Pos::START,
            "the file has no `format`; add `format = 1`".to_owned(),
        ));
    }
    match &ontology.name {
        None => out.push(Diagnostic::new(
            Code::MissingName,
            Pos::START,
            "the file has no top-level `name`".to_owned(),
        )),
        Some(name) if name.value.is_empty() => out.push(Diagnostic::new(
            Code::MissingName,
            name.pos,
            "the ontology's `name` is empty".to_owned(),
        )),
        Some(_) => {}
    }
}

/// `duplicate-name`: concepts, metrics and rules share one namespace; relationships have
/// their own; attributes are unique within their concept.
fn names(ontology: &Ontology, out: &mut Vec<Diagnostic>) {
    let shared = ontology
        .concepts
        .iter()
        .map(|c| (&c.name, "concept"))
        .chain(ontology.metrics.iter().map(|m| (&m.name, "metric")))
        .chain(ontology.rules.iter().map(|r| (&r.name, "rule")));
    duplicates(shared, "a concept, metric or rule", out);
    duplicates(
        ontology
            .relationships
            .iter()
            .map(|r| (&r.name, "relationship")),
        "a relationship",
        out,
    );
    for concept in &ontology.concepts {
        let owner = format!("an attribute of concept `{}`", concept.name.value);
        duplicates(
            concept.attributes.iter().map(|a| (&a.name, "attribute")),
            &owner,
            out,
        );
    }
}

/// One `duplicate-name` for every occurrence of a name after its first in file order.
fn duplicates<'a>(
    entries: impl Iterator<Item = (&'a Located<String>, &'static str)>,
    other: &str,
    out: &mut Vec<Diagnostic>,
) {
    let mut by_name: BTreeMap<&str, Vec<(Pos, &'static str)>> = BTreeMap::new();
    for (name, kind) in entries {
        by_name
            .entry(&name.value)
            .or_default()
            .push((name.pos, kind));
    }
    for (name, mut uses) in by_name {
        uses.sort();
        for &(pos, kind) in uses.iter().skip(1) {
            out.push(Diagnostic::new(
                Code::DuplicateName,
                pos,
                format!("the name `{name}` of this {kind} is also the name of {other}"),
            ));
        }
    }
}

/// Checks of a concept on its own: abstract, key and values.
fn concept_shape(concept: &Concept, out: &mut Vec<Diagnostic>) {
    let name = &concept.name.value;
    match (&concept.table, &concept.key) {
        (Some(_), None) => out.push(Diagnostic::new(
            Code::MissingKey,
            concept.pos,
            format!("concept `{name}` has a table but no `key`"),
        )),
        (Some(_), Some(key)) if key.value.is_empty() => out.push(Diagnostic::new(
            Code::MissingKey,
            key.pos,
            format!("concept `{name}` has an empty `key`"),
        )),
        (Some(_), Some(_)) => {}
        (None, key) => {
            out.push(Diagnostic::new(
                Code::AbstractConcept,
                concept.pos,
                format!("concept `{name}` has no table, so it is abstract"),
            ));
            if let Some(key) = key {
                out.push(Diagnostic::new(
                    Code::KeyWithoutTable,
                    key.pos,
                    format!("concept `{name}` has a `key` but no table"),
                ));
            }
            for attribute in &concept.attributes {
                out.push(Diagnostic::new(
                    Code::AttributeWithoutTable,
                    attribute.pos,
                    format!(
                        "attribute `{}` belongs to concept `{name}`, which has no table",
                        attribute.name.value
                    ),
                ));
            }
        }
    }
    for attribute in &concept.attributes {
        if let Some(Located {
            value: Values::Malformed(reason),
            ..
        }) = &attribute.values
        {
            out.push(Diagnostic::new(
                Code::InvalidValues,
                attribute.pos,
                format!(
                    "attribute `{}` of concept `{name}`: {reason}",
                    attribute.name.value
                ),
            ));
        }
    }
}

/// Resolves one side of a relationship, reporting `unknown-concept`.
fn side<'a>(
    ontology: &'a Ontology,
    which: &str,
    relationship: &str,
    concept: &Located<String>,
    out: &mut Vec<Diagnostic>,
) -> Option<&'a Concept> {
    let found = find_concept(ontology, &concept.value);
    if found.is_none() {
        out.push(Diagnostic::new(
            Code::UnknownConcept,
            concept.pos,
            format!(
                "relationship `{relationship}`: `{which}` names `{}`, which is not a concept",
                concept.value
            ),
        ));
    }
    found
}
