-- Device-local claim relations and evidence decisions. No sync observers.
CREATE TABLE cg2_verification_permissions (
    project_id TEXT NOT NULL REFERENCES projects(id),
    provider TEXT NOT NULL,
    enabled INTEGER NOT NULL CHECK(enabled IN (0,1)),
    generation INTEGER NOT NULL CHECK(generation>0),
    PRIMARY KEY(project_id,provider)
) STRICT;
CREATE TABLE cg2_verification_attempts (
    id TEXT PRIMARY KEY,
    run_id TEXT NOT NULL REFERENCES cg2_semantic_runs(id),
    candidate_id TEXT NOT NULL,
    provider TEXT NOT NULL,
    state TEXT NOT NULL CHECK(state IN ('pending','finished','retryable','uncertain','overrun')),
    reserved_cost INTEGER NOT NULL CHECK(reserved_cost>=0),
    reserved_tokens INTEGER NOT NULL CHECK(reserved_tokens>=0),
    payload TEXT NOT NULL CHECK(json_valid(payload)),
    accounting TEXT CHECK(accounting IS NULL OR json_valid(accounting))
) STRICT;
CREATE INDEX cg2_verification_by_run ON cg2_verification_attempts(run_id,candidate_id);
CREATE TABLE cg2_claim_relations (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id),
    object_low TEXT NOT NULL,
    object_high TEXT NOT NULL CHECK(object_high>object_low),
    version INTEGER NOT NULL CHECK(version>0),
    payload TEXT NOT NULL CHECK(json_valid(payload))
) STRICT;
CREATE INDEX cg2_claim_relations_by_pair ON cg2_claim_relations(project_id,object_low,object_high,id);
CREATE TABLE cg2_relation_history (
    relation_id TEXT NOT NULL REFERENCES cg2_claim_relations(id),
    version INTEGER NOT NULL CHECK(version>0),
    payload TEXT NOT NULL CHECK(json_valid(payload)),
    PRIMARY KEY(relation_id,version)
) STRICT;
CREATE TABLE cg2_relation_rejections (
    relation_id TEXT PRIMARY KEY REFERENCES cg2_claim_relations(id),
    project_id TEXT NOT NULL,
    object_low TEXT NOT NULL,
    object_high TEXT NOT NULL,
    decision TEXT NOT NULL CHECK(json_valid(decision))
) STRICT;
CREATE INDEX cg2_relation_rejections_by_pair ON cg2_relation_rejections(project_id,object_low,object_high);
