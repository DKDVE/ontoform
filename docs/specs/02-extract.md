# 02 — `extract` via dag-agent

**Status:** In review
**Backlog item:** 02 · **Depends on:** 01

Sources cited below. A `path:line` without a prefix is in this repository, on the item 00
branch (`feat/00-acme-harness`); every other one points to one of:
- `dag-agent:` the published crate dag-agent 0.1.1, paths relative to its root. The local
  checkout `~/dag-agent` at tag `v0.1.1` has the same `src/`.
- `ACME:` [datadotworld/cwd-benchmark-data](https://github.com/datadotworld/cwd-benchmark-data)
  at commit `0b75eb62eaf7ea315a863cd7611ebc908149f7e0`, paths relative to its root.

## What

A person points `ontoform extract` at a DDL and, optionally, Markdown or text documentation and
(with the opt-in `--sample-values`) the distinct values of low-cardinality text columns, and
gets a fresh draft `ontology.toml` in the format of item 01 that passes `ontoform check`, except
for an `error[missing-key]` on each concept whose table has no primary key (02.15). The
draft is made by a five-node dag-agent pipeline, and every model response is recorded in a cache
file. Running `extract` again with the same inputs and the same cache file gives the same draft
byte for byte, without an API key or network, so a reviewer can reproduce exactly the draft that
was proposed in a pull request.

## Why

- **Problem:** writing an ontology by hand for a real schema is the main cost that stops teams
  from having one. The ACME reference ontology covers 11 classes, 10 object properties and 18
  datatype properties (`ACME:ACME_Insurance/ontology/insurance.ttl`, counted on 2026-12-22, for
  example `in:Claim` at line 252) and still has no metrics or rules. A draft generated from the
  schema gives a reviewer something to correct instead of a blank file.
- **Who hits it:** ontology author; benchmark reader (item 03's "generated" arm is this
  command's output).
- **Cost of not doing it:** item 03 has no generated ontology to measure, and the project's
  central claim — a generated ontology helps agents — cannot be tested.

What dag-agent 0.1.1 offers for this:
- A pipeline is a set of nodes whose inputs form a DAG; the runtime runs each layer
  concurrently and records responses so a run can be replayed (`dag-agent:src/lib.rs:3`).
- `CachedExecutor` answers a node from `ResponseCache` and only calls the model on a miss
  (`dag-agent:src/replay/mod.rs:605`, `:634`).
- A node is an ID, an agent (model, preamble, tools, providers) and the IDs of its inputs
  (`dag-agent:src/config/mod.rs:150`, `:166`).
- dag-agent's `plan` command repairs an invalid answer by sending it back to the model, 3 times by
  default (`dag-agent:src/planner/mod.rs:43`), but the planner is part of its command-line tool,
  not its library (`dag-agent:src/lib.rs:57`), so ontoform implements its own repair loop.

## Decisions

Cross-cutting decisions, recorded identically in every spec they affect:

- **X2 — Schema input.** Everywhere a schema is needed (`check`, the baseline of item 00,
  `extract`), it is the benchmark's 13-table DDL, parsed with the `sqlparser` crate (pinned to a
  minor version) in its SQLite dialect. The CSV files only load data.
- **X3 — No silent truncation.** ontoform builds each context itself through dag-agent's library
  API (not dag-agent's document input), gives it to the model in the prompt, and fails with an
  error if a context exceeds the configured limit. For `extract`, the error names the node.

Note on X2 (2026-12-22): the data that `--sample-values` reads (02.20) is data, not schema; the
schema is still the DDL only.

Decisions for this item (2026-12-22):

- **02.1 — Nodes.** Five nodes in order: concepts → relationships → metrics → rules → reviewer.
- **02.2 — Docs and leakage.** Docs are Markdown or text files passed with `--docs`. `extract`
  must never see the benchmark questions, gold SQL or the reference ontology; a leak-check test
  enforces it.
- **02.3 — JSON out.** The model returns JSON; ontoform converts it to TOML deterministically.
- **02.4 — Repairs.** Up to 3 repairs, each feeding `check`'s errors back to the model, as
  dag-agent's `plan` does.
- **02.5 — Fresh drafts only.** No updating of an existing ontology in 0.1; `extract` always
  writes a fresh draft, and `diff` (item 06) shows what changed.
- **02.6 — Model.** The same model as `eval` (item 03), named by its exact version.
- **02.7 — Header.** The draft starts with a header comment giving the ontoform version, the
  model and the SHA-256 of the cache file.
- **02.8 — No aliases.** Alias model strings such as `openai:auto` are refused unless
  `--allow-alias` is given.
- **02.9 — Default feature.** The `extract` feature is on by default.

Further decisions for this item (2026-12-22, second round):

- **02.10 — Docs order.** `--docs` files are read in bytewise order of their paths.
- **02.11 — Alias rule.** An alias is a model name that matches item 00's deny-list (Decision
  00.12): `auto`, `latest`, or any name ending in `-latest`.

Further decisions for this item (2026-12-22, third round):

- **02.12 — Node inputs.** The node inputs form a chain: each node gets the DDL, the docs and the
  outputs of every earlier node; the reviewer, last, gets all of them.
- **02.13 — Context limit.** 64 KiB (65,536 bytes) per node context by default, configurable;
  exceeding it fails the run with an error naming the node (X3).
- **02.14 — Keys.** `extract` always writes `key` explicitly on every concept with a table, taken
  from that table's DDL primary key (item 01, Decision 01.12).

Further decisions for this item (2026-12-22, fourth round):

- **02.15 — Tables without a primary key.** For a concept whose table has no primary key,
  `extract` writes no `key`, puts a `# TODO: choose a key` comment above the concept, lists such
  tables on stderr and exits 0; `check` then reports `error[missing-key]` as designed (item 01).
- **02.16 — Reviewer scope.** The reviewer may correct or remove entries but never add: if its
  output contains a concept, relationship, metric or rule id absent from its input, the attempt
  fails and goes through the repair loop (02.4).

Further decisions for this item (2026-12-22, fifth round: code values, after item 00's LQHS
diagnosis):

- **02.17 — Sampled values, opt-in.** `--sample-values` (off by default) lets `extract` read the
  distinct values of every column (narrowed to text columns by 02.20) with fewer than 50 distinct
  values (the threshold is configurable) and propose a meaning for each, written as the
  attribute's `values` (item 01, Decision 01.18). It is off by default because it sends data to
  the LLM. Without the flag `extract` reads no data. The sampled values are an input of every
  node, given with the DDL (this extends 02.12), so they count toward each node's context limit
  (02.13). Reason: the codes the LQHS questions need (`AG`, `PH`) exist only in the data
  (`bench/results/schema/lqhs-diagnosis.md`, finding 1).
- **02.18 — Header records sampling.** The draft's header (02.7) also states whether
  `--sample-values` was used and, if it was, the threshold and every sampled column as
  `Table.Column`, spelled as in the DDL.
- **02.19 — Business names.** `extract`'s prompt asks for business-meaningful attribute names (for
  example `claim_number` for `Company_Claim_Number`), not copies of column names. Reason: with the
  codes fixed, none of the 30 LQHS replies emptied by a guessed code turns correct; among the
  remaining errors they return `Claim_Identifier` where the gold query returns
  `Company_Claim_Number` (diagnosis, finding 2). Codes alone do not fix the errors. The ACME
  example illustrates the decision here only; the prompt's own example uses an invented schema
  (AC19).

