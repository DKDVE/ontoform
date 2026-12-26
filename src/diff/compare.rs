//! Comparing matched entries field by field and building the changes (plan decisions P3, P7,
//! P8), then sorting them (P9).

use std::collections::{BTreeMap, BTreeSet};

use crate::ontology::{Attribute, Concept, Located, Metric, Ontology, Relationship, Rule, Values};

use super::matching::{match_entries, Matched, Scope};
use super::{Change, ChangeKind, Diff, DiffError, FieldChange, FieldValue};

/// Old concept name to new, for the concepts this diff renames.
type Renames<'a> = BTreeMap<&'a str, &'a str>;

/// Everything collected while comparing.
#[derive(Default)]
struct Collect {
    changes: Vec<Change>,
    notes: Vec<String>,
    errors: Vec<String>,
}

impl Collect {
    /// A change without fields.
    fn push(&mut self, kind: ChangeKind, name: &str) -> &mut Change {
        self.changes.push(Change {
            kind,
            name: name.to_string(),
            concept: None,
            attribute: None,
            old_name: None,
            fields: Vec::new(),
        });
        let last = self.changes.len() - 1;
        &mut self.changes[last]
    }

    /// Renamed and added/removed entries of one kind; returns the matched pairs' old-to-new
    /// names of renames.
    fn entries<'a, T: super::matching::Named>(
        &mut self,
        matched: &Matched<'a, T>,
        [added, removed, renamed]: [ChangeKind; 3],
    ) -> Renames<'a> {
        let mut renames = Renames::new();
        for pair in &matched.pairs {
            if pair.renamed {
                renames.insert(pair.old.name(), pair.new.name());
                self.push(renamed, pair.new.name()).old_name = Some(pair.old.name().to_string());
            }
        }
        for entry in &matched.added {
            self.push(added, entry.name());
        }
        for entry in &matched.removed {
            self.push(removed, entry.name());
        }
        renames
    }

    /// A "changed" entry when `fields` is not empty.
    fn changed(
        &mut self,
        kind: ChangeKind,
        name: &str,
        fields: Vec<FieldChange>,
    ) -> Option<&mut Change> {
        if fields.is_empty() {
            return None;
        }
        let change = self.push(kind, name);
        change.fields = fields;
        Some(change)
    }
}

/// Compares two ontologies whose names are unique within each kind (P6 was checked first).
pub(crate) fn compare(old: &Ontology, new: &Ontology) -> Result<Diff, DiffError> {
    let mut out = Collect::default();
    ontology_fields(old, new, &mut out);
    let concept_renames = concepts(old, new, &mut out);
    let attribute_renames = attribute_renames(&out.changes);
    relationships(old, new, &concept_renames, &mut out);
    metrics(old, new, &concept_renames, &attribute_renames, &mut out);
    rules(old, new, &mut out);
    let Collect {
        mut changes,
        mut notes,
        mut errors,
    } = out;
    if !errors.is_empty() {
        errors.sort();
        errors.dedup();
        return Err(DiffError::Invalid(errors));
    }
    changes.sort_by(|a, b| sort_key(a).cmp(&sort_key(b)));
    notes.sort();
    notes.dedup();
    Ok(Diff { changes, notes })
}

/// The ontology's own fields (P3).
fn ontology_fields(old: &Ontology, new: &Ontology, out: &mut Collect) {
    let format = |o: &Ontology| match o.format {
        Some(_) => FieldValue::Text("1".to_string()),
        None => FieldValue::Absent,
    };
    let name = |o: &Ontology| opt_text(o.name.as_ref().map(|n| n.value.as_str()));
    let mut fields = Vec::new();
    field(&mut fields, "format", format(old), format(new));
    field(&mut fields, "name", name(old), name(new));
    field(
        &mut fields,
        "base_iri",
        opt_text(old.base_iri.as_deref()),
        opt_text(new.base_iri.as_deref()),
    );
    description(&mut fields, &old.description, &new.description);
    out.changed(ChangeKind::OntologyChanged, "", fields);
}

