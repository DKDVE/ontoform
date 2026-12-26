//! Spec 12: the gate workflow and the Dependabot file, read as text. Needs no feature.
//!
//! The checks are line checks on files this repository writes (plan, Open question 7): a
//! reformatted workflow fails them even when it means the same thing, and each failure prints
//! what it read.

/// The gate workflow (spec 12, P1).
const WORKFLOW: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/.github/workflows/ci.yml");
/// The Dependabot configuration (spec 12, AC2).
const DEPENDABOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/.github/dependabot.yml");

/// The gate step's command (AC1).
const GATE: &str = "bash .claude/scripts/verify.sh";

/// The gate step's line, trimmed, exactly: `verify.sh` with `--locked` (plan, Open question 2).
const GATE_STEP: &str = "- run: VERIFY_CARGO_FLAGS=--locked bash .claude/scripts/verify.sh";

/// The `on:` block the gate workflow must have, exactly (AC1, Decision 12.6).
const EXPECTED_ON: &str = "on:\n  push:\n    branches: [main]\n  pull_request:";

/// The Dependabot file, exactly (AC2, Decision 12.2).
const EXPECTED_DEPENDABOT: [&str; 6] = [
    "version: 2",
    "updates:",
    "  - package-ecosystem: \"github-actions\"",
    "    directory: \"/\"",
    "    schedule:",
    "      interval: \"weekly\"",
];

/// Commands only `verify.sh` may run (AC1, P4).
const FORBIDDEN_COMMANDS: [&str; 4] = ["cargo fmt", "cargo clippy", "cargo test", "cargo run"];

/// The file at `path`; panics with the path if it cannot be read.
fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {path}: {e}"))
}

/// A blank line or a YAML comment, which neither ends nor belongs to a block.
fn is_blank_or_comment(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.is_empty() || trimmed.starts_with('#')
}

/// The top-level `key:` line and every following line up to the next line at column 0 that is
/// neither blank nor a comment. Blank and comment lines inside are dropped.
fn top_level_block(text: &str, key: &str) -> Vec<String> {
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

/// The top-level `on:` block, joined with newlines.
fn on_block(text: &str) -> String {
    top_level_block(text, "on").join("\n")
}

/// Every line that contains `uses:` anywhere, so that a step written in another YAML form
/// (`-   uses:`, `- { uses: ... }`, `"uses":`) is still checked.
fn uses_lines(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|line| line.replace('"', "").contains("uses:"))
        .collect()
}