Further decisions for this item (2026-12-22, sixth round: settling code-values sampling). The
person also accepted the spec review's additions of the fifth round: the narrowed leak check
(AC7), no ACME names in prompts (AC19), the disclosure in item 03 that the design saw the
diagnosis, and item 03's refusal of a draft without the sampling line.

- **02.20 — What is sampled, and from where.** `--sample-values <DIR>` reads only files in `<DIR>`
  with the `.csv` extension whose stem equals a DDL table name (ASCII case ignored), as item 00
  does (`src/bench/db.rs:74`, `:89`; `src/schema/ddl.rs:46`), with the `csv` crate; no other file
  is opened. It samples only text columns (`CHAR`, `VARCHAR` or `TEXT` in the DDL, ASCII case
  ignored) that have fewer distinct values than the threshold (default 50, 02.17) and are not, on
  their own, the table's whole primary key. A column that is one of several primary-key columns,
  or a foreign key, is sampled; a column that is, on its own, the whole primary key is never
  sampled, even if it is also a foreign key. The extension must be lowercase `.csv`, as in item
  00. The meanings are proposed by the model from the codes alone; no lookup table outside the
  DDL, such as ACME's `Party_Role.csv`, is read. This narrows 02.17's "every column". Added
  2026-12-22 (seventh round): an empty field is not a value, so the distinct values and the
  threshold count non-empty fields only, and a column with no non-empty field is not sampled or
  listed (resolving Open question 8; item 01, Decision 01.20). A column is also sampled only if at
  least one non-empty value repeats, that is, its distinct non-empty values are fewer than its
  non-empty rows, so identifiers such as claim and policy numbers are excluded even when they are
  not the primary key.
