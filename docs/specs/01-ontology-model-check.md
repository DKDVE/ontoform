# 01 — Ontology model (TOML) and `check`

**Status:** In review
**Backlog item:** 01 · **Depends on:** none

Sources cited below. A `path:line` without a prefix is in this repository, on the item 00
branch (`feat/00-acme-harness`); every other one points to one of:
- `ACME:` [datadotworld/cwd-benchmark-data](https://github.com/datadotworld/cwd-benchmark-data)
  at commit `0b75eb62eaf7ea315a863cd7611ebc908149f7e0`, paths relative to its root.
- `CLAUDE.md` in this repository, and other specs in `docs/specs/`.

## What

A person can write a business ontology — concepts, relationships between them, metrics and
rules — in one TOML file, `ontology.toml`, that sits in the repository next to the code and
reads well in a pull request diff. `ontoform check` validates that file against the database's
DDL and reports every problem with a file, line and stable code. It never calls an LLM and never
uses the network: the same file and the same DDL always give the same diagnostics and exit code,
so it can gate a pull request in CI.

## Why

- **Problem:** every later item reads or writes this file. `extract` (02) has to produce it,
  `eval` (03) feeds it to the model, `serve` (04) and `export` (05) translate it, `diff` (06)
  compares two versions. Without one defined format and one validator, each item would invent
  its own idea of a valid ontology. The reference ontology the project measures against is
  OWL/Turtle (`ACME:ACME_Insurance/ontology/insurance.ttl:13`); it ties classes and properties
  to tables only through a separate R2RML mapping
  (`ACME:ACME_Insurance/data/data.world_P&C_Insurance_Ontology_V1.r2rml:16`) and holds a single
  comment for the whole ontology (`insurance.ttl:309`), with no metrics or rules. The questions
  themselves define metrics in prose, for example "loss is the sum of loss payment, loss
  reserve, expense payment, expense reserve amounts"
  (`ACME:ACME_Insurance/investigation/acme-benchmark.ttl:9`). ontoform's format has to carry
  that kind of knowledge, which the reference does not.
- **Who hits it:** ontology author, PR reviewer, CI pipeline; and through them every later item.
- **Cost of not doing it:** no item after this one can be specified, and a generated ontology
  that references a missing column would only be found when an agent's query fails.

## Decisions

Cross-cutting decision, recorded identically in every spec it affects:

- **X2 — Schema input.** Everywhere a schema is needed (`check`, the baseline of item 00,
  `extract`), it is the benchmark's 13-table DDL, parsed with the `sqlparser` crate (pinned to a
  minor version) in its SQLite dialect. The CSV files only load data.

Decisions for this item (2026-12-22):

- **01.1 — One file.** The ontology is one file, `ontology.toml`.
- **01.2 — Concepts.** A concept maps to at most one table; its attributes map to columns of
  that table. A concept without a table is allowed and is reported as abstract.
- **01.3 — Metrics.** A metric is structured: an aggregation, a measure column, an optional
  filter (a SQL boolean expression over the concept's columns, which `check` parses and
  reference-checks), and an optional grain.
- **01.4 — Rules.** A rule has an id, a plain-text statement and an optional SQL predicate.
  `check` reference-checks the predicate (the tables and columns it names exist); it never
  evaluates it.
- **01.5 — Relationships.** `[[relationships]]` entries with `from`, `to`, join columns and
  cardinality.
- **01.6 — Schema input.** The DDL (X2).
- **01.7 — Dialect.** SQL in filters and predicates is parsed in `sqlparser`'s SQLite dialect;
  `sqlparser` is added as a dependency. (Item 00 added it first, `Cargo.toml:12`; noted
  2026-12-22.)
- **01.8 — Warnings.** Warnings never fail `check` by default; `--deny-warnings` makes any warning
  exit with code 1.
- **01.9 — No formatting.** `check` does not format the file; `fmt` is a later item.

Further decisions for this item (2026-12-22, second round):

- **01.10 — Metric scope.** A metric's measure column must belong to its own concept's table.
  Metrics across tables are a non-goal for 0.1.
- **01.11 — Keys.** Each concept has an optional `key`, a list of columns, which defaults to the
  table's primary key in the DDL. `check` reports an error if a concept with a table has neither
  a `key` nor a DDL primary key. Item 05 needs it for R2RML subject IRIs (Decision 05.7).
  (The default to the DDL primary key is replaced by 01.12.)

Further decisions for this item (2026-12-22, third round):

