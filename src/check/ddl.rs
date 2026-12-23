//! The checks that need the DDL (spec 01, AC2): every code whose `needs_ddl` is `true`.
//!
//! Cascades (How, Cascades): a concept whose table is unknown gets no column findings; a
//! relationship with an unknown side gets no join findings; a metric whose concept is unknown,
//! abstract or has an unknown table gets no measure or filter findings.

use crate::ontology::{Concept, Located, Ontology};
use crate::schema::{Schema, Table};

use super::free::find_concept;
use super::sql::{parse_expression, references, Refs};
use super::{Code, Diagnostic};

/// Runs every DDL check on `ontology`, unsorted.
pub(crate) fn check(ontology: &Ontology, schema: &Schema, out: &mut Vec<Diagnostic>) {
    for concept in &ontology.concepts {
        concept_columns(concept, schema, out);
    }
    for relationship in &ontology.relationships {
        let (Some(from), Some(to)) = (
            find_concept(ontology, &relationship.from.value),
            find_concept(ontology, &relationship.to.value),
        ) else {
            continue;
        };
        for pair in &relationship.join {
            join_column(
                &relationship.name.value,
                from,
                &pair.value.from,
                schema,
                out,
            );
            join_column(&relationship.name.value, to, &pair.value.to, schema, out);
        }
    }
    for metric in &ontology.metrics {
        let Some(concept) = find_concept(ontology, &metric.concept.value) else {
            continue;
        };
        let Some(table) = concept
            .table
            .as_ref()
            .and_then(|table| schema.table(&table.value))
        else {
            continue;
        };
        let name = &metric.name.value;
        let measure = &metric.measure;
        if table.column(&measure.value).is_none() {
            if schema.tables_with_column(&measure.value).next().is_some() {
                out.push(Diagnostic::new(
                    Code::ColumnOutsideConcept,
                    measure.pos,
                    format!(
                        "metric `{name}` measures `{}`, which is not a column of its concept's table `{}`",
                        measure.value, table.name
                    ),
                ));
            } else {
                out.push(Diagnostic::new(
                    Code::UnknownMeasureColumn,
                    measure.pos,
                    format!(
                        "metric `{name}` measures `{}`, which is in no table of the DDL",
                        measure.value
                    ),
                ));
            }
        }
        if let Some(filter) = &metric.filter {
            let what = format!("the filter of metric `{name}`");
            sql_references(&what, filter, Some(table), schema, out);
        }
    }
    for rule in &ontology.rules {
        if let Some(predicate) = &rule.predicate {
            let what = format!("the predicate of rule `{}`", rule.name.value);
            sql_references(&what, predicate, None, schema, out);
        }
    }
}

/// `unknown-table`, `unknown-column` and `unknown-key-column` for one concept.
fn concept_columns(concept: &Concept, schema: &Schema, out: &mut Vec<Diagnostic>) {
    let Some(table_name) = &concept.table else {
        return;
    };
    let name = &concept.name.value;
    let Some(table) = schema.table(&table_name.value) else {
        out.push(Diagnostic::new(
            Code::UnknownTable,
            table_name.pos,
            format!(
                "concept `{name}` maps to table `{}`, which is not in the DDL",
                table_name.value
            ),
        ));
        return;
    };
    for attribute in &concept.attributes {
        if table.column(&attribute.column.value).is_none() {
            out.push(Diagnostic::new(
                Code::UnknownColumn,
                attribute.column.pos,
                format!(
                    "attribute `{}` of concept `{name}` maps to `{}`, which is not a column of table `{}`",
                    attribute.name.value, attribute.column.value, table.name
                ),
            ));
        }
    }
    if let Some(key) = &concept.key {
        for column in &key.value {
            if table.column(column).is_none() {
                out.push(Diagnostic::new(
                    Code::UnknownKeyColumn,
                    key.pos,
                    format!(
                        "the key of concept `{name}` names `{column}`, which is not a column of table `{}`",
                        table.name
                    ),
                ));
            }
        }
    }
}