- **02.21 — The committed ACME draft samples values.** The committed ACME draft (AC1) and item
  03's generated arm are built with `--sample-values bench/acme/data`. Comparing the generated
  arm with and without sampled values is a possible later item, not part of 0.1.
- **02.22 — Values that were not sampled.** With sampling on, a `values` key that is not among
  the column's sampled values is an error fed to the repair loop (02.4, at most 3 repairs). If it
  is still there after the last repair, that attribute's `values` entry is dropped, the
  attribute is listed on stderr, and the run goes on. With sampling off, `extract` writes no
  `values` at all: any the model returns are dropped without a repair.

Because of 02.15, a `missing-key` error on a concept whose table has no primary key does not
trigger a repair, since no model answer can fix it; the repair loop (02.4) acts on every other
error.

## Effect on the three goals

| Goal | Effect (+ / 0 / −) | Reason |
|---|---|---|
| Reproducible | + | Every model response goes through `ResponseCache`; a committed cache replays the draft byte for byte with no key or network. JSON-to-TOML conversion is deterministic (02.3). Sampled values enter the prompt in a fixed order, so they are part of the cache key; changed data means a new recording, not a silent drift. |
| Lightweight | − | Adds dag-agent and its HTTP and LLM client dependencies, and the `extract` feature is on by default (02.9), so a plain build includes them. Containment: dag-agent is an optional dependency without its default `tui` feature (`dag-agent:Cargo.toml:70`), and the `--no-default-features` build used for `check` (item 01 AC5) excludes it; binary sizes with and without the feature are recorded (AC10). `--sample-values` reads CSV files with the `csv` crate only (02.20), not item 00's bundled SQLite (`Cargo.toml:18`). `csv` is today optional behind `eval` (`Cargo.toml:19`, `:37-48`) and would move into the default build through `extract`; no C build is added. |
| Honest numbers | 0 | Produces no numbers. `--sample-values` gives the generated ontology data the schema-only arm never sees (on ACME, two text columns: the `AG`/`PH` codes and `Year`; see Risks), and the committed ACME draft uses it (02.21); the header records it (02.18) so item 03 reports it (03.11). Keeps the reference ontology, the R2RML mapping and the benchmark questions and gold SQL out of the inputs (02.2); it cannot rule out training-data leakage, which item 03 must report. |

## Non-goals

- No hand-editing UI or interactive review: the output is a file for a pull request.
- No guarantee that the draft is correct; only that it passes `check` (apart from the
  `missing-key` errors of 02.15) and replays.
- No updating of an existing ontology (02.5).
- No reading of table data unless `--sample-values` is given (02.17); then only the distinct
  values of the text columns 02.20 selects, never whole rows, and no file other than a table's
  CSV.
- No RDF/OWL input; the reference ontology, the R2RML mapping and the benchmark questions are
  never read by `extract` (02.2).
- ACME ships no documentation beyond the DDL and data, so the ACME draft is made from the DDL
  alone, plus sampled values if `--sample-values` is used; item 03 must say which (item 03,
  Decision 03.11).

## Acceptance criteria

- [ ] AC1 — `ontoform extract` on the ACME DDL with `--sample-values bench/acme/data` (02.21) and
  the committed cache, no API key set and an inner executor that fails on any call, writes an
  `ontology.toml` byte-identical to the committed expected draft, whose header lists exactly
  `Agreement_Party_Role.Party_Role_Code` and `Policy_Amount.Amount_Type_Code` as sampled (02.18,
  02.20).
  (checked by: `tests/extract.rs::acme_draft_replays_offline`)
- [ ] AC2 — The draft written in AC1 passes `ontoform check` against the ACME DDL with exit
  code 0. (checked by: `tests/extract.rs::acme_draft_passes_check`)
