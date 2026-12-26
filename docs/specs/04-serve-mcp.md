# 04 — `serve` over MCP

**Status:** Ready to merge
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

- [x] AC1 — `ontoform serve` on item 01's ACME example answers the MCP `initialize` handshake over
  stdio and lists exactly the four tools of 04.1 and one resource, the ontology file; the listing
  matches a committed expected listing, and stdout carries only JSON-RPC messages. (checked by: `tests/serve.rs::lists_tools_and_resource`)
- [x] AC2 — For each tool, committed request/response pairs are reproduced byte for byte on the
  ACME example, including a `join_path` between two concepts linked only through a third.
  (checked by: `tests/serve.rs::golden_responses`)
- [x] AC3 — `serve` takes no DDL (04.7). It runs `check`'s diagnostics that need no DDL (item 01
  AC9) and refuses to start when any error-level one fails, exiting with item 01's codes: 1 for error
  diagnostics, 2 for a missing or unparsable file (including a Turtle file given in place of
  `ontology.toml`, 04.5). All diagnostics, including warnings at a successful start, go to
  stderr, never stdout.
  (checked by: `tests/serve.rs::refuses_invalid_ontology`)
- [x] AC4 — A request for a name that does not exist, or a `join_path` between concepts with no
  path, returns an MCP error with a message that names the item, not a crash or an empty
  success; the server keeps serving afterwards.
  (checked by: `tests/serve.rs::unknown_name_is_an_error`)
- [x] AC5 — The serve code path depends on nothing that can make an LLM call or query a
  database: `cargo tree -e normal --no-default-features --features mcp` lists none of
  `dag-agent`, `rusqlite`, `reqwest` or `hyper`, and the tests in `tests/serve.rs` pass in that
  build. (checked by: a `cargo tree` step and a `cargo test --no-default-features --features mcp
  --test serve` step in `.claude/scripts/verify.sh`)
- [x] AC6 — The in-process tool handler (not a stdio round trip) answers each tool call on the
  ACME example in under 5 ms at the 99th percentile over 1,000 calls drawn from the AC2 request
  set, on the release build. The
  number is recorded in this spec with the date, the call count, the machine and CPU, the commit
  and "model: none, cache: none". (checked by: a `benches/serve.rs` benchmark; a benchmark does
  not fail a build, so a person compares the p99 with 5 ms by hand when recording it)
- [x] AC7 — Sending each request of AC2 100 times gives byte-identical responses every time.
  (checked by: `tests/serve.rs::responses_are_deterministic`)
- [x] AC8 — `mcp` is in the default feature set, and the stripped release binary built with
  `--no-default-features --features mcp` and with `--no-default-features` is measured, both
  sizes recorded in this spec with the date and commit.
  (checked by: `tests/manifest.rs::mcp_in_default_features`, which reads `Cargo.toml`, and the build step that records binary
  size)
- [x] AC9 — After the ontology file is changed on disk, the running server keeps answering from
  the version it read at start (04.4). (checked by: `tests/serve.rs::no_reload`)
