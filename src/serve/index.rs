//! The read-only index `serve` answers from, built once at start (spec 04, Decision 04.4).

use std::collections::BTreeMap;

use crate::ontology::{Concept, Metric, Ontology, Relationship};

/// One end of a relationship as seen from a concept: the relationship, the concept at the
/// other end and whether the relationship is walked as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Edge {
    /// Index of the relationship in the ontology's `relationships`.
    pub(crate) relationship: usize,
    /// The concept at the other end.
    pub(crate) neighbour: String,
    /// `true` when walking from this concept follows the relationship's own direction.
    pub(crate) forward: bool,
}

/// The ontology as read at start, with lookups by name and the relationship graph.
///
/// Holds only owned, read-only data, so an `Arc<Index>` can be shared by every request.
#[derive(Debug)]
pub struct Index {
    ontology: Ontology,
    source: String,
    file_name: String,
    concepts: BTreeMap<String, usize>,
    metrics: BTreeMap<String, usize>,
    adjacency: BTreeMap<String, Vec<Edge>>,
}

impl Index {
    /// Builds the index of `ontology`, whose text is `source` and whose file is `file_name`.
    ///
    /// `ontology` must have passed `check_without_schema` with no error: names are then
    /// unique, so the first entry of each name is the only one.
    pub fn new(ontology: Ontology, source: String, file_name: String) -> Index {
        let mut concepts = BTreeMap::new();
        for (i, concept) in ontology.concepts.iter().enumerate() {
            concepts.entry(concept.name.value.clone()).or_insert(i);
        }
        let mut metrics = BTreeMap::new();
        for (i, metric) in ontology.metrics.iter().enumerate() {
            metrics.entry(metric.name.value.clone()).or_insert(i);
        }
        let mut adjacency: BTreeMap<String, Vec<Edge>> = BTreeMap::new();
        for (i, r) in ontology.relationships.iter().enumerate() {
            let (from, to) = (&r.from.value, &r.to.value);
            if !concepts.contains_key(from) || !concepts.contains_key(to) {
                continue;
            }
            adjacency.entry(from.clone()).or_default().push(Edge {
                relationship: i,
                neighbour: to.clone(),
                forward: true,
            });
            adjacency.entry(to.clone()).or_default().push(Edge {
                relationship: i,
                neighbour: from.clone(),
                forward: false,
            });
        }
        Index {
            ontology,
            source,
            file_name,
            concepts,
            metrics,
            adjacency,
        }
    }

    /// The ontology file's text as read at start.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// The ontology file's base name.
    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    /// The whole ontology.
    pub(crate) fn ontology(&self) -> &Ontology {
        &self.ontology
    }

    /// The concept named exactly `name`.
    pub(crate) fn concept(&self, name: &str) -> Option<&Concept> {
        self.concepts
            .get(name)
            .and_then(|&i| self.ontology.concepts.get(i))
    }

    /// The metric named exactly `name`.
    pub(crate) fn metric(&self, name: &str) -> Option<&Metric> {
        self.metrics
            .get(name)
            .and_then(|&i| self.ontology.metrics.get(i))
    }

    /// The relationship at `index` in file order.
    pub(crate) fn relationship(&self, index: usize) -> Option<&Relationship> {
        self.ontology.relationships.get(index)
    }

    /// The edges at `concept`, in relationship file order (each self-relationship twice).
    pub(crate) fn edges(&self, concept: &str) -> &[Edge] {
        self.adjacency.get(concept).map_or(&[], Vec::as_slice)
    }

    /// Concept names that equal `name` if case is ignored, sorted by byte order (D1).
    pub(crate) fn concept_candidates(&self, name: &str) -> Vec<&str> {
        candidates(self.concepts.keys(), name)
    }

    /// Metric names that equal `name` if case is ignored, sorted by byte order (D1).
    pub(crate) fn metric_candidates(&self, name: &str) -> Vec<&str> {
        candidates(self.metrics.keys(), name)
    }
}

/// The names among `names` (sorted, as a `BTreeMap`'s keys are) equal to `name` once both are
/// lowercased with `str::to_lowercase`.
fn candidates<'a>(names: impl Iterator<Item = &'a String>, name: &str) -> Vec<&'a str> {
    let wanted = name.to_lowercase();
    names
        .filter(|n| n.to_lowercase() == wanted)
        .map(String::as_str)
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::ontology::{parse, Parsed};

    /// The index of an ontology text that parses as format 1.
    pub(crate) fn index_of(text: &str) -> Index {
        match parse(text) {
            Ok(Parsed::Supported(ontology)) => Index::new(ontology, text.into(), "o.toml".into()),
            other => panic!("not a format-1 ontology: {other:?}"),
        }
    }

    #[test]
    fn looks_names_up_exactly_and_lists_candidates() {
        let index = index_of(
            "format = 1\nname = \"x\"\n\
             [[concepts]]\nname = \"Claim\"\n[[concepts]]\nname = \"claim\"\n\
             [[concepts]]\nname = \"CLAIM\"\n[[concepts]]\nname = \"other\"\n",
        );
        assert!(index.concept("Claim").is_some());
        assert!(index.concept("cLaim").is_none());
        assert_eq!(
            index.concept_candidates("cLaim"),
            vec!["CLAIM", "Claim", "claim"]
        );
        assert!(index.concept_candidates("nothing").is_empty());
        assert!(index.metric_candidates("claim").is_empty());
    }

    #[test]
    fn edges_go_both_ways() {
        let index = index_of(
            "format = 1\nname = \"x\"\n[[concepts]]\nname = \"a\"\n[[concepts]]\nname = \"b\"\n\
             [[relationships]]\nname = \"r\"\nfrom = \"a\"\nto = \"b\"\ncardinality = \"one-to-many\"\n",
        );
        assert_eq!(
            index.edges("a"),
            &[Edge {
                relationship: 0,
                neighbour: "b".into(),
                forward: true
            }]
        );
        assert_eq!(
            index.edges("b"),
            &[Edge {
                relationship: 0,
                neighbour: "a".into(),
                forward: false
            }]
        );
        assert!(index.edges("c").is_empty());
    }
}
