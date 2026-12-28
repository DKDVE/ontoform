# 07 — Publish 0.1

**Status:** Ready to merge
**Backlog item:** 07 · **Depends on:** 00, 01, 02, 03, 04, 05, 06

Sources cited below. There is no ontoform code yet, so every `path:line` points to one of:
- `dag-agent:` the published crate dag-agent 0.1.1, paths relative to its root. The local
  checkout `~/dag-agent` at tag `v0.1.1` has the same `src/`.
- `ACME:` [datadotworld/cwd-benchmark-data](https://github.com/datadotworld/cwd-benchmark-data)
  at commit `0b75eb62eaf7ea315a863cd7611ebc908149f7e0`, paths relative to its root.
- `CLAUDE.md`, `README.md`, `.claude/settings.json` and other specs in this repository.

## What

Anyone can run `cargo install --locked ontoform`, or download a prebuilt binary for x86_64
Linux, macOS (Intel or Apple silicon) or x86_64 Windows from GitHub Releases, and get the
`ontoform` binary with `check`, `extract`, `serve`, `export` and `diff`. The README shows the
ACME results from item 03 — schema only, generated, reference — with the model, temperature,
date, run count and cache files behind them, a plain statement of what those numbers do not
show, and the command that replays them from a clone of the repository. ontoform is
MIT-licensed; the vendored benchmark keeps its Apache-2.0 licence.

(2026-12-27, 07.10: this item builds and checks everything above and merges it; the tag, the
GitHub Release and the crates.io publish that make it available are item 17.)

## Why

- **Problem:** until it is published, ontoform can only be used by building from this
  repository, and its numbers sit in spec files no visitor reads. The README today says
  "Status: in development" and lists planned commands only (`README.md:10`).
- **Who hits it:** every prospective user; the benchmark reader.
- **Cost of not doing it:** the project stays private in practice, and its claims stay untested
  by anyone else.

## Decisions

Decisions for this item (2026-12-22):

- **07.1 — Binary only.** The crate is binary-only in 0.1; a library API comes later.
- **07.2 — Features and MSRV.** Default features: `extract` and `mcp` on. MSRV 1.97.1, matching
  dag-agent.
- **07.3 — Prebuilt binaries.** For x86_64 Linux, x86_64 macOS, aarch64 macOS (Apple silicon) and
  x86_64 Windows, on GitHub Releases. (Wording changed by the person, 2026-12-27, 07.8.)
- **07.4 — Nothing from the benchmark in the crate.** No ACME data and no caches in the crate;
  replay runs from a clone.
- **07.5 — Licences.** ontoform is MIT; `bench/acme/` keeps its Apache-2.0 `LICENSE` and `NOTICE`.
- **07.6 — README.** The README states that `eval` replay needs a clone of the repository.

Further decisions for this item (2026-12-22, second round):

- **07.7 — Prebuilt download in the Action.** Item 06's Action installs with `cargo install` in
  0.1 and does not depend on this item (Decision 06.8). This item adds a prebuilt-binary
  download to the Action as an optimisation, using the binaries of 07.3 for the Action's
  `version`, with `cargo install` kept for any other platform.

Decisions of the person (2026-12-27, third round):

- **07.8 — aarch64 macOS.** `aarch64-apple-darwin` is added to the prebuilt binaries; 07.3,
  What, Non-goals, AC5, AC10 and Risks are worded for the four targets, and Risks names the end
  of `macos-15-intel` in August 2027 with its fallback.
- **07.9 — Binary-only through a shared module list.** The published crate is binary-only through
  a shared `src/modules.rs` (plan decision P1), on two conditions: if the measured gate time
  grows by more than 20%, the build stops and brings it back to the person; and there is no
  crate-wide `#[allow(dead_code)]`: allows go on individual items, each with a one-line reason.
- **07.10 — The release is item 17.** AC5, AC10 and the post-merge sequence (tag push, draft
  release, `cargo publish`, publishing the release, the pin commit) move to item 17 "Release
  0.1.0" (`docs/specs/17-release-0-1-0.md`). This item keeps everything that can be built and
  merged, including the release workflow file and the Action's download step that item 17 then
  exercises, and all of its acceptance criteria can be met before the merge.

## Effect on the three goals

| Goal | Effect (+ / 0 / −) | Reason |
|---|---|---|
| Reproducible | + | The README gives the command that replays its results from a clone (07.6) with no API key; `--locked` keeps the dependency versions the caches were recorded with (AC9). |
| Lightweight | − | `extract` and `mcp` are on by default (07.2), so a plain install compiles dag-agent and rmcp. Containment: both are optional dependencies, the `check`-only build stays free of them (AC8), the README documents `--no-default-features`, and binary sizes are recorded (AC4). The crate stays small because benchmark data and caches are left out (07.4). |
| Honest numbers | + | The README carries the numbers with model, temperature, date, run count and cache files, their confidence intervals and their limits, copied unchanged from item 03's report. |

## Non-goals

- No library API in 0.1 (07.1).
- No 1.0 stability promise: 0.x may break the format, as dag-agent says of its own API
  (`dag-agent:src/lib.rs:10`).
- No prebuilt binaries beyond the four platforms of 07.3.
- No tag, GitHub Release or crates.io publish: those are item 17 (07.10).
- No benchmark data or caches in the crate (07.4).
- No new features: anything not in items 00–06 waits for a later backlog.

## Acceptance criteria

- [x] AC1 — `cargo package` succeeds (it builds and verifies the same archive that would be
  published), and `cargo package --list` contains no file larger than 1 MB, nothing under
  `bench/` and no library target (07.1, 07.4). A person also runs `cargo publish --dry-run`,
  which Claude may not run (`.claude/settings.json:23`). (checked by: those commands; their
  output pasted into this spec)
- [x] AC2 — In a clean container with only the Rust toolchain at `rust-version` 1.97.1,
  `cargo install --locked --path target/package/ontoform-0.1.0` (the unpacked archive of AC1)
  succeeds; `ontoform --help` lists the subcommands `check`, `extract`, `serve`, `export` and
  `diff`; and `ontoform check` on item 01's committed ACME example and the ACME DDL, copied into
  the container from the clone, exits 0. (checked by: `scripts/release/install-check.sh`, its
  output pasted into this spec)
- [x] AC3 — `Cargo.toml` declares `license = "MIT"`, repository, description and
  `rust-version = "1.97.1"`; the default features are exactly `extract` and `mcp`; every
  dependency is pinned to a minor version (`CLAUDE.md`, Conventions); and the repository has an
  MIT `LICENSE` at its root while `bench/acme/` keeps its Apache-2.0 `LICENSE` and `NOTICE`.
  (checked by: `tests/manifest.rs::metadata_features_licences`)
- [x] AC4 — On x86_64 Linux, the stripped release binary is measured in bytes with default
  features and with `--no-default-features`, and both sizes are recorded with the date and commit
  in this spec and the README. (checked by: `scripts/release/measure-size.sh`, which builds,
  strips and prints both sizes)
- AC5 — Moved to item 17 as its AC1, worded for the four targets (07.8, 07.10).
- [x] AC6 — The README's results table shows all three arms overall and per quadrant, with
  confidence intervals, context sizes and the model, temperature, date, run count and cache
  directory, copied without change from item 03's committed expected report (the file item 03
  AC2 replays against). (checked by: `tests/readme.rs::results_match_recorded_report`)
- [x] AC7 — The README says, at least: the benchmark has 44 questions, 10–13 per quadrant; a
  difference is called real only when confidence intervals do not overlap; the model may have seen
  the public ACME ontology in training; the results are for one benchmark and one model; and `eval`
  replay needs a clone of the repository (07.6). It credits the ACME benchmark with its repository,
  commit and Apache-2.0 licence. (checked by: `tests/readme.rs::states_limits_and_credits`)
