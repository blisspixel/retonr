//! Sealed managed worker boundary and exact effective-state verification.

use rewrite_model::{ArtifactId, EffectiveRuntimeState, RuntimeBuildId};
use rewrite_model_store::VerifiedActiveGenerationBindingSnapshot;
use rewrite_types::{CancellationToken, Digest, GeneratedCandidate};

use crate::{
    ManagedOllamaIsolationLease, RuntimePackageLease, VerifiedManagedOllamaModelPackageLease,
    effective_runtime_state_observation::ManagedOllamaEffectiveRuntimeState,
};

use super::error::{GenerationOperationCleanupError, GenerationOperationError};
use super::{GenerationOperationRequest, LiveManagedWorkerState};

#[cfg(test)]
pub(crate) trait TestManagedWorker {
    fn observe_effective_state(
        &self,
        cancellation: &CancellationToken,
    ) -> Result<LiveManagedWorkerState, TestWorkerError>;

    fn generate_candidate_batch(
        &mut self,
        request: &GenerationOperationRequest,
        cancellation: &CancellationToken,
    ) -> Result<Vec<GeneratedCandidate>, TestWorkerError>;

    fn close_uncancelled(
        &mut self,
        cleanup_cancellation: &CancellationToken,
    ) -> Result<(), TestWorkerError>;
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TestWorkerError {
    Cancelled,
    ExecutionFailed,
    Unsupported,
    CleanupFailed,
}

pub(super) struct ProductionManagedOllamaWorker<'lease> {
    managed_ollama: Option<ManagedOllamaIsolationLease<'lease>>,
    runtime_build_id: RuntimeBuildId,
    effective_runtime_state: EffectiveRuntimeState,
    model_artifact_id: ArtifactId,
    request_policy_digest: Digest,
    output_schema_digest: Digest,
    prompt_digest: Digest,
}

impl<'lease> ProductionManagedOllamaWorker<'lease> {
    pub(super) fn new(
        managed_ollama: ManagedOllamaIsolationLease<'lease>,
        observed_state: &ManagedOllamaEffectiveRuntimeState,
        runtime_build_id: RuntimeBuildId,
        request_policy_digest: Digest,
        output_schema_digest: Digest,
        prompt_digest: Digest,
    ) -> Self {
        let model_artifact_id = managed_ollama.model_target().artifact_id().clone();
        Self {
            managed_ollama: Some(managed_ollama),
            runtime_build_id,
            effective_runtime_state: observed_state.state().clone(),
            model_artifact_id,
            request_policy_digest,
            output_schema_digest,
            prompt_digest,
        }
    }

    pub(super) fn observe_effective_state(
        &self,
        cancellation: &CancellationToken,
    ) -> Result<LiveManagedWorkerState, GenerationOperationError> {
        let Some(lease) = self.managed_ollama.as_ref() else {
            return Err(GenerationOperationError::OperationInvalidated);
        };
        let _evidence = lease
            .reobserve(cancellation)
            .map_err(|_| GenerationOperationError::EffectiveStateDrift)?;
        if lease.isolation_policy_digest() != self.effective_runtime_state.isolation_policy_digest()
        {
            return Err(GenerationOperationError::EffectiveStateDrift);
        }
        Ok(LiveManagedWorkerState {
            runtime_build_id: self.runtime_build_id.clone(),
            effective_runtime_state: self.effective_runtime_state.clone(),
            model_artifact_id: self.model_artifact_id.clone(),
            request_policy_digest: self.request_policy_digest.clone(),
            output_schema_digest: self.output_schema_digest.clone(),
            prompt_digest: self.prompt_digest.clone(),
        })
    }

    pub(super) fn close_uncancelled(
        &mut self,
        cleanup_cancellation: &CancellationToken,
    ) -> Result<(), ()> {
        let Some(lease) = self.managed_ollama.take() else {
            return Ok(());
        };
        lease.close(cleanup_cancellation).map_err(|_| ())
    }
}

