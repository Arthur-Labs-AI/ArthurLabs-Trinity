//! Dormant typed adapters over the same native domain implementations as v9.
//! No adapter locks a store, begins a transaction, finalizes, or publishes success.
//! A failed step remains fatal even when a composition closure catches its error.
use super::codec::{EntityKind, ReviewAction as JournalAction, ReviewMethod};
use super::reducer::ReviewContext;
use super::storage::{self, JournalError, JournalKernel, JournalTx};
use crate::distillation::evolution;
use crate::storage::capture_store::{self, Capture, CaptureStore, CreateCaptureInput, StoreError};
use crate::storage::evidence_store as evidence;
use crate::storage::identity_store as identity;
use crate::storage::lineage_store::ReviseConflict;
use crate::storage::project_store::ProjectError;
use crate::storage::proposal_store as proposals;
use crate::storage::{
    integration_store as graph, knowledge_store as knowledge, lineage_store as lineage,
    project_store as projects, relation_store as relations,
};
use std::sync::Arc;

fn method_of(name: &str) -> Result<ReviewMethod> {
    match name {
        "user" => Ok(ReviewMethod::User),
        "expiry" => Ok(ReviewMethod::Expiry),
        _ => Err(WriterError::Identity(IdentityFailure::Invalid)),
    }
}

pub(super) type Result<T> = std::result::Result<T, WriterError>;

/// Retain the original typed errors for eventual owner-level public mapping.
/// Debug/Display expose categories only, never SQL details or private row text.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum IdentityFailure {
    Invalid,
    NotFound,
    Conflict,
    Stale,
    Blocked,
    Store,
    Sqlite(storage::SqliteCode),
}

