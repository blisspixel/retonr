use std::sync::atomic::Ordering;

use rewrite_types::CancellationToken;

use super::super::worker::TestWorkerError;
use super::super::{
    GenerationOperationCleanupError, GenerationOperationError, GenerationOperationGate,
};
use super::support::{
    ActiveSchema20Harness, CleanupTelemetry, ConfigurableTestWorker, clear_slot_one_at, digest,
    sample_candidate,
};

#[test]
fn mid_operation_lease_drift_discards_candidates_and_preserves_cleanup() {
    let cancellation = CancellationToken::new();

    // 1. Runtime lease drift mid-operation discards candidates and preserves both errors.
    {
        let mut harness = ActiveSchema20Harness::new(true);
        let drift_path = harness.inner.runtime_drift_path();
        let telemetry = CleanupTelemetry::new();
        let request = harness.valid_request();
        let mut worker =
            ConfigurableTestWorker::healthy(harness.expected_worker_state(), telemetry.clone());
        worker.on_generate = Some(Box::new(move || {
            std::fs::write(&drift_path, b"unexpected runtime drift").expect("inject runtime drift");
        }));
        let authority = GenerationOperationGate::admit_for_test(
            &harness.repository,
            &mut harness.inner.runtime.runtime_package,
            &harness.inner.model_lease,
            &harness.inner.runtime.admitted,
            &harness.inner.runtime.path,
            Box::new(worker),
            None,
            &cancellation,
        )
        .expect("admit before runtime drift");
        let error = authority
            .execute_single_batch(&request, &cancellation)
            .expect_err("runtime lease drift must discard candidate batch");
        assert_eq!(
            error,
            GenerationOperationError::OperationAndCleanupFailed {
                primary: Box::new(GenerationOperationError::RuntimeLeaseDrift),
                cleanup: GenerationOperationCleanupError::RuntimeLeaseRevalidation,
            }
        );
        assert_eq!(telemetry.close_calls.load(Ordering::SeqCst), 1);
    }

    // 2. Model lease drift mid-operation discards candidates and preserves both errors.
    {
        let mut harness = ActiveSchema20Harness::new(true);
        let drift_path = harness.inner.model_drift_path();
        let telemetry = CleanupTelemetry::new();
        let request = harness.valid_request();
        let mut worker =
            ConfigurableTestWorker::healthy(harness.expected_worker_state(), telemetry.clone());
        worker.on_generate = Some(Box::new(move || {
            std::fs::write(&drift_path, b"unexpected model drift").expect("inject model drift");
        }));
        let authority = GenerationOperationGate::admit_for_test(
            &harness.repository,
            &mut harness.inner.runtime.runtime_package,
            &harness.inner.model_lease,
            &harness.inner.runtime.admitted,
            &harness.inner.runtime.path,
            Box::new(worker),
            None,
            &cancellation,
        )
        .expect("admit before model drift");
        let error = authority
            .execute_single_batch(&request, &cancellation)
            .expect_err("model lease drift must discard candidate batch");
        assert_eq!(
            error,
            GenerationOperationError::OperationAndCleanupFailed {
                primary: Box::new(GenerationOperationError::ModelLeaseDrift),
                cleanup: GenerationOperationCleanupError::ModelLeaseRevalidation,
            }
        );
        assert_eq!(telemetry.close_calls.load(Ordering::SeqCst), 1);
    }
}

