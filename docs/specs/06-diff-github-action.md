# 06 — `diff` and a GitHub Action

**Status:** In review
**Backlog item:** 06 · **Depends on:** 01 (the Action's install step also needs item 07's
releases; see Risks and Open question 1)

Sources cited below. There is no ontoform code yet, so every `path:line` points to:
- `dag-agent:` the published crate dag-agent 0.1.1, paths relative to its root. The local
  checkout `~/dag-agent` at tag `v0.1.1` has the same `src/`.
- `CLAUDE.md` and other specs in `docs/specs/` in this repository.

## What

A reviewer opening a pull request that changes `ontology.toml` sees, in one comment on the pull
request, what changed in business terms: "concept `Claim` gained attribute `reported date`",
"metric `total loss`: definition changed from `<old>` to `<new>`", "relationship `Policy → Agent`
removed", "concept `Insured` renamed from `PolicyHolder`". `ontoform diff` produces that summary
locally from two files, as text, Markdown or JSON. A composite GitHub Action at the root of this
repository fetches the base version of the ontology itself, runs `ontoform check`, fails the pull
request when the ontology is invalid, and posts the diff as a comment.

## Why

- **Problem:** the project's premise is an ontology kept "as a TOML file reviewed in pull
  requests" (`CLAUDE.md:4`). A line diff of a TOML file shows moved keys and whitespace as
  changes, and hides the one that matters — a metric whose definition changed — among them.
  Reviewers of business meaning are often not the people who read TOML diffs comfortably.
- **Who hits it:** PR reviewer, ontology author, CI pipeline.
- **Cost of not doing it:** review of ontology changes stays a line-by-line diff, which is the
  practice ontoform claims to improve on.

dag-agent has a `--diff` that "compares the responses recorded in two cache files, node by
node" (`dag-agent:src/diff.rs:1`); it compares cached LLM responses, not ontologies, so it is a
design precedent, not something to reuse.

## Decisions

Decisions for this item (2026-12-22):

- **06.1 — Inputs.** `diff` compares two files in 0.1. The Action fetches the base version of the
  ontology itself.
- **06.2 — Renames.** Only through an explicit `renamed_from` field on an entry; no guessing.
- **06.3 — Action behaviour.** The Action runs `check` and posts a diff comment.
- **06.4 — Location.** A composite `action.yml` at the repository root.
- **06.5 — Install.** The Action installs ontoform from a release binary (item 07), falling back
  to `cargo install --locked`.
- **06.6 — JSON.** `diff --format json` exists, and the Action uses it.
- **06.7 — Order.** Entry order in `ontology.toml` is not meaningful; `diff` ignores it.

## Effect on the three goals

| Goal | Effect (+ / 0 / −) | Reason |
|---|---|---|
| Reproducible | + | `diff` is a pure function of two files, with stable ordering; no LLM. The Action installs one pinned ontoform version (AC6), so the same pull request gives the same result over time. |
| Lightweight | 0 | Reuses item 01's parser; no new runtime dependency. The Action downloads one release binary (06.5); the `cargo install` fallback costs a full build in CI, which is why it is the fallback. |
| Honest numbers | 0 | Produces no numbers; the Action does not run `eval`. |

## Non-goals

- No comparison of git revisions by `diff` itself (06.1); the Action fetches the base file.
- No rename guessing (06.2).
- No merge or conflict resolution between ontology versions.
- No LLM-written summaries of changes: the summary is computed, so it is reproducible.
- No publishing of the Action to the GitHub Marketplace for 0.1.
- No support for CI systems other than GitHub Actions.

## Acceptance criteria

- [ ] AC1 — The test enumerates every variant of `diff`'s change-kind type, and each variant has a
  committed pair of fixture files that produces exactly that change and nothing else. The
  variants include at least: concept added, removed, renamed and changed (table or description);
  attribute added, removed, renamed and changed; relationship added, removed and changed; metric
  added, removed, renamed and changed; rule added, removed, renamed and changed; ontology
  metadata changed (name, base IRI). A further test changes each field of item 01's model, one
  at a time, and requires a non-empty diff for each.
  (checked by: `tests/diff.rs::each_change_kind_has_a_fixture` and
  `tests/diff.rs::every_field_change_is_reported`)