- [x] AC10 — On a fixture ontology whose concept `Party Role` has an attribute with `values = { AG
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

Plan written 2026-12-25; revised the same day after the spec-reviewer's passes, and again
after the person settled the plan decisions (2026-12-25, "Decisions of the person" below).
`path:line` citations are to `main` at `8f7b03a` (item 03 merged).
Facts about rmcp 3.17.0 come from its crates.io record (`cargo info rmcp`, read 2026-12-25:
Apache-2.0, `rust-version` 1.88) and its source as downloaded by Cargo; they have no
`path:line`. Dependency counts come from `cargo tree -e normal --prefix none --no-dedupe` on a
scratch crate that depends on ontoform at `0b61926` (a docs-only commit on
`docs/backlog-11` on top of `8f7b03a`, so the same `Cargo.toml` and `Cargo.lock`) and adds rmcp as below, run 2026-12-25.

### Answers to the plan-stage questions

The person gave preferences for all four on 2026-12-25 and settled the plan on them the same
day (see "Decisions of the person"). None changes an acceptance criterion.

1. **Tool schemas (Open question 1).** Inputs and outputs are under Design, Tools.
   `explain_metric` returns the metric as the file defines it: its concept and that concept's
   table, aggregation, measure, the `filter` expression verbatim, the grain attributes with their
   columns, and the description. A metric's only expression in format 1 is `filter`
   (`filter`, `src/ontology/model.rs:142`). It never generates SQL. `join_path` returns every shortest
   path, counted in relationships, in a fixed order (by the sequence of concept names along the
   path, then by the sequence of relationship names), at most **5** paths; the result says
   `"truncated": true` when there were more.
2. **Errors (Open question 2).** "Not found" (concept, metric), "no path", a query with no
   words, and arguments that do not fit the tool's input schema (a missing, extra or non-string
   field) are tool results with `isError: true` whose text names the item or the field, so the
   agent can read it and try again; for a name that is not found, the text is one sentence per
   missing name, in a fixed order (from before to), each followed by its case-insensitive
   matches when there are any (D1). The MCP specification treats input
   validation errors as tool execution errors for the same reason. JSON-RPC errors only for a
   malformed request (rmcp's own handling), an unknown tool (`-32602`, invalid params) and an
   unknown resource URI (`-32002`, resource not found; rmcp 3.17.0 sends `-32602` instead to
   clients that negotiate protocol `2026-07-28` or newer). AC4's "returns an MCP error" means an
   `isError: true` result, bad arguments included (person, 2026-12-25).
3. **rmcp version and features (Open question 3).** `rmcp = { version = "3.17",
   default-features = false, features = ["server", "transport-io"], optional = true }`. 3.17.0
   has superseded the 3.16.0 the spec cites; a release build of the scratch crate with `mcp` on
   toolchain 1.97.1 succeeded (2026-12-25). No `macros` feature: the server implements rmcp's
   `ServerHandler` by hand (four tools), which keeps `rmcp-macros` out of the build. Version
   strings: the golden files hold only `tools/list`, `resources/list`, `resources/read` and
   `tools/call` exchanges. The `initialize` response, the only one that names a version
   (`serverInfo.version`, set to ontoform's `CARGO_PKG_VERSION`, and `protocolVersion`), is
   checked field by field, not against a golden file. The MSRV check is a step in
   `.claude/scripts/verify.sh` (Design, Gate); a CI workflow is backlog item 12 (person,
   2026-12-25). rmcp `3.17` accepted by the person, 2026-12-25.
4. **Search (Open question 4).** Case is ignored and matching is by whole words: "agent" finds
   a value meaning `Agent` and a concept named `Agent Commission`, not `agency` or
   `PolicyHolder`. Name matches come first, then concepts matched only through a value meaning,
   each group sorted by concept name. Details under Design, Search.

### Plan decisions

Proposed with the plan; the person settled them on 2026-12-25 ("Decisions of the person").
Two details were worked out after those decisions and were put to the person: D2's foreign-key rule
and D1's report of both `join_path` names (see "For the person"; both accepted by the person,
2026-12-25, item 8). None changes an acceptance
criterion.

- **D1 — Exact names, case-insensitive candidates.** `get_concept`, `explain_metric` and
  `join_path` look a name up exactly, case and all. ontoform's names are unique only exactly
  (`duplicate-name`, `src/check/free.rs:168`), so `Claim` and `claim` may both exist and a
  case-insensitive lookup could be ambiguous. When there is no exact match, the `isError` result
  lists every name of the same kind (concepts for `get_concept` and `join_path`, metrics for
  `explain_metric`) that matches if case is ignored (both sides lowercased with
  `str::to_lowercase`, as in Search), sorted by byte order (person, 2026-12-25). With none, it points the agent to `search_concepts`. For `join_path`, each of
  `from` and `to` that has no exact match gets one sentence of the forms below, `from` before
  `to`, each followed by its case-insensitive matches when there are any (Answer 2),
  each sentence ended by a full stop and the sentences joined by a space (proposed, see "For the person"; accepted by the person, 2026-12-25). When `from` and `to` are
  the same missing name, it gets one sentence (person, 2026-12-25).
- **D2 — Direction, columns and foreign key.** `join_path` walks relationships in both
  directions. Each step names the relationship, both concepts and their tables, the join columns
  and which side holds the foreign key (person, 2026-12-25). Everything is given in the walking
  direction: for a step walked backwards, `from`/`to`, the tables, the join pairs and the
  cardinality are swapped (`one-to-many` read backwards is `many-to-one`), and `direction` says
  `backward`, so the agent can write the joins in order. **Foreign-key side.** Format 1 declares
  no foreign keys and `serve` reads no DDL (04.7), so the side is derived from the file, by one
  rule: the side whose join columns are, as a set, exactly its concept's `key` is the referenced
  side, and the other side holds the foreign key (`"foreign_key": "from"` or `"to"`). When both
  sides or neither side match their keys, or either end has no table (and so no key), `"unknown"`. A step whose relationship has no join
  pairs (an end without a table, such as ACME's `party`) has no `foreign_key` field: with no
  columns, no side holds one. Cardinality is not used: it says how many rows match, not where
  the column is, and a `one-to-one` gives no answer. On ACME, `claim_catastrophe`,
  `coverage_claim` and `coverage_detail` all give `from` (`examples/acme/ontology.toml`: each
  `to` side joins on exactly its key). `join_path`'s tool `description` says that
  `foreign_key` is inferred from the ontology's keys, not read from the database. The rule is
  this plan's, proposed after the person's decision (see "For the person"; accepted by the person,
  2026-12-25).
- **D3 — Same concept.** `join_path` from a concept to itself returns one path with no steps.
- **D4 — Search cap.** `search_concepts` returns at most 25 concepts and reports
  `"truncated": true` when it stops at 25 with more matches left, the same way `join_path` does
  at 5 (person, 2026-12-25); otherwise `"truncated": false`. One vague word cannot return a
  whole large ontology.
- **D5 — Text, not structured content.** Each tool result has one `text` content item holding
  compact JSON, and no `structuredContent` or `outputSchema`, so the payload is sent once. The
  output shapes are described in each tool's `description`.
- **D6 — Resource URI.** The ontology file is the resource `ontoform://ontology` with `name` the
  file's base name, `mimeType` `application/toml`, and its text as read at start (AC9). A
  `file://` URI would carry an absolute path that differs per machine and breaks the goldens.
