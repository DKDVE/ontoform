# The `generated` arm's draft

`acme-ontology.toml` is the input of `ontoform eval`'s `generated` arm (spec 03, AC6 and plan
decision D4).

- Source: a byte-for-byte copy of `tests/fixtures/extract/acme/expected.toml` at commit
  `1d55b1d` (item 02 merged), header included: 18,820 bytes, SHA-256
  `c82a9895c0a03398bc094af50ec53741904cc5b6d1b7d1086d0267fe970d5b98`.
- Recorded by `ontoform extract` with model `openai:gpt-oss-120b` and `--sample-values`
  (threshold 50; columns `Policy_Amount.Amount_Type_Code`,
  `Agreement_Party_Role.Party_Role_Code`), as its header says.
- It passes `ontoform check --ddl bench/acme/DDL/ACME_small.ddl` with exit code 0.

Nothing in `eval` reads item 02's fixture: this copy is kept apart from it so that a new
expected draft for `extract`'s tests does not change the benchmark's input.

This file changes only when a person commits a new draft, and the `generated` arm is then
re-recorded in the same commit. `eval` refuses the arm, with or without `--record`, when the
file's SHA-256 differs from the `input_sha256` in `bench/cache/generated/run.toml` (plan
decision D3), so the old recording is removed first:

```bash
rm -r bench/cache/generated
cargo run --release --features eval -- eval --arm generated --record
```
