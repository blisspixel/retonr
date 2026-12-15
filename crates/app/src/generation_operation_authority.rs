//! App-owned noncloneable single-operation live generation authority.
//!
//! [`GenerationOperationAuthority`] is minted only by [`GenerationOperationGate`]
//! after verifying all four live boundaries:
//! 1. Cold-verified, non-invalidated schema-20 active generation binding,
//! 2. Freshly revalidated runtime and model package leases matching the active
//!    `GenerationSystemRecordV1`,
//! 3. `VerifiedAdmittedRuntime` and `VerifiedManagedGenerationPath` authorities
//!    matching the system record,
//! 4. Exact live managed worker effective-state equality against the qualified
//!    `GenerationSystemRecordV1`.
//!
//! Any drift detected before or after candidate generation discards the candidate
//! batch, marks the operation invalidated, and fails closed. Mandatory uncancelled
//! worker cleanup and independent runtime/model lease revalidation execute on
//! every exit path, including success, drift, error, explicit close, and drop.

use std::{fmt, time::Instant};

use rewrite_model::{
    ActiveGenerationBindingId, ArtifactId, EffectiveRuntimeState, EffectiveRuntimeStateId,
    GenerationActivationDecisionId, GenerationQualificationId, GenerationSystemId, RuntimeBuildId,
};
use rewrite_model_store::VerifiedActiveGenerationBindingSnapshot;
use rewrite_types::{CancellationToken, Digest, GeneratedCandidate, RewriteMode, RewriteUnitId};

use crate::{ArtifactRepository, RuntimePackageLease, VerifiedManagedOllamaModelPackageLease};

mod error;
mod gate;
mod worker;

pub use error::{GenerationOperationCleanupError, GenerationOperationError};
pub use gate::{GenerationOperationGate, ManagedOllamaGenerationOperationAdmission};
use gate::{check_operation_active, load_cold_active_binding};
use worker::{
    OperationWorker, run_mandatory_cleanup, verify_live_effective_state,
    verify_request_against_system,
};

/// Bounded, policy-bound single-operation generation request.
///
/// Debug output intentionally redacts `masked_source` so raw document content
/// never appears in logs or error diagnostics.
#[derive(Clone, Eq, PartialEq)]
pub struct GenerationOperationRequest {
    /// Rewrite unit targeted by this operation.
    pub unit_id: RewriteUnitId,
    /// Protected-sentinel masked plain-text source.
    pub masked_source: String,
    /// Requested rewrite mode.
    pub mode: RewriteMode,
    /// Provider-neutral request-policy digest that must equal the active system.
    pub request_policy_digest: Digest,
    /// Structured output-schema digest that must equal the active system.
    pub output_schema_digest: Digest,
    /// Prompt-construction contract digest that must equal the active system.
    pub prompt_digest: Digest,
    /// Maximum number of candidates accepted for this batch.
    pub maximum_candidates: usize,
}

impl fmt::Debug for GenerationOperationRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("GenerationOperationRequest")
            .field("unit_id", &self.unit_id)
            .field("masked_source_bytes", &self.masked_source.len())
            .field("mode", &self.mode)
            .field("request_policy_digest", &self.request_policy_digest)
            .field("output_schema_digest", &self.output_schema_digest)
            .field("prompt_digest", &self.prompt_digest)
            .field("maximum_candidates", &self.maximum_candidates)
            .finish_non_exhaustive()
    }
}

/// Content-free observed effective state of a live managed generation worker.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LiveManagedWorkerState {
    /// Observed runtime-build identity of the managed worker process.
    pub runtime_build_id: RuntimeBuildId,
    /// Observed effective runtime state across provider, closure, platform, and placement.
    pub effective_runtime_state: EffectiveRuntimeState,
    /// Observed model-weight artifact identity mapped into the worker.
    pub model_artifact_id: ArtifactId,
    /// Observed effective request-policy digest.
    pub request_policy_digest: Digest,
    /// Observed structured output-schema digest.
    pub output_schema_digest: Digest,
    /// Observed prompt-construction digest.
    pub prompt_digest: Digest,
}

