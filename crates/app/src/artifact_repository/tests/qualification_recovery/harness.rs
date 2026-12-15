use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use rewrite_model::{
    CandidateGenerationAttemptCleanupDispositionV1, CandidateGenerationAttemptFailureCategoryV1,
    CandidateGenerationAttemptFailurePhaseV1, CandidateGenerationAttemptFailureV1Input,
    CandidateGenerationAttemptPrecursorV1, CandidateGenerationAttemptPrecursorV1Input,
    CandidateGenerationAttemptRecordV1, CandidateGenerationEvidenceBundleId,
    GenerationQualificationLicenseDecisionV1, GenerationQualificationLicenseEvidenceV1,
    GenerationQualificationLicenseEvidenceV1Input,
    GenerationQualificationLicenseEvidenceV1Relations, GenerationQualificationLicenseReasonV1,
    GenerationQualificationOperationPolicyV1, GenerationQualificationOperationPolicyV1Input,
    GenerationQualificationPhaseInterruptionReasonV1, GenerationQualificationPlanV1,
    GenerationQualificationPlatformEvidenceV1, GenerationQualificationPlatformEvidenceV1Input,
    GenerationQualificationPlatformEvidenceV1Relations, GenerationQualificationPlatformReasonV1,
    GenerationQualificationPlatformStatusV1, GenerationQualificationRequestProjectionEntryV1Input,
    GenerationQualificationRequestProjectionV1,
    GenerationQualificationRequestProjectionV1Relations, ModelLicenseControlId,
    ModelPackageFoundationId, PlannedCandidateAttemptId, PlannedCandidateAttemptV1,
    StructuredCompletionRequestBindingId,
};
use rewrite_model_store::{
    ArtifactStateStore,
    CandidateGenerationAttemptPrecursorCheckpointV1Input as StorePrecursorInput,
    CandidateGenerationEvidenceStorageRootId, CandidateGenerationExecutionV1Input,
    GenerationQualificationPreregistrationReadInput,
};
use rewrite_types::{CancellationToken, Digest};

mod seed;

use crate::generation_api::qualification_request_fixture_support as req_support;
use crate::{
    ArtifactRepository, CandidateGenerationEvidenceRepository,
    QualificationInterruptionCloseoutRequest,
};

pub(super) struct RecoveryHarness {
    pub(super) fixture: req_support::Fixture,
    pub(super) plan: GenerationQualificationPlanV1,
    pub(super) attempts: Vec<PlannedCandidateAttemptV1>,
    pub(super) policy_input: GenerationQualificationOperationPolicyV1Input,
    pub(super) policy: GenerationQualificationOperationPolicyV1,
    pub(super) entry_inputs: Vec<GenerationQualificationRequestProjectionEntryV1Input>,
    pub(super) projection: GenerationQualificationRequestProjectionV1,
    pub(super) platform_evidence: GenerationQualificationPlatformEvidenceV1,
    pub(super) platform_input: GenerationQualificationPlatformEvidenceV1Input,
    pub(super) license_evidence: GenerationQualificationLicenseEvidenceV1,
    pub(super) license_input: GenerationQualificationLicenseEvidenceV1Input,
    pub(super) foundation_id: ModelPackageFoundationId,
    pub(super) control_id: ModelLicenseControlId,
    _repo_dir: tempfile::TempDir,
    pub(super) data_dir: PathBuf,
    pub(super) repository: ArtifactRepository,
    pub(super) evidence_root_id: CandidateGenerationEvidenceStorageRootId,
}

impl RecoveryHarness {
    pub(super) fn new() -> Self {
        let mut fixture = req_support::Fixture::new(req_support::SOURCE, vec!["Acme".to_owned()]);
        let plan_fixture = fixture.plan();
        let attempts = vec![plan_fixture.target_attempt, plan_fixture.baseline_attempt];
        let policy_input = req_support::operation_input(req_support::common_limits());
        let policy = plan_fixture.operation;
        let plan = plan_fixture.plan;
        let (entry_inputs, projection) =
            build_request_projection(&fixture, &policy, &plan, &attempts);
        let (
            platform_evidence,
            platform_input,
            license_evidence,
            license_input,
            foundation_id,
            control_id,
        ) = build_platform_and_license_evidence(&fixture, &policy, &projection);

        let repo_dir = tempfile::tempdir().expect("isolated repository dir");
        let data_dir = repo_dir.path().to_path_buf();
        let repository = ArtifactRepository::new(&data_dir).expect("derive repository");
        let db_path = data_dir.join("artifact-state.sqlite3");
        let lock_path = data_dir.join(".artifact-repository.lock");
        if !lock_path.exists() {
            fs::write(&lock_path, b"").expect("create repository lock file");
        }

        let mut store = ArtifactStateStore::open(&db_path).expect("open exact schema-20 store");
        seed::persist_preregistration(
            &mut store,
            &fixture,
            &plan,
            &attempts,
            &plan_fixture.selection_policy,
            &policy,
            &policy_input,
            &projection,
            &entry_inputs,
        );
        drop(store);

        let evidence =
            CandidateGenerationEvidenceRepository::initialize(&data_dir).expect("init evidence");
        let evidence_root_id = evidence.root_id().clone();
        drop(evidence);

        Self {
            fixture,
            plan,
            attempts,
            policy_input,
            policy,
            entry_inputs,
            projection,
            platform_evidence,
            platform_input,
            license_evidence,
            license_input,
            foundation_id,
            control_id,
            _repo_dir: repo_dir,
            data_dir,
            repository,
            evidence_root_id,
        }
    }

