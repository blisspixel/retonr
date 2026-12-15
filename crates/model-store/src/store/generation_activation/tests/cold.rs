use rewrite_model::{
    GenerationQualificationInvalidationV1, GenerationQualificationInvalidationV1Relations,
    GenerationQualificationStatusV1,
};
use rewrite_types::Digest;

use super::super::ActiveGenerationBindingLoadError;
use super::{
    activate_pair, commit_activate, commit_deactivate, deactivate_decision, qualified_session,
};
use crate::store::generation_qualification_invalidation::GenerationQualificationInvalidationV1Input;

#[test]
fn cold_loader_returns_none_when_empty_and_valid_snapshot_when_active() {
    let mut session = qualified_session(true);
    assert_eq!(
        session
            .store()
            .load_active_generation_binding_v1()
            .expect("empty slot 1"),
        None
    );

    let (activate, binding) = activate_pair(&session.record, "cold-load-valid");
    commit_activate(&mut session, &activate, &binding);

    let snapshot = session
        .store()
        .load_active_generation_binding_v1()
        .expect("cold load active binding")
        .expect("active binding snapshot");

    assert_eq!(
        snapshot.active_generation_binding_id(),
        binding.active_generation_binding_id()
    );
    assert_eq!(
        snapshot.generation_activation_decision_id(),
        activate.generation_activation_decision_id()
    );
    assert_eq!(
        snapshot.generation_qualification_id(),
        session.record.generation_qualification_id()
    );
    assert_eq!(
        snapshot.target_generation_system_id(),
        session.record.target_generation_system_id()
    );
    assert_eq!(
        snapshot.baseline_generation_system_id(),
        session.record.baseline_generation_system_id()
    );
    assert_eq!(
        snapshot.operation_policy_id(),
        session.record.operation_policy_id()
    );
    assert_eq!(
        snapshot.request_projection_id(),
        session.record.request_projection_id()
    );
    assert_eq!(
        snapshot.platform_evidence_id(),
        session.record.platform_evidence_id()
    );
    assert_eq!(
        snapshot.license_evidence_id(),
        session.record.license_evidence_id()
    );
    assert_eq!(
        snapshot.operation_receipt_id(),
        session.record.operation_receipt_id()
    );
    assert_eq!(
        snapshot.qualification_status(),
        GenerationQualificationStatusV1::Qualified
    );
    assert!(!snapshot.is_invalidated());
    assert_snapshot_foundation(&snapshot, &session.judge.cohort.fixture.systems[0]);

    let deactivate = deactivate_decision("cold-load-deactivate");
    commit_deactivate(&mut session, &deactivate, Some(&binding));
    assert_eq!(
        session
            .store()
            .load_active_generation_binding_v1()
            .expect("empty after deactivate"),
        None
    );
}

fn assert_snapshot_foundation(
    snapshot: &super::super::VerifiedActiveGenerationBindingSnapshot,
    expected_system: &rewrite_model::GenerationSystemRecordV1,
) {
    assert_eq!(snapshot.generation_system(), expected_system);
    assert_eq!(
        snapshot
            .effective_runtime_state()
            .effective_runtime_state_id(),
        *snapshot.generation_system().effective_runtime_state_id()
    );
    assert_eq!(
        snapshot.runtime_build().runtime_build_id(),
        *snapshot.generation_system().runtime_build_id()
    );
    assert_eq!(
        snapshot
            .runtime_package_manifest()
            .runtime_package_manifest_id(),
        *snapshot.generation_system().runtime_package_manifest_id()
    );
    assert_eq!(
        snapshot
            .model_package_manifest()
            .model_package_manifest_id(),
        *snapshot.generation_system().model_package_manifest_id()
    );
    assert_eq!(
        snapshot.model_artifact_set().artifact_set_id(),
        *snapshot.generation_system().model_artifact_set_id()
    );
    assert_eq!(
        snapshot
            .effective_package_evidence_v2()
            .effective_package_evidence_v2_id(),
        *snapshot
            .generation_system()
            .effective_package_evidence_v2_id()
    );
    let debug = format!("{snapshot:?}");
    assert!(debug.contains("VerifiedActiveGenerationBindingSnapshot"));
}

