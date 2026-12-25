# ACME Insurance benchmark: arms compared

## Shared settings

- Model: `openai:gpt-oss-120b`
- Model name as requested; the provider-reported name is not available in dag-agent 0.1.1 (03.9)
- Temperature: not set (provider default; dag-agent 0.1.1 sends none)
- Runs per question: 5
- SQLite version: 3.55.0
- Query limit: SQLite instruction limit 100000000 (plan decision P1)
- SQLite's pinned "now": 2026-12-22 (build decision B2; plan decision D2)
- Bootstrap: 95% interval over questions × runs, seed 20261222, 10000 resamples
- Accuracy: `correct` over all replies
- Token counts: not returned (dag-agent 0.1.1 records none); context sizes are given in bytes (03.5)

## Arms

| Arm | Cache directory | Recorded | Context bytes | Largest prompt bytes | Token counts | Input SHA-256 |
|---|---|---|---|---|---|---|
| schema | `bench/cache/schema` | 2026-12-22 | 6154 | 6695 | not returned (dag-agent 0.1.1 records none) | `fadce6246c995a8aec742dc3a13221a90a3b332c416495b253194b8e74eb593d` |
| generated | `bench/cache/generated` | 2026-12-25 | 18494 | 19035 | not returned (dag-agent 0.1.1 records none) | `c82a9895c0a03398bc094af50ec53741904cc5b6d1b7d1086d0267fe970d5b98` |
| reference | `bench/cache/reference` | 2026-12-25 | 56493 | 57034 | not returned (dag-agent 0.1.1 records none) | `ab4869ba3d7a1f0b015a15a273e1ca37e0b2ba5e7f288771915d9e53ef2f13fd` |

## Results

### Overall

| Arm | Questions | Replies | correct | wrong | invalid | no_answer | no_answer: cut_off | no_answer: no_sql | Accuracy | Mean accuracy (95% CI) |
|---|---|---|---|---|---|---|---|---|---|---|
| schema | 44 | 220 | 81 | 125 | 8 | 6 | 6 | 0 | 36.8% | 36.8% (24.5% – 49.5%) |
| generated | 44 | 220 | 96 | 81 | 25 | 18 | 18 | 0 | 43.6% | 43.6% (31.4% – 56.4%) |
| reference | 44 | 220 | 86 | 30 | 89 | 15 | 15 | 0 | 39.1% | 39.1% (28.6% – 50.5%) |

### LQLS

| Arm | Questions | Replies | correct | wrong | invalid | no_answer | no_answer: cut_off | no_answer: no_sql | Accuracy | Mean accuracy (95% CI) |
|---|---|---|---|---|---|---|---|---|---|---|
| schema | 13 | 65 | 36 | 28 | 1 | 0 | 0 | 0 | 55.4% | 55.4% (33.8% – 75.4%) |
| generated | 13 | 65 | 31 | 28 | 6 | 0 | 0 | 0 | 47.7% | 47.7% (24.6% – 70.8%) |
| reference | 13 | 65 | 36 | 7 | 22 | 0 | 0 | 0 | 55.4% | 55.4% (36.9% – 73.8%) |

### HQLS

| Arm | Questions | Replies | correct | wrong | invalid | no_answer | no_answer: cut_off | no_answer: no_sql | Accuracy | Mean accuracy (95% CI) |
|---|---|---|---|---|---|---|---|---|---|---|
| schema | 11 | 55 | 25 | 30 | 0 | 0 | 0 | 0 | 45.5% | 45.5% (18.2% – 72.7%) |
| generated | 11 | 55 | 39 | 14 | 2 | 0 | 0 | 0 | 70.9% | 70.9% (45.5% – 92.7%) |
| reference | 11 | 55 | 30 | 9 | 16 | 0 | 0 | 0 | 54.5% | 54.5% (30.9% – 78.2%) |

### LQHS