- **01.12 — Keys are explicit.** A concept with a table must carry `key` in the file; there is no
  default. `extract` always writes `key` explicitly, taken from the DDL primary key (item 02).
  `check` reports an error if a concept with a table has no `key`, or a `key` whose columns are
  not in the DDL. `export` requires `key` and needs no DDL (item 05, Decision 05.6 stands).
- **01.13 — Abstract concepts.** The abstract-concept report is a warning, not an error, so
  `--deny-warnings` fails on it (01.8).
- **01.14 — Grain.** A metric's grain is an optional list of attribute names of the metric's
  concept; `check` reports an error for each one that does not exist.

Further decisions for this item (2026-12-22, fourth round):

- **01.15 — Diagnostic codes.** Codes are kebab-case names (for example `unknown-column`,
  `missing-key`), printed as `error[unknown-column]` or `warning[...]`, and listed in the README.
  They are stable from 0.1: new codes may be added, existing ones are never renamed or removed.
- **01.16 — Cardinality.** The allowed values are `one-to-one`, `one-to-many`, `many-to-one` and
  `many-to-many`.
- **01.17 — Key without a table.** A `key` on a concept without a table is
  `warning[key-without-table]`.

Further decisions for this item (2026-12-22, fifth round: code values, after item 00's LQHS
diagnosis):

- **01.18 — Attribute values.** An attribute may list its values with their meanings, for
  example `values = { AG = "Agent", PH = "Policyholder" }`. Each key is a stored value written as
  text; each meaning is a non-empty string. Reason: most wrong LQHS replies of item 00's
  schema-only baseline filter on guessed codes (`'Agent'` for `AG`) that exist only in the data
  (`bench/results/schema/lqhs-diagnosis.md`, finding 1).
- **01.19 — `check` stays DDL-only.** `check` validates the syntax of `values` (a table whose
  meanings are non-empty strings) and reports `error[invalid-values]` otherwise, but never reads
  data to confirm that the values occur in the column: `check` reads only `ontology.toml` and the
  DDL. `invalid-values` needs no DDL, so it is in the schema-free group (AC2, AC9) that items 04
  and 05 run.

Further decision for this item (2026-12-22, sixth round):

- **01.20 — Empty keys.** An empty key in `values` (`"" = "..."`) is `error[invalid-values]`: an
  empty field is not a value (item 02, Decision 02.20). Resolves Open question 6.

Fields this format must carry because later items decided so: a name and an optional base IRI
(item 05, Decision 05.4), an optional description on entries (item 05, Decision 05.1), and an
optional `renamed_from` on entries (item 06, Decision 06.2), plus `key`, required on every
concept with a table (01.12), and optional `values` on attributes (01.18; written by item 02,
Decision 02.17).
Because 01.3 resolves a metric's filter over a concept's columns, and 01.10 puts its measure
column in that concept's table, a metric names one concept and resolves against that concept's
table; an entry's name is its label. Every table in the ACME DDL has a primary key (13
`PRIMARY KEY` clauses for 13 tables, first at `ACME:ACME_Insurance/DDL/ACME_small.ddl:18`), so
`extract` can write a `key` for every ACME concept with a table; three of them have more than
one column (`ACME_small.ddl:72`, `:88`, `:134`).
Items 04 and 05 run without a DDL (Decisions 04.7, 05.6), so `check`'s diagnostics divide into
those that need the DDL and those that do not, and the second group is available on its own as
a library entry point for those items. The `ontoform check` command always takes the DDL (X2).

## Effect on the three goals

| Goal | Effect (+ / 0 / −) | Reason |
|---|---|---|
| Reproducible | + | `check` is a pure function of `ontology.toml` and the DDL; no LLM, no network, no clock. |
| Lightweight | − (small) | `sqlparser` (01.7) is already in the default build with its default features off, added by item 00 (`Cargo.toml:12`), so `check` adds no new dependency for parsing; it adds the TOML reader (`serde`, `toml`, today optional behind `eval`, `Cargo.toml:23-24`) and the checks themselves. Containment: `serde` and `toml` are pure Rust, and AC5 keeps dag-agent, rmcp, reqwest and hyper out of the `check` build; the stripped `check`-only binary is measured before and after this item and both sizes recorded here (AC10). |
| Honest numbers | 0 | Produces no numbers itself. Makes item 03's numbers interpretable, since every evaluated ontology has passed the same check. |

## Non-goals

- No generation: drafting a file is item 02.
- No RDF/OWL import or export: item 05.
- No evaluation of metric filters or rule predicates against data: `check` parses them and checks
  that the tables and columns they name exist (01.3, 01.4).