- **D7 — Runtime.** `serve` builds a current-thread tokio runtime; the index is an `Arc` of
  read-only data, so nothing is locked and every future is `Send`.

### Design

**Module `src/serve/` (Cargo feature `mcp`).** The tool logic is synchronous and knows nothing of
MCP; rmcp is used only in `server.rs`. That keeps the benchmark (AC6) and the unit tests off the
transport.

```rust
// src/serve/mod.rs
pub use error::ServeError;
pub use index::Index;
pub use tools::{call_tool, tool_specs, CallError, ToolOutput, ToolSpec};
pub use server::serve_stdio;

// src/serve/index.rs — built once at start (04.4)
pub struct Index { /* ontology, source text, file name, name → concept/metric maps,
                      adjacency list of relationships in both directions */ }
impl Index {
    /// `ontology` must have passed `check_without_schema` with no error.
    pub fn new(ontology: Ontology, source: String, file_name: String) -> Index;
    pub fn source(&self) -> &str;
    pub fn file_name(&self) -> &str;
}

// src/serve/tools.rs
pub struct ToolSpec { pub name: &'static str, pub description: &'static str,
                      pub input_schema: serde_json::Value }
pub fn tool_specs() -> Vec<ToolSpec>;              // fixed order: search_concepts, get_concept,
                                                   // explain_metric, join_path
pub struct ToolOutput { pub text: String, pub is_error: bool }
pub enum CallError { UnknownTool(String) }
pub fn call_tool(index: &Index, name: &str,
                 arguments: &serde_json::Map<String, serde_json::Value>)
                 -> Result<ToolOutput, CallError>;

// src/serve/server.rs
pub async fn serve_stdio(index: Arc<Index>) -> Result<(), ServeError>;

// src/serve/error.rs — thiserror
pub enum ServeError { Transport(String) }
```

Outputs are serialized from structs with `#[derive(Serialize)]` and `serde_json::to_string`, so
field order is the struct's and maps are `BTreeMap`s: the same request gives the same bytes
(AC7). Input schemas are written by hand as `serde_json::json!` values (every field a string,
`additionalProperties: false`). Arguments that do not fit become an `isError: true`
`ToolOutput`, not a `CallError` (Answer 2); `CallError::UnknownTool` becomes JSON-RPC
`-32602`.

**Tools.** Every list follows file order unless it says otherwise; optional fields are omitted
when the file has none.

