//! What the model returns (spec 02, How, "What the model returns"): one JSON object per node.
//!
//! The reviewer's answer is read strictly into [`ReviewerAnswer`]. The four earlier answers
//! are read only for their names ([`read_names`]), through a plain `serde_json::Value`, so that
//! their error messages never quote the model's text (P1, AC7).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The reviewer's answer: the whole draft.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewerAnswer {
    /// The ontology's name.
    pub name: String,
    /// What the ontology covers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The concepts.
    pub concepts: Vec<Concept>,
    /// The relationships.
    pub relationships: Vec<Relationship>,
    /// The metrics.
    pub metrics: Vec<Metric>,
    /// The rules.
    pub rules: Vec<Rule>,
}

/// A concept, without `key`: the key comes from the DDL (02.14).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Concept {
    /// The concept's name.
    pub name: String,
    /// Its table, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table: Option<String>,
    /// A `key` the model wrote; accepted and ignored (02.14, P3).
    #[serde(default, skip_serializing)]
    pub key: Option<Value>,
    /// What it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Its attributes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attributes: Vec<Attribute>,
}

/// An attribute of a concept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attribute {
    /// The attribute's name.
    pub name: String,
    /// Its column in the concept's table.
    pub column: String,
    /// What it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Code values and their meanings (item 01, Decision 01.18).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub values: Option<BTreeMap<String, String>>,
}

/// A relationship between two concepts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Relationship {
    /// The relationship's name.
    pub name: String,
    /// The concept it starts from.
    pub from: String,
    /// The concept it points to.
    pub to: String,
    /// One of the four cardinalities of item 01.
    pub cardinality: String,
    /// The join columns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub join: Option<Vec<JoinPair>>,
    /// What it means.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// One pair of join columns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JoinPair {
    /// The column of the `from` concept's table.
    pub from: String,
    /// The column of the `to` concept's table.
    pub to: String,
}

/// A metric over a concept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Metric {
    /// The metric's name.
    pub name: String,
    /// The concept it aggregates.
    pub concept: String,
    /// One of the aggregations of item 01.
    pub aggregation: String,
    /// The measured column.
    pub measure: String,
    /// A SQLite expression selecting the rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
    /// Attribute names to group by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grain: Option<Vec<String>>,
    /// What it measures.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// A business rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// The rule's name.
    pub name: String,
    /// The rule in words.
    pub statement: String,
    /// A SQLite expression that holds when the rule does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub predicate: Option<String>,
    /// Further explanation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// The names an earlier node's answer gives: its entries' names and, for `concepts`, each
/// attribute with its concept's name and, where they are strings, its concept's table and its
/// own column (answer 11).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EarlierNames {
    /// The entries' names, in answer order.
    pub names: Vec<String>,
    /// For the `concepts` node: every attribute, in answer order.
    pub attributes: Vec<EarlierAttribute>,
}

/// An attribute of the `concepts` answer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EarlierAttribute {
    /// Its concept's name.
    pub concept: String,
    /// Its own name.
    pub name: String,
    /// Its concept's `table`, if a JSON string.
    pub table: Option<String>,
    /// Its `column`, if a JSON string.
    pub column: Option<String>,
}

/// Unwraps a reply that is one fenced code block, ```` ```json ```` or ```` ``` ````; any
/// other reply is returned unchanged (P3).
pub fn unwrap_fence(reply: &str) -> &str {
    let trimmed = reply.trim();
    let Some(rest) = trimmed.strip_prefix("```") else {
        return reply;
    };
    let Some(body) = rest.strip_suffix("```") else {
        return reply;
    };
    let Some((info, body)) = body.split_once('\n') else {
        return reply;
    };
    if !matches!(info.trim(), "" | "json") || body.contains("```") {
        return reply;
    }
    body
}

/// Reads the reviewer's answer strictly.
///
/// # Errors
///
/// serde_json's message, which may quote the answer: it is the model's own text (AC7).
pub fn read_reviewer(reply: &str) -> Result<ReviewerAnswer, String> {
    serde_json::from_str(unwrap_fence(reply))
        .map_err(|e| format!("the answer is not JSON of the reviewer's shape: {e}"))
}

