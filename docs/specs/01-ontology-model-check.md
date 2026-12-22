# 01 — Ontology model (TOML) and `check`

**Status:** In review
**Backlog item:** 01 · **Depends on:** none

Sources cited below. There is no ontoform code yet, so every `path:line` points to one of:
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
  `sqlparser` is added as a dependency.
- **01.8 — Warnings.** Warnings never fail `check` by default; `--deny-warnings` makes any warning
  exit with code 1.
- **01.9 — No formatting.** `check` does not format the file; `fmt` is a later item.

Further decisions for this item (2026-12-22, second round):

- **01.10 — Metric scope.** A metric's measure column must belong to its own concept's table.
  Metrics across tables are a non-goal for 0.1.
- **01.11 — Keys.** Each concept has an optional `key`, a list of columns, which defaults to the
  table's primary key in the DDL. `check` reports an error if a concept with a table has neither
  a `key` nor a DDL primary key. Item 05 needs it for R2RML subject IRIs (Decision 05.7).

Fields this format must carry because later items decided so: a name and an optional base IRI
(item 05, Decision 05.4), an optional description on entries (item 05, Decision 05.1), and an
optional `renamed_from` on entries (item 06, Decision 06.2), plus the optional `key` of 01.11.
Because 01.3 resolves a metric's filter over a concept's columns, and 01.10 puts its measure
column in that concept's table, a metric names one concept and resolves against that concept's
table; an entry's name is its label. Every table in the ACME DDL has a primary key (13
`PRIMARY KEY` clauses for 13 tables, first at `ACME:ACME_Insurance/DDL/ACME_small.ddl:18`), so
every ACME concept with a table has a default key.
Items 04 and 05 run without a DDL (Decisions 04.7, 05.6), so `check`'s diagnostics divide into
those that need the DDL and those that do not, and the second group is available on its own as
a library entry point for those items. The `ontoform check` command always takes the DDL (X2).

## Effect on the three goals

| Goal | Effect (+ / 0 / −) | Reason |
|---|---|---|
| Reproducible | + | `check` is a pure function of `ontology.toml` and the DDL; no LLM, no network, no clock. |
| Lightweight | − (small) | Adds `sqlparser` (01.7) to the `check` build itself, since `check` needs it. Containment: `sqlparser` used with its default features off, and the stripped `check`-only binary measured before and after this item and both sizes recorded here (AC10). |
| Honest numbers | 0 | Produces no numbers itself. Makes item 03's numbers interpretable, since every evaluated ontology has passed the same check. |

## Non-goals

- No generation: drafting a file is item 02.
- No RDF/OWL import or export: item 05.
- No evaluation of metric filters or rule predicates against data: `check` parses them and checks
  that the tables and columns they name exist (01.3, 01.4).
- No reasoning or inference (OWL entailment, rule chaining).
- No formatting (01.9).
- No schema migrations: the DDL is input, never changed.
- No metrics across tables in 0.1 (01.10).

## Acceptance criteria

- [ ] AC1 — A committed example `ontology.toml` for ACME that covers at least one concept with a
  table, one abstract concept, one relationship, one metric with a filter and grain, and one rule
  with a predicate passes `ontoform check` against the ACME DDL with exit code 0; the only output
  is the report that the abstract concept is abstract.
  (checked by: `tests/check.rs::acme_example_passes`)
- [ ] AC2 — For each diagnostic code `check` defines, a committed fixture triggers exactly that
  code, with the file and line of the offending entry. The codes include at least: duplicate
  name; concept mapped to an unknown table; attribute mapped to an unknown column; relationship
  naming an unknown concept; join column not in the concept's table; unknown cardinality value;
  metric with an unknown aggregation or measure column; metric filter that does not parse in the
  SQLite dialect; rule predicate that does not parse in the SQLite dialect; metric filter or rule
  predicate naming an unknown table or column; metric filter or measure column naming a column
  outside its concept's table (01.10); concept with a table that has neither a `key` nor a DDL
  primary key (01.11); `key` column not in the concept's table; metric belonging to an unknown or abstract concept; missing ontology name;
  abstract concept; unsupported format version. The test enumerates every variant of the code
  type, and each variant is tagged as needing the DDL or not.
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
  severity, file, line, column and message. (checked by: `tests/check.rs::json_output_fields`)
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
  and description, `renamed_from` on named entries, and `key` on concepts are accepted without a
  diagnostic; a concept without `key` gets its table's DDL primary key, which a test checks for
  the ACME example's concepts (01.11).
  (checked by: `tests/check.rs::fields_for_later_items`)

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

1. Whether the abstract-concept report is a warning (so `--deny-warnings` fails on it, including
   in item 06's Action) or a note that never fails.
2. What a metric's grain names: an attribute, a concept, or a time unit.
3. How the DDL-free checks (AC9, used by items 04 and 05) treat a concept without an explicit
   `key`, since its default comes from the DDL (01.11); shared with item 05, Open question 1.
4. (plan stage) The exact diagnostic code names, and where the JSON output schema is documented.
5. (plan stage) Whether `benches/check.rs` uses criterion, a dev-dependency.
6. (plan stage) How the DDL is split into statements.
7. (plan stage) The allowed cardinality values.

## How

_Left empty until Status is `Approved`._
