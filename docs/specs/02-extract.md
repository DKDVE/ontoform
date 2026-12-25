# 02 — `extract` via dag-agent

**Status:** Ready to merge
**Backlog item:** 02 · **Depends on:** 01

Sources cited below. A `path:line` without a prefix is in this repository, on the item 00
branch (`feat/00-acme-harness`); every other one points to one of:
- `dag-agent:` the published crate dag-agent 0.1.1, paths relative to its root. The local
  checkout `~/dag-agent` at tag `v0.1.1` has the same `src/`.
- `ACME:` [datadotworld/cwd-benchmark-data](https://github.com/datadotworld/cwd-benchmark-data)
  at commit `0b75eb62eaf7ea315a863cd7611ebc908149f7e0`, paths relative to its root.

## What

A person points `ontoform extract` at a DDL and, optionally, Markdown or text documentation and
(with the opt-in `--sample-values`) the distinct values of low-cardinality text columns, and gets a
fresh draft `ontology.toml` in the format of item 01 in which every concept, attribute,
relationship and metric has a description, no code value's meaning merely repeats the code or is
blank, and, with sampling on, every sampled code of a column the draft has as an attribute has a
meaning (02.23, 02.24, 02.27 to 02.30), and which passes `ontoform check` except for an
`error[missing-key]` on each concept whose table has no primary key (02.15); a draft the model
cannot bring there in 3 repairs is refused rather than written. The draft is made by a five-node
dag-agent pipeline, and every model response is recorded in a cache file. Running `extract` again
with the same inputs and the same cache file gives the same draft byte for byte, without an API key
or network, so a reviewer can reproduce exactly the draft that was proposed in a pull request.

Note (2026-12-25, with the person's authorisation): the rule list in the paragraph above read
"(02.23, 02.24, 02.27 to 02.29)"; 02.30 was added to it.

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
- **02.22 — Values that were not sampled.** With sampling on, a `values` key that is not among the
  column's sampled values is an error fed to the repair loop (02.4, at most 3 repairs). If it is
  still there after the last repair, that attribute's `values` entry is dropped, the attribute is
  listed on stderr, and the run goes on. With sampling off, `extract` writes no `values` at all:
  any the model returns are dropped without a repair. (Narrowed 2026-12-25 by 02.27: on an
  attribute whose column was sampled, only the unsampled keys are dropped.)

Further decisions for this item (2026-12-25, seventh round: after the first ACME recording). The
first recorded ACME draft (`tests/fixtures/extract/acme/expected.toml` as committed in `e65d870`,
recorded 2026-12-25 with `openai:gpt-oss-120b`, 1 live run, 7 calls, cache
`tests/fixtures/extract/acme/cache.jsonl` at the same commit; see The recording) passes `check` but
carries almost no meaning: none of its 13 concepts, 47 attributes, 7 relationships or 8 rules has a
description (its 9 metrics and the ontology itself have one), and each of its two `values` entries
gives every code itself as its meaning (`Year = "Year"`, `AG = "AG"`, `PH = "PH"`), so 02.17's
"propose a meaning for each" is not met in practice. The person decided:

- **02.23 — Descriptions required.** Every concept, attribute, relationship and metric of the
  reviewer's answer has a `description` that is not empty after trimming whitespace (as P5 tests
  emptiness). A missing or empty one is a problem for the repair loop (02.4), one per entry,
  naming the entry, worded exactly (the quotes are not part of the message): "concept `<c>` has
  no description", "attribute `<a>` of concept `<c>` has no description", "relationship `<r>`
  has no description", "metric `<m>` has no description". Rules are not covered: their
  `statement` already says what they mean. The ontology's own top-level `description` is not
  covered either: it is one line about the whole file, which the reviewer already writes.
- **02.24 — Meanings differ from their codes.** With sampling on, each meaning of a code sampled
  for that attribute's column in the attribute's `values` differs from its code when both are
  trimmed and compared with case ignored. An echoed meaning is a problem for the repair loop, one
  per code, worded exactly: "attribute `<a>` of concept `<c>`: meaning for code `<code>` repeats
  the code; say what it means". Only sampled codes are judged: a key that was not sampled gets
  02.22's problem only, never this one, so after the last repair it is dropped as 02.22 says. With
  sampling off, `values` are dropped before this check (02.22), so it never applies.
- **02.25 — No fallback.** Both checks use the existing repair loop of the reviewer (02.4, at most
  3 repairs) and only the reviewer's answer; the four earlier answers are still read only for their
  names (How, "What the model returns", and P4), except that 02.28 also reads the `concepts`
  answer's tables and columns. A problem of 02.23, 02.24 or 02.27 to 02.29 still present after the
  third repair fails the run with exit code 1, prints the last attempt's problems and writes no
  file (as AC5). Unlike an unsampled code (02.22), nothing is dropped to let the draft through:
  when the last attempt's problems mix unsampled codes with problems of 02.23, 02.24 or 02.27 to
  02.29, the run fails.
- **02.26 — Disclosure.** 02.23 to 02.25 (and, in the eighth round, 02.27 to 02.29, and in the
  ninth round 02.30, added to this sentence 2026-12-25 with the person's authorisation) were added
  after seeing the first recorded ACME draft and before any `eval` of the generated arm (item 03);
  item 03's report says so (item 03, AC9). They are generic: their wording and the prompt text that
  carries them contain no multi-word ACME table or column name (AC19) and none of ACME's sampled
  codes `AG`, `PH` and `Year`, case kept (AC22). The first recording stays committed as evidence of
  why the rules were added (in git at `e65d870` in any case; where its files sit once AC1's fixture
  is re-recorded is Open question 13); because the preamble changes, its cache no longer replays
  the new pipeline, and AC1's draft comes from a new recording by the person.

These decisions stop thin descriptions and echoed meanings; on their own they would not make the
reviewer give a meaning for every sampled code, since correcting an attribute may leave its
`values` out and removing an attribute is allowed (02.16, P4). The eighth round closes that,
with 02.30 of the ninth round. (Note, 2026-12-25, with the person's authorisation: this sentence
read "The eighth round closes that."; 02.30 was added to it.)

Further decisions for this item (2026-12-25, eighth round: Open questions 16 and 17, decided by
the person; also added after seeing the first ACME draft, so 02.26 covers them):

- **02.27 — Every sampled code has a meaning.** With sampling on, an attribute of the reviewer's
  answer whose concept's table and whose column match a sampled column (table and column names
  compared with ASCII case ignored, as How, step 3, matches attributes to sampled columns) has
  `values` with a meaning for every code sampled for that column. A code without one is a problem
  for the repair loop, one per code, worded exactly: "attribute `<a>` of concept `<c>` has no
  meaning for code `<code>`". An attribute with no `values` at all gets one such problem per
  sampled code. A problem that survives the third repair fails the run with exit code 1 and no file
  (02.25). When a key that was not sampled is still on such an attribute after the third repair
  (02.22), only the unsampled keys are dropped: the sampled codes and their meanings stay, the
  attribute is listed on stderr as 02.22 says, and the run goes on to exit 0 if nothing else is
  left (decided by the person 2026-12-25, Open question 19 (b)). 02.27 is then checked on what
  remains, so a sampled code still without a meaning fails the run as above.
- **02.28 — Such attributes cannot be removed or moved (an exception to 02.16 and P4).** With
  sampling on, every attribute the `concepts` node gave whose concept's table and whose column
  match a sampled column, as written in the `concepts` answer, appears in the reviewer's answer on
  the concept of the same name, under the same name, with the same `column` and with its concept
  keeping the same `table` (concept and attribute names compared exactly, as 02.16 and P4 compare
  them; table and column names with ASCII case ignored, as 02.27 compares them). Leaving it out,
  also by removing its whole concept, is a problem for the repair loop, worded exactly: "reviewer
  removed attribute `<a>` of concept `<c>`, whose column was sampled". Changing its `column`, or
  its concept's `table` (including leaving `table` out), is a problem worded exactly: "reviewer
  changed the column or table of attribute `<a>` of concept `<c>`, whose column was sampled"
  (decided by the person 2026-12-25, Open question 20 (a)). A problem that survives the third
  repair fails the run with exit code 1 and no file (02.25). Other attributes and entries may still
  be removed (02.16).
- **02.29 — A blank meaning is an echo.** Under 02.24, a meaning that is empty after trimming
  Unicode whitespace (as P5 and 02.23 trim) counts as an echo of its code and is a problem for the
  repair loop, worded exactly: "attribute `<a>` of concept `<c>`: meaning for code `<code>` is
  blank; say what it means". As with 02.24, only codes sampled for the attribute's column are
  judged. A blank meaning counts as present for 02.27, so it gets only this problem; a meaning that
  is exactly empty also gets `check`'s `error[invalid-values]` (item 01, 01.18), so it is reported
  twice.

Further decision for this item (2026-12-25, ninth round: decided by the person on the plan's
proposal P6; also added after seeing the first ACME draft, so 02.26 covers it):

- **02.30 — Every sampled column has an attribute.** With sampling on, the `concepts` node's
  answer gives every sampled column an attribute: some concept whose `table` names the column's
  table and, on it, an attribute whose `column` names the column (table and column names
  compared with ASCII case ignored, as 02.27 compares them). A sampled column without one is a
  problem for the `concepts` node's own repair loop (How, P1: the node is called again, up to 3
  repairs), worded exactly "sampled column `<table>.<column>` has no attribute" (the quotes are not
  part of the message), with table and column spelled as in the DDL. A problem that survives the
  third repair fails the run with exit code 1, prints the problem and writes no file. With
  sampling off, it never applies. Like 02.28, 02.30 reads the `concepts` answer's tables and
  columns: a second exception to 02.25's rule that the earlier answers are read only for their
  names. Its fixed wording, like those of 02.23, 02.24 and 02.27 to 02.29, contains no multi-word
  ACME table or column name and none of ACME's sampled codes `AG`, `PH` and `Year`, case kept
  (02.26).

