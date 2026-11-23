# Source and extraction audit
All 40 immutable current sources and 111 claims were reviewed. Numbering follows capture/revision insertion order, matching the live report. Source-supported judgments remain provisional pending owner adjudication. Original source is authoritative; metadata can be semantically wrong despite exact quotations.

## 1. Run ledger ownership
Object `db504733-99fa-411f-ae1a-b6dad2d6150a` · revision `d7fc459f-0db1-40c5-8f20-869360c230a1` · extractor `cg2.extraction.unique-quotes.muse.3`
> The control plane should assign one owner to each active workflow. The owner records transitions in a durable run ledger so a human can tell which agent was responsible when a run paused or failed.

Two body assertions retained. Owner-recording claim is compound (record + human accountability), but source purpose is preserved. No decisive omission.

### 1.1
The control plane should assign one owner to each active workflow.

ID `cg2:928dc794f256271eb3312a82cea28ffae5316ace607b0bffe01346ae4c7efd86`. requirement; asserted; positive. Subject: The control plane. Predicate: assign. Value: one owner to each active workflow.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 66,
      "quote": "The control plane should assign one owner to each active workflow."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [
    {
      "field": "body",
      "start_utf8": 45,
      "end_utf8": 65,
      "quote": "each active workflow"
    }
  ],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 1.2
The owner records transitions in a durable run ledger so a human can tell which agent was responsible when a run paused or failed.

ID `cg2:5637913fa0b4db0ed17d29426a7f4a0ff4515448394b8c3cdec7cd9fe1789f3c`. assertion; asserted; positive. Subject: The owner. Predicate: records. Value: transitions.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 67,
      "end_utf8": 197,
      "quote": "The owner records transitions in a durable run ledger so a human can tell which agent was responsible when a run paused or failed."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": {
    "field": "body",
    "start_utf8": 97,
    "end_utf8": 120,
    "quote": "in a durable run ledger"
  },
  "time": null,
  "context_group": null
}
```

## 2. Един отговорник за изпълнението
Object `344de1bf-db75-4dd8-b6ac-2dae79177af3` · revision `3211b980-b58d-4a0d-8cca-4aa3986dbfed` · extractor `cg2.extraction.unique-quotes.muse.3`
> За всеки активен работен процес контролният слой определя само един отговорник. Преходите се записват в устойчив журнал, за да се вижда кой агент е водил изпълнението при спиране или грешка.

Claim 2.1 is extracted from the title and restates ownership without workflow scope; weaker duplicate of 2.2. Body translated to English accurately. Requirement modality on descriptive journal sentence differs from English counterpart assertion, affecting strict comparison.

### 2.1
There is one owner for the execution.

ID `cg2:d1c19fdf9b95ad392420b33323742bbf09077ab8f07c804a76b41de82e36d6d5`. assertion; asserted; positive. Subject: изпълнението. Predicate: has. Value: Един отговорник.

```json
{
  "anchors": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 59,
      "quote": "Един отговорник за изпълнението"
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 2.2
For each active workflow the control layer determines only one owner.

ID `cg2:4db8054ba3f175a67a8519b26fcfb2c2237ccf99782792b086fe759cb738e0e3`. requirement; asserted; positive. Subject: контролният слой. Predicate: определя. Value: само един отговорник.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 147,
      "quote": "За всеки активен работен процес контролният слой определя само един отговорник."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 58,
      "quote": "За всеки активен работен процес"
    }
  ],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 2.3
Transitions are recorded in a durable journal so that it is visible which agent led the execution on stop or error.

ID `cg2:8fd020d0da4db7cbdac4471d991fd0fd6475813c381eab30914ea905d4ab9497`. requirement; asserted; positive. Subject: Преходите. Predicate: се записват. Value: в устойчив журнал, за да се вижда кой агент е водил изпълнението.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 148,
      "end_utf8": 348,
      "quote": "Преходите се записват в устойчив журнал, за да се вижда кой агент е водил изпълнението при спиране или грешка."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": {
    "source": {
      "field": "body",
      "start_utf8": 306,
      "end_utf8": 347,
      "quote": "при спиране или грешка"
    },
    "status": "unspecified"
  },
  "context_group": null
}
```

## 3. Handing a run to another worker
Object `2fdafdcd-4c39-4212-b187-4b237c29f7b4` · revision `c7f96b87-e367-40a5-b5fd-a479e2ae10cc` · extractor `cg2.extraction.unique-quotes.muse.3`
> A worker may hand a run to a replacement only after the run ledger contains a committed checkpoint. The replacement takes over from the checkpoint and writes the handoff with both worker identifiers and the last completed step.

Only-after checkpoint condition retained in 3.1. Claims 3.2/3.3 use replacement anaphora without explicit link to 3.1; full body retains scope. Handoff identifiers and completed step retained together.

### 3.1
A worker may hand a run to a replacement only after the run ledger contains a committed checkpoint.

ID `cg2:f69d9638bbacbd7ae5dbae6a8e8ffe4519ae37cd8e50fbfd424012853fb2591f`. possibility; asserted; positive. Subject: A worker. Predicate: hand a run to a replacement. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 99,
      "quote": "A worker may hand a run to a replacement only after the run ledger contains a committed checkpoint."
    }
  ],
  "context": [],
  "conditions": [
    {
      "kind": "only_when",
      "source": {
        "field": "body",
        "start_utf8": 41,
        "end_utf8": 98,
        "quote": "only after the run ledger contains a committed checkpoint"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 3.2
The replacement takes over from the checkpoint.

ID `cg2:836f3f1258afec3b30255a1350a57a9da618085627d0108f4880a29cfc24ac8a`. assertion; asserted; positive. Subject: The replacement. Predicate: takes over from the checkpoint. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 100,
      "end_utf8": 227,
      "quote": "The replacement takes over from the checkpoint and writes the handoff with both worker identifiers and the last completed step."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 3.3
The replacement writes the handoff with both worker identifiers and the last completed step.

ID `cg2:e92c206f448de4984559f0f3a01bbae3e8dac94daac38c79b6ae511121e44a09`. assertion; asserted; positive. Subject: The replacement. Predicate: writes the handoff. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 100,
      "end_utf8": 227,
      "quote": "The replacement takes over from the checkpoint and writes the handoff with both worker identifiers and the last completed step."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

## 4. Граница за паралелните работници
Object `3db150a4-d195-4e13-b73b-1f8df8b29dc2` · revision `b245ab6d-9065-477d-922a-4bf6b33485ec` · extractor `cg2.extraction.unique-quotes.muse.3`
> Първият пилот допуска до три едновременно активни агента в едно работно пространство. Проверките в изолирана среда могат да чакат на опашка, без да блокират писането на код на разработчика.

Three-agent, pilot and workspace qualifiers retained in statement. Queue nonblocking assertion retained; not evidence that slot reservation is necessary.

### 4.1
Първият пилот допуска до три едновременно активни агента в едно работно пространство.

ID `cg2:8df230caa572f542f7c5dd18f6a71256819dc28f2be0ffafb6cf626d511fafd8`. fact; asserted; positive. Subject: Първият пилот. Predicate: допуска. Value: до три едновременно активни агента.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 158,
      "quote": "Първият пилот допуска до три едновременно активни агента в едно работно пространство."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [
    {
      "field": "body",
      "start_utf8": 41,
      "end_utf8": 52,
      "quote": "до три"
    }
  ],
  "scope": {
    "field": "body",
    "start_utf8": 106,
    "end_utf8": 157,
    "quote": "в едно работно пространство"
  },
  "time": null,
  "context_group": null
}
```

### 4.2
Проверките в изолирана среда могат да чакат на опашка, без да блокират писането на код на разработчика.

ID `cg2:7910abcdde161790a37ad59bee60843bbb264156a264b281c1136de61aa01196`. possibility; asserted; positive. Subject: Проверките. Predicate: могат да чакат на опашка. Value: без да блокират писането на код на разработчика.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 159,
      "end_utf8": 347,
      "quote": "Проверките в изолирана среда могат да чакат на опашка, без да блокират писането на код на разработчика."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": {
    "field": "body",
    "start_utf8": 180,
    "end_utf8": 212,
    "quote": "в изолирана среда"
  },
  "time": null,
  "context_group": null
}
```

## 5. Queue starvation in the night build
Object `727883a6-8bb9-4b25-85f9-5957e89aa0d8` · revision `7e4d4e7f-06e1-42dc-92fa-bc7c54605be0` · extractor `cg2.extraction.unique-quotes.muse.3`
> In the October replay, long code checks occupied all three worker slots for 19 minutes. Short review jobs finished promptly after one slot was reserved for reviews, which supports keeping an explicit lane for short work during the pilot.

5.2 tags temporal after as only_when, strengthening sequence to exclusivity. 5.3 retains result context but omits pilot phrase from statement while anchor retains it. Compound scheduling rationale is recoverable from source.

### 5.1
In the October replay, long code checks occupied all three worker slots for 19 minutes.

ID `cg2:023c6d90762227bc165b4ebb8617f123fa6a11e9aac4189c58c6466bae6879d4`. fact; asserted; positive. Subject: long code checks. Predicate: occupied. Value: all three worker slots for 19 minutes..

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 87,
      "quote": "In the October replay, long code checks occupied all three worker slots for 19 minutes."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": {
    "source": {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 22,
      "quote": "In the October replay,"
    },
    "status": "unspecified"
  },
  "context_group": null
}
```

### 5.2
Short review jobs finished promptly after one slot was reserved for reviews,

