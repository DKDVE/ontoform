# 01 — Ontology model (TOML) and `check`

**Status:** Done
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
  (Refined 2026-12-23 by plan decisions P3 and P4: relationships also carry a required `name`,
  and `join` is required when both concepts have a table.)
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
| Lightweight | − | `check` is the first command in the default build that parses SQL (X2, 01.7), so `sqlparser`'s parser, compiled but unused in that build before this item, is now linked into the binary at runtime: about 4.4 MB of the stripped binary uncontained (813,384 → 8,480,904 bytes). It also adds the TOML reader (`serde`, `toml`, pure Rust) and the checks themselves; the `visitor` feature adds about 0.07 MB. Containment: a release profile with `lto = true`, `codegen-units = 1` and `opt-level = "s"` brings the stripped binary to 3,251,192 bytes (3.25 MB); the profile applies to every release build, `eval` builds included. AC5 keeps dag-agent, rmcp, reqwest and hyper out of the `check` build. Accepted by the person, P8; numbers under How, Measurements. (Reworded 2026-12-23 by P8.) |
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

- [x] AC1 — A committed example `ontology.toml` for ACME that covers at least one concept with a
  table, one abstract concept, one relationship, one metric with a filter and grain, and one rule
  with a predicate passes `ontoform check` against the ACME DDL with exit code 0; the only output
  is the warning that the abstract concept is abstract (01.13), and with `--deny-warnings` the
  same run exits 1. Every concept with a table in it has an explicit `key`, at least one of
  them with more than one column.
  (checked by: `tests/check.rs::acme_example_passes`)
- [x] AC2 — For each diagnostic code `check` defines, a committed fixture triggers exactly that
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
- [x] AC3 — Any error-level diagnostic makes `check` exit with code 1; running `ontoform check`
  without a DDL path is a usage error with exit code 2; an `ontology.toml` or DDL that is missing,
  unreadable or cannot be parsed exits with code 2; a file with only warnings exits with 0, or
  with 1 under `--deny-warnings`.
  (checked by: `tests/check.rs::exit_codes`)
- [x] AC4 — Running `check` 100 times on the same inputs gives byte-identical stdout, stderr and
  exit code each time, and diagnostics are ordered by file, then line, then column, then code.
  (checked by: `tests/check.rs::output_is_deterministic`)
- [x] AC5 — `check` makes no LLM call: `cargo tree -e normal --no-default-features` lists none of
  `dag-agent`, `rmcp`, `reqwest` or `hyper`, and the `check` tests pass in that build.
  (checked by: `cargo tree -e normal --no-default-features` and
  `cargo test --no-default-features --test check` steps in `.claude/scripts/verify.sh`)
- [x] AC6 — The ACME DDL, which has no statement terminators, is read as 13 tables with their
  columns, using `sqlparser`'s SQLite dialect. (checked by: `tests/check.rs::reads_acme_ddl`)
- [x] AC7 — A machine-readable output mode prints one JSON object per diagnostic with code,
  severity, file, line, column and message; the code is the kebab-case name of 01.15.
  (checked by: `tests/check.rs::json_output_fields`)
- [x] AC8 — The format carries a version number; a file with a newer version than the binary
  supports is refused with the "unsupported format version" code, not misread.
  (checked by: `tests/check.rs::refuses_newer_format`)
- [x] AC9 — The library entry point for diagnostics that need no DDL runs every code tagged as
  not needing the DDL (AC2) and no other; on a fixture that only has DDL-dependent problems it
  reports nothing. (checked by: `tests/check.rs::schema_free_checks_run_alone`)
- [x] AC10 — `check` on the ACME example with its DDL finishes in under 100 ms on the release
  build, measured as the median of 20 runs. The number is recorded in this spec with the date,
  the run count (20), the machine and CPU, the commit, and "model: none, cache: none (`check`
  makes no LLM call)"; so are the stripped `check`-only binary sizes before and after this item.
  (checked by: a `benches/check.rs` benchmark; a benchmark does not fail a build, so a person
  compares its median with 100 ms by hand when recording it)
