use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

use rewrite_app::{
    CandidateGenerationEvidenceRepository, GenerationQualificationLicenseAssessmentCompiler,
    QualificationInterruptionCloseoutDisposition, QualificationInterruptionCloseoutError,
    QualificationInterruptionCloseoutRequest, QualificationPlanReconciliationState,
    QualificationRecoveryAction, QualificationStagingCleanupDisposition,
    QualificationStagingCleanupTarget, QualificationStagingStatus,
    SyntheticGenerationQualificationScenario, with_synthetic_generation_qualification_fixture,
};
use rewrite_model::{
    GenerationQualificationOperationTerminalStatusV1,
    GenerationQualificationPhaseInterruptionReasonV1, GenerationQualificationPlanId,
};
use rewrite_model_store::{
    CandidateGenerationEvidenceStorageRootId, GenerationQualificationPreregistrationReadInput,
};
use rewrite_types::CancellationToken;
use tempfile::tempdir;

use super::{
    QualificationRecoveryStagingPolicy, clean_qualification_staging, inspect_qualification_plan,
    inspect_qualification_reconciliation, recover_interrupted_qualification_plan,
};
use crate::{
    GenerationQualificationOperationDraft, GenerationQualificationPreregistrationRepository,
    PreparedGenerationQualificationOperation,
};

fn assert_bounded_recovery_cycle(
    directory: &Path,
    staging_file: &Path,
    root_id: &CandidateGenerationEvidenceStorageRootId,
    prepared: &mut PreparedGenerationQualificationOperation,
    cancellation: &CancellationToken,
) {
    prepared
        .with_validated_view(cancellation, |view| {
            let request = QualificationInterruptionCloseoutRequest {
                preregistration: GenerationQualificationPreregistrationReadInput {
                    operation_policy_id: view.operation_policy.operation_policy_id(),
                    request_projection_id: view.request_projection.request_projection_id(),
                    operation_policy_relations: view.operation_policy_relations,
                    operation_policy_input: view.operation_policy_input,
                    request_projection_entry_inputs: view.request_projection_entry_inputs,
                },
                platform_evidence: view.platform_evidence,
                platform_input: view.platform_evidence_input,
                license_evidence: view.license_evidence,
                license_input: view.license_evidence_input,
                model_package_foundation_id: view
                    .license_evidence_relations
                    .model_package_foundation_id,
                model_license_control_id: view.license_evidence_relations.model_license_control_id,
                managed_evidence_inputs: &[],
                reason: GenerationQualificationPhaseInterruptionReasonV1::Cancelled,
                elapsed_nanoseconds: 1_000_000,
            };
            let deadline = Instant::now() + Duration::from_secs(30);

            let first = recover_interrupted_qualification_plan(
                directory,
                &request,
                &QualificationRecoveryStagingPolicy::PreserveStaging,
                deadline,
                cancellation,
            )
            .expect("bounded recovery closeout");
            assert_eq!(
                first.closeout.disposition,
                QualificationInterruptionCloseoutDisposition::ClosedAsInterrupted
            );
            assert_eq!(
                first.closeout.terminal_status,
                GenerationQualificationOperationTerminalStatusV1::Cancelled
            );
            assert_eq!(first.closeout.remaining_orphaned_staging_entries, 1);
            assert!(first.staging_cleanup.is_none());
            assert!(staging_file.exists());

            let second = recover_interrupted_qualification_plan(
                directory,
                &request,
                &QualificationRecoveryStagingPolicy::CleanStaleStaging {
                    expected_root_id: Some(root_id.clone()),
                    target: QualificationStagingCleanupTarget::All,
                },
                deadline,
                cancellation,
            )
            .expect("idempotent recovery with cleanup");
            assert_eq!(
                second.closeout.disposition,
                QualificationInterruptionCloseoutDisposition::AlreadyTerminalInterrupted
            );
            assert_eq!(
                second.closeout.operation_receipt_id,
                first.closeout.operation_receipt_id
            );
            let cleanup = second.staging_cleanup.expect("staging cleanup receipt");
            assert_eq!(
                cleanup.disposition,
                QualificationStagingCleanupDisposition::Cleaned
            );
            assert_eq!(cleanup.removed_entries, 1);
            assert!(!staging_file.exists());

            let clean_again = clean_qualification_staging(
                directory,
                Some(root_id),
                &QualificationStagingCleanupTarget::All,
                cancellation,
            )
            .expect("idempotent standalone staging cleanup");
            assert_eq!(
                clean_again.disposition,
                QualificationStagingCleanupDisposition::AlreadyClean
            );

            Ok::<_, QualificationInterruptionCloseoutError>(())
        })
        .expect("recovery callback succeeds");
}

