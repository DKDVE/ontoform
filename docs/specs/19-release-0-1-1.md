# 19 — Release 0.1.1: the Action's checksum on Windows

**Status:** Ready to merge
**Backlog item:** 19 · **Depends on:** 17 (its release sequence), 18 (extract fixtures need no edit on a version bump)

Sources cited below: the files of this repository at `main` `de92a3c`;
`docs/specs/17-release-0-1-0.md` (item 17, Done), `docs/specs/18-version-independent-fixtures.md`
(item 18, Done) and `docs/specs/12-ci.md` (item 12, Done); the GitHub API's answer for the release
`v0.1.0` (`gh api repos/DKDVE/ontoform/releases/tags/v0.1.0`, read 2026-12-28), which has no
`path:line`.

## What

A user of the GitHub Action on an x86_64 Windows runner gets the prebuilt ontoform binary,
checked against the release's `SHA256SUMS`, as users on Linux and macOS runners already do. Today
the Action at v0.1.0 fails there on every run. ontoform 0.1.1 ships the fixed Action: crates.io
lists 0.1.1, the GitHub Release `v0.1.1` carries the four archives and `SHA256SUMS`, and the
example workflow pins the Action to `v0.1.1`'s commit. This repository's CI gains a Windows job
that runs the Action's script tests under Git Bash on `windows-2025`, so a script that only works
on Unix paths can no longer be merged unnoticed. The release checks read the version from
`Cargo.toml`, so the next release needs no edit to them. The binary itself does not change
beyond its version.

## Why

- **Problem:** `action/download.sh:70` hashes the archive by its path,
  `sha256sum "$work/$archive"`, and takes the first field with `awk` (`:72` does the same with
  `shasum -a 256`). `$work` is under `$RUNNER_TEMP` (`action/download.sh:20,45`), which on Windows
  is a path with backslashes. GNU `sha256sum` escapes such a file name and starts its output line
  with `\`, so the first field is `\<hash>`, and the comparison at `action/download.sh:76` fails.
  Item 17's five-runner check saw exactly this on `windows-2025`
  (`docs/specs/17-release-0-1-0.md:810-814`, run 52259698612, job 161610249767); Claude reproduced
  it on GNU coreutils 9.4 (`docs/specs/17-release-0-1-0.md:816-823`). A checksum mismatch is not a
  fallback, by design (`action/download.sh:9-10`), so a Windows user gets a failed step, not a
  `cargo install`.
- **Why the tests missed it:** `tests/action.rs::download_cases` (`tests/action.rs:1241-1339`)
  runs the Windows case with a Unix `RUNNER_TEMP`, the test's temporary directory
  (`tests/action.rs:771`), which has no backslash. And CI runs only on `ubuntu-24.04`
  (`.github/workflows/ci.yml:17`), so the scripts never run on Windows before a release.
- **The extraction is unproven too:** the Windows branch extracts with `7z`
  (`action/download.sh:81-82`). The 0.1.0 run failed before it (`docs/specs/17-release-0-1-0.md:827-828`),
  and the tests replace `7z` with a stub that untars a gzipped tar (`tests/action.rs:687-700`), so
  `7z` has never extracted a real `.zip` under the Action.
- **The release checks name 0.1.0:** `scripts/release/preflight.sh:34-38` requires
  `Cargo.toml`'s version to be `0.1.0`, and `:40-48` checks the tag `v0.1.0` literally (check names
  at `:76-77`). A 0.1.1 preflight fails on the first and checks the wrong tag with the second.
- **The README and the 0.1.0 release notes carry a known-issue note:** `README.md:268-270` tells
  Windows users to use another runner until 0.1.1; the v0.1.0 release notes end with a
  "Known issue" paragraph saying "Fixed in 0.1.1" (GitHub API, read 2026-12-28; the release is not
  immutable, `"immutable": false`).
- **Who hits it:** the Action's users on Windows runners; readers of the README; the maintainer
  cutting the next release, who today must edit `preflight.sh`.
- **Cost of not doing it:** one of the four platforms the release promises (`README.md:252-254`)
  stays broken in the Action, and the README keeps a note that says the fix is coming.

## Decisions

Decisions of the person, 2026-12-28, given with the request for this spec:

- **19.1 — The Windows job.** It runs only the Action's script tests (`tests/action.rs`), in a
  workflow file of its own: item 12's tests require `ci.yml` to hold exactly one gate job and no
  other line naming `cargo` (`tests/ci.rs:48-89`, `tests/ci.rs:17-36`). Read-only permissions, every action pinned by
  SHA, on every pull request and every push to `main`. Its `timeout-minutes` comes from a
  measured run: the cold run time plus 50%, rounded up to a whole multiple of 5 minutes, as in
  item 12 (`docs/specs/12-ci.md:521-522`). (Note by Claude, 2026-12-28: the cited tests check
  one gate *step*, `GATE_STEP` (`tests/ci.rs:20`, checked at `tests/ci.rs:57-65`), and that no other line of `ci.yml` names
  `cargo` (`tests/ci.rs:71-81`); they do not count jobs. Either way, a `cargo test --test action`
  line in `ci.yml` would fail them.)
- **19.2 — The Windows job proves `7z` too.** A stand-in `.zip` goes through `download.sh`'s real
  extraction path with the runner's `7z`, not only through the checksum step.
- **19.3 — Release checks read the version.** `preflight.sh` and its version and tag checks read
  the version from `Cargo.toml` instead of a hard-coded `0.1.0`, so a later release needs no edit
  there. The extract fixtures need nothing (item 18; its AC1 bumped the version to 0.1.1 in a
  scratch copy and `cargo test --test extract` passed, `docs/specs/18-version-independent-fixtures.md`,
  AC1).
- **19.4 — The pin, the README and the old notes.** The example's pin moves to the commit of the
  tag `v0.1.1`, with its comment saying `v0.1.1`. After 0.1.1 is public, the v0.1.0 release notes
  get a line pointing to 0.1.1. The README's "Known issue in 0.1.0" note (`README.md:268-270`) is
  removed, as decided when it was added (`docs/specs/BACKLOG.md`, item 19).
- **19.5 — The release sequence.** The release reuses item 17's staged sequence, Stages A to E
  (`docs/specs/17-release-0-1-0.md:319-443`), with the same check right before each step that
  cannot be undone (pushing the tag, `cargo publish`, publishing the release).

Answers of the person to this spec's Open questions 1 and 2, 2026-12-28:

- **19.6 — What `example_pinned_to_release` requires (Open question 1, option (a)).** The
  example's pin names the highest existing `v*` tag that is not above `Cargo.toml`'s version, and
  the pinned SHA is that tag's commit. On R (`Cargo.toml` 0.1.1, newest tag `v0.1.0`) the `v0.1.0`
  pin passes; once `v0.1.1` exists, the test requires the pin commit. No `#[ignore]` toggling.
- **19.7 — Preflight's crates.io and version checks (Open question 2).** The "crate name free on
  crates.io" check is dropped: the name is ours permanently. Preflight instead checks that this
  version is not yet on crates.io (a 404 for ontoform's version, sent with an identifying
  `User-Agent`; any other status fails the check), and that the version is strictly higher than
  the newest `v*` tag, by semver comparison.

## Release sequence

Item 17's sequence (19.5), with `0.1.0` read as `0.1.1` and these differences. The exact commands
are written out in this item's How, as item 17's were. R is `main`'s head when step 1 runs.

1. **Stage A** merges this spec, its plan and every code change of this item that the release
   contains (the fix in `download.sh`, the tests, the Windows workflow, `preflight.sh`, the version
   bump in `Cargo.toml` and `Cargo.lock`, the README note removed). The Windows job's measured
   timeout (19.1) is set before Stage A's merge, so R carries it.
2. **Stage B**, steps 1 to 5, the person's, on R: as item 17, with `preflight.sh` reading the
   version (19.3) and running 19.7's checks, and CI green on R for both workflows, the gate and the Windows job.
3. **Stage C**, Claude's pin commit after step 5: the example's `uses:` SHA, its comment and its
   `version:` input name 0.1.1 (19.4).
4. **Stage D**, the person's: item 17's five-runner check repeated on 0.1.1, in the same test
   repository (`DKDVE/ontoform-action-check`), with the example copied from `main` after Stage C's
   merge. Then the line in the v0.1.0 release notes (19.4).
5. **Stage E**, Claude's: the records, the criteria, `Ready to merge`.

## Effect on the three goals

| Goal | Effect (+ / 0 / −) | Reason |
|---|---|---|
| Reproducible | + | The Action works on the fourth platform it claims, and the Windows job runs its scripts on Windows on every pull request. 0.1.1 is published from a tagged commit with its `Cargo.lock`, as 0.1.0 was. |
| Lightweight | − | One more CI job per pull request and push to `main`, on a Windows runner. Contained: it runs one test file only (19.1), its time is measured and capped by `timeout-minutes` (AC5), and nothing is added to the crate, its dependencies or the binary (AC14). |
| Honest numbers | 0 | No benchmark number, cache or report changes. If 0.1.1's release notes repeat 0.1.0's benchmark numbers, they name model, date, run count and cache as those did. |

## Non-goals

- Any change under `src/`, or to the binary beyond its version string.
- Any change to `ci.yml` (19.1) or to the release workflow `.github/workflows/release.yml`.
- Running any test file other than `tests/action.rs` on Windows (19.1).
- Platforms beyond the four of item 07 (07.3); a prebuilt binary for Linux arm64.
- Making `action.yml` print the expanded fallback command (item 17, Question 1).
- Yanking 0.1.0 from crates.io: the crate is fine; only the Action script at its tag is wrong.
- Moving or re-creating the tag `v0.1.0`, or changing the v0.1.0 release's assets.
- Re-recording any replay cache or benchmark result.

## Acceptance criteria

**The fix and its tests (Stage A).**

- [x] AC1 — `action/download.sh` hashes the archive from standard input in both branches, so no
  file name reaches `sha256sum` or `shasum`: each of the two hash lines reads the archive with
  `<` and names no file argument. (checked by: `grep -cE '< ?"\$work/\$archive"' action/download.sh` prints `2`, and
  `grep -nE '(sha256sum|shasum -a 256) "' action/download.sh` prints nothing; and AC2)
  Met (Build notes, S8): the greps print `2` and nothing; `download_hash_ignores_backslash_path`
  also asserts at run time that the hash tool got no argument.
- [x] AC2 — A new stand-in case in `tests/action.rs` runs `download.sh` for `Windows/X64` with a
  `RUNNER_TEMP` whose path contains a backslash, on Linux as well as on Windows. It passes with
  the fixed script, through the `sha256sum` branch and through the `shasum -a 256` branch. Run
  once with `action/download.sh` replaced by `git show v0.1.0:action/download.sh`, its
  `sha256sum` branch fails, and the failure message contains `does not match SHA256SUMS` and
  `got \`; what 0.1.0's `shasum -a 256` branch does with such a path is recorded, not required.
  On a host with no `shasum`, the test says that branch was not run, and the Build notes record
  on which hosts each branch ran. (checked by: the new test,
  name chosen in the plan; the run against 0.1.0's script done once during the build, its output
  recorded in this spec's Build notes, not committed)
  Met by the person's decision (2026-12-28, "Accept sha256sum only"): on Linux both branches
  ran and passed; on Windows the `sha256sum` branch is proven, and the `shasum -a 256` branch is
  not known to have run (Measurements and the Windows runs (A5)).
- [x] AC3 — The stand-in `.zip` of the Windows case is a real zip archive with the layout of
  item 07's Answer 3 (one top-level directory `ontoform-<version>-x86_64-pc-windows-msvc/` holding
  `ontoform.exe`), and its bytes contain at least one CR LF pair, so a hash read in text mode would
  differ. In the Windows job, `download.sh` extracts it with the runner's own `7z`, not the stub,
  and the test fails there if the stub ran (19.2). (checked by: the new test or `download_cases`,
  name chosen in the plan; the Windows job's log from AC6)
- [x] AC4 — A workflow file under `.github/workflows/`, separate from `ci.yml`, has one job on
  `runs-on: windows-2025`, the same `on:` block as `ci.yml` (every pull request and every push to
  `main`), top-level `permissions:` of exactly `contents: read`, every action pinned to a full
  commit SHA with its version as a comment, `persist-credentials: false` on its checkout, no
  `continue-on-error`, no `if:` and no `secrets` (as `tests/ci.rs::no_secrets_read_only` requires of
  `ci.yml`), and exactly one line naming `cargo`, which runs
  `tests/action.rs` and nothing else (19.1). (checked by: a new test in `tests/ci.rs` or
  `tests/action.rs`, name chosen in the plan, with a rejected variant for each rule as item 12's
  checks have; `tests/release.rs::every_workflow_pinned` and
  `tests/release.rs::contents_write_only_in_release`, which read every file in
  `.github/workflows/`)
- [x] AC5 — The Windows job's `timeout-minutes` is the measured cold run time plus 50%, rounded up
  to a whole multiple of 5 minutes (19.1). The cold run (no cache restored), its date, commit,
  runner image, link and time are recorded under "Measurements" in this spec, with at least one
  warm run if the job uses a cache. (checked by: that record, and `grep -n 'timeout-minutes'` on
  the workflow file, whose value equals the computed one)
- [x] AC6 — On a pull request of this item, the Windows job passes, with every test of
  `tests/action.rs` passed and none ignored, and its log shows AC2's and AC3's cases running.
  The gate job of `ci.yml` passes on the same commit. (checked by: both runs, linked in this spec)
- [x] AC7 — `ci.yml` is unchanged and item 12's checks still pass: `git diff main --
  .github/workflows/ci.yml` is empty and `cargo test --test ci` passes. (checked by: command)
- [x] AC8 — `scripts/release/` names no version: `git grep -nE '0[._]1[._]0' -- scripts/release`
  prints nothing (this also catches the function name `version_is_0_1_0`, `preflight.sh:34,76`).
  `preflight.sh` reads the version from `Cargo.toml` and checks that no tag `v<version>` exists
  locally or on `origin`; the check names it prints include that version (19.3). (checked by: the
  `git grep`; step 1's preflight log, whose `PASS:` lines name `0.1.1`)
- [x] AC8a — Preflight's crates.io and version checks (19.7): `preflight.sh` has no check that the
  crate name is free (`git grep -n 'name_free_on_crates_io\|crate name free' --
  scripts/release` prints nothing). Its crates.io check requests
  `https://crates.io/api/v1/crates/ontoform/<version>` with an identifying `User-Agent` and passes
  only on HTTP 404; any other status, or no answer, fails it. Its version check passes only when
  `<version>` is strictly higher, by semver comparison, than the newest `v*` tag: for example, with
  newest tag `v0.1.0`, `0.1.1`, `0.2.0` and `1.0.0` pass and `0.1.0` and `0.0.9` fail, and with
  newest tag `v0.9.0`, `0.10.0` passes (a string comparison would fail it). (checked by: step 1's
  preflight log, whose `PASS:` lines for both checks name `0.1.1`; and the version comparison's
  cases, by a test or a recorded command named in the plan)
