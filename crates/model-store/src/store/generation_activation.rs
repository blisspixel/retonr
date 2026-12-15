//! Store-only writer for schema 20 generation activation decisions and bindings.
//!
//! Each transition is one immediate transaction. Activation requires an existing
//! `Qualified` qualification record with no invalidation row. Neither table
//! grants launch, runtime, or live-use authority.

use std::{error::Error, fmt};

use rewrite_model::{ActiveGenerationBindingV1, GenerationActivationDecisionV1};
use rusqlite::TransactionBehavior;

use super::{ArtifactStateStore, WriteDisposition};
use crate::StoreError;

mod cold;
mod parents;
mod read;
mod write;

pub use cold::{ActiveGenerationBindingLoadError, VerifiedActiveGenerationBindingSnapshot};

/// Borrowed generation-activation transition to store.
#[derive(Clone, Copy)]
pub enum GenerationActivationDecisionV1Input<'a> {
    /// Persist one `Activate` decision and update slot 1 to the matching binding.
    Activate {
        /// Exact `Activate` decision to store.
        decision: &'a GenerationActivationDecisionV1,
        /// Exact binding derived from that decision and its `Qualified` record.
        binding: &'a ActiveGenerationBindingV1,
    },
    /// Persist one `Deactivate` decision and clear slot 1.
    Deactivate {
        /// Exact `Deactivate` decision to store.
        decision: &'a GenerationActivationDecisionV1,
        /// Optional binding that must currently occupy slot 1 before clearing.
        expected_binding: Option<&'a ActiveGenerationBindingV1>,
    },
}

/// Borrowed decision used to confirm one stored decision row.
#[derive(Clone, Copy)]
pub struct GenerationActivationDecisionV1ReadInput<'a> {
    /// Exact decision whose content identity selects the row.
    pub decision: &'a GenerationActivationDecisionV1,
}

/// Borrowed binding used to confirm the active generation slot.
#[derive(Clone, Copy)]
pub struct ActiveGenerationBindingV1ReadInput<'a> {
    /// Exact binding expected in slot 1.
    pub binding: &'a ActiveGenerationBindingV1,
}

/// Failure of one generation-activation transaction.
pub enum GenerationActivationV1TransactionError<E> {
    /// Durable storage or parent agreement failed.
    Store(StoreError),
    /// A cancellation or deadline gate rejected the operation.
    Gate(E),
}

impl<E> fmt::Debug for GenerationActivationV1TransactionError<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Store(_) => "GenerationActivationV1TransactionError::Store",
            Self::Gate(_) => "GenerationActivationV1TransactionError::Gate",
        })
    }
}

impl<E> fmt::Display for GenerationActivationV1TransactionError<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Store(_) => "generation activation storage failed",
            Self::Gate(_) => "generation activation gate rejected the commit",
        })
    }
}

impl<E> Error for GenerationActivationV1TransactionError<E> {}

