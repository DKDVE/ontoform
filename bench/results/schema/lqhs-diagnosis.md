# LQHS diagnosis: schema-only baseline

Read-only diagnosis of the low-question-complexity, high-schema-complexity (LQHS) quadrant of
the schema-only baseline. No scoring rule was changed.

- Model: `openai:gpt-oss-120b`, requested through FreeLLMAPI (the served model is not
  recorded; see spec 00, Results)
- Recorded: 2026-12-22, 5 runs per question
- Cache: `bench/cache/schema/` (commit `64e0598`), report `bench/results/schema/report.md`
- LQHS result: 4.0% (2 of 50 replies correct)
- Diagnosed: 2026-12-22

## Method

Every LQHS reply was replayed from the cache through the harness's own extraction, SQLite
database and scoring (`ontoform::bench`). For each reply the diagnosis recorded the outcome, the
result's shape (rows × columns), how many gold columns appear among its columns, and the tables
its SQL names. As a cross-check, the replies were run again on a separate plain SQLite load of
the same DDL and CSVs, which gave the same row counts and the same 2 correct replies.

To test the main cause, each reply's role-code literals were swapped for the codes in the data
(`'Agent'` → `'AG'`; `'Holder'`, `'Policyholder'`, `'PolicyHolder'` → `'PH'`) and the reply was
scored again. This is a what-if only, and no score was changed.

The per-reply probe and the what-if were one-off scripts and are not committed. The scores
themselves replay from the cache (`ontoform eval --arm schema`), but the per-reply
classification below was made by reading each reply's SQL, and it can only be re-checked by
hand.

## Per question

Shapes are rows × columns. "Cut-off" means the reply hit `max_tokens` (2,048) and is scored
`no_answer`.

| Question | Asks for | Gold shape | Most common model result | Correct | Wrong replies, by kind |
|---|---|---|---|---|---|
| `IQ_8b9dc0d2…` | policy holders, their claims and the catastrophe | 2×4 | 0×3 and 4×3 (2 each) | 0/5 | different rows: 3 empty (role code `'Holder'`/`'Policyholder'`), 2 with both parties' rows (no role filter) |
| `IQ_39301bf9…` | agents, policies, claims, expense reserve | 2×4 | 0×4 (5) | 0/5 | different rows: 5 empty (role code `'Agent'`; one also filters on an invented amount-type code) |
| `IQ_66ee72a9…` | agents, policies, claims, loss reserve | 2×4 | 0×4 (5) | 0/5 | different rows: 5 empty (role code `'Agent'`; one also filters on an invented amount-type code) |
| `IQ_38393fd9…` | four claim amounts, policy, holder, premium, catastrophe, agent | 2×10 | cut-off (3) | 0/5 | cut-off: 3; wrong join: 1 (10×10, every policy amount instead of the premium); same rows, columns differ: 1 (2×10, holder and agent NULL from role codes in a LEFT JOIN, 7/10 gold columns) |
| `IQ_c92fa9ee…` | four claim amounts, policy, holder, premium | 2×8 | 12×8 and 0×8 (2 each) | 0/5 | wrong join: 2 (12×8, premium joined to every policy amount); different rows: 2 empty (role code); same rows, columns differ: 1 (2×9, extra claim ID column and a summed premium) |
| `IQ_61defb5c…` | four claim amounts by claim number | 2×5 | 2×5 (4) | 2/5 | same rows, columns differ: 3 (2 return `Claim_Identifier` instead of `Company_Claim_Number`; 1 returns both, 2×6) |
| `IQ_205ac9d7…` | agents, policies, claims, expense payment | 2×4 | 0×4 (5) | 0/5 | different rows: 5 empty (role code `'Agent'`) |
| `IQ_1e19282f…` | four claim amounts, policy, holder, premium, agent | 2×9 | cut-off (2) | 0/5 | cut-off: 2; invalid: 1 (names a table `Agreement` that is not in the DDL); wrong join: 1 (20×9); same rows, columns differ: 1 (2×9, role codes in LEFT JOINs and a summed premium, 2/9 gold columns) |
| `IQ_b4236934…` | agents, policies, claims, loss payment | 2×4 (two gold queries) | 0×4 (5) | 0/5 | different rows: 5 empty (role code `'Agent'`) |
| `IQ_b4454e71…` | agents, policies with a claim, and the catastrophe | 2×4 | 0×3 (4) | 0/5 | different rows: 5 empty (role code `'Agent'`/`'AGENT'`); 4 also leave out the claim number, which the gold query returns but the question does not ask for |

