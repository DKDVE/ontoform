# 06 — `diff` and a GitHub Action

**Status:** Ready to merge
**Backlog item:** 06 · **Depends on:** 01 (not on item 07: Decision 06.8)

Sources cited below. Every `path:line` points to:
- `dag-agent:` the published crate dag-agent 0.1.1, paths relative to its root. The local
  checkout `~/dag-agent` at tag `v0.1.1` has the same `src/`.
- `CLAUDE.md` and other specs in `docs/specs/` in this repository.

## What

A reviewer opening a pull request that changes `ontology.toml` sees, in one comment on the pull
request, what changed in business terms: "concept `Claim` gained attribute `reported date`",
"metric `total loss`: definition changed from `<old>` to `<new>`", "relationship `policy_agent` (`Policy → Agent`)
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
  to `cargo install --locked`. Replaced by 06.8 on 2026-12-22.
- **06.6 — JSON.** `diff --format json` exists, and the Action uses it.
- **06.7 — Order.** Entry order in `ontology.toml` is not meaningful; `diff` ignores it.

Further decisions for this item (2026-12-22, second round):

- **06.8 — Install, without item 07.** In 0.1 the Action installs ontoform with
  `cargo install --locked ontoform --version <version>`, and its own CI tests it from the
  checked-out source (`--path .`). This item no longer depends on item 07; item 07 adds a
  prebuilt-binary download to the Action as an optimisation (Decision 07.7).
- **06.9 — Unknown `renamed_from`.** A `renamed_from` that names no entry in the old file is an
  error: `diff` exits with code 2, and the Action fails with that message.
- **06.10 — Version default.** The Action's `version` input defaults to the ontoform version
  matching the Action's own release tag, so pinning the Action pins the tool.

Further decisions for this item (2026-12-22, third round):

- **06.11 — Refs that are not release tags.** When the Action is used at a ref that is not a
  release tag, `version` is required; if it is missing, the Action fails with a message saying
  so.
- **06.12 — Stale `renamed_from`.** This refines 06.9. In `diff`, if the base file has neither the
  entry's `renamed_from` name nor its current name, that is an error (exit 2). If the base file
  already has the entry under its current name (the rename was merged earlier), the
  `renamed_from` is stale: `diff` ignores it with a note, never an error.

Further decisions for this item (2026-12-22, fourth round):

- **06.13 — Stale `renamed_from` exit code.** A stale `renamed_from` alone does not change the
  exit code: `diff` exits 0 when nothing else changed.
- **06.14 — Both names in the base.** If the base file has both the `renamed_from` name and the
  entry's current name, the `renamed_from` is stale (06.12): no rename is reported, and the old
  entry is reported removed if the new file no longer has it.
- **06.15 — Copied entry.** If the new file keeps entry A and adds B with `renamed_from = "A"`
  (the base has A and not B), B is a plain addition, with a note that `renamed_from` was ignored
  because A still exists; never an error.
- **06.16 — Action inputs.** Kebab-case: `version`, `ontology` (path), `base-ref`,
  `deny-warnings` (default `false`) and `comment` (default `true`).

Further decision for this item (2026-12-22, fifth round):

- **06.17 — DDL input.** The Action has a sixth input, `ddl`, the path of the DDL that `check`
  validates against.
- **06.18 — Input defaults.** `ontology` defaults to `ontology.toml`. `base-ref` defaults to the
  pull request's base branch and is required outside a pull request; if it is missing there, the
  Action fails with a message saying so. `ddl` is required and has no default.

Further decision for this item (2026-12-22, sixth round: code values, after item 01's Decision
01.18):

- **06.19 — Values in the diff.** `diff` reports each change to an attribute's `values` as its own
  change: a value added, a value removed, or a value whose meaning changed (with the old and new
  meaning). Values are matched by code; a changed code is one removal and one addition, as with an
  entry renamed without `renamed_from` (06.2), and their order in the file is not meaningful
  (06.7). A renamed attribute (06.2) is matched to its old entry, so its values are compared with
  the old ones.

Note (2026-12-23): relationships now have names. Item 01's plan decision P4 gives every
relationship a required `name`, unique among relationships (item 01, Decision 01.5 as refined by
P3 and P4), because two relationships can link the same pair of concepts. AC2's "relationships
have no name ... and are matched by `from`, `to` and join columns" predates P4. Whether
relationships are now matched by name is a decision for the person, raised in item 01's plan
(Questions for the person), not one for item 06's plan stage. Relationships also accept
`renamed_from` (item 01, AC11). Resolved 2026-12-23 by 06.20 (item 01, plan decisions P5 and P6).

Further decision for this item (2026-12-23, seventh round: relationship names, after item 01's
plan decisions P4 to P6):

- **06.20 — Relationships are matched by name.** `diff` matches a relationship in the two files
  by its `name`, not by `from`, `to` and join columns, and renames go through `renamed_from`
  exactly as for the other named entries (06.2, 06.9, 06.12 to 06.15). A relationship whose
  `from`, `to`, `cardinality`, `join` or `description` differs under the same name is
  "relationship changed" (except a `from` or `to` that only follows a concept rename, 06.22);
  a new name without `renamed_from` is one removal and one addition.
  Reason: two relationships can link the same pair of concepts, for example a holder role and an
  agent role between the same concepts (item 01, P4), so `(from, to)` plus join columns is not
  an identity, and two such relationships without `join` could not be told apart at all.

Further decisions for this item (2026-12-23, eighth round: matching scope, rename references and
list order; the person accepted the proposals of Open questions 6, 7 and 8, adding a condition
to 7):

- **06.21 — Matching per kind.** An entry is matched, and its `renamed_from` resolved, only
  against entries of the same kind in the old file: concepts against concepts, relationships
  against relationships, metrics against metrics, rules against rules, and an attribute against
  the attributes of its own concept (or of the concept that concept was renamed from).
  `renamed_from` cannot cross kinds or concepts: a `renamed_from` that names only an entry of
  another kind is a name the old file does not have (exit 2 under 06.12 if the current name is
  absent too), and an attribute moved to another concept is one removal and one addition (without
  `renamed_from`; with one, 06.24). Resolves Open question 6. A `renamed_from` on a moved attribute is settled by 06.24.
- **06.22 — References that follow a rename.** A reference is a relationship's `from` or `to`,
  a metric's `concept`, or an entry of a metric's `grain`. When an entry is renamed in this diff
  (06.2), a reference whose old value is the entry's old name and whose new value is its new
  name is not reported as a change. A reference that changes to anything other than that new
  name is still reported, as a change of the entry that holds it, with the old and new values.
  Any other change to that entry is reported as usual. Resolves Open question 7.
- **06.23 — Order inside lists.** The pairs of a relationship's `join` and the entries of a
  metric's `grain` are sets: reordering them is not a change. A concept's `key` keeps its order,
  because item 05 builds R2RML subject IRIs from the key columns in order (item 05, Decision
  05.7), so reordering `key` is "concept changed". Resolves Open question 8.

Further decision for this item (2026-12-23, ninth round):

- **06.24 — `renamed_from` across concepts.** A `renamed_from` on an attribute is resolved only
  against the old attributes of its own concept (or of the concept that concept was renamed
  from, 06.21). If neither the `renamed_from` name nor the attribute's current name is there,
  `diff` exits 2 under 06.12, even when another concept of the old file has an attribute with
  that name. So `renamed_from` follows one rule for every kind, and a mistaken one is caught
  rather than ignored. Resolves Open question 9 (option a).

## Effect on the three goals

| Goal | Effect (+ / 0 / −) | Reason |
|---|---|---|
| Reproducible | + | `diff` is a pure function of two files, with stable ordering; no LLM. The Action installs one pinned ontoform version (AC6), so the same pull request gives the same result over time. |
| Lightweight | − | Reuses item 01's parser; no new runtime dependency for `diff`. But the Action builds ontoform from source with `cargo install` on every run (06.8), which costs CI minutes. Containment: item 07 adds a prebuilt-binary download (Decision 07.7); whether the install also uses `--no-default-features`, since the Action needs only `check` and `diff`, is Open question 2 (plan stage). |
| Honest numbers | 0 | Produces no numbers; the Action does not run `eval`. |

## Non-goals

- No comparison of git revisions by `diff` itself (06.1); the Action fetches the base file.
- No rename guessing (06.2).
- No merge or conflict resolution between ontology versions.
- No LLM-written summaries of changes: the summary is computed, so it is reproducible.
- No publishing of the Action to the GitHub Marketplace for 0.1.
- No support for CI systems other than GitHub Actions.

## Acceptance criteria

- [x] AC1 — The test enumerates every variant of `diff`'s change-kind type, and each variant has a
  committed pair of fixture files that produces exactly that change and nothing else. The variants
  include at least: concept added, removed, renamed and changed (table, key or description); attribute
  added, removed, renamed and changed; relationship added, removed, renamed and changed (`from`,
  `to`, `cardinality`, `join` or description, 06.20); metric added,
  removed, renamed and changed; rule added, removed, renamed and changed; ontology metadata
  changed (name, base IRI, description); attribute value added, removed and meaning changed (06.19). A further
  test changes each field of item 01's model, one at a time, and requires a non-empty diff for
  each, except `renamed_from`, which is not a change in itself and is covered by AC2 (a stale
  `renamed_from` gives an empty diff, 06.13). One more fixture pair renames an attribute with `renamed_from` and changes one value's
  meaning; its diff is exactly two changes, "attribute renamed" and "value meaning changed" with
  the old and new meaning, and no attribute or value removed or added (06.2, 06.19). The
  concept-renamed fixture includes a relationship and a metric that name the concept, and its
  diff is still exactly the one "concept renamed" (06.22).
  (checked by: `tests/diff.rs::each_change_kind_has_a_fixture`,
  `tests/diff.rs::every_field_change_is_reported` and
  `tests/diff.rs::renamed_attribute_values_compared`)
