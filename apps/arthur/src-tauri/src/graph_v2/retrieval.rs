//! Pure ranking over immutable, project-scoped snapshots.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Endpoint {
    pub object: String,
    pub revision: String,
    pub claim: Option<String>,
}

pub struct Document {
    pub endpoint: Endpoint,
    pub text: String,
    pub vector: Option<Vec<f32>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    SemanticObject,
    SemanticClaim,
    LexicalObject,
    LexicalClaim,
    Graph,
    Exhaustive,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Pair {
    pub focus: Endpoint,
    pub other: Endpoint,
}

#[derive(Clone, Debug, Serialize)]
pub struct Candidate {
    pub pair: Pair,
    pub channels: BTreeMap<Channel, usize>,
    pub score: f64,
}

#[derive(Debug, Serialize)]
pub struct DiscoveryStamp {
    pub project: String,
    pub epoch: String,
    pub objects: BTreeMap<String, (String, i64, Option<String>)>,
}

#[derive(Debug, Serialize)]
pub struct Discovery {
    /// Bounded identity/rank diagnostics; never source text or vector contents.
    pub diagnostics: serde_json::Value,
    pub stamp: Option<DiscoveryStamp>,
    pub candidates: Vec<Candidate>,
    pub channel_hits: BTreeMap<Channel, usize>,
    pub ranked_pairs: usize,
    pub initial_budget: usize,
    pub final_budget: usize,
    pub partial_budget: bool,
    pub partial_claims: bool,
    pub missing_vectors: usize,
    pub objects: usize,
    pub graph_truncated: bool,
}

#[derive(Clone)]
pub struct Policy {
    pub minimum: usize,
    pub initial: usize,
    pub maximum: usize,
    pub exhaustive_objects: usize,
    pub per_object: usize,
    pub channel_quota: usize,
    pub channel_depth: usize,
    pub weights: [f64; 5],
    pub rrf_offset: f64,
    pub graph_hops: usize,
    pub graph_nodes: usize,
    pub max_objects: usize,
    pub max_documents: usize,
    pub max_comparisons: usize,
    pub max_vector_coordinates: usize,
    pub max_lexical_bytes: usize,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            minimum: 8,
            initial: 20,
            maximum: 120,
            exhaustive_objects: 10,
            per_object: 8,
            channel_quota: 2,
            channel_depth: 160,
            weights: [1.0; 5],
            rrf_offset: 30.0,
            graph_hops: 2,
            graph_nodes: 64,
            max_objects: 500,
            max_documents: 2000,
            max_comparisons: 40_000,
            max_vector_coordinates: 16_000_000,
            max_lexical_bytes: 16 * 1024 * 1024,
        }
    }
}

impl Policy {
    pub fn valid(&self) -> bool {
        self.minimum > 0
            && self.minimum <= self.initial
            && self.initial <= self.maximum
            && self.maximum <= 10_000
            && self.channel_depth > 0
            && self.channel_depth <= 10_000
            && self.per_object > 0
            && self.channel_quota <= self.maximum
            && self.graph_hops <= 4
            && self.graph_nodes <= 1000
            && (1..=4000).contains(&self.max_objects)
            && (1..=4096).contains(&self.max_documents)
            && (1..=200_000).contains(&self.max_comparisons)
            && (1..=100_000_000).contains(&self.max_vector_coordinates)
            && (16_384..=64 * 1024 * 1024).contains(&self.max_lexical_bytes)
            && self.rrf_offset.is_finite()
            && self.rrf_offset >= 1.0
            && self
                .weights
                .iter()
                .all(|w| w.is_finite() && (0.0..=100.0).contains(w))
    }
}

type Terms = BTreeMap<String, usize>;

