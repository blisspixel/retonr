use std::{fs, time::Instant};

use rewrite_model::{
    CandidateGenerationEvidenceBundleId, GenerationQualificationOperationTerminalStatusV1,
    GenerationQualificationPhaseInterruptionReasonV1, GenerationQualificationPlanId,
};
use rewrite_types::{CancellationToken, Digest};
use rusqlite::params;
use serde::de::DeserializeOwned;

use crate::{
    ArtifactRepositoryError, CandidateGenerationEvidenceRepository,
    CandidateGenerationEvidenceRepositoryError, QualificationInterruptionCloseoutDisposition,
    QualificationInterruptionCloseoutError, QualificationPlanReconciliationState,
    QualificationRecoveryAction, QualificationStagingCleanupDisposition,
    QualificationStagingCleanupTarget, QualificationStagingStatus,
};

mod harness;
use harness::{RecoveryHarness, deadline, sqlite_bytes, token};

fn typed_id<T: DeserializeOwned>(label: &str) -> T {
    let digest = Digest::sha256(label.as_bytes());
    serde_json::from_value(serde_json::Value::String(digest.as_str().to_owned()))
        .expect("typed digest id")
}

#[test]
fn pristine_plan_inspection_is_read_only_and_closeout_refuses_pristine() {
    let harness = RecoveryHarness::new();
    let before = sqlite_bytes(&harness.db_path());

    let inspection = harness
        .repository
        .inspect_qualification_reconciliation(64, &token())
        .expect("inspect pristine");
    assert_eq!(inspection.staging.status, QualificationStagingStatus::Clean);
    assert!(!inspection.requires_recovery());
    assert_eq!(inspection.plans.len(), 1);
    assert_eq!(
        inspection.plans[0].state,
        QualificationPlanReconciliationState::Pristine
    );
    assert!(!inspection.plans[0].closeout_eligible);
    assert_eq!(
        inspection.plans[0].recommended_actions,
        [] as [QualificationRecoveryAction; 0]
    );

    let pending = harness
        .repository
        .pending_operations(64, &token())
        .expect("pending operations");
    assert_eq!(pending.qualification_reconciliation, inspection);
    assert_eq!(sqlite_bytes(&harness.db_path()), before);

    let request = harness.closeout_request(
        GenerationQualificationPhaseInterruptionReasonV1::Cancelled,
        1_000_000,
    );
    assert!(matches!(
        harness
            .repository
            .closeout_interrupted_qualification_plan(&request, deadline(), &token()),
        Err(QualificationInterruptionCloseoutError::PlanIsPristine)
    ));
    assert_eq!(
        harness.row_count("generation_qualification_operation_receipts"),
        0
    );
    assert_eq!(harness.row_count("generation_qualification_records"), 0);
}

#[test]
fn checkpoint_only_plan_closes_atomically_and_repeat_closeout_is_idempotent() {
    let harness = RecoveryHarness::new();
    let _precursor = harness.checkpoint_target_attempt();

    let report = harness
        .repository
        .inspect_qualification_plan(harness.plan.qualification_plan_id(), &token())
        .expect("inspect plan")
        .expect("plan present");
    assert_eq!(
        report.state,
        QualificationPlanReconciliationState::CheckpointOnly
    );
    assert!(report.closeout_eligible);
    assert_eq!(report.checkpoint_only_attempt_count, 1);
    assert_eq!(
        report.recommended_actions,
        vec![QualificationRecoveryAction::CloseoutInterruptedPlan]
    );

    let request = harness.closeout_request(
        GenerationQualificationPhaseInterruptionReasonV1::Cancelled,
        1_500_000,
    );
    let closed = harness
        .repository
        .closeout_interrupted_qualification_plan(&request, deadline(), &token())
        .expect("closeout checkpoint-only plan");
    assert_eq!(
        closed.disposition,
        QualificationInterruptionCloseoutDisposition::ClosedAsInterrupted
    );
    assert_eq!(
        closed.observed_state,
        QualificationPlanReconciliationState::CheckpointOnly
    );
    assert_eq!(
        closed.terminal_status,
        GenerationQualificationOperationTerminalStatusV1::Cancelled
    );
    assert!(closed.phase_interruption_record_id.is_some());
    assert_eq!(closed.remaining_orphaned_staging_entries, 0);
    assert_eq!(
        harness.row_count("generation_qualification_operation_receipts"),
        1
    );
    assert_eq!(
        harness.row_count("generation_qualification_phase_interruption_records"),
        1
    );
    assert_eq!(harness.row_count("generation_qualification_records"), 0);
    assert_eq!(harness.row_count("candidate_generation_attempt_records"), 0);

    let bytes_after_first = sqlite_bytes(&harness.db_path());
    let repeat = harness
        .repository
        .closeout_interrupted_qualification_plan(&request, deadline(), &token())
        .expect("idempotent repeat closeout");
    assert_eq!(
        repeat.disposition,
        QualificationInterruptionCloseoutDisposition::AlreadyTerminalInterrupted
    );
    assert_eq!(repeat.operation_receipt_id, closed.operation_receipt_id);
    assert_eq!(
        repeat.phase_interruption_record_id,
        closed.phase_interruption_record_id
    );
    assert_eq!(repeat.terminal_status, closed.terminal_status);
    assert_eq!(sqlite_bytes(&harness.db_path()), bytes_after_first);

    let post = harness
        .repository
        .inspect_qualification_reconciliation(64, &token())
        .expect("post-closeout inspection");
    assert!(!post.requires_recovery());
    assert_eq!(
        post.plans[0].state,
        QualificationPlanReconciliationState::TerminalFailed
    );
    assert!(post.plans[0].has_terminal_receipt());
    assert!(!post.plans[0].closeout_eligible);
    assert_eq!(
        post.plans[0].recommended_actions,
        [] as [QualificationRecoveryAction; 0]
    );
}

