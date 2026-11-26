# Source review of all 13 native Grounded relationships

Six defensible, two disputed, five demonstrably incorrect. These are provisional source reviews, not new model responses or owner decisions. Full exact sources and revision IDs are in grounded-source-audit.json.

## G01 — disputed — supports (a_to_b)

Relation `18854bc3a0b61544a0f338f0ec9993ed845e5c3f69ca6af2b943bd93d06e2cf4`.

The empirical finding is consistent with the experiment described in the English source, but the selected target asserts causal provenance of a decision, not the build-test requirement. Source identity and causal attribution require owner confirmation.

**A: Резултат от повторяемите проверки**

Selected: Две от седем промени в правилата за компилация минаха само в работното дърво на автора.

Original source:

> Две от седем промени в правилата за компилация минаха само в работното дърво на автора. При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване.

**B: Choosing the first verification template**

Selected: That decision comes from the experiment rather than a preference for longer reports.

Original source:

> Because the clean-checkout experiment revealed local-only passes, the first review template should ask for the command, source revision, and exit status together. That decision comes from the experiment rather than a preference for longer reports.

Owner adjudication: Confirm that both texts describe the same experiment and that corroboration of its finding supports the selected attribution claim.

## G02 — disputed — supports (a_to_b)

Relation `7cc6f0b110264690bc8aa02d59ece90c555414386df2649accb16ad98f6c1ab7`.

The source argues for clean-checkout testing. The target asks for command, revision and exit status together. Its own source gives a rationale, but the supplied Bulgarian claim does not independently justify those specific three fields. Partial support is plausible; full support needs adjudication.

**A: Резултат от повторяемите проверки**

Selected: Провалът при чисто копие подкрепя изискването за проверка в чист checkout преди публикуване.

Original source:

> Две от седем промени в правилата за компилация минаха само в работното дърво на автора. При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване.

**B: Choosing the first verification template**

Selected: The first review template should ask for the command, source revision, and exit status together, based on the clean-checkout experiment.

Original source:

> Because the clean-checkout experiment revealed local-only passes, the first review template should ask for the command, source revision, and exit status together. That decision comes from the experiment rather than a preference for longer reports.

Owner adjudication: Should evidence for clean-checkout testing qualify as support for the specific three-field template, or should the narrower target proposition be selected?

## G03 — defensible — supports (a_to_b)

Relation `b4c9e0ea5ba1d543e186fc792a26ab1db2dd282cc42a60152de6e22cb6d0f4a3`.

Author-working-tree-only passes and clean-checkout failures provide empirical evidence for clean-checkout tests before publication. Support increases justification; it does not entail every conjunct, including attaching a command.

**A: Резултат от повторяемите проверки**

Selected: Две от седем промени в правилата за компилация минаха само в работното дърво на автора.

Original source:

> Две от седем промени в правилата за компилация минаха само в работното дърво на автора. При чисто копие и двете се провалиха, което подкрепя изискването за проверка в чист checkout преди публикуване.

**B: Proof requirement for changing build rules**

Selected: run the affected tests in a clean checkout and attach a reproducible command

Original source:

> Before publishing an automated change to a build rule, run the affected tests in a clean checkout and attach a reproducible command. The proposal may stay in draft while the checks are unavailable.

## G04 — defensible — supports (b_to_a)

Relation `2d3b2ca317395401b6b716b23232126ae2656c38e0f4b00ae8b3e4c6629d6728`.

A moved file causing refusal of an old citation is a direct instance supporting permission not carrying forward after a move. Direction is observation to rule. Revocation is a separate untested alternative.

**A: Source boundaries for agent tools**

Selected: Cached search results do not carry permission forward after a document is moved or access is revoked.

Original source:

> An agent may read a source only while the project still owns it and the workspace permission remains active. Cached search results do not carry permission forward after a document is moved or access is revoked.

**B: Isolation test with a moved source**

Selected: The agent refused an old citation after the file moved out of the original workspace.

Original source:

> During a paired-workspace test, the agent refused an old citation after the file moved out of the original workspace. The run kept its earlier trace, and the owner could still inspect why the original tool request was denied.

## G05 — defensible — supports (b_to_a)