- [ ] AC3 — The pipeline has exactly the five nodes of 02.1, in that dependency order, and each
  node's recorded prompt contains the DDL, the docs, the sampled values when `--sample-values`
  is given (02.17), and the output of every earlier node (02.12).
  (checked by: `tests/extract.rs::pipeline_has_five_nodes`)
- [ ] AC4 — Every model call `extract` makes goes through dag-agent's `ResponseCache`: with an
  inner executor that fails on any call, a full replay of the committed cache still succeeds.
  (checked by: `tests/extract.rs::no_call_bypasses_cache`)
- [ ] AC5 — When a draft fails `check` with any error other than `missing-key` on a concept whose
  table has no primary key (02.15), its errors are sent back to the model, at most 3 times
  (02.4), each attempt through the cache; after the third failed repair `extract` exits with
  code 1, prints the last attempt's diagnostics on stderr and writes no file.
  (checked by: `tests/extract.rs::invalid_draft_is_repaired_then_refused`, with a mock executor
  that returns invalid output)
- [ ] AC6 — Converting the same JSON answer to TOML 100 times, and converting a copy of it with
  its object keys in another order, gives byte-identical TOML.
  (checked by: `tests/extract.rs::json_to_toml_is_deterministic`)
- [ ] AC7 — Leak check (02.2): `extract` refuses, with exit code 2, any `--docs` file whose
  SHA-256 equals that of `bench/acme/`'s reference ontology, R2RML mapping or question file; and
  in the committed ACME cache, the text ontoform supplies to each node (prompt templates,
  preamble, DDL, docs and sampled values; not the earlier nodes' outputs passed on under 02.12,
  which are the model's own words) contains none of: the 44 question texts (`QandA:prompt` in
  `acme-benchmark.ttl`), gold SQL or SPARQL query text from that file, any `rdfs:comment` literal
  of `insurance.ttl`, any `rdfs:label` literal of `insurance.ttl` that does not occur
  (case-insensitively) in the DDL, the `--docs` inputs or the sampled values, or any `rr:template`
  or `rr:tableName` value of the R2RML mapping.
  (checked by: `tests/extract.rs::leak_check`)
- [ ] AC8 — The draft's header comment gives the ontoform version, the exact model version and
  the SHA-256 of the cache file, whether `--sample-values` was used and, if so, its threshold and
  sampled columns (02.18), and nothing that depends on the machine or the clock.
  (checked by: `tests/extract.rs::header_names_version_model_cache`)
- [ ] AC9 — A model name the deny-list classes as an alias (02.11), such as `openai:auto`, is
  refused with exit code 2 before any call, unless `--allow-alias` is given; the test refuses
  `openai:auto`, `openai:latest` and a name ending in `-latest`, and accepts an exact version name.
  (checked by: `tests/extract.rs::refuses_alias_model`)
- [ ] AC10 — `extract` is in the default build, and the stripped release binary is measured with
  default features and with `--no-default-features`, both sizes recorded in this spec.
  (checked by: `tests/extract.rs::extract_in_default_build` and the build step that records
  binary size)
- [ ] AC11 — A node context longer than the configured limit (default 65,536 bytes, 02.13)
  fails the run with an error that
  names the node, before that node's model call; no call is made for that node or any later
  node. The test makes the third node's (metrics) context too long and checks that the inner
  executor saw no call for the metrics, rules or reviewer nodes.
  (checked by: `tests/extract.rs::oversized_context_fails`)
- [ ] AC12 — The live run that recorded the committed ACME cache is recorded in this spec with the
  exact model version, the provider's temperature setting, the date, the number of live runs (1),
  the number of model calls, the cache file, the wall-clock time, and the `--sample-values`
  directory and threshold used (02.21).
  (checked by: `tests/extract.rs::spec_record_matches_cache`, which checks the model, call count
  and cache file against the committed cache)
- [ ] AC13 — Running `extract` from a different working directory, with the DDL, the `--docs`
  files and the sampled data moved together under a different root directory and `--docs` given in
  a different order, produces the same cache keys and the same draft: no prompt contains a file
  path, and docs appear in the prompt in bytewise order of their paths (02.10), which the test
  checks. (checked by: `tests/extract.rs::machine_independent`)
- [ ] AC14 — In every draft, each concept whose table has a primary key has a `key` equal to that
  primary key, in the DDL's column order (02.14); a fixture DDL with a composite primary key
  checks the multi-column case. (checked by: `tests/extract.rs::draft_writes_ddl_keys`)
