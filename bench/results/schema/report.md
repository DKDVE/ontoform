# ACME Insurance benchmark: arm `schema`

- Model: `openai:gpt-oss-120b`
- Model name as requested; the provider-reported name is not available in dag-agent 0.1.1 (00.17)
- Temperature: not set (provider default; dag-agent 0.1.1 sends none)
- Recorded: 2026-12-22
- Runs per question: 5
- Cache directory: `bench/cache/schema`
- SQLite version: 3.55.0
- Query limit: SQLite instruction limit 100000000 (plan decision P1, which replaces 00.18's 5 s limit)
- Bootstrap: 95% interval over questions × runs, seed 20261222, 10000 resamples
- Accuracy: `correct` over all replies

## Results

| Set | Questions | Replies | correct | wrong | invalid | no_answer | no_answer: cut_off | no_answer: no_sql | Accuracy | Mean accuracy (95% CI) |
|---|---|---|---|---|---|---|---|---|---|---|
| Overall | 44 | 220 | 81 | 125 | 8 | 6 | 6 | 0 | 36.8% | 36.8% (24.5% – 49.5%) |
| LQLS | 13 | 65 | 36 | 28 | 1 | 0 | 0 | 0 | 55.4% | 55.4% (33.8% – 75.4%) |
| HQLS | 11 | 55 | 25 | 30 | 0 | 0 | 0 | 0 | 45.5% | 45.5% (18.2% – 72.7%) |
| LQHS | 10 | 50 | 2 | 42 | 1 | 5 | 5 | 0 | 4.0% | 4.0% (0.0% – 14.0%) |
| HQHS | 10 | 50 | 18 | 25 | 6 | 1 | 1 | 0 | 36.0% | 36.0% (12.0% – 62.0%) |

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

None.

## Invalid replies by reason

- error: 8
- write: 0
- over the instruction limit: 0