/// `unknown-join-column` for one side of one join pair.
fn join_column(
    relationship: &str,
    concept: &Concept,
    column: &Located<String>,
    schema: &Schema,
    out: &mut Vec<Diagnostic>,
) {
    let concept_name = &concept.name.value;
    let Some(table_name) = &concept.table else {
        out.push(Diagnostic::new(
            Code::UnknownJoinColumn,
            column.pos,
            format!(
                "relationship `{relationship}` joins on `{}` of concept `{concept_name}`, which has no table",
                column.value
            ),
        ));
        return;
    };
    // An unknown table is reported once, as `unknown-table`.
    let Some(table) = schema.table(&table_name.value) else {
        return;
    };
    if table.column(&column.value).is_none() {
        out.push(Diagnostic::new(
            Code::UnknownJoinColumn,
            column.pos,
            format!(
                "relationship `{relationship}` joins on `{}`, which is not a column of table `{}` (concept `{concept_name}`)",
                column.value, table.name
            ),
        ));
    }
}

/// `unknown-sql-table`, `unknown-sql-column` and `column-outside-concept` for a filter (with
/// its concept's `table`) or a predicate (`table` is `None`). Reported at the string's start.
fn sql_references(
    what: &str,
    text: &Located<String>,
    table: Option<&Table>,
    schema: &Schema,
    out: &mut Vec<Diagnostic>,
) {
    // A text that does not parse is `invalid-filter` or `invalid-predicate`, a free code.
    let Ok(expr) = parse_expression(&text.value) else {
        return;
    };
    let refs = references(&expr);
    let mut found = Vec::new();
    for relation in &refs.relations {
        if let Some(name) = &relation.table {
            // `FROM x` where `x` is a CTE the expression defines is not a DDL table.
            let cte = refs.relation(name).is_some_and(|r| r.table.is_none());
            if schema.table(name).is_none() && !cte {
                found.push((
                    Code::UnknownSqlTable,
                    format!("{what} names table `{name}`, which is not in the DDL"),
                ));
            }
        }
    }
    let derived = refs.relations.iter().any(|r| r.table.is_none());
    for column in &refs.columns {
        let name = &column.name;
        match &column.qualifier {
            Some(qualifier) => {
                if let Some(relation) = refs.relation(qualifier) {
                    // A derived table's columns are not known; a table not in the DDL is
                    // reported above.
                    let Some(table) = relation.table.as_deref().and_then(|t| schema.table(t))
                    else {
                        continue;
                    };
                    if table.column(name).is_none() {
                        found.push(not_in_table(what, qualifier, name, table));
                    }
                } else if let Some(named) = schema.table(qualifier) {
                    if named.column(name).is_none() {
                        found.push(not_in_table(what, qualifier, name, named));
                    } else if table.is_some_and(|t| !allowed(t, named, &refs, schema)) {
                        found.push((
                            Code::ColumnOutsideConcept,
                            format!(
                                "{what} names `{qualifier}.{name}`, outside its concept's table `{}`",
                                table.map(|t| t.name.as_str()).unwrap_or_default()
                            ),
                        ));
                    }
                } else {
                    found.push((
                        Code::UnknownSqlTable,
                        format!(
                            "{what} names `{qualifier}.{name}`, but `{qualifier}` is neither a table of the DDL nor an alias the expression defines"
                        ),
                    ));
                }
            }
            None => {
                let visible = match table {
                    Some(table) => {
                        table.column(name).is_some()
                            || refs
                                .relations
                                .iter()
                                .filter_map(|r| r.table.as_deref().and_then(|t| schema.table(t)))
                                .any(|t| t.column(name).is_some())
                    }
                    None => schema.tables_with_column(name).next().is_some(),
                };
                if visible || derived || refs.defines_column(name) {
                    continue;
                }
                if let (Some(table), Some(_)) = (table, schema.tables_with_column(name).next()) {
                    found.push((
                        Code::ColumnOutsideConcept,
                        format!(
                            "{what} names `{name}`, which is not a column of its concept's table `{}`",
                            table.name
                        ),
                    ));
                } else {
                    found.push((
                        Code::UnknownSqlColumn,
                        format!("{what} names `{name}`, which is in no table it can refer to"),
                    ));
                }
            }
        }
    }
    found.sort();
    found.dedup();
    out.extend(
        found
            .into_iter()
            .map(|(code, message)| Diagnostic::new(code, text.pos, message)),
    );
}

