# Item 03: invalid and cut-off replies, diagnosed

Diagnosed 2026-12-25 by Claude Code from the committed caches only, with no model call. Every
number below comes from these recordings:

| Arm | Model | Recorded | Runs | Cache |
|---|---|---|---|---|
| schema | `openai:gpt-oss-120b` | 2026-12-22 | 5 | `bench/cache/schema/` |
| generated | `openai:gpt-oss-120b` | 2026-12-25 | 5 | `bench/cache/generated/` |
| reference | `openai:gpt-oss-120b` | 2026-12-25 | 5 | `bench/cache/reference/` |

The temperature is not set (provider default; dag-agent 0.1.1 sends none). Each arm has
44 questions × 5 runs = 220 replies.

## Method

- `ontoform eval` (all arms, no API key, replay only) reprints `bench/results/eval/report.md`
  byte for byte. A replay finds each reply under a cache key that hashes the prompt ontoform
  builds today (input, preamble, model, `max_tokens`). So every recorded reply answers the
  context the arm is meant to have.
- For each invalid reply, the SQL was taken out of the reply with the harness's own
  `extract_sql`, then run again on the vendored database with the harness's own
  `Database::query` (clock 2026-12-22, instruction limit 100,000,000) to get SQLite's error
  text. The report keeps only the outcome, not the text.
- The counts found this way equal the report's: invalid replies 8 / 25 / 89 and cut-offs
  6 / 18 / 15 (schema / generated / reference). None of the invalid replies is a refused write
  or over the instruction limit, as the report's "Invalid replies by reason" table says.

**Re-checked 2026-12-25, after the item went back to In progress.** A second, independent
pass, again with no model call: a separate program outside the repository linked the ontoform
library (feature `eval`) and replayed all three arms through `run_eval` with ontoform's
`ReplayOnly` executor and no API key set. The rendered Markdown equals
`bench/results/eval/report.md`. Each invalid reply's SQL was taken out with `extract_sql` and
run again with `Database::query`. Every count, sub-count, question ID, run number and example
in this file came out the same. Also checked:
- all 44 reference user messages, as dag-agent's `user_message` builds them, hold both files
  byte for byte;
- all 660 cache entries are one line each, keyed with `max_tokens` 2048, model
  `openai:gpt-oss-120b` and no document.

## Verdict

No finding is a fault in how ontoform built an arm. Every one is a property of an arm's context
and of the model's replies to it, so the report's numbers are real results and nothing was
changed. One property of the reference arm is a consequence of Decision 03.1 that a person
should weigh (finding 1b).

## 1. The reference arm's 89 invalid replies

| SQLite error | Replies | Of which use the R2RML's `myinsurancecompany.omg-pc-database.` prefix |
|---|---|---|
| no such table | 7 | 4 |
| no such column | 57 | 0 |
| syntax error | 25 | 25 |
| write refused | 0 | 0 |
| other | 0 | 0 |

**no such table (7).** 4 replies are `no such table: myinsurancecompany.omg-pc-database.claim`,
the R2RML's table name in double quotes. The other 3 name tables that exist in neither the DDL
nor the mapping: `policy_holder` (2) and `agent` (1); `in:Agent` is a class of the ontology.
- `IQ_d51d706e4b7ef001706289b940f09b24` (LQLS), run 5: `no such table:
  myinsurancecompany.omg-pc-database.claim`, from `SELECT c.company_claim_number AS claim_number
  FROM "myinsurancecompany.omg-pc-database.claim" …`.
- `IQ_38393fd93e7b54dde596453f6b663b95` (LQHS), run 2: `no such table: agent`.

**no such column (57).** The model reads an amount from a table that holds only its key, or
uses an ontology property name as a column:
- `claim_amount` on a `Loss_Payment`, `Expense_Reserve`, `Loss_Reserve` or `Expense_Payment`
  alias (`lp` 9, `er` 8, `lr` 6, `ep` 1): 24 replies.
- `policy_amount` on an alias of another table (`pr` 8, `prem` 3, `p` 3, `pm` 1, `premium` 1)
  or unqualified (1): 17 replies.
- OWL property names in camelCase (`policyNumber` 8, `lossPaymentAmount` 1): 9 replies.
- Other columns (`p.policy_number` on an alias that is not `Policy` 2, `ca.claim_amount`,
  `pa.monthly_policy_amount`, `cc.catastrophe_identifier`, `apr.policy_identifier`,
  `ph.role_party_identifier`): 7 replies.

The DDL and the mapping agree on all of these. The mapping's own queries read
`claim_amount.claim_amount` through a join (for example `select ca.claim_identifier,
ca.claim_amount_identifier, ca.claim_amount from claim_amount ca join loss_payment lp …`), and
`Loss_Payment`, `Loss_Reserve`, `Expense_Payment`, `Expense_Reserve` and `Premium` have only
their key column.
- `IQ_cea56ea8627729b96f12fb4714aa7547` (HQHS), run 2: `no such column: p.policyNumber`.
- `IQ_1e57233cbc8a71751572a4bf687a03c6` (HQHS), run 1: `no such column:
  cc.catastrophe_identifier` (`Claim_Coverage` has no catastrophe column; `Claim` has).

