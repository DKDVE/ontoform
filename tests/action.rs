//! Spec 06: the composite Action, its scripts and the workflows that use it. Needs no feature.
//!
//! The YAML files are read as text with line checks, as `tests/ci.rs` does (plan, Answer 5);
//! each check has a test that it rejects a broken variant. The scripts are run with stub
//! `ontoform` and `gh` executables (P11), so no test needs the network or GitHub. Running the
//! scripts needs `bash`, `jq`, `od`, `awk`, `chmod`, `tar`, `gzip` and `sha256sum` on the host, as
//! on GitHub-hosted runners; `unzip` off Windows (the stub `7z`), and the runner's own `7z` on
//! Windows, where the tests run under Git Bash (spec 19). `shasum` is used where present.

mod workflow_text;

use std::path::{Path, PathBuf};
use std::process::Command;

use workflow_text::{
    check_no_expressions_in_run, first_pin_by_tag, indent, is_pinned, top_level_block, uses_lines,
};

/// The Action.
const ACTION: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/action.yml");
/// This repository's workflow that runs the Action (P12).
const OWN_WORKFLOW: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/.github/workflows/ontology-diff.yml"
);
/// The documented example workflow (P18).
const EXAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/examples/github-action/ontology-diff.yml"
);
/// The README (P18).
const README: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/README.md");

/// The six inputs, in order, with the `default:` each must have (`None`: `required: true` and
/// no default) (AC6, 06.16 to 06.18, P10).
const INPUTS: [(&str, Option<&str>); 6] = [
    ("version", Some("\"\"")),
    ("ontology", Some("ontology.toml")),
    ("ddl", None),
    (
        "base-ref",
        Some("${{ github.event.pull_request.base.sha }}"),
    ),
    ("deny-warnings", Some("\"false\"")),
    ("comment", Some("\"true\"")),
];

/// The only `run:` lines `action.yml` may have (P11, P17; spec 07, P10).
const ALLOWED_RUNS: [&str; 4] = [
    "run: bash \"$GITHUB_ACTION_PATH/action/resolve.sh\"",
    "run: bash \"$GITHUB_ACTION_PATH/action/download.sh\"",
    "run: cargo install --locked ontoform --version \"$VERSION\" --no-default-features",
    "run: bash \"$GITHUB_ACTION_PATH/action/run.sh\"",
];

/// The exact `permissions:` block of every workflow that runs the Action (AC6, 12.8).
const PERMISSIONS: [&str; 3] = ["permissions:", "  contents: read", "  pull-requests: write"];

/// The sentence the README must hold (P18).
const SHA_SENTENCE: &str = "Pinning the Action by commit SHA requires the `version` input.";

/// The file at `path`; panics with the path if it cannot be read.
fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {path}: {e}"))
}

/// The inputs of `action.yml`: each name with the lines of its block, trimmed.
fn inputs(text: &str) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for line in top_level_block(text, "inputs").iter().skip(1) {
        if indent(line) == 2 {
            let name = line.trim().trim_end_matches(':').to_string();
            out.push((name, Vec::new()));
        } else if let Some((_, lines)) = out.last_mut() {
            lines.push(line.trim().to_string());
        }
    }
    out
}

/// The steps under `runs:`, each as its lines.
fn steps(text: &str) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = Vec::new();
    let mut inside = false;
    for line in top_level_block(text, "runs") {
        if line.trim() == "steps:" {
            inside = true;
            continue;
        }
        if !inside {
            continue;
        }
        if line.trim_start().starts_with("- ") && indent(&line) == 4 {
            out.push(Vec::new());
        }
        if let Some(step) = out.last_mut() {
            step.push(line);
        }
    }
    out
}

/// AC6: composite, the six inputs with their defaults, a shell on every `run:`, and only the
/// allowed one-line `run:`s.
fn check_action_shape(text: &str) -> Result<(), String> {
    let runs = top_level_block(text, "runs");
    if runs.get(1).map(|l| l.trim()) != Some("using: composite") {
        return Err(format!("runs: is not `using: composite`: {runs:?}"));
    }
    let found = inputs(text);
    let names: Vec<&str> = found.iter().map(|(n, _)| n.as_str()).collect();
    let expected: Vec<&str> = INPUTS.iter().map(|(n, _)| *n).collect();
    if names != expected {
        return Err(format!("inputs are {names:?}, expected {expected:?}"));
    }
    for ((name, lines), (_, default)) in found.iter().zip(INPUTS) {
        let defaults: Vec<&String> = lines.iter().filter(|l| l.starts_with("default:")).collect();
        let required = lines.iter().any(|l| l == "required: true");
        match default {
            Some(value) => {
                let want = format!("default: {value}");
                if defaults.len() != 1 || *defaults[0] != want || required {
                    return Err(format!("input {name}: expected `{want}` and not required"));
                }
            }
            None => {
                if !defaults.is_empty() || !required {
                    return Err(format!("input {name}: expected required with no default"));
                }
            }
        }
    }
    let steps = steps(text);
    if steps.is_empty() {
        return Err("action.yml has no steps".to_string());
    }
    for step in &steps {
        let run: Vec<&String> = step
            .iter()
            .filter(|l| l.replace('"', "").contains("run:"))
            .collect();
        if run.is_empty() {
            continue;
        }
        if !step.iter().any(|l| l.trim() == "shell: bash") {
            return Err(format!("a run: step has no `shell: bash`: {step:?}"));
        }
        for line in run {
            let trimmed = line.trim().trim_start_matches("- ");
            if !ALLOWED_RUNS.contains(&trimmed) {
                return Err(format!("run: line not allowed: `{line}`"));
            }
        }
    }
    let total_runs = text
        .lines()
        .filter(|l| l.replace('"', "").contains("run:"))
        .filter(|l| !l.trim_start().starts_with('#'))
        .count();
    let step_runs: usize = steps
        .iter()
        .map(|s| {
            s.iter()
                .filter(|l| l.replace('"', "").contains("run:"))
                .count()
        })
        .sum();
    if total_runs != step_runs {
        return Err("a run: outside runs.steps".to_string());
    }
    Ok(())
}

/// AC6 and Answer 11: every `uses:` outside this repository is pinned to a full SHA.
fn check_pinned(text: &str) -> Result<(), String> {
    let unpinned: Vec<&str> = uses_lines(text)
        .into_iter()
        .filter(|line| {
            let value = line.replace('"', "");
            let value = value.split("uses:").nth(1).unwrap_or("").trim();
            value != "./" && !is_pinned(line)
        })
        .collect();
    if unpinned.is_empty() {
        Ok(())
    } else {
        Err(format!("not pinned to a SHA with a version: {unpinned:?}"))
    }
}

/// AC6, 12.8: the `permissions:` block is exactly `contents: read` and `pull-requests: write`,
/// and nothing else declares permissions.
fn check_permissions(text: &str) -> Result<(), String> {
    let block = top_level_block(text, "permissions");
    if block != PERMISSIONS {
        return Err(format!("the permissions: block is {block:?}"));
    }
    let declared = text.lines().filter(|l| l.contains("permissions")).count();
    if declared != 1 {
        return Err(format!("permissions declared {declared} times"));
    }
    Ok(())
}

/// The `ONTOFORM_*` and `GH_TOKEN` variables a script reads.
fn script_variables(script: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for word in script.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
        if (word.starts_with("ONTOFORM_") || word == "GH_TOKEN") && !found.iter().any(|f| f == word)
        {
            found.push(word.to_string());
        }
    }
    found
}

/// P17: each step of `action.yml` that calls a script has an `env:` block naming every variable
/// the script reads; the scripts read no `INPUT_*` variable and not the event file.
fn check_env_covers_scripts(action: &str, scripts: &[(&str, String)]) -> Result<(), String> {
    for (name, script) in scripts {
        if script.contains("INPUT_") || script.contains("GITHUB_EVENT_PATH") {
            return Err(format!("{name} reads INPUT_* or GITHUB_EVENT_PATH"));
        }
        let call = format!("action/{name}\"");
        let steps = steps(action);
        let Some(step) = steps.iter().find(|s| s.iter().any(|l| l.contains(&call))) else {
            return Err(format!("no step calls {name}"));
        };
        let env: Vec<String> = step
            .iter()
            .skip_while(|l| l.trim() != "env:")
            .skip(1)
            .take_while(|l| indent(l) > 6)
            .filter_map(|l| l.trim().split_once(':').map(|(k, _)| k.to_string()))
            .collect();
        for variable in script_variables(script) {
            if !env.contains(&variable) {
                return Err(format!(
                    "{name} reads {variable}, which its step's env: does not set"
                ));
            }
        }
    }
    Ok(())
}