#[test]
fn publication_orphan_and_unexpected_staging_close_and_clean_explicitly() {
    let harness = RecoveryHarness::new();
    let orphan_bundle: CandidateGenerationEvidenceBundleId = typed_id("orphan bundle");
    fs::create_dir_all(
        harness.bundle_dir(harness.attempts[0].planned_attempt_id(), &orphan_bundle),
    )
    .expect("create publication orphan");
    fs::write(harness.staging_dir().join("stale-stage.tmp"), b"leftover").expect("write staging");

    let inspection = harness
        .repository
        .inspect_qualification_reconciliation(64, &token())
        .expect("inspect orphan + staging");
    assert!(inspection.requires_recovery());
    assert_eq!(
        inspection.plans[0].state,
        QualificationPlanReconciliationState::PublicationOrphan
    );
    assert!(inspection.plans[0].has_publication_orphans);
    assert!(inspection.plans[0].has_orphaned_staging);
    assert_eq!(
        inspection.plans[0].recommended_actions,
        vec![
            QualificationRecoveryAction::CloseoutInterruptedPlan,
            QualificationRecoveryAction::CleanStaging,
        ]
    );

    let request = harness.closeout_request(
        GenerationQualificationPhaseInterruptionReasonV1::EvidenceCompilationFailed,
        2_000_000,
    );
    let closed = harness
        .repository
        .closeout_interrupted_qualification_plan(&request, deadline(), &token())
        .expect("closeout publication orphan");
    assert_eq!(
        closed.disposition,
        QualificationInterruptionCloseoutDisposition::ClosedAsInterrupted
    );
    assert_eq!(
        closed.terminal_status,
        GenerationQualificationOperationTerminalStatusV1::Failed
    );
    assert_eq!(closed.remaining_orphaned_staging_entries, 1);

    let cleanup = harness
        .repository
        .clean_qualification_staging(
            Some(&harness.evidence_root_id),
            &QualificationStagingCleanupTarget::All,
            &token(),
        )
        .expect("clean staging");
    assert_eq!(
        cleanup.disposition,
        QualificationStagingCleanupDisposition::Cleaned
    );
    assert_eq!(cleanup.removed_entries, 1);

    let post = harness
        .repository
        .inspect_qualification_reconciliation(64, &token())
        .expect("inspect after cleanup");
    assert!(!post.requires_recovery());
    assert_eq!(post.staging.status, QualificationStagingStatus::Clean);
}

