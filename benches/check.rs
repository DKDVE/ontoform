//! Spec 01, AC10: wall-clock time of `ontoform check` on the ACME example with its DDL.
//!
//! Runs the release binary 20 times as a CI user would, start-up included, and prints the
//! median and every time, sorted. A benchmark does not fail a build: a person compares the
//! median with 100 ms when recording it in the spec. Run with `cargo bench --bench check`.

use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

/// How many runs the median is taken over (AC10).
const RUNS: usize = 20;

fn main() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut times: Vec<Duration> = Vec::with_capacity(RUNS);
    for run in 1..=RUNS {
        let start = Instant::now();
        let status = Command::new(env!("CARGO_BIN_EXE_ontoform"))
            .args([
                "check",
                "examples/acme/ontology.toml",
                "--ddl",
                "bench/acme/DDL/ACME_small.ddl",
            ])
            .current_dir(root)
            .stdout(std::process::Stdio::null())
            .status()
            .map_err(|e| format!("run {run}: {e}"))?;
        times.push(start.elapsed());
        if !status.success() {
            return Err(format!("run {run}: check exited with {status}"));
        }
    }
    times.sort();
    let ms = |d: &Duration| d.as_secs_f64() * 1000.0;
    // With an even count the median is the mean of the two middle runs.
    let median = (ms(&times[RUNS / 2 - 1]) + ms(&times[RUNS / 2])) / 2.0;
    println!("check on the ACME example: median {median:.2} ms over {RUNS} runs");
    let all: Vec<String> = times.iter().map(|t| format!("{:.2}", ms(t))).collect();
    println!("sorted (ms): {}", all.join(", "));
    Ok(())
}
