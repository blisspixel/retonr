use std::fs;
use std::time::{Duration, Instant};

use rewrite_model::{
    CandidateGenerationEvidenceBundleId, GenerationQualificationOperationFinalizationStatusV1,
    GenerationQualificationOperationPolicyId, GenerationQualificationOperationReceiptId,
    GenerationQualificationOperationTerminalStatusV1, GenerationQualificationPlanId,
    PlannedCandidateAttemptId,
};
use rewrite_model_store::{
    CandidateGenerationAttemptAdmissionClassV1, CandidateGenerationAttemptAdmissionV1,
    QualificationPlanStoreSummaryV1, QualificationPlanTerminalReceiptSummaryV1,
};
use rewrite_types::{CancellationToken, Digest};
use serde::de::DeserializeOwned;

use super::{
    QualificationPlanReconciliationState, QualificationReconciliationInspection,
    QualificationRecoveryAction, QualificationStagingInspection, QualificationStagingStatus,
    classify_plan_without_evidence_root,
};
use crate::CandidateGenerationEvidenceRepository;

fn id<T: DeserializeOwned>(label: &str) -> T {
    serde_json::from_value(serde_json::Value::String(
        Digest::sha256(label.as_bytes()).as_str().to_owned(),
    ))
    .expect("typed digest")
}

fn open_root(
    label: &str,
) -> (
    CandidateGenerationEvidenceRepository,
    std::path::PathBuf,
    tempfile::TempDir,
) {
    let temporary = tempfile::tempdir().expect("tempdir");
    let data = temporary.path().join(label);
    fs::create_dir(&data).expect("data dir");
    let repo = CandidateGenerationEvidenceRepository::initialize(&data).expect("init evidence");
    (repo, data, temporary)
}

fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(30)
}

fn attempt(
    attempt_id: &PlannedCandidateAttemptId,
    class: CandidateGenerationAttemptAdmissionClassV1,
    bundle_id: Option<CandidateGenerationEvidenceBundleId>,
) -> CandidateGenerationAttemptAdmissionV1 {
    CandidateGenerationAttemptAdmissionV1::from_observation(attempt_id.clone(), class, bundle_id)
        .expect("admission observation")
}

fn summary(
    plan_id: &GenerationQualificationPlanId,
    attempts: Vec<CandidateGenerationAttemptAdmissionV1>,
    terminal_receipt: Option<QualificationPlanTerminalReceiptSummaryV1>,
) -> QualificationPlanStoreSummaryV1 {
    QualificationPlanStoreSummaryV1 {
        plan_id: plan_id.clone(),
        operation_policy_id: Some(id::<GenerationQualificationOperationPolicyId>("policy")),
        planned_attempt_count: attempts.len().max(1),
        attempts,
        attempts_corrupt: false,
        terminal_receipt,
        terminal_receipt_corrupt: false,
        has_qualification_record: false,
    }
}

fn bundle_path(
    data: &std::path::Path,
    plan_id: &GenerationQualificationPlanId,
    attempt_id: &PlannedCandidateAttemptId,
    bundle_id: &CandidateGenerationEvidenceBundleId,
) -> std::path::PathBuf {
    data.join("generation-evidence")
        .join("bundles")
        .join("v1")
        .join(plan_id.digest().as_str())
        .join(attempt_id.digest().as_str())
        .join(bundle_id.digest().as_str())
}

#[test]
fn classifies_pristine_and_checkpoint_only_states() {
    let (repo, _data, _tmp) = open_root("pristine-checkpoint");
    let plan_id: GenerationQualificationPlanId = id("plan");
    let attempt_id: PlannedCandidateAttemptId = id("attempt-1");
    let token = CancellationToken::new();

    let pristine = repo
        .inspect_plan_reconciliation(
            &summary(
                &plan_id,
                vec![attempt(
                    &attempt_id,
                    CandidateGenerationAttemptAdmissionClassV1::NotStarted,
                    None,
                )],
                None,
            ),
            deadline(),
            &token,
        )
        .expect("inspect pristine");
    assert_eq!(
        pristine.state,
        QualificationPlanReconciliationState::Pristine
    );
    assert_eq!(pristine.state.as_str(), "pristine");
    assert!(!pristine.closeout_eligible);
    assert_eq!(
        pristine.recommended_actions,
        [] as [QualificationRecoveryAction; 0]
    );

    let checkpoint = repo
        .inspect_plan_reconciliation(
            &summary(
                &plan_id,
                vec![attempt(
                    &attempt_id,
                    CandidateGenerationAttemptAdmissionClassV1::CheckpointOnly,
                    None,
                )],
                None,
            ),
            deadline(),
            &token,
        )
        .expect("inspect checkpoint");
    assert_eq!(
        checkpoint.state,
        QualificationPlanReconciliationState::CheckpointOnly
    );
    assert_eq!(checkpoint.state.as_str(), "checkpoint_only");
    assert!(checkpoint.closeout_eligible);
    assert_eq!(checkpoint.checkpoint_only_attempt_count, 1);
    assert_eq!(
        checkpoint.recommended_actions,
        vec![QualificationRecoveryAction::CloseoutInterruptedPlan]
    );
}