/// One item of the `concepts` answer, as P8 compares it.
struct Item<'a> {
    name: &'a str,
    table: Option<&'a str>,
    attributes: Vec<&'a str>,
}

/// Reads an earlier node's answer for its names: a JSON object holding the array named after
/// the node, each item an object with a string `name`; in `concepts`, an item's `attributes`,
/// if present, an array of objects each with a string `name`.
///
/// A `concepts` answer that reads is then checked for repeats (P8): the errors come second in
/// the result, in the order of the walk, and are empty for the other nodes.
///
/// # Errors
///
/// A shape error. Every message names only the keys ontoform expects and item numbers, never
/// the model's text (P1).
pub fn read_names(node: &str, reply: &str) -> Result<(EarlierNames, Vec<String>), String> {
    let value: Value = serde_json::from_str(unwrap_fence(reply)).map_err(|e| e.to_string())?;
    let object = value
        .as_object()
        .ok_or_else(|| "the answer is not a JSON object".to_owned())?;
    let entries = object
        .get(node)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("the answer has no array \"{node}\""))?;
    let mut names = EarlierNames::default();
    let mut items: Vec<Item> = Vec::new();
    for (index, item) in entries.iter().enumerate() {
        let n = index + 1;
        let item = item
            .as_object()
            .ok_or_else(|| format!("item {n} of \"{node}\" is not an object"))?;
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("item {n} of \"{node}\" has no string \"name\""))?;
        names.names.push(name.to_owned());
        if node != "concepts" {
            continue;
        }
        let mut read = Item {
            name,
            table: item.get("table").and_then(Value::as_str),
            attributes: Vec::new(),
        };
        if let Some(attributes) = item.get("attributes") {
            let attributes = attributes.as_array().ok_or_else(|| {
                format!("item {n} of \"{node}\" has \"attributes\" that is not an array")
            })?;
            for (a, attribute) in attributes.iter().enumerate() {
                let a = a + 1;
                let attribute = attribute.as_object().ok_or_else(|| {
                    format!("item {n} of \"{node}\" has attribute {a} that is not an object")
                })?;
                let attribute_name =
                    attribute
                        .get("name")
                        .and_then(Value::as_str)
                        .ok_or_else(|| {
                            format!(
                                "item {n} of \"{node}\" has attribute {a} with no string \"name\""
                            )
                        })?;
                names.attributes.push(EarlierAttribute {
                    concept: name.to_owned(),
                    name: attribute_name.to_owned(),
                    table: read.table.map(str::to_owned),
                    column: attribute
                        .get("column")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                });
                read.attributes.push(attribute_name);
            }
        }
        items.push(read);
    }
    let repeats = repeats(&items);
    Ok((names, repeats))
}

