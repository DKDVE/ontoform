//! `search_concepts` (spec 04, Decision 04.8; plan, Design, Search): concepts whose name, or
//! the meaning of one of whose coded values, contains the query's words as a run.

use crate::ontology::Values;

use super::index::Index;

/// At most this many concepts are returned (D4).
pub(crate) const MAX_RESULTS: usize = 25;

/// How a concept matched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Matched {
    /// By its name.
    Name,
    /// Only through the meaning of a coded value.
    Value,
}

/// One coded value whose meaning matched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ValueHit<'a> {
    /// The attribute's name.
    pub(crate) attribute: &'a str,
    /// The stored code.
    pub(crate) code: &'a str,
    /// Its meaning.
    pub(crate) meaning: &'a str,
}

/// One concept found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Hit<'a> {
    /// The concept's name.
    pub(crate) concept: &'a str,
    /// How it matched.
    pub(crate) matched: Matched,
    /// Every value whose meaning matched, by attribute file order then code.
    pub(crate) values: Vec<ValueHit<'a>>,
}

/// The words of `text`: maximal runs of alphanumeric characters, lowercased.
pub(crate) fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Whether `query` (non-empty) occurs as a contiguous run of `text`.
fn contains_run(text: &[String], query: &[String]) -> bool {
    !query.is_empty() && text.windows(query.len()).any(|w| w == query)
}

/// The concepts matching `query`'s words (non-empty): name matches by name, then value-only
/// matches by name, at most [`MAX_RESULTS`]; the flag is `true` when more matched.
pub(crate) fn search<'a>(index: &'a Index, query: &[String]) -> (Vec<Hit<'a>>, bool) {
    let mut by_name = Vec::new();
    let mut by_value = Vec::new();
    for concept in &index.ontology().concepts {
        let mut values = Vec::new();
        for attribute in &concept.attributes {
            let Some(located) = &attribute.values else {
                continue;
            };
            let Values::Map(map) = &located.value else {
                continue;
            };
            for (code, meaning) in map {
                if contains_run(&words(meaning), query) {
                    values.push(ValueHit {
                        attribute: &attribute.name.value,
                        code,
                        meaning,
                    });
                }
            }
        }
        let name = &concept.name.value;
        if contains_run(&words(name), query) {
            by_name.push(Hit {
                concept: name,
                matched: Matched::Name,
                values,
            });
        } else if !values.is_empty() {
            by_value.push(Hit {
                concept: name,
                matched: Matched::Value,
                values,
            });
        }
    }
    by_name.sort_by(|a, b| a.concept.cmp(b.concept));
    by_value.sort_by(|a, b| a.concept.cmp(b.concept));
    let mut hits = by_name;
    hits.extend(by_value);
    let truncated = hits.len() > MAX_RESULTS;
    hits.truncate(MAX_RESULTS);
    (hits, truncated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::serve::index::tests::index_of;

    fn w(text: &str) -> Vec<String> {
        words(text)
    }

    #[test]
    fn splits_words() {
        assert_eq!(w("PolicyHolder"), vec!["policyholder"]);
        assert_eq!(w("party_as_agent"), vec!["party", "as", "agent"]);
        assert_eq!(
            w("  Agent-Commission, x "),
            vec!["agent", "commission", "x"]
        );
        assert_eq!(w("Größe Ÿ_ÉTÉ"), vec!["größe", "ÿ", "été"]);
        assert!(w(" _-.,").is_empty());
        assert!(w("").is_empty());
    }

    #[test]
    fn matches_whole_words_as_a_run() {
        let text = w("agreement_party_role");
        assert!(contains_run(&text, &w("party role")));
        assert!(contains_run(&text, &w("PARTY")));
        assert!(!contains_run(&text, &w("role party")));
        assert!(!contains_run(&text, &w("agreement role")));
        assert!(!contains_run(&text, &w("part")));
        assert!(!contains_run(&w("agency"), &w("agent")));
        assert!(!contains_run(&w("PolicyHolder"), &w("holder")));
        assert!(!contains_run(&text, &[]));
    }

    const FILE: &str = "format = 1\nname = \"x\"\n\
        [[concepts]]\nname = \"Party Role\"\ntable = \"T\"\nkey = [\"k\"]\n\
        [[concepts.attributes]]\nname = \"role\"\ncolumn = \"c\"\n\
        values = { PH = \"PolicyHolder\", AG = \"Agent\", XA = \"Sub agent\" }\n\
        [[concepts.attributes]]\nname = \"kind\"\ncolumn = \"d\"\nvalues = { A = \"agent\" }\n\
        [[concepts]]\nname = \"Agent Commission\"\n\
        [[concepts]]\nname = \"agency\"\n\
        [[concepts]]\nname = \"Agent\"\n\
        [[concepts.attributes]]\nname = \"t\"\ncolumn = \"t\"\nvalues = { Z = \"agent\" }\n";

    #[test]
    fn orders_name_matches_first_then_value_matches() {
        let index = index_of(FILE);
        let (hits, truncated) = search(&index, &w("agent"));
        assert!(!truncated);
        let summary: Vec<(&str, Matched)> = hits.iter().map(|h| (h.concept, h.matched)).collect();
        assert_eq!(
            summary,
            vec![
                ("Agent", Matched::Name),
                ("Agent Commission", Matched::Name),
                ("Party Role", Matched::Value),
            ]
        );
        // A name match still lists its matching values.
        assert_eq!(hits[0].values.len(), 1);
        // Attribute file order, then code.
        let values: Vec<(&str, &str)> = hits[2]
            .values
            .iter()
            .map(|v| (v.attribute, v.code))
            .collect();
        assert_eq!(values, vec![("role", "AG"), ("role", "XA"), ("kind", "A")]);
    }

    #[test]
    fn caps_at_25() {
        for (count, truncated) in [(25, false), (26, true)] {
            let mut text = String::from("format = 1\nname = \"x\"\n");
            for i in 0..count {
                text.push_str(&format!("[[concepts]]\nname = \"thing {i:02}\"\n"));
            }
            let index = index_of(&text);
            let (hits, was_truncated) = search(&index, &w("thing"));
            assert_eq!(hits.len(), 25);
            assert_eq!(was_truncated, truncated);
            assert_eq!(hits[0].concept, "thing 00");
        }
    }
}
