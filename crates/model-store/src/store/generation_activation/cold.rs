//! Cold read-only verification and loading of slot 1 in `active_generation_bindings`.
//!
//! This module reads durable schema-20 rows without caller-supplied expected
//! values, cross-validates binding, activation decision, qualification record,
//! invalidation state, and the bound generation-system foundation, and returns
//! an inert snapshot. Reading durable rows grants no launch, runtime, request,
//! or live-use authority.

use std::fmt;

use rewrite_model::{
    ACTIVE_GENERATION_BINDING_ID_DOMAIN, ActiveGenerationBindingId, ArtifactSetManifest,
    EffectivePackageEvidenceV2, EffectiveRuntimeState, GENERATION_ACTIVATION_DECISION_ID_DOMAIN,
    GENERATION_QUALIFICATION_RECORD_ID_DOMAIN, GenerationActivationActionV1,
    GenerationActivationDecisionId, GenerationQualificationId,
    GenerationQualificationLicenseEvidenceId, GenerationQualificationOperationPolicyId,
    GenerationQualificationOperationReceiptId, GenerationQualificationPlatformEvidenceId,
    GenerationQualificationRequestProjectionId, GenerationQualificationStatusV1,
    GenerationSystemId, GenerationSystemRecordV1, MAX_ACTIVE_GENERATION_BINDING_CANONICAL_BYTES,
    MAX_ACTIVE_GENERATION_BINDING_JSON_BYTES, MAX_GENERATION_ACTIVATION_DECISION_CANONICAL_BYTES,
    MAX_GENERATION_ACTIVATION_DECISION_JSON_BYTES,
    MAX_GENERATION_QUALIFICATION_RECORD_CANONICAL_BYTES,
    MAX_GENERATION_QUALIFICATION_RECORD_JSON_BYTES, ModelPackageManifest, RuntimeBuildIdentity,
    RuntimePackageManifest,
};
use rewrite_types::Digest;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::read::{self, BindingRow, DecisionRow};
use crate::StoreError;
use crate::store::generation_qualification_record::read::{
    self as qualification_read, RecordRow as QualificationRow,
};
use crate::store::generation_system_foundation::read::{
    LoadedGenerationSystemFoundation, load_foundation_closure,
};

const GENERATION_QUALIFICATION_SCHEMA_VERSION: u32 = 1;

/// Content-free failure while cold-loading the schema-20 active generation binding.
#[derive(Debug, Error)]
pub enum ActiveGenerationBindingLoadError {
    /// The qualification backing slot 1 has been invalidated in durable state.
    #[error("active generation binding qualification has been invalidated")]
    QualificationInvalidated {
        /// Active binding identity observed in slot 1.
        active_generation_binding_id: ActiveGenerationBindingId,
        /// Authorizing activation decision identity observed in slot 1.
        generation_activation_decision_id: GenerationActivationDecisionId,
        /// Invalidated qualification identity observed in slot 1.
        generation_qualification_id: GenerationQualificationId,
        /// Target generation-system identity observed in slot 1.
        target_generation_system_id: GenerationSystemId,
    },
    /// Cross-table rows, canonical bytes, digests, or status checks failed validation.
    #[error("active generation binding durable state failed integrity validation")]
    CorruptRecord,
    /// A required parent record referenced by slot 1 was missing.
    #[error("active generation binding parent record is missing")]
    MissingParent,
    /// The underlying database query or transaction failed.
    #[error("active generation binding database operation failed")]
    Database(#[source] StoreError),
}

impl From<rusqlite::Error> for ActiveGenerationBindingLoadError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(StoreError::from(error))
    }
}

/// Cold read-only snapshot of one verified, non-invalidated schema-20 active
/// generation binding and its reloaded generation-system foundation.
///
/// This snapshot represents durable storage evidence only. It is not a live
/// capability and grants no launch, runtime, request, or live-use authority.
#[derive(Clone, Eq, PartialEq)]
pub struct VerifiedActiveGenerationBindingSnapshot {
    active_generation_binding_id: ActiveGenerationBindingId,
    generation_activation_decision_id: GenerationActivationDecisionId,
    generation_qualification_id: GenerationQualificationId,
    target_generation_system_id: GenerationSystemId,
    baseline_generation_system_id: GenerationSystemId,
    operation_policy_id: GenerationQualificationOperationPolicyId,
    request_projection_id: GenerationQualificationRequestProjectionId,
    platform_evidence_id: GenerationQualificationPlatformEvidenceId,
    license_evidence_id: GenerationQualificationLicenseEvidenceId,
    operation_receipt_id: GenerationQualificationOperationReceiptId,
    generation_system: GenerationSystemRecordV1,
    effective_package_evidence_v2: EffectivePackageEvidenceV2,
    runtime_package_manifest: RuntimePackageManifest,
    runtime_build: RuntimeBuildIdentity,
    effective_runtime_state: EffectiveRuntimeState,
    model_artifact_set: ArtifactSetManifest,
    model_package_manifest: ModelPackageManifest,
}