- No checking of an attribute's `values` against data: `check` validates their syntax only
  (01.19).
- No reasoning or inference (OWL entailment, rule chaining).
- No formatting (01.9).
- No schema migrations: the DDL is input, never changed.
- No metrics across tables in 0.1 (01.10).

## Acceptance criteria

- [ ] AC1 — A committed example `ontology.toml` for ACME that covers at least one concept with a
  table, one abstract concept, one relationship, one metric with a filter and grain, and one rule
  with a predicate passes `ontoform check` against the ACME DDL with exit code 0; the only output
  is the warning that the abstract concept is abstract (01.13), and with `--deny-warnings` the
  same run exits 1. Every concept with a table in it has an explicit `key`, at least one of
  them with more than one column.
  (checked by: `tests/check.rs::acme_example_passes`)
- [ ] AC2 — For each diagnostic code `check` defines, a committed fixture triggers exactly that
  code, with the file and line of the offending entry. The codes include at least: duplicate name;
  concept mapped to an unknown table; attribute mapped to an unknown column; relationship naming
  an unknown concept; join column not in the concept's table; cardinality other than the four
  values of 01.16; metric with an unknown aggregation or measure column; metric filter that does
  not parse in the SQLite dialect; rule predicate that does not parse in the SQLite dialect;
  metric filter or rule predicate naming an unknown table or column; metric filter or measure
  column naming a column outside its concept's table (01.10); concept with a table that has no
  `key` (01.12); `key` column not in the concept's table in the DDL (01.12); grain naming an
  attribute the metric's concept does not have (01.14); metric belonging to an unknown or abstract
  concept; missing ontology name; abstract concept (a warning, 01.13); `key` on a concept without
  a table (`warning[key-without-table]`, 01.17); malformed `values` on an attribute
  (`error[invalid-values]`, 01.19, 01.20); unsupported format version. The test enumerates every
  variant of the code type, and each variant is tagged as needing the DDL or not. Every code name
  is kebab-case, and the human-readable output prints it as `error[<code>]` or `warning[<code>]`
  (01.15).
  (checked by: `tests/check.rs::each_code_has_a_fixture`)
- [ ] AC3 — Any error-level diagnostic makes `check` exit with code 1; running `ontoform check`
  without a DDL path is a usage error with exit code 2; an `ontology.toml` or DDL that is missing,
  unreadable or cannot be parsed exits with code 2; a file with only warnings exits with 0, or
  with 1 under `--deny-warnings`.
  (checked by: `tests/check.rs::exit_codes`)
- [ ] AC4 — Running `check` 100 times on the same inputs gives byte-identical stdout, stderr and
  exit code each time, and diagnostics are ordered by file, then line, then column, then code.
  (checked by: `tests/check.rs::output_is_deterministic`)
- [ ] AC5 — `check` makes no LLM call: `cargo tree -e normal --no-default-features` lists none of
  `dag-agent`, `rmcp`, `reqwest` or `hyper`, and the `check` tests pass in that build.
  (checked by: `cargo tree -e normal --no-default-features` and
  `cargo test --no-default-features --test check` steps in `.claude/scripts/verify.sh`)
- [ ] AC6 — The ACME DDL, which has no statement terminators, is read as 13 tables with their
  columns, using `sqlparser`'s SQLite dialect. (checked by: `tests/check.rs::reads_acme_ddl`)
- [ ] AC7 — A machine-readable output mode prints one JSON object per diagnostic with code,
  severity, file, line, column and message; the code is the kebab-case name of 01.15.
  (checked by: `tests/check.rs::json_output_fields`)
- [ ] AC8 — The format carries a version number; a file with a newer version than the binary
  supports is refused with the "unsupported format version" code, not misread.
  (checked by: `tests/check.rs::refuses_newer_format`)
- [ ] AC9 — The library entry point for diagnostics that need no DDL runs every code tagged as
  not needing the DDL (AC2) and no other; on a fixture that only has DDL-dependent problems it
  reports nothing. (checked by: `tests/check.rs::schema_free_checks_run_alone`)
- [ ] AC10 — `check` on the ACME example with its DDL finishes in under 100 ms on the release
  build, measured as the median of 20 runs. The number is recorded in this spec with the date,
  the run count (20), the machine and CPU, the commit, and "model: none, cache: none (`check`
  makes no LLM call)"; so are the stripped `check`-only binary sizes before and after this item.
  (checked by: a `benches/check.rs` benchmark; a benchmark does not fail a build, so a person
  compares its median with 100 ms by hand when recording it)
