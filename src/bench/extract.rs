//! Extracting the SQL from a reply and classifying the reply (spec 00, Decision 00.11, plan
//! decisions P2, P3).

use std::fmt;
use std::ops::ControlFlow;

use sqlparser::ast::{Query, SetExpr, Statement, Visit, Visitor};
use sqlparser::dialect::SQLiteDialect;
use sqlparser::parser::Parser;

use super::db::{Database, QueryError, QueryLimits, QueryOutcome};
use super::overrides::GoldResult;
use super::score::score;

/// Prefix of a cached response that records a reply cut off at `max_tokens` (P2). It starts
/// with a NUL character, which no real reply does.
pub const CUT_OFF_MARKER: &str = "\u{0}ontoform:cut_off\u{0}";

/// Why a reply has no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoAnswerReason {
    /// The reply was cut off at `max_tokens` (P2).
    CutOff,
    /// No SQL was found in the reply (P3).
    NoSql,
}

impl NoAnswerReason {
    /// The name used in the report.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CutOff => "cut_off",
            Self::NoSql => "no_sql",
        }
    }
}

impl fmt::Display for NoAnswerReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Why a reply's SQL is invalid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InvalidReason {
    /// It failed to prepare or execute.
    Error,
    /// It is not read-only (00.19).
    Write,
    /// It passed the SQLite instruction limit (P1).
    OverLimit,
}

/// The outcome of one reply (00.11): exactly one of four.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Outcome {
    /// Its result matches a gold result.
    Correct,
    /// Its SQL ran but the result does not match.
    Wrong,
    /// Its SQL failed, writes, or passed the instruction limit.
    Invalid(InvalidReason),
    /// The reply holds no SQL.
    NoAnswer(NoAnswerReason),
}

/// Extracts the SQL of a reply.
///
/// In order: a reply starting with [`CUT_OFF_MARKER`] is [`NoAnswerReason::CutOff`]; the first
/// fenced block tagged `sql` or `sqlite` (ASCII case ignored), else the first untagged fenced
/// block, is the SQL, run as written so a fenced write or broken query scores `invalid` (00.11,
/// AC14), and an empty block is [`NoAnswerReason::NoSql`]; a block with any other tag is not
/// SQL; a reply with no fenced block is the SQL if it parses as exactly one read-only query
/// (P3), otherwise [`NoAnswerReason::NoSql`].
///
/// # Errors
///
/// The [`NoAnswerReason`] when the reply has no SQL.
pub fn extract_sql(reply: &str) -> Result<String, NoAnswerReason> {
    if reply.starts_with(CUT_OFF_MARKER) {
        return Err(NoAnswerReason::CutOff);
    }
    let blocks = fenced_blocks(reply);
    if !blocks.is_empty() {
        let chosen = blocks
            .iter()
            .find(|(tag, _)| tag.eq_ignore_ascii_case("sql") || tag.eq_ignore_ascii_case("sqlite"))
            .or_else(|| blocks.iter().find(|(tag, _)| tag.is_empty()));
        return match chosen {
            Some((_, body)) if !body.trim().is_empty() => Ok(body.trim().to_owned()),
            _ => Err(NoAnswerReason::NoSql),
        };
    }
    let bare = reply.trim();
    if is_single_read_only_query(bare) {
        Ok(bare.to_owned())
    } else {
        Err(NoAnswerReason::NoSql)
    }
}

/// The fenced blocks of `text` as `(tag, body)`, in order. An unclosed block runs to the end.
fn fenced_blocks(text: &str) -> Vec<(String, String)> {
    let mut blocks = Vec::new();
    let mut open: Option<(String, Vec<&str>)> = None;
    for line in text.lines() {
        let trimmed = line.trim();
        match open.take() {
            None => {
                if let Some(tag) = trimmed.strip_prefix("```") {
                    open = Some((tag.trim().to_owned(), Vec::new()));
                }
            }
            Some((tag, mut body)) => {
                if trimmed.starts_with("```") {
                    blocks.push((tag, body.join("\n")));
                } else {
                    body.push(line);
                    open = Some((tag, body));
                }
            }
        }
    }
    if let Some((tag, body)) = open {
        blocks.push((tag, body.join("\n")));
    }
    blocks
}

/// Rejects a query whose body, or any nested query's body, is not a plain query expression.
struct ReadOnlyBodies;

impl Visitor for ReadOnlyBodies {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        if body_is_read_only(&query.body) {
            ControlFlow::Continue(())
        } else {
            ControlFlow::Break(())
        }
    }
}

