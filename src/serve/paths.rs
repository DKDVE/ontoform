//! `join_path`'s search (spec 04, plan, Design, Join paths): every shortest chain of
//! relationships between two concepts, walked in either direction, in a fixed order.

use std::collections::{BTreeMap, VecDeque};

use super::index::{Edge, Index};

/// At most this many paths are returned.
pub(crate) const MAX_PATHS: usize = 5;

/// One relationship walked from one concept to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Step {
    /// Index of the relationship in the ontology's `relationships`.
    pub(crate) relationship: usize,
    /// `true` when walked as written, from its `from` to its `to`.
    pub(crate) forward: bool,
}

/// What [`shortest_paths`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Paths {
    /// No chain of relationships links the two concepts.
    None,
    /// The first [`MAX_PATHS`] shortest paths in order, and whether there were more.
    Found(Vec<Vec<Step>>, bool),
}

/// Every concept's distance to `to`, counted in relationships, by breadth-first search.
fn distances<'a>(index: &'a Index, to: &'a str) -> BTreeMap<&'a str, usize> {
    let mut distance = BTreeMap::from([(to, 0)]);
    let mut queue = VecDeque::from([to]);
    while let Some(concept) = queue.pop_front() {
        let next = distance.get(concept).map_or(0, |d| d + 1);
        for edge in index.edges(concept) {
            if !distance.contains_key(edge.neighbour.as_str()) {
                distance.insert(&edge.neighbour, next);
                queue.push_back(&edge.neighbour);
            }
        }
    }
    distance
}

/// The shortest paths from `from` to `to` (both known concepts), ordered by the sequence of
/// concept names along the path, then by the sequence of relationship names; at most
/// [`MAX_PATHS`]. Enumeration stops at the path after the last one returned.
pub(crate) fn shortest_paths(index: &Index, from: &str, to: &str) -> Paths {
    let distance = distances(index, to);
    if !distance.contains_key(from) {
        return Paths::None;
    }
    let mut walk = Walk {
        index,
        distance: &distance,
        to,
        concepts: vec![from],
        paths: Vec::new(),
        truncated: false,
    };
    walk.descend(from);
    Paths::Found(walk.paths, walk.truncated)
}

/// The state of the depth-first walk.
struct Walk<'a> {
    index: &'a Index,
    distance: &'a BTreeMap<&'a str, usize>,
    to: &'a str,
    /// The concepts along the path so far.
    concepts: Vec<&'a str>,
    paths: Vec<Vec<Step>>,
    truncated: bool,
}

impl<'a> Walk<'a> {
    /// Whether enough paths have been seen to stop.
    fn full(&self) -> bool {
        self.truncated
    }

    /// Extends the concept sequence from `at` one step closer to `to`, neighbours in name order.
    fn descend(&mut self, at: &'a str) {
        if self.full() {
            return;
        }
        if at == self.to {
            self.emit();
            return;
        }
        let Some(&here) = self.distance.get(at) else {
            return;
        };
        let mut closer: Vec<&'a str> = self
            .index
            .edges(at)
            .iter()
            .map(|e| e.neighbour.as_str())
            .filter(|n| self.distance.get(n).is_some_and(|&d| d + 1 == here))
            .collect();
        closer.sort_unstable();
        closer.dedup();
        for next in closer {
            self.concepts.push(next);
            self.descend(next);
            self.concepts.pop();
            if self.full() {
                return;
            }
        }
    }

    /// Adds every combination of parallel relationships along the current concept sequence,
    /// in lexicographic order of relationship names.
    fn emit(&mut self) {
        let choices: Vec<Vec<Step>> = self
            .concepts
            .windows(2)
            .map(|pair| parallel(self.index, pair[0], pair[1]))
            .collect();
        let mut current = Vec::with_capacity(choices.len());
        self.combine(&choices, &mut current);
    }

