-- Local Evolution intake is inactive until a native fixture enrolls a project.
CREATE TABLE cg2_evolution_projects (
    project_id TEXT PRIMARY KEY REFERENCES projects(id),
    generation INTEGER NOT NULL DEFAULT 1,
    events INTEGER NOT NULL DEFAULT 1
) STRICT;
CREATE TABLE cg2_evolution_sources (
    project_id TEXT NOT NULL REFERENCES cg2_evolution_projects(project_id),
    object_id TEXT NOT NULL,
    generation INTEGER NOT NULL DEFAULT 1,
    consumed INTEGER NOT NULL DEFAULT 0,
    cause TEXT NOT NULL,
    previous TEXT CHECK(previous IS NULL OR json_valid(previous)),
    PRIMARY KEY(project_id,object_id)
) STRICT;
CREATE INDEX cg2_evolution_dirty ON cg2_evolution_sources(project_id,object_id) WHERE generation>consumed;
CREATE TABLE cg2_evolution_jobs (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES cg2_evolution_projects(project_id),
    object_id TEXT NOT NULL,
    source_generation INTEGER NOT NULL,
    project_generation INTEGER NOT NULL,
    state TEXT NOT NULL CHECK(state IN ('running','pending','partial','blocked','deferred','completed','failed','cancelled','stale')),
    attempt INTEGER NOT NULL CHECK(attempt>=1),
    due INTEGER NOT NULL DEFAULT 0,
    snapshot TEXT NOT NULL CHECK(json_valid(snapshot)),
    plan TEXT CHECK(plan IS NULL OR json_valid(plan)),
    diagnostic TEXT CHECK(diagnostic IS NULL OR json_valid(diagnostic))
) STRICT;
CREATE UNIQUE INDEX cg2_evolution_owner ON cg2_evolution_jobs(project_id) WHERE state='running';
CREATE INDEX cg2_evolution_jobs_by_project ON cg2_evolution_jobs(project_id,object_id);
CREATE TABLE cg2_evolution_attempts (
    job_id TEXT NOT NULL REFERENCES cg2_evolution_jobs(id),
    attempt INTEGER NOT NULL,
    state TEXT NOT NULL,
    diagnostic TEXT CHECK(diagnostic IS NULL OR json_valid(diagnostic)),
    PRIMARY KEY(job_id,attempt)
) STRICT;

CREATE TRIGGER cg2_evolution_object_added AFTER INSERT ON knowledge_objects
WHEN EXISTS(SELECT 1 FROM cg2_evolution_projects WHERE project_id=NEW.project_id)
BEGIN
    INSERT INTO cg2_evolution_sources(project_id,object_id,cause) VALUES(NEW.project_id,NEW.id,'created')
    ON CONFLICT(project_id,object_id) DO UPDATE SET generation=generation+1,cause='created';
    UPDATE cg2_evolution_projects SET events=events+1 WHERE project_id=NEW.project_id;
END;
CREATE TRIGGER cg2_evolution_object_changed AFTER UPDATE OF project_id,current_revision_id ON knowledge_objects
WHEN OLD.project_id IS NOT NEW.project_id OR OLD.current_revision_id IS NOT NEW.current_revision_id
BEGIN
    INSERT INTO cg2_evolution_sources(project_id,object_id,cause)
    SELECT project_id, NEW.id, CASE WHEN OLD.project_id IS NOT NEW.project_id THEN 'moved_out' ELSE 'revision' END
    FROM cg2_evolution_projects WHERE project_id=OLD.project_id
    ON CONFLICT(project_id,object_id) DO UPDATE SET generation=generation+1,cause=excluded.cause;
    INSERT INTO cg2_evolution_sources(project_id,object_id,cause)
    SELECT project_id, NEW.id, 'moved_in' FROM cg2_evolution_projects WHERE project_id=NEW.project_id AND NEW.project_id IS NOT OLD.project_id
    ON CONFLICT(project_id,object_id) DO UPDATE SET generation=generation+1,cause='moved_in';
    UPDATE cg2_evolution_projects SET events=events+1 WHERE project_id IN (OLD.project_id,NEW.project_id);
END;
CREATE TRIGGER cg2_evolution_object_removed AFTER DELETE ON knowledge_objects
BEGIN
    UPDATE cg2_evolution_sources SET generation=generation+1,cause='deleted'
    WHERE project_id=OLD.project_id AND object_id=OLD.id;
    UPDATE cg2_evolution_projects SET events=events+1 WHERE project_id=OLD.project_id;
