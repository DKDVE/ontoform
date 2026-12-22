# 00 — ACME harness and schema-only baseline

**Status:** Ready to merge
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

- [x] AC1 — The harness reads exactly 44 questions from `bench/acme/` and assigns each one
  quadrant; the per-quadrant counts are 13/11/10/10 as listed above, and the test fails if the
  gold queries of one question carry different quadrant prefixes.
  (checked by: `tests/harness.rs::reads_44_questions_with_quadrants`)
- [x] AC2 — Every entry in `bench/acme/gold-overrides.toml` has a question ID, a reason and a
  replacement SQLite query (00.9). Every gold SQL query either executes without error against
  the data loaded into SQLite (an empty result counts as executing) or has an override, and
  every replacement query executes; the test fails if a failing gold query has no override or a
  replacement fails. Scoring uses the replacement wherever an override exists. The `DATE_DIFF`
  replacement returns the same rows as the gold query would in BigQuery, open date minus close
  date in days: no value is positive, and rows whose close date is after the open date give
  negative values (00.20).
  (checked by: `tests/harness.rs::gold_sql_runs_or_is_overridden`)
- [x] AC3 — Every file under `bench/acme/` matches its recorded SHA-256; a changed, missing or
  extra file fails the test and makes the harness exit with code 2, naming the file, before
  asking any question. `bench/acme/` contains `LICENSE` and `NOTICE`.
  (checked by: `tests/harness.rs::vendored_data_matches_checksums`)
- [x] AC4 — The 13 statements of the DDL parse with `sqlparser`'s SQLite dialect and load into
  SQLite; the 16 CSV files without a matching DDL table (Agreement, Agreement_Assessment,
  Assesment_Party_Role, Assessment, Assessment_Result, FireClaim, Geographic_Location,
  Insurable_Object, Location_Address, Occurrence, Organization, Party, Party_Role, Person,
  Physical_Location, Underwriting_Assessment) are not loaded, and the report lists them and only
  them (00.3, 00.13). A test asserts that no gold SQL query and no override replacement names
  any of these tables. (checked by: `tests/harness.rs::ddl_parses_and_uncovered_csvs_are_reported`
  and `tests/harness.rs::gold_sql_uses_only_loaded_tables`)
- [x] AC5 — The scoring function follows 00.4: a test table of result-set pairs covers reordered
  rows (equal), reordered rows where the gold query has a top-level `ORDER BY` (not equal),
  `ORDER BY` only inside a subquery (compared as a multiset), renamed columns (equal), duplicated
  rows (multiset, not equal), and numbers differing by 1e-7 and 1e-5 relative (equal and not
  equal). The ordered/unordered decision is computed from the gold (or replacement) SQL alone
  (00.10). (checked by: `tests/harness.rs::scoring_rules`)
- [x] AC6 — A replay of the committed caches with no API key set and an inner executor that fails
  on any call completes, makes zero provider calls, and prints a report byte-identical to the
  committed expected report. (checked by: `tests/harness.rs::baseline_replays_offline`, and the
  replay step that replaces the TODO in `.claude/scripts/verify.sh`)
- [x] AC7 — With N runs configured (default 5), the schema arm has exactly N cache files per
  question, `bench/cache/schema/<question-id>/run-01.jsonl` to `run-NN.jsonl`; each file holds
  the entries of one run only, the files of one question have distinct `ts` values (dag-agent's
  recording time, `dag-agent:src/replay/mod.rs:50`), and no recorded prompt contains a run number
  or temperature. Response texts may repeat. (checked by: `tests/harness.rs::one_cache_file_per_run`)
- [x] AC8 — The report gives, for the whole set and for each quadrant: questions and the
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
- [x] AC9 — A model whose name (after the `openai:` prefix) is `auto` or `latest`, or ends in
  `-latest`, is refused before any call with exit code 2 (00.12); the test refuses `openai:auto`,
  `openai:latest` and a name ending in `-latest`, and accepts an exact version name.
  (checked by: `tests/harness.rs::refuses_alias_model`)
- [x] AC10 — Every model call goes through dag-agent's `ResponseCache`: with an inner executor
  that fails on any call, a full replay of the committed caches still succeeds.
  (checked by: `tests/harness.rs::no_call_bypasses_cache`)
- [x] AC11 — The total size of `bench/cache/` is at most 10 MB.
  (checked by: `tests/harness.rs::cache_within_size_limit`)
- [x] AC12 — A schema context longer than the configured limit (default 65,536 bytes, 00.15)
  fails the run with an error that names the arm, before any call (X3); the test also shows the
  limit can be changed. (checked by: `tests/harness.rs::oversized_context_fails`)
- [x] AC13 — The baseline numbers are recorded in the Results table below by a person from a
  live run. (checked by: `tests/harness.rs::spec_results_match_replay`, which compares that table
  with the report replayed in AC6)
- [x] AC14 — SQL written by the model cannot change the loaded data, because the database is
  opened read-only (00.19): a test whose recorded reply is `DELETE FROM claim` scores `invalid`,
  and the next gold query's result is unchanged. (checked by: `tests/harness.rs::model_sql_cannot_write`)
- [x] AC15 — Scoring follows 00.14 and 00.16: on the question with two gold queries, a result
  equal to either one is `correct`; a result with its columns permuted is `correct`; a result
  with one column more or fewer is `wrong`. (checked by: `tests/harness.rs::two_gold_and_column_rules`)
