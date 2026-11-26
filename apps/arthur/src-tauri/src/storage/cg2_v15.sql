-- Local capability grants and semantic observations share the existing writer.
CREATE TABLE cg2_semantic_permissions (
    project_id TEXT NOT NULL REFERENCES projects(id),
    provider TEXT NOT NULL CHECK(length(provider) BETWEEN 1 AND 160),
    stage TEXT NOT NULL CHECK(stage IN ('one','two')),
    enabled INTEGER NOT NULL CHECK(enabled IN (0,1)),
    generation INTEGER NOT NULL CHECK(generation>0),
    PRIMARY KEY(project_id,provider,stage)
) STRICT;
CREATE TABLE cg2_semantic_runs (
    id TEXT PRIMARY KEY CHECK(length(id)=64),
    project_id TEXT NOT NULL REFERENCES projects(id),
    manifest TEXT NOT NULL CHECK(json_valid(manifest)),
    reserved INTEGER NOT NULL DEFAULT 0 CHECK(reserved>=0),
    tokens INTEGER NOT NULL DEFAULT 0 CHECK(tokens>=0),
    requests INTEGER NOT NULL DEFAULT 0 CHECK(requests>=0)
) STRICT;
CREATE TABLE cg2_semantic_observations (
    run_id TEXT NOT NULL REFERENCES cg2_semantic_runs(id),
    candidate_id TEXT NOT NULL,
    payload TEXT NOT NULL CHECK(json_valid(payload)),
    PRIMARY KEY(run_id,candidate_id)
) STRICT;
CREATE TABLE cg2_semantic_requests (
    id TEXT PRIMARY KEY CHECK(length(id)=64),
    run_id TEXT NOT NULL REFERENCES cg2_semantic_runs(id),
    stage TEXT NOT NULL CHECK(stage IN ('one','two')),
    state TEXT NOT NULL CHECK(state IN ('in_flight','finished','uncertain')),
    candidates TEXT NOT NULL CHECK(json_valid(candidates)),
    permission_generation INTEGER NOT NULL CHECK(permission_generation>=0),
    reservation INTEGER NOT NULL CHECK(reservation>=0),
    token_reservation INTEGER NOT NULL CHECK(token_reservation>=0),
    accounting TEXT CHECK(accounting IS NULL OR json_valid(accounting)),
    attempt INTEGER NOT NULL CHECK(attempt BETWEEN 0 AND 3)
) STRICT;
CREATE TABLE cg2_semantic_attempts (
    run_id TEXT NOT NULL REFERENCES cg2_semantic_runs(id),
    candidate_id TEXT NOT NULL,
    stage TEXT NOT NULL CHECK(stage IN ('one','two')),
    request_id TEXT NOT NULL REFERENCES cg2_semantic_requests(id),
    PRIMARY KEY(run_id,candidate_id,stage)
) STRICT;
