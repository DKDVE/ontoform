//! The five-node chain (02.1, 02.12), its repair loops (02.4, P1) and the executors around the
//! model: [`ReplayOnly`] for a replay, `Counting` to count the calls that reach the model.
//!
//! Every call is one `CachedExecutor::execute` on the run's one `ResponseCache` (AC4).

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use dag_agent::config::NodeSpec;
use dag_agent::engine::{NodeError, NodeExecutor, NodeResponse};
use dag_agent::replay::{CachedExecutor, ResponseCache};
use dag_agent::state::RunContext;

use super::answer::EarlierAttribute;
use super::answer::{read_names, read_reviewer, EarlierNames, ReviewerAnswer};
use super::error::ExtractError;
use super::prompt::{
    message_within, node_spec, preamble, render_docs, render_sampled, run_context,
};
use super::quality::{
    description_problems, fill, meaning_problems, protected_problems, NO_ATTRIBUTE_FOR_SAMPLED,
};
use super::sample::Sampling;
use super::toml_out::{header, to_toml};
use super::{Prepared, MAX_REPAIRS, NODE_IDS};
use crate::check::{check, Code, Severity};
use crate::hash::sha256_hex;
use crate::ontology::{parse, Parsed};
use crate::schema::Schema;

/// Where a section of a prompt comes from (AC7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Text ontoform supplies: templates, the DDL, the docs, the sampled values and the
    /// `repair` line.
    Supplied,
    /// The model's own words: an earlier node's answer, a previous answer, and the `problems`
    /// list, which quotes the names the model chose.
    Model,
}

/// One input section of a call: dag-agent writes it as `## <id>` followed by `text`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// The input ID.
    pub id: String,
    /// The text.
    pub text: String,
    /// Where it comes from.
    pub origin: Origin,
}

/// One call as it was sent, whether the cache or the model answered it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallRecord {
    /// The node ID.
    pub node: String,
    /// The attempt: 0 for the first call, 1 to 3 for repairs.
    pub attempt: u32,
    /// The preamble.
    pub preamble: String,
    /// The user message exactly as dag-agent builds it, which the cache key hashes.
    pub message: String,
    /// The input sections, in order.
    pub sections: Vec<Section>,
}

/// A finished run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extraction {
    /// The draft's text.
    pub draft: String,
    /// Every call, in order.
    pub calls: Vec<CallRecord>,
    /// How many calls reached the model (cache misses).
    pub live_calls: usize,
    /// The DDL tables of concepts written without a key (02.15), in draft order.
    pub tables_without_key: Vec<String>,
    /// The attributes, as `<concept>.<attribute>`, whose `values` were dropped (02.22).
    pub dropped_values: Vec<String>,
    /// With `--sample-values`, the DDL tables that had no CSV file, in DDL order.
    pub missing_tables: Vec<String>,
}

/// The attempt a call is for, read from its `repair` input: `Repair attempt <n> of ...`, or 0
/// without one.
pub fn attempt_of(inputs: &HashMap<String, String>) -> u32 {
    inputs
        .get("repair")
        .and_then(|text| text.strip_prefix("Repair attempt "))
        .and_then(|rest| {
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            digits.parse().ok()
        })
        .unwrap_or(0)
}

/// The inner executor of a replay: fails every call, naming the node and the attempt, so a
/// replay can never call a provider or append to a committed cache.
#[derive(Debug, Clone, Copy, Default)]
pub struct ReplayOnly;

#[async_trait]
impl NodeExecutor for ReplayOnly {
    async fn execute(
        &self,
        spec: &NodeSpec,
        inputs: &HashMap<String, String>,
        _ctx: &RunContext,
    ) -> Result<NodeResponse, NodeError> {
        Err(NodeError::ValidationError(format!(
            "cache miss in replay mode: node `{}`, attempt {}",
            spec.id,
            attempt_of(inputs)
        )))
    }
}

/// Counts the calls that reach the executor it wraps: the cache misses.
struct Counting {
    inner: Box<dyn NodeExecutor>,
    count: Arc<AtomicUsize>,
}

