# 04 — `serve` over MCP

**Status:** In review
**Backlog item:** 04 · **Depends on:** 01

Sources cited below. Facts about rmcp come from its crates.io record for version 3.16.0 (published
2026-12-17, Apache-2.0, `rust-version` 1.88), read on 2026-12-22; they have no `path:line`. Other
sources:
- `CLAUDE.md` in this repository, and other specs in `docs/specs/`.

## What

A person runs `ontoform serve` on an `ontology.toml`, and any MCP client that speaks stdio —
Claude Code, Claude Desktop, an agent framework — can look up the business meaning of the data:
search concepts (by name or by the meaning of a coded value), get a concept with its table,
columns and coded values with their meanings, have a metric explained, and find the join path
between two concepts. The whole ontology file is also available as an MCP resource. The server
only reads the ontology; it never changes it, never queries a database and never calls an LLM.

## Why

- **Problem:** an ontology in a TOML file only helps an agent if the agent can read it. Pasting
  the whole file into every prompt costs tokens on every question, more as the ontology grows.
  The project plans to use rmcp to let agents ask for only what they need (`CLAUDE.md:15`).
- **Who hits it:** an agent over MCP, and the person who configures that agent.
- **Cost of not doing it:** ontoform's ontology stays a document for humans and a benchmark
  input, not something agents use day to day.

## Decisions

Decisions for this item (2026-12-22):

- **04.1 — Tools and resource.** Four tools — `search_concepts`, `get_concept`,
  `explain_metric`, `join_path` — and the ontology file as a resource.
- **04.2 — Transport.** stdio only.
- **04.3 — No data.** No database queries: the server serves knowledge, not data.
- **04.4 — No reload.** The file is read once at start; restart the server to pick up changes.
- **04.5 — ontoform ontologies only.** The server does not serve the reference Turtle.
- **04.6 — Feature.** A Cargo feature `mcp`, on by default; the binary size is measured with and
  without it.
- **04.7 — No schema.** `serve` needs no DDL: `join_path` uses the ontology's relationships.

Further decisions for this item (2026-12-22, second round: code values, after item 01's Decision
01.18):

- **04.8 — Values over MCP.** `get_concept` returns each attribute's `values`, every code with its
  meaning. `search_concepts` also matches the meanings of attribute values, so a search for
  "agent" finds the concept whose attribute has `AG = "Agent"`, and the result names the attribute
  and the code that matched. Reason: the codes and their meanings are what an agent needs to
  filter correctly (item 00's LQHS diagnosis, `bench/results/schema/lqhs-diagnosis.md`, finding
  1).

## Effect on the three goals

| Goal | Effect (+ / 0 / −) | Reason |
|---|---|---|
| Reproducible | + | The server answers from the ontology as read at start (04.4), with no LLM, no database (04.3) and no clock-dependent output; the same request gives the same bytes (AC7). |
| Lightweight | − | Adds rmcp with its `server` and stdio transport features (04.2), and the `mcp` feature is on by default (04.6), so a plain build includes it. Containment: rmcp is optional and only `mcp` enables it; the `--no-default-features` build used for `check` excludes it (item 01 AC5); binary sizes with and without `mcp` alone are recorded (AC8). |
| Honest numbers | 0 | Produces no numbers; MCP is not an eval arm in 0.1 (item 03, Decision 03.2). |

## Non-goals

- No database queries (04.3).
- No HTTP transport (04.2).
- No reload while running (04.4).
- No serving of the reference ontology or any Turtle file (04.5).
- No writing or editing of the ontology through MCP.
- No LLM calls inside the server.
- No authentication or multi-user hosting for 0.1.
- No MCP client in ontoform.

## Acceptance criteria

- [ ] AC1 — `ontoform serve` on item 01's ACME example answers the MCP `initialize` handshake over
  stdio and lists exactly the four tools of 04.1 and one resource, the ontology file; the listing
  matches a committed expected listing, and stdout carries only JSON-RPC messages. (checked by: `tests/serve.rs::lists_tools_and_resource`)
- [ ] AC2 — For each tool, committed request/response pairs are reproduced byte for byte on the
  ACME example, including a `join_path` between two concepts linked only through a third.
  (checked by: `tests/serve.rs::golden_responses`)
- [ ] AC3 — `serve` takes no DDL (04.7). It runs `check`'s diagnostics that need no DDL (item 01
  AC9) and refuses to start when any error-level one fails, exiting with item 01's codes: 1 for error
  diagnostics, 2 for a missing or unparsable file (including a Turtle file given in place of
  `ontology.toml`, 04.5). All diagnostics, including warnings at a successful start, go to
  stderr, never stdout.
  (checked by: `tests/serve.rs::refuses_invalid_ontology`)