/// Candidate batch released only after pre-acceptance drift checks, mandatory
/// uncancelled worker cleanup, and final independent lease revalidation pass.
#[derive(Clone, PartialEq)]
pub struct VerifiedGenerationOperationBatch {
    active_generation_binding_id: ActiveGenerationBindingId,
    generation_qualification_id: GenerationQualificationId,
    target_generation_system_id: GenerationSystemId,
    effective_runtime_state_id: EffectiveRuntimeStateId,
    candidates: Vec<GeneratedCandidate>,
}

impl VerifiedGenerationOperationBatch {
    /// Returns the verified active generation binding identity.
    #[must_use]
    pub const fn active_generation_binding_id(&self) -> &ActiveGenerationBindingId {
        &self.active_generation_binding_id
    }

    /// Returns the verified qualification identity.
    #[must_use]
    pub const fn generation_qualification_id(&self) -> &GenerationQualificationId {
        &self.generation_qualification_id
    }

    /// Returns the verified target generation-system identity.
    #[must_use]
    pub const fn target_generation_system_id(&self) -> &GenerationSystemId {
        &self.target_generation_system_id
    }

    /// Returns the verified effective runtime-state identity.
    #[must_use]
    pub const fn effective_runtime_state_id(&self) -> &EffectiveRuntimeStateId {
        &self.effective_runtime_state_id
    }

    /// Returns the verified proposal-only candidates.
    #[must_use]
    pub fn candidates(&self) -> &[GeneratedCandidate] {
        &self.candidates
    }

    /// Consumes this batch and returns the verified candidates.
    #[must_use]
    pub fn into_candidates(self) -> Vec<GeneratedCandidate> {
        self.candidates
    }
}

impl fmt::Debug for VerifiedGenerationOperationBatch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("VerifiedGenerationOperationBatch")
            .field(
                "active_generation_binding_id",
                &self.active_generation_binding_id,
            )
            .field(
                "generation_qualification_id",
                &self.generation_qualification_id,
            )
            .field(
                "target_generation_system_id",
                &self.target_generation_system_id,
            )
            .field(
                "effective_runtime_state_id",
                &self.effective_runtime_state_id,
            )
            .field("candidate_count", &self.candidates.len())
            .finish_non_exhaustive()
    }
}

/// Noncloneable, noncopyable, nonserializable, single-operation live capability
/// authorizing exactly one candidate batch over a verified managed worker.
///
/// ```compile_fail
/// use rewrite_app::GenerationOperationAuthority;
///
/// fn clone_authority(authority: &GenerationOperationAuthority<'_, '_>) {
///     let _forged: GenerationOperationAuthority<'_, '_> = authority.clone();
/// }
/// ```
///
/// ```compile_fail
/// use rewrite_app::GenerationOperationAuthority;
///
/// fn copy_authority(authority: GenerationOperationAuthority<'_, '_>) {
///     let _first = authority;
///     let _second = authority;
/// }
/// ```
///
/// ```compile_fail
/// use rewrite_app::GenerationOperationAuthority;
///
/// fn serialize_authority(authority: &GenerationOperationAuthority<'_, '_>) {
///     let _bytes = serde_json::to_vec(authority).expect("authority must not serialize");
/// }
/// ```
///
/// ```compile_fail
/// use rewrite_app::GenerationOperationAuthority;
///
/// fn deserialize_authority(bytes: &[u8]) {
///     let _forged: GenerationOperationAuthority<'_, '_> =
///         serde_json::from_slice(bytes).expect("authority must not deserialize");
/// }
/// ```
///
/// ```compile_fail
/// use rewrite_app::{GenerationOperationAuthority, GenerationOperationRequest};
/// use rewrite_types::CancellationToken;
///
/// fn reuse_single_operation(
///     authority: GenerationOperationAuthority<'_, '_>,
///     request: &GenerationOperationRequest,
///     cancellation: &CancellationToken,
/// ) {
///     let _first = authority.execute_single_batch(request, cancellation);
///     let _second = authority.execute_single_batch(request, cancellation);
/// }
/// ```
pub struct GenerationOperationAuthority<'repo, 'lease> {
    repository: &'repo ArtifactRepository,
    snapshot: VerifiedActiveGenerationBindingSnapshot,
    runtime_package_lease: &'lease mut RuntimePackageLease,
    model_package_lease: &'lease VerifiedManagedOllamaModelPackageLease,
    worker: OperationWorker<'lease>,
    deadline: Option<Instant>,
    invalidated: bool,
    closed: bool,
}

