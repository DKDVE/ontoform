//! The four tools (spec 04, Decision 04.1; plan, Design, Tools): their input schemas, the
//! checks on their arguments and their JSON outputs.
//!
//! Every output is compact JSON serialized from structs (field order is the struct's) and
//! `BTreeMap`s, so the same request gives the same bytes (AC7).

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::ontology::{Cardinality, Concept, Relationship, Values};

use super::error::CallError;
use super::index::Index;
use super::paths::{shortest_paths, Paths, Step};
use super::search::{search, words, Matched};

/// A tool as `tools/list` describes it.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolSpec {
    /// The tool's name.
    pub name: &'static str,
    /// What it does and what it returns.
    pub description: &'static str,
    /// The JSON Schema of its arguments.
    pub input_schema: Value,
}

/// The result of a tool call: one text item, and whether it reports an error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolOutput {
    /// Compact JSON on success; one or more sentences naming the problem on error.
    pub text: String,
    /// `true` for an `isError` result.
    pub is_error: bool,
}

impl ToolOutput {
    fn error(text: String) -> ToolOutput {
        ToolOutput {
            text,
            is_error: true,
        }
    }
}

const SEARCH_CONCEPTS: &str = "search_concepts";
const GET_CONCEPT: &str = "get_concept";
const EXPLAIN_METRIC: &str = "explain_metric";
const JOIN_PATH: &str = "join_path";

/// The four tools, in a fixed order.
pub fn tool_specs() -> Vec<ToolSpec> {
    vec![
        ToolSpec {
            name: SEARCH_CONCEPTS,
            description: "Find concepts of the business ontology by name or by the meaning of \
                a coded value. Case is ignored and whole words are matched: the query's words must \
                occur, in order and next to each other, in a concept's name or in the meaning of \
                one of its attributes' coded values. Returns JSON {\"query\", \"results\": \
                [{\"concept\", \"matched\": \"name\" | \"value\", \"values\": [{\"attribute\", \
                \"code\", \"meaning\"}]}], \"truncated\"}: concepts matched by name first, then \
                those matched only through a value meaning, each group sorted by name; \"values\" \
                lists the coded values whose meaning matched. At most 25 results; \"truncated\" is \
                true when there were more.",
            input_schema: schema(&[("query", "Words to look for, such as \"agent\".")]),
        },
        ToolSpec {
            name: GET_CONCEPT,
            description: "Get one concept by its exact name (case included): its table, key \
                columns, attributes with their columns and coded values (each code with its \
                meaning), the relationships it takes part in and the metrics defined on it. \
                Returns JSON {\"name\", \"description\"?, \"table\"?, \"key\"?, \"attributes\": \
                [{\"name\", \"column\", \"description\"?, \"values\"?: {code: meaning}}], \
                \"relationships\": [{\"name\", \"from\", \"to\", \"cardinality\", \
                \"description\"?}], \"metrics\": [name]}. A concept without a table is abstract.",
            input_schema: schema(&[("name", "The concept's exact name.")]),
        },
        ToolSpec {
            name: EXPLAIN_METRIC,
            description: "Explain one metric by its exact name (case included), as the ontology \
                defines it: the concept and table it is computed on, the aggregation, the measured \
                column, the filter as a SQLite boolean expression over the table's columns, and \
                the attributes it is grouped by. Returns JSON {\"name\", \"description\"?, \
                \"concept\", \"table\", \"aggregation\", \"measure\", \"filter\"?, \"grain\": \
                [{\"attribute\", \"column\"}]}. No SQL is generated.",
            input_schema: schema(&[("name", "The metric's exact name.")]),
        },
        ToolSpec {
            name: JOIN_PATH,
            description: "Find how to join two concepts, given by exact names (case included): \
                every shortest chain of relationships between them, walked in either direction, \
                at most 5, ordered by the concepts along the path and then by relationship names. \
                Returns JSON {\"from\", \"to\", \"paths\": [{\"steps\": [{\"relationship\", \
                \"from\", \"from_table\"?, \"to\", \"to_table\"?, \"direction\": \"forward\" | \
                \"backward\", \"cardinality\", \"join\": [{\"from\", \"to\"}], \
                \"foreign_key\"?: \"from\" | \"to\" | \"unknown\", \"description\"?}]}], \
                \"truncated\"}. Each step is given in the walking direction: \"join\" pairs a \
                column of from_table with one of to_table. \"foreign_key\" says which side holds \
                the foreign key; it is inferred from the ontology's keys (the side whose join \
                columns are exactly its concept's key is the referenced one), not read from the \
                database, and is absent when the step has no join columns. A concept to itself is \
                one path with no steps.",
            input_schema: schema(&[
                ("from", "The exact name of the concept to start from."),
                ("to", "The exact name of the concept to reach."),
            ]),
        },
    ]
}

