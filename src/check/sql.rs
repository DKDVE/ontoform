//! SQL in metric filters and rule predicates: parsing one SQLite expression (01.3, 01.4, 01.7)
//! and listing the tables and columns it names.

use std::ops::ControlFlow;

use sqlparser::ast::{
    Expr, Ident, ObjectName, Query, Select, SelectItem, TableFactor, Visit, Visitor,
};
use sqlparser::dialect::SQLiteDialect;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::Token;

/// Parses `text` as exactly one expression in `sqlparser`'s SQLite dialect.
///
/// # Errors
///
/// The parser's message, or a message saying that text follows the expression (for example
/// `a = 1; DROP TABLE x`).
pub(crate) fn parse_expression(text: &str) -> Result<Expr, String> {
    let dialect = SQLiteDialect {};
    let mut parser = Parser::new(&dialect)
        .try_with_sql(text)
        .map_err(|e| e.to_string())?;
    let expr = parser.parse_expr().map_err(|e| e.to_string())?;
    let next = parser.peek_token();
    if next.token != Token::EOF {
        return Err(format!(
            "text after the expression, starting at `{}`",
            next.token
        ));
    }
    Ok(expr)
}

/// A table the expression brings in with `FROM` (in a subquery) or a join.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Relation {
    /// The table's name, or `None` for a derived table such as `(SELECT ...) AS d`.
    pub(crate) table: Option<String>,
    /// The alias the expression gives it, if any.
    pub(crate) alias: Option<String>,
}

/// A column the expression names: `name` or `qualifier.name`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ColumnRef {
    /// The table or alias before the dot, if any.
    pub(crate) qualifier: Option<String>,
    /// The column name.
    pub(crate) name: String,
}

/// What an expression refers to, in the order the visitor meets it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Refs {
    /// Tables brought in by `FROM` clauses of subqueries, with their aliases.
    pub(crate) relations: Vec<Relation>,
    /// Column references: every `Identifier` and `CompoundIdentifier`.
    pub(crate) columns: Vec<ColumnRef>,
    /// Names the expression defines for its own use: CTE names (`WITH x AS ...`), which count
    /// as derived tables, and projection aliases (`SELECT a AS b ... ORDER BY b`).
    pub(crate) defined_columns: Vec<String>,
}

impl Refs {
    /// Whether `name` is a projection alias the expression defines, ignoring ASCII case.
    pub(crate) fn defines_column(&self, name: &str) -> bool {
        self.defined_columns
            .iter()
            .any(|c| c.eq_ignore_ascii_case(name))
    }

    /// The relation whose alias (or, without one, table name) is `name`, ignoring ASCII case.
    pub(crate) fn relation(&self, name: &str) -> Option<&Relation> {
        self.relations
            .iter()
            .find(|r| {
                r.alias
                    .as_deref()
                    .is_some_and(|a| a.eq_ignore_ascii_case(name))
            })
            .or_else(|| {
                self.relations.iter().find(|r| {
                    r.alias.is_none()
                        && r.table
                            .as_deref()
                            .is_some_and(|t| t.eq_ignore_ascii_case(name))
                })
            })
    }
}

/// Collects [`Refs`] while `sqlparser` walks the expression, subqueries included.
#[derive(Default)]
struct Collect {
    refs: Refs,
}

