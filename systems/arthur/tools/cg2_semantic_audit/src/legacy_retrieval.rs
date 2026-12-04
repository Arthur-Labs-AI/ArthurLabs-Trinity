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

#[derive(Debug, Serialize)]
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

#[allow(clippy::too_many_arguments)] // legacy retrieval baseline kept call-compatible for audit replay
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
        ranked.len()
    } else {
        initial_budget.saturating_add(extra).max(policy.minimum)
    };
    let limit = intended.min(policy.maximum);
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
