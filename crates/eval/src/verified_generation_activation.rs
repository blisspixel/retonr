//! Nonforgeable live authority over one active Qualified generation binding.
//!
//! Activating a [`VerifiedGenerationQualification`] records one schema-20
//! `GenerationActivationDecisionV1` and updates the single active slot
//! (`ActiveGenerationBindingV1`). This authority confirms durable activation
//! state only; it grants no launch, runtime, or live-use authority.

use std::fmt;

use rewrite_model::{
    ActiveGenerationBindingV1, ActiveGenerationBindingV1Relations, GenerationActivationDecisionV1,
    GenerationActivationDecisionV1Relations, GenerationQualificationRecordV1,
    GenerationQualificationStatusV1, GenerationSystemRecordV1,
};
use rewrite_model_store::{GenerationActivationDecisionV1Input, WriteDisposition};
use rewrite_types::{CancellationToken, Digest};
use thiserror::Error;

use crate::{
    VerifiedGenerationQualification,
    generation_qualification_preregistration::{
        ActivationRepositoryError, GenerationQualificationPreregistrationRepository,
    },
};

#[cfg(test)]
mod tests;

/// Content-free failure during generation activation, revalidation, or deactivation.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum VerifiedGenerationActivationError {
    /// Cooperative cancellation was observed.
    #[error("verified generation activation was cancelled")]
    Cancelled,
    /// Qualification record status is not Qualified.
    #[error("generation activation requires a qualified record")]
    NotQualified,
    /// Live join authorities or mandatory settlement finalizers failed revalidation.
    #[error("generation activation live authority failed")]
    JoinAuthority,
    /// Canonical activation decision or active binding derivation failed.
    #[error("generation activation contract derivation failed")]
    DerivationFailed,
    /// The underlying qualification record has been invalidated in durable state.
    #[error("generation qualification record has been invalidated")]
    QualificationInvalidated,
    /// A stale or conflicting activation decision collided with durable state.
    #[error("generation activation conflicted with durable state")]
    Conflict,
    /// Durable activation write or cold readback verification failed.
    #[error("generation activation durable verification failed")]
    DurableVerification,
}

/// Noncloneable and nonserializable live authority over one active generation binding.
///
/// This authority proves that one [`VerifiedGenerationQualification`] was
/// persisted through schema-20 activation with confirmed cold readback and
/// revalidated live join authorities. It grants no launch, runtime, or
/// live-use authority.
///
/// ```compile_fail
/// use rewrite_eval::VerifiedGenerationActivation;
///
/// fn clone_authority(value: VerifiedGenerationActivation<'_, '_, '_, '_>) {
///     let _forged = value.clone();
/// }
/// ```
///
/// ```compile_fail
/// use rewrite_eval::VerifiedGenerationActivation;
///
/// fn serialize_authority(value: &VerifiedGenerationActivation<'_, '_, '_, '_>) {
///     let _bytes = serde_json::to_vec(value).expect("authority must not serialize");
/// }
/// ```
pub struct VerifiedGenerationActivation<'store, 'records, 'model, 'runtime> {
    qualification: VerifiedGenerationQualification<'store, 'records, 'model, 'runtime>,
    activation_decision: GenerationActivationDecisionV1,
    active_binding: ActiveGenerationBindingV1,
}