Relation `2df2b6972220c6db52e15c6c2f7bc44cf4341d8e6b9b97f74bde70592b7945cf`.

The restart test reports retaining the attempt ID and avoiding a repeat after dispatch, supporting the selected recovery requirement. The quoted observation does not establish reservation preservation; support is partial, not entailment.

**A: Restart during provider response**

Selected: preserve the attempt identifier and reservation if the application stops after dispatch

Original source:

> If the application stops after dispatch, preserve the attempt identifier and reservation. On restart, mark the result uncertain until a response or an operator can reconcile it, leaving unrelated completed steps intact.

**B: Тест на възстановяването след прекъсване**

Selected: платформата запази идентификатора на опита и не повтори заявката

Original source:

> При тестов рестарт след изпращане платформата запази идентификатора на опита и не повтори заявката. Другите завършени стъпки останаха видими, което подкрепя отделното състояние „неизвестен резултат“.

## G06 — defensible — supports (b_to_a)

Relation `7356c8ee3dbe3c3ce557b263328caf6279e127ab984c42b87cd78e71a6c1c57e`.

31/32 disconnected single-file summaries on six company laptops provide relevant empirical support for the local single-file capability. The limited pilot does not establish universal sufficiency.

**A: Локален модел за кратки обобщения**

Selected: Компактният локален модел е достатъчен за кратко резюме на един файл без интернет.

Original source:

> Компактният локален модел е достатъчен за кратко резюме на един файл без интернет. При няколко дълги файла показваме, че контекстът е ограничен, и запазваме черновата за по-късна обработка.

**B: Laptop pilot observations**

Selected: The local model completed 31 of 32 single-file summaries without a connection on six company laptops.

Original source:

> On six company laptops, the local model completed 31 of 32 single-file summaries without a connection. Three multi-file summaries cut important context, so the pilot supports making single-file summaries the initial offline feature.

## G07 — incorrect — contradicts (symmetric)

Relation `492888265367e0401308170fbf2e68f93ef4882acd1091b53793310add2df970`.

The selected A action is queuing a new capture. B prohibits opening a saved project before online session verification. They can both hold. A full compound anchor also mentions opening, but that is a different selected proposition.

**A: Offline demo baseline**

Selected: The onboarding demo must queue a new capture without internet access, for the default demo profile on the company laptop.

Original source:

> The onboarding demo must open a saved workspace, browse cached notes, and queue a new capture without internet access. This baseline applies to the default demo profile on the company laptop.

**B: Студен старт на демонстрацията**

Selected: В базовия демонстрационен профил записаният проект не трябва да се отваря, докато не мине онлайн проверка на сесията.

Original source:

> В базовия демонстрационен профил на служебния лаптоп записаният проект не трябва да се отваря, докато не мине онлайн проверка на сесията. Това важи и ако бележките вече са кеширани.

Endpoint guidance: Use an opening-versus-opening claim pair if adjudicating the real source-level conflict.

## G08 — incorrect — contradicts (symmetric)

Relation `7d9813975e649389044f0da265ef25193a5733c8b30fff30bd7460d3ece86f92`.

A only assigns a baseline to a demo profile and laptop. It does not assert opening permission. Shared scope is not a contradictory proposition.

**A: Offline demo baseline**

Selected: This baseline applies to the default demo profile on the company laptop.

Original source:

> The onboarding demo must open a saved workspace, browse cached notes, and queue a new capture without internet access. This baseline applies to the default demo profile on the company laptop.

**B: Студен старт на демонстрацията**

Selected: В базовия демонстрационен профил записаният проект не трябва да се отваря, докато не мине онлайн проверка на сесията.

Original source:

> В базовия демонстрационен профил на служебния лаптоп записаният проект не трябва да се отваря, докато не мине онлайн проверка на сесията. Това важи и ако бележките вече са кеширани.

## G09 — incorrect — contradicts (symmetric)

Relation `5829d38792a8b293f8e08a77f63dcf7df7b73a8ec47db18c1cdefafe1bb30117`.

A is scope assignment; B extends applicability of the opening prohibition to cached notes. The original sources may conflict, but these selected endpoints do not.

**A: Offline demo baseline**

Selected: This baseline applies to the default demo profile on the company laptop.

