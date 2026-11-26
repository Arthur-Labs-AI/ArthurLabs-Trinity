-- CGv2.5 core (Phase 1). Additive only: no CGv2 table or historical row changes.

-- Bounded reconciliation: requested when an affected neighborhood overflows its
-- cap, so a project-wide discovery pass runs once at quiescence.
CREATE TABLE cg25_reconcile (
    project_id TEXT PRIMARY KEY REFERENCES projects(id),
    requested INTEGER NOT NULL CHECK(requested IN (0,1)),
    reason TEXT NOT NULL,
    updated_at TEXT NOT NULL
) STRICT;

-- Unordered idea-pair ownership for the evidence-producing reasoner.
CREATE TABLE cg25_idea_pairs (
    project_id TEXT NOT NULL REFERENCES projects(id),
    low_object TEXT NOT NULL,
    low_revision TEXT NOT NULL,
    high_object TEXT NOT NULL,
    high_revision TEXT NOT NULL,
    owner_request TEXT NOT NULL,
    state TEXT NOT NULL CHECK(state IN ('claimed','resolved','failed')),
    PRIMARY KEY(project_id,low_object,low_revision,high_object,high_revision),
    CHECK(low_object < high_object)
) STRICT;

-- Durable reasoner request ledger: reserved before dispatch, settled once,
-- never resent while unsettled.
CREATE TABLE cg25_reasoner_requests (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id),
    job_id TEXT NOT NULL,
    focus_object TEXT NOT NULL,
    focus_revision TEXT NOT NULL,
    partners TEXT NOT NULL CHECK(json_valid(partners)),
    operation TEXT NOT NULL,
    state TEXT NOT NULL CHECK(state IN ('in_flight','finished','uncertain')),
    permission_generation INTEGER NOT NULL,
    reservation INTEGER NOT NULL CHECK(reservation >= 0),
    accounting TEXT CHECK(accounting IS NULL OR json_valid(accounting)),
    response TEXT CHECK(response IS NULL OR json_valid(response)),
    created_at TEXT NOT NULL
) STRICT;
CREATE INDEX cg25_reasoner_requests_by_job ON cg25_reasoner_requests(project_id,job_id);

-- Tiered CGv2.5 relations: related, possible, agreed, confirmed (plus rejected
-- and stale). Revision-bound endpoints; evidence and votes live in payload.
CREATE TABLE cg25_relations (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id),
    source_object TEXT NOT NULL,
    source_revision TEXT NOT NULL,
    target_object TEXT NOT NULL,
    target_revision TEXT NOT NULL,
    kind TEXT NOT NULL,
    direction TEXT NOT NULL CHECK(direction IN ('a_to_b','b_to_a','symmetric')),
    tier TEXT NOT NULL CHECK(tier IN ('related','possible','agreed','confirmed','rejected','stale')),
    version INTEGER NOT NULL CHECK(version >= 1),
    payload TEXT NOT NULL CHECK(json_valid(payload)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
) STRICT;
CREATE INDEX cg25_relations_by_source ON cg25_relations(project_id,source_object);
CREATE INDEX cg25_relations_by_target ON cg25_relations(project_id,target_object);

CREATE TABLE cg25_relation_history (
    relation_id TEXT NOT NULL,
    version INTEGER NOT NULL,
    tier TEXT NOT NULL,
    payload TEXT NOT NULL CHECK(json_valid(payload)),
    at TEXT NOT NULL,
    PRIMARY KEY(relation_id,version)
) STRICT;
CREATE TRIGGER cg25_relation_history_immutable BEFORE UPDATE ON cg25_relation_history
BEGIN SELECT RAISE(ABORT,'relation history is immutable'); END;
CREATE TRIGGER cg25_relation_history_no_delete BEFORE DELETE ON cg25_relation_history
BEGIN SELECT RAISE(ABORT,'relation history is immutable'); END;
