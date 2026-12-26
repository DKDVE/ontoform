# 07 — Publish 0.1

**Status:** Approved
**Backlog item:** 07 · **Depends on:** 00, 01, 02, 03, 04, 05, 06

Sources cited below. There is no ontoform code yet, so every `path:line` points to one of:
- `dag-agent:` the published crate dag-agent 0.1.1, paths relative to its root. The local
  checkout `~/dag-agent` at tag `v0.1.1` has the same `src/`.
- `ACME:` [datadotworld/cwd-benchmark-data](https://github.com/datadotworld/cwd-benchmark-data)
  at commit `0b75eb62eaf7ea315a863cd7611ebc908149f7e0`, paths relative to its root.
- `CLAUDE.md`, `README.md`, `.claude/settings.json` and other specs in this repository.

## What

Anyone can run `cargo install --locked ontoform`, or download a prebuilt binary for x86_64 Linux,
macOS or Windows from GitHub Releases, and get the `ontoform` binary with `check`, `extract`,
`serve`, `export` and `diff`. The README shows the ACME results from item 03 — schema only,
generated, reference — with the model, temperature, date, run count and cache files behind them,
a plain statement of what those numbers do not show, and the command that replays them from a
clone of the repository. ontoform is MIT-licensed; the vendored benchmark keeps its Apache-2.0
licence.

## Why

- **Problem:** until it is published, ontoform can only be used by building from this
  repository, and its numbers sit in spec files no visitor reads. The README today says
  "Status: in development" and lists planned commands only (`README.md:6`).
- **Who hits it:** every prospective user; the benchmark reader.
- **Cost of not doing it:** the project stays private in practice, and its claims stay untested
  by anyone else.

## Decisions

Decisions for this item (2026-12-22):

- **07.1 — Binary only.** The crate is binary-only in 0.1; a library API comes later.
- **07.2 — Features and MSRV.** Default features: `extract` and `mcp` on. MSRV 1.97.1, matching
  dag-agent.
- **07.3 — Prebuilt binaries.** For x86_64 Linux, macOS and Windows, on GitHub Releases.
- **07.4 — Nothing from the benchmark in the crate.** No ACME data and no caches in the crate;
  replay runs from a clone.
- **07.5 — Licences.** ontoform is MIT; `bench/acme/` keeps its Apache-2.0 `LICENSE` and `NOTICE`.
- **07.6 — README.** The README states that `eval` replay needs a clone of the repository.

Further decisions for this item (2026-12-22, second round):

- **07.7 — Prebuilt download in the Action.** Item 06's Action installs with `cargo install` in
  0.1 and does not depend on this item (Decision 06.8). This item adds a prebuilt-binary
  download to the Action as an optimisation, using the binaries of 07.3 for the Action's
  `version`, with `cargo install` kept for any other platform.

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
- No prebuilt binaries beyond the three platforms of 07.3.
- No benchmark data or caches in the crate (07.4).
- No new features: anything not in items 00–06 waits for a later backlog.

## Acceptance criteria

- [ ] AC1 — `cargo package` succeeds (it builds and verifies the same archive that would be
  published), and `cargo package --list` contains no file larger than 1 MB, nothing under
  `bench/` and no library target (07.1, 07.4). A person also runs `cargo publish --dry-run`,
  which Claude may not run (`.claude/settings.json:23`). (checked by: those commands; their
  output pasted into this spec)
- [ ] AC2 — In a clean container with only the Rust toolchain at `rust-version` 1.97.1,
  `cargo install --locked --path target/package/ontoform-0.1.0` (the unpacked archive of AC1)
  succeeds; `ontoform --help` lists the subcommands `check`, `extract`, `serve`, `export` and
  `diff`; and `ontoform check` on item 01's committed ACME example and the ACME DDL, copied into
  the container from the clone, exits 0. (checked by: `scripts/release/install-check.sh`, its
  output pasted into this spec)
- [ ] AC3 — `Cargo.toml` declares `license = "MIT"`, repository, description and
  `rust-version = "1.97.1"`; the default features are exactly `extract` and `mcp`; every
  dependency is pinned to a minor version (`CLAUDE.md`, Conventions); and the repository has an
  MIT `LICENSE` at its root while `bench/acme/` keeps its Apache-2.0 `LICENSE` and `NOTICE`.
  (checked by: `tests/manifest.rs::metadata_features_licences`)
- [ ] AC4 — On x86_64 Linux, the stripped release binary is measured in bytes with default
  features and with `--no-default-features`, and both sizes are recorded with the date and commit
  in this spec and the README. (checked by: `scripts/release/measure-size.sh`, which builds,
  strips and prints both sizes)
- [ ] AC5 — A release workflow builds binaries for x86_64 Linux, macOS and Windows and attaches
  them to the GitHub Release for the tag; each binary runs `ontoform check` on the ACME example
  with exit code 0 in that workflow. (checked by: the release run for the tag, linked in this
  spec)
- [ ] AC6 — The README's results table shows all three arms overall and per quadrant, with
  confidence intervals, context sizes and the model, temperature, date, run count and cache
  directory, copied without change from item 03's committed expected report (the file item 03
  AC2 replays against). (checked by: `tests/readme.rs::results_match_recorded_report`)
