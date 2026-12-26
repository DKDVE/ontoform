//! Spec 04, AC6: time of the in-process tool handler (no stdio round trip) on the ACME example.
//!
//! Builds the index once, then makes 1,000 `call_tool` calls cycling through the AC2 tool
//! requests in `tests/fixtures/serve/golden/`, and prints p50, p99 and max. A benchmark does not
//! fail a build: a person compares the p99 with 5 ms when recording it in the spec. Run with
//! `cargo bench --bench serve`.

use std::path::Path;
use std::time::{Duration, Instant};

use ontoform::check::{check_without_schema, exit_code, load_ontology};
use ontoform::ontology::Parsed;
use ontoform::serve::{call_tool, Index};
use serde_json::{Map, Value};

/// How many calls the percentiles are taken over (AC6).
const CALLS: usize = 1_000;

fn main() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let file = root.join("examples/acme/ontology.toml");
    let (source, parsed) = load_ontology(&file).map_err(|e| e.to_string())?;
    if exit_code(&check_without_schema(&parsed), false) != 0 {
        return Err("the ACME example has error diagnostics".into());
    }
    let Parsed::Supported(ontology) = parsed else {
        return Err("the ACME example is not format 1".into());
    };
    let index = Index::new(ontology, source, "ontology.toml".into());

    let requests = tool_requests(&root.join("tests/fixtures/serve/golden"))?;
    let mut times: Vec<Duration> = Vec::with_capacity(CALLS);
    for (name, arguments) in requests.iter().cycle().take(CALLS) {
        let start = Instant::now();
        let output = call_tool(&index, name, arguments).map_err(|e| e.to_string())?;
        times.push(start.elapsed());
        if output.is_error {
            return Err(format!("{name}: {}", output.text));
        }
    }
    times.sort();
    let us = |d: Duration| d.as_secs_f64() * 1e6;
    // Nearest-rank percentiles.
    let rank = |p: usize| times[(CALLS * p).div_ceil(100) - 1];
    println!(
        "serve tools on the ACME example: {CALLS} calls over {} requests; \
         p50 {:.1} µs, p99 {:.1} µs, max {:.1} µs",
        requests.len(),
        us(rank(50)),
        us(rank(99)),
        us(times[CALLS - 1])
    );
    Ok(())
}

/// One tool call: the tool's name and its arguments.
type ToolRequest = (String, Map<String, Value>);

/// The `(tool, arguments)` of every `tools/call` golden request, sorted by file name.
fn tool_requests(dir: &Path) -> Result<Vec<ToolRequest>, String> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|p| p.to_string_lossy().ends_with(".request.json"))
        .collect();
    files.sort();
    let mut requests = Vec::new();
    for path in files {
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let request: Value =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        if request["method"] != "tools/call" {
            continue;
        }
        let name = request["params"]["name"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let arguments = match &request["params"]["arguments"] {
            Value::Object(map) => map.clone(),
            _ => Map::new(),
        };
        requests.push((name, arguments));
    }
    if requests.is_empty() {
        return Err(format!("no tools/call requests in {}", dir.display()));
    }
    Ok(requests)
}
