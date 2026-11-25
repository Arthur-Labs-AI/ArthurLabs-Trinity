//! Cognitive Graph v2 contracts, compiled by the standalone P0 benchmark.
pub mod benchmark;
pub mod claims;
pub mod decision;
pub mod ontology;
pub mod project;

pub const ONTOLOGY_VERSION: &str = "cg2.ontology.1";
pub const CLAIMS_VERSION: &str = "cg2.claims.1";

pub mod embedding;
pub mod retrieval;

pub mod classification;
pub mod drex_calibration;

pub(crate) mod semantic_contract;
pub mod verification;

pub mod evolution;

pub(crate) mod semantic_representation;

pub(crate) mod app_usage;

pub mod proposition_contract;
pub mod reasoner;
pub mod segments;
pub mod tiers;