    pub(super) fn read_input(&self) -> GenerationQualificationPreregistrationReadInput<'_> {
        GenerationQualificationPreregistrationReadInput {
            operation_policy_id: self.policy.operation_policy_id(),
            request_projection_id: self.projection.request_projection_id(),
            operation_policy_relations: self
                .fixture
                .operation_relations(&self.plan, &self.attempts),
            operation_policy_input: &self.policy_input,
            request_projection_entry_inputs: &self.entry_inputs,
        }
    }

    pub(super) fn closeout_request(
        &self,
        reason: GenerationQualificationPhaseInterruptionReasonV1,
        elapsed_nanoseconds: u64,
    ) -> QualificationInterruptionCloseoutRequest<'_> {
        QualificationInterruptionCloseoutRequest {
            preregistration: self.read_input(),
            platform_evidence: &self.platform_evidence,
            platform_input: self.platform_input,
            license_evidence: &self.license_evidence,
            license_input: self.license_input,
            model_package_foundation_id: &self.foundation_id,
            model_license_control_id: &self.control_id,
            managed_evidence_inputs: &[],
            reason,
            elapsed_nanoseconds,
        }
    }

    pub(super) fn db_path(&self) -> PathBuf {
        self.data_dir.join("artifact-state.sqlite3")
    }

    pub(super) fn staging_dir(&self) -> PathBuf {
        self.data_dir.join("generation-evidence").join(".staging")
    }

    pub(super) fn bundle_dir(
        &self,
        attempt_id: &PlannedCandidateAttemptId,
        bundle_id: &CandidateGenerationEvidenceBundleId,
    ) -> PathBuf {
        self.data_dir
            .join("generation-evidence")
            .join("bundles")
            .join("v1")
            .join(self.plan.qualification_plan_id().digest().as_str())
            .join(attempt_id.digest().as_str())
            .join(bundle_id.digest().as_str())
    }

    pub(super) fn checkpoint_target_attempt(&self) -> CandidateGenerationAttemptPrecursorV1 {
        let precursor = CandidateGenerationAttemptPrecursorV1::new(
            &self.plan,
            &self.attempts[0],
            self.fixture.builder.generation_system(),
            CandidateGenerationAttemptPrecursorV1Input {
                runtime_installation_generation: 1,
                model_installation_generation: 1,
                structured_request_binding_id: self.entry_inputs[0]
                    .structured_completion_request_binding_id
                    .clone(),
            },
        )
        .expect("precursor");
        let mut store =
            ArtifactStateStore::open_existing_writable_exact(&self.db_path()).expect("open store");
        store
            .transact_candidate_generation_attempt_precursor_checkpoint_v1(
                StorePrecursorInput {
                    preregistration: self.read_input(),
                    precursor: &precursor,
                },
                || Ok::<_, &str>(()),
                |_| Ok(()),
            )
            .expect("checkpoint precursor");
        precursor
    }

    pub(super) fn record_failed_target_attempt(&self) -> CandidateGenerationAttemptRecordV1 {
        let attempt = CandidateGenerationAttemptRecordV1::failed(
            &self.attempts[0],
            None,
            CandidateGenerationAttemptFailureV1Input {
                failure_phase: CandidateGenerationAttemptFailurePhaseV1::RequestCompilation,
                failure_category: CandidateGenerationAttemptFailureCategoryV1::RequestInvalid,
                traffic_observed: false,
                output_observed: false,
                cleanup_disposition: CandidateGenerationAttemptCleanupDispositionV1::NotRequired,
            },
        )
        .expect("failed attempt record");
        let mut store =
            ArtifactStateStore::open_existing_writable_exact(&self.db_path()).expect("open store");
        store
            .transact_candidate_generation_execution_v1(
                CandidateGenerationExecutionV1Input::Failed {
                    preregistration: self.read_input(),
                    precursor: None,
                    attempt: &attempt,
                },
                || Ok::<_, &str>(()),
                |_| Ok(()),
            )
            .expect("persist failed attempt");
        attempt
    }

    pub(super) fn seed_completed_attempt_without_bundle_dir(
        &self,
        bundle_id: &CandidateGenerationEvidenceBundleId,
    ) {
        let precursor = self.checkpoint_target_attempt();
        seed::insert_completed_attempt_without_bundle_dir(
            &self.db_path(),
            precursor.precursor_id().digest().as_str(),
            self.plan.qualification_plan_id().digest().as_str(),
            self.attempts[0].planned_attempt_id().digest().as_str(),
            bundle_id.digest().as_str(),
            self.evidence_root_id.as_str(),
        );
    }

    pub(super) fn row_count(&self, table: &str) -> i64 {
        let connection = rusqlite::Connection::open(self.db_path()).expect("open sqlite");
        let sql = format!("SELECT COUNT(*) FROM {table}");
        connection
            .query_row(&sql, [], |row| row.get(0))
            .expect("row count")
    }
}

