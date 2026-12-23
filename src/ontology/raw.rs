//! The serde shape of `ontology.toml`, with spans, and its conversion to the public model.

use std::collections::BTreeMap;

use serde::Deserialize;
use toml::Spanned;

use super::model::{
    Attribute, Concept, JoinPair, Located, Metric, Ontology, Relationship, Rule, Values,
};
use super::pos::LineIndex;

/// Pass 1: only `format`, every other key ignored (AC8).
#[derive(Debug, Deserialize)]
pub(crate) struct FormatProbe {
    pub(crate) format: Option<Spanned<toml::Value>>,
}

/// Pass 2: the whole file of format 1.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawFile {
    format: Option<Spanned<toml::Value>>,
    name: Option<Spanned<String>>,
    base_iri: Option<String>,
    description: Option<String>,
    #[serde(default)]
    concepts: Vec<Spanned<RawConcept>>,
    #[serde(default)]
    relationships: Vec<Spanned<RawRelationship>>,
    #[serde(default)]
    metrics: Vec<Spanned<RawMetric>>,
    #[serde(default)]
    rules: Vec<Spanned<RawRule>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConcept {
    name: Spanned<String>,
    table: Option<Spanned<String>>,
    key: Option<Spanned<Vec<String>>>,
    description: Option<String>,
    renamed_from: Option<String>,
    #[serde(default)]
    attributes: Vec<Spanned<RawAttribute>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAttribute {
    name: Spanned<String>,
    column: Spanned<String>,
    values: Option<Spanned<toml::Value>>,
    description: Option<String>,
    renamed_from: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRelationship {
    name: Spanned<String>,
    from: Spanned<String>,
    to: Spanned<String>,
    cardinality: Spanned<String>,
    #[serde(default)]
    join: Vec<Spanned<RawJoinPair>>,
    description: Option<String>,
    renamed_from: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawJoinPair {
    from: Spanned<String>,
    to: Spanned<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMetric {
    name: Spanned<String>,
    concept: Spanned<String>,
    aggregation: Spanned<String>,
    measure: Spanned<String>,
    filter: Option<Spanned<String>>,
    grain: Option<Vec<Spanned<String>>>,
    description: Option<String>,
    renamed_from: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRule {
    name: Spanned<String>,
    statement: String,
    predicate: Option<Spanned<String>>,
    description: Option<String>,
    renamed_from: Option<String>,
}

/// Converts spans to positions while moving the raw values into the model.
struct Convert<'a> {
    index: LineIndex<'a>,
}

impl Convert<'_> {
    fn located<T>(&self, spanned: Spanned<T>) -> Located<T> {
        let pos = self.index.span_start(&spanned.span());
        Located {
            value: spanned.into_inner(),
            pos,
        }
    }

    fn file(&self, raw: RawFile) -> Ontology {
        Ontology {
            format: raw
                .format
                .map(|format| self.index.span_start(&format.span())),
            name: raw.name.map(|name| self.located(name)),
            base_iri: raw.base_iri,
            description: raw.description,
            concepts: raw.concepts.into_iter().map(|c| self.concept(c)).collect(),
            relationships: raw
                .relationships
                .into_iter()
                .map(|r| self.relationship(r))
                .collect(),
            metrics: raw.metrics.into_iter().map(|m| self.metric(m)).collect(),
            rules: raw.rules.into_iter().map(|r| self.rule(r)).collect(),
        }
    }

    fn concept(&self, spanned: Spanned<RawConcept>) -> Concept {
        let pos = self.index.span_start(&spanned.span());
        let raw = spanned.into_inner();
        Concept {
            name: self.located(raw.name),
            table: raw.table.map(|t| self.located(t)),
            key: raw.key.map(|k| self.located(k)),
            description: raw.description,
            renamed_from: raw.renamed_from,
            attributes: raw
                .attributes
                .into_iter()
                .map(|a| self.attribute(a))
                .collect(),
            pos,
        }
    }

    fn attribute(&self, spanned: Spanned<RawAttribute>) -> Attribute {
        let pos = self.index.span_start(&spanned.span());
        let raw = spanned.into_inner();
        Attribute {
            name: self.located(raw.name),
            column: self.located(raw.column),
            values: raw.values.map(|v| {
                let located = self.located(v);
                Located {
                    value: values(located.value),
                    pos: located.pos,
                }
            }),
            description: raw.description,
            renamed_from: raw.renamed_from,
            pos,
        }
    }

    fn relationship(&self, spanned: Spanned<RawRelationship>) -> Relationship {
        let pos = self.index.span_start(&spanned.span());
        let raw = spanned.into_inner();
        Relationship {
            name: self.located(raw.name),
            from: self.located(raw.from),
            to: self.located(raw.to),
            cardinality: self.located(raw.cardinality),
            join: raw
                .join
                .into_iter()
                .map(|pair| {
                    let pos = self.index.span_start(&pair.span());
                    let pair = pair.into_inner();
                    Located {
                        value: JoinPair {
                            from: self.located(pair.from),
                            to: self.located(pair.to),
                        },
                        pos,
                    }
                })
                .collect(),
            description: raw.description,
            renamed_from: raw.renamed_from,
            pos,
        }
    }

    fn metric(&self, spanned: Spanned<RawMetric>) -> Metric {
        let pos = self.index.span_start(&spanned.span());
        let raw = spanned.into_inner();
        Metric {
            name: self.located(raw.name),
            concept: self.located(raw.concept),
            aggregation: self.located(raw.aggregation),
            measure: self.located(raw.measure),
            filter: raw.filter.map(|f| self.located(f)),
            grain: raw
                .grain
                .map(|grain| grain.into_iter().map(|g| self.located(g)).collect()),
            description: raw.description,
            renamed_from: raw.renamed_from,
            pos,
        }
    }

    fn rule(&self, spanned: Spanned<RawRule>) -> Rule {
        let pos = self.index.span_start(&spanned.span());
        let raw = spanned.into_inner();
        Rule {
            name: self.located(raw.name),
            statement: raw.statement,
            predicate: raw.predicate.map(|p| self.located(p)),
            description: raw.description,
            renamed_from: raw.renamed_from,
            pos,
        }
    }
}

/// Converts a deserialized file into the model, with positions taken from `source`.
pub(crate) fn into_model(source: &str, raw: RawFile) -> Ontology {
    Convert {
        index: LineIndex::new(source),
    }
    .file(raw)
}

/// Reads an attribute's `values` (01.18, 01.19, 01.20).
fn values(value: toml::Value) -> Values {
    let toml::Value::Table(table) = value else {
        return Values::Malformed(format!("`values` is a {}, not a table", value.type_str()));
    };
    if table.is_empty() {
        return Values::Malformed("`values` is an empty table".to_owned());
    }
    // Sorted, so the reported problem does not depend on the TOML map's order.
    let sorted: BTreeMap<String, toml::Value> = table.into_iter().collect();
    let mut map = BTreeMap::new();
    for (key, meaning) in sorted {
        if key.is_empty() {
            return Values::Malformed("`values` has an empty key".to_owned());
        }
        let toml::Value::String(meaning) = meaning else {
            return Values::Malformed(format!(
                "the meaning of `{key}` is a {}, not a string",
                meaning.type_str()
            ));
        };
        if meaning.is_empty() {
            return Values::Malformed(format!("the meaning of `{key}` is empty"));
        }
        map.insert(key, meaning);
    }
    Values::Map(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Values {
        let table: toml::Table = toml::from_str(&format!("v = {text}")).unwrap();
        values(table["v"].clone())
    }

    #[test]
    fn well_formed_values_are_a_map() {
        let Values::Map(map) = read(r#"{ AG = "Agent", PH = "Policyholder" }"#) else {
            panic!("expected a map");
        };
        assert_eq!(map["AG"], "Agent");
        assert_eq!(map.len(), 2);
    }

    #[test]
    fn malformed_values_keep_a_reason() {
        for text in [
            r#""AG""#,
            "{}",
            r#"{ AG = 1 }"#,
            r#"{ AG = "" }"#,
            r#"{ "" = "Nothing" }"#,
            r#"[ "AG" ]"#,
        ] {
            assert!(
                matches!(read(text), Values::Malformed(_)),
                "{text} should be malformed"
            );
        }
    }
}