- [x] AC11 — The ontology name is required (AC2's "missing ontology name"); an optional base IRI
  and description, `renamed_from` on named entries, `key` on concepts and a grain list on
  metrics are accepted without a diagnostic; a concept with a table and no `key` is an error both
  with and without the DDL (01.12).
  (checked by: `tests/check.rs::fields_for_later_items`)
- [x] AC12 — Codes are stable (01.15). A test checks that the names of the code type's variants
  equal the names in the committed `tests/fixtures/codes.txt`, and that `README.md` at the
  repository root lists exactly those names. From 0.1 on, a `.claude/scripts/verify.sh` step
  compares `codes.txt` with its version at the latest release tag (local git, no network) and
  fails if any name there is missing now, so a rename or removal cannot pass by editing both
  files. (checked by: `tests/check.rs::codes_are_stable_and_documented` and that `verify.sh`
  step)
- [x] AC13 — An attribute with `values = { AG = "Agent", PH = "Policyholder" }` passes `check`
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

Plan written 2026-12-23. Paths under `src/ontology/`, `src/check/`, `tests/check.rs`,
`tests/fixtures/`, `examples/acme/` and `benches/` are new. Line references to `src/`, `Cargo.toml`
and `.claude/scripts/verify.sh` are to `main` at `47e8522`.

### Plan decisions (person, 2026-12-23)

Taken by the project owner on the first version of this plan.

- **P1 — `sqlparser`'s `visitor` feature.** Approved. Reason: `sqlparser_derive` is compile-time
  only, is not linked into the binary, and is already in `Cargo.lock` through the `eval` build.
  The Lightweight row above now reads "no new runtime dependency".
- **P2 — User-visible choices.** All the choices listed at the end of this plan are approved, on
  one condition: an exit-2 parse error (unknown key, missing field, wrong type) names the file,
  line and column, taken from the `toml` crate's spans. A test checks it
  (`tests/check.rs::parse_errors_have_positions`).
- **P3 — `join` required.** A relationship must have a non-empty `join` whenever both of its
  concepts have a table; a new code, `missing-join`, reports it. `join` is optional only when a
  concept is abstract.
- **P4 — Relationships have names.** Every relationship has a required `name`, unique among
  relationships. Reason: two relationships can link the same pair of concepts (ACME's role table
  links both holder and agent roles through `Agreement_Party_Role.Party_Role_Code`,
  `ACME:ACME_Insurance/DDL/ACME_small.ddl:131`, whose codes `AG` and `PH` are recorded in
  `bench/results/schema/lqhs-diagnosis.md`, finding 1), so `(from, to)` is not an identity. This gives item 05 its
  `rdfs:label` and item 06 an identity for matching; both specs carry a dated note.

Further plan decisions (person, 2026-12-23, second round):

- **P5 — `renamed_from` on relationships.** Accepted. Relationships take an optional
  `renamed_from` like every other named entry (AC11 after P4); `check` accepts it without a
  diagnostic and does not check it against anything.
- **P6 — How item 06 matches relationships.** By `name`, with `renamed_from` for renames, not
  by `from`, `to` and join columns. Item 06's spec is amended and back in review; item 01's
  behaviour does not change.
- **P7 — Item 05 IRIs.** A relationship and a concept may share a name (P4), so item 05's IRIs
  need a path segment per kind; recorded as a plan-stage Open question in item 05's spec.

Further decision (person, 2026-12-23, after the build):

- **P8 — Binary size.** Accepted: the stripped `--no-default-features` release binary grows
  from 813,384 to 3,251,192 bytes, with the size-tuned release profile (`lto = true`,
  `codegen-units = 1`, `opt-level = "s"`, which also apply to `eval` builds) as containment.
  Reason: `check` is the first command that parses SQL, which links `sqlparser`'s parser (about
  4.4 MB uncontained). The Lightweight row of "Effect on the three goals" is reworded to say so.

### Answers to the plan-stage questions

