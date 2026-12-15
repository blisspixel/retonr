//! Eval-level bounded recovery orchestration for interrupted qualification plans.
//!
//! Wraps [`rewrite_app::ArtifactRepository`] exclusive-lock recovery primitives
//! without silently retrying model traffic, fabricating passed attempts, or
//! granting qualification/activation authority.

use std::{path::Path, time::Instant};

use rewrite_app::{
    ArtifactRepository, ArtifactRepositoryError, QualificationInterruptionCloseoutError,
    QualificationInterruptionCloseoutRequest, QualificationInterruptionCloseoutResult,
    QualificationPlanReconciliationReport, QualificationReconciliationInspection,
    QualificationStagingCleanupReceipt, QualificationStagingCleanupTarget,
};
use rewrite_model::GenerationQualificationPlanId;
use rewrite_model_store::CandidateGenerationEvidenceStorageRootId;
use rewrite_types::CancellationToken;

/// Explicit caller policy controlling whether bounded recovery cleans stale
/// `.staging` entries after closing an interrupted plan.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum QualificationRecoveryStagingPolicy {
    /// Leave `.staging` entries untouched during interruption closeout.
    PreserveStaging,
    /// Explicitly remove verified stale `.staging` entries under exclusive
    /// repository and evidence-root locks after interruption closeout succeeds.
    CleanStaleStaging {
        /// Optional expected evidence storage root identity to verify before cleanup.
        expected_root_id: Option<CandidateGenerationEvidenceStorageRootId>,
        /// Target entries to clean under `generation-evidence/.staging`.
        target: QualificationStagingCleanupTarget,
    },
}

/// Combined structured receipt for one bounded qualification recovery call.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QualificationBoundedRecoveryReceipt {
    /// Deterministic schema-11 forward-interruption closeout receipt.
    pub closeout: QualificationInterruptionCloseoutResult,
    /// Explicit staging cleanup receipt, present only when cleanup was requested.
    pub staging_cleanup: Option<QualificationStagingCleanupReceipt>,
}

/// Inspects stored qualification plans and `.staging` strictly read-only.
///
/// # Errors
///
/// Returns [`ArtifactRepositoryError`] when the repository is absent, busy,
/// incompatible, cancelled, or exceeds `maximum_plans`.
pub fn inspect_qualification_reconciliation(
    data_directory: impl AsRef<Path>,
    maximum_plans: usize,
    cancellation: &CancellationToken,
) -> Result<QualificationReconciliationInspection, ArtifactRepositoryError> {
    let repository = ArtifactRepository::new(data_directory)?;
    repository.inspect_qualification_reconciliation(maximum_plans, cancellation)
}

/// Inspects one qualification plan strictly read-only.
///
/// # Errors
///
/// Returns [`ArtifactRepositoryError`] on repository lock, schema,
/// cancellation, or operational inspection failures.
pub fn inspect_qualification_plan(
    data_directory: impl AsRef<Path>,
    plan_id: &GenerationQualificationPlanId,
    cancellation: &CancellationToken,
) -> Result<Option<QualificationPlanReconciliationReport>, ArtifactRepositoryError> {
    let repository = ArtifactRepository::new(data_directory)?;
    repository.inspect_qualification_plan(plan_id, cancellation)
}

/// Explicitly cleans verified stale `.staging` entries under exclusive locks.
///
/// # Errors
///
/// Returns [`ArtifactRepositoryError`] on lock contention, identity mismatch,
/// unsafe symlink/path boundary, cancellation, or I/O failure.
pub fn clean_qualification_staging(
    data_directory: impl AsRef<Path>,
    expected_root_id: Option<&CandidateGenerationEvidenceStorageRootId>,
    target: &QualificationStagingCleanupTarget,
    cancellation: &CancellationToken,
) -> Result<QualificationStagingCleanupReceipt, ArtifactRepositoryError> {
    let repository = ArtifactRepository::new(data_directory)?;
    repository.clean_qualification_staging(expected_root_id, target, cancellation)
}

/// Executes bounded forward-interruption closeout and optional explicit stale
/// staging cleanup for one interrupted qualification plan.
///
/// Fails closed on pristine, corrupt, storage-mismatched, or ambiguous-commit
/// plans without mutating durable state. Repeat calls on an already-closed
/// terminal plan are idempotent and do not overwrite historical evidence.
///
/// # Errors
///
/// Returns [`QualificationInterruptionCloseoutError`] when repository or
/// evidence-root exclusive locks cannot be acquired, the plan is not eligible
/// for closeout, schema-11 validation rejects the inputs, or explicit staging
/// cleanup fails.
pub fn recover_interrupted_qualification_plan(
    data_directory: impl AsRef<Path>,
    request: &QualificationInterruptionCloseoutRequest<'_>,
    staging_policy: &QualificationRecoveryStagingPolicy,
    deadline: Instant,
    cancellation: &CancellationToken,
) -> Result<QualificationBoundedRecoveryReceipt, QualificationInterruptionCloseoutError> {
    let repository = ArtifactRepository::new(data_directory)?;
    let closeout =
        repository.closeout_interrupted_qualification_plan(request, deadline, cancellation)?;
    let staging_cleanup = match staging_policy {
        QualificationRecoveryStagingPolicy::PreserveStaging => None,
        QualificationRecoveryStagingPolicy::CleanStaleStaging {
            expected_root_id,
            target,
        } => Some(repository.clean_qualification_staging(
            expected_root_id.as_ref(),
            target,
            cancellation,
        )?),
    };
    Ok(QualificationBoundedRecoveryReceipt {
        closeout,
        staging_cleanup,
    })
}

#[cfg(test)]
mod tests;
