//! Conservative alignment of independently published current-revision claims.
use super::claims::{Claim, ClaimId, Extraction, ExtractionStatus};
use super::classification::fingerprint;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const VERSION: &str = "cg2.evolution.1";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    Unchanged,
    Modified,
    Added,
    Removed,
    Ambiguous,
    Incomplete,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alignment {
    pub old: Option<ClaimId>,
    pub new: Option<ClaimId>,
    pub change: Change,
}

fn normalized(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn semantic_signature(claim: &Claim) -> String {
    fn normalize(value: &mut Value) {
        match value {
            Value::Object(fields) => {
                if fields.contains_key("quote") {
                    // Layout is revision-specific. Field, quotation and order remain significant.
                    fields.remove("start_utf8");
                    fields.remove("end_utf8");
                }
                for item in fields.values_mut() {
                    normalize(item);
                }
            }
            Value::Array(values) => values.iter_mut().for_each(normalize),
            Value::String(text) => *text = normalized(text),
            _ => {}
        }
    }
    let mut value = serde_json::to_value(claim).expect("typed claim");
    value.as_object_mut().unwrap().remove("id");
    normalize(&mut value);
    fingerprint(&value)
}

/// Unique full semantic fingerprints match first. A unique subject/predicate
/// continuation is only a modified alignment and always needs revalidation.
pub fn align(old: Option<&Extraction>, new: Option<&Extraction>) -> Vec<Alignment> {
    if new.is_none_or(|e| e.status != ExtractionStatus::Complete)
        || old.is_some_and(|e| e.status != ExtractionStatus::Complete)
    {
        return vec![Alignment {
            old: None,
            new: None,
            change: Change::Incomplete,
        }];
    }
    let old = old.map_or(&[][..], |e| e.claims.as_slice());
    let new = new.unwrap().claims.as_slice();
    let mut result = Vec::new();
    let mut used_old = BTreeSet::new();
    let mut used_new = BTreeSet::new();
    for (change, signature) in [
        (
            Change::Unchanged,
            semantic_signature as fn(&Claim) -> String,
        ),
        (Change::Modified, |c: &Claim| {
            fingerprint(&(normalized(&c.subject), normalized(&c.predicate)))
        }),
    ] {
        let group = |claims: &[Claim], used: &BTreeSet<usize>| {
            let mut groups = BTreeMap::<String, Vec<usize>>::new();
            for (i, claim) in claims.iter().enumerate().filter(|(i, _)| !used.contains(i)) {
                groups.entry(signature(claim)).or_default().push(i);
            }
            groups
        };
        let older = group(old, &used_old);
        let newer = group(new, &used_new);
        for (key, indices) in older {
            let Some(other) = newer.get(&key) else {
                continue;
            };
            if let ([a], [b]) = (indices.as_slice(), other.as_slice()) {
                used_old.insert(*a);
                used_new.insert(*b);
                result.push(Alignment {
                    old: Some(old[*a].id.clone()),
                    new: Some(new[*b].id.clone()),
                    change,
                });
            } else {
                for a in indices {
                    used_old.insert(a);
                    result.push(Alignment {
                        old: Some(old[a].id.clone()),
                        new: None,
                        change: Change::Ambiguous,
                    });
                }
                for &b in other {
                    used_new.insert(b);
                    result.push(Alignment {
                        old: None,
                        new: Some(new[b].id.clone()),
                        change: Change::Ambiguous,
                    });
                }
            }
        }
    }
    result.extend(
        old.iter()
            .enumerate()
            .filter(|(i, _)| !used_old.contains(i))
            .map(|(_, c)| Alignment {
                old: Some(c.id.clone()),
                new: None,
                change: Change::Removed,
            }),
    );
    result.extend(
        new.iter()
            .enumerate()
            .filter(|(i, _)| !used_new.contains(i))
            .map(|(_, c)| Alignment {
                old: None,
                new: Some(c.id.clone()),
                change: Change::Added,
            }),
    );
    result
}