#[async_trait]
impl NodeExecutor for Counting {
    async fn execute(
        &self,
        spec: &NodeSpec,
        inputs: &HashMap<String, String>,
        ctx: &RunContext,
    ) -> Result<NodeResponse, NodeError> {
        self.count.fetch_add(1, Ordering::SeqCst);
        self.inner.execute(spec, inputs, ctx).await
    }
}

/// A problem with a reviewer answer.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Problem {
    /// A `values` key that was not sampled (02.22): the only kind dropped after the last
    /// repair. Indexes point into the answer.
    Unsampled {
        concept: usize,
        attribute: usize,
        code: String,
        text: String,
    },
    /// Any other problem.
    Other(String),
}

impl Problem {
    fn text(&self) -> &str {
        match self {
            Problem::Unsampled { text, .. } | Problem::Other(text) => text,
        }
    }
}

/// One reviewer attempt, read and checked.
struct Review {
    answer: Option<ReviewerAnswer>,
    problems: Vec<Problem>,
    dropped: Vec<String>,
}

/// One run: the cached executor, the prepared inputs and the calls so far.
struct Run<'a> {
    prepared: &'a Prepared,
    executor: CachedExecutor,
    calls: Vec<CallRecord>,
}

impl Run<'_> {
    /// Sends one call through the cache after the context check (X3).
    async fn call(
        &mut self,
        node: &str,
        attempt: u32,
        preamble: &str,
        sections: Vec<Section>,
    ) -> Result<String, ExtractError> {
        let ids = sections.iter().map(|s| s.id.clone()).collect();
        let spec = node_spec(node, &self.prepared.config.model, preamble.to_owned(), ids);
        let inputs: HashMap<String, String> = sections
            .iter()
            .map(|s| (s.id.clone(), s.text.clone()))
            .collect();
        let message = message_within(&spec, &inputs, attempt, self.prepared.config.context_limit)?;
        self.calls.push(CallRecord {
            node: node.to_owned(),
            attempt,
            preamble: preamble.to_owned(),
            message,
            sections,
        });
        let response = self
            .executor
            .execute(&spec, &inputs, &run_context())
            .await
            .map_err(|source| ExtractError::Call {
                node: node.to_owned(),
                attempt,
                source,
            })?;
        Ok(response.output)
    }
}

fn section(id: &str, text: impl Into<String>, origin: Origin) -> Section {
    Section {
        id: id.to_owned(),
        text: text.into(),
        origin,
    }
}

