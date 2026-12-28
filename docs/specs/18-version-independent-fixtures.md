# 18 — Version-independent extract fixtures

**Status:** Ready to merge
**Backlog item:** 18 · **Depends on:** none (item 19 benefits from it)

Sources cited below: the files of this repository at `main` `9b576c6`, and
`docs/specs/07-publish-0-1.md` (item 07, Done).

## What

A maintainer can change the version in `Cargo.toml` (for example to 0.1.1 for item 19), and
`cargo test --test extract` still passes without editing any committed extract fixture. The tests
that compare a replayed ACME draft with its committed `expected.toml` stop comparing the ontoform
version written in the draft's header, and compare every other byte as before. A separate check
still requires that a replayed draft names the version that is running, so the header line cannot
silently disappear or go stale. `ontoform extract` itself does not change: it still writes the
running version into the header. The two committed ACME drafts get back the version that recorded
them, `0.0.0`, so each is again exactly the file `extract` wrote, and the `acme` fixture's README
says that the version on line 2 is not compared (18.5).

## Why

- **Problem:** `extract` writes `env!("CARGO_PKG_VERSION")` into the draft's
  `# ontoform-version:` header line (`src/extract/toml_out.rs:43`, `src/extract/toml_out.rs:47`).
  Two tests compare a replayed ACME draft with the committed fixture byte for byte:
  `no_call_bypasses_cache` (`tests/extract.rs:582-585`) and `acme_draft_replays_offline`
  (`tests/extract.rs:2320-2323`). Both read `tests/fixtures/extract/acme/expected.toml`, whose
  line 2 is `# ontoform-version: 0.1.0`. A version bump therefore breaks both tests until the
  fixture's line is edited by hand. Item 07 had to do exactly that for 0.1.0
  (`docs/specs/07-publish-0-1.md:841-848`, Build notes 5; commit `1361401`).
- **The backlog's claim checked against the code:** the backlog names two fixtures,
  `acme` and `acme-first`. Only `acme` is compared by a test. No test reads
  `tests/fixtures/extract/acme-first/` (its README says so,
  `tests/fixtures/extract/acme-first/README.md`, last paragraph; a search of `tests/` and `src/`
  for `acme-first` finds no reader). Commit `1361401` still changed its line 2 from `0.0.0` to
  `0.1.0`, although that recording was made by 0.0.0 (README: recorded 2026-12-25, before 0.1.0).
- **What already checks the running version:** `header_names_version_model_cache`
  (`tests/extract.rs:763-781`) records a draft on the `mini` fixture and requires its header to
  start with `# ontoform-version: {CARGO_PKG_VERSION}`; the unit test `header_forms`
  (`src/extract/toml_out.rs:232-238`) does the same for the header function. Neither reads a
  committed fixture, so neither breaks on a version bump.
- **Who hits it:** the maintainer cutting a release (item 19 is next), who today must edit an
  extract fixture as part of the version bump.
- **Not every test is version-independent, by design:** `example_pinned_to_release`
  (`tests/release.rs:461-484`) requires the example workflow's pin comment to name `Cargo.toml`'s
  version (`examples/github-action/ontology-diff.yml:28`, `# v0.1.0`), so a version bump alone
  still fails the full `cargo test`. That test exists to make each release update the pin; it is
  out of scope here (see Non-goals).
- **Cost of not doing it:** every release edits a test fixture for a reason that has nothing to do
  with what the fixture proves, and a release commit mixes a version bump with fixture edits that
  a reviewer must check by hand.

## Decisions

Decisions for this item (the person, 2026-12-28), answering the first four open questions of the
spec's first review round:

- **18.1 — Only the version value is ignored.** The tests replace only the version value on the
  `# ontoform-version:` header line before comparing. Every other byte, the rest of line 2
  included, is still compared.
- **18.2 — `acme` keeps the version that recorded it.** Line 2 of
  `tests/fixtures/extract/acme/expected.toml` goes back to `# ontoform-version: 0.0.0`, the
  version that recorded it.
