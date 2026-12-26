//! Minting IRIs (spec 05, plan decisions P1, P2 and P4).
//!
//! Every minted IRI is `{base}{kind}/…`, and every name or code in it is one path segment
//! encoded by [`encode_segment`], so no two entries share an IRI (plan, Answer 3).

use std::fmt::Write as _;

use crate::ontology::Ontology;

use super::ExportError;

/// Encodes `text` as one IRI path segment (P2): every character that is not `iunreserved`
/// (RFC 3987) becomes the `%XX` encoding of its UTF-8 bytes, uppercase hex, as R2RML's
/// IRI-safe encoding does (§7.3). A segment that would be exactly `.` or `..` is written
/// `%2E` or `%2E%2E`, so no minted IRI has a dot segment.
pub(crate) fn encode_segment(text: &str) -> String {
    match text {
        "." => return "%2E".to_owned(),
        ".." => return "%2E%2E".to_owned(),
        _ => {}
    }
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if is_iunreserved(c) {
            out.push(c);
        } else {
            let mut bytes = [0u8; 4];
            for byte in c.encode_utf8(&mut bytes).bytes() {
                // Writing to a String cannot fail.
                let _ = write!(out, "%{byte:02X}");
            }
        }
    }
    out
}

/// RFC 3987 `iunreserved`: ASCII letters and digits, `-`, `.`, `_`, `~` and `ucschar`.
fn is_iunreserved(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_' | '~') || is_ucschar(c)
}

/// RFC 3987 `ucschar`.
fn is_ucschar(c: char) -> bool {
    let code = u32::from(c);
    matches!(code, 0xA0..=0xD7FF | 0xF900..=0xFDCF | 0xFDF0..=0xFFEF)
        || ((0x10000..=0xEFFFD).contains(&code) && (code & 0xFFFF) <= 0xFFFD)
}

/// The base IRI every minted IRI starts with (05.4, P4): `base_iri` when set, else
/// `urn:ontoform:{name}#` with the name encoded by [`encode_segment`].
///
/// # Errors
///
/// [`ExportError::InvalidBaseIri`] for a `base_iri` without a scheme, with a character Turtle
/// forbids in an IRI, with a second `#` or with a `%` not followed by two hex digits;
/// [`ExportError::Unchecked`] when there is no `base_iri` and no name.
pub(crate) fn base_iri(ontology: &Ontology) -> Result<String, ExportError> {
    match &ontology.base_iri {
        Some(base) if is_valid_base(base) => Ok(base.clone()),
        Some(base) => Err(ExportError::InvalidBaseIri(base.clone())),
        None => match &ontology.name {
            Some(name) if !name.value.is_empty() => {
                Ok(format!("urn:ontoform:{}#", encode_segment(&name.value)))
            }
            _ => Err(ExportError::Unchecked("the file has no `name`".to_owned())),
        },
    }
}

/// P4's checks on a `base_iri`.
fn is_valid_base(base: &str) -> bool {
    has_scheme(base)
        && !base.chars().any(is_forbidden)
        && base.matches('#').count() <= 1
        && percents_are_encodings(base)
}

/// Starts with `[A-Za-z][A-Za-z0-9+.-]*:`.
fn has_scheme(base: &str) -> bool {
    let Some(colon) = base.find(':') else {
        return false;
    };
    let scheme = &base[..colon];
    let mut chars = scheme.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
}

/// A character Turtle forbids in an IRI reference: below U+0021, `<>"{}|^` `` ` `` and `\`.
fn is_forbidden(c: char) -> bool {
    c <= ' ' || matches!(c, '<' | '>' | '"' | '{' | '}' | '|' | '^' | '`' | '\\')
}

/// Every `%` is followed by two hex digits.
fn percents_are_encodings(base: &str) -> bool {
    let bytes = base.as_bytes();
    bytes.iter().enumerate().all(|(i, &b)| {
        b != b'%'
            || (bytes.get(i + 1).is_some_and(u8::is_ascii_hexdigit)
                && bytes.get(i + 2).is_some_and(u8::is_ascii_hexdigit))
    })
}

