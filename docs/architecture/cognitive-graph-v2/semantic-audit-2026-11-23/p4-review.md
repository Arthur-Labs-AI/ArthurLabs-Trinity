# All 31 P4 cases
Each case includes both complete sources, selected stored claims, all retained native assessment fields and exact evidence spans. These are normalized native records, not preserved verbatim HTTP responses. The invalid-citation raw output is unavailable. Audit conclusions below are source-based provisional judgments.

## P01: 27.1 ↔ 28.3
Candidate `0a00db1103d14f13724a6e735450f3459c351803a15d9514b89d07a15a90898d` · relation `18854bc3a0b61544a0f338f0ec9993ed845e5c3f69ca6af2b943bd93d06e2cf4` · run `e08ee88ae9f2b5ea07399a058b2daf2183c5a201e0ab48a22928113dd1e5d5bc`
Proposed **supports / a_to_b**. Persisted **suggested / grounded**.

### Source A: Резултат от повторяемите проверки
Revision `ef92212a-0c41-438e-8ca5-129bb12ae844`
> Две от седем промени в правилата за компилация минаха само в работното дърво на автора. При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване.

Selected claim: Две от седем промени в правилата за компилация минаха само в работното дърво на автора.

### Source B: Choosing the first verification template
Revision `f7bfc795-0029-451f-9030-974fe5ba5000`
> Because the clean-checkout experiment revealed local-only passes, the first review template should ask for the command, source revision, and exit status together. That decision comes from the experiment rather than a preference for longer reports.

Selected claim: That decision comes from the experiment rather than a preference for longer reports.

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "no_relation"
    }
  },
  "drex_confidence": {
    "self_reported": 0.38585028630051965,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "a_to_b"
    }
  },
  "S2_reading": {
    "a": {
      "role": "observed_evidence",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "b": {
      "role": "supported_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "link": "observation_bears_on_separate_proposition",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "f2cfc1a5409c3d03ebc19a7405c283c8dc686bd90f7b61abaf88cc0ba946ddb5",
    "kind": "supports",
    "direction": "a_to_b",
    "predicate": "satisfied",
    "applicability": "satisfied",
    "primary": "satisfied",
    "independent": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "a_to_b"
    },
    "roles": {
      "a": "empirical_evidence",
      "b": "supported_proposition",
      "contrast": "distinct_evidence_for_proposition"
    },
    "proof": {
      "source": "a",
      "a_modality": "fact",
      "b_modality": "assertion",
      "conditions": "satisfied",
      "subject": "explicitly_linked",
      "basis": "relevant_independent_evidence",
      "rivals": [
        {
          "kind": "extends",
          "reason": "separate_proposition",
          "a_evidence": 0,
          "b_evidence": 2
        },
        {
          "kind": "depends_on",
          "reason": "can_hold_without_target",
          "a_evidence": 0,
          "b_evidence": 2
        },
        {
          "kind": "derived_from",
          "reason": "no_inference_lineage",
          "a_evidence": 0,
          "b_evidence": 2
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:b96589036c4321346f4995725f2773088f81281b9ec0194066b1f2608389b0d4",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 159,
          "quote": "Две от седем промени в правилата за компилация минаха само в работното дърво на автора."
        },
        "role": "premise"
      },
      {
        "claim": "cg2:b96589036c4321346f4995725f2773088f81281b9ec0194066b1f2608389b0d4",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 63,
          "quote": "Резултат от повторяемите проверки"
        },
        "role": "context"
      },
      {
        "claim": "cg2:3d578e1e2183c1e1894107eaace5ae4eeaa4d1cd180e6f7edca6cfa5d1255dbc",
        "span": {
          "field": "body",
          "start_utf8": 163,
          "end_utf8": 247,
          "quote": "That decision comes from the experiment rather than a preference for longer reports."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:3d578e1e2183c1e1894107eaace5ae4eeaa4d1cd180e6f7edca6cfa5d1255dbc",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 40,
          "quote": "Choosing the first verification template"
        },
        "role": "context"
      }
    ],
    "reason": "grounded",
    "reading": {
      "a": {
        "role": "observed_evidence",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "b": {
        "role": "supported_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "link": "observation_bears_on_separate_proposition",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:b96589036c4321346f4995725f2773088f81281b9ec0194066b1f2608389b0d4",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 159,
        "quote": "Две от седем промени в правилата за компилация минаха само в работното дърво на автора."
      },
      "role": "premise"
    },
    {
      "claim": "cg2:b96589036c4321346f4995725f2773088f81281b9ec0194066b1f2608389b0d4",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 63,
        "quote": "Резултат от повторяемите проверки"
      },
      "role": "context"
    },
    {
      "claim": "cg2:3d578e1e2183c1e1894107eaace5ae4eeaa4d1cd180e6f7edca6cfa5d1255dbc",
      "span": {
        "field": "body",
        "start_utf8": 163,
        "end_utf8": 247,
        "quote": "That decision comes from the experiment rather than a preference for longer reports."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:3d578e1e2183c1e1894107eaace5ae4eeaa4d1cd180e6f7edca6cfa5d1255dbc",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 40,
        "quote": "Choosing the first verification template"
      },
      "role": "context"
    }
  ]
}
```

### Independent cause: Disputed causal inference
Experiment results motivate a template, but do not independently establish that a decision actually originated there. Native grounded status is not a semantic truth certificate. Owner review needed.

## P02: 6.3 ↔ 25.1
Candidate `1832205b526970639970b3486b4bb349124e2b9c2ccbeff385a6b0409ec891c6` · relation `c39ef28a7a73934ed8658543399edc44f97ed9c1d7bd3b13f3dd0ec577e46f8d` · run `c03b508f8deff02c28782e67499fdfe7588e5849686db5b7a188b03603766243`
Proposed **supports / b_to_a**. Persisted **suggested / ambiguous_primary**.

### Source A: Memory entries with provenance
Revision `b871527e-0597-43ba-af05-fe9df54220e2`
> Long-term team memory should record a source revision and the workspace that owns it. When a cited document changes, keep the old entry for history and remove it from the default context given to agents.

Selected claim: When a cited document changes, remove it from the default context given to agents.

### Source B: Isolation test with a moved source
Revision `c64aef0c-6322-427b-a6cc-6417838c1820`
> During a paired-workspace test, the agent refused an old citation after the file moved out of the original workspace. The run kept its earlier trace, and the owner could still inspect why the original tool request was denied.

Selected claim: The agent refused an old citation after the file moved out of the original workspace.

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "no_relation"
    }
  },
  "drex_confidence": {
    "self_reported": 0.777105957631502,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "b_to_a"
    }
  },
  "S2_reading": {
    "a": {
      "role": "supported_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "b": {
      "role": "observed_evidence",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "link": "observation_bears_on_separate_proposition",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "e3abcd2efc53a8b73a695eeec431a78b224e0235ccfa9d932be4e9eed997cfef",
    "kind": "supports",
    "direction": "b_to_a",
    "predicate": "satisfied",
    "applicability": "satisfied",
    "primary": "uncertain",
    "independent": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "b_to_a"
    },
    "roles": {
      "a": "supported_proposition",
      "b": "empirical_evidence",
      "contrast": "distinct_evidence_for_proposition"
    },
    "proof": {
      "source": "b",
      "a_modality": "requirement",
      "b_modality": "fact",
      "conditions": "satisfied",
      "subject": "uncertain",
      "basis": "relevant_independent_evidence",
      "rivals": [
        {
          "kind": "extends",
          "reason": "separate_proposition",
          "a_evidence": 0,
          "b_evidence": 1
        },
        {
          "kind": "depends_on",
          "reason": "can_hold_without_target",
          "a_evidence": 0,
          "b_evidence": 1
        },
        {
          "kind": "derived_from",
          "reason": "no_inference_lineage",
          "a_evidence": 0,
          "b_evidence": 1
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:3e8a147994e2a0bdddc09c12e23f3ace1f5d8d6a2c7f37c1af7dc9067f7b376c",
        "span": {
          "field": "body",
          "start_utf8": 86,
          "end_utf8": 203,
          "quote": "When a cited document changes, keep the old entry for history and remove it from the default context given to agents."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:031525ed79407e300148c804fbccf2bb32a5706c53282c14e849bcf2db3b32ab",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 117,
          "quote": "During a paired-workspace test, the agent refused an old citation after the file moved out of the original workspace."
        },
        "role": "premise"
      },
      {
        "claim": "cg2:031525ed79407e300148c804fbccf2bb32a5706c53282c14e849bcf2db3b32ab",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 34,
          "quote": "Isolation test with a moved source"
        },
        "role": "context"
      }
    ],
    "reason": "ambiguous_primary",
    "reading": {
      "a": {
        "role": "supported_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "b": {
        "role": "observed_evidence",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "link": "observation_bears_on_separate_proposition",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:3e8a147994e2a0bdddc09c12e23f3ace1f5d8d6a2c7f37c1af7dc9067f7b376c",
      "span": {
        "field": "body",
        "start_utf8": 86,
        "end_utf8": 203,
        "quote": "When a cited document changes, keep the old entry for history and remove it from the default context given to agents."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:031525ed79407e300148c804fbccf2bb32a5706c53282c14e849bcf2db3b32ab",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 117,
        "quote": "During a paired-workspace test, the agent refused an old citation after the file moved out of the original workspace."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:031525ed79407e300148c804fbccf2bb32a5706c53282c14e849bcf2db3b32ab",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 34,
        "quote": "Isolation test with a moved source"
      },
      "role": "context"
    }
  ]
}
```

### Independent cause: Genuinely unsupported proposed relationship
Moving a file is not editing a cited document, and rejecting access does not establish removal of a memory entry from default context. Subject uncertainty is justified.

## P03: 19.3 ↔ 17.1
Candidate `3bf4624bf6a7136df17ca9ceaf609af3bdbfff15d040ad2355b6786e30da905e` · relation `93182df510cbad9ff8d5aa25bd3ce567aa848bff8046ce65801181a07613004d` · run `529a567db401b23cd331a56243d61c12454bfc84ef97e0c113b966de742d2e9e`
Proposed **extends / b_to_a**. Persisted **suggested / ambiguous_primary**.

### Source A: Нов маршрут за преглед
Revision `46f26e32-0a54-4947-9e41-0ea9942cfbf5`
> Ноемврийското решение отменя августовския маршрут за преглед на всяка промяна през големия облачен модел. Оттук нататък локалните проверки са първи, а облачният модел се използва само за нерешени въпроси след потвърждение.

Selected claim: Облачният модел се използва само за нерешени въпроси след потвърждение.

### Source B: Граница на съгласието при облачна заявка
Revision `10e5629f-50bb-4ef7-a690-c2e34dc13dcf`
> Изборът на облачен модел в настройките не е разрешение да изпратим файлове. Преди изпълнението човекът трябва да види кой доставчик ще получи контекста и да потвърди за конкретната задача.

