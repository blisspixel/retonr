//! Read-only qualification plan reconciliation inspection.
//!
//! Compares durable schema-10/11 metadata against the canonical evidence root
//! without mutating SQLite rows or filesystem entries.

use std::collections::BTreeSet;
use std::time::Instant;

use rewrite_model::{
    GenerationQualificationOperationPolicyId, GenerationQualificationOperationReceiptId,
    GenerationQualificationOperationTerminalStatusV1,
    GenerationQualificationPhaseInterruptionRecordId, GenerationQualificationPlanId,
};
use rewrite_model_store::{
    CandidateGenerationEvidenceStorageRootId, QualificationPlanStoreSummaryV1,
};
use rewrite_types::CancellationToken;

use crate::MAX_CANDIDATE_GENERATION_EVIDENCE_BUNDLE_STAGING_ROOTS;

use super::admission::{
    AttemptDirectory, CandidateActivationAdmissionError, attempt_directory, check_gate,
    decide_attempt, list_children, map_repository_error, require_no_unplanned_attempt_directories,
};
use super::{CandidateGenerationEvidenceRepository, CandidateGenerationEvidenceRepositoryError};

/// Read-only reconciliation classification for one qualification plan.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum QualificationPlanReconciliationState {
    /// No attempts started, no plan bundle directories, and staging is empty.
    Pristine,
    /// At least one attempt has a precursor checkpoint without terminal evidence.
    CheckpointOnly,
    /// One or more published or unplanned bundle directories lack terminal metadata.
    PublicationOrphan,
    /// Terminal completed metadata has no matching bundle directory on this root.
    StorageMismatch,
    /// Durable metadata and storage disagree in an unreconcilable way.
    AmbiguousCommit,
    /// Staging contains orphaned entries blocking fresh activation.
    UnexpectedStaging,
    /// Plan has failed attempt or non-completed terminal receipt state.
    TerminalFailed,
    /// Plan has completed attempt or completed terminal receipt state.
    TerminalCompleted,
    /// Stored metadata or on-disk layout failed integrity validation.
    Corrupt,
}

impl QualificationPlanReconciliationState {
    /// Returns the stable machine-readable state name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pristine => "pristine",
            Self::CheckpointOnly => "checkpoint_only",
            Self::PublicationOrphan => "publication_orphan",
            Self::StorageMismatch => "storage_mismatch",
            Self::AmbiguousCommit => "ambiguous_commit",
            Self::UnexpectedStaging => "unexpected_staging",
            Self::TerminalFailed => "terminal_failed",
            Self::TerminalCompleted => "terminal_completed",
            Self::Corrupt => "corrupt",
        }
    }
}

/// Structured, content-free recovery action recommended by reconciliation.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum QualificationRecoveryAction {
    /// Close an interrupted non-terminal plan into a schema-11 non-completed receipt.
    CloseoutInterruptedPlan,
    /// Clean verified orphaned entries from the managed evidence staging root.
    CleanStaging,
    /// Investigate missing bundle storage referenced by completed metadata.
    InvestigateStorageMismatch,
    /// Investigate unreconcilable durable/storage commit disagreement.
    InvestigateAmbiguousCommit,
    /// Investigate corrupt qualification metadata or unsafe storage layout.
    InvestigateCorruptEvidence,
}

impl QualificationRecoveryAction {
    /// Returns the stable machine-readable action identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CloseoutInterruptedPlan => "qualification.closeout_interrupted",
            Self::CleanStaging => "qualification.clean_staging",
            Self::InvestigateStorageMismatch => "qualification.investigate_storage_mismatch",
            Self::InvestigateAmbiguousCommit => "qualification.investigate_ambiguous_commit",
            Self::InvestigateCorruptEvidence => "qualification.investigate_corrupt_evidence",
        }
    }
}

/// Read-only status of the managed evidence `.staging` directory.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QualificationStagingStatus {
    /// The local `generation-evidence` root has not been initialized.
    NotInitialized,
    /// The evidence root exists and `.staging` is empty.
    Clean,
    /// `.staging` contains one or more direct regular/directory leftover entries.
    OrphanedEntries,
    /// `.staging` or the evidence root layout contains an indirect or unsafe entry.
    UnsafeEntries,
    /// The evidence root could not be inspected coherently.
    Unavailable,
}