1. **Code names (Open question 1).** 25 codes, all kebab-case (01.15). "Free" means the code
   needs no DDL and runs in the schema-free entry point (AC9); "DDL" means it needs the DDL.

   | Code | Severity | Needs DDL | Reported when |
   |---|---|---|---|
   | `unsupported-format-version` | error | free | `format` is not the integer `1` (AC8) |
   | `missing-format-version` | error | free | the file has no `format` key |
   | `missing-name` | error | free | the file has no top-level `name`, or it is empty |
   | `duplicate-name` | error | free | two concepts, metrics or rules share a name (one namespace for the three kinds, so a name alone identifies an entry in messages, IRIs and tool calls without its kind; approved by P2), two relationships share a name (P4), or two attributes of one concept share a name; one diagnostic per occurrence after the first, each at that occurrence, so a name used twice gives exactly one; the message names the name and kind, never which occurrence came first |
   | `unknown-concept` | error | free | a relationship's `from`/`to` or a metric's `concept` names no concept |
   | `metric-on-abstract-concept` | error | free | a metric's concept has no table |
   | `missing-join` | error | free | a relationship whose `from` and `to` concepts both have a table has no `join`, or `join = []` (P3) |
   | `invalid-cardinality` | error | free | `cardinality` is not one of the four values of 01.16 |
   | `unknown-aggregation` | error | free | `aggregation` is not `count`, `count-distinct`, `sum`, `avg`, `min` or `max` |
   | `invalid-filter` | error | free | a metric's `filter` does not parse as one SQLite expression |
   | `invalid-predicate` | error | free | a rule's `predicate` does not parse as one SQLite expression |
   | `missing-key` | error | free | a concept with a table has no `key`, or `key = []` (01.12) |
   | `unknown-grain` | error | free | a grain entry names no attribute of the metric's concept (01.14) |
   | `invalid-values` | error | free | an attribute's `values` is not a table, is an empty table, has a meaning that is not a string, an empty meaning, or an empty key (01.19, 01.20) |
   | `attribute-without-table` | error | free | a concept without a table has attributes (an attribute maps to a column of its concept's table, 01.2) |
   | `abstract-concept` | warning | free | a concept has no table (01.13) |
   | `key-without-table` | warning | free | a concept without a table has a `key` (01.17) |
   | `unknown-table` | error | DDL | a concept's `table` is not in the DDL |
   | `unknown-column` | error | DDL | an attribute's `column` is not in its concept's table |
   | `unknown-key-column` | error | DDL | a `key` column is not in the concept's table (01.12) |
   | `unknown-join-column` | error | DDL | a `join` column is not in the table of its side's concept (or that concept has no table) |
   | `unknown-measure-column` | error | DDL | a metric's `measure` is in no DDL table |
   | `column-outside-concept` | error | DDL | a metric's `measure`, or a column in its `filter`, exists in the DDL but not in the concept's table (01.10) |
   | `unknown-sql-table` | error | DDL | a filter or predicate names a table (in `FROM` or as a column qualifier) that is not in the DDL and is not an alias the expression defines |
   | `unknown-sql-column` | error | DDL | a filter or predicate names a column that is in no table it can refer to |

   Every case AC2 lists has a code; `unknown-concept` covers both the relationship and the
   metric case, and AC2's fixtures include one of each. "Empty" means zero length; whether a name, key or
   meaning made only of whitespace counts as empty is left to the same answer as item 02's Open
   question 12, and until then only `""` is empty. (Resolved 2026-12-23 by item 02, plan
   decision P5, for sampling only: a field of only whitespace is empty when `extract` samples
   values. `check` is unchanged, so here only `""` is still empty.)
2. **JSON output (Open question 2).** `ontoform check --format json` prints JSON Lines: one
   object per diagnostic per line, keys in the fixed order `code`, `severity`, `file`, `line`,
   `column`, `message`; `line` and `column` are 1-based integers, `severity` is `"error"` or
   `"warning"`. Nothing else is printed on stdout. The schema is documented in `README.md` next
   to the code list (AC12). The JSON is written by a 30-line escaper in `src/check/render.rs`
   (`"`, `\`, control characters as `\uXXXX`), so `serde_json` is not added to the normal build;
   it is a dev-dependency only (already in `Cargo.lock` through dag-agent) so the test can parse
   the output independently.
3. **Benchmark (Open question 3).** No criterion. `benches/check.rs` uses `harness = false` and
   only `std`: it runs the release binary (`env!("CARGO_BIN_EXE_ontoform")`, which Cargo sets
   for benchmarks) 20 times with `check examples/acme/ontology.toml --ddl
   bench/acme/DDL/ACME_small.ddl`, asserts each run exits 0, and prints the median wall-clock
   time in milliseconds and the 20 times sorted. Measuring the whole process includes start-up,
   which is what a CI user waits for. `cargo bench --bench check` runs it; it is not part of
   `verify.sh`.
4. **Splitting the DDL (Open question 4).** Reused unchanged from item 00:
   `ontoform::schema::parse_ddl` (`src/schema/ddl.rs:73`) splits before every `CREATE TABLE`
   line and parses each piece with the SQLite dialect. A `SchemaError` is an input error, exit 2
   (AC3).
5. **`visitor` (Open question 7).** Yes. Reference-checking walks every expression of a filter
   or predicate, including subqueries; `sqlparser`'s `visit_expressions` and `visit_relations`
   do this, while a hand-written walker over `Expr` (over 80 variants in 0.64) would be large
   and drift with upgrades. `sqlparser = { version = "0.64", default-features = false,
   features = ["visitor"] }` in the normal build; `eval` drops its `"sqlparser/visitor"` entry
   (`Cargo.toml:47`). This brings one crate into the normal build that is not there today: the
   proc-macro `sqlparser_derive` 0.7.0 (already in `Cargo.lock` through `eval`). A proc-macro runs
   at compile time and is not linked into the binary; its cost is build time plus the derived
   visitor code, and both are measured (step 1 and step 10). The person approved it, and the
   Lightweight row now says `check` adds "no new runtime dependency" for parsing (P1).

### Design

**The file format.** Top-level keys, then arrays of tables. Field names are snake_case; enum
values are kebab-case (01.15, 01.16). Unknown keys are refused (`#[serde(deny_unknown_fields)]`),
so a typo such as `tabel` cannot pass silently: like any TOML that does not deserialize, it is a
parse error, exit 2, printed with toml's line and column.

```toml
format = 1                                   # required; only 1 is supported (AC8)
name = "acme"                                # required (AC11)
base_iri = "https://example.com/acme#"       # optional (item 05, 05.4)
description = "..."                          # optional

[[concepts]]
name = "claim"                               # required on every named entry
table = "Claim"                              # optional; no table = abstract (01.2)
key = ["Claim_Identifier"]                   # required when table is set (01.12)
description = "..."                          # optional on every entry
renamed_from = "old_name"                    # optional on every named entry (06.2, AC11), relationships included

[[concepts.attributes]]
name = "status"
column = "Claim_Status_Code"                 # required
values = { O = "Open", C = "Closed" }        # optional (01.18)

[[relationships]]
name = "claim_catastrophe"                   # required, unique among relationships (P4)
from = "claim"
to = "catastrophe"
cardinality = "many-to-one"                  # 01.16
join = [{ from = "Catastrophe_Identifier", to = "Catastrophe_Identifier" }]  # required if both concepts have a table (P3)

[[metrics]]
name = "open_claims"
concept = "claim"
aggregation = "count"
measure = "Claim_Identifier"                 # a column of the concept's table (01.10)
filter = "Claim_Close_Date IS NULL"          # optional SQLite expression (01.3)
grain = ["status"]                           # optional attribute names (01.14)

[[rules]]
name = "closed_after_open"
statement = "A claim closes on or after the day it opens."
predicate = "Claim_Close_Date IS NULL OR Claim_Close_Date >= Claim_Open_Date"  # optional
```

`join` pairs a column of `from`'s table with a column of `to`'s table. It is required when both
concepts have a table (`missing-join`, P3); a relationship with an abstract side may omit it and
still links the concepts for item 04's `join_path`. Relationships accept `renamed_from`, like every
other named entry: AC11 accepts `renamed_from` "on named entries", and since P4 relationships
are named entries. `check` only accepts the field (it is not checked against anything, as for
the other kinds); what `diff` does with it on a relationship is item 06's to decide (see the
question for the person below). (Resolved 2026-12-23 by item 06, Decision 06.20: matched by name, with
`renamed_from` for renames.) Table and column names
match the DDL ignoring ASCII case, as SQLite does. The `id` in the README's current example
becomes `name`; it gains `format = 1` and a top-level `name`, and its relationship gets a
`name` and a `join`.

**Positions.** The `toml` crate (0.8, already in `Cargo.lock`) gives byte spans through
`toml::Spanned<T>`; tried 2026-12-23 on toml 0.8.23: an entry of `[[concepts]]` deserialized as
`Spanned<Concept>` has a span starting at its `[[concepts]]` header, and each field's span starts
at its value. A diagnostic about a field points at that field's value; one about a missing field
points at the entry's header (or line 1, column 1 for a missing top-level key). One exception:
`invalid-values` points at the attribute's entry, as AC13 asks for the attribute's line. Spans become
1-based line and column (column counted in characters) once, in `src/ontology/pos.rs`.
A filter's or predicate's column is reported at the string's own position, not inside it.

Parse errors (P2) use the same conversion on `toml::de::Error::span()`. Tried 2026-12-23 on toml
0.8.23 with `deny_unknown_fields`: an unknown key inside `[[concepts.attributes]]` spans the key;
a missing field spans the entry from its header (a missing top-level field gives `0..0`, so line
1, column 1); a wrong type spans the value. The CLI prints `error: <file>:<line>:<column>:
<message>` on stderr, `<message>` being toml's own message without its source excerpt.
`CheckError::Input`'s `Display` already carries the file, line and column, and the check path
adds no `.context()` around it, so `main`'s `error: {error:#}` (`src/main.rs:27`) prints that
form exactly. Should a
future `toml` return no span, the position printed is line 1, column 1, so the form never
changes; the test pins the three cases above to their real positions.

**Parsing in two passes.** Pass 1 deserializes only `format` into `Option<Spanned<toml::Value>>`,
ignoring every other key. If it is present and not the integer `1`, `check` reports
`unsupported-format-version` alone and runs nothing else, so a newer file is never misread (AC8).
Pass 2 deserializes the whole file. `values`, `cardinality` and `aggregation` are read as raw
TOML values or strings and validated by `check`, so a bad one is a diagnostic (exit 1), never a
parse error.

**Modules and public API** (all items have `///` docs; errors per CLAUDE.md):

- `src/ontology/mod.rs`, `model.rs`, `raw.rs`, `pos.rs`, `error.rs` (new, always built):
  - `pub struct Pos { pub line: usize, pub column: usize }`
  - `pub enum Parsed { Supported(Ontology), Unsupported { found: String, pos: Pos } }`:
    `parse` runs pass 1 first; if `format` is present and is not the integer `1` (`2`, `"1"`,
    `1.0`, …) it returns `Ok(Parsed::Unsupported { found, pos })` without running pass 2, so a
    newer file with keys format 1 does not know is never a parse error (AC8). A missing `format`
    goes on to pass 2 and is reported by `check` as `missing-format-version`.
  - `pub struct Ontology { pub format: Option<Pos>, pub name: Option<Located<String>>,
    pub base_iri: Option<String>, pub description: Option<String>, pub concepts: Vec<Concept>,
    pub relationships: Vec<Relationship>, pub metrics: Vec<Metric>, pub rules: Vec<Rule> }`
  - `pub struct Located<T> { pub value: T, pub pos: Pos }`, used on every field a diagnostic
    can point at.
  - `Concept { name, table: Option<Located<String>>, key: Option<Located<Vec<String>>>,
    description, renamed_from, attributes: Vec<Attribute>, pos }`, `Attribute { name, column,
    values: Option<Located<Values>>, description, renamed_from, pos }`, `Relationship { name,
    from, to, cardinality: Located<String>, join: Vec<Located<JoinPair>>, description,
    renamed_from, pos }`,
    `Metric { name, concept, aggregation: Located<String>, measure, filter, grain, description,
    renamed_from, pos }`, `Rule { name, statement, predicate, description, renamed_from, pos }`.
  - `pub enum Values { Map(BTreeMap<String, String>), Malformed(String) }`: a well-formed table
    of strings becomes `Map` (items 04, 05 and 06 read it); anything else keeps a reason for
    `invalid-values`. A `BTreeMap` because value order is not meaningful (item 06, 06.19).
  - `pub enum Cardinality` and `pub enum Aggregation` with `parse(&str) -> Option<Self>` and
    `as_str`, for later items.
  - `pub fn parse(source: &str) -> Result<Parsed, OntologyError>`; `OntologyError::Toml {
    line, column, message }` (thiserror) for invalid TOML, an unknown key, a wrong type, or a
    missing required field. The model keeps the raw strings so `check` decides.
  - `raw.rs` holds the private serde structs with `Spanned` fields; `model.rs` the public
    types. Later items depend only on `model.rs`, not on the `toml` crate's types.
- `src/check/mod.rs`, `code.rs`, `free.rs`, `ddl.rs`, `sql.rs`, `render.rs`, `error.rs` (new,
  always built):
  - `pub enum Code` (25 variants above) with `pub const ALL: [Code; 25]`, `name() -> &'static
    str`, `severity() -> Severity`, `needs_ddl() -> bool`. `Code::ALL` and the `match` arms are
    the single source of truth; exhaustive `match`es in `name`, `needs_ddl` and a private
    `index()` make a new variant fail to compile until it is named and tagged, and a unit test
    asserts `Code::ALL[c.index()] == c` for every variant, so a variant left out of `ALL` fails
    (AC2).
  - `pub enum Severity { Error, Warning }`.
  - `pub struct Diagnostic { pub code: Code, pub pos: Pos, pub message: String }`.
  - `pub fn check_without_schema(parsed: &Parsed) -> Vec<Diagnostic>`: every `Free` code and
    nothing else (AC9), sorted. Items 04 and 05 call `parse` then this, so they see an
    unsupported version through the library, not only through the CLI.
  - `pub fn check(parsed: &Parsed, schema: &Schema) -> Vec<Diagnostic>`: the free checks plus
    the DDL checks, sorted by line, column, code name, then message (one file, so file order is
    trivial; AC4). For `Parsed::Unsupported`, both return only `unsupported-format-version`.
  - **Cascades.** One mistake gives one diagnostic. A DDL finding never suppresses a free code,
    so `check_without_schema` always equals the free part of `check` (AC9). The suppressions:
    `unknown-column`, `unknown-key-column` and `unknown-join-column` are skipped for a concept
    whose table is unknown; `unknown-join-column` and `missing-join` are skipped for a
    relationship with a side whose concept is unknown (both follow from `unknown-concept`, a
    free code); grain and measure/filter-reference checks are skipped for a metric whose
    concept is unknown or abstract, and measure/filter-reference checks also for a metric whose
    concept's table is unknown (`column-outside-concept`, `unknown-measure-column`,
    `unknown-sql-table`, `unknown-sql-column`); `unknown-join-column` is reported for an
    abstract side only when that concept exists. A `join` given with an abstract side is a
    DDL code because it is a column-reference finding like the others; like every DDL finding,
    `serve` and `export` do not see it, a risk item 04 already accepts ("No DDL at serve time",
    `docs/specs/04-serve-mcp.md:141`). `abstract-concept` is the one diagnostic that stays alongside
    others, because it is a warning about the concept itself.
  - `pub fn render_human(file: &str, diags: &[Diagnostic]) -> String`: one line each,
    `<file>:<line>:<column>: error[<code>]: <message>` (01.15); the `file:line:col:` prefix is
    the form editors and CI problem matchers read.
  - `pub fn render_json(file: &str, diags: &[Diagnostic]) -> String` (answer 2).
  - `sql.rs`: `parse_expression(text) -> Result<Expr, String>` (`Parser::new(&SQLiteDialect)
    .try_with_sql(text)?.parse_expr()`, then the next token must be EOF, else it is not one
    expression), and `references(&Expr) -> Refs { tables, aliases, columns }` built with
    `visit_relations` (tables in `FROM`, with their aliases) and `visit_expressions`
    (`Identifier` and `CompoundIdentifier`). Tried 2026-12-23 with sqlparser 0.64: on
    `c.x IS NULL AND y > 3 AND EXISTS (SELECT 1 FROM T t2 WHERE t2.z = 1)` the visitor yields
    `c.x`, `y` and `t2.z`.
  - Resolution rules: a metric filter may name its concept's table (bare or as qualifier) and
    any table its own subqueries bring in; a bare column must be in one of those, else it is
    `column-outside-concept` if some DDL table has it and `unknown-sql-column` if none does. A
    rule predicate has no concept, so a bare column must be in some DDL table, and a qualified
    one in the qualifier's table. A qualifier that is neither a DDL table nor an alias defined in
    the expression is `unknown-sql-table`. Only `Identifier` and `CompoundIdentifier` are
    references: function names, literals and `*` are not. A double-quoted string is an
    identifier in sqlparser's SQLite dialect, as it is in SQLite when such a column exists;
    `check` therefore treats `"x"` as a column reference (documented in the README).