fn body_is_read_only(body: &SetExpr) -> bool {
    match body {
        SetExpr::Select(_) | SetExpr::Values(_) | SetExpr::Table(_) => true,
        SetExpr::Query(query) => body_is_read_only(&query.body),
        SetExpr::SetOperation { left, right, .. } => {
            body_is_read_only(left) && body_is_read_only(right)
        }
        _ => false,
    }
}

/// Whether `sql` parses as exactly one `Query` statement whose every body is read-only (P3).
fn is_single_read_only_query(sql: &str) -> bool {
    let Ok(statements) = Parser::parse_sql(&SQLiteDialect {}, sql) else {
        return false;
    };
    match statements.as_slice() {
        [statement @ Statement::Query(_)] => {
            statement.visit(&mut ReadOnlyBodies) == ControlFlow::Continue(())
        }
        _ => false,
    }
}

/// Classifies one reply: extracts its SQL, runs it on a fresh read-only connection and scores
/// its result against the question's gold results.
///
/// # Errors
///
/// The [`QueryError`] of the run: the wall-clock net fired, or the connection failed.
pub fn judge_reply(
    reply: &str,
    db: &Database,
    gold: &[GoldResult],
    limits: &QueryLimits,
) -> Result<Outcome, QueryError> {
    let sql = match extract_sql(reply) {
        Ok(sql) => sql,
        Err(reason) => return Ok(Outcome::NoAnswer(reason)),
    };
    Ok(match db.query(&sql, limits)? {
        QueryOutcome::Rows { result, .. } => {
            if score(&result, gold) {
                Outcome::Correct
            } else {
                Outcome::Wrong
            }
        }
        QueryOutcome::Failed(_) => Outcome::Invalid(InvalidReason::Error),
        QueryOutcome::NotReadOnly => Outcome::Invalid(InvalidReason::Write),
        QueryOutcome::OverLimit { .. } => Outcome::Invalid(InvalidReason::OverLimit),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tagged_block_wins_over_untagged() {
        let reply = "Here:\n```\nSELECT 2\n```\n```SQL\nSELECT 1\n```";
        assert_eq!(extract_sql(reply).unwrap(), "SELECT 1");
    }

    #[test]
    fn sql_sqlite_and_untagged_fences_are_sql() {
        for reply in [
            "```sql\nSELECT 1\n```",
            "```SQLite\nSELECT 1\n```",
            "```sqlite\nSELECT 1\n```",
            "Answer:\n```\nSELECT 1\n```",
        ] {
            assert_eq!(extract_sql(reply).unwrap(), "SELECT 1", "{reply}");
        }
        // A fenced write is still extracted and scored invalid when run (AC14).
        assert_eq!(
            extract_sql("```sqlite\nDELETE FROM claim\n```").unwrap(),
            "DELETE FROM claim"
        );
        // Another tag is not SQL.
        assert_eq!(
            extract_sql("```python\nprint(1)\n```"),
            Err(NoAnswerReason::NoSql)
        );
        // An untagged block followed by a ```sql block picks the ```sql one.
        assert_eq!(
            extract_sql("```\nSELECT 2\n```\n```sql\nSELECT 3\n```").unwrap(),
            "SELECT 3"
        );
        // A sqlite-tagged block is preferred to an untagged one.
        assert_eq!(
            extract_sql("```\nSELECT 2\n```\n```sqlite\nSELECT 3\n```").unwrap(),
            "SELECT 3"
        );
    }

    #[test]
    fn untagged_block_is_used() {
        assert_eq!(extract_sql("```\nSELECT 2\n```").unwrap(), "SELECT 2");
    }

    #[test]
    fn empty_block_is_no_sql() {
        assert_eq!(extract_sql("```sql\n\n```"), Err(NoAnswerReason::NoSql));
    }

    #[test]
    fn bare_select_and_with_are_accepted() {
        assert_eq!(
            extract_sql("  SELECT count(*) FROM claim  ").unwrap(),
            "SELECT count(*) FROM claim"
        );
        assert!(extract_sql("WITH c AS (SELECT 1 AS x) SELECT x FROM c").is_ok());
    }

    #[test]
    fn bare_writes_and_prose_are_no_sql() {
        for reply in [
            "DELETE FROM claim",
            "WITH c AS (SELECT 1) DELETE FROM claim",
            "SELECT 1; SELECT 2",
            "The answer is SELECT 1 FROM claim, I think.",
        ] {
            assert_eq!(extract_sql(reply), Err(NoAnswerReason::NoSql), "{reply}");
        }
    }

    #[test]
    fn marker_is_cut_off() {
        let reply = format!("{CUT_OFF_MARKER}reply was cut off at 2048 tokens");
        assert_eq!(extract_sql(&reply), Err(NoAnswerReason::CutOff));
    }
}