- [x] AC8 — dag-agent is optional with `default-features = false` and enabled only by the
  `extract` and `eval` features; rmcp is optional and enabled only by `mcp`;
  `cargo tree -e normal --no-default-features` lists none of `dag-agent`, `ratatui`,
  `crossterm`, `rig`, `rig-core`, `rmcp` or `rusqlite`; and `cargo tree -e normal` with default
  features lists neither `ratatui` nor `crossterm`. (checked by: a `cargo tree` step in
  `.claude/scripts/verify.sh`)
- [x] AC9 — The README's install command includes `--locked`. Its replay command (which enables
  the off-by-default `eval` feature shared by items 00 and 03) is in a fenced block the test
  extracts; run from a clean clone with no API key set, after `cargo fetch --locked` and a build
  with network, then with only the replay step run under `--offline` and networking disabled
  (`unshare -n`, or a container with `--network none`; where neither is allowed the test fails
  with a message naming the missing capability, never passes silently; `DAG_AGENT_BASE_URL`
  alone is not enough because it overrides only the default provider,
  `dag-agent:src/nodes/provider.rs:20`, `:297`), it prints a results table byte-identical to the
  README's, which equals item 03's committed expected report. (checked by:
  `tests/readme.rs::results_replay_from_readme_command`)
- AC10 — Moved to item 17 as its AC2, worded for the four targets (07.8, 07.10).

