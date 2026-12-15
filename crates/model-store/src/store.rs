use rusqlite::{Connection, TransactionBehavior, params};

use rewrite_model::{
    ActivationAction, ActivationDecision, ActivationId, ActiveArtifactBinding, ArtifactId,
    ArtifactManifest, ArtifactRole, InstalledArtifact, QualificationId, QualificationInvalidation,
    QualificationRecord, activate,
};

use crate::{
    StoreError, StoreResult,
    binding::{load_active_binding, load_active_bindings, role_key},
    record::{
        decode_record, encode_record, immutable_disposition, insert_immutable, load_record,
        validate_existing_installation,
    },
    removal::{
        ArtifactInstallationEpoch, ArtifactRemovalPhase, StoredArtifactInstallation,
        load_installation, load_removal,
    },
};

/// Outcome of writing an immutable record.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WriteDisposition {
    /// A new immutable record was inserted.
    Inserted,
    /// The exact record already existed under the same identifier.
    AlreadyPresent,
}

/// Outcome of atomically registering one manifest and installed artifact.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InstallationWriteDisposition {
    /// Manifest write outcome.
    pub manifest: WriteDisposition,
    /// Installed-artifact write outcome.
    pub installed: WriteDisposition,
    /// Exact durable installation generation selected or inserted.
    pub installation: StoredArtifactInstallation,
}

mod activation_write;
mod artifact_set;
mod bounded_text;
pub mod candidate_deterministic_evaluation;
pub mod candidate_generation_attempt_admission;
pub mod candidate_generation_attempt_precursor;
pub mod candidate_generation_evidence_storage;
pub mod candidate_generation_execution;
pub mod candidate_generation_execution_state;
pub mod candidate_generation_receipt_set;
pub mod candidate_judge_execution;
mod evidence;
pub mod generation_activation;
pub mod generation_attempt_ledger;
pub mod generation_qualification_invalidation;
pub mod generation_qualification_plan_foundation;
pub mod generation_qualification_preregistration;
pub mod generation_qualification_record;
pub mod generation_qualification_selection;
pub mod generation_qualification_terminal_evidence;
pub mod generation_repeatability_terminal_result;
pub mod generation_resource_phase;
pub mod generation_system_foundation;
mod inventory;
mod open;
mod package_contracts;
pub mod phase_policy_denial;
pub mod qualification_reconciliation;
mod removal;
pub mod resource_attempt_result;
mod set_inventory;
mod set_removal;

use activation_write::{insert_decision, require_absent_activation};
pub use inventory::StoredArtifactState;
pub(crate) use open::{open_existing, read_only_flags, writable_flags};
pub use removal::{RemovalCompletionDisposition, RemovalPreparationDisposition};
pub use set_inventory::StoredArtifactSetState;

/// SQLite-backed artifact state repository.
pub struct ArtifactStateStore {
    connection: Connection,
}

impl ArtifactStateStore {
    /// Stores one validated immutable artifact manifest.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] when validation, encoding, or durable insertion fails,
    /// or when the identifier already names different content.
    pub fn put_manifest(&self, manifest: &ArtifactManifest) -> StoreResult<WriteDisposition> {
        manifest.validate().map_err(StoreError::InvalidManifest)?;
        let key = manifest.artifact_id.digest().as_str();
        let encoded = encode_record(manifest)?;
        insert_immutable(
            &self.connection,
            "artifact_manifests",
            "artifact_id",
            key,
            &encoded,
        )
    }

    /// Returns a manifest by exact content-derived identity.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] when stored state cannot be read or decoded.
    pub fn manifest(&self, artifact_id: &ArtifactId) -> StoreResult<Option<ArtifactManifest>> {
        let manifest = load_record::<ArtifactManifest>(
            &self.connection,
            "artifact_manifests",
            "artifact_id",
            artifact_id.digest().as_str(),
        )?;
        manifest
            .map(|manifest| {
                manifest.validate().map_err(StoreError::InvalidManifest)?;
                if &manifest.artifact_id == artifact_id {
                    Ok(manifest)
                } else {
                    Err(StoreError::CorruptRecord)
                }
            })
            .transpose()
    }