/// Concepts, their attributes and values; returns the concept renames.
fn concepts<'a>(old: &'a Ontology, new: &'a Ontology, out: &mut Collect) -> Renames<'a> {
    let matched = match_entries(
        &Scope::kind("concept"),
        &old.concepts,
        &new.concepts,
        &mut out.notes,
        &mut out.errors,
    );
    let renames = out.entries(
        &matched,
        [
            ChangeKind::ConceptAdded,
            ChangeKind::ConceptRemoved,
            ChangeKind::ConceptRenamed,
        ],
    );
    for pair in &matched.pairs {
        let (o, n): (&Concept, &Concept) = (pair.old, pair.new);
        let mut fields = Vec::new();
        field(
            &mut fields,
            "table",
            opt_located(&o.table),
            opt_located(&n.table),
        );
        if key_of(o) != key_of(n) {
            let list = |k: Option<&[String]>| {
                k.map_or(FieldValue::Absent, |k| FieldValue::List(k.to_vec()))
            };
            fields.push(FieldChange {
                field: "key",
                old: list(key_of(o)),
                new: list(key_of(n)),
                note: None,
            });
        }
        description(&mut fields, &o.description, &n.description);
        out.changed(ChangeKind::ConceptChanged, &n.name.value, fields);
        attributes(o, n, out);
    }
    // P4: an attribute with `renamed_from` in an added concept has no old attributes (06.24).
    for concept in &matched.added {
        let scope = Scope {
            kind: "attribute",
            concept: Some(&concept.name.value),
            old_concept: None,
        };
        match_entries(
            &scope,
            &[],
            &concept.attributes,
            &mut out.notes,
            &mut out.errors,
        );
    }
    renames
}

/// The attributes of a matched pair of concepts (06.21), and their values (06.19).
fn attributes(old: &Concept, new: &Concept, out: &mut Collect) {
    let concept = new.name.value.as_str();
    let scope = Scope {
        kind: "attribute",
        concept: Some(concept),
        old_concept: Some(&old.name.value),
    };
    let matched = match_entries(
        &scope,
        &old.attributes,
        &new.attributes,
        &mut out.notes,
        &mut out.errors,
    );
    let first = out.changes.len();
    out.entries(
        &matched,
        [
            ChangeKind::AttributeAdded,
            ChangeKind::AttributeRemoved,
            ChangeKind::AttributeRenamed,
        ],
    );
    for change in &mut out.changes[first..] {
        change.concept = Some(concept.to_string());
    }
    for pair in &matched.pairs {
        let (o, n): (&Attribute, &Attribute) = (pair.old, pair.new);
        let attribute = n.name.value.as_str();
        let mut fields = Vec::new();
        field(
            &mut fields,
            "column",
            text(&o.column.value),
            text(&n.column.value),
        );
        description(&mut fields, &o.description, &n.description);
        let is_malformed = |v: &Option<Located<Values>>| {
            matches!(
                v,
                Some(Located {
                    value: Values::Malformed(_),
                    ..
                })
            )
        };
        let malformed = is_malformed(&o.values) || is_malformed(&n.values);
        if malformed && o.values.as_ref().map(|v| &v.value) != n.values.as_ref().map(|v| &v.value) {
            // P3: no per-code changes; the field is compared whole.
            fields.push(FieldChange {
                field: "values",
                old: values(&o.values),
                new: values(&n.values),
                note: None,
            });
        }
        if let Some(change) = out.changed(ChangeKind::AttributeChanged, attribute, fields) {
            change.concept = Some(concept.to_string());
        }
        if !malformed {
            codes(&o.values, &n.values, concept, attribute, out);
        }
    }
}

/// Per-code changes of two well-formed (or absent) `values` (06.19).
fn codes(
    old: &Option<Located<Values>>,
    new: &Option<Located<Values>>,
    concept: &str,
    attribute: &str,
    out: &mut Collect,
) {
    let empty = BTreeMap::new();
    let map = |v| code_map(v, &empty);
    let (old, new) = (map(old), map(new));
    let all: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
    for code in all {
        let (o, n) = (old.get(code), new.get(code));
        let kind = match (o, n) {
            (None, Some(_)) => ChangeKind::ValueAdded,
            (Some(_), None) => ChangeKind::ValueRemoved,
            (Some(o), Some(n)) if o != n => ChangeKind::ValueMeaningChanged,
            _ => continue,
        };
        let change = out.push(kind, code);
        change.concept = Some(concept.to_string());
        change.attribute = Some(attribute.to_string());
        change.fields = vec![FieldChange {
            field: "meaning",
            old: opt_text(o.map(String::as_str)),
            new: opt_text(n.map(String::as_str)),
            note: None,
        }];
    }
}

