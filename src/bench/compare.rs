//! The comparison report of `eval` (spec 03, How, "Comparison report"): every arm side by side,
//! as Markdown and as JSON.
//!
//! Both renderers read the same [`Report`], built once from the [`EvalResult`], so the two
//! formats cannot disagree. Nothing in it depends on the time of the replay: dates come from
//! the cache entries' `ts`, the bootstrap seed is fixed, arms and sets are in fixed order and
//! the JSON's field order is the structs' order.

use std::fmt::Write as _;

use serde::Serialize;

use super::arms::{ArmDetail, DraftSampling};
use super::prompt::Arm;
use super::questions::Quadrant;
use super::report::{invalid_by_reason, percent, set_stats, SetStats};
use super::run::{ArmResult, EvalResult};
use super::stats::{intervals_overlap, BOOTSTRAP_RESAMPLES, BOOTSTRAP_SEED};

/// The 03.9 statement.
pub const MODEL_NAME_STATEMENT: &str = "Model name as requested; the provider-reported name is \
not available in dag-agent 0.1.1 (03.9)";
/// The token-count statement (03.5, plan decision D6).
pub const TOKEN_STATEMENT: &str = "not returned (dag-agent 0.1.1 records none)";
/// The sentence in place of everything the draft decides, in a report without the `generated`
/// arm (plan decision D5).
pub const NO_GENERATED_ARM: &str =
    "This report has no `generated` arm; the generated draft was not read.";
/// The Differences section of a report with one arm (D5).
pub const ONE_ARM: &str = "One arm, no comparison.";
/// The verdict on a difference whose intervals do not overlap (D7).
pub const REAL: &str = "real";
/// The verdict on a difference whose intervals overlap or touch (D7).
pub const NOT_REAL: &str = "not real (intervals overlap)";

/// AC9's paragraph before its one slot.
const LIMITS_BEFORE: &str = "This benchmark is small: 44 questions, 10–13 per quadrant (13, 11, \
10 and 10), so the intervals are wide and only large differences can show as real. The model \
may have seen the public ACME benchmark and its reference ontology in training; the benchmark's \
repository has been public since 2023-10-12, and nothing in this report can remove that.";
/// AC9's paragraph after its one slot.
const LIMITS_AFTER: &str = "Item 02's Decisions 02.17 to 02.22 were designed after the schema \
arm's LQHS diagnosis of 2026-12-22, which summarises the LQHS questions and compares replies \
with their gold results; `extract` itself never reads the questions or gold SQL (item 02, \
Decision 02.2). Item 02's Decisions 02.23 to 02.25 and 02.27 to 02.30 (descriptions required, \
value meanings that differ from their codes, a meaning for every sampled code, an attribute for \
every sampled column) were added after seeing the first recorded ACME draft and before any \
`eval` of the generated arm (item 02, Decision 02.26).";

/// The sets every arm is reported over: overall, then each quadrant.
const SETS: [&str; 5] = ["Overall", "LQLS", "HQLS", "LQHS", "HQHS"];

/// The statistics of `result` over the set named `set`.
fn stats_of(result: &ArmResult, set: &str) -> SetStats {
    match Quadrant::ALL.iter().find(|q| q.as_str() == set) {
        Some(quadrant) => set_stats(result, |q| q == *quadrant),
        None => set_stats(result, |_| true),
    }
}

/// One set's numbers for one arm.
#[derive(Debug, Serialize)]
struct SetRow {
    set: &'static str,
    questions: usize,
    replies: usize,
    correct: usize,
    wrong: usize,
    invalid: usize,
    no_answer: usize,
    no_answer_cut_off: usize,
    no_answer_no_sql: usize,
    accuracy: f64,
    mean_accuracy: f64,
    ci_lower: f64,
    ci_upper: f64,
}

/// A reply over the instruction limit.
#[derive(Debug, Serialize)]
struct OverLimit {
    question: String,
    run: u32,
}

/// Invalid replies by reason.
#[derive(Debug, Serialize)]
struct InvalidByReason {
    error: usize,
    write: usize,
    over_instruction_limit: usize,
}

