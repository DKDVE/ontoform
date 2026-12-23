//! Printing diagnostics: one line each for people, or JSON Lines (spec 01, How, answer 2).

use std::fmt::Write as _;

use super::Diagnostic;

/// One line per diagnostic: `<file>:<line>:<column>: <severity>[<code>]: <message>` (01.15).
pub fn render_human(file: &str, diagnostics: &[Diagnostic]) -> String {
    let mut out = String::new();
    for d in diagnostics {
        let _ = writeln!(
            out,
            "{file}:{}:{}: {}[{}]: {}",
            d.pos.line,
            d.pos.column,
            d.severity().as_str(),
            d.code.name(),
            d.message
        );
    }
    out
}

/// JSON Lines: one object per diagnostic with the keys `code`, `severity`, `file`, `line`,
/// `column` and `message`, in that order (AC7).
pub fn render_json(file: &str, diagnostics: &[Diagnostic]) -> String {
    let mut out = String::new();
    for d in diagnostics {
        let _ = writeln!(
            out,
            "{{\"code\":{},\"severity\":{},\"file\":{},\"line\":{},\"column\":{},\"message\":{}}}",
            json_string(d.code.name()),
            json_string(d.severity().as_str()),
            json_string(file),
            d.pos.line,
            d.pos.column,
            json_string(&d.message)
        );
    }
    out
}

/// `text` as a JSON string: quotes, backslashes and control characters escaped.
fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if u32::from(c) < 0x20 || c == '\u{7f}' => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::Code;
    use crate::ontology::Pos;

    #[test]
    fn escapes_what_json_requires() {
        assert_eq!(json_string("plain"), "\"plain\"");
        assert_eq!(json_string("a\"b\\c"), "\"a\\\"b\\\\c\"");
        assert_eq!(json_string("x\ny\u{1}"), "\"x\\ny\\u0001\"");
        assert_eq!(json_string("é"), "\"é\"");
    }

    #[test]
    fn human_lines_carry_file_position_and_code() {
        let d = Diagnostic::new(
            Code::AbstractConcept,
            Pos { line: 3, column: 1 },
            "m".into(),
        );
        assert_eq!(
            render_human("o.toml", &[d]),
            "o.toml:3:1: warning[abstract-concept]: m\n"
        );
    }
}