/// The scripts, by file name.
fn scripts() -> Vec<(&'static str, String)> {
    ["resolve.sh", "download.sh", "run.sh"]
        .into_iter()
        .map(|name| {
            let path = format!("{}/action/{name}", env!("CARGO_MANIFEST_DIR"));
            (name, read(&path))
        })
        .collect()
}

/// AC6, read from the files.
#[test]
fn action_yml_shape_pins_and_permissions() {
    let action = read(ACTION);
    if let Err(e) = check_action_shape(&action) {
        panic!("{ACTION}: {e}");
    }
    if let Err(e) = check_pinned(&action) {
        panic!("{ACTION}: {e}");
    }
    assert!(
        !uses_lines(&action).is_empty(),
        "the Action uses actions/cache"
    );
    if let Err(e) = check_download_conditions(&action) {
        panic!("{ACTION}: {e}");
    }
    let example = read(EXAMPLE);
    if let Err(e) = check_permissions(&example) {
        panic!("{EXAMPLE}: {e}");
    }
    if let Err(e) = check_pinned(&example) {
        panic!("{EXAMPLE}: {e}");
    }
}

/// Spec 07, P10: the download step runs only when no ontoform of the version is on `PATH`, comes
/// after `resolve` and before the cache step, and every cache and install step is skipped once
/// it has downloaded.
fn check_download_conditions(text: &str) -> Result<(), String> {
    let steps = steps(text);
    let position = |needle: &str| {
        steps
            .iter()
            .position(|s| s.iter().any(|l| l.contains(needle)))
    };
    let download = position("action/download.sh\"").ok_or("no step calls download.sh")?;
    let resolve = position("action/resolve.sh\"").ok_or("no step calls resolve.sh")?;
    let cache = position("id: cache").ok_or("no cache step")?;
    if !(resolve < download && download < cache) {
        return Err("the download step is not between resolve and the cache step".to_string());
    }
    let step = &steps[download];
    if !step
        .iter()
        .any(|l| l.trim().trim_start_matches("- ") == "id: download")
    {
        return Err("the download step has no `id: download`".to_string());
    }
    if !step
        .iter()
        .any(|l| l.trim() == "if: steps.resolve.outputs.installed != 'true'")
    {
        return Err(
            "the download step lacks `if: steps.resolve.outputs.installed != 'true'`".into(),
        );
    }
    for (i, step) in steps.iter().enumerate() {
        let caches_or_installs = step
            .iter()
            .any(|l| l.contains("actions/cache/") || l.contains("cargo install"));
        let skipped = step.iter().any(|l| {
            l.trim_start().trim_start_matches("- ").starts_with("if:")
                && l.contains("steps.download.outputs.downloaded != 'true'")
        });
        if caches_or_installs && !skipped {
            return Err(format!("step {} runs even after a download", i + 1));
        }
    }
    Ok(())
}

/// Each check above rejects a file that breaks its rule (item 12's P3).
#[test]
fn checks_reject_bad_variants() {
    let action = read(ACTION);
    assert_eq!(check_action_shape(&action), Ok(()));
    let bad_shapes = [
        ("node", action.replace("using: composite", "using: node20")),
        (
            "extra input",
            action.replace("inputs:\n", "inputs:\n  token:\n    default: x\n"),
        ),
        (
            "ddl with a default",
            action.replace(
                "    required: true\n",
                "    required: true\n    default: schema.sql\n",
            ),
        ),
        (
            "base-ref default",
            action.replace(
                "default: ${{ github.event.pull_request.base.sha }}",
                "default: ${{ github.base_ref }}",
            ),
        ),
        (
            "comment default",
            action.replace("default: \"true\"", "default: \"false\""),
        ),
        ("no shell", action.replacen("      shell: bash\n", "", 1)),
        (
            "block run",
            action.replace(
                "run: bash \"$GITHUB_ACTION_PATH/action/run.sh\"",
                "run: |\n        bash \"$GITHUB_ACTION_PATH/action/run.sh\"",
            ),
        ),
        (
            "other install",
            action.replace("--no-default-features", "--features eval"),
        ),
    ];
    for (what, bad) in bad_shapes {
        assert_ne!(bad, action, "{what}: the variant changes nothing");
        assert!(check_action_shape(&bad).is_err(), "{what}");
    }

    assert_eq!(check_pinned(&action), Ok(()));
    let by_tag = first_pin_by_tag(&action).expect("action.yml pins an action by SHA");
    assert_ne!(by_tag, action, "by tag: the variant changes nothing");
    assert!(check_pinned(&by_tag).is_err(), "by tag");
    assert_eq!(check_pinned("      - uses: ./\n"), Ok(()));
    assert!(
        check_pinned("      - { uses: a/b@v1 }\n").is_err(),
        "flow form"
    );

    assert_eq!(check_download_conditions(&action), Ok(()));
    for (what, bad) in [
        (
            "unconditional download",
            action.replacen(
                "    - id: download\n      if: steps.resolve.outputs.installed != 'true'\n",
                "    - id: download\n",
                1,
            ),
        ),
        (
            "install after a download",
            action.replacen(" && steps.download.outputs.downloaded != 'true'", "", 1),
        ),
    ] {
        assert_ne!(bad, action, "{what}: the variant changes nothing");
        assert!(check_download_conditions(&bad).is_err(), "{what}");
    }

    let example = read(EXAMPLE);
    assert_eq!(check_permissions(&example), Ok(()));
    for (what, bad) in [
        (
            "write-all",
            example.replace(
                "permissions:\n  contents: read\n  pull-requests: write\n",
                "permissions: write-all\n",
            ),
        ),
        (
            "issues",
            example.replace(
                "  pull-requests: write\n",
                "  pull-requests: write\n  issues: write\n",
            ),
        ),
        (
            "job permissions",
            example.replace(
                "    runs-on: ubuntu-24.04\n",
                "    runs-on: ubuntu-24.04\n    permissions: write-all\n",
            ),
        ),
    ] {
        assert_ne!(bad, example, "{what}");
        assert!(check_permissions(&bad).is_err(), "{what}");
    }

    assert_eq!(check_no_expressions_in_run(&action), Ok(()));
    for bad in [
        "      - run: echo ${{ inputs.ontology }}\n",
        "      - run: |\n          echo ok\n          echo ${{ inputs.ontology }}\n",
        "      - run: |-\n          echo ${{ github.head_ref }}\n",
        "      - run: >\n          echo ${{ github.head_ref }}\n",
        "      - run: >-\n          echo ${{ github.head_ref }}\n",
        "      - \"run\": echo ${{ github.head_ref }}\n",
        "      - { run: echo ${{ github.head_ref }} }\n",
        "      - shell: bash\n        run: |\n          echo ${{ github.head_ref }}\n",
    ] {
        let text = format!("steps:\n{bad}");
        assert!(check_no_expressions_in_run(&text).is_err(), "{bad}");
    }
    let fine = "steps:\n      - run: echo hi\n        env:\n          X: ${{ inputs.x }}\n";
    assert_eq!(check_no_expressions_in_run(fine), Ok(()));

    let scripts = scripts();
    assert_eq!(check_env_covers_scripts(&action, &scripts), Ok(()));
    let missing = action.replace("        ONTOFORM_DDL: ${{ inputs.ddl }}\n", "");
    assert!(
        check_env_covers_scripts(&missing, &scripts).is_err(),
        "env without ONTOFORM_DDL"
    );
    let reads_input = vec![("run.sh", format!("{}\necho \"$INPUT_DDL\"\n", scripts[2].1))];
    assert!(
        check_env_covers_scripts(&action, &reads_input).is_err(),
        "INPUT_"
    );
    let reads_event = vec![("run.sh", "jq . \"$GITHUB_EVENT_PATH\"\n".to_string())];
    assert!(
        check_env_covers_scripts(&action, &reads_event).is_err(),
        "event file"
    );

    let readme = read(README);
    assert_eq!(check_readme(&readme, &example), Ok(()));
    let swapped = readme.replace(
        "ontoform check ontology.toml --ddl schema.sql\nontoform diff base.toml ontology.toml\n",
        "ontoform diff base.toml ontology.toml\nontoform check ontology.toml --ddl schema.sql\n",
    );
    assert_ne!(swapped, readme);
    assert!(
        check_readme(&swapped, &example).is_err(),
        "diff before check"
    );
    let no_sentence = readme.replace(SHA_SENTENCE, "");
    assert!(
        check_readme(&no_sentence, &example).is_err(),
        "no SHA sentence"
    );
    let no_ddl = example.replace("          ddl: schema.sql\n", "");
    assert!(check_readme(&readme, &no_ddl).is_err(), "no ddl:");
}

