use std::{
    fs,
    path::{Path, PathBuf},
};

use assert_cmd::Command;
use predicates::prelude::*;
use rewrite_model::{
    ACTIVE_GENERATION_BINDING_ID_DOMAIN, ARTIFACT_MANIFEST_SCHEMA_VERSION, ArtifactId,
    ArtifactManifest, ArtifactRole, ArtifactSetManifest, ArtifactSetMember,
    ArtifactSetRelativePath, ArtifactSource, ComputeBackend, DeclaredCapabilities,
    EffectivePackageEvidenceMode, EffectivePackageEvidenceRoleV2, EffectivePackageEvidenceV2,
    EffectivePackageEvidenceV2Input, EffectivePackageMemberEvidenceV2,
    EffectivePackageMemberPurpose, EffectivePackageMemberUseV2, EffectiveRuntimeState,
    EffectiveRuntimeStateInput, EmbeddedModelComponent, EmbeddedModelComponentPurpose,
    ExecutionPlacement, FrozenExternalComponentSetId, GENERATION_ACTIVATION_DECISION_ID_DOMAIN,
    GENERATION_QUALIFICATION_RECORD_ID_DOMAIN, GenerationSystemRecordV1,
    GenerationSystemRecordV1Input, GenerationSystemRecordV1Relations, LicenseRecord,
    ManagedGenerationPathId, ModelPackageManifest, ModelPackageMember, ModelPackageMemberRole,
    ModelWeightLayout, PackageSource, PackageSourceKind, PackageTransformation,
    PackageTransformationDisposition, RuntimeAbi, RuntimeAdmissionJoinId, RuntimeArchitecture,
    RuntimeBuildIdentity, RuntimeBuildMode, RuntimeOperatingSystem, RuntimePackageLoadPolicy,
    RuntimePackageManifest, RuntimePackageMember, RuntimePackageMemberRole, RuntimeTarget,
};
use rewrite_model_store::{ArtifactStateStore, GenerationSystemFoundationV1Input};
use rewrite_types::Digest;
use rusqlite::{Connection, params};
use serde_json::Value;
use tempfile::tempdir;

fn binary() -> Command {
    let mut command = Command::cargo_bin("retonr").expect("built binary");
    command.env_remove("RETONR_DATA_DIR");
    command
}

struct SeededSchema20Repo {
    data_dir: PathBuf,
    imported_artifact_id: String,
    model_artifact_id: String,
    system_id: String,
    qualification_id: String,
    decision_id: String,
    binding_id: String,
}

fn digest(label: &str) -> Digest {
    Digest::sha256(label.as_bytes())
}

fn artifact(label: &str) -> ArtifactId {
    ArtifactId::from_digest(digest(label))
}

fn path(value: &str) -> ArtifactSetRelativePath {
    ArtifactSetRelativePath::new(value).expect("valid relative path")
}

fn source(label: &str) -> PackageSource {
    PackageSource::new(
        PackageSourceKind::LocalArchive,
        format!("{label}-archive"),
        "sha256-fixture",
        digest(&format!("{label} provenance")),
    )
    .expect("package source")
}

fn member_evidence(
    path_value: &str,
    artifact_label: &str,
    bytes: u64,
    member_use: EffectivePackageMemberUseV2,
) -> EffectivePackageMemberEvidenceV2 {
    EffectivePackageMemberEvidenceV2::new(
        path(path_value),
        artifact(artifact_label),
        bytes,
        member_use,
    )
    .expect("member evidence")
}

fn embedded_component(
    purpose: EmbeddedModelComponentPurpose,
    selector: &str,
    label: &str,
) -> EmbeddedModelComponent {
    EmbeddedModelComponent::new(
        path("model/model.gguf"),
        purpose,
        "gguf-metadata",
        1,
        selector,
        digest(label),
    )
    .expect("embedded component")
}

