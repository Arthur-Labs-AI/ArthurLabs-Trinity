-- A null extension is omitted from journal images, preserving signed legacy images.
ALTER TABLE projects ADD COLUMN graph_embedding TEXT
    CHECK(graph_embedding IS NULL OR (
        id <> '00000000-0000-4000-8000-000000000001'
        AND length(graph_embedding) BETWEEN 2 AND 1024 AND json_valid(graph_embedding)
    ));

CREATE TRIGGER cg2_embedding_identity_immutable BEFORE UPDATE OF graph_embedding ON projects
WHEN OLD.graph_embedding IS NOT NEW.graph_embedding
BEGIN SELECT RAISE(ABORT,'project embedding selection is immutable'); END;

CREATE TABLE cg2_inbox_embedding (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    identity TEXT NOT NULL CHECK(length(identity) BETWEEN 2 AND 1024 AND json_valid(identity))
);
CREATE TRIGGER cg2_inbox_identity_immutable BEFORE UPDATE ON cg2_inbox_embedding
BEGIN SELECT RAISE(ABORT,'Inbox embedding selection is immutable'); END;
CREATE TRIGGER cg2_inbox_identity_no_delete BEFORE DELETE ON cg2_inbox_embedding
BEGIN SELECT RAISE(ABORT,'Inbox embedding selection is immutable'); END;

-- Consent and observed availability are local and never leave this device.
CREATE TABLE cg2_embedding_state (
    project_id TEXT PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
    generation INTEGER NOT NULL CHECK(generation>0),
    cloud_consent INTEGER NOT NULL CHECK(cloud_consent IN (0,1)),
    availability TEXT NOT NULL CHECK(availability IN (
        'unchecked','available','unsupported','notConfigured','invalidCredential','unavailable','unreachable'
    ))
);

CREATE TABLE cg2_claim_projections (
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    object_id TEXT NOT NULL REFERENCES knowledge_objects(id) ON DELETE CASCADE,
    revision_id TEXT NOT NULL REFERENCES thought_revisions(id) ON DELETE CASCADE,
    fingerprint TEXT NOT NULL CHECK(length(fingerprint)=64),
    extractor TEXT NOT NULL CHECK(length(extractor) BETWEEN 1 AND 200),
    payload TEXT NOT NULL CHECK(json_valid(payload)
        AND json_extract(payload,'$.key.project') IS project_id
        AND json_extract(payload,'$.key.object') IS object_id
        AND json_extract(payload,'$.key.revision') IS revision_id),
    PRIMARY KEY(project_id,object_id,revision_id)
);
CREATE TRIGGER cg2_claims_current_source BEFORE INSERT ON cg2_claim_projections
WHEN NOT EXISTS (
    SELECT 1 FROM knowledge_objects o JOIN thought_revisions r
        ON r.id=o.current_revision_id AND r.object_id=o.id
    WHERE o.id=NEW.object_id AND o.project_id=NEW.project_id AND r.id=NEW.revision_id
)
BEGIN SELECT RAISE(ABORT,'claim projection source is not current in this project'); END;

CREATE TABLE cg2_membership_generation (
    object_id TEXT PRIMARY KEY REFERENCES knowledge_objects(id) ON DELETE CASCADE,
    generation INTEGER NOT NULL CHECK(generation>0)
);
CREATE TRIGGER cg2_claims_after_move AFTER UPDATE OF project_id ON knowledge_objects
WHEN OLD.project_id IS NOT NEW.project_id
BEGIN
    DELETE FROM cg2_claim_projections WHERE object_id=NEW.id;
    INSERT INTO cg2_membership_generation(object_id,generation) VALUES(NEW.id,1)
        ON CONFLICT(object_id) DO UPDATE SET generation=generation+1;
END;

-- The local domain guard returns relation details. This backstop also applies
-- when a signed sync transition changes membership without invoking the command.
CREATE TRIGGER cg2_manual_relation_move_guard BEFORE UPDATE OF project_id ON knowledge_objects
WHEN OLD.project_id IS NOT NEW.project_id AND EXISTS (
    SELECT 1 FROM relations r
    JOIN knowledge_objects peer
      ON peer.id=CASE WHEN r.source_object_id=OLD.id THEN r.target_object_id ELSE r.source_object_id END
    JOIN projects p ON p.id IN (OLD.project_id,NEW.project_id,peer.project_id)
    WHERE r.origin='user' AND (r.source_object_id=OLD.id OR r.target_object_id=OLD.id)
      AND peer.project_id<>NEW.project_id
      AND (p.graph_embedding IS NOT NULL OR (
        p.id='00000000-0000-4000-8000-000000000001' AND EXISTS (SELECT 1 FROM cg2_inbox_embedding)
      ))
)
BEGIN SELECT RAISE(ABORT,'manual relations require project move resolution'); END;

DROP TRIGGER IF EXISTS sync_observe_projects_insert;
DROP TRIGGER IF EXISTS sync_observe_projects_update;
DROP TRIGGER IF EXISTS sync_observe_projects_delete;

