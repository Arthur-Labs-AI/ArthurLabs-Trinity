# CGv2 Playground — ArthurLabs

The isolated macOS profile is `dev.kaloyan.arthur.arthurlabs`. Its project ID is `3d2fe62f-6fec-468b-a051-a9f49fbb2314`. It contains 40 actual native knowledge objects and their original captures. The ordinary Arthur Studio profile was left in place on its existing schema.

The playground has 21 English and 19 Bulgarian ideas, five each across eight topics. The [source corpus](arthurlabs-playground.tsv) covers orchestration, memory and graphs, local and offline work, cloud and cost, privacy and security, verification and productivity, collaboration and recovery, and product experiments. Source labels in the file identify language and topic for maintainers. The application stores the title and body as supplied, without expected outcomes.

## Manual run

1. Open **Arthur Studio ArthurLabs**. The playground is selected.
2. In **Settings → AI & Voice**, add an OpenAI key and a Drex key. The development profile starts with neither key.
3. In **Connections**, choose **Open Graph setup → Allow cloud embeddings on this device**. You can also open **Graph setup** from the project name at the top of the sidebar. The supported identity is already locked to OpenAI `text-embedding-3-small` at 1,536 dimensions. Its initial availability is unchecked. This owner action checks model metadata and activates the separate project permission.
4. Open **Connections → Connect All**, review the provider disclosure and total spending limit, then choose **Run graph analysis** once. The worker processes batches automatically, including scheduled retries, within that approval.
5. **Cancel analysis** stops the run at a safe boundary. If interrupted, **Connect All** can resume the saved queue after approval. Provider attempts with unknown outcomes retain their original accounting and are protected against unsafe replay.

## Bounds and progress

The worker processes up to eight source-job steps per batch and yields between batches. Fresh claim extraction normally uses one step per source and requeues that source for a subsequent embedding and relationship pass. Fresh extraction and indexing are drained before candidate plans are frozen. A minimal extraction, index preparation, and follow-up pass over 40 sources uses at least fifteen batches under one approval. Actual runs may need further batches or leave incomplete sources because of provider errors, candidate limits, or the cumulative cap.

The hard envelope remains $0.12 per step, $0.96 per batch and $5.00 cumulative for the isolated application ledger. Unused portions of settled envelopes are released. The app lists pending source work and provider-reported usage at configured rates. Reported usage is separate from provider invoices. The ledger tracks unresolved holds separately.

Discovery is ranked and bounded. It starts at 20 candidates, expands up to 120, applies an eight-candidate per-other-object cap and bounds comparisons to 40,000. The native P3/P4 plan caps main semantic candidates at 128 and native request admissions at 64 per semantic run, subject to its token and cost caps. Drex can batch up to three candidates per call subject to wire size. The app meter independently caps potentially billable calls at 128 per step. The project never launches an exhaustive all-pairs analysis as a special Connect All mode. The production ontology, prompts, receipt gates and diagnostic P4 status are preserved.

## Reproducing offline setup

Run the seeder only with the isolated app closed. It reuses the same native project, capture and persisted knowledge-object writes and does not invoke any provider.

```sh
ARTHUR_PLAYGROUND_PROFILE="/absolute/path/dev.kaloyan.arthur.arthurlabs" \
  cargo test --offline --locked --manifest-path apps/arthur/src-tauri/Cargo.toml \
  --lib export_arthurlabs_playground -- --ignored --nocapture
npm --prefix apps/arthur run tauri build -- --debug --bundles app \
  --config '{"identifier":"dev.kaloyan.arthur.arthurlabs","productName":"Arthur Studio ArthurLabs"}'
```

The seeder checks the initial state again after reopening SQLite. It verifies 40 original sources, no graph enrollment, no extracted claims and no generated or manual relationships. The export is intended for preparation before analysis. No paid inference calls, credential transfers, provider setup probes or analysis starts were part of preparation.

Set `ARTHUR_PLAYGROUND_RETEST=1` to prepare **CGv2 Playground — ArthurLabs Retest** with the same corpus and fresh native source identities. It shares the original profile's provider configuration and cumulative spending ledger. The retest needs its own project cloud embedding permission.

## General text provider and the frozen CGv2 pipeline

CGv2 stays on OpenAI GPT-6 Luna for extraction, System Two, and diagnostic P4, independently of the general text-generation setting. Selecting OpenCode Go for chat does not authorize or substitute Muse for these graph stages. Connect All discloses OpenAI and Drex and requires its own spending approval. Existing projections from another extractor are republished through the selected graph extractor before reuse; uncertain historical extraction attempts remain protected against replay.

### General text generation

In **Settings → AI & Voice → OpenCode Go**, add the Go key and confirm the Muse Spark 1.3 Contributor disclosure. This switches Arthur's general text generation. CGv2 retains its separate frozen Luna composition. OpenAI still supplies the locked project embedding model, and Drex still provides System One. Restart the application to initialize Thought Evolution with the new provider's separate synthesis and verification permissions.

Enable Contributor models in the OpenCode workspace privacy settings before running. Preparing a key or switching providers does not send the playground corpus. **Connect All** retains the Luna provider disclosure and spending envelope. The same ledger retains prior reservations and usage. Historical Muse diagnostic artifacts remain diagnostic; they do not become Trusted evidence.