- [x] AC16 — A failed LLM call is not scored: the run stops with an error naming the question and
  run, writes no report, and a second run with the provider reachable resumes, calling the
  provider only for runs missing from the cache (00.18).
  (checked by: `tests/harness.rs::failed_call_stops_and_resumes`)

### Results

| Model | Temperature | Date | Runs | Cache | Overall (95% CI) | LQLS | HQLS | LQHS | HQHS |
|---|---|---|---|---|---|---|---|---|---|
| `openai:gpt-oss-120b` | not set (provider default; dag-agent 0.1.1 sends none) | 2026-12-22 | 5 | `bench/cache/schema` | 36.8% (24.5% – 49.5%) | 55.4% | 45.5% | 4.0% | 36.0% |

Recorded by the project owner on 2026-12-22 from a live run (commit `64e0598`): 44 questions ×
5 runs = 220 replies, replayed from `bench/cache/schema/` (220 run files, 310,841 bytes), with
`bench/results/schema/report.md` as the committed report. Accuracy is `correct` over all
replies. The 95% intervals are the two-stage bootstrap of 00.6 (seed 20261222, 10,000
resamples). Outcomes: 81 correct, 125 wrong, 8 invalid, 6 no_answer (all 6 cut off).

Notes on this result (2026-12-22):
- **Served model not verified.** `gpt-oss-120b` was requested through FreeLLMAPI at a local
  OpenAI-compatible endpoint (`DAG_AGENT_BASE_URL`). FreeLLMAPI may route one model name to
  different hosts, and the model that actually served each reply is not recorded: dag-agent
  0.1.1 records only the requested name (00.17; dag-agent backlog item 11). Runs may therefore
  have been served by different hosts or builds of the model.
- **Reasoning tokens and cut-offs.** gpt-oss-120b is a reasoning model, and its reasoning
  likely counts toward the `max_tokens` limit of 2,048 (`run.toml`). Six replies were cut off
  (5 in LQHS, 1 in HQHS). Four produced no answer text before the limit (rig's
  `finish_reason=Length` message) and two were cut off mid-reply. They are scored `no_answer`,
  reason `cut_off` (P2). A larger `max_tokens` changes every cache key and needs a new recording.
- **LQHS is low.** The quadrant scores 4.0% (2 of 50). A read-only diagnosis is in
  `bench/results/schema/lqhs-diagnosis.md`.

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
   stores the response on a miss, `dag-agent:src/replay/mod.rs:639`). (resolved by item 00, How, 2026-12-22)
2. (plan stage) How the DDL is split into statements (see Risks). (resolved by item 00, How, 2026-12-22)
3. (plan stage) The bootstrap's seed and number of resamples, and where the temperature setting
   is stored next to the caches (dag-agent's cache does not hold it). (resolved by item 00, How, 2026-12-22)

## How

Plan written 2026-12-22. Paths under `src/` and `tests/` are new files; `dag-agent:` citations
are to dag-agent 0.1.1 as in the header.

### Plan decisions (person, 2026-12-22)

Taken by the project owner on the first version of this plan. They settle how 00.11 and 00.18 are
applied; the approved text above is unchanged.

- **P1 — Query limit.** A model query is scored against a deterministic SQLite instruction limit
  (a progress handler counting virtual-machine instructions); a query that exceeds it is `invalid`.
  The limit is recorded in `run.toml`. A 30 s wall-clock limit stays only as a safety net: if it
  fires, the eval stops with an error (a machine problem) and the query is never scored. Replays
  must give identical outcomes on any machine.
- **P2 — Cut-off replies.** A reply cut off at `max_tokens` scores `no_answer` with reason
  `cut_off`; it is not a failed call. If dag-agent 0.1.1 does not cache such a reply, the outcome
  is recorded so that a replay reproduces it.
- **P3 — Bare SQL.** If a reply has no fenced block, it is accepted when the whole reply parses as
  one read-only query with `sqlparser`; otherwise it is `no_answer`.
- **P4 — Branch.** Build branches start from `main`.

### Build decisions (person, 2026-12-22)

Taken by the project owner during the build, where the approved plan could not be followed as
written.

- **B1 — Empty fields in NOT NULL columns.** An empty CSV field loads as `NULL`, except in a
  column the DDL declares `NOT NULL`, where it loads as `''` (empty text). Reason: the plan's
  "an empty field loads as `NULL`" is rejected by SQLite for four columns that are empty in
  every row of their CSV, and the DDL text is never rewritten. No gold query uses these columns
  (checked 2026-12-22). The report lists every column where the rule applied, and
  `tests/harness.rs::ddl_parses_and_uncovered_csvs_are_reported` asserts that list is exactly
  `Agreement_Party_Role.Effective_Date`, `Policy_Amount.Geographic_Location_Identifier`,
  `Policy_Coverage_Detail.Coverage_Identifier` and `Policy_Coverage_Detail.Coverage_Part_Code`,
  so a data or DDL change that adds to it fails the test.
- **B2 — SQLite's clock is pinned.** Model SQL runs with SQLite's "now" fixed to the recording
  date, midnight UTC, recorded as `clock` in `run.toml` (`2026-12-22` for the committed
  baseline). It covers `CURRENT_DATE`, `CURRENT_TIME`, `CURRENT_TIMESTAMP`, `'now'` in every
  date/time function, and the date/time functions called with no time value. Reason: four
  recorded replies read the clock, so without a pin a replay on a later date runs them against
  a different "now" (found by the LQHS diagnosis, 2026-12-22). The four replies return the same
  rows for any "now" between 2010 and 2040, so the committed baseline replays byte for byte.

  *Plan note (mechanism).* Query connections open the database through a VFS that wraps the
  platform's default VFS and replaces only `xCurrentTime` and `xCurrentTimeInt64` with the
  pinned instant. Every SQLite "now" (the three keywords, `'now'` and the argument-less
  date/time functions) reads its time from the connection's VFS (`sqlite3StmtCurrentTime` →
  `sqlite3OsCurrentTimeInt64`), so one hook covers all forms and the SQL text runs as written.
  Rewriting the query with `sqlparser` was rejected: it has to list every form (a missed one,
  such as `date()` with no argument, reads the real clock), and re-printing the SQL can change
  what runs. The VFS needs `unsafe` FFI (`rusqlite::ffi`, already linked); it lives in
  `src/bench/clock.rs` with a `// SAFETY:` comment on each block. One VFS is registered per
  distinct pinned date and kept for the life of the process. `run.toml` without `clock` is
  refused with a message; a `--record` run that starts a cache writes today's UTC date.
  Remaining gap: the `'localtime'` modifier still reads the machine's time zone; no recorded
  reply uses it (checked 2026-12-22). Tests: `clock_is_pinned` checks each form.

