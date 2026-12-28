# 18 — Version-independent extract fixtures

**Status:** In review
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
says that the version on line 2 is not compared (whether `acme-first`'s README says so too is Open
question 1).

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
- Any edit to `acme-first` other than its line 2 (18.3).
- Re-recording any replay cache, or changing a cache file.
- Ignoring any other header line (`# model:`, `# cache-sha256:`, `# sample-values:`) or any body
  line.
- Item 19's other release checks (`scripts/release/preflight.sh:34-48` still checks `0.1.0`);
  those belong to item 19.
- Making the whole test suite pass on a bare version bump: `example_pinned_to_release`
  (`tests/release.rs:461-484`) is meant to fail until the example's pin names the new release,
  and stays as it is.

## Acceptance criteria

- [ ] AC1 — With `Cargo.toml`'s `version` changed from `0.1.0` to `0.1.1` and no other file
  edited by hand, `cargo test --test extract` (without `--locked`; the rewrite of `Cargo.lock`'s
  ontoform version line that Cargo makes is expected) passes. (checked by: command, run once during
  the build in a scratch copy and its result recorded in this spec's Build notes; the change is
  not committed)
- [ ] AC2 — `no_call_bypasses_cache` and `acme_draft_replays_offline`, the two tests that compare
  a replayed ACME draft with `tests/fixtures/extract/acme/expected.toml`, both make that
  comparison through one shared comparison, and no other comparison with that fixture remains in
  them. (checked by: command, `grep -n 'acme_fixture("expected.toml")' tests/extract.rs`, which
  lists only the shared comparison and the two readers that do not compare, `acme_model` and
  `acme_draft_passes_check`; and `grep -n '<comparison>(' tests/extract.rs`, which lists a call
  in each of the two tests; the plan names the comparison)
- [ ] AC3 — That shared comparison fails on each of these changes to a copy of the fixture's text:
  one byte of each of header lines 1, 3, 4 and 5; one body byte; one byte of line 2 outside the
  version value (for example `# ontoform-version:` misspelled, or the space after the colon
  removed); line 2 removed; a second `# ontoform-version:` line added; an extra header line added;
  the line ending of any line changed from LF to CRLF. It passes when the only difference is the
  version value on line 2 (18.1). (checked by: a new test in `tests/extract.rs`, name chosen in the
  plan)
- [ ] AC4 — A replayed ACME draft's header line 2 is exactly `# ontoform-version: ` followed by
  `env!("CARGO_PKG_VERSION")`, and `header_names_version_model_cache` and `header_forms` keep their
  current assertions on the running version. (checked by: `acme_draft_replays_offline` or a new
  test named in the plan; `tests/extract.rs::header_names_version_model_cache`;
  `src/extract/toml_out.rs::tests::header_forms`)
- [ ] AC5 — No replay cache changes: `git diff main -- 'tests/fixtures/extract/*/cache.jsonl'
  'bench/cache'` is empty, and the existing before/after byte checks in `no_call_bypasses_cache`
  and `acme_draft_replays_offline` still pass. (checked by: command; those two tests)
- [ ] AC6 — `src/` is unchanged by this item: `git diff main -- src/` is empty. (checked by:
  command)
- [ ] AC7 — `bash .claude/scripts/verify.sh` passes. (checked by: command)
- [ ] AC8 — Both fixtures are back to the bytes recorded (18.2, 18.3):
  `git diff 1361401^ -- tests/fixtures/extract/acme/expected.toml
  tests/fixtures/extract/acme-first/expected.toml` is empty. (checked by: command)
- [ ] AC9 — The eval's input is untouched and the README's claim holds (18.4):
  `git diff main -- bench/generated/` is empty, and `cmp tests/fixtures/extract/acme/expected.toml
  bench/generated/acme-ontology.toml` exits 0. (checked by: command, once, at this item; a later
  re-recording may end the match, see Risks)
- [ ] AC10 — `tests/fixtures/extract/acme/README.md` exists and says that the version on line 2 of
  `expected.toml` is not compared (18.4). (checked by: `grep -c 'not compared'
  tests/fixtures/extract/acme/README.md` prints at least 1) If Open question 1 is answered "yes",
  the same check applies to `tests/fixtures/extract/acme-first/README.md`.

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

Questions 1 to 4 of the first review round are settled by 18.1 to 18.4 (the person, 2026-12-28).

1. Does 18.4's "the fixture READMEs say that line 2's version is not compared" include
   `tests/fixtures/extract/acme-first/README.md`? 18.3 puts `acme-first` in scope "only to restore
   its line 2", and the Non-goals follow 18.3, so as written only `acme`'s new README gets the note.
   No test reads `acme-first` at all (`tests/fixtures/extract/acme-first/README.md`, last
   paragraph). If the answer is yes, 18.3's wording is the person's to widen; AC10 and the
   Non-goal then follow.
2. (plan stage) Whether the comparison lives in `tests/extract.rs` only or in a shared test
   module, its name, and the name of the new test of AC3.
3. (plan stage) Which test checks AC4's exact version line: `acme_draft_replays_offline` or a new
   one.

## How

_Left empty until Status is `Approved`._
