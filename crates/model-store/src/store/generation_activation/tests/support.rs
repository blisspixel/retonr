use rewrite_model::{
    ActiveGenerationBindingV1, ActiveGenerationBindingV1Relations, GenerationActivationDecisionV1,
    GenerationActivationDecisionV1Relations, GenerationAttemptLedgerManifestV1,
    GenerationAttemptLedgerManifestV1Relations, GenerationHumanAdjudicationEvidenceManifestV1,
    GenerationHumanAdjudicationEvidenceManifestV1Relations,
    GenerationQualificationLicenseDecisionV1, GenerationQualificationLicenseEvidenceV1,
    GenerationQualificationLicenseEvidenceV1Input,
    GenerationQualificationLicenseEvidenceV1Relations, GenerationQualificationLicenseReasonV1,
    GenerationQualificationOperationFinalizationStatusV1,
    GenerationQualificationOperationReceiptV1, GenerationQualificationOperationReceiptV1Input,
    GenerationQualificationOperationReceiptV1Relations,
    GenerationQualificationOperationTerminalStatusV1, GenerationQualificationPhaseScopeV1,
    GenerationQualificationPhaseStatusV1, GenerationQualificationPlatformEvidenceV1,
    GenerationQualificationPlatformEvidenceV1Input,
    GenerationQualificationPlatformEvidenceV1Relations, GenerationQualificationPlatformReasonV1,
    GenerationQualificationPlatformStatusV1, GenerationQualificationRecordV1,
    GenerationQualificationRecordV1Relations, GenerationQualificationRequestProjectionV1Relations,
    GenerationQualificationStatusV1, GenerationRepeatabilityEvidenceManifestV1,
    GenerationRepeatabilityEvidenceManifestV1Relations, GenerationRepeatabilityResultRecordV1,
    GenerationRepeatabilityResultRecordV1Relations, GenerationRepeatabilityTerminalStageV1,
    GenerationResourceEvidenceManifestV1, GenerationResourceEvidenceManifestV1Relations,
    ModelLicenseControlId, ModelPackageFoundationId,
};
use rewrite_types::Digest;
use rusqlite::params;

use crate::ArtifactStateStore;
use crate::store::candidate_generation_execution::tests::support as execution;
use crate::store::candidate_judge_execution::tests::support as judge_support;

pub(super) struct QualifiedSession {
    pub(super) judge: judge_support::Session,
    pub(super) record: GenerationQualificationRecordV1,
}

impl QualifiedSession {
    pub(super) fn store(&self) -> &ArtifactStateStore {
        &self.judge.store
    }

    pub(super) fn store_mut(&mut self) -> &mut ArtifactStateStore {
        &mut self.judge.store
    }
}

struct PassedPhases {
    attempts: [rewrite_model::CandidateGenerationAttemptRecordV1; 1],
    ledger: GenerationAttemptLedgerManifestV1,
    evidence_digest: Digest,
    results: [GenerationRepeatabilityResultRecordV1; 1],
    repeatability: GenerationRepeatabilityEvidenceManifestV1,
    resource_digests: [Digest; 1],
    resource: GenerationResourceEvidenceManifestV1,
    human_digests: [Digest; 1],
    human: GenerationHumanAdjudicationEvidenceManifestV1,
}