    /// Atomically stores a manifest and its verified installation state.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] when either record is invalid, the records disagree,
    /// an immutable identifier already names different state, or the transaction
    /// cannot commit in full.
    pub fn put_installation(
        &mut self,
        manifest: &ArtifactManifest,
        installed: &InstalledArtifact,
    ) -> StoreResult<InstallationWriteDisposition> {
        removal::validate_installation_input(manifest, installed)?;

        let manifest_key = manifest.artifact_id.digest().as_str();
        let manifest_record = encode_record(manifest)?;
        let installed_record = encode_record(installed)?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let existing_manifest = load_record::<ArtifactManifest>(
            &transaction,
            "artifact_manifests",
            "artifact_id",
            manifest_key,
        )?;
        let existing_installation = load_installation(&transaction, &manifest.artifact_id)?;
        let existing_installed = existing_installation
            .as_ref()
            .map(|selection| selection.installed.clone());
        let removal = load_removal(&transaction, &manifest.artifact_id)?;
        removal::validate_removal_state(
            manifest_key,
            existing_manifest.as_ref(),
            existing_installation.as_ref(),
            removal.as_ref(),
        )?;
        if removal
            .as_ref()
            .is_some_and(|record| record.phase == ArtifactRemovalPhase::Prepared)
        {
            if existing_installation.is_some() {
                return Err(StoreError::CorruptRecord);
            }
            return Err(StoreError::RemovalPending);
        }
        if let (Some(existing), Some(removal)) = (&existing_installation, &removal)
            && existing.epoch <= removal.selection.epoch
        {
            return Err(StoreError::CorruptRecord);
        }
        validate_existing_installation(
            manifest_key,
            existing_manifest.as_ref(),
            existing_installed.as_ref(),
        )?;
        if existing_installed.is_none()
            && load_active_bindings(&transaction)?
                .iter()
                .any(|binding| binding.artifact_id == manifest.artifact_id)
        {
            return Err(StoreError::CorruptRecord);
        }
        if existing_manifest
            .as_ref()
            .is_some_and(|existing| existing != manifest)
            || existing_installed
                .as_ref()
                .is_some_and(|existing| existing != installed)
        {
            return Err(StoreError::ImmutableConflict);
        }
        let manifest_disposition = match existing_manifest {
            Some(_) => WriteDisposition::AlreadyPresent,
            None => insert_immutable(
                &transaction,
                "artifact_manifests",
                "artifact_id",
                manifest_key,
                &manifest_record,
            )?,
        };
        let (installed_disposition, epoch) = if let Some(existing) = existing_installation {
            (WriteDisposition::AlreadyPresent, existing.epoch)
        } else {
            let epoch = removal
                .map(|record| record.selection.epoch.next())
                .transpose()?
                .unwrap_or_else(ArtifactInstallationEpoch::first);
            transaction.execute(
                "INSERT INTO installed_artifacts
                     (artifact_id, installation_epoch, record_json)
                 VALUES (?1, ?2, ?3)",
                params![manifest_key, epoch.database_value()?, installed_record],
            )?;
            (WriteDisposition::Inserted, epoch)
        };
        transaction.commit()?;
        Ok(InstallationWriteDisposition {
            manifest: manifest_disposition,
            installed: installed_disposition,
            installation: StoredArtifactInstallation {
                installed: installed.clone(),
                epoch,
            },
        })
    }

    /// Stores one validated immutable qualification record.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] when the manifest is absent, identities differ, or the
    /// record cannot be validated and inserted immutably.
    pub fn put_qualification(
        &self,
        qualification: &QualificationRecord,
    ) -> StoreResult<WriteDisposition> {
        qualification
            .validate()
            .map_err(StoreError::InvalidQualification)?;
        let manifest = self
            .manifest(&qualification.artifact_id)?
            .ok_or(StoreError::MissingRecord)?;
        if manifest.artifact_digest != qualification.artifact_digest {
            return Err(StoreError::ImmutableConflict);
        }
        let qualification_id = qualification
            .qualification_id()
            .map_err(StoreError::InvalidQualification)?;
        let key = qualification_id.digest().as_str();
        let encoded = encode_record(qualification)?;
        let changed = self.connection.execute(
            "INSERT INTO qualification_records
                 (qualification_id, artifact_id, record_json)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(qualification_id) DO NOTHING",
            params![key, qualification.artifact_id.digest().as_str(), encoded],
        )?;
        immutable_disposition(
            &self.connection,
            "qualification_records",
            "qualification_id",
            key,
            &encoded,
            changed,
        )
    }

