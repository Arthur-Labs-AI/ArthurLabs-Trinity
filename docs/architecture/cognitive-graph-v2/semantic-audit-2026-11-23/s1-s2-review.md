# S1/S2 disagreements
All 21 no_relation-to-positive promotions are included. Full original source text and claims are in extraction-review.md; every promoted case has its complete source pair in p4-review.md. Both predictions below are model outputs, not gold labels.

## P01: 27.1 ↔ 28.3
A: Две от седем промени в правилата за компилация минаха само в работното дърво на автора.
B: That decision comes from the experiment rather than a preference for longer reports.
Drex: `{
  "outcome": "no_relation"
}`; Muse: `{
  "state": "classified",
  "detail": {
    "outcome": "relation",
    "kind": "supports",
    "direction": "a_to_b"
  }
}`
Native: grounded. Independent status: **Disputed causal inference**. Experiment results motivate a template, but do not independently establish that a decision actually originated there. Native grounded status is not a semantic truth certificate. Owner review needed.

## P02: 6.3 ↔ 25.1
A: When a cited document changes, remove it from the default context given to agents.
B: The agent refused an old citation after the file moved out of the original workspace.
Drex: `{
  "outcome": "no_relation"
}`; Muse: `{
  "state": "classified",
  "detail": {
    "outcome": "relation",
    "kind": "supports",
    "direction": "b_to_a"
  }
}`
Native: ambiguous_primary. Independent status: **Genuinely unsupported proposed relationship**. Moving a file is not editing a cited document, and rejecting access does not establish removal of a memory entry from default context. Subject uncertainty is justified.

## P03: 19.3 ↔ 17.1
A: Облачният модел се използва само за нерешени въпроси след потвърждение.
B: Изборът на облачен модел в настройките не е разрешение да изпратим файлове.
Drex: `{
  "outcome": "no_relation"
}`; Muse: `{
  "state": "classified",
  "detail": {
    "outcome": "relation",
    "kind": "extends",
    "direction": "b_to_a"
  }
}`
Native: ambiguous_primary. Independent status: **Incorrect relation kind / unrelated obligations**. Settings selection not granting consent does not refine unresolved-only cloud routing; neither retains the other proposition. Appropriate refusal to ground.

## P04: 1.2 ↔ 25.2
A: The owner records transitions in a durable run ledger so a human can tell which agent was responsible when a run paused or failed.
B: The run kept its earlier trace.
Drex: `{
  "outcome": "no_relation"
}`; Muse: `{
  "state": "classified",
  "detail": {
    "outcome": "relation",
    "kind": "supports",
    "direction": "b_to_a"
  }
}`
Native: ambiguous_primary. Independent status: **Insufficient evidence / legitimate ambiguity**. An earlier trace does not establish owner-written transition records or accountable agent identification. Sources may share infrastructure, but selected evidence does not prove this target.

## P05: 26.2 ↔ 5.1
A: The proposal may stay in draft while the checks are unavailable
B: In the October replay, long code checks occupied all three worker slots for 19 minutes.
Drex: `{
  "outcome": "no_relation"
}`; Muse: `{
  "state": "classified",
  "detail": {
    "outcome": "relation",
    "kind": "supports",
    "direction": "b_to_a"
  }
}`
Native: semantic_interpretation_mismatch. Independent status: **Genuinely unsupported proposed relationship**. Nineteen minutes of occupied slots does not establish a build draft policy under unavailable checks. Blind sufficient-trigger interpretation is also not a demonstrated causal rule.

## P06: 19.3 ↔ 17.3
A: Облачният модел се използва само за нерешени въпроси след потвърждение.
B: Преди изпълнението човекът трябва да потвърди за конкретната задача.
Drex: `{
  "outcome": "no_relation"
}`; Muse: `{
  "state": "classified",
  "detail": {
    "outcome": "relation",
    "kind": "depends_on",
    "direction": "a_to_b"
  }
}`
Native: ambiguous_primary. Independent status: **Legitimate ambiguity**. Confirmation is explicitly necessary, but target is the obligation to confirm and not the condition being satisfied. Rivals unresolved; owner must adjudicate event-vs-rule endpoint semantics.

## P07: 26.1 ↔ 28.2
A: run the affected tests in a clean checkout and attach a reproducible command
B: The clean-checkout experiment revealed local-only passes.
Drex: `{
  "outcome": "no_relation"
}`; Muse: `{
  "state": "classified",
  "detail": {
    "outcome": "relation",
    "kind": "supports",
    "direction": "b_to_a"
  }
}`
Native: ambiguous_primary. Independent status: **Valid rationale; P4 subject-link failure**. Local-only clean-checkout passes justify clean-checkout publication checks in source26. P4 marks subject unlinked despite matching build-check context. Candidate is defensible; source28 report may rely on source27 identity.

