//! `ontoform diff` (spec 06): what changed between two ontology files, in business terms.
//!
//! [`diff`] matches every named entry by its name within its kind (06.20, 06.21), follows
//! renames only through `renamed_from` (06.2, P4), compares the fields of each matched pair
//! (P3), and returns the changes in a fixed order (P9) together with notes on stale or ignored
//! `renamed_from` fields. [`render_text`], [`render_markdown`] and [`render_json`] print the
//! result. Nothing here reads the clock, the environment or a hash map's order, so the output is
//! a function of the two files.

mod compare;
mod error;
mod matching;
mod render;

use std::collections::BTreeMap;

pub use error::DiffError;
pub use render::{render_json, render_markdown, render_text};

use crate::ontology::Ontology;

/// What one change is (plan decision P2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChangeKind {
    /// The ontology's `format`, `name`, `base_iri` or `description` changed.
    OntologyChanged,
    /// A concept is in the new file only.
    ConceptAdded,
    /// A concept is in the old file only.
    ConceptRemoved,
    /// A concept was renamed through `renamed_from`.
    ConceptRenamed,
    /// A concept's `table`, `key` or `description` changed.
    ConceptChanged,
    /// An attribute is in the new file only.
    AttributeAdded,
    /// An attribute is in the old file only.
    AttributeRemoved,
    /// An attribute was renamed through `renamed_from`.
    AttributeRenamed,
    /// An attribute's `column` or `description` changed, or its `values` as a whole when one
    /// side is malformed.
    AttributeChanged,
    /// A code of an attribute's `values` is in the new file only.
    ValueAdded,
    /// A code of an attribute's `values` is in the old file only.
    ValueRemoved,
    /// The meaning of a code changed.
    ValueMeaningChanged,
    /// A relationship is in the new file only.
    RelationshipAdded,
    /// A relationship is in the old file only.
    RelationshipRemoved,
    /// A relationship was renamed through `renamed_from`.
    RelationshipRenamed,
    /// A relationship's `from`, `to`, `cardinality`, `join` or `description` changed.
    RelationshipChanged,
    /// A metric is in the new file only.
    MetricAdded,
    /// A metric is in the old file only.
    MetricRemoved,
    /// A metric was renamed through `renamed_from`.
    MetricRenamed,
    /// A metric's `concept`, `aggregation`, `measure`, `filter`, `grain` or `description`
    /// changed.
    MetricChanged,
    /// A rule is in the new file only.
    RuleAdded,
    /// A rule is in the old file only.
    RuleRemoved,
    /// A rule was renamed through `renamed_from`.
    RuleRenamed,
    /// A rule's `statement`, `predicate` or `description` changed.
    RuleChanged,
}

impl ChangeKind {
    /// Every variant, in P9's order of kinds (AC1 enumerates it).
    pub const ALL: [ChangeKind; 24] = [
        ChangeKind::OntologyChanged,
        ChangeKind::ConceptAdded,
        ChangeKind::ConceptRemoved,
        ChangeKind::ConceptRenamed,
        ChangeKind::ConceptChanged,
        ChangeKind::AttributeAdded,
        ChangeKind::AttributeRemoved,
        ChangeKind::AttributeRenamed,
        ChangeKind::AttributeChanged,
        ChangeKind::ValueAdded,
        ChangeKind::ValueRemoved,
        ChangeKind::ValueMeaningChanged,
        ChangeKind::RelationshipAdded,
        ChangeKind::RelationshipRemoved,
        ChangeKind::RelationshipRenamed,
        ChangeKind::RelationshipChanged,
        ChangeKind::MetricAdded,
        ChangeKind::MetricRemoved,
        ChangeKind::MetricRenamed,
        ChangeKind::MetricChanged,
        ChangeKind::RuleAdded,
        ChangeKind::RuleRemoved,
        ChangeKind::RuleRenamed,
        ChangeKind::RuleChanged,
    ];