## Totals (50 replies)

| Kind | Replies |
|---|---|
| Correct | 2 |
| Different rows: empty result from a guessed role code | 30 |
| Different rows: no role filter, both parties' rows | 2 |
| Wrong join: every `Policy_Amount` row instead of the premium, multiplying rows | 4 |
| Same rows, columns differ (extra, missing or wrong-valued columns) | 6 |
| Invalid: names a table not in the DDL | 1 |
| Cut-off | 5 |

## Findings

1. **Code values the schema does not contain.** 30 of the 48 wrong, invalid or cut-off replies
   return no rows because they filter `Agreement_Party_Role.Party_Role_Code` on a guessed value
   (`'Agent'`, `'AGENT'`, `'Holder'`, `'Policyholder'`, `'PolicyHolder'`). The data uses `AG` and
   `PH`. These codes appear only in the CSV rows, not in the DDL, so the schema-only arm has no
   way to know them. Nine of the ten questions involve an agent or a policy holder.
2. **Fixing the codes alone does not turn any reply correct.** With the codes swapped, the 30
   empty replies return rows, but none matches the gold result. They also:
   - return `Claim_Identifier` (an integer) where the gold query returns `Company_Claim_Number`
     (text, e.g. `12312701`);
   - leave out the claim number (`IQ_b4454e71…`);
   - or return duplicated rows.

   The same naming gap costs 2 replies on `IQ_61defb5c…`, the one question that needs no role
   code.
3. **Premium is one kind of policy amount.** Questions that ask for the "premium amount paid"
   join `Policy_Amount` without restricting it to the rows `Premium` refers to (or they sum all
   of them). This multiplies rows (12×8, 10×10, 20×9) or gives a wrong premium. The DDL shows
   the `Premium` table, but not that only its rows are premiums.
4. **Cut-offs come from the longest questions.** All 5 LQHS cut-offs are on the two questions
   that ask for nine or ten columns across about twelve tables (`IQ_38393fd9…`, `IQ_1e19282f…`).
   gpt-oss-120b is a reasoning model, and its reasoning likely counts toward `max_tokens` of
   2,048.
5. **No harness bug found.** The harness and a plain SQLite load agree on every reply. No
   reply depends on build decision B1 for its score. One reply (`IQ_1e19282f…` run 3) compares
   `Agreement_Party_Role.Effective_Date <= CURRENT_DATE`, which is true for B1's `''` but would
   drop the rows under `NULL`. Its other joins make it wrong either way.
6. **The clock was not pinned (fixed; build decision B2).** Four of the 220 baseline replies
   read SQLite's clock (`CURRENT_DATE`, `CURRENT_TIMESTAMP` or `DATE('now')`): three are in LQHS
   (`IQ_38393fd9…` run 4, `IQ_1e19282f…` runs 3 and 4) and one is `IQ_03fc5a55…` run 2. Each
   returns the same rows with "now" set to 2010-01-01, 2019-06-15, 2026-12-22 and 2040-01-01,
   so no recorded score depends on the date. Without a pin, though, a replay on a later date
   ran them against a different "now". SQLite's clock is now pinned to the recording date,
   `clock = "2026-12-22"` in `bench/cache/schema/run.toml`, and the baseline still replays byte
   for byte.
7. **One gold query asks for more than the question.** `IQ_b4454e71…`'s gold query returns
   `company_claim_number`, which the question does not ask for. Its published SPARQL gold query
   does the same. It is kept unchanged for comparability with published results, recorded as
   reviewed in `bench/acme/gold-overrides.toml`. Here it makes no difference: no reply
   returns the right agent rows.

## What this suggests

The LQHS failures are mostly missing business context, not SQL skill:
- **Code values that exist only in the data:** `AG` and `PH`.
- **Which column is the business identifier:** the claim number versus the claim ID.
- **Which rows of a generic table make up a concept:** a premium is the policy amount that
  `Premium` points to.

These are the things an ontology is meant to carry. Whether items 01 and 02 can carry code
values is an open question in their specs.