fn build_request_projection(
    fixture: &req_support::Fixture,
    policy: &GenerationQualificationOperationPolicyV1,
    plan: &GenerationQualificationPlanV1,
    attempts: &[PlannedCandidateAttemptV1],
) -> (
    Vec<GenerationQualificationRequestProjectionEntryV1Input>,
    GenerationQualificationRequestProjectionV1,
) {
    let entry_inputs = attempts
        .iter()
        .enumerate()
        .map(
            |(index, _)| GenerationQualificationRequestProjectionEntryV1Input {
                structured_completion_request_binding_id:
                    StructuredCompletionRequestBindingId::from_derived_digest(Digest::sha256(
                        format!("structured-{index}").as_bytes(),
                    )),
                complete_input_byte_count: 128,
                context_token_limit: policy.limits().maximum_context_tokens(),
                output_token_limit: policy.limits().maximum_output_tokens(),
            },
        )
        .collect::<Vec<_>>();
    let projection = GenerationQualificationRequestProjectionV1::new(
        GenerationQualificationRequestProjectionV1Relations {
            operation_policy: policy,
            qualification_plan: plan,
            suite: &fixture.suite,
            planned_attempts: attempts,
        },
        &entry_inputs,
    )
    .expect("request projection");
    (entry_inputs, projection)
}

fn build_platform_and_license_evidence(
    fixture: &req_support::Fixture,
    policy: &GenerationQualificationOperationPolicyV1,
    projection: &GenerationQualificationRequestProjectionV1,
) -> (
    GenerationQualificationPlatformEvidenceV1,
    GenerationQualificationPlatformEvidenceV1Input,
    GenerationQualificationLicenseEvidenceV1,
    GenerationQualificationLicenseEvidenceV1Input,
    ModelPackageFoundationId,
    ModelLicenseControlId,
) {
    let platform_input = GenerationQualificationPlatformEvidenceV1Input {
        status: GenerationQualificationPlatformStatusV1::Supported,
        reason: GenerationQualificationPlatformReasonV1::ReviewedManagedLinuxNativeCpu,
    };
    let platform_evidence = GenerationQualificationPlatformEvidenceV1::new(
        GenerationQualificationPlatformEvidenceV1Relations {
            operation_policy: policy,
            request_projection: projection,
            target_generation_system: fixture.builder.generation_system(),
            target_generation_system_relations: fixture.system_relations(),
        },
        platform_input,
    )
    .expect("platform evidence");
    let foundation_id = ModelPackageFoundationId::from_derived_digest(Digest::sha256(
        b"recovery fixture model package foundation",
    ));
    let control_id = ModelLicenseControlId::from_derived_digest(Digest::sha256(
        b"recovery fixture model license control",
    ));
    let license_input = GenerationQualificationLicenseEvidenceV1Input {
        decision: GenerationQualificationLicenseDecisionV1::LocalUseOnly,
        reason: GenerationQualificationLicenseReasonV1::ApprovedLocalGeneration,
    };
    let license_evidence = GenerationQualificationLicenseEvidenceV1::new(
        GenerationQualificationLicenseEvidenceV1Relations {
            operation_policy: policy,
            request_projection: projection,
            target_generation_system: fixture.builder.generation_system(),
            target_generation_system_relations: fixture.system_relations(),
            model_package_foundation_id: &foundation_id,
            model_license_control_id: &control_id,
        },
        license_input,
    )
    .expect("license evidence");
    (
        platform_evidence,
        platform_input,
        license_evidence,
        license_input,
        foundation_id,
        control_id,
    )
}

pub(super) fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(30)
}

pub(super) fn token() -> CancellationToken {
    CancellationToken::new()
}

pub(super) fn sqlite_bytes(path: &Path) -> Vec<u8> {
    fs::read(path).expect("read sqlite bytes")
}