| Arm | Questions | Replies | correct | wrong | invalid | no_answer | no_answer: cut_off | no_answer: no_sql | Accuracy | Mean accuracy (95% CI) |
|---|---|---|---|---|---|---|---|---|---|---|
| schema | 10 | 50 | 2 | 42 | 1 | 5 | 5 | 0 | 4.0% | 4.0% (0.0% – 14.0%) |
| generated | 10 | 50 | 12 | 22 | 7 | 9 | 9 | 0 | 24.0% | 24.0% (6.0% – 44.0%) |
| reference | 10 | 50 | 9 | 13 | 19 | 9 | 9 | 0 | 18.0% | 18.0% (4.0% – 36.0%) |

### HQHS

| Arm | Questions | Replies | correct | wrong | invalid | no_answer | no_answer: cut_off | no_answer: no_sql | Accuracy | Mean accuracy (95% CI) |
|---|---|---|---|---|---|---|---|---|---|---|
| schema | 10 | 50 | 18 | 25 | 6 | 1 | 1 | 0 | 36.0% | 36.0% (12.0% – 62.0%) |
| generated | 10 | 50 | 14 | 17 | 10 | 9 | 9 | 0 | 28.0% | 28.0% (6.0% – 52.0%) |
| reference | 10 | 50 | 11 | 1 | 32 | 6 | 6 | 0 | 22.0% | 22.0% (6.0% – 40.0%) |

## Differences (03.3)

Mean accuracy of the first arm minus the second, in percentage points. A difference is real only when the two 95% intervals do not overlap; touching intervals overlap.

| Set | Difference | Points | Verdict |
|---|---|---|---|
| Overall | generated − schema | +6.8 | not real (intervals overlap) |
| Overall | reference − schema | +2.3 | not real (intervals overlap) |
| Overall | reference − generated | -4.5 | not real (intervals overlap) |
| LQLS | generated − schema | -7.7 | not real (intervals overlap) |
| LQLS | reference − schema | +0.0 | not real (intervals overlap) |
| LQLS | reference − generated | +7.7 | not real (intervals overlap) |
| HQLS | generated − schema | +25.5 | not real (intervals overlap) |
| HQLS | reference − schema | +9.1 | not real (intervals overlap) |
| HQLS | reference − generated | -16.4 | not real (intervals overlap) |
| LQHS | generated − schema | +20.0 | not real (intervals overlap) |
| LQHS | reference − schema | +14.0 | not real (intervals overlap) |
| LQHS | reference − generated | -6.0 | not real (intervals overlap) |
| HQHS | generated − schema | -8.0 | not real (intervals overlap) |
| HQHS | reference − schema | -14.0 | not real (intervals overlap) |
| HQHS | reference − generated | -6.0 | not real (intervals overlap) |

## Generated arm input (03.11)

- Path: `bench/generated/acme-ontology.toml`
- SHA-256: `c82a9895c0a03398bc094af50ec53741904cc5b6d1b7d1086d0267fe970d5b98`
- Built with `--sample-values`: yes (threshold 50; columns Policy_Amount.Amount_Type_Code, Agreement_Party_Role.Party_Role_Code)

## Reference arm input (03.1)

- `bench/acme/ontology/insurance.ttl`: SHA-256 `0ac05bf6a9a57e0df002c441ac8bf8f57fd1568befa742521485fc9064fec20d`
- `bench/acme/data/data.world_P&C_Insurance_Ontology_V1.r2rml`: SHA-256 `b071b78f80639a391162dbd0bbca107555fdb4d52fcffdd77747640e2195c1f5`

## Limits

This benchmark is small: 44 questions, 10–13 per quadrant (13, 11, 10 and 10), so the intervals are wide and only large differences can show as real. The model may have seen the public ACME benchmark and its reference ontology in training; the benchmark's repository has been public since 2023-10-12, and nothing in this report can remove that. The `generated` arm's ACME draft was made from the DDL and sampled values of Policy_Amount.Amount_Type_Code, Agreement_Party_Role.Party_Role_Code. Item 02's Decisions 02.17 to 02.22 were designed after the schema arm's LQHS diagnosis of 2026-12-22, which summarises the LQHS questions and compares replies with their gold results; `extract` itself never reads the questions or gold SQL (item 02, Decision 02.2). Item 02's Decisions 02.23 to 02.25 and 02.27 to 02.30 (descriptions required, value meanings that differ from their codes, a meaning for every sampled code, an attribute for every sampled column) were added after seeing the first recorded ACME draft and before any `eval` of the generated arm (item 02, Decision 02.26).

