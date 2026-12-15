use rewrite_model::{
    ActiveGenerationBindingId, ArtifactId, GenerationActivationDecisionId,
    GenerationQualificationId, GenerationSystemId, QualificationId, QualificationRecord,
};
use rewrite_model_store::{
    ActiveGenerationBindingLoadError, ArtifactStateStore, StoreError,
    VerifiedActiveGenerationBindingSnapshot,
};

use super::{ArtifactRepository, ArtifactRepositoryError, RepositoryLockMode, finish_operation};

/// Read-only status of the schema-20 active generation binding slot.
///
/// Cold storage verification is informational only and grants no launch,
/// runtime, request, or live-use authority.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Schema20ActiveGenerationState {
    /// Slot 1 is empty: no schema-20 generation binding is active.
    Absent,
    /// Slot 1 holds a verified, non-invalidated schema-20 active binding.
    Active(Box<VerifiedActiveGenerationBindingSnapshot>),
    /// Slot 1 references a qualification that has been invalidated in durable state.
    Invalidated {
        /// Active binding identity observed in slot 1.
        active_generation_binding_id: ActiveGenerationBindingId,
        /// Authorizing activation decision identity observed in slot 1.
        generation_activation_decision_id: GenerationActivationDecisionId,
        /// Invalidated qualification identity observed in slot 1.
        generation_qualification_id: GenerationQualificationId,
        /// Target generation-system identity observed in slot 1.
        target_generation_system_id: GenerationSystemId,
    },
    /// Slot 1 or its cross-table dependencies are corrupt or missing parents.
    Corrupt,
}

/// Read-only summary of a historical legacy v1 generation binding.
///
/// Legacy v1 generation bindings are permanently deauthorized and inactive.
/// They are never promoted or translated into schema-20 authority.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegacyV1GenerationBindingSummary {
    /// Legacy artifact identity recorded in `active_bindings`.
    pub artifact_id: ArtifactId,
    /// Legacy qualification identity recorded in `active_bindings`.
    pub qualification_id: QualificationId,
}

/// Combined read-only inspection of schema-20 active generation state and any
/// historical inactive legacy v1 generation binding.
///
/// This report grants no launch, runtime, request, or live-use authority.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GenerationBindingInspection {
    /// Current schema-20 slot-1 active generation state.
    pub schema_20: Schema20ActiveGenerationState,
    /// Historical legacy v1 generation binding, if present.
    ///
    /// Legacy v1 generation bindings are always inactive and deauthorized.
    pub legacy_v1_generation: Option<LegacyV1GenerationBindingSummary>,
}

impl ArtifactRepository {
    /// Cold-loads the active schema-20 generation binding after cross-table
    /// integrity and invalidation verification.
    ///
    /// Historical legacy v1 generation bindings in `active_bindings` are never
    /// returned or translated into schema-20 authority. The call is read-only
    /// and grants no launch, runtime, request, or live-use authority.
    ///
    /// # Errors
    ///
    /// Returns [`ArtifactRepositoryError`] when the repository is absent, busy,
    /// incompatible, or the schema-20 active binding is invalidated or corrupt.
    pub fn active_generation_binding(
        &self,
    ) -> Result<Option<VerifiedActiveGenerationBindingSnapshot>, ArtifactRepositoryError> {
        self.require_data_directory()?;
        let mut guard = self.pin_data_directory(RepositoryLockMode::ExistingShared)?;
        guard.recheck()?;
        let result = (|| {
            guard.pin_state_database()?;
            guard.recheck()?;
            let store = ArtifactStateStore::open_existing_read_only(&self.state_database())?;
            guard.recheck()?;
            store
                .load_active_generation_binding_v1()
                .map_err(ArtifactRepositoryError::ActiveGenerationLoad)
        })();
        finish_operation(result, guard.recheck())
    }

    /// Inspects both schema-20 active generation state and any historical
    /// inactive legacy v1 generation binding in one read-only locked pass.
    ///
    /// Invalidated or corrupt schema-20 bindings are reported as structured
    /// variants of [`Schema20ActiveGenerationState`] rather than failing the
    /// whole inspection, while database or repository lock failures remain errors.
    /// Historical legacy v1 bindings are always reported as inactive and never
    /// grant live generation authority.
    ///
    /// # Errors
    ///
    /// Returns [`ArtifactRepositoryError`] when the repository is absent, busy,
    /// incompatible, or cannot be read safely.
    pub fn inspect_generation_binding(
        &self,
    ) -> Result<GenerationBindingInspection, ArtifactRepositoryError> {
        self.require_data_directory()?;
        let mut guard = self.pin_data_directory(RepositoryLockMode::ExistingShared)?;
        guard.recheck()?;
        let result = (|| {
            guard.pin_state_database()?;
            guard.recheck()?;
            let store = ArtifactStateStore::open_existing_read_only(&self.state_database())?;
            guard.recheck()?;
            let schema_20 = match store.load_active_generation_binding_v1() {
                Ok(None) => Schema20ActiveGenerationState::Absent,
                Ok(Some(snapshot)) => Schema20ActiveGenerationState::Active(Box::new(snapshot)),
                Err(ActiveGenerationBindingLoadError::QualificationInvalidated {
                    active_generation_binding_id,
                    generation_activation_decision_id,
                    generation_qualification_id,
                    target_generation_system_id,
                }) => Schema20ActiveGenerationState::Invalidated {
                    active_generation_binding_id,
                    generation_activation_decision_id,
                    generation_qualification_id,
                    target_generation_system_id,
                },
                Err(
                    ActiveGenerationBindingLoadError::CorruptRecord
                    | ActiveGenerationBindingLoadError::MissingParent,
                ) => Schema20ActiveGenerationState::Corrupt,
                Err(ActiveGenerationBindingLoadError::Database(error)) => {
                    return Err(ArtifactRepositoryError::State(error));
                }
            };
            let legacy_v1_generation = store.legacy_v1_generation_binding()?.map(|binding| {
                LegacyV1GenerationBindingSummary {
                    artifact_id: binding.artifact_id,
                    qualification_id: binding.qualification_id,
                }
            });
            Ok(GenerationBindingInspection {
                schema_20,
                legacy_v1_generation,
            })
        })();
        finish_operation(result, guard.recheck())
    }

    /// Reloads one historical legacy v1 qualification record after revalidating
    /// durable identity.
    ///
    /// The call is read-only and preserves historical readability only. It does
    /// not activate a role, attach a runtime, or authorize generation.
    ///
    /// # Errors
    ///
    /// Returns [`ArtifactRepositoryError`] when the repository is absent, busy,
    /// incompatible, or the qualification cannot be reloaded.
    pub fn generation_qualification(
        &self,
        qualification_id: &QualificationId,
    ) -> Result<QualificationRecord, ArtifactRepositoryError> {
        self.require_data_directory()?;
        let mut guard = self.pin_data_directory(RepositoryLockMode::ExistingShared)?;
        guard.recheck()?;
        let result = (|| {
            guard.pin_state_database()?;
            guard.recheck()?;
            let store = ArtifactStateStore::open_existing_read_only(&self.state_database())?;
            guard.recheck()?;
            store
                .qualification(qualification_id)?
                .ok_or(ArtifactRepositoryError::State(StoreError::MissingRecord))
        })();
        finish_operation(result, guard.recheck())
    }
}