impl VerifiedActiveGenerationBindingSnapshot {
    /// Returns the content-derived active generation binding identity.
    #[must_use]
    pub const fn active_generation_binding_id(&self) -> &ActiveGenerationBindingId {
        &self.active_generation_binding_id
    }

    /// Returns the authorizing `Activate` decision identity.
    #[must_use]
    pub const fn generation_activation_decision_id(&self) -> &GenerationActivationDecisionId {
        &self.generation_activation_decision_id
    }

    /// Returns the active qualification identity.
    #[must_use]
    pub const fn generation_qualification_id(&self) -> &GenerationQualificationId {
        &self.generation_qualification_id
    }

    /// Returns the active target generation-system identity.
    #[must_use]
    pub const fn target_generation_system_id(&self) -> &GenerationSystemId {
        &self.target_generation_system_id
    }

    /// Returns the baseline generation-system identity recorded by qualification.
    #[must_use]
    pub const fn baseline_generation_system_id(&self) -> &GenerationSystemId {
        &self.baseline_generation_system_id
    }

    /// Returns the operation-policy identity recorded by qualification.
    #[must_use]
    pub const fn operation_policy_id(&self) -> &GenerationQualificationOperationPolicyId {
        &self.operation_policy_id
    }

    /// Returns the request-projection identity recorded by qualification.
    #[must_use]
    pub const fn request_projection_id(&self) -> &GenerationQualificationRequestProjectionId {
        &self.request_projection_id
    }

    /// Returns the platform-evidence identity recorded by qualification.
    #[must_use]
    pub const fn platform_evidence_id(&self) -> &GenerationQualificationPlatformEvidenceId {
        &self.platform_evidence_id
    }

    /// Returns the license-evidence identity recorded by qualification.
    #[must_use]
    pub const fn license_evidence_id(&self) -> &GenerationQualificationLicenseEvidenceId {
        &self.license_evidence_id
    }

    /// Returns the operation-receipt identity recorded by qualification.
    #[must_use]
    pub const fn operation_receipt_id(&self) -> &GenerationQualificationOperationReceiptId {
        &self.operation_receipt_id
    }

    /// Returns the qualification status verified on cold load (`Qualified`).
    #[must_use]
    pub const fn qualification_status(&self) -> GenerationQualificationStatusV1 {
        GenerationQualificationStatusV1::Qualified
    }

    /// Returns whether the qualification was invalidated (always `false` for a loaded snapshot).
    #[must_use]
    pub const fn is_invalidated(&self) -> bool {
        false
    }

    /// Returns the recursively revalidated target generation-system record.
    #[must_use]
    pub const fn generation_system(&self) -> &GenerationSystemRecordV1 {
        &self.generation_system
    }

    /// Returns the recursively revalidated effective-package V2 evidence.
    #[must_use]
    pub const fn effective_package_evidence_v2(&self) -> &EffectivePackageEvidenceV2 {
        &self.effective_package_evidence_v2
    }

    /// Returns the recursively revalidated runtime-package manifest.
    #[must_use]
    pub const fn runtime_package_manifest(&self) -> &RuntimePackageManifest {
        &self.runtime_package_manifest
    }

    /// Returns the recursively revalidated runtime-build identity.
    #[must_use]
    pub const fn runtime_build(&self) -> &RuntimeBuildIdentity {
        &self.runtime_build
    }

    /// Returns the recursively revalidated effective runtime state.
    #[must_use]
    pub const fn effective_runtime_state(&self) -> &EffectiveRuntimeState {
        &self.effective_runtime_state
    }

    /// Returns the recursively revalidated model artifact-set manifest.
    #[must_use]
    pub const fn model_artifact_set(&self) -> &ArtifactSetManifest {
        &self.model_artifact_set
    }

    /// Returns the recursively revalidated model-package manifest.
    #[must_use]
    pub const fn model_package_manifest(&self) -> &ModelPackageManifest {
        &self.model_package_manifest
    }
}

