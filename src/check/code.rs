//! The diagnostic codes of `check` (spec 01, How, answer 1).
//!
//! The names are stable from 0.1 (01.15): codes may be added, never renamed or removed.
//! [`Code::ALL`] and the exhaustive `match`es below are the single source of truth.

/// How serious a diagnostic is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    /// Makes `check` exit with code 1.
    Error,
    /// Makes `check` exit with code 1 only under `--deny-warnings` (01.8).
    Warning,
}

impl Severity {
    /// `error` or `warning`.
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        }
    }
}

/// A kind of problem `check` reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Code {
    /// `format` is not the integer `1` (AC8).
    UnsupportedFormatVersion,
    /// The file has no `format` key.
    MissingFormatVersion,
    /// The file has no top-level `name`, or it is empty.
    MissingName,
    /// A name is used twice in one namespace.
    DuplicateName,
    /// A relationship's `from`/`to` or a metric's `concept` names no concept.
    UnknownConcept,
    /// A metric's concept has no table.
    MetricOnAbstractConcept,
    /// A relationship between two concepts with tables has no `join` (plan decision P3).
    MissingJoin,
    /// `cardinality` is not one of the four values of 01.16.
    InvalidCardinality,
    /// `aggregation` is not one of the six supported.
    UnknownAggregation,
    /// A metric's `filter` does not parse as one SQLite expression.
    InvalidFilter,
    /// A rule's `predicate` does not parse as one SQLite expression.
    InvalidPredicate,
    /// A concept with a table has no `key`, or an empty one (01.12).
    MissingKey,
    /// A grain entry names no attribute of the metric's concept (01.14).
    UnknownGrain,
    /// An attribute's `values` is malformed (01.19, 01.20).
    InvalidValues,
    /// A concept without a table has attributes.
    AttributeWithoutTable,
    /// A concept has no table (01.13).
    AbstractConcept,
    /// A concept without a table has a `key` (01.17).
    KeyWithoutTable,
    /// A concept's `table` is not in the DDL.
    UnknownTable,
    /// An attribute's `column` is not in its concept's table.
    UnknownColumn,
    /// A `key` column is not in the concept's table.
    UnknownKeyColumn,
    /// A `join` column is not in the table of its side's concept.
    UnknownJoinColumn,
    /// A metric's `measure` is in no DDL table.
    UnknownMeasureColumn,
    /// A metric's measure or filter column is in the DDL but not in the concept's table (01.10).
    ColumnOutsideConcept,
    /// A filter or predicate names a table that is neither in the DDL nor an alias it defines.
    UnknownSqlTable,
    /// A filter or predicate names a column in no table it can refer to.
    UnknownSqlColumn,
}

impl Code {
    /// Every code, in the order of `tests/fixtures/codes.txt`.
    pub const ALL: [Code; 25] = [
        Code::UnsupportedFormatVersion,
        Code::MissingFormatVersion,
        Code::MissingName,
        Code::DuplicateName,
        Code::UnknownConcept,
        Code::MetricOnAbstractConcept,
        Code::MissingJoin,
        Code::InvalidCardinality,
        Code::UnknownAggregation,
        Code::InvalidFilter,
        Code::InvalidPredicate,
        Code::MissingKey,
        Code::UnknownGrain,
        Code::InvalidValues,
        Code::AttributeWithoutTable,
        Code::AbstractConcept,
        Code::KeyWithoutTable,
        Code::UnknownTable,
        Code::UnknownColumn,
        Code::UnknownKeyColumn,
        Code::UnknownJoinColumn,
        Code::UnknownMeasureColumn,
        Code::ColumnOutsideConcept,
        Code::UnknownSqlTable,
        Code::UnknownSqlColumn,
    ];