/// P16: no workflow of this repository and no example uses `pull_request_target`.
#[test]
fn no_pull_request_target() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut seen = 0;
    for dir in [".github/workflows", "examples/github-action"] {
        for entry in std::fs::read_dir(root.join(dir)).unwrap_or_else(|e| panic!("{dir}: {e}")) {
            let path = entry.unwrap_or_else(|e| panic!("{e}")).path();
            let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
            assert!(
                !text.contains("pull_request_target"),
                "{} names pull_request_target",
                path.display()
            );
            seen += 1;
        }
    }
    assert!(
        seen >= 3,
        "expected ci.yml, ontology-diff.yml and the example"
    );
}

/// P17, on the three files.
#[test]
fn no_expressions_in_run() {
    for path in [ACTION, OWN_WORKFLOW, EXAMPLE] {
        if let Err(e) = check_no_expressions_in_run(&read(path)) {
            panic!("{path}: {e}");
        }
    }
    if let Err(e) = check_env_covers_scripts(&read(ACTION), &scripts()) {
        panic!("{ACTION}: {e}");
    }
}

/// P18: the example gives `ddl:`; the README's first `bash` block under its heading runs
/// `ontoform check` before `ontoform diff`, and the README holds the SHA-pin sentence.
fn check_readme(readme: &str, example: &str) -> Result<(), String> {
    let ddl = example
        .lines()
        .find_map(|l| l.trim().strip_prefix("ddl:"))
        .map(str::trim)
        .unwrap_or("");
    if ddl.is_empty() {
        return Err("the example has no non-empty ddl:".to_string());
    }
    let Some((_, section)) = readme.split_once("\n## Pull request diffs\n") else {
        return Err("the README has no `## Pull request diffs` heading".to_string());
    };
    let section = section.split("\n## ").next().unwrap_or(section);
    let Some((_, block)) = section.split_once("```bash\n") else {
        return Err("no bash block under the heading".to_string());
    };
    let block = block.split("```").next().unwrap_or(block);
    let check = block.lines().position(|l| l.starts_with("ontoform check "));
    let diff = block.lines().position(|l| l.starts_with("ontoform diff "));
    match (check, diff) {
        (Some(c), Some(d)) if c < d => {}
        _ => return Err(format!("check must come before diff in:\n{block}")),
    }
    if !readme.contains(SHA_SENTENCE) {
        return Err("the README lacks the SHA-pin sentence".to_string());
    }
    Ok(())
}

/// P18.
#[test]
fn readme_and_example() {
    if let Err(e) = check_readme(&read(README), &read(EXAMPLE)) {
        panic!("{e}");
    }
}

/// Answer 11 and P12: this repository's workflow.
#[test]
fn own_workflow_pinned() {
    let text = read(OWN_WORKFLOW);
    if let Err(e) = check_pinned(&text) {
        panic!("{OWN_WORKFLOW}: {e}");
    }
    if let Err(e) = check_permissions(&text) {
        panic!("{OWN_WORKFLOW}: {e}");
    }
    let installs: Vec<&str> = text
        .lines()
        .filter(|l| l.contains("cargo install"))
        .collect();
    assert_eq!(
        installs.iter().map(|l| l.trim()).collect::<Vec<_>>(),
        ["- run: cargo install --locked --path . --no-default-features"],
        "{OWN_WORKFLOW}"
    );
    assert!(
        text.lines().any(|l| l.trim() == "- uses: ./"),
        "{OWN_WORKFLOW} must use this repository's Action"
    );
}

/// The stub `ontoform`: logs every call, prints canned output, exits as told.
const STUB_ONTOFORM: &str = r#"#!/usr/bin/env bash
# A CR in an argument means a value read from a tool kept its line ending (spec 19, B3).
for a in "$@"; do
  case $a in
    *$'\r'*)
      printf 'CR in argument\n' >>"$STUB_LOG"
      echo 'stub got a CR in an argument' >&2
      exit 97
      ;;
  esac
done
# ontoform never gets the job's token (decided by the person, 2026-12-27).
if [ -n "${GH_TOKEN+set}" ]; then
  printf 'GH_TOKEN reached ontoform\n' >&2
  printf 'ontoform saw GH_TOKEN\n' >>"$STUB_LOG"
  exit 99
fi
printf 'ontoform %s\n' "$*" >>"$STUB_LOG"
case $1 in
  --version) printf 'ontoform %s\n' "${STUB_VERSION:-9.9.9}" ;;
  check)
    # No final newline, as a tool's last line may have none.
    printf 'check output\n::warning::from the author'
    exit "${STUB_CHECK:-0}"
    ;;
  diff)
    cp -- "$2" "$STUB_DIR/base-seen.toml"
    code=${STUB_DIFF:-1}
    if [ "$code" != 0 ] && [ "$code" != 1 ]; then
      printf 'error: rule `x`: ::error::from the author\n' >&2
      exit "$code"
    fi
    case "$*" in
      *json*) [ "$code" = 1 ] && printf '{"change":"rule-added","name":"r"}\n' ;;
      *markdown*)
        if [ "$code" = 1 ]; then
          printf '**1 change to the ontology**\n\n- rule `r` added\n'
          if [ -n "${STUB_BIG:-}" ]; then
            for i in $(seq 1 2000); do printf -- '- rule `padding-%040d` added\n' "$i"; done
          fi
        fi
        ;;
      *) [ "$code" = 1 ] && printf 'rule `r` added\n::error::from the author\n' ;;
    esac
    exit "$code"
    ;;
esac
"#;

/// The stub `gh`: fails on a CR in any argument, as the other stubs do; logs every call; serves the base file, the comment listing and the posts.
const STUB_GH: &str = r#"#!/usr/bin/env bash
for a in "$@"; do
  case $a in
    *$'\r'*)
      printf 'CR in argument\n' >>"$STUB_LOG"
      echo 'stub got a CR in an argument' >&2
      exit 97
      ;;
  esac
done
printf 'gh %s [token:%s]\n' "$*" "${GH_TOKEN:-none}" >>"$STUB_LOG"
case "$*" in
  *--paginate*) printf '%b' "${STUB_COMMENTS:-}" ;;
  *"-X PATCH"* | *"-X POST"*)
    for a in "$@"; do
      case $a in body=@*) cp -- "${a#body=@}" "$STUB_DIR/posted.md" ;; esac
    done
    if [ -n "${STUB_POST_FAIL:-}" ]; then
      echo 'gh: Resource not accessible by integration (HTTP 403)' >&2
      exit 1
    fi
    ;;
  *repos/owner/repo/commits/*)
    if [ -n "${STUB_REF_MISSING:-}" ]; then
      echo 'gh: No commit found for SHA: typo (HTTP 422)' >&2
      exit 1
    fi
    printf '0123abc\n'
    ;;
  *contents*)
    if [ -n "${STUB_BASE_404:-}" ]; then
      echo 'gh: Not Found (HTTP 404)' >&2
      exit 1
    fi
    printf 'name = "base"\n'
    ;;
  *) exit 3 ;;
esac
"#;

/// The stub `curl`: serves the files of `$STUB_RELEASE` by the URL's last segment, answers 404
/// for any other, and fails as `$STUB_CURL` says. Like curl with `--fail`, it exits 22 on an HTTP
/// error and still prints the status for `-w '%{http_code}'`.
const STUB_CURL: &str = r#"#!/usr/bin/env bash
for a in "$@"; do
  case $a in
    *$'\r'*)
      printf 'CR in argument\n' >>"$STUB_LOG"
      echo 'stub got a CR in an argument' >&2
      exit 97
      ;;
  esac
done
out='' url=''
while [ $# -gt 0 ]; do
  case $1 in
    -o) out=$2; shift ;;
    -w) shift ;;
    https://*) url=$1 ;;
  esac
  shift
done
printf 'curl %s\n' "$url" >>"$STUB_LOG"
file=${url##*/}
case ${STUB_CURL:-} in
  network) exit 6 ;;
  500) printf '500'; exit 22 ;;
  sums-404) if [ "$file" = SHA256SUMS ]; then printf '404'; exit 22; fi ;;