- [ ] AC15 — With a fixture DDL in which one table has no primary key, `extract` writes that
  table's concept with no `key` and a `# TODO: choose a key` comment directly above it, prints the
  table's name on stderr, makes no repair attempt for its `missing-key` error, and exits 0; `check`
  on the draft then reports `error[missing-key]` for it (02.15).
  (checked by: `tests/extract.rs::table_without_primary_key`)
- [ ] AC16 — A reviewer output containing a concept, relationship, metric or rule id that is
  absent from its input fails that attempt and is sent back through the repair loop, counting
  toward the limit of 3 (02.16); a reviewer output that only corrects or removes entries is
  accepted. (checked by: `tests/extract.rs::reviewer_cannot_add`, with a mock executor)
- [ ] AC17 — Without `--sample-values`, `extract` opens no data file, and no recorded prompt
  contains a value from the fixture's data, whose values are distinctive strings that occur in
  no DDL or template text (02.17).
  (checked by: `tests/extract.rs::no_data_without_sample_values`)
- [ ] AC18 — With `--sample-values` on a fixture directory whose DDL writes types in lower case
  (`varchar`, `char`) and whose CSV files have stems in another case than the table names, exactly
  these columns have their distinct non-empty values in every node's prompt, in bytewise order
  (02.17, 02.20): a text column with 3 distinct values in more rows than that, and a text column
  with 49 distinct values in more than 49 non-empty rows, plus some empty fields (counting the
  empty field as a value would make 50 and wrongly exclude it); a text column with 2 distinct
  values in 4 rows that is one of two primary-key columns; and a text column with 2 distinct
  values in 4 rows that is a foreign key and not in the primary key. These are not sampled: a text
  column with 50 distinct values in more than 50 non-empty rows (excluded by the threshold alone);
  a text column that is the table's whole primary key, whose CSV repeats one value so that only
  the whole-key rule excludes it; an integer column with 3 values; a text column whose 5 non-empty
  values are all different, plus some empty fields (an identifier; comparing distinct values with
  all rows instead of non-empty rows would wrongly sample it); and a text column that is empty in
  every row. Three files are never read: a CSV whose stem names no DDL table, a non-`.csv` file (a
  `.r2rml` file, as in `bench/acme/data/`), and a file with the upper-case extension `.CSV` named
  after a DDL table that has no lower-case `.csv`. Each holds distinctive strings that appear in
  no prompt and no draft; the test does not rely on file permissions, which do not stop root or
  work on every platform. With the threshold set to 4, only the 3-value column, the
  composite-primary-key column and the foreign-key column are sampled. The draft written from a
  mock reply carries those columns' `values` (item 01, 01.18), passes `check`, and its header
  names exactly the sampled columns, not the all-empty or identifier columns (02.18). An over-long
  prompt caused by sampled values fails with the node-naming error of AC11, naming the first node
  (concepts).
  (checked by: `tests/extract.rs::sample_values_under_threshold`)
- [ ] AC19 — Every node's prompt contains the instruction to choose business-meaningful attribute
  names rather than copies of column names (02.19). No prompt template or preamble contains, as a
  whole identifier (ASCII case ignored), a multi-word table or column name defined in the ACME
  DDL, such as `Company_Claim_Number` or `Agreement_Party_Role`; one-word names such as `Claim` or
  `Policy` are ordinary words and may appear. So the instruction's example uses an invented
  schema, not the `Company_Claim_Number` example above, which comes from a benchmark failure;
  putting it in the prompt would tune the draft to the benchmark (item 03, Non-goals).
  (checked by: `tests/extract.rs::prompt_asks_for_business_names`)
- [ ] AC20 — With sampling on, a mock reply whose `values` holds a key that was not sampled is
  sent back through the repair loop with an error naming the attribute and the key; if the key is
  still there after the third repair, the draft is written without that attribute's `values`, the
  attribute is listed on stderr, and `extract` exits 0. A reply that puts `values` on an attribute
  whose column was not sampled at all (an integer column, or a text column at the threshold) is
  handled the same way, every key counting as not sampled. With sampling off, a mock reply that
  contains `values` gives a draft with no `values` and makes no repair attempt (02.22).
  (checked by: `tests/extract.rs::unsampled_values_are_repaired_or_dropped`)

## Constraints from CLAUDE.md

