//! Gold-query overrides (spec 00, Decisions 00.5, 00.9) and the gold results every reply is
//! scored against.

use std::path::Path;

use serde::Deserialize;

use super::db::{Database, QueryError, QueryLimits, QueryOutcome, ResultSet};
use super::error::BenchError;
use super::questions::Question;

/// Path of the overrides file inside `bench/acme/`.
pub const OVERRIDES_PATH: &str = "gold-overrides.toml";

/// A person's ruling that replaces one gold query with an equivalent SQLite query.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Override {
    /// The question ID.
    pub question: String,
    /// The gold query replaced, by its local name.
    pub query: String,
    /// Why the gold query is replaced.
    pub reason: String,
    /// The replacement SQLite query.
    pub sql: String,
}

/// A person's ruling that a gold query was reviewed and is kept unchanged: replies are scored
/// against it as written. Recorded so the review is on file; it changes no score.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reviewed {
    /// The question ID.
    pub question: String,
    /// The gold query reviewed, by its local name.
    pub query: String,
    /// Why the gold query is kept as it is.
    pub reason: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OverridesFile {
    #[serde(rename = "override", default)]
    overrides: Vec<Override>,
    #[serde(default)]
    reviewed: Vec<Reviewed>,
}

/// Reads `acme_dir`'s overrides.
///
/// # Errors
///
/// [`BenchError::Format`] if the file is malformed, an entry (override or reviewed) has an
/// empty field, names a question or gold query that does not exist, or a gold query is both
/// overridden and reviewed; [`BenchError::Io`] if it cannot be read.
pub fn load_overrides(
    acme_dir: &Path,
    questions: &[Question],
) -> Result<Vec<Override>, BenchError> {
    Ok(read_overrides_file(acme_dir, questions)?.overrides)
}

/// Reads the gold queries `acme_dir`'s overrides file records as reviewed and unchanged.
///
/// # Errors
///
/// As [`load_overrides`].
pub fn load_reviewed(acme_dir: &Path, questions: &[Question]) -> Result<Vec<Reviewed>, BenchError> {
    Ok(read_overrides_file(acme_dir, questions)?.reviewed)
}

fn read_overrides_file(
    acme_dir: &Path,
    questions: &[Question],
) -> Result<OverridesFile, BenchError> {
    let path = acme_dir.join(OVERRIDES_PATH);
    let text = std::fs::read_to_string(&path).map_err(|e| BenchError::io(&path, e))?;
    let file: OverridesFile =
        toml::from_str(&text).map_err(|e| BenchError::format(&path, e.to_string()))?;
    let entries = file
        .overrides
        .iter()
        .map(|o| ("override", &o.question, &o.query, vec![&o.reason, &o.sql]))
        .chain(
            file.reviewed
                .iter()
                .map(|r| ("reviewed entry", &r.question, &r.query, vec![&r.reason])),
        );
    for (kind, question, query, fields) in entries {
        if question.trim().is_empty()
            || query.trim().is_empty()
            || fields.iter().any(|f| f.trim().is_empty())
        {
            return Err(BenchError::format(
                &path,
                format!("{kind} for `{question}` has an empty field"),
            ));
        }
        let known = questions
            .iter()
            .find(|q| q.id == *question)
            .is_some_and(|q| q.gold.iter().any(|g| g.id == *query));
        if !known {
            return Err(BenchError::format(
                &path,
                format!(
                    "{kind} names question `{question}` and gold query `{query}`, which do not match"
                ),
            ));
        }
    }
    if let Some(both) = file.reviewed.iter().find(|r| {
        file.overrides
            .iter()
            .any(|o| o.question == r.question && o.query == r.query)
    }) {
        return Err(BenchError::format(
            &path,
            format!(
                "gold query `{}` is both overridden and reviewed",
                both.query
            ),
        ));
    }
    Ok(file)
}

/// A query a question's replies are scored against: a gold query or its replacement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoringQuery {
    /// The gold query's local name.
    pub query: String,
    /// The SQL scored against: the replacement if the gold query is overridden.
    pub sql: String,
    /// Whether an override replaced the gold SQL.
    pub overridden: bool,
}

/// The queries `question` is scored against, in gold order.
pub fn scoring_queries(question: &Question, overrides: &[Override]) -> Vec<ScoringQuery> {
    question
        .gold
        .iter()
        .map(|gold| {
            match overrides
                .iter()
                .find(|o| o.question == question.id && o.query == gold.id)
            {
                Some(o) => ScoringQuery {
                    query: gold.id.clone(),
                    sql: o.sql.clone(),
                    overridden: true,
                },
                None => ScoringQuery {
                    query: gold.id.clone(),
                    sql: gold.sql.clone(),
                    overridden: false,
                },
            }
        })
        .collect()
}

/// A scoring query with its result.
#[derive(Debug, Clone, PartialEq)]
pub struct GoldResult {
    /// The query.
    pub query: ScoringQuery,
    /// Its result on the loaded data.
    pub result: ResultSet,
    /// Instructions SQLite counted for it.
    pub instructions: u64,
}

/// Runs every scoring query of every question once, on one read-only connection, before any
/// model query (spec 00, How, "Running SQL"). Results are in question order.
///
/// # Errors
///
/// [`BenchError::GoldQuery`] if a query fails (a failing gold query without an override, or a
/// failing replacement), [`BenchError::GoldOverLimit`] if one passes the instruction limit,
/// and [`BenchError::WallClock`] if the safety net fires.
pub fn gold_results(
    db: &Database,
    questions: &[Question],
    overrides: &[Override],
    limits: &QueryLimits,
) -> Result<Vec<Vec<GoldResult>>, BenchError> {
    let mut conn = db.connect()?;
    let mut all = Vec::with_capacity(questions.len());
    for question in questions {
        let mut results = Vec::new();
        for query in scoring_queries(question, overrides) {
            let outcome = conn.run(&query.sql, limits).map_err(|e| match e {
                QueryError::NetFired => BenchError::WallClock {
                    what: format!("the gold query of question `{}`", question.id),
                    seconds: limits.wall_clock.as_secs(),
                },
                QueryError::Bench(e) => e,
            })?;
            match outcome {
                QueryOutcome::Rows {
                    result,
                    instructions,
                } => results.push(GoldResult {
                    query,
                    result,
                    instructions,
                }),
                QueryOutcome::OverLimit { .. } => {
                    return Err(BenchError::GoldOverLimit {
                        question: question.id.clone(),
                        limit: limits.instructions,
                    })
                }
                QueryOutcome::Failed(message) => {
                    return Err(BenchError::GoldQuery {
                        question: question.id.clone(),
                        message,
                    })
                }
                QueryOutcome::NotReadOnly => {
                    return Err(BenchError::GoldQuery {
                        question: question.id.clone(),
                        message: "statement is not read-only".into(),
                    })
                }
            }
        }
        all.push(results);
    }
    Ok(all)
}