esac
if [ -n "${STUB_RELEASE:-}" ] && [ -f "$STUB_RELEASE/$file" ]; then
  cp -- "$STUB_RELEASE/$file" "$out"
  printf '200'
  exit 0
fi
printf '404'
exit 22
"#;

/// The stub `7z`, installed off Windows only: it checks the script's `7z x -y -o<dir> <archive>`
/// call and extracts the test's real `.zip` with `unzip`. On Windows the runner's `7z` runs.
const STUB_7Z: &str = r#"#!/usr/bin/env bash
printf '7z %s\n' "$*" >>"$STUB_LOG"
[ "$1" = x ] || exit 2
dir='' file=''
for a in "$@"; do
  case $a in
    -o*) dir=${a#-o} ;;
    x | -y) ;;
    *) file=$a ;;
  esac
done
unzip -q -o "$file" -d "$dir"
"#;

/// Spec 19, answer 3: read by non-interactive `bash` before the script when
/// `STUB_HIDE_SHA256SUM` is set, so `command -v sha256sum` fails and `download.sh` takes its
/// `shasum -a 256` branch.
const HIDE_SHA256SUM: &str = r#"command() {
  if [ "$1" = -v ] && [ "$2" = sha256sum ]; then
    return 1
  fi
  builtin command "$@"
}
"#;

/// The first `name` (or `name.exe`) on the host's `PATH`, outside any stub directory.
fn host_tool(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).find_map(|dir| {
        [name.to_string(), format!("{name}.exe")]
            .into_iter()
            .map(|n| dir.join(n))
            .find(|p| p.is_file())
    })
}

/// `name` run with the host's `PATH` set explicitly, rebuilt without any stub directory. On
/// Windows, Rust searches a `PATH` set for the child before the system directories, so the
/// tool found is Git Bash's, as in `run_script`, not `System32`'s `tar` or `bash` (spec 19).
fn host_command(name: &str) -> Command {
    let mut command = Command::new(name);
    if let Some(path) = std::env::var_os("PATH") {
        let joined = std::env::join_paths(std::env::split_paths(&path))
            .unwrap_or_else(|e| panic!("PATH: {e}"));
        command.env("PATH", joined);
    }
    command
}

/// `path` in Git Bash's form (`C:\a\b` as `/c/a/b`) on Windows; unchanged elsewhere. A Unix
/// runner gives a Unix `RUNNER_TEMP`, and GNU `tar` reads `C:\…` as `host:file`.
fn unix_form(path: &Path) -> String {
    let text = path.display().to_string();
    if !cfg!(windows) {
        return text;
    }
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(drive), Some(':')) => format!(
            "/{}{}",
            drive.to_ascii_lowercase(),
            chars.as_str().replace('\\', "/")
        ),
        _ => text.replace('\\', "/"),
    }
}

/// A path as the script wrote it, read back as a host path: Git Bash's `/c/a/b` is `C:/a/b` on
/// Windows; unchanged elsewhere.
fn native_path(text: &str) -> PathBuf {
    if cfg!(windows) {
        let mut chars = text.chars();
        if let (Some('/'), Some(drive), Some('/')) = (chars.next(), chars.next(), chars.next()) {
            return PathBuf::from(format!(
                "{}:/{}",
                drive.to_ascii_uppercase(),
                chars.as_str()
            ));
        }
    }
    PathBuf::from(text)
}

/// A logging wrapper for the host's `tool` (spec 19, B2): logs `<logged> <args>` to `$STUB_LOG`,
/// then runs the host tool at `host` with the same arguments and standard input.
fn hash_wrapper(logged: &str, host: &Path) -> String {
    format!(
        "#!/usr/bin/env bash\nprintf '{logged} %s\\n' \"$*\" >>\"$STUB_LOG\"\nexec '{}' \"$@\"\n",
        unix_form(host)
    )
}

/// What one run of a script gave.
struct Outcome {
    code: i32,
    stdout: String,
    /// Every stub call, one per line.
    log: String,
    /// `$GITHUB_OUTPUT`.
    output: String,
    /// `$GITHUB_STEP_SUMMARY`.
    summary: String,
    /// The body the stub `gh` was asked to post, if any.
    posted: Option<String>,
    /// The base file `diff` was given.
    base_seen: Option<String>,
    /// `$GITHUB_PATH`.
    path: String,
    /// `$RUNNER_TEMP`, as the script saw it.
    runner: String,
    /// The `ontoform` (or `ontoform.exe`) in the last directory added to `$GITHUB_PATH`.
    path_binary: Option<String>,
}

impl Outcome {
    /// The `gh` calls that post or edit a comment, or list comments.
    fn comment_calls(&self) -> Vec<&str> {
        self.log
            .lines()
            .filter(|l| l.starts_with("gh ") && (l.contains("comments")))
            .collect()
    }
}

/// Runs `action/<script>` with the stubs first on `PATH` and `env` set.
fn run_script(script: &str, env: &[(&str, &str)]) -> Outcome {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let root: PathBuf = dir.path().to_path_buf();
    let bin = root.join("bin");
    let runner = root.join("runner");
    for d in [&bin, &runner] {
        std::fs::create_dir_all(d).unwrap_or_else(|e| panic!("{e}"));
    }
    let mut stubs: Vec<(&str, String)> = vec![
        ("ontoform", STUB_ONTOFORM.to_string()),
        ("gh", STUB_GH.to_string()),
        ("curl", STUB_CURL.to_string()),
    ];
    // On Windows, download.sh extracts with the runner's own 7z (spec 19, 19.2, AC3).
    if !cfg!(windows) {
        stubs.push(("7z", STUB_7Z.to_string()));
    }
    // Installed only where the host has the tool, so `command -v` answers as without stubs.
    for (name, logged) in [("sha256sum", "sha256sum"), ("shasum", "shasum")] {
        if let Some(host) = host_tool(name) {
            stubs.push((name, hash_wrapper(logged, &host)));
        }
    }
    for (name, text) in &stubs {
        let path = bin.join(name);
        std::fs::write(&path, text).unwrap_or_else(|e| panic!("{e}"));
        let status = host_command("chmod")
            .arg("+x")
            .arg(&path)
            .status()
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(status.success());
    }
    let file = |name: &str| root.join(name);
    let system_path = std::env::var_os("PATH").unwrap_or_default();
    let child_path = std::env::join_paths(
        std::iter::once(bin.clone()).chain(std::env::split_paths(&system_path)),
    )
    .unwrap_or_else(|e| panic!("PATH: {e}"));
    // A RUNNER_TEMP given by the caller replaces the default one (spec 19, AC2).
    let runner = env
        .iter()
        .find(|(k, _)| *k == "RUNNER_TEMP")
        .map_or(runner, |(_, v)| PathBuf::from(v));
    let hide = env.iter().any(|(k, _)| *k == "STUB_HIDE_SHA256SUM");
    let hook = file("hide-sha256sum.sh");
    if hide {
        std::fs::write(&hook, HIDE_SHA256SUM).unwrap_or_else(|e| panic!("{e}"));
    }
    let mut command = Command::new("bash");
    command
        .arg(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("action")
                .join(script),
        )
        .env_clear()
        .env("PATH", &child_path)
        .env("STUB_LOG", file("log"))
        .env("STUB_DIR", &root)
        .env("RUNNER_TEMP", &runner)
        .env("GITHUB_OUTPUT", file("output"))
        .env("GITHUB_STEP_SUMMARY", file("summary"))
        .env("GITHUB_PATH", file("path"))
        .env("GITHUB_REPOSITORY", "owner/repo")
        .envs(env.iter().copied());
    if hide {
        command.env("BASH_ENV", unix_form(&hook));
    }
    // Native Windows programs, such as 7z.exe, may need these (spec 19, answer 3).
    if cfg!(windows) {
        for key in ["SYSTEMROOT", "WINDIR", "TEMP", "TMP"] {
            if let Some(value) = std::env::var_os(key) {
                command.env(key, value);
            }
        }
    }
    let output = command
        .output()
        .unwrap_or_else(|e| panic!("running {script}: {e}"));
    let text = |name: &str| std::fs::read_to_string(file(name)).ok();
    let path = text("path").unwrap_or_default();
    let path_binary = path.lines().last().and_then(|dir| {
        ["ontoform", "ontoform.exe"]
            .iter()
            .find_map(|b| std::fs::read_to_string(native_path(dir).join(b)).ok())
    });
    let log = text("log").unwrap_or_default();
    // No value a script passes on may keep a CR (spec 19, B3).
    assert!(
        !log.contains('\r') && !log.contains("CR in argument"),
        "{script}: a stub got a CR:\n{log}"
    );
    Outcome {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        log,
        output: text("output").unwrap_or_default(),
        summary: text("summary").unwrap_or_default(),
        posted: text("posted.md"),
        base_seen: text("base-seen.toml"),
        path,
        runner: runner.display().to_string(),
        path_binary,
    }
}