- [x] AC2 — `renamed_from` is accepted on every named entry (concepts, attributes,
  relationships, metrics, rules), and every named entry is matched by its name within its kind
  (06.21), relationships included (06.20; item 01, plan decisions P4 and P5). A rename is reported only when a new entry's `renamed_from` names an entry of the old
  file that is absent from the new one, and the old file has no entry under the new entry's
  current name; the same change without `renamed_from` is one removal and
  one addition (06.2). If the old file has neither the `renamed_from` name nor the entry's
  current name, `diff` exits 2 (06.12, AC4). If the old file already has the entry under its
  current name, the `renamed_from` is stale: `diff` prints a note naming the entry, reports no
  rename, and exits as if the field were absent (0 when nothing else changed). Fixtures cover a
  rename, an unknown name, a stale `renamed_from` (exit 0 when nothing else changed, 06.13), an
  old file holding both the `renamed_from` name and the current name (stale: no rename, the old
  entry is reported removed, 06.14), and a copied entry, where the new file keeps A and adds B
  with `renamed_from = "A"` (B is a plain addition with a note that `renamed_from` was ignored
  because A still exists; never exit 2, 06.15). Each of these fixtures exists once for a
  concept and once for a relationship (06.20).
  (checked by: `tests/diff.rs::renames_need_renamed_from`)
- [x] AC3 — Reordering the fields within a TOML table, reformatting whitespace or reordering entries in a file, with no
  change in meaning, produces an empty diff and exit code 0 (06.7); so does reordering the pairs
  of a relationship's `join` or the entries of a metric's `grain` (06.23). Reordering the
  columns of a concept's `key` gives exactly one change, "concept changed", with the old and
  new `key` (06.23).
  (checked by: `tests/diff.rs::formatting_only_is_empty` and
  `tests/diff.rs::key_order_is_a_change`)
- [x] AC4 — `diff` exits 0 when there are no changes and 1 when there are; it exits 2 if either
  input is missing or fails to parse, or if an entry's `renamed_from` names nothing in the old
  file and the old file has no entry under its current name either, with an error message naming
  that entry (06.12). It also exits 2 if two new entries of one kind, or two attributes of one
  concept, have the same `renamed_from` naming an old entry (plan decision P5), or if either file
  uses a name twice within one kind, or an attribute name twice within one concept (P6), with a
  message naming them (decided by the person, 2026-12-26). Names are looked up within the
  entry's kind and, for an attribute, within its concept (06.21, 06.24). A stale `renamed_from` never makes it exit 2. A file that declares
  a format other than 1 counts as failing to parse (decided by the person, 2026-12-26).
  (checked by: `tests/diff.rs::exit_codes`)
- [x] AC5 — `diff` writes text by default, and Markdown and JSON with `--format markdown` and
  `--format json`; each is byte-identical across 100 runs on the same inputs and uses LF line
  endings only; every "changed" entry carries the old and new values in all three formats; and
  the JSON output validates against a committed JSON Schema file, one object per change.
  (checked by: `tests/diff.rs::outputs_are_deterministic_and_json_schema`)
- [x] AC6 — `action.yml` at the repository root is a composite action whose inputs are exactly
  `version`, `ontology`, `ddl`, `base-ref`, `deny-warnings` (default `false`) and `comment`
  (default `true`) (06.16, 06.17); `ontology` defaults to `ontology.toml`, `base-ref` to the pull
  request's base branch, and `ddl` is required with no default (06.18). Outside a pull request, a
  missing `base-ref` fails the Action with a message saying `base-ref` is required. `check` runs
  with the `ddl` path; `deny-warnings: true` passes
  `--deny-warnings` to `check`, and `comment: false` posts no comment. It fetches the version of the ontology
  at `base-ref`, runs `check` and `diff --format json`, treats `diff` exit code 1 as
  success and exit code 2 as failure, showing `diff`'s error message in the failed run, and
  installs one pinned ontoform version with `cargo install --locked ontoform --version
  <version>` (06.8), except in the repository's own CI, which installs from the checked-out
  source by a mechanism the plan names (Open question 3); `<version>` is the `version` input,
  defaulting to the version matching the Action's own release tag (06.10); at a ref that is not
  a release tag and with no `version` given, the Action fails with a message saying that
  `version` is required (06.11). Every `uses:` in it that refers to an action outside this
  repository (including `actions/*`) is pinned to a 40-character hexadecimal commit SHA, and the
  documented example workflow's `permissions:` block is exactly `contents: read` and
  `pull-requests: write`. (checked by: `tests/action.rs::action_yml_shape_pins_and_permissions`,
  reading the YAML files)
- [x] AC7 — The repository's own CI runs the Action with ontoform installed from the checked-out
  source (`--path .`, 06.8). On test pull requests opened by a person from a branch of the same
  repository: one
  whose ontology fails `check` fails the run; one that passes, after at least 2 pushes, has
  exactly 1 ontoform comment holding the latest diff. On a pull request from a fork, `check`
  still fails an invalid ontology and no comment is attempted. (checked by: those runs, linked in
  this spec)
- [x] AC8 — Relationships are matched by name (06.20): a fixture pair holding two relationships
  between the same two concepts, one of which is abstract so neither needs `join` (item 01, P3),
  that changes the cardinality of one of them gives exactly one change, "relationship changed",
  naming that relationship.
  (checked by: `tests/diff.rs::relationships_matched_by_name`)
- [x] AC9 — Matching is per kind (06.21). A new relationship `claim_link` with
  `renamed_from = "claim"`, where the old file has a concept `claim` and no relationship named
  `claim` or `claim_link`, makes `diff` exit 2 with a message naming `claim_link`. A metric with
  `renamed_from` naming only a concept, and whose current name is not a metric in the old file,
  exits 2 with a message naming the metric. An attribute moved from one concept to another,
  keeping its name and with no `renamed_from`, gives exactly one "attribute removed" on the old
  concept and one "attribute added" on the new. An attribute `status` of concept `claim` that
  becomes attribute `state` of concept `policy` with `renamed_from = "status"`, where the old
  `policy` has neither `status` nor `state`, makes `diff` exit 2 with a message naming `state`
  (06.24).
  (checked by: `tests/diff.rs::matching_is_per_kind`)
- [x] AC10 — References follow renames (06.22). Renaming a concept that one relationship's
  `from`, another's `to` and a metric's `concept` name, all updated to the new name, gives
  exactly one change, "concept renamed". Renaming an attribute named in a metric's `grain`,
  updated to the new name, gives exactly "attribute renamed". In the same concept rename, a
  relationship whose `to` changes from the old name to a different concept (not the new name)
  gives exactly two changes: "concept renamed" and "relationship changed" with the old and new
  `to`. In the same attribute rename, a metric whose `grain` entry changes from the old name to
  a different attribute gives exactly "attribute renamed" and "metric changed" with the old and
  new `grain`.
  (checked by: `tests/diff.rs::references_follow_renames`)

## Constraints from CLAUDE.md

- **`check` never calls an LLM**, and neither does `diff`; the Action needs no API key.
- **Lightweight:** `diff` reuses item 01's parser and adds no runtime dependency; the Action's
  cost is the per-run `cargo install` build (see the Lightweight row).
- **Workflow:** Claude never pushes or opens pull requests (`CLAUDE.md:64`), so AC7's test pull
  requests are opened by a person.

## Risks and catches

- **Nothing to install before 0.1 is on crates.io.** `cargo install ontoform --version` needs the
  published crate, so users can run the Action only after item 07 publishes 0.1. Until then the
  Action is tested from the checked-out source (06.8, AC7).
- **Stale `renamed_from` fields pile up.** After a rename is merged, its `renamed_from` stays in
  the file and every later diff notes it as stale (06.12); it never fails a run, but authors may
  want to remove it.
- **A full build on every run.** `cargo install` compiles ontoform and its dependencies each time
  the Action runs, until item 07 adds the prebuilt download (see the Lightweight row).
- **`check` needs the DDL.** `check` validates against the DDL (item 01, Decision X2) and refuses
  to run without one (item 01 AC3), so the Action passes it the `ddl` input (06.17).
- **Missed renames.** A rename without `renamed_from` (06.2) shows as a removal and an addition;
  reviewers then miss that references were meant to follow. Since 06.20 this includes
  relationships: renaming one without `renamed_from` is a removal and an addition.
- **Moved attributes.** Moving an attribute to another concept always shows as a removal and an
  addition (06.21); reviewers may read it as a loss.
- **Comment spam.** An Action that posts a new comment on every push floods the pull request; it
  must update one comment (AC7).
- **Forks and secrets.** Pull requests from forks get a read-only token by default, so the Action
  cannot comment there; this is documented, not worked around (AC7).

## Open questions

1. (plan stage) How the Action fetches the base version of the ontology at `base-ref` (for example
   `git show`).
2. (plan stage) Whether the Action installs with `--no-default-features`, since it needs only
   `check` and `diff` (see the Lightweight row), and whether it caches the build.
3. (plan stage) How the repository's own CI makes the Action use ontoform built from the
   checked-out source (06.8): an input such as `path`, or skipping the install when `ontoform` is
   already on `PATH`; and how the `version` default is derived from the Action's ref (06.10).