impl<'store, 'records, 'model, 'runtime>
    VerifiedGenerationActivation<'store, 'records, 'model, 'runtime>
{
    /// Returns the underlying verified generation qualification authority.
    #[must_use]
    pub const fn qualification(
        &self,
    ) -> &VerifiedGenerationQualification<'store, 'records, 'model, 'runtime> {
        &self.qualification
    }

    /// Returns the exact authorizing `Activate` decision record.
    #[must_use]
    pub const fn activation_decision(&self) -> &GenerationActivationDecisionV1 {
        &self.activation_decision
    }

    /// Returns the exact persisted active generation binding record.
    #[must_use]
    pub const fn active_binding(&self) -> &ActiveGenerationBindingV1 {
        &self.active_binding
    }

    /// Returns the exact terminal qualification record.
    #[must_use]
    pub const fn qualification_record(&self) -> &GenerationQualificationRecordV1 {
        self.qualification.qualification_record()
    }

    /// Returns the exact active target generation-system record.
    #[must_use]
    pub const fn target_generation_system(&self) -> &GenerationSystemRecordV1 {
        self.qualification.target_generation_system()
    }

    /// Freshly revalidates live join authorities and durable active binding state.
    ///
    /// Fails closed if the qualification was invalidated in the store, if slot 1
    /// was cleared or superseded by another binding, or if live join revalidation
    /// fails.
    ///
    /// # Errors
    ///
    /// Returns a content-free error on cancellation, live join failure,
    /// qualification invalidation, or durable slot mismatch.
    pub fn revalidate(
        &mut self,
        repository: &GenerationQualificationPreregistrationRepository,
        cancellation: &CancellationToken,
    ) -> Result<(), VerifiedGenerationActivationError> {
        if cancellation.is_cancelled() {
            return Err(VerifiedGenerationActivationError::Cancelled);
        }
        self.qualification
            .revalidate(cancellation)
            .map_err(map_qualification_error)?;
        self.qualification
            .revalidate_for_mandatory_settlement_finalization()
            .map_err(map_qualification_error)?;

        let stored = repository
            .read_active_generation_binding(&self.active_binding)
            .map_err(map_repository_error)?;
        if stored.as_ref() != Some(&self.active_binding) {
            return Err(VerifiedGenerationActivationError::DurableVerification);
        }
        if cancellation.is_cancelled() {
            return Err(VerifiedGenerationActivationError::Cancelled);
        }
        Ok(())
    }

    /// Consumes this activation authority, records a schema-20 `Deactivate`
    /// decision, clears slot 1, and returns the underlying qualification authority.
    ///
    /// # Errors
    ///
    /// Returns a content-free error on cancellation, live finalization failure,
    /// conflicting decision replay, or durable readback mismatch.
    pub fn deactivate(
        mut self,
        repository: &mut GenerationQualificationPreregistrationRepository,
        request_digest: &Digest,
        cancellation: &CancellationToken,
    ) -> Result<
        (
            GenerationActivationDecisionV1,
            WriteDisposition,
            VerifiedGenerationQualification<'store, 'records, 'model, 'runtime>,
        ),
        VerifiedGenerationActivationError,
    > {
        if cancellation.is_cancelled() {
            return Err(VerifiedGenerationActivationError::Cancelled);
        }
        self.qualification
            .revalidate(cancellation)
            .map_err(map_qualification_error)?;
        self.qualification
            .revalidate_for_mandatory_settlement_finalization()
            .map_err(map_qualification_error)?;

        let decision = GenerationActivationDecisionV1::new(
            &GenerationActivationDecisionV1Relations::Deactivate { request_digest },
        )
        .map_err(|_| VerifiedGenerationActivationError::DerivationFailed)?;

        let disposition = repository
            .persist_generation_activation(
                GenerationActivationDecisionV1Input::Deactivate {
                    decision: &decision,
                    expected_binding: Some(&self.active_binding),
                },
                cancellation,
            )
            .map_err(map_repository_error)?;

        self.qualification
            .revalidate(cancellation)
            .map_err(map_qualification_error)?;
        self.qualification
            .revalidate_for_mandatory_settlement_finalization()
            .map_err(map_qualification_error)?;
        if cancellation.is_cancelled() {
            return Err(VerifiedGenerationActivationError::Cancelled);
        }
        Ok((decision, disposition, self.qualification))
    }
}

impl fmt::Debug for VerifiedGenerationActivation<'_, '_, '_, '_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("VerifiedGenerationActivation")
            .field(
                "active_generation_binding_id",
                self.active_binding.active_generation_binding_id(),
            )
            .field(
                "generation_activation_decision_id",
                self.activation_decision.generation_activation_decision_id(),
            )
            .field(
                "generation_qualification_id",
                self.qualification_record().generation_qualification_id(),
            )
            .finish_non_exhaustive()
    }
}