impl QualificationStagingStatus {
    /// Returns the stable machine-readable staging status label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotInitialized => "not_initialized",
            Self::Clean => "clean",
            Self::OrphanedEntries => "orphaned_entries",
            Self::UnsafeEntries => "unsafe_entries",
            Self::Unavailable => "unavailable",
        }
    }
}

/// Content-free read-only inspection of the managed evidence `.staging` root.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QualificationStagingInspection {
    /// Overall staging health status.
    pub status: QualificationStagingStatus,
    /// Stable local evidence root identity, when initialized and readable.
    pub storage_root_id: Option<CandidateGenerationEvidenceStorageRootId>,
    /// Count of direct regular-file or directory leftover entries in `.staging`.
    pub orphaned_entry_count: usize,
    /// Count of indirect or unsafe entries observed in `.staging`.
    pub unsafe_entry_count: usize,
}

impl QualificationStagingInspection {
    /// Returns an inspection value representing an uninitialized evidence root.
    #[must_use]
    pub const fn not_initialized() -> Self {
        Self {
            status: QualificationStagingStatus::NotInitialized,
            storage_root_id: None,
            orphaned_entry_count: 0,
            unsafe_entry_count: 0,
        }
    }

    /// Returns whether any leftover or unsafe staging entries exist.
    #[must_use]
    pub const fn has_findings(&self) -> bool {
        self.orphaned_entry_count > 0
            || self.unsafe_entry_count > 0
            || matches!(
                self.status,
                QualificationStagingStatus::OrphanedEntries
                    | QualificationStagingStatus::UnsafeEntries
                    | QualificationStagingStatus::Unavailable
            )
    }
}

/// Content-free read-only reconciliation report for one qualification plan.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QualificationPlanReconciliationReport {
    /// Content-derived qualification plan identity.
    pub plan_id: GenerationQualificationPlanId,
    /// Associated preregistered operation policy identity, when present.
    pub operation_policy_id: Option<GenerationQualificationOperationPolicyId>,
    /// Classified reconciliation state.
    pub state: QualificationPlanReconciliationState,
    /// Persisted schema-11 terminal status, when a terminal receipt exists.
    pub terminal_status: Option<GenerationQualificationOperationTerminalStatusV1>,
    /// Persisted schema-11 operation receipt identity, when present.
    pub operation_receipt_id: Option<GenerationQualificationOperationReceiptId>,
    /// Persisted schema-11 phase-interruption record identity, when present.
    pub phase_interruption_record_id: Option<GenerationQualificationPhaseInterruptionRecordId>,
    /// Whether deterministic bounded forward-interruption closeout is eligible.
    pub closeout_eligible: bool,
    /// Whether orphaned `.staging` artifacts exist on the evidence root.
    pub has_orphaned_staging: bool,
    /// Whether orphaned or unplanned bundle directories exist for this plan.
    pub has_publication_orphans: bool,
    /// Count of planned attempts in `CheckpointOnly` state.
    pub checkpoint_only_attempt_count: usize,
    /// Count of planned attempts in `TerminalFailed` state.
    pub terminal_failed_attempt_count: usize,
    /// Count of planned attempts in `TerminalCompleted` state.
    pub terminal_completed_attempt_count: usize,
    /// Count of planned attempts still `NotStarted`.
    pub not_started_attempt_count: usize,
    /// Ordered deduplicated recovery actions recommended for this plan.
    pub recommended_actions: Vec<QualificationRecoveryAction>,
}

impl QualificationPlanReconciliationReport {
    /// Returns whether a consistent schema-11 terminal operation receipt exists.
    #[must_use]
    pub const fn has_terminal_receipt(&self) -> bool {
        self.terminal_status.is_some()
    }
}

