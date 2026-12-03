-- Discovery cursors are disposable current state; deltas are append-only work provenance.
-- No historical plan, provider attempt or relationship is rewritten/backfilled.
CREATE TABLE cg2_discovery_frontiers (
    project_id TEXT NOT NULL REFERENCES projects(id),
    object_id TEXT NOT NULL REFERENCES knowledge_objects(id) ON DELETE CASCADE,
    version TEXT NOT NULL CHECK(version='cg2.discovery.2'),
    frontier TEXT NOT NULL CHECK(length(frontier)=64),
    PRIMARY KEY(project_id,object_id)
) STRICT;
CREATE TABLE cg2_discovery_deltas (
    project_id TEXT NOT NULL REFERENCES projects(id),
    object_id TEXT NOT NULL,
    frontier TEXT NOT NULL CHECK(length(frontier)=64),
    source_generation INTEGER NOT NULL,
    version TEXT NOT NULL CHECK(version='cg2.discovery.2'),
    PRIMARY KEY(project_id,object_id,frontier)
) STRICT;
CREATE TRIGGER cg2_discovery_delta_immutable BEFORE UPDATE ON cg2_discovery_deltas
BEGIN SELECT RAISE(ABORT,'discovery deltas are immutable'); END;
CREATE TRIGGER cg2_discovery_delta_no_delete BEFORE DELETE ON cg2_discovery_deltas
BEGIN SELECT RAISE(ABORT,'discovery deltas are immutable'); END;

-- Frontier changes are independent of worker generations and relation review.
-- This avoids scanning source text/vectors on every status poll, and avoids
-- discovery feeding its own watermark when a delta advances source clocks.
ALTER TABLE cg2_evolution_projects ADD COLUMN discovery_epoch INTEGER NOT NULL DEFAULT 0 CHECK(discovery_epoch>=0);
CREATE TRIGGER cg2_frontier_object_insert AFTER INSERT ON knowledge_objects
BEGIN UPDATE cg2_evolution_projects SET discovery_epoch=discovery_epoch+1 WHERE project_id=NEW.project_id; END;
CREATE TRIGGER cg2_frontier_object_change AFTER UPDATE OF project_id,current_revision_id ON knowledge_objects
WHEN OLD.project_id IS NOT NEW.project_id OR OLD.current_revision_id IS NOT NEW.current_revision_id
BEGIN UPDATE cg2_evolution_projects SET discovery_epoch=discovery_epoch+1 WHERE project_id IN (OLD.project_id,NEW.project_id); END;
CREATE TRIGGER cg2_frontier_object_delete AFTER DELETE ON knowledge_objects
BEGIN UPDATE cg2_evolution_projects SET discovery_epoch=discovery_epoch+1 WHERE project_id=OLD.project_id; END;
CREATE TRIGGER cg2_frontier_claim_insert AFTER INSERT ON cg2_claim_projections
BEGIN UPDATE cg2_evolution_projects SET discovery_epoch=discovery_epoch+1 WHERE project_id=NEW.project_id; END;
CREATE TRIGGER cg2_frontier_claim_change AFTER UPDATE OF payload ON cg2_claim_projections WHEN OLD.payload IS NOT NEW.payload
BEGIN UPDATE cg2_evolution_projects SET discovery_epoch=discovery_epoch+1 WHERE project_id=NEW.project_id; END;
CREATE TRIGGER cg2_frontier_claim_delete AFTER DELETE ON cg2_claim_projections
BEGIN UPDATE cg2_evolution_projects SET discovery_epoch=discovery_epoch+1 WHERE project_id=OLD.project_id; END;
CREATE TRIGGER cg2_frontier_vector_insert AFTER INSERT ON cg2_embeddings
BEGIN UPDATE cg2_evolution_projects SET discovery_epoch=discovery_epoch+1 WHERE project_id=NEW.project_id; END;
CREATE TRIGGER cg2_frontier_vector_change AFTER UPDATE ON cg2_embeddings
WHEN OLD.vector IS NOT NEW.vector OR OLD.revision_id IS NOT NEW.revision_id OR OLD.generation IS NOT NEW.generation
 OR OLD.space IS NOT NEW.space OR OLD.input_hash IS NOT NEW.input_hash OR OLD.template IS NOT NEW.template OR OLD.dimensions IS NOT NEW.dimensions
BEGIN UPDATE cg2_evolution_projects SET discovery_epoch=discovery_epoch+1 WHERE project_id=NEW.project_id; END;
CREATE TRIGGER cg2_frontier_vector_delete AFTER DELETE ON cg2_embeddings
BEGIN UPDATE cg2_evolution_projects SET discovery_epoch=discovery_epoch+1 WHERE project_id=OLD.project_id; END;