/// After `@`: exactly 40 lowercase hexadecimal characters, then ` # v` and a digit.
fn is_pinned(line: &str) -> bool {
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

/// AC1: the triggers, the one gate step, and no cargo command outside `verify.sh`.
fn check_triggers_and_gate(text: &str) -> Result<(), String> {
    let on = on_block(text);
    if on != EXPECTED_ON {
        return Err(format!("the on: block is\n{on}\nexpected\n{EXPECTED_ON}"));
    }
    if text.contains("pull_request_target") {
        return Err("the workflow names pull_request_target".to_string());
    }
    let gate: Vec<&str> = text.lines().filter(|line| line.contains(GATE)).collect();
    match gate.as_slice() {
        [line] => {
            if line.trim() != GATE_STEP {
                return Err(format!("the gate line is `{line}`, expected `{GATE_STEP}`"));
            }
        }
        _ => return Err(format!("expected one line with `{GATE}`, found {gate:?}")),
    }
    for command in FORBIDDEN_COMMANDS {
        if text.contains(command) {
            return Err(format!("the workflow contains `{command}`"));
        }
    }
    // Stricter than the four commands: no other line names cargo at all (`Cargo.toml` is
    // capitalised), so `cargo +stable test` or `cargo nextest run` cannot slip in.
    let other_cargo: Vec<&str> = text
        .lines()
        .filter(|line| !line.contains(GATE) && line.contains("cargo"))
        .collect();
    if !other_cargo.is_empty() {
        return Err(format!(
            "lines other than the gate name cargo: {other_cargo:?}"
        ));
    }
    // A gate step that cannot fail the job, or may not run, is no gate.
    for word in ["continue-on-error", "if:"] {
        if text.contains(word) {
            return Err(format!("the workflow contains `{word}`"));
        }
    }
    Ok(())
}

/// AC2, the workflow half: at least one action, every one pinned to a full SHA with a version.
fn check_pinned(text: &str) -> Result<(), String> {
    let uses = uses_lines(text);
    if uses.is_empty() {
        return Err("the workflow has no uses: line".to_string());
    }
    let unpinned: Vec<&&str> = uses.iter().filter(|line| !is_pinned(line)).collect();
    if unpinned.is_empty() {
        Ok(())
    } else {
        Err(format!("not pinned to a SHA with a version: {unpinned:?}"))
    }
}

/// The checkout step sets `persist-credentials: false`, and nothing else names that option
/// (spec 12, How, Decisions of the person 6).
fn check_checkout_keeps_no_token(text: &str) -> Result<(), String> {
    let named = text.matches("persist-credentials").count();
    if named != 1 {
        return Err(format!(
            "persist-credentials named {named} times, expected once"
        ));
    }
    let lines: Vec<&str> = text.lines().collect();
    let Some(start) = lines
        .iter()
        .position(|line| line.contains("actions/checkout@"))
    else {
        return Err("the workflow has no actions/checkout step".to_string());
    };
    let step = lines[start + 1..]
        .iter()
        .take_while(|line| !line.trim_start().starts_with("- "));
    let mut found = false;
    for line in step {
        found |= line.trim() == "persist-credentials: false";
    }
    if found {
        Ok(())
    } else {
        Err("the checkout step does not set persist-credentials: false".to_string())
    }
}

/// AC3: read-only top-level permissions, none per job, nothing that names a credential, and a
/// checkout that keeps no token.
fn check_no_secrets_read_only(text: &str) -> Result<(), String> {
    check_checkout_keeps_no_token(text)?;
    let permissions = top_level_block(text, "permissions");
    if permissions != ["permissions:", "  contents: read"] {
        return Err(format!("the permissions: block is {permissions:?}"));
    }
    // Any form of a second declaration (quoted key, flow mapping) names the word again.
    let declared: Vec<&str> = text
        .lines()
        .filter(|line| line.contains("permissions"))
        .collect();
    if declared.len() != 1 {
        return Err(format!(
            "permissions: declared more than once: {declared:?}"
        ));
    }
    let upper = text.to_uppercase();
    for name in ["_API_KEY", "_BASE_URL"] {
        if upper.contains(name) {
            return Err(format!("the workflow names a variable ending in {name}"));
        }
    }
    if text.to_lowercase().contains("secrets") {
        return Err("the workflow contains `secrets` (case ignored)".to_string());
    }
    Ok(())
}

/// Spec 12, AC1.
#[test]
fn workflow_triggers_and_gate() {
    let text = read(WORKFLOW);
    if let Err(e) = check_triggers_and_gate(&text) {
        panic!("{WORKFLOW}: {e}");
    }
}

/// Spec 12, AC2.
#[test]
fn actions_pinned_and_dependabot() {
    let text = read(WORKFLOW);
    if let Err(e) = check_pinned(&text) {
        panic!("{WORKFLOW}: {e}");
    }
    let dependabot = read(DEPENDABOT);
    let lines: Vec<&str> = dependabot.lines().collect();
    assert_eq!(lines, EXPECTED_DEPENDABOT, "{DEPENDABOT}");
}

/// Spec 12, AC3.
#[test]
fn no_secrets_read_only() {
    let text = read(WORKFLOW);
    if let Err(e) = check_no_secrets_read_only(&text) {
        panic!("{WORKFLOW}: {e}");
    }
}

/// Spec 12, P3: each check rejects a workflow that breaks its rule, so a check that passes
/// everything is caught.
#[test]
fn checks_reject_bad_workflows() {
    let sha = "3d3c42e5aac5ba805825da76410c181273ba90b1";
    let good = format!(
        "name: CI\n\
         \n\
         # a comment at column 0\n\
         on:\n  push:\n    branches: [main]\n\
         # another comment at column 0\n\
         \x20 pull_request:\n\
         \n\
         permissions:\n  contents: read\n\
         \n\
         jobs:\n  gate:\n    runs-on: ubuntu-24.04\n    steps:\n\
         \x20     - uses: actions/checkout@{sha} # v7.0.1\n\
         \x20       with:\n\
         \x20         persist-credentials: false\n\
         \x20     - run: VERIFY_CARGO_FLAGS=--locked {GATE}\n"
    );
    assert_eq!(check_triggers_and_gate(&good), Ok(()));
    assert_eq!(check_pinned(&good), Ok(()));
    assert_eq!(check_no_secrets_read_only(&good), Ok(()));

    // is_pinned on single lines.
    assert!(is_pinned(&format!(
        "- uses: actions/checkout@{sha} # v7.0.1"
    )));
    assert!(!is_pinned("- uses: actions/checkout@v4"), "by tag");
    assert!(
        !is_pinned("- uses: actions/checkout@3d3c42e # v7.0.1"),
        "short SHA"
    );
    assert!(
        !is_pinned(&format!("- uses: actions/checkout@{sha}")),
        "no version comment"
    );
    assert!(
        !is_pinned(&format!("- uses: actions/checkout@{sha} # main")),
        "no version"
    );
    let upper = sha.to_uppercase();
    assert!(
        !is_pinned(&format!("- uses: a/b@{upper} # v1")),
        "uppercase SHA"
    );
    assert!(
        !is_pinned(&format!("- uses: a/b@{sha}0 # v1")),
        "41 characters"
    );

    // AC2 on whole files.
    let by_tag = good.replace(&format!("@{sha} # v7.0.1"), "@v7");
    assert!(check_pinned(&by_tag).is_err(), "uses: by tag");
    let no_uses = good.replace(
        &format!("      - uses: actions/checkout@{sha} # v7.0.1\n"),
        "",
    );
    assert!(check_pinned(&no_uses).is_err(), "no uses: line at all");
    for other_form in [
        "      -   uses: a/b@v1\n",
        "      - { uses: a/b@v1 }\n",
        "      - \"uses\": a/b@v1\n",
    ] {
        let with = format!("{good}{other_form}");
        assert!(check_pinned(&with).is_err(), "{other_form}");
    }

    // AC1.
    let target = good.replace("  pull_request:\n", "  pull_request_target:\n");
    assert!(
        check_triggers_and_gate(&target).is_err(),
        "pull_request_target"
    );
    let target_extra = good.replace("name: CI\n", "name: CI\n# pull_request_target\n");
    assert!(
        check_triggers_and_gate(&target_extra).is_err(),
        "pull_request_target in a comment"
    );
    let every_push = good.replace("    branches: [main]\n", "");
    assert!(
        check_triggers_and_gate(&every_push).is_err(),
        "push to any branch"
    );
    let flow = good.replace(
        "on:\n  push:\n    branches: [main]\n# another comment at column 0\n  pull_request:\n",
        "on: [push, pull_request]\n",
    );
    assert_ne!(flow, good);
    assert!(check_triggers_and_gate(&flow).is_err(), "flow-style on:");
    let extra_test = format!("{good}      - run: cargo test --features eval\n");
    assert!(
        check_triggers_and_gate(&extra_test).is_err(),
        "extra cargo test step"
    );
    for command in FORBIDDEN_COMMANDS {
        let extra = format!("{good}      - run: {command}\n");
        assert!(check_triggers_and_gate(&extra).is_err(), "extra {command}");
    }
    let twice = format!("{good}      - run: {GATE}\n");
    assert!(check_triggers_and_gate(&twice).is_err(), "gate step twice");
    for command in [
        "cargo +stable test",
        "cargo  test",
        "cargo t",
        "cargo nextest run",
        "cargo build",
    ] {
        let extra = format!("{good}      - run: {command}\n");
        assert!(check_triggers_and_gate(&extra).is_err(), "extra {command}");
    }
    for gate_line in [
        format!("      - run: true # {GATE}\n"),
        format!("      - run: echo {GATE}\n"),
        format!("      - run: {GATE}\n"),
    ] {
        let swapped = good.replace(
            &format!("      - run: VERIFY_CARGO_FLAGS=--locked {GATE}\n"),
            &gate_line,
        );
        assert_ne!(swapped, good);
        assert!(check_triggers_and_gate(&swapped).is_err(), "{gate_line}");
    }
    for guard in ["        continue-on-error: true\n", "        if: false\n"] {
        let with = format!("{good}{guard}");
        assert!(check_triggers_and_gate(&with).is_err(), "{guard}");
    }
    let no_gate = good.replace(GATE, "true");
    assert!(check_triggers_and_gate(&no_gate).is_err(), "no gate step");
    let gate_in_comment = good.replace(
        &format!("      - run: VERIFY_CARGO_FLAGS=--locked {GATE}\n"),
        &format!("      # {GATE}\n"),
    );
    assert!(
        check_triggers_and_gate(&gate_in_comment).is_err(),
        "gate only in a comment"
    );

    // AC3.
    let job_permissions = good.replace(
        "    runs-on: ubuntu-24.04\n",
        "    runs-on: ubuntu-24.04\n    permissions:\n      contents: read\n",
    );
    assert!(
        check_no_secrets_read_only(&job_permissions).is_err(),
        "job-level permissions:"
    );
    let write = good.replace("  contents: read\n", "  contents: write\n");
    assert!(
        check_no_secrets_read_only(&write).is_err(),
        "contents: write"
    );
    let extra_permission = good.replace(
        "  contents: read\n",
        "  contents: read\n  pull-requests: write\n",
    );
    assert!(
        check_no_secrets_read_only(&extra_permission).is_err(),
        "a second permission"
    );
    for job_form in [
        "    \"permissions\": write-all\n",
        "    other: { permissions: write-all }\n",
    ] {
        let with = good.replace(
            "    runs-on: ubuntu-24.04\n",
            &format!("    runs-on: ubuntu-24.04\n{job_form}"),
        );
        assert!(check_no_secrets_read_only(&with).is_err(), "{job_form}");
    }
    let read_all = good.replace(
        "permissions:\n  contents: read\n",
        "permissions: read-all\n",
    );
    assert!(check_no_secrets_read_only(&read_all).is_err(), "read-all");
    let keeps_token = good.replace("          persist-credentials: false\n", "");
    assert_ne!(keeps_token, good);
    assert!(
        check_no_secrets_read_only(&keeps_token).is_err(),
        "no persist-credentials: false"
    );
    let true_token = good.replace("persist-credentials: false", "persist-credentials: true");
    assert!(
        check_no_secrets_read_only(&true_token).is_err(),
        "persist-credentials: true"
    );
    let other_step = good
        .replace("          persist-credentials: false\n", "")
        .replace(
            &format!("      - run: VERIFY_CARGO_FLAGS=--locked {GATE}\n"),
            &format!(
                "      - run: VERIFY_CARGO_FLAGS=--locked {GATE}\n        with:\n          persist-credentials: false\n"
            ),
        );
    assert!(
        check_no_secrets_read_only(&other_step).is_err(),
        "persist-credentials: false on another step"
    );
    let no_permissions = good.replace("permissions:\n  contents: read\n", "");
    assert!(
        check_no_secrets_read_only(&no_permissions).is_err(),
        "no permissions: block"
    );
    for (expression, what) in [
        ("${{ secrets.TOKEN }}", "secrets."),
        ("${{ secrets['TOKEN'] }}", "secrets['X']"),
        ("${{ SECRETS.TOKEN }}", "SECRETS.X"),
    ] {
        let with = format!("{good}        env:\n          TOKEN: {expression}\n");
        assert!(check_no_secrets_read_only(&with).is_err(), "{what}");
    }
    for name in [
        "OPENAI_API_KEY",
        "DAG_AGENT_API_KEY",
        "DAG_AGENT_BASE_URL",
        "OTHER_API_KEY",
        "OTHER_BASE_URL",
        "other_api_key",
    ] {
        let with = format!("{good}        env:\n          {name}: x\n");
        assert!(check_no_secrets_read_only(&with).is_err(), "{name}");
    }
}
