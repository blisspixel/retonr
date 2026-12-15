use std::time::Instant;

use rewrite_model::{
    GenerationHumanAdjudicationEvidenceManifestV1,
    GenerationHumanAdjudicationEvidenceManifestV1Relations,
    GenerationQualificationInterruptedPhaseV1,
    GenerationQualificationOperationFinalizationStatusV1, GenerationQualificationOperationPolicyV1,
    GenerationQualificationOperationPolicyV1Relations,
    GenerationQualificationOperationReceiptV1Input,
    GenerationQualificationOperationReceiptV1Relations,
    GenerationQualificationOperationTerminalStatusV1, GenerationQualificationPhaseCheckpointV1,
    GenerationQualificationPhaseInterruptionReasonV1,
    GenerationQualificationPhaseInterruptionRecordV1Input, GenerationQualificationPhaseScopeV1,
    GenerationQualificationPhaseStatusV1, GenerationQualificationTerminalInterruptionPlan,
    GenerationQualificationTerminalSetPlan, GenerationRepeatabilityEvidenceManifestV1,
    GenerationRepeatabilityEvidenceManifestV1Relations, GenerationResourceEvidenceManifestV1,
    GenerationResourceEvidenceManifestV1Relations, PlannedCandidateAttemptId,
    PlannedGenerationQualificationTerminalSet,
};
use rewrite_model_store::{
    ArtifactStateStore, CandidateGenerationAttemptAdmissionClassV1,
    GenerationQualificationTerminalEvidenceV1Input,
    GenerationQualificationTerminalEvidenceV1TransactionError, QualificationPlanStoreSummaryV1,
};
use rewrite_types::CancellationToken;

use crate::{
    ArtifactRepositoryError, QualificationPlanReconciliationReport, QualificationStagingInspection,
};

use super::{
    QualificationInterruptionCloseoutDisposition, QualificationInterruptionCloseoutError,
    QualificationInterruptionCloseoutRequest, QualificationInterruptionCloseoutResult,
    check_closeout_gate,
};

pub(super) fn persist_noncompleted_closure(
    store: &mut ArtifactStateStore,
    summary: &QualificationPlanStoreSummaryV1,
    report: &QualificationPlanReconciliationReport,
    staging: &QualificationStagingInspection,
    request: &QualificationInterruptionCloseoutRequest<'_>,
    deadline: Instant,
    cancellation: &CancellationToken,
) -> Result<QualificationInterruptionCloseoutResult, QualificationInterruptionCloseoutError> {
    let terminal_status = recovery_terminal_status(request.reason)?;
    let preregistration = store
        .generation_qualification_preregistration(request.preregistration)
        .map_err(ArtifactRepositoryError::State)?
        .ok_or(QualificationInterruptionCloseoutError::PreregistrationMissing)?;
    let attempt_ledger_manifest = store
        .rederive_attempt_ledger_manifest_v1(
            request.preregistration,
            request.managed_evidence_inputs,
        )
        .map_err(ArtifactRepositoryError::State)?;

    let policy = preregistration.operation_policy();
    let projection = preregistration.request_projection();
    let policy_relations = request.preregistration.operation_policy_relations;
    let (repeatability_manifest, resource_manifest, human_manifest) =
        build_skipped_phase_manifests(policy, policy_relations)?;

    let (phase, checkpoint, planned_attempt_id, peak_concurrent_attempts, finalization_status) =
        derive_interruption_coordinates(
            attempt_ledger_manifest.status(),
            request.reason,
            summary,
            policy_relations.plan.planned_attempt_ids(),
        )?;

    let receipt_input = GenerationQualificationOperationReceiptV1Input {
        elapsed_nanoseconds: request.elapsed_nanoseconds,
        peak_concurrent_attempts,
        terminal_status,
        finalization_status,
    };
    let interruption_input = GenerationQualificationPhaseInterruptionRecordV1Input {
        phase,
        checkpoint,
        planned_attempt_id,
        reason: request.reason,
    };
    let planned_set =
        PlannedGenerationQualificationTerminalSet::plan(GenerationQualificationTerminalSetPlan {
            receipt_relations: GenerationQualificationOperationReceiptV1Relations {
                operation_policy: policy,
                request_projection: projection,
                platform_evidence: request.platform_evidence,
                license_evidence: request.license_evidence,
                attempt_ledger_manifest: &attempt_ledger_manifest,
                repeatability_manifest: &repeatability_manifest,
                resource_manifest: &resource_manifest,
                human_adjudication_manifest: &human_manifest,
            },
            receipt_input,
            interruption: Some(GenerationQualificationTerminalInterruptionPlan {
                operation_policy_relations: policy_relations,
                operation_policy_input: request.preregistration.operation_policy_input,
                input: interruption_input.clone(),
            }),
        })?;
    let (receipt, interruption) = planned_set.into_parts();
    let interruption = interruption.ok_or(QualificationInterruptionCloseoutError::Corrupt)?;

    let store_input = GenerationQualificationTerminalEvidenceV1Input {
        preregistration: request.preregistration,
        platform_evidence: request.platform_evidence,
        platform_input: request.platform_input,
        license_evidence: request.license_evidence,
        license_input: request.license_input,
        model_package_foundation_id: request.model_package_foundation_id,
        model_license_control_id: request.model_license_control_id,
        managed_evidence_inputs: request.managed_evidence_inputs,
        attempt_ledger_manifest: &attempt_ledger_manifest,
        repeatability_results: &[],
        repeatability_manifest: &repeatability_manifest,
        resource_manifest: &resource_manifest,
        resource_evidence_record_digests: &[],
        human_manifest: &human_manifest,
        human_evidence_record_digests: &[],
        receipt: &receipt,
        receipt_input,
        phase_interruption: Some(&interruption),
        phase_interruption_input: Some(&interruption_input),
    };
    store
        .transact_generation_qualification_terminal_evidence_v1(store_input, || {
            check_closeout_gate(deadline, cancellation)
        })
        .map_err(|error| match error {
            GenerationQualificationTerminalEvidenceV1TransactionError::Gate(gate_error) => {
                gate_error
            }
            GenerationQualificationTerminalEvidenceV1TransactionError::Store(store_error) => {
                QualificationInterruptionCloseoutError::Repository(ArtifactRepositoryError::State(
                    store_error,
                ))
            }
        })?;

    Ok(QualificationInterruptionCloseoutResult {
        plan_id: summary.plan_id.clone(),
        disposition: QualificationInterruptionCloseoutDisposition::ClosedAsInterrupted,
        observed_state: report.state,
        operation_receipt_id: receipt.operation_receipt_id().clone(),
        phase_interruption_record_id: Some(interruption.phase_interruption_record_id().clone()),
        terminal_status: receipt.terminal_status(),
        remaining_orphaned_staging_entries: staging.orphaned_entry_count,
    })
}

