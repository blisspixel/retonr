use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};

use rewrite_model::{
    ACTIVE_GENERATION_BINDING_ID_DOMAIN, ArtifactId, FrozenExternalComponentSetId,
    GENERATION_ACTIVATION_DECISION_ID_DOMAIN, GENERATION_QUALIFICATION_RECORD_ID_DOMAIN,
    GenerationSystemRecordV1, GenerationSystemRecordV1Input, GenerationSystemRecordV1Relations,
    ModelPackageMemberRole,
};
use rewrite_model_store::{ArtifactStateStore, GenerationSystemFoundationV1Input};
use rewrite_types::{
    CancellationToken, CandidateId, CandidateRank, CandidateTextKind, Digest, DocumentId,
    GeneratedCandidate, RewriteMode, RewriteUnitId,
};
use rusqlite::{Connection, params};

use crate::candidate_attempt_precursor::tests::support as precursor_support;

use super::super::worker::{TestManagedWorker, TestWorkerError};
use super::super::{GenerationOperationRequest, LiveManagedWorkerState};

pub(crate) struct ActiveSchema20Harness {
    pub(crate) inner: precursor_support::Fixture,
    pub(crate) data_dir: PathBuf,
    pub(crate) repository: crate::ArtifactRepository,
    pub(crate) system: GenerationSystemRecordV1,
    pub(crate) qualification_id_hex: String,
    pub(crate) binding_id_hex: String,
    pub(crate) decision_id_hex: String,
    pub(crate) model_artifact_id: ArtifactId,
}

impl ActiveSchema20Harness {
    pub(crate) fn new(activate_slot_one: bool) -> Self {
        let inner = precursor_support::Fixture::new();
        let data_dir = inner.data_dir();
        let repository = crate::ArtifactRepository::new(&data_dir).expect("derive repository");
        let db_path = data_dir.join("artifact-state.sqlite3");

        let model_view = inner.model_lease.private_view();
        let model_set = model_view.artifact_set_manifest().clone();
        let model_manifest = model_view.model_package_manifest().clone();
        let model_artifact_id = model_manifest
            .members()
            .iter()
            .find(|member| {
                member
                    .roles()
                    .contains(&ModelPackageMemberRole::ModelWeights)
            })
            .expect("model weight member")
            .artifact_id()
            .clone();

        let launch_plan = precursor_support::launch(&inner.model_lease, "operation-authority");
        let characterized =
            precursor_support::characterized(&inner, &launch_plan, &inner.runtime.runtime_state);
        let evidence = characterized.evidence();
        let frozen_id = FrozenExternalComponentSetId::from_derived_digest(
            inner.runtime.frozen.frozen_set_id().digest().clone(),
        );
        let system = GenerationSystemRecordV1::new(
            GenerationSystemRecordV1Relations {
                runtime_package_manifest: &inner.runtime.runtime_manifest,
                runtime_build: &inner.runtime.runtime_build,
                effective_runtime_state: &inner.runtime.runtime_state,
                model_artifact_set: &model_set,
                model_package_manifest: &model_manifest,
                effective_package_evidence_v2: evidence,
            },
            GenerationSystemRecordV1Input {
                runtime_admission_join_id: inner.runtime.admitted.runtime_admission_join_id(),
                managed_generation_path_id: inner.runtime.path.managed_generation_path_id(),
                frozen_external_component_set_id: frozen_id,
                model_artifact_id: model_artifact_id.clone(),
                static_model_binding_digest: digest("static-model-binding"),
                strategy_digest: digest("strategy"),
                planner_digest: digest("planner"),
                validator_digest: digest("validator"),
                adapter_digest: digest("adapter"),
                prompt_digest: digest("prompt"),
                output_schema_digest: digest("output-schema"),
                request_policy_digest: digest("request-policy"),
                language_digest: digest("language"),
                mode_digest: digest("mode"),
                format_digest: digest("format"),
                operating_system_digest: digest("os"),
                architecture_digest: digest("arch"),
                execution_class_digest: digest("exec-class"),
                hardware_envelope_digest: digest("hw-envelope"),
            },
        )
        .expect("generation system record");

        persist_foundation(
            &db_path,
            &inner,
            &model_set,
            &model_manifest,
            &system,
            evidence,
        );
        drop(characterized);
        drop(launch_plan);

        let (qualification_id_hex, decision_id_hex, binding_id_hex) = seed_schema20_activation(
            &db_path,
            system.generation_system_id().digest(),
            activate_slot_one,
        );

        Self {
            inner,
            data_dir,
            repository,
            system,
            qualification_id_hex,
            binding_id_hex,
            decision_id_hex,
            model_artifact_id,
        }
    }

