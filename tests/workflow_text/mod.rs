//! Line checks on workflow and action YAML files this repository writes, shared by
//! `tests/ci.rs` (spec 12), `tests/action.rs` (spec 06, plan decision P13) and
//! `tests/release.rs` (spec 07, P7).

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

/// `text` with its first SHA-pinned `uses:` line pinned by tag instead: `@<sha> # v6.1.0`
/// becomes `@v6`. It starts from whatever the file pins today, so a test that builds this bad
/// variant keeps working when Dependabot bumps a pin. `None` if no `uses:` line is pinned.
pub fn first_pin_by_tag(text: &str) -> Option<String> {
    let line = uses_lines(text).into_iter().find(|line| is_pinned(line))?;
    let (_, after) = line.split_once('@')?;
    let pin = after.trim_end();
    // `pin` is "<40-hex sha> # v<version>"; the version starts after those 44 characters.
    let major = pin.get(44..)?.split('.').next()?;
    let tagged = line.replacen(&format!("@{pin}"), &format!("@v{major}"), 1);
    Some(text.replacen(line, &tagged, 1))
}

/// The number of leading spaces.
pub fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// P17: no `run:` value or block, in any YAML form, contains `${{`.
pub fn check_no_expressions_in_run(text: &str) -> Result<(), String> {
    let lines: Vec<&str> = text.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        let plain = line.replace(['"', '\''], "");
        if plain.trim_start().starts_with('#') {
            continue;
        }
        let Some(column) = plain.find("run:") else {
            continue;
        };
        // `runs:` and other keys merely ending in `run` are not `run:`.
        let before = plain[..column].chars().last();
        if !matches!(before, None | Some(' ' | '{' | '-' | ',')) {
            continue;
        }
        if plain[column..].contains("${{") {
            return Err(format!("line {}: an expression in run: `{line}`", i + 1));
        }
        for (j, next) in lines.iter().enumerate().skip(i + 1) {
            if !next.trim().is_empty() && indent(next) <= column {
                break;
            }
            if next.contains("${{") {
                return Err(format!(
                    "line {}: an expression in the run: block of line {}",
                    j + 1,
                    i + 1
                ));
            }
        }
    }
    Ok(())
}