ID `cg2:c2a04f8373e22ddb62f8c5f6135c6d80f5a36dd10717984b08b89560adc1bbb0`. fact; asserted; positive. Subject: Short review jobs. Predicate: finished promptly. Value: promptly.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 88,
      "end_utf8": 164,
      "quote": "Short review jobs finished promptly after one slot was reserved for reviews,"
    }
  ],
  "context": [],
  "conditions": [
    {
      "kind": "only_when",
      "source": {
        "field": "body",
        "start_utf8": 124,
        "end_utf8": 164,
        "quote": "after one slot was reserved for reviews,"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 5.3
keeping an explicit lane for short work during the pilot is supported.

ID `cg2:5a2efa7e04777a59c5980782f7ab08fb2ee29a23f1ce872eda2694da18d52501`. plan; asserted; positive. Subject: explicit lane for short work. Predicate: keeping. Value: keeping an explicit lane for short work.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 165,
      "end_utf8": 237,
      "quote": "which supports keeping an explicit lane for short work during the pilot."
    }
  ],
  "context": [
    {
      "field": "body",
      "start_utf8": 88,
      "end_utf8": 164,
      "quote": "Short review jobs finished promptly after one slot was reserved for reviews,"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": {
    "source": {
      "field": "body",
      "start_utf8": 220,
      "end_utf8": 237,
      "quote": "during the pilot."
    },
    "status": "proposed"
  },
  "context_group": "inference-basis"
}
```

## 6. Memory entries with provenance
Object `50e18864-07a5-46d0-8e2f-cfdaa6733f58` · revision `b871527e-0597-43ba-af05-fe9df54220e2` · extractor `cg2.extraction.unique-quotes.muse.3`
> Long-term team memory should record a source revision and the workspace that owns it. When a cited document changes, keep the old entry for history and remove it from the default context given to agents.

All three obligations retained. Split history/removal claims preserve document-change condition. No source relation to graph links is asserted merely because revision themes overlap.

### 6.1
Long-term team memory should record a source revision and the workspace that owns it.

ID `cg2:2b436c1a81097391d1606cddc48f259135e1382e4930875942d61d8b2b6b0397`. requirement; asserted; positive. Subject: Long-term team memory. Predicate: record. Value: a source revision and the workspace that owns it.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 85,
      "quote": "Long-term team memory should record a source revision and the workspace that owns it."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 6.2
When a cited document changes, keep the old entry for history.

ID `cg2:50bfa4591e61a3e02b56183646de095d925089fb69e0d0374a3a4038cc005477`. requirement; asserted; positive. Subject: unspecified agent. Predicate: keep. Value: the old entry for history.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 86,
      "end_utf8": 203,
      "quote": "When a cited document changes, keep the old entry for history and remove it from the default context given to agents."
    }
  ],
  "context": [],
  "conditions": [
    {
      "kind": "if",
      "source": {
        "field": "body",
        "start_utf8": 86,
        "end_utf8": 116,
        "quote": "When a cited document changes,"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 6.3
When a cited document changes, remove it from the default context given to agents.

ID `cg2:3e8a147994e2a0bdddc09c12e23f3ace1f5d8d6a2c7f37c1af7dc9067f7b376c`. requirement; asserted; negative. Subject: unspecified agent. Predicate: remove from. Value: it.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 86,
      "end_utf8": 203,
      "quote": "When a cited document changes, keep the old entry for history and remove it from the default context given to agents."
    }
  ],
  "context": [],
  "conditions": [
    {
      "kind": "if",
      "source": {
        "field": "body",
        "start_utf8": 86,
        "end_utf8": 116,
        "quote": "When a cited document changes,"
      }
    }
  ],
  "quantifiers": [],
  "scope": {
    "field": "body",
    "start_utf8": 167,
    "end_utf8": 202,
    "quote": "the default context given to agents"
  },
  "time": null,
  "context_group": null
}
```

## 7. Памет без валиден източник
Object `7e050e43-00f3-4d9f-bae7-6630ac1c4597` · revision `d5f8d940-2467-40a7-b544-6649d5f941a8` · extractor `cg2.extraction.unique-quotes.muse.3`
> Записът в екипната памет, който не сочи към точна ревизия в същото работно пространство, няма да се използва автоматично. Можем да го оставим в бележките за ръчен преглед, докато намерим оригиналния източник.

Invalid exact-revision/workspace restriction retained inside statement; not projected as condition. 7.2 title context alone does not resolve pronoun or until-source-found limitation, though anchor does. Memory is distinct from graph edges.

### 7.1
Записът в екипната памет, който не сочи към точна ревизия в същото работно пространство, няма да се използва автоматично.

ID `cg2:1d6a99295bfadee5e65ae7f56014b7251ac9dc9ed90734f7647ee550ae198b72`. assertion; asserted; negative. Subject: Записът в екипната памет. Predicate: will be used automatically. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 221,
      "quote": "Записът в екипната памет, който не сочи към точна ревизия в същото работно пространство, няма да се използва автоматично."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": {
    "field": "body",
    "start_utf8": 47,
    "end_utf8": 161,
    "quote": "който не сочи към точна ревизия в същото работно пространство,"
  },
  "time": null,
  "context_group": null
}
```

### 7.2
Можем да го оставим в бележките за ръчен преглед, докато намерим оригиналния източник.

ID `cg2:0a2417f99c6965b45fd41951a993e467ad0ba7f026bf4e29db4d5ee99bb2f1e5`. possibility; asserted; positive. Subject: we. Predicate: leave it in notes for manual review. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 222,
      "end_utf8": 380,
      "quote": "Можем да го оставим в бележките за ръчен преглед, докато намерим оригиналния източник."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 49,
      "quote": "Памет без валиден източник"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": {
    "source": {
      "field": "body",
      "start_utf8": 312,
      "end_utf8": 379,
      "quote": "докато намерим оригиналния източник"
    },
    "status": "proposed"
  },
  "context_group": "governing conclusion"
}
```

## 8. Graph edges as navigation
Object `0f7a95d5-64c2-4221-a560-3f5fd5dc1854` · revision `769f81a1-0310-4353-9277-942244096566` · extractor `cg2.extraction.unique-quotes.muse.3`
> Typed graph links should help developers find the source behind a decision. A dependency arrow belongs in the graph only after the source makes the prerequisite explicit. A search hit alone is useful for navigation but does not establish a dependency.

Four assertions retained, including search hits not proving dependency. Dependency prerequisite qualifier retained. Good negative-control source.

### 8.1
Typed graph links should help developers find the source behind a decision.

ID `cg2:8c9b68c6c38e122231eb90f353c3a06417b281deb8c1bdb92d99fad590830ce6`. requirement; asserted; positive. Subject: Typed graph links. Predicate: should help find. Value: the source behind a decision.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 75,
      "quote": "Typed graph links should help developers find the source behind a decision."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 8.2
A dependency arrow belongs in the graph only after the source makes the prerequisite explicit.

ID `cg2:771041727344b56ed124346716d1495e68794a1f395f079c30a201b7041283ef`. requirement; asserted; positive. Subject: A dependency arrow. Predicate: belongs. Value: in the graph.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 76,
      "end_utf8": 170,
      "quote": "A dependency arrow belongs in the graph only after the source makes the prerequisite explicit."
    }
  ],
  "context": [],
  "conditions": [
    {
      "kind": "only_when",
      "source": {
        "field": "body",
        "start_utf8": 121,
        "end_utf8": 169,
        "quote": "after the source makes the prerequisite explicit"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 8.3
A search hit alone is useful for navigation.

ID `cg2:4480ae7e3084539cc1a5ab87a48a4387128e0b0428182cae8ec3978c09529e95`. fact; asserted; positive. Subject: A search hit alone. Predicate: is useful. Value: for navigation.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 171,
      "end_utf8": 214,
      "quote": "A search hit alone is useful for navigation"
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 8.4
A search hit alone does not establish a dependency.

ID `cg2:df977738bfeeea6060ccb2d4c34edaa33f5bc017b10dd4affc99167ef9812718`. fact; asserted; negative. Subject: A search hit alone. Predicate: establish. Value: a dependency.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 219,
      "end_utf8": 251,
      "quote": "does not establish a dependency."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

## 9. Кога да пазим стара връзка
Object `5b8eac5f-11b2-4b74-9afd-5087fd327ee6` · revision `f5899569-7815-49d1-9e04-33705a9da333` · extractor `cg2.extraction.unique-quotes.muse.3`
> При редакция на документ старата връзка остава в историята с цитата от тогавашната ревизия. Текущият изглед показва връзката едва след проверка спрямо новия текст, дори заглавието да е същото.

Two body assertions retained, plus title question as claim 9.3. Even-same-title is marked exception although it is an emphatic non-exception. Comparison must use original source.

### 9.1
При редакция на документ старата връзка остава в историята с цитата от тогавашната ревизия.

ID `cg2:67c5af0c589bec83eff08b846281d3bd468d50ca905d2aaa3434200d70555afc`. fact; asserted; positive. Subject: старата връзка. Predicate: остава. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 168,
      "quote": "При редакция на документ старата връзка остава в историята с цитата от тогавашната ревизия."
    }
  ],
  "context": [],
  "conditions": [
    {
      "kind": "only_when",
      "source": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 45,
        "quote": "При редакция на документ"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 9.2
Текущият изглед показва връзката едва след проверка спрямо новия текст, дори заглавието да е същото.

ID `cg2:d4551afad91d1a6e7e57b40908564e61ecd3cd67525813ecd943ea2ae028cb60`. fact; asserted; positive. Subject: Текущият изглед. Predicate: показва. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 169,
      "end_utf8": 353,
      "quote": "Текущият изглед показва връзката едва след проверка спрямо новия текст, дори заглавието да е същото."
    }
  ],
  "context": [],
  "conditions": [
    {
      "kind": "only_when",
      "source": {
        "field": "body",
        "start_utf8": 240,
        "end_utf8": 300,
        "quote": "след проверка спрямо новия текст"
      }
    },
    {
      "kind": "exception",
      "source": {
        "field": "body",
        "start_utf8": 302,
        "end_utf8": 352,
        "quote": "дори заглавието да е същото"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 9.3
Кога да пазим стара връзка

ID `cg2:a25725710cb2abb139400aad2e3e1d16a3046b3c3b24a69a405057edc0add371`. question; uncertain; positive. Subject: unspecified speaker. Predicate: пазим. Value: None.

```json
{
  "anchors": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 48,
      "quote": "Кога да пазим стара връзка"
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

## 10. Локален индекс на техническите решения
Object `509f26a7-6b75-40ec-8ad5-e89ff6663274` · revision `323e444d-3739-48f0-991e-3c4b2bca654e` · extractor `cg2.extraction.unique-quotes.muse.3`
> Индексът съхранява резюмета на решения, за да намираме темите и когато точните думи са различни. При конфликт отваряме оригиналния документ; резюмето служи за търсене и не може да замени доказателството.

Translation faithful at statement level. 10.1 incorrectly maps even when words differ into only_when, implying storage only in that case. Summary not replacing evidence preserves preceding conflict context.

### 10.1
The index stores summaries of decisions in order to find the topics even when the exact words are different.

ID `cg2:e24b7250d44ddb793dbe36981f56b16981b5847ccebee06a534681ad588c81ca`. fact; asserted; positive. Subject: Индексът. Predicate: съхранява. Value: резюмета на решения.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 176,
      "quote": "Индексът съхранява резюмета на решения, за да намираме темите и когато точните думи са различни."
    }
  ],
  "context": [],
  "conditions": [
    {
      "kind": "only_when",
      "source": {
        "field": "body",
        "start_utf8": 117,
        "end_utf8": 175,
        "quote": "когато точните думи са различни"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 10.2
In case of conflict, we open the original document.

ID `cg2:fc2b88ba3a2d97fe3e075b746672483cc41d8dccbea2e952a3fe7f6b5ddcf321`. requirement; asserted; positive. Subject: we. Predicate: отваряме. Value: оригиналния документ.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 177,
      "end_utf8": 258,
      "quote": "При конфликт отваряме оригиналния документ;"
    }
  ],
  "context": [],
  "conditions": [
    {
      "kind": "only_when",
      "source": {
        "field": "body",
        "start_utf8": 177,
        "end_utf8": 200,
        "quote": "При конфликт"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 10.3
The summary serves for searching.

ID `cg2:1a347bac955c10e5cd9ec0c77032b9d08f21c88625a8bcdbb2b0c38f7ea883a3`. fact; asserted; positive. Subject: резюмето. Predicate: служи. Value: за търсене.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 259,
      "end_utf8": 373,
      "quote": "резюмето служи за търсене и не може да замени доказателството."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 10.4
The summary cannot replace the evidence.

ID `cg2:213cc4f19fcfdb76abbf748dad0db794e7b256c34bd5741e6e51f4a2e577e617`. fact; asserted; negative. Subject: резюмето. Predicate: може да замени. Value: доказателството.

```json
{
  "anchors": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 72,
      "quote": "Локален индекс на техническите решения"
    },
    {
      "field": "body",
      "start_utf8": 259,
      "end_utf8": 373,
      "quote": "резюмето служи за търсене и не може да замени доказателството."
    }
  ],
  "context": [
    {
      "field": "body",
      "start_utf8": 177,
      "end_utf8": 258,
      "quote": "При конфликт отваряме оригиналния документ;"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

## 11. Offline demo baseline
Object `77dc711f-f039-4ff3-a978-414dd6ce4d9e` · revision `f18fb934-fa49-4bf6-b94a-e74d0d7cc16a` · extractor `cg2.extraction.unique-quotes.muse.3`
> The onboarding demo must open a saved workspace, browse cached notes, and queue a new capture without internet access. This baseline applies to the default demo profile on the company laptop.

Splits three offline capabilities correctly and attaches default company-laptop scope as context. 11.4 repeats scope alone. Without internet marked only_when can suggest exclusive rather than capability-testing context.

### 11.1
The onboarding demo must open a saved workspace without internet access, for the default demo profile on the company laptop.

ID `cg2:426ca9c82c7c3a99212f4de5158bda201be16150b89082a404dd8570a14b4cdb`. requirement; asserted; positive. Subject: The onboarding demo. Predicate: open. Value: a saved workspace.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 118,
      "quote": "The onboarding demo must open a saved workspace, browse cached notes, and queue a new capture without internet access."
    }
  ],
  "context": [
    {
      "field": "body",
      "start_utf8": 119,
      "end_utf8": 191,
      "quote": "This baseline applies to the default demo profile on the company laptop."
    }
  ],
  "conditions": [
    {
      "kind": "only_when",
      "source": {
        "field": "body",
        "start_utf8": 94,
        "end_utf8": 117,
        "quote": "without internet access"
      }
    }
  ],
  "quantifiers": [],
  "scope": {
    "field": "body",
    "start_utf8": 144,
    "end_utf8": 190,
    "quote": "the default demo profile on the company laptop"
  },
  "time": null,
  "context_group": "default demo profile"
}
```

### 11.2
The onboarding demo must browse cached notes without internet access, for the default demo profile on the company laptop.

ID `cg2:0ab3a121749ec42c586c83924d343347fc182f553bab99676d7808b9b95f0367`. requirement; asserted; positive. Subject: The onboarding demo. Predicate: browse. Value: cached notes.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 118,
      "quote": "The onboarding demo must open a saved workspace, browse cached notes, and queue a new capture without internet access."
    }
  ],
  "context": [
    {
      "field": "body",
      "start_utf8": 119,
      "end_utf8": 191,
      "quote": "This baseline applies to the default demo profile on the company laptop."
    }
  ],
  "conditions": [
    {
      "kind": "only_when",
      "source": {
        "field": "body",
        "start_utf8": 94,
        "end_utf8": 117,
        "quote": "without internet access"
      }
    }
  ],
  "quantifiers": [],
  "scope": {
    "field": "body",
    "start_utf8": 144,
    "end_utf8": 190,
    "quote": "the default demo profile on the company laptop"
  },
  "time": null,
  "context_group": "default demo profile"
}
```

### 11.3
The onboarding demo must queue a new capture without internet access, for the default demo profile on the company laptop.

ID `cg2:4e4854293e68b9f165f566b763086f02ee6553df5a2bc3b7fa00b9ce4c71cc27`. requirement; asserted; positive. Subject: The onboarding demo. Predicate: queue. Value: a new capture.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 118,
      "quote": "The onboarding demo must open a saved workspace, browse cached notes, and queue a new capture without internet access."
    }
  ],
  "context": [
    {
      "field": "body",
      "start_utf8": 119,
      "end_utf8": 191,
      "quote": "This baseline applies to the default demo profile on the company laptop."
    }
  ],
  "conditions": [
    {
      "kind": "only_when",
      "source": {
        "field": "body",
        "start_utf8": 94,
        "end_utf8": 117,
        "quote": "without internet access"
      }
    }
  ],
  "quantifiers": [],
  "scope": {
    "field": "body",
    "start_utf8": 144,
    "end_utf8": 190,
    "quote": "the default demo profile on the company laptop"
  },
  "time": null,
  "context_group": "default demo profile"
}
```

### 11.4
This baseline applies to the default demo profile on the company laptop.

ID `cg2:451a9ca683376e5e5069f90bf48ca366a967871b2ad024e07dbaf68f14aa1af2`. fact; asserted; positive. Subject: This baseline. Predicate: applies to. Value: the default demo profile on the company laptop.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 119,
      "end_utf8": 191,
      "quote": "This baseline applies to the default demo profile on the company laptop."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": {
    "field": "body",
    "start_utf8": 144,
    "end_utf8": 190,
    "quote": "the default demo profile on the company laptop"
  },
  "time": null,
  "context_group": null
}
```