    /// The stable kebab-case name, printed as `error[<name>]` (01.15).
    pub fn name(self) -> &'static str {
        match self {
            Code::UnsupportedFormatVersion => "unsupported-format-version",
            Code::MissingFormatVersion => "missing-format-version",
            Code::MissingName => "missing-name",
            Code::DuplicateName => "duplicate-name",
            Code::UnknownConcept => "unknown-concept",
            Code::MetricOnAbstractConcept => "metric-on-abstract-concept",
            Code::MissingJoin => "missing-join",
            Code::InvalidCardinality => "invalid-cardinality",
            Code::UnknownAggregation => "unknown-aggregation",
            Code::InvalidFilter => "invalid-filter",
            Code::InvalidPredicate => "invalid-predicate",
            Code::MissingKey => "missing-key",
            Code::UnknownGrain => "unknown-grain",
            Code::InvalidValues => "invalid-values",
            Code::AttributeWithoutTable => "attribute-without-table",
            Code::AbstractConcept => "abstract-concept",
            Code::KeyWithoutTable => "key-without-table",
            Code::UnknownTable => "unknown-table",
            Code::UnknownColumn => "unknown-column",
            Code::UnknownKeyColumn => "unknown-key-column",
            Code::UnknownJoinColumn => "unknown-join-column",
            Code::UnknownMeasureColumn => "unknown-measure-column",
            Code::ColumnOutsideConcept => "column-outside-concept",
            Code::UnknownSqlTable => "unknown-sql-table",
            Code::UnknownSqlColumn => "unknown-sql-column",
        }
    }

    /// The code whose name is `name`.
    pub fn from_name(name: &str) -> Option<Code> {
        Code::ALL.into_iter().find(|code| code.name() == name)
    }

    /// Whether the code is an error or a warning.
    pub fn severity(self) -> Severity {
        match self {
            Code::AbstractConcept | Code::KeyWithoutTable => Severity::Warning,
            _ => Severity::Error,
        }
    }

    /// Whether the code needs the DDL; codes that do not run in
    /// [`check_without_schema`](super::check_without_schema) (AC9).
    pub fn needs_ddl(self) -> bool {
        match self {
            Code::UnsupportedFormatVersion
            | Code::MissingFormatVersion
            | Code::MissingName
            | Code::DuplicateName
            | Code::UnknownConcept
            | Code::MetricOnAbstractConcept
            | Code::MissingJoin
            | Code::InvalidCardinality
            | Code::UnknownAggregation
            | Code::InvalidFilter
            | Code::InvalidPredicate
            | Code::MissingKey
            | Code::UnknownGrain
            | Code::InvalidValues
            | Code::AttributeWithoutTable
            | Code::AbstractConcept
            | Code::KeyWithoutTable => false,
            Code::UnknownTable
            | Code::UnknownColumn
            | Code::UnknownKeyColumn
            | Code::UnknownJoinColumn
            | Code::UnknownMeasureColumn
            | Code::ColumnOutsideConcept
            | Code::UnknownSqlTable
            | Code::UnknownSqlColumn => true,
        }
    }

    /// The position of the code in [`Code::ALL`] and in `tests/fixtures/codes.txt`. The match
    /// is exhaustive, so a new variant does not compile until it is placed.
    pub fn index(self) -> usize {
        match self {
            Code::UnsupportedFormatVersion => 0,
            Code::MissingFormatVersion => 1,
            Code::MissingName => 2,
            Code::DuplicateName => 3,
            Code::UnknownConcept => 4,
            Code::MetricOnAbstractConcept => 5,
            Code::MissingJoin => 6,
            Code::InvalidCardinality => 7,
            Code::UnknownAggregation => 8,
            Code::InvalidFilter => 9,
            Code::InvalidPredicate => 10,
            Code::MissingKey => 11,
            Code::UnknownGrain => 12,
            Code::InvalidValues => 13,
            Code::AttributeWithoutTable => 14,
            Code::AbstractConcept => 15,
            Code::KeyWithoutTable => 16,
            Code::UnknownTable => 17,
            Code::UnknownColumn => 18,
            Code::UnknownKeyColumn => 19,
            Code::UnknownJoinColumn => 20,
            Code::UnknownMeasureColumn => 21,
            Code::ColumnOutsideConcept => 22,
            Code::UnknownSqlTable => 23,
            Code::UnknownSqlColumn => 24,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_lists_every_variant_once() {
        // `index()` is exhaustive, so every variant has a slot; each slot holding the variant
        // whose index it is rules out duplicates and swaps, and with 25 distinct indexes in 25
        // slots no variant can be missing.
        for (position, code) in Code::ALL.iter().enumerate() {
            assert_eq!(code.index(), position, "{}", code.name());
        }
        let mut indexes: Vec<usize> = Code::ALL.iter().map(|c| c.index()).collect();
        indexes.dedup();
        assert_eq!(indexes.len(), Code::ALL.len());
    }

    #[test]
    fn names_are_kebab_case_and_round_trip() {
        for code in Code::ALL {
            let name = code.name();
            assert!(
                name.split('-')
                    .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase())),
                "{name}"
            );
            assert_eq!(Code::from_name(name), Some(code));
        }
    }

    #[test]
    fn seventeen_free_and_eight_ddl_codes() {
        assert_eq!(Code::ALL.iter().filter(|c| !c.needs_ddl()).count(), 17);
        assert_eq!(Code::ALL.iter().filter(|c| c.needs_ddl()).count(), 8);
    }
}