/// One arm.
#[derive(Debug, Serialize)]
struct ArmRow {
    arm: &'static str,
    model: String,
    temperature: String,
    runs: u32,
    cache_dir: String,
    recorded: String,
    recorded_first: String,
    recorded_last: String,
    context_bytes: usize,
    largest_prompt_bytes: usize,
    token_counts: &'static str,
    input_sha256: String,
    sets: Vec<SetRow>,
    over_instruction_limit: Vec<OverLimit>,
    invalid_by_reason: InvalidByReason,
}

/// A difference between two arms over one set.
#[derive(Debug, Serialize)]
struct Difference {
    set: &'static str,
    arm: &'static str,
    baseline: &'static str,
    percentage_points: f64,
    real: bool,
    verdict: &'static str,
}

/// The `generated` arm's input (03.11).
#[derive(Debug, Serialize)]
struct GeneratedInput {
    path: String,
    sha256: String,
    sample_values: bool,
    sample_threshold: Option<usize>,
    sampled_columns: Vec<String>,
}

/// One input file of the `reference` arm.
#[derive(Debug, Serialize)]
struct ReferenceFile {
    path: String,
    sha256: String,
}

/// An overridden question.
#[derive(Debug, Serialize)]
struct OverriddenQuestion {
    question: String,
    reason: String,
}

/// Everything both formats print, in print order.
#[derive(Debug, Serialize)]
struct Report {
    model: String,
    model_name: &'static str,
    temperature: String,
    runs: u32,
    sqlite_version: String,
    query_instruction_limit: u64,
    clock: String,
    bootstrap_seed: u64,
    bootstrap_resamples: usize,
    token_counts: &'static str,
    arms: Vec<ArmRow>,
    differences: Vec<Difference>,
    generated_input: Option<GeneratedInput>,
    sampling_statement: String,
    reference_input: Vec<ReferenceFile>,
    limits: String,
    overridden_questions: Vec<OverriddenQuestion>,
    duplicated_prompts: Vec<String>,
    unloaded_csv_files: Vec<String>,
    empty_text_columns: Vec<String>,
}

/// The `first` or `first to last` date of an arm.
fn date_range(result: &ArmResult) -> String {
    let (first, last) = &result.recorded;
    if first == last {
        first.clone()
    } else {
        format!("{first} to {last}")
    }
}

fn arm_row(result: &ArmResult) -> ArmRow {
    let sets = SETS
        .iter()
        .map(|set| {
            let SetStats {
                counts,
                accuracy,
                ci,
            } = stats_of(result, set);
            SetRow {
                set,
                questions: counts.questions,
                replies: counts.replies,
                correct: counts.correct,
                wrong: counts.wrong,
                invalid: counts.invalid,
                no_answer: counts.cut_off + counts.no_sql,
                no_answer_cut_off: counts.cut_off,
                no_answer_no_sql: counts.no_sql,
                accuracy,
                mean_accuracy: ci.mean,
                ci_lower: ci.lower,
                ci_upper: ci.upper,
            }
        })
        .collect();
    let [error, write, over] = invalid_by_reason(result);
    ArmRow {
        arm: result.arm.as_str(),
        model: result.run.model.clone(),
        temperature: result.run.temperature.clone(),
        runs: result.run.runs,
        cache_dir: result.cache_dir.clone(),
        recorded: date_range(result),
        recorded_first: result.recorded.0.clone(),
        recorded_last: result.recorded.1.clone(),
        context_bytes: result.context_bytes,
        largest_prompt_bytes: result.largest_prompt_bytes,
        token_counts: TOKEN_STATEMENT,
        input_sha256: result.input.sha256.clone(),
        sets,
        over_instruction_limit: result
            .over_limit()
            .into_iter()
            .map(|(question, run)| OverLimit { question, run })
            .collect(),
        invalid_by_reason: InvalidByReason {
            error,
            write,
            over_instruction_limit: over,
        },
    }
}

/// The pairs compared, in report order: generated − schema, reference − schema,
/// reference − generated.
const PAIRS: [(Arm, Arm); 3] = [
    (Arm::Generated, Arm::Schema),
    (Arm::Reference, Arm::Schema),
    (Arm::Reference, Arm::Generated),
];