Selected claim: Изборът на облачен модел в настройките не е разрешение да изпратим файлове.

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "no_relation"
    }
  },
  "drex_confidence": {
    "self_reported": 0.44230042514378376,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "extends",
      "direction": "b_to_a"
    }
  },
  "S2_reading": {
    "a": {
      "role": "base_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "b": {
      "role": "refined_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "link": "same_proposition_refined",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "2b25fe38b69d6df8a55cadf872abb7063ab39fcee2bc2c6c7eff5f55d2d1d94f",
    "kind": "extends",
    "direction": "b_to_a",
    "predicate": "uncertain",
    "applicability": "satisfied",
    "primary": "uncertain",
    "independent": {
      "outcome": "relation",
      "kind": "extends",
      "direction": "b_to_a"
    },
    "roles": {
      "a": "base_proposition",
      "b": "refined_proposition",
      "contrast": "same_proposition_with_material_detail"
    },
    "proof": {
      "source": "b",
      "a_modality": "requirement",
      "b_modality": "assertion",
      "conditions": "satisfied",
      "subject": "unlinked",
      "basis": "same_proposition_refined",
      "rivals": [
        {
          "kind": "duplicates",
          "reason": "different_commitment",
          "a_evidence": 0,
          "b_evidence": 1
        },
        {
          "kind": "derived_from",
          "reason": "no_inference_lineage",
          "a_evidence": 0,
          "b_evidence": 1
        },
        {
          "kind": "supports",
          "reason": "no_independent_justification",
          "a_evidence": 0,
          "b_evidence": 1
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:2699114c0f592c2073304407ca269f8b85d938148057b746bf15d8308ee46549",
        "span": {
          "field": "body",
          "start_utf8": 197,
          "end_utf8": 411,
          "quote": "Оттук нататък локалните проверки са първи, а облачният модел се използва само за нерешени въпроси след потвърждение."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:54982ac8f5bca90ecf84486bae0c217a905b041046e2cfaa84bf27041a1f370a",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 138,
          "quote": "Изборът на облачен модел в настройките не е разрешение да изпратим файлове."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:54982ac8f5bca90ecf84486bae0c217a905b041046e2cfaa84bf27041a1f370a",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 75,
          "quote": "Граница на съгласието при облачна заявка"
        },
        "role": "context"
      }
    ],
    "reason": "ambiguous_primary",
    "reading": {
      "a": {
        "role": "base_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "b": {
        "role": "refined_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "link": "same_proposition_refined",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:2699114c0f592c2073304407ca269f8b85d938148057b746bf15d8308ee46549",
      "span": {
        "field": "body",
        "start_utf8": 197,
        "end_utf8": 411,
        "quote": "Оттук нататък локалните проверки са първи, а облачният модел се използва само за нерешени въпроси след потвърждение."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:54982ac8f5bca90ecf84486bae0c217a905b041046e2cfaa84bf27041a1f370a",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 138,
        "quote": "Изборът на облачен модел в настройките не е разрешение да изпратим файлове."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:54982ac8f5bca90ecf84486bae0c217a905b041046e2cfaa84bf27041a1f370a",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 75,
        "quote": "Граница на съгласието при облачна заявка"
      },
      "role": "context"
    }
  ]
}
```

### Independent cause: Incorrect relation kind / unrelated obligations
Settings selection not granting consent does not refine unresolved-only cloud routing; neither retains the other proposition. Appropriate refusal to ground.

## P04: 1.2 ↔ 25.2
Candidate `41e3af0004b4669336ace36bbafe9664fa6e737ca17692d2524658147970e0ed` · relation `ae5eaa8fa801b43e2c39f6568c34654ecf81207c5cb978fbbbab21963f7ef06a` · run `444d31a8d14f562e823472f338bcb3bddb500cb6127542605c4a156ba53bb841`
Proposed **supports / b_to_a**. Persisted **suggested / ambiguous_primary**.

### Source A: Run ledger ownership
Revision `d7fc459f-0db1-40c5-8f20-869360c230a1`
> The control plane should assign one owner to each active workflow. The owner records transitions in a durable run ledger so a human can tell which agent was responsible when a run paused or failed.

Selected claim: The owner records transitions in a durable run ledger so a human can tell which agent was responsible when a run paused or failed.

### Source B: Isolation test with a moved source
Revision `c64aef0c-6322-427b-a6cc-6417838c1820`
> During a paired-workspace test, the agent refused an old citation after the file moved out of the original workspace. The run kept its earlier trace, and the owner could still inspect why the original tool request was denied.

Selected claim: The run kept its earlier trace.

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "no_relation"
    }
  },
  "drex_confidence": {
    "self_reported": 0.5297658444629889,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "b_to_a"
    }
  },
  "S2_reading": {
    "a": {
      "role": "supported_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "b": {
      "role": "observed_evidence",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "link": "observation_bears_on_separate_proposition",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "00f8b065e890bdf71dd2d06b412e27ceff065e2b3f97679a23cd07e3ec7f1f0c",
    "kind": "supports",
    "direction": "b_to_a",
    "predicate": "satisfied",
    "applicability": "satisfied",
    "primary": "uncertain",
    "independent": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "b_to_a"
    },
    "roles": {
      "a": "supported_proposition",
      "b": "empirical_evidence",
      "contrast": "distinct_evidence_for_proposition"
    },
    "proof": {
      "source": "b",
      "a_modality": "assertion",
      "b_modality": "fact",
      "conditions": "satisfied",
      "subject": "unlinked",
      "basis": "relevant_independent_evidence",
      "rivals": [
        {
          "kind": "extends",
          "reason": "separate_proposition",
          "a_evidence": 0,
          "b_evidence": 1
        },
        {
          "kind": "depends_on",
          "reason": "can_hold_without_target",
          "a_evidence": 0,
          "b_evidence": 1
        },
        {
          "kind": "derived_from",
          "reason": "no_inference_lineage",
          "a_evidence": 0,
          "b_evidence": 1
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:5637913fa0b4db0ed17d29426a7f4a0ff4515448394b8c3cdec7cd9fe1789f3c",
        "span": {
          "field": "body",
          "start_utf8": 67,
          "end_utf8": 197,
          "quote": "The owner records transitions in a durable run ledger so a human can tell which agent was responsible when a run paused or failed."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:c51c8530ae1085522227212486e04419da9fa47e6c787e7aa62d4e9ed5c9569c",
        "span": {
          "field": "body",
          "start_utf8": 118,
          "end_utf8": 149,
          "quote": "The run kept its earlier trace,"
        },
        "role": "premise"
      },
      {
        "claim": "cg2:c51c8530ae1085522227212486e04419da9fa47e6c787e7aa62d4e9ed5c9569c",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 34,
          "quote": "Isolation test with a moved source"
        },
        "role": "context"
      }
    ],
    "reason": "ambiguous_primary",
    "reading": {
      "a": {
        "role": "supported_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "b": {
        "role": "observed_evidence",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "link": "observation_bears_on_separate_proposition",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:5637913fa0b4db0ed17d29426a7f4a0ff4515448394b8c3cdec7cd9fe1789f3c",
      "span": {
        "field": "body",
        "start_utf8": 67,
        "end_utf8": 197,
        "quote": "The owner records transitions in a durable run ledger so a human can tell which agent was responsible when a run paused or failed."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:c51c8530ae1085522227212486e04419da9fa47e6c787e7aa62d4e9ed5c9569c",
      "span": {
        "field": "body",
        "start_utf8": 118,
        "end_utf8": 149,
        "quote": "The run kept its earlier trace,"
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:c51c8530ae1085522227212486e04419da9fa47e6c787e7aa62d4e9ed5c9569c",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 34,
        "quote": "Isolation test with a moved source"
      },
      "role": "context"
    }
  ]
}
```

### Independent cause: Insufficient evidence / legitimate ambiguity
An earlier trace does not establish owner-written transition records or accountable agent identification. Sources may share infrastructure, but selected evidence does not prove this target.

## P05: 26.2 ↔ 5.1
Candidate `48ad0b6262e7321cffeffc0c0aa177a1da22c97f9dd66ca4cd24eee9e429d23e` · relation `7f440d056ac16cbb6982a43fd69c92ec37034e973a85ab99db7d9dcaf3801096` · run `c13ba6e9efe6596264dcb7a57152c20b9bf82f202af8469ef6c4cd90f75e472b`
Proposed **supports / b_to_a**. Persisted **suggested / semantic_interpretation_mismatch**.

### Source A: Proof requirement for changing build rules
Revision `9d60c4c2-b6f5-4fc3-bf9c-b0f2a5199c03`
> Before publishing an automated change to a build rule, run the affected tests in a clean checkout and attach a reproducible command. The proposal may stay in draft while the checks are unavailable.

Selected claim: The proposal may stay in draft while the checks are unavailable

### Source B: Queue starvation in the night build
Revision `7e4d4e7f-06e1-42dc-92fa-bc7c54605be0`
> In the October replay, long code checks occupied all three worker slots for 19 minutes. Short review jobs finished promptly after one slot was reserved for reviews, which supports keeping an explicit lane for short work during the pilot.

Selected claim: In the October replay, long code checks occupied all three worker slots for 19 minutes.

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "no_relation"
    }
  },
  "drex_confidence": {
    "self_reported": 0.9581702309089638,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "b_to_a"
    }
  },
  "S2_reading": {
    "a": {
      "role": "supported_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "b": {
      "role": "observed_evidence",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "link": "observation_bears_on_separate_proposition",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "99030e8763a81b832abfc287ba98c2b25ac2f728293ea4a7be7c1ca9af3726cc",
    "kind": "supports",
    "direction": "b_to_a",
    "predicate": "uncertain",
    "applicability": "satisfied",
    "primary": "uncertain",
    "independent": null,
    "roles": {
      "a": "uncertain",
      "b": "uncertain",
      "contrast": "ambiguous"
    },
    "proof": null,
    "evidence": [
      {
        "claim": "cg2:989cf2603c314ff6da6c90c8cbd1e29ba77a4041b4d5ffd5223b12aa70f992c2",
        "span": {
          "field": "body",
          "start_utf8": 133,
          "end_utf8": 197,
          "quote": "The proposal may stay in draft while the checks are unavailable."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:023c6d90762227bc165b4ebb8617f123fa6a11e9aac4189c58c6466bae6879d4",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 87,
          "quote": "In the October replay, long code checks occupied all three worker slots for 19 minutes."
        },
        "role": "assertion"
      }
    ],
    "reason": "semantic_interpretation_mismatch",
    "reading": {
      "a": {
        "role": "governed_action",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "b": {
        "role": "sufficient_trigger",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "link": "condition_sufficient_only",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:989cf2603c314ff6da6c90c8cbd1e29ba77a4041b4d5ffd5223b12aa70f992c2",
      "span": {
        "field": "body",
        "start_utf8": 133,
        "end_utf8": 197,
        "quote": "The proposal may stay in draft while the checks are unavailable."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:023c6d90762227bc165b4ebb8617f123fa6a11e9aac4189c58c6466bae6879d4",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 87,
        "quote": "In the October replay, long code checks occupied all three worker slots for 19 minutes."
      },
      "role": "assertion"
    }
  ]
}
```

### Independent cause: Genuinely unsupported proposed relationship
Nineteen minutes of occupied slots does not establish a build draft policy under unavailable checks. Blind sufficient-trigger interpretation is also not a demonstrated causal rule.

## P06: 19.3 ↔ 17.3
Candidate `6c773d276f76b7a4674a70f58ef02523ee2548e71cacc97a8525d830a887b13f` · relation `b003f5220d52b0a352b2639136d17487a73af727ca32b2d4179110edf398bc0c` · run `529a567db401b23cd331a56243d61c12454bfc84ef97e0c113b966de742d2e9e`
Proposed **depends_on / a_to_b**. Persisted **suggested / ambiguous_primary**.

### Source A: Нов маршрут за преглед
Revision `46f26e32-0a54-4947-9e41-0ea9942cfbf5`
> Ноемврийското решение отменя августовския маршрут за преглед на всяка промяна през големия облачен модел. Оттук нататък локалните проверки са първи, а облачният модел се използва само за нерешени въпроси след потвърждение.

Selected claim: Облачният модел се използва само за нерешени въпроси след потвърждение.

### Source B: Граница на съгласието при облачна заявка
Revision `10e5629f-50bb-4ef7-a690-c2e34dc13dcf`
> Изборът на облачен модел в настройките не е разрешение да изпратим файлове. Преди изпълнението човекът трябва да види кой доставчик ще получи контекста и да потвърди за конкретната задача.

Selected claim: Преди изпълнението човекът трябва да потвърди за конкретната задача.

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "no_relation"
    }
  },
  "drex_confidence": {
    "self_reported": 0.42497345794429314,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "depends_on",
      "direction": "a_to_b"
    }
  },
  "S2_reading": {
    "a": {
      "role": "governed_action",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "b": {
      "role": "required_condition",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "link": "action_forbidden_without_condition",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "c094ed48b626e95e29fb249ed87a322adfdb134b00de77796a5ecae85963aee2",
    "kind": "depends_on",
    "direction": "a_to_b",
    "predicate": "uncertain",
    "applicability": "satisfied",
    "primary": "uncertain",
    "independent": {
      "outcome": "relation",
      "kind": "depends_on",
      "direction": "a_to_b"
    },
    "roles": {
      "a": "dependent_proposition",
      "b": "necessary_prerequisite",
      "contrast": "other"
    },
    "proof": {
      "source": "a",
      "a_modality": "requirement",
      "b_modality": "requirement",
      "conditions": "satisfied",
      "subject": "explicitly_linked",
      "basis": "necessary_precondition",
      "rivals": [
        {
          "kind": "derived_from",
          "reason": "unresolved",
          "a_evidence": 0,
          "b_evidence": 1
        },
        {
          "kind": "supports",
          "reason": "unresolved",
          "a_evidence": 0,
          "b_evidence": 1
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:2699114c0f592c2073304407ca269f8b85d938148057b746bf15d8308ee46549",
        "span": {
          "field": "body",
          "start_utf8": 197,
          "end_utf8": 411,
          "quote": "Оттук нататък локалните проверки са първи, а облачният модел се използва само за нерешени въпроси след потвърждение."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:c193a338acd876a25e836b69e0a4b9baff99b6a31967ab0fe881bdc568455d50",
        "span": {
          "field": "body",
          "start_utf8": 139,
          "end_utf8": 346,
          "quote": "Преди изпълнението човекът трябва да види кой доставчик ще получи контекста и да потвърди за конкретната задача."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:c193a338acd876a25e836b69e0a4b9baff99b6a31967ab0fe881bdc568455d50",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 75,
          "quote": "Граница на съгласието при облачна заявка"
        },
        "role": "context"
      }
    ],
    "reason": "ambiguous_primary",
    "reading": {
      "a": {
        "role": "governed_action",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "b": {
        "role": "required_condition",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "link": "action_forbidden_without_condition",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:2699114c0f592c2073304407ca269f8b85d938148057b746bf15d8308ee46549",
      "span": {
        "field": "body",
        "start_utf8": 197,
        "end_utf8": 411,
        "quote": "Оттук нататък локалните проверки са първи, а облачният модел се използва само за нерешени въпроси след потвърждение."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:c193a338acd876a25e836b69e0a4b9baff99b6a31967ab0fe881bdc568455d50",
      "span": {
        "field": "body",
        "start_utf8": 139,
        "end_utf8": 346,
        "quote": "Преди изпълнението човекът трябва да види кой доставчик ще получи контекста и да потвърди за конкретната задача."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:c193a338acd876a25e836b69e0a4b9baff99b6a31967ab0fe881bdc568455d50",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 75,
        "quote": "Граница на съгласието при облачна заявка"
      },
      "role": "context"
    }
  ]
}
```

### Independent cause: Legitimate ambiguity
Confirmation is explicitly necessary, but target is the obligation to confirm and not the condition being satisfied. Rivals unresolved; owner must adjudicate event-vs-rule endpoint semantics.

## P07: 26.1 ↔ 28.2
Candidate `6cb3406ff9c603f31e924c889a0f5a2e917d674c2ca68157275f4aff0ae88378` · relation `290e81debb75172f2728c52469d7c7569f1f8d8d7a8a4d030cbba6406f235586` · run `c13ba6e9efe6596264dcb7a57152c20b9bf82f202af8469ef6c4cd90f75e472b`
Proposed **supports / b_to_a**. Persisted **suggested / ambiguous_primary**.

### Source A: Proof requirement for changing build rules
Revision `9d60c4c2-b6f5-4fc3-bf9c-b0f2a5199c03`
> Before publishing an automated change to a build rule, run the affected tests in a clean checkout and attach a reproducible command. The proposal may stay in draft while the checks are unavailable.

Selected claim: run the affected tests in a clean checkout and attach a reproducible command

### Source B: Choosing the first verification template
Revision `f7bfc795-0029-451f-9030-974fe5ba5000`
> Because the clean-checkout experiment revealed local-only passes, the first review template should ask for the command, source revision, and exit status together. That decision comes from the experiment rather than a preference for longer reports.

Selected claim: The clean-checkout experiment revealed local-only passes.

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "no_relation"
    }
  },
  "drex_confidence": {
    "self_reported": 0.6808691134075538,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "b_to_a"
    }
  },
  "S2_reading": {
    "a": {
      "role": "supported_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "b": {
      "role": "observed_evidence",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "link": "observation_bears_on_separate_proposition",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "4f451411f3ad655b3e1de88fcdce794977145a0d9b1a215d455d2d913654004b",
    "kind": "supports",
    "direction": "b_to_a",
    "predicate": "satisfied",
    "applicability": "satisfied",
    "primary": "uncertain",
    "independent": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "b_to_a"
    },
    "roles": {
      "a": "supported_proposition",
      "b": "empirical_evidence",
      "contrast": "distinct_evidence_for_proposition"
    },
    "proof": {
      "source": "b",
      "a_modality": "requirement",
      "b_modality": "fact",
      "conditions": "satisfied",
      "subject": "unlinked",
      "basis": "relevant_independent_evidence",
      "rivals": [
        {
          "kind": "extends",
          "reason": "separate_proposition",
          "a_evidence": 0,
          "b_evidence": 1
        },
        {
          "kind": "depends_on",
          "reason": "can_hold_without_target",
          "a_evidence": 0,
          "b_evidence": 1
        },
        {
          "kind": "derived_from",
          "reason": "no_inference_lineage",
          "a_evidence": 0,
          "b_evidence": 1
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:59973273e15abd6d5a722b5516769b167a971b75de0cf88cb005f6080446940e",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 132,
          "quote": "Before publishing an automated change to a build rule, run the affected tests in a clean checkout and attach a reproducible command."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:2af394b378f59a097c7e1680abcee09d031939e27ace453723f65bba2ab54e76",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 65,
          "quote": "Because the clean-checkout experiment revealed local-only passes,"
        },
        "role": "premise"
      },
      {
        "claim": "cg2:2af394b378f59a097c7e1680abcee09d031939e27ace453723f65bba2ab54e76",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 40,
          "quote": "Choosing the first verification template"
        },
        "role": "context"
      }
    ],
    "reason": "ambiguous_primary",
    "reading": {
      "a": {
        "role": "supported_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "b": {
        "role": "observed_evidence",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "link": "observation_bears_on_separate_proposition",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:59973273e15abd6d5a722b5516769b167a971b75de0cf88cb005f6080446940e",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 132,
        "quote": "Before publishing an automated change to a build rule, run the affected tests in a clean checkout and attach a reproducible command."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:2af394b378f59a097c7e1680abcee09d031939e27ace453723f65bba2ab54e76",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 65,
        "quote": "Because the clean-checkout experiment revealed local-only passes,"
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:2af394b378f59a097c7e1680abcee09d031939e27ace453723f65bba2ab54e76",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 40,
        "quote": "Choosing the first verification template"
      },
      "role": "context"
    }
  ]
}
```

### Independent cause: Valid rationale; P4 subject-link failure
Local-only clean-checkout passes justify clean-checkout publication checks in source26. P4 marks subject unlinked despite matching build-check context. Candidate is defensible; source28 report may rely on source27 identity.

## P08: 28.2 ↔ 27.3
Candidate `6d4e3a711e4b1e75c1d5f39d1dcb208844bb4a8caae7375177e473588efb1b77` · relation `b91a8f219b787b751fe01a2288b1f83d2df375f3dbb27cdda28fd96b786a8122` · run `a85d66f6e7e219ef834a1247518f1a23eb8110e56154f1b5904e4efa248bf139`
Proposed **supports / a_to_b**. Persisted **suggested / semantic_interpretation_mismatch**.

### Source A: Choosing the first verification template
Revision `f7bfc795-0029-451f-9030-974fe5ba5000`
> Because the clean-checkout experiment revealed local-only passes, the first review template should ask for the command, source revision, and exit status together. That decision comes from the experiment rather than a preference for longer reports.

Selected claim: The clean-checkout experiment revealed local-only passes.

### Source B: Резултат от повторяемите проверки
Revision `ef92212a-0c41-438e-8ca5-129bb12ae844`
> Две от седем промени в правилата за компилация минаха само в работното дърво на автора. При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване.

Selected claim: Провалът при чисто копие подкрепя изискването за проверка в чист checkout преди публикуване.

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "no_relation"
    }
  },
  "drex_confidence": {
    "self_reported": 0.28046579224813417,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "a_to_b"
    }
  },
  "S2_reading": {
    "a": {
      "role": "observed_evidence",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "b": {
      "role": "supported_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0,
        1
      ]
    },
    "link": "observation_bears_on_separate_proposition",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "5e9fda0862656011c4375deee24d7f50557b6db9761b468403bd8fe55dbef603",
    "kind": "supports",
    "direction": "a_to_b",
    "predicate": "uncertain",
    "applicability": "satisfied",
    "primary": "uncertain",
    "independent": {
      "outcome": "relation",
      "kind": "extends",
      "direction": "b_to_a"
    },
    "roles": {
      "a": "base_proposition",
      "b": "refined_proposition",
      "contrast": "same_proposition_with_material_detail"
    },
    "proof": {
      "source": "b",
      "a_modality": "fact",
      "b_modality": "assertion",
      "conditions": "satisfied",
      "subject": "uncertain",
      "basis": "same_proposition_refined",
      "rivals": [
        {
          "kind": "duplicates",
          "reason": "different_commitment",
          "a_evidence": 0,
          "b_evidence": 2
        },
        {
          "kind": "derived_from",
          "reason": "no_inference_lineage",
          "a_evidence": 0,
          "b_evidence": 2
        },
        {
          "kind": "supports",
          "reason": "unresolved",
          "a_evidence": 0,
          "b_evidence": 2
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:2af394b378f59a097c7e1680abcee09d031939e27ace453723f65bba2ab54e76",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 65,
          "quote": "Because the clean-checkout experiment revealed local-only passes,"
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:2af394b378f59a097c7e1680abcee09d031939e27ace453723f65bba2ab54e76",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 40,
          "quote": "Choosing the first verification template"
        },
        "role": "context"
      },
      {
        "claim": "cg2:a2790ec94ba48d2089f0a5d404152638636724c2f0a0d7b9ab32da66290cb7e8",
        "span": {
          "field": "body",
          "start_utf8": 160,
          "end_utf8": 356,
          "quote": "При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:a2790ec94ba48d2089f0a5d404152638636724c2f0a0d7b9ab32da66290cb7e8",
        "span": {
          "field": "body",
          "start_utf8": 160,
          "end_utf8": 227,
          "quote": "При чисто копие и двете се провалиха,"
        },
        "role": "context"
      },
      {
        "claim": "cg2:a2790ec94ba48d2089f0a5d404152638636724c2f0a0d7b9ab32da66290cb7e8",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 63,
          "quote": "Резултат от повторяемите проверки"
        },
        "role": "context"
      }
    ],
    "reason": "semantic_interpretation_mismatch",
    "reading": {
      "a": {
        "role": "base_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "b": {
        "role": "refined_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0,
          1
        ]
      },
      "link": "same_proposition_refined",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:2af394b378f59a097c7e1680abcee09d031939e27ace453723f65bba2ab54e76",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 65,
        "quote": "Because the clean-checkout experiment revealed local-only passes,"
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:2af394b378f59a097c7e1680abcee09d031939e27ace453723f65bba2ab54e76",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 40,
        "quote": "Choosing the first verification template"
      },
      "role": "context"
    },
    {
      "claim": "cg2:a2790ec94ba48d2089f0a5d404152638636724c2f0a0d7b9ab32da66290cb7e8",
      "span": {
        "field": "body",
        "start_utf8": 160,
        "end_utf8": 356,
        "quote": "При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:a2790ec94ba48d2089f0a5d404152638636724c2f0a0d7b9ab32da66290cb7e8",
      "span": {
        "field": "body",
        "start_utf8": 160,
        "end_utf8": 227,
        "quote": "При чисто копие и двете се провалиха,"
      },
      "role": "context"
    },
    {
      "claim": "cg2:a2790ec94ba48d2089f0a5d404152638636724c2f0a0d7b9ab32da66290cb7e8",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 63,
        "quote": "Резултат от повторяемите проверки"
      },
      "role": "context"
    }
  ]
}
```

