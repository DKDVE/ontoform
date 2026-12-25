//! The five preambles, the node specs, the input sections and the context check (02.1,
//! 02.12, 02.13, 02.19, X3).
//!
//! No template names a table or column of the ACME DDL (AC19): the business-names example uses
//! an invented schema.

use std::collections::HashMap;

use dag_agent::config::{AgentSpec, NodeBudget, NodeSpec};
use dag_agent::nodes::user_message;
use dag_agent::state::RunContext;

use super::error::ExtractError;
use super::sample::Sampling;
use super::{MAX_TOKENS, TIMEOUT_MS};

/// The text of the `docs` input when no `--docs` file was given.
pub const NO_DOCS: &str = "(no documentation was given)";
/// The text of the `sampled_values` input when no column met the sampling rules.
pub const NO_SAMPLED_COLUMNS: &str = "(no column met the sampling rules)";

/// The instruction to choose business names (02.19), in every preamble.
pub const BUSINESS_NAMES: &str = "Choose business-meaningful attribute names rather than \
copies of column names: for example, a column `Ord_Ship_Dt` of a table `Sales_Order` becomes \
the attribute `ship_date`, not `ord_ship_dt`.";

/// The quality rules (02.23, 02.24, 02.27, 02.29; answer 10), in every preamble. The example
/// uses an invented column, no ACME name (AC19) and none of ACME's sampled codes (AC22).
pub const QUALITY_RULES: &str = "Give every concept, attribute, relationship and metric a \
`description`: one sentence that says, in business terms, what it is. Give an attribute \
`values`, an object mapping each code to its meaning, only when its column is listed in \
`sampled_values`, and only with codes listed there; then give a meaning for every code listed \
for that column. A meaning says in words what the code stands for; it never repeats the code \
and is never blank, even when the code is already a word. For example, for a column \
`Ord_State` listed with the codes `[\"NEW\", \"SHP\"]`, write `{\"NEW\": \"Received, not yet \
shipped\", \"SHP\": \"Shipped to the customer\"}`, not `{\"NEW\": \"NEW\", \"SHP\": \"shp\"}`.";

/// The part every preamble shares, before [`QUALITY_RULES`].
const SHARED: &str = "You help draft a business ontology for a relational database. The \
ontology names the business concepts the tables hold, with their attributes; the \
relationships between concepts; metrics computed over concepts; and business rules.

The `ddl` section is the database schema. The `docs` section holds its documentation, if any. \
The `sampled_values` section, when present, lists the distinct values found in some text \
columns, one column per line as `Table.Column: [values]`. A section named after an earlier \
step holds that step's answer.

Answer with exactly one JSON object and nothing else. Use table and column names exactly as \
the DDL spells them. Names of concepts, attributes, relationships, metrics and rules are \
lower-case snake_case and unique. Never write a `key` for a concept: it is taken from the \
DDL's primary key. ";

/// The JSON shapes every preamble states.
const SHAPES: &str = "