Original source:

> The onboarding demo must open a saved workspace, browse cached notes, and queue a new capture without internet access. This baseline applies to the default demo profile on the company laptop.

**B: Студен старт на демонстрацията**

Selected: Забраната за отваряне преди онлайн проверка важи и ако бележките вече са кеширани.

Original source:

> В базовия демонстрационен профил на служебния лаптоп записаният проект не трябва да се отваря, докато не мине онлайн проверка на сесията. Това важи и ако бележките вече са кеширани.

## G10 — incorrect — supersedes (b_to_a)

Relation `981955dbd614e4d8bcce06038d5bcc76c9d831c8f343b39659031679fa8d7348`.

The prior endpoint says the old route gave a uniform baseline. It reports an explanatory effect, not the prior governing routing rule. The replacement evidence cannot turn that effect into a rule.

**A: Old default review path**

Selected: That gave us a uniform baseline.

Original source:

> The August design sent every code review through the larger cloud model. That gave us a uniform baseline, but it made small formatting changes cost as much to initiate as changes to the release logic.

**B: Нов маршрут за преглед**

Selected: Оттук нататък локалните проверки са първи.

Original source:

> Ноемврийското решение отменя августовския маршрут за преглед на всяка промяна през големия облачен модел. Оттук нататък локалните проверки са първи, а облачният модел се използва само за нерешени въпроси след потвърждение.

## G11 — defensible — duplicates (symmetric)

Relation `e7be5356cfbcaa9b4d5b43dfac6900462f1e87d707908a2a3734359aa574549e`.

Both sources say a model choice/workspace setup is not authorization for future cloud source exposure. The English P1 modality possibility is misleading for cannot authorize, but the exact source assertions express the same prohibition on inferred permission.

**A: Cloud escalation consent**

Selected: Workspace setup cannot authorize future cloud requests.

Original source:

> Cloud inference is permitted only after the developer sees the intended provider and approves the source exposure. Workspace setup can remember a model choice, but it cannot authorize future cloud requests.

**B: Граница на съгласието при облачна заявка**

Selected: Изборът на облачен модел в настройките не е разрешение да изпратим файлове.

Original source:

> Изборът на облачен модел в настройките не е разрешение да изпратим файлове. Преди изпълнението човекът трябва да види кой доставчик ще получи контекста и да потвърди за конкретната задача.

## G12 — defensible — supersedes (a_to_b)

Relation `7f50d3ba79ce13156660182088ed69b101f23bb1af1d4d974138ccd26425b37b`.

November explicitly cancels the August every-review cloud route and makes local checks first. The target selects the actual August routing rule, expressed as a historical fact. New local-first rule to old cloud-first rule is the correct direction.

**A: Нов маршрут за преглед**

Selected: Оттук нататък локалните проверки са първи.

Original source:

> Ноемврийското решение отменя августовския маршрут за преглед на всяка промяна през големия облачен модел. Оттук нататък локалните проверки са първи, а облачният модел се използва само за нерешени въпроси след потвърждение.

**B: Old default review path**

Selected: The August design sent every code review through the larger cloud model.

Original source:

> The August design sent every code review through the larger cloud model. That gave us a uniform baseline, but it made small formatting changes cost as much to initiate as changes to the release logic.

## G13 — incorrect — supersedes (a_to_b)

Relation `a88ca3dd1333577172cf4d9f34cdd290ca2bd950e7a5ee3561d6f7313bf0a0a9`.

The old endpoint reports initiation-cost consequences. The November rule replaces the old routing rule, not the historical fact that the old route caused equal initiation costs.

**A: Нов маршрут за преглед**

Selected: Облачният модел се използва само за нерешени въпроси след потвърждение.

Original source:

> Ноемврийското решение отменя августовския маршрут за преглед на всяка промяна през големия облачен модел. Оттук нататък локалните проверки са първи, а облачният модел се използва само за нерешени въпроси след потвърждение.

**B: Old default review path**

Selected: It made small formatting changes cost as much to initiate as changes to the release logic.

Original source:

> The August design sent every code review through the larger cloud model. That gave us a uniform baseline, but it made small formatting changes cost as much to initiate as changes to the release logic.