#[expect(
    clippy::too_many_lines,
    reason = "seeds complete valid schema-20 chain"
)]
fn seed_schema20_repository(root: &Path) -> SeededSchema20Repo {
    let artifact_bytes = b"schema-20 cli test imported artifact";
    let artifact_file = root.join("imported.gguf");
    fs::write(&artifact_file, artifact_bytes).expect("write imported artifact");
    let imported_digest = Digest::sha256(artifact_bytes);
    let imported_id = ArtifactId::from_digest(imported_digest.clone());
    let manifest = ArtifactManifest {
        schema_version: ARTIFACT_MANIFEST_SCHEMA_VERSION,
        artifact_id: imported_id.clone(),
        source: ArtifactSource {
            origin: "fixture/model".to_owned(),
            revision: "fixture".to_owned(),
        },
        artifact_digest: imported_digest,
        byte_size: u64::try_from(artifact_bytes.len()).expect("fixture size"),
        format: "gguf".to_owned(),
        family: "fixture".to_owned(),
        architecture: None,
        quantization: None,
        tokenizer: None,
        licenses: vec![LicenseRecord {
            component: "weights".to_owned(),
            identifier: "Apache-2.0".to_owned(),
            text_digest: digest("license"),
        }],
        declared_capabilities: DeclaredCapabilities {
            roles: vec![ArtifactRole::Generation],
            languages: vec!["en".to_owned()],
            context_tokens: Some(8_192),
        },
    };
    let manifest_path = root.join("imported-manifest.json");
    fs::write(
        &manifest_path,
        serde_json::to_vec(&manifest).expect("encode manifest"),
    )
    .expect("write manifest");

    let data_dir = root.join("data");
    binary()
        .arg("--data-dir")
        .arg(&data_dir)
        .args(["model", "import"])
        .arg(&artifact_file)
        .arg("--manifest")
        .arg(&manifest_path)
        .assert()
        .success();

    let runtime_set = ArtifactSetManifest::new(vec![
        ArtifactSetMember::new(artifact("runtime"), 10, path("bin/runtime")),
        ArtifactSetMember::new(artifact("runtime license"), 11, path("legal/license.txt")),
        ArtifactSetMember::new(
            artifact("runtime provenance"),
            12,
            path("legal/provenance.txt"),
        ),
    ])
    .expect("runtime set");
    let runtime_package = RuntimePackageManifest::new(
        &runtime_set,
        "ollama",
        "0.32.15",
        None,
        RuntimeTarget::new(
            RuntimeOperatingSystem::Linux,
            RuntimeArchitecture::X86_64,
            RuntimeAbi::LinuxGnuLibc,
        )
        .expect("target"),
        source("runtime"),
        PackageTransformation::Untransformed {
            evidence_digest: digest("runtime unchanged"),
        },
        vec![
            RuntimePackageMember::new(
                artifact("runtime"),
                10,
                path("bin/runtime"),
                vec![RuntimePackageMemberRole::Entrypoint],
                RuntimePackageLoadPolicy::RequiredAtReady,
            ),
            RuntimePackageMember::new(
                artifact("runtime license"),
                11,
                path("legal/license.txt"),
                vec![RuntimePackageMemberRole::LicenseText],
                RuntimePackageLoadPolicy::MustNotBeCodeLoaded,
            ),
            RuntimePackageMember::new(
                artifact("runtime provenance"),
                12,
                path("legal/provenance.txt"),
                vec![RuntimePackageMemberRole::ProvenanceRecord],
                RuntimePackageLoadPolicy::MustNotBeCodeLoaded,
            ),
        ],
    )
    .expect("runtime package");
    let runtime_build = RuntimeBuildIdentity::new_from_package_manifest(
        RuntimeBuildMode::ManagedProcess,
        &runtime_package,
    )
    .expect("runtime build");
    let runtime_state = EffectiveRuntimeState::new(
        &runtime_build,
        EffectiveRuntimeStateInput {
            provider_snapshot_contract: "snapshot".to_owned(),
            provider_snapshot_schema_version: 1,
            provider_snapshot_digest: digest("snapshot"),
            launch_policy_digest: digest("launch"),
            loaded_components_digest: digest("components"),
            effective_configuration_digest: digest("configuration"),
            platform_digest: digest("platform"),
            execution_class_digest: digest("runtime class"),
            isolation_policy_digest: digest("isolation"),
            effective_context_tokens: 8_192,
            compute_backend: ComputeBackend::NativeCpu,
            placement: ExecutionPlacement::CpuOnly,
        },
    )
    .expect("runtime state");

    let model_artifact_id = artifact("model");
    let model_set = ArtifactSetManifest::new(vec![
        ArtifactSetMember::new(artifact("model license"), 10, path("legal/license.txt")),
        ArtifactSetMember::new(
            artifact("model provenance"),
            11,
            path("legal/provenance.txt"),
        ),
        ArtifactSetMember::new(model_artifact_id.clone(), 12, path("model/model.gguf")),
    ])
    .expect("model set");
    let model_package = ModelPackageManifest::new(
        &model_set,
        "gguf",
        1,
        source("model"),
        PackageTransformation::Untransformed {
            evidence_digest: digest("model unchanged"),
        },
        vec![
            ModelPackageMember::new(
                artifact("model license"),
                10,
                path("legal/license.txt"),
                vec![ModelPackageMemberRole::LicenseText],
            ),
            ModelPackageMember::new(
                artifact("model provenance"),
                11,
                path("legal/provenance.txt"),
                vec![ModelPackageMemberRole::ProvenanceRecord],
            ),
            ModelPackageMember::new(
                model_artifact_id.clone(),
                12,
                path("model/model.gguf"),
                vec![ModelPackageMemberRole::ModelWeights],
            ),
        ],
        ModelWeightLayout::Single {
            member: path("model/model.gguf"),
        },
        vec![
            embedded_component(
                EmbeddedModelComponentPurpose::ModelConfiguration,
                "general.architecture",
                "model config",
            ),
            embedded_component(
                EmbeddedModelComponentPurpose::GenerationConfiguration,
                "generation.defaults",
                "generation config",
            ),
            embedded_component(
                EmbeddedModelComponentPurpose::Tokenizer,
                "tokenizer.ggml",
                "tokenizer",
            ),
            embedded_component(
                EmbeddedModelComponentPurpose::PromptTemplate,
                "tokenizer.chat_template",
                "template",
            ),
        ],
    )
    .expect("model package");
    let effective_package = EffectivePackageEvidenceV2::new(
        &model_set,
        &runtime_build,
        &runtime_state,
        EffectivePackageEvidenceV2Input {
            evidence_mode: EffectivePackageEvidenceMode::ManagedImmutablePackage,
            evidence_contract_id: "managed-package".to_owned(),
            evidence_contract_schema_version: 2,
            member_evidence: vec![
                member_evidence(
                    "legal/license.txt",
                    "model license",
                    10,
                    EffectivePackageMemberUseV2::EvidenceOnly {
                        roles: vec![EffectivePackageEvidenceRoleV2::LicenseText],
                    },
                ),
                member_evidence(
                    "legal/provenance.txt",
                    "model provenance",
                    11,
                    EffectivePackageMemberUseV2::EvidenceOnly {
                        roles: vec![EffectivePackageEvidenceRoleV2::ProvenanceRecord],
                    },
                ),
                member_evidence(
                    "model/model.gguf",
                    "model",
                    12,
                    EffectivePackageMemberUseV2::Effective {
                        purposes: vec![
                            EffectivePackageMemberPurpose::ModelWeights,
                            EffectivePackageMemberPurpose::ModelConfiguration,
                            EffectivePackageMemberPurpose::TokenizerModel,
                            EffectivePackageMemberPurpose::PromptTemplate,
                        ],
                    },
                ),
            ],
            artifact_set_completeness_evidence_digest: digest("complete"),
            acquisition_evidence_digest: digest("acquisition"),
            license_review_evidence_digest: digest("license"),
            transformation: PackageTransformationDisposition::Untransformed {
                evidence_digest: digest("binding"),
            },
            runtime_load_closure_evidence_digest: digest("closure"),
            exclusion_isolation_evidence_digest: digest("exclusion"),
        },
    )
    .expect("effective package");

    let relations = GenerationSystemRecordV1Relations {
        runtime_package_manifest: &runtime_package,
        runtime_build: &runtime_build,
        effective_runtime_state: &runtime_state,
        model_artifact_set: &model_set,
        model_package_manifest: &model_package,
        effective_package_evidence_v2: &effective_package,
    };
    let system_input = |strategy: &str| GenerationSystemRecordV1Input {
        runtime_admission_join_id: RuntimeAdmissionJoinId::from_derived_digest(digest("admission")),
        managed_generation_path_id: ManagedGenerationPathId::from_derived_digest(digest("path")),
        frozen_external_component_set_id: FrozenExternalComponentSetId::from_derived_digest(
            digest("frozen"),
        ),
        model_artifact_id: model_artifact_id.clone(),
        static_model_binding_digest: digest("static model"),
        strategy_digest: digest(strategy),
        planner_digest: digest("planner"),
        validator_digest: digest("validator"),
        adapter_digest: digest("adapter"),
        prompt_digest: digest("prompt"),
        output_schema_digest: digest("output schema"),
        request_policy_digest: digest("request policy"),
        language_digest: digest("language"),
        mode_digest: digest("mode"),
        format_digest: digest("format"),
        operating_system_digest: digest("os"),
        architecture_digest: digest("architecture"),
        execution_class_digest: digest("execution class"),
        hardware_envelope_digest: digest("hardware envelope"),
    };
    let system =
        GenerationSystemRecordV1::new(relations, system_input("target")).expect("target system");
    let baseline_system = GenerationSystemRecordV1::new(relations, system_input("baseline"))
        .expect("baseline system");

    let db_path = data_dir.join("artifact-state.sqlite3");
    let mut store =
        ArtifactStateStore::open_existing_writable_exact(&db_path).expect("open writable store");
    store
        .put_artifact_set_manifest(&runtime_set)
        .expect("put runtime set");
    store
        .put_runtime_package_manifest(&runtime_package)
        .expect("put runtime package");
    store
        .put_runtime_build_identity(&runtime_build)
        .expect("put runtime build");
    store
        .put_effective_runtime_state(&runtime_state)
        .expect("put runtime state");
    store
        .put_artifact_set_manifest(&model_set)
        .expect("put model set");
    store
        .put_model_package_manifest(&model_package)
        .expect("put model package");
    for candidate_system in [&system, &baseline_system] {
        store
            .transact_generation_system_foundation_v1(
                GenerationSystemFoundationV1Input {
                    generation_system: candidate_system,
                    relations,
                },
                |_| Ok::<_, ()>(()),
            )
            .expect("persist foundation");
    }
    drop(store);

    let system_digest = system.generation_system_id().digest();
    let baseline_digest = baseline_system.generation_system_id().digest();
    let (qual_id, dec_id, bind_id) =
        seed_fk_complete_schema20_activation(&db_path, system_digest, baseline_digest);

    SeededSchema20Repo {
        data_dir,
        imported_artifact_id: imported_id.digest().as_str().to_owned(),
        model_artifact_id: model_artifact_id.digest().as_str().to_owned(),
        system_id: system_digest.as_str().to_owned(),
        qualification_id: qual_id,
        decision_id: dec_id,
        binding_id: bind_id,
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "seeds complete foreign-key-valid schema-20 parent chain"
)]
fn seed_fk_complete_schema20_activation(
    db_path: &Path,
    system_digest: &Digest,
    baseline_digest: &Digest,
) -> (String, String, String) {
    let system_id = system_digest.as_str();
    let baseline = baseline_digest.as_str();
    let suite = digest("suite");
    let selection_policy = digest("selection-policy");
    let plan = digest("plan");
    let policy = digest("policy");
    let projection = digest("projection");
    let platform = digest("platform-ev");
    let license = digest("license-ev");
    let ledger = digest("ledger-manifest");
    let repeatability = digest("repeatability-manifest");
    let resource = digest("resource-manifest");
    let human = digest("human-manifest");
    let receipt = digest("receipt");

    let mut qual_id_bytes = GENERATION_QUALIFICATION_RECORD_ID_DOMAIN.to_vec();
    qual_id_bytes.extend_from_slice(&1u32.to_be_bytes());
    for item in [
        system_digest,
        baseline_digest,
        &policy,
        &projection,
        &platform,
        &license,
        &receipt,
    ] {
        qual_id_bytes.extend_from_slice(item.as_str().as_bytes());
    }
    qual_id_bytes.push(0);
    let qual_id = Digest::sha256(&qual_id_bytes).as_str().to_owned();
    let qual_json = format!(
        "{{\"schema_version\":1,\"target_generation_system_id\":\"{system_id}\",\"baseline_generation_system_id\":\"{baseline}\",\"operation_policy_id\":\"{}\",\"request_projection_id\":\"{}\",\"platform_evidence_id\":\"{}\",\"license_evidence_id\":\"{}\",\"operation_receipt_id\":\"{}\",\"status\":\"qualified\"}}",
        policy.as_str(),
        projection.as_str(),
        platform.as_str(),
        license.as_str(),
        receipt.as_str(),
    );

    let request_digest = digest("cli-activate-request-1");
    let mut dec_id_bytes = GENERATION_ACTIVATION_DECISION_ID_DOMAIN.to_vec();
    dec_id_bytes.extend_from_slice(&1u32.to_be_bytes());
    dec_id_bytes.push(1);
    dec_id_bytes.extend_from_slice(request_digest.as_str().as_bytes());
    dec_id_bytes.push(1);
    dec_id_bytes.extend_from_slice(qual_id.as_bytes());
    dec_id_bytes.push(1);
    dec_id_bytes.extend_from_slice(system_id.as_bytes());
    let dec_id = Digest::sha256(&dec_id_bytes).as_str().to_owned();
    let dec_json = format!(
        "{{\"schema_version\":1,\"action\":\"activate\",\"request_digest\":\"{}\",\"generation_qualification_id\":\"{qual_id}\",\"target_generation_system_id\":\"{system_id}\"}}",
        request_digest.as_str(),
    );

    let mut bind_id_bytes = ACTIVE_GENERATION_BINDING_ID_DOMAIN.to_vec();
    bind_id_bytes.extend_from_slice(&1u32.to_be_bytes());
    bind_id_bytes.extend_from_slice(dec_id.as_bytes());
    bind_id_bytes.extend_from_slice(qual_id.as_bytes());
    bind_id_bytes.extend_from_slice(system_id.as_bytes());
    let bind_id = Digest::sha256(&bind_id_bytes).as_str().to_owned();
    let bind_json = format!(
        "{{\"schema_version\":1,\"generation_activation_decision_id\":\"{dec_id}\",\"generation_qualification_id\":\"{qual_id}\",\"target_generation_system_id\":\"{system_id}\"}}",
    );

    let stub = b"{\"schema_version\":1}".as_slice();
    let conn = Connection::open(db_path).expect("open sqlite");
    conn.execute_batch("PRAGMA foreign_keys = ON;")
        .expect("enable fk");
    conn.execute(
        "INSERT INTO generation_suite_manifests (generation_suite_manifest_id, case_count, canonical_json)
         VALUES (?1, 1, ?2)",
        params![suite.as_str(), stub],
    )
    .expect("insert suite");
    conn.execute(
        "INSERT INTO candidate_selection_policies (candidate_selection_policy_id, generation_suite_manifest_id, entry_count, canonical_json)
         VALUES (?1, ?2, 1, ?3)",
        params![selection_policy.as_str(), suite.as_str(), stub],
    )
    .expect("insert selection policy");
    conn.execute(
        "INSERT INTO generation_qualification_plans (
             generation_qualification_plan_id, generation_suite_manifest_id,
             candidate_selection_policy_id, repetition_count, generation_system_count,
             planned_attempt_count, canonical_json
         ) VALUES (?1, ?2, ?3, 1, 2, 1, ?4)",
        params![
            plan.as_str(),
            suite.as_str(),
            selection_policy.as_str(),
            stub
        ],
    )
    .expect("insert plan");
    conn.execute(
        "INSERT INTO generation_qualification_plan_systems (
             generation_qualification_plan_id, plan_ordinal, generation_system_id
         ) VALUES (?1, 0, ?2)",
        params![plan.as_str(), system_id],
    )
    .expect("insert plan system");
    conn.execute(
        "INSERT INTO generation_qualification_operation_policies (
             operation_policy_id, generation_qualification_plan_id, suite_manifest_id,
             target_generation_system_id, baseline_generation_system_id, canonical_json
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            policy.as_str(),
            plan.as_str(),
            suite.as_str(),
            system_id,
            baseline,
            stub
        ],
    )
    .expect("insert op policy");
    conn.execute(
        "INSERT INTO generation_qualification_request_projections (
             request_projection_id, operation_policy_id, generation_qualification_plan_id,
             suite_manifest_id, target_generation_system_id, baseline_generation_system_id,
             entry_count, canonical_json
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7)",
        params![
            projection.as_str(),
            policy.as_str(),
            plan.as_str(),
            suite.as_str(),
            system_id,
            baseline,
            stub,
        ],
    )
    .expect("insert projection");
    conn.execute(
        "INSERT INTO generation_qualification_platform_evidence (
             generation_qualification_platform_evidence_id, operation_policy_id,
             request_projection_id, target_generation_system_id, status, reason, canonical_json
         ) VALUES (?1, ?2, ?3, ?4, 'supported', 'reviewed_managed_linux_native_cpu', ?5)",
        params![
            platform.as_str(),
            policy.as_str(),
            projection.as_str(),
            system_id,
            stub
        ],
    )
    .expect("insert platform evidence");
    conn.execute(
        "INSERT INTO generation_qualification_license_evidence (
             generation_qualification_license_evidence_id, operation_policy_id,
             request_projection_id, target_generation_system_id, permission, decision,
             reason, canonical_json
         ) VALUES (?1, ?2, ?3, ?4, 'local_generation', 'local_use_only',
                   'approved_local_generation', ?5)",
        params![
            license.as_str(),
            policy.as_str(),
            projection.as_str(),
            system_id,
            stub
        ],
    )
    .expect("insert license evidence");
    for (table, col, id) in [
        (
            "generation_attempt_ledger_manifests",
            "generation_attempt_ledger_manifest_id",
            ledger.as_str(),
        ),
        (
            "generation_repeatability_evidence_manifests",
            "generation_repeatability_evidence_manifest_id",
            repeatability.as_str(),
        ),
        (
            "generation_resource_evidence_manifests",
            "generation_resource_evidence_manifest_id",
            resource.as_str(),
        ),
        (
            "generation_human_adjudication_evidence_manifests",
            "generation_human_adjudication_evidence_manifest_id",
            human.as_str(),
        ),
    ] {
        conn.execute(
            &format!(
                "INSERT INTO {table} (
                     {col}, generation_system_id, generation_qualification_plan_id,
                     generation_suite_manifest_id, evidence_item_count, status, canonical_json
                 ) VALUES (?1, ?2, ?3, ?4, 1, 'passed', ?5)"
            ),
            params![id, system_id, plan.as_str(), suite.as_str(), stub],
        )
        .expect("insert phase manifest");
    }
    conn.execute(
        "INSERT INTO generation_qualification_operation_receipts (
             generation_qualification_operation_receipt_id, operation_policy_id,
             request_projection_id, generation_qualification_plan_id,
             generation_suite_manifest_id, target_generation_system_id,
             baseline_generation_system_id, generation_qualification_platform_evidence_id,
             generation_qualification_license_evidence_id, generation_attempt_ledger_manifest_id,
             generation_repeatability_evidence_manifest_id,
             generation_resource_evidence_manifest_id,
             generation_human_adjudication_evidence_manifest_id, elapsed_nanoseconds,
             peak_concurrent_attempts, terminal_status, finalization_status, canonical_json
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 1, 1,
                   'completed', 'passed', ?14)",
        params![
            receipt.as_str(),
            policy.as_str(),
            projection.as_str(),
            plan.as_str(),
            suite.as_str(),
            system_id,
            baseline,
            platform.as_str(),
            license.as_str(),
            ledger.as_str(),
            repeatability.as_str(),
            resource.as_str(),
            human.as_str(),
            stub,
        ],
    )
    .expect("insert op receipt");
    conn.execute(
        "INSERT INTO generation_qualification_records (
             generation_qualification_id, target_generation_system_id,
             baseline_generation_system_id, operation_policy_id,
             request_projection_id, generation_qualification_platform_evidence_id,
             generation_qualification_license_evidence_id,
             generation_qualification_operation_receipt_id, status, canonical_json
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'qualified', ?9)",
        params![
            &qual_id,
            system_id,
            baseline,
            policy.as_str(),
            projection.as_str(),
            platform.as_str(),
            license.as_str(),
            receipt.as_str(),
            qual_json.as_bytes(),
        ],
    )
    .expect("insert qual row");
    conn.execute(
        "INSERT INTO generation_activation_decisions (
             generation_activation_decision_id, action,
             generation_qualification_id, target_generation_system_id,
             canonical_json
         ) VALUES (?1, 'activate', ?2, ?3, ?4)",
        params![&dec_id, &qual_id, system_id, dec_json.as_bytes()],
    )
    .expect("insert decision row");
    conn.execute(
        "INSERT INTO active_generation_bindings (
             slot, active_generation_binding_id, generation_activation_decision_id,
             generation_qualification_id, target_generation_system_id, canonical_json
         ) VALUES (1, ?1, ?2, ?3, ?4, ?5)",
        params![&bind_id, &dec_id, &qual_id, system_id, bind_json.as_bytes()],
    )
    .expect("insert binding row");
    let fk_errors: i64 = conn
        .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| {
            row.get(0)
        })
        .expect("foreign key check");
    assert_eq!(fk_errors, 0, "seeded schema-20 repo must be FK-clean");
    (qual_id, dec_id, bind_id)
}

