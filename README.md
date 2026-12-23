<div align="center">

# ontoform

**Ontology as code.** Generate a business ontology from your database schema, review it in pull
requests like any other code, serve it to AI agents over MCP, and *measure* whether it makes them
more accurate.

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Status: in development](https://img.shields.io/badge/status-in%20development-orange)
![Rust 1.97.1+](https://img.shields.io/badge/rust-1.97.1%2B-dea584?logo=rust)
[![Built on dag-agent](https://img.shields.io/crates/v/dag-agent?label=built%20on%20dag-agent)](https://crates.io/crates/dag-agent)
![MCP](https://img.shields.io/badge/serves-MCP-6e56cf)

</div>

> [!NOTE]
> **Early development.** `ontoform check` and the schema-only arm of `ontoform eval` work; the
> other commands are still specs. ontoform is being built spec-first: every feature's what, why
> and acceptance criteria are written and approved before any code. Follow along in [`docs/specs/`](docs/specs/README.md).

---

## Why

AI agents answering business questions from a database guess at what tables and columns mean. An
**ontology**, a map of business concepts, how they relate, and how metrics are defined, removes
much of that guessing:

- Databricks made it the centre of its agent story with
  [Unity Ontology](https://www.databricks.com/blog/introducing-unity-ontology-open-governed-context-layer-enterprise-ai),
  open-sourced in Unity Catalog OSS with RDF/OWL interchange.
- dbt Labs' [2026 benchmark](https://docs.getdbt.com/blog/semantic-layer-vs-text-to-sql-2026)
  found agents more accurate through a modelled semantic layer than writing SQL from the schema
  alone.
- Allemang and Sequeda's [*Ontologies to the rescue*](https://arxiv.org/abs/2405.11706) showed the
  same on the ACME Insurance benchmark.

But hand-building an ontology is slow, and most tools tie it to one platform. ontoform asks a
narrower, testable question:

> **Can an ontology *generated* from the schema close the gap to a hand-built one, and can you
> prove it with numbers anyone can replay?**

## How it works

```mermaid
flowchart LR
    S[("Schema<br/>(DDL)")] --> X["ontoform extract<br/><sub>LLM pipeline, cached</sub>"]
    D["Docs"] --> X
    X --> O["ontology.toml<br/><sub>reviewed in PRs</sub>"]
    O --> C["ontoform check<br/><sub>deterministic</sub>"]
    O --> F["ontoform diff<br/><sub>business-level changes</sub>"]
    O --> E["ontoform export<br/><sub>RDF/OWL + R2RML</sub>"]
    O --> M["ontoform serve<br/><sub>MCP for agents</sub>"]
    O --> V["ontoform eval<br/><sub>accuracy, replayable</sub>"]
```

## Planned commands

| Command | What it will do |
|---|---|
| `ontoform extract` | Draft an ontology (concepts, relationships, metrics, rules) as TOML from a schema and docs, using [dag-agent](https://crates.io/crates/dag-agent). Every LLM call is cached, so any draft can be replayed exactly. |
| `ontoform check` | Validate the ontology against the schema: unknown columns, missing keys, broken relationships. Deterministic, never calls an LLM, and ready for CI. |
| `ontoform diff` | Show what changed between two versions in business terms, for example a metric's filter or a relationship's cardinality, not just changed lines. |
| `ontoform export` | Write the ontology as RDF/OWL (Turtle), with an R2RML mapping to the tables. |
| `ontoform serve` | Serve the ontology to agents such as Claude over MCP: search concepts, explain metrics, find join paths. |
| `ontoform eval` | Measure agent accuracy on the ACME Insurance benchmark three ways. |

A GitHub Action will run `check` and post the `diff` as a comment on every pull request that
changes the ontology.

## What an ontology looks like

The file is plain TOML, meant to be read and reviewed by people. This example uses real tables and
columns from the ACME schema; a fuller one is [`examples/acme/ontology.toml`](examples/acme/ontology.toml).

<!-- example:start -->
```toml
format = 1
name = "acme"

[[concepts]]
name = "claim"
table = "Claim"
key = ["Claim_Identifier"]
description = "A request for payment under a policy."

[[concepts.attributes]]
name = "status"
column = "Claim_Status_Code"

[[concepts]]
name = "catastrophe"
table = "Catastrophe"
key = ["Catastrophe_Identifier"]
description = "A single event, such as a storm, behind many claims."

[[relationships]]
name = "claim_catastrophe"
from = "claim"
to = "catastrophe"
cardinality = "many-to-one"
join = [{ from = "Catastrophe_Identifier", to = "Catastrophe_Identifier" }]

[[metrics]]
name = "open_claims"
concept = "claim"
aggregation = "count"
measure = "Claim_Identifier"
filter = "Claim_Close_Date IS NULL"
grain = ["status"]

[[rules]]
name = "closed_after_open"
statement = "A claim closes on or after the day it opens."
predicate = "Claim_Close_Date IS NULL OR Claim_Close_Date >= Claim_Open_Date"
```
<!-- example:end -->

### The format

| Entry | Fields |
|---|---|
| top level | `format = 1` (required), `name` (required), `base_iri`, `description` |
| `[[concepts]]` | `name`, `table` (none makes the concept abstract), `key` (required with a table), `description`, `renamed_from` |
| `[[concepts.attributes]]` | `name`, `column` (a column of the concept's table), `values` (stored value → meaning, e.g. `{ AG = "Agent" }`), `description`, `renamed_from` |
| `[[relationships]]` | `name` (unique among relationships), `from`, `to`, `cardinality` (`one-to-one`, `one-to-many`, `many-to-one`, `many-to-many`), `join` (pairs of `from`/`to` columns; required when both concepts have a table), `description`, `renamed_from` |
| `[[metrics]]` | `name`, `concept`, `aggregation` (`count`, `count-distinct`, `sum`, `avg`, `min`, `max`), `measure` (a column of the concept's table), `filter` (a SQLite expression), `grain` (attribute names), `description`, `renamed_from` |
| `[[rules]]` | `name`, `statement`, `predicate` (a SQLite expression, never evaluated), `description`, `renamed_from` |

Concepts, metrics and rules share one namespace of names; relationships have their own. Unknown
keys are refused. Table and column names match the DDL ignoring ASCII case, as SQLite does. In a
filter or predicate, a double-quoted string is read as a column name, as SQLite does when such a
column exists.

## Checking an ontology

```bash
ontoform check ontology.toml --ddl schema.ddl
```

`check` reads only the ontology and the DDL; it never calls an LLM or the network, so the same
inputs always give the same output. Exit codes: 0 when there is no error, 1 when there is one (or
any warning with `--deny-warnings`), 2 when an input is missing or does not parse, or the command
line is wrong. A file that does not parse is reported on stderr as
`error: <file>:<line>:<column>: <message>`.

`--format json` prints [JSON Lines](https://jsonlines.org/): one object per diagnostic and nothing
else on stdout, with the keys in this order:

| Key | Type | Value |
|---|---|---|
| `code` | string | a code from the table below |
| `severity` | string | `"error"` or `"warning"` |
| `file` | string | the ontology path as given |
| `line` | integer | 1-based line |
| `column` | integer | 1-based column, in characters |
| `message` | string | what is wrong, naming the entries involved |

## Diagnostic codes

`ontoform check` reports each problem as `<file>:<line>:<column>: error[<code>]: <message>` (or
`warning[<code>]`). Code names are stable from 0.1: new codes may be added, existing ones are
never renamed or removed. "Needs DDL" codes are skipped by the schema-free checks that `serve` and
`export` run.

<!-- codes:start -->
| Code | Severity | Needs DDL | Reported when |
|---|---|---|---|
| `unsupported-format-version` | error | no | `format` is not the integer `1` |
| `missing-format-version` | error | no | the file has no `format` key |
| `missing-name` | error | no | the file has no top-level `name`, or it is empty |
| `duplicate-name` | error | no | two concepts, metrics or rules share a name; two relationships share a name; or two attributes of one concept share a name |
| `unknown-concept` | error | no | a relationship's `from`/`to` or a metric's `concept` names no concept |
| `metric-on-abstract-concept` | error | no | a metric's concept has no table |
| `missing-join` | error | no | a relationship whose concepts both have a table has no `join`, or `join = []` |
| `invalid-cardinality` | error | no | `cardinality` is not `one-to-one`, `one-to-many`, `many-to-one` or `many-to-many` |
| `unknown-aggregation` | error | no | `aggregation` is not `count`, `count-distinct`, `sum`, `avg`, `min` or `max` |
| `invalid-filter` | error | no | a metric's `filter` does not parse as one SQLite expression |
| `invalid-predicate` | error | no | a rule's `predicate` does not parse as one SQLite expression |
| `missing-key` | error | no | a concept with a table has no `key`, or `key = []` |
| `unknown-grain` | error | no | a grain entry names no attribute of the metric's concept |
| `invalid-values` | error | no | an attribute's `values` is not a table, is empty, or has an empty key, a meaning that is not a string, or an empty meaning |
| `attribute-without-table` | error | no | a concept without a table has attributes |
| `abstract-concept` | warning | no | a concept has no table |
| `key-without-table` | warning | no | a concept without a table has a `key` |
| `unknown-table` | error | yes | a concept's `table` is not in the DDL |
| `unknown-column` | error | yes | an attribute's `column` is not in its concept's table |
| `unknown-key-column` | error | yes | a `key` column is not in the concept's table |
| `unknown-join-column` | error | yes | a `join` column is not in the table of its side's concept |
| `unknown-measure-column` | error | yes | a metric's `measure` is in no table of the DDL |
| `column-outside-concept` | error | yes | a metric's `measure`, or a column in its `filter`, is in the DDL but not in the concept's table |
| `unknown-sql-table` | error | yes | a filter or predicate names a table that is not in the DDL and is not an alias it defines |
| `unknown-sql-column` | error | yes | a filter or predicate names a column that is in no table it can refer to |
<!-- codes:end -->

## The experiment

`ontoform eval` runs the same 44 questions from the
[ACME Insurance benchmark](https://github.com/datadotworld/cwd-benchmark-data) through an agent,
giving it three kinds of context:

| Arm | The agent gets |
|---|---|
| **Schema only** | The 13-table DDL: the baseline |
| **Generated** | The ontology `ontoform extract` produced |
| **Reference** | The benchmark's hand-built OWL ontology and R2RML mapping |

Answers are scored by running the agent's SQL and comparing results with the gold answers, never
by comparing SQL text. Results will be reported overall and per benchmark quadrant, with
confidence intervals, and including any place where the generated ontology does *worse*.

**Every number will be replayable.** Each LLM response is recorded in a committed cache, one file
per run, so anyone can re-run the whole evaluation offline, with no API key, and get the same
numbers.

## Principles

- **Reproducible:** every LLM call goes through a replay cache, so the same inputs and the same
  cache always give the same output.
- **Lightweight:** a single Rust binary, with no Python, JVM or database server to install.
- **Honest numbers:** every result names its model, date, run count and cache file, or it isn't
  reported.
- **Open formats:** TOML for people, RDF/OWL and R2RML for interoperability, MCP for agents.

## Roadmap

| | Item | Spec |
|---|---|---|
| 🔜 | ACME harness and schema-only baseline | [00](docs/specs/00-acme-harness.md) |
| 🔜 | Ontology model (TOML) and `check` | [01](docs/specs/01-ontology-model-check.md) |
| 🔜 | `extract` via dag-agent | [02](docs/specs/02-extract.md) |
| 🔜 | `eval`: baseline vs. generated vs. reference | [03](docs/specs/03-eval.md) |
| 🔜 | `serve` over MCP | [04](docs/specs/04-serve-mcp.md) |
| 🔜 | `export` to RDF/OWL | [05](docs/specs/05-export-turtle.md) |
| 🔜 | `diff` and a GitHub Action | [06](docs/specs/06-diff-github-action.md) |
| 🔜 | Publish 0.1 | [07](docs/specs/07-publish-0-1.md) |

## How it's built

ontoform is developed spec-first with Claude Code, using the same workflow as
[dag-agent](https://github.com/DKDVE/dag-agent): each item moves from *what and why*, to a
reviewed plan, to test-first code, with a person approving every stage. The specs, decisions and
review history are all in [`docs/specs/`](docs/specs/README.md).

## License

ontoform is MIT-licensed; see [LICENSE](LICENSE). The ACME Insurance benchmark data, once vendored
under `bench/acme/`, keeps its own Apache-2.0 licence and notice.
