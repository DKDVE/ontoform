# 17 — Release 0.1.0

**Status:** Ready to merge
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

- [x] AC1 — (item 07's AC5, worded for 07.8) A release workflow builds binaries for x86_64
  Linux, x86_64 and aarch64 macOS, and x86_64 Windows and attaches them to the GitHub Release
  for the tag; each binary runs `ontoform check` on the ACME example with exit code 0 in that
  workflow. (checked by: the release run for the tag, linked in this spec)
- [x] AC2 — (item 07's AC10, worded for 07.8 and 17.10) After the release, the Action of item 06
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
  Met on four of five runners; Windows failed in 0.1.0's Action (see Stage D runs and AC2 (E1));
  fixed under item 19 (0.1.1). Decided by the person, 2026-12-28.
- [x] AC3 — The GitHub Release `v0.1.0` is published with the four archives and `SHA256SUMS`;
  crates.io lists `ontoform` 0.1.0; and the published crate was built from the tagged commit.
  (checked by, output pasted into this spec: `gh release view v0.1.0 --json isDraft,tagName,assets`
  showing `isDraft: false` and the five files; `sha256sum -c SHA256SUMS` on the downloaded
  archives; the crates.io API for ontoform 0.1.0 (`https://crates.io/api/v1/crates/ontoform/0.1.0`)
  answering 200 to a request with an identifying `User-Agent`; the published `.crate`
  downloaded from `https://static.crates.io/crates/ontoform/ontoform-0.1.0.crate` and
  `tar -xzOf ontoform-0.1.0.crate ontoform-0.1.0/.cargo_vcs_info.json`, whose `git.sha1` equals
  `git rev-parse 'v0.1.0^{commit}'`)
- [x] AC4 — After the pin commit, no tracked text file holds a run of 40 `0` characters bounded by
  non-hex characters, the example workflow pins the Action to the commit of the tag `v0.1.0`, and
  `example_pinned_to_release` runs (not ignored) and passes. (checked by:
  `tests/release.rs::no_placeholder_sha_outside_example`,
  `tests/release.rs::example_pinned_to_release`, and `git rev-parse 'v0.1.0^{commit}'` compared
  with the example's `uses:` line)
- [x] AC5 — For steps 2, 4 and 5 of the Release sequence, the output of the check run right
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
  only that check and the expected `HEAD` check (`docs/specs/07-publish-0-1.md:808-813`). The
  person then set up native docker-ce in this WSL distro, and `install-check.sh` passed on
  2026-12-28 at `ffce20c` (`docs/specs/07-publish-0-1.md:762-764`). (Updated at the person's request, 2026-12-28.) Step 1
  and step 5 each need a clean container and run on this machine. The daemon does not start by
  itself: after each reboot the person runs `service docker start` (as root, or with `sudo`)
  before step 1 and step 5 (How, step B0).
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
   names the GitHub-hosted runner, none of the four, for the fallback run. (Answered in How, 2026-12-28.)
7. (plan stage) The exact commands of AC3 and step 4: the request AC3 sends to the crates.io API
   (its data-access policy asks for an identifying `User-Agent`, which item 07's `preflight.sh`
   already sends; item 07, Release sequence), and that the real `cargo publish` uses the same
   toolchain as the dry run (`+1.97.1`). (Answered in How, 2026-12-28.)

## How

Written 2026-12-28 at `85144a8` (this branch). Facts about GitHub-hosted runners come from GitHub's
runner reference (`docs.github.com/en/actions/reference/runners/github-hosted-runners`), read
2026-12-28; it has no `path:line`.

### Answers to the plan-stage questions

6. **Where AC2's test pull requests run (Open question 6).** In a separate **public** repository
   that the person creates for this check (the plan calls it `DKDVE/ontoform-action-check`; the
   name is the person's choice). Reasons: this repository's own Action workflow installs ontoform
   before `uses: ./` (`.github/workflows/ontology-diff.yml:32`), so the Action skips the download
   (`action/resolve.sh:53-58`); a workflow added here for the test would be one more file for
   `tests/ci.rs` and `tests/release.rs` to check and for later items to keep; and a separate
   repository uses the Action exactly as a user does, from `DKDVE/ontoform@<SHA>`. Public, because
   GitHub's standard runners, macOS included, are "free and unlimited on public repositories"
   (runner reference). Its content:
   - `ontology.toml`, a copy of `examples/acme/ontology.toml`, and `schema.sql`, a copy of
     `bench/acme/DDL/ACME_small.ddl`, both on its default branch;
   - `.github/workflows/ontology-diff.yml`, the example workflow copied from `main` **after the
     pin commit is merged** (so the run also checks the copied example), changed in three places
     only: `runs-on: ${{ matrix.os }}` with `strategy: { fail-fast: false, matrix: { os:
     [ubuntu-24.04, macos-15-intel, macos-15, windows-2025, ubuntu-24.04-arm] } }`; one step
     after the Action, `- run: ontoform --version`; and, before the Action, the
     `dtolnay/rust-toolchain` step of `.github/workflows/ci.yml` (same SHA, `toolchain: stable`)
     with `if: matrix.os == 'ubuntu-24.04-arm'`, because the runner reference does not say which
     images carry `cargo`, and the fallback needs it. On the four other runners no toolchain step
     runs, so a download there cannot hide behind a build.
   - One pull request that changes `ontology.toml` (for example, one added synonym), so the
     workflow's `paths` filter matches and `ontoform diff` has something to report.

   The four runner labels are those of the release workflow (`.github/workflows/release.yml:22-30`),
   so `download.sh` maps each to its target (`action/download.sh:29-34`). The fallback runner is
   `ubuntu-24.04-arm`, a standard GitHub-hosted Linux arm64 runner listed for public repositories
   in the runner reference: its pair `Linux/ARM64` has no prebuilt binary
   (`action/download.sh:34`), so the Action runs `cargo install --locked ontoform --version
   "$VERSION" --no-default-features` (`action.yml:77`). What each log must show:
   - On the four mapped runners: `downloaded ontoform 0.1.0 for <target>`
     (`action/download.sh:90`), the `cargo install` step marked skipped, and `ontoform 0.1.0`
     from the added step.
   - On `ubuntu-24.04-arm`: `no prebuilt ontoform for Linux/ARM64; installing with cargo install`
     (`action/download.sh:23,34`), then the `cargo install` step, whose header shows the command
     with `$VERSION` and whose `env` shows `VERSION: 0.1.0`, cargo's `Installing ontoform
     v0.1.0` and ``Installed package `ontoform v0.1.0` `` lines, and `ontoform 0.1.0`. These
     three together are AC2's evidence of the fallback command (Question 1 below, decided by the
     person, 2026-12-28). This must be the **first** run in that repository: a re-run
     restores the binary from the Action's cache (`action.yml:64-72`) and shows no install.

7. **The exact commands of AC3 and step 4 (Open question 7).** Both are written out below:
   step 4 under "Order of merges and steps", AC3 under "Test plan". Every request to crates.io
   (the API and `static.crates.io`) sends `User-Agent: ontoform-release-check
   (https://github.com/DKDVE/ontoform)`, the form `preflight.sh` already uses
   (`scripts/release/preflight.sh:58-60`). The real `cargo publish` uses the same toolchain as the
   dry run, `+1.97.1`, from the same clean checkout of the tag.

### Design

No Rust code, type or module changes. The only code change is the pin commit (step 6):

- `examples/github-action/ontology-diff.yml:26-28`: the 40 zeros become the commit of the tag,
  `git rev-parse 'v0.1.0^{commit}'`, keeping ` # v0.1.0` after it, which
  `example_pinned_to_release` requires (`tests/release.rs:482`). The comment (`:26-27`) becomes:
  `# Pinned by commit SHA, so \`version\` is required. This SHA is the commit of the tag v0.1.0;`
  / `# for a later release, use the commit of its tag and its version.`
- `tests/release.rs:459`: the `#[ignore = ...]` line is removed, so `example_pinned_to_release`
  runs in `cargo test` and in CI.

The tag is annotated (`git tag -a`), so it records who tagged and when; every comparison uses
`'v0.1.0^{commit}'`, which gives the commit for an annotated and a lightweight tag alike.

### Files touched

| File | Change | When |
|---|---|---|
| `docs/specs/17-release-0-1-0.md` | This How; then the records of steps 1 to 5 and 7 (AC1, AC2, AC3, AC5), ticked criteria, statuses | Stages A, C, E |
| `docs/specs/README.md` | Index status | Stages A, C, E |
| `examples/github-action/ontology-diff.yml` | Pin and comment (step 6) | Stage C |
| `tests/release.rs` | `#[ignore]` removed from `example_pinned_to_release` | Stage C |

No public API change, no dependency, no change under `src/`, to `Cargo.toml` or to `Cargo.lock`.

### Order of merges and steps

R is `main`'s head when step 1 runs (Release sequence): normally merge 1's commit, and in any
case the commit `preflight.sh` checks against `origin/main`. Every log the person saves goes to
`~/ontoform-release-logs/`, outside the repository, so the tree stays clean for `preflight.sh`.
Each saved check is run inside a group that first prints the date and the commit, so the log
itself carries both (AC5):

```text
{ date -u +%FT%TZ; git rev-parse HEAD; <check commands>; } 2>&1 | tee ~/ontoform-release-logs/<file>
```

Below, "logged to `<file>`" means run in that form. Claude records each log into this spec in
Stage C or E, with the date and commit the log shows.

**Stage A — this branch, spec and plan (merge 1).**

- A1. Claude (this stage): the How is committed on `feat/17-release-0-1-0`, Status `Plan in
  review`.
- A2. Person: reviews the plan, sets `Plan approved` in this spec and in the index of
  `docs/specs/README.md`, commits on this branch, pushes it, opens
  the pull request, sees CI pass, and merges it into `main` (**merge 1**). The branch is then
  deleted on GitHub.
- A3. Person: `git switch main && git pull --ff-only`; R is `git rev-parse HEAD` (if another
  merge lands before step 1, R moves with it). The spec on
  `main` now says `Plan approved`, so steps 1 to 5 may start (17.9).

**Stage B — release, the person's steps 1 to 5, on R.**

- B0. `mkdir -p ~/ontoform-release-logs`. After any reboot, as root (or with `sudo`):
  `service docker start`, then `docker info` answers (needed by step 1's install check and
  step 5's container).
- **Step 1 (check).** In the checkout at R, logged to `step1-preflight.log`:
  `bash scripts/release/preflight.sh; gh run list --workflow ci.yml --branch main --event push --limit 1 --json headSha,conclusion,url`.
  The preflight must end with `preflight: every check passed`; the CI run shows `headSha` R and
  `conclusion` `success` (if the run is still going, `conclusion` is empty: the person waits for
  it to finish and runs step 1 again).
- **Step 2 (cannot be undone once step 4 is done).** The check right before, logged to
  `step2-check.log`: `grep -Fx 'preflight: every check passed'
  ~/ontoform-release-logs/step1-preflight.log; grep -c '^FAIL:'
  ~/ontoform-release-logs/step1-preflight.log; grep -o '"conclusion":"[a-z]*"\|"headSha":"[0-9a-f]*"'
  ~/ontoform-release-logs/step1-preflight.log; git status --short` (the first prints the line,
  the second prints `0`, the third prints `"conclusion":"success"` and `"headSha":"<R>"`, the
  status is empty, and the header's commit is R). Then `git tag -a v0.1.0 -m 'ontoform 0.1.0' && git push origin refs/tags/v0.1.0`,
  and, logged to `step2-tag.log`, `git rev-parse 'v0.1.0^{commit}'` (R).
- **Step 3 (release workflow).** The push starts `release.yml`. When it ends:
  `gh run list --workflow release.yml --event push --limit 1 --json databaseId,headSha,conclusion,url | tee ~/ontoform-release-logs/step3-run.json`,
  then `gh run view <databaseId> --log > ~/ontoform-release-logs/step3-run.log`. Green means
  `conclusion` `success`, `headSha` R, and all five jobs (`build` for the four targets and
  `release`) succeeded, each `build` job's `Smoke test` step included. **Recovery** if anything
  failed: `gh release delete v0.1.0 --yes` (if a draft exists),
  `git push origin :refs/tags/v0.1.0`, `git tag -d v0.1.0`; the logs of the failed attempt are
  moved, not overwritten (`mkdir ~/ontoform-release-logs/failed-<date> && mv
  ~/ontoform-release-logs/step* ~/ontoform-release-logs/failed-<date>/`), and Claude records them
  too; a fix goes in on a branch, and the sequence starts again from Stage B with a new R.
- **Step 4 (cannot be undone).** In a clean checkout of the tag, from which the publish then
  runs:
  ```text
  git clone --branch v0.1.0 https://github.com/DKDVE/ontoform.git ~/ontoform-v0.1.0
  cd ~/ontoform-v0.1.0
  git rev-parse HEAD                                    # R
  { date -u +%FT%TZ; git rev-parse HEAD
    gh run view <databaseId> --json headSha,conclusion,jobs \
      --jq '{headSha, conclusion, jobs: [.jobs[] | {name, conclusion, smoke: ([.steps[] | select(.name == "Smoke test") | .conclusion] | first)}]}'
    cargo +1.97.1 publish --dry-run --locked
    tar -xzOf target/package/ontoform-0.1.0.crate ontoform-0.1.0/.cargo_vcs_info.json
  } 2>&1 | tee ~/ontoform-release-logs/step4-dry-run.log   # "sha1" is R, no "dirty"
  ```
  and the file list, in the same clone (the header prints the commit of the tag):
  ```text
  { date -u +%FT%TZ; git rev-parse HEAD
    cargo +1.97.1 package --list --locked | sort > ~/ontoform-release-logs/step4-list.txt
    wc -l < ~/ontoform-release-logs/step4-list.txt                       # 69
    grep -v '^src/' ~/ontoform-release-logs/step4-list.txt
    grep -E '^src/[^/]+\.rs$' ~/ontoform-release-logs/step4-list.txt
    for d in bench check diff export extract ontology schema serve; do
      printf '%s %s\n' "$d" "$(grep -cE "^src/$d/.*\.rs$" ~/ontoform-release-logs/step4-list.txt)"
    done; } 2>&1 | tee ~/ontoform-release-logs/step4-list-check.log
  ```
  The checks right before: step 3 green, from the `gh run view` lines of `step4-dry-run.log`
  (`<databaseId>` from step 3): `headSha` R, `conclusion` `success`, five jobs `success`, and
  `smoke` `success` for each of the four `build` jobs; the dry run ends `aborting upload due to dry run` and
  says `Packaged 69 files`, with the same `warning: ignoring` lines as item 07's record
  (`docs/specs/07-publish-0-1.md:708-735`); the file list is item 07's
  (`docs/specs/07-publish-0-1.md:700-704`): 69 lines; outside `src/` exactly
  `.cargo_vcs_info.json`, `Cargo.lock`, `Cargo.toml`, `Cargo.toml.orig`, `LICENSE`, `README.md`;
  at the top of `src/` exactly `hash.rs`, `json.rs`, `main.rs`, `model_name.rs`, `modules.rs`; and
  the counts `bench 15`, `check 7`, `diff 5`, `export 6`, `extract 10`, `ontology 5`, `schema 3`,
  `serve 7`; the `.cargo_vcs_info.json` names R. Any difference stops the sequence before the
  publish. Then, with the person's own crates.io token (`cargo login` beforehand; never in the
  repository, never shown to Claude): `cargo +1.97.1 publish --locked 2>&1 | tee ~/ontoform-release-logs/step4-publish.log`.
- **Step 5 (cannot be undone in practice).** The checks right before, in the checkout at R:
  ```text
  { date -u +%FT%TZ; git rev-parse HEAD
  gh release view v0.1.0 --json isDraft,tagName,assets --jq '{isDraft, tagName, assets: [.assets[].name]}'
  git ls-remote origin 'refs/tags/v0.1.0^{}'            # R
  docker run --rm rust:1.97.1@sha256:b1b3c9c0d921d7fa0a6d1f9ec7e4eab87f8c8ec97644c3d791450f131dec813f \
    bash -euo pipefail -c 'cargo install --locked ontoform --version 0.1.0 && ontoform --version'
  gh release download v0.1.0 --dir ~/ontoform-release-logs/draft
  (cd ~/ontoform-release-logs/draft && sha256sum -c SHA256SUMS)
  } 2>&1 | tee ~/ontoform-release-logs/step5-checks.log
  ```
  The first shows `isDraft: true`, `tagName: v0.1.0` and the five files; the second prints R;
  the container prints `ontoform 0.1.0` (the image is `install-check.sh`'s, which has the C
  compiler the default build needs, `scripts/release/install-check.sh:7-10`); every line of
  `sha256sum -c` says `OK`. crates.io's index can lag a minute or so behind `cargo publish`: if
  the container's `cargo install` does not find 0.1.0, the person waits and runs the whole group
  again; only a complete run counts as the AC5 record. Then:
  `gh release edit v0.1.0 --draft=false`. The container run is also AC2's README check: it runs
  the README's command with `--version 0.1.0` (17.10) after step 4, in a clean container.

**Stage C — the pin commit, on a later branch (merge 2).** 17.8 names the branch
`feat/17-release-0-1-0`; merge 1 already took this branch's commits into `main`, so the pin
commit goes on a new branch of the same name, cut from `main` after step 5.

- C0. Claude, at `/next-feature` (Status `Plan approved`): first checks that the release exists
  (`git ls-remote origin 'refs/tags/v0.1.0^{}'` prints a commit, and
  `gh release view v0.1.0 --json isDraft` says `false`). If not, it stops and tells the person
  that steps 1 to 5 are pending. Otherwise: `git fetch origin`, `git switch main`, and checks
  that `git rev-parse main` equals `git rev-parse origin/main`; if not, it stops and asks the
  person to run `git pull --ff-only` (Claude does not pull). Then, if a local `feat/17-release-0-1-0` still exists,
  `git branch -d feat/17-release-0-1-0` (which refuses a branch not merged into `main`; if it
  refuses, Claude stops and asks); then `git switch -c feat/17-release-0-1-0 main`.
- C1 to C4: the Steps below. The branch ends `In progress`, because AC2 waits for Stage D.
- C5. Person: pushes the branch, opens the pull request, sees CI pass (including
  `example_pinned_to_release`, now run), and merges it (**merge 2**). The branch is merged at
  `In progress`, by the person's order: the pin commit is merged before step 7 (17.8, Release
  sequence), and AC2 is recorded after it (Stage E).

**Stage D — step 7, the person.** After merge 2: creates the test repository of answer 6, with
the example copied from `main`, and opens its pull request from a branch of that repository,
not from a fork (from a fork the Action posts no comment, `examples/github-action/ontology-diff.yml:5`); the five jobs of its first workflow
run, one per runner type, are AC2's, and E1 records each job's URL. Each job posts or updates the
pull request's comment, so several jobs racing may leave more than one comment; that is
expected and is not a failure of AC2. The person sends Claude the run URL (`gh run view <id> --log` output may be saved
to `~/ontoform-release-logs/step7-runs.log`). The README's command for AC2 already ran in step 5.

**Stage E — records of step 7 (merge 3).** Claude cuts `feat/17-release-0-1-0` from `main`
again (as in C0), records AC2 (E1), sets `Ready to merge`. The person merges it (**merge 3**)
and sets `Done`.

### Test plan

| Criterion | Checked by | Recorded |
|---|---|---|
| AC1 | Step 3's run: `conclusion` `success` on R, the four `build` jobs' `Smoke test` steps (each runs `ontoform check` on the ACME example, `.github/workflows/release.yml:58-66`), and the release's four archives | C2: run URL, job list, each smoke test's `check` output line |
| AC2 | Stage D's five runs (log lines listed in answer 6) and step 5's container run | Container output in C2; runs in E1 |
| AC3 | The commands below, run by Claude in C2 (all read-only) | C2 |
| AC4 | `tests/release.rs::example_pinned_to_release` (un-ignored) and `tests/release.rs::no_placeholder_sha_outside_example`; `git grep -nE '(^|[^0-9A-Fa-f])0{40}([^0-9A-Fa-f]|$)'` finds nothing; `test "$(git rev-parse 'v0.1.0^{commit}')" = "$(sed -n 's/.*DKDVE\/ontoform@\([0-9a-f]\{40\}\).*/\1/p' examples/github-action/ontology-diff.yml)"` exits 0 | C3, C4 |
| AC5 | The saved logs of the checks before steps 2, 4 and 5, each with date and commit | C2 |

AC3's commands (answer 7):

```text
gh release view v0.1.0 --json isDraft,tagName,assets --jq '{isDraft, tagName, assets: [.assets[].name]}'
gh release download v0.1.0 --dir "$scratch/public" && (cd "$scratch/public" && sha256sum -c SHA256SUMS)
curl -sS -o /dev/null -w '%{http_code}\n' \
  -H 'User-Agent: ontoform-release-check (https://github.com/DKDVE/ontoform)' \
  https://crates.io/api/v1/crates/ontoform/0.1.0                          # 200
curl -fsSL -H 'User-Agent: ontoform-release-check (https://github.com/DKDVE/ontoform)' \
  -o "$scratch/ontoform-0.1.0.crate" https://static.crates.io/crates/ontoform/ontoform-0.1.0.crate
tar -xzOf "$scratch/ontoform-0.1.0.crate" ontoform-0.1.0/.cargo_vcs_info.json   # git.sha1
git rev-parse 'v0.1.0^{commit}'                                           # equal to git.sha1
```

`$scratch` is a fresh temporary directory outside the repository. `isDraft` must be `false` and
the assets the four archives and `SHA256SUMS`.

The pin commit's test comes first: with the `#[ignore]` removed and the zeros still in place,
`cargo test --test release example_pinned_to_release` fails with `still the placeholder`; the
pinned SHA makes it pass. No proptest: nothing here has an input space.

### Cache and determinism

No LLM call is added or changed, no replay cache is touched, and `ontoform check` is untouched.
`cargo test` stays offline: `example_pinned_to_release` reads only `Cargo.toml` and the example.

### Binary size and build time

No dependency is added and no build input changes (`git diff main...HEAD -- src Cargo.toml
Cargo.lock` is empty on every branch of this item, checked in C4), so the stripped release binary
cannot change. As CLAUDE.md asks, C4 still runs `scripts/release/measure-size.sh` on `main` and on
the branch and records both outputs (date, commit, bytes for the default and the
`--no-default-features` build). One more
test runs in `cargo test` (`example_pinned_to_release`, a file read).

### Steps

Claude's commits, each on `feat/17-release-0-1-0`:

- **A1.** `docs(specs): item 17 plan in review` — this How, Status, index. (This stage.)
- **C1.** `docs(specs): item 17 in progress` — Status `In progress`, index.
- **C2.** `docs(specs): item 17 release records` — a `### Release records` section: step 1's
  preflight log; step 2's tag log; step 3's run (AC1); step 4's dry-run log and
  `.cargo_vcs_info.json`; step 5's checks (AC5 for steps 2, 4 and 5; the README part of AC2);
  AC3's command output. Each with date and commit.
- **C3.** `fix(example): pin the Action to the v0.1.0 commit` — the `#[ignore]` removed (test
  fails), then the SHA and comment (test passes); `cargo check`, `cargo test --test release`.
- **C4.** `docs(specs): item 17 pin checked` — `/verify` passes; the rust-reviewer on
  `git diff main...HEAD`, blocking issues fixed; the AC4 commands' output; the empty `src` diff
  and the two `measure-size.sh` outputs;
  AC1, AC3, AC4, AC5 ticked with their checks; Status stays `In progress` (AC2 waits for Stage D).
- **E1.** `docs(specs): item 17 AC2 runs, ready to merge` — on the branch cut again after merge 2:
  the five runs' URLs and the log lines of answer 6; AC2 ticked; `/verify`; the rust-reviewer
  on `git diff main...HEAD` (a spec-only diff), blocking issues fixed; Status `Ready to merge`,
  index.

### Plan risks

- **Draft releases and `gh`.** `gh release view` and `gh release download` find a draft by tag
  through the person's authenticated `gh`; if either does not find it, `gh release list` shows
  the draft, and the check is done on the asset list it gives. This needs no change to any step.
- **The fallback log** shows the `cargo install` command with `$VERSION` and the value in the
  step's `env`, not the expanded command (`action.yml:75-77`). An expanded line would need a
  change to `action.yml`, which this item does not make (Non-goals). The person decided that
  this counts as the log showing AC2's fallback command (Question 1 below, 2026-12-28).
- **The test repository's first run** must be the recorded one (answer 6: the Action's cache).
- **A gate step runs for the first time.** Once `v0.1.0` exists, `verify.sh`'s "codes stable
  since the last release" step compares `tests/fixtures/codes.txt` with the tag's copy
  (`.claude/scripts/verify.sh:141-161`); until now it was skipped. It runs in C4 and E1 and in
  merge 2's CI, which fetches tags (`.github/workflows/ci.yml:21-23`). It should pass, since this
  item does not change that file; C0 confirms after `git fetch origin` that the local tag
  `v0.1.0` exists, so the local `/verify` runs the step too.
- **A failure in Stage D** means a 0.1.1 (Risks: "a failure in AC2's runs needs a 0.1.1"), which
  is a new item, not a re-run of this one.

### Question for the person

1. (plan stage, **decided by the person, 2026-12-28**) AC2's fallback log: the `cargo install` step's header shows
   `cargo install --locked ontoform --version "$VERSION" --no-default-features` and its `env`
   block shows `VERSION: 0.1.0`, followed by cargo's `Installing ontoform v0.1.0` (Plan risks).
   The plan counts these together as the log showing AC2's fallback command. If you want the
   expanded command line itself, that needs a change to `action.yml` and so a 0.1.1, outside
   this item, and AC2 cannot be ticked in this item.

   **Decision (the person, 2026-12-28):** accepted. AC2's log evidence for the fallback run is
   these three together: the fallback command as written in the step's header
   (`cargo install --locked ontoform --version "$VERSION" --no-default-features`),
   `VERSION: 0.1.0` in the step's settings, and cargo's own `Installing ontoform v0.1.0` and
   ``Installed package `ontoform v0.1.0` `` lines. No change to `action.yml`. E1 records all
   three from the fallback job's log.

### Release records

Recorded by Claude on 2026-12-28 (C2) from the person's logs in `~/ontoform-release-logs/`. Each check log
starts with the UTC time and the commit it ran at; R is
`85377cad53520e90b50438ec7e03d7c83ddf14e9`, `main`'s head after merge 1 (pull request #20).
Long outputs are cut to their checked lines; nothing else is changed.

**Step 1 — preflight on R** (`step1-preflight.log`, 2026-12-28T06:28:55Z, R). Every check
passed: clean tree; `HEAD` equals `origin/main`; version is 0.1.0; no tag `v0.1.0` locally or on
`origin`; the gate with `--locked` (its "codes stable since the last release" step ran before any
tag existed); the package check (AC1); the install check (AC2), in Docker on this machine; the
replay check (AC9); the crate name free on crates.io; dag-agent states its key-derivation policy.
The log ends:

```text
preflight: every check passed
[{"conclusion":"success","headSha":"85377cad53520e90b50438ec7e03d7c83ddf14e9","url":"https://github.com/DKDVE/ontoform/actions/runs/52239150321"}]
```

**Step 2 — check before the tag (AC5)** (`step2-check.log`, 2026-12-28T06:56:33Z, R):

```text
2026-12-28T06:56:33Z
85377cad53520e90b50438ec7e03d7c83ddf14e9
2026-12-28T06:28:55Z
85377cad53520e90b50438ec7e03d7c83ddf14e9
preflight: every check passed
0
"conclusion":"success"
"headSha":"85377cad53520e90b50438ec7e03d7c83ddf14e9"
```

The `git status --short` output is empty (no line after the `headSha` line). The tag was then
pushed; `step2-tag.log` (2026-12-28T06:57:06Z, `HEAD` R) gives `git rev-parse
'v0.1.0^{commit}'` = R. The tag is annotated (tag object `e13cc6fc47a71a81793922fae5cddc4006ad145b`).

**Step 3 — the release workflow (AC1)**: run
<https://github.com/DKDVE/ontoform/actions/runs/52243627970> (`step3-run.json`: `conclusion`
`success`, `headSha` R). From `step3-run.log`, each build job's `Smoke test` step ran
`ontoform check` on the ACME example, which printed its one expected warning and exited 0:

| Job | Smoke test output (time, UTC) |
|---|---|
| build (x86_64-unknown-linux-gnu, ubuntu-24.04) | `examples/acme/ontology.toml:53:1: warning[abstract-concept]: concept \`party\` has no table, so it is abstract` (07:01:02) |
| build (x86_64-apple-darwin, macos-15-intel) | same line (07:09:47) |
| build (aarch64-apple-darwin, macos-15) | same line (07:00:54) |
| build (x86_64-pc-windows-msvc, windows-2025) | same line (07:02:46) |

The `release` job wrote `SHA256SUMS` and created the draft:

```text
b96f0121e7ebdb30acda9f18408214a794ca99c26f54a302ece0f08c7458b424  ontoform-0.1.0-aarch64-apple-darwin.tar.gz
ac935841c8226550a24338d0650d4ce4671f25d25a452df44610190af5990798  ontoform-0.1.0-x86_64-apple-darwin.tar.gz
1807594f2af45c011b6f34e37782be2a4e6d84c7e2a9467ab5144e1f8c2d6767  ontoform-0.1.0-x86_64-unknown-linux-gnu.tar.gz
542fb8602886f49e1484072fab29344ec05073597e287108cbd20baaf33622c3  ontoform-0.1.0-x86_64-pc-windows-msvc.zip
```

**Step 4 — checks before `cargo publish` (AC5)**, in the clean clone `~/ontoform-v0.1.0` of the
tag.

`step4-dry-run.log` (2026-12-28T07:15:00Z, R): step 3's result, then the dry run.

```text
{"conclusion":"success","headSha":"85377cad53520e90b50438ec7e03d7c83ddf14e9","jobs":[{"conclusion":"success","name":"build (aarch64-apple-darwin, macos-15)","smoke":"success"},{"conclusion":"success","name":"build (x86_64-pc-windows-msvc, windows-2025)","smoke":"success"},{"conclusion":"success","name":"build (x86_64-unknown-linux-gnu, ubuntu-24.04)","smoke":"success"},{"conclusion":"success","name":"build (x86_64-apple-darwin, macos-15-intel)","smoke":"success"},{"conclusion":"success","name":"release","smoke":null}]}
    Updating crates.io index
   Packaging ontoform v0.1.0 (/root/ontoform-v0.1.0)
[15 `warning: ignoring …` lines: the library, the 12 tests and the 2 benches, as in item 07's record]
    Updating crates.io index
    Packaged 69 files, 795.9KiB (202.7KiB compressed)
   Verifying ontoform v0.1.0 (/root/ontoform-v0.1.0)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2m 52s
   Uploading ontoform v0.1.0 (/root/ontoform-v0.1.0)
warning: aborting upload due to dry run
tar (child): target/package/ontoform-0.1.0.crate: Cannot open: No such file or directory
```

`step4-list-check.log` (2026-12-28T07:17:56Z, R): 69 files; outside `src/` exactly
`.cargo_vcs_info.json`, `Cargo.lock`, `Cargo.toml`, `Cargo.toml.orig`, `LICENSE`, `README.md`; at
the top of `src/` exactly `hash.rs`, `json.rs`, `main.rs`, `model_name.rs`, `modules.rs`; counts
`bench 15`, `check 7`, `diff 5`, `export 6`, `extract 10`, `ontology 5`, `schema 3`, `serve 7`. This is
item 07's list.

**Deviation 1 (the person, 2026-12-28).** The plan's `tar -xzOf
target/package/ontoform-0.1.0.crate …` in the dry-run group failed (last line above):
`cargo publish --dry-run` does not leave the archive at that path. In the same clean clone the
person ran `cargo +1.97.1 package --locked --no-verify` and read `.cargo_vcs_info.json` from that
archive instead. `step4-vcs-info.log` (2026-12-28T07:19:52Z, R):

```text
    Packaged 69 files, 795.9KiB (202.7KiB compressed)
-rw-r--r-- 1 root root 207609 Dec 28 07:20 target/package/ontoform-0.1.0.crate
{
  "git": {
    "sha1": "85377cad53520e90b50438ec7e03d7c83ddf14e9"
  },
  "path_in_vcs": ""
}
```

`sha1` is R, and there is no `"dirty"` key. The `.crate` is 207,609 bytes, and crates.io reports
`crate_size` 207609 for the published 0.1.0 (AC3 below), so the archive checked is, by size, the
one published. Byte equality was not checked: the person compared sizes, and below Claude compares
the published `.crate`'s `.cargo_vcs_info.json`. This check ran from 07:19:52Z and its log was last
written at 07:20:00Z (file time); crates.io records the upload at 2026-12-28T07:20:47Z
(`created_at`), so it ran before the publish.

**Step 4 — `cargo +1.97.1 publish --locked`** (`step4-publish.log`; this log has no time and
commit header, as the plan wrote it): the same 15 `warning: ignoring` lines, `Packaged 69 files,
795.9KiB (202.7KiB compressed)`, `Verifying` (finished in 7.97s, the dry run's build reused),
`Uploaded ontoform v0.1.0 to registry \`crates-io\``, `Published ontoform v0.1.0 at registry
\`crates-io\``.

**Step 5 — checks before publishing the release (AC5, and the README part of AC2)**
(`step5-checks.log`, 2026-12-28T07:21:53Z, R). Cut to the checked lines (left out: cargo's
`Compiling`, `Downloading crates …` and `Downloaded` lines, and two further `Updating crates.io
index` lines):

```text
{"assets":["ontoform-0.1.0-aarch64-apple-darwin.tar.gz","ontoform-0.1.0-x86_64-apple-darwin.tar.gz","ontoform-0.1.0-x86_64-pc-windows-msvc.zip","ontoform-0.1.0-x86_64-unknown-linux-gnu.tar.gz","SHA256SUMS"],"isDraft":true,"tagName":"v0.1.0"}
85377cad53520e90b50438ec7e03d7c83ddf14e9	refs/tags/v0.1.0^{}
    Updating crates.io index
  Installing ontoform v0.1.0
    Finished `release` profile [optimized] target(s) in 6m 19s
  Installing /usr/local/cargo/bin/ontoform
   Installed package `ontoform v0.1.0` (executable `ontoform`)
ontoform 0.1.0
ontoform-0.1.0-aarch64-apple-darwin.tar.gz: OK
ontoform-0.1.0-x86_64-apple-darwin.tar.gz: OK
ontoform-0.1.0-x86_64-unknown-linux-gnu.tar.gz: OK
ontoform-0.1.0-x86_64-pc-windows-msvc.zip: OK
```

The log does not print the image; the plan's command runs
`rust:1.97.1@sha256:b1b3c9c0d921d7fa0a6d1f9ec7e4eab87f8c8ec97644c3d791450f131dec813f`, and the
install path `/usr/local/cargo/bin` fits that image. The command is the README's with `--version 0.1.0` (17.10): `cargo install --locked ontoform
--version 0.1.0`, after step 4. The release was then published (`step5-publish.log`:
<https://github.com/DKDVE/ontoform/releases/tag/v0.1.0>).

**Deviation 2 (the person, 2026-12-28; not in the plan).** Before publishing, the person set the
release title to `ontoform 0.1.0` (the workflow had set `v0.1.0`) and its notes from
`~/ontoform-release-logs/release-notes.md`. The step 5 checks ran before this edit and covered
the assets, not the title or notes. The notes' benchmark numbers name the benchmark (ACME
Insurance), the run count (44 questions × 5 runs), the model (`openai:gpt-oss-120b`), the dates
(schema arm 2026-12-22, the others 2026-12-25) and the cache (`bench/cache/`), and match the
README's table (`README.md:332-334`: 36.8%, 43.6%, 39.1%) and its quadrant text (`README.md:374`:
from 4% to 24%). They also say that none of the differences is statistically real yet and that
the generated ontology did worse on two of the four quadrants.

**AC3 — the published release and crate**, run by Claude on 2026-12-28T07:31:19Z at `31e2d06`
(this branch; all reads):

```text
{"assets":["ontoform-0.1.0-aarch64-apple-darwin.tar.gz","ontoform-0.1.0-x86_64-apple-darwin.tar.gz","ontoform-0.1.0-x86_64-pc-windows-msvc.zip","ontoform-0.1.0-x86_64-unknown-linux-gnu.tar.gz","SHA256SUMS"],"isDraft":false,"tagName":"v0.1.0"}
ontoform-0.1.0-aarch64-apple-darwin.tar.gz: OK
ontoform-0.1.0-x86_64-apple-darwin.tar.gz: OK
ontoform-0.1.0-x86_64-unknown-linux-gnu.tar.gz: OK
ontoform-0.1.0-x86_64-pc-windows-msvc.zip: OK
200
207609
{
  "git": {
    "sha1": "85377cad53520e90b50438ec7e03d7c83ddf14e9"
  },
  "path_in_vcs": ""
}
85377cad53520e90b50438ec7e03d7c83ddf14e9
{'num': '0.1.0', 'crate_size': 207609, 'created_at': '2026-12-28T07:20:47.22203Z', 'rust_version': '1.97.1', 'yanked': False}
```

In order: the release is published with the four archives and `SHA256SUMS`; every archive
matches `SHA256SUMS`; the crates.io API answers 200 for ontoform 0.1.0; the published `.crate`
is 207,609 bytes; its `.cargo_vcs_info.json` names R; `git rev-parse 'v0.1.0^{commit}'` is R.
The last line, from the same API (not in the plan), gives the size, upload time and MSRV.

### Pin commit checks (C4)

Run by Claude on 2026-12-28 on `feat/17-release-0-1-0`.

**AC4**, at `29f2c6c` with the pin in the working tree (committed unchanged as `04159cf`):

```text
2026-12-28T07:33:37Z
29f2c6cc689ebda3d441755a8003281ba81e2f50
git grep exit: 1
compare exit: 0
```

`git grep -nE '(^|[^0-9A-Fa-f])0{40}([^0-9A-Fa-f]|$)'` finds no tracked line (exit 1, no
output); the example's `uses:` SHA equals `git rev-parse 'v0.1.0^{commit}'` (exit 0).
`cargo test --test release`: 6 passed, 0 ignored, `example_pinned_to_release` and
`no_placeholder_sha_outside_example` included. Before the pin, with only the `#[ignore]`
removed, `example_pinned_to_release` failed with `still the placeholder` (C3).

**`/verify`** passed: `verify: all checks passed (fmt, clippy, tests, check build, export
build, diff build, shipped trees, serve build, MSRV, codes, replay)`. Its "codes stable since the
last release" step now compares against `v0.1.0` (no longer `no release tag yet: skipped`) and
passes. A first run failed 4 tests of `tests/eval.rs` with `this ontoform was built without the
\`eval\` feature`: the rust-reviewer ran `cargo test --test release` in the same `target/` at the
same time and rebuilt the binary without the feature. Run again alone, it passed.

**Rust-reviewer** on `git diff main...HEAD` (C1 to C3): no blocking issue. Its suggestions were
applied: wording in the records above (which log lines are left out, the step 5 image, the
step 4 file time, "each check log") and the doc comment of `no_placeholder_sha_outside_example`,
which no longer says the pin is still to come. It also noted that the test's exemption for the
example's `uses:` line (then `tests/release.rs:405-406`) now matched nothing. At the person's
request (2026-12-28) it is removed, so `no_placeholder_sha_outside_example` fails on a 40-zero run
in any tracked text file, the example's `uses:` line included, and checks AC4's first clause by
itself. The unit cases in `tests/release.rs::checks_reject_bad_variants` follow: a 40-zero SHA on
the example's `uses:` line is now a hit, and a pinned one is not. `cargo test --test release`:
6 passed; `cargo clippy --all-targets -- -D warnings` clean.

**Binary size**: `git diff main...HEAD -- src Cargo.toml Cargo.lock` is empty.
`scripts/release/measure-size.sh` (stripped release binary, x86_64-unknown-linux-gnu):

| Commit | Date | default | `--no-default-features` |
|---|---|---:|---:|
| `85377ca` (`main`, R) | 2026-12-28 | 11,304,408 bytes | 3,539,736 bytes |
| `04159cf` (this branch) | 2026-12-28 | 11,304,408 bytes | 3,539,736 bytes |

**Criteria.** Met and ticked: AC1 (Release records, step 3: run 52243627970, four smoke checks),
AC3 (Release records, AC3), AC4 (`tests/release.rs::example_pinned_to_release`,
`tests/release.rs::no_placeholder_sha_outside_example`, and the commands above), AC5 (Release
records, steps 2, 4 and 5, each with date and commit; step 4 with deviation 1). Not met: AC2. Its
README part is recorded (step 5's container run), but its five Action runs wait for Stage D,
after merge 2. Status stays `In progress`.

### Stage D runs and AC2 (E1)

Recorded by Claude on 2026-12-28 from
`gh run view 52259698612 --repo DKDVE/ontoform-action-check --json …` and `--log` (colour codes
stripped). Run <https://github.com/DKDVE/ontoform-action-check/actions/runs/52259698612>: event
`pull_request`, pull request DKDVE/ontoform-action-check#1 from the branch `test-change`
(head `e335cbc`, base `6224ee4`), created 2026-12-28T08:47:03Z, the Action used at
`DKDVE/ontoform@85377cad53520e90b50438ec7e03d7c83ddf14e9`, `version: 0.1.0`. The first and only
run of that workflow in that repository. Run conclusion: `failure` (windows-2025).

| Runner | Job | Result | Evidence in the log |
|---|---|---|---|
| ubuntu-24.04 | [161610250127](https://github.com/DKDVE/ontoform-action-check/actions/runs/52259698612/job/161610250127) | success | `downloaded ontoform 0.1.0 for x86_64-unknown-linux-gnu`; the `cargo install` step `outcome=skipped`; `ontoform 0.1.0` |
| macos-15-intel | [161610250413](https://github.com/DKDVE/ontoform-action-check/actions/runs/52259698612/job/161610250413) | success | `downloaded ontoform 0.1.0 for x86_64-apple-darwin`; `cargo install` skipped; `ontoform 0.1.0` |
| macos-15 | [161610250226](https://github.com/DKDVE/ontoform-action-check/actions/runs/52259698612/job/161610250226) | success | `downloaded ontoform 0.1.0 for aarch64-apple-darwin`; `cargo install` skipped; `ontoform 0.1.0` |
| windows-2025 | [161610249767](https://github.com/DKDVE/ontoform-action-check/actions/runs/52259698612/job/161610249767) | **failure** | the download step failed on the checksum comparison (below); every later step skipped |
| ubuntu-24.04-arm (fallback) | [161610250243](https://github.com/DKDVE/ontoform-action-check/actions/runs/52259698612/job/161610250243) | success | the fallback, below |

On each successful job the Action then ran `ontoform check` (exit code 0, the `party` warning)
and `ontoform diff` (exit code 1: `concept \`claim\` changed`, the description line), and its
`run.sh` step ended `success`.

**The fallback run (ubuntu-24.04-arm)**: the three pieces of evidence agreed with the person
(Question 1, 2026-12-28), from job 161610250243:

```text
08:47:19.2242438Z no prebuilt ontoform for Linux/ARM64; installing with cargo install
08:47:19.6051789Z cargo install --locked ontoform --version "$VERSION" --no-default-features
08:47:19.6076240Z   VERSION: 0.1.0
08:47:19.7406377Z   Installing ontoform v0.1.0
08:48:19.4921802Z    Installed package `ontoform v0.1.0` (executable `ontoform`)
08:48:22.3350959Z ontoform 0.1.0
```

The command as written in the step, `VERSION: 0.1.0` in the step's settings, and cargo's
`Installing ontoform v0.1.0` and ``Installed package `ontoform v0.1.0` `` lines; then
`ontoform --version` prints `ontoform 0.1.0`.

**The Windows failure (windows-2025), job 161610249767:**

```text
08:47:17.6763034Z ##[error]ontoform: ontoform-0.1.0-x86_64-pc-windows-msvc.zip does not match SHA256SUMS (expected 542fb8602886f49e1484072fab29344ec05073597e287108cbd20baaf33622c3, got \542fb8602886f49e1484072fab29344ec05073597e287108cbd20baaf33622c3)
08:47:17.6784723Z ##[error]Process completed with exit code 1.
```

Cause: `action/download.sh:70` hashes `"$work/$archive"`, a path under `$RUNNER_TEMP`, which on
Windows is a Windows path with backslashes (`action/download.sh:20,45`; the job's temporary
directory is `D:\a\_temp\…`). GNU `sha256sum` escapes a file name that contains a backslash and
then starts its output line with `\`, so `awk '{ print $1 }'` takes `\<hash>` instead of the
hash. Reproduced by Claude on GNU coreutils 9.4: `sha256sum 'a\b'` prints `\2d71…  a\\b`, and
`sha256sum < 'a\b'` prints `2d71…  -`. The archive itself is correct: the hash after the `\` is
the release's `SHA256SUMS` line for it (Release records, step 3), and step 5's and AC3's
`sha256sum -c` passed on it. The stand-in tests (`tests/action.rs::action_scripts_behave`) did
not catch this: their Windows case runs with a Unix `RUNNER_TEMP` (`tests/action.rs:771`),
which has no backslash. Item 07's Build notes 2 left Windows extraction to these runs. The
Action never reaches the Windows archive's extraction (`7z`), so that part of the Windows path
is still unproven.

**AC2, decided by the person (2026-12-28):** recorded as met on four of the five runners:
the download on x86_64 Linux and both macOS runners, the fallback on ubuntu-24.04-arm, and the
README's command (step 5's clean container, Release records). **It is not met on x86_64 Windows:**
the Action at `85377ca` fails there, whatever its `version` input: observed once, in run
52259698612, and expected on every run from the cause, which is deterministic and was
reproduced. The bug is in the Action's script, not in the binary, so the fix is a new Action
commit, released with 0.1.1 under item 19 (`docs/specs/BACKLOG.md`), which repeats this
five-runner check on 0.1.1.
Until then, a Windows user of the Action at v0.1.0 gets a failed step, not a fallback: a checksum
mismatch is not a fallback by design (`action/download.sh:9-10`).

**E1 checks**, 2026-12-28, on `feat/17-release-0-1-0` cut from `main` at `f24af56` (after merge
2). `/verify`: `verify: all checks passed (fmt, clippy, tests, check build, export build, diff
build, shipped trees, serve build, MSRV, codes, replay)`. The rust-reviewer on
`git diff main...HEAD` (this record, the status and the index; spec only): no blocking issue;
it checked every quoted log line and cited line against the run and the code. Its suggestions
were applied (the Windows wording above, the item 07 citation, these results, item 19 committed
on this branch). AC1 to AC5 are ticked. Status `Ready to merge`.