END;
CREATE TRIGGER cg2_evolution_claim_added AFTER INSERT ON cg2_claim_projections
WHEN EXISTS(SELECT 1 FROM knowledge_objects WHERE id=NEW.object_id AND current_revision_id=NEW.revision_id AND project_id=NEW.project_id)
BEGIN
    UPDATE cg2_evolution_sources SET generation=generation+1,cause='claims' WHERE project_id=NEW.project_id AND object_id=NEW.object_id;
    UPDATE cg2_evolution_projects SET events=events+1 WHERE project_id=NEW.project_id;
END;
CREATE TRIGGER cg2_evolution_claim_changed AFTER UPDATE OF payload ON cg2_claim_projections
WHEN OLD.payload IS NOT NEW.payload AND EXISTS(SELECT 1 FROM knowledge_objects WHERE id=NEW.object_id AND current_revision_id=NEW.revision_id AND project_id=NEW.project_id)
BEGIN
    UPDATE cg2_evolution_sources SET generation=generation+1,cause='claims' WHERE project_id=NEW.project_id AND object_id=NEW.object_id;
    UPDATE cg2_evolution_projects SET events=events+1 WHERE project_id=NEW.project_id;
END;
CREATE TRIGGER cg2_evolution_claim_removed AFTER DELETE ON cg2_claim_projections
BEGIN
    UPDATE cg2_evolution_sources SET generation=generation+1,cause='claims' WHERE project_id=OLD.project_id AND object_id=OLD.object_id
    AND EXISTS(SELECT 1 FROM knowledge_objects WHERE id=OLD.object_id AND current_revision_id=OLD.revision_id AND project_id=OLD.project_id);
END;
CREATE TRIGGER cg2_evolution_project_changed AFTER UPDATE OF archived_at,graph_embedding ON projects
WHEN OLD.archived_at IS NOT NEW.archived_at OR OLD.graph_embedding IS NOT NEW.graph_embedding
BEGIN
    UPDATE cg2_evolution_projects SET generation=generation+1,events=events+1 WHERE project_id=NEW.id;
    UPDATE cg2_evolution_sources SET generation=generation+1,cause=CASE WHEN NEW.archived_at IS NULL THEN 'resumed' ELSE 'archived' END WHERE project_id=NEW.id;
END;
CREATE TRIGGER cg2_evolution_inbox_initialized AFTER INSERT ON cg2_inbox_embedding
BEGIN
    UPDATE cg2_evolution_projects SET generation=generation+1,events=events+1 WHERE project_id='00000000-0000-4000-8000-000000000001';
    UPDATE cg2_evolution_sources SET generation=generation+1,cause='resumed' WHERE project_id='00000000-0000-4000-8000-000000000001';
END;
CREATE INDEX cg2_claim_relations_by_other ON cg2_claim_relations(project_id,object_high,id);

-- P4 history is the durable human/invalidation event stream. It updates
-- diagnostics without scheduling a new source analysis loop.
CREATE TRIGGER cg2_evolution_relation_event AFTER INSERT ON cg2_relation_history
WHEN json_extract(NEW.payload,'$.decision_origin') IN ('user','system')
BEGIN
    UPDATE cg2_evolution_projects SET events=events+1
    WHERE project_id=(SELECT project_id FROM cg2_claim_relations WHERE id=NEW.relation_id);
END;
CREATE TRIGGER cg2_evolution_embedding_state_changed AFTER UPDATE OF availability,cloud_consent ON cg2_embedding_state
WHEN OLD.availability IS NOT NEW.availability OR OLD.cloud_consent IS NOT NEW.cloud_consent
BEGIN
    UPDATE cg2_evolution_projects SET events=events+1,generation=generation+1 WHERE project_id=NEW.project_id;
    UPDATE cg2_evolution_sources SET generation=generation+1,cause='availability' WHERE project_id=NEW.project_id;
END;

-- One classification owner for an unordered current claim pair. The P3 run
-- remains the sole owner of provider attempt/retry state.
CREATE TABLE cg2_evolution_pairs (
    id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL REFERENCES cg2_evolution_jobs(id),
    run_id TEXT NOT NULL REFERENCES cg2_semantic_runs(id),
    candidate_id TEXT NOT NULL
) STRICT;