/// Repository-wide read-only qualification reconciliation snapshot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QualificationReconciliationInspection {
    /// Read-only inspection of the managed evidence `.staging` root.
    pub staging: QualificationStagingInspection,
    /// Per-plan reconciliation reports in ascending plan-identity order.
    pub plans: Vec<QualificationPlanReconciliationReport>,
}

impl QualificationReconciliationInspection {
    /// Returns an empty clean inspection when no plans or evidence root exist.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            staging: QualificationStagingInspection::not_initialized(),
            plans: Vec::new(),
        }
    }

    /// Iterates over all plans whose state is not `Pristine`.
    pub fn non_pristine_plans(
        &self,
    ) -> impl Iterator<Item = &QualificationPlanReconciliationReport> {
        self.plans
            .iter()
            .filter(|plan| plan.state != QualificationPlanReconciliationState::Pristine)
    }

    /// Iterates over all plans that currently recommend at least one recovery action.
    pub fn actionable_plans(&self) -> impl Iterator<Item = &QualificationPlanReconciliationReport> {
        self.plans
            .iter()
            .filter(|plan| !plan.recommended_actions.is_empty())
    }

    /// Returns whether any plan or staging entry requires explicit recovery or investigation.
    #[must_use]
    pub fn requires_recovery(&self) -> bool {
        self.staging.has_findings() || self.actionable_plans().next().is_some()
    }

    /// Returns the deduplicated ordered recovery actions across all plans and staging.
    #[must_use]
    pub fn recommended_actions(&self) -> Vec<QualificationRecoveryAction> {
        let mut actions = BTreeSet::new();
        for plan in &self.plans {
            actions.extend(plan.recommended_actions.iter().copied());
        }
        match self.staging.status {
            QualificationStagingStatus::OrphanedEntries => {
                actions.insert(QualificationRecoveryAction::CleanStaging);
            }
            QualificationStagingStatus::UnsafeEntries | QualificationStagingStatus::Unavailable => {
                actions.insert(QualificationRecoveryAction::InvestigateCorruptEvidence);
            }
            QualificationStagingStatus::NotInitialized | QualificationStagingStatus::Clean => {}
        }
        actions.into_iter().collect()
    }
}

impl CandidateGenerationEvidenceRepository {
    /// Inspects `.staging` strictly read-only without mutating any directory entry.
    ///
    /// # Errors
    ///
    /// Returns [`CandidateGenerationEvidenceRepositoryError`] if the retained
    /// layout changed, cancellation fired, or directory listing failed.
    pub fn inspect_staging(
        &self,
        cancellation: &CancellationToken,
    ) -> Result<QualificationStagingInspection, CandidateGenerationEvidenceRepositoryError> {
        self.revalidate()?;
        let entries = self
            .staging
            .raw_entries(
                MAX_CANDIDATE_GENERATION_EVIDENCE_BUNDLE_STAGING_ROOTS,
                cancellation,
            )
            .map_err(super::map_active_storage)?;
        let mut orphaned_entry_count = 0_usize;
        let mut unsafe_entry_count = 0_usize;
        for entry in entries {
            if entry.indirect || entry.name.to_str().is_none() {
                unsafe_entry_count = unsafe_entry_count.saturating_add(1);
            } else {
                orphaned_entry_count = orphaned_entry_count.saturating_add(1);
            }
        }
        let status = if unsafe_entry_count > 0 {
            QualificationStagingStatus::UnsafeEntries
        } else if orphaned_entry_count > 0 {
            QualificationStagingStatus::OrphanedEntries
        } else {
            QualificationStagingStatus::Clean
        };
        Ok(QualificationStagingInspection {
            status,
            storage_root_id: Some(self.root_id.clone()),
            orphaned_entry_count,
            unsafe_entry_count,
        })
    }

