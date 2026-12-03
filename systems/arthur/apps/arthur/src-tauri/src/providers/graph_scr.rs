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

/// P4 knows the exact selected pair; constrain assertion indexes with enums.
/// Go rejects array uniqueness constraints; Rust enforces uniqueness and length.
/// Native validation remains authoritative (including providers ignoring schema).
pub(super) fn frames_for(input: &crate::graph_v2::classification::Input) -> Value {
    let mut schema = frames();
    for branch in schema["anyOf"].as_array_mut().unwrap() {
        for (side, source) in [("a", &input.a), ("b", &input.b)] {
            let slots = &mut branch["properties"][side]["properties"];
            let max = source.claim.anchors.len().saturating_sub(1);
            let indexes = (0..=max).collect::<Vec<_>>();
            slots["assertion"] = json!({"type":"integer","enum":indexes});
            slots["additional_assertions"] = json!({"type":"array",
                "items":{"type":"integer","enum":indexes}});
        }
    }
    schema
}