    /// Appends an invalidation and removes any active pointer it invalidates in one
    /// transaction.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] when the invalidation is malformed, its qualification
    /// is absent, or the transaction cannot commit.
    pub fn invalidate(&mut self, invalidation: &QualificationInvalidation) -> StoreResult<()> {
        invalidation
            .validate()
            .map_err(StoreError::InvalidInvalidation)?;
        let encoded = encode_record(invalidation)?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        load_qualification(&transaction, &invalidation.qualification_id)?
            .ok_or(StoreError::MissingRecord)?;
        transaction.execute(
            "INSERT INTO qualification_invalidations
                 (qualification_id, reason_code, record_json)
             VALUES (?1, ?2, ?3)",
            params![
                invalidation.qualification_id.digest().as_str(),
                invalidation.reason_code,
                encoded
            ],
        )?;
        transaction.execute(
            "DELETE FROM active_bindings WHERE qualification_id = ?1",
            [invalidation.qualification_id.digest().as_str()],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// Atomically appends an activation decision and changes the active role pointer
    /// after revalidating all durable evidence inside the transaction.
    ///
    /// Legacy v1 activation is deauthorized for [`ArtifactRole::Generation`]; use
    /// schema-20 generation activation via
    /// [`Self::transact_generation_activation_decision_v1`] instead. Non-generation
    /// legacy roles remain supported.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::LegacyGenerationActivationDeauthorized`] for
    /// [`ArtifactRole::Generation`], or [`StoreError`] when any required record is
    /// absent, invalidated, inconsistent, conflicting, corrupt, or cannot be
    /// committed atomically.
    pub fn activate(
        &mut self,
        activation_id: ActivationId,
        role: ArtifactRole,
        verified_installed: &InstalledArtifact,
        qualification_id: &QualificationId,
    ) -> StoreResult<ActiveArtifactBinding> {
        if role == ArtifactRole::Generation {
            return Err(StoreError::LegacyGenerationActivationDeauthorized);
        }
        verified_installed
            .validate()
            .map_err(StoreError::InvalidInstallation)?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        require_absent_activation(&transaction, &activation_id)?;
        let indexed_id = verified_installed.artifact_id.digest().as_str();
        let manifest = load_record::<ArtifactManifest>(
            &transaction,
            "artifact_manifests",
            "artifact_id",
            indexed_id,
        )?;
        let installation = load_installation(&transaction, &verified_installed.artifact_id)?;
        let removal = load_removal(&transaction, &verified_installed.artifact_id)?;
        removal::validate_removal_state(
            indexed_id,
            manifest.as_ref(),
            installation.as_ref(),
            removal.as_ref(),
        )?;
        if removal.is_some_and(|record| record.phase == ArtifactRemovalPhase::Prepared) {
            return Err(StoreError::RemovalPending);
        }
        let installed = installation
            .map(|value| value.installed)
            .ok_or(StoreError::MissingRecord)?;
        if &installed != verified_installed {
            return Err(StoreError::VerificationFailed);
        }
        let qualification =
            load_qualification(&transaction, qualification_id)?.ok_or(StoreError::MissingRecord)?;
        let invalidations = load_invalidations(&transaction, qualification_id)?;
        let binding = activate(&installed, &qualification, &invalidations, role)
            .map_err(|_| StoreError::InvalidActiveBinding)?;
        let decision = ActivationDecision {
            activation_id,
            action: ActivationAction::Activate,
            role,
            artifact_id: Some(binding.artifact_id.clone()),
            qualification_id: Some(binding.qualification_id.clone()),
        };
        decision.validate().map_err(StoreError::InvalidDecision)?;
        insert_decision(&transaction, &decision)?;
        let binding_json = encode_record(&binding)?;
        transaction.execute(
            "INSERT INTO active_bindings
                 (role, artifact_id, qualification_id, record_json)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(role) DO UPDATE SET
                 artifact_id = excluded.artifact_id,
                 qualification_id = excluded.qualification_id,
                 record_json = excluded.record_json",
            params![
                role_key(role),
                binding.artifact_id.digest().as_str(),
                binding.qualification_id.digest().as_str(),
                binding_json
            ],
        )?;
        transaction.commit()?;
        Ok(binding)
    }

    /// Atomically appends a deactivation decision and clears one active pointer.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] when no active binding exists, the decision conflicts,
    /// or the transaction cannot commit.
    pub fn deactivate(
        &mut self,
        activation_id: ActivationId,
        role: ArtifactRole,
    ) -> StoreResult<()> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        require_absent_activation(&transaction, &activation_id)?;
        removal::require_record(&transaction, "active_bindings", "role", role_key(role))?;
        let decision = ActivationDecision {
            activation_id,
            action: ActivationAction::Deactivate,
            role,
            artifact_id: None,
            qualification_id: None,
        };
        decision.validate().map_err(StoreError::InvalidDecision)?;
        insert_decision(&transaction, &decision)?;
        transaction.execute(
            "DELETE FROM active_bindings WHERE role = ?1",
            [role_key(role)],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// Returns one active binding only after revalidating it against current durable
    /// installation, qualification, and invalidation state.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] instead of a binding when persisted state is corrupt or
    /// no longer authorizes the role.
    pub fn active_binding<F>(
        &self,
        role: ArtifactRole,
        mut verify_installed: F,
    ) -> StoreResult<Option<ActiveArtifactBinding>>
    where
        F: FnMut(&InstalledArtifact) -> bool,
    {
        load_active_binding(&self.connection, role)?
            .map(|binding| validate_binding(&self.connection, &binding, &mut verify_installed))
            .transpose()
    }

    /// Revalidates every active binding before returning any recovered state.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] with no partial result if any binding is corrupt,
    /// incomplete, invalidated, or inconsistent.
    pub fn recover_active_bindings<F>(
        &self,
        mut verify_installed: F,
    ) -> StoreResult<Vec<ActiveArtifactBinding>>
    where
        F: FnMut(&InstalledArtifact) -> bool,
    {
        let bindings = load_active_bindings(&self.connection)?;
        let mut recovered = Vec::with_capacity(bindings.len());
        for binding in bindings {
            recovered.push(validate_binding(
                &self.connection,
                &binding,
                &mut verify_installed,
            )?);
        }
        Ok(recovered)
    }

    #[cfg(test)]
    pub(super) fn connection(&self) -> &Connection {
        &self.connection
    }
}

fn load_invalidations(
    connection: &Connection,
    qualification_id: &QualificationId,
) -> StoreResult<Vec<QualificationInvalidation>> {
    let mut statement = connection.prepare(
        "SELECT reason_code, record_json FROM qualification_invalidations
         WHERE qualification_id = ?1 ORDER BY sequence ASC LIMIT 1",
    )?;
    let rows = statement.query_map([qualification_id.digest().as_str()], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut invalidations = Vec::new();
    for row in rows {
        let (stored_reason, encoded) = row?;
        let invalidation = decode_record::<QualificationInvalidation>(&encoded)?;
        invalidation
            .validate()
            .map_err(StoreError::InvalidInvalidation)?;
        if invalidation.qualification_id != *qualification_id
            || invalidation.reason_code != stored_reason
        {
            return Err(StoreError::CorruptRecord);
        }
        invalidations.push(invalidation);
    }
    Ok(invalidations)
}

pub(super) fn load_qualification(
    connection: &Connection,
    qualification_id: &QualificationId,
) -> StoreResult<Option<QualificationRecord>> {
    let qualification = load_record::<QualificationRecord>(
        connection,
        "qualification_records",
        "qualification_id",
        qualification_id.digest().as_str(),
    )?;
    qualification
        .map(|qualification| {
            qualification
                .validate()
                .map_err(StoreError::InvalidQualification)?;
            if qualification
                .qualification_id()
                .map_err(StoreError::InvalidQualification)?
                == *qualification_id
            {
                Ok(qualification)
            } else {
                Err(StoreError::CorruptRecord)
            }
        })
        .transpose()
}

fn validate_binding<F>(
    connection: &Connection,
    binding: &ActiveArtifactBinding,
    verify_installed: &mut F,
) -> StoreResult<ActiveArtifactBinding>
where
    F: FnMut(&InstalledArtifact) -> bool,
{
    let indexed_id = binding.artifact_id.digest().as_str();
    let manifest = load_record::<ArtifactManifest>(
        connection,
        "artifact_manifests",
        "artifact_id",
        indexed_id,
    )?;
    let installation = load_installation(connection, &binding.artifact_id)?;
    let removal = load_removal(connection, &binding.artifact_id)?;
    removal::validate_removal_state(
        indexed_id,
        manifest.as_ref(),
        installation.as_ref(),
        removal.as_ref(),
    )?;
    let installed = installation
        .map(|value| value.installed)
        .ok_or(StoreError::InvalidActiveBinding)?;
    if !verify_installed(&installed) {
        return Err(StoreError::VerificationFailed);
    }
    let qualification = load_qualification(connection, &binding.qualification_id)?
        .ok_or(StoreError::InvalidActiveBinding)?;
    let invalidations = load_invalidations(connection, &binding.qualification_id)?;
    let recovered = activate(&installed, &qualification, &invalidations, binding.role)
        .map_err(|_| StoreError::InvalidActiveBinding)?;
    if &recovered == binding {
        Ok(recovered)
    } else {
        Err(StoreError::InvalidActiveBinding)
    }
}

#[cfg(test)]
mod tests;