#[test]
fn schema_20_active_binding_is_inspected_by_doctor_and_model() {
    let directory = tempdir().expect("temporary directory");
    let seeded = seed_schema20_repository(directory.path());

    let doctor = binary()
        .arg("--data-dir")
        .arg(&seeded.data_dir)
        .args(["--format", "json", "doctor"])
        .output()
        .expect("run doctor");
    assert!(
        doctor.status.success(),
        "doctor exit={:?} stdout={} stderr={}",
        doctor.status.code(),
        String::from_utf8_lossy(&doctor.stdout),
        String::from_utf8_lossy(&doctor.stderr),
    );
    let doctor_json: Value = serde_json::from_slice(&doctor.stdout).expect("parse doctor json");
    assert_eq!(doctor_json["result"]["marking_assurance"], "unresolved");
    let active = &doctor_json["result"]["repository"]["active_generation"];
    assert_eq!(active["status"], "present");
    assert_eq!(active["invalidation_status"], "not_invalidated");
    assert_eq!(active["active_generation_binding_id"], seeded.binding_id);
    assert_eq!(
        active["generation_activation_decision_id"],
        seeded.decision_id
    );
    assert_eq!(
        active["generation_qualification_id"],
        seeded.qualification_id
    );
    assert_eq!(active["target_generation_system_id"], seeded.system_id);
    assert_eq!(active["artifact_id"], seeded.model_artifact_id);
    assert!(active.get("legacy_v1_generation_binding").is_none());

    binary()
        .arg("--data-dir")
        .arg(&seeded.data_dir)
        .args(["--format", "text", "doctor"])
        .assert()
        .success()
        .stdout(predicate::str::contains("marking_assurance: unresolved"))
        .stdout(predicate::str::contains("active_generation: present"))
        .stdout(predicate::str::contains(
            "active_generation_invalidation_status: not_invalidated",
        ))
        .stdout(predicate::str::contains(format!(
            "active_generation_system_id: {}",
            seeded.system_id
        )))
        .stdout(predicate::str::contains(format!(
            "active_generation_qualification_id: {}",
            seeded.qualification_id
        )))
        .stdout(predicate::str::contains(format!(
            "active_generation_activation_decision_id: {}",
            seeded.decision_id
        )));

    for args in [
        vec!["--format", "json", "model", "list"],
        vec!["--format", "json", "model", "inventory"],
        vec!["--format", "json", "model", "inventory-set"],
        vec![
            "--format",
            "json",
            "model",
            "inspect",
            seeded.imported_artifact_id.as_str(),
        ],
    ] {
        let output = binary()
            .arg("--data-dir")
            .arg(&seeded.data_dir)
            .args(&args)
            .output()
            .expect("run model command");
        assert!(output.status.success(), "args={args:?}");
        let json: Value = serde_json::from_slice(&output.stdout).expect("parse model json");
        let ag = &json["result"]["active_generation"];
        assert_eq!(ag["status"], "present", "args={args:?}");
        assert_eq!(
            ag["invalidation_status"], "not_invalidated",
            "args={args:?}"
        );
        assert_eq!(ag["target_generation_system_id"], seeded.system_id);
        assert_eq!(ag["generation_qualification_id"], seeded.qualification_id);
        assert_eq!(ag["generation_activation_decision_id"], seeded.decision_id);
    }
}

