<div align="center">

# ontoform

**Ontology as code.** Generate a business ontology from your database schema, review it in pull
requests like any other code, serve it to AI agents over MCP, and *measure* whether it makes them
more accurate.

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![crates.io](https://img.shields.io/crates/v/ontoform)](https://crates.io/crates/ontoform)
![Rust 1.97.1+](https://img.shields.io/badge/rust-1.97.1%2B-dea584?logo=rust)
[![Built on dag-agent](https://img.shields.io/crates/v/dag-agent?label=built%20on%20dag-agent)](https://crates.io/crates/dag-agent)
![MCP](https://img.shields.io/badge/serves-MCP-6e56cf)
[![CI](https://github.com/DKDVE/ontoform/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/DKDVE/ontoform/actions/workflows/ci.yml)

</div>

> [!NOTE]
> **Version 0.1.** `extract`, `check`, `diff`, `export`, `serve` and `eval` work, and the
> [benchmark results](#benchmark-results) are in. 0.x releases may still change the file format.
> ontoform is built spec-first: every feature's what, why and acceptance criteria are written and
> approved before any code. Follow along in [`docs/specs/`](docs/specs/README.md).

---

## Why

AI agents answering business questions from a database guess at what tables and columns mean. An
**ontology**, a map of business concepts, how they relate, and how metrics are defined, removes
much of that guessing:

- Databricks made it the centre of its agent story with
  [Unity Ontology](https://www.databricks.com/blog/introducing-unity-ontology-open-governed-context-layer-enterprise-ai),
  open-sourced in Unity Catalog OSS with RDF/OWL interchange.
- dbt Labs' [2026 benchmark](https://docs.getdbt.com/blog/semantic-layer-vs-text-to-sql-2026)
  found agents more accurate through a modelled semantic layer than writing SQL from the schema
  alone.
- Allemang and Sequeda's [*Ontologies to the rescue*](https://arxiv.org/abs/2405.11706) showed the
  same on the ACME Insurance benchmark.

But hand-building an ontology is slow, and most tools tie it to one platform. ontoform asks a
narrower, testable question:

> **Can an ontology *generated* from the schema close the gap to a hand-built one, and can you
> prove it with numbers anyone can replay?**

## How it works

```mermaid
flowchart LR
    S[("Schema<br/>(DDL)")] --> X["ontoform extract<br/><sub>LLM pipeline, cached</sub>"]
    D["Docs"] --> X
    X --> O["ontology.toml<br/><sub>reviewed in PRs</sub>"]
    O --> C["ontoform check<br/><sub>deterministic</sub>"]
    O --> F["ontoform diff<br/><sub>business-level changes</sub>"]
    O --> E["ontoform export<br/><sub>RDF/OWL + R2RML</sub>"]
    O --> M["ontoform serve<br/><sub>MCP for agents</sub>"]
    O --> V["ontoform eval<br/><sub>accuracy, replayable</sub>"]
```

## Commands

| | Command | What it does |
|---|---|---|
| ✅ | `ontoform extract` | Draft an ontology (concepts, relationships, metrics, rules) as TOML from a schema and docs, using [dag-agent](https://crates.io/crates/dag-agent). Every LLM call is cached, so any draft can be replayed exactly. |
| ✅ | `ontoform check` | Validate the ontology against the schema: unknown columns, missing keys, broken relationships. Deterministic, never calls an LLM, and ready for CI. |
| ✅ | `ontoform diff` | Show what changed between two versions in business terms, for example a metric's filter or a relationship's cardinality, not just changed lines. |
| ✅ | `ontoform export` | Write the ontology as RDF/OWL (Turtle), with an R2RML mapping to the tables. |
| ✅ | `ontoform serve` | Serve the ontology to agents such as Claude over MCP: search concepts, explain metrics, find join paths. |
| ✅ | `ontoform eval` | Measure agent accuracy on the ACME Insurance benchmark three ways, offline from committed recordings. |

A GitHub Action runs `check` and posts the `diff` as a comment on every pull request that
changes the ontology ([Pull request diffs](#pull-request-diffs)).

## Install

```bash
cargo install --locked ontoform
```

`--locked` builds with the dependency versions in the published `Cargo.lock`, the ones the
committed replay caches were recorded with. Prebuilt binaries for x86_64 Linux, macOS (Intel and
Apple silicon) and x86_64 Windows are attached to each
[GitHub Release](https://github.com/DKDVE/ontoform/releases), with a `SHA256SUMS` file to check
them against. That check proves an archive matches the checksums published with it, not who built
it.

The default build includes `extract` and `serve`. For `check`, `diff` and `export` alone, with no
LLM client, MCP server or HTTP stack:

```bash
cargo install --locked ontoform --no-default-features
```

The stripped release binary on x86_64 Linux is 11,314,592 bytes with the default features and
3,543,264 bytes with `--no-default-features` (measured 2026-12-27 at commit `b9d5a4d` with
`scripts/release/measure-size.sh`).

## What an ontology looks like

The file is plain TOML, meant to be read and reviewed by people. This example uses real tables and
columns from the ACME schema; a fuller one is [`examples/acme/ontology.toml`](examples/acme/ontology.toml).

<!-- example:start -->
```toml
format = 1
name = "acme"

[[concepts]]
name = "claim"
table = "Claim"
key = ["Claim_Identifier"]
description = "A request for payment under a policy."

[[concepts.attributes]]
name = "status"
column = "Claim_Status_Code"

[[concepts]]
name = "catastrophe"
table = "Catastrophe"
key = ["Catastrophe_Identifier"]
description = "A single event, such as a storm, behind many claims."

[[relationships]]
name = "claim_catastrophe"
from = "claim"
to = "catastrophe"
cardinality = "many-to-one"
join = [{ from = "Catastrophe_Identifier", to = "Catastrophe_Identifier" }]

[[metrics]]
name = "open_claims"
concept = "claim"
aggregation = "count"
measure = "Claim_Identifier"
filter = "Claim_Close_Date IS NULL"
grain = ["status"]

[[rules]]
name = "closed_after_open"
statement = "A claim closes on or after the day it opens."
predicate = "Claim_Close_Date IS NULL OR Claim_Close_Date >= Claim_Open_Date"
```
<!-- example:end -->

### The format

| Entry | Fields |
|---|---|
| top level | `format = 1` (required), `name` (required), `base_iri`, `description` |
| `[[concepts]]` | `name`, `table` (none makes the concept abstract), `key` (required with a table), `description`, `renamed_from` |
| `[[concepts.attributes]]` | `name`, `column` (a column of the concept's table), `values` (stored value → meaning, e.g. `{ AG = "Agent" }`), `description`, `renamed_from` |
| `[[relationships]]` | `name` (unique among relationships), `from`, `to`, `cardinality` (`one-to-one`, `one-to-many`, `many-to-one`, `many-to-many`), `join` (pairs of `from`/`to` columns; required when both concepts have a table), `description`, `renamed_from` |
| `[[metrics]]` | `name`, `concept`, `aggregation` (`count`, `count-distinct`, `sum`, `avg`, `min`, `max`), `measure` (a column of the concept's table), `filter` (a SQLite expression), `grain` (attribute names), `description`, `renamed_from` |
| `[[rules]]` | `name`, `statement`, `predicate` (a SQLite expression, never evaluated), `description`, `renamed_from` |

Concepts, metrics and rules share one namespace of names; relationships have their own. Unknown
keys are refused. Table and column names match the DDL ignoring ASCII case, as SQLite does. In a
filter or predicate, a double-quoted string is read as a column name, as SQLite does when such a
column exists.

## Checking an ontology

```bash
ontoform check ontology.toml --ddl schema.ddl
```

`check` reads only the ontology and the DDL; it never calls an LLM or the network, so the same
inputs always give the same output. Exit codes: 0 when there is no error, 1 when there is one (or
any warning with `--deny-warnings`), 2 when an input is missing or does not parse, or the command
line is wrong. A file that does not parse is reported on stderr as
`error: <file>:<line>:<column>: <message>`.

`--format json` prints [JSON Lines](https://jsonlines.org/): one object per diagnostic and nothing
else on stdout, with the keys in this order:

| Key | Type | Value |
|---|---|---|
| `code` | string | a code from the table below |
| `severity` | string | `"error"` or `"warning"` |
| `file` | string | the ontology path as given |
| `line` | integer | 1-based line |
| `column` | integer | 1-based column, in characters |
| `message` | string | what is wrong, naming the entries involved |

## Diagnostic codes

`ontoform check` reports each problem as `<file>:<line>:<column>: error[<code>]: <message>` (or
`warning[<code>]`). Code names are stable from 0.1: new codes may be added, existing ones are
never renamed or removed. "Needs DDL" codes are skipped by the schema-free checks that `serve` and
`export` run.

<!-- codes:start -->
| Code | Severity | Needs DDL | Reported when |
|---|---|---|---|
| `unsupported-format-version` | error | no | `format` is not the integer `1` |
| `missing-format-version` | error | no | the file has no `format` key |
| `missing-name` | error | no | the file has no top-level `name`, or it is empty |
| `duplicate-name` | error | no | two concepts, metrics or rules share a name; two relationships share a name; or two attributes of one concept share a name |
| `unknown-concept` | error | no | a relationship's `from`/`to` or a metric's `concept` names no concept |
| `metric-on-abstract-concept` | error | no | a metric's concept has no table |
| `missing-join` | error | no | a relationship whose concepts both have a table has no `join`, or `join = []` |
| `invalid-cardinality` | error | no | `cardinality` is not `one-to-one`, `one-to-many`, `many-to-one` or `many-to-many` |
| `unknown-aggregation` | error | no | `aggregation` is not `count`, `count-distinct`, `sum`, `avg`, `min` or `max` |
| `invalid-filter` | error | no | a metric's `filter` does not parse as one SQLite expression |
| `invalid-predicate` | error | no | a rule's `predicate` does not parse as one SQLite expression |
| `missing-key` | error | no | a concept with a table has no `key`, or `key = []` |
| `unknown-grain` | error | no | a grain entry names no attribute of the metric's concept |
| `invalid-values` | error | no | an attribute's `values` is not a table, is empty, or has an empty key, a meaning that is not a string, or an empty meaning |
| `attribute-without-table` | error | no | a concept without a table has attributes |
| `abstract-concept` | warning | no | a concept has no table |
| `key-without-table` | warning | no | a concept without a table has a `key` |
| `unknown-table` | error | yes | a concept's `table` is not in the DDL |
| `unknown-column` | error | yes | an attribute's `column` is not in its concept's table |
| `unknown-key-column` | error | yes | a `key` column is not in the concept's table |
| `unknown-join-column` | error | yes | a `join` column is not in the table of its side's concept |
| `unknown-measure-column` | error | yes | a metric's `measure` is in no table of the DDL |
| `column-outside-concept` | error | yes | a metric's `measure`, or a column in its `filter`, is in the DDL but not in the concept's table |
| `unknown-sql-table` | error | yes | a filter or predicate names a table that is not in the DDL and is not an alias it defines |
| `unknown-sql-column` | error | yes | a filter or predicate names a column that is in no table it can refer to |
<!-- codes:end -->

## Pull request diffs

`ontoform diff` compares two versions of an ontology and prints what changed in business terms:
a concept renamed, an attribute added, a code's meaning changed, a relationship's cardinality
changed. Run `check` first, so the new version is valid, then `diff`:

```bash
ontoform check ontology.toml --ddl schema.sql
ontoform diff base.toml ontology.toml
```

Entries are matched by name within their kind, and the order of entries and fields in the file is
not a change. A rename is reported only when the renamed entry says so with
`renamed_from = "<old name>"`; without it, a new name is one removal and one addition. `--format
markdown` prints a list ready for a pull request comment, and `--format json` prints JSON Lines,
one object per change, described by [`docs/diff.schema.json`](docs/diff.schema.json). Notes, such
as a `renamed_from` left over from an earlier rename, go to stderr. Exit codes: 0 when nothing
changed, 1 when something did, 2 when a file is missing or does not parse, or a `renamed_from`
names nothing. Like `check`, `diff` never calls an LLM or the network.

The GitHub Action at the root of this repository does both on a pull request: it runs
`ontoform check` with the DDL, fetches the ontology at the pull request's base commit, runs
`ontoform diff`, and posts the diff as one comment that later pushes update. An invalid ontology,
or a `diff` error, fails the run. [`examples/github-action/ontology-diff.yml`](examples/github-action/ontology-diff.yml)
is a workflow to copy. Its inputs are `version`, `ontology` (default `ontology.toml`), `ddl`
(required), `base-ref` (default: the pull request's base commit; required outside a pull
request), `deny-warnings` (default `false`) and `comment` (default `true`).

- On Linux x64, macOS (Intel and Apple silicon) and Windows x64 runners, the Action downloads the
  prebuilt binary of that version from its GitHub Release and checks it against the release's
  `SHA256SUMS`; that proves the archive matches the checksums published with it, not who built
  it. On any other runner, or for a version with no release, it installs with `cargo install
  --locked ontoform --version <version> --no-default-features` and caches the binary. Any other
  download error, or a checksum mismatch, fails the run. `version` defaults to the version of the
  Action's release tag. Pinning the Action by commit SHA requires the `version` input.
- If an `ontoform` that prints exactly that version is already on `PATH`, the Action uses it and
  installs nothing. On GitHub-hosted runners nothing is there before the Action runs; on a
  self-hosted runner, a local build of that version is used as it is.
- On a pull request from a fork, the job's token cannot comment, so the Action posts no comment
  and writes the diff to the job summary instead. The run still fails when `check` fails. Every
  run writes the diff to the job summary.
- The workflow needs `contents: read` and `pull-requests: write`, and nothing else. Do not run it
  on `pull_request_target`, which gives code from a fork a token that can write.

**Known issue in 0.1.0.** The Action fails on Windows runners. The cause is the checksum
comparison in its download script, not the binary: the Windows archive and its `SHA256SUMS`
line are correct. The fix ships in 0.1.1. Until then, run the Action on a Linux or macOS runner.

## The experiment

`ontoform eval` runs the same 44 questions from the
[ACME Insurance benchmark](https://github.com/datadotworld/cwd-benchmark-data) through an agent,
giving it three kinds of context:

| Arm | The agent gets |
|---|---|
| **Schema only** | The 13-table DDL: the baseline |
| **Generated** | The ontology `ontoform extract` produced |
| **Reference** | The benchmark's hand-built OWL ontology and R2RML mapping |

Answers are scored by running the agent's SQL against a read-only SQLite copy of the benchmark
data and comparing results with the gold answers, never by comparing SQL text. Results are
reported overall and per benchmark quadrant, with 95% confidence intervals, including every place
where the generated ontology does *worse*. A difference counts as real only when the intervals
don't overlap, a rule fixed before any recording.

**Every number is replayable.** Each LLM response is recorded in a committed cache, one file per
run, so anyone can re-run the whole evaluation offline, with no API key, and get the same report
byte for byte. Replaying needs a clone of this repository: the benchmark data and the caches are
not in the published crate. From the clone:

<!-- replay-command -->
```bash
cargo run --locked --release --features eval -- eval
```

## Benchmark results

The benchmark has 44 questions, 10–13 per quadrant. The quadrants cross question complexity with
schema complexity: **LQ**/**HQ** = low/high question complexity, **LS**/**HS** = low/high schema
complexity. The block below is copied unchanged from the committed report,
[`bench/results/eval/report.md`](bench/results/eval/report.md), which also lists every difference
between arms with its verdict. These results are for one benchmark and one model.

<!-- results:begin -->
## Shared settings

- Model: `openai:gpt-oss-120b`
- Model name as requested; the provider-reported name is not available in dag-agent 0.1.1 (03.9)
- Temperature: not set (provider default; dag-agent 0.1.1 sends none)
- Runs per question: 5
- SQLite version: 3.55.0
- Query limit: SQLite instruction limit 100000000 (plan decision P1)
- SQLite's pinned "now": 2026-12-22 (build decision B2; plan decision D2)
- Bootstrap: 95% interval over questions × runs, seed 20261222, 10000 resamples
- Accuracy: `correct` over all replies
- Token counts: not returned (dag-agent 0.1.1 records none); context sizes are given in bytes (03.5)

## Arms

| Arm | Cache directory | Recorded | Context bytes | Largest prompt bytes | Token counts | Input SHA-256 |
|---|---|---|---|---|---|---|
| schema | `bench/cache/schema` | 2026-12-22 | 6154 | 6695 | not returned (dag-agent 0.1.1 records none) | `fadce6246c995a8aec742dc3a13221a90a3b332c416495b253194b8e74eb593d` |
| generated | `bench/cache/generated` | 2026-12-25 | 18494 | 19035 | not returned (dag-agent 0.1.1 records none) | `c82a9895c0a03398bc094af50ec53741904cc5b6d1b7d1086d0267fe970d5b98` |
| reference | `bench/cache/reference` | 2026-12-25 | 56493 | 57034 | not returned (dag-agent 0.1.1 records none) | `ab4869ba3d7a1f0b015a15a273e1ca37e0b2ba5e7f288771915d9e53ef2f13fd` |

## Results

### Overall

| Arm | Questions | Replies | correct | wrong | invalid | no_answer | no_answer: cut_off | no_answer: no_sql | Accuracy | Mean accuracy (95% CI) |
|---|---|---|---|---|---|---|---|---|---|---|
| schema | 44 | 220 | 81 | 125 | 8 | 6 | 6 | 0 | 36.8% | 36.8% (24.5% – 49.5%) |
| generated | 44 | 220 | 96 | 81 | 25 | 18 | 18 | 0 | 43.6% | 43.6% (31.4% – 56.4%) |
| reference | 44 | 220 | 86 | 30 | 89 | 15 | 15 | 0 | 39.1% | 39.1% (28.6% – 50.5%) |

### LQLS

| Arm | Questions | Replies | correct | wrong | invalid | no_answer | no_answer: cut_off | no_answer: no_sql | Accuracy | Mean accuracy (95% CI) |
|---|---|---|---|---|---|---|---|---|---|---|
| schema | 13 | 65 | 36 | 28 | 1 | 0 | 0 | 0 | 55.4% | 55.4% (33.8% – 75.4%) |
| generated | 13 | 65 | 31 | 28 | 6 | 0 | 0 | 0 | 47.7% | 47.7% (24.6% – 70.8%) |
| reference | 13 | 65 | 36 | 7 | 22 | 0 | 0 | 0 | 55.4% | 55.4% (36.9% – 73.8%) |

### HQLS

| Arm | Questions | Replies | correct | wrong | invalid | no_answer | no_answer: cut_off | no_answer: no_sql | Accuracy | Mean accuracy (95% CI) |
|---|---|---|---|---|---|---|---|---|---|---|
| schema | 11 | 55 | 25 | 30 | 0 | 0 | 0 | 0 | 45.5% | 45.5% (18.2% – 72.7%) |
| generated | 11 | 55 | 39 | 14 | 2 | 0 | 0 | 0 | 70.9% | 70.9% (45.5% – 92.7%) |
| reference | 11 | 55 | 30 | 9 | 16 | 0 | 0 | 0 | 54.5% | 54.5% (30.9% – 78.2%) |

### LQHS

| Arm | Questions | Replies | correct | wrong | invalid | no_answer | no_answer: cut_off | no_answer: no_sql | Accuracy | Mean accuracy (95% CI) |
|---|---|---|---|---|---|---|---|---|---|---|
| schema | 10 | 50 | 2 | 42 | 1 | 5 | 5 | 0 | 4.0% | 4.0% (0.0% – 14.0%) |
| generated | 10 | 50 | 12 | 22 | 7 | 9 | 9 | 0 | 24.0% | 24.0% (6.0% – 44.0%) |
| reference | 10 | 50 | 9 | 13 | 19 | 9 | 9 | 0 | 18.0% | 18.0% (4.0% – 36.0%) |

### HQHS

| Arm | Questions | Replies | correct | wrong | invalid | no_answer | no_answer: cut_off | no_answer: no_sql | Accuracy | Mean accuracy (95% CI) |
|---|---|---|---|---|---|---|---|---|---|---|
| schema | 10 | 50 | 18 | 25 | 6 | 1 | 1 | 0 | 36.0% | 36.0% (12.0% – 62.0%) |
| generated | 10 | 50 | 14 | 17 | 10 | 9 | 9 | 0 | 28.0% | 28.0% (6.0% – 52.0%) |
| reference | 10 | 50 | 11 | 1 | 32 | 6 | 6 | 0 | 22.0% | 22.0% (6.0% – 40.0%) |

<!-- results:end -->

## Reading the results

**What this shows.** The generated ontology scored 6.8 points higher than the schema alone. It
gained most where meaning matters: high-complexity questions on the simple tables (+25.5 points)
and simple questions on the complex tables (+20.0 points, from 4% to 24%). The baseline's main
failure there was guessing role names like `'Agent'` where the data stores codes like `AG`;
the generated ontology carries `AG = "Agent"`.

**What it doesn't show.**
- **No difference is real yet.** All 15 differences between arms have overlapping intervals.
  With 10 to 13 questions per quadrant, only very large effects can show.
- **The generated ontology did worse in two quadrants:** −7.7 points on simple questions over
  simple tables, and −8.0 on complex questions over complex tables.
- **The reference arm is not an upper bound.** The benchmark's published R2RML mapping describes
  its hosted database, not the SQLite copy queried here: every table name carries a prefix, and
  some mapped tables and columns don't exist in the copy. 89 of its 220 SQL replies failed to
  run. See the [diagnosis](bench/results/eval/diagnosis.md). The fair comparison is generated
  against schema.
- **39 of 660 replies hit the 2,048-token output limit,** more often with longer contexts
  (schema 6, generated 18, reference 15).
- **The model the provider actually served isn't recorded,** the schema arm was recorded three
  days before the others, and the model may have seen this public benchmark in training.
- **The benchmark is public:** the model may have seen the public ACME ontology in training, not
  only the questions, and that could help the reference arm most.
- **The generated ontology isn't blind.** It was built with sampled values from two code columns,
  and some of `extract`'s quality rules were added after seeing its first draft, before any
  evaluation. The report states both.

Next: a schema-plus-ontology arm, a reference mapping that fits the SQLite copy, and a test of the
output-token limit ([08–10](docs/specs/README.md)).

## Principles

- **Reproducible:** every LLM call goes through a replay cache, so the same inputs and the same
  cache always give the same output.
- **Lightweight:** a single Rust binary, with no Python, JVM or database server to install.
- **Honest numbers:** every result names its model, date, run count and cache file, or it isn't
  reported.
- **Open formats:** TOML for people, RDF/OWL and R2RML for interoperability, MCP for agents.

## Roadmap

| | Item | Spec |
|---|---|---|
| ✅ | ACME harness and schema-only baseline | [00](docs/specs/00-acme-harness.md) |
| ✅ | Ontology model (TOML) and `check` | [01](docs/specs/01-ontology-model-check.md) |
| ✅ | `extract` via dag-agent | [02](docs/specs/02-extract.md) |
| ✅ | `eval`: baseline vs. generated vs. reference | [03](docs/specs/03-eval.md) |
| ✅ | `serve` over MCP | [04](docs/specs/04-serve-mcp.md) |
| ✅ | `export` to RDF/OWL | [05](docs/specs/05-export-turtle.md) |
| ✅ | `diff` and a GitHub Action | [06](docs/specs/06-diff-github-action.md) |
| 🔜 | Publish 0.1 | [07](docs/specs/07-publish-0-1.md) |
| 🔜 | Schema plus ontology arm | [backlog](docs/specs/BACKLOG.md) |
| 🔜 | Reference arm mapped to the SQLite copy | [backlog](docs/specs/BACKLOG.md) |
| 🔜 | Output-token limit | [backlog](docs/specs/BACKLOG.md) |
| 🔜 | Eval cache hygiene | [backlog](docs/specs/BACKLOG.md) |

## How it's built

ontoform is developed spec-first with Claude Code, using the same workflow as
[dag-agent](https://github.com/DKDVE/dag-agent): each item moves from *what and why*, to a
reviewed plan, to test-first code, with a person approving every stage. The specs, decisions and
review history are all in [`docs/specs/`](docs/specs/README.md).

## License

ontoform is MIT-licensed; see [LICENSE](LICENSE). The ACME Insurance benchmark is
[datadotworld/cwd-benchmark-data](https://github.com/datadotworld/cwd-benchmark-data), vendored
under `bench/acme/` from commit `0b75eb62eaf7ea315a863cd7611ebc908149f7e0`; it keeps its own
Apache-2.0 licence and notice.