| Tool | Input | Output (JSON) |
|---|---|---|
| `search_concepts` | `query` | `{"query", "results": [{"concept", "matched": "name" \| "value", "values": [{"attribute", "code", "meaning"}]}], "truncated"}` |
| `get_concept` | `name` | `{"name", "description"?, "table"?, "key"?, "attributes": [{"name", "column", "description"?, "values"?: {code: meaning}}], "relationships": [{"name", "from", "to", "cardinality", "description"?}], "metrics": [name]}` |
| `explain_metric` | `name` | `{"name", "description"?, "concept", "table", "aggregation", "measure", "filter"?, "grain": [{"attribute", "column"}]}` |
| `join_path` | `from`, `to` | `{"from", "to", "paths": [{"steps": [{"relationship", "from", "from_table"?, "to", "to_table"?, "direction": "forward" \| "backward", "cardinality", "join": [{"from", "to"}], "foreign_key"?: "from" \| "to" \| "unknown", "description"?}]}], "truncated"}` |

Relationship descriptions are returned because some relationships differ only there: ACME's
`party_as_holder` and `party_as_agent` link the same two concepts with no join pairs, and only
their descriptions say which role code each means. No tool serves rules: 04.1 names four tools
and none is about rules; the rules are in the resource. `get_concept`'s `relationships` are
those with the concept at either end; its `metrics` are the
metrics whose `concept` is this one. An attribute whose `values` is malformed cannot reach the
server (`invalid-values` is an error, so `serve` refuses to start, AC3); an attribute without
`values` has no `values` key (AC10). In `join_path`, `join` pairs are column names of
`from_table` and `to_table`, and `foreign_key` follows D2. Error texts: ``no concept named `X`;
names that match if case is ignored: `x`, `y` `` (sorted) when there are any, else ``no concept
named `X`; search_concepts finds concepts by name or by the meaning of a coded value``; for
metrics, ``no metric named `X`; names that match if case is ignored: `x`, `y` `` (sorted) when
there are any, else ``no metric named `X`; search_concepts finds concepts by name or by the
meaning of a coded value, and get_concept lists each concept's metrics``; ``no path between
`X` and `Y`: no chain of relationships links them``, ``the query `X` has no words`` (``the query is empty`` for
`""`), and for arguments ``search_concepts needs a string field `query` `` or ``get_concept has
no field `X` ``. When several fields are wrong, the text names the first in this order: missing
or non-string fields in the input schema's order, then extra fields in byte order (person,
2026-12-25).
All are `isError: true` results. For `join_path`, each missing name's text above ends with a
full stop and the texts are joined by a space, `from` first (D1); the other tools' texts have no
full stop.

**Search.** A word is a maximal run of characters for which `char::is_alphanumeric` holds,
lowercased with `str::to_lowercase`; `_`, `-`, spaces and punctuation separate words, so
`agreement_party_role` is agreement, party, role and "party role" matches it by name, while
`PolicyHolder` is one word, `policyholder`. A text matches the query when the query's words occur
as a contiguous run of the text's words. The texts are each concept's name (`matched: "name"`)
and each meaning in each attribute's `values` (`matched: "value"` when the name did not match).
`values` lists every value whose meaning matched, for both kinds of result, sorted by attribute
file order then code. Results: name matches sorted by concept name (byte order), then value-only
matches sorted by concept name; the first 25 are returned (D4). On AC10's fixture, "agent"
returns `Agent Commission` (`name`) and then `Party Role` (`value`, attribute and code `AG`).

**Join paths.** Breadth-first search from `to` over concepts, with relationships as undirected
edges, gives every concept's distance to `to`. The order of paths is by the sequence of concept
names along the path, then by the sequence of relationship names. Paths are produced directly in
that order and enumeration stops at the 6th, which only sets `"truncated": true`, so the work is
bounded however many shortest paths exist: a depth-first walk from `from` that only steps to a
concept one closer to `to` (neighbours in concept-name order) yields the distinct concept
sequences in order; for each, the parallel relationships at every step (sorted by name) are
combined in lexicographic order. On ACME, `party` → `agreement_party_role` has two shortest paths (`party_as_agent`
and `party_as_holder`, `examples/acme/ontology.toml`), ordered by relationship name; `claim` →
`policy_coverage_detail` goes through `claim_coverage` (AC2).

**Server (`src/serve/server.rs`).** A struct holding `Arc<Index>` implements rmcp's
`ServerHandler`: `get_info` advertises the `tools` and `resources` capabilities and
`serverInfo { name: "ontoform", version: CARGO_PKG_VERSION }`; `list_tools`, `call_tool`,
`list_resources` and `read_resource` delegate to `tools.rs` and the index. `serve_stdio` runs it
on `rmcp::transport::stdio()` until stdin closes. A `tools/call` without `arguments` is passed to
`call_tool` as an empty map, so a missing field gets the usual `isError` text (person,
2026-12-25). No tracing subscriber is installed, so stdout
carries only rmcp's JSON-RPC lines (AC1).

