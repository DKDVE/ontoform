//! The quality rules of the reviewer's draft (spec 02, Decisions 02.23, 02.24 and 02.27 to
//! 02.29): pure functions over a [`ReviewerAnswer`] that return problem texts in a fixed order,
//! and the fixed wordings of those problems as templates.
//!
//! A template's placeholders (`<a>`, `<c>`, `<e>`, `<code>`, `<table>`, `<column>`) are filled in
//! one pass over the template by [`fill`], so a name the model chose that itself contains a
//! placeholder is never filled again.

use super::answer::ReviewerAnswer;

/// 02.23: a concept without a description.
pub const NO_CONCEPT_DESCRIPTION: &str = "concept `<c>` has no description";
/// 02.23: an attribute without a description.
pub const NO_ATTRIBUTE_DESCRIPTION: &str = "attribute `<a>` of concept `<c>` has no description";
/// 02.23: a relationship without a description.
pub const NO_RELATIONSHIP_DESCRIPTION: &str = "relationship `<e>` has no description";
/// 02.23: a metric without a description.
pub const NO_METRIC_DESCRIPTION: &str = "metric `<e>` has no description";
/// 02.24: a meaning that repeats its code.
pub const ECHOED_MEANING: &str =
    "attribute `<a>` of concept `<c>`: meaning for code `<code>` repeats the code; say what it means";
/// 02.27: a sampled code without a meaning.
pub const MISSING_MEANING: &str =
    "attribute `<a>` of concept `<c>` has no meaning for code `<code>`";
/// 02.28: the reviewer removed an attribute whose column was sampled.
pub const REMOVED_SAMPLED: &str =
    "reviewer removed attribute `<a>` of concept `<c>`, whose column was sampled";
/// 02.28: the reviewer changed the column or table of an attribute whose column was sampled.
pub const MOVED_SAMPLED: &str = "reviewer changed the column or table of attribute `<a>` of \
concept `<c>`, whose column was sampled";
/// 02.29: a meaning that is blank.
pub const BLANK_MEANING: &str =
    "attribute `<a>` of concept `<c>`: meaning for code `<code>` is blank; say what it means";

/// The templates of 02.23, 02.24 and 02.27 to 02.29, for the wording checks of AC19, AC22 and
/// AC7.
pub const TEMPLATES: [&str; 9] = [
    NO_CONCEPT_DESCRIPTION,
    NO_ATTRIBUTE_DESCRIPTION,
    NO_RELATIONSHIP_DESCRIPTION,
    NO_METRIC_DESCRIPTION,
    ECHOED_MEANING,
    MISSING_MEANING,
    REMOVED_SAMPLED,
    MOVED_SAMPLED,
    BLANK_MEANING,
];

/// Fills `template` in one pass: each occurrence of a placeholder of `values` (for example
/// `("<c>", "ticket")`) is replaced by its value, and the values themselves are never scanned.
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while !rest.is_empty() {
        if let Some((placeholder, value)) = values.iter().find(|(p, _)| rest.starts_with(p)) {
            out.push_str(value);
            rest = &rest[placeholder.len()..];
        } else {
            let mut chars = rest.chars();
            if let Some(c) = chars.next() {
                out.push(c);
            }
            rest = chars.as_str();
        }
    }
    out
}

/// Whether a description is missing or empty after trimming Unicode whitespace (02.23).
fn undescribed(description: Option<&String>) -> bool {
    description.is_none_or(|d| d.trim().is_empty())
}

/// 02.23: in answer order, each concept and then each of its attributes, then each
/// relationship, then each metric, without a description. Rules and the top-level description
/// are not checked.
pub fn description_problems(answer: &ReviewerAnswer) -> Vec<String> {
    let mut problems = Vec::new();
    for concept in &answer.concepts {
        if undescribed(concept.description.as_ref()) {
            problems.push(fill(NO_CONCEPT_DESCRIPTION, &[("<c>", &concept.name)]));
        }
        for attribute in &concept.attributes {
            if undescribed(attribute.description.as_ref()) {
                problems.push(fill(
                    NO_ATTRIBUTE_DESCRIPTION,
                    &[("<a>", &attribute.name), ("<c>", &concept.name)],
                ));
            }
        }
    }
    for relationship in &answer.relationships {
        if undescribed(relationship.description.as_ref()) {
            problems.push(fill(
                NO_RELATIONSHIP_DESCRIPTION,
                &[("<e>", &relationship.name)],
            ));
        }
    }
    for metric in &answer.metrics {
        if undescribed(metric.description.as_ref()) {
            problems.push(fill(NO_METRIC_DESCRIPTION, &[("<e>", &metric.name)]));
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extract::answer::read_reviewer;

    #[test]
    fn templates_are_filled_once() {
        assert_eq!(
            fill(NO_ATTRIBUTE_DESCRIPTION, &[("<a>", "<c>"), ("<c>", "x<a>")]),
            "attribute `<c>` of concept `x<a>` has no description"
        );
        assert_eq!(
            fill(ECHOED_MEANING, &[("<a>", "a"), ("<c>", "c"), ("<code>", "<code>")]),
            "attribute `a` of concept `c`: meaning for code `<code>` repeats the code; say what it means"
        );
        assert_eq!(fill("é<e>ü", &[("<e>", "ß")]), "éßü");
    }

    #[test]
    fn descriptions_are_checked_in_answer_order() {
        let answer = read_reviewer(
            r#"{"name": "n", "concepts": [
                {"name": "a", "description": " ", "attributes": [
                    {"name": "x", "column": "X", "description": "\u00a0\u3000"},
                    {"name": "y", "column": "Y", "description": "Why."}]},
                {"name": "b", "description": "Bee."}],
              "relationships": [{"name": "r", "from": "a", "to": "b", "cardinality": "one-to-one"}],
              "metrics": [{"name": "m", "concept": "a", "aggregation": "count", "measure": "X", "description": "Em."}],
              "rules": [{"name": "u", "statement": "s"}]}"#,
        )
        .expect("read");
        assert_eq!(
            description_problems(&answer),
            [
                "concept `a` has no description",
                "attribute `x` of concept `a` has no description",
                "relationship `r` has no description",
            ]
        );
    }
}