#[test]
fn classifies_unexpected_staging_and_publication_orphan_read_only() {
    let (repo, data, _tmp) = open_root("staging-orphan");
    let plan_id: GenerationQualificationPlanId = id("plan");
    let attempt_id: PlannedCandidateAttemptId = id("attempt-1");
    let token = CancellationToken::new();

    let leftover = data
        .join("generation-evidence")
        .join(".staging")
        .join("stale.tmp");
    fs::write(&leftover, b"leftover").expect("write leftover");
    let staging = repo.inspect_staging(&token).expect("inspect staging");
    assert_eq!(staging.status, QualificationStagingStatus::OrphanedEntries);
    assert_eq!(staging.status.as_str(), "orphaned_entries");
    assert_eq!(staging.orphaned_entry_count, 1);
    assert_eq!(staging.unsafe_entry_count, 0);
    assert!(staging.has_findings());

    let unexpected_staging = repo
        .inspect_plan_reconciliation(
            &summary(
                &plan_id,
                vec![attempt(
                    &attempt_id,
                    CandidateGenerationAttemptAdmissionClassV1::NotStarted,
                    None,
                )],
                None,
            ),
            deadline(),
            &token,
        )
        .expect("inspect unexpected staging");
    assert_eq!(
        unexpected_staging.state,
        QualificationPlanReconciliationState::UnexpectedStaging
    );
    assert!(unexpected_staging.has_orphaned_staging);
    assert!(unexpected_staging.closeout_eligible);
    assert!(
        unexpected_staging
            .recommended_actions
            .contains(&QualificationRecoveryAction::CleanStaging)
    );
    assert!(
        leftover.is_file(),
        "read-only inspection must not mutate staging"
    );
    fs::remove_file(&leftover).expect("clean test leftover");

    let bundle_id: CandidateGenerationEvidenceBundleId = id("bundle-orphan");
    let orphan_dir = bundle_path(&data, &plan_id, &attempt_id, &bundle_id);
    fs::create_dir_all(&orphan_dir).expect("create orphan dir");
    let orphan = repo
        .inspect_plan_reconciliation(
            &summary(
                &plan_id,
                vec![attempt(
                    &attempt_id,
                    CandidateGenerationAttemptAdmissionClassV1::NotStarted,
                    None,
                )],
                None,
            ),
            deadline(),
            &token,
        )
        .expect("inspect orphan");
    assert_eq!(
        orphan.state,
        QualificationPlanReconciliationState::PublicationOrphan
    );
    assert!(orphan.has_publication_orphans);
    assert!(orphan.closeout_eligible);
    assert!(
        orphan_dir.is_dir(),
        "read-only inspection must not remove orphan"
    );
}

#[test]
fn classifies_storage_mismatch_ambiguous_and_corrupt_states() {
    let (repo, _data, _tmp) = open_root("fail-closed-states");
    let plan_id: GenerationQualificationPlanId = id("plan-2");
    let attempt_id: PlannedCandidateAttemptId = id("attempt-1");
    let bundle_id: CandidateGenerationEvidenceBundleId = id("bundle-1");
    let token = CancellationToken::new();

    let mismatch = repo
        .inspect_plan_reconciliation(
            &summary(
                &plan_id,
                vec![attempt(
                    &attempt_id,
                    CandidateGenerationAttemptAdmissionClassV1::TerminalCompleted,
                    Some(bundle_id),
                )],
                None,
            ),
            deadline(),
            &token,
        )
        .expect("inspect storage mismatch");
    assert_eq!(
        mismatch.state,
        QualificationPlanReconciliationState::StorageMismatch
    );
    assert!(!mismatch.closeout_eligible);
    assert_eq!(
        mismatch.recommended_actions,
        vec![QualificationRecoveryAction::InvestigateStorageMismatch]
    );

    let ambiguous = repo
        .inspect_plan_reconciliation(
            &summary(
                &plan_id,
                vec![attempt(
                    &attempt_id,
                    CandidateGenerationAttemptAdmissionClassV1::Ambiguous,
                    None,
                )],
                None,
            ),
            deadline(),
            &token,
        )
        .expect("inspect ambiguous");
    assert_eq!(
        ambiguous.state,
        QualificationPlanReconciliationState::AmbiguousCommit
    );
    assert!(!ambiguous.closeout_eligible);
    assert_eq!(
        ambiguous.recommended_actions,
        vec![QualificationRecoveryAction::InvestigateAmbiguousCommit]
    );

    let mut corrupt_summary = summary(&plan_id, Vec::new(), None);
    corrupt_summary.attempts_corrupt = true;
    let corrupt = repo
        .inspect_plan_reconciliation(&corrupt_summary, deadline(), &token)
        .expect("inspect corrupt");
    assert_eq!(corrupt.state, QualificationPlanReconciliationState::Corrupt);
    assert!(!corrupt.closeout_eligible);
    assert_eq!(
        corrupt.recommended_actions,
        vec![QualificationRecoveryAction::InvestigateCorruptEvidence]
    );
}

