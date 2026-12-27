//! The three renderings of a diff (plan decision P9): text, Markdown and JSON Lines. Every one
//! is empty when there is no change, uses LF only and ends with one newline.

use std::fmt::Write as _;

use crate::json::json_string;

use super::{Change, ChangeKind, Diff, FieldChange, FieldValue};

/// One line per change, and for a "changed" entry or a value one indented line per field:
/// `  key: ["A", "B"] -> ["B", "A"]`.
pub fn render_text(diff: &Diff) -> String {
    let mut out = String::new();
    for change in &diff.changes {
        let _ = writeln!(out, "{}", headline(change, &|s| format!("`{}`", escape(s))));
        for field in &change.fields {
            let _ = write!(
                out,
                "  {}: {} -> {}",
                field.field,
                value_text(&field.old),
                value_text(&field.new)
            );
            if let Some(note) = &field.note {
                let _ = write!(out, " ({})", escape(note));
            }
            out.push('\n');
        }
    }
    out
}

/// A count line, a blank line, then one list item per change with nested items for the fields.
/// Every name and value is a code span (P9), so nothing from the file renders as Markdown.
pub fn render_markdown(diff: &Diff) -> String {
    let mut out = String::new();
    let n = diff.changes.len();
    if n == 0 {
        return out;
    }
    let noun = if n == 1 { "change" } else { "changes" };
    let _ = writeln!(out, "**{n} {noun} to the ontology**\n");
    for change in &diff.changes {
        let _ = writeln!(out, "- {}", headline(change, &code_span));
        for field in &change.fields {
            let _ = write!(
                out,
                "  - {}: {} -> {}",
                field.field,
                code_span(&value_text(&field.old)),
                code_span(&value_text(&field.new))
            );
            if let Some(note) = &field.note {
                let _ = write!(out, " ({})", code_span(note));
            }
            out.push('\n');
        }
    }
    out
}

/// JSON Lines: one object per change, keys `change`, `name`, `concept`, `attribute`,
/// `old_name`, `fields`, in that order, each only when it applies (P9; `docs/diff.schema.json`).
pub fn render_json(diff: &Diff) -> String {
    let mut out = String::new();
    for change in &diff.changes {
        let mut parts = vec![format!("\"change\":{}", json_string(change.kind.name()))];
        if change.kind != ChangeKind::OntologyChanged {
            parts.push(format!("\"name\":{}", json_string(&change.name)));
        }
        if let Some(concept) = &change.concept {
            parts.push(format!("\"concept\":{}", json_string(concept)));
        }
        if let Some(attribute) = &change.attribute {
            parts.push(format!("\"attribute\":{}", json_string(attribute)));
        }
        if let Some(old) = &change.old_name {
            parts.push(format!("\"old_name\":{}", json_string(old)));
        }
        if !change.fields.is_empty() {
            let fields: Vec<String> = change.fields.iter().map(field_json).collect();
            parts.push(format!("\"fields\":[{}]", fields.join(",")));
        }
        let _ = writeln!(out, "{{{}}}", parts.join(","));
    }
    out
}

/// The words of a change, with names formatted by `name`:
/// `` attribute `status` of concept `claim` renamed from `state` ``.
fn headline(change: &Change, name: &dyn Fn(&str) -> String) -> String {
    let verb = change.kind.verb();
    let mut line = match change.kind.entry() {
        "ontology" => format!("ontology {verb}"),
        entry => {
            let mut line = format!("{entry} {}", name(&change.name));
            if let Some(attribute) = &change.attribute {
                let _ = write!(line, " of attribute {}", name(attribute));
            }
            if let Some(concept) = &change.concept {
                let _ = write!(line, " of concept {}", name(concept));
            }
            let _ = write!(line, " {verb}");
            line
        }
    };
    if let Some(old) = &change.old_name {
        let _ = write!(line, " from {}", name(old));
    }
    line
}