- `src/schema/ddl.rs` (changed): add `pub fn Table::column(&self, name) -> Option<&Column>`
  (ASCII case ignored) and `pub fn Schema::tables_with_column(&self, name) -> impl Iterator`.
  Additive; item 00's code is unchanged.
- `src/main.rs` (changed): new subcommand `check`:
  `ontoform check [ONTOLOGY] --ddl <PATH> [--deny-warnings] [--format human|json]`, `ONTOLOGY`
  defaulting to `ontology.toml` (item 06, 06.18). `--ddl` is required, so clap reports a missing
  one as a usage error with exit 2 (AC3). Diagnostics go to stdout; input errors (unreadable or
  unparsable ontology or DDL) go to stderr as `error: <file>:<line>:<column>: <message>` (or
  without a position when there is none). Exit code: 2 for usage or input errors, 1 if any error
  diagnostic (or any warning under `--deny-warnings`), else 0. The check path returns its exit
  code as a value rather than an `Err`, so exit 1 prints nothing on stderr beyond the
  diagnostics on stdout; `main.rs` maps a new `ontoform::check::CheckError::Input` to exit code
  2 the same way it maps `BenchError` today (`src/main.rs:43`).
- `src/lib.rs` (changed): `pub mod ontology; pub mod check;`, documented.
- `Cargo.toml` (changed): `serde` and `toml` lose `optional = true` and leave the `eval` list;
  `sqlparser` gains `features = ["visitor"]` and `eval` drops `"sqlparser/visitor"`; dev-dependency
  `serde_json = "1.0"`; `[[bench]] name = "check" harness = false`; `[[test]] name = "check"`
  with no required features.