fn assert_interrupted_staging_before_recovery(
    directory: &Path,
    plan_id: &GenerationQualificationPlanId,
    cancellation: &CancellationToken,
) -> std::path::PathBuf {
    let initial = inspect_qualification_reconciliation(directory, 64, cancellation)
        .expect("inspect pristine");
    assert!(!initial.requires_recovery());
    assert_eq!(
        initial.plans[0].state,
        QualificationPlanReconciliationState::Pristine
    );

    let staging_file = directory
        .join("generation-evidence")
        .join(".staging")
        .join("interrupted-stage.tmp");
    fs::write(&staging_file, b"partial-stage").expect("write stale staging entry");

    let before_recovery = inspect_qualification_plan(directory, plan_id, cancellation)
        .expect("inspect interrupted plan")
        .expect("plan present");
    assert_eq!(
        before_recovery.state,
        QualificationPlanReconciliationState::UnexpectedStaging
    );
    assert!(before_recovery.closeout_eligible);
    assert_eq!(
        before_recovery.recommended_actions,
        vec![
            QualificationRecoveryAction::CloseoutInterruptedPlan,
            QualificationRecoveryAction::CleanStaging,
        ]
    );
    staging_file
}

#[test]
fn eval_bounded_recovery_closes_interrupted_plan_cleans_staging_and_is_idempotent() {
    with_synthetic_generation_qualification_fixture(
        SyntheticGenerationQualificationScenario::TrafficEligible,
        |input, platform_owners, license_proof, license_policy, production_policy| {
            let cancellation = CancellationToken::new();
            let draft = GenerationQualificationOperationDraft::begin(
                input.operation_policy_relations,
                input.operation_policy_input,
                &cancellation,
            )
            .expect("draft");
            let projected = draft
                .project(input.case_authorities, &cancellation)
                .expect("projection");
            let platform = platform_owners
                .assess(projected.platform_portable_relations(), &cancellation)
                .expect("platform assessment");
            let assessment_input = projected.license_assessment_input(
                &license_policy,
                license_proof.control(),
                license_proof.selected_lease(),
                &production_policy,
            );
            let license = GenerationQualificationLicenseAssessmentCompiler::compile(
                &assessment_input,
                &cancellation,
            )
            .expect("license assessment");

            let directory = tempdir().expect("temporary repository directory");
            fs::write(directory.path().join(".artifact-repository.lock"), b"")
                .expect("create repository lock");
            let mut prereg_repo = GenerationQualificationPreregistrationRepository::open(
                &directory.path().join("artifact-state.sqlite3"),
            )
            .expect("durable repository");
            let mut prepared = projected
                .finish(
                    &mut prereg_repo,
                    input.foundation,
                    platform,
                    license,
                    license_policy,
                    production_policy,
                    &cancellation,
                )
                .expect("prepared operation");
            drop(prereg_repo);

            let evidence = CandidateGenerationEvidenceRepository::initialize(directory.path())
                .expect("initialize evidence root");
            let root_id = evidence.root_id().clone();
            drop(evidence);

            let plan_id = prepared
                .plan_foundation()
                .plan()
                .qualification_plan_id()
                .clone();
            let staging_file = assert_interrupted_staging_before_recovery(
                directory.path(),
                &plan_id,
                &cancellation,
            );

            assert_bounded_recovery_cycle(
                directory.path(),
                &staging_file,
                &root_id,
                &mut prepared,
                &cancellation,
            );

            let final_inspection =
                inspect_qualification_reconciliation(directory.path(), 64, &cancellation)
                    .expect("final inspection");
            assert!(!final_inspection.requires_recovery());
            assert_eq!(
                final_inspection.staging.status,
                QualificationStagingStatus::Clean
            );
            assert_eq!(
                final_inspection.plans[0].state,
                QualificationPlanReconciliationState::TerminalFailed
            );
            assert!(final_inspection.plans[0].has_terminal_receipt());
        },
    );
}
