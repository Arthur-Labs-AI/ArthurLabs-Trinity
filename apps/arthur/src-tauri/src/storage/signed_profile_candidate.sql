-- R8 additive qualification metadata, never a production migration/import ledger.
-- Source cache owns only signatures of already committed local journal rows.
CREATE TABLE e2_export_signatures (
    event TEXT PRIMARY KEY REFERENCES sync_bundles(event_id),
    envelope BLOB NOT NULL CHECK(length(envelope) BETWEEN 1 AND 16384)
) STRICT;
CREATE TRIGGER e2_export_signature_no_update BEFORE UPDATE ON e2_export_signatures
BEGIN SELECT RAISE(ABORT,'immutable original signature'); END;
CREATE TRIGGER e2_export_signature_no_delete BEFORE DELETE ON e2_export_signatures
BEGIN SELECT RAISE(ABORT,'retained original signature'); END;
-- Deferred originals already live in import_events. This is their signature
-- evidence, not a second event body, outcome, cursor or source of domain truth.
CREATE TABLE e2_pending_signatures (
    event TEXT PRIMARY KEY REFERENCES import_events(event),
    envelope BLOB NOT NULL CHECK(length(envelope) BETWEEN 1 AND 16384)
) STRICT;
-- Trusted baseline: a snapshot received over the authenticated, registry-bound
-- TLS session establishes the accepted prefix of an origin at its high-water
-- mark WITHOUT per-event author signatures. The receiver seals it with its own
-- OS-held key. Later signed events extend it exactly like any accepted prefix.
CREATE TABLE e2_baselines (
    origin TEXT PRIMARY KEY,
    incarnation TEXT NOT NULL UNIQUE,
    author BLOB NOT NULL CHECK(length(author)=65),
    seq INTEGER NOT NULL CHECK(seq BETWEEN 1 AND 256),
    hash BLOB NOT NULL CHECK(length(hash)=32),
    signature BLOB NOT NULL CHECK(length(signature)=64)
) STRICT;
CREATE TRIGGER e2_baseline_no_update BEFORE UPDATE ON e2_baselines
BEGIN SELECT RAISE(ABORT,'immutable trusted baseline'); END;
CREATE TRIGGER e2_baseline_no_delete BEFORE DELETE ON e2_baselines
BEGIN SELECT RAISE(ABORT,'retained trusted baseline'); END;