/// Whether a filter of a metric on `concept_table` may name `named`: its own table, or one its
/// subqueries bring in.
fn allowed(concept_table: &Table, named: &Table, refs: &Refs, schema: &Schema) -> bool {
    named.name.eq_ignore_ascii_case(&concept_table.name)
        || refs
            .relations
            .iter()
            .filter_map(|r| r.table.as_deref().and_then(|t| schema.table(t)))
            .any(|t| t.name.eq_ignore_ascii_case(&named.name))
}

/// `unknown-sql-column` for `qualifier.name` whose table has no such column.
fn not_in_table(what: &str, qualifier: &str, name: &str, table: &Table) -> (Code, String) {
    (
        Code::UnknownSqlColumn,
        format!(
            "{what} names `{qualifier}.{name}`, but table `{}` has no column `{name}`",
            table.name
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::parse_ddl;

    fn schema() -> Schema {
        parse_ddl(
            "CREATE TABLE Orders (Order_Id int, Customer_Id int, Amount int)\n\
             CREATE TABLE Customer (Customer_Id int, Segment_Code varchar(5))\n",
        )
        .unwrap()
    }

    /// The codes `text` gives as a filter of a metric on `Orders`, or as a rule predicate.
    fn codes(text: &str, filter: bool) -> Vec<Code> {
        let schema = schema();
        let table = schema.table("Orders");
        let located = Located {
            value: text.to_owned(),
            pos: crate::ontology::Pos::START,
        };
        let mut out = Vec::new();
        sql_references(
            "x",
            &located,
            filter.then_some(table).flatten(),
            &schema,
            &mut out,
        );
        out.into_iter().map(|d| d.code).collect()
    }

    #[test]
    fn filters_resolve_against_their_table_and_subqueries() {
        assert!(codes("Amount > 0 AND orders.amount < 10", true).is_empty());
        assert!(codes(
            "EXISTS (SELECT 1 FROM Customer c WHERE c.Customer_Id = Orders.Customer_Id AND Segment_Code = 'R')",
            true
        )
        .is_empty());
        assert_eq!(
            codes("Segment_Code = 'R'", true),
            vec![Code::ColumnOutsideConcept]
        );
        assert_eq!(
            codes("Customer.Segment_Code = 'R'", true),
            vec![Code::ColumnOutsideConcept]
        );
        assert_eq!(codes("Nope = 1", true), vec![Code::UnknownSqlColumn]);
        assert_eq!(codes("o.Amount = 1", true), vec![Code::UnknownSqlTable]);
        assert_eq!(
            codes("EXISTS (SELECT 1 FROM Missing m WHERE m.x = 1)", true),
            vec![Code::UnknownSqlTable]
        );
    }

    #[test]
    fn predicates_resolve_against_every_table() {
        assert!(codes("Segment_Code = 'R' OR Amount > 0", false).is_empty());
        assert!(codes("\"Amount\" > 0", false).is_empty());
        assert_eq!(
            codes("Orders.Segment_Code = 'R'", false),
            vec![Code::UnknownSqlColumn]
        );
        assert_eq!(codes("Nope = 1", false), vec![Code::UnknownSqlColumn]);
        assert_eq!(
            codes("Order.Amount = 1", false),
            vec![Code::UnknownSqlTable]
        );
        assert!(codes(
            "EXISTS (SELECT 1 FROM Customer AS k WHERE k.Segment_Code = 'R')",
            false
        )
        .is_empty());
    }

    #[test]
    fn ctes_and_projection_aliases_are_not_unknown() {
        assert!(codes(
            "EXISTS (WITH x AS (SELECT Customer_Id FROM Customer) SELECT 1 FROM x WHERE x.Customer_Id = Orders.Customer_Id)",
            true
        )
        .is_empty());
        assert!(codes(
            "Amount > (SELECT avg(Amount) AS a FROM Orders o2 ORDER BY a)",
            true
        )
        .is_empty());
    }

    #[test]
    fn one_finding_per_reference() {
        assert_eq!(
            codes("Nope = 1 OR Nope = 2", false),
            vec![Code::UnknownSqlColumn]
        );
    }
}