## 12. Студен старт на демонстрацията
Object `c36c01b0-8721-48e6-bcc1-acae5b50782e` · revision `80bbdf09-8890-4ca2-92db-8ea3c4cb951a` · extractor `cg2.extraction.unique-quotes.muse.3`
> В базовия демонстрационен профил на служебния лаптоп записаният проект не трябва да се отваря, докато не мине онлайн проверка на сесията. Това важи и ако бележките вече са кеширани.

12.1 statement drops company-laptop phrase and context includes only title, but assertion anchor and source retain it. Until online validation is correctly visible in text; metadata only_when is semantically awkward. 12.2 retains antecedent context.

### 12.1
В базовия демонстрационен профил записаният проект не трябва да се отваря, докато не мине онлайн проверка на сесията.

ID `cg2:bc9c7dbf8266f2041269f92b23c67fa4d63e75d0e6eb81adbdf741beea14463e`. prohibition; asserted; negative. Subject: записаният проект. Predicate: не трябва да се отваря. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 252,
      "quote": "В базовия демонстрационен профил на служебния лаптоп записаният проект не трябва да се отваря, докато не мине онлайн проверка на сесията."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 57,
      "quote": "Студен старт на демонстрацията"
    }
  ],
  "conditions": [
    {
      "kind": "only_when",
      "source": {
        "field": "body",
        "start_utf8": 175,
        "end_utf8": 251,
        "quote": "докато не мине онлайн проверка на сесията"
      }
    }
  ],
  "quantifiers": [],
  "scope": {
    "field": "body",
    "start_utf8": 0,
    "end_utf8": 98,
    "quote": "В базовия демонстрационен профил на служебния лаптоп"
  },
  "time": null,
  "context_group": "demo-start"
}
```

### 12.2
Забраната за отваряне преди онлайн проверка важи и ако бележките вече са кеширани.

ID `cg2:7b08a179d3b8bdb972c67c6be9c568aa2e863bd691f8dbb95f587fde201710cc`. assertion; asserted; positive. Subject: Това. Predicate: важи. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 253,
      "end_utf8": 331,
      "quote": "Това важи и ако бележките вече са кеширани."
    }
  ],
  "context": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 252,
      "quote": "В базовия демонстрационен профил на служебния лаптоп записаният проект не трябва да се отваря, докато не мине онлайн проверка на сесията."
    },
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 57,
      "quote": "Студен старт на демонстрацията"
    }
  ],
  "conditions": [
    {
      "kind": "if",
      "source": {
        "field": "body",
        "start_utf8": 274,
        "end_utf8": 330,
        "quote": "ако бележките вече са кеширани"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": "demo-start"
}
```

## 13. Offline queue with idempotent replay
Object `da6a4ec4-4913-4bb2-b1e9-03a8473f6f41` · revision `c5ae7953-0b49-4be5-912d-7388f1ba8994` · extractor `cg2.extraction.unique-quotes.muse.3`
> Every offline capture gets an identifier before it enters the local queue. When the connection returns, replay must reuse that identifier so interrupted sync cannot create two copies of the same capture.

Identifier assignment and replay obligation retained. 13.3 turns purpose so interrupted sync cannot duplicate into a standalone capability with reversed context. Needs causal-preservation review; full body still available.

### 13.1
Every offline capture gets an identifier before it enters the local queue.

ID `cg2:d6c0b901a72a31d88c496894f5f3c8a3e24d3ba01016735aeb7f2b850318fefa`. requirement; asserted; positive. Subject: Every offline capture. Predicate: gets. Value: an identifier.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 74,
      "quote": "Every offline capture gets an identifier before it enters the local queue."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 21,
      "quote": "Every offline capture"
    }
  ],
  "scope": null,
  "time": {
    "source": {
      "field": "body",
      "start_utf8": 41,
      "end_utf8": 73,
      "quote": "before it enters the local queue"
    },
    "status": "unspecified"
  },
  "context_group": null
}
```

### 13.2
When the connection returns, replay must reuse that identifier.

ID `cg2:ce131cb7b3d50a637cdd481f55fe9c39fe710ef0d4968d3167c1f5bc0f4999f4`. requirement; asserted; positive. Subject: replay. Predicate: must reuse. Value: that identifier.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 75,
      "end_utf8": 203,
      "quote": "When the connection returns, replay must reuse that identifier so interrupted sync cannot create two copies of the same capture."
    }
  ],
  "context": [
    {
      "field": "body",
      "start_utf8": 138,
      "end_utf8": 202,
      "quote": "so interrupted sync cannot create two copies of the same capture"
    }
  ],
  "conditions": [
    {
      "kind": "if",
      "source": {
        "field": "body",
        "start_utf8": 75,
        "end_utf8": 102,
        "quote": "When the connection returns"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": "purpose"
}
```

### 13.3
Interrupted sync cannot create two copies of the same capture.

