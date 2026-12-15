//! App-owned admission gate that mints [`GenerationOperationAuthority`].

use std::{str::FromStr, time::Instant};

use rewrite_model_store::{
    ActiveGenerationBindingLoadError, VerifiedActiveGenerationBindingSnapshot,
};
use rewrite_ollama::{OllamaCloudDisableVersionStatus, OllamaVersion};
use rewrite_types::{CancellationToken, Digest};

use crate::{
    ArtifactRepository, ArtifactRepositoryError, ManagedOllamaIsolationLease, RuntimePackageLease,
    VerifiedAdmittedRuntime, VerifiedManagedGenerationPath, VerifiedManagedOllamaModelPackageLease,
    effective_runtime_state_observation::ManagedOllamaEffectiveRuntimeState,
};

use super::GenerationOperationAuthority;
use super::error::GenerationOperationError;
use super::worker::{
    OperationWorker, ProductionManagedOllamaWorker, run_mandatory_cleanup,
    verify_live_effective_state,
};

/// Exact live capabilities required by the app-owned admission gate for one
/// managed Ollama generation operation.
pub struct ManagedOllamaGenerationOperationAdmission<'repo, 'lease, 'auth> {
    /// Repository queried cold for the active schema-20 generation binding.
    pub repository: &'repo ArtifactRepository,
    /// Freshly verified retained runtime-package lease.
    pub runtime_package_lease: &'lease mut RuntimePackageLease,
    /// Freshly verified retained model-package lease.
    pub model_package_lease: &'lease VerifiedManagedOllamaModelPackageLease,
    /// Independently verified all-pass runtime admission authority.
    pub admitted_runtime: &'auth VerifiedAdmittedRuntime,
    /// Independently verified managed generation-path authority.
    pub generation_path: &'auth VerifiedManagedGenerationPath,
    /// Retained live managed Ollama isolation lease.
    pub managed_ollama: ManagedOllamaIsolationLease<'lease>,
    /// App-observed live effective runtime state for the launched bracket.
    pub observed_effective_state: &'auth ManagedOllamaEffectiveRuntimeState,
    /// Effective request-policy digest configured on the worker.
    pub request_policy_digest: Digest,
    /// Effective structured output-schema digest configured on the worker.
    pub output_schema_digest: Digest,
    /// Effective prompt-construction digest configured on the worker.
    pub prompt_digest: Digest,
    /// Optional absolute operation deadline enforced across admission and traffic.
    pub deadline: Option<Instant>,
}

/// App-owned admission gate for single-operation live generation authority.
///
/// This is the sole constructor of [`GenerationOperationAuthority`]. No portable
/// record, durable binding, or qualification status can mint live operation
/// authority without passing every verification check here.
#[derive(Clone, Copy, Debug, Default)]
pub struct GenerationOperationGate;

impl GenerationOperationGate {
    /// Verifies active schema-20 binding, fresh package leases, admission and
    /// generation-path authorities, and live worker effective-state equality
    /// before minting one noncloneable [`GenerationOperationAuthority`].
    ///
    /// If any check fails, the supplied `managed_ollama` lease and package
    /// leases still receive mandatory uncancelled cleanup and revalidation
    /// before the error is returned.
    ///
    /// # Errors
    ///
    /// Returns [`GenerationOperationError`] on cancellation, deadline expiry,
    /// absent/invalidated/corrupt schema-20 binding, lease or authority mismatch,
    /// effective-state mismatch, or cleanup failure.
    pub fn admit_managed_ollama<'repo, 'lease>(
        input: ManagedOllamaGenerationOperationAdmission<'repo, 'lease, '_>,
        cancellation: &CancellationToken,
    ) -> Result<GenerationOperationAuthority<'repo, 'lease>, GenerationOperationError> {
        let ManagedOllamaGenerationOperationAdmission {
            repository,
            runtime_package_lease,
            model_package_lease,
            admitted_runtime,
            generation_path,
            managed_ollama,
            observed_effective_state,
            request_policy_digest,
            output_schema_digest,
            prompt_digest,
            deadline,
        } = input;

        let binds_leases = managed_ollama.binds_exact_runtime_package(runtime_package_lease)
            && managed_ollama.binds_exact_model_package(model_package_lease);
        let runtime_build_id = observed_effective_state.state().runtime_build_id().clone();
        let mut worker = OperationWorker::Production(Box::new(ProductionManagedOllamaWorker::new(
            managed_ollama,
            observed_effective_state,
            runtime_build_id,
            request_policy_digest,
            output_schema_digest,
            prompt_digest,
        )));

        if !binds_leases {
            let cleanup =
                run_mandatory_cleanup(&mut worker, runtime_package_lease, model_package_lease);
            return Err(GenerationOperationError::combine_with_cleanup(
                GenerationOperationError::EffectiveStateMismatch,
                cleanup,
            ));
        }

        admit_worker(
            repository,
            runtime_package_lease,
            model_package_lease,
            admitted_runtime,
            generation_path,
            worker,
            deadline,
            cancellation,
        )
    }