## P08: 28.2 ↔ 27.3
A: The clean-checkout experiment revealed local-only passes.
B: Провалът при чисто копие подкрепя изискването за проверка в чист checkout преди публикуване.
Drex: `{
  "outcome": "no_relation"
}`; Muse: `{
  "state": "classified",
  "detail": {
    "outcome": "relation",
    "kind": "supports",
    "direction": "a_to_b"
  }
}`
Native: semantic_interpretation_mismatch. Independent status: **Incorrect P4 kind / legitimate rival ambiguity**. A local-only finding can support a failure-based rationale; P4 calls the rationale a refinement of the report, conflating evidence with conclusion. Source-backed owner review should prefer supports or inverse derivation, not assume extends.

## P09: 27.1 ↔ 26.2
A: Две от седем промени в правилата за компилация минаха само в работното дърво на автора.
B: The proposal may stay in draft while the checks are unavailable
Drex: `{
  "outcome": "no_relation"
}`; Muse: `{
  "state": "classified",
  "detail": {
    "outcome": "relation",
    "kind": "supports",
    "direction": "a_to_b"
  }
}`
Native: ambiguous_primary. Independent status: **Legitimate ambiguity**. Finding failed checks motivates a gate but does not show checks were unavailable; draft permission is a different condition. Unlinked subject/refusal is defensible.

## P10: 27.3 ↔ 28.1
A: Провалът при чисто копие подкрепя изискването за проверка в чист checkout преди публикуване.
B: The first review template should ask for the command, source revision, and exit status together, based on the clean-checkout experiment.
Drex: `{
  "outcome": "no_relation"
}`; Muse: `{
  "state": "classified",
  "detail": {
    "outcome": "relation",
    "kind": "supports",
    "direction": "a_to_b"
  }
}`
Native: grounded. Independent status: **Incorrect or disputed primary kind**. Source28 explicitly says the template decision comes from the experiment. Reverse derived_from is a stronger primary than empirical supports under frozen precedence. P4 grounded is contestable.

## P11: 3.1 ↔ 32.1
A: A worker may hand a run to a replacement only after the run ledger contains a committed checkpoint.
B: If the worker loses connection before the checkpoint write, the new worker waits for the journal recovery.
Drex: `{
  "outcome": "no_relation"
}`; Muse: `{
  "state": "classified",
  "detail": {
    "outcome": "relation",
    "kind": "depends_on",
    "direction": "a_to_b"
  }
}`
Native: ambiguous_primary. Independent status: **Incorrect dependency endpoint**. Handoff needs committed checkpoint, not necessarily a worker waiting for journal recovery. The latter applies only on pre-checkpoint connection loss. Scope/necessity unresolved legitimately.

## P14: 9.2 ↔ 7.1
A: Текущият изглед показва връзката едва след проверка спрямо новия текст, дори заглавието да е същото.
B: Записът в екипната памет, който не сочи към точна ревизия в същото работно пространство, няма да се използва автоматично.
Drex: `{
  "outcome": "no_relation"
}`; Muse: `{
  "state": "classified",
  "detail": {
    "outcome": "relation",
    "kind": "duplicates",
    "direction": "symmetric"
  }
}`
Native: ambiguous_primary. Independent status: **Genuinely false equivalence**. Graph current-view revalidation and memory-entry provenance constrain different objects and operations. Both readings overgeneralize thematic revision validity. Unlinked subject is appropriate.

## P15: 27.2 ↔ 26.2
A: И двете се провалиха при чисто копие.
B: The proposal may stay in draft while the checks are unavailable
Drex: `{
  "outcome": "no_relation"
}`; Muse: `{
  "state": "classified",
  "detail": {
    "outcome": "relation",
    "kind": "supports",
    "direction": "a_to_b"
  }
}`
Native: ambiguous_primary. Independent status: **Legitimate ambiguity**. Clean-checkout failure is observed, but unavailable checks are a different condition. Neither source explicitly justifies keeping a draft under unavailability.

## P22: 1.2 ↔ 25.3
A: The owner records transitions in a durable run ledger so a human can tell which agent was responsible when a run paused or failed.
B: The owner could still inspect why the original tool request was denied.
Drex: `{
  "outcome": "no_relation"
}`; Muse: `{
  "state": "classified",
  "detail": {
    "outcome": "relation",
    "kind": "supports",
    "direction": "b_to_a"
  }
}`
Native: ambiguous_primary. Independent status: **Legitimate ambiguity / unsupported target detail**. Inspecting why a tool request was denied does not establish which agent owned transitions at pause/failure. Rival reasons unresolved; source25 inspectability alone is insufficient.