ID `cg2:220455478cb2b5c54962760e307f5fbf94c2d08871b6c75cc054f52ed02063cf`. possibility; asserted; negative. Subject: interrupted sync. Predicate: can create. Value: two copies of the same capture.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 138,
      "end_utf8": 202,
      "quote": "so interrupted sync cannot create two copies of the same capture"
    }
  ],
  "context": [
    {
      "field": "body",
      "start_utf8": 75,
      "end_utf8": 137,
      "quote": "When the connection returns, replay must reuse that identifier"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": "inference-basis"
}
```

## 14. Локален модел за кратки обобщения
Object `71b19a3d-458b-443f-be22-7ff8c1d07338` · revision `b98a784e-bebc-4fbd-98c9-ebeb77d0a94b` · extractor `cg2.extraction.unique-quotes.muse.3`
> Компактният локален модел е достатъчен за кратко резюме на един файл без интернет. При няколко дълги файла показваме, че контекстът е ограничен, и запазваме черновата за по-късна обработка.

14.1 retains single-file offline sufficiency. 14.2 changes showing that context is limited into asserting context is limited; drops UI signaling action as a selected proposition. 14.3 retains multi-long-file condition. Strong support from idea15 still expressible.

### 14.1
Компактният локален модел е достатъчен за кратко резюме на един файл без интернет.

ID `cg2:e5c4831db2478237a9b4b6c825e3e760348325a906b4048fa495858bf42a3d16`. assertion; asserted; positive. Subject: Компактният локален модел. Predicate: е достатъчен за. Value: кратко резюме на един файл без интернет.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 151,
      "quote": "Компактният локален модел е достатъчен за кратко резюме на един файл без интернет."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 151,
      "quote": "Компактният локален модел е достатъчен за кратко резюме на един файл без интернет."
    }
  ],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 14.2
контекстът е ограничен

ID `cg2:34e3fe56ca6aa0d2878021394d24dc30538dca5b5c6597b262a48cbc75a4be32`. assertion; asserted; positive. Subject: контекстът. Predicate: показваме, че е. Value: ограничен.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 152,
      "end_utf8": 346,
      "quote": "При няколко дълги файла показваме, че контекстът е ограничен, и запазваме черновата за по-късна обработка."
    }
  ],
  "context": [],
  "conditions": [
    {
      "kind": "if",
      "source": {
        "field": "body",
        "start_utf8": 152,
        "end_utf8": 195,
        "quote": "При няколко дълги файла"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 14.3
запазваме черновата за по-късна обработка

ID `cg2:9dc06fd617a2789cf1164fbdf3fb91c2d5c0cd464b83c6085e32180fd59287c8`. assertion; asserted; positive. Subject: ние. Predicate: запазваме за. Value: за по-късна обработка.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 152,
      "end_utf8": 346,
      "quote": "При няколко дълги файла показваме, че контекстът е ограничен, и запазваме черновата за по-късна обработка."
    }
  ],
  "context": [],
  "conditions": [
    {
      "kind": "if",
      "source": {
        "field": "body",
        "start_utf8": 152,
        "end_utf8": 195,
        "quote": "При няколко дълги файла"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

## 15. Laptop pilot observations
Object `c7351eba-ade8-4b9f-b1c0-7d967371d0ad` · revision `ce068c76-768b-4b28-85b5-8854c3bfa6c3` · extractor `cg2.extraction.unique-quotes.muse.3`
> On six company laptops, the local model completed 31 of 32 single-file summaries without a connection. Three multi-file summaries cut important context, so the pilot supports making single-file summaries the initial offline feature.

Counts and six-laptop scope retained. 15.3 keeps context of multi-file failures but omits single-file-success sentence from explicit context. Full source prevents irreversible loss. without connection mapped only_when is overexclusive metadata.

### 15.1
The local model completed 31 of 32 single-file summaries without a connection on six company laptops.

ID `cg2:15699088ba44b92f35bf518058d3fec33fb9a1e7b262c7314fbda18e03cf5a49`. fact; asserted; positive. Subject: the local model. Predicate: completed. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 102,
      "quote": "On six company laptops, the local model completed 31 of 32 single-file summaries without a connection."
    }
  ],
  "context": [],
  "conditions": [
    {
      "kind": "only_when",
      "source": {
        "field": "body",
        "start_utf8": 81,
        "end_utf8": 101,
        "quote": "without a connection"
      }
    }
  ],
  "quantifiers": [
    {
      "field": "body",
      "start_utf8": 50,
      "end_utf8": 80,
      "quote": "31 of 32 single-file summaries"
    }
  ],
  "scope": {
    "field": "body",
    "start_utf8": 0,
    "end_utf8": 23,
    "quote": "On six company laptops,"
  },
  "time": null,
  "context_group": null
}
```

### 15.2
Three multi-file summaries cut important context.

ID `cg2:ae85c258a258226102bf80c74b2a1ffa88429ebe295adb50dbc713b15955e510`. fact; asserted; positive. Subject: Three multi-file summaries. Predicate: cut. Value: important context.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 103,
      "end_utf8": 152,
      "quote": "Three multi-file summaries cut important context,"
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [
    {
      "field": "body",
      "start_utf8": 103,
      "end_utf8": 129,
      "quote": "Three multi-file summaries"
    }
  ],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 15.3
The pilot supports making single-file summaries the initial offline feature.

ID `cg2:7b018e8f8596269e45d2bc839b2733cc41a24f414a876cf07be48d920b941098`. plan; asserted; positive. Subject: the pilot. Predicate: supports making. Value: making single-file summaries the initial offline feature.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 156,
      "end_utf8": 232,
      "quote": "the pilot supports making single-file summaries the initial offline feature."
    }
  ],
  "context": [
    {
      "field": "body",
      "start_utf8": 103,
      "end_utf8": 152,
      "quote": "Three multi-file summaries cut important context,"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": "inference-basis"
}
```

## 16. Cloud escalation consent
Object `dc8efcc8-1105-489e-a4b7-37fde4057132` · revision `64713f15-cd22-4e3b-a0e7-cfe08b405dc2` · extractor `cg2.extraction.unique-quotes.muse.3`
> Cloud inference is permitted only after the developer sees the intended provider and approves the source exposure. Workspace setup can remember a model choice, but it cannot authorize future cloud requests.

Cloud-exposure/provider approval and settings limits retained. Permission claim encoded possibility; 16.3 negative statement also possibility. This can create modality conflicts with equivalent Bulgarian assertion.

### 16.1
Cloud inference is permitted only after the developer sees the intended provider and approves the source exposure.

ID `cg2:1bc64f6f4e074838e9189bc593a12881d9dfd25e0b711cda5c89050bedf1add0`. possibility; asserted; positive. Subject: Cloud inference. Predicate: is permitted. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 114,
      "quote": "Cloud inference is permitted only after the developer sees the intended provider and approves the source exposure."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 24,
      "quote": "Cloud escalation consent"
    }
  ],
  "conditions": [
    {
      "kind": "only_when",
      "source": {
        "field": "body",
        "start_utf8": 40,
        "end_utf8": 80,
        "quote": "the developer sees the intended provider"
      }
    },
    {
      "kind": "only_when",
      "source": {
        "field": "body",
        "start_utf8": 85,
        "end_utf8": 113,
        "quote": "approves the source exposure"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": "Cloud escalation consent"
}
```

### 16.2
Workspace setup can remember a model choice.

ID `cg2:e397d16850a55a1e87b3d91218afdb7625834f44aa18e05240107058e7f3c6cd`. possibility; asserted; positive. Subject: Workspace setup. Predicate: can remember. Value: a model choice.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 115,
      "end_utf8": 206,
      "quote": "Workspace setup can remember a model choice, but it cannot authorize future cloud requests."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 24,
      "quote": "Cloud escalation consent"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": "Cloud escalation consent"
}
```

### 16.3
Workspace setup cannot authorize future cloud requests.

ID `cg2:29ff2359edb94a8c831ab2867e280222c86094c5815f73dee4e069e4a31e3648`. possibility; asserted; negative. Subject: Workspace setup. Predicate: cannot authorize. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 164,
      "end_utf8": 205,
      "quote": "it cannot authorize future cloud requests"
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 24,
      "quote": "Cloud escalation consent"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": {
    "field": "body",
    "start_utf8": 184,
    "end_utf8": 205,
    "quote": "future cloud requests"
  },
  "time": null,
  "context_group": "Cloud escalation consent"
}
```

## 17. Граница на съгласието при облачна заявка
Object `ea646ff3-4ca9-4851-af93-f82645e6c069` · revision `10e5629f-50bb-4ef7-a690-c2e34dc13dcf` · extractor `cg2.extraction.unique-quotes.muse.3`
> Изборът на облачен модел в настройките не е разрешение да изпратим файлове. Преди изпълнението човекът трябва да види кой доставчик ще получи контекста и да потвърди за конкретната задача.

File-exposure denial retained. Provider visibility and concrete-task confirmation split into separate obligations; no individual claim duplicates all conjunctions of 16.1. 17.1/16.3 preserve clear settings-permission equivalence.

### 17.1
Изборът на облачен модел в настройките не е разрешение да изпратим файлове.

ID `cg2:54982ac8f5bca90ecf84486bae0c217a905b041046e2cfaa84bf27041a1f370a`. assertion; asserted; negative. Subject: Изборът на облачен модел в настройките. Predicate: е разрешение да изпратим файлове. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 138,
      "quote": "Изборът на облачен модел в настройките не е разрешение да изпратим файлове."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 75,
      "quote": "Граница на съгласието при облачна заявка"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": "title"
}
```

### 17.2
Преди изпълнението човекът трябва да види кой доставчик ще получи контекста.

ID `cg2:7c4ffe257791cc40dbbe691a3e1c21e6f640f3cb4164e2933bcd682338855324`. requirement; asserted; positive. Subject: човекът. Predicate: трябва да види. Value: кой доставчик ще получи контекста.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 139,
      "end_utf8": 346,
      "quote": "Преди изпълнението човекът трябва да види кой доставчик ще получи контекста и да потвърди за конкретната задача."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 75,
      "quote": "Граница на съгласието при облачна заявка"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": {
    "source": {
      "field": "body",
      "start_utf8": 139,
      "end_utf8": 174,
      "quote": "Преди изпълнението"
    },
    "status": "proposed"
  },
  "context_group": "title"
}
```

### 17.3
Преди изпълнението човекът трябва да потвърди за конкретната задача.

ID `cg2:c193a338acd876a25e836b69e0a4b9baff99b6a31967ab0fe881bdc568455d50`. requirement; asserted; positive. Subject: човекът. Predicate: трябва да потвърди. Value: за конкретната задача.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 139,
      "end_utf8": 346,
      "quote": "Преди изпълнението човекът трябва да види кой доставчик ще получи контекста и да потвърди за конкретната задача."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 75,
      "quote": "Граница на съгласието при облачна заявка"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": {
    "field": "body",
    "start_utf8": 305,
    "end_utf8": 345,
    "quote": "за конкретната задача"
  },
  "time": {
    "source": {
      "field": "body",
      "start_utf8": 139,
      "end_utf8": 174,
      "quote": "Преди изпълнението"
    },
    "status": "proposed"
  },
  "context_group": "title"
}
```

## 18. Old default review path
Object `930f6080-4afd-436b-ae7a-107c8173c5fd` · revision `1fdeffc2-83f3-48c3-aafe-06022e2f2a66` · extractor `cg2.extraction.unique-quotes.muse.3`
> The August design sent every code review through the larger cloud model. That gave us a uniform baseline, but it made small formatting changes cost as much to initiate as changes to the release logic.

August temporal scope retained in statement. 18.2/18.3 leave That/It without explicit context; anchor/source identifies route. No extraction loss prevents supersedes with idea19.

### 18.1
The August design sent every code review through the larger cloud model.

ID `cg2:df2d02a6867d983017c0fe17d693ae2800da93679838a2f4ff4b442a26064b40`. fact; asserted; positive. Subject: The August design. Predicate: sent through the larger cloud model. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 72,
      "quote": "The August design sent every code review through the larger cloud model."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 23,
      "quote": "Old default review path"
    }
  ],
  "conditions": [],
  "quantifiers": [
    {
      "field": "body",
      "start_utf8": 23,
      "end_utf8": 40,
      "quote": "every code review"
    }
  ],
  "scope": null,
  "time": {
    "source": {
      "field": "body",
      "start_utf8": 4,
      "end_utf8": 10,
      "quote": "August"
    },
    "status": "unspecified"
  },
  "context_group": null
}
```

### 18.2
That gave us a uniform baseline.

ID `cg2:8eba8a4a1ec81059dedc9bb197cf4ba4c30711e97872e677ccec6486826da16b`. fact; asserted; positive. Subject: That. Predicate: gave us a uniform baseline. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 73,
      "end_utf8": 105,
      "quote": "That gave us a uniform baseline,"
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 18.3
It made small formatting changes cost as much to initiate as changes to the release logic.

ID `cg2:0a7eafb1ffad83d30784a37bfbc665e93d2efb9d895b281e815733ccfd656f2f`. fact; asserted; positive. Subject: it. Predicate: made cost as much to initiate as changes to the release logic. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 110,
      "end_utf8": 200,
      "quote": "it made small formatting changes cost as much to initiate as changes to the release logic."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

## 19. Нов маршрут за преглед
Object `ed36689b-780a-416f-9d03-bd6fc1b91841` · revision `46f26e32-0a54-4947-9e41-0ea9942cfbf5` · extractor `cg2.extraction.unique-quotes.muse.3`
> Ноемврийското решение отменя августовския маршрут за преглед на всяка промяна през големия облачен модел. Оттук нататък локалните проверки са първи, а облачният модел се използва само за нерешени въпроси след потвърждение.

Explicit cancellation, local-first replacement and confirmed unresolved-only cloud use all retained. No extraction defect explains omission of 19.1/18.1.

### 19.1
Ноемврийското решение отменя августовския маршрут за преглед на всяка промяна през големия облачен модел.

ID `cg2:522a31827cecab681867acc086239406ac08f4e8e669b2e667aeeb953f6a81a2`. fact; asserted; positive. Subject: Ноемврийското решение. Predicate: отменя. Value: августовския маршрут за преглед на всяка промяна през големия облачен модел.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 196,
      "quote": "Ноемврийското решение отменя августовския маршрут за преглед на всяка промяна през големия облачен модел."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [
    {
      "field": "body",
      "start_utf8": 120,
      "end_utf8": 145,
      "quote": "всяка промяна"
    }
  ],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 19.2
Оттук нататък локалните проверки са първи.

