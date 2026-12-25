# 03 — `eval`: baseline, generated and reference ontologies

**Status:** Ready to merge
**Backlog item:** 03 · **Depends on:** 00, 01, 02

Sources cited below. A `path:line` without a prefix is in this repository, on the item 00
branch (`feat/00-acme-harness`); every other one points to one of:
- `ACME:` [datadotworld/cwd-benchmark-data](https://github.com/datadotworld/cwd-benchmark-data)
  at commit `0b75eb62eaf7ea315a863cd7611ebc908149f7e0`, paths relative to its root.
- `dag-agent:` the published crate dag-agent 0.1.1, paths relative to its root. The local
  checkout `~/dag-agent` at tag `v0.1.1` has the same `src/`.
- Specs in this directory: `00-acme-harness.md`, `02-extract.md`.

## What

A person runs `ontoform eval` and gets one report that answers the project's question: on the ACME
Insurance benchmark, how accurate is the same model when its prompt holds (a) the DDL only, (b)
the ontology that `ontoform extract` generated, or (c) the benchmark's hand-built reference
ontology with its R2RML mapping. The three arms use the same questions, scoring, model, run count
and prompt channel; only the context differs. The report gives mean accuracy with 95% confidence
intervals overall and per complexity quadrant for each arm, each arm's context size, and the
model, temperature, date, run count and cache files, as a Markdown table and as JSON. It also
states whether the generated ontology was built with sampled data values (03.11). It replays from
the committed caches with no API key and no network.

## Why

- **Problem:** item 00 gives a baseline and item 02 a generated ontology, but nothing yet says
  whether the ontology changes accuracy. The project's goals ask for honest numbers; a single
  favourable figure without the baseline and the hand-built reference next to it would not be
  one. The reference arm also tells a reader how much of the gap between "schema only" and "a
  good ontology" the generated one closes.
- **Who hits it:** benchmark reader, anyone deciding whether to adopt ontoform, the README
  (item 07 publishes these numbers).
- **Cost of not doing it:** the project ships without evidence for its main claim.

What the reference arm has to work with:
- The reference ontology is OWL in Turtle (`ACME:ACME_Insurance/ontology/insurance.ttl:13`)
  with classes such as `in:Policy` (line 282) and properties such as `in:hasPolicy` (line 68).
  It does not name tables or columns; that link is the R2RML mapping
  (`ACME:ACME_Insurance/data/data.world_P&C_Insurance_Ontology_V1.r2rml:16`, `:21`), which is why
  the reference arm gets both (X3).
- It has one comment for the whole ontology (`insurance.ttl:309`) and no metrics. Questions
  state some metrics in prose instead, for example total loss as a sum of four amounts
  (`ACME:ACME_Insurance/investigation/acme-benchmark.ttl:14`).

## Decisions

Cross-cutting decisions, recorded identically in every spec they affect:

- **X1 — Distinct runs.** One cache file per run: `bench/cache/<arm>/<question-id>/run-NN.jsonl`.
  Each run is a separate live call; a replay reads each file on its own. Prompts contain no run
  number and no temperature. The provider's temperature setting is recorded with the results.
- **X3 — No silent truncation.** ontoform builds each arm's context itself through dag-agent's
  library API (not dag-agent's document input), every arm gets its context through the same
  channel (the prompt), and `eval` fails with an error naming the arm if a context exceeds the
  configured limit. The reference arm gets `insurance.ttl` plus the benchmark's R2RML mapping.

Decisions for this item (2026-12-22):

- **03.1 — Reference arm.** `insurance.ttl` plus the R2RML mapping, as text (X3).
- **03.2 — Channel.** Every arm gets its context in the prompt (X3). MCP is not an eval arm in
  0.1.
- **03.3 — Statistics.** The report gives mean accuracy per arm with a 95% bootstrap confidence
  interval over questions × runs. A difference between arms is called real only if their
  intervals do not overlap. The report states that the benchmark is small. Corrected on
  2026-12-22: the benchmark has 44 questions in four quadrants (13, 11, 10, 10); the earlier
  "11" came from dbt Labs' subset. All 44 are used.
- **03.4 — Formats.** A Markdown table and JSON.
- **03.5 — Context size.** The report always gives each arm's context size in bytes; token counts
  only if the provider returns them; nothing is estimated silently.
- **03.6 — No reviewed arm.** An arm with the generated ontology after human review is a non-goal
  for 0.1 and is listed as a follow-up.

Further decisions for this item (2026-12-22, second round):

- **03.7 — Runs and reporting.** 5 runs per question per arm by default, configurable. The report
  gives accuracy overall and per quadrant, each with a 95% bootstrap interval.

Further decisions for this item (2026-12-22, third round), shared with item 00:

- **03.8 — Context limit.** 64 KiB (65,536 bytes) per arm context by default, configurable;
  exceeding it fails `eval` with an error naming the arm (X3; item 00, Decision 00.15).
- **03.9 — Requested model name only.** As in item 00 (Decision 00.17), the report records the
  requested model name and states that the provider-reported name is not available in 0.1.
- **03.10 — Failed calls.** As in item 00 (Decision 00.18), a failed LLM call is not scored:
  `eval` stops with an error, and re-running resumes from the cache.

Further decisions for this item (2026-12-22, fourth round: code values):

- **03.11 — Sampled values in the report.** The report states whether the generated ontology
  was built with `--sample-values` and, if it was, which columns it sampled, both read from the
  draft's header (item 02, Decision 02.18). Reason: sampled values give the generated arm data
  the schema arm never sees, so a reader must know whether its numbers include it.

## Effect on the three goals

| Goal | Effect (+ / 0 / −) | Reason |
|---|---|---|
| Reproducible | + | All three arms replay from committed per-run cache files (X1); the report is byte-identical on replay, because its date is the date recorded with the live run, not the date of the replay. |
| Lightweight | − (small) | Adds the bootstrap computation and report writers; the reference arm reads `insurance.ttl` and the R2RML mapping as text, so no RDF parser is needed (03.1). Three arms × 44 questions × 5 runs is 660 cache files (03.7), within item 00's 10 MB limit. Contained by putting `eval` behind the same off-by-default Cargo feature, `eval`, as item 00's harness (`Cargo.toml:62-70`). |
| Honest numbers | + | Puts the generated arm between a floor (DDL only) and a reference, reports every arm and quadrant with confidence intervals and context sizes, and calls a difference real only when intervals do not overlap (03.3). States whether the generated ontology saw sampled data (03.11). Decisions 02.17 to 02.22 were made after the schema arm's LQHS diagnosis, so the generated arm's design saw a diagnosis that summarises the LQHS questions and compares replies with their gold results; `extract` itself never reads the questions or gold SQL (item 02, Decision 02.2); the report says so in AC9's paragraph. Item 02's Decisions 02.23 to 02.25 and 02.27 to 02.30 were added after seeing the first recorded ACME draft, before any `eval` of the generated arm (02.26); AC9's paragraph says so too (added 2026-12-25). (Note, 2026-12-25, with the person's authorisation: this read "02.27 to 02.29"; 02.30 was added to match AC9.) |

## Non-goals

- No new benchmark or questions beyond ACME.
- No comparison of models: one model per recorded report.
- No tuning of the generated ontology against the benchmark questions (that would be fitting to
  the test set).
- No MCP arm in 0.1 (03.2); this item does not depend on item 04.
- No "reviewed ontology" arm in 0.1 (03.6); it is a follow-up.
- No comparison of the generated arm with and without sampled values in 0.1: the committed
  draft uses `--sample-values` (item 02, Decision 02.21); the comparison is a possible later
  item.
- No token estimates (03.5).

## Acceptance criteria

- [x] AC1 — `ontoform eval` runs three arms — `schema`, `generated`, `reference` — over the same
  44 questions with the same model, prompt template (apart from the context section), scoring,
  run count and channel (the prompt); the test fails if any of these differ between arms in the
  recorded run configuration. (checked by: `tests/eval.rs::arms_differ_only_in_context`)
- [x] AC2 — A replay of the committed caches with no API key set and an inner executor that fails
  on any call prints Markdown and JSON reports byte-identical to the committed expected reports.
  (checked by: `tests/eval.rs::reports_replay_offline`)
- [x] AC3 — Each report states, per arm, overall and per quadrant: questions and the `correct`,
  `wrong`, `invalid` and `no_answer` counts (item 00, Decision 00.11), mean accuracy and its 95% bootstrap confidence interval over
  questions × runs; each arm's context size in bytes, and token counts only where the provider
  returned them; plus the exact model version, the provider's temperature setting, the date or
  date range of each arm's live runs (from the cache entries' `ts`,
  `dag-agent:src/replay/mod.rs:50`), the number of runs (default 5, 03.7), each arm's cache
  directory, and the statement that the model name is the requested one (03.9). A report missing any of these fails the test. (checked by: `tests/eval.rs::report_has_required_fields`)