### Independent cause: Incorrect P4 kind / legitimate rival ambiguity
A local-only finding can support a failure-based rationale; P4 calls the rationale a refinement of the report, conflating evidence with conclusion. Source-backed owner review should prefer supports or inverse derivation, not assume extends.

## P09: 27.1 ↔ 26.2
Candidate `6fa15c72ab2c5fdc181fdf1cd32cd90679784ac2bec2c6a54328b811a14df652` · relation `58f7bc39cc3153d7bf4370f8836aa4222b1e175bf78bd368562db2af53a82475` · run `e08ee88ae9f2b5ea07399a058b2daf2183c5a201e0ab48a22928113dd1e5d5bc`
Proposed **supports / a_to_b**. Persisted **suggested / ambiguous_primary**.

### Source A: Резултат от повторяемите проверки
Revision `ef92212a-0c41-438e-8ca5-129bb12ae844`
> Две от седем промени в правилата за компилация минаха само в работното дърво на автора. При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване.

Selected claim: Две от седем промени в правилата за компилация минаха само в работното дърво на автора.

### Source B: Proof requirement for changing build rules
Revision `9d60c4c2-b6f5-4fc3-bf9c-b0f2a5199c03`
> Before publishing an automated change to a build rule, run the affected tests in a clean checkout and attach a reproducible command. The proposal may stay in draft while the checks are unavailable.

Selected claim: The proposal may stay in draft while the checks are unavailable

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "no_relation"
    }
  },
  "drex_confidence": {
    "self_reported": 0.8207634522571126,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "a_to_b"
    }
  },
  "S2_reading": {
    "a": {
      "role": "observed_evidence",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "b": {
      "role": "supported_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "link": "observation_bears_on_separate_proposition",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "a22539f09cdba5997cf092c9a23661be97872cc0da2e043feae31274dc288466",
    "kind": "supports",
    "direction": "a_to_b",
    "predicate": "satisfied",
    "applicability": "satisfied",
    "primary": "uncertain",
    "independent": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "a_to_b"
    },
    "roles": {
      "a": "empirical_evidence",
      "b": "supported_proposition",
      "contrast": "distinct_evidence_for_proposition"
    },
    "proof": {
      "source": "a",
      "a_modality": "fact",
      "b_modality": "possibility",
      "conditions": "satisfied",
      "subject": "unlinked",
      "basis": "relevant_independent_evidence",
      "rivals": [
        {
          "kind": "extends",
          "reason": "separate_proposition",
          "a_evidence": 0,
          "b_evidence": 2
        },
        {
          "kind": "depends_on",
          "reason": "can_hold_without_target",
          "a_evidence": 0,
          "b_evidence": 2
        },
        {
          "kind": "derived_from",
          "reason": "no_inference_lineage",
          "a_evidence": 0,
          "b_evidence": 2
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:b96589036c4321346f4995725f2773088f81281b9ec0194066b1f2608389b0d4",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 159,
          "quote": "Две от седем промени в правилата за компилация минаха само в работното дърво на автора."
        },
        "role": "premise"
      },
      {
        "claim": "cg2:b96589036c4321346f4995725f2773088f81281b9ec0194066b1f2608389b0d4",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 63,
          "quote": "Резултат от повторяемите проверки"
        },
        "role": "context"
      },
      {
        "claim": "cg2:989cf2603c314ff6da6c90c8cbd1e29ba77a4041b4d5ffd5223b12aa70f992c2",
        "span": {
          "field": "body",
          "start_utf8": 133,
          "end_utf8": 197,
          "quote": "The proposal may stay in draft while the checks are unavailable."
        },
        "role": "assertion"
      }
    ],
    "reason": "ambiguous_primary",
    "reading": {
      "a": {
        "role": "observed_evidence",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "b": {
        "role": "supported_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "link": "observation_bears_on_separate_proposition",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:b96589036c4321346f4995725f2773088f81281b9ec0194066b1f2608389b0d4",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 159,
        "quote": "Две от седем промени в правилата за компилация минаха само в работното дърво на автора."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:b96589036c4321346f4995725f2773088f81281b9ec0194066b1f2608389b0d4",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 63,
        "quote": "Резултат от повторяемите проверки"
      },
      "role": "context"
    },
    {
      "claim": "cg2:989cf2603c314ff6da6c90c8cbd1e29ba77a4041b4d5ffd5223b12aa70f992c2",
      "span": {
        "field": "body",
        "start_utf8": 133,
        "end_utf8": 197,
        "quote": "The proposal may stay in draft while the checks are unavailable."
      },
      "role": "assertion"
    }
  ]
}
```

### Independent cause: Legitimate ambiguity
Finding failed checks motivates a gate but does not show checks were unavailable; draft permission is a different condition. Unlinked subject/refusal is defensible.

## P10: 27.3 ↔ 28.1
Candidate `7251042eaa3c1f4dc3d89a0bc6c6259b109645413a6a4805bb81fa5048d41f28` · relation `7cc6f0b110264690bc8aa02d59ece90c555414386df2649accb16ad98f6c1ab7` · run `e08ee88ae9f2b5ea07399a058b2daf2183c5a201e0ab48a22928113dd1e5d5bc`
Proposed **supports / a_to_b**. Persisted **suggested / grounded**.

### Source A: Резултат от повторяемите проверки
Revision `ef92212a-0c41-438e-8ca5-129bb12ae844`
> Две от седем промени в правилата за компилация минаха само в работното дърво на автора. При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване.

Selected claim: Провалът при чисто копие подкрепя изискването за проверка в чист checkout преди публикуване.

### Source B: Choosing the first verification template
Revision `f7bfc795-0029-451f-9030-974fe5ba5000`
> Because the clean-checkout experiment revealed local-only passes, the first review template should ask for the command, source revision, and exit status together. That decision comes from the experiment rather than a preference for longer reports.

Selected claim: The first review template should ask for the command, source revision, and exit status together, based on the clean-checkout experiment.

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "no_relation"
    }
  },
  "drex_confidence": {
    "self_reported": 0.47533806204752277,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "a_to_b"
    }
  },
  "S2_reading": {
    "a": {
      "role": "observed_evidence",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0,
        1
      ]
    },
    "b": {
      "role": "supported_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0,
        1,
        2
      ]
    },
    "link": "observation_bears_on_separate_proposition",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "e0f804e21cd2f25629fc7d2f133e24ca5563cccebf03a44265feb98077a7652b",
    "kind": "supports",
    "direction": "a_to_b",
    "predicate": "satisfied",
    "applicability": "satisfied",
    "primary": "satisfied",
    "independent": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "a_to_b"
    },
    "roles": {
      "a": "empirical_evidence",
      "b": "supported_proposition",
      "contrast": "distinct_evidence_for_proposition"
    },
    "proof": {
      "source": "a",
      "a_modality": "assertion",
      "b_modality": "requirement",
      "conditions": "satisfied",
      "subject": "explicitly_linked",
      "basis": "relevant_independent_evidence",
      "rivals": [
        {
          "kind": "extends",
          "reason": "separate_proposition",
          "a_evidence": 0,
          "b_evidence": 3
        },
        {
          "kind": "depends_on",
          "reason": "can_hold_without_target",
          "a_evidence": 0,
          "b_evidence": 3
        },
        {
          "kind": "derived_from",
          "reason": "no_inference_lineage",
          "a_evidence": 0,
          "b_evidence": 3
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:a2790ec94ba48d2089f0a5d404152638636724c2f0a0d7b9ab32da66290cb7e8",
        "span": {
          "field": "body",
          "start_utf8": 160,
          "end_utf8": 356,
          "quote": "При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване."
        },
        "role": "premise"
      },
      {
        "claim": "cg2:a2790ec94ba48d2089f0a5d404152638636724c2f0a0d7b9ab32da66290cb7e8",
        "span": {
          "field": "body",
          "start_utf8": 160,
          "end_utf8": 227,
          "quote": "При чисто копие и двете се провалиха,"
        },
        "role": "context"
      },
      {
        "claim": "cg2:a2790ec94ba48d2089f0a5d404152638636724c2f0a0d7b9ab32da66290cb7e8",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 63,
          "quote": "Резултат от повторяемите проверки"
        },
        "role": "context"
      },
      {
        "claim": "cg2:fce8752f8c1c90411dbd13aeb52a464de501165c212af3aa7167ad42ff2fa397",
        "span": {
          "field": "body",
          "start_utf8": 66,
          "end_utf8": 162,
          "quote": "the first review template should ask for the command, source revision, and exit status together."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:fce8752f8c1c90411dbd13aeb52a464de501165c212af3aa7167ad42ff2fa397",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 65,
          "quote": "Because the clean-checkout experiment revealed local-only passes,"
        },
        "role": "context"
      },
      {
        "claim": "cg2:fce8752f8c1c90411dbd13aeb52a464de501165c212af3aa7167ad42ff2fa397",
        "span": {
          "field": "body",
          "start_utf8": 163,
          "end_utf8": 247,
          "quote": "That decision comes from the experiment rather than a preference for longer reports."
        },
        "role": "context"
      },
      {
        "claim": "cg2:fce8752f8c1c90411dbd13aeb52a464de501165c212af3aa7167ad42ff2fa397",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 40,
          "quote": "Choosing the first verification template"
        },
        "role": "context"
      }
    ],
    "reason": "grounded",
    "reading": {
      "a": {
        "role": "observed_evidence",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0,
          1
        ]
      },
      "b": {
        "role": "supported_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0,
          1,
          2
        ]
      },
      "link": "observation_bears_on_separate_proposition",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:a2790ec94ba48d2089f0a5d404152638636724c2f0a0d7b9ab32da66290cb7e8",
      "span": {
        "field": "body",
        "start_utf8": 160,
        "end_utf8": 356,
        "quote": "При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване."
      },
      "role": "premise"
    },
    {
      "claim": "cg2:a2790ec94ba48d2089f0a5d404152638636724c2f0a0d7b9ab32da66290cb7e8",
      "span": {
        "field": "body",
        "start_utf8": 160,
        "end_utf8": 227,
        "quote": "При чисто копие и двете се провалиха,"
      },
      "role": "context"
    },
    {
      "claim": "cg2:a2790ec94ba48d2089f0a5d404152638636724c2f0a0d7b9ab32da66290cb7e8",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 63,
        "quote": "Резултат от повторяемите проверки"
      },
      "role": "context"
    },
    {
      "claim": "cg2:fce8752f8c1c90411dbd13aeb52a464de501165c212af3aa7167ad42ff2fa397",
      "span": {
        "field": "body",
        "start_utf8": 66,
        "end_utf8": 162,
        "quote": "the first review template should ask for the command, source revision, and exit status together."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:fce8752f8c1c90411dbd13aeb52a464de501165c212af3aa7167ad42ff2fa397",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 65,
        "quote": "Because the clean-checkout experiment revealed local-only passes,"
      },
      "role": "context"
    },
    {
      "claim": "cg2:fce8752f8c1c90411dbd13aeb52a464de501165c212af3aa7167ad42ff2fa397",
      "span": {
        "field": "body",
        "start_utf8": 163,
        "end_utf8": 247,
        "quote": "That decision comes from the experiment rather than a preference for longer reports."
      },
      "role": "context"
    },
    {
      "claim": "cg2:fce8752f8c1c90411dbd13aeb52a464de501165c212af3aa7167ad42ff2fa397",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 40,
        "quote": "Choosing the first verification template"
      },
      "role": "context"
    }
  ]
}
```

### Independent cause: Incorrect or disputed primary kind
Source28 explicitly says the template decision comes from the experiment. Reverse derived_from is a stronger primary than empirical supports under frozen precedence. P4 grounded is contestable.

## P11: 3.1 ↔ 32.1
Candidate `865021cfefff1f86097503cad88148fe572733081eab3046de33555d4c540546` · relation `9076abe0fdfe790229416b5afe0bd480958d839349a371218981bfb727eac507` · run `28dc5fb36f5cb5e21660c603df449d077bd6f32e2a8553c1fbaf3ab189b139b9`
Proposed **depends_on / a_to_b**. Persisted **suggested / ambiguous_primary**.

### Source A: Handing a run to another worker
Revision `c7f96b87-e367-40a5-b5fd-a479e2ae10cc`
> A worker may hand a run to a replacement only after the run ledger contains a committed checkpoint. The replacement takes over from the checkpoint and writes the handoff with both worker identifiers and the last completed step.

Selected claim: A worker may hand a run to a replacement only after the run ledger contains a committed checkpoint.

### Source B: Отказ при незавършено предаване
Revision `661d02de-21d4-41be-8e11-ba7a3e081db5`
> Ако работникът загуби връзка преди запис на контролната точка, новият работник чака възстановяването на журнала. Не приемаме последното съобщение в чата за доказателство, че стъпката е приключила.