    #[cfg(test)]
    #[expect(
        clippy::too_many_arguments,
        reason = "test admission mirrors every explicit trust-boundary input without hiding authorities"
    )]
    pub(crate) fn admit_for_test<'repo, 'lease>(
        repository: &'repo ArtifactRepository,
        runtime_package_lease: &'lease mut RuntimePackageLease,
        model_package_lease: &'lease VerifiedManagedOllamaModelPackageLease,
        admitted_runtime: &VerifiedAdmittedRuntime,
        generation_path: &VerifiedManagedGenerationPath,
        worker: Box<dyn super::worker::TestManagedWorker + 'lease>,
        deadline: Option<Instant>,
        cancellation: &CancellationToken,
    ) -> Result<GenerationOperationAuthority<'repo, 'lease>, GenerationOperationError> {
        admit_worker(
            repository,
            runtime_package_lease,
            model_package_lease,
            admitted_runtime,
            generation_path,
            OperationWorker::Test(worker),
            deadline,
            cancellation,
        )
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "internal admission joins all four mandatory verification gates in one place"
)]
fn admit_worker<'repo, 'lease>(
    repository: &'repo ArtifactRepository,
    runtime_package_lease: &'lease mut RuntimePackageLease,
    model_package_lease: &'lease VerifiedManagedOllamaModelPackageLease,
    admitted_runtime: &VerifiedAdmittedRuntime,
    generation_path: &VerifiedManagedGenerationPath,
    mut worker: OperationWorker<'lease>,
    deadline: Option<Instant>,
    cancellation: &CancellationToken,
) -> Result<GenerationOperationAuthority<'repo, 'lease>, GenerationOperationError> {
    let check_result = (|| {
        check_operation_active(cancellation, deadline)?;
        let snapshot = load_cold_active_binding(repository)?;
        verify_admission_authorities(&snapshot, admitted_runtime, generation_path)?;
        verify_package_leases(
            &snapshot,
            runtime_package_lease,
            model_package_lease,
            cancellation,
        )?;
        check_operation_active(cancellation, deadline)?;
        let observed = worker.observe_effective_state(cancellation)?;
        if !verify_live_effective_state(&snapshot, &observed) {
            return Err(GenerationOperationError::EffectiveStateMismatch);
        }
        check_operation_active(cancellation, deadline)?;
        Ok(snapshot)
    })();

    match check_result {
        Ok(snapshot) => Ok(GenerationOperationAuthority::from_admitted(
            repository,
            snapshot,
            runtime_package_lease,
            model_package_lease,
            worker,
            deadline,
        )),
        Err(primary) => {
            let cleanup =
                run_mandatory_cleanup(&mut worker, runtime_package_lease, model_package_lease);
            Err(GenerationOperationError::combine_with_cleanup(
                primary, cleanup,
            ))
        }
    }
}

