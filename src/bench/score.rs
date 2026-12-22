//! Comparing a reply's result with the gold result (spec 00, Decisions 00.4, 00.10, 00.14,
//! 00.16).

use std::cmp::Ordering;

use sqlparser::ast::Statement;
use sqlparser::dialect::SQLiteDialect;
use sqlparser::parser::Parser;

use super::db::{ResultSet, Value};
use super::overrides::GoldResult;

/// Relative tolerance for numbers (00.4).
pub const RELATIVE_TOLERANCE: f64 = 1e-6;

/// Whether rows are compared in order: the scoring SQL's top-level `SELECT` has `ORDER BY`
/// (00.10). SQL that `sqlparser` cannot read is treated as unordered.
pub fn is_ordered(sql: &str) -> bool {
    match Parser::parse_sql(&SQLiteDialect {}, sql) {
        Ok(statements) => matches!(
            statements.first(),
            Some(Statement::Query(query)) if query.order_by.is_some()
        ),
        Err(_) => false,
    }
}

/// Whether `answer` matches any of a question's gold results (00.14).
pub fn score(answer: &ResultSet, gold: &[GoldResult]) -> bool {
    gold.iter()
        .any(|g| results_equal(answer, &g.result, is_ordered(&g.query.sql)))
}

/// Whether two results are equal under 00.4 and 00.16: same number of columns; some
/// permutation of `answer`'s columns makes the rows equal, as sequences when `ordered`,
/// otherwise as multisets; numbers equal within [`RELATIVE_TOLERANCE`]; column names ignored.
///
/// Known edge: two rows within the tolerance of each other can sort in different orders in the
/// two results and give a false mismatch. With this data's two-decimal amounts it cannot happen.
pub fn results_equal(answer: &ResultSet, gold: &ResultSet, ordered: bool) -> bool {
    if answer.columns != gold.columns || answer.rows.len() != gold.rows.len() {
        return false;
    }
    let width = gold.columns;
    // Candidate gold columns for each answer column: those whose sorted values match.
    let gold_columns: Vec<Vec<&Value>> = (0..width).map(|c| sorted_column(gold, c)).collect();
    let candidates: Vec<Vec<usize>> = (0..width)
        .map(|a| {
            let column = sorted_column(answer, a);
            (0..width)
                .filter(|&g| {
                    column
                        .iter()
                        .zip(&gold_columns[g])
                        .all(|(x, y)| values_equal(x, y))
                })
                .collect()
        })
        .collect();
    let gold_rows = prepare_rows(gold.rows.iter().map(|row| row.iter().collect()), ordered);
    let mut assignment = vec![usize::MAX; width];
    let mut used = vec![false; width];
    search(
        0,
        &candidates,
        &mut assignment,
        &mut used,
        answer,
        &gold_rows,
        ordered,
    )
}

/// The values of one column, sorted by [`total_order`].
fn sorted_column(set: &ResultSet, column: usize) -> Vec<&Value> {
    let mut values: Vec<&Value> = set.rows.iter().map(|row| &row[column]).collect();
    values.sort_by(|a, b| total_order(a, b));
    values
}

/// Tries every candidate assignment of answer columns to gold columns, depth first.
fn search(
    column: usize,
    candidates: &[Vec<usize>],
    assignment: &mut [usize],
    used: &mut [bool],
    answer: &ResultSet,
    gold_rows: &[Vec<&Value>],
    ordered: bool,
) -> bool {
    if column == candidates.len() {
        return rows_match(answer, assignment, gold_rows, ordered);
    }
    for &g in &candidates[column] {
        if used[g] {
            continue;
        }
        used[g] = true;
        assignment[column] = g;
        if search(
            column + 1,
            candidates,
            assignment,
            used,
            answer,
            gold_rows,
            ordered,
        ) {
            return true;
        }
        used[g] = false;
    }
    false
}

/// Compares the answer, with column `a` moved to `assignment[a]`, with the gold rows.
fn rows_match(
    answer: &ResultSet,
    assignment: &[usize],
    gold_rows: &[Vec<&Value>],
    ordered: bool,
) -> bool {
    let width = assignment.len();
    let permuted = answer.rows.iter().map(|row| {
        let mut out: Vec<&Value> = vec![&Value::Null; width];
        for (a, &g) in assignment.iter().enumerate() {
            out[g] = &row[a];
        }
        out
    });
    let answer_rows = prepare_rows(permuted, ordered);
    answer_rows
        .iter()
        .zip(gold_rows)
        .all(|(x, y)| x.iter().zip(y.iter()).all(|(a, b)| values_equal(a, b)))
}