impl<'repo, 'lease> GenerationOperationAuthority<'repo, 'lease> {
    fn from_admitted(
        repository: &'repo ArtifactRepository,
        snapshot: VerifiedActiveGenerationBindingSnapshot,
        runtime_package_lease: &'lease mut RuntimePackageLease,
        model_package_lease: &'lease VerifiedManagedOllamaModelPackageLease,
        worker: OperationWorker<'lease>,
        deadline: Option<Instant>,
    ) -> Self {
        Self {
            repository,
            snapshot,
            runtime_package_lease,
            model_package_lease,
            worker,
            deadline,
            invalidated: false,
            closed: false,
        }
    }

    /// Returns the verified schema-20 active generation binding identity.
    #[must_use]
    pub const fn active_generation_binding_id(&self) -> &ActiveGenerationBindingId {
        self.snapshot.active_generation_binding_id()
    }

    /// Returns the authorizing schema-20 `Activate` decision identity.
    #[must_use]
    pub const fn generation_activation_decision_id(&self) -> &GenerationActivationDecisionId {
        self.snapshot.generation_activation_decision_id()
    }

    /// Returns the verified schema-20 qualification identity.
    #[must_use]
    pub const fn generation_qualification_id(&self) -> &GenerationQualificationId {
        self.snapshot.generation_qualification_id()
    }

    /// Returns the verified target generation-system identity.
    #[must_use]
    pub const fn target_generation_system_id(&self) -> &GenerationSystemId {
        self.snapshot.target_generation_system_id()
    }

    /// Returns the verified effective runtime-state identity.
    #[must_use]
    pub const fn effective_runtime_state_id(&self) -> &EffectiveRuntimeStateId {
        self.snapshot
            .generation_system()
            .effective_runtime_state_id()
    }

    /// Returns the verified model artifact identity bound to this operation.
    #[must_use]
    pub const fn model_artifact_id(&self) -> &ArtifactId {
        self.snapshot.generation_system().model_artifact_id()
    }

    /// Returns whether drift or invalidation has permanently invalidated this operation.
    #[must_use]
    pub const fn is_invalidated(&self) -> bool {
        self.invalidated
    }

    /// Freshly re-verifies active schema-20 binding state, runtime and model
    /// package leases, and live managed worker effective state.
    ///
    /// On any drift or invalidation, marks this operation permanently invalidated
    /// and immediately executes mandatory uncancelled cleanup and revalidation.
    ///
    /// # Errors
    ///
    /// Returns [`GenerationOperationError`] if already invalidated, cancelled,
    /// expired, drifted, or if cleanup fails.
    pub fn revalidate(
        &mut self,
        cancellation: &CancellationToken,
    ) -> Result<(), GenerationOperationError> {
        if self.invalidated || self.closed {
            return Err(GenerationOperationError::OperationInvalidated);
        }
        if let Err(primary) = self.verify_integrity(cancellation) {
            self.invalidated = true;
            let cleanup = self.close_once();
            return Err(GenerationOperationError::combine_with_cleanup(
                primary, cleanup,
            ));
        }
        Ok(())
    }

