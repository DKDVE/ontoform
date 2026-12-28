# Backlog

These are the inputs for the specs: the goal of each item and the questions its spec must settle.
They are starting points, not decisions. There is no code yet, so claims about the code do not
exist; claims about dag-agent, rmcp or the benchmark must be checked against the published crate
or repository before a spec relies on them.

The project goals: **reproducible, lightweight, honest numbers.**

- **Reproducible:** every LLM call goes through dag-agent's `ResponseCache`, and a committed
  cache file replays a run with no API key and no network.
- **Lightweight:** one binary, few dependencies, heavy pieces behind Cargo features.
- **Honest numbers:** every benchmark number names its model, date, run count and cache file,
  and results are reported whether or not they favour ontoform.

The benchmark is ACME Insurance from
[datadotworld/cwd-benchmark-data](https://github.com/datadotworld/cwd-benchmark-data)
(Apache-2.0). On 2026-12-22 its `ACME_Insurance/` folder held a Postgres DDL
(`DDL/ACME_small.ddl`), CSV data and an R2RML mapping (`data/`), the hand-built reference
ontology (`ontology/insurance.ttl`) and the questions (`investigation/acme-benchmark.ttl`).

---

## 00 — ACME harness and schema-only baseline

**Goal:** a reproducible harness that loads the ACME data, asks an agent every benchmark
question with the database schema only, and scores its answers, so later items have a baseline
to beat.

To settle in the spec:
- How the data is obtained: vendored at a pinned commit, a git submodule, or downloaded and
  checked by hash. What the Apache-2.0 licence requires (NOTICE, attribution) in each case.
- Which database runs the queries (SQLite, DuckDB, Postgres in a container), and how the
  Postgres DDL and CSVs load into it without changing their meaning.
- How the questions and expected answers are read from `acme-benchmark.ttl`, how many there
  are, and how they split by question and schema complexity.
- What counts as a correct answer: exact result-set match, order-insensitive match, numeric
  tolerance. Who decides when the benchmark's own answer looks wrong.
- Which model(s), how many runs per question, and how variance across runs is reported.
- Where the replay cache and the recorded results live in the repository, and their size.
- Whether the agent writes SQL only, or SPARQL too (the reference ontology comes with R2RML).

## 01 — Ontology model (TOML) and `check`

**Goal:** a TOML format for concepts, relationships, metrics and rules that reads well in a
pull request, and `ontoform check`, which validates it deterministically and never calls an LLM.

To settle in the spec:
- The shape of the file: one file or many, keys and ordering, how a concept maps to tables and
  columns, how a metric is defined (SQL expression, aggregation, filters), how a rule is written.
- What `check` validates: unique and resolvable names, references to tables and columns that
  exist in the schema, relationship cardinality, metric expressions that parse, rules that
  reference known concepts.
- Where the schema comes from for `check`: a DDL file, a live connection, or a snapshot file.
- Diagnostic format (human and machine-readable), exit codes, and whether warnings can fail CI.
- Whether `check` also normalises formatting (a `fmt` mode), so diffs stay small.
- Versioning of the format itself, and how an older file is handled.

## 02 — `extract` via dag-agent

**Goal:** `ontoform extract` drafts an ontology file from a schema and docs with a dag-agent
pipeline, every LLM call recorded in a `ResponseCache` so a draft can be replayed byte for byte.

To settle in the spec:
- The pipeline's nodes (for example: concepts, relationships, metrics, rules, then a merge) and
  what each node sees as input.
- Which inputs count as "docs": README files, column comments, a glossary, free text.
- How the output is made valid TOML that passes `check`, and what happens when it does not
  (repair loop, partial output, failure). Every repair attempt also goes through the cache.
- Whether `extract` can update an existing ontology without discarding human edits.
- How the ACME reference ontology is kept out of the inputs, so item 03 does not measure leakage.
- Which dag-agent 0.1 public API it uses, and what it must do if that API is missing something.

## 03 — `eval`: baseline, generated and reference ontologies

**Goal:** `ontoform eval` runs the ACME harness three ways — schema only, the generated
ontology from 02, and the benchmark's hand-built reference ontology — and reports accuracy side
by side with model, date, run count and cache file.

To settle in the spec:
- How the reference ontology (`insurance.ttl`, OWL) is given to the agent on equal terms with
  the generated one: converted to ontoform TOML, or both served as Turtle, or both over MCP (04).
- How the ontology reaches the agent in each arm: in the prompt, through MCP tools, or both; and
  that every arm gets the same model, prompt template and budget otherwise.
- The report format (table in the README, JSON for CI) and what is committed.
- Which differences count as real: confidence intervals or a stated minimum number of runs.
- What is reported per complexity quadrant, and how failures (no answer, invalid SQL) are counted.

## 04 — `serve` over MCP

**Goal:** `ontoform serve` exposes an ontology to agents over MCP using rmcp, so an agent can
look up concepts, relationships, metrics and rules instead of reading the whole file.

To settle in the spec:
- The tools and resources it exposes (for example: search concepts, get a concept, list metrics
  with their SQL, explain a relationship) and their input and output schemas.
- Transport: stdio, HTTP, or both, and which is the default.
- Whether it serves the ontology only or also runs queries against the database.
- Whether it reloads the file when it changes, and what happens if the new file fails `check`.
- Which rmcp version, and whether the server sits behind a Cargo feature.

## 05 — `export` to RDF/OWL (Turtle)

**Goal:** `ontoform export` writes the ontology as RDF/OWL in Turtle, so it can be used by
existing semantic tooling and compared with the ACME reference ontology.

To settle in the spec:
- The mapping from TOML to OWL: classes, object and datatype properties, how metrics and rules
  (which OWL has no direct construct for) are represented, and the base IRI.
- Whether it also writes R2RML mappings from concepts to tables.
- Deterministic output: stable ordering and blank-node naming, so the same TOML gives the same
  bytes.
- Whether to depend on an RDF crate or write Turtle directly, and how the output is validated
  (parse it back, or check it with an external tool in CI).
- Whether import from Turtle (the reverse direction) is in scope or a later item.

## 06 — `diff` and a GitHub Action

**Goal:** `ontoform diff` shows what changed between two versions of an ontology in business
terms (concept added, metric definition changed), and a GitHub Action runs `check` and posts that
diff on pull requests.

To settle in the spec:
- What `diff` compares: two files, two git revisions, or both; and its output formats
  (text, Markdown for a PR comment, JSON).
- How renames are told apart from a removal plus an addition.
- What the Action does: `check` only, `check` plus `diff` comment, and whether it can run
  `eval` from a committed cache. Permissions it needs and how it installs the binary.
- Where the Action lives (this repository or its own), and how it is versioned.

## 07 — Publish 0.1

**Goal:** `cargo install ontoform` works, and the README shows the ACME results with model,
date, run count and cache file.

To settle in the spec:
- Crate metadata, licence, MSRV, and which Cargo features are on by default.
- Whether the library API is public or the crate is binary-only for 0.1.
- Release binary size target and how it is measured.
- What the README states about results, and what it says the numbers do not show.
- Attribution for the ACME benchmark data in the published crate, and whether any of it ships
  in the crate at all.

## 08 — Schema plus ontology arm

**Goal:** an `eval` arm in which the agent gets the DDL and the generated ontology together, the
realistic way to use an ontology, reported next to item 03's `schema`, `generated` and
`reference` arms with the same model, questions, scoring, run count and channel. Added
2026-12-25 by the person when settling item 03's plan, whose `generated` arm gets the draft
alone (item 03, D1).

To settle in the spec:
- How the two are combined in the `context` section (order, labels), and whether the draft's
  header is stripped as in item 03's `generated` arm.
- Whether the combined context fits item 03's 65,536-byte limit (03.8) on ACME, measured.
- Which differences it reports: against `schema` (what the ontology adds to the DDL) and against
  `generated` (what the DDL adds to the ontology), with item 03's interval rule (03.3).
- Whether it reuses the committed `bench/generated/acme-ontology.toml` and its pinned SHA-256.

## 09 — Reference arm mapped to the SQLite copy

**Goal:** a fourth `eval` arm that gets the benchmark's reference ontology with an R2RML mapping
rewritten to name the SQLite copy's tables and columns, so the hand-built ontology is measured
against the database the harness queries. Added 2026-12-25 by the person after item 03's
diagnosis (`bench/results/eval/diagnosis.md`) showed that the benchmark's mapping describes its
hosted database: every table carries the `myinsurancecompany.omg-pc-database.` prefix, 17 of
its 39 queries use tables outside the copy's 13, and 12 mapped column names exist in no table of
the copy. The recorded `reference` arm stays unchanged.

To settle in the spec:
- How the rewrite is made (by hand, or by a script whose output is committed), and that it is
  recorded and reviewed as its own file next to the vendored mapping, which is not edited.
- What happens to the mappings of tables and queries that have no counterpart in the 13-table
  copy: dropped, kept with a note, or something else, decided before recording.
- The arm's name and cache directory, its input pin (item 03, D3), and that it fits the
  65,536-byte context limit (03.8), measured.
- Which differences it reports: against `reference` (what the mapping's names cost) and against
  `generated` and `schema`, with item 03's interval rule (03.3).

## 10 — Output-token limit

**Goal:** measure each arm's cut-off rate at a 2048- and a 4096-token output limit, so a reader
knows how much of each arm's score the limit decides. Added 2026-12-25 by the person after item
03's diagnosis: all arms share item 00's 2048-token limit, which 39 of 660 replies hit, all in
the high-schema-complexity quadrants.

To settle in the spec, before recording:
- Which arms and how many runs at 4096 tokens, and that `max_tokens` is part of every cache key,
  so the 4096 recording is a new set of caches beside the committed ones.
- What is reported per arm and quadrant at each limit: cut-off rate, accuracy and its interval,
  and how the two limits are compared.
- What follows from the result, decided before it is seen: whether a later default changes, and
  that the committed 2048 results stay as recorded.

## 11 — Eval cache hygiene

**Goal:** close three gaps in item 03's offline checks that the rust-reviewer found on
2026-12-25, so a stray or edited file under `bench/` cannot pass unnoticed. Added 2026-12-25 by
the person.

- **AC1 counts every file.** `arms_differ_only_in_context` fails on any file or question folder
  in an arm's cache directory (`bench/cache/<arm>/`) that the arm's `run.toml` does not account
  for: for example a `run-06.jsonl` when `runs = 5`, or a folder for a question the benchmark
  does not have. Today it reads only the expected `run-01` to `run-NN` files of the 44 questions.
- **AC11 reads only the Results table.** `spec_results_match_replay` looks for each Summary row
  between spec 03's `### Results` heading and the next heading, not anywhere in the spec.
- **The schema replay has no provider URL.** `verify.sh`'s "offline replay (schema)" step runs
  with `DAG_AGENT_BASE_URL` unset as well as `OPENAI_API_KEY`, as the "offline replay (eval)"
  step does.

To settle in the spec:
- Which files an arm's cache directory may hold besides `run.toml` and the run files (none
  today), and whether the check covers `bench/cache/` as a whole (an unknown arm directory).
- Whether the same count belongs in item 00's harness tests for the `schema` arm.
- That none of the three changes alters a committed cache, report or number: they tighten
  checks only.

## 12 — CI for this repository

**Goal:** a GitHub Actions workflow that runs `cargo fmt --check`, clippy, the tests and the
offline eval replay on every push and pull request, on the pinned MSRV (1.97.1) and on stable,
so the checks of `.claude/scripts/verify.sh` hold on a clean machine and not only where
`/verify` runs. Needed before item 07 publishes. Added 2026-12-25 by the person when settling
item 04's plan, which puts its MSRV check in `verify.sh` because the repository has no CI.

To settle in the spec:
- Whether the workflow calls `verify.sh` or lists its steps, and which steps run on the MSRV
  and which on stable (dev-dependencies are not held to the MSRV, item 04's plan).
- That every action is pinned by commit SHA, not by tag, and how the pins are updated.
- That the replay steps run with no API key, no provider URL and no network access to a
  provider, as `verify.sh` requires.
- Caching of the Cargo registry and target directory, and the build-time cost per run.

## 13 — MCP eval arm

**Goal:** an `eval` arm in which the agent reaches the generated ontology only through
`ontoform serve`'s four tools (item 04), reported against item 03's `generated` arm, which
pastes the whole file into the prompt, with the same model, questions, scoring and run count.
Added 2026-12-25 by the person when settling item 04's plan: MCP is not an eval arm in 0.1
(item 03, Decision 03.2), so nothing yet measures whether agents answer better, or spend fewer
tokens, through the tools.

To settle in the spec:
- How the agent's LLM calls, including its tool-use turns, go through dag-agent's
  `ResponseCache`, and how the tool results are kept deterministic on replay, so the arm replays
  offline like the others; whether the server runs in process or over stdio.
- The tool-call budget per question, and how a reply that runs out of calls is scored.
- What is compared besides accuracy: context bytes or tokens sent, number of tool calls, with
  item 03's interval rule (03.3).
- Whether it uses the committed `bench/generated/acme-ontology.toml` and its pinned SHA-256.

## 14 — `check`: possible missing relationship

**Goal:** a `check` warning when an attribute's column matches another concept's whole key and
no relationship joins the two concepts, so a join the ontology leaves out is pointed out rather
than found by an agent taking a longer route. Added 2026-12-26 by the person after item 04's
live demo: in `bench/generated/acme-ontology.toml`, `policy_coverage_detail` has the attribute
`policy_identifier` (column `Policy_Identifier`), which matches `policy`'s key
(`["Policy_Identifier"]`), but no relationship joins the two. The DDL's foreign key from
`Policy_Coverage_Detail` on `Policy_Identifier` points to `Policy_Coverage_Part`
(`bench/acme/DDL/ACME_small.ddl`), a table outside ACME's 13, so `join_path`'s only
`claim` → `policy` route goes through `policy_amount`.

To settle in the spec:
- The match rule: column names compared exactly or ignoring case; a composite key matched by
  attributes of one concept; whether a relationship in either direction, or one through a third
  concept, silences the warning.
- Whether it needs the DDL (item 01's `needs_ddl` tag): the rule above reads only the ontology,
  so `serve` and `export` would run it too (item 01, AC9); a DDL foreign key to another table,
  as here, could be named in the message.
- Its code name and severity (a warning, so `--deny-warnings` decides), added to `Code::ALL`,
  `tests/fixtures/codes.txt` and the README without renaming any code (item 01, AC12).
- How many warnings it gives on the committed ACME example and generated ontology, so a reader
  knows the noise before it ships.

## 15 — `search_concepts` matches codes

**Goal:** a `search_concepts` query for a code, such as "AG", finds the concept whose attribute
has that code, as searches by a code's meaning already do (item 04, Decision 04.8). Added
2026-12-26 by the person after item 04's live demo: agents ask for codes they see in data or
questions, and today only the meanings are searched.

To settle in the spec:
- How a code matches: the whole code or by words, and with case ignored or exactly; codes are
  short and often common words ("AG", "OPEN"), so how often this adds noise.
- How the result reports it: a new `matched` kind or the existing `"value"`, and whether the
  matched value lists the code, the meaning or both; this changes item 04's committed goldens and
  the tool's `description`.
- Where code matches sort among name and meaning matches, and whether they count toward the cap
  of 25 (item 04, D4).

## 16 — R2RML checked against the data

**Goal:** an independent R2RML engine runs the mapping `export` writes for the generated ACME
draft (`bench/generated/acme-ontology.toml`) against the vendored ACME data, and the check
requires that every `rr:TriplesMap` yields at least one triple and that every mapped column
exists. Added 2026-12-26 by the person: item 03's diagnosis (`bench/results/eval/diagnosis.md`)
showed that the benchmark's own mapping describes a different database (table prefixes, tables
outside the 13-table copy, 12 column names in no table), and this proves that ontoform's mapping
does not. On 2026-12-26 the draft exported with exit 0 and 13 triples maps.

To settle in the spec:
- Which R2RML engine, how it is pinned, and where it runs: it is not a normal dependency of any
  build (item 05, AC8), so a test-time or gate-time tool, and what that costs CI's time
  (`timeout-minutes: 10`, item 12) and a contributor without it installed.
- Which database the engine reads: the SQLite copy the harness builds from `bench/acme/data/`
  (item 00), or the CSV files directly, and whether the engine's SQL dialect matches.
- How "every mapped column exists" is checked: by the engine's own errors, or separately against
  the table the triples map names, including key columns in `rr:template`s; and how unquoted
  identifiers are matched (item 05, Plan risks "SQL identifiers in R2RML").
- What a triples map over a table with no rows in the vendored data counts as, decided before
  the first run.
- Whether the triples the engine produces are compared with anything (counts per class against
  row counts, subject IRIs against the `rr:template` form of 05.7), and whether any of it is
  committed as an expected result.
- That the generated draft and its exported mapping are used as committed, unedited, and how a
  later re-extraction that changes the draft updates the check.

## 18 — Version-independent extract fixtures

**Goal:** the extract tests ignore the ontoform version in the draft's header line, so a release
does not require editing the committed fixtures. Added 2026-12-28 by the person: item 07 found
that `extract` writes `CARGO_PKG_VERSION` into the draft's `# ontoform-version:` line
(`src/extract/toml_out.rs:47`), so the two committed fixtures
`tests/fixtures/extract/acme{,-first}/expected.toml` (line 2, `# ontoform-version: 0.1.0`) must
be bumped with every release (item 07, Build notes 5, `docs/specs/07-publish-0-1.md:841`);
0.1.1 (item 19) will hit it.

To settle in the spec:
- How the comparison ignores the version: only the value on the `# ontoform-version:` line, the
  whole line, or a placeholder in the fixture; and that every other line, the other header lines
  included, is still compared byte for byte.
- Which tests compare the draft with these fixtures (`tests/extract.rs`), and whether any test
  still checks that the header names the running version, so the line cannot silently vanish.
- That the replay caches beside the fixtures are unchanged and still replay.
- Whether the fixtures keep `0.1.0` or take a placeholder, and what a later re-recording writes.

## 19 — Release 0.1.1: the Action's checksum on Windows

**Goal:** the Action of item 06 downloads and checks the prebuilt binary on x86_64 Windows
runners, as it already does on x86_64 Linux and both macOS runners, released as 0.1.1. Added
2026-12-28 by the person: in item 17's AC2 runs on 0.1.0
(<https://github.com/DKDVE/ontoform-action-check/actions/runs/52259698612>), the windows-2025 job
failed in `action/download.sh` with `ontoform-0.1.0-x86_64-pc-windows-msvc.zip does not match
SHA256SUMS (expected 542fb86…, got \542fb86…)`. GNU `sha256sum` escapes a file name that
contains backslashes and starts its output line with `\`, so the first field is not the bare
hash; `$RUNNER_TEMP` on Windows is a backslash path. The archive itself is correct (item 17,
"Stage D runs and AC2").

What the item includes (the person, 2026-12-28):
- `action/download.sh` hashes the archive from stdin, so no file name is escaped (`sha256sum`
  and the `shasum -a 256` branch alike).
- A stand-in test in `tests/action.rs` whose archive path contains a backslash, which fails on
  0.1.0's script.
- A `windows-2025` CI job that runs the Action's script tests, so the stand-ins also run under
  Git Bash on Windows.
- The 0.1.1 release by item 17's sequence (preflight, tag, release workflow, `cargo publish`,
  release, pin commit).
- The five-runner check of item 17's AC2 repeated on 0.1.1.
- The README's "Known issue in 0.1.0" note, added on 2026-12-28 under the Action's description,
  is removed (the person, 2026-12-28).

To settle in the spec:
- Which tests run in the windows-2025 job (only the Action's script tests, or more), how long it
  may take against CI's `timeout-minutes: 10` (item 12), and whether it runs on every pull request
  or only when `action/**` changes.
- Whether the Windows job also proves the `7z` extraction, which 0.1.0's run never reached
  (item 17, "Stage D runs and AC2").
- What `preflight.sh` and the version checks need for 0.1.1 (they check `0.1.0` today,
  `scripts/release/preflight.sh:34-48`), and whether the extract fixtures' version header changes
  again (item 07, Build notes 5).
- Whether the example workflow's pin and comment need anything beyond the new tag's commit.