/// Old concept name → (old attribute name → new attribute name), from the attribute renames.
fn attribute_renames(changes: &[Change]) -> BTreeMap<String, BTreeMap<String, String>> {
    // The concept of an attribute change is the new concept name; map it back below.
    let mut by_new_concept: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut concept_old_names: BTreeMap<&str, &str> = BTreeMap::new();
    for change in changes {
        match change.kind {
            ChangeKind::ConceptRenamed => {
                if let Some(old) = &change.old_name {
                    concept_old_names.insert(&change.name, old);
                }
            }
            ChangeKind::AttributeRenamed => {
                if let (Some(concept), Some(old)) = (&change.concept, &change.old_name) {
                    by_new_concept
                        .entry(concept.clone())
                        .or_default()
                        .insert(old.clone(), change.name.clone());
                }
            }
            _ => {}
        }
    }
    by_new_concept
        .into_iter()
        .map(|(concept, map)| {
            let old = concept_old_names
                .get(concept.as_str())
                .map_or_else(|| concept.clone(), |o| (*o).to_string());
            (old, map)
        })
        .collect()
}

/// Relationships (06.20), with `from` and `to` following concept renames (06.22, P7).
fn relationships(old: &Ontology, new: &Ontology, concepts: &Renames<'_>, out: &mut Collect) {
    let matched = match_entries(
        &Scope::kind("relationship"),
        &old.relationships,
        &new.relationships,
        &mut out.notes,
        &mut out.errors,
    );
    out.entries(
        &matched,
        [
            ChangeKind::RelationshipAdded,
            ChangeKind::RelationshipRemoved,
            ChangeKind::RelationshipRenamed,
        ],
    );
    for pair in &matched.pairs {
        let (o, n): (&Relationship, &Relationship) = (pair.old, pair.new);
        let mut fields = Vec::new();
        fields.extend(reference("from", &o.from.value, &n.from.value, concepts));
        fields.extend(reference("to", &o.to.value, &n.to.value, concepts));
        field(
            &mut fields,
            "cardinality",
            text(&o.cardinality.value),
            text(&n.cardinality.value),
        );
        if join_set(o) != join_set(n) {
            let pairs = |r: &Relationship| {
                FieldValue::Join(
                    r.join
                        .iter()
                        .map(|p| (p.value.from.value.clone(), p.value.to.value.clone()))
                        .collect(),
                )
            };
            fields.push(FieldChange {
                field: "join",
                old: pairs(o),
                new: pairs(n),
                note: None,
            });
        }
        description(&mut fields, &o.description, &n.description);
        out.changed(ChangeKind::RelationshipChanged, &n.name.value, fields);
    }
}

/// Metrics, with `concept` and `grain` following renames (06.22, 06.23, P7).
fn metrics(
    old: &Ontology,
    new: &Ontology,
    concepts: &Renames<'_>,
    attributes: &BTreeMap<String, BTreeMap<String, String>>,
    out: &mut Collect,
) {
    let matched = match_entries(
        &Scope::kind("metric"),
        &old.metrics,
        &new.metrics,
        &mut out.notes,
        &mut out.errors,
    );
    out.entries(
        &matched,
        [
            ChangeKind::MetricAdded,
            ChangeKind::MetricRemoved,
            ChangeKind::MetricRenamed,
        ],
    );
    let none = BTreeMap::new();
    for pair in &matched.pairs {
        let (o, n): (&Metric, &Metric) = (pair.old, pair.new);
        let mut fields = Vec::new();
        fields.extend(reference(
            "concept",
            &o.concept.value,
            &n.concept.value,
            concepts,
        ));
        field(
            &mut fields,
            "aggregation",
            text(&o.aggregation.value),
            text(&n.aggregation.value),
        );
        field(
            &mut fields,
            "measure",
            text(&o.measure.value),
            text(&n.measure.value),
        );
        field(
            &mut fields,
            "filter",
            opt_located(&o.filter),
            opt_located(&n.filter),
        );
        let renames = attributes.get(&o.concept.value).unwrap_or(&none);
        fields.extend(grain(&o.grain, &n.grain, renames));
        description(&mut fields, &o.description, &n.description);
        out.changed(ChangeKind::MetricChanged, &n.name.value, fields);
    }
}