/// An input schema: every field a required string, no other field.
///
/// The listing golden (`tests/fixtures/serve/listing/tools.json`) has these keys sorted, as
/// serde_json writes them while no dependency turns on its `preserve_order` feature; if one
/// ever does, that golden changes.
fn schema(fields: &[(&str, &str)]) -> Value {
    let mut properties = Map::new();
    for (name, description) in fields {
        properties.insert(
            (*name).to_string(),
            json!({ "type": "string", "description": description }),
        );
    }
    let required: Vec<&str> = fields.iter().map(|(name, _)| *name).collect();
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

/// Calls the tool `name` with `arguments` (an absent `arguments` is an empty map).
///
/// # Errors
///
/// [`CallError::UnknownTool`] if no tool is called `name`. Every other problem, bad arguments
/// included, is a [`ToolOutput`] with `is_error` set.
pub fn call_tool(
    index: &Index,
    name: &str,
    arguments: &Map<String, Value>,
) -> Result<ToolOutput, CallError> {
    let output = match name {
        SEARCH_CONCEPTS => with_arguments(name, &["query"], arguments, |a| {
            search_concepts(index, a[0])
        }),
        GET_CONCEPT => with_arguments(name, &["name"], arguments, |a| get_concept(index, a[0])),
        EXPLAIN_METRIC => {
            with_arguments(name, &["name"], arguments, |a| explain_metric(index, a[0]))
        }
        JOIN_PATH => with_arguments(name, &["from", "to"], arguments, |a| {
            join_path(index, a[0], a[1])
        }),
        _ => return Err(CallError::UnknownTool(name.to_string())),
    };
    Ok(output)
}

/// Checks `arguments` against the tool's string `fields` and runs `run` on their values.
///
/// With several wrong fields the text names the first: missing or non-string fields in
/// `fields`' order, then extra fields in byte order.
fn with_arguments(
    tool: &str,
    fields: &[&str],
    arguments: &Map<String, Value>,
    run: impl FnOnce(&[&str]) -> Result<String, String>,
) -> ToolOutput {
    let mut values = Vec::with_capacity(fields.len());
    for field in fields {
        match arguments.get(*field) {
            Some(Value::String(value)) => values.push(value.as_str()),
            _ => return ToolOutput::error(format!("{tool} needs a string field `{field}`")),
        }
    }
    let extra: BTreeSet<&str> = arguments
        .keys()
        .map(String::as_str)
        .filter(|key| !fields.contains(key))
        .collect();
    if let Some(key) = extra.first() {
        return ToolOutput::error(format!("{tool} has no field `{key}`"));
    }
    match run(&values) {
        Ok(text) => ToolOutput {
            text,
            is_error: false,
        },
        Err(text) => ToolOutput::error(text),
    }
}

/// Compact JSON of `value`; a failure (none is expected) becomes the error text.
fn to_json(value: &impl Serialize) -> Result<String, String> {
    serde_json::to_string(value).map_err(|e| format!("could not write the result: {e}"))
}

// --- search_concepts ---

#[derive(Serialize)]
struct SearchOut<'a> {
    query: &'a str,
    results: Vec<SearchResultOut<'a>>,
    truncated: bool,
}

#[derive(Serialize)]
struct SearchResultOut<'a> {
    concept: &'a str,
    matched: &'static str,
    values: Vec<ValueOut<'a>>,
}