#[test]
fn schema_20_active_binding_fails_closed_for_rewrite_and_artifact_mismatch() {
    let directory = tempdir().expect("temporary directory");
    let seeded = seed_schema20_repository(directory.path());

    let source_doc = directory.path().join("source.txt");
    let output_doc = directory.path().join("out.txt");
    fs::write(&source_doc, "Hello world\n").expect("write source");
    let expected_reason = if cfg!(target_os = "linux") {
        "unreviewed_runtime_policy"
    } else {
        "unsupported_host_platform"
    };
    binary()
        .arg("--data-dir")
        .arg(&seeded.data_dir)
        .args(["--format", "json", "rewrite"])
        .arg(&source_doc)
        .arg("--output")
        .arg(&output_doc)
        .assert()
        .code(3)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("\"code\": \"policy_refusal\""))
        .stderr(predicate::str::contains(format!(
            "\"reason\": \"{expected_reason}\""
        )))
        .stderr(predicate::str::contains("Hello world").not());
    assert!(!output_doc.exists());

    let wrong_id = "0".repeat(64);
    binary()
        .arg("--data-dir")
        .arg(&seeded.data_dir)
        .args(["--format", "json", "rewrite", "--artifact-id", &wrong_id])
        .arg(&source_doc)
        .assert()
        .code(4)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("\"code\": \"unsupported\""));
}

