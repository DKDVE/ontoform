# 03 — `eval`: baseline, generated and reference ontologies

**Status:** Approved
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
| Lightweight | − (small) | Adds the bootstrap computation and report writers; the reference arm reads `insurance.ttl` and the R2RML mapping as text, so no RDF parser is needed (03.1). Three arms × 44 questions × 5 runs is 660 cache files (03.7), within item 00's 10 MB limit. Contained by putting `eval` behind the same off-by-default Cargo feature, `eval`, as item 00's harness (`Cargo.toml:37-48`). |
| Honest numbers | + | Puts the generated arm between a floor (DDL only) and a reference, reports every arm and quadrant with confidence intervals and context sizes, and calls a difference real only when intervals do not overlap (03.3). States whether the generated ontology saw sampled data (03.11). Decisions 02.17 to 02.22 were made after the schema arm's LQHS diagnosis, so the generated arm's design saw a diagnosis that summarises the LQHS questions and compares replies with their gold results; `extract` itself never reads the questions or gold SQL (item 02, Decision 02.2); the report says so in AC9's paragraph. Item 02's Decisions 02.23 to 02.25 and 02.27 to 02.29 were added after seeing the first recorded ACME draft, before any `eval` of the generated arm (02.26); AC9's paragraph says so too (added 2026-12-25). |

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

- [ ] AC1 — `ontoform eval` runs three arms — `schema`, `generated`, `reference` — over the same
  44 questions with the same model, prompt template (apart from the context section), scoring,
  run count and channel (the prompt); the test fails if any of these differ between arms in the
  recorded run configuration. (checked by: `tests/eval.rs::arms_differ_only_in_context`)
- [ ] AC2 — A replay of the committed caches with no API key set and an inner executor that fails
  on any call prints Markdown and JSON reports byte-identical to the committed expected reports.
  (checked by: `tests/eval.rs::reports_replay_offline`)
- [ ] AC3 — Each report states, per arm, overall and per quadrant: questions and the `correct`,
  `wrong`, `invalid` and `no_answer` counts (item 00, Decision 00.11), mean accuracy and its 95% bootstrap confidence interval over
  questions × runs; each arm's context size in bytes, and token counts only where the provider
  returned them; plus the exact model version, the provider's temperature setting, the date or
  date range of each arm's live runs (from the cache entries' `ts`,
  `dag-agent:src/replay/mod.rs:50`), the number of runs (default 5, 03.7), each arm's cache
  directory, and the statement that the model name is the requested one (03.9). A report missing any of these fails the test. (checked by: `tests/eval.rs::report_has_required_fields`)
- [ ] AC4 — The bootstrap is deterministic: it uses a fixed, recorded seed, and the same caches
  give the same intervals on every replay. A difference is labelled "real" in the report only when
  the two intervals do not overlap, as a test on constructed inputs shows for both cases.
  (checked by: `tests/eval.rs::bootstrap_and_real_difference_rule`)
- [ ] AC5 — The `schema` arm is item 00's run: same cache files under `bench/cache/schema/`, node
  IDs and prompt template, so its numbers equal item 00's baseline. If a person decides the
  template must change, item 00's baseline is re-recorded first and this criterion compares
  against that recording. (checked by: `tests/eval.rs::schema_arm_matches_baseline`)
- [ ] AC6 — The `generated` arm's input is the committed file `bench/generated/acme-ontology.toml`,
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
- [ ] AC7 — The `reference` arm's context contains the full text of `bench/acme/`'s
  `insurance.ttl` and R2RML mapping, byte for byte, with nothing cut, and the full reference
  prompt fits within the default limit of 65,536 bytes (03.8).
  (checked by: `tests/eval.rs::reference_context_is_complete`)
- [ ] AC8 — A context longer than the configured limit (default 65,536 bytes, 03.8) fails `eval`
  before any call, with exit code 2 and an error that names the arm (X3). (checked by: `tests/eval.rs::oversized_context_fails`)
- [ ] AC9 — The report includes a fixed paragraph that says the benchmark is small (44 questions,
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
- [ ] AC10 — Every model call goes through dag-agent's `ResponseCache`: with an inner executor
  that fails on any call, a full replay of the committed caches still succeeds.
  (checked by: `tests/eval.rs::no_call_bypasses_cache`)
- [ ] AC11 — The first recorded results are copied into the Results table below by a person from
  a live run, whatever they show. (checked by: `tests/eval.rs::spec_results_match_replay`, which
  compares that table with the report replayed in AC2)
- [ ] AC12 — `eval` refuses an alias model string with exit code 2 before any call, by the same
  rule as item 00 (AC9). (checked by: `tests/eval.rs::refuses_alias_model`)
- [ ] AC13 — A failed LLM call is not scored: `eval` stops with an error naming the arm, question
  and run, writes no report, and a second run with the provider reachable calls it only for runs
  missing from `bench/cache/<arm>/` (03.10).
  (checked by: `tests/eval.rs::failed_call_stops_and_resumes`)
- [ ] AC14 — The report states whether `bench/generated/acme-ontology.toml` was built with
  `--sample-values` and lists the sampled columns exactly as its header gives them (03.11); the
  test checks both a header with sampling and one without. A header without the sampling line
  (a draft from before item 02's Decision 02.18) is refused with exit code 2 before any call, in
  any run that includes the `generated` arm; `eval --arm schema` never reads that file.
  (checked by: `tests/eval.rs::report_states_sampled_values`)

### Results

| Arm | Model | Temperature | Date | Runs | Cache | Context bytes | Overall (95% CI) | LQLS | HQLS | LQHS | HQHS |
|---|---|---|---|---|---|---|---|---|---|---|---|
| schema | _not yet recorded_ | | | | `bench/cache/schema/` | | | | | | |
| generated | | | | | `bench/cache/generated/` | | | | | | |
| reference | | | | | `bench/cache/reference/` | | | | | | |

Next to the `generated` row, the person records whether its draft was built with
`--sample-values` and which columns it sampled, as the report states them (03.11).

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

_Left empty until Status is `Approved`._