pub(super) fn check_operation_active(
    cancellation: &CancellationToken,
    deadline: Option<Instant>,
) -> Result<(), GenerationOperationError> {
    if deadline.is_some_and(|limit| Instant::now() >= limit) {
        Err(GenerationOperationError::DeadlineExceeded)
    } else if cancellation.is_cancelled() {
        Err(GenerationOperationError::Cancelled)
    } else {
        Ok(())
    }
}

pub(super) fn load_cold_active_binding(
    repository: &ArtifactRepository,
) -> Result<VerifiedActiveGenerationBindingSnapshot, GenerationOperationError> {
    match repository.active_generation_binding() {
        Ok(Some(snapshot)) => Ok(snapshot),
        Ok(None) => Err(GenerationOperationError::NoActiveBinding),
        Err(ArtifactRepositoryError::ActiveGenerationLoad(
            ActiveGenerationBindingLoadError::QualificationInvalidated { .. },
        )) => Err(GenerationOperationError::BindingInvalidated),
        Err(ArtifactRepositoryError::ActiveGenerationLoad(
            ActiveGenerationBindingLoadError::CorruptRecord
            | ActiveGenerationBindingLoadError::MissingParent,
        )) => Err(GenerationOperationError::BindingCorrupt),
        Err(_) => Err(GenerationOperationError::RepositoryError),
    }
}

fn verify_admission_authorities(
    snapshot: &VerifiedActiveGenerationBindingSnapshot,
    admitted_runtime: &VerifiedAdmittedRuntime,
    generation_path: &VerifiedManagedGenerationPath,
) -> Result<(), GenerationOperationError> {
    let system = snapshot.generation_system();
    let runtime_package = snapshot.runtime_package_manifest();
    if admitted_runtime.cloud_disable_version_status() != OllamaCloudDisableVersionStatus::Reviewed
        || admitted_runtime.runtime_admission_join_id() != *system.runtime_admission_join_id()
        || admitted_runtime.runtime_package_manifest_id() != system.runtime_package_manifest_id()
        || admitted_runtime.frozen_external_component_set_id().digest()
            != system.frozen_external_component_set_id().digest()
    {
        return Err(GenerationOperationError::AdmissionAuthorityMismatch);
    }
    let runtime_version = OllamaVersion::from_str(runtime_package.reported_version())
        .map_err(|_| GenerationOperationError::GenerationPathMismatch)?;
    if generation_path.managed_generation_path_id() != *system.managed_generation_path_id()
        || !generation_path.matches_runtime(
            admitted_runtime,
            runtime_package,
            runtime_version,
            admitted_runtime.frozen_external_component_set_id(),
        )
    {
        return Err(GenerationOperationError::GenerationPathMismatch);
    }
    Ok(())
}

fn verify_package_leases(
    snapshot: &VerifiedActiveGenerationBindingSnapshot,
    runtime_package_lease: &mut RuntimePackageLease,
    model_package_lease: &VerifiedManagedOllamaModelPackageLease,
    cancellation: &CancellationToken,
) -> Result<(), GenerationOperationError> {
    let system = snapshot.generation_system();
    let runtime_package = snapshot.runtime_package_manifest();
    let runtime_evidence = runtime_package_lease.evidence();
    if runtime_evidence.runtime_package_manifest_id() != system.runtime_package_manifest_id()
        || runtime_evidence.artifact_set_id() != runtime_package.artifact_set_id()
        || runtime_evidence.entrypoint_artifact_id() != runtime_package.entrypoint().artifact_id()
    {
        return Err(GenerationOperationError::RuntimePackageMismatch);
    }
    if model_package_lease.artifact_set_id() != system.model_artifact_set_id()
        || model_package_lease.model_package_manifest_id() != system.model_package_manifest_id()
        || model_package_lease.private_view().model_package_manifest()
            != snapshot.model_package_manifest()
    {
        return Err(GenerationOperationError::ModelPackageMismatch);
    }
    runtime_package_lease
        .revalidate(cancellation)
        .map_err(|_| GenerationOperationError::RuntimeLeaseDrift)?;
    model_package_lease
        .revalidate(cancellation)
        .map_err(|_| GenerationOperationError::ModelLeaseDrift)?;
    Ok(())
}
