//! The public model of `ontology.toml` (spec 01, How, Modules and public API).
//!
//! Later items read only these types, never the `toml` crate's. Fields that `check` validates
//! (cardinality, aggregation, values) keep what the file wrote, so a bad value is a diagnostic,
//! not a parse error.

use std::collections::BTreeMap;

use super::pos::Pos;

/// A value together with the position of what the file wrote for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located<T> {
    /// The value.
    pub value: T,
    /// Where the value starts in the file.
    pub pos: Pos,
}

/// The result of reading `ontology.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Parsed {
    /// The file is format 1, which this binary reads.
    Supported(Ontology),
    /// The file declares a format other than the integer `1`; nothing else was read (AC8).
    Unsupported {
        /// The `format` value as the file wrote it, in TOML syntax.
        found: String,
        /// Where the `format` value is.
        pos: Pos,
    },
}

/// A whole ontology file of format 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ontology {
    /// Where `format = 1` is, or `None` if the file has no `format`.
    pub format: Option<Pos>,
    /// The ontology's name; `None` if the file has none.
    pub name: Option<Located<String>>,
    /// The optional base IRI (item 05, Decision 05.4).
    pub base_iri: Option<String>,
    /// The optional description.
    pub description: Option<String>,
    /// The concepts, in file order.
    pub concepts: Vec<Concept>,
    /// The relationships, in file order.
    pub relationships: Vec<Relationship>,
    /// The metrics, in file order.
    pub metrics: Vec<Metric>,
    /// The rules, in file order.
    pub rules: Vec<Rule>,
}

/// A business concept, mapped to at most one table (01.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Concept {
    /// The concept's name, which is also its label.
    pub name: Located<String>,
    /// The table it maps to; `None` makes the concept abstract.
    pub table: Option<Located<String>>,
    /// The key columns (01.12).
    pub key: Option<Located<Vec<String>>>,
    /// The optional description.
    pub description: Option<String>,
    /// The name this concept had before a rename (item 06, Decision 06.2).
    pub renamed_from: Option<String>,
    /// The attributes, in file order.
    pub attributes: Vec<Attribute>,
    /// Where the concept's entry starts.
    pub pos: Pos,
}

/// An attribute of a concept, mapped to a column of the concept's table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute {
    /// The attribute's name.
    pub name: Located<String>,
    /// The column it maps to.
    pub column: Located<String>,
    /// The stored values and their meanings (01.18).
    pub values: Option<Located<Values>>,
    /// The optional description.
    pub description: Option<String>,
    /// The name this attribute had before a rename.
    pub renamed_from: Option<String>,
    /// Where the attribute's entry starts.
    pub pos: Pos,
}

/// An attribute's `values`, as the file wrote them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Values {
    /// A non-empty table of non-empty stored values to non-empty meanings.
    Map(BTreeMap<String, String>),
    /// Anything else, with the reason it is malformed (`invalid-values`).
    Malformed(String),
}

/// A link between two concepts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relationship {
    /// The relationship's name, unique among relationships (plan decision P4).
    pub name: Located<String>,
    /// The concept the relationship starts from.
    pub from: Located<String>,
    /// The concept the relationship goes to.
    pub to: Located<String>,
    /// The cardinality as written; see [`Cardinality::parse`].
    pub cardinality: Located<String>,
    /// The join column pairs; empty when the file gives none or `join = []`.
    pub join: Vec<Located<JoinPair>>,
    /// The optional description.
    pub description: Option<String>,
    /// The name this relationship had before a rename (plan decision P5).
    pub renamed_from: Option<String>,
    /// Where the relationship's entry starts.
    pub pos: Pos,
}

/// One pair of join columns: a column of `from`'s table and one of `to`'s table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinPair {
    /// The column of the `from` concept's table.
    pub from: Located<String>,
    /// The column of the `to` concept's table.
    pub to: Located<String>,
}

/// A metric: an aggregation over a column of one concept's table (01.3, 01.10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Metric {
    /// The metric's name.
    pub name: Located<String>,
    /// The concept the metric belongs to.
    pub concept: Located<String>,
    /// The aggregation as written; see [`Aggregation::parse`].
    pub aggregation: Located<String>,
    /// The measured column.
    pub measure: Located<String>,
    /// An optional SQLite boolean expression over the concept's columns.
    pub filter: Option<Located<String>>,
    /// Optional attribute names of the concept to group by (01.14).
    pub grain: Option<Vec<Located<String>>>,
    /// The optional description.
    pub description: Option<String>,
    /// The name this metric had before a rename.
    pub renamed_from: Option<String>,
    /// Where the metric's entry starts.
    pub pos: Pos,
}

/// A business rule (01.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    /// The rule's name.
    pub name: Located<String>,
    /// The rule in plain text.
    pub statement: String,
    /// An optional SQLite boolean expression; never evaluated.
    pub predicate: Option<Located<String>>,
    /// The optional description.
    pub description: Option<String>,
    /// The name this rule had before a rename.
    pub renamed_from: Option<String>,
    /// Where the rule's entry starts.
    pub pos: Pos,
}

/// The four cardinalities a relationship may have (01.16).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Cardinality {
    /// `one-to-one`
    OneToOne,
    /// `one-to-many`
    OneToMany,
    /// `many-to-one`
    ManyToOne,
    /// `many-to-many`
    ManyToMany,
}

impl Cardinality {
    /// All four, in the order of 01.16.
    pub const ALL: [Cardinality; 4] = [
        Cardinality::OneToOne,
        Cardinality::OneToMany,
        Cardinality::ManyToOne,
        Cardinality::ManyToMany,
    ];

    /// Reads the kebab-case name; `None` for anything else.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.as_str() == text)
    }

    /// The kebab-case name.
    pub fn as_str(self) -> &'static str {
        match self {
            Cardinality::OneToOne => "one-to-one",
            Cardinality::OneToMany => "one-to-many",
            Cardinality::ManyToOne => "many-to-one",
            Cardinality::ManyToMany => "many-to-many",
        }
    }
}

/// The aggregations a metric may use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Aggregation {
    /// `count`
    Count,
    /// `count-distinct`
    CountDistinct,
    /// `sum`
    Sum,
    /// `avg`
    Avg,
    /// `min`
    Min,
    /// `max`
    Max,
}

impl Aggregation {
    /// All six.
    pub const ALL: [Aggregation; 6] = [
        Aggregation::Count,
        Aggregation::CountDistinct,
        Aggregation::Sum,
        Aggregation::Avg,
        Aggregation::Min,
        Aggregation::Max,
    ];

    /// Reads the kebab-case name; `None` for anything else.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.as_str() == text)
    }

    /// The kebab-case name.
    pub fn as_str(self) -> &'static str {
        match self {
            Aggregation::Count => "count",
            Aggregation::CountDistinct => "count-distinct",
            Aggregation::Sum => "sum",
            Aggregation::Avg => "avg",
            Aggregation::Min => "min",
            Aggregation::Max => "max",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enum_names_round_trip() {
        for c in Cardinality::ALL {
            assert_eq!(Cardinality::parse(c.as_str()), Some(c));
        }
        for a in Aggregation::ALL {
            assert_eq!(Aggregation::parse(a.as_str()), Some(a));
        }
        assert_eq!(Cardinality::parse("many_to_one"), None);
        assert_eq!(Aggregation::parse("COUNT"), None);
    }
}