/// Collects rows, sorted by [`total_order`] when the comparison is unordered.
fn prepare_rows<'a>(
    rows: impl Iterator<Item = Vec<&'a Value>>,
    ordered: bool,
) -> Vec<Vec<&'a Value>> {
    let mut rows: Vec<Vec<&Value>> = rows.collect();
    if !ordered {
        rows.sort_by(|a, b| {
            a.iter()
                .zip(b.iter())
                .map(|(x, y)| total_order(x, y))
                .find(|o| *o != Ordering::Equal)
                .unwrap_or(Ordering::Equal)
        });
    }
    rows
}

/// A number, if the value is one.
fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Integer(i) => Some(*i as f64),
        Value::Real(r) => Some(*r),
        _ => None,
    }
}

/// Equality under 00.4: numbers within the relative tolerance; text, blobs and `NULL` exactly;
/// a number never equals text.
pub fn values_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Integer(x), Value::Integer(y)) => x == y,
        _ => match (number(a), number(b)) {
            (Some(x), Some(y)) => {
                x == y || (x - y).abs() <= RELATIVE_TOLERANCE * x.abs().max(y.abs())
            }
            (None, None) => a == b,
            _ => false,
        },
    }
}

/// A fixed total order: `NULL`, then numbers by value, then text, then blobs.
fn total_order(a: &Value, b: &Value) -> Ordering {
    let rank = |v: &Value| match v {
        Value::Null => 0,
        Value::Integer(_) | Value::Real(_) => 1,
        Value::Text(_) => 2,
        Value::Blob(_) => 3,
    };
    rank(a).cmp(&rank(b)).then_with(|| match (a, b) {
        (Value::Integer(x), Value::Integer(y)) => x.cmp(y),
        (Value::Text(x), Value::Text(y)) => x.cmp(y),
        (Value::Blob(x), Value::Blob(y)) => x.cmp(y),
        _ => match (number(a), number(b)) {
            (Some(x), Some(y)) => x.total_cmp(&y),
            _ => Ordering::Equal,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn set(rows: Vec<Vec<Value>>) -> ResultSet {
        ResultSet {
            columns: rows.first().map_or(0, Vec::len),
            rows,
        }
    }

    fn value() -> impl Strategy<Value = Value> {
        prop_oneof![
            Just(Value::Null),
            (0i64..5).prop_map(Value::Integer),
            (0i64..5).prop_map(|i| Value::Real(i as f64 + 0.25)),
            "[ab]{0,2}".prop_map(Value::Text),
        ]
    }

    fn result_set() -> impl Strategy<Value = ResultSet> {
        (1usize..4).prop_flat_map(|width| {
            prop::collection::vec(prop::collection::vec(value(), width), 0..6).prop_map(
                move |rows| ResultSet {
                    columns: width,
                    rows,
                },
            )
        })
    }

    #[test]
    fn order_by_at_top_level_only() {
        assert!(is_ordered("SELECT a FROM t ORDER BY a"));
        assert!(!is_ordered("SELECT a FROM (SELECT a FROM t ORDER BY a)"));
        assert!(!is_ordered("SELECT a FROM t"));
    }

    #[test]
    fn integer_equals_real_within_tolerance() {
        assert!(values_equal(&Value::Integer(3), &Value::Real(3.0)));
        assert!(!values_equal(&Value::Integer(3), &Value::Text("3".into())));
        assert!(values_equal(&Value::Null, &Value::Null));
        assert!(set(vec![]) == set(vec![]));
    }

    proptest! {
        #[test]
        fn shuffling_rows_or_columns_keeps_the_verdict(
            gold in result_set(),
            seed in any::<u64>(),
        ) {
            let mut rows = gold.rows.clone();
            let n = rows.len();
            if n > 1 {
                for i in 0..n {
                    let j = (seed as usize).wrapping_add(i * 7) % n;
                    rows.swap(i, j);
                }
            }
            let shift = (seed as usize) % gold.columns;
            let rotated: Vec<Vec<Value>> = rows
                .iter()
                .map(|row| {
                    let mut row = row.clone();
                    row.rotate_left(shift);
                    row
                })
                .collect();
            let answer = ResultSet { columns: gold.columns, rows: rotated };
            prop_assert!(results_equal(&answer, &gold, false));
        }

        #[test]
        fn unordered_comparison_is_symmetric(a in result_set(), b in result_set()) {
            prop_assert_eq!(results_equal(&a, &b, false), results_equal(&b, &a, false));
        }
    }
}