#[test]
fn mid_operation_binding_and_state_drift_discard_candidates() {
    let cancellation = CancellationToken::new();

    // 1. Active binding invalidated mid-operation discards candidates.
    {
        let mut harness = ActiveSchema20Harness::new(true);
        let db_path = harness.data_dir.join("artifact-state.sqlite3");
        let qual_id = harness.qualification_id_hex.clone();
        let telemetry = CleanupTelemetry::new();
        let request = harness.valid_request();
        let mut worker =
            ConfigurableTestWorker::healthy(harness.expected_worker_state(), telemetry.clone());
        worker.on_generate = Some(Box::new(move || {
            let conn = rusqlite::Connection::open(&db_path).expect("open sqlite");
            let inv_id = digest("mid-op-invalidation");
            let inv_json = serde_json::to_vec(&serde_json::json!({
                "schema_version": 1,
                "generation_qualification_id": qual_id,
            }))
            .expect("inv json");
            conn.execute(
                "INSERT INTO generation_qualification_invalidations (
                     generation_qualification_invalidation_id,
                     generation_qualification_id,
                     canonical_json
                 ) VALUES (?1, ?2, ?3)",
                rusqlite::params![inv_id.as_str(), &qual_id, inv_json],
            )
            .expect("insert mid-op invalidation");
        }));
        let authority = GenerationOperationGate::admit_for_test(
            &harness.repository,
            &mut harness.inner.runtime.runtime_package,
            &harness.inner.model_lease,
            &harness.inner.runtime.admitted,
            &harness.inner.runtime.path,
            Box::new(worker),
            None,
            &cancellation,
        )
        .expect("admit before mid-op invalidation");
        let error = authority
            .execute_single_batch(&request, &cancellation)
            .expect_err("mid-op invalidation must discard candidate batch");
        assert_eq!(error, GenerationOperationError::BindingInvalidated);
        assert_eq!(telemetry.close_calls.load(Ordering::SeqCst), 1);
    }

    // 4. Effective-state drift mid-operation discards candidates.
    {
        let mut harness = ActiveSchema20Harness::new(true);
        let telemetry = CleanupTelemetry::new();
        let request = harness.valid_request();
        let mut worker =
            ConfigurableTestWorker::healthy(harness.expected_worker_state(), telemetry.clone());
        let state_handle = worker.state.clone();
        worker.on_generate = Some(Box::new(move || {
            state_handle.borrow_mut().prompt_digest = digest("drifted-prompt");
        }));
        let authority = GenerationOperationGate::admit_for_test(
            &harness.repository,
            &mut harness.inner.runtime.runtime_package,
            &harness.inner.model_lease,
            &harness.inner.runtime.admitted,
            &harness.inner.runtime.path,
            Box::new(worker),
            None,
            &cancellation,
        )
        .expect("admit before effective-state drift");
        let error = authority
            .execute_single_batch(&request, &cancellation)
            .expect_err("effective-state drift must discard candidate batch");
        assert_eq!(error, GenerationOperationError::EffectiveStateDrift);
        assert_eq!(telemetry.close_calls.load(Ordering::SeqCst), 1);
    }
}

#[test]
fn revalidate_drift_invalidates_authority_and_blocks_later_execution() {
    let mut harness = ActiveSchema20Harness::new(true);
    let telemetry = CleanupTelemetry::new();
    let request = harness.valid_request();
    let cancellation = CancellationToken::new();

    let data_dir = harness.data_dir.clone();
    let worker =
        ConfigurableTestWorker::healthy(harness.expected_worker_state(), telemetry.clone());
    let mut authority = GenerationOperationGate::admit_for_test(
        &harness.repository,
        &mut harness.inner.runtime.runtime_package,
        &harness.inner.model_lease,
        &harness.inner.runtime.admitted,
        &harness.inner.runtime.path,
        Box::new(worker),
        None,
        &cancellation,
    )
    .expect("admit operation");

    clear_slot_one_at(&data_dir);
    let drift_error = authority
        .revalidate(&cancellation)
        .expect_err("cleared slot must fail revalidation");
    assert_eq!(drift_error, GenerationOperationError::ActiveBindingChanged);
    assert!(authority.is_invalidated());
    assert_eq!(telemetry.close_calls.load(Ordering::SeqCst), 1);

    let second_error = authority
        .execute_single_batch(&request, &cancellation)
        .expect_err("invalidated authority must refuse execution");
    assert_eq!(second_error, GenerationOperationError::OperationInvalidated);
    assert_eq!(telemetry.generate_calls.load(Ordering::SeqCst), 0);
    assert_eq!(telemetry.close_calls.load(Ordering::SeqCst), 1);
}