pub(super) enum OperationWorker<'lease> {
    Production(Box<ProductionManagedOllamaWorker<'lease>>),
    #[cfg(test)]
    Test(Box<dyn TestManagedWorker + 'lease>),
}

impl OperationWorker<'_> {
    pub(super) fn observe_effective_state(
        &self,
        cancellation: &CancellationToken,
    ) -> Result<LiveManagedWorkerState, GenerationOperationError> {
        match self {
            Self::Production(worker) => worker.observe_effective_state(cancellation),
            #[cfg(test)]
            Self::Test(worker) => worker
                .observe_effective_state(cancellation)
                .map_err(map_test_worker_error),
        }
    }

    pub(super) fn generate_candidate_batch(
        &mut self,
        request: &GenerationOperationRequest,
        cancellation: &CancellationToken,
    ) -> Result<Vec<GeneratedCandidate>, GenerationOperationError> {
        match self {
            Self::Production(_) => {
                let _ = (request, cancellation);
                Err(GenerationOperationError::WorkerUnsupported)
            }
            #[cfg(test)]
            Self::Test(worker) => worker
                .generate_candidate_batch(request, cancellation)
                .map_err(map_test_worker_error),
        }
    }

    pub(super) fn close_uncancelled(&mut self, cleanup_cancellation: &CancellationToken) -> bool {
        match self {
            Self::Production(worker) => worker.close_uncancelled(cleanup_cancellation).is_err(),
            #[cfg(test)]
            Self::Test(worker) => worker.close_uncancelled(cleanup_cancellation).is_err(),
        }
    }
}

#[cfg(test)]
const fn map_test_worker_error(error: TestWorkerError) -> GenerationOperationError {
    match error {
        TestWorkerError::Cancelled => GenerationOperationError::Cancelled,
        TestWorkerError::ExecutionFailed | TestWorkerError::CleanupFailed => {
            GenerationOperationError::WorkerExecutionFailed
        }
        TestWorkerError::Unsupported => GenerationOperationError::WorkerUnsupported,
    }
}

pub(super) fn verify_live_effective_state(
    snapshot: &VerifiedActiveGenerationBindingSnapshot,
    observed: &LiveManagedWorkerState,
) -> bool {
    let system = snapshot.generation_system();
    observed.runtime_build_id == *system.runtime_build_id()
        && observed.effective_runtime_state == *snapshot.effective_runtime_state()
        && observed
            .effective_runtime_state
            .effective_runtime_state_id()
            == *system.effective_runtime_state_id()
        && observed.model_artifact_id == *system.model_artifact_id()
        && observed.request_policy_digest == *system.request_policy_digest()
        && observed.output_schema_digest == *system.output_schema_digest()
        && observed.prompt_digest == *system.prompt_digest()
}

pub(super) fn verify_request_against_system(
    request: &GenerationOperationRequest,
    snapshot: &VerifiedActiveGenerationBindingSnapshot,
) -> Result<(), GenerationOperationError> {
    let system = snapshot.generation_system();
    if request.maximum_candidates == 0
        || request.maximum_candidates
            > usize::from(rewrite_model::MAX_GENERATION_CANDIDATES_PER_COMPLETION)
        || request.masked_source.is_empty()
        || request.masked_source.len() > crate::MAX_CANDIDATE_CHECK_BYTES
        || request.request_policy_digest != *system.request_policy_digest()
        || request.output_schema_digest != *system.output_schema_digest()
        || request.prompt_digest != *system.prompt_digest()
    {
        return Err(GenerationOperationError::InvalidRequest);
    }
    Ok(())
}

/// Runs mandatory uncancelled worker cleanup and independent runtime/model lease
/// revalidation using a fresh cancellation token.
pub(super) fn run_mandatory_cleanup(
    worker: &mut OperationWorker<'_>,
    runtime_package_lease: &mut RuntimePackageLease,
    model_package_lease: &VerifiedManagedOllamaModelPackageLease,
) -> Option<GenerationOperationCleanupError> {
    let fresh_token = CancellationToken::new();
    let worker_close_failed = worker.close_uncancelled(&fresh_token);
    let runtime_lease_failed = runtime_package_lease.revalidate(&fresh_token).is_err();
    let model_lease_failed = model_package_lease.revalidate(&fresh_token).is_err();
    GenerationOperationCleanupError::combine(
        worker_close_failed,
        runtime_lease_failed,
        model_lease_failed,
    )
}
