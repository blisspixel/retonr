//! Repository-level read-only qualification reconciliation inspection and safe staging cleanup.

use std::time::{Duration, Instant};

use rewrite_model::GenerationQualificationPlanId;
use rewrite_model_store::{
    ArtifactStateStore, CandidateGenerationEvidenceStorageRootId, QualificationPlanStoreSummaryV1,
};
use rewrite_types::CancellationToken;

use crate::{
    CandidateActivationAdmissionError, CandidateGenerationEvidenceRepository,
    CandidateGenerationEvidenceRepositoryError, QualificationPlanReconciliationReport,
    QualificationReconciliationInspection, QualificationStagingCleanupReceipt,
    QualificationStagingCleanupTarget, QualificationStagingInspection, QualificationStagingStatus,
    generation_api::classify_plan_without_evidence_root,
};

use super::{
    ArtifactRepository, ArtifactRepositoryError, RepositoryLockMode,
    ensure_repository_not_cancelled, finish_operation,
};

const INSPECTION_DEADLINE_SECONDS: u64 = 60;

impl ArtifactRepository {
    /// Inspects stored qualification plans and `.staging` strictly read-only.
    ///
    /// Acquires only a shared repository lock, opens SQLite read-only, and
    /// creates or mutates no files, directories, or rows.
    ///
    /// # Errors
    ///
    /// Returns [`ArtifactRepositoryError`] when the repository is absent, busy,
    /// incompatible, cancelled, or exceeds `maximum_plans`.
    pub fn inspect_qualification_reconciliation(
        &self,
        maximum_plans: usize,
        cancellation: &CancellationToken,
    ) -> Result<QualificationReconciliationInspection, ArtifactRepositoryError> {
        if maximum_plans == 0
            || maximum_plans
                .checked_add(1)
                .and_then(|value| i64::try_from(value).ok())
                .is_none()
        {
            return Err(ArtifactRepositoryError::InvalidLimits);
        }
        ensure_repository_not_cancelled(cancellation)?;
        self.require_data_directory()?;
        let mut guard = self.pin_data_directory(RepositoryLockMode::ExistingShared)?;
        guard.recheck()?;
        let result = (|| {
            ensure_repository_not_cancelled(cancellation)?;
            guard.pin_state_database()?;
            guard.recheck()?;
            let store = ArtifactStateStore::open_existing_read_only(&self.state_database())?;
            guard.recheck()?;
            self.inspect_qualification_reconciliation_on_store(&store, maximum_plans, cancellation)
        })();
        finish_operation(result, guard.recheck())
    }

    /// Inspects one qualification plan strictly read-only against SQLite and
    /// the managed evidence root.
    ///
    /// # Errors
    ///
    /// Returns [`ArtifactRepositoryError`] on repository lock, schema,
    /// cancellation, or operational inspection failures.
    pub fn inspect_qualification_plan(
        &self,
        plan_id: &GenerationQualificationPlanId,
        cancellation: &CancellationToken,
    ) -> Result<Option<QualificationPlanReconciliationReport>, ArtifactRepositoryError> {
        ensure_repository_not_cancelled(cancellation)?;
        self.require_data_directory()?;
        let mut guard = self.pin_data_directory(RepositoryLockMode::ExistingShared)?;
        guard.recheck()?;
        let result = (|| {
            ensure_repository_not_cancelled(cancellation)?;
            guard.pin_state_database()?;
            guard.recheck()?;
            let store = ArtifactStateStore::open_existing_read_only(&self.state_database())?;
            guard.recheck()?;
            let (evidence, staging) = self.open_evidence_read_only(cancellation)?;
            let root_id = evidence
                .as_ref()
                .map(CandidateGenerationEvidenceRepository::root_id);
            let Some(summary) =
                store.inspect_qualification_plan_reconciliation_v1(plan_id, root_id)?
            else {
                return Ok(None);
            };
            let deadline = Instant::now() + Duration::from_secs(INSPECTION_DEADLINE_SECONDS);
            let report = classify_store_summary(
                evidence.as_ref(),
                &staging,
                &summary,
                deadline,
                cancellation,
            )?;
            Ok(Some(report))
        })();
        finish_operation(result, guard.recheck())
    }

    /// Exclusively locks the repository and evidence root and removes verified
    /// stale entries beneath `generation-evidence/.staging`.
    ///
    /// Fails closed if any active operation holds a shared/exclusive lease, or
    /// if any targeted entry is indirect, escapes `.staging`, or has multiple links.
    ///
    /// # Errors
    ///
    /// Returns [`ArtifactRepositoryError`] on lock contention, identity mismatch,
    /// unsafe path/symlink boundary, cancellation, or I/O failure.
    pub fn clean_qualification_staging(
        &self,
        expected_root_id: Option<&CandidateGenerationEvidenceStorageRootId>,
        target: &QualificationStagingCleanupTarget,
        cancellation: &CancellationToken,
    ) -> Result<QualificationStagingCleanupReceipt, ArtifactRepositoryError> {
        ensure_repository_not_cancelled(cancellation)?;
        self.require_data_directory()?;
        let guard = self.pin_data_directory(RepositoryLockMode::ExistingExclusive)?;
        guard.recheck()?;
        let result = (|| {
            ensure_repository_not_cancelled(cancellation)?;
            CandidateGenerationEvidenceRepository::clean_stale_staging(
                &self.data_directory,
                expected_root_id,
                target,
                cancellation,
            )
            .map_err(ArtifactRepositoryError::GenerationEvidence)
        })();
        finish_operation(result, guard.recheck())
    }

