# P5 preflight

P5 starts at clean P4 HEAD 8fcd7207ffdabe707dc797b4ae25fcf65c8100b7, including its report and measurements. It uses the isolated feature/cognitive-graph-v2-p5 worktree.

The v1 ChangedKnowledge event and retry ledger belong to the v1 integration. They do not track claim publications or all native and imported project moves. P5 will use coalescing change rows written by SQLite triggers in the existing authoritative transaction. Only explicitly enrolled fixture projects produce P5 work. Jobs, checkpoints and attempts use CaptureStore's existing writer. They remain local projections without sync observers.

P1 owns claim publications, P2 owns retrieval and index validity, P3 owns classification and audit authority, and P4 owns relation publication and human decisions. P5 connects these stages with a worker lease, a persistent semantic-run pointer and publication fences. It queries incident relations directly rather than treating an aggregation page as complete impact. Complete old and new claims can be aligned conservatively for impact and retention reporting. Historical evidence still refers to its original revision.

The scope is an explicit, fixture-only native engine. Local scripted stages permit end-to-end execution. Paid background execution stays disabled because there is no qualified provider stack or durable project-wide paid admission. P6 owns product activation and presentation.