### Answers to the plan-stage questions

1. **Replay-only by default.** `ontoform eval` never calls a provider unless `--record` is given.
   Without it the inner executor behind `CachedExecutor` is `ReplayOnly`, which fails every call
   with "cache miss in replay mode: arm `schema`, question `<id>`, run NN". `CachedExecutor` caches
   no errors (`dag-agent:src/replay/mod.rs:620`, `:639`), so a replay can never append to a
   committed cache. The same executor is the "inner executor that fails on any call" of AC6/AC10.
2. **Splitting the DDL.** The file is cut before every line whose first non-blank text is
   `CREATE TABLE` (ASCII case-insensitive). Each piece keeps its exact text (no trimming inside,
   trailing blank lines dropped) and is parsed on its own with `sqlparser`'s `SQLiteDialect`.
   Text before the first `CREATE TABLE` must be blank or comments, otherwise the split fails with
   the line number. This lives in `src/schema/`, built in every configuration, so item 01's
   `check` reuses it.
3. **Bootstrap and temperature.** Two-stage resampling: draw 44 questions with replacement, then
   for each drawn question draw its N runs with replacement; accuracy is the mean of the drawn
   replies.    10,000 resamples, seed `20261222`; the interval is symmetric order statistics of the 10,000
   sorted resample means: the 250th value from the bottom and the 250th from the top (1-based
   ranks 250 and 9,751). The random
   numbers come from a 15-line SplitMix64 in `src/bench/stats.rs`, so no `rand` dependency and
   the sequence cannot change with a crate upgrade. Item 03 uses the same function (its Decision
   03.3). dag-agent 0.1.1 sends no temperature at all (`grep -rn temperature src` in dag-agent
   finds nothing), so the recorded setting is the string `not set (provider default; dag-agent
   0.1.1 sends none)`. It is stored in `bench/cache/schema/run.toml`, written by the first `--record`
   run after all checks pass and before its first call (to a temporary file, then renamed), so a
   run that fails part-way still leaves it, with the model, the run count, the node ID, the preamble hash, `max_tokens`, the query
   instruction limit, the SQLite version and the ontoform version (the ontoform version is
   recorded only, never refused).

### Design

**Command.** `ontoform eval --arm schema` (item 03 adds the other arms and makes all three the
default). Flags: `--record` (allow live calls on a miss), `--model openai:<exact-name>` (required
with `--record`; on replay read from `run.toml` and, if also given, must match), `--runs N`
(default 5; on replay from `run.toml`), `--context-limit BYTES` (default 65,536),
`--query-instruction-limit N` (default 100,000,000; P1), `--bench-dir` (default `bench/`). The Markdown report
goes to stdout. `run.toml` fixes every input that decides a score (model, runs, node ID, preamble hash,
`max_tokens`, query instruction limit, SQLite version): a `--record` run with an existing
`run.toml` (a resume, AC16) and a replay both refuse with exit code 2, before any call, if
`--model`, `--runs` or `--query-instruction-limit` is given and differs from it, or if the built
preamble hash, `max_tokens` or the linked SQLite version (`rusqlite::version()`) differs.
Instruction counts can change between SQLite versions, so a replay under another SQLite is
refused rather than allowed to score differently. If `bench/cache/schema/` holds any cache file
but no `run.toml`, every run (record or replay) refuses with exit code 2, since the configuration
of those files is unknown. So a resume can never mix two configurations in
one arm, and the reported model is the one every cached reply was recorded with. Exit codes: 0 success; 2 refused before any call (checksum mismatch, alias model,
oversized context, bad flags, a flag that contradicts `run.toml`, cache files without `run.toml`, gold query with no
override, gold query over the instruction limit); 1 any other failure,
including a failed LLM call (00.18), a replay cache miss, or the 30 s wall-clock safety net
firing (P1).

**Prompt (fixed for item 03, its AC5).** One dag-agent `NodeSpec` per reply:
- `id = "answer"`; `agent.model` = the model string; `agent.preamble` = a fixed instruction
  (constant `PREAMBLE` in `src/bench/prompt.rs`): answer with exactly one SQLite `SELECT` query in
  a fenced ```` ```sql ```` block; `budget.max_tokens = 2048`, `max_tool_calls = 0`, `timeout_ms = 60_000`, no tools.
- `inputs = ["context", "question"]`, with `context` = the DDL text verbatim and `question` =
  the question's `QandA:prompt`. dag-agent sends `## context\n\n<ddl>\n\n## question\n\n<q>`
  (`dag-agent:src/nodes/llm.rs:394`). Item 03 changes only the `context` value.