/// The IRIs of one export (plan, Answer 3). Every name passed in is a raw name from
/// `ontology.toml`; each is encoded here.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Iris<'a> {
    /// The base IRI, from [`base_iri`].
    base: &'a str,
}

impl<'a> Iris<'a> {
    /// IRIs under `base`.
    pub(crate) fn new(base: &'a str) -> Self {
        Iris { base }
    }

    /// The base IRI itself: the ontology's IRI (P3).
    pub(crate) fn ontology(&self) -> &'a str {
        self.base
    }

    /// `{base}concept/{c}`.
    pub(crate) fn concept(&self, concept: &str) -> String {
        format!("{}concept/{}", self.base, encode_segment(concept))
    }

    /// `{base}attribute/{c}/{a}`.
    pub(crate) fn attribute(&self, concept: &str, attribute: &str) -> String {
        format!(
            "{}attribute/{}/{}",
            self.base,
            encode_segment(concept),
            encode_segment(attribute)
        )
    }

    /// `{base}attribute/{c}/{a}/values` (05.13).
    pub(crate) fn scheme(&self, concept: &str, attribute: &str) -> String {
        format!("{}/values", self.attribute(concept, attribute))
    }

    /// `{base}attribute/{c}/{a}/values/{code}` (05.13).
    pub(crate) fn value(&self, concept: &str, attribute: &str, code: &str) -> String {
        format!(
            "{}/{}",
            self.scheme(concept, attribute),
            encode_segment(code)
        )
    }

    /// `{base}relationship/{r}`.
    pub(crate) fn relationship(&self, relationship: &str) -> String {
        format!("{}relationship/{}", self.base, encode_segment(relationship))
    }

    /// `{base}metric/{m}`.
    pub(crate) fn metric(&self, metric: &str) -> String {
        format!("{}metric/{}", self.base, encode_segment(metric))
    }

    /// `{base}rule/{r}`.
    pub(crate) fn rule(&self, rule: &str) -> String {
        format!("{}rule/{}", self.base, encode_segment(rule))
    }

    /// The R2RML subject template `{base}concept/{c}/{k1}/{k2}…` (05.7, 05.12): one slot per
    /// key column, each column name escaped for a template (R2RML §7.3).
    pub(crate) fn subject_template(&self, concept: &str, key: &[String]) -> String {
        let mut template = self.concept(concept);
        for column in key {
            template.push_str("/{");
            template.push_str(&escape_template_column(column));
            template.push('}');
        }
        template
    }
}