- [ ] AC11 — The ontology name is required (AC2's "missing ontology name"); an optional base IRI
  and description, `renamed_from` on named entries, `key` on concepts and a grain list on
  metrics are accepted without a diagnostic; a concept with a table and no `key` is an error both
  with and without the DDL (01.12).
  (checked by: `tests/check.rs::fields_for_later_items`)
- [ ] AC12 — Codes are stable (01.15). A test checks that the names of the code type's variants
  equal the names in the committed `tests/fixtures/codes.txt`, and that `README.md` at the
  repository root lists exactly those names. From 0.1 on, a `.claude/scripts/verify.sh` step
  compares `codes.txt` with its version at the latest release tag (local git, no network) and
  fails if any name there is missing now, so a rename or removal cannot pass by editing both
  files. (checked by: `tests/check.rs::codes_are_stable_and_documented` and that `verify.sh`
  step)
- [ ] AC13 — An attribute with `values = { AG = "Agent", PH = "Policyholder" }` passes `check`
  without a diagnostic; `values` that is not a table, has a meaning that is not a string, has an
  empty meaning, or has an empty key (01.20) gives `error[invalid-values]` with the attribute's
  file and line (01.19), also through the schema-free entry point (AC9). A `values` key that does
  not occur in the column's data still passes: `check` opens no file other than `ontology.toml`
  and the DDL.
  (checked by: `tests/check.rs::attribute_values`)

## Constraints from CLAUDE.md

- **`check` is deterministic and never calls an LLM** (`CLAUDE.md`, Critical Rules). AC4 and AC5
  check both halves; AC5 checks it at the dependency level, so it cannot regress silently.
- **Lightweight:** keeping dag-agent and rmcp out of the `check` build (AC5) means a CI job that
  only runs `check` does not compile an LLM client or an MCP server.
- **Every LLM call goes through `ResponseCache`:** not applicable, since `check` makes none.

## Risks and catches

- **The ACME DDL does not parse as one script.** It has no statement terminators. Tried on
  2026-12-22 with `sqlparser` 0.64 and its SQLite dialect: the whole file fails with "Expected:
  end of statement, found: CREATE at Line: 25", and each of the 13 statements parses when split at
  `CREATE TABLE` (`ACME:ACME_Insurance/DDL/ACME_small.ddl:2`). `check` must split the file into
  statements before parsing (AC6).
- **Undefined tables in the DDL.** Its foreign keys refer to tables it does not define, such as
  `Claim_Offer` (`ACME_small.ddl:35`). A concept mapped to such a table is reported as an unknown
  table (AC2), because the DDL is the only schema input (X2).
- **SQL Server types.** The DDL uses types such as `datetime` (`ACME_small.ddl:7`); `check` reads
  column names and does not depend on the types.
- **Dialect.** Filters and predicates are parsed in the SQLite dialect (01.7); a filter written
  for another database may be rejected even though it is valid there.
- **The format is a public contract.** Once item 07 publishes 0.1, changing it breaks users'
  files; the version field (AC8) is the only escape hatch.

## Open questions

1. (plan stage) The full list of code names, following 01.15's kebab-case convention.
2. (plan stage) Where the JSON output schema is documented.
3. (plan stage) Whether `benches/check.rs` uses criterion, a dev-dependency.
4. (plan stage) How the DDL is split into statements.
5. Resolved 2026-12-22 by 01.18 and 01.19 (both proposals approved by the person). Code values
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
   (finding 2), so code values are necessary context, not sufficient. Before 01.18, 01 had no
   way to record what a column's values mean. Proposal, for the person to decide: an attribute
   may list its values with their meanings, e.g. `values = { AG = "Agent", PH = "Policyholder"
   }`. The companion proposal for 02 (an opt-in `--sample-values` flag) is in spec 02's Open
   questions.
6. Resolved 2026-12-22 by 01.20 (approved as proposed). Whether an empty key (`"" = "..."`) is
   allowed in `values` (raised 2026-12-22 by the spec review; not plan stage, as it decides
   whether `check` reports `error[invalid-values]`, AC13). Proposal, aligned with item 02's Open
   question 8, with which it must be decided together: an empty key is not a value and gives
   `error[invalid-values]`, so no empty code reaches `extract`'s output or `export` (item 05,
   05.13).
7. (plan stage) Whether `check`'s reference-checking needs `sqlparser`'s `visitor` feature,
   which today only `eval` turns on (`Cargo.toml:47`).

## How

_Left empty until Status is `Approved`._
