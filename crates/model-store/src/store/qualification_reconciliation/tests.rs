use rewrite_model::{
    CandidateGenerationAttemptCleanupDispositionV1, CandidateGenerationAttemptFailureCategoryV1,
    CandidateGenerationAttemptFailurePhaseV1, CandidateGenerationAttemptFailureV1Input,
    CandidateGenerationAttemptRecordV1, GenerationQualificationInterruptedPhaseV1,
    GenerationQualificationOperationFinalizationStatusV1,
    GenerationQualificationOperationReceiptV1Input,
    GenerationQualificationOperationTerminalStatusV1, GenerationQualificationPhaseCheckpointV1,
    GenerationQualificationPhaseInterruptionReasonV1,
    GenerationQualificationPhaseInterruptionRecordV1Input, GenerationQualificationPlanId,
};
use rewrite_types::Digest;
use tempfile::tempdir;

use crate::store::candidate_generation_execution::CandidateGenerationExecutionV1Input;
use crate::store::candidate_generation_execution::tests::support as execution;
use crate::store::generation_qualification_preregistration::tests::support::{
    self as prereg, Fixture,
};
use crate::store::generation_qualification_terminal_evidence::tests::build;
use crate::{
    ArtifactStateStore, CandidateGenerationAttemptAdmissionClassV1,
    CandidateGenerationEvidenceStorageRootId, StoreError,
};

fn storage_root(label: &str) -> CandidateGenerationEvidenceStorageRootId {
    CandidateGenerationEvidenceStorageRootId::new(Digest::sha256(label.as_bytes()).as_str())
        .expect("storage root id")
}

fn failed_attempt(
    fixture: &Fixture,
    precursor: Option<&rewrite_model::CandidateGenerationAttemptPrecursorV1>,
) -> CandidateGenerationAttemptRecordV1 {
    CandidateGenerationAttemptRecordV1::failed(
        &fixture.attempts[0],
        precursor,
        CandidateGenerationAttemptFailureV1Input {
            failure_phase: CandidateGenerationAttemptFailurePhaseV1::Launch,
            failure_category: CandidateGenerationAttemptFailureCategoryV1::LaunchFailed,
            traffic_observed: false,
            output_observed: false,
            cleanup_disposition: CandidateGenerationAttemptCleanupDispositionV1::Succeeded,
        },
    )
    .expect("failed attempt")
}

#[test]
fn empty_store_and_limit_checks_are_bounded_and_read_only() {
    let dir = tempdir().expect("tempdir");
    let store = ArtifactStateStore::open(&dir.path().join("empty.db")).expect("open store");
    assert!(matches!(
        store.list_qualification_plan_reconciliation_v1(None, 0),
        Err(StoreError::InvalidLimit)
    ));
    assert_eq!(
        store
            .list_qualification_plan_reconciliation_v1(None, 16)
            .expect("empty list"),
        Vec::new()
    );
    let missing_plan: GenerationQualificationPlanId = serde_json::from_value(
        serde_json::Value::String(Digest::sha256(b"missing-plan").as_str().to_owned()),
    )
    .expect("plan id");
    assert_eq!(
        store
            .inspect_qualification_plan_reconciliation_v1(&missing_plan, None)
            .expect("missing plan"),
        None
    );
}

#[test]
fn pristine_checkpoint_only_and_failed_states_are_classified_without_mutation() {
    let dir = tempdir().expect("tempdir");
    let fixture = prereg::fixture();
    let mut store = execution::prepared_store(&dir.path().join("reconcile.db"), &fixture);
    let plan_id = fixture.plan.qualification_plan_id();

    let pristine = store
        .list_qualification_plan_reconciliation_v1(None, 8)
        .expect("list pristine");
    assert_eq!(pristine.len(), 1);
    assert_eq!(&pristine[0].plan_id, plan_id);
    assert_eq!(
        pristine[0].operation_policy_id.as_ref(),
        Some(fixture.policy.operation_policy_id())
    );
    assert!(!pristine[0].attempts_corrupt);
    assert!(!pristine[0].terminal_receipt_corrupt);
    assert!(pristine[0].terminal_receipt.is_none());
    assert!(
        pristine[0]
            .attempts
            .iter()
            .all(|a| a.class() == CandidateGenerationAttemptAdmissionClassV1::NotStarted)
    );

    let completed_fixture = execution::completed(&fixture);
    execution::checkpoint_precursor(&mut store, &fixture, &completed_fixture.precursor);

    let checkpoint = store
        .inspect_qualification_plan_reconciliation_v1(plan_id, None)
        .expect("inspect checkpoint")
        .expect("plan present");
    assert_eq!(
        checkpoint.attempts[0].class(),
        CandidateGenerationAttemptAdmissionClassV1::CheckpointOnly
    );
    assert!(checkpoint.terminal_receipt.is_none());

    let failed = failed_attempt(&fixture, Some(&completed_fixture.precursor));
    store
        .transact_candidate_generation_execution_v1(
            CandidateGenerationExecutionV1Input::Failed {
                preregistration: execution::read_input(&fixture),
                precursor: Some(&completed_fixture.precursor),
                attempt: &failed,
            },
            || Ok::<_, ()>(()),
            |_| Ok::<_, ()>(()),
        )
        .expect("persist failed attempt");

    let failed_summary = store
        .inspect_qualification_plan_reconciliation_v1(plan_id, None)
        .expect("inspect failed")
        .expect("plan present");
    assert_eq!(
        failed_summary.attempts[0].class(),
        CandidateGenerationAttemptAdmissionClassV1::TerminalFailed
    );
    assert!(failed_summary.terminal_receipt.is_none());
}