/// A column name inside a template slot: `\`, `{` and `}` escaped by a backslash (R2RML §7.3).
fn escape_template_column(column: &str) -> String {
    let mut out = String::with_capacity(column.len());
    for c in column.chars() {
        if matches!(c, '\\' | '{' | '}') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::ontology::{parse, Parsed};

    fn ontology(source: &str) -> Ontology {
        match parse(source) {
            Ok(Parsed::Supported(ontology)) => ontology,
            other => panic!("{other:?}"),
        }
    }

    /// Decodes `%XX` triples back into bytes.
    fn decode(text: &str) -> String {
        let bytes = text.as_bytes();
        let mut out = Vec::new();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'%' {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap();
                out.push(u8::from_str_radix(hex, 16).unwrap());
                i += 3;
            } else {
                out.push(bytes[i]);
                i += 1;
            }
        }
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn encodes_segments() {
        assert_eq!(encode_segment("claim_Line-1.x~"), "claim_Line-1.x~");
        assert_eq!(encode_segment("Claim Line"), "Claim%20Line");
        assert_eq!(encode_segment("A/B"), "A%2FB");
        assert_eq!(encode_segment("50%"), "50%25");
        assert_eq!(encode_segment("a#b"), "a%23b");
        assert_eq!(encode_segment("{x}"), "%7Bx%7D");
        assert_eq!(encode_segment("é"), "é");
        assert_eq!(encode_segment("\u{E000}"), "%EE%80%80");
        assert_eq!(encode_segment("."), "%2E");
        assert_eq!(encode_segment(".."), "%2E%2E");
        assert_eq!(encode_segment("..."), "...");
    }

    #[test]
    fn accepts_and_refuses_bases() {
        for good in [
            "https://example.com/acme#",
            "urn:x:",
            "http://e.com/a/",
            "tag:a+b.c-d:x",
            "http://e.com/%20x#",
        ] {
            assert!(is_valid_base(good), "{good}");
        }
        for bad in [
            "example.com/acme#",
            "1http://e.com/",
            ":x",
            "http://e.com/a b",
            "http://e.com/<x>",
            "http://e.com/{x}",
            "http://e.com/a\\b",
            "http://e.com/a#b#",
            "http://e.com/%2",
            "http://e.com/%zz",
            "",
        ] {
            assert!(!is_valid_base(bad), "{bad}");
        }
    }

    #[test]
    fn base_iri_or_default() {
        let set = ontology("format = 1\nname = \"x\"\nbase_iri = \"https://e.com/o#\"\n");
        assert_eq!(base_iri(&set).unwrap(), "https://e.com/o#");
        let default = ontology("format = 1\nname = \"values test\"\n");
        assert_eq!(base_iri(&default).unwrap(), "urn:ontoform:values%20test#");
        let bad = ontology("format = 1\nname = \"x\"\nbase_iri = \"e.com\"\n");
        let error = base_iri(&bad).unwrap_err();
        assert_eq!(error.to_string(), "base_iri `e.com` is not an absolute IRI");
        let nameless = ontology("format = 1\n");
        assert!(matches!(
            base_iri(&nameless),
            Err(ExportError::Unchecked(_))
        ));
    }

    #[test]
    fn mints_kind_prefixed_iris() {
        let iris = Iris::new("https://e.com/o#");
        assert_eq!(
            iris.concept("Claim Line"),
            "https://e.com/o#concept/Claim%20Line"
        );
        assert_eq!(
            iris.attribute("claim", "status"),
            "https://e.com/o#attribute/claim/status"
        );
        assert_eq!(
            iris.scheme("claim", "status"),
            "https://e.com/o#attribute/claim/status/values"
        );
        assert_eq!(
            iris.value("claim", "status", "A B/é"),
            "https://e.com/o#attribute/claim/status/values/A%20B%2Fé"
        );
        assert_eq!(iris.relationship("r"), "https://e.com/o#relationship/r");
        assert_eq!(iris.metric("m"), "https://e.com/o#metric/m");
        assert_eq!(iris.rule("r"), "https://e.com/o#rule/r");
        assert_eq!(
            iris.subject_template("c", &["K1".to_owned(), "a{b}\\c".to_owned()]),
            "https://e.com/o#concept/c/{K1}/{a\\{b\\}\\\\c}"
        );
    }

    proptest! {
        #[test]
        fn encoded_segments_are_safe_and_decode_back(text in "\\PC*|[./%{}# ]{0,4}") {
            let encoded = encode_segment(&text);
            prop_assert!(!encoded.contains('/'));
            prop_assert!(encoded != "." && encoded != "..");
            let mut chars = encoded.chars();
            while let Some(c) = chars.next() {
                if c == '%' {
                    let hex: String = chars.by_ref().take(2).collect();
                    prop_assert!(hex.len() == 2 && hex.chars().all(|h| h.is_ascii_digit() || ('A'..='F').contains(&h)), "{encoded}");
                } else {
                    prop_assert!(is_iunreserved(c), "{c:?} in {encoded}");
                }
            }
            prop_assert_eq!(decode(&encoded), text);
        }
    }
}