- **Every LLM call goes through `ResponseCache`** (AC4, AC5). Repair attempts are calls too and
  get no exception.
- **Same inputs + same cache → same outputs** (AC1, AC6). The draft is built only from cached
  responses and the inputs; nothing that varies between runs (time stamps, map iteration order,
  machine paths) reaches the file (AC8).
- **`check` never calls an LLM:** `extract` calls `check`'s validation as a library function;
  `check` itself stays free of dag-agent (item 01 AC5).

## Risks and catches

- **The cache key covers the node ID, the node's input text and preamble**, plus model,
  `max_tokens`, the document hash (`dag-agent:src/replay/mod.rs:236`) and, for a node with
  tools, a hash of its tools (`:290`). Renaming a node or changing a prompt template or how the
  DDL is rendered changes the key, so the committed cache stops replaying and must be
  re-recorded by a person.
- **Every release changes the expected draft.** The header carries the ontoform version (02.7),
  so each version bump changes AC1's expected file, which must be re-committed.
- **Repairs change the input.** A repair attempt includes the previous output and the
  diagnostics, so each attempt has its own key; the limit of 3 (02.4) bounds what a replay can
  need.
- **`--allow-alias` weakens the record.** With an alias, dag-agent records the alias string, not
  the model the endpoint chose: `served_by` is built from the provider name and the model string
  sent (`dag-agent:src/nodes/failover.rs:157`), and `openai:auto` is dag-agent's own example of a
  model string (`dag-agent:src/config/mod.rs:167`).
- **Provider choice is narrow:** dag-agent 0.1.1 accepts only `openai:` model strings
  (`dag-agent:src/nodes/llm.rs:292`); other providers need an OpenAI-compatible endpoint
  (`DAG_AGENT_BASE_URL`, `dag-agent:src/nodes/provider.rs:20`).
- **Leakage through the model.** The model may have seen the public ACME ontology during
  training. AC7 keeps it out of the inputs; it cannot keep it out of the model. Item 03 must say
  so when it reports results.
- **Long schemas.** A whole DDL in one prompt may exceed the configured limit for larger
  databases; ACME (13 tables, `ACME:ACME_Insurance/DDL/ACME_small.ddl:2`) is small. X3 makes that
  an error rather than a silent cut. Sampled values (02.17) count toward the same limit.
- **What sampling gives on ACME.** Every DDL table's CSV has at most 12 data rows
  (`bench/acme/data/Policy_Amount.csv` has 13 lines with its header), so every text column is
  under the threshold of 50. Of the 18 text columns, 13 are empty in every row and are not sampled
  (02.20). Of the other five, the repeat rule of 02.20 excludes `Claim.Company_Claim_Number` and
  `Policy.Policy_Number` (2 distinct values in 2 rows each) and `Catastrophe.Catastrophe_Name` (4
  names in 4 rows). Two columns are sampled (checked 2026-12-22):
  `Agreement_Party_Role.Party_Role_Code` (`AG`, `PH` in 4 rows; one of four primary-key columns)
  and `Policy_Amount.Amount_Type_Code` (`Year` in 6 non-empty rows). `*_Identifier` columns,
  amounts and dates are not text in the DDL and are never sampled. On valid data a single-column
  primary key never repeats a value, so the repeat rule already excludes it; the whole-key rule of
  02.20 matters only for data that breaks its own key.
- **Small tables blur the repeat rule.** The repeat rule (02.20) keeps identifiers out, but on
  tables as small as ACME's it also drops genuine categories whose values happen to occur once
  each, such as the four catastrophe names. On tables of real size, categories repeat and
  identifiers stay over the threshold, so the ACME outcome does not carry over.
- **Meanings are the model's guess.** The meanings of `AG` and `PH` (and of `UW`, which no ACME
  row uses) are in `bench/acme/data/Party_Role.csv` (`AG,Agent`, `PH,PolicyHolder`), a table the
  DDL only refers to through a foreign key (`ACME:ACME_Insurance/DDL/ACME_small.ddl:137`) and
  never defines. By 02.20 that file is not read, so the model proposes the meanings from the codes
  alone and may get them wrong; a reviewer of the draft corrects them.
- **Invented codes.** `check` is DDL-only (item 01, Decision 01.19), so it cannot tell whether a
  `values` key occurs in the data; `extract` catches keys that were not sampled (02.22), but a
  person editing the file later can still add any code.
