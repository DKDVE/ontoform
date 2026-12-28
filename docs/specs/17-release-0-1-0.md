# 17 — Release 0.1.0

**Status:** In review
**Backlog item:** 17 (split from item 07 by the person, 2026-12-27, Decision 07.10; no `BACKLOG.md` entry, its goal is this spec's What) · **Depends on:** 07

Sources cited below:
- `docs/specs/07-publish-0-1.md` (item 07, Done, merged into `main` at `309021e`), which built
  everything this item runs.
- `CLAUDE.md`, `.claude/settings.json`, `README.md` and the files of this repository at `main`
  `309021e`.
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

- **Problem:** item 07 built and merged everything a release needs (package check, release
  workflow, the Action's download step, README), but nothing is published until a tag is pushed
  and `cargo publish` runs (Decision 07.10). The README on `main` already tells people to run
  `cargo install --locked ontoform` (`README.md:78`), which fails until the crate is published.
  The example workflow pins the Action to 40 zeros until a release commit exists
  (`examples/github-action/ontology-diff.yml:28`), so a copied example cannot run today.
- **Who hits it:** every reader of the README and every prospective user (no crate, no binary),
  every copier of the example workflow, and the Action's users, who build from source on every
  new runner.
- **Cost of not doing it:** the README's install command stays broken, item 07's work stays
  unused, and the release workflow and the Action's download step stay untested outside stubs
  (item 07, Plan risks).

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

Answers of the person to this spec's open questions, 2026-12-28:

- **17.6 — Work order.** Item 17 comes right after item 07, because the README on `main` already
  tells people to `cargo install --locked ontoform` (`README.md:78`), which fails until the crate
  is published.
- **17.7 — Criteria.** AC3, AC4 and AC5 are kept.
- **17.8 — The pin commit.** Claude makes the pin commit (step 6) on the branch
  `feat/17-release-0-1-0`; the person merges it through a pull request, so CI checks it.
- **17.9 — When the person's steps run.** The person's steps 1 to 5 wait for this spec's
  `Plan approved`.
- **17.10 — AC2's commands.** AC2 names both install commands, and both are checked: the
  README's `cargo install --locked ontoform --version 0.1.0`, and the Action's fallback, which
  adds `--no-default-features` (`action.yml:77`). (Note by Claude, 2026-12-28: the README's line
  is `cargo install --locked ontoform`, with no `--version` (`README.md:78`); while 0.1.0 is the
  only published version both forms install the same crate, and the check runs the form with
  `--version 0.1.0`, as decided.)

## Release sequence

Moved from item 07's plan with Decision 07.10. This section fixes the order, who acts, and which
check precedes each step that cannot be undone; the exact commands are confirmed in this
item's How, once it is written. R is the commit released: `main`'s head when step 1 runs
(`309021e` at the time of writing; a later merge, such as this spec's, moves it). No step below starts before
this spec's Status is `Plan approved` (17.9).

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
6. **Claude — pin commit, on `feat/17-release-0-1-0` (17.8):** the example workflow's SHA becomes
   `git rev-parse 'v0.1.0^{commit}'`, its comment line
   (`examples/github-action/ontology-diff.yml:26-27`, which still says item 07 publishes the first
   release) is rewritten, and `tests/release.rs::example_pinned_to_release` loses its `#[ignore]`
   (`tests/release.rs:459`). Claude commits it locally; the person pushes the branch, opens the
   pull request, sees CI pass on it and merges it.
7. **Person:** AC2's test pull requests, and the README's install command for AC2.

Steps 1, 2, 4, 5 and 7, step 3's recovery, and the push and merge of step 6 are the person's own
actions (step 1 included: the person runs `preflight.sh`, since it reads `origin` and crates.io at
the moment of release).

## Effect on the three goals

| Goal | Effect (+ / 0 / −) | Reason |
|---|---|---|
| Reproducible | + | The crate is published from R with its `Cargo.lock`, and the archives come with `SHA256SUMS`; AC3 ties the crate to the tagged commit. |
| Lightweight | + | Users and the Action download a binary instead of compiling dag-agent and rmcp (AC2). |
| Honest numbers | 0 | No benchmark number changes; the README published with the crate is item 07's. |

## Non-goals

- No code beyond the pin commit (step 6): everything else was built in item 07.
- No platforms beyond the four of 07.3.
- No release after 0.1.0, and no automation of `cargo publish`.
- No change to the README's install command (`README.md:78`).

## Acceptance criteria

- [ ] AC1 — (item 07's AC5, worded for 07.8) A release workflow builds binaries for x86_64
  Linux, x86_64 and aarch64 macOS, and x86_64 Windows and attaches them to the GitHub Release
  for the tag; each binary runs `ontoform check` on the ACME example with exit code 0 in that
  workflow. (checked by: the release run for the tag, linked in this spec)
- [ ] AC2 — (item 07's AC10, worded for 07.8 and 17.10) After the release, the Action of item 06
  downloads the prebuilt binary for its `version` on x86_64 Linux, x86_64 and aarch64 macOS, and
  x86_64 Windows runners (the platforms of 07.3) instead of building it, and falls back to
  `cargo install --locked ontoform --version <version> --no-default-features` on any other
  platform (07.7); and the README's command, `cargo install --locked ontoform --version 0.1.0`
  (17.10 and its note), installs ontoform 0.1.0 from crates.io. (checked by: one test pull request run per runner type,
  opened by a person and linked in this spec, each log showing the download and no build, plus
  one run on another platform whose log shows the fallback command above and
  `ontoform --version` printing `ontoform 0.1.0`; and the README's command run after step 4 in a
  clean container, with `ontoform --version` printing `ontoform 0.1.0`, its output pasted into
  this spec with date)
- [ ] AC3 — The GitHub Release `v0.1.0` is published with the four archives and `SHA256SUMS`;
  crates.io lists `ontoform` 0.1.0; and the published crate was built from the tagged commit.
  (checked by, output pasted into this spec: `gh release view v0.1.0 --json isDraft,tagName,assets`
  showing `isDraft: false` and the five files; `sha256sum -c SHA256SUMS` on the downloaded
  archives; the crates.io API for ontoform 0.1.0 (`https://crates.io/api/v1/crates/ontoform/0.1.0`)
  answering 200 to a request with an identifying `User-Agent`; the published `.crate`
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

- **Workflow:** Claude never pushes, merges or opens a pull request (`CLAUDE.md`, Development
  Workflow) and may not run `cargo publish` (`.claude/settings.json:23`); the person tags and
  publishes (17.3). The person does steps 1, 2, 3's recovery, 4, 5 and 7, and for step 6 pushes
  the branch, opens the pull request and merges it (17.8).
- **Status gates:** Claude writes no code for a spec whose Status is not `Plan approved`
  (`CLAUDE.md`, Development Workflow); the pin commit (step 6) waits for it, and so do the
  person's steps 1 to 5 (17.9).
- **Every benchmark number names model, date, run count and cache file:** no number is added
  here; the published README is item 07's (its AC6).
- No LLM call is added; `ontoform check` is untouched.

## Risks and catches

- **Item 07's code runs for real here first.** The release workflow and the Action's download
  step were merged on shape and stub tests (item 07, Plan risks). A failure in step 3 restarts
  the sequence from a new R; the download step can only run after step 5 (it downloads without a
  token from a public release), so a failure in AC2's runs needs a 0.1.1.
- **The install check needs Docker.** Both of item 07's preflight runs failed the install check
  (no Docker daemon reachable on that machine); the second, on 2026-12-28 at `583c692`, failed
  only that check and the expected `HEAD` check (item 07, Preflight). Step 1 and step 5 each need a clean container, so the person runs them on a
  machine with Docker.
- **The README is ahead of crates.io** until step 4 (item 07, Plan risks; 17.6): its install
  command fails until then.
- **Intel macOS runners end in August 2027** (item 07, Risks); not a problem for 0.1.0, released
  before.
- **The name.** If `ontoform` is taken on crates.io by step 1, nothing irreversible has happened;
  the person picks a name. (Item 07's preflight found it free on 2026-12-28.)
- **dag-agent's README statement** is a change in another repository; step 1 stops if it is
  missing. (Item 07's second preflight found it present, on 2026-12-28.)
- **The pin commit waits.** Until step 6 is merged, the example on `main` still holds 40 zeros.

## Open questions

Questions 1 to 5 were answered by the person on 2026-12-28 (17.6 to 17.10). The two left only
affect how this item is built:

6. (plan stage) Where AC2's test pull requests run. This repository's own Action workflow
   installs ontoform from source before `uses: ./` (`.github/workflows/ontology-diff.yml:32`),
   so the Action finds it on `PATH` (`action/resolve.sh:53-58`) and skips the download by
   design, and that workflow runs only on `ubuntu-24.04` (`.github/workflows/ontology-diff.yml:21`);
   the runs need a workflow or repository with no `ontoform` installed beforehand. The plan also
   names the GitHub-hosted runner, none of the four, for the fallback run.
7. (plan stage) The exact commands of AC3 and step 4: the request AC3 sends to the crates.io API
   (its data-access policy asks for an identifying `User-Agent`, which item 07's `preflight.sh`
   already sends; item 07, Release sequence), and that the real `cargo publish` uses the same
   toolchain as the dry run (`+1.97.1`).

## How

_Left empty until Status is `Approved`._