- `.claude/scripts/verify.sh` (changed): three steps (AC5, AC12): `cargo tree -e normal
  --no-default-features` must list none of `dag-agent`, `rmcp`, `reqwest`, `hyper` (checked by
  matching `^<name> v` on `--prefix none` output); `cargo test --no-default-features --test
  check`; and, if `git tag --list 'v*'` is not empty, every line of
  `git show <latest v-tag by version sort>:tests/fixtures/codes.txt` must appear in today's
  `tests/fixtures/codes.txt` (local git only). With no release tag yet the step prints that it
  is skipped and passes.
- `README.md` (changed): the example becomes valid under this format (it is also committed as a
  test fixture so it cannot drift: `tests/check.rs::readme_example_parses`), plus a
  "Diagnostic codes" section listing the 25 codes and the JSON schema.
- `examples/acme/ontology.toml` (new): item 01's committed ACME example, which items 04, 05 and
  07 use. It holds: concepts with tables `claim` (`Claim`, key `["Claim_Identifier"]`),
  `catastrophe` (`Catastrophe`, key `["Catastrophe_Identifier"]`, `ACME_small.ddl:154`), `agreement_party_role` (`Agreement_Party_Role`, the four-column
  key of `ACME:ACME_Insurance/DDL/ACME_small.ddl:134`) with attribute `role` on
  `Party_Role_Code` carrying `values = { AG = "Agent", PH = "Policyholder" }`,
  `policy_coverage_detail` (two-column key, `ACME_small.ddl:88`) and `claim_coverage`
  (`Claim_Coverage`, three-column key, `ACME_small.ddl:72`); attribute `status` of `claim` on
  `Claim_Status_Code` (`ACME_small.ddl:16`); one abstract concept `party`; relationships, each
  named (P4) and each with `join` since both sides have tables (P3): `claim_catastrophe`
  (`claim` → `catastrophe`, `many-to-one`, on `Catastrophe_Identifier`), `coverage_claim`
  (`claim_coverage` → `claim`, `many-to-one`, on `Claim_Identifier`) and `coverage_detail`
  (`claim_coverage` → `policy_coverage_detail`, `many-to-one`, on `Effective_Date` and
  `Policy_Coverage_Detail_Identifier`), plus two relationships between the same pair,
  `party_as_holder` and `party_as_agent` (both `agreement_party_role` → `party`, `many-to-one`,
  no `join` since `party` is abstract), showing why a relationship needs a name (P4); so `claim` and `policy_coverage_detail` are linked only
  through a third concept, as item 04's AC2 needs; metric
  `open_claims_by_status` (`count` of `Claim_Identifier`, filter `Claim_Close_Date IS NULL`,
  grain `["status"]`); rule `closed_after_open` with a predicate. Cargo builds only `.rs` files
  under `examples/`, so the directory adds no build target.

