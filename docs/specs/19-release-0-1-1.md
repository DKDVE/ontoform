# 19 — Release 0.1.1: the Action's checksum on Windows

**Status:** In review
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

- [ ] AC1 — `action/download.sh` hashes the archive from standard input in both branches, so no
  file name reaches `sha256sum` or `shasum`: each of the two hash lines reads the archive with
  `<` and names no file argument. (checked by: `grep -cE '< ?"\$work/\$archive"' action/download.sh` prints `2`, and
  `grep -nE '(sha256sum|shasum -a 256) "' action/download.sh` prints nothing; and AC2)
- [ ] AC2 — A new stand-in case in `tests/action.rs` runs `download.sh` for `Windows/X64` with a
  `RUNNER_TEMP` whose path contains a backslash, on Linux as well as on Windows. It passes with
  the fixed script, through the `sha256sum` branch and through the `shasum -a 256` branch. Run
  once with `action/download.sh` replaced by `git show v0.1.0:action/download.sh`, its
  `sha256sum` branch fails, and the failure message contains `does not match SHA256SUMS` and
  `got \`; what 0.1.0's `shasum -a 256` branch does with such a path is recorded, not required.
  On a host with no `shasum`, the test says that branch was not run, and the Build notes record
  on which hosts each branch ran. (checked by: the new test,
  name chosen in the plan; the run against 0.1.0's script done once during the build, its output
  recorded in this spec's Build notes, not committed)
- [ ] AC3 — The stand-in `.zip` of the Windows case is a real zip archive with the layout of
  item 07's Answer 3 (one top-level directory `ontoform-<version>-x86_64-pc-windows-msvc/` holding
  `ontoform.exe`), and its bytes contain at least one CR LF pair, so a hash read in text mode would
  differ. In the Windows job, `download.sh` extracts it with the runner's own `7z`, not the stub,
  and the test fails there if the stub ran (19.2). (checked by: the new test or `download_cases`,
  name chosen in the plan; the Windows job's log from AC6)
- [ ] AC4 — A workflow file under `.github/workflows/`, separate from `ci.yml`, has one job on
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
- [ ] AC5 — The Windows job's `timeout-minutes` is the measured cold run time plus 50%, rounded up
  to a whole multiple of 5 minutes (19.1). The cold run (no cache restored), its date, commit,
  runner image, link and time are recorded under "Measurements" in this spec, with at least one
  warm run if the job uses a cache. (checked by: that record, and `grep -n 'timeout-minutes'` on
  the workflow file, whose value equals the computed one)
- [ ] AC6 — On a pull request of this item, the Windows job passes, with every test of
  `tests/action.rs` passed and none ignored, and its log shows AC2's and AC3's cases running.
  The gate job of `ci.yml` passes on the same commit. (checked by: both runs, linked in this spec)
- [ ] AC7 — `ci.yml` is unchanged and item 12's checks still pass: `git diff main --
  .github/workflows/ci.yml` is empty and `cargo test --test ci` passes. (checked by: command)
- [ ] AC8 — `scripts/release/` names no version: `git grep -nE '0[._]1[._]0' -- scripts/release`
  prints nothing (this also catches the function name `version_is_0_1_0`, `preflight.sh:34,76`).
  `preflight.sh` reads the version from `Cargo.toml` and checks that no tag `v<version>` exists
  locally or on `origin`; the check names it prints include that version (19.3). (checked by: the
  `git grep`; step 1's preflight log, whose `PASS:` lines name `0.1.1`)
- [ ] AC8a — Preflight's crates.io and version checks (19.7): `preflight.sh` has no check that the
  crate name is free (`git grep -n 'name_free_on_crates_io\|crate name free' --
  scripts/release` prints nothing). Its crates.io check requests
  `https://crates.io/api/v1/crates/ontoform/<version>` with an identifying `User-Agent` and passes
  only on HTTP 404; any other status, or no answer, fails it. Its version check passes only when
  `<version>` is strictly higher, by semver comparison, than the newest `v*` tag: for example, with
  newest tag `v0.1.0`, `0.1.1`, `0.2.0` and `1.0.0` pass and `0.1.0` and `0.0.9` fail, and with
  newest tag `v0.9.0`, `0.10.0` passes (a string comparison would fail it). (checked by: step 1's
  preflight log, whose `PASS:` lines for both checks name `0.1.1`; and the version comparison's
  cases, by a test or a recorded command named in the plan)