Selected claim: If the worker loses connection before the checkpoint write, the new worker waits for the journal recovery.

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "no_relation"
    }
  },
  "drex_confidence": {
    "self_reported": 0.6781371335003253,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "depends_on",
      "direction": "a_to_b"
    }
  },
  "S2_reading": {
    "a": {
      "role": "governed_action",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "b": {
      "role": "required_condition",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "link": "action_forbidden_without_condition",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "883844c93faaf742221c67a4e523dae625e3f4f8ad696145ddc5779e3b8f49cc",
    "kind": "depends_on",
    "direction": "a_to_b",
    "predicate": "uncertain",
    "applicability": "satisfied",
    "primary": "uncertain",
    "independent": {
      "outcome": "relation",
      "kind": "depends_on",
      "direction": "a_to_b"
    },
    "roles": {
      "a": "dependent_proposition",
      "b": "necessary_prerequisite",
      "contrast": "other"
    },
    "proof": {
      "source": "a",
      "a_modality": "possibility",
      "b_modality": "requirement",
      "conditions": "satisfied",
      "subject": "uncertain",
      "basis": "necessary_precondition",
      "rivals": [
        {
          "kind": "derived_from",
          "reason": "unresolved",
          "a_evidence": 0,
          "b_evidence": 1
        },
        {
          "kind": "supports",
          "reason": "unresolved",
          "a_evidence": 0,
          "b_evidence": 1
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:f69d9638bbacbd7ae5dbae6a8e8ffe4519ae37cd8e50fbfd424012853fb2591f",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 99,
          "quote": "A worker may hand a run to a replacement only after the run ledger contains a committed checkpoint."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:021a61c2629c5e66b76beec0d1798c51928b20d3896beb09fab9f143a4aec967",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 208,
          "quote": "Ако работникът загуби връзка преди запис на контролната точка, новият работник чака възстановяването на журнала."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:021a61c2629c5e66b76beec0d1798c51928b20d3896beb09fab9f143a4aec967",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 59,
          "quote": "Отказ при незавършено предаване"
        },
        "role": "context"
      }
    ],
    "reason": "ambiguous_primary",
    "reading": {
      "a": {
        "role": "governed_action",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "b": {
        "role": "required_condition",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "link": "action_forbidden_without_condition",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:f69d9638bbacbd7ae5dbae6a8e8ffe4519ae37cd8e50fbfd424012853fb2591f",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 99,
        "quote": "A worker may hand a run to a replacement only after the run ledger contains a committed checkpoint."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:021a61c2629c5e66b76beec0d1798c51928b20d3896beb09fab9f143a4aec967",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 208,
        "quote": "Ако работникът загуби връзка преди запис на контролната точка, новият работник чака възстановяването на журнала."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:021a61c2629c5e66b76beec0d1798c51928b20d3896beb09fab9f143a4aec967",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 59,
        "quote": "Отказ при незавършено предаване"
      },
      "role": "context"
    }
  ]
}
```

### Independent cause: Incorrect dependency endpoint
Handoff needs committed checkpoint, not necessarily a worker waiting for journal recovery. The latter applies only on pre-checkpoint connection loss. Scope/necessity unresolved legitimately.

## P12: 21.1 ↔ 25.1
Candidate `8894c4e30a42f9f8ebb100fdbc01738819038181e7bd022bb84cf87718b270a1` · relation `f6673299ebb1bcabefda3fa5521987f641e10337a82bdd0e30a23c7ff29e0313` · run `8d534ed80f638c43be478fcf092b46fd2a1c485f70669d59094d53281e4865af`
Proposed **supports / b_to_a**. Persisted **suggested / semantic_interpretation_mismatch**.

### Source A: Source boundaries for agent tools
Revision `81b17e85-cd0c-4101-b4ba-8064a89b8f3d`
> An agent may read a source only while the project still owns it and the workspace permission remains active. Cached search results do not carry permission forward after a document is moved or access is revoked.

Selected claim: An agent may read a source only while the project still owns it and the workspace permission remains active.

### Source B: Isolation test with a moved source
Revision `c64aef0c-6322-427b-a6cc-6417838c1820`
> During a paired-workspace test, the agent refused an old citation after the file moved out of the original workspace. The run kept its earlier trace, and the owner could still inspect why the original tool request was denied.

Selected claim: The agent refused an old citation after the file moved out of the original workspace.

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "b_to_a"
    }
  },
  "drex_confidence": {
    "self_reported": 0.9376241767615312,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "b_to_a"
    }
  },
  "S2_reading": {
    "a": {
      "role": "supported_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "b": {
      "role": "observed_evidence",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "link": "observation_bears_on_separate_proposition",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "c417fd346956dc41bf78e1a9feff0a39d33757a220a9cc25282414c7451ce5cf",
    "kind": "supports",
    "direction": "b_to_a",
    "predicate": "uncertain",
    "applicability": "satisfied",
    "primary": "uncertain",
    "independent": {
      "outcome": "relation",
      "kind": "depends_on",
      "direction": "a_to_b"
    },
    "roles": {
      "a": "dependent_proposition",
      "b": "necessary_prerequisite",
      "contrast": "other"
    },
    "proof": {
      "source": "a",
      "a_modality": "possibility",
      "b_modality": "fact",
      "conditions": "satisfied",
      "subject": "uncertain",
      "basis": "necessary_precondition",
      "rivals": [
        {
          "kind": "derived_from",
          "reason": "unresolved",
          "a_evidence": 0,
          "b_evidence": 1
        },
        {
          "kind": "supports",
          "reason": "unresolved",
          "a_evidence": 0,
          "b_evidence": 1
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:e0dd156a30b43eb05aa6829649873506ef62d0ca68c1be9ad546e40aae6aa7ae",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 108,
          "quote": "An agent may read a source only while the project still owns it and the workspace permission remains active."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:031525ed79407e300148c804fbccf2bb32a5706c53282c14e849bcf2db3b32ab",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 117,
          "quote": "During a paired-workspace test, the agent refused an old citation after the file moved out of the original workspace."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:031525ed79407e300148c804fbccf2bb32a5706c53282c14e849bcf2db3b32ab",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 34,
          "quote": "Isolation test with a moved source"
        },
        "role": "context"
      }
    ],
    "reason": "semantic_interpretation_mismatch",
    "reading": {
      "a": {
        "role": "governed_action",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "b": {
        "role": "required_condition",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "link": "action_forbidden_without_condition",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:e0dd156a30b43eb05aa6829649873506ef62d0ca68c1be9ad546e40aae6aa7ae",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 108,
        "quote": "An agent may read a source only while the project still owns it and the workspace permission remains active."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:031525ed79407e300148c804fbccf2bb32a5706c53282c14e849bcf2db3b32ab",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 117,
        "quote": "During a paired-workspace test, the agent refused an old citation after the file moved out of the original workspace."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:031525ed79407e300148c804fbccf2bb32a5706c53282c14e849bcf2db3b32ab",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 34,
        "quote": "Isolation test with a moved source"
      },
      "role": "context"
    }
  ]
}
```

### Independent cause: Valid supports; P4 role/direction error
Moved-source refusal supplies evidence for ownership-bound access. P4 instead makes the normative read permission depend on the test refusal. Test event is not the necessary condition; native mismatch correctly contains model error.

## P13: 2.3 ↔ 1.2
Candidate `89868d7d4413a046d0931757cd9db159ada0b121814510b122d6b77d161cbcd0` · relation `4e673f375b0772b9da7ae34e4d5fc1131bfd6ea1782a907ed70feb7e70b46276` · run `6a64bd95c43bd454afa6f5b5490b814320ce414974841867ca211b8debf372f1`
Proposed **extends / b_to_a**. Persisted **suggested / ambiguous_primary**.

### Source A: Един отговорник за изпълнението
Revision `3211b980-b58d-4a0d-8cca-4aa3986dbfed`
> За всеки активен работен процес контролният слой определя само един отговорник. Преходите се записват в устойчив журнал, за да се вижда кой агент е водил изпълнението при спиране или грешка.

Selected claim: Transitions are recorded in a durable journal so that it is visible which agent led the execution on stop or error.

### Source B: Run ledger ownership
Revision `d7fc459f-0db1-40c5-8f20-869360c230a1`
> The control plane should assign one owner to each active workflow. The owner records transitions in a durable run ledger so a human can tell which agent was responsible when a run paused or failed.

Selected claim: The owner records transitions in a durable run ledger so a human can tell which agent was responsible when a run paused or failed.

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "duplicates",
      "direction": "symmetric"
    }
  },
  "drex_confidence": {
    "self_reported": 0.8256699161077004,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "extends",
      "direction": "b_to_a"
    }
  },
  "S2_reading": {
    "a": {
      "role": "base_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "b": {
      "role": "refined_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "link": "same_proposition_refined",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "354f088cc42e2d18feeed5d5e8e5a293aa9e67ac1561e7878c54d2cf3892ddd4",
    "kind": "extends",
    "direction": "b_to_a",
    "predicate": "uncertain",
    "applicability": "satisfied",
    "primary": "uncertain",
    "independent": {
      "outcome": "relation",
      "kind": "extends",
      "direction": "b_to_a"
    },
    "roles": {
      "a": "base_proposition",
      "b": "refined_proposition",
      "contrast": "same_proposition_with_material_detail"
    },
    "proof": {
      "source": "b",
      "a_modality": "requirement",
      "b_modality": "assertion",
      "conditions": "satisfied",
      "subject": "same_referent",
      "basis": "same_proposition_refined",
      "rivals": [
        {
          "kind": "duplicates",
          "reason": "different_commitment",
          "a_evidence": 0,
          "b_evidence": 1
        },
        {
          "kind": "derived_from",
          "reason": "no_inference_lineage",
          "a_evidence": 0,
          "b_evidence": 1
        },
        {
          "kind": "supports",
          "reason": "no_independent_justification",
          "a_evidence": 0,
          "b_evidence": 1
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:8fd020d0da4db7cbdac4471d991fd0fd6475813c381eab30914ea905d4ab9497",
        "span": {
          "field": "body",
          "start_utf8": 148,
          "end_utf8": 348,
          "quote": "Преходите се записват в устойчив журнал, за да се вижда кой агент е водил изпълнението при спиране или грешка."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:5637913fa0b4db0ed17d29426a7f4a0ff4515448394b8c3cdec7cd9fe1789f3c",
        "span": {
          "field": "body",
          "start_utf8": 67,
          "end_utf8": 197,
          "quote": "The owner records transitions in a durable run ledger so a human can tell which agent was responsible when a run paused or failed."
        },
        "role": "assertion"
      }
    ],
    "reason": "ambiguous_primary",
    "reading": {
      "a": {
        "role": "base_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "b": {
        "role": "refined_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "link": "same_proposition_refined",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:8fd020d0da4db7cbdac4471d991fd0fd6475813c381eab30914ea905d4ab9497",
      "span": {
        "field": "body",
        "start_utf8": 148,
        "end_utf8": 348,
        "quote": "Преходите се записват в устойчив журнал, за да се вижда кой агент е водил изпълнението при спиране или грешка."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:5637913fa0b4db0ed17d29426a7f4a0ff4515448394b8c3cdec7cd9fe1789f3c",
      "span": {
        "field": "body",
        "start_utf8": 67,
        "end_utf8": 197,
        "quote": "The owner records transitions in a durable run ledger so a human can tell which agent was responsible when a run paused or failed."
      },
      "role": "assertion"
    }
  ]
}
```

### Independent cause: Legitimate equivalence/refinement ambiguity plus deterministic gate
Owner records transitions adds an explicit actor to a passive journal statement. Source meanings are near equivalents; P4 agrees extends but predicate-prefix/modality checks fail. Do not declare a new edge without owner deciding duplicates vs extends.

## P14: 9.2 ↔ 7.1
Candidate `93ef7821270a53ab17fc9f885c46667fa7e34ff078764ca840947023e6b14b91` · relation `5d068d89555f83baeac76921ac5f9a9f9ea56f6b972537a989fef959ffcab611` · run `11ee578997d3174ecf0a952b0f337b6c1ad404a223d031f43bbaf34cd0ae45f1`
Proposed **duplicates / symmetric**. Persisted **suggested / ambiguous_primary**.

### Source A: Кога да пазим стара връзка
Revision `f5899569-7815-49d1-9e04-33705a9da333`
> При редакция на документ старата връзка остава в историята с цитата от тогавашната ревизия. Текущият изглед показва връзката едва след проверка спрямо новия текст, дори заглавието да е същото.

Selected claim: Текущият изглед показва връзката едва след проверка спрямо новия текст, дори заглавието да е същото.

### Source B: Памет без валиден източник
Revision `d5f8d940-2467-40a7-b544-6649d5f941a8`
> Записът в екипната памет, който не сочи към точна ревизия в същото работно пространство, няма да се използва автоматично. Можем да го оставим в бележките за ръчен преглед, докато намерим оригиналния източник.

Selected claim: Записът в екипната памет, който не сочи към точна ревизия в същото работно пространство, няма да се използва автоматично.

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "no_relation"
    }
  },
  "drex_confidence": {
    "self_reported": 0.9052729953779508,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "duplicates",
      "direction": "symmetric"
    }
  },
  "S2_reading": {
    "a": {
      "role": "equivalent_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "b": {
      "role": "equivalent_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "link": "equivalent_commitments",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "02ea095b54b5ea4d136e35fa9dec811280b59c8c151812b3e19dd66cc568b172",
    "kind": "duplicates",
    "direction": "symmetric",
    "predicate": "uncertain",
    "applicability": "satisfied",
    "primary": "uncertain",
    "independent": {
      "outcome": "relation",
      "kind": "duplicates",
      "direction": "symmetric"
    },
    "roles": {
      "a": "equivalent_proposition",
      "b": "equivalent_proposition",
      "contrast": "other"
    },
    "proof": {
      "source": null,
      "a_modality": "fact",
      "b_modality": "assertion",
      "conditions": "satisfied",
      "subject": "unlinked",
      "basis": "equivalent_commitments",
      "rivals": [
        {
          "kind": "extends",
          "reason": "unresolved",
          "a_evidence": 0,
          "b_evidence": 1
        },
        {
          "kind": "supports",
          "reason": "unresolved",
          "a_evidence": 0,
          "b_evidence": 1
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:d4551afad91d1a6e7e57b40908564e61ecd3cd67525813ecd943ea2ae028cb60",
        "span": {
          "field": "body",
          "start_utf8": 169,
          "end_utf8": 353,
          "quote": "Текущият изглед показва връзката едва след проверка спрямо новия текст, дори заглавието да е същото."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:1d6a99295bfadee5e65ae7f56014b7251ac9dc9ed90734f7647ee550ae198b72",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 221,
          "quote": "Записът в екипната памет, който не сочи към точна ревизия в същото работно пространство, няма да се използва автоматично."
        },
        "role": "assertion"
      }
    ],
    "reason": "ambiguous_primary",
    "reading": {
      "a": {
        "role": "equivalent_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "b": {
        "role": "equivalent_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "link": "equivalent_commitments",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:d4551afad91d1a6e7e57b40908564e61ecd3cd67525813ecd943ea2ae028cb60",
      "span": {
        "field": "body",
        "start_utf8": 169,
        "end_utf8": 353,
        "quote": "Текущият изглед показва връзката едва след проверка спрямо новия текст, дори заглавието да е същото."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:1d6a99295bfadee5e65ae7f56014b7251ac9dc9ed90734f7647ee550ae198b72",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 221,
        "quote": "Записът в екипната памет, който не сочи към точна ревизия в същото работно пространство, няма да се използва автоматично."
      },
      "role": "assertion"
    }
  ]
}
```

### Independent cause: Genuinely false equivalence
Graph current-view revalidation and memory-entry provenance constrain different objects and operations. Both readings overgeneralize thematic revision validity. Unlinked subject is appropriate.

## P15: 27.2 ↔ 26.2
Candidate `9b036ad53b60d04414d57f0b0d2166c8f0a3fe2410a55a6e74c7e2aa133a7156` · relation `553a95e9bbd6d0733164dfc3150a2a0cd6c6b093faaeaa23d2d179877ee71a40` · run `e08ee88ae9f2b5ea07399a058b2daf2183c5a201e0ab48a22928113dd1e5d5bc`
Proposed **supports / a_to_b**. Persisted **suggested / ambiguous_primary**.

### Source A: Резултат от повторяемите проверки
Revision `ef92212a-0c41-438e-8ca5-129bb12ae844`
> Две от седем промени в правилата за компилация минаха само в работното дърво на автора. При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване.

Selected claim: И двете се провалиха при чисто копие.

### Source B: Proof requirement for changing build rules
Revision `9d60c4c2-b6f5-4fc3-bf9c-b0f2a5199c03`
> Before publishing an automated change to a build rule, run the affected tests in a clean checkout and attach a reproducible command. The proposal may stay in draft while the checks are unavailable.

Selected claim: The proposal may stay in draft while the checks are unavailable

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "no_relation"
    }
  },
  "drex_confidence": {
    "self_reported": 0.8107527174407619,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "a_to_b"
    }
  },
  "S2_reading": {
    "a": {
      "role": "observed_evidence",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "b": {
      "role": "supported_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "link": "observation_bears_on_separate_proposition",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "dadbd62172859a5d5127d7669eb301d8c7eaa72bf0c3b8349f5163bf708e31bf",
    "kind": "supports",
    "direction": "a_to_b",
    "predicate": "uncertain",
    "applicability": "satisfied",
    "primary": "uncertain",
    "independent": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "a_to_b"
    },
    "roles": {
      "a": "empirical_evidence",
      "b": "supported_proposition",
      "contrast": "distinct_evidence_for_proposition"
    },
    "proof": {
      "source": "a",
      "a_modality": "fact",
      "b_modality": "possibility",
      "conditions": "satisfied",
      "subject": "unlinked",
      "basis": "relevant_independent_evidence",
      "rivals": [
        {
          "kind": "extends",
          "reason": "separate_proposition",
          "a_evidence": 0,
          "b_evidence": 2
        },
        {
          "kind": "depends_on",
          "reason": "can_hold_without_target",
          "a_evidence": 0,
          "b_evidence": 2
        },
        {
          "kind": "derived_from",
          "reason": "no_inference_lineage",
          "a_evidence": 0,
          "b_evidence": 2
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:4fe08ebe7c3ca934ef8e80226c0e16101c4618efaf568de308e647530d4a260b",
        "span": {
          "field": "body",
          "start_utf8": 160,
          "end_utf8": 356,
          "quote": "При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване."
        },
        "role": "premise"
      },
      {
        "claim": "cg2:4fe08ebe7c3ca934ef8e80226c0e16101c4618efaf568de308e647530d4a260b",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 63,
          "quote": "Резултат от повторяемите проверки"
        },
        "role": "context"
      },
      {
        "claim": "cg2:989cf2603c314ff6da6c90c8cbd1e29ba77a4041b4d5ffd5223b12aa70f992c2",
        "span": {
          "field": "body",
          "start_utf8": 133,
          "end_utf8": 197,
          "quote": "The proposal may stay in draft while the checks are unavailable."
        },
        "role": "assertion"
      }
    ],
    "reason": "ambiguous_primary",
    "reading": {
      "a": {
        "role": "observed_evidence",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "b": {
        "role": "supported_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "link": "observation_bears_on_separate_proposition",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:4fe08ebe7c3ca934ef8e80226c0e16101c4618efaf568de308e647530d4a260b",
      "span": {
        "field": "body",
        "start_utf8": 160,
        "end_utf8": 356,
        "quote": "При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:4fe08ebe7c3ca934ef8e80226c0e16101c4618efaf568de308e647530d4a260b",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 63,
        "quote": "Резултат от повторяемите проверки"
      },
      "role": "context"
    },
    {
      "claim": "cg2:989cf2603c314ff6da6c90c8cbd1e29ba77a4041b4d5ffd5223b12aa70f992c2",
      "span": {
        "field": "body",
        "start_utf8": 133,
        "end_utf8": 197,
        "quote": "The proposal may stay in draft while the checks are unavailable."
      },
      "role": "assertion"
    }
  ]
}
```

### Independent cause: Legitimate ambiguity
Clean-checkout failure is observed, but unavailable checks are a different condition. Neither source explicitly justifies keeping a draft under unavailability.

## P16: 27.1 ↔ 28.2
Candidate `a10562c4657d5cc6291266a6563a4bed39ff17635e268af0e2c77242bf19e070` · relation `644eeb09a2c6bde8122c40b8cb4a016bc5f040a15099dec4701b7152e9d523cc` · run `e08ee88ae9f2b5ea07399a058b2daf2183c5a201e0ab48a22928113dd1e5d5bc`
Proposed **extends / a_to_b**. Persisted **suggested / ambiguous_primary**.

### Source A: Резултат от повторяемите проверки
Revision `ef92212a-0c41-438e-8ca5-129bb12ae844`
> Две от седем промени в правилата за компилация минаха само в работното дърво на автора. При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване.

Selected claim: Две от седем промени в правилата за компилация минаха само в работното дърво на автора.

### Source B: Choosing the first verification template
Revision `f7bfc795-0029-451f-9030-974fe5ba5000`
> Because the clean-checkout experiment revealed local-only passes, the first review template should ask for the command, source revision, and exit status together. That decision comes from the experiment rather than a preference for longer reports.

Selected claim: The clean-checkout experiment revealed local-only passes.

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "a_to_b"
    }
  },
  "drex_confidence": {
    "self_reported": 0.24746619306670506,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "extends",
      "direction": "a_to_b"
    }
  },
  "S2_reading": {
    "a": {
      "role": "refined_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "b": {
      "role": "base_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "link": "same_proposition_refined",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "7cf4db7da32c6573cf60dc67ac35d2d0fe1e94c443c65c8fda421f1599bb6ff1",
    "kind": "extends",
    "direction": "a_to_b",
    "predicate": "satisfied",
    "applicability": "satisfied",
    "primary": "uncertain",
    "independent": {
      "outcome": "relation",
      "kind": "extends",
      "direction": "a_to_b"
    },
    "roles": {
      "a": "refined_proposition",
      "b": "base_proposition",
      "contrast": "same_proposition_with_material_detail"
    },
    "proof": {
      "source": "a",
      "a_modality": "fact",
      "b_modality": "fact",
      "conditions": "satisfied",
      "subject": "same_referent",
      "basis": "same_proposition_refined",
      "rivals": [
        {
          "kind": "duplicates",
          "reason": "different_commitment",
          "a_evidence": 0,
          "b_evidence": 2
        },
        {
          "kind": "derived_from",
          "reason": "no_inference_lineage",
          "a_evidence": 0,
          "b_evidence": 2
        },
        {
          "kind": "supports",
          "reason": "no_independent_justification",
          "a_evidence": 0,
          "b_evidence": 2
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:b96589036c4321346f4995725f2773088f81281b9ec0194066b1f2608389b0d4",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 159,
          "quote": "Две от седем промени в правилата за компилация минаха само в работното дърво на автора."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:b96589036c4321346f4995725f2773088f81281b9ec0194066b1f2608389b0d4",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 63,
          "quote": "Резултат от повторяемите проверки"
        },
        "role": "context"
      },
      {
        "claim": "cg2:2af394b378f59a097c7e1680abcee09d031939e27ace453723f65bba2ab54e76",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 65,
          "quote": "Because the clean-checkout experiment revealed local-only passes,"
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:2af394b378f59a097c7e1680abcee09d031939e27ace453723f65bba2ab54e76",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 40,
          "quote": "Choosing the first verification template"
        },
        "role": "context"
      }
    ],
    "reason": "ambiguous_primary",
    "reading": {
      "a": {
        "role": "refined_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "b": {
        "role": "base_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "link": "same_proposition_refined",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:b96589036c4321346f4995725f2773088f81281b9ec0194066b1f2608389b0d4",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 159,
        "quote": "Две от седем промени в правилата за компилация минаха само в работното дърво на автора."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:b96589036c4321346f4995725f2773088f81281b9ec0194066b1f2608389b0d4",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 63,
        "quote": "Резултат от повторяемите проверки"
      },
      "role": "context"
    },
    {
      "claim": "cg2:2af394b378f59a097c7e1680abcee09d031939e27ace453723f65bba2ab54e76",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 65,
        "quote": "Because the clean-checkout experiment revealed local-only passes,"
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:2af394b378f59a097c7e1680abcee09d031939e27ace453723f65bba2ab54e76",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 40,
        "quote": "Choosing the first verification template"
      },
      "role": "context"
    }
  ]
}
```

### Independent cause: Valid refinement; native lexical compatibility limitation
Two of seven author-tree-only passes refines the same clean-checkout experiment report. P4 predicate is satisfied with same referent and excluded rivals, but English vs Bulgarian predicate prefix veto prevents grounding. This is a known conservative policy limitation, not invalid quotation.

## P17: 12.1 ↔ 11.1
Candidate `a12feaf6385783fe53bba3da10df6651ab0663ef1c58ca13b1cd43a5d251ec85` · relation `1532841b8a8e8b6162474cf4c6f64c590d6c51df2d0d58170c704c962d28338b` · run `6ab60e6ae79a84d4206875b30f1186af5bfc12b86588303fda06476e6597627d`
Proposed **depends_on / a_to_b**. Persisted **suggested / ambiguous_primary**.

### Source A: Студен старт на демонстрацията
Revision `80bbdf09-8890-4ca2-92db-8ea3c4cb951a`
> В базовия демонстрационен профил на служебния лаптоп записаният проект не трябва да се отваря, докато не мине онлайн проверка на сесията. Това важи и ако бележките вече са кеширани.

Selected claim: В базовия демонстрационен профил записаният проект не трябва да се отваря, докато не мине онлайн проверка на сесията.

### Source B: Offline demo baseline
Revision `f18fb934-fa49-4bf6-b94a-e74d0d7cc16a`
> The onboarding demo must open a saved workspace, browse cached notes, and queue a new capture without internet access. This baseline applies to the default demo profile on the company laptop.

Selected claim: The onboarding demo must open a saved workspace without internet access, for the default demo profile on the company laptop.

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "contradicts",
      "direction": "symmetric"
    }
  },
  "drex_confidence": {
    "self_reported": 0.36630756696392774,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "depends_on",
      "direction": "a_to_b"
    }
  },
  "S2_reading": {
    "a": {
      "role": "governed_action",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "b": {
      "role": "required_condition",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "link": "action_forbidden_without_condition",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "9c61504c3f0d7efdd53d1b5977cf187cb578ee939d795b24d4b5e7760c8c0766",
    "kind": "depends_on",
    "direction": "a_to_b",
    "predicate": "uncertain",
    "applicability": "satisfied",
    "primary": "uncertain",
    "independent": {
      "outcome": "relation",
      "kind": "depends_on",
      "direction": "a_to_b"
    },
    "roles": {
      "a": "dependent_proposition",
      "b": "necessary_prerequisite",
      "contrast": "other"
    },
    "proof": {
      "source": "a",
      "a_modality": "prohibition",
      "b_modality": "requirement",
      "conditions": "satisfied",
      "subject": "same_referent",
      "basis": "necessary_precondition",
      "rivals": [
        {
          "kind": "derived_from",
          "reason": "unresolved",
          "a_evidence": 0,
          "b_evidence": 2
        },
        {
          "kind": "supports",
          "reason": "unresolved",
          "a_evidence": 0,
          "b_evidence": 2
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:bc9c7dbf8266f2041269f92b23c67fa4d63e75d0e6eb81adbdf741beea14463e",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 252,
          "quote": "В базовия демонстрационен профил на служебния лаптоп записаният проект не трябва да се отваря, докато не мине онлайн проверка на сесията."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:bc9c7dbf8266f2041269f92b23c67fa4d63e75d0e6eb81adbdf741beea14463e",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 57,
          "quote": "Студен старт на демонстрацията"
        },
        "role": "context"
      },
      {
        "claim": "cg2:426ca9c82c7c3a99212f4de5158bda201be16150b89082a404dd8570a14b4cdb",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 118,
          "quote": "The onboarding demo must open a saved workspace, browse cached notes, and queue a new capture without internet access."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:426ca9c82c7c3a99212f4de5158bda201be16150b89082a404dd8570a14b4cdb",
        "span": {
          "field": "body",
          "start_utf8": 119,
          "end_utf8": 191,
          "quote": "This baseline applies to the default demo profile on the company laptop."
        },
        "role": "context"
      }
    ],
    "reason": "ambiguous_primary",
    "reading": {
      "a": {
        "role": "governed_action",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "b": {
        "role": "required_condition",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "link": "action_forbidden_without_condition",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:bc9c7dbf8266f2041269f92b23c67fa4d63e75d0e6eb81adbdf741beea14463e",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 252,
        "quote": "В базовия демонстрационен профил на служебния лаптоп записаният проект не трябва да се отваря, докато не мине онлайн проверка на сесията."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:bc9c7dbf8266f2041269f92b23c67fa4d63e75d0e6eb81adbdf741beea14463e",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 57,
        "quote": "Студен старт на демонстрацията"
      },
      "role": "context"
    },
    {
      "claim": "cg2:426ca9c82c7c3a99212f4de5158bda201be16150b89082a404dd8570a14b4cdb",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 118,
        "quote": "The onboarding demo must open a saved workspace, browse cached notes, and queue a new capture without internet access."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:426ca9c82c7c3a99212f4de5158bda201be16150b89082a404dd8570a14b4cdb",
      "span": {
        "field": "body",
        "start_utf8": 119,
        "end_utf8": 191,
        "quote": "This baseline applies to the default demo profile on the company laptop."
      },
      "role": "context"
    }
  ]
}
```

### Independent cause: Incorrect relation kind / endpoint necessity
Cold-start online-check prohibition conflicts with offline demo baseline if interpreted as same unauthenticated setting; offline opening is not the prerequisite for prohibiting it. Drex contradiction is defensible; owner should settle prior-authentication scope.

## P18: 2.2 ↔ 1.1
Candidate `a49187927d968dec3120409c851c65d2a952bda8a717cb36b61e71a68fd3cc52` · relation `dcbf452dd3c35fec75e0e2240021ddaca0cd02343e03d6a628ea34aac044ed35` · run `6a64bd95c43bd454afa6f5b5490b814320ce414974841867ca211b8debf372f1`
Proposed **extends / a_to_b**. Persisted **suggested / semantic_interpretation_mismatch**.

### Source A: Един отговорник за изпълнението
Revision `3211b980-b58d-4a0d-8cca-4aa3986dbfed`
> За всеки активен работен процес контролният слой определя само един отговорник. Преходите се записват в устойчив журнал, за да се вижда кой агент е водил изпълнението при спиране или грешка.

Selected claim: For each active workflow the control layer determines only one owner.

### Source B: Run ledger ownership
Revision `d7fc459f-0db1-40c5-8f20-869360c230a1`
> The control plane should assign one owner to each active workflow. The owner records transitions in a durable run ledger so a human can tell which agent was responsible when a run paused or failed.

Selected claim: The control plane should assign one owner to each active workflow.

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "duplicates",
      "direction": "symmetric"
    }
  },
  "drex_confidence": {
    "self_reported": 0.9702772034966423,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "extends",
      "direction": "a_to_b"
    }
  },
  "S2_reading": {
    "a": {
      "role": "refined_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "b": {
      "role": "base_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "link": "same_proposition_refined",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "c3f563d6a81bd27726742698170395e8e7522d25c43b09ed6f885dff7c4e73d1",
    "kind": "extends",
    "direction": "a_to_b",
    "predicate": "uncertain",
    "applicability": "satisfied",
    "primary": "uncertain",
    "independent": {
      "outcome": "relation",
      "kind": "duplicates",
      "direction": "symmetric"
    },
    "roles": {
      "a": "equivalent_proposition",
      "b": "equivalent_proposition",
      "contrast": "other"
    },
    "proof": {
      "source": null,
      "a_modality": "requirement",
      "b_modality": "requirement",
      "conditions": "satisfied",
      "subject": "same_referent",
      "basis": "equivalent_commitments",
      "rivals": [
        {
          "kind": "extends",
          "reason": "unresolved",
          "a_evidence": 0,
          "b_evidence": 1
        },
        {
          "kind": "supports",
          "reason": "unresolved",
          "a_evidence": 0,
          "b_evidence": 1
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:4db8054ba3f175a67a8519b26fcfb2c2237ccf99782792b086fe759cb738e0e3",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 147,
          "quote": "За всеки активен работен процес контролният слой определя само един отговорник."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:928dc794f256271eb3312a82cea28ffae5316ace607b0bffe01346ae4c7efd86",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 66,
          "quote": "The control plane should assign one owner to each active workflow."
        },
        "role": "assertion"
      }
    ],
    "reason": "semantic_interpretation_mismatch",
    "reading": {
      "a": {
        "role": "equivalent_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "b": {
        "role": "equivalent_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "link": "equivalent_commitments",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:4db8054ba3f175a67a8519b26fcfb2c2237ccf99782792b086fe759cb738e0e3",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 147,
        "quote": "За всеки активен работен процес контролният слой определя само един отговорник."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:928dc794f256271eb3312a82cea28ffae5316ace607b0bffe01346ae4c7efd86",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 66,
        "quote": "The control plane should assign one owner to each active workflow."
      },
      "role": "assertion"
    }
  ]
}
```

### Independent cause: Incorrect S2 primary kind
One owner per active workflow is a strong bilingual duplicate. S2 extends changes primary; blinded P4 reads duplicates. Different modality metadata and only-one emphasis need source adjudication, but not a new dependency.

## P19: 27.1 ↔ 28.1
Candidate `a4c06e83b56c55c8098e1058699aa7f15b4344b35b2952cae5662042b730ac8a` · relation `84a1de6bc400cb57954b77fc5e6475b06d756628cf98fbc7e5c79208296f390a` · run `e08ee88ae9f2b5ea07399a058b2daf2183c5a201e0ab48a22928113dd1e5d5bc`
Proposed **derived_from / b_to_a**. Persisted **deferred / invalid_citation**.

### Source A: Резултат от повторяемите проверки
Revision `ef92212a-0c41-438e-8ca5-129bb12ae844`
> Две от седем промени в правилата за компилация минаха само в работното дърво на автора. При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване.

Selected claim: Две от седем промени в правилата за компилация минаха само в работното дърво на автора.

### Source B: Choosing the first verification template
Revision `f7bfc795-0029-451f-9030-974fe5ba5000`
> Because the clean-checkout experiment revealed local-only passes, the first review template should ask for the command, source revision, and exit status together. That decision comes from the experiment rather than a preference for longer reports.

Selected claim: The first review template should ask for the command, source revision, and exit status together, based on the clean-checkout experiment.

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "a_to_b"
    }
  },
  "drex_confidence": {
    "self_reported": 0.35475151056308935,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "derived_from",
      "direction": "b_to_a"
    }
  },
  "S2_reading": {
    "a": {
      "role": "originating_premise",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "b": {
      "role": "inferred_conclusion",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0,
        1,
        2
      ]
    },
    "link": "explicit_inference",
    "scope": "applicable"
  },
  "P4_native_assessment": null,
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:b96589036c4321346f4995725f2773088f81281b9ec0194066b1f2608389b0d4",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 159,
        "quote": "Две от седем промени в правилата за компилация минаха само в работното дърво на автора."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:b96589036c4321346f4995725f2773088f81281b9ec0194066b1f2608389b0d4",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 63,
        "quote": "Резултат от повторяемите проверки"
      },
      "role": "context"
    },
    {
      "claim": "cg2:fce8752f8c1c90411dbd13aeb52a464de501165c212af3aa7167ad42ff2fa397",
      "span": {
        "field": "body",
        "start_utf8": 66,
        "end_utf8": 162,
        "quote": "the first review template should ask for the command, source revision, and exit status together."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:fce8752f8c1c90411dbd13aeb52a464de501165c212af3aa7167ad42ff2fa397",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 65,
        "quote": "Because the clean-checkout experiment revealed local-only passes,"
      },
      "role": "context"
    },
    {
      "claim": "cg2:fce8752f8c1c90411dbd13aeb52a464de501165c212af3aa7167ad42ff2fa397",
      "span": {
        "field": "body",
        "start_utf8": 163,
        "end_utf8": 247,
        "quote": "That decision comes from the experiment rather than a preference for longer reports."
      },
      "role": "context"
    },
    {
      "claim": "cg2:fce8752f8c1c90411dbd13aeb52a464de501165c212af3aa7167ad42ff2fa397",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 40,
        "quote": "Choosing the first verification template"
      },
      "role": "context"
    }
  ]
}
```

### Independent cause: Valid lineage; P4 citation-contract failure with missing raw evidence
Template explicitly formed from experiment. Native invalid_citation correctly fails closed. Discarded response is not retained, so exact bad index/span and model-vs-adapter blame are unknowable without a separately authorized reproduction.

## P20: 21.2 ↔ 25.1
Candidate `ade3ea4021dca3a594dda713912468577aea4d1d0dcc7263d96c81e1d3b18d01` · relation `2d3b2ca317395401b6b716b23232126ae2656c38e0f4b00ae8b3e4c6629d6728` · run `8d534ed80f638c43be478fcf092b46fd2a1c485f70669d59094d53281e4865af`
Proposed **supports / b_to_a**. Persisted **suggested / grounded**.

### Source A: Source boundaries for agent tools
Revision `81b17e85-cd0c-4101-b4ba-8064a89b8f3d`
> An agent may read a source only while the project still owns it and the workspace permission remains active. Cached search results do not carry permission forward after a document is moved or access is revoked.

Selected claim: Cached search results do not carry permission forward after a document is moved or access is revoked.

### Source B: Isolation test with a moved source
Revision `c64aef0c-6322-427b-a6cc-6417838c1820`
> During a paired-workspace test, the agent refused an old citation after the file moved out of the original workspace. The run kept its earlier trace, and the owner could still inspect why the original tool request was denied.

Selected claim: The agent refused an old citation after the file moved out of the original workspace.

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "b_to_a"
    }
  },
  "drex_confidence": {
    "self_reported": 0.7923651544676769,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "b_to_a"
    }
  },
  "S2_reading": {
    "a": {
      "role": "supported_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "b": {
      "role": "observed_evidence",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "link": "observation_bears_on_separate_proposition",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "df202190ea20361d33c073e2f80a7fa02a19c2f9f30ef48fdc7491beeeb256e1",
    "kind": "supports",
    "direction": "b_to_a",
    "predicate": "satisfied",
    "applicability": "satisfied",
    "primary": "satisfied",
    "independent": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "b_to_a"
    },
    "roles": {
      "a": "supported_proposition",
      "b": "empirical_evidence",
      "contrast": "distinct_evidence_for_proposition"
    },
    "proof": {
      "source": "b",
      "a_modality": "assertion",
      "b_modality": "fact",
      "conditions": "satisfied",
      "subject": "explicitly_linked",
      "basis": "relevant_independent_evidence",
      "rivals": [
        {
          "kind": "extends",
          "reason": "separate_proposition",
          "a_evidence": 0,
          "b_evidence": 1
        },
        {
          "kind": "depends_on",
          "reason": "can_hold_without_target",
          "a_evidence": 0,
          "b_evidence": 1
        },
        {
          "kind": "derived_from",
          "reason": "no_inference_lineage",
          "a_evidence": 0,
          "b_evidence": 1
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:bf8b3698ca8f3f99363fbfc01787837f61e8ca564d8e2637b8308d7f7b49c99a",
        "span": {
          "field": "body",
          "start_utf8": 109,
          "end_utf8": 210,
          "quote": "Cached search results do not carry permission forward after a document is moved or access is revoked."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:031525ed79407e300148c804fbccf2bb32a5706c53282c14e849bcf2db3b32ab",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 117,
          "quote": "During a paired-workspace test, the agent refused an old citation after the file moved out of the original workspace."
        },
        "role": "premise"
      },
      {
        "claim": "cg2:031525ed79407e300148c804fbccf2bb32a5706c53282c14e849bcf2db3b32ab",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 34,
          "quote": "Isolation test with a moved source"
        },
        "role": "context"
      }
    ],
    "reason": "grounded",
    "reading": {
      "a": {
        "role": "supported_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "b": {
        "role": "observed_evidence",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "link": "observation_bears_on_separate_proposition",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:bf8b3698ca8f3f99363fbfc01787837f61e8ca564d8e2637b8308d7f7b49c99a",
      "span": {
        "field": "body",
        "start_utf8": 109,
        "end_utf8": 210,
        "quote": "Cached search results do not carry permission forward after a document is moved or access is revoked."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:031525ed79407e300148c804fbccf2bb32a5706c53282c14e849bcf2db3b32ab",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 117,
        "quote": "During a paired-workspace test, the agent refused an old citation after the file moved out of the original workspace."
      },
      "role": "premise"
    },
    {
      "claim": "cg2:031525ed79407e300148c804fbccf2bb32a5706c53282c14e849bcf2db3b32ab",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 34,
        "quote": "Isolation test with a moved source"
      },
      "role": "context"
    }
  ]
}
```