    /// The kebab-case name used in JSON (`concept-renamed`, `value-meaning-changed`).
    pub fn name(self) -> &'static str {
        match self {
            ChangeKind::OntologyChanged => "ontology-changed",
            ChangeKind::ConceptAdded => "concept-added",
            ChangeKind::ConceptRemoved => "concept-removed",
            ChangeKind::ConceptRenamed => "concept-renamed",
            ChangeKind::ConceptChanged => "concept-changed",
            ChangeKind::AttributeAdded => "attribute-added",
            ChangeKind::AttributeRemoved => "attribute-removed",
            ChangeKind::AttributeRenamed => "attribute-renamed",
            ChangeKind::AttributeChanged => "attribute-changed",
            ChangeKind::ValueAdded => "value-added",
            ChangeKind::ValueRemoved => "value-removed",
            ChangeKind::ValueMeaningChanged => "value-meaning-changed",
            ChangeKind::RelationshipAdded => "relationship-added",
            ChangeKind::RelationshipRemoved => "relationship-removed",
            ChangeKind::RelationshipRenamed => "relationship-renamed",
            ChangeKind::RelationshipChanged => "relationship-changed",
            ChangeKind::MetricAdded => "metric-added",
            ChangeKind::MetricRemoved => "metric-removed",
            ChangeKind::MetricRenamed => "metric-renamed",
            ChangeKind::MetricChanged => "metric-changed",
            ChangeKind::RuleAdded => "rule-added",
            ChangeKind::RuleRemoved => "rule-removed",
            ChangeKind::RuleRenamed => "rule-renamed",
            ChangeKind::RuleChanged => "rule-changed",
        }
    }

    /// The kind of entry the change is about: `ontology`, `concept`, `attribute`, `value`,
    /// `relationship`, `metric` or `rule`.
    pub fn entry(self) -> &'static str {
        let name = self.name();
        name.split_once('-').map_or(name, |(entry, _)| entry)
    }

    /// What happened, as words: `added`, `removed`, `renamed`, `changed` or `meaning changed`.
    pub fn verb(self) -> &'static str {
        match self {
            ChangeKind::ValueMeaningChanged => "meaning changed",
            other => {
                let name = other.name();
                name.split_once('-').map_or(name, |(_, verb)| verb)
            }
        }
    }

    /// The kind with added and removed swapped; every other kind is its own mirror.
    pub fn mirror(self) -> ChangeKind {
        match self {
            ChangeKind::ConceptAdded => ChangeKind::ConceptRemoved,
            ChangeKind::ConceptRemoved => ChangeKind::ConceptAdded,
            ChangeKind::AttributeAdded => ChangeKind::AttributeRemoved,
            ChangeKind::AttributeRemoved => ChangeKind::AttributeAdded,
            ChangeKind::ValueAdded => ChangeKind::ValueRemoved,
            ChangeKind::ValueRemoved => ChangeKind::ValueAdded,
            ChangeKind::RelationshipAdded => ChangeKind::RelationshipRemoved,
            ChangeKind::RelationshipRemoved => ChangeKind::RelationshipAdded,
            ChangeKind::MetricAdded => ChangeKind::MetricRemoved,
            ChangeKind::MetricRemoved => ChangeKind::MetricAdded,
            ChangeKind::RuleAdded => ChangeKind::RuleRemoved,
            ChangeKind::RuleRemoved => ChangeKind::RuleAdded,
            other => other,
        }
    }
}

/// A field's value on one side of a change (P3, P9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldValue {
    /// The field is absent.
    Absent,
    /// A string field.
    Text(String),
    /// A list of strings: `key` (ordered) or `grain` (a set), as the file wrote it.
    List(Vec<String>),
    /// A relationship's `join` pairs `(from, to)`, as the file wrote them.
    Join(Vec<(String, String)>),
    /// An attribute's well-formed `values`: code to meaning.
    Values(BTreeMap<String, String>),
    /// An attribute's malformed `values`, with the reason.
    Malformed(String),
}

/// One changed field of a "changed" entry, or the meaning of a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldChange {
    /// The field's name in `ontology.toml`, or `meaning` for a value.
    pub field: &'static str,
    /// What the old file wrote.
    pub old: FieldValue,
    /// What the new file writes.
    pub new: FieldValue,
    /// P7's note for a reference that keeps an old name this diff renames.
    pub note: Option<String>,
}

/// One change (P9's JSON keys).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// What the change is.
    pub kind: ChangeKind,
    /// The entry's name (the new one when the entry is in the new file), the code for a value
    /// change, or empty for [`ChangeKind::OntologyChanged`].
    pub name: String,
    /// The concept an attribute or value belongs to.
    pub concept: Option<String>,
    /// The attribute a value belongs to.
    pub attribute: Option<String>,
    /// The old name of a renamed entry.
    pub old_name: Option<String>,
    /// The changed fields: for "changed" kinds and for values (`meaning`).
    pub fields: Vec<FieldChange>,
}

/// The result of [`diff`]: the changes in P9's order, and notes on `renamed_from` fields that
/// were stale or ignored (P4).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Diff {
    /// The changes, sorted.
    pub changes: Vec<Change>,
    /// The notes, sorted; printed on stderr as `note: …`.
    pub notes: Vec<String>,
}

/// Compares two ontologies (P4–P8), naming the files `old file` and `new file` in messages.
///
/// # Errors
///
/// [`DiffError::Invalid`] for an unknown `renamed_from` (P4 step 3), two entries renamed from
/// one (P5), or a name used twice within a kind (P6).
pub fn diff(old: &Ontology, new: &Ontology) -> Result<Diff, DiffError> {
    diff_labelled(old, "old file", new, "new file")
}

/// [`diff`], with the labels P6's duplicate-name messages use for the two files (the CLI passes
/// the paths).
///
/// # Errors
///
/// As [`diff`].
pub fn diff_labelled(
    old: &Ontology,
    old_label: &str,
    new: &Ontology,
    new_label: &str,
) -> Result<Diff, DiffError> {
    let mut duplicates = matching::duplicates(old, old_label);
    duplicates.extend(matching::duplicates(new, new_label));
    if !duplicates.is_empty() {
        duplicates.sort();
        duplicates.dedup();
        return Err(DiffError::Invalid(duplicates));
    }
    compare::compare(old, new)
}