/// The environment of `run.sh` on a pull request from this repository, with `extra` on top.
fn pr_env<'a>(extra: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    let mut env = vec![
        ("ONTOFORM_ONTOLOGY", "ontology.toml"),
        ("ONTOFORM_DDL", "schema.sql"),
        ("ONTOFORM_BASE_REF", "0123abc"),
        ("ONTOFORM_DENY_WARNINGS", "false"),
        ("ONTOFORM_COMMENT", "true"),
        ("ONTOFORM_EVENT_NAME", "pull_request"),
        ("ONTOFORM_HEAD_REPO", "owner/repo"),
        ("ONTOFORM_PR_NUMBER", "7"),
        ("GH_TOKEN", "token"),
    ];
    for (key, value) in extra {
        env.retain(|(k, _)| k != key);
        env.push((key, value));
    }
    env
}

/// Every text between `::stop-commands::<token>` and `::<token>::`, with a fresh 32-hex token.
fn wrapped(stdout: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut lines = stdout.lines();
    while let Some(line) = lines.next() {
        if let Some(token) = line.strip_prefix("::stop-commands::") {
            assert_eq!(token.len(), 32, "{line}");
            assert!(token.bytes().all(|b| b.is_ascii_hexdigit()), "{line}");
            let end = format!("::{token}::");
            let mut inside = Vec::new();
            let mut closed = false;
            for next in lines.by_ref() {
                if next == end {
                    closed = true;
                    break;
                }
                // The end marker must stand on its own line, or commands stay stopped.
                assert!(
                    !next.starts_with("::stop-commands::") && !next.contains(&end),
                    "the block opened by `{line}` is not closed on a line of its own:\n{stdout}"
                );
                inside.push(next);
            }
            assert!(
                closed,
                "the block opened by `{line}` is never closed:\n{stdout}"
            );
            out.push(inside.join("\n"));
        }
    }
    out
}