#[test]
fn unexpected_staging_only_closes_with_deadline_exceeded_and_non_terminal_failed_attempt_closes() {
    let staging_harness = RecoveryHarness::new();
    fs::write(staging_harness.staging_dir().join("only-staging"), b"x").expect("stage");
    let before = staging_harness
        .repository
        .inspect_qualification_plan(staging_harness.plan.qualification_plan_id(), &token())
        .expect("inspect")
        .expect("plan");
    assert_eq!(
        before.state,
        QualificationPlanReconciliationState::UnexpectedStaging
    );
    let deadline_ns = u64::from(
        staging_harness
            .policy
            .limits()
            .maximum_elapsed_milliseconds(),
    ) * 1_000_000;
    let request = staging_harness.closeout_request(
        GenerationQualificationPhaseInterruptionReasonV1::DeadlineExceeded,
        deadline_ns,
    );
    let result = staging_harness
        .repository
        .closeout_interrupted_qualification_plan(&request, deadline(), &token())
        .expect("closeout unexpected staging");
    assert_eq!(
        result.terminal_status,
        GenerationQualificationOperationTerminalStatusV1::DeadlineExceeded
    );

    let failed_harness = RecoveryHarness::new();
    let _failed = failed_harness.record_failed_target_attempt();
    let report = failed_harness
        .repository
        .inspect_qualification_plan(failed_harness.plan.qualification_plan_id(), &token())
        .expect("inspect failed attempt")
        .expect("plan");
    assert_eq!(
        report.state,
        QualificationPlanReconciliationState::TerminalFailed
    );
    assert!(!report.has_terminal_receipt());
    assert!(report.closeout_eligible);
    let request = failed_harness.closeout_request(
        GenerationQualificationPhaseInterruptionReasonV1::CleanupFailed,
        3_000_000,
    );
    let closed = failed_harness
        .repository
        .closeout_interrupted_qualification_plan(&request, deadline(), &token())
        .expect("closeout failed attempt plan");
    assert_eq!(
        closed.disposition,
        QualificationInterruptionCloseoutDisposition::ClosedAsInterrupted
    );
    assert_eq!(
        closed.terminal_status,
        GenerationQualificationOperationTerminalStatusV1::Failed
    );
}

#[test]
fn storage_mismatch_and_ambiguous_commit_fail_closed_without_mutation() {
    let mismatch_harness = RecoveryHarness::new();
    let bundle_id: CandidateGenerationEvidenceBundleId = typed_id("missing bundle");
    mismatch_harness.seed_completed_attempt_without_bundle_dir(&bundle_id);

    let report = mismatch_harness
        .repository
        .inspect_qualification_plan(mismatch_harness.plan.qualification_plan_id(), &token())
        .expect("inspect mismatch")
        .expect("plan");
    assert_eq!(
        report.state,
        QualificationPlanReconciliationState::StorageMismatch
    );
    assert!(!report.closeout_eligible);
    assert_eq!(
        report.recommended_actions,
        vec![QualificationRecoveryAction::InvestigateStorageMismatch]
    );
    let request = mismatch_harness.closeout_request(
        GenerationQualificationPhaseInterruptionReasonV1::Cancelled,
        1_000_000,
    );
    assert!(matches!(
        mismatch_harness
            .repository
            .closeout_interrupted_qualification_plan(&request, deadline(), &token()),
        Err(QualificationInterruptionCloseoutError::StorageMismatch)
    ));
    assert_eq!(
        mismatch_harness.row_count("generation_qualification_operation_receipts"),
        0
    );

    let ambiguous_harness = RecoveryHarness::new();
    let _failed = ambiguous_harness.record_failed_target_attempt();
    let extra_bundle: CandidateGenerationEvidenceBundleId =
        typed_id("extra bundle for failed attempt");
    fs::create_dir_all(ambiguous_harness.bundle_dir(
        ambiguous_harness.attempts[0].planned_attempt_id(),
        &extra_bundle,
    ))
    .expect("create ambiguous bundle");
    let ambiguous_report = ambiguous_harness
        .repository
        .inspect_qualification_plan(ambiguous_harness.plan.qualification_plan_id(), &token())
        .expect("inspect ambiguous")
        .expect("plan");
    assert_eq!(
        ambiguous_report.state,
        QualificationPlanReconciliationState::AmbiguousCommit
    );
    assert!(!ambiguous_report.closeout_eligible);
    let request = ambiguous_harness.closeout_request(
        GenerationQualificationPhaseInterruptionReasonV1::Cancelled,
        1_000_000,
    );
    assert!(matches!(
        ambiguous_harness
            .repository
            .closeout_interrupted_qualification_plan(&request, deadline(), &token()),
        Err(QualificationInterruptionCloseoutError::AmbiguousCommit)
    ));
    assert_eq!(
        ambiguous_harness.row_count("generation_qualification_operation_receipts"),
        0
    );
}

