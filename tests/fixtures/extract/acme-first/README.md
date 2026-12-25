# First ACME recording (evidence)

This directory holds the first draft `ontoform extract` recorded on the ACME DDL, and the cache it
was made from, moved here unchanged from `tests/fixtures/extract/acme/` (commit `e65d870`).

- model: openai:gpt-oss-120b
- temperature: not set (provider default; dag-agent 0.1.1 sends none)
- date: 2026-12-25
- live runs: 1
- model calls: 7
- cache: `cache.jsonl`, next to this file (`expected.toml`'s `cache-sha256` is its hash)
- wall-clock: 70 s
- sample-values: bench/acme/data, threshold 50

Why it is kept: it passes `check` but carries almost no meaning. None of its 13 concepts, 47
attributes, 7 relationships or 8 rules has a description, and each code's meaning repeats the code
(`Year = "Year"`, `AG = "AG"`, `PH = "PH"`). Decisions 02.23 to 02.30 of
`docs/specs/02-extract.md` were added after seeing it, and item 03's report discloses that
(02.26).

No test reads or replays this directory: its cache was made with the preambles from before those
decisions, so it cannot replay the current pipeline.