/// Runs the pipeline on `prepared`, with `inner` behind the cache, and returns the draft.
///
/// # Errors
///
/// [`ExtractError::ContextTooLarge`], [`ExtractError::NotJson`], [`ExtractError::Refused`],
/// [`ExtractError::Call`] or [`ExtractError::Output`]; all have exit code 1.
pub async fn extract(
    prepared: &Prepared,
    inner: Box<dyn NodeExecutor>,
) -> Result<Extraction, ExtractError> {
    let live = Arc::new(AtomicUsize::new(0));
    let counting = Counting {
        inner,
        count: Arc::clone(&live),
    };
    let cache = ResponseCache::new(prepared.config.cache.clone());
    let mut run = Run {
        prepared,
        executor: CachedExecutor::new(Box::new(counting), cache),
        calls: Vec::new(),
    };

    let mut base = vec![
        section("ddl", prepared.ddl_text.as_str(), Origin::Supplied),
        section("docs", render_docs(&prepared.docs), Origin::Supplied),
    ];
    if let Some(sampling) = &prepared.sampling {
        base.push(section(
            "sampled_values",
            render_sampled(sampling),
            Origin::Supplied,
        ));
    }

    let mut earlier: Vec<EarlierNames> = Vec::new();
    for (index, node) in NODE_IDS.iter().take(4).enumerate() {
        let preamble = preamble(index);
        let mut repair: Vec<Section> = Vec::new();
        for attempt in 0..=MAX_REPAIRS {
            let sections = [base.as_slice(), repair.as_slice()].concat();
            let reply = run.call(node, attempt, &preamble, sections).await?;
            let read = read_names(node, &reply).and_then(|(names, mut errors)| {
                if let (0, Some(sampling)) = (index, &prepared.sampling) {
                    errors.extend(uncovered_columns(&names.attributes, sampling));
                }
                if errors.is_empty() {
                    Ok(names)
                } else {
                    Err(errors.join("; "))
                }
            });
            match read {
                Ok(names) => {
                    earlier.push(names);
                    base.push(section(node, reply, Origin::Model));
                    break;
                }
                Err(message) if attempt == MAX_REPAIRS => {
                    return Err(ExtractError::NotJson {
                        node: (*node).to_owned(),
                        attempt,
                        message,
                    })
                }
                Err(message) => {
                    repair = vec![
                        section("previous_answer", reply, Origin::Model),
                        section(
                            "repair",
                            format!(
                                "Repair attempt {} of {MAX_REPAIRS}. Your previous answer is not valid: {message}.",
                                attempt + 1
                            ),
                            Origin::Supplied,
                        ),
                    ];
                }
            }
        }
    }

    let reviewer = NODE_IDS[4];
    let preamble = preamble(4);
    let mut repair: Vec<Section> = Vec::new();
    let mut accepted = None;
    for attempt in 0..=MAX_REPAIRS {
        let sections = [base.as_slice(), repair.as_slice()].concat();
        let reply = run.call(reviewer, attempt, &preamble, sections).await?;
        let review = review(prepared, &earlier, &reply);
        if review.problems.is_empty() {
            accepted = review.answer.map(|answer| (answer, review.dropped));
            break;
        }
        if attempt == MAX_REPAIRS {
            accepted = Some(accept_last(prepared, &earlier, review)?);
            break;
        }
        let problems: Vec<&str> = review.problems.iter().map(Problem::text).collect();
        repair = vec![
            section("previous_answer", reply, Origin::Model),
            section("problems", problems.join("\n"), Origin::Model),
            section(
                "repair",
                format!("Repair attempt {} of {MAX_REPAIRS}.", attempt + 1),
                Origin::Supplied,
            ),
        ];
    }
    let Some((answer, dropped_values)) = accepted else {
        return Err(ExtractError::Refused {
            problems: vec!["the reviewer gave no answer".into()],
        });
    };

    let cache_path = &prepared.config.cache;
    let cache_bytes = std::fs::read(cache_path).map_err(|source| ExtractError::Output {
        path: cache_path.clone(),
        source,
    })?;
    let head = header(
        &prepared.config.model,
        &sha256_hex(&cache_bytes),
        prepared.sampling.as_ref(),
    );
    let draft = to_toml(&head, &answer, &prepared.schema);
    let mut tables_without_key: Vec<String> = Vec::new();
    for concept in &answer.concepts {
        if let Some(table) = concept
            .table
            .as_deref()
            .and_then(|t| prepared.schema.table(t))
        {
            if table.primary_key.is_empty() && !tables_without_key.contains(&table.name) {
                tables_without_key.push(table.name.clone());
            }
        }
    }
    Ok(Extraction {
        draft,
        calls: run.calls,
        live_calls: live.load(Ordering::SeqCst),
        tables_without_key,
        dropped_values,
        missing_tables: prepared
            .sampling
            .as_ref()
            .map(|s| s.missing_tables.clone())
            .unwrap_or_default(),
    })
}

/// After the last repair (02.22, 02.25, 02.27): if every problem is a key that was not sampled,
/// drops those keys alone, and a `values` they leave empty, then checks what remains once more;
/// otherwise, or if that check finds anything, refuses (AC5).
fn accept_last(
    prepared: &Prepared,
    earlier: &[EarlierNames],
    review: Review,
) -> Result<(ReviewerAnswer, Vec<String>), ExtractError> {
    let refused = |problems: &[Problem]| ExtractError::Refused {
        problems: problems.iter().map(|p| p.text().to_owned()).collect(),
    };
    let only_unsampled = review
        .problems
        .iter()
        .all(|p| matches!(p, Problem::Unsampled { .. }));
    let Some(answer) = review.answer.as_ref().filter(|_| only_unsampled) else {
        return Err(refused(&review.problems));
    };
    let answer = without_unsampled(answer, &review.problems);
    let mut dropped = review.dropped;
    for problem in &review.problems {
        if let Problem::Unsampled {
            concept, attribute, ..
        } = problem
        {
            let name = review.answer.as_ref().and_then(|a| {
                let entry = a.concepts.get(*concept)?;
                let slot = entry.attributes.get(*attribute)?;
                Some(format!("{}.{}", entry.name, slot.name))
            });
            if let Some(name) = name.filter(|n| !dropped.contains(n)) {
                dropped.push(name);
            }
        }
    }
    let remaining = answer_problems(prepared, earlier, &answer);
    if !remaining.is_empty() {
        return Err(refused(&remaining));
    }
    Ok((answer, dropped))
}

