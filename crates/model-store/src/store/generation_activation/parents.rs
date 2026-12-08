use rewrite_model::{
    ActiveGenerationBindingV1, GenerationActivationActionV1, GenerationActivationDecisionV1,
};
use rusqlite::Connection;

use crate::{StoreError, StoreResult};

pub(super) struct CitedDecision<'a> {
    pub(super) id: &'a str,
    pub(super) action: &'static str,
    pub(super) qualification: Option<&'a str>,
    pub(super) target: Option<&'a str>,
}

impl<'a> CitedDecision<'a> {
    pub(super) fn from_record(record: &'a GenerationActivationDecisionV1) -> Self {
        Self {
            id: record.generation_activation_decision_id().digest().as_str(),
            action: record.action().as_str(),
            qualification: record
                .generation_qualification_id()
                .map(|id| id.digest().as_str()),
            target: record
                .target_generation_system_id()
                .map(|id| id.digest().as_str()),
        }
    }
}

pub(super) struct CitedBinding<'a> {
    pub(super) id: &'a str,
    pub(super) decision: &'a str,
    pub(super) qualification: &'a str,
    pub(super) target: &'a str,
}

impl<'a> CitedBinding<'a> {
    pub(super) fn from_record(record: &'a ActiveGenerationBindingV1) -> Self {
        Self {
            id: record.active_generation_binding_id().digest().as_str(),
            decision: record.generation_activation_decision_id().digest().as_str(),
            qualification: record.generation_qualification_id().digest().as_str(),
            target: record.target_generation_system_id().digest().as_str(),
        }
    }
}

pub(super) fn require_activate_pair(
    decision: &GenerationActivationDecisionV1,
    binding: &ActiveGenerationBindingV1,
) -> StoreResult<()> {
    if decision.action() != GenerationActivationActionV1::Activate {
        return Err(StoreError::InvalidActiveBinding);
    }
    if binding.generation_activation_decision_id() != decision.generation_activation_decision_id()
        || decision.generation_qualification_id() != Some(binding.generation_qualification_id())
        || decision.target_generation_system_id() != Some(binding.target_generation_system_id())
    {
        return Err(StoreError::InvalidActiveBinding);
    }
    Ok(())
}

pub(super) fn require_deactivate(decision: &GenerationActivationDecisionV1) -> StoreResult<()> {
    if decision.action() != GenerationActivationActionV1::Deactivate
        || decision.generation_qualification_id().is_some()
        || decision.target_generation_system_id().is_some()
    {
        return Err(StoreError::InvalidActiveBinding);
    }
    Ok(())
}

pub(super) fn require_qualified_parent(
    connection: &Connection,
    qualification_id: &str,
    target_id: &str,
) -> StoreResult<()> {
    let mut statement = connection.prepare(
        "SELECT status, target_generation_system_id
         FROM generation_qualification_records
         WHERE generation_qualification_id = ?1",
    )?;
    let mut rows = statement.query([qualification_id])?;
    let Some(row) = rows.next()? else {
        return Err(StoreError::MissingRecord);
    };
    let status: String = row.get(0)?;
    let stored_target: String = row.get(1)?;
    if rows.next()?.is_some() {
        return Err(StoreError::CorruptRecord);
    }
    if stored_target != target_id {
        return Err(StoreError::CorruptRecord);
    }
    if status != "qualified" {
        return Err(StoreError::InvalidActiveBinding);
    }
    let system_present: i64 = connection.query_row(
        "SELECT count(*) FROM generation_system_records
         WHERE generation_system_id = ?1",
        [target_id],
        |row| row.get(0),
    )?;
    if system_present != 1 {
        return Err(StoreError::MissingRecord);
    }
    let invalidated: i64 = connection.query_row(
        "SELECT count(*) FROM generation_qualification_invalidations
         WHERE generation_qualification_id = ?1",
        [qualification_id],
        |row| row.get(0),
    )?;
    if invalidated != 0 {
        return Err(StoreError::InvalidActiveBinding);
    }
    Ok(())
}

pub(super) fn require_decision_parents(
    connection: &Connection,
    cited: &CitedDecision<'_>,
) -> StoreResult<()> {
    match (cited.action, cited.qualification, cited.target) {
        ("activate", Some(qualification), Some(target)) => {
            require_qualified_parent(connection, qualification, target)
        }
        ("deactivate", None, None) => Ok(()),
        _ => Err(StoreError::InvalidActiveBinding),
    }
}

pub(super) fn require_activate_decision_row(
    connection: &Connection,
    cited: &CitedBinding<'_>,
) -> StoreResult<()> {
    let mut statement = connection.prepare(
        "SELECT action, generation_qualification_id, target_generation_system_id
         FROM generation_activation_decisions
         WHERE generation_activation_decision_id = ?1",
    )?;
    let mut rows = statement.query([cited.decision])?;
    let Some(row) = rows.next()? else {
        return Err(StoreError::CorruptRecord);
    };
    let action: String = row.get(0)?;
    let qualification: Option<String> = row.get(1)?;
    let target: Option<String> = row.get(2)?;
    if rows.next()?.is_some() {
        return Err(StoreError::CorruptRecord);
    }
    if action == "activate"
        && qualification.as_deref() == Some(cited.qualification)
        && target.as_deref() == Some(cited.target)
    {
        Ok(())
    } else {
        Err(StoreError::CorruptRecord)
    }
}
