use std::path::Path;

use rewrite_model::{
    GenerationQualificationOperationPolicyV1, GenerationQualificationOperationPolicyV1Input,
    GenerationQualificationPlanV1, GenerationQualificationRequestProjectionEntryV1Input,
    GenerationQualificationRequestProjectionV1, PlannedCandidateAttemptV1,
};
use rewrite_model_store::{
    ArtifactStateStore, GenerationQualificationPlanFoundationV1Input,
    GenerationQualificationPreregistrationV1Input, GenerationSystemFoundationV1Input,
};
use rewrite_types::Digest;

use crate::generation_api::qualification_request_fixture_support as req_support;

#[expect(
    clippy::too_many_arguments,
    reason = "persists one complete exact schema-9 preregistration closure for tests"
)]
pub(super) fn persist_preregistration(
    store: &mut ArtifactStateStore,
    fixture: &req_support::Fixture,
    plan: &GenerationQualificationPlanV1,
    attempts: &[PlannedCandidateAttemptV1],
    selection_policy: &rewrite_model::CandidateSelectionPolicyV1,
    policy: &GenerationQualificationOperationPolicyV1,
    policy_input: &GenerationQualificationOperationPolicyV1Input,
    projection: &GenerationQualificationRequestProjectionV1,
    entry_inputs: &[GenerationQualificationRequestProjectionEntryV1Input],
) {
    let relations = fixture.operation_relations(plan, attempts);
    for system in [relations.target_system, relations.baseline_system] {
        store
            .put_artifact_set_manifest(&fixture.runtime.runtime.runtime_set)
            .expect("runtime set");
        store
            .put_runtime_package_manifest(system.relations.runtime_package_manifest)
            .expect("runtime manifest");
        store
            .put_runtime_build_identity(system.relations.runtime_build)
            .expect("runtime build");
        store
            .put_effective_runtime_state(system.relations.effective_runtime_state)
            .expect("runtime state");
        store
            .put_artifact_set_manifest(system.relations.model_artifact_set)
            .expect("model set");
        store
            .put_model_package_manifest(system.relations.model_package_manifest)
            .expect("model manifest");
        store
            .transact_generation_system_foundation_v1(
                GenerationSystemFoundationV1Input {
                    generation_system: system.generation_system,
                    relations: system.relations,
                },
                |_| Ok::<_, &str>(()),
            )
            .expect("system foundation");
    }
    let mut systems = vec![
        fixture.builder.generation_system().clone(),
        fixture.baseline_builder.generation_system().clone(),
    ];
    systems.sort_unstable_by(|left, right| {
        left.generation_system_id()
            .digest()
            .as_str()
            .cmp(right.generation_system_id().digest().as_str())
    });
    store
        .transact_generation_qualification_plan_foundation_v1(
            GenerationQualificationPlanFoundationV1Input {
                clusters: std::slice::from_ref(&fixture.cluster),
                deterministic_case_contracts: std::slice::from_ref(&fixture.deterministic_contract),
                cases: std::slice::from_ref(&fixture.case),
                suite: &fixture.suite,
                repetitions: std::slice::from_ref(&fixture.repetition),
                generation_systems: &systems,
                planned_attempts: attempts,
                candidate_selection_policy: selection_policy,
                plan,
            },
            |_| Ok::<_, &str>(()),
        )
        .expect("plan foundation");
    store
        .transact_generation_qualification_preregistration(
            GenerationQualificationPreregistrationV1Input {
                operation_policy: policy,
                operation_policy_relations: relations,
                operation_policy_input: policy_input,
                request_projection: projection,
                request_projection_entry_inputs: entry_inputs,
            },
            || Ok::<_, &str>(()),
            |_| Ok(()),
        )
        .expect("preregistration");
}

pub(super) fn insert_completed_attempt_without_bundle_dir(
    db_path: &Path,
    precursor_id: &str,
    plan_id: &str,
    attempt_id: &str,
    bundle_hex: &str,
    evidence_root_id: &str,
) {
    let managed_id = Digest::sha256(b"managed-mismatch");
    let response_id = Digest::sha256(b"response-mismatch");
    let cleanup_id = Digest::sha256(b"cleanup-mismatch");
    let conn = rusqlite::Connection::open(db_path).expect("open sqlite");
    conn.execute("PRAGMA foreign_keys = OFF", [])
        .expect("disable fk for mismatch injection");
    insert_managed_and_bundle_rows(
        &conn,
        precursor_id,
        bundle_hex,
        managed_id.as_str(),
        response_id.as_str(),
        cleanup_id.as_str(),
    );
    insert_storage_receipt_and_attempt_rows(
        &conn,
        precursor_id,
        plan_id,
        attempt_id,
        bundle_hex,
        evidence_root_id,
        managed_id.as_str(),
        cleanup_id.as_str(),
    );
}