- [ ] AC4 — A request for a name that does not exist, or a `join_path` between concepts with no
  path, returns an MCP error with a message that names the item, not a crash or an empty
  success; the server keeps serving afterwards.
  (checked by: `tests/serve.rs::unknown_name_is_an_error`)
- [ ] AC5 — The serve code path depends on nothing that can make an LLM call or query a
  database: `cargo tree -e normal --no-default-features --features mcp` lists none of
  `dag-agent`, `rusqlite`, `reqwest` or `hyper`, and the tests in `tests/serve.rs` pass in that
  build. (checked by: a `cargo tree` step and a `cargo test --no-default-features --features mcp
  --test serve` step in `.claude/scripts/verify.sh`)
- [ ] AC6 — The in-process tool handler (not a stdio round trip) answers each tool call on the
  ACME example in under 5 ms at the 99th percentile over 1,000 calls drawn from the AC2 request
  set, on the release build. The
  number is recorded in this spec with the date, the call count, the machine and CPU, the commit
  and "model: none, cache: none". (checked by: a `benches/serve.rs` benchmark; a benchmark does
  not fail a build, so a person compares the p99 with 5 ms by hand when recording it)
- [ ] AC7 — Sending each request of AC2 100 times gives byte-identical responses every time.
  (checked by: `tests/serve.rs::responses_are_deterministic`)
- [ ] AC8 — `mcp` is in the default feature set, and the stripped release binary built with
  `--no-default-features --features mcp` and with `--no-default-features` is measured, both
  sizes recorded in this spec with the date and commit.
  (checked by: `tests/manifest.rs::mcp_in_default_features`, which reads `Cargo.toml`, and the build step that records binary
  size)
- [ ] AC9 — After the ontology file is changed on disk, the running server keeps answering from
  the version it read at start (04.4). (checked by: `tests/serve.rs::no_reload`)
- [ ] AC10 — On a fixture ontology whose concept `Party Role` has an attribute with `values = { AG
  = "Agent", PH = "PolicyHolder" }`, `get_concept` returns that attribute with both codes and
  their meanings, and `search_concepts` with the query "agent" returns `Party Role`, naming the
  attribute and the code `AG` that matched; the fixture also has a concept named `Agent
  Commission`, and the same response returns it as a match by name together with `Party Role`,
  matched only through a value meaning. Both responses match committed expected responses byte for
  byte, and an attribute without `values` returns none (04.8). (checked by:
  `tests/serve.rs::values_in_concepts_and_search`)

## Constraints from CLAUDE.md

- **Every LLM call goes through `ResponseCache`:** the server makes none (AC5).
- **`check` never calls an LLM:** `serve` reuses `check`'s DDL-free diagnostics as a library
  function (AC3).
- **Lightweight:** rmcp is optional and enabled only by `mcp`; `check`-only builds stay free of
  it (item 01 AC5).
- **Keep tokio::spawn closures Send-safe:** a server handling concurrent requests holds the
  loaded ontology in shared, read-only state.

## Risks and catches

- **rmcp moves fast.** Version 3.16.0 was published five days before this spec; its feature list
  includes many transports besides `transport-io`. Pinning to a minor version (`CLAUDE.md:34`)
  and enabling only `server` and the stdio transport keeps the build small and stable.
- **Toolchain.** rmcp 3.16.0 declares `rust-version` 1.88, below the project's 1.97.1; no
  conflict today, but every rmcp upgrade must be checked against the MSRV.
- **Unmeasured usefulness.** MCP is not an eval arm in 0.1 (item 03, Decision 03.2), so nothing
  in 0.1 measures whether agents answer better through these tools than with the file in the
  prompt.
- **Stale answers.** Without reload (04.4), an agent keeps reading the old ontology until the
  server is restarted, without being told.
- **No DDL at serve time.** Because `serve` skips the DDL checks (04.7), an ontology whose
  concepts name tables that no longer exist is served without complaint; running `check` in CI
  (item 06) is what catches that.

## Open questions

1. (plan stage) The input and output schemas of the four tools, including what `explain_metric`
   returns (the structured definition, a generated SQL expression, or both) and how `join_path`
   chooses among several paths.
2. (plan stage) Whether "not found" is a tool result with `isError: true` or a JSON-RPC error.
3. (plan stage) Which rmcp minor version and features, and how the golden responses in AC2 are
   kept free of version strings that change on upgrade.
4. (plan stage) How `search_concepts` matches value meanings (whole words or substrings; AC10
   already requires case to be ignored) and how results matched by name and by a value meaning
   are ordered (04.8).

## How

_Left empty until Status is `Approved`._