- [ ] AC7 — The README says, at least: the benchmark has 44 questions, 10–13 per quadrant; a
  difference is called real only when confidence intervals do not overlap; the model may have
  seen the public ACME ontology in training; the results are for one benchmark and one model;
  and `eval` replay needs a clone of the repository (07.6). It credits the ACME benchmark with
  its repository, commit and Apache-2.0 licence. (checked by: `tests/readme.rs::states_limits_and_credits`)
- [ ] AC8 — dag-agent is optional with `default-features = false` and enabled only by the
  `extract` and `eval` features; rmcp is optional and enabled only by `mcp`;
  `cargo tree -e normal --no-default-features` lists none of `dag-agent`, `ratatui`,
  `crossterm`, `rig`, `rig-core`, `rmcp` or `rusqlite`; and `cargo tree -e normal` with default
  features lists neither `ratatui` nor `crossterm`. (checked by: a `cargo tree` step in
  `.claude/scripts/verify.sh`)
- [ ] AC9 — The README's install command includes `--locked`. Its replay command (which enables
  the off-by-default `eval` feature shared by items 00 and 03) is in a fenced block the test
  extracts; run from a clean clone with no API key set, after `cargo fetch --locked` and a build
  with network, then with only the replay step run under `--offline` and networking disabled
  (`unshare -n`, or a container with `--network none`; where neither is allowed the test fails
  with a message naming the missing capability, never passes silently; `DAG_AGENT_BASE_URL`
  alone is not enough because it overrides only the default provider,
  `dag-agent:src/nodes/provider.rs:20`, `:297`), it prints a results table byte-identical to the
  README's, which equals item 03's committed expected report. (checked by:
  `tests/readme.rs::results_replay_from_readme_command`)
- [ ] AC10 — After the release, the Action of item 06 downloads the prebuilt binary for its
  `version` on x86_64 Linux, macOS and Windows runners (the platforms of 07.3) instead of
  building it, and falls back to `cargo install --locked ontoform --version <version>` on any
  other platform (07.7). (checked by: one test pull request run per runner type, opened by a
  person and linked in this spec, each log showing the download and no build, plus one run on
  another platform showing the `cargo install` fallback)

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
- **Apple silicon.** 07.3 names x86_64 for macOS; Apple-silicon Macs run that binary only through
  Rosetta 2, or build with `cargo install`.
- **Numbers age.** A README result recorded with one model on one date reads as current long after
  the model is replaced; the date beside every number (AC6) is the only defence.
- **Name.** The crate name `ontoform` must be free on crates.io at publish time.

## Open questions

1. How committed caches keep replaying across dag-agent patch releases: `--locked` alone, a pinned
   dag-agent patch version (`=0.1.1`), or a stated policy on dag-agent key-derivation changes.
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

_Left empty until Status is `Approved`._
