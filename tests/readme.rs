//! Spec 07: the README carries item 03's recorded results unchanged, states their limits,
//! credits the benchmark, and replays them from its own command (AC6, AC7, AC9; plan P8).
//! Needs no feature; the replay test is ignored and run by `scripts/release/replay-check.sh`.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The repository root.
const ROOT: &str = env!("CARGO_MANIFEST_DIR");
/// Item 03's committed expected report, which item 03's AC2 replays against.
const REPORT: &str = "bench/results/eval/report.md";
/// The markers around the copied block.
const BEGIN: &str = "<!-- results:begin -->\n";
const END: &str = "<!-- results:end -->";
/// The marker right before the README's replay command.
const REPLAY_MARKER: &str = "<!-- replay-command -->\n";

/// The fixed sentences of AC7, compared with whitespace runs collapsed to one space.
const LIMITS: [&str; 6] = [
    "The benchmark has 44 questions, 10–13 per quadrant.",
    "A difference counts as real only when the intervals don't overlap",
    "the model may have seen the public ACME ontology in training",
    "These results are for one benchmark and one model.",
    "Replaying needs a clone of this repository:",
    "datadotworld/cwd-benchmark-data",
];

/// The credit of AC7: the benchmark's commit and licence.
const CREDIT: [&str; 2] = ["0b75eb62eaf7ea315a863cd7611ebc908149f7e0", "Apache-2.0"];

/// The file at `path` under the root; panics with the path if it cannot be read.
fn read(path: &str) -> String {
    let full = Path::new(ROOT).join(path);
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("read {}: {e}", full.display()))
}

/// The report's lines from `## Shared settings` up to, not including, `## Differences (03.3)`.
fn report_block(report: &str) -> Result<&str, String> {
    let start = report
        .find("## Shared settings\n")
        .ok_or("the report has no `## Shared settings`")?;
    let end = report
        .find("## Differences (03.3)\n")
        .ok_or("the report has no `## Differences (03.3)`")?;
    report
        .get(start..end)
        .ok_or_else(|| "the report's sections are out of order".to_string())
}

/// The README's text between the results markers.
fn readme_block(readme: &str) -> Result<&str, String> {
    let (_, after) = readme
        .split_once(BEGIN)
        .ok_or("the README has no results:begin marker")?;
    let (block, _) = after
        .split_once(END)
        .ok_or("the README has no results:end marker")?;
    Ok(block)
}

/// AC6: the README's block equals the report's, byte for byte, and names the three arms and
/// the four quadrants.
fn check_results(readme: &str, report: &str) -> Result<(), String> {
    let expected = report_block(report)?;
    let found = readme_block(readme)?;
    if found != expected {
        return Err(format!(
            "the README's results differ from {REPORT}:\n--- README\n{found}\n--- report\n{expected}"
        ));
    }
    for name in [
        "| schema |",
        "| generated |",
        "| reference |",
        "### LQLS",
        "### HQLS",
        "### LQHS",
        "### HQHS",
    ] {
        if !found.contains(name) {
            return Err(format!("the results block lacks `{name}`"));
        }
    }
    Ok(())
}

/// `text` with every whitespace run collapsed to one space.
fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// AC7: the fixed sentences and the credit.
fn check_limits(readme: &str) -> Result<(), String> {
    let text = collapse(readme);
    for needle in LIMITS.iter().chain(CREDIT.iter()) {
        if !text.contains(&collapse(needle)) {
            return Err(format!("the README does not say `{needle}`"));
        }
    }
    Ok(())
}

/// AC9: the command in the fenced `bash` block right after the replay marker.
fn replay_command(readme: &str) -> Result<String, String> {
    let (_, after) = readme
        .split_once(REPLAY_MARKER)
        .ok_or("the README has no replay-command marker")?;
    let body = after
        .strip_prefix("```bash\n")
        .ok_or("no ```bash block right after the replay-command marker")?;
    let (block, _) = body
        .split_once("```")
        .ok_or("the bash block is not closed")?;
    let lines: Vec<&str> = block.lines().filter(|l| !l.trim().is_empty()).collect();
    match lines.as_slice() {
        [line] => Ok((*line).to_string()),
        _ => Err(format!(
            "the replay block holds {} commands, not one",
            lines.len()
        )),
    }
}

/// AC6.
#[test]
fn results_match_recorded_report() {
    if let Err(e) = check_results(&read("README.md"), &read(REPORT)) {
        panic!("{e}");
    }
}

/// AC7.
#[test]
fn states_limits_and_credits() {
    if let Err(e) = check_limits(&read("README.md")) {
        panic!("{e}");
    }
}

/// AC9: the replay command is the locked, `eval`-featured run, and the install command is
/// locked too.
#[test]
fn readme_commands_are_locked() {
    let readme = read("README.md");
    let command = replay_command(&readme).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        command,
        "cargo run --locked --release --features eval -- eval"
    );
    assert!(
        readme.contains("```bash\ncargo install --locked ontoform\n```"),
        "the README's install command is not `cargo install --locked ontoform` in its own block"
    );
}