    pub(crate) fn inspect_qualification_reconciliation_on_store(
        &self,
        store: &ArtifactStateStore,
        maximum_plans: usize,
        cancellation: &CancellationToken,
    ) -> Result<QualificationReconciliationInspection, ArtifactRepositoryError> {
        ensure_repository_not_cancelled(cancellation)?;
        let (evidence, staging) = self.open_evidence_read_only(cancellation)?;
        let root_id = evidence
            .as_ref()
            .map(CandidateGenerationEvidenceRepository::root_id);
        let summaries = store.list_qualification_plan_reconciliation_v1(root_id, maximum_plans)?;
        let deadline = Instant::now() + Duration::from_secs(INSPECTION_DEADLINE_SECONDS);
        let mut plans = Vec::with_capacity(summaries.len());
        for summary in &summaries {
            ensure_repository_not_cancelled(cancellation)?;
            plans.push(classify_store_summary(
                evidence.as_ref(),
                &staging,
                summary,
                deadline,
                cancellation,
            )?);
        }
        Ok(QualificationReconciliationInspection { staging, plans })
    }

    fn open_evidence_read_only(
        &self,
        cancellation: &CancellationToken,
    ) -> Result<
        (
            Option<CandidateGenerationEvidenceRepository>,
            QualificationStagingInspection,
        ),
        ArtifactRepositoryError,
    > {
        match CandidateGenerationEvidenceRepository::open_existing_any_root(&self.data_directory) {
            Ok(evidence) => {
                let staging = match evidence.inspect_staging(cancellation) {
                    Ok(staging) => staging,
                    Err(CandidateGenerationEvidenceRepositoryError::StorageInUse) => {
                        return Err(ArtifactRepositoryError::RepositoryInUse);
                    }
                    Err(CandidateGenerationEvidenceRepositoryError::UnsafeBoundary) => {
                        QualificationStagingInspection {
                            status: QualificationStagingStatus::UnsafeEntries,
                            storage_root_id: Some(evidence.root_id().clone()),
                            orphaned_entry_count: 0,
                            unsafe_entry_count: 1,
                        }
                    }
                    Err(_) => QualificationStagingInspection {
                        status: QualificationStagingStatus::Unavailable,
                        storage_root_id: Some(evidence.root_id().clone()),
                        orphaned_entry_count: 0,
                        unsafe_entry_count: 0,
                    },
                };
                Ok((Some(evidence), staging))
            }
            Err(CandidateGenerationEvidenceRepositoryError::NotInitialized) => {
                Ok((None, QualificationStagingInspection::not_initialized()))
            }
            Err(CandidateGenerationEvidenceRepositoryError::StorageInUse) => {
                Err(ArtifactRepositoryError::RepositoryInUse)
            }
            Err(
                CandidateGenerationEvidenceRepositoryError::UnsafeBoundary
                | CandidateGenerationEvidenceRepositoryError::InvalidRootMarker,
            ) => Ok((
                None,
                QualificationStagingInspection {
                    status: QualificationStagingStatus::UnsafeEntries,
                    storage_root_id: None,
                    orphaned_entry_count: 0,
                    unsafe_entry_count: 1,
                },
            )),
            Err(_) => Ok((
                None,
                QualificationStagingInspection {
                    status: QualificationStagingStatus::Unavailable,
                    storage_root_id: None,
                    orphaned_entry_count: 0,
                    unsafe_entry_count: 0,
                },
            )),
        }
    }
}

pub(super) fn classify_store_summary(
    evidence: Option<&CandidateGenerationEvidenceRepository>,
    staging: &QualificationStagingInspection,
    summary: &QualificationPlanStoreSummaryV1,
    deadline: Instant,
    cancellation: &CancellationToken,
) -> Result<QualificationPlanReconciliationReport, ArtifactRepositoryError> {
    let outcome = match evidence {
        Some(evidence) => evidence.inspect_plan_reconciliation(summary, deadline, cancellation),
        None => classify_plan_without_evidence_root(
            summary,
            staging.orphaned_entry_count > 0,
            matches!(
                staging.status,
                QualificationStagingStatus::UnsafeEntries | QualificationStagingStatus::Unavailable
            ),
        ),
    };
    outcome.map_err(map_admission_error)
}

const fn map_admission_error(error: CandidateActivationAdmissionError) -> ArtifactRepositoryError {
    match error {
        CandidateActivationAdmissionError::Cancelled => ArtifactRepositoryError::Cancelled,
        CandidateActivationAdmissionError::BoundExceeded => {
            ArtifactRepositoryError::State(rewrite_model_store::StoreError::RecordTooLarge)
        }
        CandidateActivationAdmissionError::Unavailable
        | CandidateActivationAdmissionError::DeadlineExceeded => {
            ArtifactRepositoryError::RepositoryInUse
        }
        CandidateActivationAdmissionError::Corrupt
        | CandidateActivationAdmissionError::UnexpectedStaging
        | CandidateActivationAdmissionError::PublicationOrphan
        | CandidateActivationAdmissionError::StorageMismatch
        | CandidateActivationAdmissionError::AmbiguousCommit
        | CandidateActivationAdmissionError::CheckpointOnly
        | CandidateActivationAdmissionError::TerminalFailed
        | CandidateActivationAdmissionError::TerminalCompleted => {
            ArtifactRepositoryError::State(rewrite_model_store::StoreError::CorruptRecord)
        }
    }
}