/// Rules.
fn rules(old: &Ontology, new: &Ontology, out: &mut Collect) {
    let matched = match_entries(
        &Scope::kind("rule"),
        &old.rules,
        &new.rules,
        &mut out.notes,
        &mut out.errors,
    );
    out.entries(
        &matched,
        [
            ChangeKind::RuleAdded,
            ChangeKind::RuleRemoved,
            ChangeKind::RuleRenamed,
        ],
    );
    for pair in &matched.pairs {
        let (o, n): (&Rule, &Rule) = (pair.old, pair.new);
        let mut fields = Vec::new();
        field(
            &mut fields,
            "statement",
            text(&o.statement),
            text(&n.statement),
        );
        field(
            &mut fields,
            "predicate",
            opt_located(&o.predicate),
            opt_located(&n.predicate),
        );
        description(&mut fields, &o.description, &n.description);
        out.changed(ChangeKind::RuleChanged, &n.name.value, fields);
    }
}

/// A reference to a concept: unchanged when the old value, mapped through this diff's renames,
/// is the new value (06.22). The reported old value is what the old file wrote (P7).
fn reference(
    field: &'static str,
    old: &str,
    new: &str,
    renames: &Renames<'_>,
) -> Option<FieldChange> {
    let mapped = renames.get(old).copied().unwrap_or(old);
    if mapped == new {
        return None;
    }
    Some(FieldChange {
        field,
        old: text(old),
        new: text(new),
        note: renames
            .get(new)
            .map(|to| format!("still names `{new}`, renamed to `{to}`")),
    })
}

/// A metric's `grain`, a set, after mapping the old items through the attribute renames of the
/// concept the old metric names (06.22, 06.23, P7).
fn grain(
    old: &Option<Vec<Located<String>>>,
    new: &Option<Vec<Located<String>>>,
    renames: &BTreeMap<String, String>,
) -> Option<FieldChange> {
    let mapped = old.as_ref().map(|items| {
        items
            .iter()
            .map(|i| renames.get(&i.value).unwrap_or(&i.value).as_str())
            .collect::<BTreeSet<&str>>()
    });
    let current = new.as_ref().map(|items| {
        items
            .iter()
            .map(|i| i.value.as_str())
            .collect::<BTreeSet<&str>>()
    });
    if mapped == current {
        return None;
    }
    let list = |g: &Option<Vec<Located<String>>>| match g {
        Some(items) => FieldValue::List(items.iter().map(|i| i.value.clone()).collect()),
        None => FieldValue::Absent,
    };
    let kept: Vec<String> = current
        .iter()
        .flatten()
        .filter_map(|item| {
            renames
                .get(*item)
                .map(|to| format!("still names `{item}`, renamed to `{to}`"))
        })
        .collect();
    Some(FieldChange {
        field: "grain",
        old: list(old),
        new: list(new),
        note: (!kept.is_empty()).then(|| kept.join("; ")),
    })
}

/// Adds a change of `name` when `old` and `new` differ.
fn field(fields: &mut Vec<FieldChange>, name: &'static str, old: FieldValue, new: FieldValue) {
    if old != new {
        fields.push(FieldChange {
            field: name,
            old,
            new,
            note: None,
        });
    }
}

/// The `description` field.
fn description(fields: &mut Vec<FieldChange>, old: &Option<String>, new: &Option<String>) {
    field(
        fields,
        "description",
        opt_text(old.as_deref()),
        opt_text(new.as_deref()),
    );
}

/// A string value.
fn text(value: &str) -> FieldValue {
    FieldValue::Text(value.to_string())
}

/// An optional string value.
fn opt_text(value: Option<&str>) -> FieldValue {
    value.map_or(FieldValue::Absent, text)
}

/// An optional located string value.
fn opt_located(value: &Option<Located<String>>) -> FieldValue {
    opt_text(value.as_ref().map(|v| v.value.as_str()))
}

/// An attribute's `values` (P3).
fn values(value: &Option<Located<Values>>) -> FieldValue {
    match value {
        None => FieldValue::Absent,
        Some(Located {
            value: Values::Map(map),
            ..
        }) => FieldValue::Values(map.clone()),
        Some(Located {
            value: Values::Malformed(reason),
            ..
        }) => FieldValue::Malformed(reason.clone()),
    }
}