#[derive(Serialize)]
struct ValueOut<'a> {
    attribute: &'a str,
    code: &'a str,
    meaning: &'a str,
}

fn search_concepts(index: &Index, query: &str) -> Result<String, String> {
    let query_words = words(query);
    if query.is_empty() {
        return Err("the query is empty".to_string());
    }
    if query_words.is_empty() {
        return Err(format!("the query `{query}` has no words"));
    }
    let (hits, truncated) = search(index, &query_words);
    let results = hits
        .into_iter()
        .map(|hit| SearchResultOut {
            concept: hit.concept,
            matched: match hit.matched {
                Matched::Name => "name",
                Matched::Value => "value",
            },
            values: hit
                .values
                .into_iter()
                .map(|v| ValueOut {
                    attribute: v.attribute,
                    code: v.code,
                    meaning: v.meaning,
                })
                .collect(),
        })
        .collect();
    to_json(&SearchOut {
        query,
        results,
        truncated,
    })
}

// --- get_concept ---

#[derive(Serialize)]
struct ConceptOut<'a> {
    name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    table: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<&'a [String]>,
    attributes: Vec<AttributeOut<'a>>,
    relationships: Vec<RelationshipOut<'a>>,
    metrics: Vec<&'a str>,
}

#[derive(Serialize)]
struct AttributeOut<'a> {
    name: &'a str,
    column: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    values: Option<&'a BTreeMap<String, String>>,
}

#[derive(Serialize)]
struct RelationshipOut<'a> {
    name: &'a str,
    from: &'a str,
    to: &'a str,
    cardinality: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<&'a str>,
}

/// The sentence for a concept name with no exact match (D1).
fn no_concept(index: &Index, name: &str) -> String {
    let candidates = index.concept_candidates(name);
    if candidates.is_empty() {
        format!(
            "no concept named `{name}`; search_concepts finds concepts by name or by the \
             meaning of a coded value"
        )
    } else {
        format!(
            "no concept named `{name}`; names that match if case is ignored: {}",
            quoted(&candidates)
        )
    }
}

/// `` `a`, `b` ``.
fn quoted(names: &[&str]) -> String {
    names
        .iter()
        .map(|n| format!("`{n}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn get_concept(index: &Index, name: &str) -> Result<String, String> {
    let Some(concept) = index.concept(name) else {
        return Err(no_concept(index, name));
    };
    let ontology = index.ontology();
    let attributes = concept
        .attributes
        .iter()
        .map(|a| AttributeOut {
            name: &a.name.value,
            column: &a.column.value,
            description: a.description.as_deref(),
            // A malformed `values` is an error, so `serve` refuses to start (AC3).
            values: match a.values.as_ref().map(|v| &v.value) {
                Some(Values::Map(map)) => Some(map),
                _ => None,
            },
        })
        .collect();
    let relationships = ontology
        .relationships
        .iter()
        .filter(|r| r.from.value == name || r.to.value == name)
        .map(|r| RelationshipOut {
            name: &r.name.value,
            from: &r.from.value,
            to: &r.to.value,
            cardinality: &r.cardinality.value,
            description: r.description.as_deref(),
        })
        .collect();
    let metrics = ontology
        .metrics
        .iter()
        .filter(|m| m.concept.value == name)
        .map(|m| m.name.value.as_str())
        .collect();
    to_json(&ConceptOut {
        name: &concept.name.value,
        description: concept.description.as_deref(),
        table: concept.table.as_ref().map(|t| t.value.as_str()),
        key: concept.key.as_ref().map(|k| k.value.as_slice()),
        attributes,
        relationships,
        metrics,
    })
}

// --- explain_metric ---

#[derive(Serialize)]
struct MetricOut<'a> {
    name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<&'a str>,
    concept: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    table: Option<&'a str>,
    aggregation: &'a str,
    measure: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    filter: Option<&'a str>,
    grain: Vec<GrainOut<'a>>,
}

#[derive(Serialize)]
struct GrainOut<'a> {
    attribute: &'a str,
    column: &'a str,
}

