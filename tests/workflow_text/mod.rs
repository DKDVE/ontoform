//! Line checks on workflow and action YAML files this repository writes, shared by
//! `tests/ci.rs` (spec 12) and `tests/action.rs` (spec 06, plan decision P13).

#![allow(dead_code)]

/// A blank line or a YAML comment, which neither ends nor belongs to a block.
pub fn is_blank_or_comment(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.is_empty() || trimmed.starts_with('#')
}

/// The top-level `key:` line and every following line up to the next line at column 0 that is
/// neither blank nor a comment. Blank and comment lines inside are dropped.
pub fn top_level_block(text: &str, key: &str) -> Vec<String> {
    let start = format!("{key}:");
    let mut block = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        if inside {
            if is_blank_or_comment(line) {
                continue;
            }
            if !line.starts_with(' ') {
                break;
            }
            block.push(line.to_string());
        } else if line.starts_with(&start) {
            inside = true;
            block.push(line.to_string());
        }
    }
    block
}

/// Every line that contains `uses:` anywhere, so that a step written in another YAML form
/// (`-   uses:`, `- { uses: ... }`, `"uses":`) is still checked.
pub fn uses_lines(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|line| line.replace('"', "").contains("uses:"))
        .collect()
}

/// After `@`: exactly 40 lowercase hexadecimal characters, then ` # v` and a digit.
pub fn is_pinned(line: &str) -> bool {
    let Some((_, after)) = line.split_once('@') else {
        return false;
    };
    let Some(sha) = after.get(..40) else {
        return false;
    };
    let hex = sha
        .bytes()
        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    let rest = &after[40..];
    hex && rest.starts_with(" # v") && rest[4..].starts_with(|c: char| c.is_ascii_digit())
}