- `RunContext { document: None }`, so dag-agent's 8,000-character document cut
  (`dag-agent:src/nodes/llm.rs:29`) never applies (X3).
- The context size checked against the limit (00.15) is the byte length of the preamble plus the
  user message as `dag_agent::nodes::user_message` builds it (`dag-agent:src/nodes/llm.rs:349`),
  i.e. everything the arm sends. It is checked for every question before the first call.

The prompt contains no run number and no temperature, so the cache key
(`dag-agent:src/replay/mod.rs:236`) of run 1 and run N of a question is identical; only the file
differs (X1).

**Runs and caches (X1).** For each question in file order and each run `1..=N`, the harness makes (on replay, only after
checking the file exists, since `ResponseCache::new` creates parent directories,
`dag-agent:src/replay/mod.rs:209`; a missing file is a replay miss, exit code 1)
`ResponseCache::new(bench/cache/schema/<IQ-id>/run-NN.jsonl)` and a fresh `CachedExecutor` over it,
and calls `execute` once. Calls are sequential: deterministic order and no concurrency code (a
full live record is 220 calls). The question ID is the local name of the question's subject in
`acme-benchmark.ttl`, e.g. `IQ_cea56ea8627729b96f12fb4714aa7547`. A cut-off reply is not an error
(P2, see "Cut-off replies" below). The first error stops the run, naming question and run; no report is written; a re-run finds earlier runs in their files and
calls the provider only for the missing ones (AC16). The recorded date is taken from the `ts` of
the entries (`dag-agent:src/replay/mod.rs:50`), read with `CacheEntry::from_json_line`
(`dag-agent:src/replay/mod.rs:134`), printed as `YYYY-MM-DD` or a range; never the replay clock.

**Reading the questions.** `acme-benchmark.ttl` is read as text (as item 03 reads `insurance.ttl`,
its Decision 03.1), with a small reader for the shape this file has: `@prefix` lines, then blocks
separated by blank lines, each a subject line followed by `predicate object ;` lines ending in
` .`; literals are one-line `"..."` strings with the escapes `\n`, `\t`, `\"`, `\\` (checked on
2026-12-22: no `"""` literals, 44 `QandA:Inquiry`, 45 `dwt:SqlQuery`). It keeps subjects of type
`QandA:Inquiry` (with `QandA:expects` list and `QandA:prompt`) and `dwt:SqlQuery` (with
`QandA:queryText` and `dct:title`); anything else it does not understand inside a kept block is an
error with the line number. A question's quadrant is the title prefix before `:` of its SQL gold
queries; SPARQL queries are ignored (00.8).