fn differences(result: &EvalResult) -> Vec<Difference> {
    let find = |arm: Arm| result.arms.iter().find(|a| a.arm == arm);
    let mut list = Vec::new();
    for set in SETS {
        for (arm, baseline) in PAIRS {
            let (Some(a), Some(b)) = (find(arm), find(baseline)) else {
                continue;
            };
            let (x, y) = (stats_of(a, set).ci, stats_of(b, set).ci);
            let real = !intervals_overlap(x, y);
            list.push(Difference {
                set,
                arm: arm.as_str(),
                baseline: baseline.as_str(),
                percentage_points: (x.mean - y.mean) * 100.0,
                real,
                verdict: if real { REAL } else { NOT_REAL },
            });
        }
    }
    list
}

/// The sampling statement (03.11) and the slot of AC9's paragraph.
fn sampling_texts(generated: Option<&ArmResult>) -> (Option<GeneratedInput>, String, String) {
    let Some((result, path, sampling)) = generated.and_then(|r| match &r.input.detail {
        ArmDetail::Generated { path, sampling } => Some((r, path, sampling)),
        _ => None,
    }) else {
        return (
            None,
            NO_GENERATED_ARM.to_owned(),
            NO_GENERATED_ARM.to_owned(),
        );
    };
    let (statement, slot, input) = match sampling {
        DraftSampling::No => (
            "no".to_owned(),
            "The `generated` arm's ACME draft was made from the DDL alone.".to_owned(),
            (false, None, Vec::new()),
        ),
        DraftSampling::Yes { threshold, columns } if columns.is_empty() => (
            format!("yes (threshold {threshold}; columns (none))"),
            "The `generated` arm's ACME draft was made from the DDL, with `--sample-values` on \
             but no column sampled."
                .to_owned(),
            (true, Some(*threshold), Vec::new()),
        ),
        DraftSampling::Yes { threshold, columns } => (
            format!(
                "yes (threshold {threshold}; columns {})",
                columns.join(", ")
            ),
            format!(
                "The `generated` arm's ACME draft was made from the DDL and sampled values of {}.",
                columns.join(", ")
            ),
            (true, Some(*threshold), columns.clone()),
        ),
    };
    let (sample_values, sample_threshold, sampled_columns) = input;
    (
        Some(GeneratedInput {
            path: path.clone(),
            sha256: result.input.sha256.clone(),
            sample_values,
            sample_threshold,
            sampled_columns,
        }),
        format!("Built with `--sample-values`: {statement}"),
        slot,
    )
}