## P23: 28.3 ↔ 26.1
A: That decision comes from the experiment rather than a preference for longer reports.
B: run the affected tests in a clean checkout and attach a reproducible command
Drex: `{
  "outcome": "no_relation"
}`; Muse: `{
  "state": "classified",
  "detail": {
    "outcome": "relation",
    "kind": "supports",
    "direction": "a_to_b"
  }
}`
Native: ambiguous_primary. Independent status: **Insufficient evidence / wrong supported target**. A template decision originating from an experiment does not itself independently justify publishing only after tests. Related build-process rationale exists elsewhere; this selected claim is causal provenance.

## P24: 25.3 ↔ 6.2
A: The owner could still inspect why the original tool request was denied.
B: When a cited document changes, keep the old entry for history.
Drex: `{
  "outcome": "no_relation"
}`; Muse: `{
  "state": "classified",
  "detail": {
    "outcome": "relation",
    "kind": "supports",
    "direction": "a_to_b"
  }
}`
Native: semantic_interpretation_mismatch. Independent status: **Unsupported inference; P4 kind error**. Inspectability of denied tool request is not keeping changed-document memory entries for history. P4 extends compounds the confusion across memory and run traces. Refusal to ground justified.

## P26: 25.2 ↔ 21.1
A: The run kept its earlier trace.
B: An agent may read a source only while the project still owns it and the workspace permission remains active.
Drex: `{
  "outcome": "no_relation"
}`; Muse: `{
  "state": "classified",
  "detail": {
    "outcome": "relation",
    "kind": "supports",
    "direction": "a_to_b"
  }
}`
Native: semantic_interpretation_mismatch. Independent status: **Genuinely false proposed relationship**. Trace retention does not justify current source-read permission. Blind distinct/no_relation and native hold are legitimate.

## P27: 8.4 ↔ 26.1
A: A search hit alone does not establish a dependency.
B: run the affected tests in a clean checkout and attach a reproducible command
Drex: `{
  "outcome": "no_relation"
}`; Muse: `{
  "state": "classified",
  "detail": {
    "outcome": "relation",
    "kind": "extends",
    "direction": "b_to_a"
  }
}`
Native: semantic_interpretation_mismatch. Independent status: **Genuinely false refinement**. Build-rule testing is not a more specific statement that search hits cannot establish dependencies. Blind no_relation is appropriate.

## P28: 21.2 ↔ 25.3
A: Cached search results do not carry permission forward after a document is moved or access is revoked.
B: The owner could still inspect why the original tool request was denied.
Drex: `{
  "outcome": "no_relation"
}`; Muse: `{
  "state": "classified",
  "detail": {
    "outcome": "relation",
    "kind": "supports",
    "direction": "b_to_a"
  }
}`
Native: ambiguous_primary. Independent status: **Legitimate ambiguity / inadequate selected evidence**. Denied-request inspectability may contextualize a source-access refusal, but selected claim alone does not establish move/revocation. Missing antecedent context in P1 contributes; full body makes rationale plausible.

## P30: 28.2 ↔ 27.2
A: The clean-checkout experiment revealed local-only passes.
B: И двете се провалиха при чисто копие.
Drex: `{
  "outcome": "no_relation"
}`; Muse: `{
  "state": "classified",
  "detail": {
    "outcome": "relation",
    "kind": "extends",
    "direction": "b_to_a"
  }
}`
Native: ambiguous_primary. Independent status: **Legitimate ambiguity / context loss**. Both fail is anaphoric; explicit antecedent absent from selected context. Same experiment likely, but refinement direction between failure and local-only-pass reports needs complete first-sentence evidence. P4 unresolved rivals are defensible.

## P31: 27.2 ↔ 28.1
A: И двете се провалиха при чисто копие.
B: The first review template should ask for the command, source revision, and exit status together, based on the clean-checkout experiment.
Drex: `{
  "outcome": "no_relation"
}`; Muse: `{
  "state": "classified",
  "detail": {
    "outcome": "relation",
    "kind": "supports",
    "direction": "a_to_b"
  }
}`
Native: ambiguous_primary. Independent status: **Wrong primary kind; subject-resolution failure**. Experiment-to-template origin is explicit in source28. Reverse derived_from is stronger than supports; P4 lacks antecedent linkage for both failures and marks unlinked. Not safe to count as an additional accepted support edge.

## Other transitions