ID `cg2:3ba6f3e54a7f97eae63e04c6a1e55a43da5c0110337859d19ac479c157c407d8`. requirement; asserted; positive. Subject: локалните проверки. Predicate: са първи. Value: първи.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 197,
      "end_utf8": 411,
      "quote": "Оттук нататък локалните проверки са първи, а облачният модел се използва само за нерешени въпроси след потвърждение."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": {
    "source": {
      "field": "body",
      "start_utf8": 197,
      "end_utf8": 222,
      "quote": "Оттук нататък"
    },
    "status": "active"
  },
  "context_group": null
}
```

### 19.3
Облачният модел се използва само за нерешени въпроси след потвърждение.

ID `cg2:2699114c0f592c2073304407ca269f8b85d938148057b746bf15d8308ee46549`. requirement; asserted; positive. Subject: облачният модел. Predicate: се използва. Value: само за нерешени въпроси след потвърждение.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 197,
      "end_utf8": 411,
      "quote": "Оттук нататък локалните проверки са първи, а облачният модел се използва само за нерешени въпроси след потвърждение."
    }
  ],
  "context": [],
  "conditions": [
    {
      "kind": "only_when",
      "source": {
        "field": "body",
        "start_utf8": 331,
        "end_utf8": 410,
        "quote": "само за нерешени въпроси след потвърждение"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": {
    "source": {
      "field": "body",
      "start_utf8": 197,
      "end_utf8": 222,
      "quote": "Оттук нататък"
    },
    "status": "active"
  },
  "context_group": null
}
```

## 20. Резерв при прекъсната заявка
Object `452742b1-4bb2-498a-b336-706d3c78e275` · revision `7eef51f9-fe94-4984-ad0f-fb37b61d7dce` · extractor `cg2.extraction.unique-quotes.muse.3`
> При прекъсване след изпращане държим резерва до изясняване на потреблението. Ако доставчикът върне надеждни данни, освобождаваме само неизползваната част и пазим отделно сумата по конфигурираната тарифа.

20.2 selects releasing unused reservation but never selects keeping configured-tariff sum separately. Anchor contains both, so original remains readable, but no separate selectable claim represents that accounting obligation.

### 20.1
При прекъсване след изпращане държим резерва до изясняване на потреблението.

ID `cg2:a69bc159c7f01486947828682169111d31b780d501047fa1e3b9eeaf61b1b10e`. plan; asserted; positive. Subject: ние. Predicate: държим. Value: резерва.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 142,
      "quote": "При прекъсване след изпращане държим резерва до изясняване на потреблението."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 53,
      "quote": "Резерв при прекъсната заявка"
    }
  ],
  "conditions": [
    {
      "kind": "if",
      "source": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 55,
        "quote": "При прекъсване след изпращане"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": {
    "source": {
      "field": "body",
      "start_utf8": 84,
      "end_utf8": 141,
      "quote": "до изясняване на потреблението"
    },
    "status": "active"
  },
  "context_group": "reserve-interrupted-request"
}
```

### 20.2
Ако доставчикът върне надеждни данни, освобождаваме само неизползваната част.

ID `cg2:1495e99fb0de730ef5399897238acd842d4addc5039a0a199b0937d8c2ecc777`. plan; asserted; positive. Subject: ние. Predicate: освобождаваме. Value: само неизползваната част.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 143,
      "end_utf8": 378,
      "quote": "Ако доставчикът върне надеждни данни, освобождаваме само неизползваната част и пазим отделно сумата по конфигурираната тарифа."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 53,
      "quote": "Резерв при прекъсната заявка"
    }
  ],
  "conditions": [
    {
      "kind": "if",
      "source": {
        "field": "body",
        "start_utf8": 143,
        "end_utf8": 211,
        "quote": "Ако доставчикът върне надеждни данни"
      }
    }
  ],
  "quantifiers": [
    {
      "field": "body",
      "start_utf8": 240,
      "end_utf8": 286,
      "quote": "само неизползваната част"
    }
  ],
  "scope": null,
  "time": null,
  "context_group": "reserve-interrupted-request"
}
```

## 21. Source boundaries for agent tools
Object `be37fdbe-e051-4c2a-88ea-65fd474d2aaf` · revision `81b17e85-cd0c-4101-b4ba-8064a89b8f3d` · extractor `cg2.extraction.unique-quotes.muse.3`
> An agent may read a source only while the project still owns it and the workspace permission remains active. Cached search results do not carry permission forward after a document is moved or access is revoked.

Both source ownership and workspace permission conditions retained. OR branches moved/revoked become two if entries, whose conjunction is not defined; statement/source preserve OR. Read permission encoded possibility rather than requirement.

### 21.1
An agent may read a source only while the project still owns it and the workspace permission remains active.

ID `cg2:e0dd156a30b43eb05aa6829649873506ef62d0ca68c1be9ad546e40aae6aa7ae`. possibility; asserted; positive. Subject: An agent. Predicate: may read. Value: a source.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 108,
      "quote": "An agent may read a source only while the project still owns it and the workspace permission remains active."
    }
  ],
  "context": [],
  "conditions": [
    {
      "kind": "only_when",
      "source": {
        "field": "body",
        "start_utf8": 38,
        "end_utf8": 63,
        "quote": "the project still owns it"
      }
    },
    {
      "kind": "only_when",
      "source": {
        "field": "body",
        "start_utf8": 68,
        "end_utf8": 107,
        "quote": "the workspace permission remains active"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 21.2
Cached search results do not carry permission forward after a document is moved or access is revoked.

ID `cg2:bf8b3698ca8f3f99363fbfc01787837f61e8ca564d8e2637b8308d7f7b49c99a`. assertion; asserted; negative. Subject: Cached search results. Predicate: do not carry permission forward. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 109,
      "end_utf8": 210,
      "quote": "Cached search results do not carry permission forward after a document is moved or access is revoked."
    }
  ],
  "context": [],
  "conditions": [
    {
      "kind": "if",
      "source": {
        "field": "body",
        "start_utf8": 163,
        "end_utf8": 188,
        "quote": "after a document is moved"
      }
    },
    {
      "kind": "if",
      "source": {
        "field": "body",
        "start_utf8": 192,
        "end_utf8": 209,
        "quote": "access is revoked"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

## 22. Смяна на достъпа по време на работа
Object `871fcf7b-7b0b-4d8a-b930-ec4ee9971276` · revision `8a192599-5b02-4102-9ff4-62ab642de4f1` · extractor `cg2.extraction.unique-quotes.muse.3`
> Преди агентът да използва кеширана препратка, проверяваме дали документът все още е в същия проект и дали достъпът е разрешен. Преместен файл не се отваря от стария работен процес.

Pre-use project/access recheck and moved-file prohibition retained. Good fidelity; relation to source21 requires distinguishing procedure from prerequisite/result.

### 22.1
проверяваме дали документът все още е в същия проект и дали достъпът е разрешен преди агентът да използва кеширана препратка

ID `cg2:5df0eea1ad006ff09b036b10277ac729f39a877aaa94d9c3bf6f9b0e6fd384fa`. plan; asserted; positive. Subject: ние. Predicate: проверяваме. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 231,
      "quote": "Преди агентът да използва кеширана препратка, проверяваме дали документът все още е в същия проект и дали достъпът е разрешен."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": {
    "source": {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 84,
      "quote": "Преди агентът да използва кеширана препратка,"
    },
    "status": "active"
  },
  "context_group": null
}
```

### 22.2
преместен файл не се отваря от стария работен процес

ID `cg2:e7fefa5f109bd87240e6018d69ce87562ff886761d118edbf703fc66270cfe45`. prohibition; asserted; negative. Subject: преместен файл. Predicate: се отваря. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 232,
      "end_utf8": 329,
      "quote": "Преместен файл не се отваря от стария работен процес."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

## 23. Redacted traces for team support
Object `59f78b52-81cf-4be3-9bd9-c4f020c6809e` · revision `8f403c58-648c-438a-971e-93e751c56963` · extractor `cg2.extraction.unique-quotes.muse.3`
> Support staff need run identifiers, stage names, usage totals, and failure categories. They do not need source text or secrets in trace events. If an example is needed, the workspace owner prepares a separate redacted capture.

Fields, no-source/no-secret trace rule and owner-redacted example retained. Example condition present only in qualifier, not statement; native SourceClaim carries it.

### 23.1
Support staff need run identifiers, stage names, usage totals, and failure categories.

ID `cg2:23fe29f3c74c9eda4cacca81a4bc06b2c02328de9a5c668230971930796fbf60`. requirement; asserted; positive. Subject: Support staff. Predicate: need. Value: run identifiers, stage names, usage totals, and failure categories.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 86,
      "quote": "Support staff need run identifiers, stage names, usage totals, and failure categories."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 32,
      "quote": "Redacted traces for team support"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": "topic"
}
```

### 23.2
They do not need source text or secrets in trace events.

ID `cg2:57e178ab7fec0e35abee278135281d732ae9e8120f2421a94ee0bb65d398eef7`. requirement; asserted; negative. Subject: They. Predicate: need. Value: source text or secrets in trace events.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 87,
      "end_utf8": 143,
      "quote": "They do not need source text or secrets in trace events."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 32,
      "quote": "Redacted traces for team support"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": "topic"
}
```

### 23.3
The workspace owner prepares a separate redacted capture.

ID `cg2:d64d6c041812c6ac407911c43a2073ecb62d86e9813f91302d72809a2f2bb4e4`. requirement; asserted; positive. Subject: the workspace owner. Predicate: prepares. Value: a separate redacted capture.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 144,
      "end_utf8": 226,
      "quote": "If an example is needed, the workspace owner prepares a separate redacted capture."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 32,
      "quote": "Redacted traces for team support"
    }
  ],
  "conditions": [
    {
      "kind": "if",
      "source": {
        "field": "body",
        "start_utf8": 144,
        "end_utf8": 167,
        "quote": "If an example is needed"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": "topic"
}
```

## 24. Локално пазене на учебни примери
Object `091627c3-8f1f-4daf-9218-a6e8a47760ab` · revision `6eebcc96-dd2f-45b6-a33a-b05c60155b49` · extractor `cg2.extraction.unique-quotes.muse.3`
> Материалите за вътрешното обучение остават в локалната папка, докато авторът не приключи прегледа. Това правило важи за учебните файлове, а не за телеметрията на платформата.

Training-review temporal boundary and explicit telemetry exclusion retained. Two scope claims repeat one anchor and use unresolved This rule subject. Not duplicate commitments about telemetry retention.

### 24.1
Материалите за вътрешното обучение остават в локалната папка, докато авторът не приключи прегледа.

ID `cg2:b49ffb64e191f3246b27355781504c7f0bb642da4609f5e3ba07abfd12475f17`. fact; asserted; positive. Subject: Материалите за вътрешното обучение. Predicate: остават. Value: в локалната папка.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 182,
      "quote": "Материалите за вътрешното обучение остават в локалната папка, докато авторът не приключи прегледа."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": {
    "source": {
      "field": "body",
      "start_utf8": 115,
      "end_utf8": 182,
      "quote": "докато авторът не приключи прегледа."
    },
    "status": "active"
  },
  "context_group": null
}
```

### 24.2
Това правило важи за учебните файлове.

ID `cg2:c04c0c9891f1592fa7cada9afc3850fb0336be1d013c6c6ede6452102ef71eaf`. fact; asserted; positive. Subject: Това правило. Predicate: важи. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 183,
      "end_utf8": 320,
      "quote": "Това правило важи за учебните файлове, а не за телеметрията на платформата."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": {
    "field": "body",
    "start_utf8": 216,
    "end_utf8": 253,
    "quote": "за учебните файлове,"
  },
  "time": null,
  "context_group": null
}
```

### 24.3
Това правило не важи за телеметрията на платформата.