#[test]
fn terminal_interrupted_receipt_and_completed_storage_root_checks_match() {
    let dir = tempdir().expect("tempdir");
    let fixture = prereg::fixture();
    let mut store = execution::prepared_store(&dir.path().join("terminal.db"), &fixture);
    let plan_id = fixture.plan.qualification_plan_id();

    let completed_fixture = execution::completed(&fixture);
    execution::checkpoint_precursor(&mut store, &fixture, &completed_fixture.precursor);
    let failed = failed_attempt(&fixture, Some(&completed_fixture.precursor));
    store
        .transact_candidate_generation_execution_v1(
            CandidateGenerationExecutionV1Input::Failed {
                preregistration: execution::read_input(&fixture),
                precursor: Some(&completed_fixture.precursor),
                attempt: &failed,
            },
            || Ok::<_, ()>(()),
            |_| Ok::<_, ()>(()),
        )
        .expect("persist failed attempt");

    let interruption_input = GenerationQualificationPhaseInterruptionRecordV1Input {
        phase: GenerationQualificationInterruptedPhaseV1::AttemptLedger,
        checkpoint: GenerationQualificationPhaseCheckpointV1::EvidenceAcquisition,
        planned_attempt_id: Some(fixture.attempts[0].planned_attempt_id().clone()),
        reason: GenerationQualificationPhaseInterruptionReasonV1::Cancelled,
    };
    let cohort = build::cohort(
        &fixture,
        build::CohortSpec {
            attempts: std::slice::from_ref(&failed),
            managed: &[],
            include_failed_result: false,
            receipt_input: GenerationQualificationOperationReceiptV1Input {
                elapsed_nanoseconds: 1_000_000,
                peak_concurrent_attempts: 1,
                terminal_status: GenerationQualificationOperationTerminalStatusV1::Cancelled,
                finalization_status: GenerationQualificationOperationFinalizationStatusV1::Failed,
            },
            interruption_input: Some(&interruption_input),
        },
    );
    store
        .transact_generation_qualification_terminal_evidence_v1(cohort.input(&fixture), || {
            Ok::<_, ()>(())
        })
        .expect("persist terminal interrupted cohort");

    let summary = store
        .inspect_qualification_plan_reconciliation_v1(plan_id, Some(&storage_root("any")))
        .expect("inspect interrupted")
        .expect("plan present");
    assert!(!summary.terminal_receipt_corrupt);
    let receipt = summary.terminal_receipt.expect("terminal receipt present");
    assert_eq!(
        receipt.terminal_status,
        GenerationQualificationOperationTerminalStatusV1::Cancelled
    );
    assert_eq!(
        receipt.finalization_status,
        GenerationQualificationOperationFinalizationStatusV1::Failed
    );
    assert_eq!(
        receipt.interruption_phase,
        Some(GenerationQualificationInterruptedPhaseV1::AttemptLedger)
    );
    assert_eq!(
        receipt.interruption_checkpoint,
        Some(GenerationQualificationPhaseCheckpointV1::EvidenceAcquisition)
    );
    assert_eq!(
        receipt.interruption_reason,
        Some(GenerationQualificationPhaseInterruptionReasonV1::Cancelled)
    );
    assert!(receipt.phase_interruption_record_id.is_some());
    assert!(!summary.has_qualification_record);
}

#[test]
fn completed_attempt_distinguishes_matching_missing_and_foreign_roots() {
    let dir = tempdir().expect("tempdir");
    let fixture = prereg::fixture();
    let mut store = execution::prepared_store(&dir.path().join("completed.db"), &fixture);
    let plan_id = fixture.plan.qualification_plan_id();
    let completed = execution::completed(&fixture);
    execution::checkpoint_precursor(&mut store, &fixture, &completed.precursor);
    store
        .transact_candidate_generation_execution_v1(
            execution::completed_input(&fixture, &completed),
            || Ok::<_, ()>(()),
            |_| Ok::<_, ()>(()),
        )
        .expect("persist completed execution");

    let matching_root_hex: String = store
        .connection()
        .query_row(
            "SELECT storage_root_id FROM generation_evidence_bundle_storage LIMIT 1",
            [],
            |row| row.get(0),
        )
        .expect("stored root id");
    let matching_root =
        CandidateGenerationEvidenceStorageRootId::new(matching_root_hex).expect("root id");
    let matched = store
        .inspect_qualification_plan_reconciliation_v1(plan_id, Some(&matching_root))
        .expect("matching root")
        .expect("plan present");
    assert_eq!(
        matched.attempts[0].class(),
        CandidateGenerationAttemptAdmissionClassV1::TerminalCompleted
    );
    assert_eq!(
        matched.attempts[0].evidence_bundle_id(),
        Some(completed.receipt.bundle_id())
    );

    let foreign = store
        .inspect_qualification_plan_reconciliation_v1(plan_id, Some(&storage_root("foreign-root")))
        .expect("foreign root")
        .expect("plan present");
    assert_eq!(
        foreign.attempts[0].class(),
        CandidateGenerationAttemptAdmissionClassV1::Ambiguous
    );

    let without_root = store
        .inspect_qualification_plan_reconciliation_v1(plan_id, None)
        .expect("without root")
        .expect("plan present");
    assert_eq!(
        without_root.attempts[0].class(),
        CandidateGenerationAttemptAdmissionClassV1::TerminalCompleted
    );
}