- [ ] AC9 — `Cargo.toml`'s `version` is `0.1.1`, `Cargo.lock` agrees, and
  `VERIFY_CARGO_FLAGS=--locked bash .claude/scripts/verify.sh` passes on R; on R's push to `main`,
  both `ci.yml`'s gate and the Windows workflow end `success`. (checked by: step 1's preflight
  log, and step 1's `gh run list` for each of the two workflows, recorded in this spec)
- [ ] AC10 — The README's known-issue note is gone: `grep -c 'Known issue' README.md` prints `0`
  (19.4). (checked by: command)

**The release (Stages B to E).**

- [ ] AC11 — (item 17's AC1, for 0.1.1) The release workflow's run for the tag `v0.1.1` is green
  on R, and each of its four build jobs' `Smoke test` step ran `ontoform check` on the ACME example
  with exit code 0. (checked by: the run, linked in this spec, with each smoke test's output line)
- [ ] AC12 — (item 17's AC3, for 0.1.1) The GitHub Release `v0.1.1` is published with the four
  archives and `SHA256SUMS`; every archive passes `sha256sum -c SHA256SUMS`; crates.io answers 200
  for ontoform 0.1.1; and the `.cargo_vcs_info.json` of the published `ontoform-0.1.1.crate` names
  `git rev-parse 'v0.1.1^{commit}'`. The published release's title and notes are recorded in this
  spec, and any benchmark number in them names model, date, run count and cache. (checked by:
  item 17's AC3 commands with `0.1.1`, and `gh release view v0.1.1 --json name,body`, output
  pasted into this spec)
- [ ] AC13 — (item 17's AC5) For steps 2, 4 and 5, the output of the check run right before the
  step is recorded in this spec, with date and commit (19.5). (checked by: those records)
- [ ] AC14 — The release changes no source and no dependency: `git diff v0.1.0 'v0.1.1^{commit}'
  -- src` is empty, and `git diff v0.1.0 'v0.1.1^{commit}' -- Cargo.lock` changes only ontoform's
  own version line. The stripped release binary is measured with `scripts/release/measure-size.sh`
  on `v0.1.0` and on R, both outputs recorded. (checked by: commands, output in this spec)
- [ ] AC15 — (item 17's AC2, on 0.1.1) The five-runner check: one workflow run in the test
  repository, with the Action pinned to `v0.1.1`'s commit and `version: 0.1.1`. On `ubuntu-24.04`,
  `macos-15-intel`, `macos-15` and `windows-2025` the log shows `downloaded ontoform 0.1.1 for
  <target>`, the `cargo install` step skipped and `ontoform 0.1.1`; on `ubuntu-24.04-arm` it shows
  `no prebuilt ontoform for Linux/ARM64`, the fallback command with `VERSION: 0.1.1`, cargo's
  `Installing ontoform v0.1.1` and ``Installed package `ontoform v0.1.1` `` lines, and
  `ontoform 0.1.1`. All five jobs succeed. And the README's command with `--version 0.1.1` installs
  ontoform 0.1.1 from crates.io in a clean container, after step 4. (checked by: the run and each
  job's link in this spec, the quoted log lines; the container output from step 5's checks)
- [ ] AC16a — `example_pinned_to_release` follows 19.6: it passes when the example's `uses:` line
  pins the commit of the highest local `v*` tag not above `Cargo.toml`'s version, with
  ` # v<that tag's version>` after it, and fails otherwise. On R (`Cargo.toml` 0.1.1, newest tag
  `v0.1.0`) it passes with the `v0.1.0` pin; with a tag `v0.1.1` present and the pin still at
  `v0.1.0`, it fails; it also fails when the pinned SHA is not that tag's commit, and when no `v*`
  tag at or below the version exists. No `#[ignore]` is added (`git grep -n '#\[ignore'
  tests/release.rs` prints nothing). (checked by: `tests/release.rs::example_pinned_to_release` on
  R and in CI; a test of the rule's cases with given tag lists, name chosen in the plan)
- [ ] AC16 — The pin commit: the example's `uses:` line pins `DKDVE/ontoform` to
  `git rev-parse 'v0.1.1^{commit}'` with ` # v0.1.1` after it, its comment line names `v0.1.1`,
  and its `version:` input is `0.1.1`; `example_pinned_to_release` and
  `no_placeholder_sha_outside_example` pass (19.4). (checked by:
  `tests/release.rs::example_pinned_to_release`; `grep -c '0\.1\.0'
  examples/github-action/ontology-diff.yml` prints `0` and `grep -c '0\.1\.1'` on it prints `3`
  (the comment, the `uses:` line, the `version:` input); item 17's AC4 comparison command with `v0.1.1`)
- [ ] AC17 — After the release `v0.1.1` is public, the v0.1.0 release notes hold a line linking to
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

_Left empty until Status is `Approved`._