4. (plan stage) How the comment's Markdown is produced from the JSON output (06.6), or whether
   the Action also calls `--format markdown`.
5. (plan stage) Whether `tests/action.rs` needs a YAML parser as a dev-dependency.
6. Resolved 2026-12-23 by 06.21 (proposal accepted). Which entries a name is matched against (raised 2026-12-23 by the spec review; not plan
   stage, as it decides exit codes, AC2 and AC4). Item 01 gives relationships their own name
   namespace, while concepts, metrics and rules share one (item 01, P4), so a relationship may
   carry the same name as a concept. 06.12 to 06.15 look up "the entry's current name" and "the
   `renamed_from` name" in the old file without saying among which entries. Example: a new
   relationship `claim_link` with `renamed_from = "claim"`, where the old file has a concept
   `claim` and no relationship `claim`: a rename under one reading, exit 2 under the other.
   Proposal: an entry is matched, and its `renamed_from` resolved, only against entries of the
   same kind in the old file: relationships against relationships, concepts against concepts,
   metrics against metrics, rules against rules, and an attribute against the attributes of its
   concept (or of the concept that concept was renamed from); `renamed_from` cannot cross
   concepts, so an attribute moved to another concept is one removal and one addition. The
   example then exits 2, and AC2 gains that fixture.
7. Resolved 2026-12-23 by 06.22 (proposal accepted, with the condition that a reference
   changed to anything other than the new name is still reported). Whether a reference that
   only follows a rename is a change (raised 2026-12-23 by the spec
   review; not plan stage, as it decides what `diff` reports and AC1's "exactly that change"
   for the concept-renamed fixture). When concept `policy` is renamed to `contract` with
   `renamed_from`, every relationship's `from`/`to` and every metric's `concept` naming it must
   change too; under 06.20 as written each would also be reported as changed. Proposal: a
   reference whose old value is the old name of an entry renamed in this diff, and whose new
   value is that entry's new name, is not reported as a change; any other change to the entry is.
   The concept-renamed fixture of AC1 then includes one relationship and one metric that name
   the concept, and the diff is exactly the one "concept renamed".
8. Resolved 2026-12-23 by 06.23 (proposal accepted). Whether the order of items inside a list
   field is meaningful (raised 2026-12-23 by the spec
   review; not plan stage, as it decides AC3's "formatting only" case). 06.7 makes entry order
   not meaningful but says nothing about the pairs of a relationship's `join`, a concept's `key`
   or a metric's `grain`. Proposal: `join` and `grain` are sets (reordering is not a change);
   `key` keeps its order, because item 05 builds R2RML subject IRIs from the key columns in
   order (item 05, Decision 05.7), so reordering it is "concept changed".
9. Resolved 2026-12-23 by 06.24 (option a, the proposal). What a `renamed_from` on a moved
   attribute does (raised 2026-12-23 by the spec review; not
   plan stage, as it decides an exit code, AC4 and AC9). Example: attribute `status` of concept
   `claim` in the old file becomes attribute `state` of concept `policy` in the new one, with
   `renamed_from = "status"`. Under 06.21 the field is resolved only against `policy`'s old
   attributes, which have neither `status` nor `state`. (a) Exit 2, as 06.12 says for a name the
   old file does not have, and as 06.21 says for a `renamed_from` that crosses kinds. (b) No
   exit 2: the field is ignored with a note, as in 06.15, the diff is one removal and one
   addition, and 06.21 and AC4 state this exception to 06.12. Proposal: (a), so that
   `renamed_from` follows one rule everywhere and a mistaken one is caught rather than ignored;
   AC9 then gains this fixture with exit 2.
10. Answered 2026-12-26 by item 12, Decision 12.8: the file grants only `contents: read` and
    `pull-requests: write`. (plan stage) Added 2026-12-26 by the person, from item 12 (Decision 12.8): the repository's
    own CI job of AC7 goes in a workflow file of its own, separate from item 12's gate workflow,
    whose `permissions:` is `contents: read` and `pull-requests: write` (12.8). The plan names that file and checks
    whether the job's checkout and the fetch of the ontology at `base-ref` work with that
    permission alone; if they need more, such as `contents: read`, which AC6's example workflow
    already grants alongside `pull-requests: write`, the plan says so for the person to decide.
11. (plan stage) Added 2026-12-26 by the person, from item 12's plan: item 06's own workflow
    file (12.8) pins every action by its full commit SHA with the version in a comment, as item
    12's AC2 requires for the gate workflow, and item 06's tests check it in that file, as
    `tests/ci.rs::actions_pinned_and_dependabot` does for `.github/workflows/ci.yml`. The plan
    names the file and the test.

## How

Plan written 2026-12-26. `path:line` citations are to `main` at `9abf9b9` (item 05 merged).
Facts about the boon crate come from its crates.io record and manifest (`cargo info boon`, read
2026-12-26: version 0.6.1, MIT OR Apache-2.0); facts about GitHub Actions (the `github.action_ref`
context of composite actions, `actions/cache/restore` and `actions/cache/save`, the 65,536-character
limit of an issue comment, the `gh` CLI and `jq` on GitHub-hosted runners) come from GitHub's
documentation; they have no `path:line`.

### Answers to the plan-stage questions

1. **Fetching the base version (Open question 1).** The Action reads the ontology at `base-ref`
   through the REST contents endpoint with the raw media type:
   `gh api -H "Accept: application/vnd.github.raw" "repos/$GITHUB_REPOSITORY/contents/<path>?ref=<base-ref>"`,
   authenticated by the job's `github.token`. Each segment of `<path>` and the ref are
   percent-encoded (`jq -rn --arg s … '$s|@uri'` per segment, `/` kept between segments), so a
   path with a space, `?`, `#` or `%` still names the file; `action_scripts_behave` covers a
   path with a space. It needs only `contents: read`, works whatever the
   checkout's `fetch-depth` or `persist-credentials` (item 12 sets the latter to `false`,
   `.github/workflows/ci.yml:25`), and works on a pull request from a fork. A 404 means the file
   does not exist at `base-ref` (a pull request that adds the ontology); the Action then diffs
   against an empty file, so every entry shows as added (P10). Any other failure fails the run
   with `gh`'s message.
2. **Install flags and cache (Open question 2).** The Action installs with
   `cargo install --locked ontoform --version <version> --no-default-features`: `check` and
   `diff` are both in the build without features (P1), which item 05 measured at 60.3 s for a
   clean release build against 221.3 s for the default build
   (`docs/specs/05-export-turtle.md:650-651`: one clean release build each, 2026-12-26, at
   `1d8b5ec`, on a development machine, model and cache none; item 05 notes that both ran while
   other builds were compiling, so the times are high by an unknown amount,
   `docs/specs/05-export-turtle.md:656-657`; they are not timings on a GitHub runner). The flag
   rests on P1 (`check` and `diff` need no feature); the times only show the default build is the
   slower one. The
   installed binary is cached with `actions/cache/restore` and `actions/cache/save`, key
   `ontoform-<version>-nodefault-<runner.os>-<runner.arch>`, so only the first run of a version
   on a runner type builds. Both sub-actions are pinned by SHA (AC6).
3. **Using the checked-out source in this repository's CI (Open question 3).** No extra input
   (AC6 fixes the six). Rule: if `ontoform --version` on `PATH` prints exactly
   `ontoform <version>`, the Action uses that binary and skips both the cache and the install.
   This repository's workflow (P12) runs `cargo install --locked --path . --no-default-features`
   first and passes `version` read from `Cargo.toml`, so the Action uses the freshly built binary.
   The cache is never restored over it, because the `PATH` check comes first. **`version`
   default (06.10, 06.11):** when `version` is empty, the Action reads `github.action_ref`; if
   it matches `v<major>.<minor>.<patch>` (with an optional `-<pre-release>`), `version` is that
   without the `v`. Otherwise the Action fails with ``ontoform: the `version` input is required
   when the Action is not used at a release tag (it was used at `<ref>`)``. A pin by commit SHA,
   which item 12 recommends for actions (12.2), is not a release tag, so it needs `version`; the
   README's example says so (Plan risks).