fn explain_metric(index: &Index, name: &str) -> Result<String, String> {
    let Some(metric) = index.metric(name) else {
        let candidates = index.metric_candidates(name);
        return Err(if candidates.is_empty() {
            format!(
                "no metric named `{name}`; search_concepts finds concepts by name or by the \
                 meaning of a coded value, and get_concept lists each concept's metrics"
            )
        } else {
            format!(
                "no metric named `{name}`; names that match if case is ignored: {}",
                quoted(&candidates)
            )
        });
    };
    let concept = index.concept(&metric.concept.value);
    // An unknown grain attribute (`unknown-grain`) or concept (`unknown-concept`) is an error,
    // so `serve` refuses to start (AC3); every grain entry has its attribute here.
    let grain = metric
        .grain
        .iter()
        .flatten()
        .filter_map(|g| {
            let attribute = concept?
                .attributes
                .iter()
                .find(|a| a.name.value == g.value)?;
            Some(GrainOut {
                attribute: &attribute.name.value,
                column: &attribute.column.value,
            })
        })
        .collect();
    to_json(&MetricOut {
        name: &metric.name.value,
        description: metric.description.as_deref(),
        concept: &metric.concept.value,
        // Always present after `check`: a metric on an abstract concept is an error.
        table: concept.and_then(|c| c.table.as_ref().map(|t| t.value.as_str())),
        aggregation: &metric.aggregation.value,
        measure: &metric.measure.value,
        filter: metric.filter.as_ref().map(|f| f.value.as_str()),
        grain,
    })
}

// --- join_path ---

#[derive(Serialize)]
struct JoinOut<'a> {
    from: &'a str,
    to: &'a str,
    paths: Vec<PathOut<'a>>,
    truncated: bool,
}

#[derive(Serialize)]
struct PathOut<'a> {
    steps: Vec<StepOut<'a>>,
}

#[derive(Serialize)]
struct StepOut<'a> {
    relationship: &'a str,
    from: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    from_table: Option<&'a str>,
    to: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    to_table: Option<&'a str>,
    direction: &'static str,
    cardinality: &'a str,
    join: Vec<PairOut<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    foreign_key: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<&'a str>,
}

#[derive(Serialize)]
struct PairOut<'a> {
    from: &'a str,
    to: &'a str,
}

fn join_path(index: &Index, from: &str, to: &str) -> Result<String, String> {
    let mut missing = Vec::new();
    if index.concept(from).is_none() {
        missing.push(from);
    }
    if index.concept(to).is_none() && to != from {
        missing.push(to);
    }
    if !missing.is_empty() {
        let sentences: Vec<String> = missing
            .iter()
            .map(|name| format!("{}.", no_concept(index, name)))
            .collect();
        return Err(sentences.join(" "));
    }
    let (paths, truncated) = match shortest_paths(index, from, to) {
        Paths::None => {
            return Err(format!(
                "no path between `{from}` and `{to}`: no chain of relationships links them"
            ))
        }
        Paths::Found(paths, truncated) => (paths, truncated),
    };
    // Every step's relationship index comes from the index itself; a missing one is a bug,
    // reported as an error rather than as a shorter path.
    let paths = paths
        .iter()
        .map(|steps| {
            steps
                .iter()
                .map(|s| step_out(index, *s))
                .collect::<Option<Vec<_>>>()
                .map(|steps| PathOut { steps })
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| "internal: a relationship index is out of range".to_string())?;
    to_json(&JoinOut {
        from,
        to,
        paths,
        truncated,
    })
}

/// A step in the walking direction (D2).
fn step_out(index: &Index, step: Step) -> Option<StepOut<'_>> {
    let r: &Relationship = index.relationship(step.relationship)?;
    let (from, to) = if step.forward {
        (&r.from.value, &r.to.value)
    } else {
        (&r.to.value, &r.from.value)
    };
    let from_concept = index.concept(from);
    let to_concept = index.concept(to);
    let join: Vec<PairOut> = r
        .join
        .iter()
        .map(|pair| {
            let (a, b) = (&pair.value.from.value, &pair.value.to.value);
            if step.forward {
                PairOut { from: a, to: b }
            } else {
                PairOut { from: b, to: a }
            }
        })
        .collect();
    let cardinality = if step.forward {
        r.cardinality.value.as_str()
    } else {
        match Cardinality::parse(&r.cardinality.value) {
            Some(Cardinality::OneToMany) => Cardinality::ManyToOne.as_str(),
            Some(Cardinality::ManyToOne) => Cardinality::OneToMany.as_str(),
            // one-to-one and many-to-many read the same backwards; an invalid cardinality is
            // an error, so `serve` refuses to start (AC3).
            _ => r.cardinality.value.as_str(),
        }
    };
    let foreign_key = foreign_key(from_concept, to_concept, &join);
    Some(StepOut {
        relationship: &r.name.value,
        from,
        from_table: table(from_concept),
        to,
        to_table: table(to_concept),
        direction: if step.forward { "forward" } else { "backward" },
        cardinality,
        join,
        foreign_key,
        description: r.description.as_deref(),
    })
}