fn build_passed_phases(judge: &judge_support::Session) -> PassedPhases {
    let fixture = &judge.cohort.fixture;
    let completed = execution::completed_at(fixture, 0);
    let scope = GenerationQualificationPhaseScopeV1 {
        generation_system: &fixture.systems[0],
        qualification_plan: &fixture.plan,
        suite: &fixture.suite,
    };
    let attempts = [completed.attempt];
    let ledger_relations = GenerationAttemptLedgerManifestV1Relations {
        scope,
        phase_policy_digest: fixture.policy.attempt_ledger_policy_digest(),
        planned_attempts: &fixture.attempts,
        attempt_records: &attempts,
        status: GenerationQualificationPhaseStatusV1::Passed,
    };
    let ledger = GenerationAttemptLedgerManifestV1::new(ledger_relations).expect("passed ledger");
    let evidence_digest = Digest::sha256(b"passed repeatability evidence");
    let repeatability_result = GenerationRepeatabilityResultRecordV1::new(
        GenerationRepeatabilityResultRecordV1Relations {
            scope,
            repetition: &fixture.repetitions[0],
            attempt_ledger: &ledger,
            attempt_ledger_relations: ledger_relations,
            terminal_stage: GenerationRepeatabilityTerminalStageV1::Passed,
            candidate_receipt_set: Some(&judge.cohort.receipt_a),
            deterministic_evaluation: Some(&judge.cohort.deterministic),
            candidate_judge_join: Some(&judge.cohort.join),
            terminal_evidence_digest: &evidence_digest,
        },
    )
    .expect("passed repeatability result");
    let results = [repeatability_result];
    let repeatability = GenerationRepeatabilityEvidenceManifestV1::new(
        GenerationRepeatabilityEvidenceManifestV1Relations {
            scope,
            phase_policy_digest: fixture.policy.repeatability_policy_digest(),
            planned_attempts: &fixture.attempts,
            preregistered_repetitions: &fixture.repetitions,
            results: &results,
            status: GenerationQualificationPhaseStatusV1::Passed,
        },
    )
    .expect("passed repeatability manifest");
    let resource_digests = [Digest::sha256(b"passed resource evidence")];
    let resource =
        GenerationResourceEvidenceManifestV1::new(GenerationResourceEvidenceManifestV1Relations {
            scope,
            phase_policy_digest: fixture.policy.resource_policy_digest(),
            evidence_record_digests: &resource_digests,
            status: GenerationQualificationPhaseStatusV1::Passed,
        })
        .expect("passed resource manifest");
    let human_digests = [Digest::sha256(b"passed human adjudication evidence")];
    let human = GenerationHumanAdjudicationEvidenceManifestV1::new(
        GenerationHumanAdjudicationEvidenceManifestV1Relations {
            scope,
            phase_policy_digest: fixture.policy.human_adjudication_policy_digest(),
            evidence_record_digests: &human_digests,
            status: GenerationQualificationPhaseStatusV1::Passed,
        },
    )
    .expect("passed human manifest");
    PassedPhases {
        attempts,
        ledger,
        evidence_digest,
        results,
        repeatability,
        resource_digests,
        resource,
        human_digests,
        human,
    }
}

struct PlatformLicenseBundle {
    platform_input: GenerationQualificationPlatformEvidenceV1Input,
    platform: GenerationQualificationPlatformEvidenceV1,
    foundation_id: ModelPackageFoundationId,
    control_id: ModelLicenseControlId,
    license_input: GenerationQualificationLicenseEvidenceV1Input,
    license: GenerationQualificationLicenseEvidenceV1,
}

fn build_platform_license(
    fixture: &crate::store::generation_qualification_preregistration::tests::support::Fixture,
) -> PlatformLicenseBundle {
    let platform_input = GenerationQualificationPlatformEvidenceV1Input {
        status: GenerationQualificationPlatformStatusV1::Supported,
        reason: GenerationQualificationPlatformReasonV1::ReviewedManagedLinuxNativeCpu,
    };
    let platform = GenerationQualificationPlatformEvidenceV1::new(
        GenerationQualificationPlatformEvidenceV1Relations {
            operation_policy: &fixture.policy,
            request_projection: &fixture.projection,
            target_generation_system: &fixture.systems[0],
            target_generation_system_relations: fixture.system.relations(),
        },
        platform_input,
    )
    .expect("platform evidence");
    let foundation_id =
        ModelPackageFoundationId::from_derived_digest(Digest::sha256(b"foundation"));
    let control_id = ModelLicenseControlId::from_derived_digest(Digest::sha256(b"license-control"));
    let license_input = GenerationQualificationLicenseEvidenceV1Input {
        decision: GenerationQualificationLicenseDecisionV1::LocalUseOnly,
        reason: GenerationQualificationLicenseReasonV1::ApprovedLocalGeneration,
    };
    let license = GenerationQualificationLicenseEvidenceV1::new(
        GenerationQualificationLicenseEvidenceV1Relations {
            operation_policy: &fixture.policy,
            request_projection: &fixture.projection,
            target_generation_system: &fixture.systems[0],
            target_generation_system_relations: fixture.system.relations(),
            model_package_foundation_id: &foundation_id,
            model_license_control_id: &control_id,
        },
        license_input,
    )
    .expect("license evidence");
    PlatformLicenseBundle {
        platform_input,
        platform,
        foundation_id,
        control_id,
        license_input,
        license,
    }
}