impl ArtifactStateStore {
    /// Stores one generation-activation decision and atomically updates slot 1.
    ///
    /// Gates run before lock acquisition, after acquisition, and before commit.
    /// Activation requires an existing, non-invalidated `Qualified` record. A
    /// stored binding selects one qualification identity without granting
    /// launch, runtime, or live-use authority.
    ///
    /// # Errors
    ///
    /// Returns a typed error for a rejected gate, missing or non-qualified
    /// parent, invalidated qualification, corrupt row, immutable conflict, or
    /// commit failure.
    pub fn transact_generation_activation_decision_v1<E>(
        &mut self,
        input: GenerationActivationDecisionV1Input<'_>,
        mut gate: impl FnMut() -> Result<(), E>,
    ) -> Result<WriteDisposition, GenerationActivationV1TransactionError<E>> {
        gate().map_err(GenerationActivationV1TransactionError::Gate)?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::from)
            .map_err(GenerationActivationV1TransactionError::Store)?;
        gate().map_err(GenerationActivationV1TransactionError::Gate)?;
        let disposition = match input {
            GenerationActivationDecisionV1Input::Activate { decision, binding } => {
                let disposition = write::write_activate(&transaction, decision, binding)
                    .map_err(GenerationActivationV1TransactionError::Store)?;
                confirm_decision_readback(&transaction, decision)?;
                confirm_binding_readback(&transaction, binding)?;
                disposition
            }
            GenerationActivationDecisionV1Input::Deactivate {
                decision,
                expected_binding,
            } => {
                let disposition = write::write_deactivate(&transaction, decision, expected_binding)
                    .map_err(GenerationActivationV1TransactionError::Store)?;
                confirm_decision_readback(&transaction, decision)?;
                if read::load_slot_one(&transaction)
                    .map_err(GenerationActivationV1TransactionError::Store)?
                    .is_some()
                {
                    return Err(GenerationActivationV1TransactionError::Store(
                        StoreError::CorruptRecord,
                    ));
                }
                disposition
            }
        };
        gate().map_err(GenerationActivationV1TransactionError::Gate)?;
        transaction
            .commit()
            .map_err(StoreError::from)
            .map_err(GenerationActivationV1TransactionError::Store)?;
        Ok(disposition)
    }

    /// Confirms one stored generation-activation decision against the caller record.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] when stored rows disagree, canonical bytes
    /// disagree, or the read modifies the database.
    pub fn generation_activation_decision_v1(
        &self,
        input: GenerationActivationDecisionV1ReadInput<'_>,
    ) -> Result<Option<GenerationActivationDecisionV1>, StoreError> {
        let before = self.connection.total_changes();
        let transaction = self.connection.unchecked_transaction()?;
        let stored = read::load_decision(&transaction, input.decision)?;
        transaction.commit()?;
        if self.connection.total_changes() == before {
            Ok(stored)
        } else {
            Err(StoreError::CorruptRecord)
        }
    }

    /// Confirms the active generation binding in slot 1 against the caller record.
    ///
    /// `Ok(None)` means slot 1 is empty. A stored binding whose qualification was
    /// later invalidated returns [`StoreError::InvalidActiveBinding`]. Any row
    /// mismatch returns [`StoreError::CorruptRecord`].
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] when slot 1 disagrees with the caller binding,
    /// its parent decision or qualification is invalid, the qualification has
    /// been invalidated, or the read modifies the database.
    pub fn active_generation_binding_v1(
        &self,
        input: ActiveGenerationBindingV1ReadInput<'_>,
    ) -> Result<Option<ActiveGenerationBindingV1>, StoreError> {
        let before = self.connection.total_changes();
        let transaction = self.connection.unchecked_transaction()?;
        let stored = read::load_binding(&transaction, input.binding)?;
        transaction.commit()?;
        if self.connection.total_changes() == before {
            Ok(stored)
        } else {
            Err(StoreError::CorruptRecord)
        }
    }

    /// Returns whether slot 1 currently holds an active generation binding row.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] when the read fails or modifies the database.
    pub fn has_active_generation_binding_v1(&self) -> Result<bool, StoreError> {
        let before = self.connection.total_changes();
        let transaction = self.connection.unchecked_transaction()?;
        let present = read::load_slot_one(&transaction)?.is_some();
        transaction.commit()?;
        if self.connection.total_changes() == before {
            Ok(present)
        } else {
            Err(StoreError::CorruptRecord)
        }
    }

    /// Cold-loads and cross-validates the active generation binding in slot 1
    /// without caller-supplied expected records.
    ///
    /// Returns `Ok(None)` when slot 1 is empty, and `Ok(Some(snapshot))` when
    /// slot 1, its authorizing `Activate` decision, its `Qualified` qualification
    /// record, the absence of invalidations, and the recursively reloaded
    /// `GenerationSystemRecordV1` foundation all agree. The returned snapshot
    /// grants no launch, runtime, request, or live-use authority.
    ///
    /// # Errors
    ///
    /// Returns [`ActiveGenerationBindingLoadError::QualificationInvalidated`]
    /// when the bound qualification has been invalidated,
    /// [`ActiveGenerationBindingLoadError::CorruptRecord`] when cross-table rows,
    /// canonical bytes, or digests disagree,
    /// [`ActiveGenerationBindingLoadError::MissingParent`] when a referenced
    /// parent row is absent, or [`ActiveGenerationBindingLoadError::Database`]
    /// on storage failure.
    pub fn load_active_generation_binding_v1(
        &self,
    ) -> Result<Option<VerifiedActiveGenerationBindingSnapshot>, ActiveGenerationBindingLoadError>
    {
        let before = self.connection.total_changes();
        let transaction = self.connection.unchecked_transaction()?;
        let snapshot = cold::load_active_binding_cold(&transaction)?;
        transaction.commit()?;
        if self.connection.total_changes() == before {
            Ok(snapshot)
        } else {
            Err(ActiveGenerationBindingLoadError::CorruptRecord)
        }
    }
}

fn confirm_decision_readback<E>(
    transaction: &rusqlite::Transaction<'_>,
    decision: &GenerationActivationDecisionV1,
) -> Result<(), GenerationActivationV1TransactionError<E>> {
    match read::load_decision(transaction, decision)
        .map_err(GenerationActivationV1TransactionError::Store)?
    {
        Some(value) if &value == decision => Ok(()),
        Some(_) => Err(GenerationActivationV1TransactionError::Store(
            StoreError::ImmutableConflict,
        )),
        None => Err(GenerationActivationV1TransactionError::Store(
            StoreError::CorruptRecord,
        )),
    }
}

fn confirm_binding_readback<E>(
    transaction: &rusqlite::Transaction<'_>,
    binding: &ActiveGenerationBindingV1,
) -> Result<(), GenerationActivationV1TransactionError<E>> {
    match read::load_binding(transaction, binding)
        .map_err(GenerationActivationV1TransactionError::Store)?
    {
        Some(value) if &value == binding => Ok(()),
        Some(_) => Err(GenerationActivationV1TransactionError::Store(
            StoreError::ImmutableConflict,
        )),
        None => Err(GenerationActivationV1TransactionError::Store(
            StoreError::CorruptRecord,
        )),
    }
}

#[cfg(test)]
#[path = "generation_activation/tests.rs"]
mod tests;