fn table(concept: Option<&Concept>) -> Option<&str> {
    concept.and_then(|c| c.table.as_ref().map(|t| t.value.as_str()))
}

/// D2's rule: the side whose join columns are, as a set, exactly its concept's key is the
/// referenced side and the other holds the foreign key; `unknown` when both or neither side
/// match or an end has no table; no answer when there are no join pairs.
fn foreign_key(
    from: Option<&Concept>,
    to: Option<&Concept>,
    join: &[PairOut],
) -> Option<&'static str> {
    if join.is_empty() {
        return None;
    }
    let is_key = |concept: Option<&Concept>, columns: BTreeSet<&str>| -> Option<bool> {
        let concept = concept?;
        concept.table.as_ref()?;
        Some(concept.key.as_ref().is_some_and(|key| {
            key.value
                .iter()
                .map(String::as_str)
                .collect::<BTreeSet<_>>()
                == columns
        }))
    };
    let from_is_key = is_key(from, join.iter().map(|p| p.from).collect());
    let to_is_key = is_key(to, join.iter().map(|p| p.to).collect());
    Some(match (from_is_key, to_is_key) {
        (Some(false), Some(true)) => "from",
        (Some(true), Some(false)) => "to",
        _ => "unknown",
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::serve::index::tests::index_of;

    const FILE: &str = r#"format = 1
name = "t"

[[concepts]]
name = "claim"
table = "Claim"
key = ["Claim_Id"]

[[concepts.attributes]]
name = "status"
column = "Status"
values = { O = "Open", C = "Closed" }

[[concepts.attributes]]
name = "note"
column = "Note"

[[concepts]]
name = "Claim"
table = "Claim2"
key = ["Id"]

[[concepts]]
name = "cover"
table = "Cover"
key = ["Claim_Id", "Line"]

[[concepts]]
name = "party"

[[concepts]]
name = "lonely"
table = "Lonely"
key = ["Id"]

[[relationships]]
name = "cover_claim"
from = "cover"
to = "claim"
cardinality = "many-to-one"
join = [{ from = "Claim_Id", to = "Claim_Id" }]

[[relationships]]
name = "claim_party"
from = "claim"
to = "party"
cardinality = "one-to-many"

[[metrics]]
name = "open_claims"
concept = "claim"
aggregation = "count"
measure = "Claim_Id"
filter = "Status = 'O'"
grain = ["status"]
"#;

    fn call(name: &str, arguments: Value) -> ToolOutput {
        let index = index_of(FILE);
        let Value::Object(map) = arguments else {
            panic!("arguments must be an object")
        };
        call_tool(&index, name, &map).unwrap()
    }

    fn ok(output: ToolOutput) -> Value {
        assert!(!output.is_error, "{}", output.text);
        serde_json::from_str(&output.text).unwrap()
    }

    fn err(output: ToolOutput) -> String {
        assert!(output.is_error, "{}", output.text);
        output.text
    }

    #[test]
    fn lists_four_tools_in_order() {
        let names: Vec<&str> = tool_specs().iter().map(|t| t.name).collect();
        assert_eq!(
            names,
            vec![
                "search_concepts",
                "get_concept",
                "explain_metric",
                "join_path"
            ]
        );
        for spec in tool_specs() {
            assert_eq!(spec.input_schema["additionalProperties"], json!(false));
        }
    }

    #[test]
    fn unknown_tool_is_a_call_error() {
        let index = index_of(FILE);
        assert_eq!(
            call_tool(&index, "drop_table", &Map::new()),
            Err(CallError::UnknownTool("drop_table".into()))
        );
    }

    #[test]
    fn bad_arguments_name_the_field() {
        assert_eq!(
            err(call("search_concepts", json!({}))),
            "search_concepts needs a string field `query`"
        );
        assert_eq!(
            err(call("get_concept", json!({ "name": 3 }))),
            "get_concept needs a string field `name`"
        );
        assert_eq!(
            err(call(
                "get_concept",
                json!({ "name": "claim", "zz": 1, "aa": 1 })
            )),
            "get_concept has no field `aa`"
        );
        // Missing fields in schema order come before extra fields.
        assert_eq!(
            err(call("join_path", json!({ "a": 1, "to": 5 }))),
            "join_path needs a string field `from`"
        );
        assert_eq!(
            err(call("join_path", json!({ "from": "claim", "a": 1 }))),
            "join_path needs a string field `to`"
        );
        // No `arguments` at all reaches `call_tool` as an empty map.
        assert_eq!(
            err(call("explain_metric", json!({}))),
            "explain_metric needs a string field `name`"
        );
    }

    #[test]
    fn empty_and_wordless_queries() {
        assert_eq!(
            err(call("search_concepts", json!({ "query": "" }))),
            "the query is empty"
        );
        assert_eq!(
            err(call("search_concepts", json!({ "query": " _-" }))),
            "the query ` _-` has no words"
        );
    }

    #[test]
    fn search_reports_matches() {
        let out = ok(call("search_concepts", json!({ "query": "closed" })));
        assert_eq!(
            out,
            json!({
                "query": "closed",
                "results": [{ "concept": "claim", "matched": "value",
                    "values": [{ "attribute": "status", "code": "C", "meaning": "Closed" }] }],
                "truncated": false
            })
        );
    }

    #[test]
    fn get_concept_returns_values_and_links() {
        let out = ok(call("get_concept", json!({ "name": "claim" })));
        assert_eq!(out["table"], json!("Claim"));
        assert_eq!(
            out["attributes"][0]["values"],
            json!({ "C": "Closed", "O": "Open" })
        );
        assert!(out["attributes"][1].get("values").is_none());
        assert_eq!(out["metrics"], json!(["open_claims"]));
        let names: Vec<&str> = out["relationships"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, vec!["cover_claim", "claim_party"]);
    }

    #[test]
    fn not_found_lists_case_insensitive_candidates() {
        assert_eq!(
            err(call("get_concept", json!({ "name": "CLAIM" }))),
            "no concept named `CLAIM`; names that match if case is ignored: `Claim`, `claim`"
        );
        assert_eq!(
            err(call("get_concept", json!({ "name": "nope" }))),
            "no concept named `nope`; search_concepts finds concepts by name or by the meaning \
             of a coded value"
        );
        assert_eq!(
            err(call("explain_metric", json!({ "name": "OPEN_CLAIMS" }))),
            "no metric named `OPEN_CLAIMS`; names that match if case is ignored: `open_claims`"
        );
        assert_eq!(
            err(call("explain_metric", json!({ "name": "x" }))),
            "no metric named `x`; search_concepts finds concepts by name or by the meaning of a \
             coded value, and get_concept lists each concept's metrics"
        );
    }

    #[test]
    fn join_path_reports_each_missing_name() {
        assert_eq!(
            err(call("join_path", json!({ "from": "CLAIM", "to": "x" }))),
            "no concept named `CLAIM`; names that match if case is ignored: `Claim`, `claim`. \
             no concept named `x`; search_concepts finds concepts by name or by the meaning of a \
             coded value."
        );
        assert_eq!(
            err(call("join_path", json!({ "from": "claim", "to": "x" }))),
            "no concept named `x`; search_concepts finds concepts by name or by the meaning of a \
             coded value."
        );
        // The same missing name as both ends: one sentence.
        assert_eq!(
            err(call("join_path", json!({ "from": "x", "to": "x" }))),
            "no concept named `x`; search_concepts finds concepts by name or by the meaning of a \
             coded value."
        );
        assert_eq!(
            err(call(
                "join_path",
                json!({ "from": "claim", "to": "lonely" })
            )),
            "no path between `claim` and `lonely`: no chain of relationships links them"
        );
    }

    #[test]
    fn same_concept_is_one_empty_path() {
        let out = ok(call("join_path", json!({ "from": "claim", "to": "claim" })));
        assert_eq!(out["paths"], json!([{ "steps": [] }]));
    }

    #[test]
    fn backward_steps_are_swapped() {
        let out = ok(call("join_path", json!({ "from": "claim", "to": "cover" })));
        assert_eq!(
            out["paths"][0]["steps"][0],
            json!({
                "relationship": "cover_claim",
                "from": "claim", "from_table": "Claim",
                "to": "cover", "to_table": "Cover",
                "direction": "backward",
                "cardinality": "one-to-many",
                "join": [{ "from": "Claim_Id", "to": "Claim_Id" }],
                "foreign_key": "to"
            })
        );
        let out = ok(call("join_path", json!({ "from": "cover", "to": "claim" })));
        let step = &out["paths"][0]["steps"][0];
        assert_eq!(step["direction"], json!("forward"));
        assert_eq!(step["cardinality"], json!("many-to-one"));
        assert_eq!(step["foreign_key"], json!("from"));
        // No join pairs: no `foreign_key` field, and an end without a table has no table.
        let out = ok(call("join_path", json!({ "from": "party", "to": "claim" })));
        let step = &out["paths"][0]["steps"][0];
        assert_eq!(step["cardinality"], json!("many-to-one"));
        assert!(step.get("foreign_key").is_none());
        assert!(step.get("from_table").is_none());
    }

    fn concept(table: Option<&str>, key: &[&str]) -> Concept {
        let file = match table {
            Some(t) => format!(
                "format = 1\nname = \"x\"\n[[concepts]]\nname = \"c\"\ntable = \"{t}\"\nkey = {key:?}\n"
            ),
            None => "format = 1\nname = \"x\"\n[[concepts]]\nname = \"c\"\n".to_string(),
        };
        index_of(&file).ontology().concepts[0].clone()
    }

    #[test]
    fn foreign_key_rule() {
        let pairs = [PairOut { from: "a", to: "b" }];
        let a_key = concept(Some("A"), &["a"]);
        let b_key = concept(Some("B"), &["b"]);
        let a_other = concept(Some("A"), &["z"]);
        let b_other = concept(Some("B"), &["b", "y"]);
        let abstract_ = concept(None, &[]);
        assert_eq!(
            foreign_key(Some(&a_other), Some(&b_key), &pairs),
            Some("from")
        );
        assert_eq!(
            foreign_key(Some(&a_key), Some(&b_other), &pairs),
            Some("to")
        );
        assert_eq!(
            foreign_key(Some(&a_key), Some(&b_key), &pairs),
            Some("unknown")
        );
        assert_eq!(
            foreign_key(Some(&a_other), Some(&b_other), &pairs),
            Some("unknown")
        );
        assert_eq!(
            foreign_key(Some(&abstract_), Some(&b_key), &pairs),
            Some("unknown")
        );
        assert_eq!(foreign_key(Some(&a_key), Some(&b_other), &[]), None);
        // Columns compare as a set.
        let two = [
            PairOut { from: "p", to: "x" },
            PairOut { from: "q", to: "x" },
        ];
        let pq = concept(Some("A"), &["q", "p"]);
        assert_eq!(foreign_key(Some(&pq), Some(&b_other), &two), Some("to"));
    }

    #[test]
    fn explain_metric_returns_the_definition() {
        let out = ok(call("explain_metric", json!({ "name": "open_claims" })));
        assert_eq!(
            out,
            json!({
                "name": "open_claims", "concept": "claim", "table": "Claim",
                "aggregation": "count", "measure": "Claim_Id", "filter": "Status = 'O'",
                "grain": [{ "attribute": "status", "column": "Status" }]
            })
        );
    }
}