(2026-12-27, build.) Met: AC3 (`tests/manifest.rs::metadata_features_licences`), AC4
(`scripts/release/measure-size.sh`, sizes in Measurements and the README), AC6
(`tests/readme.rs::results_match_recorded_report`), AC7
(`tests/readme.rs::states_limits_and_credits`), AC8 (`verify.sh` step "dependency tree of the
shipped builds" and `metadata_features_licences`), AC9
(`tests/readme.rs::results_replay_from_readme_command` through `scripts/release/replay-check.sh`,
and `tests/readme.rs::readme_commands_are_locked`). Not met yet: AC1 (`package-check.sh` passes;
it waits on the person's `cargo publish --dry-run`), AC2 (`install-check.sh` needs a Docker
daemon, which this machine does not run). (2026-12-28.) AC1 met: `package-check.sh` and the
person's `cargo +1.97.1 publish --dry-run --locked` (Measurements). AC2 still not met.
(2026-12-28, later.) AC2 met: `scripts/release/install-check.sh` passed at `ffce20c`
(Measurements). Every criterion of this item is met.

## Constraints from CLAUDE.md

- **Every benchmark number names model, date, run count and cache file** (AC6).
- **Report results as they are** (AC6 copies the report unchanged; AC7 states the limits).
- **Workflow:** `cargo publish`, including `--dry-run`, is denied to Claude
  (`.claude/settings.json:23`), and Claude never pushes. A person publishes and tags; Claude
  prepares and checks.
- **Pin deps to minor version** (AC3).

## Risks and catches

- **Dependency stability.** dag-agent is 0.x and its library API may break in any 0.x release
  (`dag-agent:src/lib.rs:10`); ontoform pins it to `0.1`, which keeps users on 0.1.x until
  ontoform is updated.
- **dag-agent's default feature is a terminal UI** (`dag-agent:Cargo.toml:70`); AC8's
  `default-features = false` keeps ratatui and crossterm out.
- **Caches and dependency versions.** `cargo install` ignores `Cargo.lock` unless `--locked` is
  passed, and `dag-agent = "0.1"` allows any 0.1.x. A newer dag-agent still reads older cache
  lines (it refuses only lines with a newer format version, `dag-agent:src/replay/mod.rs:134`),
  but if a later patch release derives keys differently (`ResponseCache::key`,
  `dag-agent:src/replay/mod.rs:236`), lookups miss and a replay fails or makes live calls (Open
  question 1).
- **Intel macOS runners end.** GitHub states that `macos-15-intel`, the last x86_64 macOS runner
  image, is available until August 2027. The fallback after that is cross-compiling
  `x86_64-apple-darwin` on an Apple-silicon runner (07.8).
- **Numbers age.** A README result recorded with one model on one date reads as current long after
  the model is replaced; the date beside every number (AC6) is the only defence.
- **Name.** The crate name `ontoform` must be free on crates.io at publish time (checked by item
  17 before any step that cannot be undone).

## Open questions

1. How committed caches keep replaying across dag-agent patch releases: `--locked` alone, a pinned
   dag-agent patch version (`=0.1.1`), or a stated policy on dag-agent key-derivation changes.
   (Answered by the person, 2026-12-27: `--locked` and the committed `Cargo.lock`, no `=` pin,
   and dag-agent states in its README that key derivation changes only in a minor version; see
   How, Decisions of the person 1.)
2. (plan stage) A binary size target, if any, beyond measuring and recording it.
3. (plan stage) The release workflow (cross-compilation or native runners) and the archive format
   for each platform.
4. (plan stage) Added 2026-12-26 by the person, from item 12's plan: if 0.1 is published to
   crates.io, the package leaves out `.github` and `tests/ci.rs` (`exclude` in `Cargo.toml`),
   because item 12's `tests/ci.rs` reads `.github/workflows/ci.yml` and `.github/dependabot.yml`,
   which are not packaged, so it would fail when run from the published crate. Added 2026-12-26
   by the person, during item 12's build: if `tests/ci.rs` is excluded from the package, its
   `[[test]]` entry in `Cargo.toml` must go too or be made conditional; the plan checks
   `cargo package` on 1.97.1.
5. (plan stage) Added 2026-12-26 by the person, from item 06's plan (P18): until the first
   release, item 06's example workflow `examples/github-action/ontology-diff.yml` pins the Action
   to a placeholder of 40 zeros. The release replaces it with the release commit, and a test
   fails if a 40-zero SHA remains anywhere in the repository. Added by Claude when recording the
   question: the plan answers how the test avoids matching its own source, and which release
   step makes the replacement, since the release commit's SHA is known only once that commit
   exists.

## How

Plan written 2026-12-27. `path:line` citations are to `main` at `3e16bf9` (item 06 merged).
Facts about GitHub-hosted runners come from GitHub's documentation, read 2026-12-27: the runner
reference (`docs.github.com/en/actions/reference/runners/github-hosted-runners`) and the
`actions/runner-images` README and its issue #13045; they have no `path:line`. Facts about
`cargo package` on 1.97.1 come from a throwaway crate built on 2026-12-27 (P2).

### Decisions of the person (2026-12-27)

Given before this plan was written; recorded here as given.

1. **Open question 1, answered.** Replay stays reproducible through the committed `Cargo.lock`
   and `--locked`; dag-agent gets no `=` pin and stays `"0.1"`. dag-agent states in its README,
   as a separate change in that repository, that its cache-key derivation
   (`ResponseCache::key`, `dag-agent:src/replay/mod.rs:236`) changes only in a minor version,
   never in a patch.
2. **07.3.** aarch64-apple-darwin is to be added to the prebuilt binaries. Claude confirms runner
   availability for every target and proposes the wording change; the person approves it
   (applied by the person in the second round: 07.8 and decision 7 below).
3. **The release workflow** is its own file, triggered only by a `v*` tag push, the only
   workflow with `contents: write`, every action pinned by SHA and covered by the existing pin
   tests. Each release attaches the archives and a `SHA256SUMS` file.
4. **`cargo publish` stays a manual step for the person;** no token ever passes through Claude.
   Before it, the plan runs `cargo package --list` and `cargo publish --dry-run` on 1.97.1 and
   records the package's file list and size: no `bench/`, no caches, no `.github`, no
   `tests/ci.rs`.
5. **Open question 5:** the plan gives the exact order that replaces the 40-zero placeholder,
   given that a commit cannot contain its own SHA.
6. **The plan lists every step that cannot be undone** (publish, tag, release), with the check
   that must pass right before each one.

Second round, given after the plan was first put in review (also recorded as 07.8 to 07.10
above):

7. **The 07.3 wording change is applied** everywhere it was proposed, and Risks names the end of
   `macos-15-intel` in August 2027 with cross-compiling on an Apple-silicon runner as the
   fallback.
8. **P1 is accepted on two conditions:** a gate-time growth over 20% stops the build and goes
   back to the person; no crate-wide `#[allow(dead_code)]`, only allows on individual items,
   each with a one-line reason.
9. **The release is split out** into item 17: AC5, AC10 and the post-merge sequence. Decisions 5
   and 6 above are now answered by item 17's spec, which this plan's P6, P9 and P10 serve.

### Runners for the four targets of 07.3

**Runner availability, checked 2026-12-27.** Each target builds natively on a standard
GitHub-hosted runner, free on public repositories, so no cross-compilation is needed:

| Target | Runner label | Runner architecture (GitHub's table) |
|---|---|---|
| `x86_64-unknown-linux-gnu` | `ubuntu-24.04` | x64 |
| `x86_64-apple-darwin` | `macos-15-intel` | Intel |
| `aarch64-apple-darwin` | `macos-15` | arm64 (M1) |
| `x86_64-pc-windows-msvc` | `windows-2025` | x64 |

The `macos-15-intel` label is the last x86_64 macOS image: GitHub's announcement (runner-images
issue #13045, September 2025) says it is available "until August 2027" and that after that
"the x86_64 architecture will not be supported on GitHub Actions". The runner reference does not
repeat the date. The wording change proposed in the first round was applied by the person's
decision (07.8; Risks).

### Answers to the plan-stage questions

2. **Binary size target (Open question 2).** None. AC4 measures and records both sizes; a
   target would be a new acceptance criterion, which only the person can add. No dependency is
   added by this item (see "Binary size and build time").
3. **Release workflow and archive format (Open question 3).** Native runners, one per target
   (table above); no cross-compilation and no `cross`. Linux and both macOS targets ship
   `ontoform-<version>-<target>.tar.gz`; Windows ships `ontoform-<version>-<target>.zip`. Each
   archive holds one top-level directory `ontoform-<version>-<target>/` with the binary
   (`ontoform` or `ontoform.exe`), `LICENSE` and `README.md`. P6 gives the workflow.
4. **What the package leaves out (Open question 4).** The manifest gets an `include` allowlist
   instead of an `exclude` list (P2): `Cargo.toml`, `Cargo.lock`, `README.md`, `LICENSE` and
   `src/**`, minus `src/lib.rs`. So `.github`, `tests/` (with `tests/ci.rs` and every fixture
   cache), `benches/`, `bench/`, `docs/`, `examples/` and `.claude/` are not packaged, and a file
   added later is left out unless it is under `src/`. **The `[[test]]` entries:** on 1.97.1,
   `cargo package` drops a `[[test]]` or `[[bench]]` target whose file is not packaged from the
   normalised manifest, with a warning (`ignoring test `t` as `tests/t.rs` is not included in the
   published package`), and verifies the archive without it (throwaway crate, 2026-12-27). So the
   entries stay as they are; `scripts/release/package-check.sh` checks on 1.97.1 that the
   unpacked manifest has no `[[test]]`, `[[bench]]` or `[lib]` section and that verification
   passed.
5. **The 40-zero placeholder (Open question 5).** P9 builds both tests in this item; the pin
   commit that replaces the zeros is step 6 of item 17's sequence (07.10).

### Plan decisions

- **P1 — Binary-only package, library kept in the repository (07.1, AC1).** Six integration test
  files, their helpers `tests/common/mod.rs` and `tests/common_extract/mod.rs`, and one bench use
  `ontoform::` as a library (`tests/check.rs`, `tests/diff.rs`, `tests/eval.rs`, `tests/export.rs`,
  `tests/extract.rs`, `tests/harness.rs`, `benches/serve.rs`; 103 lines), and the modules refer to
  each other through `crate::` (64 paths, for example `crate::ontology`). So the module tree must
  sit at the crate root in both targets. The module list (`pub mod check;` and the others, with
  their `#[cfg(feature = …)]`, now `src/lib.rs:16-30`) moves to a new `src/modules.rs`, which both
  roots `include!`:
  - `src/lib.rs` keeps its `//!` docs and `#![warn(missing_docs)]` and is
    `include!("modules.rs");`. It stays the library target **of the repository**, used by the
    tests and benches.
  - `src/main.rs` gets `include!("modules.rs");`, and its
    `ontoform::…` paths become `crate::…` (`src/main.rs:63-74`, `:88`, `:141-143`, `:227-229`,
    `:303`, `:432-434`, `:507`, `:580`). Its inline CLI modules (`mod check {…}`, `mod diff
    {…}` and so on, `src/main.rs:81-612`) clash with the library's module names, so they move
    into one inline `mod cli {…}`, their bodies unchanged; the `Command` enum and `run()`
    (`src/main.rs:19-33`, `:50-55`) name them through `cli::` (`cli::check::CheckArgs`,
    `cli::check::run` and so on).
  - `Cargo.toml` adds `[[bin]] name = "ontoform", path = "src/main.rs", test = false`, so the
    module's unit tests run once (in the library), not twice. `src/main.rs` has no tests of its
    own.
  - The package leaves out `src/lib.rs` (P2), so cargo drops the library target and the
    published crate builds the binary alone. Throwaway crate on 1.97.1, 2026-12-27: `cargo test`
    passes with the library, `cargo package` warns "ignoring library … as `src/lib.rs` is not
    included" and verifies.
  - **Cost.** In the repository the module tree compiles twice (once in the library, once in
    the binary) where today the binary links the library. The cold `cargo build` time and the
    cold gate time (`bash .claude/scripts/verify.sh` after `cargo clean`) are measured three
    times before and three times after P1, on the same machine with nothing else building; the
    medians are compared, and all six runs are recorded (Measurements). The final gate time is
    measured the same way again at Step 11, since later steps add tests and a `cargo tree`
    step. 07.9's 20% rule applies to P1's own effect, the Step 1 comparison; the Step 11 time
    is recorded with the growth it shows and is not a stop condition, since the new tests and
    the AC8 step are part of the gate this item is meant to add. **If the gate time grows by
    more than 20%, the build stops after Step 1 and goes back to the person** (07.9); nothing
    after Step 1 is built until they decide.
  - **Lints in the binary (07.9).** Library items the binary does not use are dead code in the
    binary build, and `pub use` re-exports it does not use (for example `src/bench/mod.rs:21-58`)
    may be reported as `unused_imports`. There is no crate-wide `#![allow(…)]` in `src/main.rs` and
    no allow on a module (no `#![allow(…)]` in any file under `src/`, and no `#[allow(…)]` on a
    `mod` declaration or on `include!`). Each item that 1.97.1's `cargo clippy --all-targets -- -D
    warnings` (default features, `--features eval`, `--no-default-features`, `--no-default-features
    --features mcp`) reports in the binary gets its own `#[allow(dead_code)]` or
    `#[allow(unused_imports)]` with a one-line `//` reason above it naming who uses it (for example
    "used by the library's tests only"). An allow on a shared item also silences the lint for that
    item in the library; the reason line says so. `tests/manifest.rs::allows_are_per_item` checks
    this mechanically: it fails on any `#![allow(` in a file under `src/`; on any `#[allow(` line
    whose next line other than an attribute (such as `#[cfg(feature = …)]`), a doc comment, a plain
    `//` comment or a blank line (plain comments added 2026-12-27 by the person, during the build)
    declares a module (`mod`, `pub mod`, `pub(crate) mod`) or is an `include!`, whatever lint the
    allow names; and on any `#[allow(` line naming `dead_code` or `unused_imports` that is not
    directly preceded by a `//` reason line (a `///` or `//!` doc comment does not count). Accepted
    gaps, left to the rust-reviewer: an allow inside `cfg_attr(…)`, and an allow on the same line as
    `mod`. Step 1 records the count of allows in Measurements. If that count makes the per-item rule
    impractical, the build stops and asks the person rather than choosing a wider allow.
  - Considered and not taken: keeping the library in the package with no stability promise
    (needs an AC1 change, the person's call); moving the library tests into the binary (rewrites
    every one of those lines for no gain in the published crate).
- **P2 — Manifest.** `version = "0.1.0"`; `publish = false` (`Cargo.toml:8`) is removed;
  `repository = "https://github.com/DKDVE/ontoform"`, `readme = "README.md"`, `keywords`
  (`ontology`, `owl`, `rdf`, `mcp`, `llm`) and `categories` (`command-line-utilities`) are
  added; `include = ["/Cargo.toml", "/Cargo.lock", "/README.md", "/LICENSE", "/src/**",
  "!/src/lib.rs"]`. A binary package keeps `Cargo.lock`, which `cargo install --locked` uses.
  crates.io rewrites the README's relative links against `repository`, so links into `bench/`
  and `docs/` still resolve on the crates.io page.
- **P3 — Package check (AC1; decision 4).** `scripts/release/package-check.sh` runs, on the
  toolchain named by `rust-version`: `cargo +1.97.1 package --locked`, then
  `cargo +1.97.1 package --locked --list`, and fails if a listed path is under `bench/`,
  `tests/`, `benches/`, `docs/`, `examples/`, `.github/` or `.claude/`, ends in `.jsonl`, is
  `src/lib.rs`, or is a file larger than 1,000,000 bytes in `target/package/ontoform-0.1.0/`; or
  if the unpacked `Cargo.toml` has a `[lib]`, `[[test]]` or `[[bench]]` section. It prints the
  file list, the file count and the `.crate` size in bytes, which go into Measurements.
  `cargo publish --dry-run` is denied to Claude (`.claude/settings.json:23`); the person runs
  `cargo +1.97.1 publish --dry-run --locked` and pastes its output into Measurements.
- **P4 — Install check (AC2).** `scripts/release/install-check.sh` starts a container from the
  official `rust:1.97.1-slim` image, pinned by digest (looked up at build time and written into
  the script), with only the unpacked package of P3, `examples/acme/ontology.toml` and
  `bench/acme/DDL/ACME_small.ddl` copied in. Inside it: `cargo install --locked --path
  ontoform-0.1.0`, `ontoform --help` must list `check`, `extract`, `serve`, `export` and `diff`,
  and `ontoform check ontology.toml --ddl ACME_small.ddl` must exit 0. Needs Docker; without it
  the script fails naming Docker. The default build needs a C compiler for its native
  dependencies; if `-slim` lacks a tool the build needs, the script uses the full
  `rust:1.97.1` image instead (also pinned by digest) and Measurements says which.
- **P5 — Size measurement (AC4).** `scripts/release/measure-size.sh` builds
  `cargo build --locked --release` and `--no-default-features` into separate target
  directories, copies each binary, runs `strip`, and prints both sizes in bytes with the date
  and `git rev-parse HEAD`. Both go into Measurements and the README.
- **P6 — Release workflow `.github/workflows/release.yml` (decision 3; run by item 17's AC1).**
  Built and shape-tested here (P7); its first run is item 17's tag push (07.10).
  - `on: push: tags: ['v*']` and nothing else. Top-level `permissions: contents: read`.
  - Job `build`, matrix of the four `target`/`os` pairs above, `timeout-minutes: 30`. Steps:
    checkout (`persist-credentials: false`); `dtolnay/rust-toolchain` at the SHA `ci.yml`
    already pins, with `toolchain: 1.97.1` (the declared MSRV, so the release is built with the
    toolchain AC2 checks); a step that fails unless `GITHUB_REF_NAME` equals `v` followed by
    `Cargo.toml`'s version; `cargo build --locked --release --target <target>`; the smoke
    step of item 17's AC1: `--help` lists the five subcommands and
    `ontoform check examples/acme/ontology.toml --ddl bench/acme/DDL/ACME_small.ddl` exits 0,
    run from the built binary on its own runner; the archive (Answer 3; `tar` on Linux and
    macOS, `7z` on Windows, both preinstalled); `actions/upload-artifact`, pinned by SHA.
    No `Swatinem/rust-cache`: a release build does not restore a cache that pull-request runs
    could have written.
  - Job `release`, `needs: build`, the only job with `permissions: contents: write`:
    `actions/download-artifact` (pinned by SHA), `sha256sum` over the four archives into
    `SHA256SUMS`, then `gh release create "$TAG" --verify-tag --draft --title "$TAG"` with the
    four archives and `SHA256SUMS`, `GH_TOKEN` from `github.token` and `GH_REPO` from
    `github.repository` in `env:` (the job has no checkout). `download-artifact` runs with
    `merge-multiple: true`, so the archives land in one directory and `SHA256SUMS` lists bare
    archive names. The release is a
    **draft**: the person publishes it (item 17).
  - Every value from the event reaches `run:` through `env:`, never `${{` inside `run:`,
    as item 06's P17 requires of its files.
- **P7 — Pin and permission tests cover every workflow (decision 3).** The checks that exist
  per file today (`tests/ci.rs` for `ci.yml`, `tests/action.rs::own_workflow_pinned` for
  `ontology-diff.yml`) stay. New in `tests/release.rs`:
  - `every_workflow_pinned`: every file in `.github/workflows/` and `examples/github-action/`,
    and `action.yml`, has every `uses:` other than `./` pinned by `is_pinned`
    (`tests/workflow_text/mod.rs:44`), so `release.yml`, and any workflow added later, is
    covered without editing a test.
  - `contents_write_only_in_release`: `contents: write` appears in exactly one file of those,
    `release.yml`, exactly once, inside the `release` job, and `release.yml`'s top-level
    `permissions:` block is exactly `contents: read`.
  - `release_workflow_shape`: the `on:` block is exactly the tag trigger; the matrix has
    exactly the four pairs; the toolchain is `1.97.1`; there is a tag-equals-version step, a
    smoke step running `check` on the ACME example, `sha256sum`, `--verify-tag` and `--draft`;
    the checkout sets `persist-credentials: false`;
    no `rust-cache`; no `${{` inside any `run:` (item 06's `check_no_expressions_in_run`,
    moved from `tests/action.rs:206`, with its helper `indent` from `tests/action.rs:63`, into
    `tests/workflow_text/mod.rs` so both use it).
  - A rejects-bad-variants test, as item 12's P3 and item 06 do.
- **P8 — README (AC6, AC7, AC9; 07.6).**
  - **Install:** `cargo install --locked ontoform` in its own `bash` block; the prebuilt
    archives and `SHA256SUMS` on GitHub Releases; `--no-default-features` for a `check`-only
    build; the two measured sizes of P5.
  - **Results (AC6):** the lines of `bench/results/eval/report.md` from `## Shared settings` up to,
    not including, `## Differences (03.3)` (today lines 3–65: settings with model, temperature, runs
    and the not-recorded items; the arms table with cache directory, date, context bytes; overall
    and per-quadrant tables with intervals), copied byte for byte between `<!-- results:begin -->`
    and `<!-- results:end -->`, with the report's heading levels kept. The hand-written "First
    results" block (`README.md:266-279`, the heading through the "Full report" link) is replaced by
    this block; the "What this shows" / "What it doesn't show" text stays.
  - **Limits and credits (AC7):** the test compares with whitespace runs collapsed to one space,
    since README paragraphs wrap (`README.md:255-256`). The existing paragraphs already state most
    of AC7; the plan adds what is missing and `states_limits_and_credits` checks fixed sentences: 44
    questions with 10–13 per quadrant; "A difference counts as real only when the intervals don't
    overlap"; the model may have seen the public ACME ontology in training; one benchmark and one
    model; replay needs a clone; and the credit naming `datadotworld/cwd-benchmark-data`, commit
    `0b75eb62eaf7ea315a863cd7611ebc908149f7e0` and Apache-2.0.
  - **Stale text:** the "Status: in development" badge (`README.md:10`), the note that
    `serve`, `export` and `diff` "are still specs" (`README.md:18-22`) and the 🔜 marks in
    Commands and Roadmap (`README.md:67-69`, `:325-328`) are brought up to date, since this
    README is the crates.io page. The note's link to `#first-results` (`README.md:20`), whose
    target this block replaces, is retargeted to `#benchmark-results`.
  - **Headings:** AC6 requires the block "copied without change", so the report's `##` and
    `###` headings stay as they are; the block goes under its own top-level heading
    `## Benchmark results` (not `## Results`, which the block itself contains), after
    `## The experiment`, so the report's `##` sections sit at the
    README's top level rather than inside another section.
  - **Replay (AC9):** the command, in the fenced `bash` block right after
    `<!-- replay-command -->`, becomes `cargo run --locked --release --features eval -- eval`
    (`README.md:263` today, without `--locked`), with the sentence that it needs a clone.
- **P9 — The 40-zero placeholder (Open question 5; decision 5).** No commit can name itself, so
  the tagged commit keeps the placeholder and a later commit replaces it.
  - `tests/release.rs::no_placeholder_sha_outside_example` (active now): runs `git ls-files`,
    reads every tracked text file, and fails on a run of 40 `0` characters bounded by
    non-hex characters, except on the one `uses: DKDVE/ontoform@…` line of
    `examples/github-action/ontology-diff.yml`. The pattern is built at run time
    (`"0".repeat(40)`), so the test's source holds no such run and never matches itself; the
    scan includes `tests/`, so a copy of the literal added there is caught.
  - `tests/release.rs::example_pinned_to_release` (`#[ignore = "un-ignored by the pin commit
    after the v0.1.0 tag (spec 07, P9)"]`): the example's `uses:` line pins
    `DKDVE/ontoform@<40 hex, not all zeros> # v<version of Cargo.toml>`. Ignored, it is reported
    as `ignored` by every `cargo test`, so it stays visible.
  - The tagged commit thus passes its own tests, a checkout of `v0.1.0` passes them forever, and
    the pin commit (step 6 of item 17's sequence) replaces the zeros with
    `git rev-parse 'v0.1.0^{commit}'`, removes the `#[ignore]`, and from then on both tests
    fail on any 40-zero SHA anywhere.
  - Once un-ignored, `example_pinned_to_release` fails when `Cargo.toml` moves to the next
    version until the example is re-pinned to that release. That is intended: each release's
    pin commit updates the example.
  - The example file is not changed by this item. Its comment line
    (`examples/github-action/ontology-diff.yml:26-27`), which says item 07 publishes the first
    release, is rewritten by item 17's pin commit together with the SHA.
- **P10 — Prebuilt download in the Action (07.7; proven by item 17's AC2).** A new script
  `action/download.sh`, called from a new step `id: download` of `action.yml` before the cache step,
  with `if: steps.resolve.outputs.installed != 'true'`, so an `ontoform` of the requested version
  already on `PATH` is still used as it is (`action/resolve.sh:53-58`, `README.md:231-233`): this
  repository's own workflow keeps testing the binary built from the pull request
  (`.github/workflows/ontology-diff.yml:31-32`) even after a release of that version exists. It
  reads `ONTOFORM_VERSION` (the resolved version), `RUNNER_OS` and `RUNNER_ARCH` (set by the runner,
  not inputs) and maps `Linux/X64`, `macOS/X64`, `macOS/ARM64`, `Windows/X64` to the four targets.
  For a mapped pair it downloads
  `https://github.com/DKDVE/ontoform/releases/download/v<version>/<archive>` and `SHA256SUMS` with
  `curl -fsSL` (no token: the release is public), checks the archive's SHA-256 against its line
  (`sha256sum` where present, as on Linux and in Git Bash on Windows, else `shasum -a 256`, as on
  macOS; neither present fails the run), extracts the archive into `$RUNNER_TEMP/ontoform-bin` (`tar
  -xzf`; on Windows `7z x`, preinstalled on `windows-2025`), which by Answer 3's layout puts the
  binary in `$RUNNER_TEMP/ontoform-bin/ontoform-<version>-<target>/`; that inner directory, which
  the script checks holds `ontoform` (or `ontoform.exe`), is the one it adds to `$GITHUB_PATH`. The
  path written there is built from `$RUNNER_TEMP` exactly as the runner gives it, a Windows path on
  Windows, never converted with `cygpath -u`, so later steps resolve it; only item 17's AC2 runs can
  prove this. It then writes `downloaded=true`. For any other pair, or a version with no release
  (HTTP 404), it writes `downloaded=false` and the existing cache-and-`cargo install` steps run
  (`action.yml:56-77`, now also conditioned on `steps.download.outputs.downloaded != 'true'`). A
  checksum mismatch, or a download error other than HTTP 404, fails the run; neither is a fallback.
  The check proves the archive matches the `SHA256SUMS` published with it, not who built it; the
  README says so. The prebuilt binary has the default features; `check` and `diff` behave the same
  in every build. `tests/action.rs`: the new line joins `ALLOWED_RUNS` (`tests/action.rs:45`);
  `download.sh` joins `scripts()` (`tests/action.rs:283`), so `check_env_covers_scripts` covers it;
  `action_scripts_behave` gains cases with a stub `curl` serving archives built with Answer 3's
  layout (one top-level directory), so a wrong `PATH` entry fails the test (each mapped pair, an
  unmapped pair, a 404, another HTTP error, a bad checksum); and
  `action_yml_shape_pins_and_permissions` checks that the download step carries the `installed !=
  'true'` condition. The README's Action section (`README.md:228-230`), which says the Action always
  runs `cargo install`, is rewritten to say it downloads the prebuilt binary on the four runner
  types and installs with `cargo install` elsewhere.

### Release sequence

Moved to item 17 (07.10): the tag push, the draft release, `cargo publish`, publishing the
release and the pin commit, each step that cannot be undone with the check that must pass right
before it, are in `docs/specs/17-release-0-1-0.md`. This item builds the scripts that sequence
runs (P3, P4, P5, the AC9 replay check) and `scripts/release/preflight.sh`, which checks, on the
commit to be released: the tree is clean and `HEAD` equals `origin/main`; `Cargo.toml`'s version
is `0.1.0`; no tag `v0.1.0` exists locally or on `origin`; `VERIFY_CARGO_FLAGS=--locked bash
.claude/scripts/verify.sh` passes; P3, P4 and the AC9 replay check pass; crates.io has no crate
`ontoform` (`https://crates.io/api/v1/crates/ontoform` answers 404 to a request with an
identifying `User-Agent`, as crates.io's data-access policy asks; any other answer, including
a refusal, fails the check rather than counting as free); and the dag-agent README on
its default branch states the key-derivation policy of decision 1. Built and run here, it is
expected to pass every check except those that need the merge (`HEAD` equals `origin/main`);
the build records which.

### Design

```rust
// src/modules.rs (new): the module tree, shared by src/lib.rs and src/main.rs (P1).
#[cfg(feature = "eval")]
pub mod bench;
pub mod check;
// … the rest of today's src/lib.rs:16-30, unchanged …

// src/lib.rs: //! docs, #![warn(missing_docs)], then
include!("modules.rs");

// src/main.rs: include!("modules.rs"); `ontoform::x` → `crate::x`; the inline CLI modules move
// into `mod cli { … }`; per-item allows only, each with a reason (07.9).
```

No new types and no behaviour change in any command. `ontoform --version` prints
`ontoform 0.1.0`.

### Files touched

- `Cargo.toml`: P1's `[[bin]]`, P2's metadata, version and `include`.
- `src/modules.rs` (new), `src/lib.rs`, `src/main.rs` (P1).
- `README.md` (P8, P10's checksum sentence, P5's sizes).
- `.github/workflows/release.yml` (new, P6).
- `action.yml`, `action/download.sh` (new) (P10).
- `examples/github-action/ontology-diff.yml`: not in this item; item 17's pin commit (P9).
- `scripts/release/package-check.sh`, `install-check.sh`, `measure-size.sh`,
  `replay-check.sh`, `preflight.sh` (new).
- `tests/manifest.rs` (AC3), `tests/readme.rs` (new: AC6, AC7, AC9), `tests/release.rs` (new:
  P7, P9), `tests/action.rs` (P10), `tests/workflow_text/mod.rs` (P7's moved helper).
- `.claude/scripts/verify.sh`: AC8's `cargo tree` step and the summary line.
- This spec: Measurements, ticked criteria, run links.

**Public API changes:** none to commands or flags. The published crate has no library (07.1);
the repository's library keeps its items for the tests.

### Test plan

| Test | Checks |
|---|---|
| `scripts/release/package-check.sh` | AC1 and decision 4 (P3); output pasted into Measurements. The person's `cargo publish --dry-run` output too. |
| `scripts/release/install-check.sh` | AC2 (P4); output pasted. |
| `tests/manifest.rs::metadata_features_licences` | AC3: `license = "MIT"`, `repository`, `description`, `rust-version = "1.97.1"`; `features.default` is exactly `["extract", "mcp"]`; every `version` in `[dependencies]` and `[dev-dependencies]` is `MAJOR.MINOR` (no patch, no `=`, no `*`); `LICENSE` starts with `MIT License`; `bench/acme/LICENSE` holds `Apache License` and `Version 2.0`; `bench/acme/NOTICE` exists. Plus P2: `include` is exactly the allowlist and `publish` is absent. |
| `scripts/release/measure-size.sh` | AC4 (P5). |
| `tests/readme.rs::results_match_recorded_report` | AC6: the lines between the markers equal the report's lines from `## Shared settings` to before `## Differences (03.3)`, byte for byte; the block names all three arms and the four quadrants. |
| `tests/readme.rs::states_limits_and_credits` | AC7: the fixed sentences of P8 and the credit. |
| `verify.sh` step "dependency tree of the shipped builds" | AC8: with `--no-default-features`, none of `dag-agent`, `ratatui`, `crossterm`, `rig`, `rig-core`, `rmcp`, `rusqlite`; with default features, neither `ratatui` nor `crossterm`. `tests/manifest.rs::metadata_features_licences` also checks `dag-agent` is optional with `default-features = false` and named only by `extract` and `eval`, and `rmcp` only by `mcp`. |
| `tests/readme.rs::results_replay_from_readme_command` | AC9. `#[ignore]` (a clean clone and an LTO release build take minutes and need the network to fetch); run by `scripts/release/replay-check.sh` with `--ignored`, in Step 9 of this build and again by `preflight.sh`. It clones `HEAD` into a temporary directory, runs `cargo fetch --locked` and `cargo build --locked --release --features eval` with network, then runs the README's command with every `*_API_KEY` and `DAG_AGENT_BASE_URL` unset, `CARGO_NET_OFFLINE=true`, under `unshare -rn` (else `unshare -n`); if neither can create a network namespace it panics naming the missing capability. The output must equal `bench/results/eval/report.md` and contain the README's block. |
| `tests/action.rs::action_scripts_behave`, `action_yml_shape_pins_and_permissions` | P10's download step, with stubs; the live runs are item 17's AC2. |
| `tests/release.rs::every_workflow_pinned`, `contents_write_only_in_release`, `release_workflow_shape`, `checks_reject_bad_variants` | Decision 3 (P7): the release workflow file before any run; the run itself is item 17's AC1. |
| `tests/manifest.rs::allows_are_per_item` | 07.9: no crate-wide or module-wide allow; every `dead_code` or `unused_imports` allow has a reason line (P1). |
| `tests/release.rs::no_placeholder_sha_outside_example`, `example_pinned_to_release` | Open question 5 (P9). |

No proptest invariants: nothing here takes generated input.

### Cache and determinism

No LLM call is added or changed. The committed caches replay as today (`verify.sh` replay
steps, unchanged). Decision 1 keeps them replaying for users: `--locked` makes `cargo install`
and the README's replay command use the committed `Cargo.lock` (dag-agent 0.1.1); a dag-agent
patch release cannot change key derivation by its stated policy; and a future dag-agent minor
release is reached only by changing `"0.1"` in `Cargo.toml`, in a reviewed commit that must pass
the replay steps. `ontoform check` is untouched.

### Binary size and build time

No dependency is added; `Cargo.lock` is unchanged. P5 measures the stripped release binary on the
branch before and after, and both numbers go into Measurements. P1 compiles the module tree twice in
the repository; the cold `cargo build` time and the cold gate time are measured before and after and
recorded. The published crate compiles it once.

### Steps

Each commits on its own, tests first where there is a test.

1. P1: measure the "before" times and sizes on the branch's commit before Step 1 (the plan commits
   only); then `tests/manifest.rs::allows_are_per_item`, then `src/modules.rs`, `src/lib.rs`,
   `src/main.rs`, `[[bin]]`, the per-item allows; measure build and gate time and binary sizes
   before and after, and the count of allows; `/verify` passes. **Stop here and go back to the
   person if the gate time grew by more than 20%, or if the per-item allows are impractical
   (07.9).**
2. `tests/manifest.rs::metadata_features_licences` and P2 in `Cargo.toml`.
3. `scripts/release/package-check.sh`; run it; file list, count and size into Measurements.
4. `verify.sh` AC8 step.
5. `scripts/release/measure-size.sh`, `install-check.sh`; run both; output into Measurements.
6. `tests/workflow_text/mod.rs` gets `check_no_expressions_in_run`; `tests/release.rs` P7 tests,
   then `.github/workflows/release.yml`.
7. `tests/release.rs` P9 tests.
8. `tests/readme.rs` AC6 and AC7 tests, then the README (P8, sizes).
9. `tests/readme.rs::results_replay_from_readme_command` and `scripts/release/replay-check.sh`;
   run it.
10. `tests/action.rs` cases, then `action/download.sh` and `action.yml` (P10).
11. `scripts/release/preflight.sh`; run it and record which checks pass before the merge;
    the final cold gate time (P1); `/verify`; rust-reviewer on `git diff main...HEAD`; fixes;
    tick AC1–AC4 and AC6–AC9 with their checks. AC1 also needs the person's
    `cargo +1.97.1 publish --dry-run --locked` output on the branch, which Claude cannot run:
    the status stays `In progress` until the person pastes it, then becomes `Ready to merge`.
    Every criterion of this item can be met before the merge (07.10).

### Plan risks

- **Double compile (P1).** Raises the repository's build and gate time; measured, not guessed,
  and over 20% stops the build (07.9).
- **Code merged before its first run.** The release workflow (P6) and the download step (P10)
  are merged on their shape and stub tests; their first real runs are item 17's. A fault in the
  release workflow shows up before the release is published and is fixed on a branch (item 17's
  sequence, step 3). The download step can only run once the release is public (it downloads
  without a token), so a fault found there needs a 0.1.1 (item 17, Risks).
- **The draft release.** Without `--verify-tag`, `gh release create` creates a missing tag
  itself; with it, the job fails if `v0.1.0` is not already on `origin`, so the workflow can
  never make a tag the person did not push.
- **README ahead of the release.** Between this merge and item 17's step 5, the README on
  `main` describes `cargo install --locked ontoform`, the prebuilt archives and the Action's
  download, none of which exist yet. Accepted: until item 17's step 4, the README's
  `cargo install --locked ontoform` fails, and so does the Action (its download gets a 404 and
  its `cargo install` fallback finds no crate), exactly as the Action fails on `main` today; item
  17 makes them true, and `main` is not what crates.io shows until step 4.
- **dag-agent's README statement** is a separate change in another repository; `preflight.sh`
  checks it is there.
- **Name on crates.io.** `preflight.sh` checks it; if taken, the person decides a new name before
  any step that cannot be undone.

### Measurements

_Filled in during the build: binary sizes, cold build and gate times before and after P1, the
count of per-item allows, the package file list, count and `.crate` size, and the person's
`cargo publish --dry-run` output._

All measured 2026-12-27 on one machine (x86_64 Linux, 8 cores, WSL2), with nothing else
building during the timed runs. "Cold" means after `cargo clean`. Gate = `bash
.claude/scripts/verify.sh`; build = `cargo build --locked`.

**P1, Step 1 (07.9's 20% rule).** Before: `69a03ff` (plan commits only). After: `0031940` (P1
alone).

| Run | Build before | Build after | Gate before | Gate after |
|---|---:|---:|---:|---:|
| 1 | 145.5 s | 121.7 s | 659.9 s | 773.3 s |
| 2 | 101.9 s | 119.6 s | 580.7 s | 743.4 s |
| 3 | 89.8 s | 118.2 s | 689.5 s | 784.1 s |
| **Median** | **101.9 s** | **119.6 s** | **659.9 s** | **773.3 s** |

The median gate time grew by 17.2% (773.3 / 659.9), the median build time by 17.4%. Under 20%,
so the build went on. The margin is small next to the noise: the three "before" gate runs span
580.7–689.5 s. The first "after" gate runs failed at `cargo fmt --check` within a second (a
trailing blank line in the Step 1 commit); the commit was amended and the three runs above were
taken again on `0031940`.

**Per-item allows (P1, 07.9): 0.** `cargo clippy --all-targets -- -D warnings` reports nothing in
the binary in any of the four feature sets of P1, on 1.97.1 and on the stable toolchain, so no
allow was added. `tests/manifest.rs::allows_are_per_item` passes on a `src/` with no allow.

**Final cold gate time (Step 11)** at `650dfe2`: 933.3 s, 859.4 s, 816.7 s; median 859.4 s.
That is +30.2% on the median before P1 (659.9 s) and +11.1% on the median after P1 (773.3 s):
P1's double compile plus the tests and the AC8 `cargo tree` step this item adds. As P1 says, it
is recorded and is not a stop condition.

**Stripped release binary, x86_64 Linux (AC4, P5).**

| Commit | Default features | `--no-default-features` |
|---|---:|---:|
| `69a03ff`, before P1 | 11,353,984 bytes | 3,562,592 bytes |
| `0031940`, after P1 | 11,314,592 bytes | 3,543,264 bytes |
| `b9d5a4d`, `scripts/release/measure-size.sh` | 11,314,592 bytes | 3,543,264 bytes |

Nothing under `src/`, `Cargo.toml` or `Cargo.lock` changed after `b9d5a4d`. The README gives the
`b9d5a4d` sizes with that commit and date.

**Package (AC1, P3)**, `scripts/release/package-check.sh` on 1.97.1 at `1361401`: passed. 69
files; `.crate` 206,100 bytes (`Packaged 69 files, 791.0KiB (201.3KiB compressed)`); `Verifying
ontoform v0.1.0` succeeded. Cargo warned that it ignores the library (`src/lib.rs` not included),
the eleven `[[test]]` targets and the two `[[bench]]` targets, as P1 and Answer 4 expect; the
unpacked manifest has no `[lib]`, `[[test]]` or `[[bench]]`. Files: `.cargo_vcs_info.json`,
`Cargo.lock`, `Cargo.toml`, `Cargo.toml.orig`, `LICENSE`, `README.md`, `src/hash.rs`,
`src/json.rs`, `src/main.rs`, `src/model_name.rs`, `src/modules.rs`, and every `.rs` file under
`src/bench/` (15), `src/check/` (7), `src/diff/` (5), `src/export/` (6), `src/extract/` (10),
`src/ontology/` (5), `src/schema/` (3) and `src/serve/` (7). Two `include_str!` calls reach
outside `src/` (`src/check/mod.rs:131`, `src/extract/leak.rs:49`); both are in `#[cfg(test)]`
code, which the published binary never compiles.

**`cargo +1.97.1 publish --dry-run --locked` (AC1)**, run by the person on 2026-12-28 at
`583c692`; the log (`/tmp/dry-run.log`), recorded by Claude from that file:

```text
    Updating crates.io index
   Packaging ontoform v0.1.0 (/root/ontoform)
warning: ignoring library `ontoform` as `src/lib.rs` is not included in the published package
warning: ignoring test `action` as `tests/action.rs` is not included in the published package
warning: ignoring test `check` as `tests/check.rs` is not included in the published package
warning: ignoring test `ci` as `tests/ci.rs` is not included in the published package
warning: ignoring test `diff` as `tests/diff.rs` is not included in the published package
warning: ignoring test `eval` as `tests/eval.rs` is not included in the published package
warning: ignoring test `export` as `tests/export.rs` is not included in the published package
warning: ignoring test `extract` as `tests/extract.rs` is not included in the published package
warning: ignoring test `harness` as `tests/harness.rs` is not included in the published package
warning: ignoring test `manifest` as `tests/manifest.rs` is not included in the published package
warning: ignoring test `readme` as `tests/readme.rs` is not included in the published package
warning: ignoring test `release` as `tests/release.rs` is not included in the published package
warning: ignoring test `serve` as `tests/serve.rs` is not included in the published package
warning: ignoring benchmark `check` as `benches/check.rs` is not included in the published package
warning: ignoring benchmark `serve` as `benches/serve.rs` is not included in the published package
    Updating crates.io index
    Packaged 69 files, 795.9KiB (202.7KiB compressed)
   Verifying ontoform v0.1.0 (/root/ontoform)
   Compiling ontoform v0.1.0 (/root/ontoform/target/package/ontoform-0.1.0)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2m 04s
   Uploading ontoform v0.1.0 (/root/ontoform)
warning: aborting upload due to dry run
```

The archive builds and verifies on 1.97.1 and stops before the upload.

The package's size, as measured each time (KiB = 1,024 bytes):

| Commit | Measured by | Files | Uncompressed | `.crate` (compressed) |
|---|---|---:|---:|---:|
| `1361401` | `package-check.sh` (Claude, 2026-12-27) | 69 | 791.0 KiB | 206,100 bytes (201.3 KiB) |
| `583c692` | `cargo +1.97.1 publish --dry-run --locked` (person, 2026-12-28) | 69 | 795.9 KiB | 202.7 KiB |
| `ffce20c` | `package-check.sh` (Claude, 2026-12-28) | 69 | not printed | 207,612 bytes (202.7 KiB) |

The dry-run log names no commit. `583c692` is `HEAD` at the time the log was written (04:49 UTC,
2026-12-28; the next commit, `ffce20c`, is from 05:05). `cargo publish` refuses a dirty tree
without `--allow-dirty`, which the command did not pass, so the archive was built from that
commit.

**Why the figures differ.** Among the packaged files, only `README.md` changed between `1361401`
and `583c692` (`git diff --stat 1361401 583c692 -- Cargo.toml Cargo.lock README.md LICENSE
src`). It grew from 19,006 to 24,044 bytes in `66b9263` (P8): +5,038 bytes, 4.9 KiB, exactly the
difference between 791.0 and 795.9 KiB. The compressed size grew by about 1.4 KiB. The dry run
prints the `.crate` size only to 0.1 KiB, so its exact byte count is not known. `ffce20c` changes
only this spec, which is not packaged, and its 207,612 bytes round to the same 202.7 KiB. Byte
equality with the dry run's archive is not shown: `.cargo_vcs_info.json` holds the commit SHA, so
the two archives differ in that file, though its length is the same.

**Install check (AC2, P4)**, `scripts/release/install-check.sh` on 2026-12-28 at `ffce20c`, after
`package-check.sh` at the same commit (69 files, `.crate` 207,612 bytes): passed. Docker was not
reachable on 2026-12-27; the person then set up native docker-ce in this WSL distro. The image is
the full `rust:1.97.1`, pinned as
`rust:1.97.1@sha256:b1b3c9c0d921d7fa0a6d1f9ec7e4eab87f8c8ec97644c3d791450f131dec813f`, not
`-slim`: the default build compiles `aws-lc-sys` with `cc` (`cargo tree -e normal,build` lists
`aws-lc-sys`, `cc` and `cmake`), and `-slim` has no C compiler. That choice was made from the
dependency tree, not from a failed `-slim` run. Output, with the image pull and the `Compiling`
lines left out:

```text
image: rust:1.97.1@sha256:b1b3c9c0d921d7fa0a6d1f9ec7e4eab87f8c8ec97644c3d791450f131dec813f
  Installing ontoform v0.1.0 (/tmp/w/ontoform-0.1.0)
    Updating crates.io index
    Finished `release` profile [optimized] target(s) in 4m 24s
  Installing /tmp/inst/bin/ontoform
   Installed package `ontoform v0.1.0 (/tmp/w/ontoform-0.1.0)` (executable `ontoform`)
Commands:
  check    Validate an ontology against the DDL. Never calls an LLM or the network
  diff     Show what changed between two ontology files, in business terms. […]
  export   Write the ontology as RDF/OWL and its R2RML mapping, both in Turtle, […]
  eval     Measure agent accuracy on the ACME Insurance benchmark (needs the `eval` feature)
  extract  Draft a fresh ontology.toml from a DDL through an LLM pipeline […]
  serve    Serve an ontology to MCP clients over stdio (needs the `mcp` feature). […]
  help     Print this message or the help of the given subcommand(s)
ontoform 0.1.0
ontology.toml:53:1: warning[abstract-concept]: concept `party` has no table, so it is abstract
check: exit 0
install-check: passed
```

**AC9 replay**, `scripts/release/replay-check.sh` at `440ac95`: passed in 254.5 s. A clean clone
of that commit, `cargo fetch --locked` and the LTO release build with network, then the README's
command under `unshare -rn` with `CARGO_NET_OFFLINE=true` and no `*_API_KEY` or
`DAG_AGENT_BASE_URL`. The output equals `bench/results/eval/report.md` and contains the README's
block. (A first run at `1c54b45` failed in the test itself: it read `HEAD` after cloning while
later commits were being made. Fixed in `440ac95`.)

**Preflight (release sequence)**, `scripts/release/preflight.sh` at `d2f61df`. Pass: clean tree;
version is 0.1.0; no tag `v0.1.0` locally or on `origin`; the gate with `--locked`; the package
check (AC1); the replay check (AC9); the crate name `ontoform` is free on crates.io (HTTP 404).
Fail, as expected before the merge: `HEAD` is not `origin/main` (`origin/main` is `3e16bf9`).
Fail, needing the person: the install check (AC2; no Docker daemon on this machine), and
dag-agent's README on its default branch does not yet state that cache-key derivation changes
only in a minor version (decision 1; a separate change in the dag-agent repository).

Run again on 2026-12-28 at `583c692`, after dag-agent's policy was merged into its `master`
(README line 171). Pass: clean tree; version is 0.1.0; no tag `v0.1.0` locally or on `origin`;
the gate with `--locked`, on stable 1.101.0; the package check (AC1); the replay check (AC9); the
crate name free on crates.io; dag-agent states its key-derivation policy. Fail: `HEAD` is not
`origin/main` (`3e16bf9`), as expected before the merge; the install check (AC2; no Docker
daemon reachable, see above).

### Build notes

Recorded 2026-12-27, during the build.

1. **The 20% stop** applies to P1's own effect at Step 1 (confirmed by the person). It grew the
   gate time by 17.2% (Measurements), so the build went on. The Step 11 time is recorded, not
   tested against 20%.
2. **P10, download errors (decided by the person).** Only a 404 for the release archive counts as
   "no binary for this version" and falls back to `cargo install`; so does a runner with no
   prebuilt target. Any other download error, a `SHA256SUMS` that is missing or has no line for
   the archive, and a checksum mismatch fail the run. `tests/action.rs::action_scripts_behave`
   has a stand-in case for each: every mapped runner, an unmapped runner, a 404, an HTTP 500, no
   response at all (curl exits with no status, read as `000`), a release with no `SHA256SUMS`,
   and a bad checksum. The stub `curl` behaves as real curl does with `--fail -w
   '%{http_code}'`, which still prints the status and exits 22. Real curl was checked against a
   missing GitHub release asset: it printed `404` and exited 22. On a host without `7z`, the
   Windows `.zip` in the test is a gzipped tar behind a stub `7z`, so only the script's `7z x`
   call is checked there; item 17's AC2 runs prove Windows extraction.
3. **`allows_are_per_item` skips plain `//` comments** between an allow and its item (decided by
   the person; P1's text says so). After the rust-reviewer's notes it also reads an attribute
   across its lines, treats `#[expect(` like `#[allow(`, skips `/* … */` comments, and covers
   `pub(super) mod` and `pub(in …) mod`. Each has a case in `allow_check_rejects_bad_variants`.
4. **Wording.** Over-long lines in What, P1, P8, P10, Binary size and Steps are reflowed, with the
   words unchanged; P1's comment rule now names plain `//` comments. Claude did not have a list of
   the remaining small wording points, so these are the ones it found. If the person meant others,
   they are still open.
5. **Version 0.1.0 and the extract fixtures.** `extract` writes `CARGO_PKG_VERSION` into the
   draft's `# ontoform-version:` header (`src/extract/toml_out.rs:47`), so the two committed
   fixtures `tests/fixtures/extract/acme{,-first}/expected.toml` change that one line to 0.1.0.
   Their replay caches are unchanged and still replay. They must change with every version.
   `bench/generated/acme-ontology.toml` and the `bench/cache/*/run.toml` files keep 0.0.0, the
   version that recorded them. The ontoform version is recorded and never compared
   (`src/bench/run.rs:153`), and the generated arm strips the draft's header, so the eval report
   is unchanged. `Cargo.lock` changes only in ontoform's own version line.
6. **README structure.** Item 03's block ends in `### HQHS`, so the "What this shows" and "What
   it doesn't show" text gets its own heading, `## Reading the results`; the text is unchanged
   apart from one added bullet for AC7 (the public ACME ontology). An `## Install` section holds
   the install commands, the prebuilt archives, `SHA256SUMS` with what it does and does not prove,
   and the sizes.
7. **The published `eval` feature** still exists in the packaged manifest but cannot replay
   anything without a clone (07.4, 07.6), as the README says.
8. **Review fixes**, after the rust-reviewer: the permission check rejects `write-all` and keys
   workflows by path; `package-check.sh` creates `target/` before logging into it;
   `measure-size.sh` and the AC8 step use an empty-array form that bash 3.2 accepts; the AC8
   `cargo tree` runs use `--locked` when the gate does.
9. **Stable 1.101.0** (2026-12-28, reported by the person and seen in the second preflight run):
   the full gate passes locally on stable 1.101.0, the release that added clippy's
   `unnecessary_box_pin` lint. The P1 and Step 11 timings above were taken on stable 1.100.1.