#[test]
fn cold_loader_returns_typed_invalidation_error_after_qualification_invalidation() {
    let mut session = qualified_session(true);
    let (activate, binding) = activate_pair(&session.record, "cold-load-invalidated");
    commit_activate(&mut session, &activate, &binding);

    let invalidation = GenerationQualificationInvalidationV1::new(
        &GenerationQualificationInvalidationV1Relations {
            qualification_record: &session.record,
        },
    )
    .expect("invalidation");
    session
        .store_mut()
        .transact_generation_qualification_invalidation_v1(
            GenerationQualificationInvalidationV1Input {
                invalidation: &invalidation,
            },
            || Ok::<_, ()>(()),
        )
        .expect("persist invalidation");

    let error = session
        .store()
        .load_active_generation_binding_v1()
        .expect_err("invalidated qualification must fail cold load");
    match error {
        ActiveGenerationBindingLoadError::QualificationInvalidated {
            active_generation_binding_id,
            generation_activation_decision_id,
            generation_qualification_id,
            target_generation_system_id,
        } => {
            assert_eq!(
                &active_generation_binding_id,
                binding.active_generation_binding_id()
            );
            assert_eq!(
                &generation_activation_decision_id,
                activate.generation_activation_decision_id()
            );
            assert_eq!(
                &generation_qualification_id,
                session.record.generation_qualification_id()
            );
            assert_eq!(
                &target_generation_system_id,
                session.record.target_generation_system_id()
            );
        }
        other => panic!("expected QualificationInvalidated, got {other:?}"),
    }
}

#[test]
fn cold_loader_rejects_corrupt_binding_and_decision_rows() {
    // 1. Corrupt active_generation_bindings canonical_json (non-canonical whitespace).
    {
        let mut session = qualified_session(true);
        let (activate, binding) = activate_pair(&session.record, "corrupt-binding-json");
        commit_activate(&mut session, &activate, &binding);
        let mut bytes = serde_json::to_vec(&binding).expect("binding json");
        bytes.push(b' ');
        session
            .store()
            .connection()
            .execute(
                "UPDATE active_generation_bindings SET canonical_json = ?1 WHERE slot = 1",
                [bytes],
            )
            .expect("corrupt binding json");
        assert!(matches!(
            session.store().load_active_generation_binding_v1(),
            Err(ActiveGenerationBindingLoadError::CorruptRecord)
        ));
    }

    // 2. Tampered active_generation_binding_id column.
    {
        let mut session = qualified_session(true);
        let (activate, binding) = activate_pair(&session.record, "tampered-binding-id");
        commit_activate(&mut session, &activate, &binding);
        let forged_id = Digest::sha256(b"forged-binding-id");
        session
            .store()
            .connection()
            .execute(
                "UPDATE active_generation_bindings SET active_generation_binding_id = ?1 WHERE slot = 1",
                [forged_id.as_str()],
            )
            .expect("tamper binding id");
        assert!(matches!(
            session.store().load_active_generation_binding_v1(),
            Err(ActiveGenerationBindingLoadError::CorruptRecord)
        ));
    }

    // 3. Decision row mutated to non-canonical JSON.
    {
        let mut session = qualified_session(true);
        let (activate, binding) = activate_pair(&session.record, "corrupt-decision-json");
        commit_activate(&mut session, &activate, &binding);
        let mut bytes = serde_json::to_vec(&activate).expect("decision json");
        bytes.push(b'\n');
        session
            .store()
            .connection()
            .execute(
                "UPDATE generation_activation_decisions SET canonical_json = ?1
                 WHERE generation_activation_decision_id = ?2",
                rusqlite::params![
                    bytes,
                    activate
                        .generation_activation_decision_id()
                        .digest()
                        .as_str()
                ],
            )
            .expect("corrupt decision json");
        assert!(matches!(
            session.store().load_active_generation_binding_v1(),
            Err(ActiveGenerationBindingLoadError::CorruptRecord)
        ));
    }
}

#[test]
fn cold_loader_rejects_tampered_qualification_and_missing_system() {
    // 1. Qualification record status tampered to rejected.
    {
        let mut session = qualified_session(true);
        let (activate, binding) = activate_pair(&session.record, "tampered-qual-status");
        commit_activate(&mut session, &activate, &binding);
        session
            .store()
            .connection()
            .execute(
                "UPDATE generation_qualification_records SET status = 'rejected'
                 WHERE generation_qualification_id = ?1",
                [session
                    .record
                    .generation_qualification_id()
                    .digest()
                    .as_str()],
            )
            .expect("tamper qualification status");
        assert!(matches!(
            session.store().load_active_generation_binding_v1(),
            Err(ActiveGenerationBindingLoadError::CorruptRecord)
        ));
    }

    // 2. Missing target generation_system_record (FK disabled corruption).
    {
        let mut session = qualified_session(true);
        let (activate, binding) = activate_pair(&session.record, "missing-target-system");
        commit_activate(&mut session, &activate, &binding);
        session
            .store()
            .connection()
            .execute_batch("PRAGMA foreign_keys = OFF;")
            .expect("disable fk");
        session
            .store()
            .connection()
            .execute(
                "DELETE FROM generation_system_records WHERE generation_system_id = ?1",
                [session
                    .record
                    .target_generation_system_id()
                    .digest()
                    .as_str()],
            )
            .expect("delete target system");
        session
            .store()
            .connection()
            .execute_batch("PRAGMA foreign_keys = ON;")
            .expect("enable fk");
        assert!(matches!(
            session.store().load_active_generation_binding_v1(),
            Err(ActiveGenerationBindingLoadError::MissingParent)
        ));
    }
}
