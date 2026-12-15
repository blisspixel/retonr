//! Bounded deterministic forward-interruption closeout for qualification plans.
//!
//! Under exclusive repository and evidence-root locks, closes an interrupted
//! non-terminal qualification plan into a schema-11 non-completed terminal
//! receipt plus companion phase-interruption record. Never fabricates passed
//! attempts, never retries model traffic, never writes qualification records,
//! and fails closed on corrupt or unreconcilable storage/metadata states.

use std::time::Instant;

use rewrite_model::{
    GenerationQualificationLicenseEvidenceV1, GenerationQualificationLicenseEvidenceV1Input,
    GenerationQualificationOperationContractError, GenerationQualificationOperationReceiptId,
    GenerationQualificationOperationTerminalStatusV1, GenerationQualificationPhaseEvidenceError,
    GenerationQualificationPhaseInterruptionReasonV1,
    GenerationQualificationPhaseInterruptionRecordId, GenerationQualificationPlanId,
    GenerationQualificationPlatformEvidenceV1, GenerationQualificationPlatformEvidenceV1Input,
    ManagedOllamaCandidateGenerationEvidenceV2Input, ModelLicenseControlId,
    ModelPackageFoundationId,
};
use rewrite_model_store::{
    ArtifactStateStore, GenerationQualificationPreregistrationReadInput,
    QualificationPlanStoreSummaryV1,
};
use rewrite_types::CancellationToken;
use thiserror::Error;

use crate::{
    CandidateGenerationEvidenceRepository, CandidateGenerationEvidenceRepositoryError,
    QualificationPlanReconciliationReport, QualificationPlanReconciliationState,
    QualificationStagingInspection, QualificationStagingStatus,
};

use super::qualification_reconciliation::classify_store_summary;
use super::{ArtifactRepository, ArtifactRepositoryError, RepositoryLockMode};

mod closure;

/// Caller-supplied exact closure inputs for bounded forward-interruption closeout.
#[derive(Clone, Copy)]
pub struct QualificationInterruptionCloseoutRequest<'a> {
    /// Exact schema-9 preregistration closure for the interrupted plan.
    pub preregistration: GenerationQualificationPreregistrationReadInput<'a>,
    /// Exact platform evidence bound to this preregistration.
    pub platform_evidence: &'a GenerationQualificationPlatformEvidenceV1,
    /// Independently retained platform assessment input.
    pub platform_input: GenerationQualificationPlatformEvidenceV1Input,
    /// Exact license evidence bound to this preregistration.
    pub license_evidence: &'a GenerationQualificationLicenseEvidenceV1,
    /// Independently retained license assessment input.
    pub license_input: GenerationQualificationLicenseEvidenceV1Input,
    /// Stable model-package foundation named by the license assessment.
    pub model_package_foundation_id: &'a ModelPackageFoundationId,
    /// Exact model-license control named by the license assessment.
    pub model_license_control_id: &'a ModelLicenseControlId,
    /// Managed-evidence inputs for already-committed completed target attempts
    /// in target-attempt encounter order (empty when none completed).
    pub managed_evidence_inputs: &'a [ManagedOllamaCandidateGenerationEvidenceV2Input],
    /// Primary interruption reason explaining why the interrupted plan is closed.
    pub reason: GenerationQualificationPhaseInterruptionReasonV1,
    /// Elapsed nanoseconds recorded on the non-completed operation receipt.
    pub elapsed_nanoseconds: u64,
}

/// Outcome disposition of one bounded forward-interruption closeout call.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QualificationInterruptionCloseoutDisposition {
    /// Persisted a new schema-11 non-completed receipt and interruption record.
    ClosedAsInterrupted,
    /// Plan already had a consistent non-completed schema-11 terminal receipt;
    /// no state was mutated or overwritten.
    AlreadyTerminalInterrupted,
    /// Plan already had a consistent completed schema-11 terminal receipt;
    /// no state was mutated or overwritten.
    AlreadyTerminalCompleted,
}

/// Structured content-free receipt for bounded forward-interruption closeout.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QualificationInterruptionCloseoutResult {
    /// Target qualification plan identity.
    pub plan_id: GenerationQualificationPlanId,
    /// Whether this call persisted a new interruption closure or observed an
    /// existing terminal closure idempotently.
    pub disposition: QualificationInterruptionCloseoutDisposition,
    /// Reconciliation state observed prior to closeout.
    pub observed_state: QualificationPlanReconciliationState,
    /// Persisted schema-11 operation receipt identity.
    pub operation_receipt_id: GenerationQualificationOperationReceiptId,
    /// Persisted schema-11 phase-interruption record identity, when present.
    pub phase_interruption_record_id: Option<GenerationQualificationPhaseInterruptionRecordId>,
    /// Persisted schema-11 terminal operation status.
    pub terminal_status: GenerationQualificationOperationTerminalStatusV1,
    /// Count of orphaned `.staging` entries remaining on disk after closeout.
    pub remaining_orphaned_staging_entries: usize,
}