ID `cg2:82ac4f90f6210beaee9701911ef7a8fec42e6363c036ad93eca6399c1264a52c`. fact; asserted; negative. Subject: Това правило. Predicate: важи. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 183,
      "end_utf8": 320,
      "quote": "Това правило важи за учебните файлове, а не за телеметрията на платформата."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": {
    "field": "body",
    "start_utf8": 262,
    "end_utf8": 320,
    "quote": "за телеметрията на платформата."
  },
  "time": null,
  "context_group": null
}
```

## 25. Isolation test with a moved source
Object `e54a239a-79b7-4a88-b985-8aacbd237496` · revision `c64aef0c-6322-427b-a6cc-6417838c1820` · extractor `cg2.extraction.unique-quotes.muse.3`
> During a paired-workspace test, the agent refused an old citation after the file moved out of the original workspace. The run kept its earlier trace, and the owner could still inspect why the original tool request was denied.

All three assertions retained. First anchor is a subspan that drops During a paired-workspace test from selected evidence; title supplies test context. Later claims The run/The owner lack antecedent context. Both trace and inspectability remain distinct from refusal.

### 25.1
The agent refused an old citation after the file moved out of the original workspace.

ID `cg2:031525ed79407e300148c804fbccf2bb32a5706c53282c14e849bcf2db3b32ab`. fact; asserted; positive. Subject: the agent. Predicate: refused. Value: an old citation.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 117,
      "quote": "During a paired-workspace test, the agent refused an old citation after the file moved out of the original workspace."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 34,
      "quote": "Isolation test with a moved source"
    }
  ],
  "conditions": [
    {
      "kind": "if",
      "source": {
        "field": "body",
        "start_utf8": 66,
        "end_utf8": 116,
        "quote": "after the file moved out of the original workspace"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": {
    "source": {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 30,
      "quote": "During a paired-workspace test"
    },
    "status": "unspecified"
  },
  "context_group": "test-setting"
}
```

### 25.2
The run kept its earlier trace.

ID `cg2:c51c8530ae1085522227212486e04419da9fa47e6c787e7aa62d4e9ed5c9569c`. fact; asserted; positive. Subject: The run. Predicate: kept. Value: its earlier trace.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 118,
      "end_utf8": 149,
      "quote": "The run kept its earlier trace,"
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 34,
      "quote": "Isolation test with a moved source"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": "test-setting"
}
```

### 25.3
The owner could still inspect why the original tool request was denied.

ID `cg2:f1aff0101824555ad6984790a95d2f4c56ff4f69f4f46f7051ce106de29686ae`. possibility; asserted; positive. Subject: the owner. Predicate: could still inspect. Value: why the original tool request was denied.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 150,
      "end_utf8": 225,
      "quote": "and the owner could still inspect why the original tool request was denied."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 34,
      "quote": "Isolation test with a moved source"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": "test-setting"
}
```

## 26. Proof requirement for changing build rules
Object `14bdc03e-9864-4935-ac85-c36d3df76c14` · revision `9d60c4c2-b6f5-4fc3-bf9c-b0f2a5199c03` · extractor `cg2.extraction.unique-quotes.muse.3`
> Before publishing an automated change to a build rule, run the affected tests in a clean checkout and attach a reproducible command. The proposal may stay in draft while the checks are unavailable.

Publication-before condition and clean-checkout + command retained in one compound claim. before publishing is typed only_when, reversing the natural necessity frame if interpreted literally. Draft permission preserves while-unavailable scope.

### 26.1
run the affected tests in a clean checkout and attach a reproducible command

ID `cg2:59973273e15abd6d5a722b5516769b167a971b75de0cf88cb005f6080446940e`. requirement; asserted; positive. Subject: you. Predicate: run and attach. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 132,
      "quote": "Before publishing an automated change to a build rule, run the affected tests in a clean checkout and attach a reproducible command."
    }
  ],
  "context": [],
  "conditions": [
    {
      "kind": "only_when",
      "source": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 53,
        "quote": "Before publishing an automated change to a build rule"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 26.2
The proposal may stay in draft while the checks are unavailable

ID `cg2:989cf2603c314ff6da6c90c8cbd1e29ba77a4041b4d5ffd5223b12aa70f992c2`. possibility; asserted; positive. Subject: The proposal. Predicate: stay in draft. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 133,
      "end_utf8": 197,
      "quote": "The proposal may stay in draft while the checks are unavailable."
    }
  ],
  "context": [],
  "conditions": [
    {
      "kind": "only_when",
      "source": {
        "field": "body",
        "start_utf8": 164,
        "end_utf8": 196,
        "quote": "while the checks are unavailable"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

## 27. Резултат от повторяемите проверки
Object `3235d208-4b9a-4429-a134-d28dc74d0f2c` · revision `ef92212a-0c41-438e-8ca5-129bb12ae844` · extractor `cg2.extraction.unique-quotes.muse.3`
> Две от седем промени в правилата за компилация минаха само в работното дърво на автора. При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване.

27.2 translated pronoun both lacks explicit first-sentence antecedent context; title alone does not resolve it. 27.3 preserves failure-based rationale with context. Observation vs rationale reading difference later triggers P4 mismatch despite same supports label.

### 27.1
Две от седем промени в правилата за компилация минаха само в работното дърво на автора.

ID `cg2:b96589036c4321346f4995725f2773088f81281b9ec0194066b1f2608389b0d4`. fact; asserted; positive. Subject: Две от седем промени в правилата за компилация. Predicate: минаха само. Value: само в работното дърво на автора.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 159,
      "quote": "Две от седем промени в правилата за компилация минаха само в работното дърво на автора."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 63,
      "quote": "Резултат от повторяемите проверки"
    }
  ],
  "conditions": [],
  "quantifiers": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 159,
      "quote": "Две от седем промени в правилата за компилация минаха само в работното дърво на автора."
    }
  ],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 27.2
И двете се провалиха при чисто копие.

ID `cg2:4fe08ebe7c3ca934ef8e80226c0e16101c4618efaf568de308e647530d4a260b`. fact; asserted; positive. Subject: и двете. Predicate: се провалиха. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 160,
      "end_utf8": 356,
      "quote": "При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 63,
      "quote": "Резултат от повторяемите проверки"
    }
  ],
  "conditions": [
    {
      "kind": "only_when",
      "source": {
        "field": "body",
        "start_utf8": 160,
        "end_utf8": 188,
        "quote": "При чисто копие"
      }
    }
  ],
  "quantifiers": [
    {
      "field": "body",
      "start_utf8": 189,
      "end_utf8": 356,
      "quote": "и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване."
    }
  ],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 27.3
Провалът при чисто копие подкрепя изискването за проверка в чист checkout преди публикуване.

ID `cg2:a2790ec94ba48d2089f0a5d404152638636724c2f0a0d7b9ab32da66290cb7e8`. assertion; asserted; positive. Subject: което. Predicate: подкрепя. Value: изискването за проверка в чист checkout преди публикуване.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 160,
      "end_utf8": 356,
      "quote": "При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване."
    }
  ],
  "context": [
    {
      "field": "body",
      "start_utf8": 160,
      "end_utf8": 227,
      "quote": "При чисто копие и двете се провалиха,"
    },
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 63,
      "quote": "Резултат от повторяемите проверки"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

## 28. Choosing the first verification template
Object `27216dbd-0f88-497e-aff0-8ecd57ebb1e1` · revision `f7bfc795-0029-451f-9030-974fe5ba5000` · extractor `cg2.extraction.unique-quotes.muse.3`
> Because the clean-checkout experiment revealed local-only passes, the first review template should ask for the command, source revision, and exit status together. That decision comes from the experiment rather than a preference for longer reports.

Explicit experiment-to-template lineage retained in 28.1 and context; 28.2 extracts premise; 28.3 retains provenance claim with context. This is redundancy, not three independent experiments. Cannot independently prove causal origin from finding alone.

### 28.1
The first review template should ask for the command, source revision, and exit status together, based on the clean-checkout experiment.

ID `cg2:fce8752f8c1c90411dbd13aeb52a464de501165c212af3aa7167ad42ff2fa397`. requirement; asserted; positive. Subject: the first review template. Predicate: should ask for. Value: the command, source revision, and exit status together.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 66,
      "end_utf8": 162,
      "quote": "the first review template should ask for the command, source revision, and exit status together."
    }
  ],
  "context": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 65,
      "quote": "Because the clean-checkout experiment revealed local-only passes,"
    },
    {
      "field": "body",
      "start_utf8": 163,
      "end_utf8": 247,
      "quote": "That decision comes from the experiment rather than a preference for longer reports."
    },
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 40,
      "quote": "Choosing the first verification template"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": "decision-basis"
}
```

### 28.2
The clean-checkout experiment revealed local-only passes.

ID `cg2:2af394b378f59a097c7e1680abcee09d031939e27ace453723f65bba2ab54e76`. fact; asserted; positive. Subject: the clean-checkout experiment. Predicate: revealed. Value: local-only passes.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 65,
      "quote": "Because the clean-checkout experiment revealed local-only passes,"
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 40,
      "quote": "Choosing the first verification template"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": "finding-context"
}
```

### 28.3
That decision comes from the experiment rather than a preference for longer reports.

ID `cg2:3d578e1e2183c1e1894107eaace5ae4eeaa4d1cd180e6f7edca6cfa5d1255dbc`. assertion; asserted; positive. Subject: That decision. Predicate: comes from. Value: the experiment rather than a preference for longer reports.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 163,
      "end_utf8": 247,
      "quote": "That decision comes from the experiment rather than a preference for longer reports."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 40,
      "quote": "Choosing the first verification template"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": "provenance"
}
```

## 29. Време за възстановяване на контекста
Object `937b4c53-10e7-4bf4-a36c-24f2e1f509ba` · revision `42f205d2-12b3-4fc2-8ff2-3dad1b18a7b1` · extractor `cg2.extraction.unique-quotes.muse.3`
> Шаблонът за предаване на задача съдържа целта, нерешените въпроси и една команда за възпроизвеждане. Не е нужен пълен чат, стига следващият разработчик да може да започне от правилната ревизия.

Template contents and conditional no-full-chat assertion retained. No claim says template is necessary for every handoff.

### 29.1
Шаблонът за предаване на задача съдържа целта, нерешените въпроси и една команда за възпроизвеждане.

ID `cg2:1c44e898dd9d0f3cd3657d2fdc91f2a693d344329502cacbe4bb215220df8e47`. assertion; asserted; positive. Subject: Шаблонът за предаване на задача. Predicate: съдържа. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 185,
      "quote": "Шаблонът за предаване на задача съдържа целта, нерешените въпроси и една команда за възпроизвеждане."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 29.2
Не е нужен пълен чат, стига следващият разработчик да може да започне от правилната ревизия.

ID `cg2:32faf2c1c732f82cb1c912a8a87817a264e31c41ac573df24324b56444672623`. assertion; asserted; negative. Subject: пълен чат. Predicate: е нужен. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 186,
      "end_utf8": 354,
      "quote": "Не е нужен пълен чат, стига следващият разработчик да може да започне от правилната ревизия."
    }
  ],
  "context": [],
  "conditions": [
    {
      "kind": "only_when",
      "source": {
        "field": "body",
        "start_utf8": 224,
        "end_utf8": 353,
        "quote": "стига следващият разработчик да може да започне от правилната ревизия"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

## 30. Editor shortcuts for recurring reviews
Object `d22831c3-4233-4bd0-a351-6124c896be2e` · revision `c69a04d3-b90c-4f58-879b-bdfae6aabeef` · extractor `cg2.extraction.unique-quotes.muse.3`
> Offer a shortcut to open the current review checklist in the editor. The shortcut changes navigation only, and a developer can keep using the checklist through the menu when they prefer.

Shortcut, navigation-only limit and optional menu path retained. Optional alternative is useful negative control for depends_on.

### 30.1
Offer a shortcut to open the current review checklist in the editor.

ID `cg2:6756e9a6a97fde05f3938ffe2d71be413d273220d04771b1864109810f358b85`. requirement; asserted; positive. Subject: unspecified. Predicate: Offer. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 68,
      "quote": "Offer a shortcut to open the current review checklist in the editor."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 38,
      "quote": "Editor shortcuts for recurring reviews"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": "request-topic"
}
```

### 30.2
The shortcut changes navigation only.

