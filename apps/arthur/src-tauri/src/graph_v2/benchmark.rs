use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::claims::{Claim, ClaimId, Extraction, ExtractionStatus, ObjectId, ProjectId, Snapshot};
use super::decision::{validate_evidence, Evidence, Judgement, Pair, Verdict};
use super::ontology::{Label, RelationKind};
use super::ONTOLOGY_VERSION;

pub const CORPUS_SCHEMA: &str = "cg2.corpus.1";
pub const RUN_SCHEMA: &str = "cg2.run.1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Split {
    Train,
    Development,
    Evaluation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    Bg,
    En,
    Mixed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    Explicit,
    Implicit,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Impact {
    Ordinary,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewConfidence {
    Clear,
    Adjudicated,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Annotation {
    pub pair: Pair,
    pub language: Language,
    pub gold: Label,
    pub evidence: Vec<Evidence>,
    pub acceptable_alternative: Option<Label>,
    pub rationale: String,
    pub basis: Basis,
    pub impact: Impact,
    pub reviewer: String,
    pub review_confidence: ReviewConfidence,
    pub adjudication: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GoldObject {
    pub snapshot: Snapshot,
    pub extraction: Extraction,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    pub id: String,
    pub event: String,
    /// For a closed world, score every cross-object claim pair at this checkpoint.
    pub closed_world: bool,
    pub objects: Vec<GoldObject>,
    pub pairs: Vec<Annotation>,
}

impl Checkpoint {
    fn claims(&self) -> BTreeMap<&ClaimId, &GoldObject> {
        self.objects
            .iter()
            .flat_map(|object| {
                object
                    .extraction
                    .claims
                    .iter()
                    .map(move |claim| (&claim.id, object))
            })
            .collect()
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub id: ProjectId,
    pub checkpoints: Vec<Checkpoint>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Corpus {
    pub schema: String,
    pub version: String,
    pub ontology_version: String,
    pub split: Split,
    pub projects: Vec<Project>,
}

pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn load_corpus(bytes: &[u8]) -> Result<Corpus, String> {
    let corpus: Corpus = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
    corpus.validate()?;
    Ok(corpus)
}

fn canonical<T: Ord>(a: T, b: T) -> (T, T) {
    if a < b {
        (a, b)
    } else {
        (b, a)
    }
}

fn endpoints<'a>(
    pair: &Pair,
    claims: &BTreeMap<&ClaimId, &'a GoldObject>,
) -> Result<(&'a GoldObject, &'a GoldObject), &'static str> {
    Ok((
        *claims.get(&pair.a).ok_or("unknown A claim")?,
        *claims.get(&pair.b).ok_or("unknown B claim")?,
    ))
}

fn check_label(label: Label, pair: &Pair) -> Result<(), &'static str> {
    if let Label::Relation { kind, direction } = label {
        kind.endpoints(direction, &pair.a.0, &pair.b.0)?;
    }
    Ok(())
}

impl Corpus {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema != CORPUS_SCHEMA
            || self.ontology_version != ONTOLOGY_VERSION
            || self.version.trim().is_empty()
            || self.projects.is_empty()
        {
            return Err("unknown or empty corpus manifest".into());
        }
        let mut projects = BTreeSet::new();
        let mut steps = BTreeSet::new();
        let mut pairs = BTreeSet::new();
        let mut revisions = BTreeMap::new();
        let mut claim_owners = BTreeMap::new();
        for project in &self.projects {
            if project.id.0.trim().is_empty()
                || !projects.insert(&project.id)
                || project.checkpoints.is_empty()
            {
                return Err("missing or duplicate source project".into());
            }
            for step in &project.checkpoints {
                if step.id.trim().is_empty()
                    || !steps.insert(&step.id)
                    || step.event.trim().is_empty()
                    || step.objects.is_empty()
                {
                    return Err("invalid or duplicate checkpoint".into());
                }
                let mut objects = BTreeSet::new();
                let mut current_claims = BTreeSet::new();
                for object in &step.objects {
                    let key = &object.snapshot.key;
                    if key.project != project.id
                        || !objects.insert(&key.object)
                        || object.extraction.status != ExtractionStatus::Complete
                    {
                        return Err(format!("{}: invalid current object", step.id));
                    }
                    object
                        .extraction
                        .validate(&object.snapshot)
                        .map_err(|e| format!("{}: {e}", step.id))?;
                    let content = (
                        &object.snapshot.title,
                        &object.snapshot.body,
                        serde_json::to_vec(&object.extraction).map_err(|e| e.to_string())?,
                    );
                    if revisions
                        .insert((&key.object, &key.revision), content.clone())
                        .is_some_and(|old| old != content)
                    {
                        return Err(format!(
                            "{}: same revision has conflicting content or gold extraction",
                            step.id
                        ));
                    }
                    for claim in &object.extraction.claims {
                        if !current_claims.insert(&claim.id)
                            || claim_owners
                                .insert(&claim.id, key)
                                .is_some_and(|old| old != key)
                        {
                            return Err(format!("{}: claim identity reused", step.id));
                        }
                    }
                }
                let claims = step.claims();
                let mut compared = BTreeSet::new();
                for annotation in &step.pairs {
                    let pair = &annotation.pair;
                    let mut check = || -> Result<(), &'static str> {
                        if !pairs.insert(&pair.id)
                            || !compared.insert(canonical(&pair.a, &pair.b))
                            || annotation.reviewer.trim().is_empty()
                            || annotation.rationale.trim().is_empty()
                            || annotation
                                .adjudication
                                .as_ref()
                                .is_some_and(|text| text.trim().is_empty())
                            || (annotation.review_confidence == ReviewConfidence::Adjudicated
                                && annotation.adjudication.is_none())
                        {
                            return Err("duplicate pair or missing review");
                        }
                        let (a, b) = endpoints(pair, &claims)?;
                        let a = (&a.extraction, &a.snapshot);
                        let b = (&b.extraction, &b.snapshot);
                        pair.validate(a, b)?;
                        check_label(annotation.gold, pair)?;
                        if let Some(alternative) = annotation.acceptable_alternative {
                            check_label(alternative, pair)?;
                            if alternative == annotation.gold || annotation.adjudication.is_none() {
                                return Err("alternative needs distinct label and adjudication");
                            }
                        }
                        match annotation.gold {
                            Label::Relation { .. } => {
                                validate_evidence(pair, &annotation.evidence, a, b)?
                            }
                            Label::NO_RELATION if !annotation.evidence.is_empty() => {
                                return Err(
                                    "negative label cannot carry positive relation evidence",
                                );
                            }
                            Label::NO_RELATION => {}
                        }
                        Ok(())
                    };
                    check().map_err(|e| format!("{}: {e}", pair.id))?;
                }
                if step.closed_world {
                    let mut claims_seen = 0;
                    let mut cross_pairs = 0;
                    for object in &step.objects {
                        let count = object.extraction.claims.len();
                        cross_pairs += claims_seen * count;
                        claims_seen += count;
                    }
                    if compared.len() != cross_pairs {
                        return Err(format!("{}: missing closed-world pairs", step.id));
                    }
                }
            }
        }
        Ok(())
    }
}