    /// Inspects one plan's durable store summary against this evidence root
    /// without mutating SQLite or disk state.
    ///
    /// # Errors
    ///
    /// Returns [`CandidateActivationAdmissionError`] only for operational,
    /// cancellation, deadline, or bound-exceeded failures. Plan states such as
    /// `CheckpointOnly`, `PublicationOrphan`, `StorageMismatch`, and
    /// `AmbiguousCommit` are returned in the structured report.
    pub fn inspect_plan_reconciliation(
        &self,
        summary: &QualificationPlanStoreSummaryV1,
        deadline: Instant,
        cancellation: &CancellationToken,
    ) -> Result<QualificationPlanReconciliationReport, CandidateActivationAdmissionError> {
        check_gate(deadline, cancellation)?;
        self.revalidate()
            .map_err(|error| map_repository_error(&error))?;
        let staging_entries = list_children(
            &self.staging,
            MAX_CANDIDATE_GENERATION_EVIDENCE_BUNDLE_STAGING_ROOTS,
            cancellation,
        )?;
        let has_orphaned_staging = !staging_entries.is_empty();
        let staging_unsafe = staging_entries
            .iter()
            .any(|entry| entry.indirect || entry.name.to_str().is_none());

        let mut tally = AttemptTally::default();
        for attempt in &summary.attempts {
            check_gate(deadline, cancellation)?;
            let directory = attempt_directory(self, &summary.plan_id, attempt, cancellation)?;
            tally.record(decide_attempt(attempt, directory))?;
        }
        check_gate(deadline, cancellation)?;
        if let Err(error) = require_no_unplanned_attempt_directories(
            self,
            &summary.plan_id,
            &summary.attempts,
            cancellation,
        ) {
            tally.record(Err(error))?;
        }
        if staging_unsafe {
            tally.corrupt = true;
        }
        Ok(build_report(summary, &tally, has_orphaned_staging))
    }
}

pub(crate) fn classify_plan_without_evidence_root(
    summary: &QualificationPlanStoreSummaryV1,
    has_orphaned_staging: bool,
    staging_corrupt: bool,
) -> Result<QualificationPlanReconciliationReport, CandidateActivationAdmissionError> {
    let mut tally = AttemptTally {
        corrupt: staging_corrupt,
        ..AttemptTally::default()
    };
    for attempt in &summary.attempts {
        tally.record(decide_attempt(attempt, AttemptDirectory::Absent))?;
    }
    Ok(build_report(summary, &tally, has_orphaned_staging))
}

#[derive(Default)]
struct AttemptTally {
    not_started: usize,
    checkpoint_only: usize,
    terminal_failed: usize,
    terminal_completed: usize,
    publication_orphan_count: usize,
    storage_mismatch_count: usize,
    ambiguous_commit_count: usize,
    corrupt: bool,
}

impl AttemptTally {
    fn record(
        &mut self,
        outcome: Result<(), CandidateActivationAdmissionError>,
    ) -> Result<(), CandidateActivationAdmissionError> {
        match outcome {
            Ok(()) => self.not_started = self.not_started.saturating_add(1),
            Err(CandidateActivationAdmissionError::CheckpointOnly) => {
                self.checkpoint_only = self.checkpoint_only.saturating_add(1);
            }
            Err(CandidateActivationAdmissionError::TerminalFailed) => {
                self.terminal_failed = self.terminal_failed.saturating_add(1);
            }
            Err(CandidateActivationAdmissionError::TerminalCompleted) => {
                self.terminal_completed = self.terminal_completed.saturating_add(1);
            }
            Err(CandidateActivationAdmissionError::PublicationOrphan) => {
                self.publication_orphan_count = self.publication_orphan_count.saturating_add(1);
            }
            Err(CandidateActivationAdmissionError::StorageMismatch) => {
                self.storage_mismatch_count = self.storage_mismatch_count.saturating_add(1);
            }
            Err(CandidateActivationAdmissionError::AmbiguousCommit) => {
                self.ambiguous_commit_count = self.ambiguous_commit_count.saturating_add(1);
            }
            Err(CandidateActivationAdmissionError::Corrupt) => {
                self.corrupt = true;
            }
            Err(
                error @ (CandidateActivationAdmissionError::DeadlineExceeded
                | CandidateActivationAdmissionError::Cancelled
                | CandidateActivationAdmissionError::BoundExceeded
                | CandidateActivationAdmissionError::Unavailable
                | CandidateActivationAdmissionError::UnexpectedStaging),
            ) => return Err(error),
        }
        Ok(())
    }
}