### Independent cause: Source-supported grounded diagnostic
Test refusal after move supports rule that cached permission does not survive moved/revoked source. Evidence tests moved-source branch; does not prove every revocation scenario.

## P21: 27.2 ↔ 26.1
Candidate `b25307279d48a010caf3236359901ddeabd5bc2f73b9761eeaffe51cc9dc093e` · relation `0ecf9698b2c50ad2c1c7cf6d0eb688a4e4cbd5b463f41547fa4400115f9d96e4` · run `e08ee88ae9f2b5ea07399a058b2daf2183c5a201e0ab48a22928113dd1e5d5bc`
Proposed **supports / a_to_b**. Persisted **suggested / semantic_interpretation_mismatch**.

### Source A: Резултат от повторяемите проверки
Revision `ef92212a-0c41-438e-8ca5-129bb12ae844`
> Две от седем промени в правилата за компилация минаха само в работното дърво на автора. При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване.

Selected claim: И двете се провалиха при чисто копие.

### Source B: Proof requirement for changing build rules
Revision `9d60c4c2-b6f5-4fc3-bf9c-b0f2a5199c03`
> Before publishing an automated change to a build rule, run the affected tests in a clean checkout and attach a reproducible command. The proposal may stay in draft while the checks are unavailable.

Selected claim: run the affected tests in a clean checkout and attach a reproducible command

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "a_to_b"
    }
  },
  "drex_confidence": {
    "self_reported": 0.9029559117651095,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "a_to_b"
    }
  },
  "S2_reading": {
    "a": {
      "role": "observed_evidence",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "b": {
      "role": "supported_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "link": "observation_bears_on_separate_proposition",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "64cf4f164bc411bf0fc353c6fb132d4fec84828f0d213701c2a88d70b48bb3fe",
    "kind": "supports",
    "direction": "a_to_b",
    "predicate": "uncertain",
    "applicability": "satisfied",
    "primary": "uncertain",
    "independent": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "a_to_b"
    },
    "roles": {
      "a": "rationale",
      "b": "supported_proposition",
      "contrast": "distinct_evidence_for_proposition"
    },
    "proof": {
      "source": "a",
      "a_modality": "fact",
      "b_modality": "requirement",
      "conditions": "satisfied",
      "subject": "unlinked",
      "basis": "relevant_independent_evidence",
      "rivals": [
        {
          "kind": "extends",
          "reason": "separate_proposition",
          "a_evidence": 0,
          "b_evidence": 2
        },
        {
          "kind": "depends_on",
          "reason": "can_hold_without_target",
          "a_evidence": 0,
          "b_evidence": 2
        },
        {
          "kind": "derived_from",
          "reason": "no_inference_lineage",
          "a_evidence": 0,
          "b_evidence": 2
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:4fe08ebe7c3ca934ef8e80226c0e16101c4618efaf568de308e647530d4a260b",
        "span": {
          "field": "body",
          "start_utf8": 160,
          "end_utf8": 356,
          "quote": "При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване."
        },
        "role": "premise"
      },
      {
        "claim": "cg2:4fe08ebe7c3ca934ef8e80226c0e16101c4618efaf568de308e647530d4a260b",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 63,
          "quote": "Резултат от повторяемите проверки"
        },
        "role": "context"
      },
      {
        "claim": "cg2:59973273e15abd6d5a722b5516769b167a971b75de0cf88cb005f6080446940e",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 132,
          "quote": "Before publishing an automated change to a build rule, run the affected tests in a clean checkout and attach a reproducible command."
        },
        "role": "assertion"
      }
    ],
    "reason": "semantic_interpretation_mismatch",
    "reading": {
      "a": {
        "role": "rationale",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "b": {
        "role": "supported_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "link": "rationale_bears_on_separate_proposition",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:4fe08ebe7c3ca934ef8e80226c0e16101c4618efaf568de308e647530d4a260b",
      "span": {
        "field": "body",
        "start_utf8": 160,
        "end_utf8": 356,
        "quote": "При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:4fe08ebe7c3ca934ef8e80226c0e16101c4618efaf568de308e647530d4a260b",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 63,
        "quote": "Резултат от повторяемите проверки"
      },
      "role": "context"
    },
    {
      "claim": "cg2:59973273e15abd6d5a722b5516769b167a971b75de0cf88cb005f6080446940e",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 132,
        "quote": "Before publishing an automated change to a build rule, run the affected tests in a clean checkout and attach a reproducible command."
      },
      "role": "assertion"
    }
  ]
}
```

### Independent cause: Valid supports; P4 subject error and native interpretation-granularity hold
Both clean-checkout failures materially justify publication checks. P4 calls observation rationale and marks unlinked; supports label/direction still agree. Exact Link mismatch forces Suggested before proof acceptance.

## P22: 1.2 ↔ 25.3
Candidate `b66ef3406c8962a2080a3aded9b950b264f5542cc4eeb41f100b48accdddf127` · relation `c0f8ad67c7dfc21f4430c2076233811b9af18f047571d8cbf2baa7704e4c2143` · run `444d31a8d14f562e823472f338bcb3bddb500cb6127542605c4a156ba53bb841`
Proposed **supports / b_to_a**. Persisted **suggested / ambiguous_primary**.

### Source A: Run ledger ownership
Revision `d7fc459f-0db1-40c5-8f20-869360c230a1`
> The control plane should assign one owner to each active workflow. The owner records transitions in a durable run ledger so a human can tell which agent was responsible when a run paused or failed.

Selected claim: The owner records transitions in a durable run ledger so a human can tell which agent was responsible when a run paused or failed.

### Source B: Isolation test with a moved source
Revision `c64aef0c-6322-427b-a6cc-6417838c1820`
> During a paired-workspace test, the agent refused an old citation after the file moved out of the original workspace. The run kept its earlier trace, and the owner could still inspect why the original tool request was denied.

Selected claim: The owner could still inspect why the original tool request was denied.

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "no_relation"
    }
  },
  "drex_confidence": {
    "self_reported": 0.4844669667383967,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "b_to_a"
    }
  },
  "S2_reading": {
    "a": {
      "role": "supported_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "b": {
      "role": "observed_evidence",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "link": "observation_bears_on_separate_proposition",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "ea502c55f897e7e04bc852da4fdb46b2aa8839101181608d4d408be39ade2e81",
    "kind": "supports",
    "direction": "b_to_a",
    "predicate": "uncertain",
    "applicability": "satisfied",
    "primary": "uncertain",
    "independent": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "b_to_a"
    },
    "roles": {
      "a": "supported_proposition",
      "b": "empirical_evidence",
      "contrast": "distinct_evidence_for_proposition"
    },
    "proof": {
      "source": "b",
      "a_modality": "assertion",
      "b_modality": "possibility",
      "conditions": "satisfied",
      "subject": "same_referent",
      "basis": "relevant_independent_evidence",
      "rivals": [
        {
          "kind": "extends",
          "reason": "unresolved",
          "a_evidence": 0,
          "b_evidence": 1
        },
        {
          "kind": "depends_on",
          "reason": "unresolved",
          "a_evidence": 0,
          "b_evidence": 1
        },
        {
          "kind": "derived_from",
          "reason": "unresolved",
          "a_evidence": 0,
          "b_evidence": 1
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:5637913fa0b4db0ed17d29426a7f4a0ff4515448394b8c3cdec7cd9fe1789f3c",
        "span": {
          "field": "body",
          "start_utf8": 67,
          "end_utf8": 197,
          "quote": "The owner records transitions in a durable run ledger so a human can tell which agent was responsible when a run paused or failed."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:f1aff0101824555ad6984790a95d2f4c56ff4f69f4f46f7051ce106de29686ae",
        "span": {
          "field": "body",
          "start_utf8": 150,
          "end_utf8": 225,
          "quote": "and the owner could still inspect why the original tool request was denied."
        },
        "role": "premise"
      },
      {
        "claim": "cg2:f1aff0101824555ad6984790a95d2f4c56ff4f69f4f46f7051ce106de29686ae",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 34,
          "quote": "Isolation test with a moved source"
        },
        "role": "context"
      }
    ],
    "reason": "ambiguous_primary",
    "reading": {
      "a": {
        "role": "supported_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "b": {
        "role": "observed_evidence",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "link": "observation_bears_on_separate_proposition",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:5637913fa0b4db0ed17d29426a7f4a0ff4515448394b8c3cdec7cd9fe1789f3c",
      "span": {
        "field": "body",
        "start_utf8": 67,
        "end_utf8": 197,
        "quote": "The owner records transitions in a durable run ledger so a human can tell which agent was responsible when a run paused or failed."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:f1aff0101824555ad6984790a95d2f4c56ff4f69f4f46f7051ce106de29686ae",
      "span": {
        "field": "body",
        "start_utf8": 150,
        "end_utf8": 225,
        "quote": "and the owner could still inspect why the original tool request was denied."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:f1aff0101824555ad6984790a95d2f4c56ff4f69f4f46f7051ce106de29686ae",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 34,
        "quote": "Isolation test with a moved source"
      },
      "role": "context"
    }
  ]
}
```

