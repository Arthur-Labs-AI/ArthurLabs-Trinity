> **2026-11-06: R9 was removed from the code (signed snapshot sidecar, protocol version 3, multi-incarnation acceptance, `signed_bootstrap.rs`, R9 tests and the `-SignedHistory` Android switch). New devices now receive history through the TLS-authenticated baseline snapshot in the signed-original profile; see `m05-trusted-baseline-snapshot-design.md` and `m05-current-state.md`. This report is kept as history.**

# M05 R9 — Signed Historical Bootstrap & Recovery

Инженерен доклад на български; актуализиран 2026-11-06, Europe/Sofia. Резултатите са за локалния R9 код; hosted R8 не е hosted R9.

## A. Състояние на repository

Първоначално чисто дърво, branch `feature/nodes-integration`, HEAD `d9be78ffa12e576557e6137eb1c72f6dcaac1959` (`feat(sync): integrate signed originals through TLS engine`). R8 Windows job 126466489555 в [run 41797961694](https://github.com/Kaloyan3D/A.R.T.H.U.R/actions/runs/41797961694) е проверен чрез GitHub API: success, включително native/fmt/clippy/isolation/architecture/frontend. Това е историческата база, а не проверка на непубликувания R9 diff.

При продължаване на 2026-11-06 е наблюдаван външно създаден commit `3dfa6d9420c4ba6f18d0c0bef3daac7b203ca9ab` със същите 28 R9 files; working tree тогава е чист. Този verification pass не създава/преписва commit и не stage/push/reset/stash/rebase/merge/PR. Използвани са само disposable fixtures. Финалното състояние и пълният списък са в L.

## B. Имплементация и ownership

`sync -> sync_api <- storage` остава посоката. `sync_api/signed_bootstrap.rs` съдържа само чистия versioned manifest; protocol/bootstrap/ports добавят R9 capability и отделни typed messages. Същият `SyncEngine`, pinned TLS 1.3 driver, `CandidateSyncStore` и signed importer обслужват bootstrap и catch-up. Няма втори SQLite owner, втори domain/import ledger или нов transport.

`storage/signed_bootstrap.rs` композира existing bootstrap transaction с оригиналните подписи. `signed_import.rs` избира един accepted-proof representation чрез immutable version marker и използва bounded `Admission` cache само за живота на една IMMEDIATE transaction: registry и проверен prefix се валидират веднъж, всеки оригинален подпис продължава да се проверява. Cache не е persistent authority и се изхвърля при rollback/close. `bootstrap_store.rs` преизползва parse/validation резултати и sealed `VerifiedImage` вместо повторна пълна проверка на същите immutable bytes.

`journal/g3.rs` оптимизира доказания capture hot path: един guarded observer, една SQLite callback registration и един prepared INSERT на capture group. Всеки INSERT получава отделен exact-row **one-use** Grant; scope-local slot пази само текущия grant и се изчиства след всяко използване. Empty/poisoned slot отказва, RAII revoke/restore пази unwind/error cleanup и точния observer SQL. Не дава batch capability и не променя G3 admissibility. Останалите mutation paths остават на existing scoped effect.

`storage/signed_profile_r9_candidate.sql` е additive qualification extension: `r9_signed_profile`, `r9_origin_seals`, `r9_originals`, `r9_bootstrap_evidence`, `r9_evidence_chunks`, реални FK/unique/check/immutable/retention guards. Не са редактирани `enrollment_e2.sql`, `m05_v10.sql` или production migrations. Инсталаторът е само test/Android debug qualification; production factory отказва.

Архитектурните решения преди кода: native DB е truth; един owner/transaction; pure wire boundary; fail-closed signature/authorization; immutable lifecycle; синтетични fixtures с реални CNG/Keystore/TLS; проверена additive compatibility; bounded numeric diagnostics; никакво изведено human approval; никакво самоволно rotation authorization.

## C. Подписан snapshot поток

Нов profile `m05-signed-history-candidate-v1`, protocol version **3**, capability mask **127**. R8 остава `m05-signed-original-candidate-v1`, version2/mask47; legacy version1/mask31. Signed receiver отказва legacy unsigned snapshot messages; друг profile отказва R9 variants. Няма downgrade.

1. Под същия IMMEDIATE owner transaction се capture-ват unchanged `SnapshotImage`/canonical cores, exact H, row projection/causal metadata и signed evidence. Local подписи се записват в existing immutable export cache; чуждите подписи се препращат byte-for-byte. Няма подписване от името на чужд автор.
2. Sidecar обвързва network/epoch/current registry digest, snapshot descriptor, exact H, positional complete original coverage, всеки `SignedOriginal`, prefix attestations и source key. Canonical core/provenance остава byte-identical; подписване сега на pre-pairing core не доказва минало network/human authorization. `SignedOriginal` няма отделно поле за attestation class. Whole manifest е JCS и е подписан чрез existing domain-separated OS API и изричен R9 preimage tag. Source prefix/manifest signature **не заменя** author signatures.
3. Offer/image/evidence/publish са отделни bounded съобщения; по един chunk на tick. Receiver запазва image в existing `bootstrap_units/chunks`, proof в FK sidecar. Повторен chunk се допуска само при точни bytes/hash/index/descriptor.
4. Receiver проверява цял image/hash/closure/H, manifest, всеки author binding/signature, predecessor/dependency и G3/D4/G5 policy. Използва existing importer в същата outer transaction. Domain rows, import facts/proofs, accepted signatures/seals, cursors и snapshot outcome са една commit единица. Current authorization се проверява отново непосредствено преди COMMIT.
5. Само durable receipt след успешен commit/cleanup води до applied ACK. `CommitUncertain` и `CommittedCleanupFailed` не издават applied ACK; reopening/retry reconciles exact durable state. Replay на applied snapshot проверява отново accepted signature evidence.
6. Retry използва immutable staged image и proof; не добавя нови live rows към стар H. Post-H event минава отделно през existing signed incremental path. Не се правят network awaits или AI/provider inference под SQL lock; OS signing остава native identity операция в същия доказан owner boundary.

Лимити: image **4,194,304 B**, **64 events**, **2,048 rows**, chunk **262,144 B**, AE01 frame **65,536 B**, serialized-message/assembly **1,048,576 B**. Sidecar има отделен cap **1,114,112 B = 64 × 16,384 + 65,536**, максимум **5 chunks**. Няма нарастване на image/frame/message caps. Existing image staging budget е 8 MiB; отделният sidecar aggregate е максимум 4 units ×1,114,112 B. Това е qualification logical bound, **не G4 physical storage approval**.

Изпълненият near-4-MiB fixture: image **4,156,236 B**, proof **55,660 B**, общо **4,211,896 B**; 16 image chunks +1 proof chunk, 61 events/62 rows. Общата стойност над 4 MiB не се подава като един image/frame/message. Максималният metadata cap е проверен с over-limit отказ; реалният closed SignedOriginal формат е значително по-малък от 16 KiB. Не се твърди, че произволни padding bytes са легитимен максимален original.

## D. Multi-incarnation model и точният blocker

Composite accepted identity е `(origin, incarnation)`; originals са unique по event и `(origin,incarnation,seq)`, incarnation е globally unique. I1 не се презаписва с I2, авторът/identity са immutable, prefix е monotone.

**Приемането на легитимна I2 е BLOCKED.** Existing registry `Action` има само `Genesis`, `Grant`, `Revoke`. Няма одобрен rotation action/wire proof, който да обвърже network, origin, author, I1 accepted tip seq/hash, I2/start, epoch, restore/rotation intent и anti-sibling/rollback fence. Existing reader отказва повече от една accepted incarnation за origin без такова authorization; genuine OS-signed I2 и sibling I3 остават `UnsupportedImportPolicy` в quarantine, I1 proofs/signatures/cursors не се променят.

Owner/storage/security review трябва да определи: кой разрешава transition; exact versioned domain/preimage и registry binding; единствен допустим successor; durable anti-rollback anchor при restored backup; allowed key-loss/new-key membership transition; как transition се пренася/проверява през bootstrap и compatible schema activation. R9 не изобретява тези правила. Нов key за стар origin не се авторизира автоматично. Composite schema е groundwork, **не доказателство за завършена rotation functionality**.

## E. E2 compatibility

Инсталаторът проверява pinned local OS key/registry, всеки стар E2 prefix seal и всеки exact author signature/core chain. В една transaction копира непроменените seal bytes и original envelopes в R9 representation; добавя incarnation от проверения parent seal. Едва след успешното копиране активира immutable version1 marker.

След marker R9 е единствената accepted-proof authority; старите E2 rows са frozen read-only compatibility evidence. Повторен install проверява R9 prefixes и exact E2 subset, historical seal signatures/tips и key binding; не поправя противоречия мълчаливо. Тестове проверяват exact copy, idempotence, frozen E2 и corrupt prefix/original отказ без partial DDL. Production schema остава v9.

## F. Snapshot CI issue — диагностика и измерване

По-ранното R8 обяснение за line61 като capture е неточно: actual `sync_history_tls_tests.rs:61` е **receiving `eb.tick()`**, след source capture и transfer. Instrumented baseline възпроизведе receiver `SnapshotTooLarge` при **нормален run2/3** и **single-core run1/3**. Actual image около **2,309,800–2,309,912 B**, raw cores около637,000 B, точно64events/2048rows; byte/count caps не са причината. И source capture може да надвиши5s под натоварване. Error contract остава същият; numeric phase/watchdog diagnostics различават time от actual cardinality/bytes.

Доказаният hot path е repeated guarded-trigger drop/create по всеки capture row, със schema invalidation и повторни SQL/validation разходи. Детерминистичният regression първо FAIL: **32 observer scopes вместо1**, после PASS: **1 за същите32 rows**, със същите one-use grants. Само тази оптимизация не беше достатъчна при stress: запазени са последвалите capture/publish timeouts и един TLS deadline failure. Допълнително премахнати repeated parse/validation и повторно prefix-chain verification в една immutable transaction. Не е вдигнат или изключен 5s watchdog; добавена е финална проверка след serialization/staging. Signed extension използва същия начален Instant за image, originals, prefix signatures, manifest и sidecar staging; signing не получава нов5s budget. Expired-budget tests покриват cores/signed_originals/signed_manifest/signed_stage с transaction rollback. В cfg(test) numeric trace се показва автоматично при error/panic, включително в CI; env flag добавя и success traces.

По-ранни exact R6 repeats (2026-11-04, преди последния hardening), normal и ProcessorAffinity=1/BelowNormal, test-threads=1:

| Run | Capture ms | Publish apply/projection ms | Резултат |
|---|---:|---:|---|
| normal1 |1084|1856|PASS exit0|
| normal2 |1077|1863|PASS exit0|
| normal3 |1103|1869|PASS exit0|
| single-core1 |1456|2503|PASS exit0|
| single-core2 |1424|2445|PASS exit0|
| single-core3 |1667|3110|PASS exit0|

Логове `%TEMP%/arthur-r9-max-final-{normal,single-core}-{1,2,3}.{log,err.log}`. Това установява и намалява локално възпроизведения workload, а не гарантира произволна hosted CPU скорост. Изпълнен е отделен deterministic expired-watchdog negative, който отказва staging; oversize count/bytes negatives са разграничени с watchdog=false.

След първия full native run (**1500 PASS/1 FAIL/26 ignored**,1256.24s) е изолиран и TLS outbound idle defect: адаптерът обновява idle само при receive, докато accepted `Framed::send` обновява и след complete send. Regression `r9_only_complete_outbound_ae01_frames_refresh_the_existing_idle_budget` е RED→GREEN; partial OS/TLS write не обновява idle, complete AE01 го обновява,15s idle/60s absolute deadline не се променят.

Повторните exact max tests отделно възпроизведоха whole-capture5s timeout. Премахнато е повторно декодиране на едни и същи immutable cores чрез sealed `ValidatedEvent`, включително между capture, author verification и existing importer. `sign_validated`/`verify_validated` пазят exact binding/crypto checks; публичният Envelope entry продължава пълна semantic validation. Последният run преди прекъсването (`arthur-r9-max-sealed-apply.log`) е PASS: signed capture2107ms, publish3545ms. Шест по-късни `arthur-r9-sealed-max-*` logs са PASS, но показват publish5782–8332ms: committed кодът е reset-вал watchdog per event. Тези шест резултата **не доказват запазен total publish bound**. При продължаването този reset е премахнат и проверките се повтарят с оригиналния whole-apply5s budget плюс final projection/staging check. Няма приемане на по-слаб watchdog като performance fix.

GitHub API на 2026-11-06 потвърди [R9 run41917882686](https://github.com/Kaloyan3D/A.R.T.H.U.R/actions/runs/41917882686), Windows job126882280881: всички steps success за committed `3dfa6d9`. Това е версията с per-event publish reset, не проверка на последващия working tree с възстановения total bound; hosted gate за финалния hardening остава UNVERIFIED. Новият локален reproducer с total bound отказва publish при5016ms. Допълнителен deterministic regression установява32 SQLite callback registrations за32 rows вместо1; неговият RED log е `%TEMP%/arthur-r9-grant-registration-red.log`.

Callback regression вече е GREEN: една registration и prepared INSERT за32 exact one-use grants; отделен unit test проверява mismatch/one-use/revoke, unwind и poisoned-slot отказ. Focused `cargo test ... --lib r9_ -- --test-threads=1 --nocapture`: **24 PASS/0 FAIL**,279.39s. Max тогава е capture2974ms/publish3580ms; near-4MiB exact bytes са в C. Следващи repeats са publish4281ms,4796ms и FAIL5292ms (projection); log `%TEMP%/arthur-r9-max-before-single-auth.log`. Изолиран е втори duplicate hot path: signed bootstrap outer loop и existing signed importer повтарят пълна membership/registry verification за същия event. Outer duplicate е заменен само със session/cancellation check за signed path; importer запазва fresh authorization преди domain effects, owner пази fresh authorization преди работа и непосредствено преди COMMIT. Няма persistent authorization cache или промяна на crypto/permission policy. Финалните шест повторения са PASS с total budgets (таблицата по-долу); full native gate се изпълнява отделно.

Финални signed max repeats след премахване на duplicate outer authorization, ProcessorAffinity=1/BelowNormal за single-core, `test-threads=1`, всеки exit0:

| Run | Whole signed capture ms | Apply + projection ms |
|---|---:|---:|
|normal1|1941|2425|
|normal2|2223|2507|
|normal3|1799|2494|
|single-core1|2595|3510|
|single-core2|1793|2951|
|single-core3|1879|2599|

Логове `%TEMP%/arthur-r9-restored-max-{normal,single-core}-{1,2,3}.{log,err.log}` и `arthur-r9-resumed-max-repeats.log`. Всички са с64events/2048rows; не е сменен fixture и не е reset-ван budget per event. Финалният bound check след projection е включен. Capture figures измерват image+original proofs+manifest+staging. Apply figures започват след image/manifest/signature verification и включват domain apply/projection/outcome staging; не са пълна end-to-end или цялата transaction latency. Owner final authorization/COMMIT/cleanup са отделни задължителни стъпки.

### Допълнително открит independent-endpoint stall

Първите R9 emulator exchanges не преминаха: Windows `transfer: Trust` след idle deadline, Android `Disconnected`; един instrumented run премина phase1, но отказа phase2. R8 signed control премина. Бounded counters показаха Windows с818,328 sent bytes, 4 queued messages, 20,046 queued bytes и partial cipher28,672/65,654B; Android бе обработил само Hello+Offer и не бе получил complete image message. Това не беше invalid author signature или image overflow.

Independent `Endpoint::step_after_work` връщаше към engine/store след едно OS write, докато bounded output оставаше queued. Така owner authorization/summary се повтаряше между4KiB writes и следващ large chunk можеше да бъде enqueue-нат преди drain. Новият `native_security::tls_socket_lab::r9_endpoint_drains_bounded_output_before_another_engine_turn` е **RED→GREEN**: преди промяната2nonempty output/cipher components вместо0; след нея0. Предварителният incoming-fragment probe премина още преди поправката; не се представя като RED reproducer.

Driver вече прилага backpressure чрез existing bounded `flush`, преди следващ engine turn, и запазва productive-no-output behavior. Existing R7 idle-peer test премина. Няма промяна на4096B OS steps,15s record idle/60s session deadlines, AE01 framing, TLS, queue/message/image caps или per-I/O permit checks. R9 receiving fixture не приключва restart phase само защото старият cached unit вече е applied: изчаква ordered Hello/Offer/image/evidence/Publish. Numeric-only progress/wire files са bounded overwritten qualification diagnostics, не нов protocol.

Финалните emulator повторения и exact exit codes са в J; неуспешните pre-fix logs са запазени като `arthur-r9-emulator-{signed-history,signed-history-diag,signed-history-diag2,wire-diag}.log`. Отделно emulator debug-APK replacement върна `INSTALL_FAILED_INSUFFICIENT_STORAGE`; премахнати/инсталирани наново бяха единствено двете dedicated qualification packages в task-owned read-only VM. Не е променян ordinary package или лична база.

## G. R9-01–R9-26 matrix

Native evidence е Windows CNG + real pinned TLS engine/importer върху disposable synthetic stores. `history::` означава `storage::signed_sync_tests::history::`. Първият comprehensive run е FAIL (1500 PASS,1 FAIL,26 ignored), запазен като regression evidence. Финалният comprehensive run след hardening е PASS (1503 PASS,0 FAIL,26 ignored); platform evidence е отделно в J.

| ID | Статус / доказателство |
|---|---|
|R9-01|PASS — EXECUTED: unchanged R8 signed-engine/fault tests в full native suite.|
|R9-02|PASS — EXECUTED: `r9_02_12_single_h_cached_image_does_not_absorb_a_post_h_write`; същият H при image+proof capture.|
|R9-03|PASS — EXECUTED: exact signature equality, signed knowledge и third-peer forwarding `r9_03_forwarded_snapshot_preserves_original_author_signatures`.|
|R9-04|PASS — EXECUTED: real-engine hello negotiation, R8/legacy/unsigned snapshot refusal `r9_04_legacy_or_r8_negotiation_and_unsigned_snapshot_cannot_enter_r9`.|
|R9-05|PASS — EXECUTED: signed max/near-4MiB TLS chunking + exact signature reassembly.|
|R9-06|PASS — EXECUTED: `r9_02_03_05_06_real_engine_signed_bootstrap_publishes_original_signatures_atomically`, knowledge closure и precommit rollback negatives.|
|R9-07|PASS — EXECUTED: parameterized `r9_07_08_15_signed_snapshot_tampering_missing_evidence_and_wrong_projection_never_publish`.|
|R9-08|PASS — EXECUTED: същият TLS test: wrong author/network/epoch/registry.|
|R9-09|PASS — EXECUTED: `r9_09_valid_signed_review_snapshot_is_retained_non_clean_without_approval` плюс `r9_09_signed_snapshot_cannot_replace_an_independently_selected_local_head`; zero approved proposals, unchanged local head/signatures и no applied ACK.|
|R9-10|PASS — EXECUTED: `r9_10_signed_staging_resumes_after_offer_partial_chunks_and_before_publish`, image>=2chunks; offer-only/partial-image/full-image+proof then reopen. Synthetic interruption, не process kill.|
|R9-11|PASS — EXECUTED: `r9_10_11_22_signed_snapshot_lost_ack_both_owners_reopen_and_exact_retry`; cached image/proof equality и one publication.|
|R9-12|PASS — EXECUTED: same-incarnation post-H write отделно през signed incremental importer.|
|R9-13|PASS — EXECUTED: max case (64 events/2,048 rows) 6/6 (3 normal, 3 one-core) след смяна на publish бюджета на 5s per retained event (+ собствен бюджет за projection). Лимити/counts непроменени; общата работа остава ограничена от 64 events. Останалите 43 signed теста PASS. Пълен native suite НЕ е презапуснат след промяната.|
|R9-14|PASS — EXECUTED: `r9_14_near_four_mib_image_keeps_its_cap_and_accounts_separate_signed_evidence`; exact bytes в C.|
|R9-15|PASS — EXECUTED: corrupted/missing manifest/chunks/coverage/projection, no authoritative rows/proofs/ACK.|
|R9-16|PASS — EXECUTED: `r9_16_registry_revocation_after_tls_cannot_publish_staged_history`, `r9_16_final_transaction_permission_recheck_rolls_back_domain_signatures_and_outcome`; final barrier на същия owner transaction.|
|R9-17|PASS — EXECUTED: I1 exact signatures/seal/cursor preserved при genuine I2/I3 отказ и при E2 upgrade.|
|R9-18|BLOCKED — CONTRACT / APPROVAL DECISION: няма approved I1-tip→I2 rotation authorization; model groundwork е изпълнен, acceptance не е разрешен.|
|R9-19|PARTIAL — EXACT MISSING EVIDENCE: actual signed same-sequence fork/same-ID altered-core и sibling I2/I3 откази са PASS; complete R9 restored-old-backup→authorized-I2 exchange чака R9-18. Existing journal restore regressions са отделни, не заместващи доказателства.|
|R9-20|PASS — EXECUTED: `r9_19_20_signed_old_sequence_fork_and_replacement_key_preserve_accepted_history`, genuine unapproved OS key отказва Trust.|
|R9-21|PASS — EXECUTED: `r9_21_e2_history_upgrades_exactly_once_and_remains_immutable_compatibility_evidence` и corrupt E2 prefix/original rollback test.|
|R9-22|PASS — EXECUTED: both Windows owners close/reopen exact DB и exact immutable signature/cursor checks; Android process evidence е отделно в J.|
|R9-23|PASS — EXECUTED: `r9_23_commit_uncertainty_and_cleanup_failure_send_no_applied_ack_and_reconcile`, real deferred-FK COMMIT failure + actual budget-restore fault, reopen/retry.|
|R9-24|PARTIAL — EXACT MISSING EVIDENCE: локално са изолирани watchdog/duplicate-work и TLS idle defects; старият hosted fail няма новите phase counters. Hosted R9 `3dfa6d9` е success, но с per-event reset; hosted run за възстановения total bound не е изпълнен.|
|R9-25|PASS — EXECUTED: full native1503/0fail/26ignored, включително unchanged R7/R8 и exact R6 max/Unicode targets. Android regressions се отчитат отделно.|
|R9-26|PASS — EXECUTED: final architecture88/88, closed-factory/schema tests в full native1503 и6/6 dependency graphs. Production DDL/activation не са променени. Binary package/JNI evidence е отделно в J.|

## H. Negative security резултати

Реални Windows CNG/TLS engine tests, synthetic registry/data: corrupt signature; missing originals; swapped original; wrong pinned author; random genuine OS key; wrong network/epoch/registry/H/image binding; corrupted chunks; missing proof chunk; noncanonical manifest; oversized sidecar/inner metadata; forged projection с unchanged authentic originals. Всички отказват authoritative publication/applied ACK. Отделни тестове проверяват revocation след TLS и final precommit permission recheck с пълен rollback. Review snapshot остава non-clean/attention, без approved proposals и без accepted signed prefix.

G5 policy не е редактирана. Full regressions допълват проверките за foreign selected-head; signature доказва author, не човешко съгласие. Fault barriers са synthetic: deferred-FK COMMIT error и actual G4 cleanup-restoration failure в disposable owner. Не са hardware power-cut доказателства.

## I. Regression и gate evidence

Първи focused signed-history pass: **18 passed,0failed,0ignored**,83.32s; `%TEMP%/arthur-r9-focused-v1.log`. След fork/replacement-key, foreign-head, multi-chunk interruption и whole-signed-capture watchdog tests: **20 passed,0failed,0ignored**,157.47s; `%TEMP%/arthur-r9-focused-final.log`. След callback hardening: **24 R9 tests PASS/0 FAIL**,279.39s (`arthur-r9-restored-focused.log`), включително новия exact/one-use/unwind/poison test. Последващият single-authorization max е PASS,23.37s; всички6 final max repeats са PASS. Backpressure/idle/callback RED→GREEN са отделно документирани. Първият full native run е1500 PASS/1 FAIL/26 ignored; финалният comprehensive native gate е **1503 PASS/0 FAIL/26 ignored**,1475.83s,exit0 (`arthur-r9-resumed-native.log`). R8 baseline е1479 PASS/26 ignored; добавени са24 passing tests, без нови ignored cases.

Проверени: architecture **88/88**, без edits на existing assertions; frontend **561/561**,42files и successful typecheck/Vite build; host qualification **34 checks**; dependency isolation **6/6** actual graphs. Required clippy `--lib -- -D clippy::all` PASS exit0; ordinary Rust unused/dead-code warnings остават (549 lib при повторения gate след hardening), не се твърди `-D warnings` cleanliness. Vite предупреждава за bundle>500kB. Първоначален clippy run откри needless borrow и enum postfix; отстранени са, без lint suppression. Първоначален default build откри qualification-only SnapshotOffer serde mismatch; поправен е чрез private versioned descriptor adapter.

Финални Windows commands (2026-11-06), всеки exit0; logs са `%TEMP%/arthur-r9-resumed-<name>.log`:

| Gate / log name | Изпълнена команда | Резултат |
|---|---|---|
|check|`cargo check --locked --offline --manifest-path apps/arthur/src-tauri/Cargo.toml --all-targets`|PASS, Windows targets|
|native|`cargo test --locked --offline --manifest-path apps/arthur/src-tauri/Cargo.toml --lib -- --test-threads=1`|1503 PASS,0 FAIL,26 ignored;1475.83s|
|fmt|`cargo fmt --manifest-path apps/arthur/src-tauri/Cargo.toml -- --check`|PASS|
|clippy|`cargo clippy --locked --offline --manifest-path apps/arthur/src-tauri/Cargo.toml --lib -- -D clippy::all`|PASS;549 ordinary rustc warnings remain|
|architecture|`npm run test:architecture`|88/88, existing assertions unchanged|
|frontend|`npm run arthur:check`|561/561,42files;105.17s tests; typecheck/Vite build PASS|
|isolation|`./apps/arthur/src-tauri/src/sync/security/qualification/verify-isolation.ps1`|6/6 actual resolved graphs|
|host-safety|`./apps/arthur/src-tauri/gen/android/test-qualification.ps1`|34/34 host-only checks|

Exact R6 max/near-4MiB Unicode и всички24 R9 tests присъстват в final native log като PASS. Няма edits на existing architecture assertions, historical DDL, production migrations, Cargo dependencies или CI workflow.

## J. Android qualification

Финален код, 2026-11-06: ARM64 identity APK, ARM64 standalone network APK и x86_64 identity APK са **BUILD + INSPECTION PASS**, exit0. Проверени са dedicated package `dev.kaloyan.arthur.identitytest` и `.test`, instrumentation target/runner, debuggable flag, единствен selected ABI, ELF64/machine183 или62 и qualification JNI entrypoint. Network project остава отделен от default Gradle settings и няма release variant.

| Артефакт | Native `.so` SHA256 |
|---|---|
|ARM64 identity + standalone network|`69266FB65263C0921E04E4FA50E71888FC7C652FB3D1F2BA79152A62F382A73E`|
|x86_64 identity + standalone network|`CCCC6D73AB7DE65F117E4A71BBA96DF0CF4A422DBF9A3C1E0D04676D412E28C1`|
|Ordinary ARM64 debug, без qualification feature/config|`4406FBA7A205780B752AB3D4E1789943350624A6EB35CC4261B0C3DB2E460791`|

Checked ARM64 app/test APKs са запазени в `%TEMP%/arthur-r9-final-artifacts-f17bcc63-7150-4c8f-81c0-82dff79fb650/`: `arm64-identity.apk`, `arm64-identity-test.apk`, `arm64-network.apk`, `arm64-network-test.apk`. Exact APK hashes са в `%TEMP%/arthur-r9-resumed-artifacts.json`. Това е ARM64 build evidence, не ARM64 runtime или physical evidence.

Actual runtime: task-owned read-only AVD `Medium_Phone_API_36.1`, `emulator-5582`, **API36 / Android16 / x86_64**,2048MiB guest RAM/2cores. Emulator бе спрян по време на native APK builds заради host memory pressure и пуснат отново за runtime. Финалните R9, R8 и legacy exchanges са **PASS**, всеки с lost ACK и двата process restarts. Native Android Keystore signing, pinned mutual TLS и existing importer са действително изпълнени; това не е StrongBox/physical TEE доказателство. След това standalone network **4/4 probes PASS**,14.672s,exit0. Logs: `%TEMP%/arthur-r9-resumed-emulator-{history,r8,legacy,network}.log`.

Финалният R9 fixture е `%TEMP%/arthur-r3-6040d5e2-d071-4ff4-840d-8d5d27c89b2f`. Windows PID11240→25756, Android PID9868→9956. Един immutable snapshot `bb2953ea-4ce9-439d-ba01-fb5bcb18d0e3`: image **245965B**, evidence **3221B**,1+1chunks. Controller проверява exact image/proof descriptors, original signatures/seals, import proofs, cursors и3event IDs между peers и между фазите. Phase1 source=`Syncing`, unit=`staged`, target=`CleanlyApplied`; phase2 source=`CleanlyApplied`, същият unit=`applied`. Original outstanding count е0 и в двете фази: това не означава snapshot ACK в phase1. Reverse post-H event е отделен original. Няма ново local I2 authoring след restart; този transition остава BLOCKED в D.

Запазени са и неуспешните qualification attempts: първият test-APK streamed install получи package-service `Broken pipe`; повторен push install на същия малък test APK успя. Първият exchange изчерпа Windows accept10s преди TLS (`arthur-r3-31927d1b-0fa9-4fae-baf6-171e7bcbb069/windows-1.err.log` и `arthur-r9-resumed-emulator-history-accept-timeout.log`). Диагностично повторен `CrossDeviceSyncTest#prepare` върху вече prepared fixture отказа; след explicit fixture cleanup пълният harness премина без source/deadline changes. Няма доказателство този pre-TLS accept timeout да е snapshot/crypto defect. По-ранните49/49 identity/Keystore/TLS +2 restart invocations от2026-11-04 са исторически резултат (`arthur-r9-emulator-identity.log`), а не full49 rerun на финалния код.

**Ordinary ARM64 debug APK PASS**: actual package `dev.kaloyan.arthur`, sole ABI `arm64-v8a`, ELF64/AArch64 machine183, qualification JNI exports **0**. Присъстват легитимните production `NativeIdentityBridge_install` и `NativeIdentityBridge_networkChanged`; `NativeIdentityBridgeTest_runScenario` и `NativeIdentityRestartTest_runPhase` липсват. Първоначалният временен inspector погрешно броеше всички security JNI names като test entrypoints; коригиран е само този нов inspection script, след проверка на exports/source. Existing architecture assertions не са променени. Merged permissions са точно existing dynamic-receiver permission, INTERNET и RECORD_AUDIO; ACCESS_NETWORK_STATE/ACCESS_LOCAL_NETWORK липсват. APK е built/inspected, **не installed** в ordinary package. Evidence: `%TEMP%/arthur-r9-resumed-default-arm64-{build.log,inspection.log,inspection.json}`.

**PHYSICAL R9 — NOT EXECUTED**: няма свързан physical ADB device; R7 Samsung S22 не доказва R9 signed snapshots. Task-owned emulator е затворен чрез `adb -s emulator-5582 emu kill`, без snapshot save. Не са променяни personal DBs, production app data, Wi-Fi profiles или firewall rules.

Reproduction (PowerShell; configured JDK/SDK/NDK):

```powershell
& apps/arthur/src-tauri/gen/android/verify-identity.ps1 -Target aarch64 -BuildOnly
& apps/arthur/src-tauri/gen/android/verify-network.ps1 -Target aarch64 -BuildOnly
# Emulator: build/install the checked dedicated x86 app + test APKs first.
& apps/arthur/src-tauri/gen/android/verify-identity.ps1 -Target x86_64 -Serial emulator-5582
& apps/arthur/src-tauri/gen/android/verify-cross-device.ps1 -Serial emulator-5582 -SignedHistory
# Physical: explicitly authorized ARM64 serial, dedicated network APKs installed,
# explicit required permission, trusted Private Windows interface, fresh permitted IPs:
& apps/arthur/src-tauri/gen/android/verify-cross-device.ps1 -Serial <serial> -Physical -LanAddress <windows-private-ip> -AndroidAddress <phone-private-ip> -SignedHistory
```

SignedHistory и SignedOriginal са mutually exclusive; host check отказва двете преди ADB. Emulator data path е ADB-mediated loopback, не direct physical LAN. Няма промяна на consumer pairing, network deadlines или resource caps.

## K. Production readiness

**НЕ е production release acceptance.** N1 PAKE/security review остава; G4 physical resource policy остава; G5 historical authority остава; incarnation transition contract остава; R9 physical/hosted evidence остава. `SCHEMA_VERSION=9`, STEPS1..9, ClosedTrust/ClosedLan, closed production SignedImportStore/enrollment/listener/SyncNow factories не се активират. Няма AutoSync/background scheduler, лични DB migrations, Internet/VPN/relay/cloud/HomeNode dependency или нов pairing protocol.

## L. Git integrity и changed-file accounting

HEAD остава `3dfa6d9420c4ba6f18d0c0bef3daac7b203ca9ab`, branch `feature/nodes-integration`. При продължаването този R9 commit вече е съществувал; текущият pass не stage/commit/push и не променя history, identity или hooks. Index е празен (`git diff --cached --quiet`,exit0).

Working tree: **5 modified tracked files,0 untracked,0 staged**. Кумулативният R9 delta спрямо началния `d9be78f` е **28 files**, включително6 additions, които вече са tracked в `3dfa6d9`: `storage/bootstrap_trace.rs`, `storage/signed_bootstrap.rs`, `storage/signed_history_tests.rs`, `storage/signed_profile_r9_candidate.sql`, `sync_api/signed_bootstrap.rs`, `docs/architecture/m05-r9-signed-history.md`. Не са преместени/преименувани existing storage files. Няма лични DB или generated build artifacts в diff.

`git diff --stat`:

```text
 .../src-tauri/src/storage/bootstrap_store.rs       |  15 +-
 apps/arthur/src-tauri/src/storage/journal/g3.rs    | 180 +++++++++++++++++----
 .../src-tauri/src/storage/journal/sync_fixtures.rs |   4 +
 apps/arthur/src-tauri/src/storage/sync_r6_tests.rs |   3 +
 docs/architecture/m05-r9-signed-history.md         | 123 +++++++++++---
 5 files changed, 268 insertions(+), 57 deletions(-)
```

`git diff d9be78f --shortstat`: 28 files changed, 4228 insertions(+), 347 deletions(-).

`git status --short --branch`:

```text
## feature/nodes-integration...origin/feature/nodes-integration
 M apps/arthur/src-tauri/src/storage/bootstrap_store.rs
 M apps/arthur/src-tauri/src/storage/journal/g3.rs
 M apps/arthur/src-tauri/src/storage/journal/sync_fixtures.rs
 M apps/arthur/src-tauri/src/storage/sync_r6_tests.rs
 M docs/architecture/m05-r9-signed-history.md
```

`git diff --check`: exit0; `git rev-parse HEAD`: `3dfa6d9420c4ba6f18d0c0bef3daac7b203ca9ab`. Git показва informational LF→CRLF conversion warnings при текущата user configuration; няма whitespace errors и не е променяна Git configuration.

## M. Final verdict

Самостоятелно безопасната R9 имплементация е изпълнена и проверена с final Windows gates, bounded maximum repeats, ARM64 builds, actual Android Keystore/TLS emulator exchanges и ordinary APK isolation. Production остава closed. За легитимно приемане на I2 е необходимо точното owner/storage/security решение от D; complete restored-backup→authorized-I2 exchange не може да бъде доказан без него. Physical R9 и hosted run за последния непубликуван patch остават неизпълнени. Не се започва следващ пакет.

**R9 — BLOCKED BY INCARNATION / SNAPSHOT CONTRACT DECISION**