- [x] AC4 — The bootstrap is deterministic: it uses a fixed, recorded seed, and the same caches
  give the same intervals on every replay. A difference is labelled "real" in the report only when
  the two intervals do not overlap, as a test on constructed inputs shows for both cases.
  (checked by: `tests/eval.rs::bootstrap_and_real_difference_rule`)
- [x] AC5 — The `schema` arm is item 00's run: same cache files under `bench/cache/schema/`, node
  IDs and prompt template, so its numbers equal item 00's baseline. If a person decides the
  template must change, item 00's baseline is re-recorded first and this criterion compares
  against that recording. (checked by: `tests/eval.rs::schema_arm_matches_baseline`)
- [x] AC6 — The `generated` arm's input is the committed file `bench/generated/acme-ontology.toml`,
  a byte-for-byte copy of a draft from item 02, header included, kept separate from item 02's AC1
  expected-draft fixture, not a
  fresh `extract` run; its SHA-256 is in the report and it passes `ontoform check`. The test
  checks that the report's SHA-256 equals the file's, that the file passes `check`, and that the
  arm replays from `bench/cache/generated/` without reading item 02's fixture. A new ontoform
  release does not change that file, so the arm's caches keep replaying; the file changes only
  when a person commits a new draft, and the `generated` arm is then re-recorded in the same
  commit (item 02 puts the ontoform version in the draft's header, Decision 02.7, so a fresh
  draft would change every prompt and cache key).
  (checked by: `tests/eval.rs::generated_arm_uses_checked_draft`)
- [x] AC7 — The `reference` arm's context contains the full text of `bench/acme/`'s
  `insurance.ttl` and R2RML mapping, byte for byte, with nothing cut, and the full reference
  prompt fits within the default limit of 65,536 bytes (03.8).
  (checked by: `tests/eval.rs::reference_context_is_complete`)
- [x] AC8 — A context longer than the configured limit (default 65,536 bytes, 03.8) fails `eval`
  before any call, with exit code 2 and an error that names the arm (X3). (checked by: `tests/eval.rs::oversized_context_fails`)
- [x] AC9 — The report includes a fixed paragraph that says the benchmark is small (44 questions,
  10–13 per quadrant), that the model may have seen the public ACME ontology in training, and that
  the ACME draft was made from the DDL alone, or from the DDL and sampled values when its header
  says `--sample-values` was used (03.11), and that Decisions 02.17 to 02.22 were designed after
  the schema arm's LQHS diagnosis of 2026-12-22, which summarises the LQHS questions and compares
  replies with their gold results; `extract` itself never reads the questions or gold SQL (item 02,
  Decision 02.2). Added 2026-12-25 at the person's request: the paragraph also says that item 02's
  Decisions 02.23 to 02.25 and 02.27 to 02.30 (descriptions required, value meanings that differ
  from their codes, a meaning for every sampled code, an attribute for every sampled column) were
  added after seeing the first recorded ACME draft and before any `eval` of the generated arm
  (item 02, Decision 02.26; 02.30 added to this sentence 2026-12-25 with the person's
  authorisation).
  (checked by: `tests/eval.rs::report_states_limits`)
- [x] AC10 — Every model call goes through dag-agent's `ResponseCache`: with an inner executor
  that fails on any call, a full replay of the committed caches still succeeds.
  (checked by: `tests/eval.rs::no_call_bypasses_cache`)
- [x] AC11 — The first recorded results are copied into the Results table below by a person from
  a live run, whatever they show. (checked by: `tests/eval.rs::spec_results_match_replay`, which
  compares that table with the report replayed in AC2)
- [x] AC12 — `eval` refuses an alias model string with exit code 2 before any call, by the same
  rule as item 00 (AC9). (checked by: `tests/eval.rs::refuses_alias_model`)