- **18.3 — `acme-first` only gets its line 2 back.** `acme-first` is in scope only to restore its
  line 2 to `0.0.0`, so its README's "moved here unchanged"
  (`tests/fixtures/extract/acme-first/README.md:4`) is true again.
- **18.4 — Later recordings and the READMEs.** A future re-recording writes the running version,
  as `extract` does. The fixture READMEs say that line 2's version is not compared. With `0.0.0`
  restored, `bench/generated/README.md`'s "byte-for-byte copy" holds again; this is checked, and
  `bench/generated/acme-ontology.toml` (the eval's pinned input) is not changed.
- **18.5 — Only `acme`'s README gets the note.** 18.4's "fixture READMEs" means the `acme`
  fixture's README only; `tests/fixtures/extract/acme-first/README.md` is not changed, as 18.3
  says (the person, 2026-12-28, answering the second review round's open question).

Checked by Claude, 2026-12-28, on this branch at `e5e74e1`: with line 2 set to `0.0.0`, each of
the two fixtures is byte-identical to its version before commit `1361401`
(`git show 1361401^:<file>`), and `acme/expected.toml` is byte-identical to
`bench/generated/acme-ontology.toml`: 18,820 bytes, SHA-256
`c82a9895c0a03398bc094af50ec53741904cc5b6d1b7d1086d0267fe970d5b98`, the size and hash
`bench/generated/README.md:6-8` states. `tests/fixtures/extract/acme/` has no README today
(it holds only `cache.jsonl` and `expected.toml`), so 18.4's note for it needs a new README there.

## Effect on the three goals

| Goal | Effect (+ / 0 / −) | Reason |
|---|---|---|
| Reproducible | + | A release no longer rewrites a fixture. Both committed drafts go back to the bytes `extract` recorded (18.2, 18.3), and `bench/generated/README.md`'s byte-for-byte claim holds again (18.4). The caches stay as recorded. |
| Lightweight | 0 | Test-only change; no dependency, no change to the binary. |
| Honest numbers | 0 | No benchmark number, cache or report changes. The eval reads `bench/generated/acme-ontology.toml`, not these fixtures, and records the ontoform version without comparing it (`src/bench/run.rs:153-154`). |

## Non-goals

- Changing what `extract` writes: the header keeps its five lines and the running version.
- Changing `bench/generated/acme-ontology.toml` (the eval's pinned input) or any
  `bench/cache/*/run.toml`; they keep 0.0.0, the version that recorded them
  (`docs/specs/07-publish-0-1.md:845-848`). `bench/generated/README.md` needs no change (18.4).
- Any edit to `acme-first` other than its line 2, its README included (18.3, 18.5).
- Re-recording any replay cache, or changing a cache file.
- Ignoring any other header line (`# model:`, `# cache-sha256:`, `# sample-values:`) or any body
  line.
- Item 19's other release checks (`scripts/release/preflight.sh:34-48` still checks `0.1.0`);
  those belong to item 19.
- Making the whole test suite pass on a bare version bump: `example_pinned_to_release`
  (`tests/release.rs:461-484`) is meant to fail until the example's pin names the new release,
  and stays as it is.

## Acceptance criteria

- [x] AC1 — With `Cargo.toml`'s `version` changed from `0.1.0` to `0.1.1` and no other file
  edited by hand, `cargo test --test extract` (without `--locked`; the rewrite of `Cargo.lock`'s
  ontoform version line that Cargo makes is expected) passes. (checked by: command, run once during
  the build in a scratch copy and its result recorded in this spec's Build notes; the change is
  not committed)
- [x] AC2 — `no_call_bypasses_cache` and `acme_draft_replays_offline`, the two tests that compare
  a replayed ACME draft with `tests/fixtures/extract/acme/expected.toml`, both make that
  comparison through one shared comparison, and no other comparison with that fixture remains in
  them. (checked by: command, `grep -n 'acme_fixture("expected.toml")' tests/extract.rs`, which
  lists only the shared comparison and the two readers that do not compare, `acme_model` and
  `acme_draft_passes_check`; and `grep -n '<comparison>(' tests/extract.rs`, which lists a call
  in each of the two tests; the plan names the comparison)
- [x] AC3 — That shared comparison fails on each of these changes to a copy of the fixture's text:
  one byte of each of header lines 1, 3, 4 and 5; one body byte; one byte of line 2 outside the
  version value (for example `# ontoform-version:` misspelled, or the space after the colon
  removed); line 2 removed; a second `# ontoform-version:` line added; an extra header line added;
  the line ending of any line changed from LF to CRLF. It passes when the only difference is the
  version value on line 2 (18.1). (checked by: a new test in `tests/extract.rs`, name chosen in the
  plan)
- [x] AC4 — A replayed ACME draft's header line 2 is exactly `# ontoform-version: ` followed by
  `env!("CARGO_PKG_VERSION")`, and `header_names_version_model_cache` and `header_forms` keep their
  current assertions on the running version. (checked by: `acme_draft_replays_offline` or a new
  test named in the plan; `tests/extract.rs::header_names_version_model_cache`;
  `src/extract/toml_out.rs::tests::header_forms`)
- [x] AC5 — No replay cache changes: `git diff main -- 'tests/fixtures/extract/*/cache.jsonl'
  'bench/cache'` is empty, and the existing before/after byte checks in `no_call_bypasses_cache`
  and `acme_draft_replays_offline` still pass. (checked by: command; those two tests)
- [x] AC6 — `src/` is unchanged by this item: `git diff main -- src/` is empty. (checked by:
  command)
- [x] AC7 — `bash .claude/scripts/verify.sh` passes. (checked by: command)
- [x] AC8 — Both fixtures are back to the bytes recorded (18.2, 18.3):
  `git diff 1361401^ -- tests/fixtures/extract/acme/expected.toml
  tests/fixtures/extract/acme-first/expected.toml` is empty. (checked by: command)
- [x] AC9 — The eval's input is untouched and the README's claim holds (18.4):
  `git diff main -- bench/generated/` is empty, and `cmp tests/fixtures/extract/acme/expected.toml
  bench/generated/acme-ontology.toml` exits 0. (checked by: command, once, at this item; a later
  re-recording may end the match, see Risks)
- [x] AC10 — `tests/fixtures/extract/acme/README.md` exists and says that the version on line 2 of
  `expected.toml` is not compared (18.4). (checked by: `grep -c 'not compared'
  tests/fixtures/extract/acme/README.md` prints at least 1)
- [x] AC11 — `acme-first` changes only on line 2 of `expected.toml` (18.3, 18.5):
  `git diff main --stat -- tests/fixtures/extract/acme-first/` lists only `expected.toml`.
  (checked by: command)

## Constraints from CLAUDE.md

- **Every LLM call goes through `ResponseCache`:** no call is added. The version is not part of
  any prompt or cache key: within `src/extract/`, `CARGO_PKG_VERSION` appears only in the header
  writer and its unit test (`src/extract/toml_out.rs:47`, `src/extract/toml_out.rs:234`). The
  bump from 0.0.0 to 0.1.0 already showed it: the caches were unchanged and still replayed
  (`docs/specs/07-publish-0-1.md:844`). So a version bump cannot cause a cache miss, and the
  committed caches replay as they do today.
- **`check` never calls an LLM:** untouched.
- **Benchmark numbers:** none is produced or changed.
- **Tests never need an API key or the network:** `no_call_bypasses_cache` still replays with a
  failing inner executor (`tests/extract.rs:574-579`), and `acme_draft_replays_offline` still runs
  the binary with no API key and no `--record` (`tests/extract.rs:2296-2316`).
- **No `.unwrap()` outside `tests/`:** the change is in `tests/` only (AC6).
- **Reported numbers keep their cache file:** `bench/generated/` is untouched (AC9), so the eval's
  pinned input SHA-256 and every recorded result stay as they are.

## Risks and catches

- **Masking a real header regression.** A comparison that skips line 2 would also pass if
  `extract` stopped writing the version line, or wrote it elsewhere. AC3 (line removed or
  doubled) and AC4 (exact line equals the running version) close that.
- **The fixture's version value goes unchecked by the comparison.** Under 18.1 the tests never
  read the value on the fixture's line 2, so a later edit of it would pass `cargo test`. AC8 checks
  it once, at this item; after that only review keeps it at the version that recorded it.
- **A re-recording changes `bench/generated/`'s claim.** A later re-recording of the `acme`
  fixture writes a new version (18.4) and, in general, a new draft, so
  `bench/generated/README.md`'s byte-for-byte statement then holds only for its pinned commit
  `1d55b1d`, as it says today.
- **Too wide a skip.** Ignoring "any line starting with `#`", or the whole header, would hide a
  changed model or cache hash. AC3 requires every other header line to be compared.
- **Line endings.** `acme_draft_replays_offline` compares bytes (`std::fs::read`,
  `tests/extract.rs:2319-2322`), `no_call_bypasses_cache` compares a `String`
  (`tests/extract.rs:584`). The shared comparison must keep the byte comparison for every other
  byte, so a CRLF change still fails.
- **`acme-first` is not tested.** No test reads it, so after AC8 a later edit to it is caught only
  in review.

## Open questions

Questions 1 to 4 of the first review round are settled by 18.1 to 18.4, and the second round's
question by 18.5 (the person, 2026-12-28).

1. (plan stage) Whether the comparison lives in `tests/extract.rs` only or in a shared test
   module, its name, and the name of the new test of AC3.
2. (plan stage) Which test checks AC4's exact version line: `acme_draft_replays_offline` or a new
   one.

## How

Plan written 2026-12-28 on `feat/18-version-independent-fixtures` at `bef2900` (Status
`Approved`). Every change is under `tests/` and `docs/specs/`; `src/`, `Cargo.toml`,
`Cargo.lock`, `.github/` and `bench/` are untouched.

### Answers to the plan-stage questions

- **Open question 1 (where the comparison lives, its name, the AC3 test's name).** In
  `tests/extract.rs`, next to `acme_fixture` (`tests/extract.rs:2255-2258`). It is specific to the
  ACME draft's header, and `tests/common_extract/mod.rs` is used only by `tests/extract.rs`
  (`tests/extract.rs:4`), so a shared module gains nothing. The pieces, together "the shared
  comparison" of AC2 and AC3, are `acme_draft_bytes`, `same_but_version` and
  `assert_matches_acme_draft` (Design). The AC3 test is `only_the_version_value_is_ignored`.
- **Open question 2 (which test checks AC4).** `acme_draft_replays_offline`, which already
  replays the committed cache through the binary (`tests/extract.rs:2296-2316`): one assertion is
  added on line 2 of the draft it writes. No new test.

### Design

All three functions are private test helpers in `tests/extract.rs`; none is public API.

- **`fn acme_draft_bytes() -> Vec<u8>`** reads `acme_fixture("expected.toml")` with
  `std::fs::read`. It is the only reader of the fixture used for comparing, so AC2's first grep
  lists it, `acme_model` and `acme_draft_passes_check`, and nothing else.
- **`fn same_but_version(actual: &[u8], expected: &[u8]) -> Result<(), String>`** works on bytes,
  so line endings stay compared (Risks, "Line endings"). For each side it:
  1. splits off the first two lines at the first two `\n` bytes (each line keeps its `\n`);
     fewer than two `\n` is an error;
  2. requires line 2 to be exactly `# ontoform-version: ` (with its one space), then a non-empty
     version value, then `\n`, where the value is made only of the bytes `0-9`, `A-Z`, `a-z`,
     `.`, `+` and `-` (the characters of a SemVer version, which is what `CARGO_PKG_VERSION`
     holds); otherwise it is an error naming the side and quoting line 2;
  3. rebuilds the text with the value replaced by the fixed token `<version>`.
  It returns `Ok(())` when the two rebuilt texts are equal byte for byte. Otherwise it returns an
  error naming the first differing line number and quoting both lines (lossy UTF-8), so a failing
  test says where the drafts differ.

  How AC3's cases fail: a changed byte on lines 1, 3, 4 or 5 or in the body, a doubled version
  line and an extra header line all leave a difference after step 3. A misspelled prefix, a
  missing space, a removed line 2 (line 2 is then `# model: …`) and CRLF on line 2 (`\r` is not
  a version byte) fail step 2. CRLF on any other line is a changed byte. Only a different value
  of the version passes (18.1).
- **`fn assert_matches_acme_draft(actual: &[u8])`** calls `same_but_version(actual,
  &acme_draft_bytes())` and panics with its error message.
- **`no_call_bypasses_cache`** (`tests/extract.rs:582-585`): the `assert_eq!` of the draft with
  the fixture becomes `assert_matches_acme_draft(extraction.draft.as_bytes())`. Its other
  assertions (no call, unchanged cache) stay.
- **`acme_draft_replays_offline`** (`tests/extract.rs:2320-2323`): the `assert_eq!` of the
  written bytes with the fixture becomes `assert_matches_acme_draft(&written)`, and one assertion
  is added after it: `text.lines().nth(1)` equals
  `Some(concat!("# ontoform-version: ", env!("CARGO_PKG_VERSION")))` (AC4). It comes after the
  byte comparison because `str::lines()` drops a trailing `\r`; the byte comparison is what rules
  out CRLF on line 2. Its other assertions (exit 0, sampled columns, unchanged cache) stay.
- **The fixtures.** Line 2 of `tests/fixtures/extract/acme/expected.toml` and of
  `tests/fixtures/extract/acme-first/expected.toml` goes back to `# ontoform-version: 0.0.0`
  (18.2, 18.3). Nothing else in either file changes, and nothing else in `acme-first/` (18.5).
- **`tests/fixtures/extract/acme/README.md`** (new, 18.4, 18.5). A short README in the style of
  `acme-first/README.md`. It says what the directory holds (the recording of spec 02's AC12
  block, `docs/specs/02-extract.md:1504-1513`, and the draft `extract` wrote from it); that
  `expected.toml`'s line 2 is the version that recorded it; and that the tests compare
  everything except that version value, which is not compared (spec 18, 18.1). It also says that
  `bench/generated/acme-ontology.toml` is a byte-for-byte copy of `expected.toml` at commit
  `1d55b1d`. It restates no number that a test does not check, and copies no line of the
  recording block.

### Files touched

| File | Change |
|---|---|
| `tests/extract.rs` | three helpers; two comparisons rerouted; one assertion added (AC4); new test `only_the_version_value_is_ignored` |
| `tests/fixtures/extract/acme/expected.toml` | line 2 `0.1.0` → `0.0.0` |
| `tests/fixtures/extract/acme-first/expected.toml` | line 2 `0.1.0` → `0.0.0` |
| `tests/fixtures/extract/acme/README.md` | new |
| `docs/specs/18-version-independent-fixtures.md` | this plan; Build notes; ticked criteria |
| `docs/specs/README.md` | the index row's status |

No public API changes: `src/` is not touched (AC6).

### Test plan

| Test | Criterion |
|---|---|
| `only_the_version_value_is_ignored` (new, `#[test]`, no I/O beyond reading the fixture through `acme_draft_bytes`) | AC3. From the fixture's bytes it builds each case of AC3 and requires `same_but_version(&case, &fixture)` to be `Err`: a middle byte (not the `\n`) changed on each of lines 1, 3, 4 and 5; one body byte changed (the last byte before the final `\n`); `ontoform-version` misspelled on line 2; the space after `:` removed; line 2 removed; a second `# ontoform-version: 0.0.0` line inserted after line 2; `# extra` inserted after line 5; CRLF on each line of the file in turn, every header line and the last line included; an empty version value. It requires `Ok` for the fixture itself, for the value replaced by `0.1.1` and by `10.20.30-rc.1+build.5`, and with the two arguments swapped in one changed-value case. |
| `no_call_bypasses_cache` (changed) | AC2, AC5 (cache bytes unchanged, as today) |
| `acme_draft_replays_offline` (changed) | AC2, AC4, AC5 |
| `header_names_version_model_cache`, `src/extract/toml_out.rs::tests::header_forms` (unchanged) | AC4 |
| `acme_draft_passes_check` (unchanged) | still passes on the restored fixture |
| Commands, run at step 5 and recorded in Build notes | AC1 (scratch copy at 0.1.1), AC2 (both greps), AC5, AC6, AC8, AC9, AC10, AC11, AC7 (`verify.sh`) |

No proptest: the input is one committed file plus a fixed list of cases, and AC3 names exactly
which cases count.

AC1's command, run in a throwaway worktree under the session's scratch directory so the
repository is not changed:

```bash
git worktree add <scratch>/ac1 HEAD
sed -i 's/^version = "0.1.0"$/version = "0.1.1"/' <scratch>/ac1/Cargo.toml
(cd <scratch>/ac1 && CARGO_TARGET_DIR=<scratch>/ac1-target cargo test --test extract); status=$?
git worktree remove --force <scratch>/ac1; exit $status
```

`cargo test` rewrites `Cargo.lock`'s ontoform line in the worktree only (AC1's text). The result
(pass, test count) goes in Build notes.

### Cache and determinism

No LLM call is added or changed. The two changed tests replay the committed
`tests/fixtures/extract/acme/cache.jsonl` exactly as today: `no_call_bypasses_cache` through a
failing inner executor, `acme_draft_replays_offline` through the binary with no API key and no
`--record`. The fixture edit touches only line 2 of `expected.toml`, which no cache key reads (the
version is written by the header after the pipeline, `src/extract/toml_out.rs:47`). The header's
`cache-sha256` line still equals the cache's hash, because the cache does not change (AC5).
`acme-first` has no test that replays it, before or after.

### Binary size and build time

No dependency is added and `src/` is unchanged, so the binary should not change. Per CLAUDE.md the
build still measures the stripped release binary before and after, with the default features:
`cargo build --release` in a scratch worktree at `main` (made as for AC1) and at the branch tip,
then `strip` and `stat -c %s` on each `target/release/ontoform`. Both numbers go in Build notes. Build time is unchanged apart from one more small test.

### Steps

Each step is one commit, tests first.

1. **`test(extract): compare ACME drafts ignoring only the version value (spec 18, AC3)`.** Add
   `only_the_version_value_is_ignored` calling `same_but_version` and `acme_draft_bytes`; it
   fails to compile. Add the two functions;
   `cargo test --test extract only_the_version_value_is_ignored` passes. `cargo check --tests`.
2. **`test(extract): route ACME draft comparisons through the shared comparison (spec 18, AC2,
   AC4)`.** Add `assert_matches_acme_draft`; reroute the two comparisons; add AC4's assertion.
   All `tests/extract.rs` tests pass with the fixture still at `0.1.0`, the running version.
3. **`test(fixtures): restore the recording version 0.0.0 on ACME drafts' line 2 (spec 18, AC8)`.**
   Edit line 2 of both fixtures. Before step 2 this edit would fail both comparisons; after it, the
   extract tests pass while the fixture says `0.0.0` and the binary `0.1.0`, which already shows
   the version value is not compared.
4. **`docs(fixtures): README for the ACME extract recording (spec 18, AC10)`.** Add
   `tests/fixtures/extract/acme/README.md`.
5. **`docs(specs): item 18 build notes`.** Run AC1's command and the commands of AC2, AC5, AC6,
   AC8, AC9, AC10 and AC11, measure the binary, run `bash .claude/scripts/verify.sh` (AC7), run
   the rust-reviewer, and record each result in a `### Build notes` section; tick the criteria
   with their tests or commands. Status becomes `Ready to merge` only if every criterion is
   ticked; otherwise it stays `In progress`, with the open ones named.

### Plan risks

- **The fixture read moves out of the two tests.** After step 2, the two tests no longer name the
  fixture themselves. AC2's second grep (`grep -n 'assert_matches_acme_draft(' tests/extract.rs`
  lists the definition and one call in each test) is what keeps them tied to it. No doc comment
  writes `assert_matches_acme_draft(` or `acme_fixture("expected.toml")`, so neither grep picks
  up a comment.
- **The version-byte set.** A future version string with a byte outside `[0-9A-Za-z.+-]` would
  fail step 2 of `same_but_version`. Cargo accepts only SemVer versions, whose characters are
  exactly that set, so this cannot happen without Cargo changing.
- **`acme-first` stays untested.** Step 3 edits it by hand. AC8 checks that edit once; nothing
  catches a later one (Risks, "`acme-first` is not tested").

### Build notes

Built 2026-12-28 on `feat/18-version-independent-fixtures`, steps 1 to 4 as planned (`a62ac80`,
`da7d771`, `92fb709`, `b00539b`), plus `54a2a11` after the rust-reviewer (below). Results at
`54a2a11` unless said:

| Criterion | Proven by | Result |
|---|---|---|
| AC1 | the plan's worktree command at `54a2a11`, `Cargo.toml` at 0.1.1 | `cargo test --test extract`: 32 passed, 0 failed; the worktree's diff was `Cargo.toml` and `Cargo.lock`, one line each; worktree removed. (Also run at `b00539b`: 32 passed.) |
| AC2 | `grep -n 'acme_fixture("expected.toml")' tests/extract.rs` | three hits: `acme_draft_bytes`, `acme_model`, `acme_draft_passes_check` |
| AC2 | `grep -n 'assert_matches_acme_draft(' tests/extract.rs` | the definition, one call in `no_call_bypasses_cache`, one in `acme_draft_replays_offline` |
| AC3 | `tests/extract.rs::only_the_version_value_is_ignored` | passes |
| AC4 | `tests/extract.rs::acme_draft_replays_offline`, `tests/extract.rs::header_names_version_model_cache`, `src/extract/toml_out.rs::tests::header_forms` | pass; the last two unchanged |
| AC5 | `git diff main -- 'tests/fixtures/extract/*/cache.jsonl' 'bench/cache'`; `no_call_bypasses_cache`, `acme_draft_replays_offline` | empty; pass |
| AC6 | `git diff main -- src/` | empty |
| AC7 | `bash .claude/scripts/verify.sh` | `verify: all checks passed (fmt, clippy, tests, check build, export build, diff build, shipped trees, serve build, MSRV, codes, replay)` |
| AC8 | `git diff 1361401^ -- tests/fixtures/extract/acme/expected.toml tests/fixtures/extract/acme-first/expected.toml` | empty |
| AC9 | `git diff main -- bench/generated/`; `cmp tests/fixtures/extract/acme/expected.toml bench/generated/acme-ontology.toml` | empty; exit 0 |
| AC10 | `grep -c 'not compared' tests/fixtures/extract/acme/README.md` | 1 |
| AC11 | `git diff main --stat -- tests/fixtures/extract/acme-first/` | only `expected.toml`, 1 line changed |

1. **Binary size.** Stripped release binary, default features, `cargo build --release` then
   `strip` and `stat -c %s`: 11,304,408 bytes at `main` (`9b576c6`, built in a scratch worktree)
   and 11,304,408 bytes at `b00539b`; the two files are byte-identical (`cmp`), as expected with
   `src/` unchanged. `54a2a11` changes only `tests/extract.rs`, so the binary is the same there.
2. **rust-reviewer.** No blocking issue; verdict "ready to merge (the code diff)". Taken from its
   suggestions in `54a2a11`: the AC3 test now also checks each failing case with the arguments
   swapped (a malformed line 2 on the `expected` side), and pins the reason of six cases
   (`line 2 is not a version line` on either side, `line 3 differs`, `line 6 differs`,
   `line 1 differs`). Not taken: rewriting `without_version`'s `is_none()` check as a `let … else`
   (cosmetic).
3. **Step 2 note.** The doc comment of `acme_draft_replays_offline` now says the draft is
   byte-identical to the committed one "but for the version value on line 2 (spec 18)".