/// P8 over the items of a `concepts` answer, walking the items in order and, for each, first
/// its name and then its attributes in order: (b) an item named like an earlier one but with
/// another table (ASCII case ignored; two items without a string `table` have the same
/// table), and (a) an attribute named like an earlier attribute of an item with the same name.
fn repeats(items: &[Item]) -> Vec<String> {
    let same_table = |x: Option<&str>, y: Option<&str>| match (x, y) {
        (Some(x), Some(y)) => x.eq_ignore_ascii_case(y),
        (None, None) => true,
        _ => false,
    };
    let mut errors = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let n = index + 1;
        if let Some(m) = items[..index].iter().position(|e| e.name == item.name) {
            if !same_table(items[m].table, item.table) {
                errors.push(format!(
                    "item {n} of \"concepts\" has the same name as item {} but another table",
                    m + 1
                ));
            }
        }
        for (a, attribute) in item.attributes.iter().enumerate() {
            let first = items[..=index]
                .iter()
                .enumerate()
                .filter(|(_, e)| e.name == item.name)
                .find_map(|(m, e)| {
                    let before = if m == index { a } else { e.attributes.len() };
                    e.attributes[..before]
                        .iter()
                        .position(|x| x == attribute)
                        .map(|j| (m + 1, j + 1))
                });
            if let Some((m, j)) = first {
                errors.push(format!(
                    "item {n} of \"concepts\" has attribute {} with the same name as attribute \
                     {j} of item {m}",
                    a + 1
                ));
            }
        }
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fences_are_unwrapped_once() {
        assert_eq!(unwrap_fence("```json\n{\"a\": 1}\n```"), "{\"a\": 1}\n");
        assert_eq!(unwrap_fence("  ```\n{}\n```\n"), "{}\n");
        assert_eq!(unwrap_fence("{}"), "{}");
        assert_eq!(unwrap_fence("```sql\nx\n```"), "```sql\nx\n```");
        let two = "```\n{}\n```\n```\n{}\n```";
        assert_eq!(unwrap_fence(two), two);
    }

    #[test]
    fn names_and_shape_errors() {
        let (names, repeats) = read_names(
            "concepts",
            r#"{"concepts": [{"name": "a", "attributes": [{"name": "x"}]}, {"name": "b"}]}"#,
        )
        .unwrap();
        assert!(repeats.is_empty());
        assert_eq!(names.names, ["a", "b"]);
        assert_eq!(
            names.attributes,
            [EarlierAttribute {
                concept: "a".into(),
                name: "x".into(),
                table: None,
                column: None,
            }]
        );
        let (names, _) = read_names(
            "concepts",
            r#"{"concepts": [{"name": "a", "table": "T", "attributes": [{"name": "x", "column": "C"}, {"name": "y", "column": 1}]}]}"#,
        )
        .unwrap();
        assert_eq!(names.attributes[0].table.as_deref(), Some("T"));
        assert_eq!(names.attributes[0].column.as_deref(), Some("C"));
        assert_eq!(names.attributes[1].column, None);
        let error = |node: &str, text: &str| read_names(node, text).unwrap_err();
        assert_eq!(
            error("metrics", r#"{"metrics": [{"label": "zq"}]}"#),
            "item 1 of \"metrics\" has no string \"name\""
        );
        assert_eq!(
            error(
                "concepts",
                r#"{"concepts": [{"name": "a"}, {"name": "b", "attributes": [{"nom": "zq"}]}]}"#
            ),
            "item 2 of \"concepts\" has attribute 1 with no string \"name\""
        );
        assert_eq!(error("rules", "[]"), "the answer is not a JSON object");
        assert_eq!(
            error("rules", r#"{"rulez": []}"#),
            "the answer has no array \"rules\""
        );
        let syntax = error("rules", "zq-probe {");
        assert!(!syntax.contains("zq"), "{syntax}");
    }

    #[test]
    fn repeats_are_found_in_walk_order() {
        let repeats = |text: &str| read_names("concepts", text).unwrap().1;
        assert_eq!(
            repeats(
                r#"{"concepts": [
                {"name": "a", "table": "T", "attributes": [{"name": "x"}, {"name": "x"}]},
                {"name": "a", "table": "U", "attributes": [{"name": "y"}, {"name": "x"}]},
                {"name": "a", "table": "t"}]}"#
            ),
            [
                "item 1 of \"concepts\" has attribute 2 with the same name as attribute 1 of item 1",
                "item 2 of \"concepts\" has the same name as item 1 but another table",
                "item 2 of \"concepts\" has attribute 2 with the same name as attribute 1 of item 1",
            ]
        );
        assert!(
            repeats(r#"{"concepts": [{"name": "a"}, {"name": "a", "table": null}]}"#).is_empty()
        );
        assert_eq!(
            read_names("metrics", r#"{"metrics": [{"name": "m"}, {"name": "m"}]}"#)
                .unwrap()
                .1
                .len(),
            0
        );
    }

    #[test]
    fn reviewer_reads_strictly_and_ignores_key() {
        let answer = read_reviewer(
            r#"{"name": "n", "concepts": [{"name": "c", "table": "T", "key": ["X"]}], "relationships": [], "metrics": [], "rules": []}"#,
        )
        .unwrap();
        assert_eq!(answer.concepts[0].table.as_deref(), Some("T"));
        assert!(read_reviewer(
            r#"{"name": "n", "concepts": [{"name": "c", "colour": 1}], "relationships": [], "metrics": [], "rules": []}"#
        )
        .is_err());
    }
}