Covered by 02.30 (amended 2026-12-25 with the person's authorisation; it read "Not covered: the
`concepts` node may still leave a sampled column out of the concept of its table; then neither
02.27 nor 02.28 applies to it (Non-goals)"): every sampled column gets an attribute from the
`concepts` node, which 02.28 then protects and 02.27 then requires a meaning for each of its
codes, so with sampling on a written draft gives every sampled code a meaning.

Because of 02.15, a `missing-key` error on a concept whose table has no primary key does not
trigger a repair, since no model answer can fix it; the repair loop (02.4) acts on every other
error.

## Effect on the three goals

| Goal | Effect (+ / 0 / −) | Reason |
|---|---|---|
| Reproducible | + | Every model response goes through `ResponseCache`; a committed cache replays the draft byte for byte with no key or network. JSON-to-TOML conversion is deterministic (02.3). Sampled values enter the prompt in a fixed order, so they are part of the cache key; changed data means a new recording, not a silent drift. |
| Lightweight | − | Adds dag-agent and its HTTP and LLM client dependencies, and the `extract` feature is on by default (02.9), so a plain build includes them. Containment: dag-agent is an optional dependency without its default `tui` feature (`dag-agent:Cargo.toml:70`), and the `--no-default-features` build used for `check` (item 01 AC5) excludes it; binary sizes with and without the feature are recorded (AC10). `--sample-values` reads CSV files with the `csv` crate only (02.20), not item 00's bundled SQLite (`Cargo.toml:18`). `csv` is today optional behind `eval` (`Cargo.toml:19`, `:37-48`) and would move into the default build through `extract`; no C build is added. |
| Honest numbers | 0 | Produces no numbers. 02.23 to 02.25 and 02.27 to 02.30 were added after seeing the first ACME draft, before any `eval` of the generated arm, and item 03's report discloses that (02.26); their wording and prompt text contain no multi-word ACME table or column name and none of ACME's sampled codes `AG`, `PH` and `Year`, case kept (AC19, AC22). `--sample-values` gives the generated ontology data the schema-only arm never sees (on ACME, two text columns: the `AG`/`PH` codes and `Year`; see Risks), and the committed ACME draft uses it (02.21); the header records it (02.18) so item 03 reports it (03.11). Keeps the reference ontology, the R2RML mapping and the benchmark questions and gold SQL out of the inputs (02.2); it cannot rule out training-data leakage, which item 03 must report. |

## Non-goals

- No hand-editing UI or interactive review: the output is a file for a pull request.
- No guarantee that the draft is correct; only that it passes `check` (apart from the `missing-key`
  errors of 02.15), meets 02.23, 02.24 and 02.27 to 02.30, and replays. (Note, 2026-12-25, with
  the person's authorisation: this read "meets 02.23, 02.24 and 02.27 to 02.29"; 02.30 was
  added.)
- No check that a sampled column's attribute sits on the concept a reviewer would expect: 02.30
  only requires some concept with the column's table to have an attribute on that column
  (bullet amended 2026-12-25 with the person's authorisation; it read "No guarantee that every
  sampled column becomes an attribute: 02.27 and 02.28 act only on the attributes the `concepts`
  node gave.").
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

- [x] AC1 — `ontoform extract` on the ACME DDL with `--sample-values bench/acme/data` (02.21) and
  the committed cache, no API key set and an inner executor that fails on any call, writes an
  `ontology.toml` byte-identical to the committed expected draft, whose header lists exactly
  `Agreement_Party_Role.Party_Role_Code` and `Policy_Amount.Amount_Type_Code` as sampled (02.18,
  02.20).
  (checked by: `tests/extract.rs::acme_draft_replays_offline`)
- [x] AC2 — The draft written in AC1 passes `ontoform check` against the ACME DDL with exit
  code 0. (checked by: `tests/extract.rs::acme_draft_passes_check`)
- [x] AC3 — The pipeline has exactly the five nodes of 02.1, in that dependency order, and each
  node's recorded prompt contains the DDL, the docs, the sampled values when `--sample-values`
  is given (02.17), and the output of every earlier node (02.12).
  (checked by: `tests/extract.rs::pipeline_has_five_nodes`)
- [x] AC4 — Every model call `extract` makes goes through dag-agent's `ResponseCache`: with an
  inner executor that fails on any call, a full replay of the committed cache still succeeds.
  (checked by: `tests/extract.rs::no_call_bypasses_cache`)
- [x] AC5 — When a draft fails `check` with any error other than `missing-key` on a concept whose
  table has no primary key (02.15), its errors are sent back to the model, at most 3 times
  (02.4), each attempt through the cache; after the third failed repair `extract` exits with
  code 1, prints the last attempt's diagnostics on stderr and writes no file.
  (checked by: `tests/extract.rs::invalid_draft_is_repaired_then_refused`, with a mock executor
  that returns invalid output)
- [x] AC6 — Converting the same JSON answer to TOML 100 times, and converting a copy of it with
  its object keys in another order, gives byte-identical TOML.
  (checked by: `tests/extract.rs::json_to_toml_is_deterministic`)
- [x] AC7 — Leak check (02.2): `extract` refuses, with exit code 2, any `--docs` file whose
  SHA-256 equals that of `bench/acme/`'s reference ontology, R2RML mapping or question file; and
  in the committed ACME cache, the text ontoform supplies to each node (prompt templates,
  preamble, DDL, docs and sampled values; not the earlier nodes' outputs passed on under 02.12,
  which are the model's own words) contains none of: the 44 question texts (`QandA:prompt` in
  `acme-benchmark.ttl`), gold SQL or SPARQL query text from that file, any `rdfs:comment` literal
  of `insurance.ttl`, any `rdfs:label` literal of `insurance.ttl` that does not occur
  (case-insensitively) in the DDL, the `--docs` inputs or the sampled values, or any `rr:template`
  or `rr:tableName` value of the R2RML mapping.
  (checked by: `tests/extract.rs::leak_check`)
- [x] AC8 — The draft's header comment gives the ontoform version, the exact model version and
  the SHA-256 of the cache file, whether `--sample-values` was used and, if so, its threshold and
  sampled columns (02.18), and nothing that depends on the machine or the clock.
  (checked by: `tests/extract.rs::header_names_version_model_cache`)
- [x] AC9 — A model name the deny-list classes as an alias (02.11), such as `openai:auto`, is
  refused with exit code 2 before any call, unless `--allow-alias` is given; the test refuses
  `openai:auto`, `openai:latest` and a name ending in `-latest`, and accepts an exact version name.
  (checked by: `tests/extract.rs::refuses_alias_model`)
- [x] AC10 — `extract` is in the default build, and the stripped release binary is measured with
  default features and with `--no-default-features`, both sizes recorded in this spec.
  (checked by: `tests/extract.rs::extract_in_default_build` and the build step that records
  binary size)
- [x] AC11 — A node context longer than the configured limit (default 65,536 bytes, 02.13)
  fails the run with an error that
  names the node, before that node's model call; no call is made for that node or any later
  node. The test makes the third node's (metrics) context too long and checks that the inner
  executor saw no call for the metrics, rules or reviewer nodes.
  (checked by: `tests/extract.rs::oversized_context_fails`)
- [x] AC12 — The live run that recorded the committed ACME cache is recorded in this spec with the
  exact model version, the provider's temperature setting, the date, the number of live runs (1),
  the number of model calls, the cache file, the wall-clock time, and the `--sample-values`
  directory and threshold used (02.21).
  (checked by: `tests/extract.rs::spec_record_matches_cache`, which checks the model, call count
  and cache file against the committed cache)
- [x] AC13 — Running `extract` from a different working directory, with the DDL, the `--docs`
  files and the sampled data moved together under a different root directory and `--docs` given in
  a different order, produces the same cache keys and the same draft: no prompt contains a file
  path, and docs appear in the prompt in bytewise order of their paths (02.10), which the test
  checks. (checked by: `tests/extract.rs::machine_independent`)
- [x] AC14 — In every draft, each concept whose table has a primary key has a `key` equal to that
  primary key, in the DDL's column order (02.14); a fixture DDL with a composite primary key
  checks the multi-column case. (checked by: `tests/extract.rs::draft_writes_ddl_keys`)
- [x] AC15 — With a fixture DDL in which one table has no primary key, `extract` writes that
  table's concept with no `key` and a `# TODO: choose a key` comment directly above it, prints the
  table's name on stderr, makes no repair attempt for its `missing-key` error, and exits 0; `check`
  on the draft then reports `error[missing-key]` for it (02.15).
  (checked by: `tests/extract.rs::table_without_primary_key`)
- [x] AC16 — A reviewer output containing a concept, relationship, metric or rule id that is absent
  from its input fails that attempt and is sent back through the repair loop, counting toward the
  limit of 3 (02.16); a reviewer output that only corrects or removes entries is accepted, except
  that with sampling on, removing an attribute 02.28 protects, or changing its `column` or its
  concept's `table`, is a problem (02.28, AC23). (checked by:
  `tests/extract.rs::reviewer_cannot_add`, with a mock executor)
- [x] AC17 — Without `--sample-values`, `extract` opens no data file, and no recorded prompt
  contains a value from the fixture's data, whose values are distinctive strings that occur in
  no DDL or template text (02.17).
  (checked by: `tests/extract.rs::no_data_without_sample_values`)
- [x] AC18 — With `--sample-values` on a fixture directory whose DDL writes types in lower case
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
- [x] AC19 — Every node's prompt contains the instruction to choose business-meaningful attribute
  names rather than copies of column names (02.19). No prompt template or preamble contains, as a
  whole identifier (ASCII case ignored), a multi-word table or column name defined in the ACME
  DDL, such as `Company_Claim_Number` or `Agreement_Party_Role`; one-word names such as `Claim` or
  `Policy` are ordinary words and may appear. So the instruction's example uses an invented
  schema, not the `Company_Claim_Number` example above, which comes from a benchmark failure;
  putting it in the prompt would tune the draft to the benchmark (item 03, Non-goals).
  (checked by: `tests/extract.rs::prompt_asks_for_business_names`)
- [x] AC20 — With sampling on, a mock reply whose `values` holds a key that was not sampled is sent
  back through the repair loop with an error naming the attribute and the key. A reply that puts
  `values` on an attribute whose column was not sampled at all (an integer column, or a text column
  at the threshold) is handled the same way, every key counting as not sampled; if such a key is
  still there after the third repair, the draft is written without that attribute's `values`, the
  attribute is listed on stderr, and `extract` exits 0. On an attribute whose column was sampled,
  an unsampled key still there after the third repair is dropped alone: the draft is written with
  that attribute's sampled codes and their meanings, without the unsampled keys, the attribute is
  listed on stderr, and `extract` exits 0; the mock gives every sampled code of that attribute a
  meaning, so 02.27 holds on what remains (sentence amended 2026-12-25 for 02.27). With sampling
  off, a mock reply that contains `values` gives a draft with no `values` and makes no repair
  attempt (02.22).
  (checked by: `tests/extract.rs::unsampled_values_are_repaired_or_dropped`)
- [x] AC21 — A mock reviewer reply that leaves out the description of a concept, an attribute, a
  relationship and a metric, or gives one of only whitespace, is sent back through the repair loop
  with one problem per entry in the wording of 02.23; a rule without a description, and an answer
  without the top-level `description`, are not problems. A reply that fixes them at attempt 2
  writes the draft; one that never does is refused after the third repair with exit code 1, the
  problems on stderr and no file (02.25), both through the library and through the binary replaying
  the mock's cache, as AC5 does.
  (checked by: `tests/extract.rs::missing_descriptions_are_repaired_then_refused`, with a mock
  executor)
- [x] AC22 — With sampling on, a mock reviewer reply whose `values` give a code itself as its
  meaning, including with other case or surrounding spaces (` ag ` for code `AG`), is sent back
  through the repair loop with the problem of 02.24 naming the attribute and the code; a meaning
  that differs is accepted. A reply that still echoes a code after the third repair is refused with
  exit code 1, not 02.22's exit 0, with the echo problem among the printed problems and no file
  (02.25), through the library and through the binary replaying the mock's cache. A key that was
  not sampled and also echoes itself (`Zz = "zz"`, on an attribute whose column was not sampled)
  gets only 02.22's problem and is dropped after the last repair with exit 0. With sampling off, an
  echoed meaning causes no repair (02.22). The refused case also carries a key that was not
  sampled, and still exits 1 with no file (02.25). No preamble, template or fixed problem wording
  of 02.23, 02.24 and 02.27 to 02.29 contains `AG`, `PH` or `Year`, ACME's sampled codes, as a
  whole identifier with case kept (02.26).
  (checked by: `tests/extract.rs::echoed_meanings_are_repaired_then_refused`, with a mock
  executor)
- [x] AC23 — With sampling on, a mock reviewer reply that gives a sampled column's attribute
  meanings for only some of its sampled codes, and one that leaves out its `values` entirely, is
  sent back through the repair loop with one problem per missing code in the wording of 02.27; a
  reply that gives every code a meaning is accepted. A reply that removes such an attribute, or its
  whole concept, or changes its `column` or its concept's `table` (also by leaving `table` out), is
  sent back with the matching problem of 02.28, once per protected attribute (the fixture has no
  relationship or metric pointing at the removed concept), while one that removes an attribute on a
  column that was not sampled, or writes a protected attribute's column with other ASCII case
  (`status` for a sampled column `STATUS`), is accepted. A reply that still lacks a code's meaning,
  or still removes or moves such an attribute, after the third repair is refused with exit code 1,
  the problems on stderr and no file, as is one whose sampled column's attribute holds both a key
  that was not sampled and a sampled code without a meaning (`ag` in place of `AG`): the unsampled
  key is not dropped to let it through (02.27, 02.25); through the library and through the binary
  replaying the mock's cache. With sampling off, none of these is a problem.
  (checked by: `tests/extract.rs::sampled_codes_need_meanings`, with a mock executor)
- [x] AC24 — With sampling on, a mock reviewer reply whose meaning for a sampled code is only
  whitespace (`" "`, a tab) is sent back with the problem of 02.29 only (not 02.27's); still blank
  after the third repair, the run is refused with exit code 1 and no file, through the library and
  through the binary replaying the mock's cache. A blank meaning for a key that was not sampled
  gets only 02.22's problem, as does an unsampled key that echoes itself on a sampled column's
  attribute. With sampling off, a blank meaning causes no repair (02.22).
  (checked by: `tests/extract.rs::blank_meanings_are_echoes`, with a mock executor)
- [x] AC25 — With sampling on, a mock `concepts` answer that gives no attribute for a sampled
  column is sent back to the `concepts` node with the problem of 02.30 naming that column as the
  DDL spells it, one per missing column in DDL order, counting toward that node's 3 repairs; an
  answer that covers every sampled column, also with table or column names in other ASCII case,
  is accepted. One that still misses a column after the third repair makes `extract` exit 1 with
  the problem on stderr and no file, before any later node is called, through the library and
  through the binary replaying the mock's cache. With sampling off, a missing column is not a
  problem (02.30). The fixed wording of 02.30 contains no multi-word table or column name of the
  ACME DDL (ASCII case ignored) and none of `AG`, `PH` or `Year` as a whole identifier with case
  kept (02.26).
  (checked by: `tests/extract.rs::sampled_columns_need_attributes`, with a mock executor)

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
- **Codes that are already words.** A code such as `Year` or `Active` already says what it means,
  yet 02.24 needs a meaning that differs from it, so the model may pad it ("Yearly amount") or keep
  echoing it and fail the run. On ACME, `Policy_Amount.Amount_Type_Code` holds only `Year`. 02.27
  and 02.28 take away the old ways out (leaving `values` out, removing the attribute, or moving it
  to another column or table), so this raises the chance that the ACME recording exits 1. The rule
  stays as decided; a run that fails this way is reported as it is: AC1 and AC2 are then not met,
  the failed run is recorded in The recording, and the person decides the next step; the rule is
  not relaxed to get a draft.
- **Stricter drafts can fail.** 02.23 to 02.25 and 02.27 to 02.30 turn a thin draft from exit 0
  into a repair and, if the model keeps it thin, into exit 1 with no file. Descriptions also
  lengthen the reviewer's answer, which a repair sends back as `previous_answer`, so a long schema
  reaches `MAX_TOKENS` or the context limit (02.13) sooner. Either outcome is reported as it is;
  the rules are not relaxed to make a recording pass. (Note, 2026-12-25, with the person's
  authorisation: this read "02.23 to 02.25 and 02.27 to 02.29"; 02.30 was added.)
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
13. (plan stage) Where the first ACME recording is kept as evidence (02.26) once AC1's fixture
    holds the new recording, for example under `tests/fixtures/extract/acme-first/`, and that no
    test replays it.
14. (plan stage) How "case ignored" in 02.24 folds non-ASCII letters (ASCII only, or Unicode
    lower case).
15. (plan stage) How the preamble states 02.23, 02.24 and 02.27 to 02.29, in generic wording (AC19,
    AC22).
16. Resolved 2026-12-25 by 02.27 and 02.28 (the proposal, extended by the person so that the
    reviewer may not remove such an attribute). Whether an attribute on a sampled column must
    carry a meaning for every sampled code.
17. Resolved 2026-12-25 by 02.29 (proposal accepted). Whether a meaning of only whitespace
    counts as an echo.
18. (plan stage) How the four earlier answers are read for 02.28: the `concepts` answer must now
    also be read for each concept's `table` and each attribute's `column`, and what happens when
    they are not strings (as P1 handles other shape errors). Plan stage only as long as the
    choice does not change which attributes 02.28 protects or what counts as a changed column.
19. Resolved 2026-12-25 by the person: option (b), written into 02.27 and AC20. What happens when
    a sampled column's attribute still holds a key that was not sampled after the third repair.
20. Resolved 2026-12-25 by the person: option (a), written into 02.28 and AC23. Whether the
    reviewer may change the table or column of an attribute that 02.28 protects.
21. (plan stage) Which fixture gives AC23 a protected, sampled column: a new fixture directory, or
    a change to `mini` that keeps AC18's list of sampled columns exact.


## How

Plan status (2026-12-25): **Plan approved**. The spec's single Status line reads `In review`
because the person added Decision 02.30 and AC25 to the What/Why; this plan, updated for them and
for P8, waits for review together with the spec.

Amended 2026-12-25 for Decisions 02.23 to 02.29, AC21 to AC24 and the amended AC16 and AC20 (and,
in a second round the same day, for Decision 02.30, AC25 and plan decision P8, added after that
approval), after the person approved the
spec again (`c71c5ba`): answers 8 to 12 below, the reviewer attempt and the TOML writer under
Design, the new module `src/extract/quality.rs`, the new tests, and steps 9 to 17 (the old steps
9 to 11 become 15 to 17). Steps 1 to 8 are done and committed on `feat/02-extract` (`57477e7` to
`5514b5d`), and the first ACME recording is `e65d870`. Line references to `src/extract/` and
`tests/extract.rs` in the amendment are to `feat/02-extract` at `c71c5ba`.

Plan written 2026-12-23. Paths under `src/extract/`, `src/model_name.rs`, `src/hash.rs`,
`tests/extract.rs` and `tests/fixtures/extract/` are new. Line references to `src/`, `Cargo.toml`,
`.gitattributes` and `.claude/scripts/verify.sh` are to `main` at `454d31f`; `dag-agent:` and
`ACME:` references are as at the top of this spec.

### Plan decisions (person, 2026-12-23)

Taken by the project owner on the first version of this plan.

- **P1 — Earlier nodes are repaired too.** If one of the four earlier nodes (`concepts`,
  `relationships`, `metrics`, `rules`) returns an answer that is not JSON of its shape, that node
  is called again, up to 3 times, with a `Repair attempt <n> of 3.` line that names the JSON
  error, so each retry has its own cache key and is a fresh call rather than a cache hit. Only
  after the third failed repair does the run fail, exit 1. Reason: otherwise a cached bad answer
  would make every re-run fail the same way. Tested by
  `tests/extract.rs::intermediate_answer_is_repaired_then_refused`.
- **P2 — Choices accepted as proposed.** `openai:gpt-oss-120b` for the recording; `MAX_TOKENS`
  16,384 and a 300 s timeout per call; `--force` to overwrite an existing output; a repair's
  problem list counts as the model's own words for AC7's leak check; cut-off replies are not
  cached (risk noted below; to be fixed upstream by dag-agent's backlog item 12).

Further plan decisions (person, 2026-12-23, second round), on the choices left open:

- **P3 — Choices accepted as proposed.** `--model` and `--cache` are required and `--output`
  defaults to `ontology.toml`; a reviewer answer that is not valid JSON of its shape goes through
  the repair loop, and a `key` field in it is ignored (02.14); a reply wrapped in a single code
  fence is unwrapped; docs appear in the prompt numbered, without file names; a node context over
  the limit exits 1.
- **P4 — The reviewer may not add attributes.** An attribute absent from the reviewer's input is
  an addition like a new concept, relationship, metric or rule (02.16): a problem for the repair
  loop. The input's attributes are those the `concepts` node gave each concept, identified by the
  pair (concept name, attribute name). Tested by
  `tests/extract.rs::reviewer_cannot_add_attributes`.
- **P5 — A field of only whitespace is empty.** For sampling (02.20), a field is empty when it is
  empty after trimming whitespace, and that test is used for the threshold, the repeat rule and
  the "empty in every row" rule; values are otherwise kept untrimmed. Answer 7 below applies it. Tested by
  `tests/extract.rs::whitespace_fields_are_empty`.

Further plan decisions (person, 2026-12-25), on the first version of the amendment:

- **P6 — Every sampled column gets an attribute.** Now Decision 02.30, with criterion AC25 (the
  person, 2026-12-25, second round below); the text here is kept as decided. With sampling on, the `concepts` node's answer
  must give every sampled column an attribute: some concept whose `table` is a string naming the
  column's table and, on it, an attribute whose `column` is a string naming the column (both
  compared with ASCII case ignored, as answer 11 matches protected attributes). A sampled column
  without one is a problem for that node's repair loop of P1, worded exactly "sampled column
  `<table>.<column>` has no attribute" (the quotes are not part of the message; table and column
  spelled as in the DDL). It uses the same 3 repairs; if it survives the third, the run fails
  with exit 1 and no file, as P1's other failures do. Tested by
  `tests/extract.rs::sampled_columns_need_attributes`. This replaces the prompt-only request the
  first version of the amendment proposed (answer 10). P6's errors reach the model through P1's
  `repair` line, in the place of the JSON error that P1 names.
- **P7 — Accepted as proposed.** An echo is judged with Unicode lower case (answer 9); the stderr
  note for values dropped with sampling on is reworded (Design, "One reviewer attempt").

Since every attribute that P6 requires matches a sampled column as written in the `concepts`
answer, 02.28 protects it (answer 11) and 02.27 then needs a meaning for each of its codes: with
P6, every sampled code ends up with a meaning in a written draft, or the run fails.

Further plan decisions (person, 2026-12-25, second round), on Questions for the person 1 and 2 of
the previous version:

- **P6 becomes Decision 02.30** with criterion AC25; the two approved sentences it contradicted
  and the disclosure (02.26, the Honest-numbers row, item 03's AC9) were updated with the
  person's authorisation, and the spec went back to `In review`.
- **P8 — Repeats are caught at the `concepts` node.** In the `concepts` answer, (a) the same
  attribute name twice on one concept and (b) the same concept name under two different tables
  are problems for that node's repair loop of P1, with the same 3 repairs; if one survives the
  third, the run fails with exit 1 and no file (`NotJson`, as P1). This replaces the
  reviewer-stage refusal the previous version planned for these cases. Design, "What the model
  returns", gives the exact rule and wording; tested by
  `tests/extract.rs::concepts_repeats_are_repaired`. It applies with sampling on or off, since a
  repeat is a fault of the answer whatever is sampled. "One concept" is read as every copy of a
  concept name, so (a) also covers an attribute name repeated across two copies under any table
  (for example under the same table, where the reviewer would have to merge them and the merged
  concept would hold the name twice).

### Answers to the plan-stage questions

1. **dag-agent API (Open question 1).** No `engine::execute` and no pipeline file. ontoform
   builds each node's `NodeSpec` itself and calls one `CachedExecutor` per run directly, as
   item 00 does for every reply (`src/bench/run.rs:483`-`:495`). The chain of 02.12 is static, but
   the repair loop is not, and calling the executor directly gives the context check of X3 a
   place to run before each call (AC11). One `ResponseCache` on the `--cache` file serves every
   call of the run, so all five nodes and every repair share one file, as AC1 and 02.7 need.
2. **JSON shape (Open question 2).** Answered under Design, "What the model returns".
3. **`missing-key` in repairs (Open question 3).** Not sent. A `missing-key` on a concept whose
   table is in the DDL and has no primary key is left out of the problems a repair lists, since
   no answer can fix it (02.15) and listing it would invite the model to invent a key that
   `extract` would ignore anyway (02.14). Any other `missing-key` (none is expected, as `extract`
   writes every key itself) is sent like any other error.
4. **Header syntax (Open question 9).** Answered under Design, "The header". Columns are listed,
   and given in the prompt, in DDL order: tables in file order, then columns in declaration
   order.
5. **Note when values are dropped with sampling off (Open question 10).** Yes: one line on stderr
   per attribute, `note: dropped values of <concept>.<attribute>: --sample-values was not
   given`. The draft does not change.
6. **Threshold option and tables without a CSV (Open question 11).** `--sample-threshold <N>`,
   default 50, at least 1 (0 is a usage error, exit 2). A DDL table with no matching CSV in
   `<DIR>` is skipped and named on stderr (`note: no CSV for table <Table> in <DIR>`); the run
   goes on. Two `.csv` files whose stems both match one table (for example `claim.csv` and
   `Claim.csv`) are an input error, exit 2, before any call: which one to read would otherwise
   depend on the file system.
7. **Whitespace-only fields (Open question 12).** Decided by P5: a field whose text is empty
   after `str::trim` (which strips Unicode White_Space, so also U+00A0 and U+3000, not only ASCII
   spaces and tabs) is empty, so it is not a value, does not count as a non-empty row, and a
   column whose every field is like that is not sampled or listed. Only the empty check trims: a
   value that is not empty is kept exactly as the CSV writes it, so ` AG` and `AG` stay two
   values, and the model sees the codes the data holds. This differs from item 00's loader, which
   tests `field.is_empty()` (`src/bench/db.rs:417`); item 00 is not changed. Item 01's `check`
   still treats a whitespace-only `values` key as non-empty (item 01, How, answer 1, which left it
   to this question); sampling never produces such a key, so a sampled draft cannot meet the
   difference. Whether `check` should change is for item 01, not decided here.
8. **Where the first ACME recording is kept (Open question 13).** Step 9 moves it with `git mv`,
   bytes unchanged, from `tests/fixtures/extract/acme/` to `tests/fixtures/extract/acme-first/`
   (`cache.jsonl`, `expected.toml`), with a `README.md` that says what it is and gives the record
   of The recording below (model `openai:gpt-oss-120b`, 2026-12-25, 1 live run, 7 calls, the cache
   file next to it) and why it was kept (02.26). `.gitattributes`' `tests/fixtures/extract/** -text`
   already covers the new directory, so the draft's `cache-sha256` stays true of the moved cache.
   No test reads or replays `acme-first/`: its cache was made with the old preambles and cannot
   replay the amended pipeline (02.26), and no test names the directory. After the move,
   `tests/fixtures/extract/acme/` is empty until the person records the new draft (step 15), so
   the recording command needs no "delete the old cache first".
9. **Case folding for 02.24 (Open question 14).** Unicode lower case: a meaning echoes its code
   when `meaning.trim().to_lowercase() == code.trim().to_lowercase()`, with Rust's `str::trim`
   (Unicode White_Space, as P5 and 02.29) and `str::to_lowercase` (Unicode's default case
   mapping, independent of locale and machine, so still deterministic for one toolchain; a Rust
   release that updates its Unicode tables can change the result only for newly assigned
   characters; if that ever changed a verdict, a replay would ask for a repair the cache does
   not hold and fail with a cache miss, exit 1, rather than write a different draft). Reason: 02.24 says "case
   ignored" without narrowing it to ASCII, unlike 02.20 and 02.27 for table and column names, and
   folding more catches more echoes (`ÉTÉ` and `été`). Table and column names stay compared with
   ASCII case ignored, as 02.27 and 02.28 say.
10. **How the preambles state the rules (Open question 15).** In the shared part of every
    preamble (so the `concepts` node, which writes the attributes, sees them too), replacing the
    sentence on `values`:

    > Give every concept, attribute, relationship and metric a `description`: one sentence that
    > says, in business terms, what it is. Give an attribute `values`, an object mapping each code
    > to its meaning, only when its column is listed in `sampled_values`, and only with codes
    > listed there; then give a meaning for every code listed for that column. A meaning says in
    > words what the code stands for; it never repeats the code and is never blank, even when the
    > code is already a word. For example, for a column `Ord_State` listed with the codes
    > `["NEW", "SHP"]`, write `{"NEW": "Received, not yet shipped", "SHP": "Shipped to the
    > customer"}`, not `{"NEW": "NEW", "SHP": "shp"}`.

    The `concepts` node's task (only that node, since the reviewer may not add attributes, 02.16,
    P4) gains: "When a column is listed in `sampled_values`, give it an attribute on the concept
    of its table." P6 checks it. The reviewer's task gains: "An attribute whose column is listed in `sampled_values` must stay,
    on the same concept, under the same name, with the same column, and its concept keeps its
    table." The example is invented (no ACME name, AC19; not `AG`, `PH` or `Year`, AC22), and
    `Ord_State` is not a `mini` column, so the example cannot be confused with fixture data. The
    sentence added to the `concepts` task states P6, which the person decided on 2026-12-25.
11. **Reading the `concepts` answer for 02.28 (Open question 18).** `read_names` also keeps, for
    each attribute of the `concepts` answer, its concept's `table` and its own `column` when they
    are JSON strings, and `None` otherwise (absent, or any other JSON type). A `None` is not a
    shape error: P1's rules for what triggers an earlier node's repair do not change. An attribute
    is protected (02.28) when both are strings and `Sampling::column(table, column)` finds a
    sampled column (ASCII case ignored, `src/extract/sample.rs:37`); a non-string table or column
    cannot name a sampled column "as written in the `concepts` answer", so this is exactly the set
    02.28 protects. A `concepts` answer accepted by P1 has no repeats (P8): each (concept,
    attribute) pair occurs once, and every copy of a concept name has the same table, so each
    protected attribute is a single occurrence and the reviewer can always keep every one of
    them. Copies of one concept name under the same table are allowed (with different attribute
    names); the reviewer may merge them into one concept holding every protected attribute,
    which P4 accepts (step 2 reads the attributes of every copy of a name) and `check` does not
    flag. Before P8, a repeated protected pair, or one concept name under two tables, left the
    reviewer no valid answer (keeping both copies is `check`'s `error[duplicate-name]`,
    `src/check/free.rs:159`-`:184`; dropping one is `REMOVED_SAMPLED` or `MOVED_SAMPLED`; renaming
    one is an addition, P4); P8 sends such an answer back to the `concepts` node instead.
    P6 reads the same strings: a sampled column is covered when at least one attribute matches
    it in this way, so every attribute that covers a sampled column is protected.
12. **Fixture for AC23 (Open question 21).** `mini` as it is. Its `concepts` answer already puts
    four attributes on the four sampled columns (`ticket.status` on `Ticket_Log.Status_Code`,
    `ticket.wide` on `Wide_Code`, `visit.site` on `Visit.Visit_Site`, `visit.agent_ref` on
    `Visit.Agent_Ref`; `tests/extract.rs:18`), so every protected case of AC23 can be built from
    it, and neither its DDL nor its data change, which keeps AC18's list of sampled columns exact.
    The mock answers change so that the existing tests meet 02.23 and keep their current problem
    counts: `mini_reviewer()` (`tests/extract.rs:68`) gains a description on every concept,
    attribute, relationship and metric: for a concept right after `table` (where `ticket` already
    has it), for an attribute, relationship or metric as the last field of its object, so
    prefixes such as
    `{"name": "visit", "table": "Visit",` (`draft_writes_ddl_keys`, `tests/extract.rs:1276`) and
    `"table": "Agent"` (`:531`, `:872`) keep matching; and every existing test that builds a reply
    by `.replace` on an exact substring of `mini_reviewer()` gets that substring and its
    replacement updated to carry the same descriptions, with a guard assert that the substring
    occurs (added where there is none). On the branch these are:
    - `reviewer_cannot_add_attributes`: the `order` and `line` literals and their guards
      (`:1076`-`:1093`) and the `dropped` reply at `:1117`;
    - `reviewer_cannot_add`: the `agent` literal of `added_concept` (`:1013`-`:1016`), whose added
      `ghost` concept stays without a description (as for `added_others` below), and the metric
      literal at `:1057`. The ghost relationship, metric and rule that `added_others`
      (`:1017`-`:1029`) adds stay without descriptions: their description problems join the
      `problems` section, the test's `contains` assertions still hold, and adding descriptions
      there would only weaken the case;
    - `table_without_primary_key`: the `agent` literal (`:1240`-`:1243`); the added `note` concept
      gets a description, so the reviewer is still called once (`:1254`-`:1261`), and the draft
      assertion at `:1250`-`:1252` gains the description line the writer puts after `table`;
    - `unsampled_values_are_repaired_or_dropped`: the `level` literal at `:1184`;
    - `draft_writes_ddl_keys`: nothing; its assert at `:1281` already fails if the prefix at
      `:1276` stops matching.
    Step 10 makes these edits first and checks that the whole existing suite still passes,
    unchanged in what it asserts apart from the description line of `table_without_primary_key`,
    before adding 02.23's check.

### Design

**Command line.**

```text
ontoform extract --ddl <PATH> --model <openai:EXACT> --cache <PATH>
                 [--docs <PATH>]... [--sample-values <DIR>] [--sample-threshold <N>]
                 [--output <PATH>] [--force] [--record] [--allow-alias]
                 [--context-limit <BYTES>]
```

- `--model` is always required: the model is part of every cache key (`dag-agent:src/replay/mod.rs:236`),
  so a replay needs it too, and the header records it (02.7).
- `--cache` is required. Without `--record` the run is a replay: the inner executor fails every
  call, as item 00's `ReplayOnly` does (`src/bench/run.rs:59`), so nothing reaches a provider;
  a missing cache file is an input error (exit 2) before any call. With `--record`, a cache miss
  calls dag-agent's `RigNodeExecutor` (as `eval` does, `src/main.rs:203`) and the response is
  stored.
- `--output` defaults to `ontology.toml` (item 06, 06.18). An existing file is refused with exit
  2 before any call unless `--force` is given, so a hand-edited ontology is never overwritten by
  accident (02.5 still holds: with `--force` the draft is fresh, not merged). The draft is written
  through a temporary file in the same directory and a rename, so a failed run leaves no file
  and no partial file (AC5).
- `--context-limit` defaults to 65,536 (02.13).
- Exit codes: 0 when a draft is written (also with the `# TODO` concepts of 02.15 and the values
  dropped under 02.22); 2 for a usage or input error found before any call (unreadable or
  unparsable DDL, docs or CSV, alias model, a model string without `openai:`, the leak check,
  an existing output without `--force`, a replay without a cache file, threshold 0); 1 for a
  failure during the run (a draft refused after 3 repairs, a node context over the limit, a
  replay miss, a provider error, an earlier node's answer that is still not JSON of its shape
  after 3 repairs, P1). Every input is
  read and checked before the first call.
- On stderr, after a run: the tables without a primary key (02.15), the attributes whose values
  were dropped (02.22), and one summary line `extract: <N> model calls, <L> live, <S> s`, which
  is how the person gets the call count and wall-clock time for the record of AC12. Nothing on
  stderr goes into the draft.

**Modules and public API** (all items have `///` docs; errors per CLAUDE.md):

- `src/model_name.rs` (new, always built): `pub fn is_alias(name: &str) -> bool` for the part
  after `openai:`: `auto`, `latest`, or ending in `-latest` (02.11). `bench::check_model`
  (`src/bench/prompt.rs:105`, its test at `:114`) calls it instead of its own test, so `extract` and item 00 share one
  deny-list; item 00's behaviour and messages do not change.
- `src/hash.rs` (new, built with `eval` or `extract`): `pub(crate) fn sha256_hex(&[u8]) ->
  String`, moved from `src/bench/data.rs:71`; `src/bench/data.rs` and `src/bench/run.rs:16` (which
  imports it from `super::data`) then use it.
- `TEMPERATURE` moves from `src/bench/run.rs:32` to
  `src/model_name.rs` (always built), and `bench` re-exports it, so item 00 and `extract` record
  one text that cannot drift.
- `src/schema/ddl.rs` (changed, additive): `Column` gains `pub type_name: String` (the type as
  sqlparser prints it, for example `VARCHAR(20)`) and `pub fn is_text(&self) -> bool` (the type
  name up to `(`, trimmed, is `CHAR`, `VARCHAR` or `TEXT`, ASCII case ignored; 02.20); `Table`
  gains `pub primary_key: Vec<String>`, the key columns in the DDL's order, from a `PRIMARY KEY
  (...)` table constraint (`ACME:ACME_Insurance/DDL/ACME_small.ddl:17`) or a column's own
  `PRIMARY KEY` option, empty when there is none. sqlparser 0.64 gives the constraint as
  `TableConstraint::PrimaryKey` with `columns: Vec<IndexColumn>` (`sqlparser-0.64.0:src/ast/table_constraints.rs:463`),
  so `ASC` is dropped. The only struct literals are in `src/schema/ddl.rs` itself (`:100`, `:204`).
  Foreign keys are not needed: 02.20 samples a foreign-key column like any other text column.
- `src/extract/` (new, `#[cfg(feature = "extract")]`):
  - `mod.rs`: `pub struct ExtractConfig { ddl: PathBuf, docs: Vec<PathBuf>, sample_values:
    Option<PathBuf>, sample_threshold: usize, model: String, allow_alias: bool, cache: PathBuf,
    context_limit: usize, output: PathBuf, force: bool }` (fields `pub`); constants `NODE_IDS:
    [&str; 5] = ["concepts", "relationships", "metrics", "rules", "reviewer"]`, `MAX_REPAIRS = 3`,
    `MAX_TOKENS = 16_384`, `TIMEOUT_MS = 300_000`, `DEFAULT_CONTEXT_LIMIT = 65_536`,
    `DEFAULT_SAMPLE_THRESHOLD = 50`.
    `pub fn prepare(config: &ExtractConfig) -> Result<Prepared, ExtractError>` reads and checks
    every input (no call); `pub struct Prepared { pub schema: Schema, pub ddl_text: String, pub
    docs: Vec<String>, pub sampling: Option<Sampling>, pub config: ExtractConfig }` (`sampling` is
    `None` exactly when `--sample-values` is absent, and then no file but the DDL and the docs was
    opened); `pub async fn extract(prepared: &Prepared, inner: Box<dyn
    NodeExecutor>) -> Result<Extraction, ExtractError>` runs the pipeline; `pub async fn
    extract_to_file(config: &ExtractConfig, inner: Box<dyn NodeExecutor>) -> Result<Extraction,
    ExtractError>` does both and writes the draft only on success, through `<output>.tmp` in the
    output's directory and `std::fs::rename` (no `tempfile` in the `extract` feature); a stale
    `<output>.tmp` is overwritten. The CLI calls `extract_to_file`; tests call it with a mock inner
    executor, so "writes no file" (AC5) is tested on the same code path the CLI runs.
    `Extraction { pub draft: String, pub calls: Vec<CallRecord>, pub live_calls: usize, pub
    tables_without_key: Vec<String>, pub dropped_values: Vec<String> }`.
    `CallRecord { pub node: String, pub attempt: u32, pub preamble: String, pub message: String,
    pub sections: Vec<Section> }` is the exact text sent: `message` is dag-agent's own
    `user_message` (`dag-agent:src/nodes/llm.rs:349`), so it is the text the cache key hashes.
    `Section { pub id: String, pub text: String, pub origin: Origin }` with `Origin::Supplied`
    (templates, DDL, docs, sampled values) or `Origin::Model` (an earlier node's answer, a
    previous answer, and the problem list, which quotes the model's names). The `repair` section is `Supplied`. The `problems` section is `Model`: each line is
    ontoform's fixed wording around names the model chose, and AC7 exempts the model's own words;
    the fixed wordings are checked separately (see `leak_check`). Tests read prompts
    from `calls`: the cache file stores only hashes of them (`dag-agent:src/replay/mod.rs:84`).
  - `error.rs`: `ExtractError` (thiserror) with `exit_code()`, as `BenchError` has
    (`src/bench/error.rs:159`); variants for input errors (2), `AliasModel` (2), `Leak { path, of }` (2),
    `OutputExists` (2), `NoCache` (2), `ContextTooLarge { node, attempt, bytes, limit }` (1),
    `NotJson { node, attempt, message }` (1, after the node's last repair, P1; amended: also a
    `concepts` answer still failing P8 or P6, whose message is the joined P8 and P6 errors; the variant's
    `Display`, "the answer is not valid: <message>", `src/extract/error.rs:69`, already fits, so
    only its doc comment changes, saying the name is historical; no rename, to keep the public
    API stable), `Refused { problems: Vec<String> }` (1),
    `Call { node, attempt, source: NodeError }` (1).
  - `leak.rs`: the SHA-256 of the three files of 02.2 as constants, taken from
    `bench/acme/SHA256SUMS:33`, `:35` and `:36`; a unit test reads `SHA256SUMS` and asserts they
    match, so a re-vendored file cannot slip past. A `--docs` file whose hash equals one is
    refused (AC7). `extract` reads nothing under `bench/` at run time.
  - `inputs.rs`: reads the DDL (`schema::parse_ddl`), the docs (UTF-8, sorted by the bytes of
    the path as given, 02.10, each hashed for the leak check), and renders the input sections.
  - `sample.rs` (re-exported from `extract` as `sample`, `Sampling`, `SampledColumn`, since
    `tests/extract.rs` calls it): `pub fn sample(dir, schema, threshold) -> Result<Sampling, ExtractError>`,
    `Sampling { threshold: usize, columns: Vec<SampledColumn>, opened: Vec<PathBuf>, missing_tables: Vec<String> }`,
    `SampledColumn { table, column, values: Vec<String> }` (table and column spelled as in the
    DDL, values distinct, non-empty after trimming (P5) but written untrimmed, in bytewise
    order). It lists `<DIR>` with `read_dir`, keeps
    names with the exact extension `csv` whose stem matches a DDL table ignoring ASCII case (as
    `src/bench/db.rs:74`, `:89`), and opens only those, with the `csv` crate at its default `Trim::None`, as item 00 does
    (`src/bench/db.rs:382`-`:384`), so values reach `sample` untrimmed (P5); headers map to DDL
    columns as in item 00 (`src/bench/db.rs:391`-`:394`, trimmed, ASCII case ignored, unknown
    header is an input error). A column is sampled when it `is_text()`, is not on its own the
    whole primary key, has at least one non-empty field, and its distinct non-empty values are
    fewer than the threshold and fewer than its non-empty rows (02.20), where "non-empty" means
    non-empty after trimming whitespace (P5). `opened` lets AC18 assert
    which files were opened, without file permissions.
  - `prompt.rs`: the five preambles, the node specs and the context check (below).
  - `answer.rs`: the JSON types, reading an answer, the reviewer-scope check (02.16) and the
    values check (02.22). Amended (answer 11): `EarlierNames::attributes` changes from
    `Vec<(String, String)>` to `Vec<EarlierAttribute>`, `pub struct EarlierAttribute { pub
    concept: String, pub name: String, pub table: Option<String>, pub column: Option<String> }`;
    `EarlierNames` is public but used only inside `src/extract/` and its unit tests, so no caller
    outside changes. The item tables that P8 compares are local to `read_names`, so
    `EarlierNames` gains no other field.
  - `quality.rs` (new, amendment): the checks of 02.23, 02.24 and 02.27 to 02.29 as pure
    functions over a `ReviewerAnswer`, the `Sampling` and the protected attributes, returning
    problem texts in a fixed order; and the fixed wordings as `pub const` templates with the
    placeholders `<a>`, `<c>`, `<e>`, `<code>`, `<table>` and `<column>`, filled in one pass over the template, so that tests can
    check the templates themselves (AC22's "fixed problem wording"; the AC7 check of fixed
    wordings in `leak_check`). Exactly the wordings of the spec, the quotes not included:
    `NO_CONCEPT_DESCRIPTION` "concept `<c>` has no description", `NO_ATTRIBUTE_DESCRIPTION`
    "attribute `<a>` of concept `<c>` has no description", `NO_RELATIONSHIP_DESCRIPTION`
    "relationship `<e>` has no description", `NO_METRIC_DESCRIPTION` "metric `<e>` has no
    description", `ECHOED_MEANING` "attribute `<a>` of concept `<c>`: meaning for code `<code>`
    repeats the code; say what it means", `MISSING_MEANING` "attribute `<a>` of concept `<c>` has
    no meaning for code `<code>`", `REMOVED_SAMPLED` "reviewer removed attribute `<a>` of concept
    `<c>`, whose column was sampled", `MOVED_SAMPLED` "reviewer changed the column or table of
    attribute `<a>` of concept `<c>`, whose column was sampled", `BLANK_MEANING` "attribute `<a>`
    of concept `<c>`: meaning for code `<code>` is blank; say what it means", and for P6
    `NO_ATTRIBUTE_FOR_SAMPLED` "sampled column `<table>.<column>` has no attribute". Only that
    template of P6 is in `quality.rs`; the P6 check itself is a function of `pipeline.rs`, run
    on the `EarlierNames` of the `concepts` answer right after `read_names` succeeds. The P8
    check is part of `read_names` in `answer.rs`, since its errors, like the shape errors, name
    only item and attribute numbers; the item tables it compares stay local to `read_names`. Placeholders are
    filled in one pass over the template, so a name the model chose that itself contains `<c>`
    is not filled again. Re-exported from `extract` as `quality`.
  - `toml_out.rs`: the header and the deterministic TOML writer (02.3, 02.7, 02.18).
  - `pipeline.rs`: the chain, the repair loops (the reviewer's, 02.4, and each earlier node's, P1), `ReplayOnly` (fails every call, naming node and
    attempt) and `Counting` (wraps the live executor and counts calls that reach it).
- `src/lib.rs` (changed): `#[cfg(feature = "extract")] pub mod extract;`, `pub mod model_name;`,
  `mod hash;` (cfg'd).
- `src/main.rs` (changed): subcommand `extract`; without the feature it refuses as `eval` does
  (`src/main.rs:115`-`:134`); `exit_code` maps `ExtractError` like `BenchError` (`src/main.rs:52`-`:55`).
- `Cargo.toml` (changed): `serde_json = { version = "1.0", optional = true }` (already in
  `Cargo.lock` through dag-agent; stays a dev-dependency too); feature
  `extract = ["dep:dag-agent", "dep:tokio", "dep:csv", "dep:sha2", "dep:async-trait",
  "dep:serde_json"]`; `default = ["extract"]` (02.9); `[[test]] name = "extract"
  required-features = ["extract"]`. `eval` is unchanged.
- `.gitattributes` (changed): `tests/fixtures/extract/** -text`, as `bench/acme/**` has
  (`.gitattributes:1`), so a checkout never rewrites the committed cache or draft and the cache's
  SHA-256 in the header stays true.

**The nodes (02.1, 02.12, 02.17).** Every node has the model of `--model`, `MAX_TOKENS`,
`TIMEOUT_MS`, no tools and no providers, and a `RunContext` without a document, so dag-agent's
document cut never applies (X3; as `src/bench/prompt.rs:79`). Input IDs, in this order (dag-agent
writes each as a `## <id>` section in `spec.inputs` order, `dag-agent:src/nodes/llm.rs:383`):

| Node | Inputs |
|---|---|
| `concepts` | `ddl`, `docs`, `sampled_values`¹ |
| `relationships` | the same, then `concepts` |
| `metrics` | the same, then `concepts`, `relationships` |
| `rules` | the same, then `concepts`, `relationships`, `metrics` |
| `reviewer` | the same, then `concepts`, `relationships`, `metrics`, `rules` |

On a repair, sections are appended after all of the node's inputs above, always last: an
earlier node (P1) appends `previous_answer`, `repair`; the reviewer appends `previous_answer`,
`problems`, `repair`. For an earlier node, `previous_answer` is its own last answer (`Model`) and
`repair` (`Supplied`) reads `Repair attempt <n> of 3. Your previous answer is not valid:
<error>.`, where `<error>` is the error of attempt n−1. To keep that error free of the model's
text (the `repair` section is `Supplied`, so AC7's leak check reads it), an earlier answer is first
parsed into a plain `serde_json::Value`, whose syntax errors give only a position (for example
`expected value at line 1 column 1`), and its shape is then checked by ontoform's own messages,
which name only the keys ontoform expects (the array's name, `attributes` and `name`) and item numbers, never a key the model wrote (for example `item 1 of "metrics" has no string "name"` or `item 2 of "concepts" has attribute 1 with no string "name"`);
typed deserialization, whose errors quote values, is not used for earlier answers. Later nodes
receive only the node's accepted answer. `Scripted` and `ReplayOnly` learn the attempt from the
`repair` input: none means attempt 0, otherwise the `<n>` it starts with.

¹ only with `--sample-values` (AC17). `ddl` is the DDL file's text, verbatim, as item 00's schema
arm sends it. `docs` is `(no documentation was given)` or each file's text under `### Document
<n>`, numbered from 1 in the order of 02.10; no file name or path appears (AC13).
`sampled_values` is one line per sampled column, `<Table>.<Column>: <JSON array of the values>`
(JSON string escaping, so a value with a comma or quote stays unambiguous), or `(no column met
the sampling rules)`. An earlier node's section is its accepted answer exactly as the model
returned it, fences included; the fence is unwrapped only to read it.

Each preamble is a shared part plus the node's task. The shared part says what an ontology entry
is, that answers are one JSON object and nothing else, that `key` is never needed (02.14), that
values may only use sampled codes (02.22), and asks for business-meaningful attribute names
(02.19) with an invented example: a column `Ord_Ship_Dt` of a table `Sales_Order` becomes
`ship_date`, not `ord_ship_dt` (AC19; no ACME name). The reviewer's task says it may correct or
remove entries but never add a concept, relationship, metric, rule or attribute (02.16, P4; an
attribute is identified by its concept's name and its own name, so renaming one is adding one), and how to read a
`problems` section.

**Context limit (X3, 02.13).** Before each call, as `src/bench/prompt.rs:89` does: `preamble.len()
+ user_message(spec, inputs, ctx).len()`; over the limit is `ContextTooLarge` naming the node and
attempt, and no call is made for it or anything after it (AC11). Repairs are checked too.

**What the model returns (Open question 2).** One JSON object. A reply wrapped in a single
fenced block (```` ```json ```` or ```` ``` ````) is unwrapped first; nothing else is cleaned.

- `concepts`: `{"concepts": [Concept]}`; `relationships`: `{"relationships": [Relationship]}`;
  `metrics`: `{"metrics": [Metric]}`; `rules`: `{"rules": [Rule]}`.
- `reviewer`: `{"name": str, "description": str?, "concepts": [...], "relationships": [...],
  "metrics": [...], "rules": [...]}`.
- `Concept {name, table?, description?, attributes: [Attribute]?}`, `Attribute {name, column,
  description?, values: {code: meaning}?}`, `Relationship {name, from, to, cardinality, join:
  [{from, to}]?, description?}`, `Metric {name, concept, aggregation, measure, filter?, grain:
  [str]?, description?}`, `Rule {name, statement, predicate?, description?}`. These are item 01's
  fields (item 01, How, "The file format") without `key` and `renamed_from`: `key` comes from the
  DDL (02.14), and a fresh draft renames nothing (02.5).
- The reviewer's answer is read strictly (`serde_json` into these structs,
  `deny_unknown_fields`, except that a `key` field is accepted and ignored, since 02.14 decides the
  key). A reply that does not read is a problem for the repair loop, like a `check` error.
- The four earlier answers are read only for their names, to know what the reviewer was given
  (02.16, P4): each must be a JSON object holding its array, each item an object with a string
  `name`; in the `concepts` answer, an item's `attributes`, if present, must be an array of
  objects each with a string `name`. Each is read right after its node answers, before the next node's call. A `concepts`
  answer that reads is then checked for repeats (P8), with sampling on or off, walking its items
  in order and, for each item, first its name and then its attributes in order:
  - (b) an item whose `name` equals (exactly) that of an earlier item, the first with that name,
    and whose `table` differs from that first item's: both strings that differ with ASCII case
    ignored, or one a string and the other absent or not a string (two items without a string
    `table` have the same table). Error: `item <n> of "concepts" has the same name as item <m>
    but another table`, where `<m>` is the first item with that name;
  - (a) an attribute whose `name` equals (exactly) that of an earlier attribute of an item with
    the same concept name (the same item, or an earlier copy). Error: `item <n> of "concepts" has
    attribute <i> with the same name as attribute <j> of item <m>`, naming the first such
    attribute (`<m>` equals `<n>` when the first is in the same item).

  Items and attributes are numbered from 1, as in P1's shape errors, and the errors name no text
  of the answer, so the `repair` section stays text ontoform supplies (AC7). With sampling
  on, the answer is then checked for P6: every sampled column, in DDL order
  (the order of `Sampling::columns`), not covered by an attribute (answer 11) gives the error
  "sampled column `<table>.<column>` has no attribute", and all such errors of one answer are
  joined with `; ` into the one error that the `repair` line quotes, after the P8 errors of the
  same answer (P8 errors first, in the walk's order, then P6's). The table and column names
  come from the DDL, so the `repair` section stays text ontoform supplies (AC7). A shape error
  stops the reading first, so an answer gets either shape errors or P8 and P6 errors, never both. One that is not
  read, or fails P8 or P6, is repaired (P1): the same node is called again as attempt 1, 2 or 3, with the repair sections
  described under the node table; the first answer that reads (and, for `concepts`, passes P8 and, with sampling on, P6) is accepted and passed on, and the failed ones are
  not. If attempt 3 still does not read or still fails P8 or P6, the run fails with `NotJson` naming the node and the last
  error, exit 1, before any later node's call, and no file is written. Being passed on verbatim,
  everything else in an accepted answer reaches the later nodes untouched. An earlier node's
  repairs count separately from the reviewer's (each node has its own 3).

**One reviewer attempt.** Attempt 0 is the reviewer's first call; attempts 1 to 3 are repairs
(02.4). For each attempt, in order:

1. read the answer (above);
2. 02.16: every concept, relationship, metric and rule name must occur, compared exactly (names are
   case-sensitive in item 01's format), among the names of that kind in the four earlier answers; each that does not is a problem (`reviewer added concept
   `<name>`, which no earlier node proposed`); likewise every attribute, as the pair (concept
   name, attribute name), must occur among the attributes the `concepts` answer gave that
   concept (P4; `reviewer added attribute `<attribute>` to concept `<concept>``); when a concept
   name repeats in the `concepts` answer, that means the attributes of every copy of it, as the
   code does (`src/extract/pipeline.rs:505`-`:515`);
3. protected attributes (02.28, amendment; sampling on only): for each attribute the `concepts`
   answer protects (answer 11), in that answer's order, look up the first reviewer concept with
   the same name (exact) and in it the attributes with the same name (exact). None:
   `REMOVED_SAMPLED`. Some, but the concept has no `table`, or its `table` differs from the
   protected one, or none of those attributes has the protected `column` (both compared with
   ASCII case ignored): `MOVED_SAMPLED`. One problem per protected attribute at most (P8 makes
   each protected attribute a single occurrence, answer 11);
4. values, attribute by attribute in answer order (concepts in order, then their attributes in
   order): with sampling off, every `values` is removed and noted (answer 5), never a problem,
   and nothing else in this step applies (02.22, 02.24, 02.29). With sampling on, the attribute's
   sampled column is the one `Sampling::column` finds for its concept's `table` and its `column`
   (ASCII case ignored), or none:
   - first, each key of its `values` (in the map's bytewise key order) that is not exactly one of
     that column's sampled values, or every key if there is no sampled column, is an unsampled
     problem naming the attribute and the key (02.22, AC20; the existing wordings,
     `src/extract/pipeline.rs:434`-`:442`, are kept);
   - then, only if there is a sampled column, for each of its sampled codes in bytewise order:
     no key equal to the code (compared exactly, as 02.22 compares keys; with no `values` at all,
     every code): `MISSING_MEANING` (02.27); a meaning that is empty after `str::trim`:
     `BLANK_MEANING` and nothing else (02.29, which counts it as present for 02.27); a meaning
     equal to the code after trimming and Unicode lower-casing (answer 9): `ECHOED_MEANING`
     (02.24). Keys that are not sampled codes are never judged for echo or blankness, so they get
     only the unsampled problem above (02.24, 02.29, AC22, AC24);
5. descriptions (02.23, amendment): in answer order, each concept and then each of its
   attributes, then each relationship, then each metric, whose `description` is absent or empty
   after `str::trim`: `NO_CONCEPT_DESCRIPTION`, `NO_ATTRIBUTE_DESCRIPTION`,
   `NO_RELATIONSHIP_DESCRIPTION` or `NO_METRIC_DESCRIPTION`. Rules and the top-level
   `description` are not checked;
6. convert to TOML (below) and run `check::check` with the DDL; every error is a problem, written
   `error[<code>]: <message>` without a position (the model never sees the TOML, so line numbers
   would mean nothing), except a `missing-key` at a concept whose table is in the DDL and has no
   primary key (answer 3; matched by the diagnostic's position, which is the concept entry's).
   Warnings are not problems. With sampling on, `check` runs on a copy of the answer from which
   the unsampled keys of step 4 are removed, and a `values` that this removal left with no key
   is removed too (amendment; before it, `check` saw the unsampled keys). A `values` that was
   already `{}` in the answer is left in the copy, so `check` still reports it as
   `error[invalid-values]` (`src/ontology/raw.rs:246`-`:247`), a `Problem::Other` that goes to
   repair and, kept to attempt 3, refuses the run, as before the amendment. So a key that was not
   sampled gets only its unsampled problem even when its meaning is exactly empty
   (`"zqst-x": ""`, which `check` would report as `error[invalid-values]`,
   `src/ontology/raw.rs:262`-`:263`), and is dropped after the last repair as 02.22 says (AC24).
   The copy is used only for `check`; the draft is written from the answer after the drop of the
   paragraph below, which removes the same keys and the same emptied `values`. Sampled codes stay in the copy, so
   an exactly empty meaning of a sampled code gets `check`'s `error[invalid-values]` as well as
   `BLANK_MEANING` (02.29).

Steps 3 to 5 live in `quality.rs` except the unsampled-key part of step 4, which stays in
`pipeline.rs` because it carries the indexes needed to drop keys; `pipeline.rs` merges them in the
order above. In `pipeline.rs`, `Problem::Unsampled` gains the key (`code: String`), since keys are
now dropped one by one; every problem of steps 1 to 3, the rest of step 4, and steps 5 and 6 is
`Problem::Other`.

No problems: the draft is accepted. Problems and an attempt left: the next attempt sends the
reviewer's inputs plus `previous_answer` (the answer just read, verbatim), `problems` (one per
line, in the order found, which is the order above and `check`'s sorted order) and `repair`
(`Repair attempt <n> of 3.`). The `repair` line keeps each attempt's cache key distinct: without
it, a model that repeated an answer would get the same input twice, and the cache would answer
attempt 2 with attempt 1's reply, so the loop could never get a new answer. Problems after attempt
3 (amended for 02.25 and 02.27): if every remaining problem is an unsampled key
(`Problem::Unsampled`), each such key alone is removed from its attribute's `values` (the sampled
codes and their meanings stay), a `values` left with no key is removed (item 01 has no empty
`values`), each attribute that lost a key is listed once, in answer order, in
`Extraction::dropped_values` and on stderr (02.22, 02.27), and then steps 3 to 6 run once more on
what remains; the draft is accepted only if they find nothing, else `Refused` with what they
found. If any remaining problem is of another kind, nothing is removed: `Refused` with all the
last attempt's problems, printed one per line on stderr, exit 1, no file (AC5, 02.25). Before the
amendment a whole `values` was removed; the stderr line for sampling on becomes `note: dropped
values of <concept>.<attribute> whose codes were not sampled` (it was `note: dropped values of
<concept>.<attribute>: they hold codes that were not sampled`, `src/main.rs:238`), since some
values may now stay.

**JSON to TOML (02.3, AC6).** A hand-written writer, not `toml::to_string`, because the draft
needs comments (the header, 02.7; `# TODO: choose a key`, 02.15), which serde cannot emit.
Order: header, a blank line, `format = 1`, `name`, `description`; then each `[[concepts]]`
(fields `name`, `table`, `key`, `description`, then each `[[concepts.attributes]]` with `name`,
`column`, `description`, `values`), `[[relationships]]`, `[[metrics]]`, `[[rules]]`, each in the
reviewer's order with fields in the order of item 01's format, absent optional fields omitted.
Strings are quoted by `toml::Value::String(s).to_string()`, so escaping is the `toml` crate's;
`values` is a `BTreeMap` written as an inline table in key order, keys bare when they match
`[A-Za-z0-9_-]+` and quoted otherwise; `join` is an array of inline tables. Since the JSON is
read into structs and `values` into a `BTreeMap`, the order of the JSON's object keys cannot
reach the output (AC6). `key` is the table's DDL primary key, spelled as in the DDL (02.14); for
a table without one, no `key` and `# TODO: choose a key` on the line directly above
`[[concepts]]` (02.15). A concept whose `table` is not in the DDL also gets no `key`; `check`'s
`unknown-table` then goes to the repair loop.

**The header (02.7, 02.18, Open question 9).** Exactly these lines, then a blank line:

```text
# Draft ontology generated by `ontoform extract`. Review it before merging.
# ontoform-version: 0.0.0
# model: openai:gpt-oss-120b
# cache-sha256: <64 lowercase hex digits>
# sample-values: no
```

With sampling, the last line is `# sample-values: yes; threshold <N>; columns <T.C>, <T.C>` (DDL
order, `, `-separated), or `...; columns (none)` when no column qualified. Item 03 parses the
line starting `# sample-values: ` (03.11). The cache hash is of the cache file's bytes after the
run's last call; on a replay the file is unchanged, so the hash is too. Nothing in the header
depends on a path, the clock, the machine or the user (AC8).

**Determinism and machine independence.** Prompts contain file contents only, never a path
(AC13). Docs are ordered by path bytes (02.10), sampled columns by DDL order, values bytewise.
Nothing iterates a `HashMap` for output; dag-agent's input map is read in `spec.inputs` order
(`dag-agent:src/nodes/llm.rs:381`-`:382`). The run reads no clock except for the stderr
summary's elapsed time, which never reaches the draft or a prompt.

### Test plan

`tests/extract.rs` (required feature `extract`) runs the binary for CLI behaviour and calls
`ontoform::extract` with a mock inner executor for the rest. Tests unset `DAG_AGENT_API_KEY`,
`FREELLMAPI_API_KEY` and `OPENAI_API_KEY` for the binary (`dag-agent:src/nodes/provider.rs:13`,
`:17`) and use no network. Fixtures: `tests/fixtures/extract/acme/cache.jsonl` and
`expected.toml` (the committed ACME recording; recorded by a person, step 9);
`tests/fixtures/extract/mini/` with a DDL in lower-case types holding a composite-key table, a
table without a primary key, and the columns AC18 lists, its `data/` directory (CSVs with stems in
another case, one stray CSV, a `.r2rml` file and a `.CSV` file, each with distinctive strings),
and two docs. The DDL also holds two P4 tables, `Sales_Order` (`Ord_Ship_Dt`, `Ord_Status`,
primary key `Ord_Id`) and `Sales_Line` (`Line_Qty`, primary key `Line_Id`), invented names free of
ACME's (AC19); `mini/data` has no CSV for either, so they add no sampled column to AC18's four
(each gives the stderr note of answer 6, and no test expects an empty stderr from `mini`). `tests/fixtures/extract/whitespace/` has its own DDL (text columns, one table per
case of `whitespace_fields_are_empty`, with no primary key, so the whole-key rule never applies) and its `data/` CSVs, with stems equal to the table names.
`tests/common/mod.rs` needs `eval` (it uses `ontoform::bench`, `tests/common/mod.rs:143`, and
`tempfile`), so the new helper is `tests/common_extract/mod.rs`, used by `tests/extract.rs` only:
`Scripted`, a `NodeExecutor` that answers by node and attempt from a table and records every
call it sees, and `replay_cli`, which runs the binary in replay mode on a cache `Scripted`
recorded, with the same `--model`, DDL, docs and sampling options the recording used (or the
keys would not match), and returns exit code, stderr and whether the output exists. `tempfile = "3.27"` is
added to `[dev-dependencies]` (already in `Cargo.lock`; it stays an optional `eval` dependency).
CLI-level checks of a mock scenario record it with `Scripted` into a temporary cache, then replay
it through the binary with `replay_cli`.

| Test | Checks |
|---|---|
| `acme_draft_replays_offline` | AC1: the binary, no key, no `--record`, on the ACME DDL with `--sample-values bench/acme/data`, the committed cache and the model of its header, writes a file byte-identical to `expected.toml`; its `# sample-values:` line names exactly `Agreement_Party_Role.Party_Role_Code` and `Policy_Amount.Amount_Type_Code`; the cache file's bytes are unchanged |
| `acme_draft_passes_check` | AC2: `ontoform check expected.toml --ddl bench/acme/DDL/ACME_small.ddl` exits 0 |
| `pipeline_has_five_nodes` | AC3: on `mini` with docs and sampling, `calls` has the five node IDs in the order of 02.1, each node's `spec.inputs` as in the table above, and each `message` contains the DDL text, each doc's text, the sampled-values lines and every earlier node's answer verbatim |
| `no_call_bypasses_cache` | AC4: a full library replay of the committed ACME cache with an inner executor that fails and counts sees 0 calls and gives `expected.toml`; and on `mini`, a run recorded with `Scripted` into a temporary cache, including one earlier-node repair (P1) and one reviewer repair, replays with a failing inner executor to the same draft |
| `invalid_draft_is_repaired_then_refused` | AC5: `Scripted`'s reviewer always answers with an `unknown-table` error; the reviewer is called 4 times (attempt 0 and 3 repairs), each repair's `problems` holds the error, the temporary cache has 8 lines, the error is `Refused` with exit code 1 and the error's text holds the diagnostics, and no output file exists; replayed through the binary with `replay_cli`: exit 1, stderr holds each problem line, no output file; a second case repaired at attempt 2 writes the draft |
| `intermediate_answer_is_repaired_then_refused` | P1: `Scripted`'s `metrics` answers invalid JSON holding the distinctive string `zq-leak-probe` at attempt 0, a shapeless object `{"metrics": [{"label": "zq-leak-probe"}]}` at attempt 1, then a valid answer at attempt 2. Checks: `metrics` reaches the inner executor 3 times; attempt 1's `repair` is `Repair attempt 1 of 3. Your previous answer is not valid: ` followed by serde_json's syntax message, attempt 2's ends `item 1 of "metrics" has no string "name".`; `zq-leak-probe` is in each repair's `previous_answer` and in no `repair` section; the cache has exactly 7 lines, one per call (no repair was a cache hit); `rules` and `reviewer` receive only the accepted answer; a replay of that cache with a failing inner executor gives the same draft. Second case: `metrics` never answers valid JSON; it is called 4 times, `rules` and `reviewer` never, the error is `NotJson` naming `metrics` with `attempt == 3`, exit code 1, and through `replay_cli` the process exits 1 with the error on stderr and no output file |
| `json_to_toml_is_deterministic` | AC6: one answer converted 100 times, and a copy with every object's keys reversed, give identical bytes |
| `leak_check` | AC7: the binary refuses `--docs` set to each of `insurance.ttl`, the R2RML file and `acme-benchmark.ttl` with exit 2 and creates no cache file; and the `Supplied` sections and preambles of every call in a replay of the committed ACME cache contain none of the forbidden strings of AC7, read from `bench/acme/` by a test helper that collects every `QandA:prompt` and `QandA:queryText` literal (both `"..."` and `"""..."""`; this covers the SQL and the SPARQL gold queries), every `rdfs:comment` and `rdfs:label` literal of `insurance.ttl` (labels dropped when they occur, ASCII case ignored, in the DDL, the docs or the sampled values), and every `rr:template` and `rr:tableName` value; Turtle string escapes (`\n`, `\"`, `\\`) are undone before matching; ontoform's fixed problem wordings are checked as well |
| `header_names_version_model_cache` | AC8: with and without sampling, the header is exactly the lines above, with `CARGO_PKG_VERSION`, the model and the SHA-256 of the cache file; two runs from different working directories with `TZ` and `HOME` changed give the same header; no line contains a path or a date |
| `refuses_alias_model` | AC9: the binary refuses `openai:auto`, `openai:latest` and `openai:gpt-x-latest` with exit 2 and no cache file created; `--allow-alias` lets `openai:auto` past the check (it then stops at the missing cache, exit 2, with a different message); `openai:gpt-oss-120b` passes the check |
| `extract_in_default_build` | AC10: `Cargo.toml`'s `features.default` contains `extract`; the binary's `extract --help` exits 0. The sizes are recorded by steps 1 and 8 |
| `oversized_context_fails` | AC11: `Scripted`'s `relationships` answer is a valid `{"relationships": [...]}` of 70,000 bytes, so `metrics` exceeds the default limit; the error is `ContextTooLarge` naming `metrics`, and the inner executor saw only `concepts` and `relationships` |
| `spec_record_matches_cache` | AC12: reads the block between `<!-- recording:start -->` and `<!-- recording:end -->` in this spec; its model equals every cache line's `components.model`, its call count equals the number of cache lines, its cache path is the fixture and its live run count is 1 |
| `machine_independent` | AC13: `mini` copied under two temporary roots; run 1 records with `Scripted` and docs in one order, run 2 replays from the other root with docs in the other order and a failing inner executor; same keys (replay succeeds), same draft, docs in path order, no `message` contains either root; the binary replays the same cache with relative paths from a different `current_dir` to the same draft |
| `draft_writes_ddl_keys` | AC14: every tabled concept's `key` is its table's primary key in DDL order, including the composite one, even when `Scripted` sends a wrong `key` |
| `table_without_primary_key` | AC15: the no-key table's concept has no `key` and `# TODO: choose a key` on the line above its `[[concepts]]`; `tables_without_key` names it; the reviewer is called once; `check` on the draft reports `error[missing-key]` for it; through `replay_cli`: exit 0 and the table's name on stderr |
| `reviewer_cannot_add` | AC16: a reviewer answer with a new concept, and separately a new relationship, metric and rule, is a problem and goes to repair; one that renames nothing but drops a metric and fixes a description is accepted. Amended: with sampling on, removing `visit.site` (protected) goes to repair with the `removed` line of 02.28, and with sampling off the same reply is accepted with no repair; `ticket.status` with `column` `Ref_Number` and no `values` goes to repair with the `changed` line of 02.28. AC16 is checked jointly with `sampled_codes_need_meanings` (AC23), which has the cases in full |
| `no_data_without_sample_values` | AC17: without `--sample-values`, `Prepared.sampling` is `None` (so `sample()` never ran and no data file was opened), no call has a `sampled_values` section and no `message` contains any of `mini/data`'s distinctive strings |
| `reviewer_cannot_add_attributes` | P4, on `mini`: the `concepts` answer gives concept `order` (table `Sales_Order`) the attributes `ship_date` (`Ord_Ship_Dt`) and `status` (`Ord_Status`), and concept `order_line` (table `Sales_Line`) the attribute `quantity` (`Line_Qty`). A reviewer answer adding `total` to `order` is a problem naming both, and the repair loop runs; one that moves `status` from `order` to `order_line` is a problem for that concept's new attribute (it is absent from that concept's input); one that drops `status` and fixes `ship_date`'s description is accepted with no repair; an answer still adding an attribute after attempt 3 is `Refused`, exit 1 |
| `sample_values_under_threshold` | AC18: `sample()` on `mini/data` samples exactly the four columns AC18 lists, values bytewise; `opened` holds only the DDL tables' `.csv` files; with threshold 4, exactly three; the stray, `.r2rml` and `.CSV` files' strings appear in no prompt or draft; the draft from `Scripted` carries the values, passes `check`, and its header names exactly the sampled columns; a fixture whose sampled values push `concepts` past a small `--context-limit` gives `ContextTooLarge` naming `concepts` |
| `whitespace_fields_are_empty` | P5, on the `whitespace` fixture through `sample()`, at the default threshold unless said: a text column with `AG`, `AG`, `PH`, `PH` and two fields of spaces is sampled with values `AG`, `PH` only; a column whose fields are ` `, ` `, a tab (without trimming, 2 distinct in 3 rows, so sampled) is not sampled and not in `Sampling.columns` (so not in the header); a column `a`, `b`, ` `, ` ` (without trimming, 3 distinct values in 4 rows, so sampled) is not sampled (2 distinct in 2 non-empty rows); a column `a`, `a`, `b`, `c` plus a field of spaces is sampled with `a`, `b`, `c` at the default threshold, and also with threshold 4, where without trimming it would have 4 distinct values and be excluded; a column ` x `, ` x ` is sampled with the one value ` x `, spaces kept |
| `prompt_asks_for_business_names` | AC19: every preamble contains the business-names sentence; no preamble or template contains, as a whole identifier, ASCII case ignored, any table or column name of the ACME DDL that contains `_`. Amended: the same holds for every `quality::` template, and every preamble contains the quality paragraph of answer 10 |
| `unsampled_values_are_repaired_or_dropped` | AC20: the three cases of AC20, with sampling on (unsampled key repaired; still there after attempt 3 is dropped, listed and exit 0; values on an integer column and on a column at the threshold treated the same) and off (dropped, no repair, noted); the dropped case through `replay_cli`: exit 0 and the attribute on stderr. Amended for 02.27: in the case still there after attempt 3 (`ticket.status` with its three sampled codes and `zqst-ghost`), the draft now keeps `zqst-open`, `zqst-hold` and `zqst-done` with their meanings and lacks only `zqst-ghost` (the assertion `!extraction.draft.contains("zqst-")` at `tests/extract.rs:1170` becomes these two), `dropped_values` is `["ticket.status"]`, and the draft passes `check`; the integer-column case loses its whole `values`, since no key of it was sampled, and the draft has no `values` on `level`. New case, at the default threshold and through the library only: `level` with `"values": {}` goes to repair with `error[invalid-values]`, and kept to attempt 3 is `Refused`, exit 1, no file |
| `sampled_columns_need_attributes` | AC25 (02.30, P6), on `mini` with sampling on. A `concepts` answer without the attribute `visit.site` makes `concepts` be called again with the `repair` section `Repair attempt 1 of 3. Your previous answer is not valid: sampled column `Visit.Visit_Site` has no attribute.`; the answer at attempt 1 is the full `mini_concepts()`, and the run writes the draft. One also without `ticket.wide` gives both errors in DDL order, `sampled column `Ticket_Log.Wide_Code` has no attribute; sampled column `Visit.Visit_Site` has no attribute`. Case ignored: `visit` with `table` `VISIT` and `site` with `column` `visit_site` is accepted with no repair. Table left out: the `site` attribute kept but its concept's `table` left out gives the `Visit.Visit_Site` error (and also `Visit.Agent_Ref`'s). Names come from the DDL: an answer whose `visit` has the table `"VISIT"` and no `site` gives exactly `sampled column `Visit.Visit_Site` has no attribute`, spelled as the DDL spells it. A shape error and a missing column in one answer give only the shape error. Never fixed: `concepts` is called 4 times, `relationships` and later nodes never, the error is `NotJson` naming `concepts` with `attempt == 3` and the P6 message, exit 1, no output file; through `replay_cli` exit 1, the message on stderr, no output file. With threshold 4, `ticket.wide` is not needed (`Wide_Code` is not sampled). Sampling off: the answer without `visit.site` causes no repair. The template `NO_ATTRIBUTE_FOR_SAMPLED` contains no multi-word ACME DDL name (ASCII case ignored) and none of `AG`, `PH`, `Year` as a whole identifier with case kept (AC25's last sentence), checked with the helpers of `prompt_asks_for_business_names` and the AC22 wording check |
| `missing_descriptions_are_repaired_then_refused` | AC21, on `mini` with sampling on, from `mini_reviewer()` with one edit per case: the description of concept `ticket` removed, of attribute `ticket.status` set to `"   "`, of relationship `visit_agent` removed and of metric `ticket_count` set to `"\t"`, together in one reply; the first repair's `problems` is exactly the four lines `concept `ticket` has no description`, `attribute `status` of concept `ticket` has no description`, `relationship `visit_agent` has no description`, `metric `ticket_count` has no description`, in that order. `mini_reviewer()`'s rule has no description, and removing the top-level `description` as well gives no problem (the reviewer is called once). A script that fixes the four at attempt 2 writes the draft; one that never does gives `Refused` holding the four lines, exit code 1, no output file; that cache replayed through `replay_cli`: exit 1, each line on stderr, no output file. The same four-edit reply with sampling off goes to repair with the same four lines (02.23 does not depend on sampling) |
| `echoed_meanings_are_repaired_then_refused` | AC22, on `mini` with sampling on: `ticket.status`'s meaning for `zqst-open` set to `" ZQST-OPEN "` gives exactly one problem, `attribute `status` of concept `ticket`: meaning for code `zqst-open` repeats the code; say what it means`, and a reply meaning `"Open"` is accepted; a meaning for code `zqs-1` of `visit.site` written `"Zqs-1"` is an echo as well (case ignored). The refused case: the echo kept at every attempt plus the key `"zqst-x": "Other"` on the same attribute, which was not sampled: `Refused`, exit 1, the echo line and the unsampled line both among the problems, no file; through `replay_cli` the same. The kept-echo key that was not sampled: `level` (integer column `Level_Num`, never sampled) with `"Zz": "zz"` at every attempt gives only the unsampled problem (no echo line), and after attempt 3 is dropped with exit 0. Sampling off: `ticket.status` echoing `zqst-open` gives no repair. Also: no `quality::` template, no preamble and no prompt template contains `AG`, `PH` or `Year` as a whole identifier, case kept (split like the `identifiers` helper of `tests/extract.rs:770`, but without its lower-casing) |
| `concepts_repeats_are_repaired` | P8, on `mini`, with sampling on unless said. From `mini_concepts()`: `visit` with `{"name": "site", "column": "Visit_No"}` before its `site` on `Visit_Site` makes `concepts` be called again with the `repair` section `Repair attempt 1 of 3. Your previous answer is not valid: item 3 of "concepts" has attribute 2 with the same name as attribute 1 of item 3.`; a second `visit` item (item 6, table `Visit`) holding an attribute `site` gives `item 6 of "concepts" has attribute 1 with the same name as attribute 1 of item 3` (`site` of item 3 is attribute 1); a second `visit` item with table `Ticket_Log` gives `item 6 of "concepts" has the same name as item 3 but another table`, as does one with no `table`; one with table `VISIT` and an attribute `extra` on `Visit_No` is accepted with no repair. In each failing case, the answer at attempt 1 is `mini_concepts()` and the run writes the draft. One answer with a repeat and a missing sampled column gives the P8 error, then the P6 error, joined by `; `. A concept named `zq-leak-probe` repeated under two tables: the string is in `previous_answer` and in no `repair` section. Never fixed: `concepts` is called 4 times, no later node, `NotJson` naming `concepts`, `attempt == 3`, exit 1, no output file; through `replay_cli` exit 1, the error on stderr, no output file. With sampling off: the repeated attribute and the item under another table are still repaired; two `visit` copies both without `table` (in place of the original `visit`) are accepted. With sampling on: a second `visit` with `"table": 5` against `Visit` gives the (b) error; a second `visit` on `Ticket_Log` holding `site` gives the (b) error and then the (a) error, in that order |
| `sampled_codes_need_meanings` | AC23, on `mini` with sampling on. Missing codes: `ticket.status` with only `zqst-open` gives two problems, `... has no meaning for code `zqst-done`` and `... `zqst-hold``, in that (bytewise) order; `visit.site` without `values` gives one per code, `zqs-1` then `zqs-2`; the full reply is accepted. Protected attributes: removing `visit.site` gives exactly `reviewer removed attribute `site` of concept `visit`, whose column was sampled`; removing concept `visit` together with relationship `visit_agent` (so no `check` error) gives exactly the two `removed` lines for `site` and `agent_ref`; `ticket.status` with `column` `Ref_Number` and no `values` gives exactly `reviewer changed the column or table of attribute `status` of concept `ticket`, whose column was sampled`; concept `visit` with `table` left out has the `changed` line for `site` and for `agent_ref` among its problems (others, such as the unsampled keys of its now unmatched attributes and `check`'s errors, may follow). Accepted with no repair: removing `order.status` (column `Ord_Status`, not sampled) and writing `ticket.status`'s column as `status_code`. Copies under one table (answer 11): a `concepts` answer with two `visit` copies, both table `Visit`, one with `site` and one with `agent_ref` (which P8 allows), and a reviewer reply merging them into one `visit` with both, is accepted with no repair. Refused after attempt 3, exit 1, no file, through the library and `replay_cli`: the missing-code reply kept; the removal of `visit.site` kept; and `ticket.status` with `"zqst-OPEN": "Open"` in place of `zqst-open` (an unsampled key and a sampled code without a meaning), where `zqst-OPEN` is not dropped and the problems hold both lines. Sampling off: the missing-code, removal and changed-column replies are each accepted with no repair |
| `blank_meanings_are_echoes` | AC24, on `mini` with sampling on: `ticket.status`'s meaning for `zqst-hold` set to `" "`, and in a second reply to `"\t"`, gives exactly `attribute `status` of concept `ticket`: meaning for code `zqst-hold` is blank; say what it means` (no `has no meaning` line); an exactly empty meaning `""` gives that line and `check`'s `error[invalid-values]`. Kept blank to attempt 3: `Refused`, exit 1, no file, also through `replay_cli`. A blank meaning for an unsampled key (`"zqst-x": " "`) and an unsampled key that echoes itself (`"zqst-x": "ZQST-X"`) on `ticket.status` each give only the unsampled problem; so does an exactly empty one, `"zqst-x": ""` (no `error[invalid-values]`), which kept to attempt 3 is dropped alone with exit 0, the draft keeping `ticket.status`'s sampled codes. Sampling off: a blank meaning gives no repair |
| `quality` unit tests (`src/extract/quality.rs`) | Each template filled once (`<c>` inside a name is not filled again; likewise `<table>` and `<column>` in `NO_ATTRIBUTE_FOR_SAMPLED`); echo with surrounding Unicode whitespace and non-ASCII case (`" ÉTÉ "` against `été`); blank with U+00A0 and U+3000; the order of step 4's problems for a code that is missing, one that is blank and one that echoes, on one attribute |

Unit tests: the primary key and type name for a table constraint, a column option, a composite
key and lower-case types (`src/schema/ddl.rs`); `is_alias`; the leak constants against
`SHA256SUMS`; fence unwrapping; the sampled-values rendering with a value holding `,` and `"`;
the header's three forms; bare and quoted `values` keys.

Proptests (256 cases each, in `src/extract/toml_out.rs`): for any generated reviewer answer
(names, descriptions and values drawn from strings with quotes, backslashes, newlines and
non-ASCII), the TOML parses with `ontology::parse` and gives back the same names, tables,
columns, descriptions and values; converting it twice, and after shuffling every JSON object's
keys, gives the same bytes.

### Cache and determinism

Every model call is one `CachedExecutor::execute` on the run's `ResponseCache`, repairs included
(AC4, AC5); there is no other path to `RigNodeExecutor`, which is built only with `--record`, as
in `eval` (`src/main.rs:202`-`:203`). Replays use an inner executor that fails, so a replay can
neither call a provider nor append to the committed cache. Keys hash the node ID, the formatted
inputs, the model, the preamble and `max_tokens` (`dag-agent:src/replay/mod.rs:236`); so any
change to a preamble, to the rendering of the DDL, docs or sampled values, to `MAX_TOKENS` or to a
node ID makes the committed ACME cache miss, and a person must re-record it (Risks). The tests
that need no recording (`Scripted` into a temporary cache) keep the rest of the suite independent
of it. `check` stays free of dag-agent: `src/check/` and `src/ontology/` import nothing new, and
the `--no-default-features` tree check in `verify.sh` (`.claude/scripts/verify.sh:38`-`:51`)
still passes, since `extract` is a feature. Item 00's replay is unaffected: its preamble, node and
prompt do not change, and `verify.sh` still compares its report byte for byte.

Amendment: the new checks are deterministic functions of the reviewer's answer, the sampled
values and the `concepts` answer; they make no call of their own, and every repair they cause is
an ordinary reviewer attempt through the cache (02.25), or, for 02.30 and P8, an ordinary
`concepts` attempt through the cache (P1). The preamble change of answer 10 changes
every cache key, so the first ACME cache no longer replays (02.26); it is kept unreplayed under
`acme-first/` (answer 8) and the person records a new one (step 15). Until then, no committed
cache needs to replay: the ACME tests are written only after the recording (step 16), and every
other test records its own cache with `Scripted`.

### Dependencies, binary size and build time

No crate that is not already in `Cargo.lock`. `extract` moves dag-agent (without `tui`), tokio,
`csv`, `sha2`, `async-trait` and `serde_json` into the default build, with dag-agent's HTTP and
LLM client stack (rig, reqwest, hyper). Per CLAUDE.md the plan does not estimate the size: step 1
builds `cargo build --release` and `cargo build --release --no-default-features` on `main`
(`454d31f`, where both are the same build, since `default = []`) and step 8 on the branch, each
stripped with `strip` on a copy, and all sizes go into this spec with date and commit (AC10),
together with the clean default-features build time before and after (two runs each).

### Measurements (build, steps 1 and 8)

Release profile of `Cargo.toml` (`lto = true`, `codegen-units = 1`, `opt-level = "s"`), rustc
1.100.1, Linux x86-64 (WSL2), 8 cores; each build from an empty target directory, the binary
stripped with `strip` on a copy. Before: `main` at `454d31f`, measured 2026-12-23. After: the
branch at `d008db3` (step 7), measured 2026-12-25; the commits after it change no dependency.

| Build | Stripped binary, before | Stripped binary, after | Clean build time, before | Clean build time, after |
|---|---|---|---|---|
| default features | 3,251,192 bytes | 9,748,728 bytes | 102 s, 59 s | 306 s, 215 s |
| `--no-default-features` | 3,251,192 bytes | 3,255,592 bytes | 68 s, 61 s | 63 s, 68 s |

The default binary is 6,497,536 bytes (3.0×) larger, and its clean build takes about 3.6× as
long. That is the cost to "lightweight" this spec names under Effect on the three goals. The
`--no-default-features` build, the one `check` ships in, grows by 4,400 bytes: the shared alias
rule and the DDL's primary keys and type names. Its build time does not change beyond the
run-to-run spread.

After the quality rules (step 14): the branch at `28b41bf`, measured 2026-12-25, same profile,
toolchain and machine; no dependency was added, so build times were not measured again.

| Build | Stripped binary, step 7 (`d008db3`) | Stripped binary, step 14 (`28b41bf`) |
|---|---|---|
| default features | 9,748,728 bytes | 9,773,536 bytes |
| `--no-default-features` | 3,255,592 bytes | 3,255,592 bytes |

The default binary grows by 24,808 bytes: the quality checks, their wordings and the longer
preambles. The `--no-default-features` build does not change, since all of it is behind the
`extract` feature.

### Risks of this plan

- **Cut-off replies are not cached** (accepted, P2). `CachedExecutor` caches no error
  (`dag-agent:src/replay/mod.rs:639`-`:640`), and a reply cut off at `max_tokens` is one. Unlike
  item 00, which records a cut-off as a marker (`src/bench/run.rs:87`), `extract` cannot score a
  cut-off draft, so a cut-off fails the recording live (exit 1) and the person re-records; a
  committed cache never holds one, so a replay never meets one. The fix is upstream, dag-agent's
  backlog item 12; until then this stays as is.
- **A failed recording fails again from its cache.** If a recording ends in `NotJson` or
  `Refused`, its cache holds every failed answer, so re-running on it fails the same way; the
  person deletes the cache before recording again (step 9 says so).
- **P4 limits what the reviewer can fix.** Renaming an attribute is adding one (P4), so the
  reviewer cannot turn a copied column name into a business name (02.19); only the `concepts`
  node can. 02.16 already treats a renamed concept the same way, and AC16 allows only correcting
  or removing, so no criterion changes.
- **More calls per run.** With P1, a run makes at most 4 calls per earlier node and 4 reviewer
  calls, 20 in all; each repair input is checked against the context limit like any other
  (AC11).
- **Repairs on ACME may pass the context limit.** A repair adds the previous answer and the
  problems to the reviewer's input; if ACME's grows past 64 KiB, the recording (step 15) ends
  with `ContextTooLarge` and that is reported as it is, for the person to decide (02.13 lets them
  raise the limit).
- **The amendment makes every prompt longer** (amendment). The quality paragraph of answer 10 adds
  about 900 bytes to each of the five preambles, and descriptions lengthen every answer passed on
  under 02.12 and the reviewer's `previous_answer`. Whether ACME stays under the limit is
  checked by the recording, not estimated: an overrun is
  `ContextTooLarge`, reported as it is (02.13, Risks).
- **P8 sends more answers back to the `concepts` node** (amendment). A `concepts` answer with a
  repeat was accepted before P8 and reached the reviewer, which could often fix it (by merging
  or dropping); now it costs a repair of the `concepts` node, and a model that keeps repeating
  fails the run with exit 1 even when the reviewer could have fixed it. The person chose this
  (P8) over a reviewer-stage refusal in the cases the reviewer could not fix.
- **P6 closes another way out** (amendment). With P6, 02.27 and 02.28, the `concepts` node can no
  longer leave out `Amount_Type_Code`, whose only ACME code is `Year`, so the ACME recording must
  give `Year` a meaning that differs from it or fail; this raises the chance of exit 1 that
  Risks and catches already names ("Codes that are already words"). A P6 failure is reported as
  it is; the rule is not relaxed to get a draft.
- **The narrowed drop changes a stderr line** (amendment). The 02.22 note for sampling on is
  reworded (Design, "One reviewer attempt"); item 03 does not parse stderr, and the existing test
  matches only its `dropped values of <concept>.<attribute>` part, so no other item is affected.

### Steps

Each step: failing test first, then code, `cargo check`, one Conventional Commit.

1. Record the stripped release binary sizes and clean build times on `main`; set Status `In
   progress`. `docs(specs): start item 02`
2. `src/model_name.rs` (with `TEMPERATURE`, re-exported by `bench`), `src/hash.rs`, `bench`
   switched to both; primary keys and type names in
   `src/schema/ddl.rs`, with unit tests. `refactor: share the alias rule and hash; read keys and
   types from the DDL`
3. `Cargo.toml` feature `extract` (default) and `tempfile` dev-dependency, `.gitattributes`,
   `tests/common_extract/mod.rs`, `src/extract/{mod,error,leak,inputs}.rs`
   with `prepare`, the CLI subcommand and its refusals; `tests/extract.rs` with
   `extract_in_default_build`, `refuses_alias_model` and the `--docs` half of `leak_check`.
   `feat(extract): command line and input checks`
4. `src/extract/sample.rs` and the `mini` fixture; the library half of
   `sample_values_under_threshold`, and `whitespace_fields_are_empty`. `feat(extract): sample code values from CSV files`
5. `src/extract/answer.rs` and `toml_out.rs`: JSON shapes, header, TOML writer, keys and TODO
   comments; `json_to_toml_is_deterministic`, proptests. `feat(extract): convert the model's JSON
   to ontology TOML`
6. `src/extract/prompt.rs` and `pipeline.rs` without repairs; `Scripted` used from `tests/common_extract`;
   `pipeline_has_five_nodes`, the `mini` half of `no_call_bypasses_cache`,
   `oversized_context_fails`, `machine_independent`, `header_names_version_model_cache`,
   `prompt_asks_for_business_names`, `no_data_without_sample_values`, the rest of
   `sample_values_under_threshold`. `feat(extract): five-node pipeline through the response cache`
7. The repair loops (the reviewer's, and the earlier nodes' of P1), the reviewer-scope and
   values checks, no-key tables; `invalid_draft_is_repaired_then_refused`,
   `intermediate_answer_is_repaired_then_refused`, `reviewer_cannot_add`,
   `reviewer_cannot_add_attributes`,
   `unsampled_values_are_repaired_or_dropped`, `table_without_primary_key`,
   `draft_writes_ddl_keys`. `feat(extract): repair loop`
8. Record the sizes and build times after; `/verify`. `docs(specs): record item 02 binary sizes`
Steps 1 to 8 are done (see the note at the top of How). The first ACME recording was made after
step 8 (`e65d870`). The amendment's steps follow; each still starts with its failing test.

9. Set Status `In progress`. Move the first recording to `tests/fixtures/extract/acme-first/`
   with `git mv` and add its `README.md` (answer 8); in The recording below, move the first
   recording's values under the heading "First recording (evidence, commit `e65d870`)" and leave
   the block between the markers for the new recording, with a line saying it is waiting for it.
   `test(extract): keep the first ACME recording as evidence`
10. `mini_reviewer()` gains descriptions (answer 12); `src/extract/quality.rs` with its templates
    and the description check (02.23), wired into the reviewer attempt as step 5;
    `missing_descriptions_are_repaired_then_refused` and the template unit tests.
    `feat(extract): require descriptions in the reviewer's draft`
11. The meaning checks (02.24, 02.27, 02.29, answer 9) as step 4 of the reviewer attempt, `check`
    on the copy without unsampled keys (step 6), and the narrowed drop after the last repair, with
    the new stderr line; `echoed_meanings_are_repaired_then_refused`,
    `blank_meanings_are_echoes`, the missing-code half of `sampled_codes_need_meanings`, and the
    amended `unsampled_values_are_repaired_or_dropped`.
    `feat(extract): require a real meaning for every sampled code`
12. P8 in `read_names`, with `concepts_repeats_are_repaired`, so that every later check can rely on single occurrences; the P6
    check of step 12a then runs after it, so a repeat's error comes first. `feat(extract): repair repeated names in the concepts answer`
12a. `EarlierAttribute` in `read_names` (answer 11), the P6 check of the `concepts` answer with
    its template `NO_ATTRIBUTE_FOR_SAMPLED` in `quality.rs` and that template's unit test (step 10
    adds only the templates of 02.23 to 02.29), and
    the protected-attribute check (02.28) as step 3; `sampled_columns_need_attributes`, the
    protected half of `sampled_codes_need_meanings` and the amended `reviewer_cannot_add`. The
    existing `mini_concepts()` already covers the four sampled columns, so no existing test
    changes for P6. `feat(extract): keep the attributes of sampled columns`
13. The preamble wording of answer 10; the amended `prompt_asks_for_business_names`, the AC22
    wording check, and the fixed-wording part of `leak_check` extended to the `quality::`
    templates. `feat(extract): state the quality rules in the preambles`
14. `/verify`; re-measure the stripped release binary with default features and with
    `--no-default-features` (no dependency is added, so this is the only measurement) and add
    both sizes, with date and commit, to Measurements. `docs(specs): record item 02 sizes after
    the quality rules`
15. **Stop for the person**, who records the new ACME cache (CLAUDE.md: recordings are not
    Claude's). The build stays `In progress` and the reply gives the command:

    ```bash
    DAG_AGENT_API_KEY=… cargo run --release -- extract --ddl bench/acme/DDL/ACME_small.ddl \
      --sample-values bench/acme/data --model openai:gpt-oss-120b --record \
      --cache tests/fixtures/extract/acme/cache.jsonl --output tests/fixtures/extract/acme/expected.toml
    ```

    `tests/fixtures/extract/acme/` holds no cache after step 9, so the file holds only this run's
    calls (AC12 counts its lines); if a failed attempt left one, the person deletes it before
    recording again (Risks of this plan). The reply asks the person to fill the recording block
    from the run's stderr summary. If the run exits 1 (refused after 3 repairs, for example
    because a code such as `Year` keeps being echoed, see Risks), that is reported as it is, with
    the problems: AC1 and AC2 are then not met, the failed run is recorded in The recording, and
    the person decides the next step; nothing is tuned to make it pass.
16. After the recording: `acme_draft_replays_offline`, `acme_draft_passes_check`,
    `spec_record_matches_cache`, and the ACME halves of `no_call_bypasses_cache` and `leak_check`.
    `test(extract): replay the committed ACME draft`
17. `/verify`, rust-reviewer on `git diff main...HEAD`, fixes, tick criteria, Status `Ready to
    merge`. `docs(specs): item 02 ready to merge`

### The recording (AC12)

Filled in by the person after step 9; read by `spec_record_matches_cache`.

<!-- recording:start -->
- model: openai:gpt-oss-120b
- temperature: not set (provider default; dag-agent 0.1.1 sends none)
- date: 2026-12-25
- live runs: 1
- model calls: 5
- cache: tests/fixtures/extract/acme/cache.jsonl
- wall-clock: 77 s
- sample-values: bench/acme/data, threshold 50
<!-- recording:end -->

Filled in 2026-12-25 from the committed cache (`ec61b4b`: 5 lines, every `components.model`
`openai:gpt-oss-120b`, every `ts` 2026-12-25; SHA-256 `0266859a…a702de`, as the draft's
`cache-sha256` line) and the run's stderr summary (`extract: 5 model calls, 5 live, 77 s`), at the
person's request. The 5 calls are one per node: no node needed a repair. The draft gives all 13
concepts a description, `AG = "Agent"`, `PH = "Policyholder"` and `Year = "Annual amount"`.

Observation for item 03 (recorded at the person's request; the draft is not changed): the
description of the rule `policy_amount_type_code_valid` reads "Restricts policy amount types to
those defined in the sampled values.", which describes how `extract` was run rather than the
business rule. Item 03 may note it when it reports the generated arm.

#### First recording (evidence, commit `e65d870`)

Kept unreplayed under `tests/fixtures/extract/acme-first/` (answer 8):

- model: openai:gpt-oss-120b
- temperature: not set (provider default; dag-agent 0.1.1 sends none)
- date: 2026-12-25
- live runs: 1
- model calls: 7
- cache: tests/fixtures/extract/acme-first/cache.jsonl (recorded as
  tests/fixtures/extract/acme/cache.jsonl, moved unchanged in step 9)
- wall-clock: 70 s
- sample-values: bench/acme/data, threshold 50

Filled in 2026-12-25 from the committed cache (7 lines, every `components.model`
`openai:gpt-oss-120b`, every `ts` 2026-12-25) and the run's stderr summary (`extract: 7 model
calls, 7 live, 70 s`), at the person's request. The 7 calls are one per earlier node and three
for the reviewer, whose draft passed `check` at its second repair. This is the first recorded
draft, kept as evidence for Decisions 02.23 to 02.29; it was made before those decisions, so a
new recording replaces it as AC1's fixture.

### User-visible choices

Accepted by the person (P2, 2026-12-23):

- the model of the committed recording is `openai:gpt-oss-120b`, the model of item 00's baseline
  (`bench/cache/schema/run.toml:1`), so that item 03 uses one model across arms (02.6);
- `MAX_TOKENS` 16,384 per call and a 300 s timeout per call (item 00 uses 2,048 and 60 s,
  `src/bench/prompt.rs:16`, `:18`; a whole ontology as JSON is far longer than one SQL query). A
  reply cut off at `max_tokens` is a provider error, exit 1, and is not cached;
- an existing output file needs `--force`;
- the `problems` section of a repair counts as the model's words for AC7's leak check, since it
  quotes the names the model chose; its fixed wordings are checked like any template.

Replaced by P1: an earlier node's answer that is not JSON of its shape is repaired up to 3 times
before the run fails.

Accepted by the person (P3, 2026-12-23):

- `--model` and `--cache` are always required; `--output` defaults to `ontology.toml`;
- a reviewer answer that is not valid JSON of its shape is a problem for the repair loop, like a
  `check` error; a `key` in it is ignored rather than refused (02.14);
- a reply wrapped in one fenced code block is unwrapped;
- docs appear in the prompt as numbered documents without their file names (AC13);
- exit 1, not 2, for a node context over the limit, since it can happen after calls were made.

Changed by the person: the reviewer may not add attributes (P4); a field of only whitespace is
empty for sampling (P5).

Proposed by the amendment and decided by the person (2026-12-25): every sampled column must get
an attribute from the `concepts` node, checked under P1 (P6, now Decision 02.30 with AC25);
echoes judged with Unicode lower case, and the reworded stderr note (P7, accepted); repeated
attribute names on a concept and a concept name under two tables are repaired at the `concepts`
node (P8).

### Questions for the person

None. The two questions of the previous version were decided by the person on 2026-12-25 (P6
became Decision 02.30; repeats are caught by P8).