/// A copy of `answer` without the keys of its [`Problem::Unsampled`] problems, and without a
/// `values` that their removal left empty; a `values` that was already empty is kept.
fn without_unsampled(answer: &ReviewerAnswer, problems: &[Problem]) -> ReviewerAnswer {
    let mut copy = answer.clone();
    for problem in problems {
        let Problem::Unsampled {
            concept,
            attribute,
            code,
            ..
        } = problem
        else {
            continue;
        };
        let Some(slot) = copy
            .concepts
            .get_mut(*concept)
            .and_then(|c| c.attributes.get_mut(*attribute))
        else {
            continue;
        };
        if let Some(values) = &mut slot.values {
            if values.remove(code).is_some() && values.is_empty() {
                slot.values = None;
            }
        }
    }
    copy
}

/// Reads and checks one reviewer answer (How, "One reviewer attempt"). With sampling off,
/// every `values` is removed first and noted (02.22).
fn review(prepared: &Prepared, earlier: &[EarlierNames], reply: &str) -> Review {
    let mut answer = match read_reviewer(reply) {
        Ok(answer) => answer,
        Err(message) => {
            return Review {
                answer: None,
                problems: vec![Problem::Other(message)],
                dropped: Vec::new(),
            }
        }
    };
    let mut dropped = Vec::new();
    if prepared.sampling.is_none() {
        for concept in &mut answer.concepts {
            for attribute in &mut concept.attributes {
                if attribute.values.take().is_some() {
                    dropped.push(format!("{}.{}", concept.name, attribute.name));
                }
            }
        }
    }
    let problems = answer_problems(prepared, earlier, &answer);
    Review {
        answer: Some(answer),
        problems,
        dropped,
    }
}

/// Steps 2 to 6 of a reviewer attempt, in order: the reviewer's scope (02.16, P4), the values
/// (02.22, 02.24, 02.27, 02.29), the descriptions (02.23) and `check`, run on a copy without
/// the keys that were not sampled.
fn answer_problems(
    prepared: &Prepared,
    earlier: &[EarlierNames],
    answer: &ReviewerAnswer,
) -> Vec<Problem> {
    let mut problems = scope_problems(answer, earlier);
    if let Some(sampling) = &prepared.sampling {
        let attributes = earlier
            .first()
            .map(|e| e.attributes.as_slice())
            .unwrap_or_default();
        problems.extend(
            protected_problems(answer, attributes, sampling)
                .into_iter()
                .map(Problem::Other),
        );
        for (ci, concept) in answer.concepts.iter().enumerate() {
            for (ai, attribute) in concept.attributes.iter().enumerate() {
                let sampled = concept
                    .table
                    .as_deref()
                    .and_then(|t| sampling.column(t, &attribute.column));
                for code in attribute.values.iter().flat_map(|v| v.keys()) {
                    let text = match sampled {
                        Some(column) if column.values.contains(code) => continue,
                        Some(_) => format!(
                            "attribute `{}` of concept `{}` has the value `{code}`, which is \
                             not among the sampled values of its column",
                            attribute.name, concept.name
                        ),
                        None => format!(
                            "attribute `{}` of concept `{}` has the value `{code}`, but its \
                             column was not sampled",
                            attribute.name, concept.name
                        ),
                    };
                    problems.push(Problem::Unsampled {
                        concept: ci,
                        attribute: ai,
                        code: code.clone(),
                        text,
                    });
                }
                if let Some(column) = sampled {
                    problems.extend(
                        meaning_problems(
                            &concept.name,
                            &attribute.name,
                            attribute.values.as_ref(),
                            column,
                        )
                        .into_iter()
                        .map(Problem::Other),
                    );
                }
            }
        }
    }
    problems.extend(description_problems(answer).into_iter().map(Problem::Other));
    let unsampled = problems
        .iter()
        .any(|p| matches!(p, Problem::Unsampled { .. }));
    let copy;
    let checked = if unsampled {
        copy = without_unsampled(answer, &problems);
        &copy
    } else {
        answer
    };
    problems.extend(
        check_problems(checked, &prepared.schema)
            .into_iter()
            .map(Problem::Other),
    );
    problems
}