/// A field value in the text form: strings in TOML basic-string form, `(none)` when absent.
fn value_text(value: &FieldValue) -> String {
    match value {
        FieldValue::Absent => "(none)".to_string(),
        FieldValue::Text(text) => toml_string(text),
        FieldValue::List(items) => {
            let items: Vec<String> = items.iter().map(|i| toml_string(i)).collect();
            format!("[{}]", items.join(", "))
        }
        FieldValue::Join(pairs) => {
            let pairs: Vec<String> = pairs
                .iter()
                .map(|(from, to)| {
                    format!(
                        "{{ from = {}, to = {} }}",
                        toml_string(from),
                        toml_string(to)
                    )
                })
                .collect();
            format!("[{}]", pairs.join(", "))
        }
        FieldValue::Values(map) => {
            if map.is_empty() {
                return "{}".to_string();
            }
            let entries: Vec<String> = map
                .iter()
                .map(|(code, meaning)| format!("{} = {}", toml_string(code), toml_string(meaning)))
                .collect();
            format!("{{ {} }}", entries.join(", "))
        }
        FieldValue::Malformed(reason) => format!("(malformed: {})", escape(reason)),
    }
}

/// One field as a JSON object: `field`, `old`, `new` and an optional `note`.
fn field_json(field: &FieldChange) -> String {
    let mut out = format!(
        "{{\"field\":{},\"old\":{},\"new\":{}",
        json_string(field.field),
        value_json(&field.old),
        value_json(&field.new)
    );
    if let Some(note) = &field.note {
        let _ = write!(out, ",\"note\":{}", json_string(note));
    }
    out.push('}');
    out
}

/// A field value as JSON: `null`, a string, an array of strings, an array of `{"from","to"}`
/// or an object of code to meaning. Malformed `values` are the string `malformed: <reason>`.
fn value_json(value: &FieldValue) -> String {
    match value {
        FieldValue::Absent => "null".to_string(),
        FieldValue::Text(text) => json_string(text),
        FieldValue::List(items) => {
            let items: Vec<String> = items.iter().map(|i| json_string(i)).collect();
            format!("[{}]", items.join(","))
        }
        FieldValue::Join(pairs) => {
            let pairs: Vec<String> = pairs
                .iter()
                .map(|(from, to)| {
                    format!(
                        "{{\"from\":{},\"to\":{}}}",
                        json_string(from),
                        json_string(to)
                    )
                })
                .collect();
            format!("[{}]", pairs.join(","))
        }
        FieldValue::Values(map) => {
            let entries: Vec<String> = map
                .iter()
                .map(|(code, meaning)| format!("{}:{}", json_string(code), json_string(meaning)))
                .collect();
            format!("{{{}}}", entries.join(","))
        }
        FieldValue::Malformed(reason) => json_string(&format!("malformed: {reason}")),
    }
}

/// `text` as a TOML basic string on one line: `"` and `\` escaped, control characters as `\n`,
/// `\t`, `\r` or `\uXXXX`.
pub(crate) fn toml_string(text: &str) -> String {
    format!("\"{}\"", escape_with(text, true))
}

/// Control characters escaped as in [`toml_string`], quotes left alone: for names in the text
/// form, so every change stays on one line.
fn escape(text: &str) -> String {
    escape_with(text, false)
}

/// The escaping of [`toml_string`] and [`escape`].
fn escape_with(text: &str, quotes: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '"' if quotes => out.push_str("\\\""),
            '\\' if quotes => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if u32::from(c) < 0x20 || c == '\u{7f}' => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out
}