- [x] AC13 — A failed LLM call is not scored: `eval` stops with an error naming the arm, question
  and run, writes no report, and a second run with the provider reachable calls it only for runs
  missing from `bench/cache/<arm>/` (03.10).
  (checked by: `tests/eval.rs::failed_call_stops_and_resumes`)
- [x] AC14 — The report states whether `bench/generated/acme-ontology.toml` was built with
  `--sample-values` and lists the sampled columns exactly as its header gives them (03.11); the
  test checks both a header with sampling and one without. A header without the sampling line
  (a draft from before item 02's Decision 02.18) is refused with exit code 2 before any call, in
  any run that includes the `generated` arm; `eval --arm schema` never reads that file.
  (checked by: `tests/eval.rs::report_states_sampled_values`)

### Results

| Arm | Model | Temperature | Date | Runs | Cache | Context bytes | Overall (95% CI) | LQLS | HQLS | LQHS | HQHS |
|---|---|---|---|---|---|---|---|---|---|---|---|
| schema | `openai:gpt-oss-120b` | not set (provider default; dag-agent 0.1.1 sends none) | 2026-12-22 | 5 | `bench/cache/schema/` | 6154 | 36.8% (24.5% – 49.5%) | 55.4% (33.8% – 75.4%) | 45.5% (18.2% – 72.7%) | 4.0% (0.0% – 14.0%) | 36.0% (12.0% – 62.0%) |
| generated | `openai:gpt-oss-120b` | not set (provider default; dag-agent 0.1.1 sends none) | 2026-12-25 | 5 | `bench/cache/generated/` | 18494 | 43.6% (31.4% – 56.4%) | 47.7% (24.6% – 70.8%) | 70.9% (45.5% – 92.7%) | 24.0% (6.0% – 44.0%) | 28.0% (6.0% – 52.0%) |
| reference | `openai:gpt-oss-120b` | not set (provider default; dag-agent 0.1.1 sends none) | 2026-12-25 | 5 | `bench/cache/reference/` | 56493 | 39.1% (28.6% – 50.5%) | 55.4% (36.9% – 73.8%) | 54.5% (30.9% – 78.2%) | 18.0% (4.0% – 36.0%) | 22.0% (6.0% – 40.0%) |

Next to the `generated` row, the person records whether its draft was built with
`--sample-values` and which columns it sampled, as the report states them (03.11).

generated: built with --sample-values (threshold 50; columns Policy_Amount.Amount_Type_Code, Agreement_Party_Role.Party_Role_Code), as the report states (03.11).

**Reading the results (2026-12-25).** Added with the person's authorisation, after the
diagnosis in [`bench/results/eval/diagnosis.md`](../../bench/results/eval/diagnosis.md).

The `reference` arm's R2RML mapping describes the benchmark's hosted database, not the SQLite
copy the harness queries:
- every table it names carries the `myinsurancecompany.omg-pc-database.` prefix;
- 17 of its 39 queries use tables outside the copy's 13;
- 12 of the column names it maps exist in no table of the copy.

So the `reference` score measures an ontology mapped to a different database, not a hand-built
upper bound. The fair comparison is `generated` against `schema`.

All three arms share a 2048-token output limit, which 39 of the 660 replies hit (schema 6,
generated 18, reference 15).

## Constraints from CLAUDE.md

- **Every LLM call goes through `ResponseCache`** (AC10). The cache key hashes node ID, input,
  model, preamble and `max_tokens` (`dag-agent:src/replay/mod.rs:236`), so a model change
  invalidates all three arms' caches, so committed caches keep replaying only while
  node IDs and prompt templates stay the same; AC5 ties the `schema` arm to item 00's caches for
  this reason.
- **`check` never calls an LLM:** AC6 runs `check` on the generated draft; it stays free of
  network and model calls (item 01 AC5).
- **Every benchmark number names model, date, run count and cache file** (AC3, AC11), plus the
  temperature setting (X1).
- **Report results as they are, including where the generated ontology does worse** (AC11: the
  results go in whatever they show; AC3: no arm or quadrant is left out; AC4: no difference is
  called real when intervals overlap).

## Risks and catches

- **Context sizes differ a lot.** Measured with `wc -c` on 2026-12-22: the DDL is 6,154 bytes,
  while the reference arm's `insurance.ttl` (12,563 bytes) plus R2RML mapping (43,876 bytes) is
  56,439 bytes, about nine times as much. A longer context costs more and may change accuracy on
  its own; AC3 reports the sizes so readers can see this. The 65,536-byte default (03.8) leaves
  9,097 bytes for the reference arm's prompt template, which AC7 checks.
- **Silent truncation is avoided only by construction.** dag-agent cuts a source document at
  8,000 characters and adds only a note (`dag-agent:src/nodes/llm.rs:29`, `:370`). X3 keeps every
  context in the prompt, and AC7 checks that the reference context is complete.
- **Overlap is a conservative rule.** Two 95% intervals can overlap while the difference is still
  significant, so 03.3 will miss some real differences; it will rarely call a noise difference
  real.
- **Questions, not runs, limit the interval.** Five runs of the same question are not five
  independent questions; the bootstrap over questions × runs must resample in a way that does not
  treat them as independent (Open question 1).
- **Training-data leakage.** The benchmark repository has been public since 2023-10-12 (the
  `created_at` field of the GitHub API); the model may know the benchmark and its ontology. AC9
  states this; nothing in this item can remove it.

## Open questions

1. (plan stage) How the bootstrap resamples questions × runs (for example questions first, then
   runs within each question), the number of resamples, and the seed.

## How

Plan written 2026-12-25. `path:line` citations without a prefix are to `main` at `1d55b1d`
(item 02 merged), not to the item 00 branch named in the header; `dag-agent:` citations are to
dag-agent 0.1.1 as in the header.

### Answer to the plan-stage question

1. **Bootstrap (Open question 1).** Item 00's function, unchanged: `bootstrap_ci`
   (`src/bench/stats.rs:52`) draws the questions with replacement, then each drawn question's runs
   with replacement, 10,000 resamples, seed `20261222` (`src/bench/stats.rs:5`), and takes the
   250th and 9,751st sorted resample means. So runs of one question are never treated as
   independent questions, and the `schema` arm's intervals equal item 00's (AC5). The same call,
   with the same seed, is made for every arm and every set (overall, each quadrant), so each
   interval depends only on that arm's and set's replies.

### Plan decisions

None changes an acceptance criterion; each settles how one is met. Proposed with the plan; the
person settled D1, D2 and D5 on 2026-12-25 (see "Decisions of the person" below), and D1 is
written here as settled.

- **D1 — What each arm's `context` holds.** The node spec, preamble and `inputs` are item 00's
  (`src/bench/prompt.rs:23`, `node_spec` at `:51`); only the value of the `context` input differs:
  - `schema`: the DDL text, as today (`src/bench/run.rs:442`).
  - `generated`: the draft `bench/generated/acme-ontology.toml` without its header, and nothing
    else (person, 2026-12-25). The What lists "the ontology that `ontoform extract` generated"
    as the arm's context. The committed draft maps all 13 DDL tables (13 `table =` lines) and all
    65 DDL columns (65 `column =` lines), so the model sees every name it can query; it does not
    see the DDL's column types, `NOT NULL` or key constraints, which only the `schema` arm gets.
    The DDL is not added; an arm with the DDL and the ontology together is backlog item 08.
    **Header stripping.** The header describes how the file was made, not the domain, so it is
    removed before the text goes into the prompt, by one function, `strip_draft_header(&str) ->
    &str` in `src/bench/arms.rs`: it removes the leading run of lines that start with `#` (the
    header, item 02's five lines: the title line, `# ontoform-version:`, `# model:`,
    `# cache-sha256:`, `# sample-values:`), then at most one following empty line (a line that
    is `\n` or `\r\n`), and returns
    the rest of the file byte for byte (no trimming, line endings kept). A `#` comment later in
    the file, such as `# TODO: choose a key` (02.15), is part of the body and is kept. The
    sampling line is read from the header before it is stripped (AC14). The report's SHA-256
    (AC6) is still of the whole file, header included.
  - `reference`: `### Reference ontology (Turtle)\n\n` + `bench/acme/ontology/insurance.ttl` +
    `\n\n### R2RML mapping\n\n` + `bench/acme/data/data.world_P&C_Insurance_Ontology_V1.r2rml`, both read as bytes and checked as UTF-8, nothing trimmed. The
    labels name no path, so the prompt does not depend on where `bench/` is.
  The preamble already says "the `context` section describes the database", which holds for all
  three, so its hash, and therefore the `schema` arm's cache keys, stay unchanged (AC5).
- **D2 — One configuration for all arms.** Each arm keeps its own `run.toml` in its cache
  directory (item 00's format, `src/bench/run.rs:130`). When no arm has a `run.toml`, one
  `RunToml` is resolved from the flags once and shared by every arm recorded in that run, so all
  get the same `clock`. An arm recorded afresh while another
  arm's `run.toml` exists copies `model`, `runs`, `query_instruction_limit` and `clock` from it;
  `--model`, `--runs` or `--query-instruction-limit` that differ are refused with exit code 2, as
  on a resume. If two existing `run.toml` files disagree on any of `model`, `runs`, `node_id`,
  `preamble_hash`, `max_tokens`, `query_instruction_limit`, `sqlite_version`, `clock` or
  `temperature`, every `eval` run that includes either arm is refused with exit code 2 naming both
  files and the field. Copying `clock` means SQLite's pinned "now" (item 00, build decision B2) is
  the `schema` arm's recording date, `2026-12-22`, for all three arms, so "same scoring" (AC1)
  includes the same "now". The report's dates (AC3) are still each arm's own `ts` dates.
- **D3 — The arm's input is pinned.** `RunToml` gains an optional `input_sha256`, written for
  `generated` and `reference`, omitted for `schema` so its committed `run.toml` is unchanged. For
  `generated` it is the SHA-256 of the whole draft file, header included (the same value the
  report prints, AC6), so a header-only edit is refused too, although it would not change the
  stripped context; for `reference` it is the SHA-256 of the built context. On replay or resume, a different hash is refused with
  exit code 2 ("the arm's input changed; re-record it", naming the arm) instead of surfacing as
  220 cache misses. A `generated` or `reference` `run.toml` without `input_sha256` counts as a
  mismatch, so an old or hand-edited file cannot skip the pin. This is how AC6's "the file changes only when a person commits a new draft,
  and the arm is re-recorded in the same commit" is enforced.
- **D4 — Which draft.** `bench/generated/acme-ontology.toml` is a byte copy of
  `tests/fixtures/extract/acme/expected.toml` at `1d55b1d` (18,820 bytes, `wc -c`, 2026-12-25; recorded with
  `openai:gpt-oss-120b`, `--sample-values`, columns `Policy_Amount.Amount_Type_Code,
  Agreement_Party_Role.Party_Role_Code`). It passes `ontoform check --ddl
  bench/acme/DDL/ACME_small.ddl` with exit code 0 and no diagnostics (run 2026-12-25). The gate
  is `check`'s exit code without `--deny-warnings`, so a later draft with warnings only still
  passes, as AC6's "passes `ontoform check`" says. A
  `bench/generated/README.md` names its source commit. Nothing reads item 02's fixture at run
  time.
- **D5 — Report selection.** `ontoform eval` with no `--arm` runs all three arms and prints the
  comparison report. `--arm generated` or `--arm reference` runs that arm and prints the same
  comparison report over that one arm (the Differences section then reads "one arm, no
  comparison"). Only `--arm schema` with Markdown prints item 00's per-arm report
  (`src/bench/report.rs:77`), unchanged and byte-identical to `bench/results/schema/report.md`;
  that output is held to item 00's AC6 and this spec's AC5, not to AC3. `--format json` always
  prints the comparison JSON (`render_eval_json`), over all three arms or over the one `--arm`
  names; there is no per-arm JSON form. The draft is read only when the `generated` arm runs
  (AC14). Only two pieces depend on the draft: the sampling statement (section 5) and the one
  slot in AC9's paragraph that says what the draft was made from. A comparison report without
  the `generated` arm (`--arm reference`, or `--arm schema --format json`) has, in both places,
  the fixed sentence "This report has no `generated` arm; the generated draft was not read." The
  rest of AC9's paragraph is fixed text and is in every comparison report unchanged: benchmark
  size, training-data leakage, the 02.17–02.22 diagnosis sentence and the 02.23–02.25 /
  02.27–02.30 sentence. Every AC3 field is in every comparison report. Committed expected reports: `bench/results/eval/report.md` and
  `bench/results/eval/report.json`.
- **D6 — Token counts.** dag-agent 0.1.1's cache entries hold no token usage
  (`dag-agent:src/replay/mod.rs:39-73`: key, node ID, response, `ts`, components, upstream,
  `served_by`, tools hash, tool calls) and `NodeResponse` has none either
  (`dag-agent:src/engine/mod.rs:67`). So every report says "token counts: not returned
  (dag-agent 0.1.1 records none)" and gives bytes only (03.5).
- **D7 — "Real" means strictly apart.** Two intervals overlap when `a.lower ≤ b.upper` and
  `b.lower ≤ a.upper`; touching endpoints count as overlap. The report labels each pairwise
  difference "real" or "not real (intervals overlap)".

### Design

**Arms (`src/bench/prompt.rs`, new `src/bench/arms.rs`).** `Arm` gains `Generated` and
`Reference` (`as_str` `generated`, `reference`) and `Arm::ALL` in the order schema, generated,
reference, which is also the order of calls and of every report table. `arms.rs` builds each
arm's input once per run:

```rust
pub struct ArmInput { pub arm: Arm, pub context: String, pub sha256: String, pub detail: ArmDetail }
pub enum ArmDetail {
    Schema,
    Generated { path: String, sampling: DraftSampling },
    Reference { files: Vec<String> },
}
pub enum DraftSampling { No, Yes { threshold: usize, columns: Vec<String> } }
pub fn arm_input(arm: Arm, bench_dir: &Path, ddl: &str) -> Result<ArmInput, BenchError>;
pub fn read_draft_sampling(draft: &str) -> Result<DraftSampling, BenchError>;
pub fn strip_draft_header(draft: &str) -> &str;
```

- `Generated` reads `bench/generated/acme-ontology.toml` and builds its context with
  `strip_draft_header` (D1); a missing file is `DraftMissing` (exit
  2). `read_draft_sampling` looks only at the leading `#` comment lines for the one starting
  `# sample-values: ` (item 02's header, `src/extract/toml_out.rs:19`, `:24`): `no`, or `yes;
  threshold <N>; columns <T.C>, <T.C>` or `... columns (none)`. No such line is
  `DraftWithoutSampling` (exit 2, AC14); any other text after the prefix is `DraftHeader` (exit
  2). The columns are kept exactly as written (AC14). Then the draft must pass `check` against the
  vendored DDL with `check::load`, `check::check` and `check::exit_code(&diagnostics, false) == 0`
  (`src/check/mod.rs:83`, `:65`, `:95`); otherwise `DraftFailsCheck` (exit 2) with the first
  diagnostics. A `CheckError` from `check::load` (unreadable or unparseable draft, or DDL) is also
  `DraftFailsCheck`, with its message. Order within the arm: header, then `check`, then (step 4
  of `run_eval`) D3's hash comparison, so a draft without the sampling line is always
  `DraftWithoutSampling`.
  `eval` does not depend on the `extract` feature: the header is parsed in `bench`, and a test
  built with both features checks that it reads every form `extract::header` writes.
- `Reference` reads the two files named in D1 from `bench/acme/` (already covered by
  `SHA256SUMS`, so `verify_checksums` vouches for them).
- `Schema`'s `sha256` is the SHA-256 of its context, the DDL file's bytes (the value
  `SHA256SUMS` lists for `DDL/ACME_small.ddl`); it is printed in report section 2 but not written
  to `run.toml` (D3).
- `Schema` never opens `bench/generated/` (AC14: `--arm schema` never reads the draft).

**One run over several arms (`src/bench/run.rs`).** A new `run_eval(&EvalConfig, factory) ->
Result<EvalResult, BenchError>`; `EvalConfig` is `RunConfig` with `arms: Vec<Arm>` in place of
`arm`. `run_arm` stays, as a wrapper over `run_eval` with one arm, so item 00's tests are
untouched. Order, with every refusal before the first call of any arm:
1. `verify_checksums`; read every existing `run.toml` under `bench/cache/*/` for the three arms;
   refuse cache files without `run.toml` only for the selected arms (as today; a stray
   `bench/cache/generated/` does not stop `--arm schema`); check D2's agreement among the
   existing `run.toml` files.
2. Resolve each selected arm's `RunToml` (`resolve_run`, `src/bench/run.rs:310`, extended with
   D2's copying), check the model string (00.12, AC12).
3. Load questions, overrides, the database (one, with the shared clock) and gold results once.
4. Build each selected arm's `ArmInput`, then every question's prompt bytes per arm with the
   existing `context_bytes` (`src/bench/prompt.rs:89`); the first one over the limit is
   `ContextTooLarge` naming the arm (exit 2, AC8), before any arm's call. Then D3: an existing
   `run.toml` whose `input_sha256` differs from the built input's is `InputChanged` (exit 2);
   a fresh one takes the built hash.
5. Write the `run.toml` of each arm recorded afresh (temporary file and rename, as today).
6. For each arm, each question, each run: item 00's loop unchanged (`src/bench/run.rs:469`):
   fresh `CachedExecutor` over `RecordCutOff` over the factory's executor, one file per run, the
   first error stops everything with arm, question and run named, and no report is written
   (03.10, AC13). A resume calls only runs whose file is missing.

`ArmResult` (`src/bench/run.rs:220`) gains `context_bytes` (bytes of the `context` value),
`largest_prompt_bytes` (largest preamble + user message over the 44 questions, what the limit is
checked against) and `input: ArmInputSummary` (`arm`, `sha256`, `detail`; the context text is not
kept). `ArmInputSummary`, `ArmDetail` and `DraftSampling` derive `Debug, Clone, PartialEq`, as
`ArmResult` does (`src/bench/run.rs:219`). The shared items (overrides, unloaded CSVs, B1 columns,
duplicated prompts) stay in each `ArmResult` as today (`src/bench/run.rs:231-238`), filled the
same for every arm, so `run_arm` and `render_report` are unchanged; `EvalResult` holds only the
`ArmResult`s in `Arm::ALL` order, and the comparison renderer reads the shared items from the
first.

**Statistics (`src/bench/stats.rs`).** Add `pub fn intervals_overlap(a: Interval, b: Interval) ->
bool` (D7). No other change.

**Comparison report (new `src/bench/compare.rs`).** `render_eval_markdown(&EvalResult) -> String`
and `render_eval_json(&EvalResult) -> String`, from the same rows so the two cannot disagree. Fixed
order, no wall-clock field, percentages `{:.1}`; JSON through `serde_json::to_string_pretty` on
`#[derive(Serialize)]` structs (field order fixed; fractions as `f64`, which `serde_json` prints
the same on every platform), with a trailing newline. Sections:
1. Shared settings: model, "model name as requested; the provider-reported name is not available
   in dag-agent 0.1.1" (03.9), temperature, runs per question, SQLite version and instruction
   limit, SQLite's pinned "now" (`clock`, D2), bootstrap seed and resamples, the token-count statement (D6).
2. Arms: arm, cache directory (`bench/cache/<arm>`), recorded date or range (from `ts`), context
   bytes, largest prompt bytes, input SHA-256.
3. Results: per set (Overall, LQLS, HQLS, LQHS, HQHS), one row per arm: questions, replies,
   `correct`, `wrong`, `invalid`, `no_answer` (with `cut_off` / `no_sql`), accuracy, mean
   accuracy (95% CI). Every arm and every set is printed, whatever it shows.
4. Differences: per set, generated − schema, reference − schema, reference − generated, in
   percentage points, each labelled "real" or "not real (intervals overlap)" (03.3, D7).
5. Generated arm input (only D5's fixed sentence when the `generated` arm is not in the report):
   path, SHA-256, and "built with `--sample-values`: yes (threshold N;
   columns …)" or "no" (03.11, AC14).
6. Reference arm input: the two files with their SHA-256.
7. Limits: the fixed paragraph of AC9 (a constant with one slot, from 5: "the DDL alone" for
   `no`; "the DDL and sampled values of <columns>" for listed columns; "the DDL, with
   `--sample-values` on but no column sampled" for `columns (none)`; or D5's fixed sentence when
   the report has no `generated` arm).
8. Item 00's lists, once: overridden questions, prompts written twice, CSV files not loaded, B1
   columns; then per arm, replies over the instruction limit and invalid replies by reason.
9. Summary: one row per arm in exactly the columns of this spec's Results table (Arm, Model,
   Temperature, Date, Runs, Cache, Context bytes, Overall, LQLS, HQLS, LQHS, HQHS), so the person
   copies it into Results (AC11) and the test compares the two.

**CLI (`src/main.rs`).** `--arm` (`src/main.rs:297`) becomes optional with values `schema`,
`generated`, `reference`; absent means all three. New `--format markdown|json` (default
`markdown`); with one `--arm`, `json` prints the comparison JSON over that arm (D5). Other flags
and exit codes are item 00's. The live executor is still built only with
`--record`.

### Files and public API

New: `src/bench/arms.rs`, `src/bench/compare.rs`, `tests/eval.rs`, `bench/generated/acme-ontology.toml`,
`bench/generated/README.md`. After the person's recording (step 9): `bench/cache/generated/**`,
`bench/cache/reference/**`, `bench/results/eval/report.md`, `bench/results/eval/report.json`.
Changed: `Cargo.toml` (`eval` adds `"dep:serde_json"`; `[[test]] name = "eval"`,
`required-features = ["eval"]`), `src/bench/{mod,prompt,run,stats,report,error}.rs` (in
`report.rs` only `Counts` and its counting become `pub(crate)` for `compare.rs`; `render_report`'s
output is unchanged),
`src/main.rs`, `.claude/scripts/verify.sh` (step 9: replay step), `tests/common/mod.rs` (a
`copy_bench_with_generated` helper that also copies `bench/generated/`).

Public API additions (feature `eval`, all `///`-documented): `bench::Arm::{Generated, Reference,
ALL}`, `bench::{ArmInput, ArmInputSummary, ArmDetail, DraftSampling, arm_input, read_draft_sampling,
strip_draft_header}`,
`bench::{EvalConfig, EvalResult, run_eval}`, `bench::intervals_overlap`,
`bench::{render_eval_markdown, render_eval_json}`, `bench::DRAFT_PATH`
(`"generated/acme-ontology.toml"`), new fields `ArmResult::{context_bytes, largest_prompt_bytes,
input}` and `RunToml::input_sha256`, new `BenchError` variants `DraftMissing`,
`DraftWithoutSampling`, `DraftHeader`, `DraftFailsCheck`, `ArmsDisagree`, `InputChanged` (all
exit code 2). Unchanged signatures: `run_arm`, `render_report`, `bootstrap_ci`.

### Dependencies, binary size, build time

No new crate. `serde_json` (already compiled in the default build for `extract`) becomes part of
the `eval` feature too. Step 1 builds the stripped release binary with `--features eval` on
`main` and step 8 again on the branch, and both numbers are recorded here, each with its cold
`cargo build --release --features eval` time, machine and date.

Measured (Intel Core i5-10300H, 8 threads, Linux 6.6 under WSL2, rustc 1.100.1, release profile
of `Cargo.toml`, `strip` on the binary, cold target directory):

| Build | Date | Stripped binary (bytes) | Cold build time |
|---|---|---|---|
| `main` at `1d55b1d`, `--features eval` | 2026-12-25 | 11,257,328 | 189 s |
| `feat/03-eval` at `b2e5c31` (steps 1–7), `--features eval` | 2026-12-25 | 11,328,240 (+70,912) | 176 s |

### Cache and determinism

- Every call goes through `CachedExecutor` over `ResponseCache`, one file per run under
  `bench/cache/<arm>/<question>/run-NN.jsonl` (X1), with `ReplayOnly` behind it unless
  `--record` is given (item 00's code path, reused, AC10).
- The `schema` arm's node ID, preamble, inputs, model and `max_tokens` are unchanged (D1), so its
  220 committed files replay as they are and its `run.toml` is not rewritten (D3) — AC5.
- The two new arms' caches are written only by the person's `--record` run (step 9). Their keys
  hash the context (D1), so a changed draft or reference file is refused up front (D3), not
  replayed against stale replies.
- The comparison report holds no replay-time value: dates come from `ts`, the bootstrap seed is
  fixed, arms and questions are in fixed order, and the JSON field order is the struct order.
- `check` on the draft (AC6) is item 01's offline `check`; it calls no model.

### Test plan

All in `tests/eval.rs` (`#[tokio::test]` for async ones) unless noted. "Mock recording" means a
temporary copy of `bench/acme/` and `bench/generated/` recorded with `CountingExecutor`
(`tests/common/mod.rs:40`) answering from `mock_replies`, so these tests need no key and no
committed new caches.

| Test | Checks |
|---|---|
| `arms_differ_only_in_context` | AC1: after a mock recording of all three arms, the three `run.toml` files agree on every D2 field; the node specs are equal; for every question the three user messages are equal once the `context` section is removed; `RunContext.document` is `None`. A fresh arm with `--model` or `--runs` different from an existing arm's exits 2 with 0 calls. After step 9, also over the committed `run.toml` files |
| `reports_replay_offline` | AC2: ignored until step 9; then `eval` (all arms) through the binary with `OPENAI_API_KEY` unset prints Markdown and JSON equal byte for byte to `bench/results/eval/report.{md,json}`. Before step 9 a mock-recorded copy is replayed twice with `FailingExecutor::always` and the two outputs are compared |
| `report_has_required_fields` | AC3: on a mock recording, the Markdown and the parsed JSON each have, per arm and set, the questions count, the four counts, mean accuracy and its 95% interval; per arm, context bytes, the token statement, model, temperature, date, runs, cache directory and the 03.9 statement, each field with its own assertion |
| `bootstrap_and_real_difference_rule` | AC4: the same replies give the same intervals twice and the report prints seed 20261222; constructed intervals (0.10–0.20 vs 0.30–0.40) are "real", overlapping (0.10–0.30 vs 0.25–0.40) and touching (0.10–0.25 vs 0.25–0.40) are "not real" |
| `schema_arm_matches_baseline` | AC5: `eval --arm schema --format json` (and the library with `arms = [Schema]`), replayed from the committed schema caches with `ReplayOnly`, gives counts and intervals equal to those of `bench/results/schema/report.md`; `bench/cache/schema/run.toml` is byte-unchanged after an `eval` run |
| `generated_arm_uses_checked_draft` | AC6: the file's header has its five lines and `bench/generated/README.md` names a source commit; the report's SHA-256 equals the file's; `check::load` + `check::check` + `exit_code` gives 0; the arm replays from a temp bench dir that contains no `tests/` tree; a draft that fails `check` exits 2 with 0 calls; changing one letter inside the draft's top-level `description` string after recording (still passes `check`) exits 2 (`InputChanged`) with 0 calls; so does changing only the `# cache-sha256:` header line, while the stripped context stays equal; so does deleting `input_sha256` from the arm's `run.toml` |
| `generated_context_strips_header` | D1 (person, 2026-12-25): for the committed draft, the `generated` arm's context equals the file's bytes after its first six lines (five `#` lines and the empty line), byte for byte, and every user message the arm builds contains no `# ontoform-version:`, `# model:`, `# cache-sha256:` or `# sample-values:` text; unit cases: a body `# TODO: choose a key` line is kept, a header without a following empty line loses only the `#` lines, a `\r\n`-only line after a CRLF header is removed as the empty line, CRLF line endings are kept in the body; the report still prints the SHA-256 of the whole file |
| `reference_context_is_complete` | AC7: for every question, the user message dag-agent builds (`dag_agent::nodes::user_message`, `dag-agent:src/nodes/llm.rs:349`) contains `insurance.ttl` and the R2RML file as byte substrings, and the largest of the 44 reference prompts is ≤ 65,536 bytes |
| `oversized_context_fails` | AC8: `--context-limit` just below the generated arm's largest prompt; library: `ContextTooLarge` naming `generated`, 0 calls (also for the `schema` arm that comes first); binary, on a mock-recorded temp copy (so "nothing recorded" cannot fire): exit 2 and stderr equal to the `ContextTooLarge` message naming `generated` |
| `report_states_limits` | AC9: the paragraph is present with all its statements, with a sampled draft (columns named), a `columns (none)` draft and a `sample-values: no` draft ("the DDL alone"); a report without the `generated` arm has D5's fixed sentence in the slot and every other sentence unchanged. Each draft variant is mock-recorded from scratch in its own temp copy (a header edit changes `input_sha256`, D3) |
| `no_call_bypasses_cache` | AC10: a full replay of a mock recording with `FailingExecutor::always` succeeds; after step 9, also of the committed caches |
| `spec_results_match_replay` | AC11: ignored until step 9; then each row of this spec's Results table equals the report's Summary row |
| `refuses_alias_model` | AC12: `--record --model openai:latest` (and `auto`, `x-latest`) through library (0 calls) and binary (exit 2, model on stderr, no `cache/generated/` created) |
| `failed_call_stops_and_resumes` | AC13: `FailingExecutor` on call k inside the `generated` arm: error names arm, question and run, no report; then `CountingExecutor` is called exactly for the missing runs |
| `single_arm_json_is_comparison_json` | D5: `eval --arm generated --format json` on a mock recording parses as the comparison JSON with exactly one arm, `generated`, and its rows equal that arm's rows in the all-arms JSON; `eval --arm generated` (Markdown) contains the context bytes, token statement, sampling statement and full AC9 paragraph; `--arm reference` (Markdown and JSON) and `--arm schema --format json`, with the draft file deleted, succeed and contain the context bytes, token statement, AC9's paragraph with D5's fixed sentence in its slot, and D5's fixed sentence as the sampling statement; `eval --arm schema` Markdown equals `render_report`'s output |
| `report_states_sampled_values` | AC14 (each variant mock-recorded from scratch in its own temp copy): drafts with `yes; threshold 50; columns A.B, C.D`, `yes; …; columns (none)` and `no` are reported as written; a draft without the line exits 2 with 0 calls in a run with `generated`; `--arm schema` succeeds with the draft file deleted |
| unit `src/bench/arms.rs` | `read_draft_sampling` on each form, a malformed line, the line after the first non-comment line (ignored → missing); round trip against `extract::header` under `#[cfg(feature = "extract")]` |
| unit `src/bench/stats.rs` | `intervals_overlap` is symmetric (proptest) |
| unit `src/bench/run.rs` | D2: disagreeing `run.toml` files name both files and the field |

### Steps (one commit each)

1. On `feat/03-eval` from `main`: measure the stripped `--features eval` release binary on `main`
   and record it here; `Cargo.toml` (`serde_json` in `eval`, `[[test]] eval`); copy the draft to
   `bench/generated/` with its README (D4); empty `tests/eval.rs`.
2. `Arm::{Generated, Reference}` and `arms.rs`: draft header, `strip_draft_header`, `check`,
   reference context. AC7, AC14 (header part), `generated_context_strips_header` (its
   report-SHA assertion lands in step 6), unit tests.
3. `RunToml::input_sha256`, D2 agreement and copying, D3 refusal, new error variants. AC12
   (library part).
4. `run_eval` (all refusals before any call), `run_arm` as a wrapper. AC1 (mock), AC6 (the
   `check`, `InputChanged` and no-fixture parts), AC8 and AC14 (library parts), AC10 (mock),
   AC13.
5. `intervals_overlap`. AC4 (the seed-in-report assertion lands in step 6).
6. `compare.rs`: Markdown and JSON. AC3, AC6 (report SHA-256), AC9, AC14, AC2 (mock), D5.
7. CLI: optional `--arm`, `--format`; the binary parts of AC8, AC12 and AC14;
   `single_arm_json_is_comparison_json`; `schema_arm_matches_baseline` (AC5).
8. Measure the stripped `--features eval` release binary again and record both numbers here;
   `/verify`; rust-reviewer.
9. **Stop for the person.** With the provider environment item 00's recording used, they run:
   `cargo run --release --features eval -- eval --arm generated --record` and
   `cargo run --release --features eval -- eval --arm reference --record` (model, runs, limit and
   clock come from `bench/cache/schema/run.toml`, D2), then
   `cargo run --release --features eval -- eval > bench/results/eval/report.md` and
   `cargo run --release --features eval -- eval --format json > bench/results/eval/report.json`,
   commit the caches and both reports, and copy the report's Summary rows into Results, whatever
   they show.
10. After the person's commit, by Claude Code: un-ignore `reports_replay_offline` and `spec_results_match_replay`, extend
   AC1's and AC10's tests to the committed files, and add an "offline replay (eval)" step to
   `verify.sh` comparing both formats; `/verify`, commit. Until step 9 is done AC2 and AC11 are not met, and AC1 and AC10 are
   met on mock recordings only.

### Decisions of the person (2026-12-25)

- **D1:** the `generated` arm's context is the draft alone, without the DDL, as the What says,
  with the draft's leading `#` header lines removed before it goes into the prompt (they describe
  how the file was made, not the domain). How they are removed, and the test, are in D1 and the
  test plan (`generated_context_strips_header`).
- **D2:** all arms use the same pinned "now", `2026-12-22`.
- **D5:** "the report" in AC3, AC9 and AC14 is read as each comparison report, including the
  "the generated draft was not read" wording. `eval --arm schema` (Markdown) keeps printing item
  00's report unchanged, as item 00's AC6 requires.
- The Honest-numbers row now reads "02.27 to 02.30", matching AC9 (authorised).
- An arm with the DDL and the generated ontology together is backlog item 08, "Schema plus
  ontology arm", not part of this item.

### Build notes (2026-12-25)

Added by Claude Code at the end of the build; nothing above was reworded.

- **Criteria.** AC3–AC9 and AC12–AC14 are ticked, each proven by the test its line names and,
  where a binary part was split out, by these too: AC4 also `report_labels_differences` (the
  report's verdicts, sign and pair order on arms that reply differently; added after the
  rust-reviewer found the verdict rule untested in the report); AC8
  `oversized_context_fails_in_binary`; AC12 `refuses_alias_model_in_binary`; AC14
  `draft_header_in_binary`. AC1 and AC10 are proven on mock recordings only
  (`arms_differ_only_in_context`, `no_call_bypasses_cache`) and stay unticked until step 10
  extends them to the committed files. AC2 and AC11 wait for the person's recording (step 9):
  `reports_replay_offline` and `spec_results_match_replay` are written and `#[ignore]`d; the mock
  part of AC2 runs as `reports_replay_offline_on_mock`.
- **Step 10 (2026-12-25, after the person's recording of 2026-12-25).** AC1, AC2, AC10 and
  AC11 are now ticked. `arms_differ_only_in_context` also checks the committed `run.toml`
  files, their input pins and every committed cache entry's key. `no_call_bypasses_cache`
  replays the committed caches. `reports_replay_offline` compares the library's and the
  binary's (no API key) Markdown and JSON with `bench/results/eval/`.
  `spec_results_match_replay` checks the Results rows. `verify.sh` has an "offline replay
  (eval)" step for both formats. The invalid and cut-off replies are diagnosed in
  `bench/results/eval/diagnosis.md`. The person decided on 2026-12-25 to keep the reference
  arm as specified (Decision 03.1), R2RML prefix included.
- **API differences from "Files and public API".** `ArmDetail::Reference` holds
  `files: Vec<InputFile>` (path and SHA-256 of each file) instead of `Vec<String>`, so section 6
  prints each file's SHA-256 without the renderer reading files. Also public:
  `InputFile`, `ArmInput::into_summary`, `REFERENCE_ONTOLOGY_PATH`, `REFERENCE_MAPPING_PATH`,
  `REFERENCE_ONTOLOGY_LABEL`, `REFERENCE_MAPPING_LABEL`, and the report's fixed texts
  `MODEL_NAME_STATEMENT`, `TOKEN_STATEMENT`, `NO_GENERATED_ARM`, `ONE_ARM`, `REAL`, `NOT_REAL`.
- **D2, one addition.** A fresh arm that copies another arm's `run.toml` is refused
  (`ArmsDisagree`, exit 2, before any call) when the fields it takes from the build (node ID,
  preamble hash, `max_tokens`, SQLite version, temperature) differ from the copied file's, so it
  can never write a `run.toml` that disagrees with an arm recorded earlier.
- **D3 message.** `InputChanged` says how to re-record: delete `bench/cache/<arm>/` and run
  `ontoform eval --arm <arm> --record`; `bench/generated/README.md` gives the same commands.
- **Commits.** Steps 2–4 are one commit (`run_eval` needs the new arms to compile).
- **Not changed:** `render_eval_json` keeps the plan's `-> String` signature; serialising the
  report cannot fail (strings, integers, finite floats, booleans), and the unreachable error
  branch prints a JSON object naming the error.

### For the person

- Item 00's AC11 caps `bench/cache/` at 10,000,000 bytes; it holds 310,862 bytes (`du -sb bench/cache`, 2026-12-25). The two
  new arms add 440 files of the same kind, so about 0.6 MB more is expected; entries store only
  hashes of the input (`dag-agent:src/replay/mod.rs:81-89`), so the large reference context does
  not make its files larger. `cache_within_size_limit` keeps checking.