- [ ] AC2 — `renamed_from` is accepted on named entries (concepts, attributes, metrics, rules);
  relationships have no name (item 01, Decision 01.5) and are matched by `from`, `to` and join
  columns. A rename is reported only when a new entry's `renamed_from` names an entry of the old
  file that is absent from the new one; the same change without `renamed_from` is one removal and
  one addition (06.2). An entry that carries the same `renamed_from` in both files is not a
  rename. What happens when `renamed_from` names nothing in the old file is Open question 2.
  (checked by: `tests/diff.rs::renames_need_renamed_from`)
- [ ] AC3 — Reordering keys, reformatting whitespace or reordering entries in a file, with no
  change in meaning, produces an empty diff and exit code 0 (06.7).
  (checked by: `tests/diff.rs::formatting_only_is_empty`)
- [ ] AC4 — `diff` exits 0 when there are no changes and 1 when there are; it exits 2 if either
  input is missing or fails to parse. (checked by: `tests/diff.rs::exit_codes`)
- [ ] AC5 — `diff` writes text by default, and Markdown and JSON with `--format markdown` and
  `--format json`; each is byte-identical across 100 runs on the same inputs and uses LF line
  endings only; every "changed" entry carries the old and new values in all three formats; and
  the JSON output validates against a committed JSON Schema file, one object per change.
  (checked by: `tests/diff.rs::outputs_are_deterministic_and_json_schema`)
- [ ] AC6 — `action.yml` at the repository root is a composite action; it fetches the base
  version of the ontology, runs `check` and `diff --format json`, treats `diff` exit code 1 as
  success and exit code 2 as failure, and installs one pinned ontoform version: an explicit
  `version` input whose value is used both for the release download and for the fallback
  `cargo install --locked --version` (06.5). Every `uses:` in it that refers to an action outside this
  repository (including `actions/*`) is pinned to a 40-character hexadecimal commit SHA, and the
  documented example workflow's `permissions:` block is exactly `contents: read` and
  `pull-requests: write`. (checked by: `tests/action.rs::action_yml_shape_pins_and_permissions`,
  reading the YAML files)
- [ ] AC7 — On test pull requests opened by a person from a branch of the same repository: one
  whose ontology fails `check` fails the run; one that passes, after at least 2 pushes, has
  exactly 1 ontoform comment holding the latest diff. On a pull request from a fork, `check`
  still fails an invalid ontology and no comment is attempted. (checked by: those runs, linked in
  this spec)

## Constraints from CLAUDE.md

- **`check` never calls an LLM**, and neither does `diff`; the Action needs no API key.
- **Lightweight:** `diff` reuses item 01's parser and adds no runtime dependency.
- **Workflow:** Claude never pushes or opens pull requests (`CLAUDE.md:63`), so AC7's test pull
  requests are opened by a person.

## Risks and catches

- **The Action and item 07 depend on each other.** The Action installs from item 07's release
  binaries, and its fallback `cargo install --locked` needs the crate published by item 07, while
  item 07 depends on this item. Until 0.1 is released, AC7 cannot run against a real install
  (Open question 1).
- **`check` needs the DDL.** `check` validates against the DDL (item 01, Decision X2), so the
  Action must be given the DDL's path as well as the ontology's.
- **Missed renames.** A rename without `renamed_from` (06.2) shows as a removal and an addition;
  reviewers then miss that references were meant to follow.
- **Comment spam.** An Action that posts a new comment on every push floods the pull request; it
  must update one comment (AC7).
- **Forks and secrets.** Pull requests from forks get a read-only token by default, so the Action
  cannot comment there; this is documented, not worked around (AC7).

## Open questions

1. How the Action is tested and used before 0.1 is released, when neither a release binary nor
   the published crate exists (see Risks).
2. What `diff` reports when `renamed_from` names an entry that is not in the old file: an error,
   a warning plus an addition, or a plain addition.
3. The default of the Action's `version` input (the version matching the Action's ref, or no
   default).
4. (plan stage) The Action's input names (ontology path, DDL path) and how it fetches the base
   version (for example `git show` of the base commit).
5. (plan stage) How the comment's Markdown is produced from the JSON output (06.6), or whether
   the Action also calls `--format markdown`.
6. (plan stage) Whether `tests/action.rs` needs a YAML parser as a dev-dependency.

## How

_Left empty until Status is `Approved`._