fn build_skipped_phase_manifests(
    policy: &GenerationQualificationOperationPolicyV1,
    policy_relations: GenerationQualificationOperationPolicyV1Relations<'_>,
) -> Result<
    (
        GenerationRepeatabilityEvidenceManifestV1,
        GenerationResourceEvidenceManifestV1,
        GenerationHumanAdjudicationEvidenceManifestV1,
    ),
    QualificationInterruptionCloseoutError,
> {
    let scope = GenerationQualificationPhaseScopeV1 {
        generation_system: policy_relations.target_system.generation_system,
        qualification_plan: policy_relations.plan,
        suite: policy_relations.suite,
    };
    let repeatability_manifest = GenerationRepeatabilityEvidenceManifestV1::new(
        GenerationRepeatabilityEvidenceManifestV1Relations {
            scope,
            phase_policy_digest: policy.repeatability_policy_digest(),
            planned_attempts: policy_relations.planned_attempts,
            preregistered_repetitions: policy_relations.repetitions,
            results: &[],
            status: GenerationQualificationPhaseStatusV1::Skipped,
        },
    )?;
    let resource_manifest =
        GenerationResourceEvidenceManifestV1::new(GenerationResourceEvidenceManifestV1Relations {
            scope,
            phase_policy_digest: policy.resource_policy_digest(),
            evidence_record_digests: &[],
            status: GenerationQualificationPhaseStatusV1::Skipped,
        })?;
    let human_manifest = GenerationHumanAdjudicationEvidenceManifestV1::new(
        GenerationHumanAdjudicationEvidenceManifestV1Relations {
            scope,
            phase_policy_digest: policy.human_adjudication_policy_digest(),
            evidence_record_digests: &[],
            status: GenerationQualificationPhaseStatusV1::Skipped,
        },
    )?;
    Ok((repeatability_manifest, resource_manifest, human_manifest))
}

const fn recovery_terminal_status(
    reason: GenerationQualificationPhaseInterruptionReasonV1,
) -> Result<GenerationQualificationOperationTerminalStatusV1, QualificationInterruptionCloseoutError>
{
    use GenerationQualificationOperationTerminalStatusV1 as Status;
    use GenerationQualificationPhaseInterruptionReasonV1 as Reason;
    match reason {
        Reason::Cancelled => Ok(Status::Cancelled),
        Reason::DeadlineExceeded => Ok(Status::DeadlineExceeded),
        Reason::AuthorityDrift | Reason::EvidenceCompilationFailed | Reason::CleanupFailed => {
            Ok(Status::Failed)
        }
        Reason::RequiredObservationMissing
        | Reason::RequiredObservationInvalid
        | Reason::MeasurementOverflow => {
            Err(QualificationInterruptionCloseoutError::UnsupportedReason)
        }
    }
}

