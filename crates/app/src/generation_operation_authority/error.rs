//! Content-free error types for the app-owned live generation operation gate.

use thiserror::Error;

/// Failure during mandatory uncancelled operation cleanup or final lease revalidation.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum GenerationOperationCleanupError {
    /// Closing the managed generation worker process tree failed.
    #[error("managed generation worker cleanup failed")]
    WorkerClose,
    /// Independent post-operation runtime package lease revalidation failed.
    #[error("runtime package lease final revalidation failed")]
    RuntimeLeaseRevalidation,
    /// Independent post-operation model package lease revalidation failed.
    #[error("model package lease final revalidation failed")]
    ModelLeaseRevalidation,
    /// Two or more independent finalization steps failed.
    #[error("multiple mandatory generation operation cleanup checks failed")]
    Multiple {
        /// Whether closing the managed worker failed.
        worker_close_failed: bool,
        /// Whether final runtime-package lease revalidation failed.
        runtime_lease_failed: bool,
        /// Whether final model-package lease revalidation failed.
        model_lease_failed: bool,
    },
}

impl GenerationOperationCleanupError {
    pub(super) const fn combine(
        worker_close_failed: bool,
        runtime_lease_failed: bool,
        model_lease_failed: bool,
    ) -> Option<Self> {
        match (
            worker_close_failed,
            runtime_lease_failed,
            model_lease_failed,
        ) {
            (false, false, false) => None,
            (true, false, false) => Some(Self::WorkerClose),
            (false, true, false) => Some(Self::RuntimeLeaseRevalidation),
            (false, false, true) => Some(Self::ModelLeaseRevalidation),
            _ => Some(Self::Multiple {
                worker_close_failed,
                runtime_lease_failed,
                model_lease_failed,
            }),
        }
    }
}

/// Content-free fail-closed failure of one generation operation admission or execution.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum GenerationOperationError {
    /// Cooperative cancellation was observed before completion.
    #[error("generation operation was cancelled")]
    Cancelled,
    /// The operation's absolute deadline expired before completion.
    #[error("generation operation deadline expired")]
    DeadlineExceeded,
    /// The caller's request violated bounded policy or did not match the active system.
    #[error("generation operation request is invalid or disagrees with active system policy")]
    InvalidRequest,
    /// No active schema-20 generation binding exists in slot 1.
    #[error("no active schema-20 generation binding exists")]
    NoActiveBinding,
    /// The schema-20 active generation binding's qualification has been invalidated.
    #[error("active schema-20 generation binding has been invalidated")]
    BindingInvalidated,
    /// The schema-20 active generation binding failed cross-table integrity checks.
    #[error("active schema-20 generation binding is corrupt")]
    BindingCorrupt,
    /// The artifact repository could not be read safely.
    #[error("artifact repository could not be read for generation operation")]
    RepositoryError,
    /// The runtime package lease did not match the active generation system.
    #[error("runtime package lease does not match the active generation system")]
    RuntimePackageMismatch,
    /// The model package lease did not match the active generation system.
    #[error("model package lease does not match the active generation system")]
    ModelPackageMismatch,
    /// The admitted runtime authority did not match the active generation system.
    #[error("admitted runtime authority does not match the active generation system")]
    AdmissionAuthorityMismatch,
    /// The managed generation path authority did not match the active generation system.
    #[error("managed generation path authority does not match the active generation system")]
    GenerationPathMismatch,
    /// The live managed worker effective state disagreed with the qualified system.
    #[error("live managed worker effective state does not match the active generation system")]
    EffectiveStateMismatch,
    /// Runtime package lease revalidation detected drift; candidate batch discarded.
    #[error("runtime package lease drifted during generation; candidate batch discarded")]
    RuntimeLeaseDrift,
    /// Model package lease revalidation detected drift; candidate batch discarded.
    #[error("model package lease drifted during generation; candidate batch discarded")]
    ModelLeaseDrift,
    /// Slot 1 active generation binding changed or was cleared; candidate batch discarded.
    #[error("active generation binding changed during operation; candidate batch discarded")]
    ActiveBindingChanged,
    /// Live managed worker effective state drifted during operation; candidate batch discarded.
    #[error("live managed worker effective state drifted; candidate batch discarded")]
    EffectiveStateDrift,
    /// The operation authority was already invalidated by a prior drift check.
    #[error("generation operation authority has been invalidated")]
    OperationInvalidated,
    /// The managed worker failed while executing or observing the candidate batch.
    #[error("managed generation worker execution failed")]
    WorkerExecutionFailed,
    /// Live managed candidate generation traffic is not available on this worker boundary.
    #[error("live managed generation worker traffic is unavailable")]
    WorkerUnsupported,
    /// Mandatory uncancelled cleanup or final lease revalidation failed after execution.
    #[error("generation operation mandatory cleanup failed")]
    CleanupFailed(#[source] GenerationOperationCleanupError),
    /// Both the primary operation and mandatory uncancelled cleanup failed.
    #[error("generation operation failed and mandatory cleanup also failed")]
    OperationAndCleanupFailed {
        /// Primary admission, execution, or drift failure.
        primary: Box<Self>,
        /// Independent uncancelled cleanup or final revalidation failure.
        cleanup: GenerationOperationCleanupError,
    },
}

impl GenerationOperationError {
    pub(super) fn combine_with_cleanup(
        primary: Self,
        cleanup: Option<GenerationOperationCleanupError>,
    ) -> Self {
        match cleanup {
            None => primary,
            Some(cleanup) => Self::OperationAndCleanupFailed {
                primary: Box::new(primary),
                cleanup,
            },
        }
    }
}
