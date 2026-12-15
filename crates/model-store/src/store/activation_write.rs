use rewrite_model::{ActivationDecision, ActivationId, ActiveArtifactBinding, ArtifactRole};
use rusqlite::{Transaction, params};

use super::{ArtifactStateStore, load_active_binding, role_key};
use crate::record::encode_record;
use crate::{StoreError, StoreResult};

impl ArtifactStateStore {
    /// Returns any historical legacy v1 `active_bindings` row for generation.
    ///
    /// Legacy v1 generation bindings are permanently deauthorized and never
    /// grant live generation authority. This read-only check lets callers surface
    /// historical inactive legacy bindings without mutating durable state.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] when the legacy row is corrupt or cannot be read.
    pub fn legacy_v1_generation_binding(&self) -> StoreResult<Option<ActiveArtifactBinding>> {
        let before = self.connection.total_changes();
        let transaction = self.connection.unchecked_transaction()?;
        let binding = load_active_binding(&transaction, ArtifactRole::Generation)?;
        transaction.commit()?;
        if self.connection.total_changes() == before {
            Ok(binding)
        } else {
            Err(StoreError::CorruptRecord)
        }
    }
}

pub(super) fn require_absent_activation(
    transaction: &Transaction<'_>,
    activation_id: &ActivationId,
) -> StoreResult<()> {
    let exists: bool = transaction.query_row(
        "SELECT EXISTS(
             SELECT 1 FROM activation_decisions WHERE activation_id = ?1
         )",
        [activation_id.digest().as_str()],
        |row| row.get(0),
    )?;
    if exists {
        Err(StoreError::ImmutableConflict)
    } else {
        Ok(())
    }
}

pub(super) fn insert_decision(
    transaction: &Transaction<'_>,
    decision: &ActivationDecision,
) -> StoreResult<()> {
    let encoded = encode_record(decision)?;
    transaction.execute(
        "INSERT INTO activation_decisions (activation_id, role, record_json)
         VALUES (?1, ?2, ?3)",
        params![
            decision.activation_id.digest().as_str(),
            role_key(decision.role),
            encoded
        ],
    )?;
    Ok(())
}