#[derive(Clone)]
pub(super) enum WriterError {
    Store(Arc<StoreError>),
    Project(ProjectError),
    Conflict(Arc<ReviseConflict>),
    Identity(IdentityFailure),
    /// The original identity error, kept whole so production callers lose nothing.
    IdentityStore(Arc<identity::IdentityStoreError>),
    Review(Arc<crate::storage::proposal_store::ReviewError>),
    Journal(JournalError),
}
impl WriterError {
    pub(super) fn classification(&self) -> storage::StorageFailure {
        use storage::StorageFailure as F;
        match self {
            Self::Journal(e) => e.classification(),
            Self::IdentityStore(e) => match identity_failure(e) {
                IdentityFailure::Sqlite(code) => match code.primary {
                    13 => F::StorageFull,
                    10 => F::StorageIo,
                    _ => F::Other,
                },
                _ => F::Other,
            },
            Self::Identity(IdentityFailure::Sqlite(code)) => match code.primary {
                13 => F::StorageFull,
                10 => F::StorageIo,
                _ => F::Other,
            },
            Self::Store(e) => match e.as_ref() {
                StoreError::Database(rusqlite::Error::SqliteFailure(code, _)) => {
                    match code.extended_code & 255 {
                        13 => F::StorageFull,
                        10 => F::StorageIo,
                        _ => F::Other,
                    }
                }
                _ => F::Other,
            },
            Self::Conflict(e) => match e.as_ref() {
                ReviseConflict::Store(StoreError::Database(rusqlite::Error::SqliteFailure(
                    code,
                    _,
                ))) => match code.extended_code & 255 {
                    13 => F::StorageFull,
                    10 => F::StorageIo,
                    _ => F::Other,
                },
                _ => F::Other,
            },
            _ => F::Other,
        }
    }
}
impl From<StoreError> for WriterError {
    fn from(e: StoreError) -> Self {
        Self::Store(Arc::new(e))
    }
}
impl From<ProjectError> for WriterError {
    fn from(e: ProjectError) -> Self {
        Self::Project(e)
    }
}
impl From<identity::IdentityStoreError> for WriterError {
    fn from(e: identity::IdentityStoreError) -> Self {
        Self::IdentityStore(Arc::new(e))
    }
}
fn identity_failure(e: &identity::IdentityStoreError) -> IdentityFailure {
    {
        use identity::IdentityStoreError::*;
        match e {
            Invalid(_) => IdentityFailure::Invalid,
            NotFound(_) => IdentityFailure::NotFound,
            Conflict(_) => IdentityFailure::Conflict,
            Revise(lineage::ReviseConflict::Stale { .. }) => IdentityFailure::Stale,
            Revise(ReviseConflict::Store(StoreError::Database(
                rusqlite::Error::SqliteFailure(code, _),
            ))) => IdentityFailure::Sqlite(storage::SqliteCode {
                primary: code.extended_code & 255,
                extended: code.extended_code,
            }),
            Revise(_) => IdentityFailure::Blocked,
            Store(StoreError::Database(rusqlite::Error::SqliteFailure(code, _))) => {
                IdentityFailure::Sqlite(storage::SqliteCode {
                    primary: code.extended_code & 255,
                    extended: code.extended_code,
                })
            }
            Store(_) => IdentityFailure::Store,
        }
    }
}
impl From<crate::storage::proposal_store::ReviewError> for WriterError {
    fn from(e: crate::storage::proposal_store::ReviewError) -> Self {
        Self::Review(Arc::new(e))
    }
}
impl From<ReviseConflict> for WriterError {
    fn from(e: ReviseConflict) -> Self {
        Self::Conflict(Arc::new(e))
    }
}
impl std::fmt::Debug for WriterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Store(e) => f.write_str(match e.as_ref() {
                StoreError::Invalid(_) => "Invalid",
                StoreError::NotFound(_) => "NotFound",
                StoreError::MissingRevision(_) => "MissingRevision",
                StoreError::Corrupt(_) => "Corrupt",
                StoreError::Database(_) => "Database",
                StoreError::Poisoned => "Unavailable",
            }),
            Self::Project(e) => f.write_str(e.code()),
            Self::Conflict(e) => f.write_str(match e.as_ref() {
                ReviseConflict::ObjectNotFound => "ObjectNotFound",
                ReviseConflict::ProjectMismatch { .. } => "ProjectMismatch",
                ReviseConflict::ProjectArchived => "ProjectArchived",
                ReviseConflict::Stale { .. } => "Stale",
                ReviseConflict::Rejected(_) => "Rejected",
                ReviseConflict::Store(_) => "Storage",
            }),
            Self::IdentityStore(e) => f.write_str(match identity_failure(e) {
                IdentityFailure::Invalid => "Invalid",
                IdentityFailure::NotFound => "NotFound",
                IdentityFailure::Conflict => "Conflict",
                IdentityFailure::Stale => "Stale",
                IdentityFailure::Blocked => "Blocked",
                IdentityFailure::Store | IdentityFailure::Sqlite(_) => "Storage",
            }),
            Self::Identity(e) => f.write_str(match e {
                IdentityFailure::Invalid => "Invalid",
                IdentityFailure::NotFound => "NotFound",
                IdentityFailure::Conflict => "Conflict",
                IdentityFailure::Stale => "Stale",
                IdentityFailure::Blocked => "Blocked",
                IdentityFailure::Store | IdentityFailure::Sqlite(_) => "Storage",
            }),
            Self::Review(e) => f.write_str(e.as_ref().code()),
            Self::Journal(e) => std::fmt::Debug::fmt(e, f),
        }
    }
}
impl std::fmt::Display for WriterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "writer {self:?}")
    }
}
impl std::error::Error for WriterError {}

