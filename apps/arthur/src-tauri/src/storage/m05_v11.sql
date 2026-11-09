-- Schema v11: the device identity record, the network registry (signed history, members, origins),
-- the pairing ledger (one active invitation, abuse counters), the pinned genesis and the
-- accepted-origin seals. Tables only: nothing here is written by a domain writer, so none of it is
-- observed by the journal. The signed import tables come with the sync loop, in a later version.
CREATE TABLE e_identity(singleton INTEGER PRIMARY KEY CHECK(singleton=1),slot TEXT NOT NULL UNIQUE,key BLOB CHECK(key IS NULL OR length(key)=65),state TEXT NOT NULL CHECK(state IN('creating','active','invalidated')));
CREATE TABLE e_registry(singleton INTEGER PRIMARY KEY CHECK(singleton=1),network TEXT NOT NULL,admin BLOB NOT NULL CHECK(length(admin)=65),epoch INTEGER NOT NULL CHECK(epoch BETWEEN 1 AND 4096),digest BLOB NOT NULL CHECK(length(digest)=32));
CREATE TABLE e_updates(epoch INTEGER PRIMARY KEY CHECK(epoch BETWEEN 1 AND 4096),bytes BLOB NOT NULL CHECK(length(bytes) BETWEEN 1 AND 16384));
CREATE TRIGGER e_updates_immutable_update BEFORE UPDATE ON e_updates BEGIN SELECT RAISE(ABORT,'immutable registry'); END;
CREATE TRIGGER e_updates_immutable_delete BEFORE DELETE ON e_updates BEGIN SELECT RAISE(ABORT,'immutable registry'); END;
CREATE TABLE e_members(device TEXT PRIMARY KEY,key BLOB NOT NULL CHECK(length(key)=65),enrollment TEXT UNIQUE,enabled INTEGER NOT NULL CHECK(enabled IN(0,1)),expires INTEGER NOT NULL CHECK(expires>0),capabilities INTEGER NOT NULL CHECK(capabilities BETWEEN 1 AND 3));
CREATE TABLE e_origins(origin TEXT PRIMARY KEY,device TEXT NOT NULL REFERENCES e_members(device));
CREATE TABLE e_abuse(singleton INTEGER PRIMARY KEY CHECK(singleton=1),boot TEXT NOT NULL,attempts INTEGER NOT NULL CHECK(attempts BETWEEN 0 AND 5),issued INTEGER NOT NULL CHECK(issued BETWEEN 0 AND 8));
CREATE TABLE e_enrollments(id TEXT PRIMARY KEY,boot TEXT NOT NULL,started INTEGER NOT NULL CHECK(started>=0),state TEXT NOT NULL CHECK(state IN('issued','reserved','approval','consumed','received','expired','cancelled','locked')),attempts INTEGER NOT NULL CHECK(attempts BETWEEN 0 AND 5),ticket TEXT,candidate BLOB CHECK(candidate IS NULL OR length(candidate)=65),transcript BLOB CHECK(transcript IS NULL OR length(transcript)=32),grant_bytes BLOB CHECK(grant_bytes IS NULL OR length(grant_bytes)<=16384));
CREATE UNIQUE INDEX e_one_active ON e_enrollments((1)) WHERE state IN('issued','reserved','approval');
-- The original locally accepted genesis is pinned separately from projections.
CREATE TABLE e2_network_pin(singleton INTEGER PRIMARY KEY CHECK(singleton=1),genesis BLOB NOT NULL CHECK(length(genesis) BETWEEN 1 AND 16384),local_key BLOB NOT NULL CHECK(length(local_key)=65),signature BLOB NOT NULL CHECK(length(signature)=64));
CREATE TRIGGER e2_pin_no_update BEFORE UPDATE ON e2_network_pin BEGIN SELECT RAISE(ABORT,'immutable network pin'); END;
CREATE TRIGGER e2_pin_no_delete BEFORE DELETE ON e2_network_pin BEGIN SELECT RAISE(ABORT,'immutable network pin'); END;
CREATE TABLE e2_enrollment_clock(enrollment TEXT PRIMARY KEY REFERENCES e_enrollments(id),seen INTEGER NOT NULL CHECK(seen>=0));
-- Accepted prefixes are sealed by the local OS-held identity in the import transaction.
CREATE TABLE e2_origin_seals(origin TEXT PRIMARY KEY,incarnation TEXT NOT NULL UNIQUE,author BLOB NOT NULL CHECK(length(author)=65),seq INTEGER NOT NULL CHECK(seq BETWEEN 1 AND 256),hash BLOB NOT NULL CHECK(length(hash)=32),signature BLOB NOT NULL CHECK(length(signature)=64));
CREATE TABLE e2_originals(event TEXT PRIMARY KEY,origin TEXT NOT NULL REFERENCES e2_origin_seals(origin),seq INTEGER NOT NULL CHECK(seq BETWEEN 1 AND 256),hash BLOB NOT NULL CHECK(length(hash)=32),envelope BLOB NOT NULL CHECK(length(envelope) BETWEEN 1 AND 16384),UNIQUE(origin,seq));
CREATE TABLE e2_quarantine(event TEXT PRIMARY KEY,hash BLOB NOT NULL CHECK(length(hash)=32),core BLOB NOT NULL CHECK(length(core) BETWEEN 1 AND 4194304),envelope BLOB NOT NULL CHECK(length(envelope) BETWEEN 1 AND 16384));
