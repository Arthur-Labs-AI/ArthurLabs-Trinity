//! Cognitive Graph v2 contracts, compiled by the standalone P0 benchmark.
pub mod benchmark;
pub mod claims;
pub mod decision;
pub mod ontology;
pub mod project;

pub const ONTOLOGY_VERSION: &str = "cg2.ontology.1";
pub const CLAIMS_VERSION: &str = "cg2.claims.1";

pub mod retrieval;
pub mod embedding;

pub mod classification;
pub mod drex_calibration;

#[cfg(test)]
pub mod verification;
pub(crate) mod semantic_contract;

#[cfg(test)]
pub mod evolution;

pub(crate) mod semantic_representation;