impl Visitor for Collect {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        for cte in query.with.iter().flat_map(|with| &with.cte_tables) {
            self.refs.relations.push(Relation {
                table: None,
                alias: Some(cte.alias.name.value.clone()),
            });
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        for item in &select.projection {
            if let SelectItem::ExprWithAlias { alias, .. } = item {
                self.refs.defined_columns.push(alias.value.clone());
            }
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        match factor {
            TableFactor::Table { name, alias, .. } => self.refs.relations.push(Relation {
                table: Some(last_part(name)),
                alias: alias.as_ref().map(|a| a.name.value.clone()),
            }),
            TableFactor::Derived {
                alias: Some(alias), ..
            } => self.refs.relations.push(Relation {
                table: None,
                alias: Some(alias.name.value.clone()),
            }),
            _ => {}
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        match expr {
            Expr::Identifier(ident) => self.refs.columns.push(ColumnRef {
                qualifier: None,
                name: ident.value.clone(),
            }),
            Expr::CompoundIdentifier(parts) => {
                if let [.., qualifier, name] = parts.as_slice() {
                    self.refs.columns.push(ColumnRef {
                        qualifier: Some(qualifier.value.clone()),
                        name: name.value.clone(),
                    });
                }
            }
            _ => {}
        }
        ControlFlow::Continue(())
    }
}

/// The tables and columns `expr` names.
pub(crate) fn references(expr: &Expr) -> Refs {
    let mut collect = Collect::default();
    // The visitor never breaks.
    let _ = expr.visit(&mut collect);
    collect.refs
}

/// The last part of a possibly qualified table name.
fn last_part(name: &ObjectName) -> String {
    name.0
        .last()
        .and_then(|part| part.as_ident())
        .map(|ident: &Ident| ident.value.clone())
        .unwrap_or_else(|| name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refs(text: &str) -> Refs {
        references(&parse_expression(text).unwrap())
    }

    fn column(qualifier: Option<&str>, name: &str) -> ColumnRef {
        ColumnRef {
            qualifier: qualifier.map(str::to_owned),
            name: name.to_owned(),
        }
    }

    #[test]
    fn columns_in_subqueries_are_found() {
        let found = refs("c.x IS NULL AND y > 3 AND EXISTS (SELECT 1 FROM T t2 WHERE t2.z = 1)");
        assert_eq!(
            found.columns,
            vec![
                column(Some("c"), "x"),
                column(None, "y"),
                column(Some("t2"), "z")
            ]
        );
        assert_eq!(
            found.relations,
            vec![Relation {
                table: Some("T".into()),
                alias: Some("t2".into())
            }]
        );
    }

    #[test]
    fn functions_literals_and_stars_are_not_columns() {
        let found = refs("upper(a) = 'X' AND (SELECT count(*) FROM T) > 0 AND b IS NOT NULL");
        assert_eq!(found.columns, vec![column(None, "a"), column(None, "b")]);
    }

    #[test]
    fn ctes_and_projection_aliases_are_defined_names() {
        let found =
            refs("EXISTS (WITH x AS (SELECT 1 AS one) SELECT avg(a) AS m FROM x ORDER BY m)");
        assert_eq!(found.relation("x").map(|r| r.table.is_none()), Some(true));
        assert!(found.defines_column("M"));
        assert!(found.defines_column("one"));
    }

    #[test]
    fn double_quoted_names_are_columns() {
        assert_eq!(refs("\"a b\" = 1").columns, vec![column(None, "a b")]);
    }

    #[test]
    fn aliases_resolve_before_table_names() {
        let found =
            refs("EXISTS (SELECT 1 FROM A x JOIN B ON x.k = B.k JOIN (SELECT 1) AS d ON 1 = 1)");
        assert_eq!(
            found.relation("X").and_then(|r| r.table.as_deref()),
            Some("A")
        );
        assert_eq!(
            found.relation("b").and_then(|r| r.table.as_deref()),
            Some("B")
        );
        assert_eq!(found.relation("d").map(|r| r.table.is_none()), Some(true));
        assert_eq!(found.relation("A"), None);
    }

    #[test]
    fn one_expression_parses() {
        assert!(parse_expression("Claim_Close_Date IS NULL").is_ok());
        assert!(parse_expression("a = 1 AND EXISTS (SELECT 1 FROM T t WHERE t.x = a)").is_ok());
    }

    #[test]
    fn anything_else_is_refused() {
        assert!(parse_expression("a = 1; DROP TABLE x").is_err());
        assert!(parse_expression("a = 1 b").is_err());
        assert!(parse_expression("").is_err());
        assert!(parse_expression("a = ").is_err());
    }
}