**CLI (`src/main.rs`).** `ontoform serve [ONTOLOGY]` (default `ontology.toml`), with no other
flags. It reads and parses the file through a new `check::load_ontology(path) ->
Result<(String, Parsed), CheckError>` (the first half of `check::load`, `src/check/mod.rs:83`,
which then calls it), so a missing or unparsable file, including a Turtle file, is a
`CheckError` and exits 2 as for `check` (`src/main.rs:54`). It runs `check_without_schema`,
prints every diagnostic with `render_human` to **stderr**, exits 1 if any is an error (an
unsupported format included, as in `check`), and otherwise serves. In a build without `mcp`,
`serve` refuses with a message and exit 1, as `extract` does without its feature
(`src/main.rs:124`).

**Cargo.** `mcp = ["dep:rmcp", "dep:tokio", "dep:serde_json"]`, `default = ["extract", "mcp"]`;
`[[test]] serve` and `[[bench]] serve` require `mcp`; `[[test]] manifest` has no requirement.
rmcp's `transport-io` itself turns on tokio's `io-std`.

**Gate (`.claude/scripts/verify.sh`).**
- AC5: `cargo tree -e normal --no-default-features --features mcp --prefix none` must not list
  `dag-agent`, `rusqlite`, `reqwest` or `hyper`; then `cargo test --no-default-features
  --features mcp --test serve`.
- MSRV: `cargo +1.97.1 check` and `cargo +1.97.1 check --no-default-features --features mcp`
  (library and binary; dev-dependencies are not held to the MSRV). This step ignores
  `VERIFY_CARGO_FLAGS`, whose documented `--ignore-rust-version` would defeat it. If the 1.97.1
  toolchain is missing, the step fails and prints `rustup toolchain install 1.97.1`.

### What rmcp adds to the dependencies

Measured, not estimated (2026-12-25, method in the header):

- **Default build** (`extract` + `mcp`): 7 crates more than today: `rmcp` 3.17.0, `jiff` 1.1.1,
  `jiff-core` 1.1.1, `pastey` 0.2.4 (proc-macro), `tinyvec` 1.13.3,
  `unicode-general-category` 1.1.0, `unicode-normalization` 0.1.26. **tokio gains nothing**: the
  default build already compiles it with every feature (`full`) through `extract`'s
  dependencies. `schemars`, `uuid`, `futures`, `tracing` and `serde_json`, which rmcp also uses,
  are already there.
- **`--no-default-features --features mcp`**: 79 crates against 37 for `--no-default-features`
  (+42), among them tokio 1.55.0 with `rt`, `macros`, `io-std`, `io-util`, `net`, `sync` and
  `time` only (no `rt-multi-thread`, `fs`, `process` or `signal`), `futures`, `tracing`,
  `schemars` with its derive, `uuid`, `serde_json`, `jiff`. None of `dag-agent`, `rusqlite`,
  `reqwest`, `hyper` (AC5).
- **`--no-default-features`** (`check` only): unchanged; the existing gate step keeps rmcp out
  (`verify.sh`, `no_llm_in_default_build`).