fn insert_managed_and_bundle_rows(
    conn: &rusqlite::Connection,
    precursor_id: &str,
    bundle_hex: &str,
    managed_id: &str,
    response_id: &str,
    cleanup_id: &str,
) {
    conn.execute(
        "INSERT INTO managed_candidate_generation_evidence (
            managed_candidate_generation_evidence_id,
            candidate_generation_attempt_precursor_id,
            bracket_observation_v1_id, effective_package_evidence_v2_id,
            effective_runtime_state_id, effective_runtime_state_join_id,
            generation_request_binding_id, structured_request_binding_id,
            response_id, canonical_json
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, X'7B7D')",
        rusqlite::params![
            managed_id,
            precursor_id,
            Digest::sha256(b"bracket-mismatch").as_str(),
            Digest::sha256(b"pkg-mismatch").as_str(),
            Digest::sha256(b"rt-state-mismatch").as_str(),
            Digest::sha256(b"rt-join-mismatch").as_str(),
            Digest::sha256(b"req-bind-mismatch").as_str(),
            Digest::sha256(b"struct-bind-mismatch").as_str(),
            response_id,
        ],
    )
    .expect("insert managed");
    conn.execute(
        "INSERT INTO candidate_generation_cleanup_records (
            candidate_generation_cleanup_id,
            candidate_generation_attempt_precursor_id,
            managed_candidate_generation_evidence_id, canonical_json
        ) VALUES (?1, ?2, ?3, X'7B7D')",
        rusqlite::params![cleanup_id, precursor_id, managed_id],
    )
    .expect("insert cleanup");
    conn.execute(
        "INSERT INTO generation_evidence_bundles (
            candidate_generation_evidence_bundle_id,
            candidate_generation_attempt_precursor_id,
            managed_candidate_generation_evidence_id,
            response_id, candidate_generation_cleanup_id, canonical_json
        ) VALUES (?1, ?2, ?3, ?4, ?5, X'7B7D')",
        rusqlite::params![
            bundle_hex,
            precursor_id,
            managed_id,
            response_id,
            cleanup_id
        ],
    )
    .expect("insert bundle");
}

#[expect(
    clippy::too_many_arguments,
    reason = "inserts storage, readback, receipt, and attempt rows for mismatch test"
)]
fn insert_storage_receipt_and_attempt_rows(
    conn: &rusqlite::Connection,
    precursor_id: &str,
    plan_id: &str,
    attempt_id: &str,
    bundle_hex: &str,
    evidence_root_id: &str,
    managed_id: &str,
    cleanup_id: &str,
) {
    let readback_id = Digest::sha256(b"readback-mismatch");
    let receipt_id = Digest::sha256(b"receipt-mismatch");
    let attempt_record_id = Digest::sha256(b"attempt-record-mismatch");
    let relative_ref = format!("bundles/v1/{plan_id}/{attempt_id}/{bundle_hex}");
    conn.execute(
        "INSERT INTO generation_evidence_bundle_storage (
            candidate_generation_evidence_bundle_id, generation_qualification_plan_id,
            planned_candidate_attempt_id, storage_root_id, relative_reference,
            maximum_tree_entries, maximum_tree_depth, maximum_aggregate_bytes
        ) VALUES (?1, ?2, ?3, ?4, ?5, 64, 8, 65536)",
        rusqlite::params![
            bundle_hex,
            plan_id,
            attempt_id,
            evidence_root_id,
            relative_ref
        ],
    )
    .expect("insert storage");
    conn.execute(
        "INSERT INTO generation_evidence_bundle_readbacks (
            candidate_generation_evidence_bundle_readback_id,
            candidate_generation_evidence_bundle_id, canonical_json
        ) VALUES (?1, ?2, X'7B7D')",
        rusqlite::params![readback_id.as_str(), bundle_hex],
    )
    .expect("insert readback");
    conn.execute(
        "INSERT INTO candidate_generation_receipts (
            candidate_generation_receipt_id, generation_qualification_plan_id,
            planned_candidate_attempt_id, candidate_generation_attempt_precursor_id,
            managed_candidate_generation_evidence_id, candidate_generation_cleanup_id,
            candidate_generation_evidence_bundle_id,
            candidate_generation_evidence_bundle_readback_id, canonical_json
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, X'7B7D')",
        rusqlite::params![
            receipt_id.as_str(),
            plan_id,
            attempt_id,
            precursor_id,
            managed_id,
            cleanup_id,
            bundle_hex,
            readback_id.as_str(),
        ],
    )
    .expect("insert receipt");
    conn.execute(
        "INSERT INTO candidate_generation_attempt_records (
            candidate_generation_attempt_record_id, generation_qualification_plan_id,
            planned_candidate_attempt_id, outcome,
            candidate_generation_attempt_precursor_id,
            candidate_generation_receipt_id, canonical_json
        ) VALUES (?1, ?2, ?3, 'completed', ?4, ?5, X'7B7D')",
        rusqlite::params![
            attempt_record_id.as_str(),
            plan_id,
            attempt_id,
            precursor_id,
            receipt_id.as_str(),
        ],
    )
    .expect("insert completed attempt");
}
