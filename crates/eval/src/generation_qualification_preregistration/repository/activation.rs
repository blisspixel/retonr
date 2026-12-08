//! Durable schema-20 activation and deactivation facade for the eval repository.

use rewrite_model::ActiveGenerationBindingV1;
#[cfg(test)]
use rewrite_model::GenerationActivationDecisionV1;
use rewrite_model_store::{
    ActiveGenerationBindingV1ReadInput, GenerationActivationDecisionV1Input,
    GenerationActivationDecisionV1ReadInput, GenerationActivationV1TransactionError, StoreError,
    WriteDisposition,
};
use rewrite_types::CancellationToken;

use super::GenerationQualificationPreregistrationRepository;

/// Content-free persistence outcome failure for schema-20 activation transitions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ActivationRepositoryError {
    Cancelled,
    QualificationInvalidated,
    Conflict,
    DurableVerification,
}

impl GenerationQualificationPreregistrationRepository {
    pub(crate) fn persist_generation_activation(
        &mut self,
        input: GenerationActivationDecisionV1Input<'_>,
        cancellation: &CancellationToken,
    ) -> Result<WriteDisposition, ActivationRepositoryError> {
        if cancellation.is_cancelled() {
            return Err(ActivationRepositoryError::Cancelled);
        }
        let disposition = self
            .store
            .transact_generation_activation_decision_v1(input, || {
                if cancellation.is_cancelled() {
                    Err(ActivationRepositoryError::Cancelled)
                } else {
                    Ok(())
                }
            })
            .map_err(|error| match error {
                GenerationActivationV1TransactionError::Gate(error) => error,
                GenerationActivationV1TransactionError::Store(error) => {
                    map_activation_store_error(&error)
                }
            })?;

        match input {
            GenerationActivationDecisionV1Input::Activate { decision, binding } => {
                let stored_decision = self
                    .store
                    .generation_activation_decision_v1(GenerationActivationDecisionV1ReadInput {
                        decision,
                    })
                    .map_err(|error| map_activation_store_error(&error))?;
                if stored_decision.as_ref() != Some(decision) {
                    return Err(ActivationRepositoryError::DurableVerification);
                }
                let stored_binding = self
                    .store
                    .active_generation_binding_v1(ActiveGenerationBindingV1ReadInput { binding })
                    .map_err(|error| map_activation_store_error(&error))?;
                if stored_binding.as_ref() != Some(binding) {
                    return Err(ActivationRepositoryError::DurableVerification);
                }
            }
            GenerationActivationDecisionV1Input::Deactivate { decision, .. } => {
                let stored_decision = self
                    .store
                    .generation_activation_decision_v1(GenerationActivationDecisionV1ReadInput {
                        decision,
                    })
                    .map_err(|error| map_activation_store_error(&error))?;
                if stored_decision.as_ref() != Some(decision) {
                    return Err(ActivationRepositoryError::DurableVerification);
                }
                let has_active = self
                    .store
                    .has_active_generation_binding_v1()
                    .map_err(|error| map_activation_store_error(&error))?;
                if has_active {
                    return Err(ActivationRepositoryError::DurableVerification);
                }
            }
        }

        if cancellation.is_cancelled() {
            return Err(ActivationRepositoryError::Cancelled);
        }
        Ok(disposition)
    }

    pub(crate) fn read_active_generation_binding(
        &self,
        binding: &ActiveGenerationBindingV1,
    ) -> Result<Option<ActiveGenerationBindingV1>, ActivationRepositoryError> {
        self.store
            .active_generation_binding_v1(ActiveGenerationBindingV1ReadInput { binding })
            .map_err(|error| map_activation_store_error(&error))
    }

    #[cfg(test)]
    pub(crate) fn has_active_generation_binding(&self) -> Result<bool, ActivationRepositoryError> {
        self.store
            .has_active_generation_binding_v1()
            .map_err(|error| map_activation_store_error(&error))
    }

    #[cfg(test)]
    pub(crate) fn read_generation_activation_decision(
        &self,
        decision: &GenerationActivationDecisionV1,
    ) -> Result<Option<GenerationActivationDecisionV1>, ActivationRepositoryError> {
        self.store
            .generation_activation_decision_v1(GenerationActivationDecisionV1ReadInput { decision })
            .map_err(|error| map_activation_store_error(&error))
    }
}

const fn map_activation_store_error(error: &StoreError) -> ActivationRepositoryError {
    match error {
        StoreError::InvalidActiveBinding => ActivationRepositoryError::QualificationInvalidated,
        StoreError::ImmutableConflict => ActivationRepositoryError::Conflict,
        _ => ActivationRepositoryError::DurableVerification,
    }
}
