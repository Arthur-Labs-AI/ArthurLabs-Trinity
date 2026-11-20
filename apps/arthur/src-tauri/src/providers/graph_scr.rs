//! Shared wire schema for two independently produced SCR readings.
use crate::graph_v2::semantic_representation::{Link, Role, Scope};
use serde_json::{json, Value};

use super::graph_semantic::{enumeration, object};

pub(super) fn reading_schema(links: &[Link]) -> Value {
    reading_schema_with_endpoint(links, endpoint_schema())
}

pub(super) fn endpoint_schema() -> Value {
    object(json!({
        "role":enumeration(&Role::ALL),
        "assertion":{"type":"integer"},
        "additional_assertions":{"type":"array","items":{"type":"integer"}},
        "context":{"type":"array","items":{"type":"integer"}}
    }))
}

pub(super) fn reading_schema_with_endpoint(links: &[Link], endpoint: Value) -> Value {
    object(json!({
        "a":endpoint,"b":endpoint,
        "link":enumeration(links),
        "scope":enumeration(&[Scope::Applicable,Scope::Incompatible,Scope::Unresolved])
    }))
}