#[test]
fn invalidated_schema_20_binding_is_surfaced_by_doctor_and_refused_by_rewrite() {
    let directory = tempdir().expect("temporary directory");
    let seeded = seed_schema20_repository(directory.path());

    let db_path = seeded.data_dir.join("artifact-state.sqlite3");
    let conn = Connection::open(&db_path).expect("open sqlite");
    let inv_id = digest("cli-invalidation");
    let inv_json = serde_json::to_vec(&serde_json::json!({
        "schema_version": 1,
        "generation_qualification_id": seeded.qualification_id,
    }))
    .expect("inv json");
    conn.execute(
        "INSERT INTO generation_qualification_invalidations (
             generation_qualification_invalidation_id,
             generation_qualification_id,
             canonical_json
         ) VALUES (?1, ?2, ?3)",
        params![inv_id.as_str(), &seeded.qualification_id, inv_json],
    )
    .expect("insert invalidation");
    drop(conn);

    let doctor = binary()
        .arg("--data-dir")
        .arg(&seeded.data_dir)
        .args(["--format", "json", "doctor"])
        .output()
        .expect("run doctor");
    assert!(
        doctor.status.success(),
        "doctor exit={:?} stdout={} stderr={}",
        doctor.status.code(),
        String::from_utf8_lossy(&doctor.stdout),
        String::from_utf8_lossy(&doctor.stderr),
    );
    let doctor_json: Value = serde_json::from_slice(&doctor.stdout).expect("parse doctor json");
    let active = &doctor_json["result"]["repository"]["active_generation"];
    assert_eq!(active["status"], "invalidated");
    assert_eq!(active["invalidation_status"], "invalidated");
    assert_eq!(
        active["generation_qualification_id"],
        seeded.qualification_id
    );
    assert_eq!(active["target_generation_system_id"], seeded.system_id);

    let source_doc = directory.path().join("source.txt");
    fs::write(&source_doc, "Hello world\n").expect("write source");
    binary()
        .arg("--data-dir")
        .arg(&seeded.data_dir)
        .args(["--format", "json", "rewrite"])
        .arg(&source_doc)
        .assert()
        .code(3)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("\"code\": \"policy_refusal\""))
        .stderr(predicate::str::contains(
            "\"reason\": \"active_generation_invalidated\"",
        ));
}

