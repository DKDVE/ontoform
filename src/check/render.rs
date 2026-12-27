//! Printing diagnostics: one line each for people, or JSON Lines (spec 01, How, answer 2).

use std::fmt::Write as _;

use super::Diagnostic;
use crate::json::json_string;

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::Code;
    use crate::ontology::Pos;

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
