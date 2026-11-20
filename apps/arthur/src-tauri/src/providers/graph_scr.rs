//! Shared role-frame wire format for independently produced SCR readings.
use crate::graph_v2::semantic_representation::{Link, Scope};
use serde_json::{json, Value};

use super::graph_semantic::{enumeration, object};

pub(super) fn frames() -> Value {
    let slots = object(json!({
        "assertion":{"type":"integer"},
        "additional_assertions":{"type":"array","items":{"type":"integer"}}
    }));
    let frame = |has_role| {
        let links = Link::ALL
            .into_iter()
            .filter(|link| link.reference_role().is_some() == has_role)
            .collect::<Vec<_>>();
        object(json!({
            "a":slots,"b":slots,"link":enumeration(&links),
            "scope":enumeration(&[Scope::Applicable,Scope::Incompatible,Scope::Unresolved]),
            "reference_side":if has_role { enumeration(&["a","b"]) } else { json!({"type":"null"}) }
        }))
    };
    json!({"anyOf":[frame(true),frame(false)]})
}

pub(super) fn reference_roles() -> Value {
    json!(Link::ALL.map(|link| json!({"link":link,"reference_role":link.reference_role()})))
}