#[test]
fn corrupt_schema_20_binding_is_surfaced_by_doctor_and_refused_by_rewrite() {
    let directory = tempdir().expect("temporary directory");
    let seeded = seed_schema20_repository(directory.path());

    let db_path = seeded.data_dir.join("artifact-state.sqlite3");
    let conn = Connection::open(&db_path).expect("open sqlite");
    conn.execute(
        "UPDATE active_generation_bindings SET canonical_json = X'7B7D' WHERE slot = 1",
        [],
    )
    .expect("corrupt slot 1");
    drop(conn);

    let doctor = binary()
        .arg("--data-dir")
        .arg(&seeded.data_dir)
        .args(["--format", "json", "doctor"])
        .output()
        .expect("run doctor");
    assert!(
        doctor.status.success(),
        "doctor exit={:?} stdout={} stderr={}",
        doctor.status.code(),
        String::from_utf8_lossy(&doctor.stdout),
        String::from_utf8_lossy(&doctor.stderr),
    );
    let doctor_json: Value = serde_json::from_slice(&doctor.stdout).expect("parse doctor json");
    let active = &doctor_json["result"]["repository"]["active_generation"];
    assert_eq!(active["status"], "corrupt");
    assert_eq!(active["invalidation_status"], "unknown");

    let source_doc = directory.path().join("source.txt");
    fs::write(&source_doc, "Hello world\n").expect("write source");
    binary()
        .arg("--data-dir")
        .arg(&seeded.data_dir)
        .args(["--format", "json", "rewrite"])
        .arg(&source_doc)
        .assert()
        .code(3)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("\"code\": \"policy_refusal\""))
        .stderr(predicate::str::contains(
            "\"reason\": \"active_generation_corrupt\"",
        ));
}
