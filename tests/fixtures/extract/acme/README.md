# ACME recording

This directory holds the recording that `ontoform extract`'s tests replay on the ACME DDL:

- `cache.jsonl`: the replay cache. How it was recorded (model, date, runs, calls) is in the
  recording block of `docs/specs/02-extract.md` (AC12), which `spec_record_matches_cache` checks
  against this file.
- `expected.toml`: the draft `extract` wrote from that cache. Its `cache-sha256` header line is
  the cache's hash.

`bench/generated/acme-ontology.toml`, the input of `eval`'s `generated` arm, is a byte-for-byte
copy of `expected.toml` at commit `1d55b1d` (`bench/generated/README.md`).

## The version line

Line 2 of `expected.toml`, `# ontoform-version: 0.0.0`, names the ontoform version that
recorded the draft. The tests compare the replayed draft with `expected.toml` byte for byte,
except for that version value, which is not compared (spec 18, Decision 18.1): a release does not
change this file. A separate check requires the replayed draft to name the running version. A
later re-recording writes the version that records it.