pub(super) struct Writers<'a, 'tx> {
    tx: &'a mut JournalTx<'tx>,
    failure: Option<WriterError>,
}
impl JournalKernel<'_> {
    pub(super) fn write<T>(
        &self,
        work: impl FnOnce(&mut Writers<'_, '_>) -> Result<T>,
    ) -> Result<T> {
        let mut failure = None;
        let result = self.run(|tx| execute(tx, work, &mut failure));
        finish(result, failure)
    }
    #[cfg(test)]
    pub(super) fn write_fault<T>(
        &self,
        fault: super::storage::Fault,
        work: impl FnOnce(&mut Writers<'_, '_>) -> Result<T>,
    ) -> Result<T> {
        let mut failure = None;
        let result = self.run_fault(fault, |tx| execute(tx, work, &mut failure));
        finish(result, failure)
    }
}
fn execute<T>(
    tx: &mut JournalTx<'_>,
    work: impl FnOnce(&mut Writers<'_, '_>) -> Result<T>,
    failure: &mut Option<WriterError>,
) -> storage::Result<T> {
    let mut writers = Writers { tx, failure: None };
    let result = work(&mut writers);
    match (writers.failure, result) {
        (Some(e), _) | (None, Err(e)) => {
            *failure = Some(e);
            Err(JournalError::Domain)
        }
        (None, Ok(value)) => Ok(value),
    }
}
fn finish<T>(result: storage::Result<T>, failure: Option<WriterError>) -> Result<T> {
    match result {
        Err(JournalError::Domain) => {
            Err(failure.unwrap_or(WriterError::Journal(JournalError::Domain)))
        }
        Err(e) => Err(WriterError::Journal(e)),
        Ok(value) => Ok(value),
    }
}
impl Writers<'_, '_> {
    #[cfg(test)]
    pub(super) fn observed_effect_count(&self) -> i64 {
        self.tx
            .sql()
            .query_row("SELECT effect_count FROM sync_write_context", [], |r| {
                r.get(0)
            })
            .unwrap()
    }
    fn step<T, E: Into<WriterError>>(
        &mut self,
        work: impl FnOnce(&rusqlite::Connection) -> std::result::Result<T, E>,
    ) -> Result<T> {
        if let Some(e) = &self.failure {
            return Err(e.clone());
        }
        match self.tx.with_domain(work) {
            Ok(value) => Ok(value),
            Err(e) => {
                let mut e = e.into();
                let sql_error = matches!(
                    &e,
                    WriterError::Project(ProjectError::Storage(_))
                        | WriterError::Identity(IdentityFailure::Store)
                ) || matches!(&e, WriterError::IdentityStore(e) if identity_failure(e) == IdentityFailure::Store)
                    || matches!(&e, WriterError::Review(e) if matches!(e.as_ref(), proposals::ReviewError::Store(_)));
                if sql_error {
                    if let Some(numeric) = self.tx.sqlite_failure() {
                        e = WriterError::Journal(numeric);
                    }
                }
                self.failure = Some(e.clone());
                Err(e)
            }
        }
    }
    /// Marks one outer writer adapter. Nested helpers run inside it and share
    /// its single transaction; a recorded failure short-circuits later steps.
    fn operation<T>(&mut self, work: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        if let Some(e) = &self.failure {
            return Err(e.clone());
        }
        let result = work(self);
        if let Err(e) = &result {
            self.failure = Some(e.clone());
        }
        result
    }
    pub(super) fn create_capture(&mut self, input: CreateCaptureInput) -> Result<Capture> {
        self.operation(|this| {
            this.step(|c| {
                capture_store::insert_capture_in(c, capture_store::prepare_capture(input)?)
            })
        })
    }
    pub(super) fn create_project(&mut self, name: &str) -> Result<projects::Project> {
        self.operation(|this| this.step(|c| projects::create_project_in(c, name)))
    }
    pub(super) fn rename_project(&mut self, id: &str, name: &str) -> Result<projects::Project> {
        self.operation(|this| this.step(|c| projects::rename_project_in(c, id, name)))
    }
    pub(super) fn archive_project(&mut self, id: &str) -> Result<projects::Project> {
        self.operation(|this| this.step(|c| projects::archive_project_in(c, id)))
    }
    pub(super) fn restore_project(&mut self, id: &str) -> Result<projects::Project> {
        self.operation(|this| this.step(|c| projects::restore_project_in(c, id)))
    }
    pub(super) fn move_capture(&mut self, id: &str, project: &str) -> Result<Capture> {
        self.operation(|this| this.step(|c| projects::move_capture_in(c, id, project)))
    }
    pub(super) fn move_knowledge_object(
        &mut self,
        id: &str,
        project: &str,
    ) -> Result<knowledge::KnowledgeObject> {
        self.operation(|this| this.step(|c| projects::move_knowledge_object_in(c, id, project)))
    }
    fn register_review(
        &mut self,
        entity: EntityKind,
        key: Vec<String>,
        context: ReviewContext,
    ) -> Result<()> {
        self.tx
            .register_review(entity, key, context)
            .map_err(WriterError::Journal)
    }
    pub(super) fn set_active_project(&mut self, id: &str) -> Result<String> {
        self.operation(|this| this.step(|c| projects::set_active_project_in(c, id)))
    }
    pub(super) fn record_distillation(
        &mut self,
        id: &str,
        objects: Vec<knowledge::NewKnowledgeObject>,
    ) -> Result<Vec<knowledge::KnowledgeObject>> {
        self.operation(|this| {
            this.step(|c| knowledge::record_distillation_in(c, id, objects).map(|(rows, _)| rows))
        })
    }
    pub(super) fn update_object(
        &mut self,
        id: &str,
        changes: lineage::Changes,
    ) -> Result<lineage::Revision> {
        self.operation(|this| this.step(|c| lineage::update_object_in(c, id, changes)))
    }
    pub(super) fn create_revision_from(
        &mut self,
        id: &str,
        parent: &str,
        changes: lineage::Changes,
        current: bool,
    ) -> Result<lineage::Revision> {
        self.operation(|this| {
            this.step(|c| lineage::create_revision_from_in(c, id, parent, changes, current))
        })
    }
    pub(super) fn merge_revisions(
        &mut self,
        id: &str,
        parents: &[String],
        content: lineage::RevisionContent,
        current: bool,
    ) -> Result<lineage::Revision> {
        self.operation(|this| {
            this.step(|c| lineage::merge_revisions_in(c, id, parents, content, current))
        })
    }
    pub(super) fn revise_from_capture(
        &mut self,
        id: &str,
        parent: Option<&str>,
        span: lineage::SourceSpan,
        changes: lineage::Changes,
        current: bool,
    ) -> Result<lineage::Revision> {
        self.operation(|this| {
            this.step(|c| lineage::revise_from_capture_in(c, id, parent, span, changes, current))
        })
    }
    pub(super) fn revise_if_current(
        &mut self,
        expected: &lineage::ExpectedRevision<'_>,
        content: lineage::RevisionContent,
        origin: lineage::CasOrigin,
    ) -> Result<lineage::Revision> {
        self.operation(|this| {
            this.step(|c| lineage::revise_if_current_in(c, expected, content, origin))
        })
    }
    pub(super) fn restore_revision(
        &mut self,
        id: &str,
        target: &str,
        expected: &str,
    ) -> Result<lineage::Revision> {
        self.operation(|this| this.step(|c| lineage::restore_revision_in(c, id, target, expected)))
    }
    pub(super) fn create_relation(
        &mut self,
        edge: relations::NewRelation,
        origin: &str,
    ) -> Result<relations::Relation> {
        self.operation(|this| this.step(|c| relations::create_relation_in(c, edge, origin)))
    }
    pub(super) fn record_relations(
        &mut self,
        edges: Vec<relations::NewRelation>,
        origin: &str,
    ) -> Result<Vec<relations::Relation>> {
        self.operation(|this| this.step(|c| relations::record_relations_in(c, edges, origin)))
    }
    pub(super) fn record_identity_decision(
        &mut self,
        input: identity::IdentityDecisionInput,
    ) -> Result<(identity::IdentityDecision, bool)> {
        self.operation(|this| this.step(|c| identity::record_identity_decision_in(c, &input)))
    }
    pub(super) fn stage_uncertain_claim(
        &mut self,
        input: identity::PendingClaimInput,
    ) -> Result<(identity::PendingClaim, bool)> {
        self.operation(|this| this.step(|c| identity::stage_uncertain_claim_in(c, &input)))
    }
    pub(super) fn insert_proposal(
        &mut self,
        input: proposals::NewProposal,
    ) -> Result<(proposals::RevisionProposal, bool)> {
        self.operation(|this| this.step(|c| proposals::insert_proposal_in(c, &input)))
    }
    fn register_claim_transition(
        &mut self,
        claim: &identity::PendingClaim,
        before: Option<&str>,
        action: JournalAction,
        proposal: Option<&str>,
        method: ReviewMethod,
    ) -> Result<()> {
        let Some(before) = before else {
            return Err(WriterError::Journal(JournalError::ReviewContext));
        };
        if before == claim.state.as_str() {
            return Ok(());
        }
        self.register_review(
            EntityKind::PendingClaims,
            vec![claim.id.clone()],
            ReviewContext {
                action,
                proposal_id: proposal.map(str::to_owned),
                claim_id: Some(claim.id.clone()),
                object_id: claim.resolved_object_id.clone(),
                reviewed_revision_id: claim.resolved_revision_id.clone(),
                final_body: None,
                user_edited: None,
                result_revision_id: claim.resolved_revision_id.clone(),
                method: Some(method),
            },
        )
    }
    fn register_proposal_transition(
        &mut self,
        before: &proposals::RevisionProposal,
        after: &proposals::RevisionProposal,
        action: JournalAction,
        reviewed: Option<String>,
        method: ReviewMethod,
    ) -> Result<()> {
        if before.state == after.state {
            return Ok(());
        }
        self.register_review(
            EntityKind::RevisionProposals,
            vec![after.id.clone()],
            ReviewContext {
                action,
                proposal_id: Some(after.id.clone()),
                claim_id: Some(after.pending_claim_id.clone()),
                object_id: Some(after.object_id.clone()),
                reviewed_revision_id: reviewed.or_else(|| Some(after.base_revision_id.clone())),
                final_body: after.final_body.clone(),
                user_edited: Some(after.user_edited),
                result_revision_id: after.result_revision_id.clone(),
                method: Some(method),
            },
        )
    }
    pub(super) fn defer_claim(
        &mut self,
        id: &str,
        due_at: Option<&str>,
    ) -> Result<identity::PendingClaim> {
        self.operation(|this| {
            let before_proposal = this
                .step(|c| proposals::proposal_for_claim_in(c, id))?
                .map(|p| (p.id, p.state));
            let before = this.step(|c| identity::pending_in(c, id))?.map(|p| p.state);
            let claim = this.step(|c| identity::defer_pending_claim_in(c, id, due_at))?;
            this.register_claim_transition(
                &claim,
                before.as_deref(),
                JournalAction::Defer,
                None,
                ReviewMethod::User,
            )?;
            this.track_superseded(
                &claim.id,
                before_proposal,
                ReviewMethod::DerivedClaimResolution,
            )?;
            Ok(claim)
        })
    }
    fn track_superseded(
        &mut self,
        claim_id: &str,
        before: Option<(String, String)>,
        method: ReviewMethod,
    ) -> Result<()> {
        let current = self.step(|c| proposals::proposal_for_claim_in(c, claim_id))?;
        match (before, current) {
            (Some((id, old)), Some(p)) if p.id == id && p.state != old => {
                if self
                    .tx
                    .has_registered(EntityKind::RevisionProposals, vec![id.clone()])
                {
                    return Ok(());
                }
                if p.state == "superseded" && (old == "open" || old == "deferred") {
                    return self.register_review(
                        EntityKind::RevisionProposals,
                        vec![id],
                        ReviewContext {
                            action: JournalAction::Supersede,
                            proposal_id: Some(p.id),
                            claim_id: Some(claim_id.to_string()),
                            object_id: None,
                            reviewed_revision_id: None,
                            final_body: None,
                            user_edited: None,
                            result_revision_id: None,
                            method: Some(method),
                        },
                    );
                }
                Err(WriterError::Journal(JournalError::ReviewContext))
            }
            _ => Ok(()),
        }
    }
    pub(super) fn accept_pending_claim(
        &mut self,
        input: identity::AcceptPendingInput,
    ) -> Result<identity::PendingResolution> {
        self.operation(|this| {
            let before_proposal = this
                .step(|c| proposals::proposal_for_claim_in(c, &input.pending_id))?
                .map(|p| (p.id, p.state));
            let out = this
                .step(|c| identity::accept_pending_claim_hooked_in(c, &input, &mut |_| Ok(())))?;
            if out.applied {
                let revision = out
                    .revision
                    .as_ref()
                    .ok_or(WriterError::Journal(JournalError::ReviewContext))?;
                this.register_review(
                    EntityKind::PendingClaims,
                    vec![out.claim.id.clone()],
                    ReviewContext {
                        action: JournalAction::Approve,
                        proposal_id: None,
                        claim_id: Some(out.claim.id.clone()),
                        object_id: Some(out.object_id.clone()),
                        reviewed_revision_id: Some(input.expected_base_revision_id.clone()),
                        final_body: None,
                        user_edited: None,
                        result_revision_id: Some(revision.id.clone()),
                        method: Some(ReviewMethod::User),
                    },
                )?;
            }
            this.track_superseded(
                &out.claim.id,
                before_proposal,
                ReviewMethod::DerivedClaimResolution,
            )?;
            Ok(out)
        })
    }
    pub(super) fn separate_pending_claim(
        &mut self,
        id: &str,
        method: &str,
    ) -> Result<identity::PendingResolution> {
        self.operation(|this| {
            let review_method = method_of(method)?;
            let before_proposal = this
                .step(|c| proposals::proposal_for_claim_in(c, id))?
                .map(|p| (p.id, p.state));
            let out = this.step(|c| {
                identity::separate_pending_claim_hooked_in(c, id, method, &mut |_| Ok(()))
            })?;
            if out.applied {
                this.register_review(
                    EntityKind::PendingClaims,
                    vec![out.claim.id.clone()],
                    ReviewContext {
                        action: JournalAction::KeepSeparate,
                        proposal_id: None,
                        claim_id: Some(out.claim.id.clone()),
                        object_id: Some(out.object_id.clone()),
                        reviewed_revision_id: None,
                        final_body: None,
                        user_edited: None,
                        result_revision_id: None,
                        method: Some(review_method),
                    },
                )?;
            }
            this.track_superseded(
                &out.claim.id,
                before_proposal,
                ReviewMethod::DerivedClaimResolution,
            )?;
            Ok(out)
        })
    }
    pub(super) fn reopen_claim(&mut self, id: &str) -> Result<identity::PendingClaim> {
        self.operation(|this| {
            let before_proposal = this
                .step(|c| proposals::proposal_for_claim_in(c, id))?
                .map(|p| (p.id, p.state));
            let before = this.step(|c| identity::pending_in(c, id))?.map(|p| p.state);
            let claim = this.step(|c| identity::reopen_pending_claim_in(c, id))?;
            this.register_claim_transition(
                &claim,
                before.as_deref(),
                JournalAction::Reopen,
                None,
                ReviewMethod::User,
            )?;
            this.track_superseded(
                &claim.id,
                before_proposal,
                ReviewMethod::DerivedClaimResolution,
            )?;
            Ok(claim)
        })
    }
    pub(super) fn review_proposal(
        &mut self,
        request: proposals::ReviewRequest,
    ) -> Result<proposals::ReviewResult> {
        self.operation(|this| {
            let reviewed = request.reviewed_revision_id.clone();
            let before = this.step(|c| proposals::proposal_in(c, &request.proposal_id))?;
            let claim_before: Option<String> = match &before {
                Some(p) => this
                    .step(|c| identity::pending_in(c, &p.pending_claim_id))?
                    .map(|c| c.state),
                None => None,
            };
            let out = this.step(|c| proposals::review_in(c, &request))?;
            let after = this
                .step(|c| proposals::proposal_in(c, &request.proposal_id))?
                .ok_or(WriterError::Journal(JournalError::ReviewContext))?;
            let claim_after = this
                .step(|c| identity::pending_in(c, &after.pending_claim_id))?
                .ok_or(WriterError::Journal(JournalError::ReviewContext))?;
            let action = match request.action {
                proposals::ReviewAction::Approve => JournalAction::Approve,
                proposals::ReviewAction::EditAndApprove { .. } => JournalAction::EditAndApprove,
                proposals::ReviewAction::Reject => JournalAction::Reject,
                proposals::ReviewAction::KeepSeparate => JournalAction::KeepSeparate,
                proposals::ReviewAction::Defer { .. } => JournalAction::Defer,
                proposals::ReviewAction::Reopen => JournalAction::Reopen,
            };
            let before_ref = before.as_ref().unwrap_or(&after);
            this.register_proposal_transition(
                before_ref,
                &after,
                action,
                reviewed,
                ReviewMethod::User,
            )?;
            this.register_claim_transition(
                &claim_after,
                claim_before.as_deref(),
                action,
                Some(after.id.as_str()),
                ReviewMethod::User,
            )?;
            this.track_superseded(
                &after.pending_claim_id,
                before.as_ref().map(|p| (p.id.clone(), p.state.clone())),
                ReviewMethod::DerivedClaimResolution,
            )?;
            Ok(out)
        })
    }
    pub(super) fn resolve_claim(
        &mut self,
        pending_id: &str,
        action: proposals::ClaimAction,
    ) -> Result<proposals::ClaimResolution> {
        self.operation(|this| {
            let before_claim: Option<String> = this
                .step(|c| identity::pending_in(c, pending_id))?
                .map(|c| c.state);
            let live_proposal: Option<String> = this.step(|c| {
                Ok::<_, identity::IdentityStoreError>(
                    proposals::proposal_for_claim_in(c, pending_id)?
                        .filter(|p| p.state == "open" || p.state == "deferred")
                        .map(|p| p.id),
                )
            })?;
            match action {
                proposals::ClaimAction::KeepSeparate => {
                    let out = this.separate_pending_claim(pending_id, "user")?;
                    let applied = Some(out.claim.state.as_str()) != before_claim.as_deref();
                    Ok(proposals::ClaimResolution {
                        claim_state: out.claim.state.clone(),
                        created_object_id: Some(out.object_id),
                        applied,
                    })
                }
                proposals::ClaimAction::Defer { due_at } => {
                    if let Some(pid) = live_proposal {
                        this.review_proposal(proposals::ReviewRequest {
                            proposal_id: pid,
                            action: proposals::ReviewAction::Defer {
                                due_at: due_at.clone(),
                            },
                            reviewed_revision_id: None,
                        })?;
                    } else {
                        this.defer_claim(pending_id, due_at.as_deref())?;
                    }
                    let claim = this
                        .step(|c| identity::pending_in(c, pending_id))?
                        .ok_or(WriterError::Journal(JournalError::ReviewContext))?;
                    let applied = Some(claim.state.as_str()) != before_claim.as_deref();
                    Ok(proposals::ClaimResolution {
                        claim_state: claim.state,
                        created_object_id: None,
                        applied,
                    })
                }
                proposals::ClaimAction::Reopen => {
                    if let Some(pid) = live_proposal {
                        this.review_proposal(proposals::ReviewRequest {
                            proposal_id: pid,
                            action: proposals::ReviewAction::Reopen,
                            reviewed_revision_id: None,
                        })?;
                    } else {
                        this.reopen_claim(pending_id)?;
                    }
                    let claim = this
                        .step(|c| identity::pending_in(c, pending_id))?
                        .ok_or(WriterError::Journal(JournalError::ReviewContext))?;
                    let applied = Some(claim.state.as_str()) != before_claim.as_deref();
                    Ok(proposals::ClaimResolution {
                        claim_state: claim.state,
                        created_object_id: None,
                        applied,
                    })
                }
            }
        })
    }
    pub(super) fn attach_revision_evidence(
        &mut self,
        revision_id: &str,
        items: Vec<evidence::NewEvidence>,
    ) -> Result<Vec<evidence::EvidenceItem>> {
        self.operation(|this| {
            this.step(|c| evidence::attach_revision_evidence_in(c, revision_id, &items))
        })
    }
    pub(super) fn evolve_capture(
        &mut self,
        capture_id: &str,
        claims: Vec<knowledge::NewKnowledgeObject>,
        planned: Vec<evolution::Planned>,
        limits: &evolution::EvolutionLimits,
        allowed: &dyn Fn() -> bool,
        review_first: bool,
    ) -> Result<evolution::Committed> {
        self.operation(|this| {
            this.step(|c| {
                evolution::apply(
                    c,
                    capture_id,
                    &claims,
                    planned,
                    limits,
                    allowed,
                    review_first,
                )
            })
        })
    }
    pub(super) fn apply_integration(
        &mut self,
        write: graph::IntegrationWrite,
    ) -> Result<graph::IntegrationWritten> {
        self.operation(|this| this.step(|c| graph::apply_integration_in(c, write)))
    }
}