**Determinism (AC4).** `check` reads two files, makes no network call, reads no clock and no
environment variable, and iterates only `Vec`s in file order and `BTreeMap`s. The final sort
makes the order independent of the order checks run in. No `HashMap` is iterated for output.

### Test plan

`tests/check.rs` runs the built binary (`env!("CARGO_BIN_EXE_ontoform")`) for CLI behaviour and
calls the library for the rest. No test needs the `eval` feature, a key or the network. Fixtures:
`tests/fixtures/check/schema.ddl` (a three-table DDL), one `tests/fixtures/check/<code>.toml` per
code, each valid except for the one problem, and `tests/fixtures/codes.txt`.

| Test | Checks |
|---|---|
| `acme_example_passes` | AC1: exit 0, stdout exactly the one `warning[abstract-concept]` line for `party`, stderr empty; exit 1 with `--deny-warnings`; every tabled concept has `key`, one has two or more columns |
| `each_code_has_a_fixture` | AC2 (the `missing-key` and `missing-join` fixtures each have a second file, `key = []` and `join = []`, giving the same single diagnostic): loops over `Code::ALL`; each fixture gives exactly one diagnostic other than `warning[abstract-concept]` (which the fixtures for `metric-on-abstract-concept`, `key-without-table` and `attribute-without-table` need), of that code, at the line and column written in a `# expect: <line>:<column>` comment on the fixture's first line; asserts the fixture list and `Code::ALL` match one to one, every name is kebab-case (`^[a-z]+(-[a-z]+)*$`) and the human line contains `error[<code>]` or `warning[<code>]` |
| `parse_errors_have_positions` | P2 (part of AC3's exit 2): an unknown key inside `[[concepts.attributes]]`, an attribute without `column`, and `name = 3` on a concept each exit 2 with stderr exactly `error: <file>:<line>:<column>: <toml message>`, at the key, the entry header and the value respectively; a relationship without `name` exits 2 the same way |
| `exit_codes` | AC3: errors → 1; no `--ddl` → 2; missing ontology, missing DDL, invalid TOML, unknown key, unparsable DDL → 2 each; warnings only → 0, and 1 with `--deny-warnings` |
| `output_is_deterministic` | AC4: 100 runs on a fixture with errors on several lines, both formats: identical stdout, stderr and exit code; diagnostics are sorted |
| `reads_acme_ddl` | AC6: `parse_ddl` on `bench/acme/DDL/ACME_small.ddl` gives 13 tables; spot-checks column lists of `Claim` and `Agreement_Party_Role` |
| `json_output_fields` | AC7: each stdout line parses with `serde_json` (dev-dependency) into exactly the six keys with the right types, and `code` equals `Code::name()` |
| `refuses_newer_format` | AC8: `format = 2` (with a key unknown to format 1) gives only `unsupported-format-version`, exit 1, no parse error; also `format = "1"` and a missing `format` |
| `schema_free_checks_run_alone` | AC9: on every fixture, `check_without_schema` returns exactly the free-tagged subset of `check`'s output; on a fixture with only DDL problems it returns nothing |
| `fields_for_later_items` | AC11: `base_iri`, `description`, `renamed_from` on each named entry, `key` and `grain` give no diagnostic; two relationships with different names between the same two concepts give none (P4); `renamed_from` on a relationship gives none (AC11 after P4); a relationship named like a concept gives none, while two relationships with the same name give exactly one `duplicate-name` at the second (separate namespace, P4); tabled concept without `key` is `missing-key` both with and without the DDL |
| `codes_are_stable_and_documented` | AC12: `Code::ALL` names equal the lines of `codes.txt` (same order); the README's code list, between `<!-- codes:start -->` and `<!-- codes:end -->` markers, equals the same set |
| `attribute_values` | AC13: valid `values` passes; not a table, non-string meaning, empty meaning, empty key, empty table each give `invalid-values` at the attribute's entry (its `[[concepts.attributes]]` header, or the inline table's start), which is what "the attribute's line" means here, also via `check_without_schema`; a value absent from the data passes |
| `readme_example_parses` | the README's TOML example (extracted between markers) passes `check` against the ACME DDL |