- `3d0b7129fd02b463f017b50ea7511f13c570eaf29a9e1de6c66fe7fff2e5bbca` (2.1, 1.2): {"outcome": "relation", "kind": "extends", "direction": "b_to_a"} → {"state": "classified", "detail": {"outcome": "no_relation"}}. Sources: Един отговорник за изпълнението / Run ledger ownership.
- `891161fc98fc77480db5beb2d51168304d462c2796550b18727e807bce24c45f` (2.1, 1.1): {"outcome": "relation", "kind": "duplicates", "direction": "symmetric"} → {"state": "classified", "detail": {"outcome": "no_relation"}}. Sources: Един отговорник за изпълнението / Run ledger ownership.
- `89868d7d4413a046d0931757cd9db159ada0b121814510b122d6b77d161cbcd0` (2.3, 1.2): {"outcome": "relation", "kind": "duplicates", "direction": "symmetric"} → {"state": "classified", "detail": {"outcome": "relation", "kind": "extends", "direction": "b_to_a"}}. Sources: Един отговорник за изпълнението / Run ledger ownership.
- `a49187927d968dec3120409c851c65d2a952bda8a717cb36b61e71a68fd3cc52` (2.2, 1.1): {"outcome": "relation", "kind": "duplicates", "direction": "symmetric"} → {"state": "classified", "detail": {"outcome": "relation", "kind": "extends", "direction": "a_to_b"}}. Sources: Един отговорник за изпълнението / Run ledger ownership.
- `a12feaf6385783fe53bba3da10df6651ab0663ef1c58ca13b1cd43a5d251ec85` (12.1, 11.1): {"outcome": "relation", "kind": "contradicts", "direction": "symmetric"} → {"state": "classified", "detail": {"outcome": "relation", "kind": "depends_on", "direction": "a_to_b"}}. Sources: Студен старт на демонстрацията / Offline demo baseline.
- `8894c4e30a42f9f8ebb100fdbc01738819038181e7bd022bb84cf87718b270a1` (21.1, 25.1): {"outcome": "relation", "kind": "supports", "direction": "b_to_a"} → {"state": "classified", "detail": {"outcome": "relation", "kind": "supports", "direction": "b_to_a"}}. Sources: Source boundaries for agent tools / Isolation test with a moved source.
- `ade3ea4021dca3a594dda713912468577aea4d1d0dcc7263d96c81e1d3b18d01` (21.2, 25.1): {"outcome": "relation", "kind": "supports", "direction": "b_to_a"} → {"state": "classified", "detail": {"outcome": "relation", "kind": "supports", "direction": "b_to_a"}}. Sources: Source boundaries for agent tools / Isolation test with a moved source.
- `cd5db2dcfbe9bd103945068560d853d6d69b30bac609d1801fdaf36a9da9ec4b` (26.1, 27.3): {"outcome": "relation", "kind": "supports", "direction": "b_to_a"} → {"state": "classified", "detail": {"outcome": "relation", "kind": "supports", "direction": "b_to_a"}}. Sources: Proof requirement for changing build rules / Резултат от повторяемите проверки.
- `a10562c4657d5cc6291266a6563a4bed39ff17635e268af0e2c77242bf19e070` (27.1, 28.2): {"outcome": "relation", "kind": "supports", "direction": "a_to_b"} → {"state": "classified", "detail": {"outcome": "relation", "kind": "extends", "direction": "a_to_b"}}. Sources: Резултат от повторяемите проверки / Choosing the first verification template.
- `a4c06e83b56c55c8098e1058699aa7f15b4344b35b2952cae5662042b730ac8a` (27.1, 28.1): {"outcome": "relation", "kind": "supports", "direction": "a_to_b"} → {"state": "classified", "detail": {"outcome": "relation", "kind": "derived_from", "direction": "b_to_a"}}. Sources: Резултат от повторяемите проверки / Choosing the first verification template.
- `b25307279d48a010caf3236359901ddeabd5bc2f73b9761eeaffe51cc9dc093e` (27.2, 26.1): {"outcome": "relation", "kind": "supports", "direction": "a_to_b"} → {"state": "classified", "detail": {"outcome": "relation", "kind": "supports", "direction": "a_to_b"}}. Sources: Резултат от повторяемите проверки / Proof requirement for changing build rules.
- `e3db945724f7484cd8185e71ed93150dbea170d6d8a2e316e00b5ace2093523a` (27.1, 26.1): {"outcome": "relation", "kind": "supports", "direction": "a_to_b"} → {"state": "classified", "detail": {"outcome": "relation", "kind": "supports", "direction": "a_to_b"}}. Sources: Резултат от повторяемите проверки / Proof requirement for changing build rules.

The two S1 positives rejected by S2 both use title-only claim 2.1. One-owner title cannot establish a full ownership-recording process; the duplicates judgment also lacks active-workflow scope. These are not automatically S2 false negatives. Full stored decisions and source references are in selected-decisions.json.
Both effective unresolved cases are retained there: checkpoint vs trace (`0b93e830...`) is held by prerequisite-review policy despite S2 no_relation; index purpose vs multi-file context loss (`203ec1a3...`) abstains with incompatible scope. Neither justifies counting a missing network response.