-- CGv2.5 Phase 0b: bounded cross-source evolution scheduling.
-- Exclusivity moves from the project to the source object: a worker may hold
-- several leases in one project (the worker bounds how many), but never two
-- running jobs for the same source. Fencing, plans, attempt ledgers and pair
-- ownership are unchanged. No row is rewritten.
DROP INDEX cg2_evolution_owner;
CREATE UNIQUE INDEX cg2_evolution_source_owner ON cg2_evolution_jobs(project_id,object_id) WHERE state='running';