### Independent cause: Legitimate ambiguity / unsupported target detail
Inspecting why a tool request was denied does not establish which agent owned transitions at pause/failure. Rival reasons unresolved; source25 inspectability alone is insufficient.

## P23: 28.3 ↔ 26.1
Candidate `b9c40009c33d6a60366a0fda808a6984b80b7e31aafa392b83d028ba6786aee6` · relation `9573f847e9071c5d6efbe640c8d65a1d45d2378c7716a2980b188ac6bb691956` · run `a85d66f6e7e219ef834a1247518f1a23eb8110e56154f1b5904e4efa248bf139`
Proposed **supports / a_to_b**. Persisted **suggested / ambiguous_primary**.

### Source A: Choosing the first verification template
Revision `f7bfc795-0029-451f-9030-974fe5ba5000`
> Because the clean-checkout experiment revealed local-only passes, the first review template should ask for the command, source revision, and exit status together. That decision comes from the experiment rather than a preference for longer reports.

Selected claim: That decision comes from the experiment rather than a preference for longer reports.

### Source B: Proof requirement for changing build rules
Revision `9d60c4c2-b6f5-4fc3-bf9c-b0f2a5199c03`
> Before publishing an automated change to a build rule, run the affected tests in a clean checkout and attach a reproducible command. The proposal may stay in draft while the checks are unavailable.

Selected claim: run the affected tests in a clean checkout and attach a reproducible command

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "no_relation"
    }
  },
  "drex_confidence": {
    "self_reported": 0.8670633715161802,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "a_to_b"
    }
  },
  "S2_reading": {
    "a": {
      "role": "rationale",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "b": {
      "role": "supported_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "link": "rationale_bears_on_separate_proposition",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "34db43943783287af117a62697f744e4bd958d3afe6620c58ceecb8b3f37eec0",
    "kind": "supports",
    "direction": "a_to_b",
    "predicate": "uncertain",
    "applicability": "satisfied",
    "primary": "uncertain",
    "independent": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "a_to_b"
    },
    "roles": {
      "a": "rationale",
      "b": "supported_proposition",
      "contrast": "distinct_evidence_for_proposition"
    },
    "proof": {
      "source": "a",
      "a_modality": "assertion",
      "b_modality": "requirement",
      "conditions": "satisfied",
      "subject": "unlinked",
      "basis": "relevant_independent_evidence",
      "rivals": [
        {
          "kind": "extends",
          "reason": "separate_proposition",
          "a_evidence": 0,
          "b_evidence": 2
        },
        {
          "kind": "depends_on",
          "reason": "can_hold_without_target",
          "a_evidence": 0,
          "b_evidence": 2
        },
        {
          "kind": "derived_from",
          "reason": "no_inference_lineage",
          "a_evidence": 0,
          "b_evidence": 2
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:3d578e1e2183c1e1894107eaace5ae4eeaa4d1cd180e6f7edca6cfa5d1255dbc",
        "span": {
          "field": "body",
          "start_utf8": 163,
          "end_utf8": 247,
          "quote": "That decision comes from the experiment rather than a preference for longer reports."
        },
        "role": "premise"
      },
      {
        "claim": "cg2:3d578e1e2183c1e1894107eaace5ae4eeaa4d1cd180e6f7edca6cfa5d1255dbc",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 40,
          "quote": "Choosing the first verification template"
        },
        "role": "context"
      },
      {
        "claim": "cg2:59973273e15abd6d5a722b5516769b167a971b75de0cf88cb005f6080446940e",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 132,
          "quote": "Before publishing an automated change to a build rule, run the affected tests in a clean checkout and attach a reproducible command."
        },
        "role": "assertion"
      }
    ],
    "reason": "ambiguous_primary",
    "reading": {
      "a": {
        "role": "rationale",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "b": {
        "role": "supported_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "link": "rationale_bears_on_separate_proposition",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:3d578e1e2183c1e1894107eaace5ae4eeaa4d1cd180e6f7edca6cfa5d1255dbc",
      "span": {
        "field": "body",
        "start_utf8": 163,
        "end_utf8": 247,
        "quote": "That decision comes from the experiment rather than a preference for longer reports."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:3d578e1e2183c1e1894107eaace5ae4eeaa4d1cd180e6f7edca6cfa5d1255dbc",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 40,
        "quote": "Choosing the first verification template"
      },
      "role": "context"
    },
    {
      "claim": "cg2:59973273e15abd6d5a722b5516769b167a971b75de0cf88cb005f6080446940e",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 132,
        "quote": "Before publishing an automated change to a build rule, run the affected tests in a clean checkout and attach a reproducible command."
      },
      "role": "assertion"
    }
  ]
}
```

### Independent cause: Insufficient evidence / wrong supported target
A template decision originating from an experiment does not itself independently justify publishing only after tests. Related build-process rationale exists elsewhere; this selected claim is causal provenance.

## P24: 25.3 ↔ 6.2
Candidate `bbe228e7dd445ef4695ce38064a7eaf7ee6b955d7d39d773e27a0856eb4dea41` · relation `91b3c865644e5433d7aedc046600df123a899c7974d447b6ff7bdd58b93531d6` · run `744a7f766ed21bd0b6b1ac4b008d9cefa6b0250e49d21ca410f1206c59f3967e`
Proposed **supports / a_to_b**. Persisted **suggested / semantic_interpretation_mismatch**.

### Source A: Isolation test with a moved source
Revision `c64aef0c-6322-427b-a6cc-6417838c1820`
> During a paired-workspace test, the agent refused an old citation after the file moved out of the original workspace. The run kept its earlier trace, and the owner could still inspect why the original tool request was denied.

Selected claim: The owner could still inspect why the original tool request was denied.

### Source B: Memory entries with provenance
Revision `b871527e-0597-43ba-af05-fe9df54220e2`
> Long-term team memory should record a source revision and the workspace that owns it. When a cited document changes, keep the old entry for history and remove it from the default context given to agents.

Selected claim: When a cited document changes, keep the old entry for history.

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "no_relation"
    }
  },
  "drex_confidence": {
    "self_reported": 0.9466488083334619,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "a_to_b"
    }
  },
  "S2_reading": {
    "a": {
      "role": "observed_evidence",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "b": {
      "role": "supported_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "link": "observation_bears_on_separate_proposition",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "757a69c5a75402f148b4a757c2c6448512fabdab29d6d3256731722cf831c8b8",
    "kind": "supports",
    "direction": "a_to_b",
    "predicate": "uncertain",
    "applicability": "satisfied",
    "primary": "uncertain",
    "independent": {
      "outcome": "relation",
      "kind": "extends",
      "direction": "a_to_b"
    },
    "roles": {
      "a": "refined_proposition",
      "b": "base_proposition",
      "contrast": "same_proposition_with_material_detail"
    },
    "proof": {
      "source": "a",
      "a_modality": "possibility",
      "b_modality": "requirement",
      "conditions": "satisfied",
      "subject": "unlinked",
      "basis": "same_proposition_refined",
      "rivals": [
        {
          "kind": "duplicates",
          "reason": "different_commitment",
          "a_evidence": 0,
          "b_evidence": 2
        },
        {
          "kind": "derived_from",
          "reason": "no_inference_lineage",
          "a_evidence": 0,
          "b_evidence": 2
        },
        {
          "kind": "supports",
          "reason": "no_independent_justification",
          "a_evidence": 0,
          "b_evidence": 2
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:f1aff0101824555ad6984790a95d2f4c56ff4f69f4f46f7051ce106de29686ae",
        "span": {
          "field": "body",
          "start_utf8": 150,
          "end_utf8": 225,
          "quote": "and the owner could still inspect why the original tool request was denied."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:f1aff0101824555ad6984790a95d2f4c56ff4f69f4f46f7051ce106de29686ae",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 34,
          "quote": "Isolation test with a moved source"
        },
        "role": "context"
      },
      {
        "claim": "cg2:50bfa4591e61a3e02b56183646de095d925089fb69e0d0374a3a4038cc005477",
        "span": {
          "field": "body",
          "start_utf8": 86,
          "end_utf8": 203,
          "quote": "When a cited document changes, keep the old entry for history and remove it from the default context given to agents."
        },
        "role": "assertion"
      }
    ],
    "reason": "semantic_interpretation_mismatch",
    "reading": {
      "a": {
        "role": "refined_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "b": {
        "role": "base_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "link": "same_proposition_refined",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:f1aff0101824555ad6984790a95d2f4c56ff4f69f4f46f7051ce106de29686ae",
      "span": {
        "field": "body",
        "start_utf8": 150,
        "end_utf8": 225,
        "quote": "and the owner could still inspect why the original tool request was denied."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:f1aff0101824555ad6984790a95d2f4c56ff4f69f4f46f7051ce106de29686ae",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 34,
        "quote": "Isolation test with a moved source"
      },
      "role": "context"
    },
    {
      "claim": "cg2:50bfa4591e61a3e02b56183646de095d925089fb69e0d0374a3a4038cc005477",
      "span": {
        "field": "body",
        "start_utf8": 86,
        "end_utf8": 203,
        "quote": "When a cited document changes, keep the old entry for history and remove it from the default context given to agents."
      },
      "role": "assertion"
    }
  ]
}
```