ID `cg2:9e9c0a1136a970cc9ffe281fa2df8702e3e5127676ecde6202ec24af2d260ea4`. fact; asserted; positive. Subject: The shortcut. Predicate: changes. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 69,
      "end_utf8": 106,
      "quote": "The shortcut changes navigation only,"
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 38,
      "quote": "Editor shortcuts for recurring reviews"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": "request-topic"
}
```

### 30.3
a developer can keep using the checklist through the menu when they prefer.

ID `cg2:bbf3eaed1f7e7105b896ddb01d7ac39e304b44484062803f0467e4be036e3165`. possibility; asserted; positive. Subject: a developer. Predicate: keep using. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 111,
      "end_utf8": 186,
      "quote": "a developer can keep using the checklist through the menu when they prefer."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 38,
      "quote": "Editor shortcuts for recurring reviews"
    }
  ],
  "conditions": [
    {
      "kind": "if",
      "source": {
        "field": "body",
        "start_utf8": 169,
        "end_utf8": 185,
        "quote": "when they prefer"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": "request-topic"
}
```

## 31. Read-only reviewer role
Object `c209f969-6659-4f43-b8d6-39e79847ed55` · revision `cb241b4f-98e7-4087-af92-7cf474a79b74` · extractor `cg2.extraction.unique-quotes.muse.3`
> A reviewer agent can comment on a proposed patch and request a check. Only the owner agent writes to the working branch after the required checks, so review and execution leave different entries in the run ledger.

Reviewer powers, owner-only writes after checks and separate ledger entries retained. No assertion connects every workflow owner to working-branch ownership.

### 31.1
A reviewer agent can comment on a proposed patch and request a check.

ID `cg2:138bb4b430e7c7e2392f9ceb249944faf9672d1eeaf60c3b15fd82b0b9f283c9`. possibility; asserted; positive. Subject: reviewer agent. Predicate: can comment on a proposed patch and request a check. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 69,
      "quote": "A reviewer agent can comment on a proposed patch and request a check."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 23,
      "quote": "Read-only reviewer role"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 31.2
Only the owner agent writes to the working branch after the required checks.

ID `cg2:ad745f347bb422423928fb3343defc6942810fed5b199e7225c5f7f73f01ca7d`. requirement; asserted; positive. Subject: owner agent. Predicate: writes to the working branch. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 70,
      "end_utf8": 213,
      "quote": "Only the owner agent writes to the working branch after the required checks, so review and execution leave different entries in the run ledger."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 23,
      "quote": "Read-only reviewer role"
    }
  ],
  "conditions": [
    {
      "kind": "only_when",
      "source": {
        "field": "body",
        "start_utf8": 120,
        "end_utf8": 145,
        "quote": "after the required checks"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 31.3
Review and execution leave different entries in the run ledger.

ID `cg2:2abb16fa42369cc46ad4f5b3d6708fd37b199f6eb71806d48ed6252d0e353461`. fact; asserted; positive. Subject: review and execution. Predicate: leave different entries in the run ledger. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 70,
      "end_utf8": 213,
      "quote": "Only the owner agent writes to the working branch after the required checks, so review and execution leave different entries in the run ledger."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 23,
      "quote": "Read-only reviewer role"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

## 32. Отказ при незавършено предаване
Object `71fec968-181a-43bf-a037-e309ea8e5ccc` · revision `661d02de-21d4-41be-8e11-ba7a3e081db5` · extractor `cg2.extraction.unique-quotes.muse.3`
> Ако работникът загуби връзка преди запис на контролната точка, новият работник чака възстановяването на журнала. Не приемаме последното съобщение в чата за доказателство, че стъпката е приключила.

Accurate Bulgarian-to-English translation, including loss-before-checkpoint condition and refusal to use chat as completion proof. No raw factual mistranslation demonstrated.

### 32.1
If the worker loses connection before the checkpoint write, the new worker waits for the journal recovery.

ID `cg2:021a61c2629c5e66b76beec0d1798c51928b20d3896beb09fab9f143a4aec967`. requirement; asserted; positive. Subject: новият работник. Predicate: waits for. Value: възстановяването на журнала.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 208,
      "quote": "Ако работникът загуби връзка преди запис на контролната точка, новият работник чака възстановяването на журнала."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 59,
      "quote": "Отказ при незавършено предаване"
    }
  ],
  "conditions": [
    {
      "kind": "if",
      "source": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 115,
        "quote": "Ако работникът загуби връзка преди запис на контролната точка,"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": "failure-handling"
}
```

### 32.2
We do not accept the last message in the chat as proof that the step has finished.

ID `cg2:8091a08091a4edc6ae89e313e10ed7114e475570179f8c13aecc659c161fc4b3`. prohibition; asserted; negative. Subject: ние. Predicate: accept as proof. Value: последното съобщение в чата.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 209,
      "end_utf8": 362,
      "quote": "Не приемаме последното съобщение в чата за доказателство, че стъпката е приключила."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 59,
      "quote": "Отказ при незавършено предаване"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": "failure-handling"
}
```

## 33. Restart during provider response
Object `69099494-a5ac-4f5f-945c-7338ff84ea1a` · revision `f507a0e2-2109-4da0-b67d-799a965358d0` · extractor `cg2.extraction.unique-quotes.muse.3`
> If the application stops after dispatch, preserve the attempt identifier and reservation. On restart, mark the result uncertain until a response or an operator can reconcile it, leaving unrelated completed steps intact.

Recovered genuine response retains all three obligations. 33.3 leave completed steps intact loses restart dependency in explicit qualifiers/context (title only); full source retains it. Initial extraction failed exact-citation validation, not missing source text.

### 33.1
preserve the attempt identifier and reservation if the application stops after dispatch

ID `cg2:803531e70dee83739e19715a3d69ba61709c4f624c99019829a16e5ed34ce29e`. requirement; asserted; positive. Subject: system. Predicate: preserve. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 89,
      "quote": "If the application stops after dispatch, preserve the attempt identifier and reservation."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 32,
      "quote": "Restart during provider response"
    }
  ],
  "conditions": [
    {
      "kind": "if",
      "source": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 39,
        "quote": "If the application stops after dispatch"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 33.2
on restart mark the result uncertain until a response or an operator can reconcile it

ID `cg2:54a66994e3d3600db7e49c747b5771e8763690879e97a36cce2570d6c6be31b0`. requirement; asserted; positive. Subject: system. Predicate: mark. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 90,
      "end_utf8": 177,
      "quote": "On restart, mark the result uncertain until a response or an operator can reconcile it,"
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 32,
      "quote": "Restart during provider response"
    }
  ],
  "conditions": [
    {
      "kind": "unless",
      "source": {
        "field": "body",
        "start_utf8": 128,
        "end_utf8": 176,
        "quote": "until a response or an operator can reconcile it"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": {
    "source": {
      "field": "body",
      "start_utf8": 90,
      "end_utf8": 100,
      "quote": "On restart"
    },
    "status": "unspecified"
  },
  "context_group": null
}
```

### 33.3
leave unrelated completed steps intact

ID `cg2:0d2d122523f077e50e6a272a0d502bd26e190abf24485129f635d817b24f22cb`. requirement; asserted; positive. Subject: system. Predicate: leave intact. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 178,
      "end_utf8": 219,
      "quote": "leaving unrelated completed steps intact."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 32,
      "quote": "Restart during provider response"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

## 34. Тест на възстановяването след прекъсване
Object `411cfd87-14b8-4638-ae1c-dd70447c55c8` · revision `b88fc884-0f1d-4b17-9ab7-d8ac336b9452` · extractor `cg2.extraction.unique-quotes.muse.3`
> При тестов рестарт след изпращане платформата запази идентификатора на опита и не повтори заявката. Другите завършени стъпки останаха видими, което подкрепя отделното състояние „неизвестен резултат“.

34.1 combines identifier preservation and non-repeat. 34.2 has no explicit restart antecedent context. Crucial 34.3 rewrites which supports separate unknown-result state into uncertain hypothesis that the state exists: changes epistemic content and selected predicate. Full original remains available but no faithful selected rationale claim remains.

### 34.1
платформата запази идентификатора на опита и не повтори заявката

ID `cg2:cdc77c98416b1bcff4f17fe11e67617573f3678e68a1df76ea60967c2cfad5fb`. fact; asserted; positive. Subject: платформата. Predicate: запази идентификатора и не повтори заявката. Value: идентификатора на опита.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 184,
      "quote": "При тестов рестарт след изпращане платформата запази идентификатора на опита и не повтори заявката."
    }
  ],
  "context": [],
  "conditions": [
    {
      "kind": "only_when",
      "source": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 62,
        "quote": "При тестов рестарт след изпращане"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 34.2
Другите завършени стъпки останаха видими

ID `cg2:d62aa9a95ef18d842706370c514faa019a1816a8bb29d863bb97dc310fed7e5e`. fact; asserted; positive. Subject: Другите завършени стъпки. Predicate: останаха видими. Value: видими.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 185,
      "end_utf8": 373,
      "quote": "Другите завършени стъпки останаха видими, което подкрепя отделното състояние „неизвестен резултат“."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 34.3
съществува отделното състояние „неизвестен резултат“

ID `cg2:52e5ee96b7d9e0bf31741e843ea15f333158ff008b8661cacf54d47c5ca37347`. hypothesis; uncertain; positive. Subject: което. Predicate: подкрепя. Value: отделното състояние „неизвестен резултат“.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 185,
      "end_utf8": 373,
      "quote": "Другите завършени стъпки останаха видими, което подкрепя отделното състояние „неизвестен резултат“."
    }
  ],
  "context": [
    {
      "field": "body",
      "start_utf8": 185,
      "end_utf8": 261,
      "quote": "Другите завършени стъпки останаха видими"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

## 35. Среща на екипа във вторник
Object `7ec9b1d0-39fd-4e3f-979c-e35462591657` · revision `f6a3e326-4496-4838-b384-7c2cd3a909aa` · extractor `cg2.extraction.unique-quotes.muse.3`
> За следващия вторник избираме заседателната стая до терасата и оставяме 15 минути за неформални срещи. Кафето е по желание, а списъкът с посетители е при рецепцията.

All four meeting propositions retained. Tuesday scope explicitly carried into 35.2 but not coffee/visitor list. No cross-source relation required.

### 35.1
За следващия вторник избираме заседателната стая до терасата

ID `cg2:f6d17c7bcf927afec52423c153f13698002c33fd7e2c08df336f0834db1f5a92`. plan; asserted; positive. Subject: ние. Predicate: избираме. Value: заседателната стая до терасата.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 187,
      "quote": "За следващия вторник избираме заседателната стая до терасата и оставяме 15 минути за неформални срещи."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": {
    "source": {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 38,
      "quote": "За следващия вторник"
    },
    "status": "proposed"
  },
  "context_group": null
}
```

### 35.2
Оставяме 15 минути за неформални срещи за следващия вторник

ID `cg2:ca609fce8faa78d4f2263d43eb89460c9854ca901a6c8e1e7759b90168b63938`. plan; asserted; positive. Subject: ние. Predicate: оставяме. Value: 15 минути за неформални срещи.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 187,
      "quote": "За следващия вторник избираме заседателната стая до терасата и оставяме 15 минути за неформални срещи."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": {
    "source": {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 38,
      "quote": "За следващия вторник"
    },
    "status": "proposed"
  },
  "context_group": null
}
```

### 35.3
Кафето е по желание

ID `cg2:4578a5a6e77963e44e8fc669d315c604c4a455bc2c0a903886990e7f7d5febc6`. fact; asserted; positive. Subject: Кафето. Predicate: е по желание. Value: по желание.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 188,
      "end_utf8": 300,
      "quote": "Кафето е по желание, а списъкът с посетители е при рецепцията."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 35.4
Списъкът с посетители е при рецепцията

ID `cg2:aaa9e2e1668ba376a727490eb14b5e0000c22f1c435349f5925d13ce1376b437`. fact; asserted; positive. Subject: списъкът с посетители. Predicate: е при рецепцията. Value: при рецепцията.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 188,
      "end_utf8": 300,
      "quote": "Кафето е по желание, а списъкът с посетители е при рецепцията."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

## 36. Localized onboarding reminders
Object `19866e4c-2296-4798-894a-83b36e29463e` · revision `ce5609a9-a2c6-46c9-85b8-c0e5621ea44f` · extractor `cg2.extraction.unique-quotes.muse.3`
> Test Bulgarian and English onboarding messages with people using the language they prefer. Measure whether each person can find the project selector and identify the source of an idea without hints.

Both language-testing and navigation/source-identification measurement retained. Distinct from choosing cost labels in idea37.

### 36.1
Test Bulgarian and English onboarding messages with people using the language they prefer.

ID `cg2:c8f64aa4dd7a0af195bfee5e0fd495ebc727f79e3434a1da66db88f53133826c`. requirement; asserted; positive. Subject: unspecified. Predicate: Test. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 90,
      "quote": "Test Bulgarian and English onboarding messages with people using the language they prefer."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 36.2
Measure whether each person can find the project selector and identify the source of an idea without hints.

ID `cg2:bb18cf548bc2687cc10d661a3f4cefbd3da0aa4ed84e1c1e7960be6da27b65a6`. requirement; asserted; positive. Subject: unspecified. Predicate: Measure. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 91,
      "end_utf8": 198,
      "quote": "Measure whether each person can find the project selector and identify the source of an idea without hints."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [
    {
      "field": "body",
      "start_utf8": 107,
      "end_utf8": 118,
      "quote": "each person"
    }
  ],
  "scope": null,
  "time": null,
  "context_group": null
}
```