    pub(super) fn expected_worker_state(&self) -> LiveManagedWorkerState {
        LiveManagedWorkerState {
            runtime_build_id: self.system.runtime_build_id().clone(),
            effective_runtime_state: self.inner.runtime.runtime_state.clone(),
            model_artifact_id: self.model_artifact_id.clone(),
            request_policy_digest: self.system.request_policy_digest().clone(),
            output_schema_digest: self.system.output_schema_digest().clone(),
            prompt_digest: self.system.prompt_digest().clone(),
        }
    }

    pub(super) fn valid_request(&self) -> GenerationOperationRequest {
        let document_id = DocumentId::from_digest(&digest("test-document"));
        GenerationOperationRequest {
            unit_id: RewriteUnitId::new(&document_id, 0),
            masked_source: "Hello world.".to_owned(),
            mode: RewriteMode::Literal,
            request_policy_digest: self.system.request_policy_digest().clone(),
            output_schema_digest: self.system.output_schema_digest().clone(),
            prompt_digest: self.system.prompt_digest().clone(),
            maximum_candidates: 2,
        }
    }

    pub(crate) fn invalidate_active_qualification(&self) {
        let db_path = self.data_dir.join("artifact-state.sqlite3");
        let conn = Connection::open(&db_path).expect("open sqlite");
        let inv_id = digest("invalidation-id");
        let inv_json = serde_json::to_vec(&serde_json::json!({
            "schema_version": 1,
            "generation_qualification_id": self.qualification_id_hex,
        }))
        .expect("invalidation json");
        conn.execute(
            "INSERT INTO generation_qualification_invalidations (
                 generation_qualification_invalidation_id,
                 generation_qualification_id,
                 canonical_json
             ) VALUES (?1, ?2, ?3)",
            params![inv_id.as_str(), &self.qualification_id_hex, inv_json],
        )
        .expect("insert invalidation");
    }

    pub(crate) fn corrupt_slot_one(&self) {
        let db_path = self.data_dir.join("artifact-state.sqlite3");
        let conn = Connection::open(&db_path).expect("open sqlite");
        conn.execute(
            "UPDATE active_generation_bindings SET canonical_json = X'7B7D' WHERE slot = 1",
            [],
        )
        .expect("corrupt slot one");
    }
}

pub(super) fn clear_slot_one_at(data_dir: &Path) {
    let db_path = data_dir.join("artifact-state.sqlite3");
    let conn = Connection::open(&db_path).expect("open sqlite");
    conn.execute("DELETE FROM active_generation_bindings WHERE slot = 1", [])
        .expect("delete slot one");
}

pub(super) fn sample_candidate(text: &str) -> GeneratedCandidate {
    let document_id = DocumentId::from_digest(&digest("test-document"));
    let unit_id = RewriteUnitId::new(&document_id, 0);
    GeneratedCandidate {
        id: CandidateId::new(&unit_id, 0),
        unit_id,
        text: text.to_owned(),
        text_kind: CandidateTextKind::Masked,
        rank: CandidateRank::default(),
    }
}

pub(super) struct CleanupTelemetry {
    pub(super) close_calls: AtomicUsize,
    pub(super) close_saw_uncancelled_token: AtomicBool,
    pub(super) generate_calls: AtomicUsize,
}

impl CleanupTelemetry {
    pub(super) fn new() -> Arc<Self> {
        Arc::new(Self {
            close_calls: AtomicUsize::new(0),
            close_saw_uncancelled_token: AtomicBool::new(false),
            generate_calls: AtomicUsize::new(0),
        })
    }
}

pub(super) struct ConfigurableTestWorker {
    pub(super) state: Rc<RefCell<LiveManagedWorkerState>>,
    pub(super) telemetry: Arc<CleanupTelemetry>,
    pub(super) candidates: Vec<GeneratedCandidate>,
    pub(super) on_generate: Option<Box<dyn FnMut()>>,
    pub(super) fail_generate: Option<TestWorkerError>,
    pub(super) fail_observe: bool,
    pub(super) fail_close: bool,
}

impl ConfigurableTestWorker {
    pub(super) fn healthy(state: LiveManagedWorkerState, telemetry: Arc<CleanupTelemetry>) -> Self {
        Self {
            state: Rc::new(RefCell::new(state)),
            telemetry,
            candidates: vec![sample_candidate("Hello, world.")],
            on_generate: None,
            fail_generate: None,
            fail_observe: false,
            fail_close: false,
        }
    }
}

impl TestManagedWorker for ConfigurableTestWorker {
    fn observe_effective_state(
        &self,
        cancellation: &CancellationToken,
    ) -> Result<LiveManagedWorkerState, TestWorkerError> {
        if cancellation.is_cancelled() {
            return Err(TestWorkerError::Cancelled);
        }
        if self.fail_observe {
            return Err(TestWorkerError::ExecutionFailed);
        }
        Ok(self.state.borrow().clone())
    }

