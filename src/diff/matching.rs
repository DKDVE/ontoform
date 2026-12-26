//! Matching entries of the old and new file by name within their kind (plan decisions P4 to
//! P6; 06.2, 06.12 to 06.15, 06.20, 06.21, 06.24).

use std::collections::{BTreeMap, BTreeSet};

use crate::ontology::{Attribute, Concept, Metric, Ontology, Relationship, Rule};

use super::render::toml_string;

/// A named entry: its name and its optional `renamed_from`.
pub(crate) trait Named {
    /// The entry's name.
    fn name(&self) -> &str;
    /// The name it had before a rename.
    fn renamed_from(&self) -> Option<&str>;
}

macro_rules! named {
    ($($t:ty),*) => {$(
        impl Named for $t {
            fn name(&self) -> &str {
                &self.name.value
            }
            fn renamed_from(&self) -> Option<&str> {
                self.renamed_from.as_deref()
            }
        }
    )*};
}
named!(Concept, Attribute, Relationship, Metric, Rule);

/// Where entries are matched: the kind's name and, for attributes, the concept.
pub(crate) struct Scope<'a> {
    /// `concept`, `attribute`, `relationship`, `metric` or `rule`.
    pub(crate) kind: &'static str,
    /// For attributes: the concept's name in the new file.
    pub(crate) concept: Option<&'a str>,
    /// For attributes: the concept's name in the old file, `None` when the concept is new.
    pub(crate) old_concept: Option<&'a str>,
}

impl Scope<'_> {
    /// A top-level kind.
    pub(crate) fn kind(kind: &'static str) -> Scope<'static> {
        Scope {
            kind,
            concept: None,
            old_concept: None,
        }
    }

    /// How a message names the entry: `` concept `x` `` or `` attribute `x` of concept `c` ``.
    fn subject(&self, name: &str) -> String {
        match self.concept {
            Some(concept) => format!("{} `{name}` of concept `{concept}`", self.kind),
            None => format!("{} `{name}`", self.kind),
        }
    }

    /// Where the old entries were looked up, for P4 step 3's message.
    fn old_place(&self) -> String {
        match (self.concept, self.old_concept) {
            (None, _) => "the old file".to_string(),
            (Some(_), Some(old)) => format!("concept `{old}` of the old file"),
            (Some(concept), None) => {
                format!("the old file (concept `{concept}` is new, so it has no old attributes)")
            }
        }
    }
}

/// A matched pair of entries.
pub(crate) struct Pair<'a, T> {
    /// The old entry.
    pub(crate) old: &'a T,
    /// The new entry.
    pub(crate) new: &'a T,
    /// True when matched through `renamed_from`.
    pub(crate) renamed: bool,
}

/// The result of matching one kind (or one concept's attributes).
pub(crate) struct Matched<'a, T> {
    /// Matched pairs, by name or by rename.
    pub(crate) pairs: Vec<Pair<'a, T>>,
    /// New entries matched by nothing.
    pub(crate) added: Vec<&'a T>,
    /// Old entries matched by nothing.
    pub(crate) removed: Vec<&'a T>,
}