/// AC6 and P10 to P18, running the scripts.
#[test]
fn action_scripts_behave() {
    // resolve.sh: version, base-ref and path rules.
    let resolve = |env: &[(&str, &str)]| {
        let mut all = vec![
            ("ONTOFORM_VERSION", ""),
            ("ONTOFORM_ACTION_REF", "main"),
            ("ONTOFORM_ONTOLOGY", "ontology.toml"),
            ("ONTOFORM_BASE_REF", "0123abc"),
        ];
        for (k, v) in env {
            all.retain(|(key, _)| key != k);
            all.push((k, v));
        }
        run_script("resolve.sh", &all)
    };
    let o = resolve(&[]);
    assert_eq!(o.code, 1);
    assert!(
        o.stdout.contains(
            "the `version` input is required when the Action is not used at a release tag \
             (it was used at `main`)"
        ),
        "{}",
        o.stdout
    );
    let o = resolve(&[("ONTOFORM_ACTION_REF", "v0.1.0")]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert_eq!(o.output, "version=0.1.0\ninstalled=false\n");
    let o = resolve(&[("ONTOFORM_ACTION_REF", "v0.2.0-rc.1")]);
    assert_eq!(o.output, "version=0.2.0-rc.1\ninstalled=false\n");
    for bad in ["1.2", "v0.1.0", "0.1.0; rm -rf /", "latest"] {
        let o = resolve(&[("ONTOFORM_VERSION", bad)]);
        assert_eq!(o.code, 1, "{bad}");
        assert!(
            o.stdout.contains("must be a version"),
            "{bad}: {}",
            o.stdout
        );
    }
    // A matching ontoform on PATH skips the install; another version does not.
    let o = resolve(&[("ONTOFORM_VERSION", "9.9.9")]);
    assert_eq!(o.output, "version=9.9.9\ninstalled=true\n");
    let o = resolve(&[("ONTOFORM_VERSION", "0.1.0")]);
    assert_eq!(o.output, "version=0.1.0\ninstalled=false\n");
    let o = resolve(&[("ONTOFORM_VERSION", "0.1.0"), ("ONTOFORM_BASE_REF", "")]);
    assert_eq!(o.code, 1);
    assert!(
        o.stdout
            .contains("the `base-ref` input is required outside a pull request"),
        "{}",
        o.stdout
    );
    for path in ["a--b.toml", "a\nb.toml", "a\tb.toml", "a\\b.toml"] {
        let o = resolve(&[("ONTOFORM_VERSION", "0.1.0"), ("ONTOFORM_ONTOLOGY", path)]);
        assert_eq!(o.code, 1, "{path:?}");
        assert!(o.stdout.contains("must not contain"), "{}", o.stdout);
    }

    // run.sh on a pull request from this repository, with changes and no comment yet.
    let o = run_script("run.sh", &pr_env(&[]));
    assert_eq!(o.code, 0, "{}", o.stdout);
    let calls: Vec<&str> = o.log.lines().collect();
    let check = calls.iter().position(|l| l.starts_with("ontoform check"));
    let diff = calls.iter().position(|l| l.starts_with("ontoform diff"));
    assert!(
        matches!((check, diff), (Some(c), Some(d)) if c < d),
        "{}",
        o.log
    );
    assert!(o
        .log
        .contains("ontoform check ontology.toml --ddl schema.sql\n"));
    assert!(!o.log.contains("--deny-warnings"));
    assert!(o.log.contains("--format json"));
    assert!(o.log.contains("--format markdown"));
    assert!(o
        .log
        .contains("repos/owner/repo/contents/ontology.toml?ref=0123abc"));
    assert_eq!(o.base_seen.as_deref(), Some("name = \"base\"\n"));
    let posts: Vec<&str> = o.comment_calls();
    assert_eq!(posts.len(), 2, "{posts:?}");
    assert!(posts[0].contains("--paginate repos/owner/repo/issues/7/comments"));
    assert!(posts[1].contains("-X POST repos/owner/repo/issues/7/comments"));
    let body = o.posted.unwrap_or_default();
    assert!(body.starts_with("<!-- ontoform-diff: ontology.toml -->\n`ontoform check` passed.\n"));
    assert!(body.contains("- rule `r` added\n"), "{body}");
    assert!(o.summary.contains("- rule `r` added\n"));
    assert!(!o.summary.contains("<!--"), "the summary has no marker");
    assert!(o.output.contains("diff-json="), "{}", o.output);
    // The author's text is inside stop-commands markers.
    let inside = wrapped(&o.stdout);
    assert!(
        inside
            .iter()
            .any(|t| t.contains("::warning::from the author")),
        "{inside:?}"
    );
    assert!(
        inside
            .iter()
            .any(|t| t.contains("::error::from the author")),
        "{inside:?}"
    );
    let outside: String = o
        .stdout
        .lines()
        .filter(|l| l.contains("from the author"))
        .count()
        .to_string();
    assert_eq!(
        outside, "2",
        "the author's lines appear only once each:\n{}",
        o.stdout
    );

    // deny-warnings.
    let o = run_script("run.sh", &pr_env(&[("ONTOFORM_DENY_WARNINGS", "true")]));
    assert!(o
        .log
        .contains("ontoform check ontology.toml --ddl schema.sql --deny-warnings\n"));

    // No change: success, and the comment says so.
    let o = run_script("run.sh", &pr_env(&[("STUB_DIFF", "0")]));
    assert_eq!(o.code, 0);
    assert!(o
        .posted
        .unwrap_or_default()
        .contains("No changes to the ontology."));

    // diff exit 2: its stderr wrapped, then the fixed error line; the run fails.
    let o = run_script("run.sh", &pr_env(&[("STUB_DIFF", "2")]));
    assert_eq!(o.code, 1);
    let inside = wrapped(&o.stdout);
    assert!(
        inside.iter().any(|t| t.contains("error: rule `x`")),
        "{}",
        o.stdout
    );
    assert!(o
        .stdout
        .lines()
        .any(|l| l == "::error::ontoform diff failed; see the lines above"));

    // Any other exit code of diff, such as a panic's 101, fails too and never reads as no change.
    let o = run_script("run.sh", &pr_env(&[("STUB_DIFF", "101")]));
    assert_eq!(o.code, 1, "{}", o.stdout);
    let body = o.posted.unwrap_or_default();
    assert!(
        body.contains("`ontoform diff` failed** (exit code 101)"),
        "{body}"
    );
    assert!(!body.contains("No changes"), "{body}");

    // check failing: the comment is still posted, then the run fails.
    let o = run_script("run.sh", &pr_env(&[("STUB_CHECK", "1")]));
    assert_eq!(o.code, 1);
    let body = o.posted.unwrap_or_default();
    assert!(body.contains("`ontoform check` failed"), "{body}");
    assert!(body.contains("- rule `r` added"));

    // comment: false, a push with an explicit base, and a fork make no comment call.
    for (what, extra, notice) in [
        ("comment false", vec![("ONTOFORM_COMMENT", "false")], "`comment` is not true"),
        (
            "push",
            vec![("ONTOFORM_EVENT_NAME", "push"), ("ONTOFORM_PR_NUMBER", "")],
            "not a pull request",
        ),
        (
            "fork",
            vec![("ONTOFORM_HEAD_REPO", "someone/repo")],
            "::notice::ontoform: pull request from a fork, the diff is in the job summary instead of a comment",
        ),
    ] {
        let o = run_script("run.sh", &pr_env(&extra));
        assert_eq!(o.code, 0, "{what}: {}", o.stdout);
        assert!(o.comment_calls().is_empty(), "{what}: {}", o.log);
        assert!(o.stdout.contains(notice), "{what}: {}", o.stdout);
        assert!(o.summary.contains("- rule `r` added"), "{what}: summary {}", o.summary);
    }
    // A fork: exit by the result.
    let fork = ("ONTOFORM_HEAD_REPO", "someone/repo");
    assert_eq!(
        run_script("run.sh", &pr_env(&[fork, ("STUB_DIFF", "0")])).code,
        0
    );
    assert_eq!(
        run_script("run.sh", &pr_env(&[fork, ("STUB_DIFF", "2")])).code,
        1
    );
    let o = run_script("run.sh", &pr_env(&[fork, ("STUB_CHECK", "1")]));
    assert_eq!(o.code, 1);
    assert!(o.comment_calls().is_empty());

    // A failed comment call on a pull request from this repository fails the run.
    let o = run_script("run.sh", &pr_env(&[("STUB_POST_FAIL", "1")]));
    assert_eq!(o.code, 1, "{}", o.stdout);

    // An existing marked comment by the bot is edited; one by someone else is not.
    let listing = "1\\tsomeone\\t<!-- ontoform-diff: ontology.toml -->\\n\
                   2\\tgithub-actions[bot]\\tunrelated\\n\
                   3\\tgithub-actions[bot]\\t<!-- ontoform-diff: ontology.toml -->\\n\
                   4\\tgithub-actions[bot]\\t<!-- ontoform-diff: ontology.toml -->\\n";
    let o = run_script("run.sh", &pr_env(&[("STUB_COMMENTS", listing)]));
    assert_eq!(o.code, 0, "{}", o.stdout);
    let calls = o.comment_calls();
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert!(
        calls[1].contains("-X PATCH repos/owner/repo/issues/comments/3"),
        "{calls:?}"
    );
    let other = "1\\tsomeone\\t<!-- ontoform-diff: ontology.toml -->\\n\
                 2\\tgithub-actions[bot]\\t<!-- ontoform-diff: other.toml -->\\n";
    let o = run_script("run.sh", &pr_env(&[("STUB_COMMENTS", other)]));
    let calls = o.comment_calls();
    assert!(calls[1].contains("-X POST"), "{calls:?}");

    // A 404 for the base file at a ref that is a commit: diff against an empty file.
    let o = run_script("run.sh", &pr_env(&[("STUB_BASE_404", "1")]));
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert!(
        o.log.contains("gh api repos/owner/repo/commits/0123abc"),
        "{}",
        o.log
    );
    assert_eq!(o.base_seen.as_deref(), Some(""));
    assert!(o.stdout.contains("does not exist at the base ref"));

    // A path with a space is fetched with the encoded URL; the ref is encoded too.
    let o = run_script(
        "run.sh",
        &pr_env(&[
            ("ONTOFORM_ONTOLOGY", "./my dir/onto logy.toml"),
            ("ONTOFORM_BASE_REF", "release/1.0#x"),
        ]),
    );
    assert!(
        o.log
            .contains("repos/owner/repo/contents/my%20dir/onto%20logy.toml?ref=release%2F1.0%23x"),
        "{}",
        o.log
    );

    download_cases();

    // A body over 60,000 bytes is cut at a line boundary, with a line saying so.
    let o = run_script("run.sh", &pr_env(&[("STUB_BIG", "1")]));
    let body = o.posted.unwrap_or_default();
    assert!(body.len() <= 60_200, "{}", body.len());
    assert!(body.contains("the full diff is in the run log"));
    assert!(body.ends_with("_\n"));
}

/// An explicit `base-ref` that is not a commit fails with exit 2 and names the ref; a file not
/// present at a ref that is a commit stays the new-file case (decided by the person,
/// 2026-12-27).
#[test]
fn base_ref_must_be_a_commit() {
    let o = run_script(
        "run.sh",
        &pr_env(&[
            ("ONTOFORM_EVENT_NAME", "push"),
            ("ONTOFORM_PR_NUMBER", ""),
            ("ONTOFORM_BASE_REF", "mian"),
            ("STUB_BASE_404", "1"),
            ("STUB_REF_MISSING", "1"),
        ]),
    );
    assert_eq!(o.code, 2, "{}", o.stdout);
    assert!(
        o.stdout.lines().any(|l| l
            == "::error::ontoform: base-ref `mian` does not resolve to a commit of owner/repo"),
        "{}",
        o.stdout
    );
    assert!(
        o.log.contains("gh api repos/owner/repo/commits/mian"),
        "{}",
        o.log
    );
    assert_eq!(o.base_seen, None, "diff must not run");
    assert!(o.comment_calls().is_empty(), "{}", o.log);

    // The same 404 at a ref that resolves: every entry shows as added, and the run succeeds.
    let o = run_script(
        "run.sh",
        &pr_env(&[
            ("ONTOFORM_EVENT_NAME", "push"),
            ("ONTOFORM_PR_NUMBER", ""),
            ("ONTOFORM_BASE_REF", "release/1.0"),
            ("STUB_BASE_404", "1"),
        ]),
    );
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert!(
        o.log
            .contains("gh api repos/owner/repo/commits/release/1.0"),
        "{}",
        o.log
    );
    assert_eq!(o.base_seen.as_deref(), Some(""));
    assert!(o.stdout.contains("does not exist at the base ref"));
    assert!(!o.stdout.contains("does not resolve"));
}

/// `ontoform` runs without `GH_TOKEN`; only `gh` gets it (decided by the person, 2026-12-27).
#[test]
fn ontoform_runs_without_gh_token() {
    let o = run_script("run.sh", &pr_env(&[]));
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert!(!o.log.contains("ontoform saw GH_TOKEN"), "{}", o.log);
    let ontoform_calls = o.log.lines().filter(|l| l.starts_with("ontoform ")).count();
    assert!(ontoform_calls >= 4, "check and three diffs: {}", o.log);
    let gh_calls: Vec<&str> = o.log.lines().filter(|l| l.starts_with("gh ")).collect();
    assert!(!gh_calls.is_empty());
    for call in gh_calls {
        assert!(
            call.ends_with("[token:token]"),
            "gh without the token: {call}"
        );
    }

    // The stand-in really fails when the token reaches it.
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let stub = dir.path().join("ontoform");
    std::fs::write(&stub, STUB_ONTOFORM).unwrap_or_else(|e| panic!("{e}"));
    let status = host_command("bash")
        .arg(&stub)
        .arg("--version")
        .env("GH_TOKEN", "token")
        .env("STUB_LOG", dir.path().join("log"))
        .status()
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(status.code(), Some(99));
}

/// The bytes of the stand-in binary for `target`. The Windows one ends in CR LF, so its archive
/// holds a CR LF pair and a hash read in text mode would differ (spec 19, AC3).
fn prebuilt(target: &str) -> String {
    if target == "x86_64-pc-windows-msvc" {
        format!("prebuilt {target}\r\n")
    } else {
        format!("prebuilt {target}\n")
    }
}

/// CRC-32 (IEEE), as zip archives use it.
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// A zip archive of `entries` (name, bytes), stored without compression; a name ending in `/`
/// is a directory. Enough for `7z` and `unzip` (spec 19, answer 3: no dependency, no host tool).
fn zip_archive(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let u16le = |v: usize| {
        u16::try_from(v)
            .unwrap_or_else(|e| panic!("{e}"))
            .to_le_bytes()
    };
    let u32le = |v: usize| {
        u32::try_from(v)
            .unwrap_or_else(|e| panic!("{e}"))
            .to_le_bytes()
    };
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let offset = out.len();
        let crc = crc32(data).to_le_bytes();
        // Version 2.0, no flags, stored, 1980-01-01 00:00.
        let common = [
            &u16le(20)[..],
            &u16le(0),
            &u16le(0),
            &u16le(0),
            &u16le(0x21),
            &crc,
            &u32le(data.len()),
            &u32le(data.len()),
            &u16le(name.len()),
            &u16le(0),
        ]
        .concat();
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&common);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);
        let attributes: usize = if name.ends_with('/') { 0x10 } else { 0 };
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&u16le(20));
        central.extend_from_slice(&common);
        central.extend_from_slice(&[&u16le(0)[..], &u16le(0), &u16le(0)].concat());
        central.extend_from_slice(&u32le(attributes));
        central.extend_from_slice(&u32le(offset));
        central.extend_from_slice(name.as_bytes());
    }
    let central_offset = out.len();
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&[0u8; 4]);
    out.extend_from_slice(&u16le(entries.len()));
    out.extend_from_slice(&u16le(entries.len()));
    out.extend_from_slice(&u32le(central.len()));
    out.extend_from_slice(&u32le(central_offset));
    out.extend_from_slice(&u16le(0));
    out
}