    fn generate_candidate_batch(
        &mut self,
        _request: &GenerationOperationRequest,
        cancellation: &CancellationToken,
    ) -> Result<Vec<GeneratedCandidate>, TestWorkerError> {
        self.telemetry.generate_calls.fetch_add(1, Ordering::SeqCst);
        if cancellation.is_cancelled() {
            return Err(TestWorkerError::Cancelled);
        }
        if let Some(callback) = self.on_generate.as_mut() {
            callback();
        }
        if let Some(error) = self.fail_generate {
            return Err(error);
        }
        Ok(self.candidates.clone())
    }

    fn close_uncancelled(
        &mut self,
        cleanup_cancellation: &CancellationToken,
    ) -> Result<(), TestWorkerError> {
        self.telemetry.close_calls.fetch_add(1, Ordering::SeqCst);
        self.telemetry
            .close_saw_uncancelled_token
            .store(!cleanup_cancellation.is_cancelled(), Ordering::SeqCst);
        if self.fail_close {
            Err(TestWorkerError::CleanupFailed)
        } else {
            Ok(())
        }
    }
}

pub(super) fn digest(label: &str) -> Digest {
    Digest::sha256(label.as_bytes())
}

fn persist_foundation(
    db_path: &Path,
    inner: &precursor_support::Fixture,
    model_set: &rewrite_model::ArtifactSetManifest,
    model_manifest: &rewrite_model::ModelPackageManifest,
    system: &GenerationSystemRecordV1,
    evidence: &rewrite_model::EffectivePackageEvidenceV2,
) {
    let mut store =
        ArtifactStateStore::open_existing_writable_exact(db_path).expect("open writable store");
    store
        .put_artifact_set_manifest(&inner.runtime.runtime_set)
        .expect("put runtime set");
    store
        .put_runtime_package_manifest(&inner.runtime.runtime_manifest)
        .expect("put runtime package");
    store
        .put_runtime_build_identity(&inner.runtime.runtime_build)
        .expect("put runtime build");
    store
        .put_effective_runtime_state(&inner.runtime.runtime_state)
        .expect("put runtime state");
    store
        .put_artifact_set_manifest(model_set)
        .expect("put model set");
    store
        .put_model_package_manifest(model_manifest)
        .expect("put model package");
    store
        .transact_generation_system_foundation_v1(
            GenerationSystemFoundationV1Input {
                generation_system: system,
                relations: GenerationSystemRecordV1Relations {
                    runtime_package_manifest: &inner.runtime.runtime_manifest,
                    runtime_build: &inner.runtime.runtime_build,
                    effective_runtime_state: &inner.runtime.runtime_state,
                    model_artifact_set: model_set,
                    model_package_manifest: model_manifest,
                    effective_package_evidence_v2: evidence,
                },
            },
            |_| Ok::<_, ()>(()),
        )
        .expect("persist generation system foundation");
}

struct SeededPayloads {
    baseline: Digest,
    policy: Digest,
    projection: Digest,
    platform: Digest,
    license: Digest,
    receipt: Digest,
    qual_id: Digest,
    qual_json: String,
    dec_id: Digest,
    dec_json: String,
    bind_id: Digest,
    bind_json: String,
}