/// Matches `new` entries to `old` ones by P4's four steps, adding notes and errors (P4 step 3
/// and P5) to `notes` and `errors`. Names are unique on each side (checked first, P6).
pub(crate) fn match_entries<'a, T: Named>(
    scope: &Scope<'_>,
    old: &'a [T],
    new: &'a [T],
    notes: &mut Vec<String>,
    errors: &mut Vec<String>,
) -> Matched<'a, T> {
    let old_by_name: BTreeMap<&str, &'a T> = old.iter().map(|e| (e.name(), e)).collect();
    let new_names: BTreeSet<&str> = new.iter().map(Named::name).collect();
    let kind = scope.kind;
    let mut pairs = Vec::new();
    let mut added = Vec::new();
    // Candidate renames by the old name they claim (P5).
    let mut renames: BTreeMap<&str, Vec<&'a T>> = BTreeMap::new();
    for entry in new {
        let name = entry.name();
        let renamed_from = entry.renamed_from();
        if let Some(&old_entry) = old_by_name.get(name) {
            // Step 1: matched by name; a `renamed_from` is stale (06.12, 06.14).
            if let Some(from) = renamed_from {
                notes.push(format!(
                    "{}: `renamed_from = {}` is stale, the old file already has {kind} `{name}`",
                    scope.subject(name),
                    toml_string(from)
                ));
            }
            pairs.push(Pair {
                old: old_entry,
                new: entry,
                renamed: false,
            });
        } else if let Some(from) = renamed_from.filter(|from| old_by_name.contains_key(from)) {
            if new_names.contains(from) {
                // Step 2, 06.15: the old entry still exists, so this is a copy.
                notes.push(format!(
                    "{}: `renamed_from = {}` ignored, {kind} `{from}` still exists",
                    scope.subject(name),
                    toml_string(from)
                ));
                added.push(entry);
            } else {
                renames.entry(from).or_default().push(entry);
            }
        } else if let Some(from) = renamed_from {
            // Step 3: names nothing (06.12, 06.21, 06.24).
            errors.push(format!(
                "{}: `renamed_from = {}` names no {kind} of {}, which has no {kind} `{name}` either",
                scope.subject(name),
                toml_string(from),
                scope.old_place()
            ));
        } else {
            added.push(entry);
        }
    }
    let mut renamed_old = BTreeSet::new();
    for (from, entries) in renames {
        match entries.as_slice() {
            [entry] => {
                if let Some(&old_entry) = old_by_name.get(from) {
                    renamed_old.insert(from);
                    pairs.push(Pair {
                        old: old_entry,
                        new: entry,
                        renamed: true,
                    });
                }
            }
            many => {
                // P5: no guessing which one is the rename. The old entry is then reported
                // neither way, since `diff` gives no result.
                renamed_old.insert(from);
                let names: Vec<String> = many.iter().map(|e| format!("`{}`", e.name())).collect();
                let place = match scope.concept {
                    Some(concept) => format!(" of concept `{concept}`"),
                    None => String::new(),
                };
                let quantifier = if names.len() == 2 { "both" } else { "all" };
                errors.push(format!(
                    "{kind}s {}{place} {quantifier} have `renamed_from = {}`",
                    join_names(&names),
                    toml_string(from)
                ));
            }
        }
    }
    let matched_by_name: BTreeSet<&str> = new
        .iter()
        .map(Named::name)
        .filter(|name| old_by_name.contains_key(name))
        .collect();
    let removed = old
        .iter()
        .filter(|e| !matched_by_name.contains(e.name()) && !renamed_old.contains(e.name()))
        .collect();
    Matched {
        pairs,
        added,
        removed,
    }
}

