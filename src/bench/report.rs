//! The Markdown report of an arm (spec 00, AC8; How, "Report").
//!
//! Rendered only from cached replies, the database and `run.toml`: no wall-clock field, fixed
//! field order, percentages with one decimal, so a replay prints the same bytes.

use std::fmt::Write as _;

use super::extract::{InvalidReason, NoAnswerReason, Outcome};
use super::questions::Quadrant;
use super::run::ArmResult;
use super::stats::{bootstrap_ci, Interval, BOOTSTRAP_RESAMPLES, BOOTSTRAP_SEED};

/// Counts of the four outcomes over a set of replies.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Counts {
    pub(crate) questions: usize,
    pub(crate) replies: usize,
    pub(crate) correct: usize,
    pub(crate) wrong: usize,
    pub(crate) invalid: usize,
    pub(crate) cut_off: usize,
    pub(crate) no_sql: usize,
}

impl Counts {
    fn add(&mut self, outcome: Outcome) {
        self.replies += 1;
        match outcome {
            Outcome::Correct => self.correct += 1,
            Outcome::Wrong => self.wrong += 1,
            Outcome::Invalid(_) => self.invalid += 1,
            Outcome::NoAnswer(NoAnswerReason::CutOff) => self.cut_off += 1,
            Outcome::NoAnswer(NoAnswerReason::NoSql) => self.no_sql += 1,
        }
    }
}

pub(crate) fn percent(fraction: f64) -> String {
    format!("{:.1}%", fraction * 100.0)
}

/// The counts, accuracy and bootstrap interval of one set of questions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SetStats {
    pub(crate) counts: Counts,
    /// `correct` over all replies.
    pub(crate) accuracy: f64,
    pub(crate) ci: Interval,
}

/// The statistics of the questions `filter` keeps.
pub(crate) fn set_stats(result: &ArmResult, filter: impl Fn(Quadrant) -> bool) -> SetStats {
    let mut counts = Counts::default();
    let mut correct: Vec<Vec<bool>> = Vec::new();
    for q in result.questions.iter().filter(|q| filter(q.quadrant)) {
        counts.questions += 1;
        for outcome in &q.outcomes {
            counts.add(*outcome);
        }
        correct.push(q.outcomes.iter().map(|o| *o == Outcome::Correct).collect());
    }
    let accuracy = if counts.replies == 0 {
        0.0
    } else {
        counts.correct as f64 / counts.replies as f64
    };
    let ci = bootstrap_ci(&correct, BOOTSTRAP_RESAMPLES, BOOTSTRAP_SEED);
    SetStats {
        counts,
        accuracy,
        ci,
    }
}

/// Invalid replies by reason: error, write, over the instruction limit.
pub(crate) fn invalid_by_reason(result: &ArmResult) -> [usize; 3] {
    let mut reasons = [0usize; 3];
    for outcome in result.questions.iter().flat_map(|q| &q.outcomes) {
        if let Outcome::Invalid(reason) = outcome {
            reasons[match reason {
                InvalidReason::Error => 0,
                InvalidReason::Write => 1,
                InvalidReason::OverLimit => 2,
            }] += 1;
        }
    }
    reasons
}

/// One row of the results table, for the questions `filter` keeps.
fn row(result: &ArmResult, label: &str, filter: impl Fn(Quadrant) -> bool) -> String {
    let SetStats {
        counts,
        accuracy,
        ci,
    } = set_stats(result, filter);
    format!(
        "| {label} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} ({} – {}) |\n",
        counts.questions,
        counts.replies,
        counts.correct,
        counts.wrong,
        counts.invalid,
        counts.cut_off + counts.no_sql,
        counts.cut_off,
        counts.no_sql,
        percent(accuracy),
        percent(ci.mean),
        percent(ci.lower),
        percent(ci.upper),
    )
}

/// Renders the report of `result` as Markdown.
pub fn render_report(result: &ArmResult) -> String {
    let run = &result.run;
    let mut out = String::new();
    let (first, last) = &result.recorded;
    let recorded = if first == last {
        first.clone()
    } else {
        format!("{first} to {last}")
    };
    // Writing to a String cannot fail.
    let _ = writeln!(out, "# ACME Insurance benchmark: arm `{}`\n", result.arm);
    let _ = writeln!(out, "- Model: `{}`", run.model);
    let _ = writeln!(
        out,
        "- Model name as requested; the provider-reported name is not available in dag-agent 0.1.1 (00.17)"
    );
    let _ = writeln!(out, "- Temperature: {}", run.temperature);
    let _ = writeln!(out, "- Recorded: {recorded}");
    let _ = writeln!(out, "- Runs per question: {}", run.runs);
    let _ = writeln!(out, "- Cache directory: `{}`", result.cache_dir);
    let _ = writeln!(out, "- SQLite version: {}", run.sqlite_version);
    let _ = writeln!(
        out,
        "- Query limit: SQLite instruction limit {} (plan decision P1, which replaces 00.18's 5 s limit)",
        run.query_instruction_limit
    );
    let _ = writeln!(
        out,
        "- Bootstrap: 95% interval over questions × runs, seed {BOOTSTRAP_SEED}, {BOOTSTRAP_RESAMPLES} resamples"
    );
    let _ = writeln!(out, "- Accuracy: `correct` over all replies\n");

    let _ = writeln!(out, "## Results\n");
    out.push_str(
        "| Set | Questions | Replies | correct | wrong | invalid | no_answer | no_answer: cut_off | no_answer: no_sql | Accuracy | Mean accuracy (95% CI) |\n",
    );
    out.push_str("|---|---|---|---|---|---|---|---|---|---|---|\n");
    out.push_str(&row(result, "Overall", |_| true));
    for quadrant in Quadrant::ALL {
        out.push_str(&row(result, quadrant.as_str(), |q| q == quadrant));
    }

    let _ = writeln!(out, "\n## Overridden questions (00.9)\n");
    if result.overrides.is_empty() {
        let _ = writeln!(out, "None.");
    }
    for (question, reason) in &result.overrides {
        let _ = writeln!(out, "- `{question}`: {reason}");
    }

    let _ = writeln!(
        out,
        "\n## Questions whose prompt is written twice (first copy used)\n"
    );
    if result.duplicated_prompts.is_empty() {
        let _ = writeln!(out, "None.");
    }
    for question in &result.duplicated_prompts {
        let _ = writeln!(out, "- `{question}`");
    }

    let _ = writeln!(out, "\n## CSV files not loaded (00.13)\n");
    for stem in &result.unloaded_csv_files {
        let _ = writeln!(out, "- `{stem}.csv`");
    }

    let _ = writeln!(
        out,
        "\n## Columns where an empty field loaded as '' (build decision B1)\n"
    );
    if result.empty_text_columns.is_empty() {
        let _ = writeln!(out, "None.");
    }
    for column in &result.empty_text_columns {
        let _ = writeln!(out, "- `{column}`");
    }

    let _ = writeln!(out, "\n## Replies over the instruction limit (P1)\n");
    let over = result.over_limit();
    if over.is_empty() {
        let _ = writeln!(out, "None.");
    }
    for (question, run) in over {
        let _ = writeln!(out, "- `{question}`, run {run:02}");
    }

    let _ = writeln!(out, "\n## Invalid replies by reason\n");
    let reasons = invalid_by_reason(result);
    let _ = writeln!(
        out,
        "- error: {}\n- write: {}\n- over the instruction limit: {}",
        reasons[0], reasons[1], reasons[2]
    );
    out
}
