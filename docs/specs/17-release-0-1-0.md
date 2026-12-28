# 17 — Release 0.1.0

**Status:** Draft
**Backlog item:** 17 (split from item 07 by the person, 2026-12-27, Decision 07.10; no `BACKLOG.md` entry, its goal is this spec's What) · **Depends on:** 07

Sources cited below:
- `docs/specs/07-publish-0-1.md` (item 07, Plan in review), which builds everything this item
  runs.
- `CLAUDE.md`, `.claude/settings.json` and the files of this repository at `main` `3e16bf9`.
- GitHub's runner documentation, read 2026-12-27 (cited in item 07's plan, "Runners for the
  four targets of 07.3"); no `path:line`.

## What

ontoform 0.1.0 exists for everyone: `cargo install --locked ontoform` installs it from crates.io;
the GitHub Release `v0.1.0` carries prebuilt archives for x86_64 Linux, x86_64 macOS, aarch64
macOS (Apple silicon) and x86_64 Windows with a `SHA256SUMS` file; the Action of item 06
downloads those binaries on the four matching runners; and the documented example workflow pins
the Action to the commit of the release tag instead of a placeholder of 40 zeros. Every step that
cannot be undone is taken by the person, after the check written for it has passed.

## Why

- **Problem:** item 07 builds and merges everything a release needs (package check, release
  workflow, the Action's download step, README), but nothing is published until a tag is pushed
  and `cargo publish` runs. Those steps can only happen after item 07 is merged, so their
  criteria could not be met on item 07's branch (Decision 07.10). The example workflow pins the
  Action to 40 zeros until a release commit exists
  (`examples/github-action/ontology-diff.yml:28`), so a copied example cannot run today.
- **Who hits it:** every prospective user (no crate, no binary), every copier of the example
  workflow, and the Action's users, who build from source on every new runner.
- **Cost of not doing it:** item 07's work stays unused, and the release workflow and the
  Action's download step stay untested outside stubs (item 07, Plan risks).

## Decisions

Decisions for this item (the person, 2026-12-27, given for item 07 and moved here with
Decision 07.10):

- **17.1 — Platforms.** The four targets of 07.3 (as worded on 2026-12-27, 07.8).
- **17.2 — Release workflow.** Its own file, triggered only by a `v*` tag push, the only workflow
  with `contents: write`, every action pinned by SHA; each release attaches the archives and a
  `SHA256SUMS` file (item 07, How, Decisions of the person 3).
- **17.3 — The person tags and publishes.** `cargo publish` is the person's, and no token ever
  passes through Claude (item 07, How, Decisions of the person 4). Sources: Claude may not run
  `cargo publish`, including `--dry-run` (`.claude/settings.json:23`); Claude never pushes or
  merges (`CLAUDE.md`, Development Workflow); "A person publishes and tags; Claude prepares and
  checks" (item 07, Constraints from CLAUDE.md, approved 2026-12-22).
- **17.4 — Steps that cannot be undone.** Pushing the tag, `cargo publish` and publishing the
  release each come right after the check written for them (Release sequence; item 07, How,
  Decisions of the person 6). (Note by Claude, 2026-12-27: the tag becomes fixed once the crate
  is published; see step 2.)
- **17.5 — The 40-zero placeholder.** Replaced by a commit after the tag, since a commit cannot
  contain its own SHA (item 07, P9).

## Release sequence

Moved from item 07's plan with Decision 07.10. This section fixes the order, who acts, and which
check precedes each step that cannot be undone; the exact commands are confirmed in this
item's How, once it is written. R is the commit released: `main`'s head after item 07 is merged.

1. **Person — check, on R:** `scripts/release/preflight.sh` (built by item 07) passes: clean tree,
   `HEAD` equals `origin/main`, version `0.1.0`, no tag `v0.1.0` locally or on `origin`, the full
   gate with `--locked`, the package, install and replay checks, the crate name free on crates.io,
   and dag-agent's README stating its key-derivation policy (item 07, How, Decisions of the
   person 1). The person also sees CI green on R.
2. **Person — push the tag `v0.1.0` on R. Cannot be undone once step 4 is done** (the published
   crate names R; until then the draft release and the tag can be deleted). Right before:
   step 1 passed and `git rev-parse HEAD` is R.
3. **The release workflow** builds the four targets, runs each smoke check, and creates a draft
   release with the four archives and `SHA256SUMS`. If a job fails, the person deletes the draft,
   the tag on `origin` and the local tag, a fix goes in on a branch, and the sequence starts again
   from a new R.
4. **Person — `cargo publish`. Cannot be undone** (a version can be yanked, never reused). Right
   before, in a clean checkout of the tag, from which `cargo publish` itself then runs: step 3's
   run is green with all four smoke checks; `cargo +1.97.1 publish --dry-run --locked` passes
   with the file list item 07 recorded; and the `.cargo_vcs_info.json` of
   `target/package/ontoform-0.1.0.crate` names R.
5. **Person — publish the draft release. Cannot be undone in practice** (once public it is
   downloaded, and with immutable releases it cannot change). Right before: the draft is the
   release of tag `v0.1.0` and that tag points to R; `cargo install --locked ontoform --version
   0.1.0` from crates.io succeeds in a clean container; and `sha256sum -c SHA256SUMS` passes on
   the downloaded draft archives.
6. **Pin commit:** the example workflow's SHA becomes `git rev-parse 'v0.1.0^{commit}'`, its
   comment line (`examples/github-action/ontology-diff.yml:26-27`, which still says item 07
   publishes the first release) is rewritten, and item 07's `example_pinned_to_release` test loses
   its `#[ignore]`. This is code, so Claude makes it only once this spec's Status is
   `Plan approved`; where and by whom it is committed is Open question 3.
7. **Person:** AC2's test pull requests.

Steps 1, 2, 4, 5 and 7, and step 3's recovery, are the person's own actions (step 1 included:
the person runs `preflight.sh`, since it reads `origin` and crates.io at the moment of
release); Open question 4 asks whether they wait for this
spec's approval.

## Effect on the three goals

| Goal | Effect (+ / 0 / −) | Reason |
|---|---|---|
| Reproducible | + | The crate is published from R with its `Cargo.lock`, and the archives come with `SHA256SUMS`; AC3 ties the crate to the tagged commit. |
| Lightweight | + | Users and the Action download a binary instead of compiling dag-agent and rmcp (AC2). |
| Honest numbers | 0 | No benchmark number changes; the README published with the crate is item 07's. |

## Non-goals

- No code beyond the pin commit (step 6): everything else is built in item 07.
- No platforms beyond the four of 07.3.
- No release after 0.1.0, and no automation of `cargo publish`.

## Acceptance criteria

- [ ] AC1 — (item 07's AC5, worded for 07.8) A release workflow builds binaries for x86_64
  Linux, x86_64 and aarch64 macOS, and x86_64 Windows and attaches them to the GitHub Release
  for the tag; each binary runs `ontoform check` on the ACME example with exit code 0 in that
  workflow. (checked by: the release run for the tag, linked in this spec)
- [ ] AC2 — (item 07's AC10, worded for 07.8) After the release, the Action of item 06 downloads
  the prebuilt binary for its `version` on x86_64 Linux, x86_64 and aarch64 macOS, and x86_64
  Windows runners (the platforms of 07.3) instead of building it, and falls back to
  `cargo install --locked ontoform --version <version>` on any other platform (07.7). (checked
  by: one test pull request run per runner type, opened by a person and linked in this spec, each
  log showing the download and no build, plus one run on another platform showing the
  `cargo install` fallback)
- [ ] AC3 — The GitHub Release `v0.1.0` is published with the four archives and `SHA256SUMS`;
  crates.io lists `ontoform` 0.1.0; and the published crate was built from the tagged commit.
  (checked by, output pasted into this spec: `gh release view v0.1.0 --json isDraft,tagName,assets`
  showing `isDraft: false` and the five files; `sha256sum -c SHA256SUMS` on the downloaded
  archives; `curl -fsS https://crates.io/api/v1/crates/ontoform/0.1.0`; the published `.crate`
  downloaded from `https://static.crates.io/crates/ontoform/ontoform-0.1.0.crate` and
  `tar -xzOf ontoform-0.1.0.crate ontoform-0.1.0/.cargo_vcs_info.json`, whose `git.sha1` equals
  `git rev-parse 'v0.1.0^{commit}'`)
- [ ] AC4 — After the pin commit, no tracked text file holds a run of 40 `0` characters bounded by
  non-hex characters, the example workflow pins the Action to the commit of the tag `v0.1.0`, and
  `example_pinned_to_release` runs (not ignored) and passes. (checked by:
  `tests/release.rs::no_placeholder_sha_outside_example`,
  `tests/release.rs::example_pinned_to_release`, and `git rev-parse 'v0.1.0^{commit}'` compared
  with the example's `uses:` line)
- [ ] AC5 — For steps 2, 4 and 5 of the Release sequence, the output of the check run right
  before the step is recorded in this spec, with date and commit. (checked by: those records)

## Constraints from CLAUDE.md

- **Workflow:** Claude never pushes or merges (`CLAUDE.md`, Development Workflow) and may not run
  `cargo publish` (`.claude/settings.json:23`); the person tags and publishes (17.3). The person
  does steps 1, 2, 3's recovery, 4, 5 and 7.
- **Status gates:** Claude writes no code for a spec whose Status is not `Plan approved`
  (`CLAUDE.md`, Development Workflow); the pin commit (step 6) waits for it.
- **Every benchmark number names model, date, run count and cache file:** no number is added
  here; the published README is item 07's (its AC6).
- No LLM call is added; `ontoform check` is untouched.

## Risks and catches

- **Item 07's code runs for real here first.** The release workflow and the Action's download
  step were merged on shape and stub tests (item 07, Plan risks). A failure in step 3 restarts
  the sequence from a new R; the download step can only run after step 5 (it downloads without a
  token from a public release), so a failure in AC2's runs needs a 0.1.1.
- **Intel macOS runners end in August 2027** (item 07, Risks); not a problem for 0.1.0, released
  before.
- **The name.** If `ontoform` is taken on crates.io by step 1, nothing irreversible has happened;
  the person picks a name.
- **dag-agent's README statement** is a change in another repository; step 1 stops if it is
  missing.
- **The pin commit waits.** Until step 6 is merged, the example on `main` still holds 40 zeros.

## Open questions

1. Whether item 17 comes right after item 07 in the work order or after items 08–16. The index
   lists it after 07 provisionally, until the person decides.
2. AC3 to AC5 are new criteria, written from item 07's release sequence; item 07's spec had them
   as plan steps, not criteria. The person decides whether to keep them.
3. Who makes the pin commit (step 6) and where: Claude on a `feat/17-…` branch that the person
   merges, or the person directly on `main`.
4. Whether the person's steps 1 to 5 wait for this spec's `Approved` (or `Plan approved`), or may
   run as soon as item 07 is merged. The status flow (`docs/specs/README.md`) covers only
   Claude's work.
5. AC2 (moved unchanged apart from the platforms) gives the fallback as
   `cargo install --locked ontoform --version <version>`, while the Action's fallback also passes
   `--no-default-features` (`action.yml:69`). Whether AC2's wording should name that flag.
6. (plan stage) Where AC2's test pull requests run. This repository's own Action workflow
   installs ontoform from source before `uses: ./` (`.github/workflows/ontology-diff.yml:32`),
   so the Action finds it on `PATH` (`action/resolve.sh:53-58`) and skips the download by
   design, and that workflow runs only on `ubuntu-24.04` (`.github/workflows/ontology-diff.yml:21`);
   the runs need a workflow or repository with no `ontoform` installed beforehand. The plan also
   names the GitHub-hosted runner, none of the four, for the fallback run.
7. (plan stage) The exact commands of AC3 and step 4: whether the crates.io API answers a plain
   `curl` (its data-access policy asks for an identifying User-Agent), and that the real
   `cargo publish` uses the same toolchain as the dry run (`+1.97.1`). Item 07's `preflight.sh`
   already sends an identifying `User-Agent` and fails on anything but a 404 (item 07, Release
   sequence); AC3 follows the same rule.

## How

_Left empty until Status is `Approved`._