/// Content-redacted failure during bounded forward-interruption closeout.
#[derive(Debug, Error)]
pub enum QualificationInterruptionCloseoutError {
    /// Cancellation was observed before durable commit.
    #[error("qualification interruption closeout was cancelled")]
    Cancelled,
    /// The caller deadline elapsed before durable commit.
    #[error("qualification interruption closeout deadline was exceeded")]
    DeadlineExceeded,
    /// The selected qualification plan does not exist in durable state.
    #[error("qualification plan was not found")]
    PlanNotFound,
    /// The selected qualification plan has no persisted preregistration closure.
    #[error("qualification plan preregistration is missing")]
    PreregistrationMissing,
    /// The selected plan is pristine and has not been interrupted.
    #[error("qualification plan is pristine and does not require interruption closeout")]
    PlanIsPristine,
    /// Completed metadata disagrees with the local evidence root; fail closed.
    #[error("qualification plan has a storage mismatch and cannot be closed automatically")]
    StorageMismatch,
    /// Durable metadata and storage disagree ambiguously; fail closed.
    #[error("qualification plan has an ambiguous commit and cannot be closed automatically")]
    AmbiguousCommit,
    /// Durable metadata or storage failed integrity validation; fail closed.
    #[error("qualification plan evidence or layout is corrupt")]
    Corrupt,
    /// The supplied interruption reason is not legal for recovery closeout.
    #[error("interruption reason is not supported for bounded recovery closeout")]
    UnsupportedReason,
    /// Schema-11 phase evidence construction rejected the derived closure.
    #[error("qualification phase evidence contract rejected closeout")]
    PhaseEvidence(#[from] GenerationQualificationPhaseEvidenceError),
    /// Schema-11 operation receipt or interruption contract rejected the closure.
    #[error("qualification operation contract rejected closeout")]
    OperationContract(#[from] GenerationQualificationOperationContractError),
    /// Repository lock, state database, or inspection failed.
    #[error(transparent)]
    Repository(#[from] ArtifactRepositoryError),
    /// Evidence root exclusive lock or boundary check failed.
    #[error(transparent)]
    EvidenceRepository(#[from] CandidateGenerationEvidenceRepositoryError),
}

impl ArtifactRepository {
    /// Performs deterministic bounded forward-interruption closeout on one
    /// interrupted qualification plan under exclusive repository and evidence
    /// lifecycle locks.
    ///
    /// Never fabricates passed attempts, never retries model traffic, never
    /// creates a qualification record, and never overwrites an existing
    /// terminal receipt. Corrupt, ambiguous, storage-mismatched, or pristine
    /// plans fail closed with typed errors.
    ///
    /// # Errors
    ///
    /// Returns [`QualificationInterruptionCloseoutError`] when locks cannot be
    /// exclusively acquired, the plan is missing/pristine/corrupt/unreconcilable,
    /// cancellation or deadline triggers, or schema-11 validation fails.
    pub fn closeout_interrupted_qualification_plan(
        &self,
        request: &QualificationInterruptionCloseoutRequest<'_>,
        deadline: Instant,
        cancellation: &CancellationToken,
    ) -> Result<QualificationInterruptionCloseoutResult, QualificationInterruptionCloseoutError>
    {
        check_closeout_gate(deadline, cancellation)?;
        self.require_data_directory()?;
        let mut guard = self.pin_data_directory(RepositoryLockMode::ExistingExclusive)?;
        guard.recheck()?;
        let result = (|| {
            check_closeout_gate(deadline, cancellation)?;
            guard.pin_state_database()?;
            guard.recheck()?;
            let mut store =
                ArtifactStateStore::open_existing_writable_exact(&self.state_database())
                    .map_err(ArtifactRepositoryError::State)?;
            guard.recheck()?;
            let (evidence, staging) = self.open_evidence_exclusive_for_closeout(cancellation)?;
            let root_id = evidence
                .as_ref()
                .map(CandidateGenerationEvidenceRepository::root_id);
            let plan_id = request
                .preregistration
                .operation_policy_relations
                .plan
                .qualification_plan_id();
            let summary = store
                .inspect_qualification_plan_reconciliation_v1(plan_id, root_id)
                .map_err(ArtifactRepositoryError::State)?
                .ok_or(QualificationInterruptionCloseoutError::PlanNotFound)?;
            let report = classify_store_summary(
                evidence.as_ref(),
                &staging,
                &summary,
                deadline,
                cancellation,
            )?;
            closeout_on_locked_store(
                &mut store,
                &summary,
                &report,
                &staging,
                request,
                deadline,
                cancellation,
            )
        })();
        match (result, guard.recheck()) {
            (Ok(value), Ok(())) => Ok(value),
            (Err(error), _) => Err(error),
            (Ok(_), Err(error)) => Err(QualificationInterruptionCloseoutError::Repository(error)),
        }
    }

    fn open_evidence_exclusive_for_closeout(
        &self,
        cancellation: &CancellationToken,
    ) -> Result<
        (
            Option<CandidateGenerationEvidenceRepository>,
            QualificationStagingInspection,
        ),
        QualificationInterruptionCloseoutError,
    > {
        match CandidateGenerationEvidenceRepository::open_existing_exclusive_any_root(
            &self.data_directory,
        ) {
            Ok(evidence) => {
                let staging = evidence.inspect_staging(cancellation)?;
                if matches!(
                    staging.status,
                    QualificationStagingStatus::UnsafeEntries
                        | QualificationStagingStatus::Unavailable
                ) {
                    return Err(QualificationInterruptionCloseoutError::Corrupt);
                }
                Ok((Some(evidence), staging))
            }
            Err(CandidateGenerationEvidenceRepositoryError::NotInitialized) => {
                Ok((None, QualificationStagingInspection::not_initialized()))
            }
            Err(
                CandidateGenerationEvidenceRepositoryError::UnsafeBoundary
                | CandidateGenerationEvidenceRepositoryError::InvalidRootMarker,
            ) => Err(QualificationInterruptionCloseoutError::Corrupt),
            Err(error) => Err(QualificationInterruptionCloseoutError::EvidenceRepository(
                error,
            )),
        }
    }
}

pub(super) fn check_closeout_gate(
    deadline: Instant,
    cancellation: &CancellationToken,
) -> Result<(), QualificationInterruptionCloseoutError> {
    if Instant::now() >= deadline {
        Err(QualificationInterruptionCloseoutError::DeadlineExceeded)
    } else if cancellation.is_cancelled() {
        Err(QualificationInterruptionCloseoutError::Cancelled)
    } else {
        Ok(())
    }
}

fn closeout_on_locked_store(
    store: &mut ArtifactStateStore,
    summary: &QualificationPlanStoreSummaryV1,
    report: &QualificationPlanReconciliationReport,
    staging: &QualificationStagingInspection,
    request: &QualificationInterruptionCloseoutRequest<'_>,
    deadline: Instant,
    cancellation: &CancellationToken,
) -> Result<QualificationInterruptionCloseoutResult, QualificationInterruptionCloseoutError> {
    match report.state {
        QualificationPlanReconciliationState::Corrupt => {
            return Err(QualificationInterruptionCloseoutError::Corrupt);
        }
        QualificationPlanReconciliationState::AmbiguousCommit => {
            return Err(QualificationInterruptionCloseoutError::AmbiguousCommit);
        }
        QualificationPlanReconciliationState::StorageMismatch => {
            return Err(QualificationInterruptionCloseoutError::StorageMismatch);
        }
        QualificationPlanReconciliationState::Pristine => {
            return Err(QualificationInterruptionCloseoutError::PlanIsPristine);
        }
        QualificationPlanReconciliationState::CheckpointOnly
        | QualificationPlanReconciliationState::PublicationOrphan
        | QualificationPlanReconciliationState::UnexpectedStaging
        | QualificationPlanReconciliationState::TerminalFailed
        | QualificationPlanReconciliationState::TerminalCompleted => {}
    }

    if let Some(existing) = summary.terminal_receipt.as_ref() {
        let disposition = if existing.terminal_status
            == GenerationQualificationOperationTerminalStatusV1::Completed
        {
            QualificationInterruptionCloseoutDisposition::AlreadyTerminalCompleted
        } else {
            QualificationInterruptionCloseoutDisposition::AlreadyTerminalInterrupted
        };
        return Ok(QualificationInterruptionCloseoutResult {
            plan_id: summary.plan_id.clone(),
            disposition,
            observed_state: report.state,
            operation_receipt_id: existing.operation_receipt_id.clone(),
            phase_interruption_record_id: existing.phase_interruption_record_id.clone(),
            terminal_status: existing.terminal_status,
            remaining_orphaned_staging_entries: staging.orphaned_entry_count,
        });
    }

    if !report.closeout_eligible {
        return Err(QualificationInterruptionCloseoutError::PreregistrationMissing);
    }

    closure::persist_noncompleted_closure(
        store,
        summary,
        report,
        staging,
        request,
        deadline,
        cancellation,
    )
}
