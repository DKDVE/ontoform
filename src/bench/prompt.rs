//! The prompt every arm sends (spec 00, How, "Prompt"), the context limit (X3, 00.15) and the
//! alias deny-list (00.12).

use std::collections::HashMap;
use std::fmt;

use dag_agent::config::{AgentSpec, NodeBudget, NodeSpec};
use dag_agent::nodes::user_message;
use dag_agent::state::RunContext;

use super::error::BenchError;

/// The node ID of every reply.
pub const NODE_ID: &str = "answer";
/// `max_tokens` of every reply.
pub const MAX_TOKENS: u32 = 2048;
/// Per-call timeout in milliseconds.
pub const TIMEOUT_MS: u64 = 60_000;
/// The default context limit in bytes (00.15).
pub const DEFAULT_CONTEXT_LIMIT: usize = 65_536;

/// The fixed instruction sent as the preamble. It holds no run number and no temperature.
pub const PREAMBLE: &str = "You answer questions about a business database by writing SQL. \
The `context` section describes the database; the `question` section is the question. \
Reply with exactly one SQLite SELECT query that answers the question, in a single fenced \
```sql code block. Do not write any other SQL.";

/// A benchmark arm: what context the model is given (spec 00, 00.3; spec 03, plan decision D1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Arm {
    /// The 13-table DDL only (00.3).
    Schema,
    /// The ontology `ontoform extract` drafted, without its header (spec 03, D1).
    Generated,
    /// The benchmark's reference ontology and its R2RML mapping (spec 03, 03.1).
    Reference,
}

impl Arm {
    /// Every arm, in the order of calls and of every report table.
    pub const ALL: [Arm; 3] = [Arm::Schema, Arm::Generated, Arm::Reference];

    /// The arm's name, also its cache directory under `bench/cache/`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Schema => "schema",
            Self::Generated => "generated",
            Self::Reference => "reference",
        }
    }
}

impl fmt::Display for Arm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The node spec of one reply for `model`.
pub fn node_spec(model: &str) -> NodeSpec {
    NodeSpec {
        id: NODE_ID.to_owned(),
        agent: AgentSpec {
            model: model.to_owned(),
            preamble: PREAMBLE.to_owned(),
            tools: Vec::new(),
            providers: Vec::new(),
            model_overrides: Default::default(),
        },
        inputs: vec!["context".to_owned(), "question".to_owned()],
        budget: NodeBudget {
            max_tokens: MAX_TOKENS,
            max_tool_calls: 0,
            timeout_ms: TIMEOUT_MS,
        },
    }
}

/// The inputs of one reply: the arm's context and the question text.
pub fn node_inputs(context: &str, question: &str) -> HashMap<String, String> {
    HashMap::from([
        ("context".to_owned(), context.to_owned()),
        ("question".to_owned(), question.to_owned()),
    ])
}

/// The run context: no document, so dag-agent's document cut never applies (X3).
pub fn run_context() -> RunContext {
    RunContext { document: None }
}

/// The bytes an arm sends for one reply: the preamble plus the user message as dag-agent
/// builds it.
///
/// # Errors
///
/// [`BenchError::Config`] if dag-agent cannot build the message.
pub fn context_bytes(
    spec: &NodeSpec,
    inputs: &HashMap<String, String>,
) -> Result<usize, BenchError> {
    let message = user_message(spec, inputs, &run_context())
        .map_err(|e| BenchError::Config(format!("cannot build the prompt: {e}")))?;
    Ok(spec.agent.preamble.len() + message.len())
}

/// Refuses a model string that is an alias (00.12): after `openai:`, `auto`, `latest` or a name
/// ending in `-latest`.
///
/// # Errors
///
/// [`BenchError::AliasModel`] for an alias, [`BenchError::Config`] for a string without the
/// `openai:` prefix or with an empty name.
pub fn check_model(model: &str) -> Result<(), BenchError> {
    let name = model.strip_prefix("openai:").ok_or_else(|| {
        BenchError::Config(format!(
            "model `{model}` must have the form openai:<exact-version>"
        ))
    })?;
    if name.trim().is_empty() {
        return Err(BenchError::Config("model name is empty".into()));
    }
    if crate::model_name::is_alias(name) {
        return Err(BenchError::AliasModel {
            model: model.to_owned(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aliases_are_refused() {
        for model in ["openai:auto", "openai:latest", "openai:gpt-4o-latest"] {
            assert!(matches!(
                check_model(model),
                Err(BenchError::AliasModel { .. })
            ));
        }
        assert!(check_model("openai:gpt-4o-2024-08-06").is_ok());
        assert!(check_model("gpt-4o").is_err());
    }

    #[test]
    fn prompt_has_no_run_number_or_temperature() {
        let spec = node_spec("openai:m-1");
        let inputs = node_inputs("CREATE TABLE A (x int)", "How many?");
        let message = user_message(&spec, &inputs, &run_context()).unwrap();
        assert_eq!(
            message,
            "## context\n\nCREATE TABLE A (x int)\n\n## question\n\nHow many?"
        );
        let all = format!("{PREAMBLE}{message}").to_lowercase();
        assert!(!all.contains("temperature"));
        assert!(!all.contains("run "));
        assert_eq!(
            context_bytes(&spec, &inputs).unwrap(),
            PREAMBLE.len() + message.len()
        );
    }
}