### Independent cause: Unsupported inference; P4 kind error
Inspectability of denied tool request is not keeping changed-document memory entries for history. P4 extends compounds the confusion across memory and run traces. Refusal to ground justified.

## P25: 26.1 ↔ 27.3
Candidate `cd5db2dcfbe9bd103945068560d853d6d69b30bac609d1801fdaf36a9da9ec4b` · relation `a7b4855e30d5ce96c581219996b50305a6a2a9c385e7115b2fcb7421bb3f95ff` · run `c13ba6e9efe6596264dcb7a57152c20b9bf82f202af8469ef6c4cd90f75e472b`
Proposed **supports / b_to_a**. Persisted **suggested / semantic_interpretation_mismatch**.

### Source A: Proof requirement for changing build rules
Revision `9d60c4c2-b6f5-4fc3-bf9c-b0f2a5199c03`
> Before publishing an automated change to a build rule, run the affected tests in a clean checkout and attach a reproducible command. The proposal may stay in draft while the checks are unavailable.

Selected claim: run the affected tests in a clean checkout and attach a reproducible command

### Source B: Резултат от повторяемите проверки
Revision `ef92212a-0c41-438e-8ca5-129bb12ae844`
> Две от седем промени в правилата за компилация минаха само в работното дърво на автора. При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване.

Selected claim: Провалът при чисто копие подкрепя изискването за проверка в чист checkout преди публикуване.

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "b_to_a"
    }
  },
  "drex_confidence": {
    "self_reported": 0.9494602912833846,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "b_to_a"
    }
  },
  "S2_reading": {
    "a": {
      "role": "supported_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "b": {
      "role": "observed_evidence",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0,
        1
      ]
    },
    "link": "observation_bears_on_separate_proposition",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "e32f6f262a831de707b45baad43e02ba799d41bb26a202bdc7204f709f8934ad",
    "kind": "supports",
    "direction": "b_to_a",
    "predicate": "uncertain",
    "applicability": "satisfied",
    "primary": "uncertain",
    "independent": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "b_to_a"
    },
    "roles": {
      "a": "supported_proposition",
      "b": "rationale",
      "contrast": "distinct_evidence_for_proposition"
    },
    "proof": {
      "source": "b",
      "a_modality": "requirement",
      "b_modality": "assertion",
      "conditions": "satisfied",
      "subject": "explicitly_linked",
      "basis": "relevant_independent_evidence",
      "rivals": [
        {
          "kind": "extends",
          "reason": "separate_proposition",
          "a_evidence": 0,
          "b_evidence": 1
        },
        {
          "kind": "depends_on",
          "reason": "can_hold_without_target",
          "a_evidence": 0,
          "b_evidence": 1
        },
        {
          "kind": "derived_from",
          "reason": "no_inference_lineage",
          "a_evidence": 0,
          "b_evidence": 1
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:59973273e15abd6d5a722b5516769b167a971b75de0cf88cb005f6080446940e",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 132,
          "quote": "Before publishing an automated change to a build rule, run the affected tests in a clean checkout and attach a reproducible command."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:a2790ec94ba48d2089f0a5d404152638636724c2f0a0d7b9ab32da66290cb7e8",
        "span": {
          "field": "body",
          "start_utf8": 160,
          "end_utf8": 356,
          "quote": "При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване."
        },
        "role": "premise"
      },
      {
        "claim": "cg2:a2790ec94ba48d2089f0a5d404152638636724c2f0a0d7b9ab32da66290cb7e8",
        "span": {
          "field": "body",
          "start_utf8": 160,
          "end_utf8": 227,
          "quote": "При чисто копие и двете се провалиха,"
        },
        "role": "context"
      },
      {
        "claim": "cg2:a2790ec94ba48d2089f0a5d404152638636724c2f0a0d7b9ab32da66290cb7e8",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 63,
          "quote": "Резултат от повторяемите проверки"
        },
        "role": "context"
      }
    ],
    "reason": "semantic_interpretation_mismatch",
    "reading": {
      "a": {
        "role": "supported_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "b": {
        "role": "rationale",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0,
          1
        ]
      },
      "link": "rationale_bears_on_separate_proposition",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:59973273e15abd6d5a722b5516769b167a971b75de0cf88cb005f6080446940e",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 132,
        "quote": "Before publishing an automated change to a build rule, run the affected tests in a clean checkout and attach a reproducible command."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:a2790ec94ba48d2089f0a5d404152638636724c2f0a0d7b9ab32da66290cb7e8",
      "span": {
        "field": "body",
        "start_utf8": 160,
        "end_utf8": 356,
        "quote": "При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:a2790ec94ba48d2089f0a5d404152638636724c2f0a0d7b9ab32da66290cb7e8",
      "span": {
        "field": "body",
        "start_utf8": 160,
        "end_utf8": 227,
        "quote": "При чисто копие и двете се провалиха,"
      },
      "role": "context"
    },
    {
      "claim": "cg2:a2790ec94ba48d2089f0a5d404152638636724c2f0a0d7b9ab32da66290cb7e8",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 63,
        "quote": "Резултат от повторяемите проверки"
      },
      "role": "context"
    }
  ]
}
```

### Independent cause: Valid explicit rationale; native interpretation-granularity hold
Source27 explicitly says failure supports clean-checkout requirement. S2 calls it observation, P4 calls it rationale; both labels are supports in same direction. Exact Link mismatch yields semantic_interpretation_mismatch even though P4 subject and rivals otherwise agree.

## P26: 25.2 ↔ 21.1
Candidate `d7b5dcc5e070480f82ce9a8df459dc5751d828d074fa95edff74a37c66223b2a` · relation `a8256a394c6ef4706ff36805cdacb35da1bc5cae6e32595022a64546fd45a8f4` · run `744a7f766ed21bd0b6b1ac4b008d9cefa6b0250e49d21ca410f1206c59f3967e`
Proposed **supports / a_to_b**. Persisted **suggested / semantic_interpretation_mismatch**.

### Source A: Isolation test with a moved source
Revision `c64aef0c-6322-427b-a6cc-6417838c1820`
> During a paired-workspace test, the agent refused an old citation after the file moved out of the original workspace. The run kept its earlier trace, and the owner could still inspect why the original tool request was denied.

Selected claim: The run kept its earlier trace.

### Source B: Source boundaries for agent tools
Revision `81b17e85-cd0c-4101-b4ba-8064a89b8f3d`
> An agent may read a source only while the project still owns it and the workspace permission remains active. Cached search results do not carry permission forward after a document is moved or access is revoked.

Selected claim: An agent may read a source only while the project still owns it and the workspace permission remains active.

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "no_relation"
    }
  },
  "drex_confidence": {
    "self_reported": 0.9409918152022991,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "a_to_b"
    }
  },
  "S2_reading": {
    "a": {
      "role": "observed_evidence",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "b": {
      "role": "supported_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "link": "observation_bears_on_separate_proposition",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "bf442f78e49649aac5e5014a0548e38caa8b718094dceb9793876bc6cff20de1",
    "kind": "supports",
    "direction": "a_to_b",
    "predicate": "uncertain",
    "applicability": "satisfied",
    "primary": "uncertain",
    "independent": {
      "outcome": "no_relation"
    },
    "roles": {
      "a": "other",
      "b": "other",
      "contrast": "other"
    },
    "proof": null,
    "evidence": [
      {
        "claim": "cg2:c51c8530ae1085522227212486e04419da9fa47e6c787e7aa62d4e9ed5c9569c",
        "span": {
          "field": "body",
          "start_utf8": 118,
          "end_utf8": 149,
          "quote": "The run kept its earlier trace,"
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:c51c8530ae1085522227212486e04419da9fa47e6c787e7aa62d4e9ed5c9569c",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 34,
          "quote": "Isolation test with a moved source"
        },
        "role": "context"
      },
      {
        "claim": "cg2:e0dd156a30b43eb05aa6829649873506ef62d0ca68c1be9ad546e40aae6aa7ae",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 108,
          "quote": "An agent may read a source only while the project still owns it and the workspace permission remains active."
        },
        "role": "assertion"
      }
    ],
    "reason": "semantic_interpretation_mismatch",
    "reading": {
      "a": {
        "role": "other",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "b": {
        "role": "other",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "link": "distinct",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:c51c8530ae1085522227212486e04419da9fa47e6c787e7aa62d4e9ed5c9569c",
      "span": {
        "field": "body",
        "start_utf8": 118,
        "end_utf8": 149,
        "quote": "The run kept its earlier trace,"
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:c51c8530ae1085522227212486e04419da9fa47e6c787e7aa62d4e9ed5c9569c",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 34,
        "quote": "Isolation test with a moved source"
      },
      "role": "context"
    },
    {
      "claim": "cg2:e0dd156a30b43eb05aa6829649873506ef62d0ca68c1be9ad546e40aae6aa7ae",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 108,
        "quote": "An agent may read a source only while the project still owns it and the workspace permission remains active."
      },
      "role": "assertion"
    }
  ]
}
```

### Independent cause: Genuinely false proposed relationship
Trace retention does not justify current source-read permission. Blind distinct/no_relation and native hold are legitimate.

## P27: 8.4 ↔ 26.1
Candidate `d9546898ba112e9a579c990382daa1e0b809d887869a264e98121fb25772d608` · relation `47894a2b6da268eb07ce7a27ad190c3c839648da491e519f31d543d6a2322092` · run `5c307bde802840773e1848b89737a515a8b846e51cd89eff48ad0a9d3356a0e5`
Proposed **extends / b_to_a**. Persisted **suggested / semantic_interpretation_mismatch**.

### Source A: Graph edges as navigation
Revision `769f81a1-0310-4353-9277-942244096566`
> Typed graph links should help developers find the source behind a decision. A dependency arrow belongs in the graph only after the source makes the prerequisite explicit. A search hit alone is useful for navigation but does not establish a dependency.

Selected claim: A search hit alone does not establish a dependency.

### Source B: Proof requirement for changing build rules
Revision `9d60c4c2-b6f5-4fc3-bf9c-b0f2a5199c03`
> Before publishing an automated change to a build rule, run the affected tests in a clean checkout and attach a reproducible command. The proposal may stay in draft while the checks are unavailable.