The JSON shapes, where `?` marks a field that may be left out:
- concept: {\"name\": string, \"table\": string?, \"description\": string?, \"attributes\": [attribute]?}
- attribute: {\"name\": string, \"column\": a column of the concept's table, \"description\": string?, \"values\": {code: meaning}?}
- relationship: {\"name\": string, \"from\": concept name, \"to\": concept name, \"cardinality\": \"one-to-one\" | \"one-to-many\" | \"many-to-one\" | \"many-to-many\", \"join\": [{\"from\": column of the from concept's table, \"to\": column of the to concept's table}]?, \"description\": string?}
- metric: {\"name\": string, \"concept\": concept name, \"aggregation\": \"count\" | \"count-distinct\" | \"sum\" | \"avg\" | \"min\" | \"max\", \"measure\": column of the concept's table, \"filter\": SQLite expression over the concept's table?, \"grain\": [attribute name of the concept]?, \"description\": string?}
- rule: {\"name\": string, \"statement\": string, \"predicate\": SQLite expression?, \"description\": string?}

";

/// What an earlier node is told about a repair (P1).
const EARLIER_REPAIR: &str = "A `repair` section, when present, says why your previous \
answer, given in `previous_answer`, was not valid; answer again in full.";

/// The task of each node, in the order of [`super::NODE_IDS`].
const TASKS: [&str; 5] = [
    "Your task: list the concepts the database holds. Answer {\"concepts\": [concept]}. Give \
each concept the table that stores it and its attributes. When a column is listed in \
`sampled_values`, give it an attribute on the concept of its table.",
    "Your task: list the relationships between the concepts of the `concepts` section. Answer \
{\"relationships\": [relationship]}, with a `join` for each relationship between two concepts \
that have tables.",
    "Your task: propose metrics over the concepts of the `concepts` section. Answer \
{\"metrics\": [metric]}.",
    "Your task: state business rules about the concepts of the `concepts` section. Answer \
{\"rules\": [rule]}.",
    "Your task: review the answers of the earlier steps and return the whole ontology: \
{\"name\": string, \"description\": string?, \"concepts\": [concept], \"relationships\": \
[relationship], \"metrics\": [metric], \"rules\": [rule]}. You may correct or remove entries, \
but never add one: every concept, relationship, metric and rule must come from the earlier \
answers under the same name, and every attribute must be one the `concepts` section gave the \
same concept, under the same name. An attribute whose column is listed in `sampled_values` \
must stay, on the same concept, under the same name, with the same column, and its concept \
keeps its table. A `problems` section, when present, lists, one per line, \
what is wrong with your previous answer, given in `previous_answer`; fix every problem and \
answer again in full.",
];

/// The preamble of node `index` of [`super::NODE_IDS`].
pub fn preamble(index: usize) -> String {
    debug_assert!(index < TASKS.len(), "no node {index}");
    let task = TASKS.get(index).copied().unwrap_or_default();
    let repair = if index + 1 < TASKS.len() {
        format!(" {EARLIER_REPAIR}")
    } else {
        String::new()
    };
    format!("{SHARED}{QUALITY_RULES}\n\n{BUSINESS_NAMES}{SHAPES}{task}{repair}")
}

/// The node spec of `node` with the inputs `inputs`, in order: no tools, no providers.
pub fn node_spec(node: &str, model: &str, preamble: String, inputs: Vec<String>) -> NodeSpec {
    NodeSpec {
        id: node.to_owned(),
        agent: AgentSpec {
            model: model.to_owned(),
            preamble,
            tools: Vec::new(),
            providers: Vec::new(),
            model_overrides: Default::default(),
        },
        inputs,
        budget: NodeBudget {
            max_tokens: MAX_TOKENS,
            max_tool_calls: 0,
            timeout_ms: TIMEOUT_MS,
        },
    }
}

/// The run context: no document, so dag-agent's document cut never applies (X3).
pub fn run_context() -> RunContext {
    RunContext { document: None }
}

/// The `docs` input: [`NO_DOCS`], or each document under `### Document <n>`, numbered from 1.
/// No file name or path appears (AC13).
pub fn render_docs(docs: &[String]) -> String {
    if docs.is_empty() {
        return NO_DOCS.to_owned();
    }
    docs.iter()
        .enumerate()
        .map(|(index, text)| format!("### Document {}\n\n{text}", index + 1))
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// The `sampled_values` input: one line per column, `<Table>.<Column>: <JSON array>`, in DDL
/// order, or [`NO_SAMPLED_COLUMNS`].
pub fn render_sampled(sampling: &Sampling) -> String {
    if sampling.columns.is_empty() {
        return NO_SAMPLED_COLUMNS.to_owned();
    }
    sampling
        .columns
        .iter()
        .map(|c| {
            // Serializing a list of strings cannot fail.
            let values = serde_json::to_string(&c.values).unwrap_or_default();
            format!("{}.{}: {values}", c.table, c.column)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The message dag-agent builds for `spec` and `inputs`, and the size check of X3: the
/// preamble plus the message must fit in `limit`.
///
/// # Errors
///
/// [`ExtractError::ContextTooLarge`] naming the node and attempt; [`ExtractError::Call`] if
/// dag-agent cannot build the message.
pub fn message_within(
    spec: &NodeSpec,
    inputs: &HashMap<String, String>,
    attempt: u32,
    limit: usize,
) -> Result<String, ExtractError> {
    let message =
        user_message(spec, inputs, &run_context()).map_err(|source| ExtractError::Call {
            node: spec.id.clone(),
            attempt,
            source,
        })?;
    let bytes = spec.agent.preamble.len() + message.len();
    if bytes > limit {
        return Err(ExtractError::ContextTooLarge {
            node: spec.id.clone(),
            attempt,
            bytes,
            limit,
        });
    }
    Ok(message)
}

#[cfg(test)]
mod tests {
    use super::super::sample::SampledColumn;
    use super::*;

    #[test]
    fn sampled_values_escape_commas_and_quotes() {
        let sampling = Sampling {
            threshold: 50,
            columns: vec![SampledColumn {
                table: "T".into(),
                column: "C".into(),
                values: vec!["a,b".into(), "say \"x\"".into()],
            }],
            opened: Vec::new(),
            missing_tables: Vec::new(),
        };
        assert_eq!(render_sampled(&sampling), r#"T.C: ["a,b","say \"x\""]"#);
        let none = Sampling {
            columns: Vec::new(),
            ..sampling
        };
        assert_eq!(render_sampled(&none), NO_SAMPLED_COLUMNS);
    }

    #[test]
    fn docs_are_numbered_without_names() {
        assert_eq!(render_docs(&[]), NO_DOCS);
        assert_eq!(
            render_docs(&["a".to_owned(), "b".to_owned()]),
            "### Document 1\n\na\n\n### Document 2\n\nb"
        );
    }

    #[test]
    fn every_preamble_asks_for_business_names_and_json() {
        for index in 0..5 {
            let text = preamble(index);
            assert!(text.contains(BUSINESS_NAMES));
            assert!(text.contains("exactly one JSON object"));
        }
        assert!(preamble(3).contains("`repair`"));
        assert!(!preamble(4).contains("`repair`"));
        assert!(preamble(4).contains("`problems`"));
    }
}