fn build_report(
    summary: &QualificationPlanStoreSummaryV1,
    tally: &AttemptTally,
    has_orphaned_staging: bool,
) -> QualificationPlanReconciliationReport {
    let corrupt = tally.corrupt || summary.attempts_corrupt || summary.terminal_receipt_corrupt;
    let terminal_status = summary
        .terminal_receipt
        .as_ref()
        .map(|receipt| receipt.terminal_status);
    let operation_receipt_id = summary
        .terminal_receipt
        .as_ref()
        .map(|receipt| receipt.operation_receipt_id.clone());
    let phase_interruption_record_id = summary
        .terminal_receipt
        .as_ref()
        .and_then(|receipt| receipt.phase_interruption_record_id.clone());

    let (state, closeout_eligible, recommended_actions) = decide_plan_state(
        summary.operation_policy_id.is_some(),
        terminal_status,
        tally,
        corrupt,
        has_orphaned_staging,
    );

    QualificationPlanReconciliationReport {
        plan_id: summary.plan_id.clone(),
        operation_policy_id: summary.operation_policy_id.clone(),
        state,
        terminal_status,
        operation_receipt_id,
        phase_interruption_record_id,
        closeout_eligible,
        has_orphaned_staging,
        has_publication_orphans: tally.publication_orphan_count > 0,
        checkpoint_only_attempt_count: tally.checkpoint_only,
        terminal_failed_attempt_count: tally.terminal_failed,
        terminal_completed_attempt_count: tally.terminal_completed,
        not_started_attempt_count: tally.not_started,
        recommended_actions,
    }
}

fn decide_plan_state(
    has_operation_policy: bool,
    terminal_status: Option<GenerationQualificationOperationTerminalStatusV1>,
    tally: &AttemptTally,
    corrupt: bool,
    has_orphaned_staging: bool,
) -> (
    QualificationPlanReconciliationState,
    bool,
    Vec<QualificationRecoveryAction>,
) {
    use QualificationPlanReconciliationState as State;
    use QualificationRecoveryAction as Action;

    let mut actions = BTreeSet::new();
    if corrupt {
        actions.insert(Action::InvestigateCorruptEvidence);
        if has_orphaned_staging {
            actions.insert(Action::CleanStaging);
        }
        return (State::Corrupt, false, actions.into_iter().collect());
    }
    if tally.ambiguous_commit_count > 0 {
        actions.insert(Action::InvestigateAmbiguousCommit);
        if has_orphaned_staging {
            actions.insert(Action::CleanStaging);
        }
        return (State::AmbiguousCommit, false, actions.into_iter().collect());
    }
    if tally.storage_mismatch_count > 0 {
        actions.insert(Action::InvestigateStorageMismatch);
        if has_orphaned_staging {
            actions.insert(Action::CleanStaging);
        }
        return (State::StorageMismatch, false, actions.into_iter().collect());
    }
    if let Some(status) = terminal_status {
        if has_orphaned_staging {
            actions.insert(Action::CleanStaging);
        }
        let state = if status == GenerationQualificationOperationTerminalStatusV1::Completed {
            State::TerminalCompleted
        } else {
            State::TerminalFailed
        };
        return (state, false, actions.into_iter().collect());
    }
    if has_orphaned_staging {
        actions.insert(Action::CleanStaging);
    }
    let state = if tally.publication_orphan_count > 0 {
        State::PublicationOrphan
    } else if tally.checkpoint_only > 0 {
        State::CheckpointOnly
    } else if tally.terminal_failed > 0 {
        State::TerminalFailed
    } else if tally.terminal_completed > 0 {
        State::TerminalCompleted
    } else if has_orphaned_staging {
        State::UnexpectedStaging
    } else {
        return (State::Pristine, false, Vec::new());
    };
    let closeout_eligible = has_operation_policy;
    if closeout_eligible {
        actions.insert(Action::CloseoutInterruptedPlan);
    }
    (state, closeout_eligible, actions.into_iter().collect())
}

#[cfg(test)]
#[path = "reconciliation/tests.rs"]
mod tests;