// ---------------------------------------------------------------------------------------------
// Production entry points that reuse these adapters. The claim and proposal state changes need a
// registered review context for the kernel, which only the adapters above supply. Each method
// returns `None` when the journal is off, so the caller keeps its plain transaction path.

fn recover<T>(arc: Arc<T>) -> Option<T> {
    Arc::try_unwrap(arc).ok()
}
fn degraded() -> StoreError {
    StoreError::Corrupt("the journal write failed".into())
}
fn journal_store_error(e: JournalError) -> StoreError {
    super::choke::JournaledError::<StoreError>::Journal(super::choke::failure(e)).flatten()
}
impl WriterError {
    /// Back into the identity store's own error type, keeping the original whenever it is
    /// still uniquely owned (it is, once the write has returned).
    pub(in crate::storage) fn into_identity_error(self) -> identity::IdentityStoreError {
        use identity::IdentityStoreError as I;
        match self {
            Self::IdentityStore(e) => recover(e).unwrap_or_else(|| I::Store(degraded())),
            Self::Store(e) => I::Store(recover(e).unwrap_or_else(degraded)),
            Self::Conflict(e) => recover(e).map_or_else(|| I::Store(degraded()), I::Revise),
            Self::Journal(e) => I::Store(journal_store_error(e)),
            _ => I::Store(degraded()),
        }
    }
    pub(in crate::storage) fn into_review_error(self) -> proposals::ReviewError {
        use proposals::ReviewError as R;
        match self {
            Self::Review(e) => {
                recover(e).unwrap_or_else(|| R::Store("the journal write failed".into()))
            }
            Self::IdentityStore(e) => {
                recover(e).map_or_else(|| R::Store("the journal write failed".into()), R::from)
            }
            Self::Journal(e) => R::Store(journal_store_error(e).to_string()),
            _ => R::Store("the journal write failed".into()),
        }
    }
}
impl CaptureStore {
    fn run_adapters<T>(
        &self,
        work: impl FnOnce(&mut Writers<'_, '_>) -> Result<T>,
    ) -> Option<Result<T>> {
        let core = self.journal_core()?;
        let mut failure = None;
        let result = core.run(&self.connection, |tx| execute(tx, work, &mut failure));
        let result = finish(result, failure);
        if let Err(WriterError::Journal(e)) = &result {
            if matches!(
                super::choke::failure(*e),
                super::choke::JournalFailure::Rejected | super::choke::JournalFailure::Unavailable
            ) {
                // Journal-level refusal: fall back to recovery and let the caller's plain path
                // redo this write.
                self.enter_recovery(&format!("adapter: {e:?}"));
                return None;
            }
        }
        Some(result)
    }
    pub(in crate::storage) fn journaled_accept_claim(
        &self,
        input: &identity::AcceptPendingInput,
    ) -> Option<std::result::Result<identity::PendingResolution, identity::IdentityStoreError>>
    {
        let r = self.run_adapters(|w| w.accept_pending_claim(input.clone()))?;
        Some(r.map_err(WriterError::into_identity_error))
    }
    pub(in crate::storage) fn journaled_separate_claim(
        &self,
        id: &str,
        method: &str,
    ) -> Option<std::result::Result<identity::PendingResolution, identity::IdentityStoreError>>
    {
        let r = self.run_adapters(|w| w.separate_pending_claim(id, method))?;
        Some(r.map_err(WriterError::into_identity_error))
    }
    pub(in crate::storage) fn journaled_defer_claim(
        &self,
        id: &str,
        due_at: Option<&str>,
    ) -> Option<std::result::Result<identity::PendingClaim, identity::IdentityStoreError>> {
        let r = self.run_adapters(|w| w.defer_claim(id, due_at))?;
        Some(r.map_err(WriterError::into_identity_error))
    }
    pub(in crate::storage) fn journaled_reopen_claim(
        &self,
        id: &str,
    ) -> Option<std::result::Result<identity::PendingClaim, identity::IdentityStoreError>> {
        let r = self.run_adapters(|w| w.reopen_claim(id))?;
        Some(r.map_err(WriterError::into_identity_error))
    }
    pub(in crate::storage) fn journaled_review_proposal(
        &self,
        request: &proposals::ReviewRequest,
    ) -> Option<std::result::Result<proposals::ReviewResult, proposals::ReviewError>> {
        let r = self.run_adapters(|w| w.review_proposal(request.clone()))?;
        Some(r.map_err(WriterError::into_review_error))
    }
    pub(in crate::storage) fn journaled_resolve_claim(
        &self,
        pending_id: &str,
        action: proposals::ClaimAction,
    ) -> Option<std::result::Result<proposals::ClaimResolution, proposals::ReviewError>> {
        let r = self.run_adapters(|w| w.resolve_claim(pending_id, action))?;
        Some(r.map_err(WriterError::into_review_error))
    }
}
