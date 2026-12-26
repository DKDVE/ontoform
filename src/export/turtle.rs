//! Writing Turtle (spec 05, plan Answer 2 and P9): string literals, IRIs and subject blocks.

use std::fmt::Write as _;

/// The header line of both documents (P9): it names no version or path.
pub(crate) const HEADER: &str =
    "# Written by ontoform export from ontology.toml; edit that file instead.\n";

/// `text` as a single-line Turtle string literal with no language tag or datatype (Answer 2):
/// `\` → `\\`, `"` → `\"`, LF → `\n`, CR → `\r`, TAB → `\t`, any other character below U+0020
/// and U+007F → `\uXXXX`; everything else as UTF-8.
pub(crate) fn string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' || c == '\u{7F}' => {
                // Writing to a String cannot fail.
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A minted IRI written in full, `<…>` (P9). Minted IRIs contain no character Turtle forbids
/// (P2, P4), so nothing is escaped.
pub(crate) fn iri(iri: &str) -> String {
    format!("<{iri}>")
}

/// One subject and its predicates, in the order given (P9).
#[derive(Debug, Default)]
pub(crate) struct Block {
    /// The subject, as Turtle.
    subject: String,
    /// `(predicate, objects)` pairs, each as Turtle.
    pairs: Vec<(&'static str, Vec<String>)>,
}

impl Block {
    /// A block for `subject`, written as Turtle.
    pub(crate) fn new(subject: String) -> Self {
        Block {
            subject,
            pairs: Vec::new(),
        }
    }

    /// Adds one object of `predicate`.
    pub(crate) fn one(mut self, predicate: &'static str, object: String) -> Self {
        self.pairs.push((predicate, vec![object]));
        self
    }

    /// Adds `object` of `predicate` when there is one.
    pub(crate) fn optional(self, predicate: &'static str, object: Option<String>) -> Self {
        match object {
            Some(object) => self.one(predicate, object),
            None => self,
        }
    }

    /// Adds every object of `predicate`; they are sorted and repeats dropped when written.
    pub(crate) fn many(mut self, predicate: &'static str, objects: Vec<String>) -> Self {
        self.pairs.push((predicate, objects));
        self
    }

    /// Appends the block to `out`: `subject p o ;`, one predicate per line indented by four
    /// spaces, ` , ` between the objects of one predicate, ` .` at the end, then a newline.
    /// Predicates without objects are left out.
    pub(crate) fn write(self, out: &mut String) {
        out.push_str(&self.subject);
        let mut first = true;
        for (predicate, mut objects) in self.pairs {
            if objects.is_empty() {
                continue;
            }
            // By the term itself, so `<…s>` sorts before `<…s2>` (P9: "by attribute IRI").
            objects.sort_by(|a, b| sort_key(a).cmp(sort_key(b)));
            objects.dedup();
            out.push_str(if first { " " } else { " ;\n    " });
            first = false;
            out.push_str(predicate);
            out.push(' ');
            out.push_str(&objects.join(" , "));
        }
        out.push_str(" .\n");
    }
}

/// An object without the `<…>` around a full IRI, so IRIs sort as IRIs.
fn sort_key(object: &str) -> &str {
    object
        .strip_prefix('<')
        .and_then(|o| o.strip_suffix('>'))
        .unwrap_or(object)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    /// Parses `literal` as the object of one triple and returns its value.
    fn parse_literal(literal: &str) -> String {
        let document = format!("<urn:s> <urn:p> {literal} .\n");
        let triples: Vec<oxrdf::Triple> = oxttl::TurtleParser::new()
            .for_slice(document.as_bytes())
            .collect::<Result<_, _>>()
            .unwrap_or_else(|e| panic!("{e}: {document}"));
        assert_eq!(triples.len(), 1);
        match &triples[0].object {
            oxrdf::Term::Literal(literal) => {
                assert!(literal.language().is_none());
                assert_eq!(literal.datatype(), oxrdf::vocab::xsd::STRING);
                literal.value().to_owned()
            }
            other => panic!("{other}"),
        }
    }

    #[test]
    fn escapes_strings() {
        assert_eq!(string("a\"b"), "\"a\\\"b\"");
        assert_eq!(string("a\\b"), "\"a\\\\b\"");
        assert_eq!(string("a\nb\rc\td"), "\"a\\nb\\rc\\td\"");
        assert_eq!(string("\u{0}\u{1F}\u{7F}"), "\"\\u0000\\u001F\\u007F\"");
        assert_eq!(string("é ✓"), "\"é ✓\"");
        assert_eq!(string(""), "\"\"");
    }

    #[test]
    fn writes_blocks() {
        let mut out = String::new();
        Block::new("<urn:s>".into())
            .one("a", "owl:Class".into())
            .optional("skos:definition", None)
            .many(
                "ofm:grain",
                vec!["<urn:b>".into(), "<urn:a>".into(), "<urn:b>".into()],
            )
            .many("ofm:filter", Vec::new())
            .write(&mut out);
        assert_eq!(
            out,
            "<urn:s> a owl:Class ;\n    ofm:grain <urn:a> , <urn:b> .\n"
        );
    }

    proptest! {
        #[test]
        fn literals_round_trip(text in any::<String>()) {
            prop_assert_eq!(parse_literal(&string(&text)), text);
        }
    }
}