**syntax error (25).** 24 replies are `near "-": syntax error` and 1 is `near ".": syntax
error`. All 25 write the R2RML's `myinsurancecompany.omg-pc-database.<table>` unquoted, and
SQLite reads the `-` as a minus sign.
- `IQ_cea56ea8627729b96f12fb4714aa7547` (HQHS), run 3: `near "-": syntax error`.
- `IQ_419b164c362608054523707eaf5a57f3` (HQLS), run 5: `near "-": syntax error`, from `… FROM
  myinsurancecompany.omg-pc-database.claim …`.

**write refused (0), other (0).** No examples.

### 1a. The reference prompt holds both files

The `reference` arm's context, as `arm_input` builds it, contains the full text of
`bench/acme/ontology/insurance.ttl` (12,563 bytes) and of
`bench/acme/data/data.world_P&C_Insurance_Ontology_V1.r2rml` (43,876 bytes) as byte substrings.
Together with the two fixed labels that is 56,493 bytes, the context size the report prints.
AC7's test (`reference_context_is_complete`) checks the same for every question's user message.
All 660 cache entries have no `document_hash`, so dag-agent's 8,000-character document cut never
applied (X3).

### 1b. The R2RML's tables and columns against the vendored database

Not every name exists exactly as spelled. The differences are in the benchmark's mapping, not
in how ontoform sends it.

- **`rr:tableName` (23 uses, 6 tables).** Every one is written
  `myinsurancecompany.omg-pc-database.<table>`, the data.world/BigQuery name of the benchmark's
  database. No table of that name exists in SQLite. Without the prefix:
  - 5 tables exist, but differ in case only: `claim` → `Claim`, `claim_coverage` →
    `Claim_Coverage`, `policy` → `Policy`, `policy_coverage_detail` → `Policy_Coverage_Detail`,
    `catastrophe` → `Catastrophe`.
  - `insurable_object` (2 uses) is not in `ACME_small.ddl`. Its CSV is one of the 16 not loaded
    (00.13).
- **`rr:sqlQuery` (39 queries), run as written on the vendored database.**
  - 22 run.
  - 17 fail with `no such table`, on tables outside the 13-table DDL: `geographic_location` (9),
    `assessment_result` (4), `agreement_assessment` (2), `assesment_party_role` (2).
- **Columns (`rr:column` and `{…}` in `rr:template`, 32 distinct names).**
  - Only `Claim_Identifier` matches a DDL column exactly. All the others are lower case.
  - Ignoring case, every name exists as a column of some DDL table, except the 12 that belong
    to tables not in the DDL or are computed in a query: `assessment_identifier`, `begin_date`,
    `end_date`, `country_code`, `latitude_value`, `longitude_value`, `line_1_address`,
    `line_2_address`, `municipality_name`, `postal_code`, `state_code`, `monthly_policy_amount`.
- SQLite matches ASCII identifiers without regard to case, so the case differences do not
  cause errors. The prefix and the missing tables do.

**Bug or result?** A result: a property of the reference arm's context as specified.
- Decision 03.1 and AC7 say the arm gets the benchmark's `insurance.ttl` and R2RML mapping in
  full, "byte for byte, with nothing cut". ontoform does exactly that.
- The prefix and the tables outside `ACME_small.ddl` are in the benchmark's own mapping, which
  describes data.world's hosted database rather than the 13-table SQLite one the harness
  queries.
- The cost is measurable: 29 of the reference arm's 220 replies (13.2%) are invalid only
  because they copied the prefixed name.

That is a design question for the person, not something a build step may change. Two options
would each need a new decision and a re-recording:
- Keep the arm as specified, and state this in the report's limits.
- Give the reference arm a mapping whose names match the harness database.

## 2. The generated arm's 25 invalid replies

| SQLite error | Replies |
|---|---|
| no such table | 0 |
| no such column | 23 |
| syntax error | 0 |
| write refused | 0 |
| other | 2 |

**no such column (23).** Most are an amount column on a table that holds only its key:
- `pr.Premium_Amount` (7).
- `er.Amount`, `lp.Amount` (3 each).
- `lr.Reserve_Amount` (2).
- `lp.Payment_Amount`, `er.Claim_Amount`, `er.Reserve_Amount`, `Amount` (1 each).
- `p.Insurable_Object_Identifier` (3).
- `p.Policy_Coverage_Detail_Identifier` (1).

The draft is right on every one of them:
- Its `premium`, `loss_payment`, `loss_reserve`, `expense_payment` and `expense_reserve`
  concepts list only their key column.
- `Insurable_Object_Identifier` is listed only on `claim`, `policy_amount` and
  `policy_coverage_detail`, never on `policy`.