fn terms(text: &str) -> Terms {
    let mut found = Terms::new();
    // Preserve negation and technical identifiers. Add identifier components
    // alongside the full token so GraphId and Graph_Id have recoverable terms.
    for raw in text.split(|c: char| !c.is_alphanumeric() && c != '_') {
        let lower = raw.to_lowercase();
        if lower.is_empty() {
            continue;
        }
        for component in lower
            .split('_')
            .filter(|word| !word.is_empty() && *word != lower)
        {
            *found.entry(component.into()).or_default() += 1;
        }
        *found.entry(lower).or_default() += 1;
    }
    found
}

struct Bm25 {
    counts: Vec<Terms>,
    lengths: Vec<usize>,
    frequencies: [Terms; 2],
    sizes: [usize; 2],
    average: [f64; 2],
}

impl Bm25 {
    fn new(documents: &[Document]) -> Self {
        let mut index = Self {
            counts: Vec::with_capacity(documents.len()),
            lengths: Vec::with_capacity(documents.len()),
            frequencies: Default::default(),
            sizes: [0; 2],
            average: [0.0; 2],
        };
        for document in documents {
            let kind = usize::from(document.endpoint.claim.is_some());
            let counts = terms(&document.text);
            let length: usize = counts.values().sum();
            for term in counts.keys() {
                *index.frequencies[kind].entry(term.clone()).or_default() += 1;
            }
            index.sizes[kind] += 1;
            index.average[kind] += length as f64;
            index.counts.push(counts);
            index.lengths.push(length);
        }
        for kind in 0..2 {
            index.average[kind] /= index.sizes[kind].max(1) as f64;
        }
        index
    }