## Overridden questions (00.9)

- `IQ_6da3f7fcefcdd7453548c0956632a211`: BigQuery's DATE_DIFF(a, b, "day") does not exist in SQLite. Rewritten as whole days of julianday(open) - julianday(close), keeping BigQuery's sign: the gold query passes the open date first, so its day counts are negative (00.20). The data's dates are YYYY-MM-DD text, so the difference is a whole number of days.
- `IQ_b4236934056faa683bbcded57fb3c8e7`: The gold query comments out three lines with BigQuery/MySQL '#' comments, which SQLite rejects. Each '#' comment marker is changed to '--'; the SQL is otherwise unchanged (ruling of 2026-12-22).

## Questions whose prompt is written twice (first copy used)

- `IQ_7321ddad8d79429070bc9c116e2ef0f3`
- `IQ_205ac9d7d19a5142bec840952e9f6646`
- `IQ_6f7ead3b85413d6fcba8b08522dbda69`

## CSV files not loaded (00.13)

- `Agreement.csv`
- `Agreement_Assessment.csv`
- `Assesment_Party_Role.csv`
- `Assessment.csv`
- `Assessment_Result.csv`
- `FireClaim.csv`
- `Geographic_Location.csv`
- `Insurable_Object.csv`
- `Location_Address.csv`
- `Occurrence.csv`
- `Organization.csv`
- `Party.csv`
- `Party_Role.csv`
- `Person.csv`
- `Physical_Location.csv`
- `Underwriting_Assessment.csv`

## Columns where an empty field loaded as '' (build decision B1)

- `Agreement_Party_Role.Effective_Date`
- `Policy_Amount.Geographic_Location_Identifier`
- `Policy_Coverage_Detail.Coverage_Identifier`
- `Policy_Coverage_Detail.Coverage_Part_Code`

## Replies over the instruction limit (P1)

### schema

None.

### generated

None.

### reference

None.

## Invalid replies by reason

| Arm | error | write | over the instruction limit |
|---|---|---|---|
| schema | 8 | 0 | 0 |
| generated | 25 | 0 | 0 |
| reference | 89 | 0 | 0 |

## Summary

| Arm | Model | Temperature | Date | Runs | Cache | Context bytes | Overall (95% CI) | LQLS | HQLS | LQHS | HQHS |
|---|---|---|---|---|---|---|---|---|---|---|---|
| schema | `openai:gpt-oss-120b` | not set (provider default; dag-agent 0.1.1 sends none) | 2026-12-22 | 5 | `bench/cache/schema/` | 6154 | 36.8% (24.5% – 49.5%) | 55.4% (33.8% – 75.4%) | 45.5% (18.2% – 72.7%) | 4.0% (0.0% – 14.0%) | 36.0% (12.0% – 62.0%) |
| generated | `openai:gpt-oss-120b` | not set (provider default; dag-agent 0.1.1 sends none) | 2026-12-25 | 5 | `bench/cache/generated/` | 18494 | 43.6% (31.4% – 56.4%) | 47.7% (24.6% – 70.8%) | 70.9% (45.5% – 92.7%) | 24.0% (6.0% – 44.0%) | 28.0% (6.0% – 52.0%) |
| reference | `openai:gpt-oss-120b` | not set (provider default; dag-agent 0.1.1 sends none) | 2026-12-25 | 5 | `bench/cache/reference/` | 56493 | 39.1% (28.6% – 50.5%) | 55.4% (36.9% – 73.8%) | 54.5% (30.9% – 78.2%) | 18.0% (4.0% – 36.0%) | 22.0% (6.0% – 40.0%) |
