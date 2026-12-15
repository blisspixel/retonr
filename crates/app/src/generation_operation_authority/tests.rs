use std::{
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

use rewrite_model::ArtifactId;
use rewrite_types::CancellationToken;

use super::{GenerationOperationError, GenerationOperationGate};

#[path = "tests/drift.rs"]
mod drift;
#[path = "tests/support.rs"]
pub(crate) mod support;

use support::{ActiveSchema20Harness, CleanupTelemetry, ConfigurableTestWorker, digest};

#[test]
fn happy_path_admits_revalidates_executes_once_and_runs_uncancelled_cleanup() {
    let mut harness = ActiveSchema20Harness::new(true);
    let telemetry = CleanupTelemetry::new();
    let expected_state = harness.expected_worker_state();
    let request = harness.valid_request();
    let cancellation = CancellationToken::new();

    let worker = ConfigurableTestWorker::healthy(expected_state, telemetry.clone());
    let mut authority = GenerationOperationGate::admit_for_test(
        &harness.repository,
        &mut harness.inner.runtime.runtime_package,
        &harness.inner.model_lease,
        &harness.inner.runtime.admitted,
        &harness.inner.runtime.path,
        Box::new(worker),
        Some(Instant::now() + Duration::from_secs(30)),
        &cancellation,
    )
    .expect("admit healthy operation");

    assert_eq!(
        authority.active_generation_binding_id().digest().as_str(),
        harness.binding_id_hex
    );
    assert_eq!(
        authority
            .generation_activation_decision_id()
            .digest()
            .as_str(),
        harness.decision_id_hex
    );
    assert_eq!(
        authority.generation_qualification_id().digest().as_str(),
        harness.qualification_id_hex
    );
    assert_eq!(
        authority.target_generation_system_id(),
        harness.system.generation_system_id()
    );
    assert_eq!(
        authority.effective_runtime_state_id(),
        harness.system.effective_runtime_state_id()
    );
    assert_eq!(authority.model_artifact_id(), &harness.model_artifact_id);
    assert!(!authority.is_invalidated());

    let debug = format!("{authority:?}");
    assert!(debug.contains("GenerationOperationAuthority"));
    assert!(!debug.contains("Hello world"));

    let request_debug = format!("{request:?}");
    assert!(request_debug.contains("GenerationOperationRequest"));
    assert!(!request_debug.contains("Hello world"));

    authority
        .revalidate(&cancellation)
        .expect("pre-traffic revalidation passes");

    let batch = authority
        .execute_single_batch(&request, &cancellation)
        .expect("execute single batch");

    assert_eq!(
        batch.active_generation_binding_id().digest().as_str(),
        harness.binding_id_hex
    );
    assert_eq!(
        batch.generation_qualification_id().digest().as_str(),
        harness.qualification_id_hex
    );
    assert_eq!(
        batch.target_generation_system_id(),
        harness.system.generation_system_id()
    );
    assert_eq!(
        batch.effective_runtime_state_id(),
        harness.system.effective_runtime_state_id()
    );
    assert_eq!(batch.candidates().len(), 1);
    let batch_debug = format!("{batch:?}");
    assert!(batch_debug.contains("VerifiedGenerationOperationBatch"));
    assert!(!batch_debug.contains("Hello, world."));
    let candidates = batch.into_candidates();
    assert_eq!(candidates[0].text, "Hello, world.");

    assert_eq!(telemetry.generate_calls.load(Ordering::SeqCst), 1);
    assert_eq!(telemetry.close_calls.load(Ordering::SeqCst), 1);
    assert!(telemetry.close_saw_uncancelled_token.load(Ordering::SeqCst));
}

#[test]
fn admission_rejects_missing_invalidated_and_corrupt_bindings_with_cleanup() {
    let cancellation = CancellationToken::new();

    // 1. Empty slot 1 -> NoActiveBinding + cleanup still runs.
    {
        let mut harness = ActiveSchema20Harness::new(false);
        let telemetry = CleanupTelemetry::new();
        let worker =
            ConfigurableTestWorker::healthy(harness.expected_worker_state(), telemetry.clone());
        let error = GenerationOperationGate::admit_for_test(
            &harness.repository,
            &mut harness.inner.runtime.runtime_package,
            &harness.inner.model_lease,
            &harness.inner.runtime.admitted,
            &harness.inner.runtime.path,
            Box::new(worker),
            None,
            &cancellation,
        )
        .expect_err("empty slot must fail admission");
        assert_eq!(error, GenerationOperationError::NoActiveBinding);
        assert_eq!(telemetry.close_calls.load(Ordering::SeqCst), 1);
    }

    // 2. Invalidated qualification -> BindingInvalidated + cleanup.
    {
        let mut harness = ActiveSchema20Harness::new(true);
        harness.invalidate_active_qualification();
        let telemetry = CleanupTelemetry::new();
        let worker =
            ConfigurableTestWorker::healthy(harness.expected_worker_state(), telemetry.clone());
        let error = GenerationOperationGate::admit_for_test(
            &harness.repository,
            &mut harness.inner.runtime.runtime_package,
            &harness.inner.model_lease,
            &harness.inner.runtime.admitted,
            &harness.inner.runtime.path,
            Box::new(worker),
            None,
            &cancellation,
        )
        .expect_err("invalidated binding must fail admission");
        assert_eq!(error, GenerationOperationError::BindingInvalidated);
        assert_eq!(telemetry.close_calls.load(Ordering::SeqCst), 1);
    }

    // 3. Corrupt slot 1 -> BindingCorrupt + cleanup.
    {
        let mut harness = ActiveSchema20Harness::new(true);
        harness.corrupt_slot_one();
        let telemetry = CleanupTelemetry::new();
        let worker =
            ConfigurableTestWorker::healthy(harness.expected_worker_state(), telemetry.clone());
        let error = GenerationOperationGate::admit_for_test(
            &harness.repository,
            &mut harness.inner.runtime.runtime_package,
            &harness.inner.model_lease,
            &harness.inner.runtime.admitted,
            &harness.inner.runtime.path,
            Box::new(worker),
            None,
            &cancellation,
        )
        .expect_err("corrupt binding must fail admission");
        assert_eq!(error, GenerationOperationError::BindingCorrupt);
        assert_eq!(telemetry.close_calls.load(Ordering::SeqCst), 1);
    }
}

#[test]
fn admission_rejects_mismatched_state_foreign_authority_cancel_and_deadline() {
    let cancellation = CancellationToken::new();

    // 1. Effective-state mismatch -> EffectiveStateMismatch + cleanup.
    {
        let mut harness = ActiveSchema20Harness::new(true);
        let telemetry = CleanupTelemetry::new();
        let mut bad_state = harness.expected_worker_state();
        bad_state.model_artifact_id = ArtifactId::from_digest(digest("wrong-model-weight"));
        let worker = ConfigurableTestWorker::healthy(bad_state, telemetry.clone());
        let error = GenerationOperationGate::admit_for_test(
            &harness.repository,
            &mut harness.inner.runtime.runtime_package,
            &harness.inner.model_lease,
            &harness.inner.runtime.admitted,
            &harness.inner.runtime.path,
            Box::new(worker),
            None,
            &cancellation,
        )
        .expect_err("mismatched effective state must fail admission");
        assert_eq!(error, GenerationOperationError::EffectiveStateMismatch);
        assert_eq!(telemetry.close_calls.load(Ordering::SeqCst), 1);
    }

    // 2. Foreign admitted runtime authority -> AdmissionAuthorityMismatch + cleanup.
    {
        let mut harness = ActiveSchema20Harness::new(true);
        let foreign_frozen = crate::candidate_attempt_precursor::tests::support::frozen_with_label(
            &harness.inner.runtime.runtime_manifest,
            "foreign process",
        );
        let foreign_admitted =
            crate::VerifiedAdmittedRuntime::exact_candidate_precursor_test_fixture(
                &harness.inner.runtime.runtime_manifest,
                foreign_frozen.frozen_set_id().clone(),
            );
        let telemetry = CleanupTelemetry::new();
        let worker =
            ConfigurableTestWorker::healthy(harness.expected_worker_state(), telemetry.clone());
        let error = GenerationOperationGate::admit_for_test(
            &harness.repository,
            &mut harness.inner.runtime.runtime_package,
            &harness.inner.model_lease,
            &foreign_admitted,
            &harness.inner.runtime.path,
            Box::new(worker),
            None,
            &cancellation,
        )
        .expect_err("foreign admission authority must fail");
        assert_eq!(error, GenerationOperationError::AdmissionAuthorityMismatch);
        assert_eq!(telemetry.close_calls.load(Ordering::SeqCst), 1);
    }

    // 3. Cancelled admission still runs uncancelled cleanup with a fresh token.
    {
        let mut harness = ActiveSchema20Harness::new(true);
        let cancelled = CancellationToken::new();
        cancelled.cancel();
        let telemetry = CleanupTelemetry::new();
        let worker =
            ConfigurableTestWorker::healthy(harness.expected_worker_state(), telemetry.clone());
        let error = GenerationOperationGate::admit_for_test(
            &harness.repository,
            &mut harness.inner.runtime.runtime_package,
            &harness.inner.model_lease,
            &harness.inner.runtime.admitted,
            &harness.inner.runtime.path,
            Box::new(worker),
            None,
            &cancelled,
        )
        .expect_err("cancelled admission must fail");
        assert_eq!(error, GenerationOperationError::Cancelled);
        assert_eq!(telemetry.close_calls.load(Ordering::SeqCst), 1);
        assert!(telemetry.close_saw_uncancelled_token.load(Ordering::SeqCst));
    }

    // 4. Expired deadline fails admission with DeadlineExceeded + cleanup.
    {
        let mut harness = ActiveSchema20Harness::new(true);
        let telemetry = CleanupTelemetry::new();
        let worker =
            ConfigurableTestWorker::healthy(harness.expected_worker_state(), telemetry.clone());
        let error = GenerationOperationGate::admit_for_test(
            &harness.repository,
            &mut harness.inner.runtime.runtime_package,
            &harness.inner.model_lease,
            &harness.inner.runtime.admitted,
            &harness.inner.runtime.path,
            Box::new(worker),
            Some(Instant::now()),
            &cancellation,
        )
        .expect_err("expired deadline must fail");
        assert_eq!(error, GenerationOperationError::DeadlineExceeded);
        assert_eq!(telemetry.close_calls.load(Ordering::SeqCst), 1);
    }
}