#[test]
fn cleanup_failure_and_cancellation_discard_batch_and_run_uncancelled_cleanup() {
    // 1. Cleanup failure after successful generation discards candidate batch.
    {
        let mut harness = ActiveSchema20Harness::new(true);
        let telemetry = CleanupTelemetry::new();
        let request = harness.valid_request();
        let cancellation = CancellationToken::new();
        let mut worker =
            ConfigurableTestWorker::healthy(harness.expected_worker_state(), telemetry.clone());
        worker.fail_close = true;
        let authority = GenerationOperationGate::admit_for_test(
            &harness.repository,
            &mut harness.inner.runtime.runtime_package,
            &harness.inner.model_lease,
            &harness.inner.runtime.admitted,
            &harness.inner.runtime.path,
            Box::new(worker),
            None,
            &cancellation,
        )
        .expect("admit");
        let error = authority
            .execute_single_batch(&request, &cancellation)
            .expect_err("cleanup failure must discard candidate batch");
        assert_eq!(
            error,
            GenerationOperationError::CleanupFailed(GenerationOperationCleanupError::WorkerClose)
        );
    }

    // 2. Cancellation triggered during generation discards output while cleanup runs uncancelled.
    {
        let mut harness = ActiveSchema20Harness::new(true);
        let telemetry = CleanupTelemetry::new();
        let request = harness.valid_request();
        let cancellation = CancellationToken::new();
        let cancel_on_generate = cancellation.clone();
        let mut worker =
            ConfigurableTestWorker::healthy(harness.expected_worker_state(), telemetry.clone());
        worker.on_generate = Some(Box::new(move || cancel_on_generate.cancel()));
        let authority = GenerationOperationGate::admit_for_test(
            &harness.repository,
            &mut harness.inner.runtime.runtime_package,
            &harness.inner.model_lease,
            &harness.inner.runtime.admitted,
            &harness.inner.runtime.path,
            Box::new(worker),
            None,
            &cancellation,
        )
        .expect("admit");
        let error = authority
            .execute_single_batch(&request, &cancellation)
            .expect_err("cancellation must discard candidate batch");
        assert_eq!(error, GenerationOperationError::Cancelled);
        assert_eq!(telemetry.close_calls.load(Ordering::SeqCst), 1);
        assert!(telemetry.close_saw_uncancelled_token.load(Ordering::SeqCst));
    }
}

#[test]
fn invalid_request_and_oversized_output_fail_closed_with_cleanup() {
    // 1. Invalid request fails before invoking worker.
    {
        let mut harness = ActiveSchema20Harness::new(true);
        let telemetry = CleanupTelemetry::new();
        let mut bad_request = harness.valid_request();
        bad_request.request_policy_digest = digest("wrong-policy");
        let cancellation = CancellationToken::new();
        let worker =
            ConfigurableTestWorker::healthy(harness.expected_worker_state(), telemetry.clone());
        let authority = GenerationOperationGate::admit_for_test(
            &harness.repository,
            &mut harness.inner.runtime.runtime_package,
            &harness.inner.model_lease,
            &harness.inner.runtime.admitted,
            &harness.inner.runtime.path,
            Box::new(worker),
            None,
            &cancellation,
        )
        .expect("admit");
        assert_eq!(
            authority.execute_single_batch(&bad_request, &cancellation),
            Err(GenerationOperationError::InvalidRequest)
        );
        assert_eq!(telemetry.generate_calls.load(Ordering::SeqCst), 0);
        assert_eq!(telemetry.close_calls.load(Ordering::SeqCst), 1);
    }

    // 2. Oversized candidate batch is rejected.
    {
        let mut harness = ActiveSchema20Harness::new(true);
        let telemetry = CleanupTelemetry::new();
        let mut request = harness.valid_request();
        request.maximum_candidates = 1;
        let cancellation = CancellationToken::new();
        let mut worker =
            ConfigurableTestWorker::healthy(harness.expected_worker_state(), telemetry.clone());
        worker.candidates = vec![sample_candidate("a"), sample_candidate("b")];
        let authority = GenerationOperationGate::admit_for_test(
            &harness.repository,
            &mut harness.inner.runtime.runtime_package,
            &harness.inner.model_lease,
            &harness.inner.runtime.admitted,
            &harness.inner.runtime.path,
            Box::new(worker),
            None,
            &cancellation,
        )
        .expect("admit");
        assert_eq!(
            authority.execute_single_batch(&request, &cancellation),
            Err(GenerationOperationError::WorkerExecutionFailed)
        );
        assert_eq!(telemetry.close_calls.load(Ordering::SeqCst), 1);
    }
}

