# 06 — `diff` and a GitHub Action

**Status:** Approved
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

- [ ] AC1 — The test enumerates every variant of `diff`'s change-kind type, and each variant has a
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
- [ ] AC2 — `renamed_from` is accepted on every named entry (concepts, attributes,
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
- [ ] AC3 — Reordering the fields within a TOML table, reformatting whitespace or reordering entries in a file, with no
  change in meaning, produces an empty diff and exit code 0 (06.7); so does reordering the pairs
  of a relationship's `join` or the entries of a metric's `grain` (06.23). Reordering the
  columns of a concept's `key` gives exactly one change, "concept changed", with the old and
  new `key` (06.23).
  (checked by: `tests/diff.rs::formatting_only_is_empty` and
  `tests/diff.rs::key_order_is_a_change`)
- [ ] AC4 — `diff` exits 0 when there are no changes and 1 when there are; it exits 2 if either
  input is missing or fails to parse, or if an entry's `renamed_from` names nothing in the old
  file and the old file has no entry under its current name either, with an error message naming
  that entry (06.12). Names are looked up within the entry's kind and, for an attribute, within
  its concept (06.21, 06.24). A stale `renamed_from` never makes it exit 2.
  (checked by: `tests/diff.rs::exit_codes`)
- [ ] AC5 — `diff` writes text by default, and Markdown and JSON with `--format markdown` and
  `--format json`; each is byte-identical across 100 runs on the same inputs and uses LF line
  endings only; every "changed" entry carries the old and new values in all three formats; and
  the JSON output validates against a committed JSON Schema file, one object per change.
  (checked by: `tests/diff.rs::outputs_are_deterministic_and_json_schema`)
- [ ] AC6 — `action.yml` at the repository root is a composite action whose inputs are exactly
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
- [ ] AC7 — The repository's own CI runs the Action with ontoform installed from the checked-out
  source (`--path .`, 06.8). On test pull requests opened by a person from a branch of the same
  repository: one
  whose ontology fails `check` fails the run; one that passes, after at least 2 pushes, has
  exactly 1 ontoform comment holding the latest diff. On a pull request from a fork, `check`
  still fails an invalid ontology and no comment is attempted. (checked by: those runs, linked in
  this spec)
- [ ] AC8 — Relationships are matched by name (06.20): a fixture pair holding two relationships
  between the same two concepts, one of which is abstract so neither needs `join` (item 01, P3),
  that changes the cardinality of one of them gives exactly one change, "relationship changed",
  naming that relationship.
  (checked by: `tests/diff.rs::relationships_matched_by_name`)
- [ ] AC9 — Matching is per kind (06.21). A new relationship `claim_link` with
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
- [ ] AC10 — References follow renames (06.22). Renaming a concept that one relationship's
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

_Left empty until Status is `Approved`._