    fn combine(&mut self, choices: &[Vec<Step>], current: &mut Vec<Step>) {
        if self.full() {
            return;
        }
        let depth = current.len();
        let Some(options) = choices.get(depth) else {
            if self.paths.len() == MAX_PATHS {
                self.truncated = true;
            } else {
                self.paths.push(current.clone());
            }
            return;
        };
        for step in options {
            current.push(*step);
            self.combine(choices, current);
            current.pop();
            if self.full() {
                return;
            }
        }
    }
}

/// The steps from `a` to its neighbour `b`, sorted by relationship name.
fn parallel(index: &Index, a: &str, b: &str) -> Vec<Step> {
    let mut steps: Vec<(&str, Step)> = index
        .edges(a)
        .iter()
        .filter(|e: &&Edge| e.neighbour == b)
        // Edge indices come from enumerating the same relationships, so the lookup never
        // fails; `join_path` reports an error if a step's relationship were ever missing.
        .filter_map(|e| {
            let r = index.relationship(e.relationship)?;
            Some((
                r.name.value.as_str(),
                Step {
                    relationship: e.relationship,
                    forward: e.forward,
                },
            ))
        })
        .collect();
    steps.sort_by(|x, y| x.0.cmp(y.0).then(y.1.forward.cmp(&x.1.forward)));
    steps.dedup_by(|x, y| x.0 == y.0);
    steps.into_iter().map(|(_, step)| step).collect()
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::serve::index::tests::index_of;

    /// A file with concepts `c0`..`c<n>` and relationships `(name, from, to)`.
    fn file(concepts: usize, relationships: &[(String, usize, usize)]) -> String {
        let mut text = String::from("format = 1\nname = \"g\"\n");
        for i in 0..concepts {
            text.push_str(&format!("[[concepts]]\nname = \"c{i}\"\n"));
        }
        for (name, from, to) in relationships {
            text.push_str(&format!(
                "[[relationships]]\nname = \"{name}\"\nfrom = \"c{from}\"\nto = \"c{to}\"\n\
                 cardinality = \"many-to-one\"\n"
            ));
        }
        text
    }

    fn rels(list: &[(&str, usize, usize)]) -> Vec<(String, usize, usize)> {
        list.iter()
            .map(|&(n, f, t)| (n.to_string(), f, t))
            .collect()
    }

    /// Each path as its relationship names with `<` for a backward step.
    fn named(index: &Index, paths: &Paths) -> (Vec<Vec<String>>, bool) {
        match paths {
            Paths::None => panic!("no path"),
            Paths::Found(paths, truncated) => (
                paths
                    .iter()
                    .map(|p| {
                        p.iter()
                            .map(|s| {
                                let name = &index.relationship(s.relationship).unwrap().name.value;
                                if s.forward {
                                    name.clone()
                                } else {
                                    format!("<{name}")
                                }
                            })
                            .collect()
                    })
                    .collect(),
                *truncated,
            ),
        }
    }

    #[test]
    fn same_concept_is_one_empty_path() {
        let index = index_of(&file(1, &[]));
        assert_eq!(
            shortest_paths(&index, "c0", "c0"),
            Paths::Found(vec![vec![]], false)
        );
    }

    #[test]
    fn unlinked_concepts_have_no_path() {
        let index = index_of(&file(3, &rels(&[("r", 0, 1)])));
        assert_eq!(shortest_paths(&index, "c0", "c2"), Paths::None);
    }

    #[test]
    fn walks_backwards_and_through_a_third() {
        // c0 <- c1 -> c2: from c0 the first step is walked backwards.
        let index = index_of(&file(3, &rels(&[("a", 1, 0), ("b", 1, 2)])));
        let (paths, truncated) = named(&index, &shortest_paths(&index, "c0", "c2"));
        assert_eq!(paths, vec![vec!["<a".to_string(), "b".to_string()]]);
        assert!(!truncated);
    }

    #[test]
    fn orders_by_concepts_then_relationship_names() {
        // Two routes c0 -> c1 -> c3 and c0 -> c2 -> c3; two parallel relationships c0 - c1.
        let index = index_of(&file(
            4,
            &rels(&[
                ("z", 0, 2),
                ("y", 2, 3),
                ("q", 0, 1),
                ("p", 1, 0),
                ("x", 1, 3),
            ]),
        ));
        let (paths, truncated) = named(&index, &shortest_paths(&index, "c0", "c3"));
        assert_eq!(
            paths,
            vec![
                vec!["<p".to_string(), "x".to_string()],
                vec!["q".to_string(), "x".to_string()],
                vec!["z".to_string(), "y".to_string()],
            ]
        );
        assert!(!truncated);
    }

    #[test]
    fn caps_at_five_paths() {
        for (count, truncated) in [(5, false), (6, true)] {
            let list: Vec<(String, usize, usize)> =
                (0..count).map(|i| (format!("r{i}"), 0, 1)).collect();
            let index = index_of(&file(2, &list));
            let (paths, was_truncated) = named(&index, &shortest_paths(&index, "c0", "c1"));
            assert_eq!(paths.len(), 5);
            assert_eq!(was_truncated, truncated);
            assert_eq!(paths[0], vec!["r0".to_string()]);
        }
    }

    /// Every walk of exactly `length` steps from `from` to `to`, as (concepts, names, steps).
    fn brute_force(
        index: &Index,
        from: &str,
        to: &str,
        length: usize,
    ) -> Vec<(Vec<String>, Vec<String>, Vec<Step>)> {
        let mut out = Vec::new();
        let mut stack = vec![(vec![from.to_string()], Vec::new(), Vec::new())];
        while let Some((concepts, names, steps)) = stack.pop() {
            let at = concepts.last().unwrap().clone();
            if steps.len() == length {
                if at == to {
                    out.push((concepts, names, steps));
                }
                continue;
            }
            for edge in index.edges(&at) {
                let r = index.relationship(edge.relationship).unwrap();
                let mut c = concepts.clone();
                c.push(edge.neighbour.clone());
                let mut n: Vec<String> = names.clone();
                n.push(r.name.value.clone());
                let mut s = steps.clone();
                s.push(Step {
                    relationship: edge.relationship,
                    forward: edge.forward,
                });
                stack.push((c, n, s));
            }
        }
        out.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
        out.dedup_by(|a, b| a.0 == b.0 && a.1 == b.1);
        out
    }

    fn graphs() -> impl Strategy<Value = (usize, Vec<(String, usize, usize)>)> {
        (2..6usize).prop_flat_map(|n| {
            (
                Just(n),
                prop::collection::vec((0..n, 0..n), 0..10).prop_map(|edges| {
                    edges
                        .into_iter()
                        .enumerate()
                        .map(|(i, (f, t))| (format!("r{}", (i * 7) % 10), f, t))
                        .collect::<Vec<_>>()
                }),
            )
        })
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(256))]

        #[test]
        fn paths_are_the_first_shortest_paths((n, list) in graphs(), from in 0..6usize, to in 0..6usize) {
            // Relationship names must be unique, as `check` requires.
            let mut seen = std::collections::BTreeSet::new();
            let list: Vec<_> = list.into_iter().filter(|(name, _, _)| seen.insert(name.clone())).collect();
            let (from, to) = (format!("c{}", from % n), format!("c{}", to % n));
            let index = index_of(&file(n, &list));
            let distance = distances(&index, &to);
            match shortest_paths(&index, &from, &to) {
                Paths::None => prop_assert!(!distance.contains_key(from.as_str())),
                Paths::Found(paths, truncated) => {
                    let length = distance[from.as_str()];
                    for path in &paths {
                        prop_assert_eq!(path.len(), length);
                    }
                    let all = brute_force(&index, &from, &to, length);
                    let expected: Vec<Vec<Step>> =
                        all.iter().take(MAX_PATHS).map(|(_, _, s)| s.clone()).collect();
                    prop_assert_eq!(&paths, &expected);
                    prop_assert_eq!(truncated, all.len() > MAX_PATHS);
                    prop_assert!(paths.len() <= MAX_PATHS);
                    let mut distinct = paths.clone();
                    distinct.dedup();
                    prop_assert_eq!(distinct.len(), paths.len());
                }
            }
        }
    }
}