impl fmt::Debug for VerifiedActiveGenerationBindingSnapshot {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("VerifiedActiveGenerationBindingSnapshot")
            .field(
                "active_generation_binding_id",
                &self.active_generation_binding_id,
            )
            .field(
                "generation_activation_decision_id",
                &self.generation_activation_decision_id,
            )
            .field(
                "generation_qualification_id",
                &self.generation_qualification_id,
            )
            .field(
                "target_generation_system_id",
                &self.target_generation_system_id,
            )
            .finish_non_exhaustive()
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ColdBindingWire {
    schema_version: u32,
    generation_activation_decision_id: GenerationActivationDecisionId,
    generation_qualification_id: GenerationQualificationId,
    target_generation_system_id: GenerationSystemId,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ColdDecisionWire {
    schema_version: u32,
    action: GenerationActivationActionV1,
    request_digest: Digest,
    generation_qualification_id: Option<GenerationQualificationId>,
    target_generation_system_id: Option<GenerationSystemId>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ColdQualificationWire {
    schema_version: u32,
    target_generation_system_id: GenerationSystemId,
    baseline_generation_system_id: GenerationSystemId,
    operation_policy_id: GenerationQualificationOperationPolicyId,
    request_projection_id: GenerationQualificationRequestProjectionId,
    platform_evidence_id: GenerationQualificationPlatformEvidenceId,
    license_evidence_id: GenerationQualificationLicenseEvidenceId,
    operation_receipt_id: GenerationQualificationOperationReceiptId,
    status: GenerationQualificationStatusV1,
}

pub(super) fn load_active_binding_cold(
    connection: &Connection,
) -> Result<Option<VerifiedActiveGenerationBindingSnapshot>, ActiveGenerationBindingLoadError> {
    let Some(binding_row) = read::load_slot_one(connection).map_err(map_store_error)? else {
        return Ok(None);
    };
    let (binding_id, binding_wire) = verify_binding_row(&binding_row)?;

    let decision_row = read::load_decision_by_id(connection, &binding_row.decision)
        .map_err(map_store_error)?
        .ok_or(ActiveGenerationBindingLoadError::MissingParent)?;
    verify_decision_row(connection, &decision_row, &binding_wire)?;

    let qualification_row = qualification_read::load_by_id(connection, &binding_row.qualification)
        .map_err(map_store_error)?
        .ok_or(ActiveGenerationBindingLoadError::MissingParent)?;
    let qualification_wire =
        verify_qualification_row(connection, &qualification_row, &binding_wire)?;

    let foundation = load_foundation_closure(connection, &binding_wire.target_generation_system_id)
        .map_err(map_store_error)?
        .ok_or(ActiveGenerationBindingLoadError::MissingParent)?;

    let invalidated: i64 = connection.query_row(
        "SELECT count(*) FROM generation_qualification_invalidations
         WHERE generation_qualification_id = ?1",
        [binding_row.qualification.as_str()],
        |row| row.get(0),
    )?;
    if invalidated != 0 {
        return Err(ActiveGenerationBindingLoadError::QualificationInvalidated {
            active_generation_binding_id: binding_id,
            generation_activation_decision_id: binding_wire.generation_activation_decision_id,
            generation_qualification_id: binding_wire.generation_qualification_id,
            target_generation_system_id: binding_wire.target_generation_system_id,
        });
    }

    Ok(Some(build_snapshot(
        binding_id,
        binding_wire,
        qualification_wire,
        foundation,
    )))
}

fn build_snapshot(
    active_generation_binding_id: ActiveGenerationBindingId,
    binding: ColdBindingWire,
    qualification: ColdQualificationWire,
    foundation: LoadedGenerationSystemFoundation,
) -> VerifiedActiveGenerationBindingSnapshot {
    VerifiedActiveGenerationBindingSnapshot {
        active_generation_binding_id,
        generation_activation_decision_id: binding.generation_activation_decision_id,
        generation_qualification_id: binding.generation_qualification_id,
        target_generation_system_id: binding.target_generation_system_id,
        baseline_generation_system_id: qualification.baseline_generation_system_id,
        operation_policy_id: qualification.operation_policy_id,
        request_projection_id: qualification.request_projection_id,
        platform_evidence_id: qualification.platform_evidence_id,
        license_evidence_id: qualification.license_evidence_id,
        operation_receipt_id: qualification.operation_receipt_id,
        generation_system: foundation.generation_system,
        effective_package_evidence_v2: foundation.effective_package_evidence_v2,
        runtime_package_manifest: foundation.runtime_package_manifest,
        runtime_build: foundation.runtime_build,
        effective_runtime_state: foundation.effective_runtime_state,
        model_artifact_set: foundation.model_artifact_set,
        model_package_manifest: foundation.model_package_manifest,
    }
}

fn verify_binding_row(
    row: &BindingRow,
) -> Result<(ActiveGenerationBindingId, ColdBindingWire), ActiveGenerationBindingLoadError> {
    if row.bytes.is_empty() || row.bytes.len() > MAX_ACTIVE_GENERATION_BINDING_JSON_BYTES {
        return Err(ActiveGenerationBindingLoadError::CorruptRecord);
    }
    let wire: ColdBindingWire = serde_json::from_slice(&row.bytes)
        .map_err(|_| ActiveGenerationBindingLoadError::CorruptRecord)?;
    if wire.schema_version != GENERATION_QUALIFICATION_SCHEMA_VERSION {
        return Err(ActiveGenerationBindingLoadError::CorruptRecord);
    }
    let canonical_json =
        serde_json::to_vec(&wire).map_err(|_| ActiveGenerationBindingLoadError::CorruptRecord)?;
    if canonical_json != row.bytes {
        return Err(ActiveGenerationBindingLoadError::CorruptRecord);
    }
    if wire.generation_activation_decision_id.digest().as_str() != row.decision
        || wire.generation_qualification_id.digest().as_str() != row.qualification
        || wire.target_generation_system_id.digest().as_str() != row.target
    {
        return Err(ActiveGenerationBindingLoadError::CorruptRecord);
    }
    let mut id_bytes = ACTIVE_GENERATION_BINDING_ID_DOMAIN.to_vec();
    id_bytes.extend_from_slice(&wire.schema_version.to_be_bytes());
    id_bytes.extend_from_slice(
        wire.generation_activation_decision_id
            .digest()
            .as_str()
            .as_bytes(),
    );
    id_bytes.extend_from_slice(
        wire.generation_qualification_id
            .digest()
            .as_str()
            .as_bytes(),
    );
    id_bytes.extend_from_slice(
        wire.target_generation_system_id
            .digest()
            .as_str()
            .as_bytes(),
    );
    if id_bytes.len() > MAX_ACTIVE_GENERATION_BINDING_CANONICAL_BYTES {
        return Err(ActiveGenerationBindingLoadError::CorruptRecord);
    }
    let computed_digest = Digest::sha256(&id_bytes);
    if computed_digest.as_str() != row.id {
        return Err(ActiveGenerationBindingLoadError::CorruptRecord);
    }
    let binding_id: ActiveGenerationBindingId = serde_json::from_value(serde_json::Value::String(
        computed_digest.as_str().to_owned(),
    ))
    .map_err(|_| ActiveGenerationBindingLoadError::CorruptRecord)?;
    Ok((binding_id, wire))
}

fn verify_decision_row(
    connection: &Connection,
    row: &DecisionRow,
    binding: &ColdBindingWire,
) -> Result<(), ActiveGenerationBindingLoadError> {
    if row.bytes.is_empty() || row.bytes.len() > MAX_GENERATION_ACTIVATION_DECISION_JSON_BYTES {
        return Err(ActiveGenerationBindingLoadError::CorruptRecord);
    }
    let wire: ColdDecisionWire = serde_json::from_slice(&row.bytes)
        .map_err(|_| ActiveGenerationBindingLoadError::CorruptRecord)?;
    if wire.schema_version != GENERATION_QUALIFICATION_SCHEMA_VERSION
        || wire.action != GenerationActivationActionV1::Activate
    {
        return Err(ActiveGenerationBindingLoadError::CorruptRecord);
    }
    let canonical_json =
        serde_json::to_vec(&wire).map_err(|_| ActiveGenerationBindingLoadError::CorruptRecord)?;
    if canonical_json != row.bytes {
        return Err(ActiveGenerationBindingLoadError::CorruptRecord);
    }
    if row.action != wire.action.as_str()
        || wire.generation_qualification_id.as_ref() != Some(&binding.generation_qualification_id)
        || wire.target_generation_system_id.as_ref() != Some(&binding.target_generation_system_id)
        || row.qualification.as_deref()
            != Some(binding.generation_qualification_id.digest().as_str())
        || row.target.as_deref() != Some(binding.target_generation_system_id.digest().as_str())
    {
        return Err(ActiveGenerationBindingLoadError::CorruptRecord);
    }
    let mut id_bytes = GENERATION_ACTIVATION_DECISION_ID_DOMAIN.to_vec();
    id_bytes.extend_from_slice(&wire.schema_version.to_be_bytes());
    id_bytes.push(1);
    id_bytes.extend_from_slice(wire.request_digest.as_str().as_bytes());
    id_bytes.push(1);
    id_bytes.extend_from_slice(
        binding
            .generation_qualification_id
            .digest()
            .as_str()
            .as_bytes(),
    );
    id_bytes.push(1);
    id_bytes.extend_from_slice(
        binding
            .target_generation_system_id
            .digest()
            .as_str()
            .as_bytes(),
    );
    if id_bytes.len() > MAX_GENERATION_ACTIVATION_DECISION_CANONICAL_BYTES {
        return Err(ActiveGenerationBindingLoadError::CorruptRecord);
    }
    let computed_digest = Digest::sha256(&id_bytes);
    if computed_digest.as_str() != row.id
        || computed_digest != *binding.generation_activation_decision_id.digest()
    {
        return Err(ActiveGenerationBindingLoadError::CorruptRecord);
    }
    let owner = read::decision_json_owner(connection, &row.bytes).map_err(map_store_error)?;
    if owner.as_deref() != Some(row.id.as_str()) {
        return Err(ActiveGenerationBindingLoadError::CorruptRecord);
    }
    Ok(())
}

fn verify_qualification_row(
    connection: &Connection,
    row: &QualificationRow,
    binding: &ColdBindingWire,
) -> Result<ColdQualificationWire, ActiveGenerationBindingLoadError> {
    if row.bytes.is_empty() || row.bytes.len() > MAX_GENERATION_QUALIFICATION_RECORD_JSON_BYTES {
        return Err(ActiveGenerationBindingLoadError::CorruptRecord);
    }
    let wire: ColdQualificationWire = serde_json::from_slice(&row.bytes)
        .map_err(|_| ActiveGenerationBindingLoadError::CorruptRecord)?;
    if wire.schema_version != GENERATION_QUALIFICATION_SCHEMA_VERSION
        || wire.status != GenerationQualificationStatusV1::Qualified
        || wire.target_generation_system_id != binding.target_generation_system_id
        || wire.target_generation_system_id == wire.baseline_generation_system_id
    {
        return Err(ActiveGenerationBindingLoadError::CorruptRecord);
    }
    let canonical_json =
        serde_json::to_vec(&wire).map_err(|_| ActiveGenerationBindingLoadError::CorruptRecord)?;
    if canonical_json != row.bytes {
        return Err(ActiveGenerationBindingLoadError::CorruptRecord);
    }
    if row.status != "qualified"
        || row.target != wire.target_generation_system_id.digest().as_str()
        || row.baseline != wire.baseline_generation_system_id.digest().as_str()
        || row.policy != wire.operation_policy_id.digest().as_str()
        || row.projection != wire.request_projection_id.digest().as_str()
        || row.platform != wire.platform_evidence_id.digest().as_str()
        || row.license != wire.license_evidence_id.digest().as_str()
        || row.receipt != wire.operation_receipt_id.digest().as_str()
    {
        return Err(ActiveGenerationBindingLoadError::CorruptRecord);
    }
    let mut id_bytes = GENERATION_QUALIFICATION_RECORD_ID_DOMAIN.to_vec();
    id_bytes.extend_from_slice(&wire.schema_version.to_be_bytes());
    for digest in [
        wire.target_generation_system_id.digest(),
        wire.baseline_generation_system_id.digest(),
        wire.operation_policy_id.digest(),
        wire.request_projection_id.digest(),
        wire.platform_evidence_id.digest(),
        wire.license_evidence_id.digest(),
        wire.operation_receipt_id.digest(),
    ] {
        id_bytes.extend_from_slice(digest.as_str().as_bytes());
    }
    id_bytes.push(0);
    if id_bytes.len() > MAX_GENERATION_QUALIFICATION_RECORD_CANONICAL_BYTES {
        return Err(ActiveGenerationBindingLoadError::CorruptRecord);
    }
    let computed_digest = Digest::sha256(&id_bytes);
    if computed_digest.as_str() != row.id
        || computed_digest != *binding.generation_qualification_id.digest()
    {
        return Err(ActiveGenerationBindingLoadError::CorruptRecord);
    }
    let owner = qualification_read::json_owner(connection, &row.bytes).map_err(map_store_error)?;
    if owner.as_deref() != Some(row.id.as_str()) {
        return Err(ActiveGenerationBindingLoadError::CorruptRecord);
    }
    Ok(wire)
}

fn map_store_error(error: StoreError) -> ActiveGenerationBindingLoadError {
    match error {
        StoreError::CorruptRecord | StoreError::InvalidActiveBinding => {
            ActiveGenerationBindingLoadError::CorruptRecord
        }
        StoreError::MissingRecord => ActiveGenerationBindingLoadError::MissingParent,
        other => ActiveGenerationBindingLoadError::Database(other),
    }
}