fn build_qualified_record(
    judge: &judge_support::Session,
    phases: &PassedPhases,
) -> GenerationQualificationRecordV1 {
    let fixture = &judge.cohort.fixture;
    let pl = build_platform_license(fixture);
    let scope = GenerationQualificationPhaseScopeV1 {
        generation_system: &fixture.systems[0],
        qualification_plan: &fixture.plan,
        suite: &fixture.suite,
    };
    let receipt_input = GenerationQualificationOperationReceiptV1Input {
        terminal_status: GenerationQualificationOperationTerminalStatusV1::Completed,
        finalization_status: GenerationQualificationOperationFinalizationStatusV1::Passed,
        peak_concurrent_attempts: 1,
        elapsed_nanoseconds: 1_000,
    };
    let receipt_relations = GenerationQualificationOperationReceiptV1Relations {
        operation_policy: &fixture.policy,
        request_projection: &fixture.projection,
        platform_evidence: &pl.platform,
        license_evidence: &pl.license,
        attempt_ledger_manifest: &phases.ledger,
        repeatability_manifest: &phases.repeatability,
        resource_manifest: &phases.resource,
        human_adjudication_manifest: &phases.human,
    };
    let receipt = GenerationQualificationOperationReceiptV1::new(receipt_relations, receipt_input)
        .expect("completed receipt");
    let ledger_relations = GenerationAttemptLedgerManifestV1Relations {
        scope,
        phase_policy_digest: fixture.policy.attempt_ledger_policy_digest(),
        planned_attempts: &fixture.attempts,
        attempt_records: &phases.attempts,
        status: GenerationQualificationPhaseStatusV1::Passed,
    };
    let result_relations = [GenerationRepeatabilityResultRecordV1Relations {
        scope,
        repetition: &fixture.repetitions[0],
        attempt_ledger: &phases.ledger,
        attempt_ledger_relations: ledger_relations,
        terminal_stage: GenerationRepeatabilityTerminalStageV1::Passed,
        candidate_receipt_set: Some(&judge.cohort.receipt_a),
        deterministic_evaluation: Some(&judge.cohort.deterministic),
        candidate_judge_join: Some(&judge.cohort.join),
        terminal_evidence_digest: &phases.evidence_digest,
    }];
    GenerationQualificationRecordV1::new(&GenerationQualificationRecordV1Relations {
        operation_receipt: &receipt,
        operation_receipt_relations: receipt_relations,
        operation_receipt_input: receipt_input,
        operation_policy_relations: fixture.relations(),
        operation_policy_input: &fixture.policy_input,
        request_projection_relations: GenerationQualificationRequestProjectionV1Relations {
            operation_policy: &fixture.policy,
            qualification_plan: &fixture.plan,
            suite: &fixture.suite,
            planned_attempts: &fixture.attempts,
        },
        request_projection_entry_inputs: &fixture.entry_inputs,
        platform_evidence_relations: GenerationQualificationPlatformEvidenceV1Relations {
            operation_policy: &fixture.policy,
            request_projection: &fixture.projection,
            target_generation_system: &fixture.systems[0],
            target_generation_system_relations: fixture.system.relations(),
        },
        platform_evidence_input: pl.platform_input,
        license_evidence_relations: GenerationQualificationLicenseEvidenceV1Relations {
            operation_policy: &fixture.policy,
            request_projection: &fixture.projection,
            target_generation_system: &fixture.systems[0],
            target_generation_system_relations: fixture.system.relations(),
            model_package_foundation_id: &pl.foundation_id,
            model_license_control_id: &pl.control_id,
        },
        license_evidence_input: pl.license_input,
        attempt_ledger_relations: ledger_relations,
        repeatability_manifest_relations: GenerationRepeatabilityEvidenceManifestV1Relations {
            scope,
            phase_policy_digest: fixture.policy.repeatability_policy_digest(),
            planned_attempts: &fixture.attempts,
            preregistered_repetitions: &fixture.repetitions,
            results: &phases.results,
            status: GenerationQualificationPhaseStatusV1::Passed,
        },
        repeatability_result_relations: &result_relations,
        resource_manifest_relations: GenerationResourceEvidenceManifestV1Relations {
            scope,
            phase_policy_digest: fixture.policy.resource_policy_digest(),
            evidence_record_digests: &phases.resource_digests,
            status: GenerationQualificationPhaseStatusV1::Passed,
        },
        human_adjudication_manifest_relations:
            GenerationHumanAdjudicationEvidenceManifestV1Relations {
                scope,
                phase_policy_digest: fixture.policy.human_adjudication_policy_digest(),
                evidence_record_digests: &phases.human_digests,
                status: GenerationQualificationPhaseStatusV1::Passed,
            },
    })
    .expect("qualified record")
}