    fn score(&self, source: usize, target: usize, kind: usize) -> f64 {
        let k1 = 1.2;
        let norm = k1 * (0.25 + 0.75 * self.lengths[target] as f64 / self.average[kind].max(1.0));
        self.counts[source]
            .keys()
            .filter_map(|term| {
                let tf = *self.counts[target].get(term)? as f64;
                let df = *self.frequencies[kind].get(term)? as f64;
                let idf = (1.0 + (self.sizes[kind] as f64 - df + 0.5) / (df + 0.5)).ln();
                Some(idf * tf * (k1 + 1.0) / (tf + norm))
            })
            .sum()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum SearchError {
    Cancelled,
    InvalidPolicy,
    MissingFocus,
}

// Frozen retrieval policy: each argument is an independent input; bundling them would reshape the retrieval API.
#[allow(clippy::too_many_arguments)]
pub fn discover(
    docs: &[Document],
    focus: &str,
    graph: &BTreeMap<String, usize>,
    graph_truncated: bool,
    partial_claims: bool,
    truncated: bool,
    policy: &Policy,
    cancel: &AtomicBool,
) -> Result<Discovery, SearchError> {
    if !policy.valid() {
        return Err(SearchError::InvalidPolicy);
    }
    let sources: Vec<_> = docs
        .iter()
        .enumerate()
        .filter(|(_, d)| d.endpoint.object == focus)
        .collect();
    if sources.is_empty() {
        return Err(SearchError::MissingFocus);
    }
    let lexical = Bm25::new(docs);
    // Preserve negation and condition words as lexical signals. A focus that
    // uses them gets more search breadth, without predicting a relation.
    let qualifiers = [
        "not",
        "never",
        "unless",
        "if",
        "не",
        "никога",
        "освен",
        "ако",
    ];
    let qualified_focus = sources.iter().any(|(index, _)| {
        qualifiers
            .iter()
            .any(|term| lexical.counts[*index].contains_key(*term))
    });

    let channel_list = [
        Channel::SemanticObject,
        Channel::SemanticClaim,
        Channel::LexicalObject,
        Channel::LexicalClaim,
        Channel::Graph,
    ];
    let enabled = |channel| {
        channel_list
            .iter()
            .zip(policy.weights)
            .any(|(item, weight)| *item == channel && weight > 0.0)
    };
    let mut pairs = BTreeMap::<Pair, BTreeMap<Channel, usize>>::new();
    let mut channel_truncated = false;
    let objects = docs.iter().filter(|d| d.endpoint.claim.is_none()).count();
    let exhaustive = !truncated && objects <= policy.exhaustive_objects;
    let mut comparisons = 0;
    let mut coordinates = 0usize;
    for (source_index, source) in sources {
        let mut rankings = BTreeMap::<Channel, Vec<(f64, &Endpoint)>>::new();
        for (target_index, target) in docs.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return Err(SearchError::Cancelled);
            }
            if target.endpoint.object == focus
                || source.endpoint.claim.is_some() != target.endpoint.claim.is_some()
            {
                continue;
            }
            if comparisons == policy.max_comparisons {
                channel_truncated = true;
                break;
            }
            comparisons += 1;
            let claim = source.endpoint.claim.is_some();
            let bm25 = lexical.score(source_index, target_index, usize::from(claim));
            let channel = if claim {
                Channel::LexicalClaim
            } else {
                Channel::LexicalObject
            };
            if bm25 > 0.0 && enabled(channel) {
                rankings
                    .entry(channel)
                    .or_default()
                    .push((bm25, &target.endpoint));
            }
            let channel = if claim {
                Channel::SemanticClaim
            } else {
                Channel::SemanticObject
            };
            if let (Some(a), Some(b), true) = (&source.vector, &target.vector, enabled(channel)) {
                if coordinates.saturating_add(a.len()) > policy.max_vector_coordinates {
                    channel_truncated = true;
                } else if a.len() == b.len() {
                    coordinates += a.len();
                    let dot: f64 = a
                        .iter()
                        .zip(b)
                        .map(|(x, y)| f64::from(*x) * f64::from(*y))
                        .sum();
                    rankings
                        .entry(channel)
                        .or_default()
                        .push((dot, &target.endpoint));
                }
            }
            if !claim && enabled(Channel::Graph) {
                if let Some(hop) = graph.get(&target.endpoint.object) {
                    rankings
                        .entry(Channel::Graph)
                        .or_default()
                        .push((-(*hop as f64), &target.endpoint));
                }
            }
            if exhaustive {
                rankings
                    .entry(Channel::Exhaustive)
                    .or_default()
                    .push((0.0, &target.endpoint));
            }
        }
        for (channel, mut ranked) in rankings {
            ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(b.1)));
            let depth = if channel == Channel::Exhaustive {
                ranked.len()
            } else {
                policy.channel_depth
            };
            channel_truncated |= !exhaustive && ranked.len() > depth;
            for (index, (_, target)) in ranked.into_iter().take(depth).enumerate() {
                pairs
                    .entry(Pair {
                        focus: source.endpoint.clone(),
                        other: target.clone(),
                    })
                    .or_default()
                    .insert(channel, index + 1);
            }
        }
    }
    let mut channel_hits = BTreeMap::new();
    for channel in channel_list {
        channel_hits.insert(
            channel,
            pairs
                .values()
                .filter(|origins| origins.contains_key(&channel))
                .count(),
        );
    }
    let mut ranked: Vec<_> = pairs
        .into_iter()
        .map(|(pair, channels)| {
            let score = channel_list
                .iter()
                .zip(policy.weights)
                .filter_map(|(channel, weight)| {
                    channels
                        .get(channel)
                        .map(|rank| weight / (policy.rrf_offset + *rank as f64))
                })
                .sum::<f64>();
            Candidate {
                pair,
                channels,
                score,
            }
        })
        .collect();
    ranked.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.pair.cmp(&b.pair))
    });
    let initial_budget = policy.initial;
    let source_claims = docs
        .iter()
        .filter(|d| d.endpoint.object == focus && d.endpoint.claim.is_some())
        .count();
    let disagreement = ranked
        .iter()
        .filter(|c| {
            c.channels.keys().any(|k| *k != Channel::Exhaustive)
                && c.channels
                    .keys()
                    .filter(|k| **k != Channel::Exhaustive)
                    .count()
                    == 1
        })
        .count();
    let tail_flat = ranked
        .get(initial_budget.saturating_sub(1))
        .zip(ranked.get(initial_budget))
        .is_some_and(|(a, b)| b.score >= a.score * 0.85);
    let extra = source_claims.saturating_mul(2)
        + objects.max(1).ilog2() as usize
        + usize::from(
            disagreement > ranked.len() / 2 || tail_flat || partial_claims || qualified_focus,
        ) * (initial_budget / 2);
    let intended = if exhaustive {
        if source_claims > 0 {
            ranked
                .iter()
                .filter(|c| c.pair.focus.claim.is_some())
                .count()
        } else {
            ranked.len()
        }
    } else {
        initial_budget.saturating_add(extra).max(policy.minimum)
    };
    let limit = intended.min(policy.maximum);
    // Objects nominate opportunities; only claim pairs consume classification slots.
    if source_claims > 0 && ranked.iter().any(|c| c.pair.other.claim.is_some()) {
        let (candidates, diagnostics) = admit_claims(&ranked, limit, exhaustive, policy);
        return Ok(Discovery {
            diagnostics,
            stamp: None,
            partial_budget: truncated
                || channel_truncated
                || intended > policy.maximum
                || candidates.len()
                    < ranked
                        .iter()
                        .filter(|c| c.pair.focus.claim.is_some())
                        .count(),
            candidates,
            channel_hits,
            ranked_pairs: ranked.len(),
            initial_budget,
            final_budget: limit,
            partial_claims,
            missing_vectors: docs.iter().filter(|d| d.vector.is_none()).count(),
            objects,
            graph_truncated,
        });
    }
    let mut taken = BTreeSet::new();
    let mut by_object = BTreeMap::<&str, usize>::new();
    let mut order = Vec::new();
    let mut take = |index: usize| {
        let object = ranked[index].pair.other.object.as_str();
        let count = by_object.entry(object).or_default();
        if order.len() < limit && (exhaustive || *count < policy.per_object) && taken.insert(index)
        {
            *count += 1;
            order.push(index);
        }
    };
    for (channel, weight) in channel_list.into_iter().zip(policy.weights) {
        if weight <= 0.0 {
            continue;
        }
        let mut pool: Vec<_> = ranked
            .iter()
            .enumerate()
            .filter_map(|(index, candidate)| {
                candidate.channels.get(&channel).map(|rank| (*rank, index))
            })
            .collect();
        pool.sort_unstable();
        for (_, index) in pool.into_iter().take(policy.channel_quota) {
            take(index);
        }
    }
    for index in 0..ranked.len() {
        take(index);
    }
    order.sort_unstable();
    let ranked_pairs = ranked.len();
    let partial_budget =
        truncated || channel_truncated || intended > policy.maximum || order.len() < ranked_pairs;
    let chosen: BTreeSet<_> = order.into_iter().collect();
    let candidates = ranked
        .into_iter()
        .enumerate()
        .filter_map(|(index, c)| chosen.contains(&index).then_some(c))
        .collect();
    Ok(Discovery {
        diagnostics: serde_json::json!({"version":"cg2.discovery.2","object_only":true}),
        stamp: None,
        candidates,
        channel_hits,
        ranked_pairs,
        initial_budget,
        final_budget: limit,
        partial_budget,
        partial_claims,
        missing_vectors: docs.iter().filter(|d| d.vector.is_none()).count(),
        objects,
        graph_truncated,
    })
}

