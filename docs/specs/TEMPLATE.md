# NN — Feature name

**Status:** Draft
**Backlog item:** NN · **Depends on:** none

## What

One paragraph a user of ontoform would understand: what they can do after this ships that they cannot do now.

## Why

- **Problem:** what goes wrong today. Cite the code as `path:line`.
- **Who hits it:** ontology author, PR reviewer, CI pipeline, agent over MCP, benchmark reader.
- **Cost of not doing it:** what stays unreproducible, heavy or unmeasured.

## Effect on the three goals

| Goal | Effect (+ / 0 / −) | Reason |
|---|---|---|
| Reproducible | | |
| Lightweight | | |
| Honest numbers | | |

A `−` is allowed only if the spec says how to contain it (for example, a Cargo feature that is off by default).

## Non-goals

What this feature deliberately does not do.

## Acceptance criteria

Every criterion must be checkable by a test, a benchmark or a command. No adjectives without numbers.

- [ ] AC1 — … (checked by: `tests/<file>.rs::<test>`)
- [ ] AC2 — … (checked by: …)

## Constraints from CLAUDE.md

Which Critical Rules apply and how the feature keeps them, in particular: every LLM call goes through dag-agent's `ResponseCache` (same inputs + same cache gives the same outputs), `check` never calls an LLM, and every benchmark number names its model, date, run count and cache file.

## Risks and catches

Known traps, with evidence from the code.

## Open questions

Decisions only a person can make. Claude lists them and does not decide them.

## How

_Left empty until Status is `Approved`._