#[test]
fn closeout_rejects_active_lease_unsupported_reason_cancellation_and_deadline() {
    let harness = RecoveryHarness::new();
    let _precursor = harness.checkpoint_target_attempt();

    let lease = CandidateGenerationEvidenceRepository::open_existing(
        &harness.data_dir,
        &harness.evidence_root_id,
    )
    .expect("hold shared evidence lease");
    let request = harness.closeout_request(
        GenerationQualificationPhaseInterruptionReasonV1::Cancelled,
        1_000_000,
    );
    assert!(matches!(
        harness
            .repository
            .closeout_interrupted_qualification_plan(&request, deadline(), &token()),
        Err(QualificationInterruptionCloseoutError::EvidenceRepository(
            CandidateGenerationEvidenceRepositoryError::StorageInUse
        ))
    ));
    assert!(matches!(
        harness.repository.clean_qualification_staging(
            Some(&harness.evidence_root_id),
            &QualificationStagingCleanupTarget::All,
            &token(),
        ),
        Err(ArtifactRepositoryError::GenerationEvidence(
            CandidateGenerationEvidenceRepositoryError::StorageInUse
        ))
    ));
    drop(lease);

    let unsupported = harness.closeout_request(
        GenerationQualificationPhaseInterruptionReasonV1::RequiredObservationMissing,
        1_000_000,
    );
    assert!(matches!(
        harness.repository.closeout_interrupted_qualification_plan(
            &unsupported,
            deadline(),
            &token()
        ),
        Err(QualificationInterruptionCloseoutError::UnsupportedReason)
    ));

    let cancelled = CancellationToken::new();
    cancelled.cancel();
    assert!(matches!(
        harness.repository.closeout_interrupted_qualification_plan(
            &request,
            deadline(),
            &cancelled
        ),
        Err(QualificationInterruptionCloseoutError::Cancelled)
    ));
    assert!(matches!(
        harness.repository.closeout_interrupted_qualification_plan(
            &request,
            Instant::now(),
            &token()
        ),
        Err(QualificationInterruptionCloseoutError::DeadlineExceeded)
    ));

    let missing_plan: GenerationQualificationPlanId = typed_id("missing plan");
    assert!(
        harness
            .repository
            .inspect_qualification_plan(&missing_plan, &token())
            .expect("inspect missing plan")
            .is_none()
    );
}

#[test]
fn closeout_is_idempotent_on_already_terminal_completed_plan() {
    let harness = RecoveryHarness::new();
    let _precursor = harness.checkpoint_target_attempt();
    let request = harness.closeout_request(
        GenerationQualificationPhaseInterruptionReasonV1::Cancelled,
        1_000_000,
    );
    let conn = rusqlite::Connection::open(harness.db_path()).expect("open sqlite");
    conn.execute("PRAGMA foreign_keys = OFF", [])
        .expect("disable fk for completed receipt test");
    let receipt_id = Digest::sha256(b"completed-receipt");
    conn.execute(
        "INSERT INTO generation_qualification_operation_receipts (
            generation_qualification_operation_receipt_id, operation_policy_id,
            request_projection_id, generation_qualification_plan_id, generation_suite_manifest_id,
            target_generation_system_id, baseline_generation_system_id,
            generation_qualification_platform_evidence_id,
            generation_qualification_license_evidence_id,
            generation_attempt_ledger_manifest_id,
            generation_repeatability_evidence_manifest_id,
            generation_resource_evidence_manifest_id,
            generation_human_adjudication_evidence_manifest_id,
            elapsed_nanoseconds, peak_concurrent_attempts,
            terminal_status, finalization_status, canonical_json
        ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13,
            1000000, 1, 'completed', 'passed', X'7B7D'
        )",
        params![
            receipt_id.as_str(),
            harness.policy.operation_policy_id().digest().as_str(),
            harness.projection.request_projection_id().digest().as_str(),
            harness.plan.qualification_plan_id().digest().as_str(),
            harness.fixture.suite.suite_manifest_id().digest().as_str(),
            harness
                .fixture
                .builder
                .generation_system()
                .generation_system_id()
                .digest()
                .as_str(),
            harness
                .fixture
                .baseline_builder
                .generation_system()
                .generation_system_id()
                .digest()
                .as_str(),
            Digest::sha256(b"p").as_str(),
            Digest::sha256(b"l").as_str(),
            Digest::sha256(b"a").as_str(),
            Digest::sha256(b"r").as_str(),
            Digest::sha256(b"res").as_str(),
            Digest::sha256(b"h").as_str(),
        ],
    )
    .expect("seed completed receipt");
    drop(conn);

    let bytes_before = sqlite_bytes(&harness.db_path());
    let completed = harness
        .repository
        .closeout_interrupted_qualification_plan(&request, deadline(), &token())
        .expect("idempotent already completed");
    assert_eq!(
        completed.disposition,
        QualificationInterruptionCloseoutDisposition::AlreadyTerminalCompleted
    );
    assert_eq!(
        completed.terminal_status,
        GenerationQualificationOperationTerminalStatusV1::Completed
    );
    assert_eq!(sqlite_bytes(&harness.db_path()), bytes_before);
}