Selected claim: run the affected tests in a clean checkout and attach a reproducible command

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "no_relation"
    }
  },
  "drex_confidence": {
    "self_reported": 0.9810905268154482,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "extends",
      "direction": "b_to_a"
    }
  },
  "S2_reading": {
    "a": {
      "role": "base_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "b": {
      "role": "refined_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "link": "same_proposition_refined",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "4e80aea4b81fe1e7d4da110a41f45613d3d8044090974298d8ef34580de0f44a",
    "kind": "extends",
    "direction": "b_to_a",
    "predicate": "uncertain",
    "applicability": "satisfied",
    "primary": "uncertain",
    "independent": {
      "outcome": "no_relation"
    },
    "roles": {
      "a": "other",
      "b": "other",
      "contrast": "other"
    },
    "proof": null,
    "evidence": [
      {
        "claim": "cg2:df977738bfeeea6060ccb2d4c34edaa33f5bc017b10dd4affc99167ef9812718",
        "span": {
          "field": "body",
          "start_utf8": 219,
          "end_utf8": 251,
          "quote": "does not establish a dependency."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:59973273e15abd6d5a722b5516769b167a971b75de0cf88cb005f6080446940e",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 132,
          "quote": "Before publishing an automated change to a build rule, run the affected tests in a clean checkout and attach a reproducible command."
        },
        "role": "assertion"
      }
    ],
    "reason": "semantic_interpretation_mismatch",
    "reading": {
      "a": {
        "role": "other",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "b": {
        "role": "other",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "link": "distinct",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:df977738bfeeea6060ccb2d4c34edaa33f5bc017b10dd4affc99167ef9812718",
      "span": {
        "field": "body",
        "start_utf8": 219,
        "end_utf8": 251,
        "quote": "does not establish a dependency."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:59973273e15abd6d5a722b5516769b167a971b75de0cf88cb005f6080446940e",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 132,
        "quote": "Before publishing an automated change to a build rule, run the affected tests in a clean checkout and attach a reproducible command."
      },
      "role": "assertion"
    }
  ]
}
```

### Independent cause: Genuinely false refinement
Build-rule testing is not a more specific statement that search hits cannot establish dependencies. Blind no_relation is appropriate.

## P28: 21.2 ↔ 25.3
Candidate `da9c7f2bf3d41fd7565d04d9e5e196b9e78245cb753632bc1720a2ede29191cf` · relation `9fc542f61b048f05e5ffaec2965007566c198a60ec6705688945e391dfb24029` · run `8d534ed80f638c43be478fcf092b46fd2a1c485f70669d59094d53281e4865af`
Proposed **supports / b_to_a**. Persisted **suggested / ambiguous_primary**.

### Source A: Source boundaries for agent tools
Revision `81b17e85-cd0c-4101-b4ba-8064a89b8f3d`
> An agent may read a source only while the project still owns it and the workspace permission remains active. Cached search results do not carry permission forward after a document is moved or access is revoked.

Selected claim: Cached search results do not carry permission forward after a document is moved or access is revoked.

### Source B: Isolation test with a moved source
Revision `c64aef0c-6322-427b-a6cc-6417838c1820`
> During a paired-workspace test, the agent refused an old citation after the file moved out of the original workspace. The run kept its earlier trace, and the owner could still inspect why the original tool request was denied.

Selected claim: The owner could still inspect why the original tool request was denied.

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "no_relation"
    }
  },
  "drex_confidence": {
    "self_reported": 0.843972973672999,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "b_to_a"
    }
  },
  "S2_reading": {
    "a": {
      "role": "supported_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "b": {
      "role": "observed_evidence",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "link": "observation_bears_on_separate_proposition",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "39ffbcc90ba2076660b9a293740aeea2eb3ebe53f7a022ab51d03702c0cec61a",
    "kind": "supports",
    "direction": "b_to_a",
    "predicate": "uncertain",
    "applicability": "satisfied",
    "primary": "uncertain",
    "independent": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "b_to_a"
    },
    "roles": {
      "a": "supported_proposition",
      "b": "empirical_evidence",
      "contrast": "distinct_evidence_for_proposition"
    },
    "proof": {
      "source": "b",
      "a_modality": "assertion",
      "b_modality": "possibility",
      "conditions": "satisfied",
      "subject": "unlinked",
      "basis": "relevant_independent_evidence",
      "rivals": [
        {
          "kind": "extends",
          "reason": "separate_proposition",
          "a_evidence": 0,
          "b_evidence": 1
        },
        {
          "kind": "depends_on",
          "reason": "can_hold_without_target",
          "a_evidence": 0,
          "b_evidence": 1
        },
        {
          "kind": "derived_from",
          "reason": "no_inference_lineage",
          "a_evidence": 0,
          "b_evidence": 1
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:bf8b3698ca8f3f99363fbfc01787837f61e8ca564d8e2637b8308d7f7b49c99a",
        "span": {
          "field": "body",
          "start_utf8": 109,
          "end_utf8": 210,
          "quote": "Cached search results do not carry permission forward after a document is moved or access is revoked."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:f1aff0101824555ad6984790a95d2f4c56ff4f69f4f46f7051ce106de29686ae",
        "span": {
          "field": "body",
          "start_utf8": 150,
          "end_utf8": 225,
          "quote": "and the owner could still inspect why the original tool request was denied."
        },
        "role": "premise"
      },
      {
        "claim": "cg2:f1aff0101824555ad6984790a95d2f4c56ff4f69f4f46f7051ce106de29686ae",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 34,
          "quote": "Isolation test with a moved source"
        },
        "role": "context"
      }
    ],
    "reason": "ambiguous_primary",
    "reading": {
      "a": {
        "role": "supported_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "b": {
        "role": "observed_evidence",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "link": "observation_bears_on_separate_proposition",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:bf8b3698ca8f3f99363fbfc01787837f61e8ca564d8e2637b8308d7f7b49c99a",
      "span": {
        "field": "body",
        "start_utf8": 109,
        "end_utf8": 210,
        "quote": "Cached search results do not carry permission forward after a document is moved or access is revoked."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:f1aff0101824555ad6984790a95d2f4c56ff4f69f4f46f7051ce106de29686ae",
      "span": {
        "field": "body",
        "start_utf8": 150,
        "end_utf8": 225,
        "quote": "and the owner could still inspect why the original tool request was denied."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:f1aff0101824555ad6984790a95d2f4c56ff4f69f4f46f7051ce106de29686ae",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 34,
        "quote": "Isolation test with a moved source"
      },
      "role": "context"
    }
  ]
}
```

### Independent cause: Legitimate ambiguity / inadequate selected evidence
Denied-request inspectability may contextualize a source-access refusal, but selected claim alone does not establish move/revocation. Missing antecedent context in P1 contributes; full body makes rationale plausible.

## P29: 27.1 ↔ 26.1
Candidate `e3db945724f7484cd8185e71ed93150dbea170d6d8a2e316e00b5ace2093523a` · relation `b4c9e0ea5ba1d543e186fc792a26ab1db2dd282cc42a60152de6e22cb6d0f4a3` · run `e08ee88ae9f2b5ea07399a058b2daf2183c5a201e0ab48a22928113dd1e5d5bc`
Proposed **supports / a_to_b**. Persisted **suggested / grounded**.

### Source A: Резултат от повторяемите проверки
Revision `ef92212a-0c41-438e-8ca5-129bb12ae844`
> Две от седем промени в правилата за компилация минаха само в работното дърво на автора. При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване.

Selected claim: Две от седем промени в правилата за компилация минаха само в работното дърво на автора.

### Source B: Proof requirement for changing build rules
Revision `9d60c4c2-b6f5-4fc3-bf9c-b0f2a5199c03`
> Before publishing an automated change to a build rule, run the affected tests in a clean checkout and attach a reproducible command. The proposal may stay in draft while the checks are unavailable.

Selected claim: run the affected tests in a clean checkout and attach a reproducible command

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "a_to_b"
    }
  },
  "drex_confidence": {
    "self_reported": 0.6940495364854674,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "a_to_b"
    }
  },
  "S2_reading": {
    "a": {
      "role": "observed_evidence",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "b": {
      "role": "supported_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": []
    },
    "link": "observation_bears_on_separate_proposition",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "0ba76b89e2bde36dedebad591df8b976b2ec7b7ca629ab61b180c7bcdfb25b04",
    "kind": "supports",
    "direction": "a_to_b",
    "predicate": "satisfied",
    "applicability": "satisfied",
    "primary": "satisfied",
    "independent": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "a_to_b"
    },
    "roles": {
      "a": "empirical_evidence",
      "b": "supported_proposition",
      "contrast": "distinct_evidence_for_proposition"
    },
    "proof": {
      "source": "a",
      "a_modality": "fact",
      "b_modality": "requirement",
      "conditions": "satisfied",
      "subject": "explicitly_linked",
      "basis": "relevant_independent_evidence",
      "rivals": [
        {
          "kind": "extends",
          "reason": "separate_proposition",
          "a_evidence": 0,
          "b_evidence": 2
        },
        {
          "kind": "depends_on",
          "reason": "can_hold_without_target",
          "a_evidence": 0,
          "b_evidence": 2
        },
        {
          "kind": "derived_from",
          "reason": "no_inference_lineage",
          "a_evidence": 0,
          "b_evidence": 2
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:b96589036c4321346f4995725f2773088f81281b9ec0194066b1f2608389b0d4",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 159,
          "quote": "Две от седем промени в правилата за компилация минаха само в работното дърво на автора."
        },
        "role": "premise"
      },
      {
        "claim": "cg2:b96589036c4321346f4995725f2773088f81281b9ec0194066b1f2608389b0d4",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 63,
          "quote": "Резултат от повторяемите проверки"
        },
        "role": "context"
      },
      {
        "claim": "cg2:59973273e15abd6d5a722b5516769b167a971b75de0cf88cb005f6080446940e",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 132,
          "quote": "Before publishing an automated change to a build rule, run the affected tests in a clean checkout and attach a reproducible command."
        },
        "role": "assertion"
      }
    ],
    "reason": "grounded",
    "reading": {
      "a": {
        "role": "observed_evidence",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "b": {
        "role": "supported_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": []
      },
      "link": "observation_bears_on_separate_proposition",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:b96589036c4321346f4995725f2773088f81281b9ec0194066b1f2608389b0d4",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 159,
        "quote": "Две от седем промени в правилата за компилация минаха само в работното дърво на автора."
      },
      "role": "premise"
    },
    {
      "claim": "cg2:b96589036c4321346f4995725f2773088f81281b9ec0194066b1f2608389b0d4",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 63,
        "quote": "Резултат от повторяемите проверки"
      },
      "role": "context"
    },
    {
      "claim": "cg2:59973273e15abd6d5a722b5516769b167a971b75de0cf88cb005f6080446940e",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 132,
        "quote": "Before publishing an automated change to a build rule, run the affected tests in a clean checkout and attach a reproducible command."
      },
      "role": "assertion"
    }
  ]
}
```

### Independent cause: Source-supported grounded diagnostic
Author-tree-only passes supply empirical rationale for clean-checkout publication requirement. No assertion that this single experiment proves all command and revision reporting requirements.

## P30: 28.2 ↔ 27.2
Candidate `e413a464f9e4239a4476286f4f73c7e322af2932fd7fcf557c4e43fb46556dbd` · relation `1389247a6ffc01c2a9f4c58584ca6fa188df796fea5de97e569dfcd8922e3ceb` · run `a85d66f6e7e219ef834a1247518f1a23eb8110e56154f1b5904e4efa248bf139`
Proposed **extends / b_to_a**. Persisted **suggested / ambiguous_primary**.

### Source A: Choosing the first verification template
Revision `f7bfc795-0029-451f-9030-974fe5ba5000`
> Because the clean-checkout experiment revealed local-only passes, the first review template should ask for the command, source revision, and exit status together. That decision comes from the experiment rather than a preference for longer reports.

Selected claim: The clean-checkout experiment revealed local-only passes.

### Source B: Резултат от повторяемите проверки
Revision `ef92212a-0c41-438e-8ca5-129bb12ae844`
> Две от седем промени в правилата за компилация минаха само в работното дърво на автора. При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване.

Selected claim: И двете се провалиха при чисто копие.

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "no_relation"
    }
  },
  "drex_confidence": {
    "self_reported": 0.4172447169448974,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "extends",
      "direction": "b_to_a"
    }
  },
  "S2_reading": {
    "a": {
      "role": "base_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "b": {
      "role": "refined_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "link": "same_proposition_refined",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "2289413629db5becf73fdfb6b3095fc0d4d093f6c7eb754a8bee71f9de98492a",
    "kind": "extends",
    "direction": "b_to_a",
    "predicate": "uncertain",
    "applicability": "satisfied",
    "primary": "uncertain",
    "independent": {
      "outcome": "relation",
      "kind": "extends",
      "direction": "b_to_a"
    },
    "roles": {
      "a": "base_proposition",
      "b": "refined_proposition",
      "contrast": "same_proposition_with_material_detail"
    },
    "proof": {
      "source": "b",
      "a_modality": "fact",
      "b_modality": "fact",
      "conditions": "satisfied",
      "subject": "unlinked",
      "basis": "same_proposition_refined",
      "rivals": [
        {
          "kind": "duplicates",
          "reason": "unresolved",
          "a_evidence": 0,
          "b_evidence": 2
        },
        {
          "kind": "derived_from",
          "reason": "unresolved",
          "a_evidence": 0,
          "b_evidence": 2
        },
        {
          "kind": "supports",
          "reason": "unresolved",
          "a_evidence": 0,
          "b_evidence": 2
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:2af394b378f59a097c7e1680abcee09d031939e27ace453723f65bba2ab54e76",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 65,
          "quote": "Because the clean-checkout experiment revealed local-only passes,"
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:2af394b378f59a097c7e1680abcee09d031939e27ace453723f65bba2ab54e76",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 40,
          "quote": "Choosing the first verification template"
        },
        "role": "context"
      },
      {
        "claim": "cg2:4fe08ebe7c3ca934ef8e80226c0e16101c4618efaf568de308e647530d4a260b",
        "span": {
          "field": "body",
          "start_utf8": 160,
          "end_utf8": 356,
          "quote": "При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:4fe08ebe7c3ca934ef8e80226c0e16101c4618efaf568de308e647530d4a260b",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 63,
          "quote": "Резултат от повторяемите проверки"
        },
        "role": "context"
      }
    ],
    "reason": "ambiguous_primary",
    "reading": {
      "a": {
        "role": "base_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "b": {
        "role": "refined_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "link": "same_proposition_refined",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:2af394b378f59a097c7e1680abcee09d031939e27ace453723f65bba2ab54e76",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 65,
        "quote": "Because the clean-checkout experiment revealed local-only passes,"
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:2af394b378f59a097c7e1680abcee09d031939e27ace453723f65bba2ab54e76",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 40,
        "quote": "Choosing the first verification template"
      },
      "role": "context"
    },
    {
      "claim": "cg2:4fe08ebe7c3ca934ef8e80226c0e16101c4618efaf568de308e647530d4a260b",
      "span": {
        "field": "body",
        "start_utf8": 160,
        "end_utf8": 356,
        "quote": "При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:4fe08ebe7c3ca934ef8e80226c0e16101c4618efaf568de308e647530d4a260b",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 63,
        "quote": "Резултат от повторяемите проверки"
      },
      "role": "context"
    }
  ]
}
```

### Independent cause: Legitimate ambiguity / context loss
Both fail is anaphoric; explicit antecedent absent from selected context. Same experiment likely, but refinement direction between failure and local-only-pass reports needs complete first-sentence evidence. P4 unresolved rivals are defensible.

## P31: 27.2 ↔ 28.1
Candidate `ea0759e650257df2ad459a125d8f38cad225e96850bea3c5c50eaef8a89b7441` · relation `266c0335a0e25f71c5c189323a0ce086d7ce96b167292402ace2dedac97df7c9` · run `e08ee88ae9f2b5ea07399a058b2daf2183c5a201e0ab48a22928113dd1e5d5bc`
Proposed **supports / a_to_b**. Persisted **suggested / ambiguous_primary**.

### Source A: Резултат от повторяемите проверки
Revision `ef92212a-0c41-438e-8ca5-129bb12ae844`
> Две от седем промени в правилата за компилация минаха само в работното дърво на автора. При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване.

Selected claim: И двете се провалиха при чисто копие.

### Source B: Choosing the first verification template
Revision `f7bfc795-0029-451f-9030-974fe5ba5000`
> Because the clean-checkout experiment revealed local-only passes, the first review template should ask for the command, source revision, and exit status together. That decision comes from the experiment rather than a preference for longer reports.

Selected claim: The first review template should ask for the command, source revision, and exit status together, based on the clean-checkout experiment.

### Decisions
```json
{
  "drex": {
    "state": "classified",
    "detail": {
      "outcome": "no_relation"
    }
  },
  "drex_confidence": {
    "self_reported": 0.5506869798570911,
    "calibrated": null
  },
  "muse": {
    "state": "classified",
    "detail": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "a_to_b"
    }
  },
  "S2_reading": {
    "a": {
      "role": "observed_evidence",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0
      ]
    },
    "b": {
      "role": "supported_proposition",
      "assertion": 0,
      "additional_assertions": [],
      "context": [
        0,
        1,
        2
      ]
    },
    "link": "observation_bears_on_separate_proposition",
    "scope": "applicable"
  },
  "P4_native_assessment": {
    "attempt": "2208724f37e5623fe507e36d43ffb4c74b1bdabe731b66f9513f10f75bad3006",
    "kind": "supports",
    "direction": "a_to_b",
    "predicate": "satisfied",
    "applicability": "satisfied",
    "primary": "uncertain",
    "independent": {
      "outcome": "relation",
      "kind": "supports",
      "direction": "a_to_b"
    },
    "roles": {
      "a": "empirical_evidence",
      "b": "supported_proposition",
      "contrast": "distinct_evidence_for_proposition"
    },
    "proof": {
      "source": "a",
      "a_modality": "fact",
      "b_modality": "requirement",
      "conditions": "satisfied",
      "subject": "unlinked",
      "basis": "relevant_independent_evidence",
      "rivals": [
        {
          "kind": "extends",
          "reason": "separate_proposition",
          "a_evidence": 0,
          "b_evidence": 2
        },
        {
          "kind": "depends_on",
          "reason": "can_hold_without_target",
          "a_evidence": 0,
          "b_evidence": 2
        },
        {
          "kind": "derived_from",
          "reason": "no_inference_lineage",
          "a_evidence": 0,
          "b_evidence": 2
        }
      ]
    },
    "evidence": [
      {
        "claim": "cg2:4fe08ebe7c3ca934ef8e80226c0e16101c4618efaf568de308e647530d4a260b",
        "span": {
          "field": "body",
          "start_utf8": 160,
          "end_utf8": 356,
          "quote": "При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване."
        },
        "role": "premise"
      },
      {
        "claim": "cg2:4fe08ebe7c3ca934ef8e80226c0e16101c4618efaf568de308e647530d4a260b",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 63,
          "quote": "Резултат от повторяемите проверки"
        },
        "role": "context"
      },
      {
        "claim": "cg2:fce8752f8c1c90411dbd13aeb52a464de501165c212af3aa7167ad42ff2fa397",
        "span": {
          "field": "body",
          "start_utf8": 66,
          "end_utf8": 162,
          "quote": "the first review template should ask for the command, source revision, and exit status together."
        },
        "role": "assertion"
      },
      {
        "claim": "cg2:fce8752f8c1c90411dbd13aeb52a464de501165c212af3aa7167ad42ff2fa397",
        "span": {
          "field": "body",
          "start_utf8": 0,
          "end_utf8": 65,
          "quote": "Because the clean-checkout experiment revealed local-only passes,"
        },
        "role": "context"
      },
      {
        "claim": "cg2:fce8752f8c1c90411dbd13aeb52a464de501165c212af3aa7167ad42ff2fa397",
        "span": {
          "field": "body",
          "start_utf8": 163,
          "end_utf8": 247,
          "quote": "That decision comes from the experiment rather than a preference for longer reports."
        },
        "role": "context"
      },
      {
        "claim": "cg2:fce8752f8c1c90411dbd13aeb52a464de501165c212af3aa7167ad42ff2fa397",
        "span": {
          "field": "title",
          "start_utf8": 0,
          "end_utf8": 40,
          "quote": "Choosing the first verification template"
        },
        "role": "context"
      }
    ],
    "reason": "ambiguous_primary",
    "reading": {
      "a": {
        "role": "observed_evidence",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0
        ]
      },
      "b": {
        "role": "supported_proposition",
        "assertion": 0,
        "additional_assertions": [],
        "context": [
          0,
          1,
          2
        ]
      },
      "link": "observation_bears_on_separate_proposition",
      "scope": "applicable"
    }
  },
  "proposed_or_final_evidence": [
    {
      "claim": "cg2:4fe08ebe7c3ca934ef8e80226c0e16101c4618efaf568de308e647530d4a260b",
      "span": {
        "field": "body",
        "start_utf8": 160,
        "end_utf8": 356,
        "quote": "При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:4fe08ebe7c3ca934ef8e80226c0e16101c4618efaf568de308e647530d4a260b",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 63,
        "quote": "Резултат от повторяемите проверки"
      },
      "role": "context"
    },
    {
      "claim": "cg2:fce8752f8c1c90411dbd13aeb52a464de501165c212af3aa7167ad42ff2fa397",
      "span": {
        "field": "body",
        "start_utf8": 66,
        "end_utf8": 162,
        "quote": "the first review template should ask for the command, source revision, and exit status together."
      },
      "role": "assertion"
    },
    {
      "claim": "cg2:fce8752f8c1c90411dbd13aeb52a464de501165c212af3aa7167ad42ff2fa397",
      "span": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 65,
        "quote": "Because the clean-checkout experiment revealed local-only passes,"
      },
      "role": "context"
    },
    {
      "claim": "cg2:fce8752f8c1c90411dbd13aeb52a464de501165c212af3aa7167ad42ff2fa397",
      "span": {
        "field": "body",
        "start_utf8": 163,
        "end_utf8": 247,
        "quote": "That decision comes from the experiment rather than a preference for longer reports."
      },
      "role": "context"
    },
    {
      "claim": "cg2:fce8752f8c1c90411dbd13aeb52a464de501165c212af3aa7167ad42ff2fa397",
      "span": {
        "field": "title",
        "start_utf8": 0,
        "end_utf8": 40,
        "quote": "Choosing the first verification template"
      },
      "role": "context"
    }
  ]
}
```

### Independent cause: Wrong primary kind; subject-resolution failure
Experiment-to-template origin is explicit in source28. Reverse derived_from is stronger than supports; P4 lacks antecedent linkage for both failures and marks unlinked. Not safe to count as an additional accepted support edge.