/// `` `a` and `b` `` or `` `a`, `b` and `c` ``.
fn join_names(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

/// P6: every name used twice within a kind of `ontology`, and every attribute name used twice
/// within one concept, as messages starting with `label`.
pub(crate) fn duplicates(ontology: &Ontology, label: &str) -> Vec<String> {
    let mut messages = Vec::new();
    let mut kind = |kind: &str, names: Vec<&str>, place: &str| {
        for name in repeated(names) {
            messages.push(format!(
                "{label}: {kind} name `{name}`{place} is used more than once; run `ontoform check`"
            ));
        }
    };
    kind("concept", names(&ontology.concepts), "");
    kind("relationship", names(&ontology.relationships), "");
    kind("metric", names(&ontology.metrics), "");
    kind("rule", names(&ontology.rules), "");
    for concept in &ontology.concepts {
        let place = format!(" of concept `{}`", concept.name.value);
        kind("attribute", names(&concept.attributes), &place);
    }
    messages
}

/// The names of `entries`.
fn names<T: Named>(entries: &[T]) -> Vec<&str> {
    entries.iter().map(Named::name).collect()
}

/// The names that occur more than once, each once, sorted.
fn repeated(names: Vec<&str>) -> BTreeSet<&str> {
    let mut seen = BTreeSet::new();
    names.into_iter().filter(|n| !seen.insert(*n)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ontology::{parse, Parsed};

    fn ontology(source: &str) -> Ontology {
        match parse(source) {
            Ok(Parsed::Supported(o)) => o,
            other => panic!("not a format-1 file: {other:?}"),
        }
    }

    fn rules(spec: &[(&str, Option<&str>)]) -> Ontology {
        let mut text = String::new();
        for (name, from) in spec {
            text.push_str(&format!(
                "[[rules]]\nname = \"{name}\"\nstatement = \"s\"\n"
            ));
            if let Some(from) = from {
                text.push_str(&format!("renamed_from = \"{from}\"\n"));
            }
        }
        ontology(&text)
    }

    struct Outcome {
        pairs: Vec<(String, String, bool)>,
        added: Vec<String>,
        removed: Vec<String>,
        notes: Vec<String>,
        errors: Vec<String>,
    }

    fn run(old: &[(&str, Option<&str>)], new: &[(&str, Option<&str>)]) -> Outcome {
        let (old, new) = (rules(old), rules(new));
        let (mut notes, mut errors) = (Vec::new(), Vec::new());
        let m = match_entries(
            &Scope::kind("rule"),
            &old.rules,
            &new.rules,
            &mut notes,
            &mut errors,
        );
        Outcome {
            pairs: m
                .pairs
                .iter()
                .map(|p| (p.old.name().into(), p.new.name().into(), p.renamed))
                .collect(),
            added: m.added.iter().map(|e| e.name().into()).collect(),
            removed: m.removed.iter().map(|e| e.name().into()).collect(),
            notes,
            errors,
        }
    }

    #[test]
    fn step_1_matches_by_name_and_notes_a_stale_rename() {
        let o = run(&[("a", None)], &[("a", Some("z"))]);
        assert_eq!(o.pairs, [("a".into(), "a".into(), false)]);
        assert!(o.added.is_empty() && o.removed.is_empty() && o.errors.is_empty());
        assert_eq!(
            o.notes,
            ["rule `a`: `renamed_from = \"z\"` is stale, the old file already has rule `a`"]
        );
    }

    #[test]
    fn step_2_renames_or_copies() {
        let o = run(&[("a", None)], &[("b", Some("a"))]);
        assert_eq!(o.pairs, [("a".into(), "b".into(), true)]);
        assert!(o.added.is_empty() && o.removed.is_empty() && o.notes.is_empty());
        let copy = run(&[("a", None)], &[("a", None), ("b", Some("a"))]);
        assert_eq!(copy.pairs, [("a".into(), "a".into(), false)]);
        assert_eq!(copy.added, ["b"]);
        assert_eq!(
            copy.notes,
            ["rule `b`: `renamed_from = \"a\"` ignored, rule `a` still exists"]
        );
        assert!(copy.errors.is_empty());
    }

    #[test]
    fn step_2_with_both_names_in_the_old_file_is_stale() {
        // 06.14: the old file has `a` and `b`; the new file has only `b`, renamed from `a`.
        let o = run(&[("a", None), ("b", None)], &[("b", Some("a"))]);
        assert_eq!(o.pairs, [("b".into(), "b".into(), false)]);
        assert_eq!(o.removed, ["a"]);
        assert_eq!(o.notes.len(), 1);
    }

    #[test]
    fn step_3_is_an_error_and_step_4_an_addition() {
        let o = run(&[("a", None)], &[("b", Some("x")), ("c", None)]);
        assert_eq!(
            o.errors,
            ["rule `b`: `renamed_from = \"x\"` names no rule of the old file, which has no rule `b` either"]
        );
        assert_eq!(o.added, ["c"]);
        assert_eq!(o.removed, ["a"]);
    }

    #[test]
    fn two_renames_from_one_entry_are_an_error() {
        let o = run(&[("a", None)], &[("b", Some("a")), ("c", Some("a"))]);
        assert_eq!(
            o.errors,
            ["rules `b` and `c` both have `renamed_from = \"a\"`"]
        );
        assert!(o.pairs.is_empty());
        assert!(o.removed.is_empty());
    }

    #[test]
    fn attribute_messages_name_the_concept() {
        let old = ontology("[[concepts]]\nname = \"policy\"\n");
        let new = ontology(
            "[[concepts]]\nname = \"policy\"\n[[concepts.attributes]]\nname = \"state\"\n\
             column = \"S\"\nrenamed_from = \"status\"\n",
        );
        let (mut notes, mut errors) = (Vec::new(), Vec::new());
        let scope = Scope {
            kind: "attribute",
            concept: Some("policy"),
            old_concept: Some("policy"),
        };
        match_entries(
            &scope,
            &old.concepts[0].attributes,
            &new.concepts[0].attributes,
            &mut notes,
            &mut errors,
        );
        assert_eq!(
            errors,
            [
                "attribute `state` of concept `policy`: `renamed_from = \"status\"` names no \
              attribute of concept `policy` of the old file, which has no attribute `state` either"
            ]
        );
    }

    #[test]
    fn duplicates_are_found_per_kind() {
        let o = ontology(
            "[[concepts]]\nname = \"x\"\n[[concepts.attributes]]\nname = \"a\"\ncolumn = \"A\"\n\
             [[concepts.attributes]]\nname = \"a\"\ncolumn = \"B\"\n\
             [[concepts]]\nname = \"x\"\n\
             [[metrics]]\nname = \"x\"\nconcept = \"x\"\naggregation = \"count\"\nmeasure = \"A\"\n",
        );
        assert_eq!(
            duplicates(&o, "f.toml"),
            [
                "f.toml: concept name `x` is used more than once; run `ontoform check`",
                "f.toml: attribute name `a` of concept `x` is used more than once; run `ontoform check`",
            ]
        );
    }
}
