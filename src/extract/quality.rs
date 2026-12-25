//! The quality rules of the reviewer's draft (spec 02, Decisions 02.23, 02.24 and 02.27 to
//! 02.29): pure functions over a [`ReviewerAnswer`] that return problem texts in a fixed order,
//! and the fixed wordings of those problems as templates.
//!
//! A template's placeholders (`<a>`, `<c>`, `<e>`, `<code>`, `<table>`, `<column>`) are filled in
//! one pass over the template by [`fill`], so a name the model chose that itself contains a
//! placeholder is never filled again.

use std::collections::BTreeMap;

use super::answer::{EarlierAttribute, ReviewerAnswer};
use super::sample::{SampledColumn, Sampling};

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

/// 02.30 (P6): a sampled column without an attribute in the `concepts` answer.
pub const NO_ATTRIBUTE_FOR_SAMPLED: &str = "sampled column `<table>.<column>` has no attribute";

/// The templates of 02.23, 02.24 and 02.27 to 02.30, for the wording checks of AC19, AC22,
/// AC25 and AC7.
pub const TEMPLATES: [&str; 10] = [
    NO_CONCEPT_DESCRIPTION,
    NO_ATTRIBUTE_DESCRIPTION,
    NO_RELATIONSHIP_DESCRIPTION,
    NO_METRIC_DESCRIPTION,
    ECHOED_MEANING,
    MISSING_MEANING,
    REMOVED_SAMPLED,
    MOVED_SAMPLED,
    BLANK_MEANING,
    NO_ATTRIBUTE_FOR_SAMPLED,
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

/// Whether `meaning` echoes `code` (02.24): equal after trimming Unicode whitespace and Unicode
/// lower-casing (answer 9).
fn echoes(meaning: &str, code: &str) -> bool {
    meaning.trim().to_lowercase() == code.trim().to_lowercase()
}

/// 02.24, 02.27 and 02.29 for one attribute whose column was sampled as `column`: for each
/// sampled code in bytewise order, a missing meaning, else a blank one, else an echo. Keys that
/// are not sampled codes are never judged here.
pub fn meaning_problems(
    concept: &str,
    attribute: &str,
    values: Option<&BTreeMap<String, String>>,
    column: &SampledColumn,
) -> Vec<String> {
    let mut codes: Vec<&String> = column.values.iter().collect();
    codes.sort();
    let mut problems = Vec::new();
    for code in codes {
        let template = match values.and_then(|v| v.get(code)) {
            None => MISSING_MEANING,
            Some(meaning) if meaning.trim().is_empty() => BLANK_MEANING,
            Some(meaning) if echoes(meaning, code) => ECHOED_MEANING,
            Some(_) => continue,
        };
        problems.push(fill(
            template,
            &[("<a>", attribute), ("<c>", concept), ("<code>", code)],
        ));
    }
    problems
}

/// Whether an attribute of the `concepts` answer is protected (02.28): its concept's table and
/// its column are strings that name a sampled column, ASCII case ignored (answer 11).
pub fn is_protected(attribute: &EarlierAttribute, sampling: &Sampling) -> bool {
    match (&attribute.table, &attribute.column) {
        (Some(table), Some(column)) => sampling.column(table, column).is_some(),
        _ => false,
    }
}

/// 02.28: for each protected attribute of the `concepts` answer, in that answer's order, the
/// reviewer's first concept of the same name must hold an attribute of the same name, the
/// concept keeping its table and one such attribute keeping its column (ASCII case ignored).
pub fn protected_problems(
    answer: &ReviewerAnswer,
    earlier: &[EarlierAttribute],
    sampling: &Sampling,
) -> Vec<String> {
    let mut problems = Vec::new();
    for protected in earlier.iter().filter(|a| is_protected(a, sampling)) {
        let names = [
            ("<a>", protected.name.as_str()),
            ("<c>", protected.concept.as_str()),
        ];
        let concept = answer.concepts.iter().find(|c| c.name == protected.concept);
        let kept: Vec<_> = concept
            .map(|c| {
                c.attributes
                    .iter()
                    .filter(|a| a.name == protected.name)
                    .collect()
            })
            .unwrap_or_default();
        let Some(concept) = concept.filter(|_| !kept.is_empty()) else {
            problems.push(fill(REMOVED_SAMPLED, &names));
            continue;
        };
        let same = |x: Option<&str>, y: Option<&str>| match (x, y) {
            (Some(x), Some(y)) => x.eq_ignore_ascii_case(y),
            _ => false,
        };
        let table_kept = same(concept.table.as_deref(), protected.table.as_deref());
        let column_kept = kept
            .iter()
            .any(|a| same(Some(&a.column), protected.column.as_deref()));
        if !(table_kept && column_kept) {
            problems.push(fill(MOVED_SAMPLED, &names));
        }
    }
    problems
}

/// 02.30 (P6): each sampled column, in DDL order, that no attribute of the `concepts` answer
/// covers, as the DDL spells it.
pub fn uncovered_columns(earlier: &[EarlierAttribute], sampling: &Sampling) -> Vec<String> {
    sampling
        .columns
        .iter()
        .filter(|column| {
            !earlier.iter().any(|a| match (&a.table, &a.column) {
                (Some(t), Some(c)) => {
                    t.eq_ignore_ascii_case(&column.table) && c.eq_ignore_ascii_case(&column.column)
                }
                _ => false,
            })
        })
        .map(|column| {
            fill(
                NO_ATTRIBUTE_FOR_SAMPLED,
                &[("<table>", &column.table), ("<column>", &column.column)],
            )
        })
        .collect()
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
        assert_eq!(
            fill(
                NO_ATTRIBUTE_FOR_SAMPLED,
                &[("<table>", "<column>"), ("<column>", "<table>")]
            ),
            "sampled column `<column>.<table>` has no attribute"
        );
    }

    fn column(values: &[&str]) -> SampledColumn {
        SampledColumn {
            table: "T".into(),
            column: "C".into(),
            values: values.iter().map(|v| (*v).to_owned()).collect(),
        }
    }

    fn values(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn echoes_fold_unicode_case_and_whitespace() {
        assert!(echoes(" \u{c9}T\u{c9} ", "\u{e9}t\u{e9}"));
        assert!(echoes("\u{a0}ab\u{3000}", "AB"));
        assert!(!echoes("Open", "zq-open"));
        let problems = meaning_problems(
            "c",
            "a",
            Some(&values(&[("x", "\u{a0}\u{3000}"), ("y", " Y ")])),
            &column(&["y", "x"]),
        );
        assert_eq!(
            problems,
            [
                "attribute `a` of concept `c`: meaning for code `x` is blank; say what it means",
                "attribute `a` of concept `c`: meaning for code `y` repeats the code; say what it means",
            ]
        );
    }

    #[test]
    fn meaning_problems_come_in_code_order() {
        let problems = meaning_problems(
            "c",
            "a",
            Some(&values(&[("b", " "), ("c", "C"), ("other", "other")])),
            &column(&["a", "b", "c"]),
        );
        assert_eq!(
            problems,
            [
                "attribute `a` of concept `c` has no meaning for code `a`",
                "attribute `a` of concept `c`: meaning for code `b` is blank; say what it means",
                "attribute `a` of concept `c`: meaning for code `c` repeats the code; say what it means",
            ]
        );
        assert_eq!(meaning_problems("c", "a", None, &column(&["z"])).len(), 1);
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