fn derive_interruption_coordinates(
    ledger_status: GenerationQualificationPhaseStatusV1,
    reason: GenerationQualificationPhaseInterruptionReasonV1,
    summary: &QualificationPlanStoreSummaryV1,
    planned_attempt_ids: &[PlannedCandidateAttemptId],
) -> Result<
    (
        GenerationQualificationInterruptedPhaseV1,
        GenerationQualificationPhaseCheckpointV1,
        Option<PlannedCandidateAttemptId>,
        u32,
        GenerationQualificationOperationFinalizationStatusV1,
    ),
    QualificationInterruptionCloseoutError,
> {
    use GenerationQualificationInterruptedPhaseV1 as Phase;
    use GenerationQualificationOperationFinalizationStatusV1 as Finalization;
    use GenerationQualificationPhaseCheckpointV1 as Checkpoint;
    use GenerationQualificationPhaseInterruptionReasonV1 as Reason;
    use GenerationQualificationPhaseStatusV1 as PhaseStatus;

    match ledger_status {
        PhaseStatus::Skipped => {
            let attempt_id = select_interrupted_attempt_id(summary, planned_attempt_ids)?;
            let checkpoint = attempt_ledger_checkpoint(reason)?;
            let (peak, finalization) = if checkpoint == Checkpoint::MandatoryFinalization {
                (1, Finalization::Failed)
            } else {
                (0, Finalization::NotRequired)
            };
            Ok((
                Phase::AttemptLedger,
                checkpoint,
                Some(attempt_id),
                peak,
                finalization,
            ))
        }
        PhaseStatus::Failed => {
            let attempt_id = select_interrupted_attempt_id(summary, planned_attempt_ids)?;
            let checkpoint = attempt_ledger_checkpoint(reason)?;
            Ok((
                Phase::AttemptLedger,
                checkpoint,
                Some(attempt_id),
                1,
                Finalization::Failed,
            ))
        }
        PhaseStatus::Passed => {
            let checkpoint = match reason {
                Reason::EvidenceCompilationFailed => Checkpoint::ManifestCompilation,
                Reason::CleanupFailed => Checkpoint::MandatoryFinalization,
                Reason::Cancelled | Reason::DeadlineExceeded | Reason::AuthorityDrift => {
                    Checkpoint::BeforePhase
                }
                Reason::RequiredObservationMissing
                | Reason::RequiredObservationInvalid
                | Reason::MeasurementOverflow => {
                    return Err(QualificationInterruptionCloseoutError::UnsupportedReason);
                }
            };
            Ok((
                Phase::Repeatability,
                checkpoint,
                None,
                1,
                Finalization::Failed,
            ))
        }
    }
}

const fn attempt_ledger_checkpoint(
    reason: GenerationQualificationPhaseInterruptionReasonV1,
) -> Result<GenerationQualificationPhaseCheckpointV1, QualificationInterruptionCloseoutError> {
    use GenerationQualificationPhaseCheckpointV1 as Checkpoint;
    use GenerationQualificationPhaseInterruptionReasonV1 as Reason;
    match reason {
        Reason::EvidenceCompilationFailed => Ok(Checkpoint::EvidenceCompilation),
        Reason::CleanupFailed => Ok(Checkpoint::MandatoryFinalization),
        Reason::Cancelled | Reason::DeadlineExceeded | Reason::AuthorityDrift => {
            Ok(Checkpoint::EvidenceAcquisition)
        }
        Reason::RequiredObservationMissing
        | Reason::RequiredObservationInvalid
        | Reason::MeasurementOverflow => {
            Err(QualificationInterruptionCloseoutError::UnsupportedReason)
        }
    }
}

fn select_interrupted_attempt_id(
    summary: &QualificationPlanStoreSummaryV1,
    planned_attempt_ids: &[PlannedCandidateAttemptId],
) -> Result<PlannedCandidateAttemptId, QualificationInterruptionCloseoutError> {
    if let Some(attempt) = summary.attempts.iter().find(|attempt| {
        matches!(
            attempt.class(),
            CandidateGenerationAttemptAdmissionClassV1::CheckpointOnly
                | CandidateGenerationAttemptAdmissionClassV1::TerminalFailed
                | CandidateGenerationAttemptAdmissionClassV1::NotStarted
        )
    }) {
        return Ok(attempt.planned_attempt_id().clone());
    }
    planned_attempt_ids
        .first()
        .cloned()
        .ok_or(QualificationInterruptionCloseoutError::Corrupt)
}
