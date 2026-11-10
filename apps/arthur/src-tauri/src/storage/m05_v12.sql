-- Schema step 12: the import ledger the sync engine reads and writes (tables only, empty).
-- Received original cores, collisions, conflicts, delivery state, the G3 create-only materialization
-- policy and its proofs, the bootstrap evidence, and the dormant mutable-head layer (D4: no code
-- writes it until its policy is signed off). Rows arrive only through the sync engine; the ledger's own
-- identity, members and origin permissions are filled from the signed group when a sync starts.
-- No domain table or trigger is changed. Received history is retained: cores, conflicts, collisions
-- and proofs are immutable and cannot be deleted.
CREATE TABLE import_candidate(singleton INTEGER PRIMARY KEY CHECK(singleton=1),revision INTEGER NOT NULL CHECK(revision=1),local_id TEXT NOT NULL CHECK(length(local_id)=36),network TEXT NOT NULL CHECK(length(network)=36)) STRICT;
CREATE TABLE import_members(peer TEXT PRIMARY KEY CHECK(length(peer)=36),epoch INTEGER NOT NULL CHECK(epoch>0),enabled INTEGER NOT NULL CHECK(enabled IN(0,1))) STRICT;
CREATE TABLE import_events(
 event TEXT PRIMARY KEY CHECK(length(event)=36),bundle TEXT NOT NULL UNIQUE CHECK(length(bundle)=36),
 origin TEXT NOT NULL CHECK(length(origin)=36),incarnation TEXT NOT NULL CHECK(length(incarnation)=36),seq INTEGER NOT NULL CHECK(seq>0),
 hash BLOB NOT NULL CHECK(length(hash)=32),bytes BLOB NOT NULL CHECK(length(bytes) BETWEEN 1 AND 4194304),
 outcome TEXT NOT NULL CHECK(outcome IN('applied','conflict','deferred','unsupported','rejected')),
 chain_ok INTEGER NOT NULL CHECK(chain_ok IN(0,1)),peer TEXT NOT NULL REFERENCES import_members(peer),
 UNIQUE(origin,incarnation,seq)
) STRICT;
CREATE TRIGGER import_core_fixed BEFORE UPDATE OF event,bundle,origin,incarnation,seq,hash,bytes,peer ON import_events BEGIN SELECT RAISE(ABORT,'immutable received core'); END;
CREATE TRIGGER import_core_retained BEFORE DELETE ON import_events BEGIN SELECT RAISE(ABORT,'received history retained'); END;
CREATE TABLE import_pending(event TEXT NOT NULL REFERENCES import_events(event),dependency TEXT NOT NULL CHECK(length(CAST(dependency AS BLOB))<=4096),PRIMARY KEY(event,dependency)) STRICT;
CREATE TABLE import_conflicts(event TEXT NOT NULL REFERENCES import_events(event),ordinal INTEGER NOT NULL CHECK(ordinal BETWEEN 0 AND 4095),entity TEXT NOT NULL,key_json TEXT NOT NULL CHECK(json_valid(key_json)),local_row BLOB NOT NULL CHECK(length(local_row)<=4194304),local_heads BLOB NOT NULL CHECK(length(local_heads)<=65536),PRIMARY KEY(event,ordinal)) STRICT;
CREATE TRIGGER import_conflict_fixed BEFORE UPDATE ON import_conflicts BEGIN SELECT RAISE(ABORT,'conflict alternative immutable'); END;
CREATE TRIGGER import_conflict_retained BEFORE DELETE ON import_conflicts BEGIN SELECT RAISE(ABORT,'conflict alternative retained'); END;
CREATE TABLE import_collisions(event TEXT NOT NULL,hash BLOB NOT NULL CHECK(length(hash)=32),bytes BLOB NOT NULL CHECK(length(bytes) BETWEEN 1 AND 4194304),reason TEXT NOT NULL CHECK(reason IN('identity','stream','bundle')),peer TEXT NOT NULL REFERENCES import_members(peer),PRIMARY KEY(event,hash)) STRICT;
CREATE TRIGGER import_collision_fixed BEFORE UPDATE ON import_collisions BEGIN SELECT RAISE(ABORT,'collision immutable'); END;
CREATE TRIGGER import_collision_retained BEFORE DELETE ON import_collisions BEGIN SELECT RAISE(ABORT,'collision retained'); END;
CREATE TABLE import_progress(peer TEXT NOT NULL REFERENCES import_members(peer),origin TEXT NOT NULL,incarnation TEXT NOT NULL,stored INTEGER NOT NULL CHECK(stored>=0),integrated INTEGER NOT NULL CHECK(integrated BETWEEN 0 AND stored),applied INTEGER NOT NULL CHECK(applied BETWEEN 0 AND integrated),PRIMARY KEY(peer,origin,incarnation)) STRICT;
CREATE TABLE import_sent(peer TEXT NOT NULL REFERENCES import_members(peer),event TEXT NOT NULL,session TEXT NOT NULL,hash BLOB NOT NULL CHECK(length(hash)=32),origin TEXT NOT NULL,incarnation TEXT NOT NULL,seq INTEGER NOT NULL CHECK(seq>0),outcome TEXT NOT NULL CHECK(outcome IN('offered','applied','conflict','deferred','unsupported','rejected')),PRIMARY KEY(peer,event)) STRICT;
CREATE TABLE import_delivery(peer TEXT NOT NULL REFERENCES import_members(peer),origin TEXT NOT NULL,incarnation TEXT NOT NULL,integrated INTEGER NOT NULL CHECK(integrated>=0),applied INTEGER NOT NULL CHECK(applied BETWEEN 0 AND integrated),PRIMARY KEY(peer,origin,incarnation)) STRICT;
CREATE TABLE import_receipts(peer TEXT NOT NULL REFERENCES import_members(peer),event TEXT NOT NULL REFERENCES import_events(event),PRIMARY KEY(peer,event)) STRICT;
CREATE TABLE import_creates(entity TEXT NOT NULL,key_json TEXT NOT NULL CHECK(json_valid(key_json)),event TEXT NOT NULL REFERENCES import_events(event),row_hash BLOB NOT NULL CHECK(length(row_hash)=32),PRIMARY KEY(entity,key_json)) STRICT;
CREATE TRIGGER import_create_fixed BEFORE UPDATE ON import_creates BEGIN SELECT RAISE(ABORT,'original creation claim immutable'); END;
CREATE TRIGGER import_create_retained BEFORE DELETE ON import_creates BEGIN SELECT RAISE(ABORT,'original creation claim retained'); END;

-- Admission epoch is immutable provenance for later policy reprocessing.
CREATE TABLE import_event_epochs(event TEXT PRIMARY KEY REFERENCES import_events(event),epoch INTEGER NOT NULL CHECK(epoch>0)) STRICT;
CREATE TRIGGER import_event_epoch_fixed BEFORE UPDATE ON import_event_epochs BEGIN SELECT RAISE(ABORT,'immutable received epoch'); END;
CREATE TRIGGER import_event_epoch_retained BEFORE DELETE ON import_event_epochs BEGIN SELECT RAISE(ABORT,'received epoch retained'); END;

CREATE TABLE import_origin_permissions(peer TEXT NOT NULL REFERENCES import_members(peer),origin TEXT NOT NULL CHECK(length(origin)=36),epoch INTEGER NOT NULL CHECK(epoch>0),enabled INTEGER NOT NULL CHECK(enabled IN(0,1)),PRIMARY KEY(peer,origin)) STRICT;

-- G3 create-only policy, bootstrap evidence and the head cache.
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
