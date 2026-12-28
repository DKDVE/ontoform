# Feature specs

Every feature goes through the same gates: **what and why first, then how, then code.**
Claude Code drafts each stage. A person approves each stage by editing the `Status` line.
Claude Code never approves its own work.

## Status flow

```text
Draft ──▶ In review ──▶ Approved ──▶ Plan in review ──▶ Plan approved ──▶ In progress ──▶ Ready to merge ──▶ Done
 (Claude)   (Claude)     (HUMAN)        (Claude)           (HUMAN)          (Claude)          (Claude)       (HUMAN)
```

| Status | Who sets it | Meaning |
|---|---|---|
| `Draft` | Claude | The spec is being written |
| `In review` | Claude | What/why is done and the spec-reviewer has checked it. Waiting for a person. |
| `Approved` | **Person** | What/why is accepted. Claude may now write the plan (the "How" section). |
| `Plan in review` | Claude | The plan is written. Waiting for a person. |
| `Plan approved` | **Person** | Claude may now write code on a feature branch. |
| `In progress` | Claude | Code is being written on `feat/NN-slug` |
| `Ready to merge` | Claude | `/verify` passes and the rust-reviewer has checked it. Committed locally, never pushed. |
| `Done` | **Person** | Merged |

## Commands
| Command | What it does |
|---|---|
| `/write-specs` | Writes a spec for every backlog item that has none. No code changes. |
| `/next-feature` | Moves the first unfinished item forward by **one** stage, then stops. |
| `/verify` | Runs the full quality gate: fmt, clippy, tests. |

## Index

Items are worked on in this order. The goal of each item and the questions its spec must
settle are in [BACKLOG.md](BACKLOG.md).

| # | Item | Spec | Status |
|---|---|---|---|
| 00 | ACME harness and schema-only baseline | [00-acme-harness.md](00-acme-harness.md) | Done |
| 01 | Ontology model (TOML) and `check` | [01-ontology-model-check.md](01-ontology-model-check.md) | Done |
| 02 | `extract` via dag-agent | [02-extract.md](02-extract.md) | Done |
| 03 | `eval`: baseline, generated and reference ontologies | [03-eval.md](03-eval.md) | Done |
| 04 | `serve` over MCP | [04-serve-mcp.md](04-serve-mcp.md) | Done |
| 05 | `export` to RDF/OWL (Turtle) | [05-export-turtle.md](05-export-turtle.md) | Done |
| 06 | `diff` and a GitHub Action | [06-diff-github-action.md](06-diff-github-action.md) | Done |
| 07 | Publish 0.1 | [07-publish-0-1.md](07-publish-0-1.md) | Done |
| 17 | Release 0.1.0 | [17-release-0-1-0.md](17-release-0-1-0.md) | Done |
| 18 | Version-independent extract fixtures | [18-version-independent-fixtures.md](18-version-independent-fixtures.md) | Done |
| 19 | Release 0.1.1: the Action's checksum on Windows | [19-release-0-1-1.md](19-release-0-1-1.md) | Plan in review |
| 08 | Schema plus ontology arm | — | Not started |
| 09 | Reference arm mapped to the SQLite copy | — | Not started |
| 10 | Output-token limit | — | Not started |
| 11 | Eval cache hygiene | — | Not started |
| 12 | CI for this repository | [12-ci.md](12-ci.md) | Done |
| 13 | MCP eval arm | — | Not started |
| 14 | `check`: possible missing relationship | — | Not started |
| 15 | `search_concepts` matches codes | — | Not started |
| 16 | R2RML checked against the data | — | Not started |