#[test]
fn worker_execution_and_unsupported_errors_fail_closed_with_cleanup() {
    // 1. Worker execution error + close error combines into OperationAndCleanupFailed.
    {
        let mut harness = ActiveSchema20Harness::new(true);
        let telemetry = CleanupTelemetry::new();
        let request = harness.valid_request();
        let cancellation = CancellationToken::new();
        let mut worker =
            ConfigurableTestWorker::healthy(harness.expected_worker_state(), telemetry.clone());
        worker.fail_generate = Some(TestWorkerError::ExecutionFailed);
        worker.fail_close = true;
        let authority = GenerationOperationGate::admit_for_test(
            &harness.repository,
            &mut harness.inner.runtime.runtime_package,
            &harness.inner.model_lease,
            &harness.inner.runtime.admitted,
            &harness.inner.runtime.path,
            Box::new(worker),
            None,
            &cancellation,
        )
        .expect("admit");
        assert_eq!(
            authority.execute_single_batch(&request, &cancellation),
            Err(GenerationOperationError::OperationAndCleanupFailed {
                primary: Box::new(GenerationOperationError::WorkerExecutionFailed),
                cleanup: GenerationOperationCleanupError::WorkerClose,
            })
        );
    }

    // 4. Unsupported worker maps to WorkerUnsupported and still cleans up.
    {
        let mut harness = ActiveSchema20Harness::new(true);
        let telemetry = CleanupTelemetry::new();
        let request = harness.valid_request();
        let cancellation = CancellationToken::new();
        let mut worker =
            ConfigurableTestWorker::healthy(harness.expected_worker_state(), telemetry.clone());
        worker.fail_generate = Some(TestWorkerError::Unsupported);
        let authority = GenerationOperationGate::admit_for_test(
            &harness.repository,
            &mut harness.inner.runtime.runtime_package,
            &harness.inner.model_lease,
            &harness.inner.runtime.admitted,
            &harness.inner.runtime.path,
            Box::new(worker),
            None,
            &cancellation,
        )
        .expect("admit");
        assert_eq!(
            authority.execute_single_batch(&request, &cancellation),
            Err(GenerationOperationError::WorkerUnsupported)
        );
        assert_eq!(telemetry.close_calls.load(Ordering::SeqCst), 1);
    }
}

#[test]
fn explicit_close_and_drop_run_mandatory_uncancelled_cleanup() {
    // 1. Explicit close without traffic runs uncancelled cleanup even if caller token cancelled.
    {
        let mut harness = ActiveSchema20Harness::new(true);
        let telemetry = CleanupTelemetry::new();
        let cancellation = CancellationToken::new();
        let worker =
            ConfigurableTestWorker::healthy(harness.expected_worker_state(), telemetry.clone());
        let authority = GenerationOperationGate::admit_for_test(
            &harness.repository,
            &mut harness.inner.runtime.runtime_package,
            &harness.inner.model_lease,
            &harness.inner.runtime.admitted,
            &harness.inner.runtime.path,
            Box::new(worker),
            None,
            &cancellation,
        )
        .expect("admit");
        let cancelled = CancellationToken::new();
        cancelled.cancel();
        authority.close(&cancelled).expect("close without traffic");
        assert_eq!(telemetry.close_calls.load(Ordering::SeqCst), 1);
        assert!(telemetry.close_saw_uncancelled_token.load(Ordering::SeqCst));
    }

    // 2. Drop without execution or explicit close still runs mandatory uncancelled cleanup.
    {
        let mut harness = ActiveSchema20Harness::new(true);
        let telemetry = CleanupTelemetry::new();
        let cancellation = CancellationToken::new();
        let worker =
            ConfigurableTestWorker::healthy(harness.expected_worker_state(), telemetry.clone());
        let authority = GenerationOperationGate::admit_for_test(
            &harness.repository,
            &mut harness.inner.runtime.runtime_package,
            &harness.inner.model_lease,
            &harness.inner.runtime.admitted,
            &harness.inner.runtime.path,
            Box::new(worker),
            None,
            &cancellation,
        )
        .expect("admit");
        drop(authority);
        assert_eq!(telemetry.close_calls.load(Ordering::SeqCst), 1);
        assert!(telemetry.close_saw_uncancelled_token.load(Ordering::SeqCst));
    }

    // 3. Cleanup error combiner preserves distinct single and multiple causes.
    assert_eq!(
        GenerationOperationCleanupError::combine(false, false, false),
        None
    );
    assert_eq!(
        GenerationOperationCleanupError::combine(true, false, false),
        Some(GenerationOperationCleanupError::WorkerClose)
    );
    assert_eq!(
        GenerationOperationCleanupError::combine(false, true, false),
        Some(GenerationOperationCleanupError::RuntimeLeaseRevalidation)
    );
    assert_eq!(
        GenerationOperationCleanupError::combine(false, false, true),
        Some(GenerationOperationCleanupError::ModelLeaseRevalidation)
    );
    assert_eq!(
        GenerationOperationCleanupError::combine(true, true, false),
        Some(GenerationOperationCleanupError::Multiple {
            worker_close_failed: true,
            runtime_lease_failed: true,
            model_lease_failed: false,
        })
    );
}