**Loading the data.** In order: verify checksums (AC3), split and parse the DDL, create an
in-memory SQLite database, run `PRAGMA foreign_keys = OFF` explicitly (the DDL's foreign keys
name tables it does not define, and the bundled SQLite's compile-time default is not relied on),
run each `CREATE TABLE` statement's original text, then load each CSV
whose file stem equals a table name (ASCII case-insensitive) with the `csv` crate: header names map
to DDL columns case-insensitively (an unknown header is an error), an empty field loads as `NULL`,
any other field as text left to SQLite's column affinity. The other 16 CSV files are listed, not
loaded. Each loaded table's row count must equal its CSV's data-row count, or loading fails. The
database is then written to a temporary file with `VACUUM INTO`; every later connection opens that
file with `SQLITE_OPEN_READ_ONLY` (00.19). If SQLite rejects a DDL
statement's original text, the build stops and asks the person; the text is not rewritten.

**Running SQL.** Read-only files do not stop a connection from changing its own state: `CREATE
TEMP TABLE claim ...` succeeds on a read-only connection and would hide `main.claim` from later
queries, and `ATTACH` or `PRAGMA` also leave state behind. So:
- all gold (or replacement) results are computed once, before any model query, on their own
  connection, and kept in memory. They run under the same instruction limit and wall-clock net; a
  gold query that exceeds the limit is an error with exit code 2 naming the question, before any
  call, and the net firing is an error with exit code 1. Neither is ever scored;
- every model query runs on a fresh read-only connection that is closed afterwards;
- a statement for which rusqlite's `Statement::readonly()` (`sqlite3_stmt_readonly`) is false is
  not stepped and scores `invalid` (00.19), which covers `CREATE TEMP` and all DML. SQLite reports
  `ATTACH`, `DETACH`, `BEGIN` and some setting `PRAGMA`s as read-only, so those run; the fresh
  connection throws their effect away, and such a reply scores by its (usually empty) result,
  normally `wrong`, not `invalid`;
- one statement per reply: rusqlite's `prepare` refuses a second statement, which is `invalid`;
- a progress handler, called every 1,000 SQLite virtual-machine instructions, counts them and
  aborts the query once the count passes the instruction limit, so counts are multiples of 1,000
  and the limit is enforced to within 1,000 instructions: `invalid` (P1). The same handler
  checks elapsed time; past 30 s it aborts and the eval stops with an error naming the question and
  run, without scoring that reply or writing a report (P1). An instruction count depends only on
  the query, the data and the SQLite version, and all three are fixed for a replay, so the outcome
  is the same on every machine.

Results are rows of `Value` (`Null`, `Integer`, `Real`, `Text`, `Blob`).

**Extracting SQL (00.11, P3).** In order:
1. a cached reply that starts with the cut-off marker (below) is `no_answer`, reason `cut_off`;
2. the first fenced block tagged `sql` (case-insensitive), else the first untagged fenced block;
   an empty block is `no_answer`, reason `no_sql`;
3. with no fenced block, the whole reply (trimmed) is the SQL if `sqlparser`'s `SQLiteDialect`
   parses it as exactly one statement, that statement is a `Statement::Query`, and its body and
   every nested query body, CTE and set-operation side contain only `SetExpr::Select`, `Query`,
   `SetOperation`, `Values` or `Table`. sqlparser 0.64 also allows `Insert`, `Update`, `Delete`
   and `Merge` as a query body, so `WITH c AS (SELECT 1) DELETE FROM claim` is a `Query`; the
   body check rejects it. Otherwise `no_answer`, reason `no_sql`.

Execution still applies the `Statement::readonly()` check to whatever is extracted.

**Cut-off replies (P2).** dag-agent 0.1.1 does not cache them: `RigNodeExecutor` returns
`Err(NodeError::BudgetExhausted(..))` when the finish reason is `Length`
(`dag-agent:src/nodes/llm.rs:273`), and `CachedExecutor` stores only an `Ok` response (the `?`
at `dag-agent:src/replay/mod.rs:639` returns before `put`). So ontoform records the outcome itself,
inside the cache: a small executor `RecordCutOff` wraps the live executor and sits *inside*
`CachedExecutor` (`CachedExecutor::new(Box::new(RecordCutOff::new(live)), cache)`). It turns
`Err(BudgetExhausted(message))` into `Ok(NodeResponse::new(CUT_OFF_MARKER + message))`, which
`CachedExecutor` then stores like any reply, but only for dag-agent's two cut-off messages: one
starting `reply was cut off at ` (`dag-agent:src/nodes/llm.rs:274`) and rig's
`FinishReason::Length.no_answer_message()` (`dag-agent:src/nodes/llm.rs:410`). ontoform does not
depend on rig at run time and dag-agent does not re-export it, so the second text is a constant,
`RIG_LENGTH_NO_ANSWER`, copied from rig 0.47.2 (defined in its `rig-core` crate, `src/completion/request.rs:282`): "the model
produced no answer and stopped with finish_reason=Length; the turn ran out of output budget before
producing one — raise max_tokens for this request". A unit test with `rig = "0.47"` as a
dev-dependency only (already in the tree through dag-agent's `rig = "0.47"`,
`dag-agent:Cargo.toml:25`; it resolves to the same `rig` 0.47.x, so nothing new is compiled, and
step 10 checks that `cargo tree -d -e normal,dev --features eval` lists only one `rig` version) asserts the constant equals
`rig::completion::FinishReason::Length.no_answer_message()`, so a rig upgrade that changes the text
fails the build instead of silently turning cut-offs into failed calls. Both messages are compared
exactly; with one provider they reach `RecordCutOff` unchanged (`prompt_error` via
`dag-agent:src/nodes/retry.rs:165`, then `after` with no earlier turns,
`dag-agent:src/nodes/failover.rs:262`). Any other `BudgetExhausted` passes through as a failed
call. `CUT_OFF_MARKER` is
`"\u{0}ontoform:cut_off\u{0}"`. A live `Ok` reply that itself starts with the marker is turned
into `Err(NodeError::ValidationError(..))` inside `RecordCutOff` (exit code 1, like any failed
call), before it returns to `CachedExecutor`, so it is never cached
(`put` runs only after an `Ok`, `dag-agent:src/replay/mod.rs:639`): the run stops as on a failed
call, and no real reply can be read as a cut-off on replay. A replay returns the marker from the cache and scores `no_answer` / `cut_off` with no
call. The node has no tools and its `budget.max_tool_calls` is set to 0; the other sources of
`BudgetExhausted`, rig's turn limit (`dag-agent:src/nodes/llm.rs:406`) and the wasm tool runner,
are not matched by the two messages and stay failed calls. Other
errors (`Timeout`, `ProviderError`, …) pass through unchanged and stay failed calls (00.18).

**Scoring (00.4, 00.10, 00.14, 00.16).**
- Ordered or not: parse the scoring SQL (replacement if overridden) with `SQLiteDialect`; ordered
  when the top-level `Statement::Query` has an `order_by`.
- Values: `Integer` and `Real` compare as numbers, equal when `|a−b| ≤ 1e-6·max(|a|,|b|)`;
  `Text`, `Blob` and `Null` compare exactly; a number never equals text.
- Multiset: sort both row lists by a fixed total order (numbers before text, numbers by value),
  then compare pairwise with the tolerance. Sorting depends only on the multiset, so row order
  never matters. Known edge: two rows within 1e-6 of each other can sort differently and give a
  false `wrong`; with this data's 2-decimal amounts it cannot happen, and it is stated in the code.
- Columns: counts must match. Candidate gold columns for each answer column are those whose sorted
  values match; a backtracking search tries only candidate assignments and accepts the first that
  makes the row multisets (or sequences) equal.
- Two gold queries: `correct` if either matches.

**Report (AC8).** Markdown, fixed field order, accuracies printed as percentages with one decimal
(`{:.1}`) and counts as integers, no other float formatting, rendered from cached replies, the database and
`run.toml` only. Overall and per quadrant: questions, `correct`/`wrong`/`invalid`/`no_answer`,
accuracy, mean accuracy with 95 % bootstrap CI, seed and resample count; overridden questions;
unloaded CSV files; model, the line "model name as requested; the provider-reported name is not
available in dag-agent 0.1.1" (00.17), temperature, recorded date, runs, cache directory. The cache directory is printed as `bench/cache/schema`, relative to the
bench directory's parent, never as an absolute path. The query limit is printed as "SQLite
instruction limit N (plan decision P1, which replaces 00.18's 5 s limit)". The `no_answer` count is
split by reason (`cut_off`, `no_sql`), the query instruction limit and SQLite version are printed,
and every reply that hit the instruction limit is listed by question and run. Committed expected copy:
`bench/results/schema/report.md`.

### Files and public API

New: `Cargo.toml`, `Cargo.lock`, `src/lib.rs`, `src/main.rs`, `src/schema/{mod,ddl,error}.rs`,
`src/bench/{mod,error,data,questions,overrides,db,extract,score,stats,prompt,run,report}.rs`,
`tests/harness.rs`, `tests/fixtures/harness/` (small mock-recorded caches with their `run.toml`), `tests/common/mod.rs`
(`CountingExecutor`, which counts calls and answers from a map, and `FailingExecutor`, which returns a chosen `NodeError` on call k or on every call; `MockNodeExecutor` counts nothing, `dag-agent:src/nodes/mock.rs:15`),
`bench/acme/` (vendored from `ACME_Insurance/` at `0b75eb6`, keeping its paths: `DDL/ACME_small.ddl`,
the 29 `data/*.csv`, `data/data.world_P&C_Insurance_Ontology_V1.r2rml`,
`ontology/insurance.ttl`, `investigation/acme-benchmark.ttl`, which are the 288,532 bytes of the
Lightweight row; plus `LICENSE`, `NOTICE`, `SHA256SUMS`,
`gold-overrides.toml`; `SHA256SUMS` covers every other file, `gold-overrides.toml` included).
After the live recording (step 13): `bench/cache/schema/**`, `bench/results/schema/report.md`.
Changed: `.claude/scripts/verify.sh` (step 1: clippy and tests also with `--features eval`;
step 13: the replay step replacing the TODO), `README.md` credit line already present, unchanged.

Public API (library crate `ontoform`, all `///`-documented):
- always: `schema::Schema`, `schema::Table`, `schema::split_ddl(&str) -> Result<Vec<&str>, SchemaError>`,
  `schema::parse_ddl(&str) -> Result<Schema, SchemaError>`, `schema::SchemaError`.
- feature `eval`: `bench::Quadrant`, `bench::Question`, `bench::load_questions`,
  `bench::verify_checksums`, `bench::Database` (`load`, `query`), `bench::Outcome`,
  `bench::extract_sql`, `bench::NoAnswerReason`, `bench::RecordCutOff`, `bench::score`, `bench::bootstrap_ci`, `bench::Arm`, `bench::RunConfig`,
  `bench::run_arm(config, executor_factory) -> Result<ArmResult, BenchError>`,
  `bench::render_report`, `bench::BenchError` (with `exit_code()`). The executor is injected so
  tests pass `MockNodeExecutor`, `CountingExecutor` or `FailingExecutor`; the CLI passes `RigNodeExecutor` or
  `ReplayOnly`.

### Dependencies and features

`[features] default = []` (item 07 later sets its own defaults; `eval` stays off). Always, because the
always-built `schema` module and the CLI need them: `sqlparser = { version = "0.64",
default-features = false }` (01.7), `clap = { version = "4.6", features = ["derive"] }`,
`thiserror = "2.0"`, `anyhow = "1.0"`. Optional, enabled only by `eval`: `dag-agent = { version =
"0.1", default-features = false }`, `rusqlite = { version = "0.44", features = ["bundled", "hooks"] }` (`hooks` provides
`Connection::progress_handler`, needed for P1),
`csv = "1.4"`, `tokio = { version = "1.54", features = ["rt", "macros"] }`, `tempfile = "3.27"`,
`sha2 = "0.11"` (checksums), `serde = { version = "1.0", features = ["derive"] }` and `toml =
"0.8"` (`run.toml`, `gold-overrides.toml`), plus `"sqlparser/visitor"` (table names in gold SQL),
so item 01's features-off containment (its Lightweight row) holds. So `eval = ["dep:dag-agent",
"dep:rusqlite", "dep:csv", "dep:tokio", "dep:tempfile", "dep:sha2", "dep:serde", "dep:toml",
"sqlparser/visitor"]`. Dev: `proptest = "1.12"`, `tokio` with `test-util`, `rig = "0.47"` (only for the test that pins
`RIG_LENGTH_NO_ANSWER`; resolves to the rig dag-agent already uses). `tests/harness.rs` has
`required-features = ["eval"]`. Versions checked against crates.io on 2026-12-22. The bundled
SQLite adds a C compile to `eval` builds only; step 12 records the cold `cargo build --release
--features eval` time with machine and date. Binary size is not estimated: step 12 measures the
stripped release binary with default features and with `eval` and records both here. There is no
earlier binary, so the default-feature size is also sqlparser's cost, and item 01's "before"
measurement is told to take it from here.

Measured in step 12 (2026-12-22, Intel Core i5-10300H, 8 threads, WSL2, rustc 1.100.1, each a
cold `cargo build --release` into an empty target directory, stripped with `strip`):

| Build | Stripped binary | Cold release build |
|---|---|---|
| default features | 772,512 bytes | 72.1 s |
| `--features eval` | 21,743,624 bytes | 331.7 s |

`cargo tree -d -e normal,dev --features eval` lists one `rig` version (0.47.2).

### Cache and determinism

- Every model call goes through `CachedExecutor` over `ResponseCache` (step 10); the CLI never
  holds a `RigNodeExecutor` outside it. AC10 checks with a failing inner executor.
- Replay needs no key: `ReplayOnly` never reads the environment.
- Committed caches are written only by a person's `--record` run (step 13). Key inputs (node ID,
  preamble, inputs, model, `max_tokens`) are constants or come from `run.toml`; changing any of
  them invalidates the caches, so AC6 then fails loudly rather than drifting.
- The bootstrap seed is a constant, the report has no wall-clock field, and question order is file
  order, so the report is byte-identical across replays.
- **Cut-off replies** are cached as a marker response through `RecordCutOff` inside
  `CachedExecutor` (P2), so they go through `ResponseCache` like every other reply and replay
  without a call. The cache files stay in dag-agent's format; the marker is only response text.
- **Query limit** is an instruction count (P1), fixed in `run.toml` with the SQLite version, so a
  query's outcome does not depend on the machine. The 30 s wall-clock net never produces a score:
  it can only stop a run with an error.

### Test plan

| Test (`tests/harness.rs` unless noted) | Checks |
|---|---|
| `reads_44_questions_with_quadrants` | AC1 |
| `gold_sql_runs_or_is_overridden` | AC2, incl. the `DATE_DIFF` sign (00.20) |
| `vendored_data_matches_checksums` | AC3: changed, missing and extra file in a temp copy of `bench/`. Library: `run_arm` with `CountingExecutor` returns an error with `exit_code() == 2` naming the file, and the executor saw 0 calls. Binary (`env!("CARGO_BIN_EXE_ontoform")`, no API key set, `--bench-dir` the temp copy): exit code 2, the file named on stderr, no `cache/` directory created. `LICENSE` and `NOTICE` exist |
| `ddl_parses_and_uncovered_csvs_are_reported` | AC4 (13 statements, the 16 names exactly, each loaded table's row count equals its CSV's data rows) |
| `gold_sql_uses_only_loaded_tables` | AC4 (relations via `sqlparser::ast::visit_relations`) |
| `scoring_rules` | AC5, table-driven |
| `baseline_replays_offline` | AC6, against committed caches (ignored until step 13) |
| `one_cache_file_per_run` | AC7: mock-recorded runs in a temp dir with the default (5 files per question) and N = 3; each file holds exactly one entry; `ts` distinct within a question; equal `input_hash` across runs. The prompt check runs on the preamble and user message the harness builds (the cache holds only hashes, `dag-agent:src/replay/mod.rs:81`): byte-identical for run 1 and run N, no `temperature`, no run number. After step 13 the same file/entry/`ts` checks run over the committed 44 × 5 files |
| `report_has_required_fields` | AC8, incl. one reply of each outcome (`no_answer` once per reason), a query over the limit (a never-ending `WITH RECURSIVE` query under a 10,000-instruction limit, `invalid`, P1; AC8's "over the time limit") and a write |
| `instruction_limit_is_deterministic` | P1: the same over-limit query scores `invalid` ten times in a row with the same instruction count; a query under the limit is unaffected; a replay with a different `--query-instruction-limit` or a `run.toml` naming another SQLite version exits 2; with the limit set below the largest gold count measured in step 5, the run exits 2 naming that gold question before any call |
| `wall_clock_net_stops_the_run` | P1: with the net lowered to 1 ms through a test-only constructor and the instruction limit raised, a long query stops the run with an error naming question and run, and no report is written |
| `cut_off_reply_is_recorded` | P2 (`FailingExecutor` can return a chosen `NodeError`): for both cut-off messages, a `FailingExecutor` returning `BudgetExhausted` behind `RecordCutOff` and `CachedExecutor` gives `no_answer`/`cut_off`, the cache file holds the marker, and a replay with `ReplayOnly` gives the same outcome with no call; `ProviderError` and a `BudgetExhausted` with another message still stop the run; a live reply starting with the marker stops the run and its cache file is still missing or empty |
| `refuses_alias_model` | AC9. Library: `run_arm` with `CountingExecutor` refuses `openai:auto`, `openai:latest` and `openai:x-latest` with `exit_code() == 2` and 0 calls, and accepts an exact version name. Binary (no API key, `--record`, temp bench dir): exit code 2, the model named on stderr, no `cache/` directory created |
| `no_call_bypasses_cache` | AC10: fixture caches + failing executor; then committed caches after step 13 |
| `cache_within_size_limit` | AC11: ≤ 10,000,000 bytes under `bench/cache/` |
| `oversized_context_fails` | AC12: default and a changed limit, through the library (0 calls) and the binary (exit code 2, arm named on stderr) |
| `spec_results_match_replay` | AC13 (ignored until step 13) |
| `model_sql_cannot_write` | AC14: recorded replies `DELETE FROM claim` and `CREATE TEMP TABLE claim AS SELECT * FROM main.claim LIMIT 0` both score `invalid`; afterwards every gold query is run again on a new read-only connection and its result equals the stored one |
| `two_gold_and_column_rules` | AC15 |
| `failed_call_stops_and_resumes` | AC16: `FailingExecutor` on call k, then `CountingExecutor` called exactly for the missing runs; after the failed first run `run.toml` exists, and a resume with a different `--model` or `--runs` exits 2 before any call; cache files without `run.toml` exit 2 |
| unit `src/schema/ddl.rs` | split keeps text; leading non-comment text errors |
| unit `src/bench/questions.rs` | escapes; unknown predicate errors with line |
| unit `src/bench/run.rs` `rig_length_message_is_pinned` | P2: `RIG_LENGTH_NO_ANSWER == rig::completion::FinishReason::Length.no_answer_message()` (step 10) |
| unit `src/bench/extract.rs` | tagged, untagged, empty block, bare `SELECT` accepted, bare `WITH … SELECT` accepted, bare `DELETE` / bare `WITH c AS (SELECT 1) DELETE FROM claim` / two statements / prose with SQL inside → `no_answer`/`no_sql` (P3), marker → `cut_off` |
| proptest `src/bench/score.rs` | shuffling rows (unordered) or columns never changes the verdict; `score(a,b) == score(b,a)` for unordered |
| proptest `src/bench/stats.rs` | same seed → same interval; `0 ≤ lower ≤ upper ≤ 1` |

### Steps (one commit each)

1. On `feat/00-acme-harness`, branched from `main` (P4). Crate skeleton: `Cargo.toml` with features, `lib.rs`, `main.rs` with the clap stub,
   `verify.sh` runs clippy and tests with `--features eval` as well.
2. Vendor `bench/acme/` with `LICENSE`, `NOTICE`, `SHA256SUMS`; `bench::data` checksum check. AC3.
3. `schema::split_ddl` / `parse_ddl` with unit tests; `bench::db` load and uncovered-CSV list. AC4 (first test).
4. `bench::questions` reader. AC1.
5. Read-only reopen and the instruction limit with its wall-clock net (P1); `gold-overrides.toml` with the `DATE_DIFF` replacement (written
   from the data's actual date format; any further failing gold query stops the build for the
   person, 00.5); gold results computed once on their own connection. AC2, AC4 (second test).
6. `bench::score` with proptests. AC5, AC15.
7. `bench::extract` with the bare-SQL rule (P3), outcome classification with `no_answer` reasons, `Statement::readonly()` refusal, fresh connection per
   model query. AC14.
8. `bench::stats` bootstrap with proptests.
9. `bench::prompt`: node spec, context limit, alias deny-list. AC9, AC12.
10. `bench::run`: per-run caches, `ReplayOnly`, `RecordCutOff` (P2), `run.toml`, fixture caches from a mock. AC7, AC10 (fixtures), AC16.
11. `bench::report`. AC8.
12. CLI wiring and exit codes; measure stripped release binary sizes and record them here.
13. **Stop for the person.** They run
    `cargo run --release --features eval -- eval --arm schema --record --model openai:<exact-version>`
    with a key set, commit `bench/cache/schema/` and `bench/results/schema/report.md`, and fill
    the Results table. Then: un-ignore `baseline_replays_offline` and `spec_results_match_replay`,
    extend `no_call_bypasses_cache` and `cache_within_size_limit` to the committed caches, and add
    the replay step to `verify.sh`, and run `one_cache_file_per_run`'s checks over the committed
    files. Until this step is done AC6, AC11 (on real caches) and AC13
    are reported as not met, and AC7 and AC10 as met on fixtures only.

### For the person

- The default instruction limit (100,000,000) is chosen, not measured. Step 5 measures the
  instruction count of every gold and replacement query and records the largest here; if the
  largest is above 1 % of the default, the build stops and asks before going on.
  Measured 2026-12-22 (step 5, `gold_sql_runs_or_is_overridden`): every gold and replacement
  query finishes before the first progress-handler call, so the largest recorded count is 0
  (fewer than 1,000 instructions each), far below 1 % of the default.
- The three questions of the first plan version are settled by P1–P3.
- Build state (2026-12-22): steps 1–13 are done. The person recorded the baseline (commit
  `64e0598`). The replay tests are no longer ignored, `verify.sh` replays the committed
  caches offline, and AC7 and AC10 now also run over the committed caches. All 16 criteria are
  ticked.
- Build choices, all accepted by the person on 2026-12-22 (none changes an acceptance
  criterion):
  - `async-trait = "0.1"` is an optional `eval` dependency, needed to implement dag-agent's
    `NodeExecutor`. It is already compiled for dag-agent, so nothing new is built.
  - Entries in `gold-overrides.toml` also name the gold query they replace (`query`), for the
    question with two gold queries. The two rulings of 2026-12-22 are recorded there: the
    `DATE_DIFF` rewrite, and `#` comments changed to `--` in `query-a810b049-…`.
  - Three `QandA:prompt` values are written as two literals each, and the two differ only in
    whitespace. The reader takes the first literal. If the literals differ once runs of
    whitespace are collapsed, reading fails. Item 03 reads prompts the same way. The report
    lists these questions (`IQ_7321ddad…`, `IQ_205ac9d7…`, `IQ_6f7ead3b…`).
  - Query connections also set `PRAGMA foreign_keys = OFF`. With foreign keys on, the bundled
    SQLite fails to prepare a `DELETE`, so it would score as an error rather than as a write.
  - In a build without `eval`, `ontoform eval` exits 1 with "rebuild with --features eval".
  - A `--record` resume takes the model from `run.toml`, so `--model` is needed only on the
    first recording. A replay with no `run.toml` exits 2 ("nothing recorded").
  - Fenced SQL (person's ruling, 2026-12-22, replacing the plan's `sql`-only rule): the first
    block tagged `sql` or `sqlite` (ASCII case ignored) is the SQL; only if there is none, the
    first untagged fenced block. The chosen block runs as written, so a fenced write or a broken
    query still scores `invalid` (AC14 and 00.11 hold). The read-only parse stays the rule for
    bare replies only (P3).