fn build_schema20_payloads(target_system_digest: &Digest) -> SeededPayloads {
    let baseline = digest("baseline-generation-system");
    let policy = digest("operation-policy");
    let projection = digest("request-projection");
    let platform = digest("platform-evidence");
    let license = digest("license-evidence");
    let receipt = digest("operation-receipt");

    let mut qual_id_bytes = GENERATION_QUALIFICATION_RECORD_ID_DOMAIN.to_vec();
    qual_id_bytes.extend_from_slice(&1u32.to_be_bytes());
    for d in [
        target_system_digest,
        &baseline,
        &policy,
        &projection,
        &platform,
        &license,
        &receipt,
    ] {
        qual_id_bytes.extend_from_slice(d.as_str().as_bytes());
    }
    qual_id_bytes.push(0);
    let qual_id = Digest::sha256(&qual_id_bytes);
    let qual_json = format!(
        "{{\"schema_version\":1,\"target_generation_system_id\":\"{}\",\"baseline_generation_system_id\":\"{}\",\"operation_policy_id\":\"{}\",\"request_projection_id\":\"{}\",\"platform_evidence_id\":\"{}\",\"license_evidence_id\":\"{}\",\"operation_receipt_id\":\"{}\",\"status\":\"qualified\"}}",
        target_system_digest.as_str(),
        baseline.as_str(),
        policy.as_str(),
        projection.as_str(),
        platform.as_str(),
        license.as_str(),
        receipt.as_str(),
    );

    let request_digest = digest("activate-request-1");
    let mut dec_id_bytes = GENERATION_ACTIVATION_DECISION_ID_DOMAIN.to_vec();
    dec_id_bytes.extend_from_slice(&1u32.to_be_bytes());
    dec_id_bytes.push(1);
    dec_id_bytes.extend_from_slice(request_digest.as_str().as_bytes());
    dec_id_bytes.push(1);
    dec_id_bytes.extend_from_slice(qual_id.as_str().as_bytes());
    dec_id_bytes.push(1);
    dec_id_bytes.extend_from_slice(target_system_digest.as_str().as_bytes());
    let dec_id = Digest::sha256(&dec_id_bytes);
    let dec_json = format!(
        "{{\"schema_version\":1,\"action\":\"activate\",\"request_digest\":\"{}\",\"generation_qualification_id\":\"{}\",\"target_generation_system_id\":\"{}\"}}",
        request_digest.as_str(),
        qual_id.as_str(),
        target_system_digest.as_str(),
    );

    let mut bind_id_bytes = ACTIVE_GENERATION_BINDING_ID_DOMAIN.to_vec();
    bind_id_bytes.extend_from_slice(&1u32.to_be_bytes());
    bind_id_bytes.extend_from_slice(dec_id.as_str().as_bytes());
    bind_id_bytes.extend_from_slice(qual_id.as_str().as_bytes());
    bind_id_bytes.extend_from_slice(target_system_digest.as_str().as_bytes());
    let bind_id = Digest::sha256(&bind_id_bytes);
    let bind_json = format!(
        "{{\"schema_version\":1,\"generation_activation_decision_id\":\"{}\",\"generation_qualification_id\":\"{}\",\"target_generation_system_id\":\"{}\"}}",
        dec_id.as_str(),
        qual_id.as_str(),
        target_system_digest.as_str(),
    );

    SeededPayloads {
        baseline,
        policy,
        projection,
        platform,
        license,
        receipt,
        qual_id,
        qual_json,
        dec_id,
        dec_json,
        bind_id,
        bind_json,
    }
}

fn seed_schema20_activation(
    db_path: &Path,
    target_system_digest: &Digest,
    activate_slot_one: bool,
) -> (String, String, String) {
    let p = build_schema20_payloads(target_system_digest);
    let conn = Connection::open(db_path).expect("open sqlite for schema 20 seed");
    conn.execute_batch("PRAGMA foreign_keys = OFF;")
        .expect("disable fk");
    conn.execute(
        "INSERT INTO generation_qualification_records (
             generation_qualification_id, target_generation_system_id,
             baseline_generation_system_id, operation_policy_id,
             request_projection_id, generation_qualification_platform_evidence_id,
             generation_qualification_license_evidence_id,
             generation_qualification_operation_receipt_id, status, canonical_json
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'qualified', ?9)",
        params![
            p.qual_id.as_str(),
            target_system_digest.as_str(),
            p.baseline.as_str(),
            p.policy.as_str(),
            p.projection.as_str(),
            p.platform.as_str(),
            p.license.as_str(),
            p.receipt.as_str(),
            p.qual_json.as_bytes(),
        ],
    )
    .expect("seed qualified record");
    if activate_slot_one {
        conn.execute(
            "INSERT INTO generation_activation_decisions (
                 generation_activation_decision_id, action,
                 generation_qualification_id, target_generation_system_id,
                 canonical_json
             ) VALUES (?1, 'activate', ?2, ?3, ?4)",
            params![
                p.dec_id.as_str(),
                p.qual_id.as_str(),
                target_system_digest.as_str(),
                p.dec_json.as_bytes(),
            ],
        )
        .expect("seed activation decision");
        conn.execute(
            "INSERT INTO active_generation_bindings (
                 slot, active_generation_binding_id,
                 generation_activation_decision_id,
                 generation_qualification_id,
                 target_generation_system_id,
                 canonical_json
             ) VALUES (1, ?1, ?2, ?3, ?4, ?5)",
            params![
                p.bind_id.as_str(),
                p.dec_id.as_str(),
                p.qual_id.as_str(),
                target_system_digest.as_str(),
                p.bind_json.as_bytes(),
            ],
        )
        .expect("seed active generation binding");
    }
    conn.execute_batch("PRAGMA foreign_keys = ON;")
        .expect("reenable fk");

    (
        p.qual_id.as_str().to_owned(),
        p.dec_id.as_str().to_owned(),
        p.bind_id.as_str().to_owned(),
    )
}