Its descriptions may invite the guess. For example, `premium` is "Premium amounts associated
with a policy amount record", and `loss_payment` is "Payment records for loss amounts".

- `IQ_1e57233cbc8a71751572a4bf687a03c6` (HQHS), run 3: `no such column: er.Amount`, from
  `SUM(COALESCE(lp.Amount, 0) + COALESCE(lr.Amount, 0) + …)`.
- `IQ_6da3f7fcefcdd7453548c0956632a211` (HQLS), run 3: `no such column:
  p.Insurable_Object_Identifier`, from `… JOIN Policy AS p ON c.Insurable_Object_Identifier =
  p.Insurable_Object_Identifier`.

**other (2).**
- `IQ_d9925658820793094d118f94cc82c890` (HQHS), run 4: `Wrong number of parameters passed to
  query. Got 0, needed 1`. The reply has a bound parameter in place of a value.
- `IQ_1e19282f42eaea84b5bce28c2386ead8` (LQHS), run 3: `circular reference: loss_payment`. A
  `WITH loss_payment AS (…)` names a CTE after a table and refers to itself.

**no such table (0), syntax error (0), write refused (0).** No examples.

**Bug or result?** A result. The context is the committed draft without its header, as D1
says: `generated_context_strips_header` checks this byte for byte. The draft passes `check`, and
it names every column the model misused correctly. The errors are the model's guesses. The draft's
descriptions of the key-only tables are a property of the generated ontology, which item 02's
quality rules could address later.

For comparison, the schema arm's 8 invalid replies:
- no such column (2): `pa.Expiration_Date` in `IQ_7bbadc08fa7691095cd46a219e4a0ea2` run 1;
  `p.Policy_Number` in `IQ_7321ddad8d79429070bc9c116e2ef0f3` run 2.
- no such table (1): `Agreement` in `IQ_1e19282f42eaea84b5bce28c2386ead8` run 2.
- other (5):
  - 3 bound-parameter replies in `IQ_d9925658820793094d118f94cc82c890`;
  - `circular reference: premium` in `IQ_03fc5a5571db11254049e240e015fb80` run 4;
  - `ON clause references tables to its right` in `IQ_923f5d4ed19c42ea63c9e0b1c9209509`.

## 3. Cut-offs

| Arm | Cut-offs | Reply cut off at 2048 tokens | Stopped at the limit with no answer | LQHS | HQHS | LQLS, HQLS |
|---|---|---|---|---|---|---|
| schema | 6 | 2 | 4 | 5 | 1 | 0 |
| generated | 18 | 13 | 5 | 9 | 9 | 0 |
| reference | 15 | 11 | 4 | 9 | 6 | 0 |
| **All** | **39** | **26** | **13** | **23** | **16** | **0** |

**Cause.** Every one of the 39 cut-offs is the output-token limit.
- 26 carry dag-agent's `reply was cut off at 2048 tokens`.
- 13 carry rig's `the model produced no answer and stopped with finish_reason=Length`.

No cut-off has any other cause. All are in the high-schema-complexity quadrants: 23 in LQHS
(59%) and 16 in HQHS.

**Questions.** Each entry is the question ID, then the number of cut-off runs.
- **LQHS:**
  - `IQ_1e19282f42eaea84b5bce28c2386ead8`: schema 2, generated 3, reference 4.
  - `IQ_38393fd93e7b54dde596453f6b663b95`: schema 3, generated 4, reference 3.
  - `IQ_c92fa9ee6450b79bd0a56e85b4379273`: generated 2, reference 2.
- **HQHS:**
  - `IQ_317198ae3c0a79473a3b96aab0ce2dd7`: schema 1, generated 2, reference 1.
  - `IQ_923f5d4ed19c42ea63c9e0b1c9209509`: generated 4, reference 1.
  - `IQ_d9925658820793094d118f94cc82c890`: generated 2, reference 1.
  - `IQ_03fc5a5571db11254049e240e015fb80`: reference 2.
  - `IQ_6f7ead3b85413d6fcba8b08522dbda69`: reference 1.
  - `IQ_ecee6bdd5000afd4300d0fff6df1fde6`: generated 1.

**Same limit for every arm.** Yes, in three places:
- Every arm's `run.toml` says `max_tokens = 2048`.
- All 660 cache entries were keyed with `max_tokens` 2048, model `openai:gpt-oss-120b` and the
  same preamble hash (`00cdd917…`), 220 per arm.
- The node spec's `MAX_TOKENS` is one constant for all arms.

**Bug or result?** A result. The limit is the one item 00 fixed and AC1 requires to be equal
across arms. The arms with longer contexts reach it more often on the same few long questions.

The caches hold no token counts (D6), so they cannot show how much of the 2048 tokens went to
the model's reasoning before the SQL. Whether a larger limit would change the comparison is a
question for a new recording with a new `max_tokens`; it cannot be answered from these caches.
