use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::CLAIMS_VERSION;

macro_rules! ids {
    ($($name:ident),+) => {$(
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub String);
    )+};
}
ids!(ProjectId, ObjectId, RevisionId, ClaimId);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RevisionKey {
    pub project: ProjectId,
    pub object: ObjectId,
    pub revision: RevisionId,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub key: RevisionKey,
    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Field {
    Title,
    Body,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Span {
    pub field: Field,
    pub start_utf8: usize,
    pub end_utf8: usize,
    pub quote: String,
}

impl Span {
    pub fn validate(&self, snapshot: &Snapshot) -> Result<(), &'static str> {
        let text = match self.field {
            Field::Title => &snapshot.title,
            Field::Body => &snapshot.body,
        };
        if self.quote.trim().is_empty()
            || text.get(self.start_utf8..self.end_utf8) != Some(&self.quote)
        {
            return Err("source span must match exact nonempty UTF-8 text");
        }
        Ok(())
    }

    pub fn covers(&self, other: &Self) -> bool {
        self.field == other.field
            && self.start_utf8 <= other.start_utf8
            && self.end_utf8 >= other.end_utf8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Modality {
    Fact,
    Assertion,
    Plan,
    Desire,
    Requirement,
    Prohibition,
    Possibility,
    Question,
    Hypothesis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Polarity {
    Positive,
    Negative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EpistemicStatus {
    Asserted,
    Uncertain,
    Reported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConditionKind {
    If,
    Unless,
    OnlyWhen,
    Exception,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Condition {
    pub kind: ConditionKind,
    pub source: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TemporalStatus {
    Active,
    Proposed,
    Abandoned,
    Unspecified,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimeScope {
    pub source: Span,
    pub status: TemporalStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Claim {
    pub id: ClaimId,
    pub statement: String,
    pub subject: String,
    pub predicate: String,
    pub value: Option<String>,
    pub polarity: Polarity,
    pub modality: Modality,
    pub epistemic_status: EpistemicStatus,
    pub anchors: Vec<Span>,
    pub context: Vec<Span>,
    pub context_group: Option<String>,
    pub conditions: Vec<Condition>,
    pub quantifiers: Vec<Span>,
    pub scope: Option<Span>,
    pub time: Option<TimeScope>,
}

impl Claim {
    pub fn qualifiers(&self) -> impl Iterator<Item = &Span> {
        self.conditions
            .iter()
            .map(|condition| &condition.source)
            .chain(&self.quantifiers)
            .chain(&self.scope)
            .chain(self.time.iter().map(|time| &time.source))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtractionStatus {
    Complete,
    Partial,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Extraction {
    pub version: String,
    pub key: RevisionKey,
    pub status: ExtractionStatus,
    pub claims: Vec<Claim>,
}

impl Extraction {
    /// Index in the ordered array plus the revision key identifies the extraction slot.
    /// A complete extraction can contain zero claims for non-propositional input.
    pub fn validate(&self, snapshot: &Snapshot) -> Result<(), &'static str> {
        if self.version != CLAIMS_VERSION || self.key != snapshot.key {
            return Err("wrong extraction version or revision");
        }
        if [
            &self.key.project.0,
            &self.key.object.0,
            &self.key.revision.0,
        ]
        .iter()
        .any(|id| id.trim().is_empty())
        {
            return Err("empty source identity");
        }
        if self.status == ExtractionStatus::Failed && !self.claims.is_empty() {
            return Err("failed extraction contains claims");
        }
        let mut ids = BTreeSet::new();
        for claim in &self.claims {
            if [
                &claim.id.0,
                &claim.statement,
                &claim.subject,
                &claim.predicate,
            ]
            .iter()
            .any(|value| value.trim().is_empty())
                || !ids.insert(&claim.id)
                || claim.anchors.is_empty()
                || claim
                    .context_group
                    .as_ref()
                    .is_some_and(|group| group.trim().is_empty() || claim.context.is_empty())
            {
                return Err("invalid claim identity, content or context");
            }
            for (index, span) in claim.anchors.iter().enumerate() {
                span.validate(snapshot)?;
                if claim.anchors[..index].iter().any(|other| {
                    span.field == other.field
                        && span.start_utf8 < other.end_utf8
                        && other.start_utf8 < span.end_utf8
                }) {
                    return Err("overlapping proposition anchors");
                }
            }
            for span in &claim.context {
                span.validate(snapshot)?;
            }
            for span in claim.qualifiers() {
                span.validate(snapshot)?;
                if !claim
                    .anchors
                    .iter()
                    .chain(&claim.context)
                    .any(|anchor| anchor.covers(span))
                {
                    return Err("qualifier outside anchored statement and context");
                }
            }
        }
        Ok(())
    }
}

/// Version must identify the provider/model revision and extraction template.
/// The adapter receives an immutable source snapshot and cannot mutate storage.
pub trait ClaimExtractor: Send + Sync {
    fn version(&self) -> &str;

    /// An adapter may retain a previously validated complete projection when
    /// only its wire instructions become stricter. Failed/partial results never qualify.
    fn accepts_complete_projection(&self, version: &str) -> bool {
        version == self.version()
    }

    fn extract<'a>(
        &'a self,
        snapshot: &'a Snapshot,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<Extraction, ExtractionFailure>> + Send + 'a>,
    >;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtractionFailure {
    Unavailable,
    MalformedOutput,
    Provider(super::classification::Failure),
    AttemptAlreadyRecorded,
}