/// `text` as a CommonMark code span: a backtick fence longer than any run of backticks in it,
/// a space of padding on each side when it starts or ends with a backtick or a space, and
/// line endings turned into spaces (P9).
fn code_span(text: &str) -> String {
    let text: String = text
        .chars()
        .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
        .collect();
    let mut longest = 0;
    let mut run = 0;
    for c in text.chars() {
        if c == '`' {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    let fence = "`".repeat(longest + 1);
    let pad = text.is_empty() || text.starts_with(['`', ' ']) || text.ends_with(['`', ' ']);
    if pad {
        format!("{fence} {text} {fence}")
    } else {
        format!("{fence}{text}{fence}")
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn change(kind: ChangeKind, name: &str) -> Change {
        Change {
            kind,
            name: name.into(),
            concept: None,
            attribute: None,
            old_name: None,
            fields: Vec::new(),
        }
    }

    #[test]
    fn toml_strings_stay_on_one_line() {
        assert_eq!(toml_string("a\"b\\c"), "\"a\\\"b\\\\c\"");
        assert_eq!(toml_string("x\ny\tz\u{1}"), "\"x\\ny\\tz\\u0001\"");
        assert_eq!(toml_string("é"), "\"é\"");
    }

    #[test]
    fn code_spans_fence_and_pad() {
        assert_eq!(code_span("plain"), "`plain`");
        assert_eq!(code_span("a`b"), "``a`b``");
        assert_eq!(code_span("a``b`"), "``` a``b` ```");
        assert_eq!(code_span("`x"), "`` `x ``");
        assert_eq!(code_span(" x"), "`  x `");
        assert_eq!(code_span("a\nb"), "`a b`");
        assert_eq!(code_span("@someone"), "`@someone`");
        assert_eq!(code_span(""), "`  `");
    }

    #[test]
    fn empty_diff_renders_nothing() {
        let diff = Diff::default();
        assert_eq!(render_text(&diff), "");
        assert_eq!(render_markdown(&diff), "");
        assert_eq!(render_json(&diff), "");
    }

    #[test]
    fn renders_each_form() {
        let mut renamed = change(ChangeKind::ConceptRenamed, "claim");
        renamed.old_name = Some("claims".into());
        let mut changed = change(ChangeKind::ConceptChanged, "claim");
        changed.fields = vec![FieldChange {
            field: "key",
            old: FieldValue::List(vec!["A".into(), "B".into()]),
            new: FieldValue::List(vec!["B".into(), "A".into()]),
            note: None,
        }];
        let mut value = change(ChangeKind::ValueAdded, "PH");
        value.concept = Some("role".into());
        value.attribute = Some("code".into());
        value.fields = vec![FieldChange {
            field: "meaning",
            old: FieldValue::Absent,
            new: FieldValue::Text("Policyholder".into()),
            note: None,
        }];
        let mut meta = change(ChangeKind::OntologyChanged, "");
        meta.fields = vec![FieldChange {
            field: "description",
            old: FieldValue::Text("a".into()),
            new: FieldValue::Values(BTreeMap::from([("X".into(), "y".into())])),
            note: Some("n".into()),
        }];
        let diff = Diff {
            changes: vec![meta, renamed, changed, value],
            notes: Vec::new(),
        };
        assert_eq!(
            render_text(&diff),
            "ontology changed\n  description: \"a\" -> { \"X\" = \"y\" } (n)\n\
             concept `claim` renamed from `claims`\n\
             concept `claim` changed\n  key: [\"A\", \"B\"] -> [\"B\", \"A\"]\n\
             value `PH` of attribute `code` of concept `role` added\n  meaning: (none) -> \"Policyholder\"\n"
        );
        assert_eq!(
            render_markdown(&diff),
            "**4 changes to the ontology**\n\n\
             - ontology changed\n  - description: `\"a\"` -> `{ \"X\" = \"y\" }` (`n`)\n\
             - concept `claim` renamed from `claims`\n\
             - concept `claim` changed\n  - key: `[\"A\", \"B\"]` -> `[\"B\", \"A\"]`\n\
             - value `PH` of attribute `code` of concept `role` added\n  - meaning: `(none)` -> `\"Policyholder\"`\n"
        );
        assert_eq!(
            render_json(&diff),
            "{\"change\":\"ontology-changed\",\"fields\":[{\"field\":\"description\",\"old\":\"a\",\"new\":{\"X\":\"y\"},\"note\":\"n\"}]}\n\
             {\"change\":\"concept-renamed\",\"name\":\"claim\",\"old_name\":\"claims\"}\n\
             {\"change\":\"concept-changed\",\"name\":\"claim\",\"fields\":[{\"field\":\"key\",\"old\":[\"A\",\"B\"],\"new\":[\"B\",\"A\"]}]}\n\
             {\"change\":\"value-added\",\"name\":\"PH\",\"concept\":\"role\",\"attribute\":\"code\",\"fields\":[{\"field\":\"meaning\",\"old\":null,\"new\":\"Policyholder\"}]}\n"
        );
    }

    #[test]
    fn text_names_stay_on_one_line() {
        let c = change(ChangeKind::RuleAdded, "a\nb");
        let diff = Diff {
            changes: vec![c],
            notes: Vec::new(),
        };
        assert_eq!(render_text(&diff), "rule `a\\nb` added\n");
        assert_eq!(
            render_markdown(&diff),
            "**1 change to the ontology**\n\n- rule `a b` added\n"
        );
    }
}
