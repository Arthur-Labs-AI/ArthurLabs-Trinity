-- The one import profile (test-installed, no production schema version).
-- Order matters: base ledger, history support, bootstrap evidence, then the
-- head cache and lifecycle that depend on them.
-- Forward upgrade from the original MEGA D1 candidate is also permitted.
-- Old cores have no retained admission epoch: never infer/backfill permission.
-- A fresh authenticated receipt must explicitly authorize those originals.
CREATE TABLE IF NOT EXISTS import_event_epochs(event TEXT PRIMARY KEY REFERENCES import_events(event),epoch INTEGER NOT NULL CHECK(epoch>0)) STRICT;
CREATE TRIGGER IF NOT EXISTS import_event_epoch_fixed BEFORE UPDATE ON import_event_epochs BEGIN SELECT RAISE(ABORT,'immutable received epoch'); END;
CREATE TRIGGER IF NOT EXISTS import_event_epoch_retained BEFORE DELETE ON import_event_epochs BEGIN SELECT RAISE(ABORT,'received epoch retained'); END;
CREATE TABLE IF NOT EXISTS import_origin_permissions(peer TEXT NOT NULL REFERENCES import_members(peer),origin TEXT NOT NULL CHECK(length(origin)=36),epoch INTEGER NOT NULL CHECK(epoch>0),enabled INTEGER NOT NULL CHECK(enabled IN(0,1)),PRIMARY KEY(peer,origin)) STRICT;
-- G3 create-only synthetic policy 1. Test-installed, no production version.
-- Originals/commit proofs are retained authority; heads/cursor are derived.
CREATE TABLE import_g3_policy(singleton INTEGER PRIMARY KEY CHECK(singleton=1),version INTEGER NOT NULL CHECK(version=1),cursor INTEGER NOT NULL CHECK(cursor>=0)) STRICT;
INSERT INTO import_g3_policy VALUES(1,1,0);
CREATE TRIGGER import_g3_policy_fixed BEFORE UPDATE OF singleton,version ON import_g3_policy BEGIN SELECT RAISE(ABORT,'fixed G3 policy'); END;
CREATE TRIGGER import_g3_policy_retained BEFORE DELETE ON import_g3_policy BEGIN SELECT RAISE(ABORT,'G3 policy retained'); END;
CREATE TABLE import_g3_commits(event TEXT PRIMARY KEY REFERENCES import_events(event),version INTEGER NOT NULL CHECK(version=1)) STRICT;
CREATE TRIGGER import_g3_commit_fixed BEFORE UPDATE ON import_g3_commits BEGIN SELECT RAISE(ABORT,'immutable materialization proof'); END;
CREATE TRIGGER import_g3_commit_retained BEFORE DELETE ON import_g3_commits BEGIN SELECT RAISE(ABORT,'materialization proof retained'); END;
CREATE TRIGGER import_g3_applied_requires_commit BEFORE UPDATE OF outcome ON import_events
WHEN NEW.outcome='applied' AND OLD.outcome<>'applied' AND NOT EXISTS(SELECT 1 FROM import_g3_commits WHERE event=NEW.event AND version=1)
BEGIN SELECT RAISE(ABORT,'applied requires original materialization commit'); END;
-- Immutable-history entities: recall suppression for imported knowledge.
CREATE TABLE import_recall_suppression(object_id TEXT PRIMARY KEY REFERENCES knowledge_objects(id)) STRICT;
CREATE TRIGGER import_recall_suppression_fixed BEFORE UPDATE ON import_recall_suppression BEGIN SELECT RAISE(ABORT,'fixed import recall suppression'); END;
CREATE TRIGGER import_recall_suppression_retained BEFORE DELETE ON import_recall_suppression BEGIN SELECT RAISE(ABORT,'import recall suppression requires reviewed release'); END;
-- Synthetic bootstrap v1, separate from accepted snapshot v2. No activation.
-- Immutable original manifest/chunks are private staging, never applied knowledge.
CREATE TABLE bootstrap_units(id TEXT PRIMARY KEY,peer TEXT NOT NULL REFERENCES import_members(peer),network TEXT NOT NULL,epoch INTEGER NOT NULL,hash BLOB NOT NULL CHECK(length(hash)=32),bytes INTEGER NOT NULL CHECK(bytes BETWEEN 1 AND 4194304),chunks INTEGER NOT NULL CHECK(chunks BETWEEN 1 AND 16),direction TEXT NOT NULL CHECK(direction IN('in','out')),session TEXT NOT NULL,outcome TEXT NOT NULL CHECK(outcome IN('staged','applied','conflict','unsupported','deferred','rejected')),manifest BLOB CHECK(manifest IS NULL OR length(manifest)<=4194304)) STRICT;
CREATE TRIGGER bootstrap_identity_fixed BEFORE UPDATE OF id,peer,network,epoch,hash,bytes,chunks,direction,manifest ON bootstrap_units BEGIN SELECT RAISE(ABORT,'fixed bootstrap identity'); END;
CREATE TRIGGER bootstrap_retained BEFORE DELETE ON bootstrap_units BEGIN SELECT RAISE(ABORT,'bootstrap retained'); END;
CREATE TABLE bootstrap_chunks(id TEXT NOT NULL REFERENCES bootstrap_units(id),ordinal INTEGER NOT NULL CHECK(ordinal BETWEEN 0 AND 15),hash BLOB NOT NULL CHECK(length(hash)=32),bytes BLOB NOT NULL CHECK(length(bytes) BETWEEN 1 AND 262144),PRIMARY KEY(id,ordinal)) STRICT;
CREATE TRIGGER bootstrap_chunk_fixed BEFORE UPDATE ON bootstrap_chunks BEGIN SELECT RAISE(ABORT,'fixed bootstrap chunk'); END;
CREATE TRIGGER bootstrap_chunk_retained BEFORE DELETE ON bootstrap_chunks BEGIN SELECT RAISE(ABORT,'bootstrap chunk retained'); END;
-- Mutable-transition layer. Not registered in production STEPS.
-- Original cores/commit proofs are canonical. This exact-head cache is derived.
CREATE TABLE import_heads(entity TEXT NOT NULL CHECK(entity IN('projects','captures','distillation_runs','knowledge_objects','object_sources','thought_revisions','revision_parents','relations','identity_decisions','revision_evidence','pending_claims','revision_proposals')),key_json TEXT NOT NULL CHECK(json_valid(key_json)),facet TEXT NOT NULL CHECK(facet IN('record','membership','head','lifecycle')),event TEXT NOT NULL REFERENCES import_g3_commits(event),hash BLOB NOT NULL CHECK(length(hash)=32),PRIMARY KEY(entity,key_json,facet)) STRICT;
CREATE TRIGGER import_head_identity_fixed BEFORE UPDATE OF entity,key_json,facet ON import_heads BEGIN SELECT RAISE(ABORT,'fixed head identity'); END;
CREATE TRIGGER import_head_retained BEFORE DELETE ON import_heads BEGIN SELECT RAISE(ABORT,'D4 heads retained'); END;
CREATE TABLE import_d4_commits(event TEXT PRIMARY KEY REFERENCES import_g3_commits(event)) STRICT;
CREATE TRIGGER import_d4_commit_fixed BEFORE UPDATE ON import_d4_commits BEGIN SELECT RAISE(ABORT,'immutable D4 proof'); END;
CREATE TRIGGER import_d4_commit_retained BEFORE DELETE ON import_d4_commits BEGIN SELECT RAISE(ABORT,'D4 proof retained'); END;
-- Lifecycle is conservative: no automatic retirement and no evidence deletion.
CREATE TABLE bootstrap_lifecycle(id TEXT PRIMARY KEY REFERENCES bootstrap_units(id),state TEXT NOT NULL CHECK(state IN('receiving','interrupted','expired','complete','conflict','unsupported','deferred','rejected'))) STRICT;
INSERT INTO bootstrap_lifecycle SELECT id,CASE outcome WHEN 'staged' THEN 'receiving' WHEN 'applied' THEN 'complete' ELSE outcome END FROM bootstrap_units;
CREATE TRIGGER bootstrap_lifecycle_start AFTER INSERT ON bootstrap_units BEGIN INSERT INTO bootstrap_lifecycle VALUES(NEW.id,'receiving'); END;
CREATE TRIGGER bootstrap_lifecycle_identity_fixed BEFORE UPDATE OF id ON bootstrap_lifecycle BEGIN SELECT RAISE(ABORT,'fixed lifecycle identity'); END;
CREATE TRIGGER bootstrap_lifecycle_retained BEFORE DELETE ON bootstrap_lifecycle BEGIN SELECT RAISE(ABORT,'recovery evidence retained'); END;
CREATE TRIGGER bootstrap_lifecycle_transition BEFORE UPDATE OF state ON bootstrap_lifecycle
WHEN NOT (NEW.state=OLD.state OR (OLD.state IN('receiving','interrupted','expired','unsupported','deferred') AND NEW.state IN('receiving','interrupted','expired','complete','conflict','unsupported','deferred','rejected')))
BEGIN SELECT RAISE(ABORT,'invalid bootstrap lifecycle transition'); END;
CREATE TRIGGER bootstrap_outcome_transition BEFORE UPDATE OF outcome ON bootstrap_units
WHEN NOT (NEW.outcome=OLD.outcome OR (OLD.outcome IN('staged','unsupported','deferred') AND NEW.outcome IN('applied','conflict','unsupported','deferred','rejected')))
BEGIN SELECT RAISE(ABORT,'invalid bootstrap outcome transition'); END;
CREATE TRIGGER bootstrap_lifecycle_outcome AFTER UPDATE OF outcome ON bootstrap_units
BEGIN UPDATE bootstrap_lifecycle SET state=CASE NEW.outcome WHEN 'applied' THEN 'complete' WHEN 'staged' THEN 'receiving' ELSE NEW.outcome END WHERE id=NEW.id; END;