## 37. Избор на етикет за настройките
Object `645ad91e-9cd0-4d52-92d3-4d4fb4162bd6` · revision `dd5751b1-9a22-4dab-ba62-42d7aefecf51` · extractor `cg2.extraction.unique-quotes.muse.3`
> В първите интервюта четирима души потърсиха разходите под настройките на проекта, а двама под глобалните настройки. Затова в прототипа оставяме кратка препратка до сумата за конкретния проект.

Interview counts split faithfully; prototype choice has original finding as context. Internal derived_from is disallowed as graph edge because endpoints must be distinct objects.

### 37.1
В първите интервюта четирима души потърсиха разходите под настройките на проекта.

ID `cg2:3da776fe1e07e2656aecd21568221a12d1a2380df16b52c41cd430c001c749e9`. fact; asserted; positive. Subject: четирима души. Predicate: потърсиха разходите. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 213,
      "quote": "В първите интервюта четирима души потърсиха разходите под настройките на проекта, а двама под глобалните настройки."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 56,
      "quote": "Избор на етикет за настройките"
    }
  ],
  "conditions": [],
  "quantifiers": [
    {
      "field": "body",
      "start_utf8": 37,
      "end_utf8": 62,
      "quote": "четирима души"
    }
  ],
  "scope": {
    "field": "body",
    "start_utf8": 101,
    "end_utf8": 150,
    "quote": "под настройките на проекта"
  },
  "time": {
    "source": {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 36,
      "quote": "В първите интервюта"
    },
    "status": "unspecified"
  },
  "context_group": "topic"
}
```

### 37.2
В първите интервюта двама души потърсиха разходите под глобалните настройки.

ID `cg2:863128a91394b0fd9fdc65113c77a87531e11d0879b247875098fb9cbe5f547a`. fact; asserted; positive. Subject: двама души. Predicate: потърсиха разходите. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 213,
      "quote": "В първите интервюта четирима души потърсиха разходите под настройките на проекта, а двама под глобалните настройки."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 56,
      "quote": "Избор на етикет за настройките"
    }
  ],
  "conditions": [],
  "quantifiers": [
    {
      "field": "body",
      "start_utf8": 155,
      "end_utf8": 165,
      "quote": "двама"
    }
  ],
  "scope": {
    "field": "body",
    "start_utf8": 166,
    "end_utf8": 212,
    "quote": "под глобалните настройки"
  },
  "time": {
    "source": {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 36,
      "quote": "В първите интервюта"
    },
    "status": "unspecified"
  },
  "context_group": "topic"
}
```

### 37.3
В прототипа оставяме кратка препратка до сумата за конкретния проект.

ID `cg2:2dfdb09c951fc6762205a9c58a8a8de7f57edd4a81e3b1a12959b745b8297e77`. plan; asserted; positive. Subject: ние. Predicate: оставяме кратка препратка. Value: кратка препратка до сумата за конкретния проект.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 214,
      "end_utf8": 355,
      "quote": "Затова в прототипа оставяме кратка препратка до сумата за конкретния проект."
    }
  ],
  "context": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 213,
      "quote": "В първите интервюта четирима души потърсиха разходите под настройките на проекта, а двама под глобалните настройки."
    },
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 56,
      "quote": "Избор на етикет за настройките"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": {
    "field": "body",
    "start_utf8": 227,
    "end_utf8": 248,
    "quote": "в прототипа"
  },
  "time": null,
  "context_group": "inference-basis"
}
```

## 38. User-facing service notice
Object `57b4288f-da97-4a43-9ade-4cd8ed6c6572` · revision `62786712-00f6-410c-b62a-9125172d686c` · extractor `cg2.extraction.unique-quotes.muse.3`
> When the status page is delayed, place a plain notice in the app that shows the last confirmed update. The notice needs a timestamp and wording that distinguishes an outage from an unknown state.

Delayed-status-page condition retained for notice placement. 38.2 anaphoric notice needs previous sentence but context empty; full body supplied. Unknown status is not the same subject as uncertain paid inference.

### 38.1
When the status page is delayed, place a plain notice in the app that shows the last confirmed update.

ID `cg2:311022007270623c335246a97f6b67aa441639855b6dc13b441eb9258906b5e0`. requirement; asserted; positive. Subject: you. Predicate: place. Value: a plain notice in the app that shows the last confirmed update.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 102,
      "quote": "When the status page is delayed, place a plain notice in the app that shows the last confirmed update."
    }
  ],
  "context": [],
  "conditions": [
    {
      "kind": "only_when",
      "source": {
        "field": "body",
        "start_utf8": 0,
        "end_utf8": 31,
        "quote": "When the status page is delayed"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

### 38.2
The notice needs a timestamp and wording that distinguishes an outage from an unknown state.

ID `cg2:ab3162e003accd99e10c555745b4a45820fb8c1f0f14101830730f4ba3c0d4d0`. requirement; asserted; positive. Subject: The notice. Predicate: needs. Value: a timestamp and wording that distinguishes an outage from an unknown state.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 103,
      "end_utf8": 195,
      "quote": "The notice needs a timestamp and wording that distinguishes an outage from an unknown state."
    }
  ],
  "context": [],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": null
}
```

## 39. Поддръжка на растенията в офиса
Object `5d850907-3573-4990-9ac5-9ecd154b1edc` · revision `fabb2891-4764-4bda-a5c5-242567604635` · extractor `cg2.extraction.unique-quotes.muse.3`
> Сукулентите край северния прозорец се поливат веднъж на две седмици. Ако почвата още е влажна, пропускаме поливането и проверяваме отново след няколко дни.

Watering interval and moist-soil skip/recheck retained. Interval 39.1 omits explicit exception context, so isolated claim can look unconditional. Full source retains exception; no second source tests this relation.

### 39.1
Сукулентите край северния прозорец се поливат веднъж на две седмици.

ID `cg2:24fe79b90ef19c9c21afbff27980ab002354c3734276d9754b279e233c235a71`. requirement; asserted; positive. Subject: Сукулентите край северния прозорец. Predicate: поливат. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 126,
      "quote": "Сукулентите край северния прозорец се поливат веднъж на две седмици."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 58,
      "quote": "Поддръжка на растенията в офиса"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": {
    "source": {
      "field": "body",
      "start_utf8": 86,
      "end_utf8": 125,
      "quote": "веднъж на две седмици"
    },
    "status": "active"
  },
  "context_group": "office-plant-maintenance"
}
```

### 39.2
Ако почвата още е влажна, пропускаме поливането.

ID `cg2:c90545df96d27ddf3625554abf4964d7aac9846bb005fe178fb352a9d749c88f`. requirement; asserted; positive. Subject: ние. Predicate: пропускаме поливането. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 127,
      "end_utf8": 285,
      "quote": "Ако почвата още е влажна, пропускаме поливането и проверяваме отново след няколко дни."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 58,
      "quote": "Поддръжка на растенията в офиса"
    }
  ],
  "conditions": [
    {
      "kind": "if",
      "source": {
        "field": "body",
        "start_utf8": 127,
        "end_utf8": 172,
        "quote": "Ако почвата още е влажна,"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": "office-plant-maintenance"
}
```

### 39.3
Ако почвата още е влажна, проверяваме отново след няколко дни.

ID `cg2:b04e4000b800485cf95f7f0d1bc3e5f1a1cb5f34031c22bf397d83e386fc64f2`. requirement; asserted; positive. Subject: ние. Predicate: проверяваме отново. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 127,
      "end_utf8": 285,
      "quote": "Ако почвата още е влажна, пропускаме поливането и проверяваме отново след няколко дни."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 58,
      "quote": "Поддръжка на растенията в офиса"
    }
  ],
  "conditions": [
    {
      "kind": "if",
      "source": {
        "field": "body",
        "start_utf8": 127,
        "end_utf8": 172,
        "quote": "Ако почвата още е влажна,"
      }
    }
  ],
  "quantifiers": [],
  "scope": null,
  "time": {
    "source": {
      "field": "body",
      "start_utf8": 254,
      "end_utf8": 284,
      "quote": "след няколко дни"
    },
    "status": "proposed"
  },
  "context_group": "office-plant-maintenance"
}
```

## 40. Quiet hours for release notifications
Object `3d92a19e-b703-43fc-9368-6028a9497b54` · revision `ad5554db-0afe-4f15-88fe-85344f4432da` · extractor `cg2.extraction.unique-quotes.muse.3`
> For the beta, send release notifications in the workspace’s local business hours. An urgent incident page follows the on-call schedule, which is a separate notification policy.

Beta/workspace business-hour scope retained. Separate urgent-incident on-call policy preserved; not contradiction with release policy.

### 40.1
For the beta, release notifications are to be sent in the workspace's local business hours.

ID `cg2:003aebe4a8018d4072dbcef7ebbf90da89b333d88bc0deacb3dc6905365e37d7`. requirement; asserted; positive. Subject: release notifications. Predicate: send in local business hours. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 0,
      "end_utf8": 83,
      "quote": "For the beta, send release notifications in the workspace’s local business hours."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 37,
      "quote": "Quiet hours for release notifications"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": {
    "field": "body",
    "start_utf8": 0,
    "end_utf8": 12,
    "quote": "For the beta"
  },
  "time": null,
  "context_group": "title"
}
```

### 40.2
An urgent incident page follows the on-call schedule, which is a separate notification policy.

ID `cg2:82477964676ba92eafce2c268af521c6e80079c3c0ab3298abd9c6c81035d649`. fact; asserted; positive. Subject: An urgent incident page. Predicate: follows. Value: None.

```json
{
  "anchors": [
    {
      "field": "body",
      "start_utf8": 84,
      "end_utf8": 178,
      "quote": "An urgent incident page follows the on-call schedule, which is a separate notification policy."
    }
  ],
  "context": [
    {
      "field": "title",
      "start_utf8": 0,
      "end_utf8": 37,
      "quote": "Quiet hours for release notifications"
    }
  ],
  "conditions": [],
  "quantifiers": [],
  "scope": null,
  "time": null,
  "context_group": "title"
}
```