- [x] AC9 — `Cargo.toml`'s `version` is `0.1.1`, `Cargo.lock` agrees, and
  `VERIFY_CARGO_FLAGS=--locked bash .claude/scripts/verify.sh` passes on R; on R's push to `main`,
  both `ci.yml`'s gate and the Windows workflow end `success`. (checked by: step 1's preflight
  log, and step 1's `gh run list` for each of the two workflows, recorded in this spec)
- [x] AC10 — The README's known-issue note is gone: `grep -c 'Known issue' README.md` prints `0`
  (19.4). (checked by: command)

**The release (Stages B to E).**

- [x] AC11 — (item 17's AC1, for 0.1.1) The release workflow's run for the tag `v0.1.1` is green
  on R, and each of its four build jobs' `Smoke test` step ran `ontoform check` on the ACME example
  with exit code 0. (checked by: the run, linked in this spec, with each smoke test's output line)
- [x] AC12 — (item 17's AC3, for 0.1.1) The GitHub Release `v0.1.1` is published with the four
  archives and `SHA256SUMS`; every archive passes `sha256sum -c SHA256SUMS`; crates.io answers 200
  for ontoform 0.1.1; and the `.cargo_vcs_info.json` of the published `ontoform-0.1.1.crate` names
  `git rev-parse 'v0.1.1^{commit}'`. The published release's title and notes are recorded in this
  spec, and any benchmark number in them names model, date, run count and cache. (checked by:
  item 17's AC3 commands with `0.1.1`, and `gh release view v0.1.1 --json name,body`, output
  pasted into this spec)
- [x] AC13 — (item 17's AC5) For steps 2, 4 and 5, the output of the check run right before the
  step is recorded in this spec, with date and commit (19.5). (checked by: those records)
- [x] AC14 — The release changes no source and no dependency: `git diff v0.1.0 'v0.1.1^{commit}'
  -- src` is empty, and `git diff v0.1.0 'v0.1.1^{commit}' -- Cargo.lock` changes only ontoform's
  own version line. The stripped release binary is measured with `scripts/release/measure-size.sh`
  on `v0.1.0` and on R, both outputs recorded. (checked by: commands, output in this spec)
- [x] AC15 — (item 17's AC2, on 0.1.1) The five-runner check: one workflow run in the test
  repository, with the Action pinned to `v0.1.1`'s commit and `version: 0.1.1`. On `ubuntu-24.04`,
  `macos-15-intel`, `macos-15` and `windows-2025` the log shows `downloaded ontoform 0.1.1 for
  <target>`, the `cargo install` step skipped and `ontoform 0.1.1`; on `ubuntu-24.04-arm` it shows
  `no prebuilt ontoform for Linux/ARM64`, the fallback command with `VERSION: 0.1.1`, cargo's
  `Installing ontoform v0.1.1` and ``Installed package `ontoform v0.1.1` `` lines, and
  `ontoform 0.1.1`. All five jobs succeed. And the README's command with `--version 0.1.1` installs
  ontoform 0.1.1 from crates.io in a clean container, after step 4. (checked by: the run and each
  job's link in this spec, the quoted log lines; the container output from step 5's checks)
- [x] AC16a — `example_pinned_to_release` follows 19.6: it passes when the example's `uses:` line
  pins the commit of the highest local `v*` tag not above `Cargo.toml`'s version, with
  ` # v<that tag's version>` after it, and fails otherwise. On R (`Cargo.toml` 0.1.1, newest tag
  `v0.1.0`) it passes with the `v0.1.0` pin; with a tag `v0.1.1` present and the pin still at
  `v0.1.0`, it fails; it also fails when the pinned SHA is not that tag's commit, and when no `v*`
  tag at or below the version exists. No `#[ignore]` is added (`git grep -n '#\[ignore'
  tests/release.rs` prints nothing). (checked by: `tests/release.rs::example_pinned_to_release` on
  R and in CI; a test of the rule's cases with given tag lists, name chosen in the plan)
- [x] AC16 — The pin commit: the example's `uses:` line pins `DKDVE/ontoform` to
  `git rev-parse 'v0.1.1^{commit}'` with ` # v0.1.1` after it, its comment line names `v0.1.1`,
  and its `version:` input is `0.1.1`; `example_pinned_to_release` and
  `no_placeholder_sha_outside_example` pass (19.4). (checked by:
  `tests/release.rs::example_pinned_to_release`; `grep -c '0\.1\.0'
  examples/github-action/ontology-diff.yml` prints `0` and `grep -c '0\.1\.1'` on it prints `3`
  (the comment, the `uses:` line, the `version:` input); item 17's AC4 comparison command with `v0.1.1`)
- [x] AC17 — After the release `v0.1.1` is public, the v0.1.0 release notes hold a line linking to
  `https://github.com/DKDVE/ontoform/releases/tag/v0.1.1` (19.4). (checked by:
  `gh release view v0.1.0 --json body --jq .body | grep -F 'releases/tag/v0.1.1'`, output in this
  spec)

## Constraints from CLAUDE.md

- **Workflow:** Claude never pushes, merges or opens a pull request, and may not run
  `cargo publish` (`.claude/settings.json:23`); the person tags, publishes, edits the GitHub
  releases and runs the five-runner check (19.5, as item 17's 17.3 and 17.8).
- **Status gates:** no code, and none of the person's release steps, before this spec's
  `Plan approved` (item 17's 17.9, carried by 19.5).
- **`check` never calls an LLM, every LLM call goes through `ResponseCache`:** untouched; no
  `src/` change (AC14).
- **Tests never need the network or an API key:** the new stand-in case runs `download.sh` with the
  stub `curl` (`tests/action.rs:658-685`), on Linux and on Windows.
- **Pin deps to minor version; actions pinned by SHA:** no dependency is added; the new workflow
  pins every action (AC4).
- **Lightweight:** the Windows job is a cost per pull request; 19.1 contains it (Effect table).
- **Benchmark numbers:** none added here.

## Risks and catches

- **The full suite would fail on R as the test stands today.** `tests/release.rs::example_pinned_to_release`
  requires the example's pin comment to name `Cargo.toml`'s version
  (`tests/release.rs:483`), and the pin can name `v0.1.1` only after the tag exists (item 17's 17.5:
  a commit cannot contain its own SHA). So on R, with `version = "0.1.1"` and the example still at
  `v0.1.0`, that test would fail, the gate would fail, CI on R would be red, and `preflight.sh`'s
  gate check would fail (`scripts/release/preflight.sh:50-52,78`). Item 17 avoided this because
  the test was `#[ignore]`d until its pin commit; item 18 left the test as it is on purpose
  (`docs/specs/18-version-independent-fixtures.md`, Non-goals). Settled by 19.6 (AC16a).
- **19.6 makes the test depend on local tags.** The test already runs `git`
  (`tests/release.rs:429-434`, `git ls-files`), but until now not tags. CI's checkout fetches every
  tag (`.github/workflows/ci.yml:21-23`). In a clone with no tags, or one whose tags are behind
  `origin`, the test sees no `v*` tag (and fails, AC16a) or an older one. `tests/release.rs` is not
  in the published crate (`Cargo.toml:15`, `include`), so a user building from crates.io never
  runs it.
- **The crate-name check fails for every release after the first.**
  `scripts/release/preflight.sh:56-62` passes only on a 404 from
  `https://crates.io/api/v1/crates/ontoform`, and is run at `:82`. Since 0.1.0 is published
  (item 17, AC3), that request answers 200, so preflight would fail on 0.1.1 whatever else is
  right. Settled by 19.7 (AC8a).
- **Which tags 19.7's version check sees.** `preflight.sh` already fetches `origin`'s `main`
  (`scripts/release/preflight.sh:27`) and lists `origin`'s tags for one name (`:46`). Whether the
  "newest `v*` tag" is read from local tags, from `origin`'s, or from both is a plan question
  (Open question 5); `git tag --sort=-version:refname`, as `verify.sh` uses
  (`.claude/scripts/verify.sh:145`), is git's version sort, and whether it serves as 19.7's semver
  comparison is part of that question. No release so far has a pre-release suffix.
- **The script tests may not run on Windows as written.** `run_script` joins the stub directory
  and the host `PATH` with `:` (`tests/action.rs:768`), while a Windows `PATH` uses `;`; it runs
  `chmod` (`tests/action.rs:752-756`) and `Command::new("bash")` (`tests/action.rs:761`), and which
  `bash` that finds on a Windows runner, Git Bash or another, is not established here;
  `release_dir` builds archives with `tar` and hashes them with `sha256sum`
  (`tests/action.rs:1211-1225`). The module doc already names `bash`, `jq`, `od`, `awk` and
  `chmod` as host requirements (`tests/action.rs:5-6`). How these hold on `windows-2025` is a plan
  question (Open question 3); AC6 is the proof.
- **Line endings on a Windows checkout.** `.gitattributes` sets `-text` only for `bench/acme/**`
  and `tests/fixtures/extract/**`. If the Windows job's checkout converts `action/*.sh` to CRLF,
  `bash` fails on the `\r` before any test of the fix runs. The Action's users are affected only
  if the runner converts the scripts when it fetches the Action; the 0.1.0 run reached the
  checksum line (`docs/specs/17-release-0-1-0.md:810-814`), so the scripts ran
  there. Plan question (Open question 3).
- **`shasum` may be missing.** `download.sh` uses `shasum -a 256` only when `sha256sum` is absent
  (`action/download.sh:69-72`). Whether Git Bash on `windows-2025` has `shasum`, and how a test
  reaches that branch where `sha256sum` exists, is not established here (Open question 3).
- **Hashing from stdin on Windows.** The fix relies on `sha256sum` and `shasum` reading standard
  input as bytes on Git Bash. AC3's CR LF pair and AC6 check it on the runner; AC15 checks it on
  the real archive.
- **Cold build time.** `cargo test --test action` builds the package's binary with its default
  features (dag-agent, rmcp and their dependencies) before it runs, on a runner new to that
  build; item 12's cold gate run took about 6 minutes on Linux (`docs/specs/12-ci.md:557`). The
  Windows time is measured, not estimated (AC5). Whether the job builds with fewer features is a
  plan question (Open question 3).
- **The fallback's first run.** The Action's cache key includes the version (`action.yml:72`), so
  no 0.1.0 entry is restored for 0.1.1, and the first 0.1.1 run in the test repository shows the
  fallback install, as AC15 needs. A re-run would restore it and show none.
- **Mixed paths after the fix.** On Windows, `download.sh` passes `$RUNNER_TEMP`-based paths with
  both `\` and `/` to `7z`, `[ -f ]` and `$GITHUB_PATH` (`action/download.sh:78-89`). None of these
  ran on Windows in 0.1.0's check; AC3, AC6 and AC15 are the first proof.
- **The release workflow titles the release with the tag** (`.github/workflows/release.yml:109`,
  `--title "$TAG"`); for 0.1.0 the person retitled it and wrote its notes by hand
  (`docs/specs/17-release-0-1-0.md:684-692`, Deviation 2). 0.1.1's title and notes are the
  person's, before step 5's publish.
- **The v0.1.0 notes already promise 0.1.1:** their last paragraph says "Fixed in 0.1.1" (GitHub
  API, read 2026-12-28). AC17 adds the link; whether that paragraph is otherwise changed is the
  person's wording.
- **Intel macOS runners end in August 2027** (item 17, Risks): not a problem for 0.1.1.

## Open questions

1. **How R passes `example_pinned_to_release`.** (**Answered by the person, 2026-12-28: option
   (a), worded as 19.6.**) On R, `Cargo.toml` says 0.1.1 and the example
   still pins `v0.1.0`; the test fails (Risks). Options: (a) the test accepts, as the example's
   version, `Cargo.toml`'s version when a local tag `v<version>` exists, and otherwise the latest
   local `v*` tag (CI fetches tags, `.github/workflows/ci.yml:21-23`), so it fails again once the
   tag exists and the pin is not moved; (b) the test is `#[ignore]`d in Stage A and un-ignored by
   the pin commit, as for 0.1.0; (c) the version bump in `Cargo.toml` moves out of Stage A into a
   later commit (R then holds 0.1.0 and the release workflow refuses the tag, `.github/workflows/release.yml:48-54`,
   so this needs a change to the sequence). This changes what a committed test enforces between a
   bump and its pin, which is why it is listed here and not in the plan.
2. **What replaces the crate-name check.** (**Answered by the person, 2026-12-28: 19.7.** The
   name check is dropped, so option (c), and option (a) is added, with the strictly-higher semver
   check.) `preflight.sh`'s "crate name free on crates.io" fails
   on every release after 0.1.0 (Risks). Options: (a) it becomes "version `<version>` not yet on
   crates.io", passing only on a 404 from `https://crates.io/api/v1/crates/ontoform/<version>`;
   (b) it keeps the name check for a first release only (when no `v*` tag exists) and adds (a);
   (c) it is removed. Also: whether the version check should also require `<version>` to be
   greater than the latest local `v*` tag, which reading it from `Cargo.toml` (19.3) alone does
   not check.
3. (plan stage) How `tests/action.rs` runs on `windows-2025`: the `PATH` separator, `chmod`,
   which `bash` is used, the line endings of `action/*.sh` on checkout, how the stand-in `.zip` is
   built on each host without a new dependency (AC14 allows `Cargo.lock` no other change, so a
   host tool such as `zip` or `7z`, or fixed bytes), how it is extracted on each host (the
   runner's `7z` on Windows, AC3; the stub elsewhere, which must then unzip, a new host
   requirement for the module doc, `tests/action.rs:5-6`), how the `shasum -a 256` branch is
   reached on a host that has `sha256sum` (`action/download.sh:69` prefers it) and whether `shasum`
   exists on each host, and whether the job builds with `--no-default-features` (Risks).
4. (plan stage) The new workflow file's name, and whether it uses a Rust cache action as `ci.yml`
   does (`.github/workflows/ci.yml:32`), which decides whether AC5 records a warm run.
5. (plan stage) Where 19.6's test and 19.7's preflight check read the `v*` tags from (local tags,
   `origin`'s, or both), and how the semver comparison is done in each (Risks).

## How

Written 2026-12-28 on `feat/19-release-0-1-1` at `a46cbeb` (the person's `Approved`). Facts about
Windows runners and Git for Windows that this repository cannot show are marked "unverified"
and are proven or refuted by the Windows job's first run (AC6); Plan risks says what happens
if one is wrong.

### Answers to the plan-stage questions

3. **How `tests/action.rs` runs on `windows-2025` (Open question 3).**
   - **Shell and tools.** The job's test step runs with `shell: bash`, which is Git Bash on
     Windows runners. A native program started from Git Bash gets Git's `usr\bin` on its `PATH`
     (unverified), so the scripts that `run_script` starts find Git Bash's `bash`, `chmod`, `tar`,
     `gzip`, `sha256sum`, `awk`, `od` and `cp` through the `PATH` it sets. A `Command` started
     with no `PATH` of its own is resolved by Rust on Windows in the system directories before
     the parent's `PATH`, so `tar` would be `System32\tar.exe` and `bash` could be WSL's
     launcher. Every `Command` in `tests/action.rs` that runs a host tool (`chmod` at `:752`,
     `tar` and `sha256sum` in `release_dir`, `bash` in `ontoform_runs_without_gh_token` at
     `:1181`) therefore gets an explicit `PATH` through one helper `host_command(name)`: the host
     `PATH` only, rebuilt with `split_paths` and `join_paths`, without any stub directory, so
     `release_dir`'s `sha256sum` is the host tool and not a logging wrapper. `release_dir`'s
     `tar -czf` (`tests/action.rs:1211-1218`) runs with `.current_dir(dir.path())` and a
     relative archive name, as its `sha256sum` call already does (`:1221-1223`), because Git's
     GNU `tar` would read `C:\…` as `host:file`. `jq` and `7z` come from the
     runner image (unverified; `download.sh:82` already relies on `7z` there).
   - **Which `bash`.** `run_script` sets the child's `PATH` (`tests/action.rs:768`); Rust on
     Windows searches a `PATH` set for the child before the system directories, so the `bash`
     found is the first on that `PATH`, Git's. A new Windows-only test, `windows_host_is_git_bash`,
     runs `bash -c 'uname -s'` the way `run_script` does and requires `MINGW` or `MSYS` at the
     start, so a different `bash` fails one named test instead of many confusing ones. It uses
     `host_command("bash")`, so it checks the lookup every test uses.
   - **The `PATH` separator.** `run_script` builds the child's `PATH` with
     `std::env::join_paths` (stub directory first, then `std::env::split_paths` of the host
     `PATH`) instead of `format!("{}:{system_path}")` (`tests/action.rs:768`), so it uses `;` on
     Windows and `:` elsewhere. Git Bash turns a Windows `PATH` into its own form at start.
   - **The environment.** `run_script` keeps `env_clear()`, and on Windows only passes
     `SYSTEMROOT`, `WINDIR`, `TEMP` and `TMP` back in, which native Windows programs such as
     `7z.exe` may need. Nothing else of the host leaks in.
   - **Line endings.** The workflow's first step is `git config --global core.autocrlf false`,
     before the checkout, so `action/*.sh`, `action.yml`, the README and the example are checked
     out with LF as committed (`git ls-files --eol` shows every text file `i/lf` except the
     `-text` data under `bench/acme/`). Needed beyond the scripts: `check_readme` splits on
     `"\n## Pull request diffs\n"` (`tests/action.rs:533`), which a CRLF README would not match.
     `.gitattributes` does not change.
   - **The `.zip`.** `release_dir` (`tests/action.rs:1194-1236`) writes the Windows archive as a
     real zip archive with a small writer in `tests/action.rs` (stored entries, no compression,
     CRC-32 computed in the test; about 60 lines): no new dependency (AC14) and no host tool.
     Entries: `ontoform-<version>-x86_64-pc-windows-msvc/`, `…/ontoform.exe` holding
     `prebuilt x86_64-pc-windows-msvc\r\n` and `…/LICENSE`. Stored entries keep the bytes as
     written, so the archive contains a CR LF pair (AC3); a test asserts it. The three `.tar.gz`
     archives stay as today.
   - **Extraction.** On Windows the `7z` stub is not installed, so `download.sh:82` runs the
     runner's `7z`; a Windows-only assertion requires `STUB_LOG` to have no `7z ` line and the
     binary to be in the `PATH` entry. Elsewhere the stub stays and extracts with
     `unzip -q -o "$file" -d "$dir"` instead of `tar` (`tests/action.rs:687-700`); `unzip` is
     added to the module doc's host requirements (`tests/action.rs:5-6`), next to `7z` on
     Windows. `unzip` is on this machine (`/usr/bin/unzip`) and on `ubuntu-24.04` (unverified).
   - **Unix targets on a Windows host.** `download_cases` also runs the three Linux and macOS
     targets, whose `.tar.gz` goes through `tar -xzf` (`download.sh:84`). GNU `tar` reads a
     name like `C:\…` as `host:file`, so on a Windows host those three cases get `RUNNER_TEMP` in
     Git Bash's form (`/c/Users/…`), as a Unix runner gives a Unix path; `Outcome` maps the
     `GITHUB_PATH` entry back to a Windows path to read the binary. The Windows target always
     gets the Windows path, which is what AC2 and AC3 are about.
   - **The `shasum -a 256` branch.** `download.sh:69` takes `sha256sum` whenever it exists. A
     case that sets `STUB_HIDE_SHA256SUM=1` makes `run_script` set `BASH_ENV` to a file in the
     test's temporary directory defining
     `command() { if [ "$1" = -v ] && [ "$2" = sha256sum ]; then return 1; fi; builtin command "$@"; }`,
     which non-interactive `bash` reads before the script, so `command -v sha256sum` fails and
     the `shasum` branch runs. Positive evidence of the branch: in every run, the stub directory
     holds logging wrappers `sha256sum` and `shasum`, which append `sha256sum` or `shasum -a 256`
     with their arguments to `$STUB_LOG` and then run the host tool by the absolute path the
     test found for it before the stub directory was put first (`command -v` under the host
     `PATH`). A wrapper is installed only when its host tool is found, so on a host without
     `shasum` the script's `command -v shasum` fails as it would without the stubs. `command -v sha256sum` in `download.sh` then finds the wrapper, so the hook is what
     decides the branch. The `shasum` case asserts a `shasum -a 256` line and no `sha256sum` line
     in `STUB_LOG`; the `sha256sum` case the opposite. If the hook has no effect, the `shasum`
     case fails. That case runs only where `shasum` exists on the host (it does
     here, `/usr/bin/shasum`; on Git Bash, unverified); where it does not, the test prints
     `shasum branch not run: no shasum on this host` and the Build notes record it (AC2).
   - **Features.** The job runs `cargo test --locked --no-default-features --test action`:
     `tests/action.rs` runs only scripts and stubs and has no `required-features`
     (`Cargo.toml:137-138`); without default features the binary Cargo builds for the
     integration test leaves out dag-agent, rmcp and the HTTP stack.
4. **The workflow file and its cache (Open question 4).** `.github/workflows/action-windows.yml`,
   with `Swatinem/rust-cache` at `ci.yml`'s SHA (`.github/workflows/ci.yml:32`), so AC5 records a
   cold and a warm run.
5. **Where the tags come from (Open question 5).** Preflight runs `git fetch --quiet --tags origin`
   as its first check and then reads local tags only, for the tag check and the version
   comparison. `example_pinned_to_release` reads local tags only (tests never use the network);
   CI's checkout has every tag (`.github/workflows/ci.yml:21-23`). The semver comparison is done
   by numbers, component by component, in both places; git's `version:refname` sort is not
   used. Only `vX.Y.Z` tags and `X.Y.Z` versions are accepted: a `v*` tag of another form, or a
   version of another form, fails the check or the test with a message naming it (no release so
   far has another form).

### Answers to the person's plan input (2026-12-28)

- **The red window.** From step 2 (the push of `v0.1.1`) until the pin commit is merged
  (merge 2), every pull request's gate on `main` fails: CI fetches tags
  (`.github/workflows/ci.yml:21-23`), the newest tag not above 0.1.1 is then `v0.1.1`, and the
  example still pins `v0.1.0` (19.6). That is intended. So Stage C comes right after step 5, and
  no other pull request is merged into `main` between step 2 and merge 2, Dependabot's
  included. The release workflow is not affected: it builds and smoke-tests and runs no
  `cargo test` (`.github/workflows/release.yml`). If step 3 fails and its recovery deletes the
  tag, the window closes with it.
- **Tags in clones.** Preflight fetches tags first (answer 5). The test uses local tags only.
  After the pin commit, a clone must run `git fetch --tags` (a `git pull` that brings the pin
  commit normally brings the tag too, since it points into `main`'s history, but only an
  explicit fetch is sure): a clone that has the pin commit but not the tag `v0.1.1` picks
  `v0.1.0` and fails `example_pinned_to_release`, with a message that says to fetch tags.
- **AC8a's checks.** A non-404 answer and no answer from crates.io, and the case of no `v*` tag
  yet, are tested (Test plan). The version and crates.io cases live in `tests/release.rs`, so
  AC8's `git grep` over `scripts/release/` does not catch them.

### Design

No change under `src/`. The changes, with the reason for each:

- **`action/download.sh:70,72`** (AC1): `actual=$(sha256sum <"$work/$archive" | awk '{ print $1 }')`
  and the same with `shasum -a 256 <"$work/$archive"`. Read from standard input, the tools
  print `<hash>  -`, with no file name to escape. The script's comment above the hash lines
  says why, in words that contain neither `sha256sum "` nor `<"$work/$archive"` nor
  `< "$work/$archive"`, so AC1's two
  greps count only the two hash lines. Nothing else in the script changes.
- **`tests/action.rs`** (AC2, AC3, AC6): the harness changes of answer 3 (`join_paths`, the
  Windows environment, `BASH_ENV` for the `shasum` case, no `7z` stub on Windows, the `unzip`
  stub elsewhere, Git Bash paths for Unix targets on a Windows host), the zip writer in
  `release_dir`, and three tests:
  - `download_hash_ignores_backslash_path` (AC2): `download.sh` for `Windows/X64` with a
    `RUNNER_TEMP` containing a backslash: on Unix a directory named `run\ner` under the test's
    temporary directory, on Windows the temporary directory itself (asserted to contain `\`).
    It passes through the `sha256sum` branch and, where `shasum` exists, through the `shasum`
    branch: exit 0, `downloaded=true`, the binary in the `PATH` entry.
  - `download_windows_zip_extracts` (AC3): the stand-in `.zip` starts with the zip signature
    `PK\x03\x04`, contains `\r\n`, lists the three entries; `download.sh` puts
    `ontoform-<version>-x86_64-pc-windows-msvc/ontoform.exe` with its bytes on `PATH`; on Windows
    the stub log has no `7z ` line.
  - `windows_host_is_git_bash` (`#[cfg(windows)]`): answer 3.
  These are separate `#[test]` functions, so the Windows job's log names each one (AC6).
  `download_cases` keeps its cases; two of its assertions change. The expected binary bytes
  (`tests/action.rs:1285-1287`) are taken per target from `release_dir`'s table, which holds
  `prebuilt <target>\n` for the three `.tar.gz` targets and `prebuilt <target>\r\n` for the
  Windows one. The `7z` log check (`tests/action.rs:1289`) becomes host-dependent: off Windows,
  the stub's `7z x -y -o` line appears for the Windows target only, as today; on Windows, no
  `7z ` line appears for any target (no stub), and the Windows target's binary on `PATH` is
  the evidence that the real `7z` ran. `Outcome.runner` (`tests/action.rs:795`) follows an
  overridden `RUNNER_TEMP` (AC2's `run\ner`, the Git Bash form for Unix targets on Windows)
  instead of always naming `run_script`'s default directory.
- **CR in stub arguments** (Plan risks, `jq` on Windows): the stub `gh`, `ontoform` and `curl`
  exit 97 with `stub got a CR in an argument` on stderr, and log `CR in argument`, when any
  argument contains `\r`; `run_script` asserts that `STUB_LOG` contains no `\r`. A script that
  passes a CR-tainted value to a tool, such as `run.sh:67`'s `jq -rn` output used in the
  `gh api` paths (`run.sh:73,77`, the base file's contents path, which every `run.sh` test
  reaches, and `run.sh:86` on a 404), then fails the Windows job before Stage B instead of showing up first in AC15.
- **`.github/workflows/action-windows.yml`** (AC4, AC5), new:

  ```yaml
  name: Action scripts on Windows

  # The Action's script tests (tests/action.rs) under Git Bash on Windows, on every push to main
  # and every pull request (spec 19, 19.1). ci.yml keeps the one gate (spec 12).
  on:
    push:
      branches: [main]
    pull_request:

  permissions:
    contents: read

  # Every action is pinned to a full commit SHA, with its version as a comment;
  # Dependabot proposes updates (.github/dependabot.yml).

  jobs:
    action-scripts:
      runs-on: windows-2025
      timeout-minutes: 60
      steps:
        # Check out LF as committed: bash fails on CRLF scripts (spec 19, answer 3).
        - run: git config --global core.autocrlf false
        - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
          with:
            persist-credentials: false
        - uses: dtolnay/rust-toolchain@d915a31d3cb64096b97269d1c7dd6373c82e7d31 # v1
          with:
            toolchain: stable
        - uses: Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0 # v2.9.3
        - shell: bash
          run: cargo test --locked --no-default-features --test action
  ```

  `timeout-minutes: 60` holds only until the measured value replaces it (A5), as item 12 started
  at 90 (`docs/specs/12-ci.md:328-330`). The SHAs are `ci.yml`'s (`.github/workflows/ci.yml:20,26,32`).
- **`tests/ci.rs`** (AC4): a constant for the new file and a check `check_windows_workflow`:
  the `on:` block equals `EXPECTED_ON` (`tests/ci.rs:23`); exactly one job under `jobs:`, with
  `runs-on: windows-2025`; exactly one line names `cargo`, and it is
  `run: cargo test --locked --no-default-features --test action`; no `continue-on-error`, no
  `if:`, no `pull_request_target`; plus the existing `check_pinned` and
  `check_no_secrets_read_only` (`tests/ci.rs:92,137`) applied to the new file. Test
  `windows_workflow_shape`, and rejected variants added to `checks_reject_bad_workflows`
  (`tests/ci.rs:198`): a second cargo line, another test file, `--test action` dropped, an `if:`,
  `continue-on-error`, `runs-on: ubuntu-24.04`, a second job, `pull_request_target` added, a
  missing `pull_request:`, `secrets.X`,
  `contents: write`, an unpinned action, `persist-credentials` dropped.
- **`scripts/release/version-newer.sh`** (AC8a), new: `bash version-newer.sh <version>` reads tag
  names on standard input, one per line. It fails if `<version>` is not `X.Y.Z` (digits only) or
  any line is not `vX.Y.Z`; with no line it prints `no v* tag yet` and passes; otherwise it
  passes only if `<version>` is greater than every tag, comparing major, minor and patch as
  numbers (`10#` arithmetic), and prints the newest tag either way. Its comments and usage text
  name versions only as `X.Y.Z` and `vX.Y.Z`, never a literal version, so AC8's grep stays
  empty; the same holds for the crates.io script.
- **`scripts/release/crates-io-version-free.sh`** (AC8a), new: `bash crates-io-version-free.sh
  <version>` requests `https://crates.io/api/v1/crates/ontoform/<version>` with
  `curl -sS -o /dev/null -w '%{http_code}'` and the header `User-Agent: ontoform-release-preflight
  (https://github.com/DKDVE/ontoform)` (`preflight.sh:59`'s); passes only on `404`; a curl
  failure counts as `000`; any other code fails with `crates.io answered HTTP <code> for
  ontoform <version>`.
- **`scripts/release/preflight.sh`** (AC8, AC8a): `version` is read once from `Cargo.toml` at the
  start (the `sed` of `:36`); if it is empty, preflight prints `FAIL: version read from
  Cargo.toml` and the final failure line and exits 1 before any check runs. Each new check is a
  function passed to `check()` (`:10-20`), the pipeline included. Checks, in order:
  `tags fetched from origin` (`git fetch --quiet --tags origin`); `clean tree`;
  `HEAD equals origin/main`; `version <v> higher than the newest v* tag`
  (`git tag --list 'v*' | bash scripts/release/version-newer.sh "$version"`);
  `no tag v<v> locally or on origin` (`:40-48` with `$version`); the gate, package, install and
  replay checks as today; `version <v> not yet on crates.io`
  (`bash scripts/release/crates-io-version-free.sh "$version"`); dag-agent's README as today.
  `version_is_0_1_0` and `name_free_on_crates_io` (`:34-38`, `:56-62`) are removed. The tags
  are fetched before the clean-tree check so a fetch failure is reported, not hidden by a later
  check.
- **`tests/release.rs`** (AC8a, AC16a):
  - `version_newer_cases`: runs `version-newer.sh` with given standard input. Newest `v0.1.0`:
    `0.1.1`, `0.2.0`, `1.0.0` pass, `0.1.0`, `0.0.9` fail. Newest `v0.9.0`: `0.10.0` passes.
    Tags `v0.1.0`, `v0.10.0`, `v0.9.0` in that order: `0.10.1` passes, `0.10.0` and `0.9.1`
    fail. No tag: `0.1.1` passes with `no v* tag yet`. A tag `vnext`: fails. Version
    `0.1.1-rc.1`: fails.
  - `crates_io_check_cases`: runs `crates-io-version-free.sh 0.1.1` with a stub `curl` first on
    `PATH` that logs its arguments and answers as `STUB_CODE` says: `404` passes; `200`, `500`
    and a network failure (exit 6, no output) fail with the code (`000` for the last). Each run's
    log holds the URL `https://crates.io/api/v1/crates/ontoform/0.1.1` and the `User-Agent`
    header. No network.
  - `example_pinned_to_release` (`tests/release.rs:461-484`) becomes 19.6's rule through a pure
    function `check_example_pin(example, version, tags) -> Result<(), String>`, where `tags`
    lists `(name, commit)`: the chosen tag is the highest `vX.Y.Z` not above `version` (none:
    error `no v* tag at or below <version>; fetch tags with git fetch --tags`); the example's
    `uses: DKDVE/ontoform@` SHA must be that tag's commit, followed by ` # <tag>`, and its
    `version:` input must be the tag's version. The test gathers local tags with
    `git tag --list 'v*'` and `git rev-parse <tag>^{commit}`, as `tracked_text_files` runs `git`
    (`tests/release.rs:429-434`).
  - `example_pin_rule_cases` (AC16a): `check_example_pin` on fixed texts and tag lists: R's case
    (version 0.1.1, tags `v0.1.0`; the `v0.1.0` pin passes), the tag present and the pin not
    moved (tags `v0.1.0`, `v0.1.1`; fails), the moved pin (passes), a SHA that is not the tag's
    commit (fails), a comment naming another tag (fails), a `version:` input that differs
    (fails), no tag at or below the version (fails, with the fetch hint), and a higher tag
    above the version ignored (version 0.1.1, tags `v0.1.0`, `v0.2.0`; the `v0.1.0` pin
    passes).
- **`Cargo.toml`**: `version = "0.1.1"`; **`Cargo.lock`**: ontoform's own `version` line, as
  Cargo rewrites it (AC9, AC14).
- **`README.md:268-270`**, and the blank line before them: removed (AC10).
- **`examples/github-action/ontology-diff.yml:26-30`**, in Stage C only (AC16): the SHA becomes
  `git rev-parse 'v0.1.1^{commit}'`, ` # v0.1.1`, `version: 0.1.1`, and the comment says
  `This SHA is the commit of the tag v0.1.1;`.

### Files touched

| File | Change | Stage |
|---|---|---|
| `action/download.sh` | hash from standard input (AC1) | A |
| `tests/action.rs` | harness for Windows, zip writer, three tests (AC2, AC3, AC6) | A |
| `.github/workflows/action-windows.yml` | new Windows job (AC4, AC5) | A |
| `tests/ci.rs` | its shape check and rejected variants (AC4) | A |
| `scripts/release/preflight.sh` | version read, tags fetched, new checks (AC8, AC8a) | A |
| `scripts/release/version-newer.sh`, `scripts/release/crates-io-version-free.sh` | new (AC8a) | A |
| `tests/release.rs` | 19.6's pin rule, cases for both new scripts (AC8a, AC16a) | A |
| `Cargo.toml`, `Cargo.lock` | version 0.1.1 (AC9) | A |
| `README.md` | known-issue note removed (AC10) | A |
| `examples/github-action/ontology-diff.yml` | pin to `v0.1.1` (AC16) | C |
| `docs/specs/19-release-0-1-1.md`, `docs/specs/README.md` | this How, records, statuses | A, C, E |

No public API change: nothing under `src/` changes, no command, flag or output of `ontoform`
changes. The Action's inputs, outputs and messages do not change. No dependency is added.

### Order of merges and steps

Item 17's stages (19.5), with these contents. Logs go to `~/ontoform-release-logs-0.1.1/`
(a new directory, so 0.1.0's logs stay as they are), in the `{ date -u +%FT%TZ; git rev-parse
HEAD; …; } 2>&1 | tee …` form of item 17 (`docs/specs/17-release-0-1-0.md:309-315`).

**Stage A — the build and the measured timeout (merge 1).**

- A1. Claude (this stage): this How, Status `Plan in review`.
- A2. Person: sets `Plan approved`.
- A3. Claude, at `/next-feature`: Status `In progress`; Steps S1 to S8 below on this branch;
  `/verify`; the rust-reviewer on `git diff main...HEAD`.
- A4. Person: pushes the branch and opens the pull request. Its first run of
  `action-windows.yml` is the cold run (no cache exists for this workflow yet); a re-run of that
  job after it passed is the warm run. The person sends Claude both run URLs; Claude reads the
  gate run of `ci.yml` on the same commit with `gh run list --workflow ci.yml --branch
  feat/19-release-0-1-1 --limit 1 --json headSha,conclusion,url` (read-only).
- A5. Claude: records both under "Measurements" (date, commit, runner image from the job's
  "Set up job" log, link, cache state from rust-cache's log, the job's time) and replaces
  `timeout-minutes: 60` by the cold time plus 50%, rounded up to a multiple of 5 (19.1), in one
  commit (S9). Records AC6 (both runs' links; the three new tests and `action_scripts_behave`, which
  calls `download_cases` (`tests/action.rs:1098`), in the Windows log, `test result: ok`,
  `0 ignored`).
- A6. Person: pushes, sees both workflows pass on the new head, merges (**merge 1**). The branch
  is merged at `In progress`, as item 17's was (`docs/specs/17-release-0-1-0.md:428-431`): its
  release criteria wait for Stages B to D (memory of this project: a branch stays `In progress`
  while criteria wait).

**Stage B — steps 1 to 5, the person, on R** (R: `main`'s head after merge 1). As item 17's
Stage B (`docs/specs/17-release-0-1-0.md:331-413`), with `0.1.0` read as `0.1.1`, logs in the new
directory, and these changes:

- Step 1: `bash scripts/release/preflight.sh; gh run list --workflow ci.yml --branch main --event
  push --limit 1 --json headSha,conclusion,url; gh run list --workflow action-windows.yml
  --branch main --event push --limit 1 --json headSha,conclusion,url`. Both runs: `headSha` R,
  `conclusion` `success` (AC9). The preflight's `PASS:` lines name `0.1.1` (AC8, AC8a).
- Step 2's check greps both `conclusion` lines. **The red window opens with the tag push.**
- Step 4: the file list item 17 checked (69 files, the same names and counts,
  `docs/specs/17-release-0-1-0.md:372-392`) is expected unchanged, since only `Cargo.toml`,
  `Cargo.lock` and `README.md` change among packaged files; any difference stops the sequence.
  The tar step reads `.cargo_vcs_info.json` from `cargo +1.97.1 package --locked --no-verify`'s
  archive, as item 17's Deviation 1 did (`docs/specs/17-release-0-1-0.md:628-650`), instead of
  after the dry run.
- Step 5: before its check group, the person sets the draft's title and notes
  (`gh release edit v0.1.1 --title … --notes-file …`), and the group adds
  `gh release view v0.1.1 --json name,body`, so the record of AC12's title and notes is taken
  before the publish (item 17's Deviation 2 checked neither). The container installs
  `--version 0.1.1` and prints `ontoform 0.1.1` (AC15's README part).

**Stage C — the pin commit, right after step 5 (merge 2).** As item 17's C0
(`docs/specs/17-release-0-1-0.md:419-426`), with `v0.1.1`, plus `git fetch --tags origin`, and a
check that `git rev-parse 'v0.1.1^{commit}'` is R. On a new `feat/19-release-0-1-1` cut from
`main`: S10 (records), S11 (the pin), S12 (checks). The person merges it (**merge 2**) as soon as
CI passes; **the red window closes**. No other pull request is merged between step 2 and merge
2.

**Stage D — the person.** In `DKDVE/ontoform-action-check`: the example copied from `main` after
merge 2 (with item 17's three changes, `docs/specs/17-release-0-1-0.md:242-250`), on a new branch
and pull request; the first run of that workflow file at 0.1.1 is AC15's. Then the v0.1.0 notes
get a line linking to `https://github.com/DKDVE/ontoform/releases/tag/v0.1.1` (AC17), with
`gh release edit v0.1.0 --notes-file …`; the person writes it. The person sends Claude the run
URL.

**Stage E — records (merge 3).** As item 17's (`docs/specs/17-release-0-1-0.md:441-443`): Claude
records AC15 and AC17 (S13), sets `Ready to merge`; the person merges and sets `Done`.

### Test plan

| Criterion | Checked by | When |
|---|---|---|
| AC1 | `grep -cE '< ?"\$work/\$archive"' action/download.sh` (`2`) and `grep -nE '(sha256sum\|shasum -a 256) "' action/download.sh` (nothing) | S2, S8 |
| AC2 | `tests/action.rs::download_hash_ignores_backslash_path`; written first and run against the unchanged script, which is 0.1.0's (`git diff v0.1.0 -- action/` is empty at `a46cbeb`): it must fail on the `sha256sum` branch with `does not match SHA256SUMS` and `got \`, output recorded in Build notes next to `git diff --exit-code v0.1.0 -- action/download.sh` (exit 0), which shows the script run was 0.1.0's; the `shasum` branch's result on 0.1.0's script recorded | S2 |
| AC3 | `tests/action.rs::download_windows_zip_extracts`; on Windows the no-stub assertion; the Windows log | S3, A5 |
| AC4 | `tests/ci.rs::windows_workflow_shape`, `checks_reject_bad_workflows`; `tests/release.rs::every_workflow_pinned`, `contents_write_only_in_release` | S4 |
| AC5 | Measurements; `grep -n 'timeout-minutes' .github/workflows/action-windows.yml` | A5 |
| AC6 | the Windows runs and the gate run of the pull request on the same commit, linked; the stubs' CR check passing there | A5 |
| AC7 | `git diff main -- .github/workflows/ci.yml` empty; `cargo test --test ci` | S8 |
| AC8 | `git grep -nE '0[._]1[._]0' -- scripts/release` (nothing); step 1's `PASS:` lines | S8, S10 |
| AC8a | `tests/release.rs::version_newer_cases`, `crates_io_check_cases` (non-404, no answer, no tag yet); `git grep -n 'name_free_on_crates_io\|crate name free' -- scripts/release` (nothing); step 1's log | S5, S10 |
| AC9 | step 1's log and its two `gh run list` lines | S10 |
| AC10 | `grep -c 'Known issue' README.md` (`0`) | S7 |
| AC11–AC14 | item 17's commands with `0.1.1` (`docs/specs/17-release-0-1-0.md:455-470`), `gh release view v0.1.1 --json name,body`; `git diff v0.1.0 'v0.1.1^{commit}' -- src` and `-- Cargo.lock`; `measure-size.sh` on `v0.1.0` and R | S10 |
| AC15 | Stage D's run, each job's link and log lines | S13 |
| AC16 | `example_pinned_to_release`, `no_placeholder_sha_outside_example`; the two `grep -c` of AC16; item 17's AC4 comparison with `v0.1.1` | S11, S12 |
| AC16a | `tests/release.rs::example_pin_rule_cases`; `example_pinned_to_release` on R and in CI; `git grep -n '#\[ignore' tests/release.rs` (nothing) | S6 |
| AC17 | `gh release view v0.1.0 --json body --jq .body \| grep -F 'releases/tag/v0.1.1'` | S13 |

Each new test is written before the code it checks and seen failing first. No proptest: the
version comparison has a small rule, and its boundary cases (equal, one component higher, a
two-digit component, no tag, malformed input) are listed.

### Cache and determinism

No LLM call is added or changed, no replay cache is touched, and `ontoform check` is untouched
(no `src/` change). Every new test is offline: the scripts run with stub `curl`, and the tag
rule reads local tags only. `cargo test` on Linux needs `unzip` in addition to today's tools
(module doc).

### Binary size and build time

No dependency is added and `src/` does not change; only the version string in the binary
changes. AC14 records `scripts/release/measure-size.sh` on `v0.1.0` and on R (default and
`--no-default-features`), as CLAUDE.md asks. Build time: the Windows job adds its measured
minutes to every pull request and push to `main` (AC5); the gate job is unchanged.

### Steps

Claude's commits on `feat/19-release-0-1-1` (Stage A), each with `cargo check` and the touched
test file run:

- **S1.** `docs(specs): item 19 in progress` — Status, index.
- **S2.** `fix(action): hash the downloaded archive from stdin` — first
  `download_hash_ignores_backslash_path`, the `BASH_ENV` hook, the `sha256sum` and `shasum`
  logging wrappers, and `Outcome.runner` following an overridden `RUNNER_TEMP` (fails on the `sha256sum`
  branch; output kept for Build notes), then `download.sh:70,72`.
- **S3.** `test(action): run the script tests on Windows hosts; a real zip` — `join_paths`,
  `host_command` for every host tool (`release_dir`'s `tar` run from its directory), the stubs'
  CR check and `run_script`'s no-`\r` assertion, the Windows environment, the zip writer, the `unzip` stub, no stub on Windows, Git Bash paths for
  Unix targets on Windows, `download_windows_zip_extracts` (first failing on the CR LF and zip
  signature assertions with today's tar-based stand-in), `windows_host_is_git_bash`, module doc.
- **S4.** `ci: run the Action's script tests on windows-2025` — first `windows_workflow_shape`
  and its variants (fails: no file), then the workflow.
- **S5.** `fix(release): preflight reads the version; checks crates.io for it and orders tags` —
  first `version_newer_cases` and `crates_io_check_cases` (fail: no scripts), then the two
  scripts and `preflight.sh`.
- **S6.** `test(release): the example pins the newest release not above the version` — first
  `example_pin_rule_cases` (fails: no function), then `check_example_pin` and
  `example_pinned_to_release` rewritten; it passes at 0.1.0 with tag `v0.1.0`.
- **S7.** `chore: version 0.1.1; drop the 0.1.0 known-issue note` — `Cargo.toml`, `Cargo.lock`,
  `README.md`. `example_pinned_to_release` still passes (newest tag not above 0.1.1 is
  `v0.1.0`), and the extract tests pass unchanged (item 18).
- **S8.** `docs(specs): item 19 build notes` — `/verify` passes; the rust-reviewer on
  `git diff main...HEAD`, blocking issues fixed; AC1, AC2, AC4, AC7, AC8 (its grep), AC10,
  AC16a ticked with their checks; Build notes (AC2's run on 0.1.0's script, which hosts ran
  each hash branch). Status stays `In progress`.
- **S9.** (A5) `ci: Windows job timeout from the measured cold run` — the timeout and
  Measurements; AC3, AC5, AC6 ticked.

Stage C, on the branch cut again after step 5:

- **S10.** `docs(specs): item 19 release records` — steps 1 to 5 (AC8, AC8a, AC9, AC11 to AC14,
  the README part of AC15).
- **S11.** `fix(example): pin the Action to the v0.1.1 commit` — the example; before it, with the
  local tag `v0.1.1` present, `example_pinned_to_release` fails (the red window, seen locally).
- **S12.** `docs(specs): item 19 pin checked` — `/verify`, the rust-reviewer, AC16 ticked.

Stage E:

- **S13.** `docs(specs): item 19 five-runner check; ready to merge` — AC15, AC17; `/verify`; the
  rust-reviewer; Status `Ready to merge`.

### Plan risks

- **An unverified Windows fact is wrong** (Git's `usr\bin` on `PATH`, `jq` or `7z` on the image,
  Rust finding Git's `bash`, `shasum` in Git Bash). The first Windows run shows it. A change to
  the test harness or the workflow goes in as a further commit in Stage A and is recorded in
  Build notes. A change to any `action/*.sh` beyond `download.sh:70,72`, or to `action.yml`,
  stops the build and goes to the person, because it changes the Action users run.
- **The other script tests on Windows.** `action_scripts_behave`, `base_ref_must_be_a_commit`
  and `ontoform_runs_without_gh_token` (`tests/action.rs:855,1112,1162`) run `resolve.sh` and
  `run.sh` with Windows paths for the first time. A failure there that is a real bug of the
  Action on Windows is handled as the previous point says; the plan cannot know before the run.
- **`jq` on Windows may write CR LF.** `run.sh:65-68` builds each path segment of the base ref
  with `jq -rn … '$s|@uri'`; `run.sh:73,77` puts the result in the first `gh api` path of
  every run, and `run.sh:86` in the commit check after a 404. On
  `windows-2025`, `jq` is the image's native `jq.exe`; jq's manual says a native Windows `jq`
  under MSYS2 or Cygwin writes CR LF unless given `-b` (unverified on this image). Command
  substitution keeps the `\r`, so the real `gh` would get `…/commits/<ref>\r`. The stubs' CR
  check (Design) makes the Windows job fail on this before Stage B. If it does, the fix is in
  `run.sh`, so by the first risk above it stops the build and goes to the person.
- **The red window** (answers above) depends on the person merging nothing else between step 2
  and merge 2; Dependabot may open pull requests then, which are left open.
- **Cold time.** If the measured cold time plus 50% is above 60, the first runs may already have
  hit `timeout-minutes: 60`; the person then raises it on the branch to 90 for one run, and A5
  uses that run.
- **The release title and notes** are set by the person before step 5's publish, as for 0.1.0
  (`docs/specs/17-release-0-1-0.md:684-692`); AC12 records them and checks any benchmark number
  in them names model, date, run count and cache.
- **`BASH_ENV` in the `shasum` case** is honoured by non-interactive `bash` only; `download.sh`
  is run as `bash <script>` (`tests/action.rs:761`), which is non-interactive.

### Build notes

Recorded by Claude on 2026-12-28 on `feat/19-release-0-1-1` (Stage A, S1 to S8).

**Commits.** S1 `556040a` (in progress); S2 `b869205` (`download.sh` from stdin, AC2's test,
the `BASH_ENV` hook and the logging wrappers); S3 `312a937` (Windows harness, zip writer, CR
check); S4 `79260c9` (`action-windows.yml`, its checks); S5 `7fe07c0` (preflight and its two
scripts); S6 `bea30e1` (19.6's pin rule); S7 `330b611` (0.1.1, README note removed); S8
`97f7c5f` (the rust-reviewer's suggestions) and this record.

**AC2 against 0.1.0's script** (S2, before the fix; Linux, this machine, GNU coreutils).
`git diff --exit-code --stat v0.1.0 -- action/download.sh` exited 0, so the script run was
0.1.0's. The new test failed on the `sha256sum` branch:

```text
::error::ontoform: ontoform-0.1.1-x86_64-pc-windows-msvc.zip does not match SHA256SUMS (expected ab9302eb52c6fc82665f3ec61bd19d074f2a1de8c235c76c825e008d79b75b66, got \ab9302eb52c6fc82665f3ec61bd19d074f2a1de8c235c76c825e008d79b75b66)
sha256sum /tmp/.tmpd7fBFp/run\ner/ontoform-download/ontoform-0.1.1-x86_64-pc-windows-msvc.zip
```

0.1.0's `shasum -a 256` branch, run alone by a temporary edit of the test (reverted, not
committed), failed the same way: Perl's `shasum` escapes the name too.

```text
::error::ontoform: ontoform-0.1.1-x86_64-pc-windows-msvc.zip does not match SHA256SUMS (expected 7c3a0bfb15e6f44f2b54065a15716887705e9d358835ccdd1655101bb55c1862, got \7c3a0bfb15e6f44f2b54065a15716887705e9d358835ccdd1655101bb55c1862)
shasum -a 256 /tmp/.tmprenZXZ/run\ner/ontoform-download/ontoform-0.1.1-x86_64-pc-windows-msvc.zip
```

After the fix, on Linux, both branches pass: `sha256sum branch ran: sha256sum` and
`shasum -a 256 branch ran: shasum -a 256`. Which branches run on Windows is recorded from the
Windows job's log (A5).

**Deviations from the plan.**
- S2: GNU `tar` unescapes backslashes in `-C`'s argument, so with AC2's `run\ner` the old stub
  `7z` (`tar -xzf … -C <dir>`) failed after the hash passed. S2 changed the stub to `cd` into
  the directory; S3 replaced it with `unzip`, as planned. `download.sh`'s own `tar -C` for the
  Unix targets never sees a backslash `RUNNER_TEMP` on a real runner, so it is not changed.
- S3: `download_windows_zip_extracts` was written in the same commit as the zip writer, not run
  failing first against the tar-based stand-in.
- S4: the Windows workflow's rejected variants are in a test of their own,
  `tests/ci.rs::windows_checks_reject_bad_workflows`, not added to `checks_reject_bad_workflows`;
  its "good" text is the committed file.
- S2: on Windows, AC2's `RUNNER_TEMP` is `<temporary directory>\runner`, asserted to contain `\`.
- S8 (rust-reviewer): `version-newer.sh` accepts at most 9 digits per component (a case added),
  and the crates.io check uses `curl --max-time 30`.

**Gate and review.** `bash .claude/scripts/verify.sh`: `verify: all checks passed (fmt, clippy,
tests, check build, export build, diff build, shipped trees, serve build, MSRV, codes, replay)`,
before and after S8's commit. The rust-reviewer on `git diff main...HEAD`: no blocking issue;
its suggestions applied in `97f7c5f` (listed above, plus: the hash case asserts the tool got
no argument; the zip's directory entry is checked by the header after it; the wrappers and the
`BASH_ENV` hook use Git Bash paths; the `if:` variant keeps its indentation).

**Criteria.** Met and ticked: AC1, AC4 (`tests/ci.rs::windows_workflow_shape`,
`windows_checks_reject_bad_workflows`, `tests/release.rs::every_workflow_pinned`,
`contents_write_only_in_release`), AC7 (`git diff main -- .github/workflows/ci.yml` empty,
`cargo test --test ci` 6 passed), AC10 (`grep -c 'Known issue' README.md` prints `0`).
Proven in part, not ticked:
- AC2: passes on Linux on both branches; the Windows half waits for the Windows job (A4).
- AC3, AC5, AC6: wait for the Windows runs (A4, A5).
- AC8: `git grep -nE '0[._]1[._]0' -- scripts/release` prints nothing; the `PASS:` lines naming
  `0.1.1` wait for step 1.
- AC8a: `version_newer_cases` and `crates_io_check_cases` pass, and
  `git grep -n 'name_free_on_crates_io\|crate name free' -- scripts/release` prints nothing;
  step 1's log is still to come.
- AC9: version 0.1.1 and `Cargo.lock` agree (`git diff main -- Cargo.lock` is ontoform's version
  line only); the run on R waits for Stage B.
- AC16a: `example_pin_rule_cases` passes and `example_pinned_to_release` passes here
  (`Cargo.toml` 0.1.1, newest local tag `v0.1.0` at `85377ca`); "on R and in CI" waits for merge 1.
- AC11 to AC17: Stages B to E.

Status stays `In progress` (A4, A5 and the release stages are open). (Superseded for AC3, AC5
and AC6 by "Measurements and the Windows runs (A5)" below.)

**Next, the person (A4).** Push `feat/19-release-0-1-1`, open its pull request, and send Claude
the URL of the first `Action scripts on Windows` run (the cold run) and, after it passes, of a
re-run of that job (the warm run). Claude then reads the gate run, records AC3, AC5 and AC6, and
sets the measured timeout (A5, S9).

### Measurements and the Windows runs (A5)

Recorded by Claude on 2026-12-28 from `gh run view 52286348186` and both jobs' logs
(`gh api repos/DKDVE/ontoform/actions/jobs/<id>/logs`, read-only). Run
<https://github.com/DKDVE/ontoform/actions/runs/52286348186>, workflow "Action scripts on
Windows", event `pull_request`, branch `feat/19-release-0-1-1`, commit `211d629`
(`211d629909787488af47a41022ce7320fa98b7ba`). Runner image `windows-2025-vs2026`, version
`20261213.340.1` (each job's "Set up job" log).

| Attempt | Date (UTC) | Cache | Run time | Job (started → completed) | `cargo test` step | Tests | Result |
|---|---|---|---|---|---|---|---|
| [1](https://github.com/DKDVE/ontoform/actions/runs/52286348186/attempts/1), job 161698683628 | 2026-12-28 11:33 | cold: `No cache found.` | 3 min 38 s | 11:33:52 → 11:37:26 | 2 min 35 s (build `Finished … in 2m 20s`) | 12 passed, 0 failed, 0 ignored | success |
| [2](https://github.com/DKDVE/ontoform/actions/runs/52286348186/attempts/2), job 161700888367 | 2026-12-28 11:38 | warm: `Cache restored successfully`, key `v0-rust-action-scripts-Windows_NT-x64-c8515d86-fde3a26d`, full match | 3 min 18 s | 11:38:04 → 11:41:18 | 2 min 22 s (build `Finished … in 2m 02s`) | 12 passed, 0 failed, 0 ignored | success |

Run time and the `cargo test` step are the times the person gave from the run page; the job
times and log lines were read by Claude. **Timeout (AC5, 19.1):** the cold run time, 3 min 38 s,
plus 50% is 5 min 27 s; rounded up to a whole multiple of 5 minutes, `timeout-minutes: 10`,
replacing 60 (S9). Using the job's own time, 3 min 34 s, gives the same 10.

**On the same commit** (`gh run list --commit 211d629…`): CI
<https://github.com/DKDVE/ontoform/actions/runs/52286348064> `success` (the gate, AC6); Ontology
diff <https://github.com/DKDVE/ontoform/actions/runs/52286348028> `success`.

**The 12 tests in the Windows log** (attempt 1; attempt 2 the same): `action_yml_shape_pins_and_permissions`,
`checks_reject_bad_variants`, `download_windows_zip_extracts`, `download_hash_ignores_backslash_path`,
`no_pull_request_target`, `no_expressions_in_run`, `own_workflow_pinned`, `readme_and_example`,
`windows_host_is_git_bash`, `base_ref_must_be_a_commit`, `ontoform_runs_without_gh_token`,
`action_scripts_behave`: each `ok`; `test result: ok. 12 passed; 0 failed; 0 ignored`. Twelve,
not Linux's eleven: `windows_host_is_git_bash` is compiled only on Windows, so the test binary
was built with `cfg(windows)` true. (The line `GH_TOKEN reached ontoform` is the stub's stderr
in `ontoform_runs_without_gh_token`, which checks that the stub refuses the token.)

**The "unverified" Windows facts of answer 3, settled.** The tests ran without `--nocapture`
(the workflow's one cargo line, AC4), so the lines the tests print (`… branch ran: …`,
`extracted with the runner's 7z`, `shasum branch not run: …`) are **not** in the log; nor is
any tool's path. What the log does prove comes from assertions that passed:

| Fact | Settled? | Evidence |
|---|---|---|
| The step's shell is Git Bash | yes | `shell: C:\Program Files\Git\bin\bash.EXE --noprofile --norc -e -o pipefail {0}` |
| The tests' `bash` is Git Bash, not WSL's | yes | `windows_host_is_git_bash ... ok` (`uname -s` starts with `MINGW` or `MSYS`) |
| Git's tools (`chmod`, `tar`, `gzip`, `sha256sum`, `awk`, `od`, `cp`) are found | yes | `release_dir`, `run_script` and every script test pass; each fails if a tool is missing |
| LF checkout (`core.autocrlf false`) | yes | `readme_and_example ... ok`: it splits on `"\n## Pull request diffs\n"`, which a CRLF README would not match |
| The real `7z` extracted the stand-in `.zip` | yes | `download_windows_zip_extracts ... ok` under `cfg(windows)`: no `7z` stub is installed on Windows, the test asserts no `7z ` line in `STUB_LOG`, and `ontoform.exe` is on `PATH` with its CR LF bytes. `action_scripts_behave` (`download_cases`) asserts the same for the Windows target. **Which** `7z` (its path) is not shown |
| `jq` is present and its output kept no CR | yes, for the paths the tests run | every `run.sh` test passes; `run.sh` calls `jq` for each path segment (`run.sh:66-67,73,77`), and the stubs exit 97 on a CR in any argument while `run_script` asserts no `\r` in `STUB_LOG`. The 404 path, `run.sh:84,86`, runs in `base_ref_must_be_a_commit` (`STUB_BASE_404`, `tests/action.rs:1270-1271,1296`). **Which** `jq` (Git's or the image's `jq.exe`) is not shown |
| `sha256sum` branch with a backslash `RUNNER_TEMP` | yes | `download_hash_ignores_backslash_path ... ok`: it asserts the one hash line in `STUB_LOG` is exactly `sha256sum` (the wrapper of the host's `sha256sum`, no argument), and that the Windows `RUNNER_TEMP` contains `\` |
| `shasum -a 256` branch on Windows | **no** | the test passes either when the branch ran or when the host has no `shasum` (it then prints `shasum branch not run: no shasum on this host`); the log shows neither line, so whether Git Bash has `shasum` and whether that branch ran on Windows is not known |

**Criteria.** AC3 is met: the real-zip and CR LF assertions run on every host, and on Windows the
test passed with no stub installed (`download_windows_zip_extracts`). AC5 is met: the cold and
warm runs above, `timeout-minutes: 10` (`grep -n 'timeout-minutes'
.github/workflows/action-windows.yml` prints `19:    timeout-minutes: 10`). AC6 is met: the
Windows job passed with 12 passed and 0 ignored, its log names AC2's and AC3's tests, and the
gate passed on the same commit. **AC2 is not ticked:** its `shasum -a 256` branch is proven on
Linux only, and on Windows the log cannot tell a run of that branch from a skip, so the Build
notes cannot record "on which hosts each branch ran" as AC2 asks. Settling it needs the test's
Windows result to be visible in a log; that is a change to the test or the workflow, for the
person to decide.

**`/verify` after S9** (2026-12-28, with the timeout change): `verify: all checks passed (fmt,
clippy, tests, check build, export build, diff build, shipped trees, serve build, MSRV, codes,
replay)`. Status stays `In progress` until the release (Stages B to E).

**AC2, decided by the person (2026-12-28):** "Accept sha256sum only". AC2 is ticked on this
evidence: on Linux, both the `sha256sum` and the `shasum -a 256` branch ran and passed with a
backslash `RUNNER_TEMP` (Build notes); on Windows, the `sha256sum` branch ran and passed with
the runner's backslash `RUNNER_TEMP` (`download_hash_ignores_backslash_path`, run 52286348186).
Whether Git Bash on `windows-2025` has `shasum`, and so whether that branch ran there, remains
unknown; no test or workflow change is made for it.

### Release records (Stage B, S10)

Recorded by Claude on 2026-12-28 from the person's logs in `~/ontoform-release-logs/0.1.1/` (the
plan named `~/ontoform-release-logs-0.1.1/`; the person used a subdirectory, which keeps 0.1.0's
logs apart just the same). Each check log starts with the UTC time and the commit it ran at. R is
`1dcccd624aa2943b75eb688793d0957f31393f5d`, `main`'s head after merge 1 (pull request #26).
Long outputs are cut to their checked lines; nothing else is changed.

**Step 1 — preflight on R** (`step1-preflight.log`, 2026-12-28T12:01:21Z, R). Every check passed
(AC8, AC8a):

```text
PASS: tags fetched from origin
PASS: clean tree
PASS: HEAD equals origin/main
newest tag v0.1.0
PASS: version 0.1.1 higher than the newest v* tag
PASS: no tag v0.1.1 locally or on origin
PASS: gate with --locked
PASS: package check (AC1)
PASS: install check (AC2)
PASS: replay check (AC9)
PASS: version 0.1.1 not yet on crates.io
PASS: dag-agent states its key-derivation policy
preflight: every check passed
[{"conclusion":"success","headSha":"1dcccd624aa2943b75eb688793d0957f31393f5d","url":"https://github.com/DKDVE/ontoform/actions/runs/52290546840"}]
```

**Deviation 3 (not in the plan).** Step 1's log holds one `gh run list` result, the CI run
52290546840, not also the Windows workflow's run the plan's step 1 asked for (AC9). Claude read it
afterwards with `gh run list --commit 1dcccd6…` (read-only, 2026-12-28): "Action scripts on
Windows" <https://github.com/DKDVE/ontoform/actions/runs/52290546845>, event `push`, `success`,
created 12:01:03Z, last updated 12:05:27Z, so it was green on R before the tag push (12:38:42Z,
below). The CI run 52290546840 is the gate (`workflowName` `CI`, `push`, `success`).

**Step 2 — check before the tag (AC13)** (`step2-check.log`, 2026-12-28T12:37:57Z, R):

```text
2026-12-28T12:37:57Z
1dcccd624aa2943b75eb688793d0957f31393f5d
2026-12-28T12:01:21Z
1dcccd624aa2943b75eb688793d0957f31393f5d
preflight: every check passed
0
PASS: tags fetched from origin
PASS: version 0.1.1 higher than the newest v* tag
PASS: no tag v0.1.1 locally or on origin
"conclusion":"success"
"headSha":"1dcccd624aa2943b75eb688793d0957f31393f5d"
3:version = "0.1.1"
```

The `git status --short` output is empty (no line between the `headSha` line and the person's
added `grep -n` of `Cargo.toml`'s version, the last line). The check greps the CI result only
(Deviation 3). The tag was then pushed; `step2-tag.log` (2026-12-28T12:38:42Z, `HEAD` R) gives
`git rev-parse 'v0.1.1^{commit}'` = R. **The red window opened here.**

**Step 3 — the release workflow (AC11)**: run
<https://github.com/DKDVE/ontoform/actions/runs/52296692904> (`step3-run.json`: `conclusion`
`success`, `headSha` R; created 12:38:43Z and updated 12:49:59Z per Claude's read-only
`gh run list --commit 1dcccd6…`, not that file). Each build job's `Smoke test` step
(`success`, from `gh run view 52296692904 --json jobs`) ran `ontoform check` on the ACME example,
which printed its one expected warning (`step3-run.log`):

| Job | Smoke test output (time, UTC) |
|---|---|
| build (x86_64-unknown-linux-gnu, ubuntu-24.04) | `examples/acme/ontology.toml:53:1: warning[abstract-concept]: concept \`party\` has no table, so it is abstract` (12:41:58) |
| build (x86_64-apple-darwin, macos-15-intel) | same line (12:49:35) |
| build (aarch64-apple-darwin, macos-15) | same line (12:43:50) |
| build (x86_64-pc-windows-msvc, windows-2025) | same line (12:46:37) |

The `release` job (`success`) wrote `SHA256SUMS` and created the draft:

```text
d1816f7300e8cbee118faec33ebac049cb7d7f22c7e0e3e8799a3bcf8b62cfbd  ontoform-0.1.1-aarch64-apple-darwin.tar.gz
2f3a0f3b353c0e09d1d33f804819165fd742cef4fae6176b5dead2dce46c66e6  ontoform-0.1.1-x86_64-apple-darwin.tar.gz
ac75099b6567258f654b470c2c26a4be1e52499aab4e54368b3d1c121d50e402  ontoform-0.1.1-x86_64-unknown-linux-gnu.tar.gz
06279a1c8b6ee7c4e26559783f62b92b075cbeb2568df30c3cb7ff6227d30da7  ontoform-0.1.1-x86_64-pc-windows-msvc.zip
```

**Step 4 — checks before `cargo publish` (AC13)**, in the clean clone `~/ontoform-v0.1.1` of the
tag. `step4-dry-run.log` (2026-12-28T13:00:52Z, R): step 3's result, then the dry run:

```text
{"conclusion":"success","headSha":"1dcccd624aa2943b75eb688793d0957f31393f5d","jobs":[{"conclusion":"success","name":"build (x86_64-apple-darwin, macos-15-intel)","smoke":"success"},{"conclusion":"success","name":"build (aarch64-apple-darwin, macos-15)","smoke":"success"},{"conclusion":"success","name":"build (x86_64-unknown-linux-gnu, ubuntu-24.04)","smoke":"success"},{"conclusion":"success","name":"build (x86_64-pc-windows-msvc, windows-2025)","smoke":"success"},{"conclusion":"success","name":"release","smoke":null}]}
   Packaging ontoform v0.1.1 (/root/ontoform-v0.1.1)
[15 `warning: ignoring …` lines: the library, the 12 tests and the 2 benches, as in item 17's record]
    Packaged 69 files, 795.9KiB (202.7KiB compressed)
   Verifying ontoform v0.1.1 (/root/ontoform-v0.1.1)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3m 00s
   Uploading ontoform v0.1.1 (/root/ontoform-v0.1.1)
warning: aborting upload due to dry run
```

`step4-list-check.log` (2026-12-28T13:03:55Z, R): 69 files; outside `src/` exactly
`.cargo_vcs_info.json`, `Cargo.lock`, `Cargo.toml`, `Cargo.toml.orig`, `LICENSE`, `README.md`; at
the top of `src/` exactly `hash.rs`, `json.rs`, `main.rs`, `model_name.rs`, `modules.rs`; counts
`bench 15`, `check 7`, `diff 5`, `export 6`, `extract 10`, `ontology 5`, `schema 3`, `serve 7`:
item 07's list, unchanged, as the plan expected. Then, in the same group, the person's
`cargo +1.97.1 package --locked --no-verify` and `.cargo_vcs_info.json` (as planned, after item
17's Deviation 1):

```text
    Packaged 69 files, 795.9KiB (202.7KiB compressed)
-rw-r--r-- 1 root root 207605 Dec 28 13:04 target/package/ontoform-0.1.1.crate
{
  "git": {
    "sha1": "1dcccd624aa2943b75eb688793d0957f31393f5d"
  },
  "path_in_vcs": ""
}
```

`sha1` is R, and there is no `"dirty"` key. The `.crate` is 207,605 bytes, the `crate_size`
crates.io reports for 0.1.1 (AC12 below), and the archive was written at 13:04, before the upload
crates.io records at 13:58:30Z.

**Step 4 — `cargo +1.97.1 publish --locked`** (`step4-publish.log`; no time and commit header,
as for 0.1.0): the same 15 `warning: ignoring` lines, `Packaged 69 files, 795.9KiB (202.7KiB
compressed)`, `Verifying` (finished in 1m 56s), `Uploaded ontoform v0.1.1 to registry
\`crates-io\``, `Published ontoform v0.1.1 at registry \`crates-io\``.

**Step 5 — checks before publishing the release (AC13, and the README part of AC15)**
(`step5-checks.log`, 2026-12-28T13:59:48Z, R). Cut to the checked lines (left out: cargo's
`Compiling`, `Downloading`, `Downloaded` and `Updating crates.io index` lines):

```text
{"assets":["ontoform-0.1.1-aarch64-apple-darwin.tar.gz","ontoform-0.1.1-x86_64-apple-darwin.tar.gz","ontoform-0.1.1-x86_64-pc-windows-msvc.zip","ontoform-0.1.1-x86_64-unknown-linux-gnu.tar.gz","SHA256SUMS"],"isDraft":true,"tagName":"v0.1.1"}
1dcccd624aa2943b75eb688793d0957f31393f5d	refs/tags/v0.1.1^{}
  Installing ontoform v0.1.1
    Finished `release` profile [optimized] target(s) in 5m 28s
  Installing /usr/local/cargo/bin/ontoform
   Installed package `ontoform v0.1.1` (executable `ontoform`)
ontoform 0.1.1
ontoform-0.1.1-aarch64-apple-darwin.tar.gz: OK
ontoform-0.1.1-x86_64-apple-darwin.tar.gz: OK
ontoform-0.1.1-x86_64-unknown-linux-gnu.tar.gz: OK
ontoform-0.1.1-x86_64-pc-windows-msvc.zip: OK
```

The container ran the README's command with `--version 0.1.1`, after step 4, and printed
`ontoform 0.1.1` (AC15's README part). The release was then published (`step5-publish.log`:
<https://github.com/DKDVE/ontoform/releases/tag/v0.1.1>).

**Deviation 4 (not as planned).** The plan's step 5 group was to add
`gh release view v0.1.1 --json name,body`, so the title and notes were recorded before the
publish; `step5-checks.log` has no such line. The person set the title and the notes from
`~/ontoform-release-logs/0.1.1/release-notes.md` before publishing (the person, 2026-12-28).
Claude read them from the published release instead (AC12 below).

**AC12 — the published release and crate**, run by Claude on 2026-12-28T14:07:54Z at R
(`feat/19-release-0-1-1` cut from `main`; all reads; item 17's AC3 commands with `0.1.1`):

```text
{"assets":["ontoform-0.1.1-aarch64-apple-darwin.tar.gz","ontoform-0.1.1-x86_64-apple-darwin.tar.gz","ontoform-0.1.1-x86_64-pc-windows-msvc.zip","ontoform-0.1.1-x86_64-unknown-linux-gnu.tar.gz","SHA256SUMS"],"isDraft":false,"name":"ontoform 0.1.1","tagName":"v0.1.1"}
ontoform-0.1.1-aarch64-apple-darwin.tar.gz: OK
ontoform-0.1.1-x86_64-apple-darwin.tar.gz: OK
ontoform-0.1.1-x86_64-unknown-linux-gnu.tar.gz: OK
ontoform-0.1.1-x86_64-pc-windows-msvc.zip: OK
200
207605
{
  "git": {
    "sha1": "1dcccd624aa2943b75eb688793d0957f31393f5d"
  },
  "path_in_vcs": ""
}
1dcccd624aa2943b75eb688793d0957f31393f5d
{'num': '0.1.1', 'crate_size': 207605, 'created_at': '2026-12-28T13:58:30.999051Z', 'rust_version': '1.97.1', 'yanked': False}
```

The archives checked are those in `~/ontoform-release-logs/0.1.1/draft/`, which the person
downloaded at 14:05 after the publish; its `SHA256SUMS` is byte-identical to the published one
(checked by the rust-reviewer). In order: the release is published, titled `ontoform 0.1.1`, with the four archives and
`SHA256SUMS`; every archive matches; crates.io answers 200 for 0.1.1; the published `.crate` is
207,605 bytes and its `.cargo_vcs_info.json` names R; `git rev-parse 'v0.1.1^{commit}'` is R.
The release's notes (`gh release view v0.1.1 --json body`) equal `release-notes.md` (`diff`
shows only the trailing newline `gh` adds):

> A patch release that fixes the GitHub Action on Windows runners.
>
> **Fixed:** on Windows, the Action's download step rejected a correct archive. GNU `sha256sum` escapes a file name that contains backslashes and puts a `\` before the hash, so the script compared `\<hash>` with `<hash>`. The script now hashes from standard input, so no file name is involved. The binaries themselves were never affected.
>
> **New checks:** a Windows CI job now runs the Action's script tests under Git Bash on every pull request, including a real `.zip` extracted by `7z` and stand-ins that fail on any stray carriage return. The release preflight now checks that the version is new on crates.io and higher than the newest tag.
>
> **Install:** `cargo install --locked ontoform`, or download a prebuilt binary below and check it against `SHA256SUMS`. If you pin the Action by commit, use this release's commit with `version: 0.1.1`.
>
> Everything else is unchanged from 0.1.0, including the benchmark results and their limits; see the [README](https://github.com/DKDVE/ontoform#readme).

They give no benchmark number, so the model, date, run count and cache rule has nothing to
apply to; they point to the README for the results. Their statements match this item: the
`7z` claim is AC3's Windows run, and the CR claim is the stubs' CR check (Measurements).

**AC17 — the v0.1.0 notes**, read by Claude on 2026-12-28 at R:
`gh release view v0.1.0 --json body --jq .body | grep -F 'releases/tag/v0.1.1'` prints
`**Update:** fixed in [0.1.1](https://github.com/DKDVE/ontoform/releases/tag/v0.1.1).`, the
person's line, added after the existing "Known issue" paragraph, which is unchanged. (AC17 is
recorded here, in S10, not in Stage E as the plan's table put it: the person added the line
before publishing 0.1.1, so it could be read now.)

**AC14 — no source or dependency change, and the binary size.**
`git diff --stat v0.1.0 'v0.1.1^{commit}' -- src` is empty (exit 0), and
`git diff v0.1.0 'v0.1.1^{commit}' -- Cargo.lock` changes only ontoform's own `version` line
(`0.1.0` to `0.1.1`). `scripts/release/measure-size.sh` (stripped release binary, this machine),
`v0.1.0` in a scratch worktree and R in this checkout:

| Commit | Date | default | `--no-default-features` |
|---|---|---:|---:|
| `85377ca` (`v0.1.0`) | 2026-12-28 | 11,304,408 bytes | 3,539,736 bytes |
| `1dcccd6` (R, `v0.1.1`) | 2026-12-28 | 11,304,408 bytes | 3,539,736 bytes |

Target `x86_64-unknown-linux-gnu`. The binary's size does not change; only its version string
does. The two runs' outputs, as printed (2026-12-28):

```text
date: 2026-12-28
commit: 85377cad53520e90b50438ec7e03d7c83ddf14e9
target: x86_64-unknown-linux-gnu
default: 11304408 bytes
no-default-features: 3539736 bytes
date: 2026-12-28
commit: 1dcccd624aa2943b75eb688793d0957f31393f5d
target: x86_64-unknown-linux-gnu
default: 11304408 bytes
no-default-features: 3539736 bytes
```

**Criteria after S10.** Met and ticked:
- AC8: the `git grep` printed nothing (S8), and step 1's `PASS:` lines name `0.1.1`.
- AC8a: the two tests (S5), the `git grep`, and step 1's log (`version 0.1.1 higher than the newest
  v* tag`, after `newest tag v0.1.0`; `version 0.1.1 not yet on crates.io`).
- AC9: version 0.1.1 and `Cargo.lock`, the gate with `--locked` in step 1, and both workflows
  `success` on R's push (CI 52290546840, Windows 52290546845; Deviation 3).
- AC11: run 52296692904, four smoke checks.
- AC12: the commands above, title and notes included.
- AC13: steps 2, 4 and 5, each check log with date and commit.
- AC14: the diffs and the two size runs.
- AC16a: `example_pin_rule_cases` (S6); `example_pinned_to_release` passed on R in the gate
  (step 1's `gate with --locked`, and CI 52290546840), with `Cargo.toml` 0.1.1 and newest tag
  `v0.1.0`.
- AC17: the line above.

Not met yet: AC15 (Stage D) and AC16 (merge 2's CI; checked locally in S12 below).

### Pin commit checks (Stage C, S12)

Run by Claude on 2026-12-28 on `feat/19-release-0-1-1`, cut from `main` at R after step 5
(C0: `git ls-remote origin 'refs/tags/v0.1.1^{}'` printed R, `gh release view v0.1.1 --json
isDraft` said `false`, `main` equalled `origin/main` at R, `git fetch --tags origin` brought
`v0.1.1`, and `git rev-parse 'v0.1.1^{commit}'` is R; the merged local branch was deleted with
`git branch -d` first).

**The red window, seen locally (S11).** Before the pin, with the local tag `v0.1.1` present,
`cargo test --no-default-features --test release example_pinned_to_release` failed:

```text
examples/github-action/ontology-diff.yml: the example pins 85377cad53520e90b50438ec7e03d7c83ddf14e9, not 1dcccd624aa2943b75eb688793d0957f31393f5d, the commit of v0.1.1 (the newest tag at or below 0.1.1):       - uses: DKDVE/ontoform@85377cad53520e90b50438ec7e03d7c83ddf14e9 # v0.1.0
```

**AC16** after the pin (`189a269`): `grep -c '0\.1\.0' examples/github-action/ontology-diff.yml`
prints `0`, `grep -c '0\.1\.1'` prints `3` (the comment, the `uses:` line, the `version:` input);
`test "$(git rev-parse 'v0.1.1^{commit}')" = "$(sed -n 's/.*DKDVE\/ontoform@\([0-9a-f]\{40\}\).*/\1/p'
examples/github-action/ontology-diff.yml)"` exits 0; `cargo test --test release`: 9 passed,
`example_pinned_to_release` and `no_placeholder_sha_outside_example` included. No other tracked
file outside `docs/specs/` names the old SHA (`git grep -n 85377cad -- ':!docs/specs'` prints
nothing), and none of `README.md`, `examples/`, `action/`, `action.yml` names `v0.1.0`.
AC16 is ticked.

**`/verify`** after the pin: `verify: all checks passed (fmt, clippy, tests, check build, export
build, diff build, shipped trees, serve build, MSRV, codes, replay)`.

**Rust-reviewer** on `git diff main...HEAD` (`df3fa8d`, `189a269`): no blocking issue. It checked
every quoted log line and number against the person's logs, GitHub and crates.io, and the pin.
Its suggestions were applied in this commit: the source of the release run's two times, where
AC12's archives came from, AC17 recorded before Stage E, the two size runs' raw output, and
this record of the red window.

**Criteria.** Met: AC1 to AC14, AC16, AC16a, AC17. Not met: AC15, the five-runner check of
Stage D (its README part is recorded in step 5). Status stays `In progress`.

**Next, the person (merge 2, then Stage D).** Push this branch, open its pull request, see CI
pass (the gate now passes `example_pinned_to_release` with `v0.1.1`), and merge it: **the red
window closes**. Then: `git fetch --tags` in any clone. Stage D: copy the example from `main`
into `DKDVE/ontoform-action-check` with item 17's three changes, on a new branch and pull
request; the first run of that workflow at 0.1.1 is AC15's. Send Claude the run URL.

### Five-runner check (Stage D, S13)

The person opened pull request
[DKDVE/ontoform-action-check#2](https://github.com/DKDVE/ontoform-action-check/pull/2), branch
`test-0.1.1`, head `20bfc41ca8e5bb5e761d28344acf51c37d5bfbdb`, after merge 2
([DKDVE/ontoform#27](https://github.com/DKDVE/ontoform/pull/27), `main` at `5e7bd27`). The person
merged that pull request into the test repository's `main` afterwards (`b00598a`, 14:45:19Z); the
evidence is the pull request's run, and the merge changes nothing in it.

Read by Claude on 2026-12-28, read-only:
`gh run list --repo DKDVE/ontoform-action-check --branch test-0.1.1` gives one run,
<https://github.com/DKDVE/ontoform-action-check/actions/runs/52317817331> ("Ontology diff",
event `pull_request`, head `20bfc41`, `success`, 14:42:19Z to 14:44:00Z), and each job's log was
fetched with `gh api repos/DKDVE/ontoform-action-check/actions/jobs/<id>/logs`. The workflow at
`20bfc41` is `main`'s example with item 17's three changes (the five-OS matrix with
`fail-fast: false` and `timeout-minutes: 15`, `dtolnay/rust-toolchain` on `ubuntu-24.04-arm` only,
and a final `ontoform --version` step); its Action lines are the example's own:
`uses: DKDVE/ontoform@1dcccd624aa2943b75eb688793d0957f31393f5d # v0.1.1` and `version: 0.1.1`.

| Job (link) | Image | Time | Install | Log lines |
|---|---|---|---|---|
| [ubuntu-24.04](https://github.com/DKDVE/ontoform-action-check/actions/runs/52317817331/job/161804540478) | `ubuntu-24.04` 20261129.29.1 | 10 s | prebuilt; `cargo install` step `skipped` | `downloaded ontoform 0.1.1 for x86_64-unknown-linux-gnu`, `ontoform 0.1.1` |
| [macos-15-intel](https://github.com/DKDVE/ontoform-action-check/actions/runs/52317817331/job/161804539724) | `macos-15` 20261215.0925.1 | 27 s | prebuilt; `skipped` | `downloaded ontoform 0.1.1 for x86_64-apple-darwin`, `ontoform 0.1.1` |
| [macos-15](https://github.com/DKDVE/ontoform-action-check/actions/runs/52317817331/job/161804540041) | `macos-15-arm64` 20261215.0602.1 | 12 s | prebuilt; `skipped` | `downloaded ontoform 0.1.1 for aarch64-apple-darwin`, `ontoform 0.1.1` |
| [windows-2025](https://github.com/DKDVE/ontoform-action-check/actions/runs/52317817331/job/161804540134) | `windows-2025-vs2026` 20261213.340.1 | 21 s | prebuilt; `skipped` | `downloaded ontoform 0.1.1 for x86_64-pc-windows-msvc`, `ontoform 0.1.1` |
| [ubuntu-24.04-arm](https://github.com/DKDVE/ontoform-action-check/actions/runs/52317817331/job/161804540104) | `ubuntu-24.04-arm` 20261213.212.1 | 1 min 21 s | fallback; `cargo install` step `success` | below |

Every job's conclusion is `success`; no log contains `does not match` or `##[error]`. In each
job `ontoform check` exits 0 (its one expected warning, `warning[abstract-concept]` for `party`)
and `ontoform diff` exits 1 with `concept \`claim\` changed` and the description line, as in item
17's run: the test pull request changes that description.

**windows-2025, the fix itself.** The download step (`download.sh`, under Git Bash's
`bash.EXE --noprofile --norc -e -o pipefail`, `outcome=success`, 1474 ms) printed
`downloaded ontoform 0.1.1 for x86_64-pc-windows-msvc`. That line is the script's last
(`action/download.sh:93`) and the script runs with `set -euo pipefail`, so every check before it
passed: the archive matched its `SHA256SUMS` line (`:79`, the comparison 0.1.0 failed with
`got \…`), `7z x` extracted the `.zip` for this target (`:84-85`; its output goes to
`/dev/null`, so the log shows no `7z` line of its own), and `ontoform-0.1.1-x86_64-pc-windows-msvc/ontoform.exe`
was there (`:91`). The final step, run by PowerShell from the path the script added, printed
`ontoform 0.1.1`.

**ubuntu-24.04-arm, the fallback** (the three agreed pieces of evidence, and the rest; an
excerpt in log order, timestamps and colour codes removed, cargo's `Updating`, `Downloading`
and `Compiling` lines left out):

```text
no prebuilt ontoform for Linux/ARM64; installing with cargo install
Cache not found for input keys: ontoform-0.1.1-nodefault-Linux-ARM64
##[group]Run cargo install --locked ontoform --version "$VERSION" --no-default-features
cargo install --locked ontoform --version "$VERSION" --no-default-features
  VERSION: 0.1.1
  Installing ontoform v0.1.1
    Finished `release` profile [optimized] target(s) in 1m 02s
  Installing /home/runner/.cargo/bin/ontoform
   Installed package `ontoform v0.1.1` (executable `ontoform`)
Cache saved with key: ontoform-0.1.1-nodefault-Linux-ARM64
ontoform 0.1.1
```

The cache missed, so this is a build from crates.io, not a restored binary.

**AC15 is met:** this run (the four prebuilt jobs and the fallback, all `success`), and the
README's command with `--version 0.1.1` in a clean container after step 4 (step 5's checks,
`ontoform 0.1.1`, recorded in S10). AC17 was met and recorded in S10.

**Merge 2's CI** (closing AC16's "merge 2's CI" from S10), read by Claude with
`gh run list --commit 5e7bd27…`: on `main` at `5e7bd27`, CI
<https://github.com/DKDVE/ontoform/actions/runs/52316203968> and Action scripts on Windows
<https://github.com/DKDVE/ontoform/actions/runs/52316204190>, both `push`, both `success`; the
gate passed with `v0.1.1` present and the pin at its commit. The red window is closed.

**Criteria.** All met: AC1 to AC17, AC8a and AC16a.

**Stage E (S13).** Status set to `Ready to merge`, and the index row with it. `/verify` and the
rust-reviewer on this commit: `/verify` passed (`verify: all checks passed (fmt, clippy, tests,
check build, export build, diff build, shipped trees, serve build, MSRV, codes, replay)`). The
rust-reviewer checked every line, number, link, image and job id above against the run and the
pull request, and `download.sh`'s line references (`git diff 1dcccd6 HEAD -- action/` is empty);
it found the Windows reasoning sound and no blocking issue, verdict "ready to merge". Its three
suggestions are applied here (merge 2's CI, the excerpt note, this record).