pub fn validate_splits(corpora: &[Corpus]) -> Result<(), &'static str> {
    let mut projects = BTreeSet::new();
    let mut objects = BTreeMap::new();
    for corpus in corpora {
        for project in &corpus.projects {
            if !projects.insert(&project.id) {
                return Err("source project repeated across corpus files");
            }
            for step in &project.checkpoints {
                for object in &step.objects {
                    if objects
                        .insert(&object.snapshot.key.object, &project.id)
                        .is_some_and(|old| old != &project.id)
                    {
                        return Err("source object repeated across projects");
                    }
                }
            }
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Scripted,
    Live,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Track {
    CommonSix,
    V2Seven,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageVersion {
    pub provider: String,
    pub model: String,
    pub model_revision: Option<String>,
    pub prompt_sha256: String,
    pub config_sha256: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunMetadata {
    pub run_id: String,
    pub repository_revision: String,
    pub corpus_version: String,
    pub corpus_sha256: String,
    pub mode: Mode,
    pub track: Track,
    pub seed: u64,
    pub stages: BTreeMap<String, StageVersion>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(
    tag = "format",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum Prediction {
    Label(Label),
    Abstain,
    ProviderFailure(super::decision::Failure),
    LegacyRelatedTo,
}

impl Prediction {
    fn label(self) -> Option<Label> {
        match self {
            Self::Label(label) => Some(label),
            _ => None,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Run {
    pub schema: String,
    pub metadata: RunMetadata,
    /// Per eligible pair, best 1-based rank across eligible retrieval origins.
    pub claim_ranks: Option<BTreeMap<String, usize>>,
    /// Per checkpoint, object-pair ranks, independent of claim reachability.
    pub object_ranks: Option<BTreeMap<String, Vec<ObjectRank>>>,
    pub classifications: Option<BTreeMap<String, Prediction>>,
    /// Keys are checkpoint IDs, then stable object IDs.
    pub extractions: Option<BTreeMap<String, BTreeMap<ObjectId, Extraction>>>,
    /// Actual emitted Verified judgements indexed by checkpoint.
    pub verified: Option<BTreeMap<String, Vec<Judgement>>>,
    pub cutoffs: Vec<usize>,
    /// Total spend including retries, setup and audits, in integer millionths of USD.
    pub total_cost_microusd: Option<u64>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObjectRank {
    pub a: ObjectId,
    pub b: ObjectId,
    pub rank: usize,
}

#[derive(Default, Debug, Serialize)]
pub struct Counts {
    pub tp: usize,
    pub fp: usize,
    pub fn_: usize,
    pub tn: usize,
}

fn ratio(n: usize, d: usize) -> Option<f64> {
    (d != 0).then(|| n as f64 / d as f64)
}

impl Counts {
    fn precision(&self) -> Option<f64> {
        ratio(self.tp, self.tp + self.fp)
    }
    fn recall(&self) -> Option<f64> {
        ratio(self.tp, self.tp + self.fn_)
    }
    fn f1(&self) -> Option<f64> {
        ratio(2 * self.tp, 2 * self.tp + self.fp + self.fn_)
    }
}

#[derive(Debug, Serialize)]
struct Scores {
    counts: Counts,
    precision: Option<f64>,
    recall: Option<f64>,
    f1: Option<f64>,
    false_positive_rate: Option<f64>,
    false_negative_rate: Option<f64>,
}

impl From<Counts> for Scores {
    fn from(counts: Counts) -> Self {
        Self {
            precision: counts.precision(),
            recall: counts.recall(),
            f1: counts.f1(),
            false_positive_rate: ratio(counts.fp, counts.fp + counts.tn),
            false_negative_rate: ratio(counts.fn_, counts.fn_ + counts.tp),
            counts,
        }
    }
}

fn class(label: Label) -> String {
    match label {
        Label::NO_RELATION => "no_relation".into(),
        Label::Relation { kind, .. } => {
            serde_json::to_value(kind).unwrap().as_str().unwrap().into()
        }
    }
}

fn predicted_class(prediction: Option<Prediction>) -> String {
    match prediction {
        Some(Prediction::Label(label)) => class(label),
        Some(Prediction::Abstain) => "abstain".into(),
        Some(Prediction::ProviderFailure(_)) => "provider_failure".into(),
        Some(Prediction::LegacyRelatedTo) => "legacy_related_to".into(),
        None => "missing".into(),
    }
}

#[derive(Debug, Serialize)]
struct Classification {
    confusion: BTreeMap<String, BTreeMap<String, usize>>,
    per_class: BTreeMap<String, Scores>,
    direction_correct: usize,
    direction_eligible: usize,
    direction_accuracy: Option<f64>,
    strict_accuracy: Option<f64>,
    admissible_accuracy: Option<f64>,
    micro_relation_precision: Option<f64>,
    micro_relation_recall: Option<f64>,
    micro_relation_f1: Option<f64>,
    macro_f1: Option<f64>,
}

fn classification(
    annotations: &[&Annotation],
    predictions: &BTreeMap<String, Prediction>,
    track: Track,
) -> Classification {
    let mut confusion = BTreeMap::<String, BTreeMap<String, usize>>::new();
    let mut strict = 0;
    let mut admissible = 0;
    let mut direction_eligible = 0;
    let mut direction_correct = 0;
    let mut micro = Counts::default();
    for gold in annotations {
        let predicted = predictions.get(&gold.pair.id).copied();
        let label = predicted.and_then(Prediction::label);
        *confusion
            .entry(class(gold.gold))
            .or_default()
            .entry(predicted_class(predicted))
            .or_default() += 1;
        let exact = label == Some(gold.gold);
        strict += usize::from(exact);
        admissible += usize::from(
            exact || label.is_some_and(|label| Some(label) == gold.acceptable_alternative),
        );
        if let (Label::Relation { kind, .. }, Some(Label::Relation { kind: observed, .. })) =
            (gold.gold, label)
        {
            if kind == observed && !kind.symmetric() {
                direction_eligible += 1;
                direction_correct += usize::from(exact);
            }
        }
        let positive = gold.gold != Label::NO_RELATION;
        let emitted = matches!(
            predicted,
            Some(Prediction::Label(Label::Relation { .. }) | Prediction::LegacyRelatedTo)
        );
        micro.tp += usize::from(positive && exact);
        micro.fp += usize::from(emitted && !exact);
        micro.fn_ += usize::from(positive && !exact);
    }
    let mut classes = vec!["no_relation".to_owned()];
    classes.extend(
        RelationKind::ALL
            .into_iter()
            .filter(|k| track == Track::V2Seven || *k != RelationKind::Supports)
            .map(|kind| {
                class(Label::Relation {
                    kind,
                    direction: super::ontology::Direction::Symmetric,
                })
            }),
    );
    let per_class: BTreeMap<_, _> = classes
        .into_iter()
        .map(|name| {
            let mut counts = Counts::default();
            for (gold, row) in &confusion {
                for (predicted, &count) in row {
                    match (gold == &name, predicted == &name) {
                        (true, true) => counts.tp += count,
                        (false, true) => counts.fp += count,
                        (true, false) => counts.fn_ += count,
                        (false, false) => counts.tn += count,
                    }
                }
            }
            (name, Scores::from(counts))
        })
        .collect();
    let f1s: Vec<_> = per_class.values().filter_map(|score| score.f1).collect();
    Classification {
        confusion,
        per_class,
        direction_correct,
        direction_eligible,
        direction_accuracy: ratio(direction_correct, direction_eligible),
        strict_accuracy: ratio(strict, annotations.len()),
        admissible_accuracy: ratio(admissible, annotations.len()),
        micro_relation_precision: micro.precision(),
        micro_relation_recall: micro.recall(),
        micro_relation_f1: micro.f1(),
        macro_f1: (!f1s.is_empty()).then(|| f1s.iter().sum::<f64>() / f1s.len() as f64),
    }
}

#[derive(Debug, Serialize)]
struct AtK {
    k: usize,
    hit: usize,
    eligible: usize,
    recall: Option<f64>,
}

fn recall_at_k(ranks: &[Option<usize>], cutoffs: &[usize]) -> Vec<AtK> {
    cutoffs
        .iter()
        .map(|&k| {
            let hit = ranks.iter().flatten().filter(|&&rank| rank <= k).count();
            AtK {
                k,
                hit,
                eligible: ranks.len(),
                recall: ratio(hit, ranks.len()),
            }
        })
        .collect()
}

#[derive(Default, Debug, Serialize)]
struct ExtractionReport {
    expected_objects: usize,
    complete: usize,
    partial: usize,
    failed: usize,
    missing: usize,
    invalid: usize,
    exact_atomic_count: usize,
    anchored_claims: Scores,
    exact_claims: Scores,
}

fn match_claims(gold: &[Claim], actual: &[Claim], exact: bool) -> Counts {
    let key = |claim: &Claim| {
        let mut anchors = claim.anchors.clone();
        anchors.sort_by_key(|span| (span.field as u8, span.start_utf8, span.end_utf8));
        if exact {
            let mut normalized = claim.clone();
            normalized.id.0.clear();
            normalized.anchors = anchors;
            serde_json::to_vec(&normalized).unwrap()
        } else {
            serde_json::to_vec(&anchors).unwrap()
        }
    };
    let mut wanted = BTreeMap::new();
    for claim in gold {
        *wanted.entry(key(claim)).or_insert(0usize) += 1;
    }
    let mut tp = 0;
    for claim in actual {
        if let Some(available) = wanted.get_mut(&key(claim)).filter(|count| **count > 0) {
            *available -= 1;
            tp += 1;
        }
    }
    Counts {
        tp,
        fp: actual.len() - tp,
        fn_: gold.len() - tp,
        tn: 0,
    }
}

fn add_counts(total: &mut Counts, delta: Counts) {
    total.tp += delta.tp;
    total.fp += delta.fp;
    total.fn_ += delta.fn_;
    total.tn += delta.tn;
}

impl Default for Scores {
    fn default() -> Self {
        Counts::default().into()
    }
}

#[derive(Default, Debug, Serialize)]
struct GraphReport {
    evaluated_checkpoints: usize,
    exact_graphs: usize,
    missing_checkpoints: usize,
    invalid_verified: usize,
    duplicate_verified: usize,
    unverifiable_open_world: usize,
    verified_precision: Option<f64>,
    verified_recall: Option<f64>,
    verified_f1: Option<f64>,
    counts: Counts,
    cost_per_correct_verified_usd: Option<f64>,
}

#[derive(Debug, Serialize)]
#[serde(
    tag = "status",
    content = "result",
    rename_all = "SCREAMING_SNAKE_CASE"
)]
enum Stage<T> {
    NotRun,
    Scored(T),
}

#[derive(Debug, Serialize)]
pub struct Report<'a> {
    schema: &'static str,
    metadata: &'a RunMetadata,
    split: Split,
    candidate_claim: Stage<Vec<AtK>>,
    candidate_object: Stage<Vec<AtK>>,
    candidate_contradiction: Stage<Vec<AtK>>,
    classification: Stage<Classification>,
    classification_by_language: Stage<BTreeMap<Language, Classification>>,
    extraction: Stage<ExtractionReport>,
    graph: Stage<GraphReport>,
    total_cost_microusd: Option<u64>,
}

fn selected(annotation: &Annotation, track: Track) -> bool {
    track == Track::V2Seven
        || !matches!(
            annotation.gold,
            Label::Relation {
                kind: RelationKind::Supports,
                ..
            }
        )
}

fn is_hex(value: &str, len: usize) -> bool {
    value.len() == len && value.bytes().all(|char| char.is_ascii_hexdigit())
}

pub fn score<'a>(corpus_bytes: &[u8], run: &'a Run) -> Result<Report<'a>, String> {
    let corpus = load_corpus(corpus_bytes)?;
    let metadata = &run.metadata;
    if run.schema != RUN_SCHEMA
        || metadata.corpus_version != corpus.version
        || metadata.corpus_sha256 != digest(corpus_bytes)
        || metadata.run_id.trim().is_empty()
        || !(is_hex(&metadata.repository_revision, 40) || is_hex(&metadata.repository_revision, 64))
        || metadata.stages.is_empty()
        || metadata.stages.iter().any(|(name, stage)| {
            name.trim().is_empty()
                || stage.provider.trim().is_empty()
                || stage.model.trim().is_empty()
                || !is_hex(&stage.prompt_sha256, 64)
                || !is_hex(&stage.config_sha256, 64)
        })
        || ((run.claim_ranks.is_some() || run.object_ranks.is_some()) && run.cutoffs.is_empty())
        || run.cutoffs.contains(&0)
        || !run.cutoffs.windows(2).all(|w| w[0] < w[1])
    {
        return Err("invalid run manifest, corpus digest or cutoffs".into());
    }
    let steps: BTreeMap<_, _> = corpus
        .projects
        .iter()
        .flat_map(|p| &p.checkpoints)
        .map(|step| (&step.id, step))
        .collect();
    let pairs: BTreeMap<_, _> = steps
        .values()
        .flat_map(|step| &step.pairs)
        .map(|gold| (&gold.pair.id, gold))
        .collect();
    let eligible: Vec<_> = pairs
        .values()
        .copied()
        .filter(|gold| selected(gold, metadata.track))
        .collect();
    let positives = || {
        eligible
            .iter()
            .copied()
            .filter(|gold| gold.gold != Label::NO_RELATION)
    };

    let candidate_claim = if let Some(ranks) = &run.claim_ranks {
        if ranks
            .iter()
            .any(|(id, &rank)| rank == 0 || !pairs.contains_key(id))
        {
            return Err("invalid claim retrieval entry".into());
        }
        let values = positives()
            .map(|gold| ranks.get(&gold.pair.id).copied())
            .collect::<Vec<_>>();
        Stage::Scored(recall_at_k(&values, &run.cutoffs))
    } else {
        Stage::NotRun
    };
    let candidate_contradiction = if let Some(ranks) = &run.claim_ranks {
        let values = positives()
            .filter(|gold| {
                matches!(
                    gold.gold,
                    Label::Relation {
                        kind: RelationKind::Contradicts,
                        ..
                    }
                )
            })
            .map(|gold| ranks.get(&gold.pair.id).copied())
            .collect::<Vec<_>>();
        Stage::Scored(recall_at_k(&values, &run.cutoffs))
    } else {
        Stage::NotRun
    };

    let candidate_object =
        if let Some(runs) = &run.object_ranks {
            if runs.keys().any(|id| !steps.contains_key(id)) {
                return Err("unknown object retrieval checkpoint".into());
            }
            let mut values = Vec::new();
            for step in steps.values() {
                let claims = step.claims();
                let objects: BTreeSet<_> = step
                    .objects
                    .iter()
                    .map(|o| &o.snapshot.key.object)
                    .collect();
                let mut ranks = BTreeMap::new();
                for item in runs.get(&step.id).into_iter().flatten() {
                    if item.a == item.b
                        || item.rank == 0
                        || !objects.contains(&item.a)
                        || !objects.contains(&item.b)
                        || ranks
                            .insert(canonical(&item.a, &item.b), item.rank)
                            .is_some()
                    {
                        return Err(format!("{}: invalid object retrieval entry", step.id));
                    }
                }
                let mut gold_objects = BTreeSet::new();
                for gold in step.pairs.iter().filter(|gold| {
                    selected(gold, metadata.track) && gold.gold != Label::NO_RELATION
                }) {
                    let (a, b) = endpoints(&gold.pair, &claims)?;
                    gold_objects.insert(canonical(&a.snapshot.key.object, &b.snapshot.key.object));
                }
                values.extend(gold_objects.iter().map(|pair| ranks.get(pair).copied()));
            }
            Stage::Scored(recall_at_k(&values, &run.cutoffs))
        } else {
            Stage::NotRun
        };

    let (classification_report, classification_by_language) =
        if let Some(predictions) = &run.classifications {
            for (id, prediction) in predictions {
                let gold = pairs.get(id).ok_or("unknown classification pair")?;
                if let Some(label) = prediction.label() {
                    check_label(label, &gold.pair)?;
                }
            }
            let breakdown = [Language::Bg, Language::En, Language::Mixed]
                .into_iter()
                .map(|language| {
                    let subset = eligible
                        .iter()
                        .copied()
                        .filter(|gold| gold.language == language)
                        .collect::<Vec<_>>();
                    (
                        language,
                        classification(&subset, predictions, metadata.track),
                    )
                })
                .collect();
            (
                Stage::Scored(classification(&eligible, predictions, metadata.track)),
                Stage::Scored(breakdown),
            )
        } else {
            (Stage::NotRun, Stage::NotRun)
        };

    let extraction = if let Some(results) = &run.extractions {
        let mut report = ExtractionReport::default();
        let mut anchors = Counts::default();
        let mut exact = Counts::default();
        if results.keys().any(|id| !steps.contains_key(id)) {
            return Err("unknown extraction checkpoint".into());
        }
        for step in steps.values() {
            let observed = results.get(&step.id);
            if observed
                .into_iter()
                .flat_map(|map| map.keys())
                .any(|id| !step.objects.iter().any(|o| &o.snapshot.key.object == id))
            {
                return Err(format!("{}: unknown extraction object", step.id));
            }
            for object in &step.objects {
                report.expected_objects += 1;
                let actual = match observed.and_then(|map| map.get(&object.snapshot.key.object)) {
                    None => {
                        report.missing += 1;
                        &[][..]
                    }
                    Some(output) if output.validate(&object.snapshot).is_err() => {
                        report.invalid += 1;
                        &[][..]
                    }
                    Some(output) => {
                        match output.status {
                            ExtractionStatus::Complete => {
                                report.complete += 1;
                                report.exact_atomic_count += usize::from(
                                    output.claims.len() == object.extraction.claims.len(),
                                );
                            }
                            ExtractionStatus::Partial => report.partial += 1,
                            ExtractionStatus::Failed => report.failed += 1,
                        }
                        &output.claims
                    }
                };
                add_counts(
                    &mut anchors,
                    match_claims(&object.extraction.claims, actual, false),
                );
                add_counts(
                    &mut exact,
                    match_claims(&object.extraction.claims, actual, true),
                );
            }
        }
        report.anchored_claims = anchors.into();
        report.exact_claims = exact.into();
        Stage::Scored(report)
    } else {
        Stage::NotRun
    };

    let graph = if let Some(results) = &run.verified {
        Stage::Scored(score_graph(&steps, results, run)?)
    } else {
        Stage::NotRun
    };

    Ok(Report {
        schema: "cg2.report.1",
        metadata,
        split: corpus.split,
        candidate_claim,
        candidate_object,
        candidate_contradiction,
        classification: classification_report,
        classification_by_language,
        extraction,
        graph,
        total_cost_microusd: run.total_cost_microusd,
    })
}

fn score_graph(
    steps: &BTreeMap<&String, &Checkpoint>,
    results: &BTreeMap<String, Vec<Judgement>>,
    run: &Run,
) -> Result<GraphReport, String> {
    if results.keys().any(|id| !steps.contains_key(id)) {
        return Err("unknown verified checkpoint".into());
    }
    let mut report = GraphReport::default();
    for step in steps.values() {
        let Some(observed) = results.get(&step.id) else {
            report.missing_checkpoints += 1;
            report.counts.fn_ += step
                .pairs
                .iter()
                .filter(|gold| {
                    selected(gold, run.metadata.track) && gold.gold != Label::NO_RELATION
                })
                .count();
            continue;
        };
        report.evaluated_checkpoints += 1;
        let claims = step.claims();
        let gold_pairs: BTreeMap<_, _> = step
            .pairs
            .iter()
            .map(|gold| (&gold.pair.id, gold))
            .collect();
        let annotated_ends: BTreeSet<_> = step
            .pairs
            .iter()
            .map(|gold| canonical(&gold.pair.a, &gold.pair.b))
            .collect();
        let mut accepted = BTreeSet::new();
        let mut emitted = BTreeSet::new();
        let mut edges = BTreeSet::new();
        let start_fp = report.counts.fp;
        let start_fn = report.counts.fn_;
        for edge in observed {
            let id = &edge.candidate_id;
            let gold = gold_pairs.get(id).copied();
            if gold.is_some_and(|gold| !selected(gold, run.metadata.track)) {
                continue;
            }
            let observed_pair = Pair {
                id: edge.candidate_id.clone(),
                a: edge.a.clone(),
                b: edge.b.clone(),
                a_revision: edge.a_revision.clone(),
                b_revision: edge.b_revision.clone(),
            };
            let pair = gold.map_or(&observed_pair, |gold| &gold.pair);
            let valid = match (endpoints(pair, &claims), edge.verdict) {
                (Ok((a, b)), Verdict::Classified(Label::Relation { kind, direction })) => {
                    if let Ok((from, to)) = kind.endpoints(direction, &edge.a.0, &edge.b.0) {
                        report.duplicate_verified += usize::from(!edges.insert((kind, from, to)));
                    }
                    edge.validate(pair).is_ok()
                        && edge.competing_kinds.is_empty()
                        && validate_evidence(
                            pair,
                            &edge.evidence,
                            (&a.extraction, &a.snapshot),
                            (&b.extraction, &b.snapshot),
                        )
                        .is_ok()
                }
                _ => false,
            };
            let Some(gold) = gold else {
                if step.closed_world
                    || !valid
                    || annotated_ends.contains(&canonical(&edge.a, &edge.b))
                {
                    report.invalid_verified += 1;
                    report.counts.fp += 1;
                } else {
                    report.unverifiable_open_world += 1;
                }
                continue;
            };
            emitted.insert(id);
            report.invalid_verified += usize::from(!valid);
            let proof_covers_gold = gold.evidence.iter().all(|expected| {
                edge.evidence.iter().any(|observed| {
                    observed.claim == expected.claim
                        && observed.role == expected.role
                        && observed.span.covers(&expected.span)
                })
            });
            let exact = valid
                && proof_covers_gold
                && gold.gold != Label::NO_RELATION
                && edge.verdict == Verdict::Classified(gold.gold);
            if exact && accepted.insert(id) {
                report.counts.tp += 1;
            } else {
                report.counts.fp += 1;
            }
        }
        for gold in step
            .pairs
            .iter()
            .filter(|gold| selected(gold, run.metadata.track))
        {
            if gold.gold == Label::NO_RELATION {
                report.counts.tn += usize::from(!emitted.contains(&gold.pair.id));
            } else {
                report.counts.fn_ += usize::from(!accepted.contains(&gold.pair.id));
            }
        }
        report.exact_graphs += usize::from(
            step.closed_world && report.counts.fp == start_fp && report.counts.fn_ == start_fn,
        );
    }
    report.verified_precision = report.counts.precision();
    report.verified_recall = report.counts.recall();
    report.verified_f1 = report.counts.f1();
    report.cost_per_correct_verified_usd = run
        .total_cost_microusd
        .filter(|_| report.counts.tp > 0)
        .map(|cost| cost as f64 / 1_000_000.0 / report.counts.tp as f64);
    Ok(report)
}