/// Stateless compiler for one verified generation activation authority.
#[derive(Clone, Copy, Debug, Default)]
pub struct VerifiedGenerationActivationCompiler;

impl VerifiedGenerationActivationCompiler {
    /// Activates one [`VerifiedGenerationQualification`] via schema-20 durable
    /// storage and confirms cold readback.
    ///
    /// This transition requires an existing, non-invalidated `Qualified` record
    /// and live join revalidation. The returned authority grants no launch,
    /// runtime, or live-use authority.
    ///
    /// # Errors
    ///
    /// Returns a content-free error if cancellation is observed, live authority
    /// revalidation fails, the qualification has been invalidated, a stale
    /// decision conflicts, or durable readback disagrees.
    pub fn activate<'store, 'records, 'model, 'runtime>(
        repository: &mut GenerationQualificationPreregistrationRepository,
        mut qualification: VerifiedGenerationQualification<'store, 'records, 'model, 'runtime>,
        request_digest: &Digest,
        cancellation: &CancellationToken,
    ) -> Result<
        (
            VerifiedGenerationActivation<'store, 'records, 'model, 'runtime>,
            WriteDisposition,
        ),
        VerifiedGenerationActivationError,
    > {
        if cancellation.is_cancelled() {
            return Err(VerifiedGenerationActivationError::Cancelled);
        }
        if qualification.qualification_record().status()
            != GenerationQualificationStatusV1::Qualified
        {
            return Err(VerifiedGenerationActivationError::NotQualified);
        }

        qualification
            .revalidate(cancellation)
            .map_err(map_qualification_error)?;
        qualification
            .revalidate_for_mandatory_settlement_finalization()
            .map_err(map_qualification_error)?;

        let decision = GenerationActivationDecisionV1::new(
            &GenerationActivationDecisionV1Relations::Activate {
                qualification_record: qualification.qualification_record(),
                request_digest,
            },
        )
        .map_err(|_| VerifiedGenerationActivationError::DerivationFailed)?;
        let binding = ActiveGenerationBindingV1::new(&ActiveGenerationBindingV1Relations {
            activation_decision: &decision,
            qualification_record: qualification.qualification_record(),
        })
        .map_err(|_| VerifiedGenerationActivationError::DerivationFailed)?;

        let disposition = repository
            .persist_generation_activation(
                GenerationActivationDecisionV1Input::Activate {
                    decision: &decision,
                    binding: &binding,
                },
                cancellation,
            )
            .map_err(map_repository_error)?;

        qualification
            .revalidate(cancellation)
            .map_err(map_qualification_error)?;
        qualification
            .revalidate_for_mandatory_settlement_finalization()
            .map_err(map_qualification_error)?;
        if cancellation.is_cancelled() {
            return Err(VerifiedGenerationActivationError::Cancelled);
        }

        Ok((
            VerifiedGenerationActivation {
                qualification,
                activation_decision: decision,
                active_binding: binding,
            },
            disposition,
        ))
    }
}

const fn map_qualification_error(
    error: crate::VerifiedGenerationQualificationError,
) -> VerifiedGenerationActivationError {
    match error {
        crate::VerifiedGenerationQualificationError::Cancelled => {
            VerifiedGenerationActivationError::Cancelled
        }
        crate::VerifiedGenerationQualificationError::NotQualified => {
            VerifiedGenerationActivationError::NotQualified
        }
        _ => VerifiedGenerationActivationError::JoinAuthority,
    }
}

const fn map_repository_error(
    error: ActivationRepositoryError,
) -> VerifiedGenerationActivationError {
    match error {
        ActivationRepositoryError::Cancelled => VerifiedGenerationActivationError::Cancelled,
        ActivationRepositoryError::QualificationInvalidated => {
            VerifiedGenerationActivationError::QualificationInvalidated
        }
        ActivationRepositoryError::Conflict => VerifiedGenerationActivationError::Conflict,
        ActivationRepositoryError::DurableVerification => {
            VerifiedGenerationActivationError::DurableVerification
        }
    }
}