fn build(result: &EvalResult) -> Report {
    let first = result.arms.first();
    let shared = |f: fn(&ArmResult) -> String| first.map(f).unwrap_or_default();
    let generated = result.arms.iter().find(|a| a.arm == Arm::Generated);
    let (generated_input, sampling_statement, slot) = sampling_texts(generated);
    let reference_input = result
        .arms
        .iter()
        .find_map(|a| match &a.input.detail {
            ArmDetail::Reference { files } => Some(files),
            _ => None,
        })
        .map(|files| {
            files
                .iter()
                .map(|f| ReferenceFile {
                    path: f.path.clone(),
                    sha256: f.sha256.clone(),
                })
                .collect()
        })
        .unwrap_or_default();
    Report {
        model: shared(|a| a.run.model.clone()),
        model_name: MODEL_NAME_STATEMENT,
        temperature: shared(|a| a.run.temperature.clone()),
        runs: first.map(|a| a.run.runs).unwrap_or_default(),
        sqlite_version: shared(|a| a.run.sqlite_version.clone()),
        query_instruction_limit: first
            .map(|a| a.run.query_instruction_limit)
            .unwrap_or_default(),
        clock: shared(|a| a.run.clock.clone().unwrap_or_default()),
        bootstrap_seed: BOOTSTRAP_SEED,
        bootstrap_resamples: BOOTSTRAP_RESAMPLES,
        token_counts: TOKEN_STATEMENT,
        arms: result.arms.iter().map(arm_row).collect(),
        differences: differences(result),
        generated_input,
        sampling_statement,
        reference_input,
        limits: format!("{LIMITS_BEFORE} {slot} {LIMITS_AFTER}"),
        overridden_questions: first
            .map(|a| {
                a.overrides
                    .iter()
                    .map(|(question, reason)| OverriddenQuestion {
                        question: question.clone(),
                        reason: reason.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        duplicated_prompts: first
            .map(|a| a.duplicated_prompts.clone())
            .unwrap_or_default(),
        unloaded_csv_files: first
            .map(|a| a.unloaded_csv_files.clone())
            .unwrap_or_default(),
        empty_text_columns: first
            .map(|a| a.empty_text_columns.clone())
            .unwrap_or_default(),
    }
}

/// Renders the comparison report as JSON (03.4), with a trailing newline.
pub fn render_eval_json(result: &EvalResult) -> String {
    // The report holds only strings, integers, finite floats, booleans and options of them;
    // serialising it cannot fail, but an error would still be printed rather than hidden.
    match serde_json::to_string_pretty(&build(result)) {
        Ok(mut text) => {
            text.push('\n');
            text
        }
        Err(e) => format!("{{\"error\": {:?}}}\n", e.to_string()),
    }
}

/// `x% (lower – upper)`.
fn mean_ci(row: &SetRow) -> String {
    format!(
        "{} ({} – {})",
        percent(row.mean_accuracy),
        percent(row.ci_lower),
        percent(row.ci_upper)
    )
}

/// A Markdown list of `items`, or `None.`.
fn list(out: &mut String, items: impl IntoIterator<Item = String>) {
    let mut empty = true;
    for item in items {
        empty = false;
        let _ = writeln!(out, "- {item}");
    }
    if empty {
        let _ = writeln!(out, "None.");
    }
}

/// Renders the comparison report as Markdown (03.4). Every arm and every set is printed,
/// whatever it shows.
pub fn render_eval_markdown(result: &EvalResult) -> String {
    let report = build(result);
    let mut out = String::new();
    // Writing to a String cannot fail.
    let _ = writeln!(out, "# ACME Insurance benchmark: arms compared\n");

    let _ = writeln!(out, "## Shared settings\n");
    let _ = writeln!(out, "- Model: `{}`", report.model);
    let _ = writeln!(out, "- {}", report.model_name);
    let _ = writeln!(out, "- Temperature: {}", report.temperature);
    let _ = writeln!(out, "- Runs per question: {}", report.runs);
    let _ = writeln!(out, "- SQLite version: {}", report.sqlite_version);
    let _ = writeln!(
        out,
        "- Query limit: SQLite instruction limit {} (plan decision P1)",
        report.query_instruction_limit
    );
    let _ = writeln!(
        out,
        "- SQLite's pinned \"now\": {} (build decision B2; plan decision D2)",
        report.clock
    );
    let _ = writeln!(
        out,
        "- Bootstrap: 95% interval over questions × runs, seed {}, {} resamples",
        report.bootstrap_seed, report.bootstrap_resamples
    );
    let _ = writeln!(out, "- Accuracy: `correct` over all replies");
    let _ = writeln!(
        out,
        "- Token counts: {}; context sizes are given in bytes (03.5)\n",
        report.token_counts
    );

    let _ = writeln!(out, "## Arms\n");
    out.push_str("| Arm | Cache directory | Recorded | Context bytes | Largest prompt bytes | Token counts | Input SHA-256 |\n");
    out.push_str("|---|---|---|---|---|---|---|\n");
    for arm in &report.arms {
        let _ = writeln!(
            out,
            "| {} | `{}` | {} | {} | {} | {} | `{}` |",
            arm.arm,
            arm.cache_dir,
            arm.recorded,
            arm.context_bytes,
            arm.largest_prompt_bytes,
            arm.token_counts,
            arm.input_sha256
        );
    }

    let _ = writeln!(out, "\n## Results");
    for (index, set) in SETS.iter().enumerate() {
        let _ = writeln!(out, "\n### {set}\n");
        out.push_str("| Arm | Questions | Replies | correct | wrong | invalid | no_answer | no_answer: cut_off | no_answer: no_sql | Accuracy | Mean accuracy (95% CI) |\n");
        out.push_str("|---|---|---|---|---|---|---|---|---|---|---|\n");
        for arm in &report.arms {
            let row = &arm.sets[index];
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                arm.arm,
                row.questions,
                row.replies,
                row.correct,
                row.wrong,
                row.invalid,
                row.no_answer,
                row.no_answer_cut_off,
                row.no_answer_no_sql,
                percent(row.accuracy),
                mean_ci(row)
            );
        }
    }

    let _ = writeln!(out, "\n## Differences (03.3)\n");
    if report.differences.is_empty() {
        let _ = writeln!(out, "{ONE_ARM}");
    } else {
        let _ = writeln!(
            out,
            "Mean accuracy of the first arm minus the second, in percentage points. A difference \
             is real only when the two 95% intervals do not overlap; touching intervals overlap.\n"
        );
        out.push_str("| Set | Difference | Points | Verdict |\n|---|---|---|---|\n");
        for d in &report.differences {
            let _ = writeln!(
                out,
                "| {} | {} − {} | {:+.1} | {} |",
                d.set, d.arm, d.baseline, d.percentage_points, d.verdict
            );
        }
    }

    let _ = writeln!(out, "\n## Generated arm input (03.11)\n");
    match &report.generated_input {
        Some(input) => {
            let _ = writeln!(out, "- Path: `{}`", input.path);
            let _ = writeln!(out, "- SHA-256: `{}`", input.sha256);
            let _ = writeln!(out, "- {}", report.sampling_statement);
        }
        None => {
            let _ = writeln!(out, "{}", report.sampling_statement);
        }
    }

    let _ = writeln!(out, "\n## Reference arm input (03.1)\n");
    if report.reference_input.is_empty() {
        let _ = writeln!(out, "This report has no `reference` arm.");
    }
    for file in &report.reference_input {
        let _ = writeln!(out, "- `{}`: SHA-256 `{}`", file.path, file.sha256);
    }

    let _ = writeln!(out, "\n## Limits\n");
    let _ = writeln!(out, "{}", report.limits);

    let _ = writeln!(out, "\n## Overridden questions (00.9)\n");
    list(
        &mut out,
        report
            .overridden_questions
            .iter()
            .map(|o| format!("`{}`: {}", o.question, o.reason)),
    );
    let _ = writeln!(
        out,
        "\n## Questions whose prompt is written twice (first copy used)\n"
    );
    list(
        &mut out,
        report.duplicated_prompts.iter().map(|q| format!("`{q}`")),
    );
    let _ = writeln!(out, "\n## CSV files not loaded (00.13)\n");
    list(
        &mut out,
        report
            .unloaded_csv_files
            .iter()
            .map(|s| format!("`{s}.csv`")),
    );
    let _ = writeln!(
        out,
        "\n## Columns where an empty field loaded as '' (build decision B1)\n"
    );
    list(
        &mut out,
        report.empty_text_columns.iter().map(|c| format!("`{c}`")),
    );
    let _ = writeln!(out, "\n## Replies over the instruction limit (P1)");
    for arm in &report.arms {
        let _ = writeln!(out, "\n### {}\n", arm.arm);
        list(
            &mut out,
            arm.over_instruction_limit
                .iter()
                .map(|o| format!("`{}`, run {:02}", o.question, o.run)),
        );
    }
    let _ = writeln!(out, "\n## Invalid replies by reason\n");
    out.push_str("| Arm | error | write | over the instruction limit |\n|---|---|---|---|\n");
    for arm in &report.arms {
        let r = &arm.invalid_by_reason;
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} |",
            arm.arm, r.error, r.write, r.over_instruction_limit
        );
    }

    let _ = writeln!(out, "\n## Summary\n");
    out.push_str(SUMMARY_HEADER);
    for arm in &report.arms {
        let _ = writeln!(out, "{}", summary_row(arm));
    }
    out
}

/// The header of the Summary table: the columns of spec 03's Results table.
const SUMMARY_HEADER: &str = "| Arm | Model | Temperature | Date | Runs | Cache | Context bytes | Overall (95% CI) | LQLS | HQLS | LQHS | HQHS |\n|---|---|---|---|---|---|---|---|---|---|---|---|\n";

/// One row of the Summary table, as the person copies it into spec 03's Results (AC11).
fn summary_row(arm: &ArmRow) -> String {
    let cells: Vec<String> = arm.sets.iter().map(mean_ci).collect();
    format!(
        "| {} | `{}` | {} | {} | {} | `{}/` | {} | {} |",
        arm.arm,
        arm.model,
        arm.temperature,
        arm.recorded,
        arm.runs,
        arm.cache_dir,
        arm.context_bytes,
        cells.join(" | ")
    )
}