/// A release directory for `version`: one archive per target with the layout of Answer 3 (one
/// top-level directory holding the binary and `LICENSE`), and `SHA256SUMS`, its line for
/// `bad_sum` replaced by another hash. The Windows archive is a real `.zip` (spec 19, AC3).
fn release_dir(version: &str, bad_sum: Option<&str>) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let mut sums = String::new();
    for (target, ext, binary) in [
        ("x86_64-unknown-linux-gnu", "tar.gz", "ontoform"),
        ("x86_64-apple-darwin", "tar.gz", "ontoform"),
        ("aarch64-apple-darwin", "tar.gz", "ontoform"),
        ("x86_64-pc-windows-msvc", "zip", "ontoform.exe"),
    ] {
        let name = format!("ontoform-{version}-{target}");
        let archive = format!("{name}.{ext}");
        if ext == "zip" {
            let top = format!("{name}/");
            let exe = format!("{name}/{binary}");
            let license = format!("{name}/LICENSE");
            let bytes = zip_archive(&[
                (top.as_str(), b""),
                (exe.as_str(), prebuilt(target).as_bytes()),
                (license.as_str(), b"MIT\n"),
            ]);
            std::fs::write(dir.path().join(&archive), bytes).unwrap_or_else(|e| panic!("{e}"));
        } else {
            let staging = dir.path().join("staging");
            let inner = staging.join(&name);
            std::fs::create_dir_all(&inner).unwrap_or_else(|e| panic!("{e}"));
            std::fs::write(inner.join(binary), prebuilt(target)).unwrap_or_else(|e| panic!("{e}"));
            std::fs::write(inner.join("LICENSE"), "MIT\n").unwrap_or_else(|e| panic!("{e}"));
            // Relative names only: Git's GNU tar reads `C:\…` as `host:file` (spec 19).
            let status = host_command("tar")
                .current_dir(&staging)
                .arg("-czf")
                .arg(format!("../{archive}"))
                .arg(&name)
                .status()
                .unwrap_or_else(|e| panic!("tar: {e}"));
            assert!(status.success());
            std::fs::remove_dir_all(&staging).unwrap_or_else(|e| panic!("{e}"));
        }
        let output = host_command("sha256sum")
            .arg(&archive)
            .current_dir(dir.path())
            .output()
            .unwrap_or_else(|e| panic!("sha256sum: {e}"));
        assert!(output.status.success());
        let line = String::from_utf8_lossy(&output.stdout).into_owned();
        if bad_sum == Some(target) {
            sums.push_str(&format!("{}  {archive}\n", "ab".repeat(32)));
        } else {
            sums.push_str(&line);
        }
    }
    std::fs::write(dir.path().join("SHA256SUMS"), sums).unwrap_or_else(|e| panic!("{e}"));
    dir
}

