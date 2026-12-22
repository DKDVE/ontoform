# 00 — ACME harness and schema-only baseline

**Status:** In review
**Backlog item:** 00 · **Depends on:** none (uses the schema input decided in Decision X2, which
item 01's `check` reads too)

Sources cited below. There is no ontoform code yet, so every `path:line` points to one of:
- `ACME:` the benchmark repository [datadotworld/cwd-benchmark-data](https://github.com/datadotworld/cwd-benchmark-data)
  at commit `0b75eb62eaf7ea315a863cd7611ebc908149f7e0` (Apache-2.0), paths relative to its root.
- `dag-agent:` the published crate dag-agent 0.1.1, paths relative to its root. The local checkout
  `~/dag-agent` at tag `v0.1.1` has the same `src/`.

## What

A person can run one command that loads the vendored ACME Insurance data into SQLite, asks a
model every benchmark question with only the benchmark's DDL as context, runs the SQL the model
writes, compares its result with the result of the benchmark's own SQL, and prints accuracy
overall and per complexity quadrant. With the committed replay caches the same command reruns
with no API key and no network and prints the same numbers. This is the baseline that the
ontology arms of item 03 are measured against.

## Why

- **Problem:** ontoform's claim is that an ontology makes agents more accurate. Without a
  baseline measured the same way, any number for the ontology arms has nothing to be compared
  with. The benchmark gives questions and gold queries, not result sets: each question
  (`QandA:Inquiry`, `ACME:ACME_Insurance/investigation/acme-benchmark.ttl:7`) points to gold
  SQL and SPARQL queries through `QandA:expects` (same file, line 8), so the expected answers
  only exist once the gold SQL has been run against the loaded data.
- **Who hits it:** benchmark reader, ontology author deciding whether ontoform is worth using,
  CI pipeline.
- **Cost of not doing it:** items 02 and 03 cannot show whether the generated ontology helps,
  hurts or does nothing, and published numbers could not be reproduced.

What the benchmark contains (counted on 2026-12-22 from the files above):
- 44 questions. Grouped by the title prefix of their gold queries: 13 `LQLS`, 11 `HQLS`,
  10 `LQHS`, 10 `HQHS` (low/high question complexity × low/high schema complexity).
  One question has two gold SQL queries; the other 43 have one.
- The DDL `ACME:ACME_Insurance/DDL/ACME_small.ddl` has 13 `CREATE TABLE` statements (first at
  line 2), no statement terminators, and SQL Server types such as `datetime` (line 7). It refers
  to tables it does not define, for example `Insurable_Object` (line 21), `Occurrence`
  (line 22) and `Claim_Offer` (line 35).
- `ACME:ACME_Insurance/data/` holds 29 CSV files, more than the 13 tables of the DDL.
- Gold SQL writes identifiers in lower case (for example `FROM claim` in the gold query for
  "How many claims do we have?", `acme-benchmark.ttl:24`), while the DDL writes them in mixed
  case (`CREATE TABLE Claim`, line 2).

## Decisions

Cross-cutting decisions, recorded identically in every spec they affect:

- **X1 — Distinct runs.** One cache file per run: `bench/cache/<arm>/<question-id>/run-NN.jsonl`.
  Each run is a separate live call; a replay reads each file on its own. Prompts contain no run
  number and no temperature. The provider's temperature setting is recorded with the results.
- **X2 — Schema input.** Everywhere a schema is needed (`check`, this baseline, `extract`), it is
  the benchmark's 13-table DDL, parsed with the `sqlparser` crate (pinned to a minor version) in
  its SQLite dialect. The CSV files only load data.
- **X3 — No silent truncation.** ontoform builds each arm's context itself through dag-agent's
  library API (not dag-agent's document input), every arm gets its context through the same
  channel (the prompt), and a run fails with an error naming the arm if a context exceeds the
  configured limit.

Decisions for this item (2026-12-22):

- **00.1 — Data.** A pinned copy of the ACME data from commit `0b75eb6` is vendored under
  `bench/acme/`, with the benchmark's `LICENSE`, a `NOTICE`, and SHA-256 checksums that a test
  verifies. No submodule and no download.
- **00.2 — Engine.** SQLite through `rusqlite` with its `bundled` feature.
- **00.3 — Schema only.** The baseline's context is the 13-table DDL (X2). The harness reports
  every CSV file that the DDL does not cover.
- **00.4 — Correctness.** An answer is correct when its result set equals the gold result set as
  a multiset: row order is ignored unless the question asks for an order (decided by 00.10),
  column names are ignored, and numbers are equal within a relative difference of 1e-6.
- **00.5 — Wrong gold queries.** The project owner rules on a gold query that looks wrong. Each
  ruling is recorded in `bench/acme/gold-overrides.toml` with its reason; a gold query is never
  changed silently.
- **00.6 — Model and runs.** One model, named by its exact version (no aliases, 00.12); 5 runs
  per question per arm by default, configurable (changed from 10 with item 03's Decision
  03.7). The report gives mean accuracy with a 95% bootstrap
  confidence interval over questions × runs (the same measure as item 03, Decision 03.3).
- **00.7 — Caches.** Caches are committed under `bench/cache/` (X1). Their total size is limited
  to 10 MB, checked by a test.
- **00.8 — SQL only.** The model writes SQL; SPARQL is a non-goal.

Further decisions for this item (2026-12-22, second round):

- **00.9 — Gold overrides.** An override replaces a gold query with an equivalent SQLite query
  (for example BigQuery's `DATE_DIFF` rewritten with `julianday` arithmetic), with the reason
  recorded in `bench/acme/gold-overrides.toml`. Scoring uses the replacement, and the report
  lists every overridden question.
- **00.10 — Ordered results.** Decided mechanically: if the gold query's top-level `SELECT` has
  `ORDER BY`, rows are compared in order; otherwise as multisets. (Counted on 2026-12-22: none of
  the 45 gold SQL queries contains `ORDER BY`, so today every question is compared as a
  multiset.)
- **00.11 — Outcomes.** Every reply is exactly one of: `correct`; `wrong` (its SQL ran but the
  result did not match); `invalid` (its SQL failed to parse or execute); `no_answer` (no SQL was
  found in the reply). Only `correct` counts toward accuracy; all four are reported.
- **00.12 — Alias versus exact model.** A model name is refused if it matches a deny-list:
  `auto`, `latest`, or any name ending in `-latest`. (Its second half, recording and flagging the
  provider-reported model name, was withdrawn on 2026-12-22 by 00.17.)
- **00.13 — Uncovered CSV files.** The 16 CSV files with no DDL table are not loaded; the report
  lists them, and a test asserts that no gold query references them. (Checked on 2026-12-22: none
  of the 45 gold SQL queries names any of them after `FROM` or `JOIN`.)

Further decisions for this item (2026-12-22, third round):

- **00.14 — Two gold queries.** For the question with two gold SQL queries, an answer is correct
  if it matches either.
- **00.15 — Context limit.** 64 KiB (65,536 bytes) per arm context by default, configurable;
  exceeding it fails the run with an error naming the arm (X3).
- **00.16 — Columns.** The answer must have the same number of columns as the gold result; it is
  correct if some permutation of its columns makes the two result multisets equal, so column
  order and column names do not matter.
- **00.17 — Reported model name.** The model name the provider reports is not available through
  dag-agent 0.1.1. For 0.1 the requested name only is recorded, and the report states this as a
  known limitation; the alias deny-list of 00.12 still applies. The earlier "flag runs where it
  differs" is removed.
- **00.18 — Timeouts and failed calls.** A model SQL query that runs longer than 5 s
  (configurable) is `invalid`. A failed LLM call is not an answer: it is not scored, the run stops
  with an error, and re-running resumes from the cache.
- **00.19 — Read-only database.** The database is opened read-only, so a reply whose SQL tries
  to write is `invalid`.
- **00.20 — DATE_DIFF sign.** The SQLite replacement for the `DATE_DIFF` gold query keeps the
  sign: it must reproduce the gold query's results exactly, negative day counts included. The
  original yields negative values because it passes the open date before the close date.

## Effect on the three goals

| Goal | Effect (+ / 0 / −) | Reason |
|---|---|---|
| Reproducible | + | Every model call is recorded in a committed per-run cache file (X1); a replay needs no key and gives the same score. The benchmark data is vendored from one commit and checked by SHA-256 (00.1). |
| Lightweight | − | Adds `rusqlite` with a bundled SQLite (`sqlparser` is counted in item 01, since `check` needs it in every build), and puts the benchmark files in the repository: 24,176 bytes of CSV, 288,532 bytes for all CSV, R2RML, DDL, ontology and question files (measured with `wc -c` on 2026-12-22), plus caches up to 10 MB (00.7). Contained by keeping the harness behind the Cargo feature `eval`, off by default, so a `check`-only build does not include `rusqlite`; the data and caches are never packaged in the crate (item 07). |
| Honest numbers | + | Establishes the baseline every later number is compared against, recorded with model version, temperature, date, run count and cache files, with a confidence interval (00.6). |

## Non-goals

- No ontology of any kind: the generated and reference arms are item 03.
- No SPARQL (00.8). Gold SPARQL queries are ignored; only gold SQL defines the expected result.
- No model comparison or leaderboard: one model per recorded result (00.6).
- No silent changes to the benchmark's questions or gold queries (00.5).
- No serving over MCP (item 04).

## Acceptance criteria

- [ ] AC1 — The harness reads exactly 44 questions from `bench/acme/` and assigns each one
  quadrant; the per-quadrant counts are 13/11/10/10 as listed above, and the test fails if the
  gold queries of one question carry different quadrant prefixes.
  (checked by: `tests/harness.rs::reads_44_questions_with_quadrants`)
- [ ] AC2 — Every entry in `bench/acme/gold-overrides.toml` has a question ID, a reason and a
  replacement SQLite query (00.9). Every gold SQL query either executes without error against
  the data loaded into SQLite (an empty result counts as executing) or has an override, and
  every replacement query executes; the test fails if a failing gold query has no override or a
  replacement fails. Scoring uses the replacement wherever an override exists. The `DATE_DIFF`
  replacement returns the same rows as the gold query would in BigQuery, open date minus close
  date in days: no value is positive, and rows whose close date is after the open date give
  negative values (00.20).
  (checked by: `tests/harness.rs::gold_sql_runs_or_is_overridden`)
- [ ] AC3 — Every file under `bench/acme/` matches its recorded SHA-256; a changed, missing or
  extra file fails the test and makes the harness exit with code 2, naming the file, before
  asking any question. `bench/acme/` contains `LICENSE` and `NOTICE`.
  (checked by: `tests/harness.rs::vendored_data_matches_checksums`)
- [ ] AC4 — The 13 statements of the DDL parse with `sqlparser`'s SQLite dialect and load into
  SQLite; the 16 CSV files without a matching DDL table (Agreement, Agreement_Assessment,
  Assesment_Party_Role, Assessment, Assessment_Result, FireClaim, Geographic_Location,
  Insurable_Object, Location_Address, Occurrence, Organization, Party, Party_Role, Person,
  Physical_Location, Underwriting_Assessment) are not loaded, and the report lists them and only
  them (00.3, 00.13). A test asserts that no gold SQL query and no override replacement names
  any of these tables. (checked by: `tests/harness.rs::ddl_parses_and_uncovered_csvs_are_reported`
  and `tests/harness.rs::gold_sql_uses_only_loaded_tables`)
- [ ] AC5 — The scoring function follows 00.4: a test table of result-set pairs covers reordered
  rows (equal), reordered rows where the gold query has a top-level `ORDER BY` (not equal),
  `ORDER BY` only inside a subquery (compared as a multiset), renamed columns (equal), duplicated
  rows (multiset, not equal), and numbers differing by 1e-7 and 1e-5 relative (equal and not
  equal). The ordered/unordered decision is computed from the gold (or replacement) SQL alone
  (00.10). (checked by: `tests/harness.rs::scoring_rules`)
- [ ] AC6 — A replay of the committed caches with no API key set and an inner executor that fails
  on any call completes, makes zero provider calls, and prints a report byte-identical to the
  committed expected report. (checked by: `tests/harness.rs::baseline_replays_offline`, and the
  replay step that replaces the TODO in `.claude/scripts/verify.sh`)
- [ ] AC7 — With N runs configured (default 5), the schema arm has exactly N cache files per
  question, `bench/cache/schema/<question-id>/run-01.jsonl` to `run-NN.jsonl`; each file holds
  the entries of one run only, the files of one question have distinct `ts` values (dag-agent's
  recording time, `dag-agent:src/replay/mod.rs:50`), and no recorded prompt contains a run number
  or temperature. Response texts may repeat. (checked by: `tests/harness.rs::one_cache_file_per_run`)
- [ ] AC8 — The report gives, for the whole set and for each quadrant: questions and the
  `correct`, `wrong`, `invalid` and `no_answer` counts (each reply falls into exactly one, 00.11;
  a test covers one reply of each kind, including a query over the time limit and a write, both
  `invalid`, 00.18, 00.19), accuracy as `correct` over all replies, the list of overridden
  questions (00.9), the list of unloaded CSV files (00.13), the statement that the model name is
  the requested one, not the one the provider reported (00.17), mean accuracy and its 95% bootstrap
  confidence interval over questions × runs with the bootstrap's seed and number of resamples;
  and it names the exact model version, the provider's temperature setting,
  the date of the recorded live run (stored with the recording, never the replay clock), the
  number of runs and the cache directory. A report missing any of these fails the test.
  (checked by: `tests/harness.rs::report_has_required_fields`)
- [ ] AC9 — A model whose name (after the `openai:` prefix) is `auto` or `latest`, or ends in
  `-latest`, is refused before any call with exit code 2 (00.12); the test refuses `openai:auto`,
  `openai:latest` and a name ending in `-latest`, and accepts an exact version name.
  (checked by: `tests/harness.rs::refuses_alias_model`)
- [ ] AC10 — Every model call goes through dag-agent's `ResponseCache`: with an inner executor
  that fails on any call, a full replay of the committed caches still succeeds.
  (checked by: `tests/harness.rs::no_call_bypasses_cache`)
- [ ] AC11 — The total size of `bench/cache/` is at most 10 MB.
  (checked by: `tests/harness.rs::cache_within_size_limit`)
- [ ] AC12 — A schema context longer than the configured limit (default 65,536 bytes, 00.15)
  fails the run with an error that names the arm, before any call (X3); the test also shows the
  limit can be changed. (checked by: `tests/harness.rs::oversized_context_fails`)
- [ ] AC13 — The baseline numbers are recorded in the Results table below by a person from a
  live run. (checked by: `tests/harness.rs::spec_results_match_replay`, which compares that table
  with the report replayed in AC6)
- [ ] AC14 — SQL written by the model cannot change the loaded data, because the database is
  opened read-only (00.19): a test whose recorded reply is `DELETE FROM claim` scores `invalid`,
  and the next gold query's result is unchanged. (checked by: `tests/harness.rs::model_sql_cannot_write`)
- [ ] AC15 — Scoring follows 00.14 and 00.16: on the question with two gold queries, a result
  equal to either one is `correct`; a result with its columns permuted is `correct`; a result
  with one column more or fewer is `wrong`. (checked by: `tests/harness.rs::two_gold_and_column_rules`)
- [ ] AC16 — A failed LLM call is not scored: the run stops with an error naming the question and
  run, writes no report, and a second run with the provider reachable resumes, calling the
  provider only for runs missing from the cache (00.18).
  (checked by: `tests/harness.rs::failed_call_stops_and_resumes`)

### Results

| Model | Temperature | Date | Runs | Cache | Overall (95% CI) | LQLS | HQLS | LQHS | HQHS |
|---|---|---|---|---|---|---|---|---|---|
| _not yet recorded_ | | | | | | | | | |

## Constraints from CLAUDE.md

- **Every LLM call goes through `ResponseCache`.** dag-agent offers `CachedExecutor`, which
  answers from the cache and calls the inner executor only on a miss
  (`dag-agent:src/replay/mod.rs:605`, `:639`). AC10 checks that no call goes around it.
- **Same inputs + same cache → same outputs.** The cache key is the SHA-256 of node ID, input,
  model, preamble and `max_tokens`, plus the document hash (`dag-agent:src/replay/mod.rs:236`).
  With one cache file per run (X1) the keys inside a file can repeat across files without
  colliding. The report is built only from cached responses and the database (AC6).
- **Every benchmark number names model, date, run count and cache file** (AC8, AC13), plus the
  temperature setting (X1).
- **`check` never calls an LLM:** unaffected; the harness sits behind a Cargo feature that is off
  by default and `check` does not use it.
- **Report results as they are:** `wrong`, `invalid` and `no_answer` counts, overridden
  questions, the statement that the model name is the requested one (00.17) and the confidence
  interval are reported, not hidden in a single
  accuracy figure (AC8).

## Risks and catches

- **The DDL does not parse as one script.** It has no statement terminators. Tried on 2026-12-22
  with `sqlparser` 0.64 and its SQLite dialect: the whole file fails with "Expected: end of
  statement, found: CREATE at Line: 25", and each of the 13 statements parses when split at
  `CREATE TABLE`. The harness (and `check`, item 01) must split the file into statements before
  parsing, without changing their text.
- **Undefined tables.** The DDL's foreign keys refer to tables it does not define (see Why).
  SQLite does not enforce foreign keys unless asked, so loading works; item 01's reference checks
  must decide how to report them.
- **Types.** SQLite accepts the DDL's SQL Server type names through type affinity, so `datetime`
  columns hold whatever text the CSV gives; date comparisons in gold or model SQL depend on that
  text format.
- **Case of identifiers.** Gold SQL uses lower case and the DDL mixed case; SQLite matches
  identifiers case-insensitively, so this does not fail gold queries.
- **Provider choice is narrow.** dag-agent 0.1.1 accepts only `openai:` model strings
  (`dag-agent:src/nodes/llm.rs:292`); other providers must be reached through an
  OpenAI-compatible endpoint, set with `DAG_AGENT_BASE_URL` (`dag-agent:src/nodes/provider.rs:20`).
- **dag-agent's default feature pulls in a terminal UI.** Its default features are `["tui"]`
  (`dag-agent:Cargo.toml:70`). ontoform depends on it with default features off (item 07).
- **Many small files.** 44 questions × 5 runs is 220 cache files for this arm alone, and 660
  across item 03's three arms. Each must stay small for the 10 MB limit (AC11).
- **Not all gold SQL is SQLite.** At least one gold query uses BigQuery's `DATE_DIFF(...,
  "day")` (`ACME:ACME_Insurance/investigation/acme-benchmark.ttl:216`), which SQLite does not
  have; AC2 is expected to give it an override with a `julianday` rewrite (00.9). BigQuery's
  `DATE_DIFF(a, b, DAY)` is `a - b` in days, and this query passes open date before close date,
  so its day counts come out negative; the replacement keeps that sign (00.20).
- **Model SQL could change the database.** The harness runs whatever SQL the model writes; a
  `DELETE`, `UPDATE`, `DROP` or `INSERT` would change every later result and make results depend
  on run order, breaking "same inputs + same cache → same outputs". The database is opened
  read-only and such a reply is `invalid` (00.19, AC14).
- **Gold queries may be wrong.** AC2 catches failures to execute; a gold query that runs but
  answers a different question is only caught by a person (00.5), who records an override.
- **The provider-reported model is not in dag-agent's cache.** dag-agent 0.1.1 records
  `served_by` from the model string it sent, not from the response
  (`dag-agent:src/nodes/failover.rs:157`, `dag-agent:src/replay/mod.rs:64`). So a provider that
  serves a different model than the one requested goes unnoticed in 0.1; the report says so
  (00.17, AC8).
- **The reference arm fits the limit narrowly.** It is 56,439 bytes before the prompt template
  (item 03), leaving 9,097 bytes of the 65,536-byte default (00.15).
- **Small sample.** 44 questions, 10–13 per quadrant; 5 runs per question. One question is about
  2.3 points overall and 7.7–10 points within a quadrant; the confidence interval (00.6) shows this, and runs do not
  add independent questions.

## Open questions

1. (plan stage) Whether replays run in a replay-only mode that fails on a cache miss, so a
   replay can never append to a committed cache (`CachedExecutor` calls the inner executor and
   stores the response on a miss, `dag-agent:src/replay/mod.rs:639`).
2. (plan stage) How the DDL is split into statements (see Risks).
3. (plan stage) The bootstrap's seed and number of resamples, and where the temperature setting
   is stored next to the caches (dag-agent's cache does not hold it).

## How

_Left empty until Status is `Approved`._