#[test]
fn classifies_terminal_failed_and_terminal_completed_states() {
    let (repo, data, _tmp) = open_root("terminal-states");
    let plan_id: GenerationQualificationPlanId = id("plan-3");
    let attempt_id: PlannedCandidateAttemptId = id("attempt-1");
    let bundle_id: CandidateGenerationEvidenceBundleId = id("bundle-1");
    let token = CancellationToken::new();

    let failed_open = repo
        .inspect_plan_reconciliation(
            &summary(
                &plan_id,
                vec![attempt(
                    &attempt_id,
                    CandidateGenerationAttemptAdmissionClassV1::TerminalFailed,
                    None,
                )],
                None,
            ),
            deadline(),
            &token,
        )
        .expect("inspect failed without receipt");
    assert_eq!(
        failed_open.state,
        QualificationPlanReconciliationState::TerminalFailed
    );
    assert!(!failed_open.has_terminal_receipt());
    assert!(failed_open.closeout_eligible);

    let failed_closed = repo
        .inspect_plan_reconciliation(
            &summary(
                &plan_id,
                vec![attempt(
                    &attempt_id,
                    CandidateGenerationAttemptAdmissionClassV1::TerminalFailed,
                    None,
                )],
                Some(QualificationPlanTerminalReceiptSummaryV1 {
                    operation_policy_id: id("policy"),
                    operation_receipt_id: id::<GenerationQualificationOperationReceiptId>("rcpt"),
                    terminal_status: GenerationQualificationOperationTerminalStatusV1::Cancelled,
                    finalization_status:
                        GenerationQualificationOperationFinalizationStatusV1::Failed,
                    phase_interruption_record_id: Some(id("interruption")),
                    interruption_phase: None,
                    interruption_checkpoint: None,
                    interruption_reason: None,
                }),
            ),
            deadline(),
            &token,
        )
        .expect("inspect failed with receipt");
    assert_eq!(
        failed_closed.state,
        QualificationPlanReconciliationState::TerminalFailed
    );
    assert!(failed_closed.has_terminal_receipt());
    assert!(!failed_closed.closeout_eligible);
    assert_eq!(
        failed_closed.recommended_actions,
        [] as [QualificationRecoveryAction; 0]
    );

    fs::create_dir_all(bundle_path(&data, &plan_id, &attempt_id, &bundle_id))
        .expect("create bundle");
    let completed_closed = repo
        .inspect_plan_reconciliation(
            &summary(
                &plan_id,
                vec![attempt(
                    &attempt_id,
                    CandidateGenerationAttemptAdmissionClassV1::TerminalCompleted,
                    Some(bundle_id),
                )],
                Some(QualificationPlanTerminalReceiptSummaryV1 {
                    operation_policy_id: id("policy"),
                    operation_receipt_id: id("rcpt-ok"),
                    terminal_status: GenerationQualificationOperationTerminalStatusV1::Completed,
                    finalization_status:
                        GenerationQualificationOperationFinalizationStatusV1::Passed,
                    phase_interruption_record_id: None,
                    interruption_phase: None,
                    interruption_checkpoint: None,
                    interruption_reason: None,
                }),
            ),
            deadline(),
            &token,
        )
        .expect("inspect completed with receipt");
    assert_eq!(
        completed_closed.state,
        QualificationPlanReconciliationState::TerminalCompleted
    );
    assert!(completed_closed.has_terminal_receipt());
    assert!(!completed_closed.closeout_eligible);
    assert_eq!(
        completed_closed.recommended_actions,
        [] as [QualificationRecoveryAction; 0]
    );
}

#[test]
fn without_evidence_root_and_aggregate_helpers_work_cleanly() {
    let plan_id: GenerationQualificationPlanId = id("plan-no-root");
    let attempt_id: PlannedCandidateAttemptId = id("attempt-a");
    let bundle_id: CandidateGenerationEvidenceBundleId = id("bundle-a");

    let mismatch = classify_plan_without_evidence_root(
        &summary(
            &plan_id,
            vec![attempt(
                &attempt_id,
                CandidateGenerationAttemptAdmissionClassV1::TerminalCompleted,
                Some(bundle_id),
            )],
            None,
        ),
        false,
        false,
    )
    .expect("classify without root");
    assert_eq!(
        mismatch.state,
        QualificationPlanReconciliationState::StorageMismatch
    );

    let inspection = QualificationReconciliationInspection {
        staging: QualificationStagingInspection::not_initialized(),
        plans: vec![mismatch],
    };
    assert!(inspection.requires_recovery());
    assert_eq!(inspection.non_pristine_plans().count(), 1);
    assert_eq!(inspection.actionable_plans().count(), 1);
    assert_eq!(
        inspection.recommended_actions(),
        vec![QualificationRecoveryAction::InvestigateStorageMismatch]
    );
    assert_eq!(
        QualificationRecoveryAction::InvestigateStorageMismatch.as_str(),
        "qualification.investigate_storage_mismatch"
    );
    assert!(!QualificationReconciliationInspection::empty().requires_recovery());
}