pub(super) fn qualified_session(persist_record: bool) -> QualifiedSession {
    let mut judge = judge_support::session(1);
    let phases = build_passed_phases(&judge);
    let record = build_qualified_record(&judge, &phases);
    assert_eq!(record.status(), GenerationQualificationStatusV1::Qualified);
    if persist_record {
        seed_qualified_row(&mut judge.store, &record);
    }
    QualifiedSession { judge, record }
}

fn seed_qualified_row(store: &mut ArtifactStateStore, record: &GenerationQualificationRecordV1) {
    let json = serde_json::to_vec(record).expect("record json");
    store
        .connection()
        .execute_batch("PRAGMA foreign_keys = OFF;")
        .expect("disable fk for direct seed");
    store
        .connection()
        .execute(
            "INSERT INTO generation_qualification_records (
                 generation_qualification_id, target_generation_system_id,
                 baseline_generation_system_id, operation_policy_id,
                 request_projection_id, generation_qualification_platform_evidence_id,
                 generation_qualification_license_evidence_id,
                 generation_qualification_operation_receipt_id, status, canonical_json
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'qualified', ?9)",
            params![
                record.generation_qualification_id().digest().as_str(),
                record.target_generation_system_id().digest().as_str(),
                record.baseline_generation_system_id().digest().as_str(),
                record.operation_policy_id().digest().as_str(),
                record.request_projection_id().digest().as_str(),
                record.platform_evidence_id().digest().as_str(),
                record.license_evidence_id().digest().as_str(),
                record.operation_receipt_id().digest().as_str(),
                json,
            ],
        )
        .expect("seed qualified parent row");
    store
        .connection()
        .execute_batch("PRAGMA foreign_keys = ON;")
        .expect("reenable fk");
}

pub(super) fn activate_pair(
    record: &GenerationQualificationRecordV1,
    label: &str,
) -> (GenerationActivationDecisionV1, ActiveGenerationBindingV1) {
    let request = Digest::sha256(label.as_bytes());
    let decision =
        GenerationActivationDecisionV1::new(&GenerationActivationDecisionV1Relations::Activate {
            qualification_record: record,
            request_digest: &request,
        })
        .expect("activate decision");
    let binding = ActiveGenerationBindingV1::new(&ActiveGenerationBindingV1Relations {
        activation_decision: &decision,
        qualification_record: record,
    })
    .expect("active binding");
    (decision, binding)
}
