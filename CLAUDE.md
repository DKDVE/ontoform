# ontoform — Ontology as Code

Generate a business ontology (concepts, relationships, metrics, rules) from a database schema
and docs, keep it as a TOML file reviewed in pull requests, validate it deterministically,
export it as RDF/OWL (Turtle), serve it to agents over MCP, and measure what it does for agent
accuracy on the ACME Insurance benchmark.

Project goals: **reproducible, lightweight, honest numbers.**

No Rust code exists yet. Every feature starts as a spec in `docs/specs/`.

## Stack (planned)
- Rust 1.97.1+, edition 2021
- dag-agent 0.1 (crates.io) for LLM pipelines and its `ResponseCache` for record/replay
- rmcp for the MCP server
- serde + toml for the ontology file
- anyhow at binary boundaries, thiserror in library modules

## Commands
- Build: cargo build
- Check (fast): cargo check
- Test: cargo test
- Single test: cargo test <name>
- Lint: cargo clippy --all-targets -- -D warnings
- Format: cargo fmt
- Full gate: bash .claude/scripts/verify.sh

## Conventions
- All async tests use #[tokio::test] (NOT #[test])
- Never hold a std::sync::Mutex guard across .await — use tokio::sync::Mutex
- No .unwrap() or .expect() outside tests/
- No clone() to silence the borrow checker — restructure instead
- No unsafe without a // SAFETY: comment
- Pin deps to minor version (e.g. tokio = "1.43", not "1"; dag-agent = "0.1")
- All public items have /// doc comments

## Error Handling
- Library modules: thiserror enum in src/<module>/error.rs
- Binary (main.rs): anyhow::Result<()> with .context()

## Critical Rules
- Every LLM call goes through dag-agent's `ResponseCache` — never call a provider directly.
  A run with the same inputs and the same cache file replays without a network call and gives
  the same output
- `ontoform check` is deterministic and never calls an LLM: same ontology file + same schema →
  same diagnostics, same exit code, no network access
- Every benchmark number is recorded with the model, the date, the number of runs and the cache
  file it replays from. A number without all four is not reported, in a spec, the README or a
  commit message
- Report benchmark results as they are, including where the generated ontology does worse than
  the schema-only baseline or the reference ontology
- Do NOT add Rc<RefCell<...>> or unsafe to satisfy the borrow checker
- Keep tokio::spawn closures Send-safe (owned data, no references)

## Development Workflow
- Every feature has a spec in docs/specs/ and moves through the status gates in docs/specs/README.md
- What/why first, then how, then code. Never write code for a spec whose Status is not `Plan approved`
- Only a person sets `Approved`, `Plan approved` and `Done`. Never set them yourself
- In approved spec text you may, without asking, update stale path:line references and add dated '(resolved by item NN)' notes; never change wording, decisions or acceptance criteria
- Commands: /write-specs (specs only), /next-feature (one stage of one item), /verify (full gate)
- Subagents: spec-reviewer (before a spec goes to a person), rust-reviewer (before Ready to merge)
- Questions that only affect how a later item is built go in that spec's Open questions marked "(plan stage)"; they don't block approval and don't start a new review round
- A question that doesn't change user-visible behaviour or an acceptance criterion goes to the plan stage, marked '(plan stage)', and doesn't start a new review round
- Work on feat/NN-slug branches. Commit locally; never push, merge or open a pull request
- Every feature is judged on three goals: reproducible, lightweight, honest numbers. A cost to one needs a containment plan (e.g. a Cargo feature off by default)
- Plans do not estimate binary-size growth; the build measures the stripped release binary before and after and records both numbers in the spec

## Testing
- Unit tests at bottom of each module (#[cfg(test)] mod tests)
- Integration tests in tests/ (one file per feature)
- Tests never need an API key or the network: LLM steps run from a committed replay cache