Binary sizes and build times are not estimated here (`CLAUDE.md`). They are measured as in item
01's Measurements: the stripped release binary, and the wall time of a clean `cargo build
--release` from an empty target directory, two runs each, with date, commit, machine and CPU.
Step 1 measures the default build and `--no-default-features` before any change; step 9
measures the default build, `--no-default-features` and `--no-default-features --features mcp`
(AC8) after. All are recorded under a Measurements heading in this section.

### Files touched

- `Cargo.toml`, `Cargo.lock`: rmcp, the `mcp` feature, default features, test and bench entries.
- `src/lib.rs`: `#[cfg(feature = "mcp")] pub mod serve;` and its doc line.
- New `src/serve/{mod,error,index,tools,search,paths,server}.rs`.
- `src/check/mod.rs`: new public `load_ontology`; `load` calls it (no behaviour change).
- `src/main.rs`: the `serve` subcommand, and its stub without `mcp`.
- New `tests/serve.rs`, `tests/manifest.rs`, `benches/serve.rs`.
- New `tests/fixtures/serve/`: `golden/<case>.request.json` and `<case>.response.json` pairs
  for ACME, `listing/tools.json` and `listing/resources.json`, `values.toml` (AC10's fixture)
  with its two golden pairs, and `invalid/` ontologies for AC3.
- `.claude/scripts/verify.sh`: the AC5 and MSRV steps.
- This spec: Measurements, ticked criteria.

Public API changes: the new `ontoform::serve` module above, and `ontoform::check::load_ontology`.

### Test plan

`tests/serve.rs` starts the built binary (`CARGO_BIN_EXE_ontoform serve <file>`) with piped
stdin and stdout, sends `initialize` (id 0, `protocolVersion` `2025-11-25`) and
`notifications/initialized`, then one JSON-RPC
request per line, and for each reads lines until the response with that request's id, skipping
server notifications (timeout 10 s, on a reader thread). Request ids are fixed in the golden
request files and unique across them (1, 2, …), so a golden pair matches byte for byte, id
included, whatever else the session carried. `2025-11-25` is the newest protocol version that
still has the `initialize` handshake AC1 names (rmcp 3.17.0's `LATEST_WITH_INITIALIZE`;
`2026-07-28` replaced it with per-request `_meta` and adds `resultType` to every result). The
goldens are tied to it: an rmcp upgrade that changes replies for this version is a reviewed
golden change.
The tests are synchronous `#[test]`s; nothing in them is async.

| Test | Checks |
|---|---|
| `lists_tools_and_resource` | AC1: `initialize` succeeds with `tools` and `resources` capabilities and `serverInfo.name` `ontoform`; `tools/list` and `resources/list` equal `listing/*.json` byte for byte; every stdout line parses as a JSON-RPC message. |
| `golden_responses` | AC2: every `golden/<case>.request.json` gets exactly `<case>.response.json`, all cases in one session. Cases: two searches (one by name, one through a value), `get_concept` on `claim`, `explain_metric` on `open_claims_by_status`, `join_path` `claim` → `policy_coverage_detail` (through a third; its first step walks `coverage_claim` backwards, so `"foreign_key": "to"`, and its second gives `"from"`), `party` → `agreement_party_role` (two paths), and `resources/read`. |
| `refuses_invalid_ontology` | AC3: an error-level fixture exits 1, a missing file and a Turtle file exit 2, stdout is empty in all three; a warnings-only fixture (an abstract concept) starts and prints its warning on stderr only. |
| `unknown_name_is_an_error` | AC4: unknown concept, unknown metric, a `join_path` between unlinked concepts and a missing argument (and `get_concept "CLAIM"`, whose text lists `claim`) each return `isError: true` with a text naming the item; an unknown tool returns JSON-RPC `-32602` and an unknown resource URI `-32002` (the code for `2025-11-25`); a valid request after them still succeeds. |
| `responses_are_deterministic` | AC7: 100 server sessions, each sending every AC2 request once with its fixed id; every response equals the first session's byte for byte (ids are never reused within a session, as MCP requires). |
| `no_reload` | AC9: serve a copy in a temp directory, change the file on disk, and the same `get_concept` and `resources/read` answers are unchanged. |
| `values_in_concepts_and_search` | AC10: on `values.toml`, `get_concept "Party Role"` and `search_concepts "agent"` equal their golden responses; an attribute without `values` has no `values` key. |
| `tests/manifest.rs::mcp_in_default_features` | AC8: reads `Cargo.toml` with `toml` and finds `mcp` in `features.default`. |

Unit tests in `src/serve/`: word splitting (`PolicyHolder`, `party_as_agent`, non-ASCII),
"party role" matching `agreement_party_role` by name,
phrase matching, result order, the 25 cap with `truncated` true at 26 matches and false at 25,
the 5-path cap with `truncated`, backwards steps (cardinality, tables, join pairs and
`foreign_key` swapped), the foreign-key rule (key on one side, on both, on neither, one end without a table, no
join pairs), case-insensitive candidates (none, one, several sorted, `from` and `to` both missing, the same missing name as both), same concept (D3), the empty query, an unknown tool as
`CallError::UnknownTool`, and missing, extra and non-string arguments as `isError: true`
outputs whose text names the field (several wrong fields: the first by the stated order; no
`arguments`: the missing-field text). Proptest invariants on generated small graphs: every returned path has the
shortest length found by breadth-first search, paths are sorted and distinct, no more than 5 are
returned, and they equal the first 5 of a brute-force enumeration of all shortest paths sorted
the same way (`truncated` set exactly when that enumeration has more than 5).

`benches/serve.rs` (AC6, `harness = false`): builds the `Index` for the ACME example, reads the
AC2 tool requests from `tests/fixtures/serve/golden/`, makes 1,000 `call_tool` calls cycling
through them on the release build, and prints p50, p99 and max. The build records the p99 here
with the date, call count, machine and CPU, commit and "model: none, cache: none".

### Cache and determinism

No LLM call and no `ResponseCache`: the serve path has no dependency that can make one (AC5).
No clock, randomness or hash-map iteration reaches an output: maps are `BTreeMap`s, lists follow
file order or the stated sorts, and rmcp echoes request ids. Goldens contain no version strings
(Answer 3). An rmcp upgrade that changes how it serializes a response (for example whether
`isError: false` is written) changes golden bytes; that shows up as a failing `golden_responses`
and is reviewed with the upgrade.

### Steps

Each step is one commit; tests first where the step has behaviour.

1. Record the "before" stripped binary sizes and clean build times (default and
   `--no-default-features`) at `main`.
2. `Cargo.toml`: rmcp and the `mcp` feature (not yet default). `check::load_ontology`.
3. `src/serve/index.rs` and `search.rs` with unit tests.
4. `src/serve/paths.rs` with unit and proptest tests.
5. `src/serve/tools.rs`: schemas, dispatch, outputs, error texts, with unit tests.
6. `src/serve/server.rs` and the `serve` subcommand with its stub; `lists_tools_and_resource`
   and `refuses_invalid_ontology`.
7. Golden fixtures and the remaining `tests/serve.rs` tests (AC2, AC4, AC7, AC9, AC10).
8. `mcp` into `default` with `tests/manifest.rs`; `verify.sh` AC5 and MSRV steps; `/verify`
   passes.
9. `benches/serve.rs`; record AC6's p99, AC8's sizes and the "after" sizes and
   clean build times under Measurements.
10. rust-reviewer on `git diff main...HEAD`, fixes, `/verify`, tick criteria, `Ready to merge`.

### Decisions of the person

Settled on 2026-12-25:

1. AC4's "an MCP error" means a tool result with `isError: true`, bad arguments included;
   JSON-RPC errors only for malformed requests, unknown tools and an unknown resource (Answer 2).
2. The MSRV check goes in `verify.sh` as planned. Two backlog items were added: 12, CI for this
   repository (needed before item 07 publishes), and 13, an MCP eval arm against item 03's
   `generated` arm.
3. rmcp `3.17` (Answer 3).
4. D1: a not-found result lists the names that match if case is ignored, sorted.
5. D2: each `join_path` step names the relationship, both concepts, the columns and which side
   holds the foreign key.
6. D4: `search_concepts` reports `"truncated": true` when it stops at 25, as `join_path` does.
7. D3, D5, D6 and D7 accepted as written.
8. D2's foreign-key rule and D1's two-name `join_path` report, both under "For the person",
   accepted (2026-12-25).
9. Four behaviours the spec-reviewer found unstated, settled as it proposed (2026-12-25):
   `join_path` with the same missing name as `from` and `to` gives one sentence (D1); with
   several wrong argument fields, the text names the first, missing or non-string fields in
   the input schema's order and then extra fields in byte order; a `tools/call` without
   `arguments` is treated as an empty map; an empty query gives ``the query is empty``
   (Design).

### For the person

Worked out after the decisions above; confirm or change (both accepted by the person on
2026-12-25, "Decisions of the person" item 8):

1. **D2's foreign-key rule.** The file declares no foreign keys, so the side is inferred: the
   side whose join columns are exactly its concept's `key` is referenced, the other holds the
   foreign key; `"unknown"` when both or neither match or an end has no table; no
   `foreign_key` field when the relationship has no join pairs. On ACME it gives `from` for all
   three relationships with joins.
2. **D1 for `join_path`.** When both `from` and `to` lack an exact match, both are reported in
   one `isError` text: one sentence per missing name, `from` before `to`, each followed by its
   case-insensitive matches when there are any (Answer 2).

### Measurements

Recorded by the build (AC6, AC8; What rmcp adds to the dependencies). Machine: WSL2 on Linux
6.6.87.2, Intel(R) Core(TM) i5-10300H CPU @ 2.50GHz, 8 logical CPUs; rustc 1.100.1. Model: none,
cache: none (`serve` makes no LLM call). Each build is a clean `cargo build --release` from an
empty target directory; the size is the binary after `strip`.

| When | Commit | Build | Stripped release binary | Clean release build |
|---|---|---|---|---|
| Before (2026-12-25) | `main` at `8f7b03a` | default (`extract`) | 9,772,384 bytes | 262.2 s and 224.2 s |
| Before (2026-12-25) | `main` at `8f7b03a` | `--no-default-features` | 3,255,592 bytes | 70.8 s and 70.2 s |
| After (2026-12-25) | `feat/04-serve-mcp` at `8c28122` | default (`extract`, `mcp`) | 11,081,696 bytes | 200.5 s and 195.1 s |
| After (2026-12-25) | `feat/04-serve-mcp` at `8c28122` | `--no-default-features` | 3,258,488 bytes | 60.3 s and 59.8 s |
| After (2026-12-25) | `feat/04-serve-mcp` at `8c28122` | `--no-default-features --features mcp` | 4,729,160 bytes | 79.0 s and 78.9 s |

Build times come from one machine with other work on it: while the "before" builds ran, the
build was writing source files and, near the end of the second `--no-default-features` run,
ran one short debug build. They vary by tens of seconds between runs.
The "after" builds ran with no other build on the machine.

**AC8.** `mcp` alone adds 1,473,568 bytes to the stripped `--no-default-features` binary
(3,258,488 → 4,729,160). The default build grows by 1,309,312 bytes (9,772,384 → 11,081,696,
+13.4%); tokio and serde_json were already linked there through `extract`. The
`--no-default-features` build, which has no rmcp (AC5 of item 01), grows by 2,896 bytes: the
`serve` stub subcommand and its help text, and `check::load_ontology`. Build times: the "after"
default builds were faster than the "before" ones; the "before" runs had other work beside them
(above), so the two do not show what rmcp costs in build time.

**AC6.** 2026-12-25, commit `8c28122`, `cargo bench --bench serve` (release profile), same
machine as above: **1,000 calls** of `call_tool` cycling through the 6 `tools/call` requests of
AC2, in process (no stdio): p50 **1.5 µs**, p99 **4.0 µs**, max 33.4 µs (nearest-rank). Model:
none, cache: none. One run. The person compares the p99 with the 5 ms limit when accepting it.

### Build notes

Recorded by the build, 2026-12-25.

- **Test added at the spec-reviewer's suggestion.** `tests/serve.rs::call_without_arguments_is_a_missing_field_error`
  sends a real `tools/call` with no `"arguments"` field through the server (not straight to
  `call_tool`) and gets the usual missing-field text with `isError: true` (Design, Server;
  Decisions of the person, item 9). The unit test in `tools.rs` passes an empty map directly and
  cannot reach this path. A check by hand confirmed the test fails when the server rejects a
  call without `arguments`.
- **Differences from the Design sketch, no behaviour change.** `CallError` is defined in
  `src/serve/error.rs`, where `CLAUDE.md` puts thiserror enums, and is re-exported as
  `ontoform::serve::CallError`, the same public path. `ontoform::serve::RESOURCE_URI`
  (`ontoform://ontology`, D6) is public, which the sketch does not list. Each golden directory
  holds request/response pairs named `NN-<case>`; AC10's pair is in
  `tests/fixtures/serve/values/` beside `values.toml`, so the benchmark reads only AC2's.
- **`verify.sh`.** Besides the AC5 and MSRV steps, both `cargo tree` steps no longer pass
  `VERIFY_CARGO_FLAGS`: `cargo tree` rejects `--ignore-rust-version`, the flag the script
  documents (rust-reviewer finding; the item 01 step had the same bug).
- **rust-reviewer** (on `git diff main...HEAD`): no blocking defect in the code; its one
  blocking item was these measurements. Fixed from its other findings: `join_path` reports a
  missing relationship index as an error instead of returning a shorter path, and comments on
  the listing golden's key order, `explain_metric`'s `table` and the Cargo comments. Not done,
  for the person to decide: precomputing search words in the index (a speed change AC6 does not
  need), moving the warnings-only fixture out of `tests/fixtures/serve/invalid/`, and a test of
  the `serve` stub in a build without `mcp` (no criterion asks for one).