AC5 is checked by the two `verify.sh` steps; AC10 by `benches/check.rs` plus the recorded
numbers. Unit tests sit in each module: span → line/column (including a multi-byte character
before the span), the two-pass format probe, the escaper, expression parsing (one expression
only: `a = 1; DROP TABLE x` is `invalid-filter`), and alias resolution.

Proptest invariants (in `src/check/mod.rs` tests, 256 cases each):
- for any string, `ontology::parse` returns `Ok` or `Err` and never panics, and on `Ok`,
  `check` against the fixture schema never panics;
- every diagnostic's line is between 1 and the number of lines in the file;
- reversing the order of the `[[concepts]]` entries, and separately of the `[[relationships]]`
  entries, in a generated file leaves the set of `(code, message)` pairs unchanged (messages
  name entries, never positions or which occurrence came first); generated files give every
  relationship a name drawn from a small pool, so duplicates occur and `duplicate-name` is
  exercised, and give relationships between two tabled concepts `join` in some cases and not
  in others, so `missing-join` is too;
- a generated file in which every relationship name is unique gives no `duplicate-name` for
  relationships, however many share the same `from` and `to` (P4); and the number of
  `duplicate-name` diagnostics on relationships equals the number of relationships minus the
  number of distinct relationship names, so it fires exactly when names repeat.

### Cache and determinism

`check` makes no LLM call, so nothing goes through `ResponseCache` and no replay cache changes.
`src/check/` and `src/ontology/` import nothing from `dag-agent`; AC5's `cargo tree` step
enforces it for the dependency graph. Item 00's committed baseline is unaffected: the only change
to code it uses is the additive `Schema`/`Table` helpers, and `verify.sh` still replays
`bench/results/schema/report.md` byte for byte.

### Dependencies, binary size and build time

No crate that is not already in `Cargo.lock`. `serde` (with `derive`), `toml` 0.8 and their
dependencies (for example `serde_derive`, `serde_spanned`, `toml_datetime`, `toml_edit`,
`toml_write`, `indexmap`, `winnow`) move from `eval`-only into every build, and so does the
proc-macro `sqlparser_derive` through `visitor` (answer 5). All are pure Rust.
Per CLAUDE.md the plan does not estimate the size: step 1 builds `cargo build --release
--no-default-features` on `main` (`47e8522`) and step 10 on the finished branch, each stripped
with `strip` on a copy, and both sizes go into this spec with the date and commit (AC10). The
clean `--no-default-features` build time before and after is recorded the same way, since the
`serde` derives and the visitor are the main compile-time cost.

### Steps

Each step: failing test first, then code, `cargo check`, one Conventional Commit.

1. Record the stripped `--no-default-features` release binary size and clean build time on
   `main`; set Status `In progress`. `docs(specs): start item 01`
2. `Cargo.toml` changes (serde/toml always on, `visitor`, `serde_json` dev-dependency); `eval`
   still builds and replays. No `[[test]]` or `[[bench]]` entry yet. `build: make serde, toml and the
   sqlparser visitor part of every build`
3. `src/ontology/`: raw serde structs, public model, spans → `Pos`, two-pass parse,
   `OntologyError`; unit tests. `feat(ontology): parse ontology.toml with positions`
4. `src/check/code.rs`: `Code`, `Severity`, `ALL`, names, tags; `tests/fixtures/codes.txt`;
   README code list; creates `tests/check.rs` with its `[[test]]` entry and
   `codes_are_stable_and_documented`. `feat(check): diagnostic codes`
5. `src/check/free.rs`: the 17 free codes and `check_without_schema`, with their fixtures; the
   free half of `each_code_has_a_fixture`, `attribute_values` and `fields_for_later_items`
   through `check_without_schema`, and `refuses_newer_format` at library level (their CLI and
   with-DDL halves land in steps 7 and 8). `feat(check): schema-free checks`
6. `src/schema/` helpers and `src/check/sql.rs`: expression parsing and reference extraction;
   unit tests. `feat(check): parse and resolve SQL in filters and predicates`
7. `src/check/ddl.rs`: the 8 DDL codes and `check`, with fixtures; `each_code_has_a_fixture` and
   `schema_free_checks_run_alone` complete; `reads_acme_ddl`. `feat(check): checks against the DDL`
8. `src/check/render.rs` and the `check` subcommand in `src/main.rs`: human and JSON output, exit
   codes; `parse_errors_have_positions`, `exit_codes`, `json_output_fields`,
   `output_is_deterministic`; proptests.
   `feat(cli): ontoform check`