4. **Markdown for the comment (Open question 4).** The Action runs `diff` twice on the same two
   files: `--format json` into `$RUNNER_TEMP/ontoform-diff.json`, whose exit code decides
   success (0 or 1) or failure (2) and which is exposed as the Action output `diff-json` (the
   file's path) for later steps (06.6); and `--format markdown` for the comment body. No JSON is
   turned into Markdown in shell: one renderer, in Rust, tested. `diff` is a pure function of the
   two files (Cache and determinism), so the two runs agree.
5. **YAML parser (Open question 5).** None. `tests/action.rs` reads `action.yml` and the
   workflow files as text with line checks, as item 12 does (`tests/ci.rs:47`, `:75`, `:82`), on
   files this repository writes; each check has a test that it rejects a broken variant (item
   12's P3). The shared helpers move from `tests/ci.rs` into `tests/workflow_text/mod.rs` (P13).
   The Action's shell logic lives in scripts that tests run (P11), so behaviour is tested by
   running it, not by reading YAML.
10. **Permissions of this repository's workflow (Open question 10, already answered by 12.8).**
    `.github/workflows/ontology-diff.yml` grants exactly `contents: read` and
    `pull-requests: write`. Checkout and the base fetch (Answer 1) need only `contents: read`;
    posting and editing the comment through the issue-comments endpoint of a pull request needs
    `pull-requests: write`. Nothing more is needed; AC7's runs confirm it.
11. **Pins in this repository's workflow (Open question 11).** Every `uses:` of
    `.github/workflows/ontology-diff.yml` except `./` (this repository's own Action) is pinned
    by its full SHA with the version in a comment, checked by
    `tests/action.rs::own_workflow_pinned`, with `is_pinned` shared with `tests/ci.rs` (P13).

### Plan decisions

P1 to P4 and P7 to P18 change no acceptance criterion; P10's `base-ref` default is the reading
of 06.18 and AC6 that the person accepted (Decisions of the person, second round). P5 and P6 add
exit-2 cases; the person accepted both and changed AC4 to list them (2026-12-26). P15 to P18 are
the person's decisions of 2026-12-26.

- **P1 — Module and build.** `diff` is a new library module `src/diff/` with no Cargo feature,
  like `check` and `export`, so it is in the `--no-default-features` build the Action installs
  (Answer 2). It uses only the standard library and the ontology model; JSON is written by hand,
  since `serde_json` is optional and enabled only by the `extract`, `eval` and `mcp` features
  (`Cargo.toml:31`, `:68`, `:80`, `:83`). The JSON string escaper of `check` (`src/check/render.rs:44`) moves to a
  shared `pub(crate)` function so both use one escaping rule.
- **P2 — Change kinds.** `ChangeKind` is a fieldless enum with 24 variants and an `ALL` const,
  so AC1's test can enumerate it: `{Concept, Attribute, Relationship, Metric, Rule}{Added,
  Removed, Renamed, Changed}`, `OntologyChanged`, `ValueAdded`, `ValueRemoved`,
  `ValueMeaningChanged`. Its kebab-case name (`concept-renamed`, `value-meaning-changed`) is the
  JSON `change` field. A rename and a field change of the same entry are two changes, "renamed"
  then "changed" (AC1's renamed-attribute fixture expects "attribute renamed" plus a value
  change, not one merged change).
- **P3 — Fields compared.** Positions (`Located::pos`, entry `pos`) are never compared (AC3). Per
  kind, in this order: ontology `format`, `name`, `base_iri`, `description`
  (`src/ontology/model.rs:38-44`; `format` is only absent or `1` in a readable file, and AC1
  requires a change for every field); concept `table`, `key`, `description`; attribute
  `column`, `description`, then `values` per code (06.19); relationship `from`, `to`,
  `cardinality`, `join`, `description`; metric `concept`, `aggregation`, `measure`, `filter`,
  `grain`, `description`; rule `statement`, `predicate`, `description`. `name` is the match key
  and `renamed_from` is never compared (06.13). Cardinality and aggregation are compared as
  written (`src/ontology/model.rs:110`, `:138`), so an invalid one is still diffed. `join` and
  `grain` are compared as sets of distinct items (06.23; `grain = ["a", "a"]` equals
  `["a"]`, as in item 05's P9); `key` as a list (06.23). An attribute whose `values` is
  malformed on either side (`src/ontology/model.rs:97`) gets no per-code changes; its `values`
  field is compared whole and reported in "attribute changed" with the reason for the malformed
  side. Absent `values` compares as no codes, so adding `values` to an attribute is one "value
  added" per code.
- **P4 — Matching, one rule for every kind (06.2, 06.12 to 06.15, 06.20, 06.21, 06.24).** For
  each kind (and for attributes, for each matched pair of concepts), with old names `O` and new
  entries `N`:
  1. A new entry whose name is in `O` is matched to that old entry. If it has a `renamed_from`,
     that field is stale: note `` <kind> `<name>`: `renamed_from = "<x>"` is stale, the old file
     already has `<name>` `` (06.12, 06.14).
  2. Else, if its `renamed_from` is in `O`: if the new file also has an entry of that kind
     named `renamed_from`, the entry is a plain addition with the note `` <kind> `<name>`:
     `renamed_from = "<x>"` ignored, `<x>` still exists `` (06.15); otherwise it is renamed from
     that old entry.
  3. Else, if it has a `renamed_from`, that is an error (exit 2): `` <kind> `<name>`:
     `renamed_from = "<x>"` names no <kind> of the old file, which has no <kind> `<name>`
     either `` (06.12, AC4). An attribute's message also names its concept (06.24).
  4. Else it is added. Old entries matched by nothing are removed.
  The attributes of a renamed concept are matched against the old concept's attributes (06.21).
  An attribute with `renamed_from` in an added concept has no old attributes to match, so step 3
  applies (06.24's rule, applied the same way). All errors are collected, sorted and printed
  together on stderr; stdout is then empty.
- **P5 — Two entries renamed from one (accepted by the person, 2026-12-26).** If two new entries of one kind (or
  two attributes of one concept) would both be renamed from the same old entry under P4 step 2,
  `diff` exits 2: `` <kind>s `<a>` and `<b>` both have `renamed_from = "<x>"` ``. 06.2 to 06.15
  do not say which one wins; guessing contradicts 06.2. This adds an exit-2 case to AC4.
- **P6 — Duplicate names and unreadable formats (accepted by the person, 2026-12-26).** Matching by name needs
  names that are unique within a kind (and attributes within a concept). `check` reports a
  duplicate as an error (`duplicate-name`, `src/check/free.rs:159`), but `diff` does not run
  `check`. A duplicate name within a kind in either file makes `diff` exit 2 with
  `` <file>: <kind> name `<name>` is used more than once; run `ontoform check` ``. A concept and a
  metric sharing a name do not conflict for `diff` (06.21). A file of another format
  (`Parsed::Unsupported`, `src/ontology/model.rs:26`) also exits 2, as AC4's "fails to parse".
  The duplicate case adds an exit-2 case to AC4.
- **P7 — References that follow a rename (06.22).** A relationship's `from` and `to` and a
  metric's `concept` are compared after mapping the old value through this diff's concept
  renames (old name to new name); a metric's `grain` after mapping its old items through the
  attribute renames of the concept the old metric names. The reported old value is always what
  the old file wrote (AC10: "with the old and new `to`"). A reference that keeps an old name
  which this diff renames (concept `A` renamed to `B`, a relationship's `to` still `"A"`) is
  reported as that entry changed, with field `to`, old `"A"`, new `"A"` and the text
  `` still names `A`, renamed to `B` `` in all three formats; such a file fails `check` anyway,
  since `A` no longer exists. Unit-tested.
- **P8 — Added and removed entries.** An added or removed concept is one change; its attributes
  and their values are not listed again. An added or removed attribute is one change; its
  values are not listed. Renamed and changed entries list everything below them.
- **P9 — Output.** Nothing on stdout when there is no change, in every format (exit 0); notes
  and errors go to stderr as `note: …` and `error: …` lines in every format, so stdout holds
  only changes. Order is fixed: ontology metadata, then concepts by name with each concept's own
  changes before its attributes' (by name) and each attribute's before its values' (by code),
  then relationships, metrics and rules by name; within one entry, renamed before changed. The
  name used is the new one when the entry exists in the new file, else the old one; names
  compare as bytes. LF only, one final newline. The three formats:
  - **text** (default): one line per change, `` concept `claim` renamed from `claims` ``,
    `` attribute `status` of concept `claim` added ``, and for "changed" one indented line per
    field, `  key: ["A", "B"] -> ["B", "A"]`, with strings in TOML basic-string form
    (one line, `"` and `\` escaped, control characters as `\n`, `\t`, `\uXXXX`) and an absent
    value as `(none)`.
  - **markdown**: a first line `**<n> change(s) to the ontology**`, a blank line, then one list
    item per change in the same words, nested items for the fields of a "changed" entry. Every
    name, value and code is a CommonMark code span with a backtick fence longer than any run of
    backticks it contains, a space of padding on each side when the text starts or ends with a
    backtick or a space (CommonMark strips one such space from each side, so the text renders
    as written), and newlines turned into spaces, so nothing from the file is rendered
    as Markdown or HTML, and an `@name` in a description never notifies anyone.
  - **json**: JSON Lines, one object per change, keys in this order: `change` (P2), `name` (the
    entry's name, the code for a value change, absent for `ontology-changed`), `concept` (attributes and values),
    `attribute` (values), `old_name` (renamed), `fields` (changed: an array of `{"field", "old",
    "new"}`, plus an optional `"note"` string, present only for P7's reference that keeps an old
    name; a value whose meaning changed has one field `meaning`; a value added or removed
    also has one field `meaning`, with `old` or `new` `null`, so the reviewer sees what the code
    means). Old and new values are
    `null` (absent), a string, an array of strings (`key`, `grain`), an array of
    `{"from", "to"}` (`join`) or an object of code to meaning (`values`, P3). The schema is
    `docs/diff.schema.json` (JSON Schema draft 2020-12), describing one line.
- **P10 — The Action's steps (`action.yml`, composite, `shell: bash` everywhere).** Inputs and
  every value from the event reach the scripts through `env:`, never through `${{ }}` inside a
  `run:` (P17), so none can inject shell. In order:
  1. **Resolve** (`action/resolve.sh`): `version` (Answer 3; it must match
     `^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$`, else fail); `base-ref` (in `action.yml`, literally
     `default: ${{ github.event.pull_request.base.sha }}`: the commit of the pull request's base
     branch that the event names. This is the plan's reading of 06.18's "the pull request's base
     branch": the commit, not the branch name, matches the merge commit the checkout holds, and a
     re-run compares against the same base; empty outside a pull
     request, where the Action fails with ``ontoform: the `base-ref` input is required outside a
     pull request``, 06.18); whether an `ontoform` of that version is already on `PATH`.
  2. **Install**, skipped when step 1 found the binary: `actions/cache/restore`, then
     `cargo install` (Answer 2) on a miss, then `actions/cache/save`.
  3. **Run** (`action/run.sh`): `ontoform check <ontology> --ddl <ddl>` (plus `--deny-warnings`
     when that input is `true`), its output in the log; the base file fetched (Answer 1) into
     `$RUNNER_TEMP`; `ontoform diff <base> <ontology> --format json` and `--format markdown`;
     the text form also printed to the log. If `diff` exits 2, its stderr is printed in
     the log and the step fails with a one-line `::error::` (below; AC6). If `comment` is `true`, the event is a pull
     request, and its head repository is this repository, the Markdown is posted (below);
     otherwise no comment is attempted and a `::notice::` says why. The diff goes to the job summary
     on every run, and on a fork instead of a comment (P15). The step then fails if `check` failed or `diff` exited 2,
     and otherwise succeeds, so a reviewer gets the diff and the failure together.
  The comment's body is a hidden marker `<!-- ontoform-diff: <ontology path> -->`, a line saying
  whether `check` passed, and the Markdown, or "No changes to the ontology." when `diff` printed
  nothing. Bodies over 60,000 bytes are cut at a line boundary with a line saying the full diff
  is in the run log (GitHub refuses comments over 65,536 characters). The Action lists all the pull
  request's comments (`gh api --paginate`, so more than 30 comments still finds it), edits the first one by `github-actions[bot]` that starts with the marker,
  and creates one only if there is none, so pushes update one comment (AC7). The marker names the
  ontology path, so two uses of the Action on two ontologies keep two comments; a path containing
  `--` or a newline is refused by step 1 with a message, so it cannot end the HTML comment.
  **Untrusted text in the log.** The `check` output, the text diff and `diff`'s stderr hold names
  and descriptions written by the pull request's author, possibly from a fork. They are printed
  between `::stop-commands::<token>` and `::<token>::`, with a token of 16 bytes from `/dev/urandom` in
  hex, so no line of theirs is read as a workflow command. On `diff` exit 2 its stderr is printed
  in full that way, followed by one fixed `::error::ontoform diff failed; see the lines above`.
- **P11 — Scripts, not inline shell.** The logic of P10 steps 1 and 3 is in
  `action/resolve.sh` and `action/run.sh`, called as `bash "$GITHUB_ACTION_PATH/action/…"`, so
  `tests/action.rs` runs them with stub `ontoform` and `gh` executables on `PATH` and checks the
  exit codes, the messages and which `gh` calls were made. The stubs are small shell scripts
  written by the test into a temporary directory.
- **P12 — This repository's workflow (06.8, AC7, 12.8).** `.github/workflows/ontology-diff.yml`:
  `on: pull_request` with `paths:` `examples/acme/ontology.toml`, `action.yml`, `action/**` and
  the workflow itself, so other pull requests get no comment. A pull
  request that changes only `src/diff/**` does not run it; the renderer is covered by
  `tests/diff.rs`, and AC7's runs try it end to end; `permissions:` exactly
  `contents: read` and `pull-requests: write` (Answer 10); one job on `ubuntu-24.04`,
  `timeout-minutes: 15`, whose steps are checkout (`persist-credentials: false`), the Rust
  toolchain and `Swatinem/rust-cache` pinned as in `ci.yml`, `cargo install --locked --path .
  --no-default-features`, a step that reads `version` from `Cargo.toml`, and `uses: ./` with
  `version`, `ontology: examples/acme/ontology.toml` and `ddl: bench/acme/DDL/ACME_small.ddl`.
  The gate workflow `ci.yml` is not changed (12.8).
- **P13 — Shared workflow-text helpers.** `is_blank_or_comment`, `top_level_block`,
  `uses_lines` and `is_pinned` move unchanged from `tests/ci.rs` (`:40`, `:47`, `:75`, `:82`) to
  `tests/workflow_text/mod.rs`, used by `tests/ci.rs` and `tests/action.rs`. The module starts
  with `#![allow(dead_code)]`, as `tests/common/mod.rs:3` does, so a helper one test crate does
  not use is no clippy error. Item 12's tests keep their names and assertions.
- **P14 — A new ontology file.** When the ontology does not exist at `base-ref` (Answer 1), the
  Action diffs against an empty file, so the comment lists every concept, relationship, metric
  and rule as added and the metadata as changed; `diff` itself still needs two files (06.1).
- **P15 — Forks: the job summary instead of a comment (the person, 2026-12-26).** A pull
  request whose head repository (`github.event.pull_request.head.repo.full_name`, passed by
  `env:`) is not `GITHUB_REPOSITORY` gets a token that cannot comment. The Action detects this
  before any `gh` comment call, makes none, prints `::notice::ontoform: pull request from a fork,
  the diff is in the job summary instead of a comment`, and appends the same body as the comment
  (marker excepted) to `$GITHUB_STEP_SUMMARY`. It then exits as on any other pull request: it
  fails if `check` failed or `diff` exited 2, and otherwise succeeds whether or not there were
  changes (`diff` exit 0 or 1). A comment call that fails on a pull request that is not from a
  fork fails the run with `gh`'s message, so a missing permission is never hidden. The Action
  appends to the job summary on every run, not only on forks and not only on pull requests (an
  explicit `base-ref` on a push also gets it), so the summary always holds the diff;
  `action_scripts_behave` checks the summary for a same-repository pull request, a fork and a
  push.
- **P16 — No `pull_request_target` (the person, 2026-12-26).** No workflow of this repository
  and no example uses `pull_request_target`: it runs with a write token on code from a fork.
  `tests/action.rs::no_pull_request_target` reads every file in `.github/workflows/` and
  `examples/github-action/` and fails if any contains `pull_request_target`, so a new workflow
  file is covered without editing the test. The match is on the plain string, so not even a
  YAML comment there may name it. The README holds no workflow (P18), so it is not scanned. (Item 12's `tests/ci.rs` already checks `ci.yml`.)
- **P17 — Values from the pull request only through `env:` (the person, 2026-12-26).** Every
  value that comes from the pull request or its event (head repository, number, base and head
  refs, the `ontology` and `ddl` paths and every other input) reaches the scripts as an `env:`
  variable. No `run:` in `action.yml`, `.github/workflows/ontology-diff.yml` or the example
  workflow contains `${{`, on its own line or in a following `run: |` block.
  `tests/action.rs::no_expressions_in_run` checks it: for each `run:` key it takes the value
  and every following line indented deeper than the key, and fails on `${{` in any of them;
  its rejects-bad-variants part covers `run: echo ${{ … }}`, `run: |`, `run: |-`, `run: >`
  and `run: >-` with `${{` on a later line, a quoted `"run":` key and the flow form
  `- { run: … }`, as `uses_lines` does for `uses:` (`tests/ci.rs:75`). The same test checks the
  other half of the decision: each step of `action.yml` that calls a script has an `env:`
  block naming every input the script reads, and the scripts read inputs only from those
  variables (no `INPUT_*` or event-file reads). The Action uses no branch name or pull request title.
- **P18 — The documented example and the README (the person, 2026-12-26).** The example
  workflow `examples/github-action/ontology-diff.yml` gives the Action `ddl:` and a comment line
  saying the Action runs `ontoform check --ddl` before `ontoform diff`; the README's Action
  section links the example file (it does not embed it, so the workflow exists in one place,
  which P16's and P17's scans read) and shows the two commands run by hand, in that order, in
  the first fenced `bash` block under the README heading `## Pull request diffs`
  (`ontoform check ontology.toml --ddl schema.sql`, then `ontoform diff base.toml
  ontology.toml`). The README states: "Pinning the Action by commit SHA requires the `version`
  input." The example pins this Action by SHA and sets `version`; until item 07 tags the first
  release there is no release commit, so the example holds the placeholder
  `DKDVE/ontoform@<40 zeros> # v0.1.0` (a placeholder of 40 zeros) with a comment line saying
  to replace it with the release commit (Plan risks), and `is_pinned` is applied to every
  `uses:` of the example, this one included. `tests/action.rs::readme_and_example` checks that
  the example has a non-empty `ddl:`, that in that `bash` block the `ontoform check` line comes
  before the `ontoform diff` line, and that the README holds that sentence;
  `action_scripts_behave` checks that `run.sh` calls `check` before `diff`.

### Design

```rust
// src/diff/mod.rs
pub use error::DiffError;
/// What one change is (P2).
pub enum ChangeKind { ConceptAdded, ConceptRemoved, ConceptRenamed, ConceptChanged, /* … 24 */ }
impl ChangeKind {
    /// Every variant, in P9's order of kinds (AC1 enumerates it).
    pub const ALL: [ChangeKind; 24];
    /// The kebab-case name used in JSON.
    pub fn name(self) -> &'static str;
}
/// A field's value on one side (P3, P9).
pub enum FieldValue { Absent, Text(String), List(Vec<String>), Join(Vec<(String, String)>),
                      Values(BTreeMap<String, String>), Malformed(String) }
/// One changed field.
pub struct FieldChange { pub field: &'static str, pub old: FieldValue, pub new: FieldValue,
                         /// P7's note for a reference that keeps an old name.
                         pub note: Option<String> }
/// One change (P9's JSON keys).
pub struct Change { pub kind: ChangeKind, pub name: String, pub concept: Option<String>,
                    pub attribute: Option<String>, pub old_name: Option<String>,
                    pub fields: Vec<FieldChange> }
/// The result: changes in P9's order, and notes (P4).
pub struct Diff { pub changes: Vec<Change>, pub notes: Vec<String> }
/// Compares two ontologies (P4–P8). Errors are P4 step 3, P5 and P6's duplicates.
pub fn diff(old: &Ontology, new: &Ontology) -> Result<Diff, DiffError>;
/// The three renderings (P9).
pub fn render_text(diff: &Diff) -> String;
pub fn render_markdown(diff: &Diff) -> String;
pub fn render_json(diff: &Diff) -> String;

// src/diff/error.rs — thiserror
pub enum DiffError {
    /// One or more `renamed_from`, duplicate-rename or duplicate-name problems (P4–P6),
    /// sorted; printed one per line.
    Invalid(Vec<String>),
    /// A file of another format (P6).
    Unsupported { file: String, found: String },
    /// Writing the output failed (exit 2, not 1, which means "changes").
    Output(std::io::Error),
}
// src/diff/matching.rs — P4, P5 (generic over a small `Named` trait: name, renamed_from)
// src/diff/compare.rs  — P3, P7, P8, building `Change`s
// src/diff/render.rs   — P9
```

Each `pub` item gets its `///` comment (`#![warn(missing_docs)]`, `src/lib.rs:13`). Matching works on borrowed entries
(`&Concept`, …) in `BTreeMap<&str, &T>`s; only the reported strings are copied into `Change`s.
No `unwrap`; a missing ontology `name` is `FieldValue::Absent`.

**CLI (`src/main.rs`).** `ontoform diff <OLD> <NEW> [--format text|markdown|json]` in every
build. Both files are read with `check::load_ontology` (`src/check/mod.rs:97`), so a missing or
unparseable file is a `CheckError` and exits 2 (`src/main.rs:57-61`). `DiffError` is added to
`exit_code` (`src/main.rs:57`) as exit 2, and so is any other error of the `diff` subcommand
(a failed write to stdout): `diff` wraps it in `DiffError::Output`, because its exit 1 means
"changes" and the Action reads it as success. Notes go to stderr, the rendering to stdout; exit 1
when there is at least one change, else 0.

**Gate (`.claude/scripts/verify.sh`).** A step `cargo test $flags --no-default-features --test
diff --test action` (the build the Action installs), and the closing summary line
(`.claude/scripts/verify.sh:177`) names it.

### Files touched

- `Cargo.toml`, `Cargo.lock`: `boon = "0.6"` under `[dev-dependencies]` (AC5's schema
  validation; never a normal dependency); `[[test]]` entries `diff` and `action` with no
  required feature.
- `src/lib.rs`: `pub mod diff;`, `mod json;` and the doc line.
- New `src/json.rs` (P1).
- New `src/diff/{mod,error,matching,compare,render}.rs`.
- `src/check/render.rs`: `json_string` becomes `pub(crate)` (P1) in a shared place
  (`src/json.rs`), used by `check` and `diff`.
- `src/main.rs`: the `diff` subcommand and its exit code.
- New `docs/diff.schema.json` (AC5).
- New `action.yml`, `action/resolve.sh`, `action/run.sh` (AC6).
- New `.github/workflows/ontology-diff.yml` (P12, AC7).
- New `examples/github-action/ontology-diff.yml`: the documented example workflow (AC6), with
  `permissions:` exactly `contents: read` and `pull-requests: write`; the README links it and
  says that a SHA pin needs `version` (Answer 3).
- `README.md`: a short `diff` and Action section, including that the Action posts no comment
  on a pull request from a fork and writes the diff to the job summary instead (approved Risks,
  "Forks and secrets"; P15), that an `ontoform` already on `PATH` at the requested version is
  used (Plan risks), the `check`-then-`diff` commands, and the SHA-pin sentence (P18).
- New `tests/diff.rs`, `tests/action.rs`, `tests/workflow_text/mod.rs`; `tests/ci.rs` uses the
  moved helpers (P13).
- New `tests/fixtures/diff/`: one directory per case with `old.toml` and `new.toml`.
- `.claude/scripts/verify.sh`: the new test step and the summary line.
- This spec: Measurements, ticked criteria, AC7's run links.

Public API changes: the new `ontoform::diff` module (`diff`, `Diff`, `Change`, `ChangeKind`,
`FieldChange`, `FieldValue`, `DiffError`, `render_text`, `render_markdown`, `render_json`) and
the `diff` subcommand. Nothing existing changes its signature. The crate is binary-only for 0.1
(07.1); item 07 decides what of the library stays public.

### Test plan

`tests/diff.rs` runs the built binary (`CARGO_BIN_EXE_ontoform`) for exit codes and outputs and
calls `ontoform::diff::diff` for the rest. `tests/action.rs` reads the YAML files as text and runs
the scripts. All tests are synchronous `#[test]`s and need no network.

| Test | Checks |
|---|---|
| `each_change_kind_has_a_fixture` | AC1: for every `ChangeKind::ALL` variant, `tests/fixtures/diff/kinds/<name>/` exists and its diff is exactly one change of that kind; the concept-renamed fixture has a relationship and a metric naming the concept and still gives exactly one change (06.22). A directory without a variant fails too. |
| `every_field_change_is_reported` | AC1: from a base file holding every field of the model, a generated copy changes one field at a time (P3's list plus every `name`); each copy's diff is non-empty, and a copy that only adds `renamed_from` is empty. |
| `renamed_attribute_values_compared` | AC1: exactly "attribute renamed" and "value meaning changed" with old and new meaning. |
| `renames_need_renamed_from` | AC2: for a concept and for a relationship, six fixtures each: rename; same change without `renamed_from` (one removal, one addition); unknown name (exit 2, message names the entry); stale (note on stderr, empty stdout, exit 0); both names in the old file (no rename, old entry removed); copied entry (plain addition, the 06.15 note, exit 1). Plus one rename per remaining kind (attribute, metric, rule). |
| `formatting_only_is_empty` | AC3: the ACME example against a copy with fields and entries reordered, whitespace changed and the two `join` pairs of `coverage_detail` reordered; and `tests/fixtures/diff/order/`, a pair whose metric has a three-item `grain` and a relationship a three-pair `join`, both reversed in `new.toml` (the ACME example's only `grain` has one item, `examples/acme/ontology.toml:102`). Each: empty stdout, exit 0, in all three formats. |
| `key_order_is_a_change` | AC3: reordered `key`: exactly one "concept changed" with old and new `key`. |
| `exit_codes` | AC4: 0 for no change; 1 for a change; 2 for a missing file, a file that is not TOML, a file of format 2, and an unknown `renamed_from` (message names the entry), with empty stdout; never 2 for a stale `renamed_from`. Also P5 (two entries renamed from one) and P6 (a duplicate name in either file), each exit 2 with a message naming them (accepted by the person). |
| `outputs_are_deterministic_and_json_schema` | AC5: on a fixture pair with at least one change of every kind, each format run 100 times through the binary gives identical bytes, no `\r`, one final `\n`; every "changed" entry shows old and new values in all three (checked by the values' text appearing in each; the fixture's values have no newline, which Markdown turns into a space); every JSON line parses and validates against `docs/diff.schema.json` with boon, and the number of lines equals the number of changes. The fixture includes P7's kept-old-name case, so a line with `"note"` is validated too. Also a value with a backtick, a newline and `@someone` renders inside a code span in Markdown. |
| `relationships_matched_by_name` | AC8. |
| `matching_is_per_kind` | AC9: the four cases, exit codes and messages. |
| `references_follow_renames` | AC10: the four cases. |
| `action_yml_shape_pins_and_permissions` | AC6, reading the files: `runs: using: composite`; the inputs are exactly the six, with the defaults and `required` of AC6; every `uses:` outside this repository is pinned (`is_pinned`); every `run:` step has `shell: bash`; every `run:` is one line, either a script call (`run: bash "$GITHUB_ACTION_PATH/action/…"`, P11) or the one inline install line below, with no `run: |` block and no `${{` inside any `run:` (P17, `no_expressions_in_run`); the install line is `cargo install --locked ontoform --version "$VERSION" --no-default-features`; the example workflow's `permissions:` block is exactly the two lines. Plus a rejects-bad-variants test as item 12's P3 does. |
| `action_scripts_behave` | AC6, running the scripts with stubs: missing `base-ref` outside a pull request fails with the message; no `version` at ref `main` fails with the 06.11 message and at ref `v0.1.0` resolves `0.1.0`; a bad `version` fails; a matching `ontoform` on `PATH` skips the install; `deny-warnings: true` passes `--deny-warnings`; stub `diff` exit 1 succeeds and exit 2 fails with its stderr printed between `::stop-commands::` markers followed by the fixed `::error::` line, and the `check` output and text diff are wrapped the same way; an ontology path containing `--` or a newline is refused; `comment: false`, a fork, and a non-PR event make no `gh` comment call; a fork writes the body to `$GITHUB_STEP_SUMMARY`, prints the P15 notice, and exits 0 for `diff` exit 0 or 1 and non-zero for `check` failing or `diff` exit 2; a failed comment call on a non-fork pull request fails; `check` runs before `diff` (P18); with an existing marked comment the stub `gh` sees one edit and no create, and with none, one create; a 404 for the base file diffs against an empty file; an ontology path with a space is fetched with the encoded URL; the job summary holds the body for a same-repository pull request, a fork and a push with an explicit `base-ref`; `check` failing still posts the comment and then fails. |
| `no_pull_request_target` | P16: no file in `.github/workflows/` or `examples/github-action/` contains `pull_request_target`. |
| `no_expressions_in_run` | P17: no `run:` value or block (`\|`, `\|-`, `>`, `>-`), quoted `"run":` key or flow-form `- { run: … }` in `action.yml`, `.github/workflows/ontology-diff.yml` or the example workflow contains `${{`; each script-calling step of `action.yml` has an `env:` block naming every input its script reads; a text scan of `action/*.sh` finds no `INPUT_` and no `GITHUB_EVENT_PATH`; plus rejects-bad-variants for each form. |
| `readme_and_example` | P18: the example's `ddl:`, the README's `check`-before-`diff` block and its SHA-pin sentence. |
| `own_workflow_pinned` | Answer 11: every `uses:` of `.github/workflows/ontology-diff.yml` except `./` is pinned; its `permissions:` block is exactly the two lines; it installs with `--path .`. |

Unit tests in `src/diff/`: P4's four steps for each kind; P5 and P6; P7's mapping for `from`,
`to`, `concept` and `grain`; set comparison of `join` and `grain` and list comparison of `key`;
malformed `values` (P3); code-span fencing and TOML-string quoting (P9); sort order. Proptest
invariants: for generated small ontologies, `diff(a, a)` is empty; `diff(a, shuffled(a))` is
empty for any permutation of entries, attributes, `join` and `grain`; and the change kinds of
`diff(a, b)` mirror those of `diff(b, a)` (added ↔ removed, changed ↔ changed) when neither
file has `renamed_from`.

AC7 is checked by runs, not tests: after the build, the person opens the test pull requests
listed in Steps, and their run links go into this spec.

### Cache and determinism

No LLM call and no `ResponseCache`: `diff` has no dependency that can make one, and uses no clock,
randomness, environment or hash-map iteration (`BTreeMap` and sorted `Vec`s only). Its output is
a function of the two parsed files: file order is erased by P9's sort, positions are not
compared (P3). The Action installs one pinned version (Answer 2) and compares against a fixed
base commit (P10), so a re-run of the same pull request gives the same comment. No replay cache
is added or re-recorded.

### Binary size and build time

No new normal dependency; `boon` is a dev-dependency and its tree (`regex`, `url`, `idna`,
`fluent-uri`, `ahash` and others, per its manifest) is compiled for tests only. Per CLAUDE.md the
growth is measured, not estimated: step 1 records the stripped release binary for the default
build and `--no-default-features` at `main`; the last step records both on the branch, under a
Measurements heading with date, commit, machine and CPU, as item 05 did. The cold `verify.sh`
time is re-measured there too, against CI's `timeout-minutes: 10` (`.github/workflows/ci.yml:18`).

### Steps

Each step is one commit; tests first where the step has behaviour.

1. Record the "before" stripped release sizes at `main`.
2. Move `json_string` to `src/json.rs`; `src/diff/error.rs`, `ChangeKind`, `FieldValue`,
   `Change`, `Diff`; `[[test]] diff`.
3. `src/diff/matching.rs` (P4, P5, P6) with unit tests.
4. `src/diff/compare.rs` (P3, P7, P8) with unit tests and the proptests.
5. `src/diff/render.rs` and `docs/diff.schema.json` (P9) with unit tests; `boon`
   dev-dependency.
6. The `diff` subcommand; `tests/diff.rs` with `exit_codes` and
   `outputs_are_deterministic_and_json_schema` and their fixtures (tests first): AC4, AC5.
7. Fixtures and tests for AC1–AC3.
8. Fixtures and tests for AC8–AC10.
9. `tests/workflow_text/mod.rs` (P13), `tests/ci.rs` switched to it, item 12's tests unchanged
   and passing.
10. `action/resolve.sh`, `action/run.sh`, `action.yml`, the example workflow;
   `tests/action.rs` (tests first): AC6, P15 to P18.
11. `.github/workflows/ontology-diff.yml` and `own_workflow_pinned`; README section.
12. `verify.sh` step; `/verify` passes.
13. "After" sizes and the cold gate time under Measurements; rust-reviewer on
    `git diff main...HEAD`, fixes, `/verify`, tick AC1–AC6 and AC8–AC10. The status stays
    `In progress`: AC7 is not met until the person's runs, and `Ready to merge` needs every
    criterion.
14. **AC7's runs, done by the person** (Claude never pushes or opens pull requests). The person
    pushes `feat/06-diff-github-action`. Every test pull request has **base
    `feat/06-diff-github-action`**, so its `pull_request` run uses this branch's workflow and
    Action before anything is merged to `main` (see Plan risks), and each changes only
    `examples/acme/ontology.toml`:
    1. From a branch of this repository: a change that fails `check` (for example a concept
       whose `table` is not in the DDL). Expected: the run fails.
    2. From a branch of this repository: a valid change (a concept description), then a second
       push with another valid change. Expected: both runs succeed, and the pull request has
       exactly one ontoform comment, holding the second push's diff.
    3. From a fork of this repository, against the same base: a change that fails `check`.
       Expected: the run fails, its log shows the P15 notice and no comment call, and the job
       summary holds the diff.
    The test pull requests are closed without merging. A run from a first-time contributor's
    fork may wait for a maintainer's approval before it starts. The person links the three runs
    in this spec; Claude then ticks AC7 and sets
    `Ready to merge`.

### Plan risks

Added by this plan; the approved Risks section is not reworded.

- **SHA pins need `version`.** Answer 3's default works only at a release tag; a workflow that
  pins the Action by SHA, as is safest, must also give `version`, or the run fails with the
  06.11 message. The README's example pins by SHA and sets `version`.
- **The `version` default is first exercised at a release.** Answer 3 reads `github.action_ref`
  inside a composite action; no run of this item exercises it (AC7 uses `uses: ./` with
  `version`, and `action_scripts_behave` sets the ref itself). It is first tried at item 07's
  first release tag; if the ref is not what the documentation says there, item 07 fixes the
  default.
- **The example's placeholder SHA.** Until item 07's first release, the example workflow pins
  this Action to 40 zeros (P18), which a copied workflow cannot run. Item 07 replaces it with the
  release commit, and a test there fails if a 40-zero SHA remains anywhere in the repository
  (item 07, Open question 5); the comment line in the example says so.
- **A binary already on `PATH` is trusted.** Answer 3 skips the install for anyone whose `PATH`
  has an `ontoform` printing the requested version, not only for this repository. On a
  self-hosted runner, a local build of that version with other features or patches is used. The
  README says so; on GitHub-hosted runners nothing is on `PATH` before the Action runs.
- **GitHub-hosted tools.** The Action uses `gh` and `bash`, present on GitHub-hosted Linux, macOS
  and Windows runners. A self-hosted runner without `gh` fails at the base fetch with "gh: command
  not found".
- **AC7's base branch.** A `pull_request` workflow runs from the pull request's merge commit, so
  a test pull request against `main` would not have the workflow until this branch is merged.
  Step 14's pull requests therefore target `feat/06-diff-github-action` itself; that needs the
  branch pushed, which only the person does. `paths:` (P12) still applies, so each test pull
  request changes `examples/acme/ontology.toml`.
- **Truncated comments.** An ontology change large enough to exceed P10's 60,000 bytes shows
  only its start in the comment; the full text is in the run log.
- **Comment permission.** Editing a pull request's comment through the issue-comments endpoint
  with `pull-requests: write` alone is what GitHub documents; if AC7's run shows a 403, the
  person decides whether the workflow also grants `issues: write`, which 12.8 does not allow.

### Decisions of the person

Settled on 2026-12-26:

1. P5 and P6 accepted: `diff` exits 2 in both cases.
2. Forks: the Action detects a pull request from a fork, skips the comment, writes the diff to
   the job summary and exits by the result (P15). No workflow uses `pull_request_target`, and a
   test checks it (P16).
3. Every value from the pull request reaches the scripts through `env:`; a test checks for `${{`
   inside any `run:` (P17).
4. The example workflow runs `ontoform check` with the DDL before `ontoform diff` (P18).
5. The README states that pinning the Action by commit SHA requires `version` (P18).

**How they fit the approved text.** Items 2 to 5 change no acceptance criterion and no
decision: AC6 and AC7 already require the six inputs, `check` with `ddl`, no comment from a
fork and the exit codes; P15 to P18 add to them. Points raised for the person, all settled in
the second round below:

- **AC4 and P5/P6 (item 1).** AC4 lists when `diff` exits 2, and item 1 adds two cases. Claude
  does not change approved wording, so this is proposed for the person to apply: after "…with an
  error message naming that entry (06.12)." insert "It also exits 2 if two new entries of one
  kind, or two attributes of one concept, have the same `renamed_from` naming an old entry (plan
  decision P5), or if either file uses a name twice within one kind, or an attribute name twice
  within one concept (P6), with a message naming them." `exit_codes` checks these cases either
  way. (Settled 2026-12-26, second round, item 1: applied to AC4.)
- **AC4 and P6's other case.** P6 also exits 2 on a file of another format
  (`Parsed::Unsupported`); the plan treats this as AC4's "fails to parse", so the proposed
  wording above does not repeat it. If the person wants it stated, append "A file that declares
  a format other than 1 counts as failing to parse." (Settled 2026-12-26, second round, item 1:
  appended to AC4.)
- **`base-ref`'s default (06.18, AC6).** The plan reads "the pull request's base branch" as the
  commit of that branch named by the event, `${{ github.event.pull_request.base.sha }}`, not the
  branch name `github.base_ref` (P10 step 1), and `action_yml_shape_pins_and_permissions` checks
  that literal default. This is a reading for the person to confirm; with the branch name
  instead, a re-run after the base moves can compare against a different commit. (Settled
  2026-12-26, second round, item 4: the base commit is accepted.)
- **Where `check` comes before `diff` (item 4).** The plan reads "the example workflow … runs
  `ontoform check` with the DDL before `ontoform diff`" as: the example gives the Action `ddl:`,
  and the Action runs `check --ddl` before `diff` (P10 step 3), said in a comment line of the
  example; the README links the example rather than embedding it and shows the two commands by
  hand in that order (P18). The example has no separate `check` step of its own, which would need
  a second install of ontoform. If the person wants an explicit `run: ontoform check …` step in
  the example before the Action, P18 changes to add it; no criterion changes either way.
  (Settled 2026-12-26, second round, item 3: no separate step.)
- **"Still exits by the diff's result" (item 2).** P15 reads it as: a fork's run ends as any
  other pull request's does, so a `check` failure still fails it, as AC7 requires ("`check`
  still fails an invalid ontology"), and only `diff`'s exit 2 among `diff`'s results fails it.
  If the person meant that a fork's run ignores `check`, that would change AC7; the wording
  would then be "On a pull request from a fork, no comment is attempted, the diff is written to
  the job summary, and the run's result is `diff`'s alone (exit 0 or 1 succeeds, 2 fails)." P15
  is written for the first reading, which `action_scripts_behave` tests and Step 14's third run
  checks on GitHub. (Settled 2026-12-26, second round, item 2: this reading is correct; AC7
  stays as written.)

Settled on 2026-12-26, second round (these settle the points above):

1. AC4 changed by the person: the sentence on P5 and P6 inserted after "…with an error message
   naming that entry (06.12).", and "A file that declares a format other than 1 counts as failing
   to parse." appended, both marked as decided by the person.
2. Forks: the plan's reading is correct. A fork's run ends like any other pull request's, so a
   failed `check` still fails it; only the comment is skipped (P15). AC7 stays as written.
3. Check before diff: the Action running `check --ddl` itself is accepted; the example has no
   separate `check` step (P18 as written).
4. `base-ref`: the base commit, `${{ github.event.pull_request.base.sha }}`, is accepted as the
   reading of 06.18 (P10 step 1).
5. The example's placeholder SHA (Plan risks) is now item 07's Open question 5: the release
   replaces it, and a test fails if a 40-zero SHA remains anywhere in the repository.

### Measurements

Recorded by the build (Binary size and build time). Machine: WSL2 on Linux 6.6.87.2, Intel(R)
Core(TM) i5-10300H CPU @ 2.50GHz, 8 logical CPUs; rustc 1.100.1. Model: none, cache: none
(`diff` makes no LLM call). Each build is a clean `cargo build --release --locked` into an empty
target directory; the size is the binary after `strip`.

| When | Commit | Build | Stripped release binary | Clean release build |
|---|---|---|---|---|
| Before (2026-12-26) | `main` at `9abf9b9` | default (`extract`, `mcp`) | 11,181,440 bytes | 248.3 s |
| Before (2026-12-26) | `main` at `9abf9b9` | `--no-default-features` | 3,363,424 bytes | 75.1 s |
| After (2026-12-26) | `feat/06-diff-github-action` at `4fc56e8` | default (`extract`, `mcp`) | 11,353,984 bytes | 238.3 s |
| After (2026-12-26) | `feat/06-diff-github-action` at `4fc56e8` | `--no-default-features` | 3,562,592 bytes | 69.5 s |

The "before" builds ran while debug builds of this branch were compiling on the same machine,
so their times are high by an unknown amount; the sizes do not depend on it.

`diff` adds 172,544 bytes to the stripped default binary (11,181,440 → 11,353,984, +1.5%) and
199,168 bytes to the `--no-default-features` binary the Action installs (3,363,424 → 3,562,592,
+5.9%): the diff code itself, with no new normal dependency (`boon` is a dev-dependency).

**Cold gate time.** `VERIFY_CARGO_FLAGS=--locked bash .claude/scripts/verify.sh` with an empty
`CARGO_TARGET_DIR`, on the machine above, all passing:

| Commit | Cold `verify.sh` |
|---|---|
| `main` at `9abf9b9` | 766.9 s |
| `feat/06-diff-github-action` at `4fc56e8`, first run | 2,782.5 s |
| `feat/06-diff-github-action` at `4fc56e8`, second run | 648 s |

The first branch run, right after the `main` run, took 3.6 times as long. A second run at the
same commit, timing every step, took 648 s, less than `main`, and the new step "cargo test diff
and action (no default features)" took 5 s of it. So the first run's time came from the machine,
not from the branch; both are recorded. This gives no reason to change CI's
`timeout-minutes: 10`; the branch's first CI run is the real check.

### Build notes

Recorded by the build, 2026-12-26. Deviations from the plan, none of which changes a decision or
an acceptance criterion:

- **`diff_labelled`.** Besides `diff(old, new)`, the module has a public
  `diff_labelled(old, old_label, new, new_label)`, so P6's duplicate-name messages name the files
  the CLI was given; `diff` calls it with `old file` and `new file`. `ChangeKind` also has
  `entry()`, `verb()` and `mirror()`, used by the renderers and the proptest.
- **Malformed `values` in JSON.** The schema of P9 has no shape for a malformed side, so it is
  written as the string `malformed: <reason>` (described in `docs/diff.schema.json`).
- **Commits.** Plan steps 2 to 5 are one commit, since matching, comparing and rendering do not
  compile apart. `tests/action.rs` landed one commit before the README section and the workflow
  it reads.
- **The Action's cache** keeps `ontoform` and `ontoform.exe`, so Windows runners also hit it.
- **rust-reviewer fixes** (commit `4fc56e8`): `run.sh` fails on any `diff` exit code other than 0
  or 1, not only 2, so a crash never reads as "No changes"; a stop-commands block whose text has
  no final newline is closed on a line of its own; `resolve.sh` also refuses an ontology path
  with a tab or a backslash, which the comment listing cannot match; `all-kinds` holds every
  shape of field value and its JSON is compared value by value; two attributes renamed from one
  (P5) has its own fixture.
- **Base ref and token, decided by the person (2026-12-27).** The two review points left open
  above were settled before AC7's runs:
  1. When the ontology's fetch at `base-ref` gives a 404, `run.sh` asks whether the ref is a
     commit (`gh api repos/<repo>/commits/<ref>`). If it is not (404 or 422), the Action fails
     with exit code 2 and ``ontoform: base-ref `<ref>` does not resolve to a commit of <repo>``,
     and runs no `diff`. A file not present at a ref that is a commit stays the new-file case
     (Answer 1, P14). Checked by `tests/action.rs::base_ref_must_be_a_commit`.
  2. `ontoform` runs without `GH_TOKEN` in its environment: `run.sh` unsets it and passes it to
     `gh` alone. Checked by `tests/action.rs::ontoform_runs_without_gh_token`, whose stand-in
     `ontoform` fails when `GH_TOKEN` is set, and which checks that every `gh` call gets it.
- **The gate workflow on the test pull requests (2026-12-27).** Item 12's CI gate failed on all
  three AC7 test pull requests. This is expected, not a defect: `examples/acme/ontology.toml`
  is also a test fixture, of `tests/check.rs::acme_example_passes` (which failed on #15 and #17,
  whose change fails `check`) and of `tests/diff.rs::formatting_only_is_empty` (which failed on
  #16, whose change alters the description). The test pull requests were closed without
  merging.

### AC7 runs

Run by the person on 2026-12-27, step 14 of the plan. Every test pull request has base
`feat/06-diff-github-action` at `084ab98` and changes only `examples/acme/ontology.toml`; all
three are closed without merging. Checked by Claude with `gh api` on 2026-12-27: run conclusions,
pull request bases and heads, the comments, and the job logs.

| Pull request | Change | Run | Result |
|---|---|---|---|
| DKDVE/ontoform#15, branch `test/diff-bad` of this repository | attribute `status` of `claim` mapped to `No_Such_Column` | [52097263993](https://github.com/DKDVE/ontoform/actions/runs/52097263993) | Failed. The log shows `error[unknown-column]` from `ontoform check` (exit code 1); the comment (id 8118466469) starts "**`ontoform check` failed**" and holds the diff. |
| DKDVE/ontoform#16, branch `test/diff-ok` of this repository, push 1 (`29c847b`) | the ontology's description | [52097520481](https://github.com/DKDVE/ontoform/actions/runs/52097520481) | Passed; created comment 8118509116 at 10:52:30Z. |
| DKDVE/ontoform#16, push 2 (`406c4e9`) | the description again ("(edit 2)") | [52098960596](https://github.com/DKDVE/ontoform/actions/runs/52098960596) | Passed. The pull request has exactly one ontoform comment, 8118509116, edited at 11:05:18Z and holding the "(edit 2)" diff. |
| DKDVE/ontoform#17, from the fork `dkdve-sandbox/ontoform` | as in #15 | [52098511714](https://github.com/DKDVE/ontoform/actions/runs/52098511714) | Failed at `check` (`error[unknown-column]`). The log shows `ontoform: pull request from a fork, the diff is in the job summary instead of a comment`; the pull request has no comment. The person confirmed the diff is in the job summary (the API does not serve job summaries). |

So AC7 is met: the repository's own CI runs the Action with ontoform installed by
`cargo install --locked --path . --no-default-features`; an ontology that fails `check` fails the
run; two pushes leave exactly one comment holding the latest diff; and on a fork `check` still
fails the run and no comment is attempted.