-- BEGIN CG2 PROJECT OBSERVERS
CREATE TRIGGER sync_observe_projects_insert AFTER INSERT ON projects
BEGIN
    SELECT CASE WHEN NOT EXISTS (
        SELECT 1 FROM sync_write_context c
        JOIN sync_local l ON l.singleton=1
        JOIN sync_origins o ON o.origin_id=l.origin_id AND o.incarnation=l.active_incarnation
        WHERE c.singleton=1 AND o.status='active'
          AND NOT EXISTS(SELECT 1 FROM sync_bundles b WHERE b.event_id=c.event_id)
    ) THEN RAISE(ABORT,'journal context missing or already sealed') END;
    INSERT INTO sync_commit_fences(event_id)
        SELECT event_id FROM sync_write_context WHERE singleton=1
        ON CONFLICT(event_id) DO NOTHING;
    INSERT INTO sync_effects(event_id,entity_kind,entity_key,before_json,after_json)
        SELECT event_id,'projects',json_array(NEW.id),NULL,
               json_patch(json_object('id',NEW.id,'name',NEW.name,'created_at',NEW.created_at,'updated_at',NEW.updated_at,'archived_at',NEW.archived_at),json_object('graph_embedding',NEW.graph_embedding))
        FROM sync_write_context WHERE singleton=1;
    UPDATE sync_write_context
       SET effect_count=effect_count+1,
           staged_bytes=staged_bytes+(SELECT
               coalesce(length(CAST(before_json AS BLOB)),0)+coalesce(length(CAST(after_json AS BLOB)),0)
               FROM sync_effects ORDER BY effect_no DESC LIMIT 1)
     WHERE singleton=1;
END;

CREATE TRIGGER sync_observe_projects_update AFTER UPDATE ON projects
WHEN NOT (OLD.id IS NEW.id AND OLD.name IS NEW.name AND OLD.created_at IS NEW.created_at AND OLD.updated_at IS NEW.updated_at AND OLD.archived_at IS NEW.archived_at AND OLD.graph_embedding IS NEW.graph_embedding)
BEGIN
    SELECT CASE WHEN NOT EXISTS (
        SELECT 1 FROM sync_write_context c
        JOIN sync_local l ON l.singleton=1
        JOIN sync_origins o ON o.origin_id=l.origin_id AND o.incarnation=l.active_incarnation
        WHERE c.singleton=1 AND o.status='active'
          AND NOT EXISTS(SELECT 1 FROM sync_bundles b WHERE b.event_id=c.event_id)
    ) THEN RAISE(ABORT,'journal context missing or already sealed') END;
    INSERT INTO sync_commit_fences(event_id)
        SELECT event_id FROM sync_write_context WHERE singleton=1
        ON CONFLICT(event_id) DO NOTHING;
    INSERT INTO sync_effects(event_id,entity_kind,entity_key,before_json,after_json)
        SELECT event_id,'projects',json_array(NEW.id),json_patch(json_object('id',OLD.id,'name',OLD.name,'created_at',OLD.created_at,'updated_at',OLD.updated_at,'archived_at',OLD.archived_at),json_object('graph_embedding',OLD.graph_embedding)),
               json_patch(json_object('id',NEW.id,'name',NEW.name,'created_at',NEW.created_at,'updated_at',NEW.updated_at,'archived_at',NEW.archived_at),json_object('graph_embedding',NEW.graph_embedding))
        FROM sync_write_context WHERE singleton=1;
    UPDATE sync_write_context
       SET effect_count=effect_count+1,
           staged_bytes=staged_bytes+(SELECT
               coalesce(length(CAST(before_json AS BLOB)),0)+coalesce(length(CAST(after_json AS BLOB)),0)
               FROM sync_effects ORDER BY effect_no DESC LIMIT 1)
     WHERE singleton=1;
END;

CREATE TRIGGER sync_observe_projects_delete AFTER DELETE ON projects
BEGIN
    SELECT CASE WHEN NOT EXISTS (
        SELECT 1 FROM sync_write_context c
        JOIN sync_local l ON l.singleton=1
        JOIN sync_origins o ON o.origin_id=l.origin_id AND o.incarnation=l.active_incarnation
        WHERE c.singleton=1 AND o.status='active'
          AND NOT EXISTS(SELECT 1 FROM sync_bundles b WHERE b.event_id=c.event_id)
    ) THEN RAISE(ABORT,'journal context missing or already sealed') END;
    INSERT INTO sync_commit_fences(event_id)
        SELECT event_id FROM sync_write_context WHERE singleton=1
        ON CONFLICT(event_id) DO NOTHING;
    INSERT INTO sync_effects(event_id,entity_kind,entity_key,before_json,after_json)
        SELECT event_id,'projects',json_array(OLD.id),json_patch(json_object('id',OLD.id,'name',OLD.name,'created_at',OLD.created_at,'updated_at',OLD.updated_at,'archived_at',OLD.archived_at),json_object('graph_embedding',OLD.graph_embedding)),
               NULL
        FROM sync_write_context WHERE singleton=1;
    UPDATE sync_write_context
       SET effect_count=effect_count+1,
           staged_bytes=staged_bytes+(SELECT
               coalesce(length(CAST(before_json AS BLOB)),0)+coalesce(length(CAST(after_json AS BLOB)),0)
               FROM sync_effects ORDER BY effect_no DESC LIMIT 1)
     WHERE singleton=1;
END;
-- END CG2 PROJECT OBSERVERS