    /// Consumes this single-operation authority to generate and verify one
    /// candidate batch.
    ///
    /// Re-verifies active binding, leases, and live effective state both before
    /// traffic and before accepting the returned batch. Any drift discards the
    /// batch and invalidates the operation. Mandatory uncancelled cleanup and
    /// independent final lease revalidation always run before returning.
    ///
    /// # Errors
    ///
    /// Returns [`GenerationOperationError`] without releasing candidates on any
    /// pre-traffic, worker, post-traffic drift, cancellation, deadline, or
    /// mandatory cleanup failure.
    pub fn execute_single_batch(
        mut self,
        request: &GenerationOperationRequest,
        cancellation: &CancellationToken,
    ) -> Result<VerifiedGenerationOperationBatch, GenerationOperationError> {
        if self.invalidated || self.closed {
            let cleanup = self.close_once();
            return Err(GenerationOperationError::combine_with_cleanup(
                GenerationOperationError::OperationInvalidated,
                cleanup,
            ));
        }

        let execution_result = (|| {
            verify_request_against_system(request, &self.snapshot)?;
            self.verify_integrity(cancellation)?;
            let candidates = self
                .worker
                .generate_candidate_batch(request, cancellation)?;
            if candidates.len() > request.maximum_candidates {
                return Err(GenerationOperationError::WorkerExecutionFailed);
            }
            // Re-verify active binding, package leases, live worker state, and
            // cancellation/deadline BEFORE accepting the candidate batch.
            if let Err(drift) = self.verify_integrity(cancellation) {
                drop(candidates);
                self.invalidated = true;
                return Err(drift);
            }
            Ok(candidates)
        })();

        let cleanup_error = self.close_once();
        match (execution_result, cleanup_error) {
            (Ok(candidates), None) => {
                // Re-sample original cancellation/deadline after mandatory cleanup.
                if let Err(late_stop) = check_operation_active(cancellation, self.deadline) {
                    drop(candidates);
                    return Err(late_stop);
                }
                Ok(VerifiedGenerationOperationBatch {
                    active_generation_binding_id: self
                        .snapshot
                        .active_generation_binding_id()
                        .clone(),
                    generation_qualification_id: self
                        .snapshot
                        .generation_qualification_id()
                        .clone(),
                    target_generation_system_id: self
                        .snapshot
                        .target_generation_system_id()
                        .clone(),
                    effective_runtime_state_id: self
                        .snapshot
                        .generation_system()
                        .effective_runtime_state_id()
                        .clone(),
                    candidates,
                })
            }
            (Ok(candidates), Some(cleanup)) => {
                drop(candidates);
                self.invalidated = true;
                Err(GenerationOperationError::CleanupFailed(cleanup))
            }
            (Err(primary), cleanup) => {
                self.invalidated = true;
                Err(GenerationOperationError::combine_with_cleanup(
                    primary, cleanup,
                ))
            }
        }
    }

    /// Consumes this authority without traffic and executes mandatory uncancelled
    /// cleanup and independent runtime/model lease revalidation.
    ///
    /// # Errors
    ///
    /// Returns [`GenerationOperationCleanupError`] if worker cleanup or either
    /// independent final lease revalidation fails.
    pub fn close(
        mut self,
        _operation_cancellation: &CancellationToken,
    ) -> Result<(), GenerationOperationCleanupError> {
        match self.close_once() {
            None => Ok(()),
            Some(error) => Err(error),
        }
    }

    fn verify_integrity(
        &mut self,
        cancellation: &CancellationToken,
    ) -> Result<(), GenerationOperationError> {
        check_operation_active(cancellation, self.deadline)?;
        let current = match load_cold_active_binding(self.repository) {
            Ok(snapshot) => snapshot,
            Err(GenerationOperationError::NoActiveBinding) => {
                return Err(GenerationOperationError::ActiveBindingChanged);
            }
            Err(other) => return Err(other),
        };
        if current != self.snapshot {
            return Err(GenerationOperationError::ActiveBindingChanged);
        }
        self.runtime_package_lease
            .revalidate(cancellation)
            .map_err(|_| GenerationOperationError::RuntimeLeaseDrift)?;
        self.model_package_lease
            .revalidate(cancellation)
            .map_err(|_| GenerationOperationError::ModelLeaseDrift)?;
        let observed = self.worker.observe_effective_state(cancellation)?;
        if !verify_live_effective_state(&self.snapshot, &observed) {
            return Err(GenerationOperationError::EffectiveStateDrift);
        }
        check_operation_active(cancellation, self.deadline)?;
        Ok(())
    }

    fn close_once(&mut self) -> Option<GenerationOperationCleanupError> {
        if self.closed {
            return None;
        }
        self.closed = true;
        run_mandatory_cleanup(
            &mut self.worker,
            self.runtime_package_lease,
            self.model_package_lease,
        )
    }
}

impl Drop for GenerationOperationAuthority<'_, '_> {
    fn drop(&mut self) {
        let _ = self.close_once();
    }
}

impl fmt::Debug for GenerationOperationAuthority<'_, '_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("GenerationOperationAuthority")
            .field(
                "active_generation_binding_id",
                self.snapshot.active_generation_binding_id(),
            )
            .field(
                "generation_qualification_id",
                self.snapshot.generation_qualification_id(),
            )
            .field(
                "target_generation_system_id",
                self.snapshot.target_generation_system_id(),
            )
            .field("invalidated", &self.invalidated)
            .field("closed", &self.closed)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
#[path = "generation_operation_authority/tests.rs"]
pub(crate) mod tests;
