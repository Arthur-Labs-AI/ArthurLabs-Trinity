-- Device-local projection. Never included in journal events or sync snapshots.
CREATE TABLE cg2_embeddings (
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    object_id TEXT NOT NULL REFERENCES knowledge_objects(id) ON DELETE CASCADE,
    claim_id TEXT NOT NULL,
    revision_id TEXT NOT NULL REFERENCES thought_revisions(id) ON DELETE CASCADE,
    generation INTEGER NOT NULL CHECK(generation >= 0),
    space TEXT NOT NULL CHECK(length(space)=64),
    template TEXT NOT NULL,
    input_hash TEXT NOT NULL CHECK(length(input_hash)=64),
    dimensions INTEGER NOT NULL CHECK(dimensions BETWEEN 1 AND 65536),
    vector BLOB,
    failure TEXT,
    CHECK((vector IS NOT NULL AND failure IS NULL AND length(vector)=4*dimensions)
       OR (vector IS NULL AND failure IS NOT NULL)),
    PRIMARY KEY(project_id,object_id,claim_id)
) STRICT;
CREATE INDEX cg2_embeddings_object ON cg2_embeddings(object_id);

CREATE TRIGGER cg2_embeddings_after_move AFTER UPDATE OF project_id ON knowledge_objects
WHEN OLD.project_id IS NOT NEW.project_id
BEGIN DELETE FROM cg2_embeddings WHERE object_id=NEW.id; END;