9. `examples/acme/ontology.toml`, the README example and format docs; `acme_example_passes`,
   `readme_example_parses`. `docs: ACME example ontology and format reference`
10. `verify.sh` steps for AC5 and AC12; `benches/check.rs` with its `[[bench]]` entry; run it and record the median, run
    count, machine and CPU, commit and "model: none, cache: none (`check` makes no LLM call)",
    plus the binary sizes and build times, in this spec. `test(check): verify steps and
    benchmark`
11. `/verify`, rust-reviewer on `git diff main...HEAD`, fixes, tick criteria, Status `Ready to
    merge`. `docs(specs): item 01 ready to merge`

### User-visible choices (approved by P2)

These go beyond the spec's decisions; the person approved all of them on 2026-12-23 (P2):

- unknown keys, wrong types, and missing required fields other than the top-level `name` (an
  entry's `name`, including a relationship's (P4), an attribute's `column`, a metric's
  `concept`, `aggregation` or `measure`, a rule's `statement`, a relationship's `from`, `to` or
  `cardinality`) are parse errors (exit 2) rather than diagnostics, each printed with file, line
  and column (P2);
- `format` is required (`missing-format-version`), so every file from item 02 and every fixture
  of items 04–06 carries `format = 1`, and the code is stable from 0.1;
- concepts, metrics and rules share one name namespace; relationships have their own (P4);
- an abstract concept may not have attributes (`attribute-without-table`);
- `values = {}` and `key = []` are errors (`invalid-values`, `missing-key`);
- names, keys and meanings made only of whitespace count as non-empty until item 02's Open
  question 12 is answered (resolved 2026-12-23 by item 02, plan decision P5, for sampling only;
  `check` is unchanged);
- table and column names match the DDL ignoring ASCII case, as SQLite does;
- a double-quoted string in a filter or predicate is read as a column reference.

### Questions for the person

None open. The two raised in the previous version were settled by P6 (item 06 matches
relationships by name) and P7 (item 05's IRIs get a per-kind segment, a plan-stage question
there).

### Measurements

Recorded by the build (AC10; Dependencies, binary size and build time). Machine: WSL2 on
Linux 6.6.87.2, Intel(R) Core(TM) i5-10300H CPU @ 2.50GHz, 8 logical CPUs; rustc 1.100.1.
Model: none, cache: none (`check` makes no LLM call).

| When | Commit | Stripped `--no-default-features` release binary | Clean `--no-default-features` release build |
|---|---|---|---|
| Before (2026-12-23) | `main` at `47e8522` | 813,384 bytes | 69.3 s and 41.3 s (2 runs, each from an empty target directory) |
| After (2026-12-23) | `feat/01-ontology-model-check` at `b5bee92` | 8,480,904 bytes | 61.0 s and 58.5 s (2 runs, each from an empty target directory) |
| After, with the release profile below (2026-12-23) | `feat/01-ontology-model-check` at `d5925f0` | 3,251,192 bytes | 104.2 s and 54.3 s (2 runs, each from an empty target directory) |

Build times come from one machine with other work on it and vary by tens of seconds between
runs; two runs each do not separate a change of this size from noise.

The binary grows about tenfold. Nearly all of it is `sqlparser`'s parser, not the
`visitor` feature: on `main`, `sqlparser` was compiled into the default build but not linked,
because nothing the default binary runs called `parse_ddl`. `check` is the first command in the
default build that parses SQL (X2, 01.7). Breakdown of symbol sizes in the unstripped "after"
binary, by `nm`: `sqlparser` 4.95 MB (its parser 4.37 MB, `Display`/`Debug` 0.50 MB, the
visitor 0.07 MB), `toml` and its parser 0.57 MB, `clap` 0.35 MB, ontoform's own code 0.10 MB.
For comparison only, not applied: the same commit built with `lto = true`,
`codegen-units = 1` and `opt-level = "s"` (via `CARGO_PROFILE_RELEASE_*` variables) strips to
3,250,072 bytes, in 64.5 s (1 run). Whether to contain this, and how, is for the person.

**Containment (person, 2026-12-23).** The person chose the size-tuned profile: `Cargo.toml`
now has `[profile.release]` with `lto = true`, `codegen-units = 1` and `opt-level = "s"`
(commit `d5925f0`). It applies to every release build, the `eval` harness included; the
committed baseline replays through `cargo run` (the dev profile), so it is unaffected. The
stripped binary is 3,251,192 bytes, four times `main`'s 813,384 rather than ten times.

**`check` speed (AC10).** 2026-12-23, commit `b5bee92`, `cargo bench --bench check` (release
binary, whole process including start-up), same machine as above: median **1.92 ms** over
**20 runs**; sorted times 1.78, 1.78, 1.79, 1.82, 1.83, 1.83, 1.83, 1.84, 1.87, 1.89, 1.96,
1.97, 1.98, 2.01, 2.01, 2.06, 2.14, 2.15, 2.19, 2.37 ms. Model: none, cache: none (`check`
makes no LLM call). The person compares the median with the 100 ms limit when accepting it.
With the release profile above (commit `d5925f0`, same machine, 2026-12-23): median
**1.65 ms** over **20 runs**; sorted times 1.53, 1.56, 1.58, 1.58, 1.59, 1.61, 1.62, 1.62, 1.64,
1.65, 1.66, 1.66, 1.69, 1.71, 1.71, 1.74, 1.88, 1.89, 2.29, 26.34 ms (the last run is an outlier;
the median is unaffected). Model: none, cache: none.