/// Round-robin semantic admission protects each claim's best translations from
/// lexical-vote dominance. Object expansion is independently bounded and ranked;
/// the remaining slots retain lexical quotas and the original hybrid ranking.
fn admit_claims(
    ranked: &[Candidate],
    limit: usize,
    exhaustive: bool,
    policy: &Policy,
) -> (Vec<Candidate>, serde_json::Value) {
    let claims: Vec<usize> = ranked
        .iter()
        .enumerate()
        .filter(|(_, c)| c.pair.focus.claim.is_some() && c.pair.other.claim.is_some())
        .map(|(i, _)| i)
        .collect();
    let focus: BTreeSet<_> = claims.iter().map(|&i| &ranked[i].pair.focus).collect();
    let mut chosen = BTreeMap::<usize, &'static str>::new();
    let mut counts = BTreeMap::<&str, usize>::new();
    // Local helper over the frozen scoring state; the loop locals are passed explicitly.
    #[allow(clippy::too_many_arguments)]
    fn take<'a>(
        i: usize,
        reason: &'static str,
        ranked: &'a [Candidate],
        limit: usize,
        exhaustive: bool,
        cap: usize,
        chosen: &mut BTreeMap<usize, &'static str>,
        counts: &mut BTreeMap<&'a str, usize>,
    ) {
        let object = ranked[i].pair.other.object.as_str();
        if chosen.len() < limit
            && !chosen.contains_key(&i)
            && (exhaustive || counts.get(object).copied().unwrap_or(0) < cap)
        {
            chosen.insert(i, reason);
            *counts.entry(object).or_default() += 1;
        }
    }
    // Round first, then stable claim identity: no focus can spend all semantic
    // reservations ahead of another. Reservations use existing channel quota.
    for round in 0..policy.channel_quota {
        for f in &focus {
            let mut pool: Vec<_> = claims
                .iter()
                .copied()
                .filter(|&i| &ranked[i].pair.focus == *f)
                .filter_map(|i| {
                    ranked[i]
                        .channels
                        .get(&Channel::SemanticClaim)
                        .map(|r| (*r, i))
                })
                .collect();
            pool.sort_unstable();
            if let Some(&(_, i)) = pool.get(round) {
                take(
                    i,
                    "per_claim_semantic",
                    ranked,
                    limit,
                    exhaustive,
                    policy.per_object,
                    &mut chosen,
                    &mut counts,
                );
            }
        }
    }
    let mut objects: Vec<_> = ranked
        .iter()
        .filter(|c| c.pair.focus.claim.is_none())
        .filter(|c| {
            c.channels
                .get(&Channel::SemanticObject)
                .is_some_and(|r| *r <= 8)
                || c.channels
                    .get(&Channel::LexicalObject)
                    .is_some_and(|r| *r <= policy.channel_quota)
                || c.channels
                    .get(&Channel::Graph)
                    .is_some_and(|r| *r <= policy.channel_quota)
        })
        .collect();
    objects.sort_by_key(|c| {
        (
            c.channels
                .get(&Channel::SemanticObject)
                .copied()
                .unwrap_or(usize::MAX),
            &c.pair.other,
        )
    });
    objects.truncate(8 + policy.channel_quota.min(2));
    let expansion_limit = limit.saturating_mul(3) / 5;
    let before = chosen.len();
    // One best claim per focus claim in a nominated object. No Cartesian paid
    // expansion, no invented claim, and no new cosine work beyond ranked hits.
    for f in &focus {
        for object in &objects {
            if chosen.len().saturating_sub(before) >= expansion_limit {
                break;
            }
            let semantic = object.channels.contains_key(&Channel::SemanticObject);
            let mut pool: Vec<_> = claims
                .iter()
                .copied()
                .filter(|&i| {
                    &ranked[i].pair.focus == *f
                        && ranked[i].pair.other.object == object.pair.other.object
                })
                .collect();
            pool.sort_by_key(|&i| {
                (
                    ranked[i]
                        .channels
                        .get(&if semantic {
                            Channel::SemanticClaim
                        } else {
                            Channel::LexicalClaim
                        })
                        .copied()
                        .unwrap_or(usize::MAX),
                    i,
                )
            });
            if let Some(&i) = pool.first() {
                take(
                    i,
                    "object_to_claim",
                    ranked,
                    limit,
                    exhaustive,
                    policy.per_object,
                    &mut chosen,
                    &mut counts,
                );
            }
        }
    }
    for round in 0..policy.channel_quota {
        for f in &focus {
            let mut pool: Vec<_> = claims
                .iter()
                .copied()
                .filter(|&i| &ranked[i].pair.focus == *f)
                .filter_map(|i| {
                    ranked[i]
                        .channels
                        .get(&Channel::LexicalClaim)
                        .map(|r| (*r, i))
                })
                .collect();
            pool.sort_unstable();
            if let Some(&(_, i)) = pool.get(round) {
                take(
                    i,
                    "per_claim_lexical",
                    ranked,
                    limit,
                    exhaustive,
                    policy.per_object,
                    &mut chosen,
                    &mut counts,
                );
            }
        }
    }
    for &i in &claims {
        take(
            i,
            "hybrid_rank",
            ranked,
            limit,
            exhaustive,
            policy.per_object,
            &mut chosen,
            &mut counts,
        );
    }
    let entries:Vec<_> = chosen.iter().map(|(&i,reason)| serde_json::json!({"pair":ranked[i].pair,"rank":i+1,"channels":ranked[i].channels,"rrf_score":ranked[i].score,"admission":reason}))
        .chain(claims.iter().filter(|i| !chosen.contains_key(i)).take(128).map(|&i| serde_json::json!({"pair":ranked[i].pair,"rank":i+1,"channels":ranked[i].channels,"rrf_score":ranked[i].score,"exclusion":if counts.get(ranked[i].pair.other.object.as_str()).copied().unwrap_or(0)>=policy.per_object {"object_diversity"}else{"claim_budget"}})))
        .take(256).collect();
    let diagnostics = serde_json::json!({"version":"cg2.discovery.2","claim_budget":limit,"object_nominations":objects.iter().map(|c| &c.pair.other).collect::<Vec<_>>(),"object_expansions":chosen.values().filter(|r| **r=="object_to_claim").count(),"entries":entries,"trace_truncated":chosen.len()+claims.len().saturating_sub(chosen.len()).min(128)>256});
    (
        chosen.keys().map(|&i| ranked[i].clone()).collect(),
        diagnostics,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_expansion_recovers_a_later_candidate_and_is_deterministic() {
        let docs: Vec<_> = (0..16)
            .map(|index| Document {
                endpoint: Endpoint {
                    object: format!("node-{index:02}"),
                    revision: "r1".into(),
                    claim: None,
                },
                text: "Bulgarian инженер Graph_ID".into(),
                vector: None,
            })
            .collect();
        let stop = AtomicBool::new(false);
        let policy = Policy {
            minimum: 1,
            initial: 2,
            maximum: 16,
            exhaustive_objects: 0,
            channel_quota: 0,
            ..Default::default()
        };
        let run = |policy: &Policy| {
            discover(
                &docs,
                "node-00",
                &BTreeMap::new(),
                false,
                true,
                false,
                policy,
                &stop,
            )
            .unwrap()
        };
        let initial = run(&Policy {
            maximum: 2,
            ..policy.clone()
        });
        let expanded = run(&policy);
        let found = |discovery: &Discovery| {
            discovery
                .candidates
                .iter()
                .any(|item| item.pair.other.object == "node-06")
        };
        assert!(!found(&initial));
        assert!(found(&expanded));
        assert!(initial.partial_budget);
        assert_eq!(
            expanded
                .candidates
                .iter()
                .map(|item| &item.pair)
                .collect::<Vec<_>>(),
            run(&policy)
                .candidates
                .iter()
                .map(|item| &item.pair)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn work_ceiling_is_partial_and_cancellation_interrupts_search() {
        let docs: Vec<_> = (0..4)
            .map(|index| Document {
                endpoint: Endpoint {
                    object: index.to_string(),
                    revision: "r".into(),
                    claim: None,
                },
                text: "keyword".into(),
                vector: Some(vec![1.0]),
            })
            .collect();
        let stop = AtomicBool::new(false);
        let policy = Policy {
            max_comparisons: 1,
            ..Default::default()
        };
        assert!(
            discover(
                &docs,
                "0",
                &BTreeMap::new(),
                false,
                false,
                false,
                &policy,
                &stop
            )
            .unwrap()
            .partial_budget
        );
        stop.store(true, Ordering::Relaxed);
        assert_eq!(
            discover(
                &docs,
                "0",
                &BTreeMap::new(),
                false,
                false,
                false,
                &policy,
                &stop
            )
            .unwrap_err(),
            SearchError::Cancelled
        );
    }
}

#[cfg(test)]
mod fair_admission_tests {
    use super::*;
    fn doc(object: &str, claim: Option<&str>, text: &str, v: Option<Vec<f32>>) -> Document {
        Document {
            endpoint: Endpoint {
                object: object.into(),
                revision: "r".into(),
                claim: claim.map(str::to_owned),
            },
            text: text.into(),
            vector: v,
        }
    }
    #[test]
    fn graph_fair_semantic_reservations_survive_lexical_dominance_for_each_claim() {
        let mut docs = vec![doc(
            "focus",
            None,
            "local physics energy report",
            Some(vec![1., 0., 0.]),
        )];
        for i in 0..3 {
            let mut v = vec![0.; 3];
            v[i] = 1.;
            docs.push(doc(
                "focus",
                Some(&format!("f{i}")),
                "local physics energy report",
                Some(v.clone()),
            ));
            docs.push(doc(
                &format!("translation{i}"),
                None,
                "異なる言語",
                Some(v.clone()),
            ));
            docs.push(doc(
                &format!("translation{i}"),
                Some(&format!("t{i}")),
                "異なる言語",
                Some(v),
            ));
        }
        for i in 0..16 {
            docs.push(doc(
                &format!("lexical{i}"),
                None,
                "local physics energy report",
                Some(vec![0.7, 0.7, 0.]),
            ));
            docs.push(doc(
                &format!("lexical{i}"),
                Some("claim"),
                "local physics energy report",
                Some(vec![0.7, 0.7, 0.]),
            ));
        }
        let p = Policy {
            minimum: 8,
            initial: 10,
            maximum: 24,
            exhaustive_objects: 0,
            ..Default::default()
        };
        let d = discover(
            &docs,
            "focus",
            &BTreeMap::new(),
            false,
            false,
            false,
            &p,
            &AtomicBool::new(false),
        )
        .unwrap();
        for i in 0..3 {
            assert!(d
                .candidates
                .iter()
                .any(|c| c.pair.focus.claim.as_deref() == Some(&format!("f{i}"))
                    && c.pair.other.claim.as_deref() == Some(&format!("t{i}"))));
        }
        assert!(d
            .candidates
            .iter()
            .all(|c| c.pair.focus.claim.is_some() && c.pair.other.claim.is_some()));
        assert!(d.candidates.len() <= 24);
        assert!(d
            .candidates
            .iter()
            .any(|c| c.channels.contains_key(&Channel::LexicalClaim)));
        assert!(d.diagnostics["entries"].as_array().unwrap().len() <= 256);
    }
    #[test]
    fn graph_object_semantics_expand_current_claims_without_a_claim_vector() {
        let docs = vec![
            doc("focus", None, "narrative", Some(vec![1., 0.])),
            doc("focus", Some("f"), "English", None),
            doc("target", None, "разказ", Some(vec![1., 0.])),
            doc("target", Some("t"), "Български", None),
        ];
        // A source-backed pair needs some rankable claim signal. Missing claim
        // vectors and disjoint terms must not cause invented/unscored expansion.
        let d = discover(
            &docs,
            "focus",
            &BTreeMap::new(),
            false,
            true,
            false,
            &Policy {
                exhaustive_objects: 0,
                ..Default::default()
            },
            &AtomicBool::new(false),
        )
        .unwrap();
        assert!(d.partial_claims);
        assert!(!d.candidates.iter().any(|c| c.pair.other.claim.is_some()));
    }
}