/// 02.30 (P6): each sampled column, in DDL order, that no attribute of the `concepts` answer
/// covers, as the DDL spells it.
fn uncovered_columns(earlier: &[EarlierAttribute], sampling: &Sampling) -> Vec<String> {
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

/// Entries the reviewer added (02.16, P4): names of each kind absent from the earlier answer of
/// that kind, and attributes absent from the `concepts` answer's attributes of that concept.
fn scope_problems(answer: &ReviewerAnswer, earlier: &[EarlierNames]) -> Vec<Problem> {
    let known = |index: usize, name: &str| {
        earlier
            .get(index)
            .is_some_and(|e| e.names.iter().any(|n| n == name))
    };
    let mut problems = Vec::new();
    let mut added = |kind: &str, name: &str| {
        problems.push(Problem::Other(format!(
            "reviewer added {kind} `{name}`, which no earlier node proposed"
        )));
    };
    for concept in &answer.concepts {
        if !known(0, &concept.name) {
            added("concept", &concept.name);
        }
    }
    for relationship in &answer.relationships {
        if !known(1, &relationship.name) {
            added("relationship", &relationship.name);
        }
    }
    for metric in &answer.metrics {
        if !known(2, &metric.name) {
            added("metric", &metric.name);
        }
    }
    for rule in &answer.rules {
        if !known(3, &rule.name) {
            added("rule", &rule.name);
        }
    }
    let attributes = earlier
        .first()
        .map(|e| e.attributes.as_slice())
        .unwrap_or_default();
    for concept in &answer.concepts {
        for attribute in &concept.attributes {
            let given = attributes
                .iter()
                .any(|a| a.concept == concept.name && a.name == attribute.name);
            if !given {
                problems.push(Problem::Other(format!(
                    "reviewer added attribute `{}` to concept `{}`, which no earlier node proposed",
                    attribute.name, concept.name
                )));
            }
        }
    }
    problems
}

/// `check`'s errors on the draft of `answer`, as `error[<code>]: <message>`, without the
/// `missing-key` of a concept whose DDL table has no primary key (02.15).
fn check_problems(answer: &ReviewerAnswer, schema: &Schema) -> Vec<String> {
    let text = to_toml("", answer, schema);
    let parsed = match parse(&text) {
        Ok(parsed) => parsed,
        Err(e) => return vec![format!("the draft does not parse: {e}")],
    };
    let exempt: Vec<_> = match &parsed {
        Parsed::Supported(ontology) => ontology
            .concepts
            .iter()
            .filter(|c| {
                c.table
                    .as_ref()
                    .and_then(|t| schema.table(&t.value))
                    .is_some_and(|t| t.primary_key.is_empty())
            })
            .map(|c| c.pos)
            .collect(),
        Parsed::Unsupported { .. } => Vec::new(),
    };
    check(&parsed, schema)
        .into_iter()
        .filter(|d| d.severity() == Severity::Error)
        .filter(|d| !(d.code == Code::MissingKey && exempt.contains(&d.pos)))
        .map(|d| format!("error[{}]: {}", d.code.name(), d.message))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attempt_is_read_from_the_repair_input() {
        let mut inputs = HashMap::new();
        assert_eq!(attempt_of(&inputs), 0);
        inputs.insert("repair".to_owned(), "Repair attempt 2 of 3.".to_owned());
        assert_eq!(attempt_of(&inputs), 2);
        inputs.insert(
            "repair".to_owned(),
            "Repair attempt 3 of 3. Your previous answer is not valid: x.".to_owned(),
        );
        assert_eq!(attempt_of(&inputs), 3);
    }
}