- **dag-agent's library API is unstable in 0.x** (`dag-agent:src/lib.rs:10`). A 0.2 release may
  break ontoform; the dependency is pinned to `0.1`.

## Open questions

1. (plan stage) Which dag-agent 0.1 public API is used (`engine::execute` with a
   `CachedExecutor`, or the pipeline file format). A node's input comes only from its upstream
   nodes in a static DAG, so the repair loop means ontoform builds repair node specs or calls
   `CachedExecutor` itself.
2. (plan stage) The JSON schema the model is asked to return.
3. (plan stage) Whether the `missing-key` diagnostics of 02.15 are sent to the model along
   with other errors when a repair runs.
4. Resolved 2026-12-22 by 02.17 to 02.19 (both proposals approved by the person). Code values
   (raised 2026-12-22 by the item 00 LQHS diagnosis; not plan stage, as it changes behaviour).
   The LQHS failures of the schema-only baseline come mostly from code values that exist only in
   the data:

   > "30 of the 48 wrong, invalid or cut-off replies return no rows because they filter
   > `Agreement_Party_Role.Party_Role_Code` on a guessed value (`'Agent'`, `'AGENT'`,
   > `'Holder'`, `'Policyholder'`, `'PolicyHolder'`). The data uses `AG` and `PH`. These codes
   > appear only in the CSV rows, not in the DDL, so the schema-only arm has no way to know
   > them." (`bench/results/schema/lqhs-diagnosis.md`, finding 1; baseline
   > `openai:gpt-oss-120b`, recorded 2026-12-22, 5 runs, `bench/cache/schema`: LQHS 4.0%, 2 of
   > 50 correct)

   The diagnosis also finds that fixing the codes alone turns none of those replies correct
   (finding 2), so code values are necessary context, not sufficient. Before 02.17, 02's extract
   never saw data, so it could not propose such values. Proposal, for the person to decide: an
   opt-in `--sample-values` flag lets extract read the distinct values of columns with fewer
   than 50 distinct values. It is off by default because it sends data to the LLM. The companion
   proposal for 01 (an attribute's `values` with meanings) is in spec 01's Open questions.
5. Resolved 2026-12-22 by 02.20. Where `--sample-values` reads the data from (raised 2026-12-22;
   not plan stage, as it is part of the command line).
6. Resolved 2026-12-22 by 02.21. Whether the committed ACME draft is made with `--sample-values`
   (raised 2026-12-22; not plan stage, as it decides what item 03's generated arm measures).
7. Resolved 2026-12-22 by 02.22. Whether `extract` refuses, or repairs through 02.4, a `values`
   key that is not among the sampled values (raised 2026-12-22 by the spec review; not plan
   stage, as it decides what a draft may contain).
8. Resolved 2026-12-22 by 02.20 and item 01's 01.20 (approved as proposed). Whether an empty
   field counts as a distinct value (raised 2026-12-22 by the spec review; not plan stage, as it
   decides which columns the header lists, 02.18, and item 03 reports, 03.11). On ACME, 13 of
   the 18 text columns are empty in every row. Proposal: an empty field is not a value; a column
   whose fields are all empty is not sampled and not listed. This question and item 01's Open
   question 6 must be decided together: if an empty key fails `check` but an empty field is a
   value, a draft that lists the empty field as a value fails `check`, and `extract` exits 1 if
   the model keeps it through 3 repairs (AC5); on ACME this concerns mixed columns such as
   `Policy_Amount.Amount_Type_Code` (empty and `Year`). Related: item 01's Open question 6
   (whether `check` allows an empty key in `values`); under 05.13 an empty code would get an IRI
   ending in `/values/` and an empty `skos:notation`, which item 05's Open question 4 covered;
   05.15 has since resolved it.
9. (plan stage) The exact syntax of the header's sampling line (02.18), which item 03 parses
   (Decision 03.11), and the order of columns in the prompt (for example DDL order).
10. (plan stage) Whether `extract` notes on stderr that it dropped `values` from a reply when
    sampling is off (02.22).
11. (plan stage) The name of the threshold option, and what happens to a DDL table with no CSV
    in `<DIR>` (skipped, or a warning).
12. (plan stage) Whether a field made only of whitespace counts as empty (02.20; item 01,
    Decision 01.20).

## How

_Left empty until Status is `Approved`._
