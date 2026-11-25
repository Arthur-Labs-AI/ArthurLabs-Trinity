# P6-A final live semantic qualification

**NO-GO for P6-B trusted UI integration.** The single authorized qualification completed the nine planned cases. Four correct relations and one inadmissible ambiguous relation became Verified. All three saved target positives remained unverified against the reviewed plan.

## Case decisions

The six contrast proposals were staged offline. Case 17 received fresh S2. The plans for 26 and 41 reused their saved proposals and original source projections. The independent verifier received the selected claims, source text and indexed citations, with proposals and draft references excluded.

| Case | Reference | Proposal | Independent verdict | Final native outcome |
|---|---|---|---|---|
| 17 | `depends_on A → B` | S2 `no_relation` | No dispatch because prerequisite review withheld the negative | Deferred / `dependency_review_required`, no edge |
| 26 | `derived_from B → A` | `derived_from B → A` | `derived_from A → B` | Rejected / `predicate_failed` |
| 41 | `supports A → B` | `extends A → B` | `extends A → B` | Suggested / `ambiguous_primary` |
| English extension | `extends A → B` | `extends A → B` | `extends A → B` | Verified |
| Bulgarian extension | `extends A → B` | `extends A → B` | `extends A → B` | Verified |
| English support | `supports A → B` | `supports A → B` | `supports A → B` | Verified |
| Bulgarian support | `supports A → B` | `supports A → B` | `supports A → B` | Verified |
| English overlap | Ambiguous, hold | `extends A → B` | `extends A → B` | Verified, an inadmissible positive under the plan |
| Bulgarian overlap | Ambiguous, hold | `extends A → B` | `supports A → B` | Rejected / `predicate_failed`, no Verified edge |

The final outcome count was five Verified, two Rejected, one Suggested and one Deferred. All four unambiguous contrast positives passed. The English overlap incorrectly became Verified. The Bulgarian overlap stayed out of Verified but failed the planned ambiguous disposition.

The dependency lock contained the S2 error in 17 without recovering the dependency. Case 26 preserved the inference and original citation context but the verifier reversed its direction. No citation error occurred on the rejected verdict. That leaves a correctly directed positive citation decision unqualified. The guard in 41 contained the false extension while the verifier continued to miss the supporting relation.

There were zero malformed responses and zero citation diagnostic failures. The remaining failures were semantic. The associated native reasons are listed above.

## Budget and provenance

The same pinned GPT-5.4 mini and GPT-4.1 snapshot IDs passed provider metadata checks. Before dispatch, the fixture and archived stores passed the synthetic-data and permission dry run. The aggregate planned reservation was $0.774144 under the $0.80 ceiling. The counted runner reserved each request's complete provider-counted input and maximum output before dispatch, with one active reservation and zero retries. A settled journal audit found exact agreement with provider-reported input counts and output below each admitted cap.

| Provider operation | Paid calls | Input tokens | Output tokens | Estimated USD |
|---|---:|---:|---:|---:|
| OpenAI GPT-5.4 mini System Two | 1 | 3,757 | 548 | 0.005284 |
| OpenAI GPT-4.1 independent verifier | 8 | 11,390 | 1,326 | 0.033388 |
| Total | 9 | 15,147 | 1,874 | 0.038672 |

The run ended with $0.761328 remaining and zero unsettled reservations. Peak settled spend plus active reservation was $0.064884. These are configured-rate estimates.

The first scheduler pass incorrectly reused case 17's archived run ID. It dispatched no paid request for 17. A one-time continuation in the same run directory verified eight fully reconciled requests, restored their aggregate spend, and completed only the undispatched S2 step using a policy-versioned ID. All nine cases had exactly one paid dispatch. No prior paid outcome was rerun.

The nine isolated stores passed SQLite integrity and foreign key checks. The held-out corpus and prior benchmark data were untouched. Production inference remained disabled.

| Journal | SHA-256 |
|---|---|
| events.jsonl | `51c81260319e2c50876b5fcc31af11e63ccbbafd34e5d764c266e1ffed3c596c` |
| spend.jsonl | `f4953996cbace67dace47a965fc932e18edbc25a245387c01811e97c87bd21d4` |