/// Each check above rejects a README that breaks its rule (item 12's P3).
#[test]
fn checks_reject_bad_variants() {
    let readme = read("README.md");
    let report = read(REPORT);
    assert_eq!(check_results(&readme, &report), Ok(()));
    for (what, bad) in [
        ("a number changed", readme.replacen("36.8%", "38.6%", 1)),
        (
            "a line added",
            readme.replacen(BEGIN, &format!("{BEGIN}extra\n"), 1),
        ),
        ("no marker", readme.replacen(BEGIN, "", 1)),
    ] {
        assert_ne!(bad, readme, "{what}");
        assert!(check_results(&bad, &report).is_err(), "{what}");
    }

    assert_eq!(check_limits(&readme), Ok(()));
    for needle in LIMITS.iter().chain(CREDIT.iter()) {
        let bad = collapse(&readme).replace(&collapse(needle), "");
        assert!(check_limits(&bad).is_err(), "without `{needle}`");
    }
    // A sentence wrapped across lines still counts.
    let wrapped = readme.replacen("44 questions, 10–13", "44\nquestions, 10–13", 1);
    assert_eq!(check_limits(&wrapped), Ok(()));

    assert!(replay_command(&readme).is_ok());
    let two = readme.replacen(
        &format!("{REPLAY_MARKER}```bash\n"),
        &format!("{REPLAY_MARKER}```bash\ncargo fetch\n"),
        1,
    );
    assert!(replay_command(&two).is_err(), "two commands");
    let gap = readme.replacen(REPLAY_MARKER, &format!("{REPLAY_MARKER}\n"), 1);
    assert!(replay_command(&gap).is_err(), "not right after the marker");
}

/// Runs `program args` in `dir` with `envs`; panics with its output when it fails.
fn run(dir: &Path, program: &str, args: &[&str], envs: &[(&str, &str)]) -> String {
    let output = Command::new(program)
        .args(args)
        .current_dir(dir)
        .envs(envs.iter().copied())
        .output()
        .unwrap_or_else(|e| panic!("{program}: {e}"));
    assert!(
        output.status.success(),
        "{program} {args:?} failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Whether `unshare <flags> true` can create a network namespace here.
fn unshare_works(flags: &str) -> bool {
    Command::new("unshare")
        .args([flags, "true"])
        .output()
        .is_ok_and(|o| o.status.success())
}

/// AC9: from a clean clone of `HEAD`, after a fetch and a build with network, the README's
/// command, with no API key and no network, prints item 03's report, which holds the README's
/// block. Slow (an LTO release build), so ignored; `scripts/release/replay-check.sh` runs it.
#[test]
#[ignore = "a clean clone and an LTO release build take minutes; run by scripts/release/replay-check.sh"]
fn results_replay_from_readme_command() {
    let readme = read("README.md");
    let command = replay_command(&readme).unwrap_or_else(|e| panic!("{e}"));
    let flags = if unshare_works("-rn") {
        "-rn"
    } else if unshare_works("-n") {
        "-n"
    } else {
        panic!(
            "AC9 needs a network namespace: neither `unshare -rn` nor `unshare -n` works here \
             (no user namespaces and no CAP_SYS_ADMIN)"
        );
    };

    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let clone: PathBuf = dir.path().join("ontoform");
    let root = Path::new(ROOT);
    let target = clone.to_string_lossy().into_owned();
    // HEAD first: a commit made while the clone runs must not change what is tested.
    let head = run(root, "git", &["rev-parse", "HEAD"], &[]);
    run(
        root,
        "git",
        &["clone", "--quiet", "--no-local", ".", &target],
        &[],
    );
    run(
        &clone,
        "git",
        &["checkout", "--quiet", "--detach", head.trim()],
        &[],
    );
    run(&clone, "cargo", &["fetch", "--locked"], &[]);
    run(
        &clone,
        "cargo",
        &["build", "--locked", "--release", "--features", "eval"],
        &[],
    );

    // The replay: no key, no base URL, no network, cargo offline.
    let mut replay = Command::new("unshare");
    replay
        .arg(flags)
        .args(["bash", "-c", &command])
        .current_dir(&clone)
        .env("CARGO_NET_OFFLINE", "true");
    for (key, _) in std::env::vars() {
        if key.ends_with("_API_KEY") || key == "DAG_AGENT_BASE_URL" {
            replay.env_remove(&key);
        }
    }
    let output = replay.output().unwrap_or_else(|e| panic!("unshare: {e}"));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "the replay failed:\n{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = read(REPORT);
    assert_eq!(stdout, report, "the replay differs from {REPORT}");
    let block = readme_block(&readme).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        stdout.contains(block),
        "the replay lacks the README's block"
    );
}