/// A concept's `key`, borrowed.
fn key_of(concept: &Concept) -> Option<&[String]> {
    concept.key.as_ref().map(|k| k.value.as_slice())
}

/// The codes of well-formed `values`, else `empty`.
fn code_map<'a>(
    values: &'a Option<Located<Values>>,
    empty: &'a BTreeMap<String, String>,
) -> &'a BTreeMap<String, String> {
    match values {
        Some(Located {
            value: Values::Map(map),
            ..
        }) => map,
        _ => empty,
    }
}

/// A relationship's `join` pairs as a set (06.23).
fn join_set(relationship: &Relationship) -> BTreeSet<(&str, &str)> {
    relationship
        .join
        .iter()
        .map(|p| (p.value.from.value.as_str(), p.value.to.value.as_str()))
        .collect()
}

/// P9's order: metadata; concepts by name, each concept's own changes before its attributes'
/// and each attribute's before its values'; then relationships, metrics and rules by name;
/// within one entry, renamed before changed. Names compare as bytes.
fn sort_key(change: &Change) -> (u8, &str, &str, &str, u8) {
    use ChangeKind as K;
    let (section, rank) = match change.kind {
        K::OntologyChanged => (0, 1),
        K::ConceptRenamed | K::AttributeRenamed => (1, 0),
        K::ConceptChanged | K::AttributeChanged | K::ValueMeaningChanged => (1, 1),
        K::ConceptAdded | K::AttributeAdded | K::ValueAdded => (1, 2),
        K::ConceptRemoved | K::AttributeRemoved | K::ValueRemoved => (1, 3),
        K::RelationshipRenamed => (2, 0),
        K::RelationshipChanged => (2, 1),
        K::RelationshipAdded => (2, 2),
        K::RelationshipRemoved => (2, 3),
        K::MetricRenamed => (3, 0),
        K::MetricChanged => (3, 1),
        K::MetricAdded => (3, 2),
        K::MetricRemoved => (3, 3),
        K::RuleRenamed => (4, 0),
        K::RuleChanged => (4, 1),
        K::RuleAdded => (4, 2),
        K::RuleRemoved => (4, 3),
    };
    let name = change.name.as_str();
    match (change.concept.as_deref(), change.attribute.as_deref()) {
        (Some(c), Some(a)) => (section, c, a, name, rank),
        (Some(c), None) => (section, c, name, "", rank),
        _ => (section, name, "", "", rank),
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::ontology::{parse, Parsed};

    fn ontology(source: &str) -> Ontology {
        match parse(source) {
            Ok(Parsed::Supported(o)) => o,
            other => panic!("not a format-1 file: {other:?}\n{source}"),
        }
    }

    fn run(old: &str, new: &str) -> Diff {
        compare(&ontology(old), &ontology(new)).unwrap_or_else(|e| panic!("{e}"))
    }

    fn kinds(diff: &Diff) -> Vec<&'static str> {
        diff.changes.iter().map(|c| c.kind.name()).collect()
    }

    const CONCEPTS: &str = "[[concepts]]\nname = \"a\"\n[[concepts.attributes]]\nname = \"s\"\n\
                            column = \"S\"\n[[concepts]]\nname = \"b\"\n";

    #[test]
    fn references_map_through_concept_renames() {
        let old = format!(
            "{CONCEPTS}[[relationships]]\nname = \"r\"\nfrom = \"a\"\nto = \"b\"\ncardinality = \"one-to-one\"\n\
             [[metrics]]\nname = \"m\"\nconcept = \"a\"\naggregation = \"count\"\nmeasure = \"X\"\n"
        );
        let new = old
            .replacen("name = \"a\"\n", "name = \"c\"\nrenamed_from = \"a\"\n", 1)
            .replace("\nfrom = \"a\"", "\nfrom = \"c\"")
            .replace("concept = \"a\"", "concept = \"c\"");
        assert_eq!(kinds(&run(&old, &new)), ["concept-renamed"]);
        // `to` kept on the old name: reported, with P7's note.
        let kept = new.replace("\nfrom = \"c\"", "\nfrom = \"a\"");
        let diff = run(&old, &kept);
        assert_eq!(kinds(&diff), ["concept-renamed", "relationship-changed"]);
        let field = &diff.changes[1].fields[0];
        assert_eq!(field.field, "from");
        assert_eq!(field.old, FieldValue::Text("a".into()));
        assert_eq!(field.new, FieldValue::Text("a".into()));
        assert_eq!(
            field.note.as_deref(),
            Some("still names `a`, renamed to `c`")
        );
        // `to` changed to another concept: reported with the old file's value.
        let other = new.replace("to = \"b\"", "to = \"c\"");
        let diff = run(&old, &other);
        let field = &diff.changes[1].fields[0];
        assert_eq!(
            (field.field, &field.old),
            ("to", &FieldValue::Text("b".into()))
        );
        assert_eq!(field.note, None);
    }

    #[test]
    fn grain_maps_through_attribute_renames() {
        let old = format!(
            "{CONCEPTS}[[metrics]]\nname = \"m\"\nconcept = \"a\"\naggregation = \"count\"\nmeasure = \"X\"\n\
             grain = [\"s\"]\n"
        );
        let new = old
            .replacen("name = \"s\"\n", "name = \"t\"\nrenamed_from = \"s\"\n", 1)
            .replace("grain = [\"s\"]", "grain = [\"t\"]");
        assert_eq!(kinds(&run(&old, &new)), ["attribute-renamed"]);
        let kept = new.replace("grain = [\"t\"]", "grain = [\"s\"]");
        let diff = run(&old, &kept);
        assert_eq!(kinds(&diff), ["attribute-renamed", "metric-changed"]);
        assert_eq!(
            diff.changes[1].fields[0].note.as_deref(),
            Some("still names `s`, renamed to `t`")
        );
        // Both the concept and its attribute renamed: the metric follows both.
        let both = new
            .replacen("name = \"a\"\n", "name = \"c\"\nrenamed_from = \"a\"\n", 1)
            .replace("concept = \"a\"", "concept = \"c\"");
        assert_eq!(
            kinds(&run(&old, &both)),
            ["concept-renamed", "attribute-renamed"]
        );
    }

    #[test]
    fn join_and_grain_are_sets_and_key_a_list() {
        let old = "[[concepts]]\nname = \"a\"\nkey = [\"A\", \"B\"]\n[[relationships]]\nname = \"r\"\n\
                   from = \"a\"\nto = \"a\"\ncardinality = \"one-to-one\"\n\
                   join = [{ from = \"A\", to = \"A\" }, { from = \"B\", to = \"B\" }]\n\
                   [[metrics]]\nname = \"m\"\nconcept = \"a\"\naggregation = \"count\"\nmeasure = \"X\"\n\
                   grain = [\"p\", \"q\"]\n";
        let sets = old
            .replace(
                "join = [{ from = \"A\", to = \"A\" }, { from = \"B\", to = \"B\" }]",
                "join = [{ from = \"B\", to = \"B\" }, { from = \"A\", to = \"A\" }, { from = \"A\", to = \"A\" }]",
            )
            .replace("grain = [\"p\", \"q\"]", "grain = [\"q\", \"p\", \"q\"]");
        assert!(run(old, &sets).changes.is_empty());
        let key = old.replace("key = [\"A\", \"B\"]", "key = [\"B\", \"A\"]");
        let diff = run(old, &key);
        assert_eq!(kinds(&diff), ["concept-changed"]);
        assert_eq!(diff.changes[0].fields[0].field, "key");
    }

    #[test]
    fn malformed_values_are_compared_whole() {
        let old =
            "[[concepts]]\nname = \"a\"\n[[concepts.attributes]]\nname = \"s\"\ncolumn = \"S\"\n\
                   values = { A = \"x\" }\n";
        let bad = old.replace("values = { A = \"x\" }", "values = { A = \"\" }");
        let diff = run(old, &bad);
        assert_eq!(kinds(&diff), ["attribute-changed"]);
        let field = &diff.changes[0].fields[0];
        assert_eq!(field.field, "values");
        assert!(matches!(field.new, FieldValue::Malformed(_)), "{field:?}");
        // Absent values compare as no codes.
        let none = old.replace("values = { A = \"x\" }\n", "");
        assert_eq!(kinds(&run(&none, old)), ["value-added"]);
    }

    #[test]
    fn changes_are_sorted() {
        let old = "name = \"o\"\n[[rules]]\nname = \"z\"\nstatement = \"s\"\n\
                   [[concepts]]\nname = \"b\"\n[[concepts.attributes]]\nname = \"y\"\ncolumn = \"Y\"\n\
                   values = { A = \"x\" }\n";
        let new = "name = \"p\"\n[[concepts]]\nname = \"b\"\ndescription = \"d\"\n\
                   [[concepts.attributes]]\nname = \"y\"\ncolumn = \"Z\"\nvalues = { A = \"w\" }\n\
                   [[concepts]]\nname = \"a\"\n[[rules]]\nname = \"a\"\nstatement = \"s\"\n";
        let diff = run(old, new);
        assert_eq!(
            kinds(&diff),
            [
                "ontology-changed",
                "concept-added",
                "concept-changed",
                "attribute-changed",
                "value-meaning-changed",
                "rule-added",
                "rule-removed",
            ]
        );
    }

    #[test]
    fn an_attribute_with_renamed_from_in_a_new_concept_is_an_error() {
        let new =
            "[[concepts]]\nname = \"a\"\n[[concepts.attributes]]\nname = \"s\"\ncolumn = \"S\"\n\
                   renamed_from = \"t\"\n";
        let result = compare(&ontology(""), &ontology(new));
        let Err(DiffError::Invalid(errors)) = result else {
            panic!("expected an error, got {result:?}");
        };
        assert_eq!(errors.len(), 1);
        assert!(
            errors[0].starts_with("attribute `s` of concept `a`"),
            "{errors:?}"
        );
    }

    /// A small generator of ontologies from a seed, so proptest needs no strategy per field.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            // xorshift64*, never seeded with 0.
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
        }
        fn below(&mut self, n: usize) -> usize {
            usize::try_from(self.next() % n as u64).unwrap_or(0)
        }
        fn coin(&mut self) -> bool {
            self.next() & 1 == 1
        }
        fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
            items[self.below(items.len())]
        }
        /// A subset of `items`, in their order.
        fn subset<'a>(&mut self, items: &[&'a str]) -> Vec<&'a str> {
            items.iter().copied().filter(|_| self.coin()).collect()
        }
        fn shuffle<T>(&mut self, items: &mut [T]) {
            for i in (1..items.len()).rev() {
                let j = self.below(i + 1);
                items.swap(i, j);
            }
        }
    }

    /// Entries of the file as TOML blocks, so a shuffle can reorder them.
    struct Gen {
        head: String,
        concepts: Vec<(String, Vec<String>)>,
        others: Vec<String>,
        joins: Vec<Vec<String>>,
        grains: Vec<Vec<String>>,
    }

    fn generate(seed: u64) -> Gen {
        let mut r = Rng(seed | 1);
        let mut head = String::new();
        if r.coin() {
            head.push_str(&format!("name = \"{}\"\n", r.pick(&["o", "p"])));
        }
        if r.coin() {
            head.push_str(&format!("description = \"{}\"\n", r.pick(&["d", "e"])));
        }
        let names = r.subset(&["a", "b", "c"]);
        let mut concepts = Vec::new();
        for name in &names {
            let mut block = format!("[[concepts]]\nname = \"{name}\"\n");
            if r.coin() {
                block.push_str(&format!("table = \"{}\"\n", r.pick(&["T", "U"])));
            }
            if r.coin() {
                block.push_str(&format!(
                    "key = [\"{}\", \"{}\"]\n",
                    r.pick(&["K", "L"]),
                    r.pick(&["M", "N"])
                ));
            }
            let mut attributes = Vec::new();
            for attribute in r.subset(&["x", "y", "z"]) {
                let mut a = format!(
                    "[[concepts.attributes]]\nname = \"{attribute}\"\ncolumn = \"{}\"\n",
                    r.pick(&["C", "D"])
                );
                if r.coin() {
                    let codes: Vec<String> = r
                        .subset(&["A", "B"])
                        .iter()
                        .map(|code| format!("{code} = \"{}\"", "m".repeat(1 + r.below(2))))
                        .collect();
                    if !codes.is_empty() {
                        a.push_str(&format!("values = {{ {} }}\n", codes.join(", ")));
                    }
                }
                attributes.push(a);
            }
            concepts.push((block, attributes));
        }
        let mut others = Vec::new();
        let mut joins = Vec::new();
        let mut grains = Vec::new();
        let pool = if names.is_empty() {
            vec!["a"]
        } else {
            names.clone()
        };
        for name in r.subset(&["r1", "r2"]) {
            others.push(format!(
                "[[relationships]]\nname = \"{name}\"\nfrom = \"{}\"\nto = \"{}\"\ncardinality = \"{}\"\n",
                r.pick(&pool),
                r.pick(&pool),
                r.pick(&["one-to-one", "many-to-one"])
            ));
            joins.push(
                r.subset(&["P", "Q", "R"])
                    .iter()
                    .map(|c| format!("{{ from = \"{c}\", to = \"{c}\" }}"))
                    .collect(),
            );
        }
        for name in r.subset(&["m1", "m2"]) {
            others.push(format!(
                "[[metrics]]\nname = \"{name}\"\nconcept = \"{}\"\naggregation = \"{}\"\nmeasure = \"V\"\n",
                r.pick(&pool),
                r.pick(&["count", "sum"])
            ));
            grains.push(
                r.subset(&["x", "y", "z"])
                    .iter()
                    .map(|g| format!("\"{g}\""))
                    .collect(),
            );
        }
        for name in r.subset(&["q1", "q2"]) {
            others.push(format!(
                "[[rules]]\nname = \"{name}\"\nstatement = \"{}\"\n",
                r.pick(&["s", "t"])
            ));
        }
        Gen {
            head,
            concepts,
            others,
            joins,
            grains,
        }
    }

    /// The file's text, with entries, attributes, `join` pairs and `grain` items shuffled by
    /// `shuffle` when it is given.
    fn text(g: &Gen, shuffle: Option<u64>) -> String {
        let mut r = Rng(shuffle.unwrap_or(1) | 1);
        let mix = |r: &mut Rng, items: &mut Vec<String>| {
            if shuffle.is_some() {
                r.shuffle(items);
            }
        };
        let mut out = g.head.clone();
        let mut concepts: Vec<String> = g
            .concepts
            .iter()
            .map(|(block, attributes)| {
                let mut attributes = attributes.clone();
                mix(&mut r, &mut attributes);
                format!("{block}{}", attributes.concat())
            })
            .collect();
        mix(&mut r, &mut concepts);
        out.push_str(&concepts.concat());
        // Relationships and metrics get their `join` and `grain` appended to their block.
        let (mut j, mut m) = (0, 0);
        let mut others: Vec<String> = g
            .others
            .iter()
            .map(|block| {
                if block.starts_with("[[relationships]]") {
                    let mut pairs = g.joins[j].clone();
                    j += 1;
                    mix(&mut r, &mut pairs);
                    format!("{block}join = [{}]\n", pairs.join(", "))
                } else if block.starts_with("[[metrics]]") {
                    let mut items = g.grains[m].clone();
                    m += 1;
                    mix(&mut r, &mut items);
                    format!("{block}grain = [{}]\n", items.join(", "))
                } else {
                    block.clone()
                }
            })
            .collect();
        mix(&mut r, &mut others);
        out.push_str(&others.concat());
        out
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(256))]

        #[test]
        fn a_file_against_itself_is_empty(seed in any::<u64>()) {
            let source = text(&generate(seed), None);
            let diff = run(&source, &source);
            prop_assert!(diff.changes.is_empty(), "{:?}", diff.changes);
        }

        #[test]
        fn order_is_not_a_change(seed in any::<u64>(), shuffle in any::<u64>()) {
            let g = generate(seed);
            let diff = run(&text(&g, None), &text(&g, Some(shuffle)));
            prop_assert!(diff.changes.is_empty(), "{:?}", diff.changes);
        }

        #[test]
        fn kinds_mirror(a in any::<u64>(), b in any::<u64>()) {
            let (a, b) = (text(&generate(a), None), text(&generate(b), None));
            let mut forward: Vec<ChangeKind> =
                run(&a, &b).changes.iter().map(|c| c.kind.mirror()).collect();
            let mut back: Vec<ChangeKind> = run(&b, &a).changes.iter().map(|c| c.kind).collect();
            forward.sort();
            back.sort();
            prop_assert_eq!(forward, back);
        }
    }
}