/// Spec 07, P10: `download.sh` with a stub `curl` serving a release built with Answer 3's
/// layout. Only a 404 falls back to `cargo install`; any other download error and a checksum
/// mismatch fail the run (decided by the person, 2026-12-27).
fn download_cases() {
    let release = release_dir("0.1.0", None);
    let served = release.path().display().to_string();
    let download = |os: &str, arch: &str, extra: &[(&str, &str)]| {
        let mut env = vec![
            ("ONTOFORM_VERSION", "0.1.0"),
            ("RUNNER_OS", os),
            ("RUNNER_ARCH", arch),
            ("STUB_RELEASE", served.as_str()),
        ];
        env.extend_from_slice(extra);
        run_script("download.sh", &env)
    };

    // Each mapped pair: the binary of its target lands in the archive's inner directory, and
    // that directory, under $RUNNER_TEMP as given, is the one added to PATH.
    for (os, arch, target, exe) in [
        ("Linux", "X64", "x86_64-unknown-linux-gnu", ""),
        ("macOS", "X64", "x86_64-apple-darwin", ""),
        ("macOS", "ARM64", "aarch64-apple-darwin", ""),
        ("Windows", "X64", "x86_64-pc-windows-msvc", ".exe"),
    ] {
        // A Unix runner gives a Unix RUNNER_TEMP: on a Windows host, Git Bash's form of one.
        let unix_temp = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
        let unix_runner = unix_form(&unix_temp.path().join("runner"));
        let extra: Vec<(&str, &str)> = if cfg!(windows) && os != "Windows" {
            vec![("RUNNER_TEMP", unix_runner.as_str())]
        } else {
            Vec::new()
        };
        let o = download(os, arch, &extra);
        assert_eq!(o.code, 0, "{os}/{arch}: {}", o.stdout);
        assert_eq!(o.output, "downloaded=true\n", "{os}/{arch}");
        let base = "https://github.com/DKDVE/ontoform/releases/download/v0.1.0";
        let ext = if exe.is_empty() { "tar.gz" } else { "zip" };
        assert!(
            o.log
                .contains(&format!("curl {base}/ontoform-0.1.0-{target}.{ext}\n")),
            "{}",
            o.log
        );
        assert!(
            o.log.contains(&format!("curl {base}/SHA256SUMS\n")),
            "{}",
            o.log
        );
        assert_eq!(
            o.path,
            format!("{}/ontoform-bin/ontoform-0.1.0-{target}\n", o.runner),
            "{os}/{arch}"
        );
        assert_eq!(
            o.path_binary.as_deref(),
            Some(prebuilt(target).as_str()),
            "{os}/{arch}: no ontoform{exe} in the PATH entry"
        );
        // Off Windows the stub logs the Windows target's 7z call; on Windows no stub runs, and
        // the binary on PATH above shows the runner's 7z extracted it (spec 19, AC3).
        let stub_7z = !exe.is_empty() && !cfg!(windows);
        assert_eq!(o.log.contains("7z x -y -o"), stub_7z, "{}", o.log);
        assert_eq!(o.log.contains("7z "), stub_7z, "{}", o.log);
    }

    // An unmapped pair: no download is tried, and cargo install runs.
    let o = download("Linux", "ARM64", &[]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert_eq!(o.output, "downloaded=false\n");
    assert!(!o.log.contains("curl"), "{}", o.log);
    assert!(
        o.stdout.contains("no prebuilt ontoform for Linux/ARM64"),
        "{}",
        o.stdout
    );

    // A version with no release: HTTP 404, and cargo install runs.
    let o = download("Linux", "X64", &[("ONTOFORM_VERSION", "9.9.9")]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert_eq!(o.output, "downloaded=false\n");
    assert!(o.stdout.contains("(HTTP 404)"), "{}", o.stdout);
    assert_eq!(o.path, "");

    // Any other download error fails the run, with no fallback.
    for (what, curl, status) in [
        ("an HTTP error other than 404", "500", "HTTP 500"),
        ("no response at all", "network", "HTTP 000"),
        (
            "a release with no SHA256SUMS",
            "sums-404",
            "SHA256SUMS failed (HTTP 404)",
        ),
    ] {
        let o = download("Linux", "X64", &[("STUB_CURL", curl)]);
        assert_eq!(o.code, 1, "{what}: {}", o.stdout);
        assert!(!o.output.contains("downloaded="), "{what}: {}", o.output);
        assert!(o.stdout.contains(status), "{what}: {}", o.stdout);
        assert_eq!(o.path, "", "{what}");
    }

    // A checksum mismatch fails the run, with no fallback and nothing on PATH.
    let bad = release_dir("0.1.0", Some("x86_64-unknown-linux-gnu"));
    let bad_served = bad.path().display().to_string();
    let o = download("Linux", "X64", &[("STUB_RELEASE", bad_served.as_str())]);
    assert_eq!(o.code, 1, "{}", o.stdout);
    assert!(
        o.stdout.contains("does not match SHA256SUMS"),
        "{}",
        o.stdout
    );
    assert!(!o.output.contains("downloaded="), "{}", o.output);
    assert_eq!(o.path, "");
}

/// Spec 19, AC2: `download.sh` for `Windows/X64` with a `RUNNER_TEMP` whose path contains a
/// backslash, through the `sha256sum` branch and, where the host has `shasum`, through the
/// `shasum -a 256` branch. 0.1.0's script failed here: GNU `sha256sum` escapes such a file name
/// and starts its line with `\`.
#[test]
fn download_hash_ignores_backslash_path() {
    let release = release_dir("0.1.1", None);
    let served = release.path().display().to_string();
    let temp = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    // On Windows the temporary directory is already a backslash path; elsewhere one is made.
    let runner = if cfg!(windows) {
        temp.path().join("runner")
    } else {
        temp.path().join("run\\ner")
    };
    let runner = runner.display().to_string();
    assert!(runner.contains('\\'), "{runner}");
    let has_shasum = host_tool("shasum").is_some();
    for (branch, hide) in [("sha256sum", false), ("shasum -a 256", true)] {
        if hide && !has_shasum {
            println!("shasum branch not run: no shasum on this host");
            continue;
        }
        let mut env = vec![
            ("ONTOFORM_VERSION", "0.1.1"),
            ("RUNNER_OS", "Windows"),
            ("RUNNER_ARCH", "X64"),
            ("STUB_RELEASE", served.as_str()),
            ("RUNNER_TEMP", runner.as_str()),
        ];
        if hide {
            env.push(("STUB_HIDE_SHA256SUM", "1"));
        }
        let o = run_script("download.sh", &env);
        assert_eq!(o.code, 0, "{branch}: {}\n{}", o.stdout, o.log);
        assert_eq!(o.output, "downloaded=true\n", "{branch}");
        assert_eq!(
            o.path,
            format!("{runner}/ontoform-bin/ontoform-0.1.1-x86_64-pc-windows-msvc\n"),
            "{branch}"
        );
        assert!(o.path_binary.is_some(), "{branch}: no ontoform.exe on PATH");
        let hashed: Vec<&str> = o
            .log
            .lines()
            .filter(|l| l.starts_with("sha256sum") || l.starts_with("shasum"))
            .collect();
        assert_eq!(hashed.len(), 1, "{branch}: {hashed:?}");
        // The branch ran, with no file argument (AC1 at run time).
        assert_eq!(hashed[0].trim_end(), branch, "{branch}: {hashed:?}");
        println!("{branch} branch ran: {}", hashed[0]);
    }
}

/// Spec 19, AC3: the Windows stand-in is a real zip archive with Answer 3's layout and a CR LF
/// pair, and `download.sh` extracts it: with the runner's `7z` on Windows (no stub ran), with
/// the stub's `unzip` elsewhere.
#[test]
fn download_windows_zip_extracts() {
    let target = "x86_64-pc-windows-msvc";
    let release = release_dir("0.1.1", None);
    let zip = std::fs::read(release.path().join(format!("ontoform-0.1.1-{target}.zip")))
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(zip.starts_with(b"PK\x03\x04"), "not a zip archive");
    assert!(zip.windows(2).any(|w| w == b"\r\n"), "no CR LF pair");
    let name = format!("ontoform-0.1.1-{target}");
    // The directory entry's name is followed directly by the next local header.
    for entry in [
        format!("{name}/PK\x03\x04"),
        format!("{name}/ontoform.exe"),
        format!("{name}/LICENSE"),
    ] {
        let bytes = entry.as_bytes();
        assert!(
            zip.windows(bytes.len()).any(|w| w == bytes),
            "no entry {entry}"
        );
    }

    let served = release.path().display().to_string();
    let o = run_script(
        "download.sh",
        &[
            ("ONTOFORM_VERSION", "0.1.1"),
            ("RUNNER_OS", "Windows"),
            ("RUNNER_ARCH", "X64"),
            ("STUB_RELEASE", served.as_str()),
        ],
    );
    assert_eq!(o.code, 0, "{}\n{}", o.stdout, o.log);
    assert_eq!(
        o.path,
        format!("{}/ontoform-bin/{name}\n", o.runner),
        "{}",
        o.log
    );
    assert_eq!(
        o.path_binary.as_deref(),
        Some(prebuilt(target).as_str()),
        "ontoform.exe not extracted with its bytes"
    );
    if cfg!(windows) {
        assert!(!o.log.contains("7z "), "the stub 7z ran: {}", o.log);
        println!("extracted with the runner's 7z");
    } else {
        assert!(o.log.contains("7z x -y -o"), "{}", o.log);
        println!("extracted with the stub 7z (unzip)");
    }
}

/// Spec 19, answer 3: on Windows the tests' `bash` is Git Bash, found the way `run_script` and
/// `host_command` find it, not WSL's launcher.
#[cfg(windows)]
#[test]
fn windows_host_is_git_bash() {
    let output = host_command("bash")
        .args(["-c", "uname -s"])
        .output()
        .unwrap_or_else(|e| panic!("bash: {e}"));
    let system = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(
        system.starts_with("MINGW") || system.starts_with("MSYS"),
        "bash is not Git Bash: uname -s printed {system:?}"
    );
}

/// `first_pin_by_tag` turns the first SHA pin into a tag pin, whatever version is pinned, and
/// leaves every other line alone.
#[test]
fn first_pin_by_tag_cases() {
    let sha = "0123456789abcdef0123456789abcdef01234567";
    let text = format!(
        "steps:\n      - uses: ./\n      - uses: a/b@{sha} # v12.3.4\n      - uses: c/d@{sha} # v1.0.0\n"
    );
    assert_eq!(
        first_pin_by_tag(&text).as_deref(),
        Some(
            format!(
                "steps:\n      - uses: ./\n      - uses: a/b@v12\n      - uses: c/d@{sha} # v1.0.0\n"
            )
            .as_str()
        )
    );
    assert_eq!(
        first_pin_by_tag("steps:\n      - uses: ./\n      - uses: a/b@v1\n"),
        None
    );
}
