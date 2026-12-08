use rewrite_model::{
    ActiveGenerationBindingV1, GenerationActivationDecisionV1,
    MAX_ACTIVE_GENERATION_BINDING_JSON_BYTES, MAX_GENERATION_ACTIVATION_DECISION_JSON_BYTES,
};
use rusqlite::{Connection, params};

use super::parents::{self, CitedBinding, CitedDecision};
use super::read;
use crate::{StoreError, StoreResult, WriteDisposition};

pub(super) fn write_activate(
    connection: &Connection,
    decision: &GenerationActivationDecisionV1,
    binding: &ActiveGenerationBindingV1,
) -> StoreResult<WriteDisposition> {
    parents::require_activate_pair(decision, binding)?;
    let cited_decision = CitedDecision::from_record(decision);
    let cited_binding = CitedBinding::from_record(binding);
    parents::require_decision_parents(connection, &cited_decision)?;
    let decision_json = bounded_json(decision, MAX_GENERATION_ACTIVATION_DECISION_JSON_BYTES)?;
    let binding_json = bounded_json(binding, MAX_ACTIVE_GENERATION_BINDING_JSON_BYTES)?;
    let disposition = insert_decision(connection, &cited_decision, &decision_json)?;
    match disposition {
        WriteDisposition::Inserted => {
            upsert_binding(connection, &cited_binding, &binding_json)?;
        }
        WriteDisposition::AlreadyPresent => {
            let Some(existing) = read::load_slot_one(connection)? else {
                return Err(StoreError::ImmutableConflict);
            };
            if !read::binding_matches(&existing, &cited_binding, &binding_json) {
                return Err(StoreError::ImmutableConflict);
            }
        }
    }
    Ok(disposition)
}

pub(super) fn write_deactivate(
    connection: &Connection,
    decision: &GenerationActivationDecisionV1,
    expected_binding: Option<&ActiveGenerationBindingV1>,
) -> StoreResult<WriteDisposition> {
    parents::require_deactivate(decision)?;
    let cited_decision = CitedDecision::from_record(decision);
    let decision_json = bounded_json(decision, MAX_GENERATION_ACTIVATION_DECISION_JSON_BYTES)?;
    let expected_slot = match expected_binding {
        Some(binding) => Some((
            CitedBinding::from_record(binding),
            bounded_json(binding, MAX_ACTIVE_GENERATION_BINDING_JSON_BYTES)?,
        )),
        None => None,
    };
    let disposition = insert_decision(connection, &cited_decision, &decision_json)?;
    match disposition {
        WriteDisposition::Inserted => {
            if let Some((cited_expected, expected_json)) = &expected_slot {
                let Some(existing) = read::load_slot_one(connection)? else {
                    return Err(StoreError::ImmutableConflict);
                };
                if !read::binding_matches(&existing, cited_expected, expected_json) {
                    return Err(StoreError::ImmutableConflict);
                }
            }
            connection.execute("DELETE FROM active_generation_bindings WHERE slot = 1", [])?;
        }
        WriteDisposition::AlreadyPresent => {
            if read::load_slot_one(connection)?.is_some() {
                return Err(StoreError::ImmutableConflict);
            }
        }
    }
    Ok(disposition)
}

fn bounded_json(value: &impl serde::Serialize, maximum: usize) -> StoreResult<Vec<u8>> {
    let bytes = serde_json::to_vec(value)?;
    if (1..=maximum).contains(&bytes.len()) {
        Ok(bytes)
    } else {
        Err(StoreError::RecordTooLarge)
    }
}

fn insert_decision(
    connection: &Connection,
    cited: &CitedDecision<'_>,
    json: &[u8],
) -> StoreResult<WriteDisposition> {
    if let Some(owner) = read::decision_json_owner(connection, json)?
        && owner != cited.id
    {
        return Err(StoreError::CorruptRecord);
    }
    let disposition = match connection.execute(
        "INSERT INTO generation_activation_decisions (
             generation_activation_decision_id, action,
             generation_qualification_id, target_generation_system_id,
             canonical_json
         ) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(generation_activation_decision_id) DO NOTHING",
        params![
            cited.id,
            cited.action,
            cited.qualification,
            cited.target,
            json
        ],
    )? {
        1 => WriteDisposition::Inserted,
        0 => WriteDisposition::AlreadyPresent,
        _ => return Err(StoreError::CorruptRecord),
    };
    let Some(row) = read::load_decision_by_id(connection, cited.id)? else {
        return Err(StoreError::CorruptRecord);
    };
    if read::decision_matches(&row, cited, json) {
        Ok(disposition)
    } else {
        Err(StoreError::ImmutableConflict)
    }
}

fn upsert_binding(
    connection: &Connection,
    cited: &CitedBinding<'_>,
    json: &[u8],
) -> StoreResult<()> {
    connection.execute(
        "INSERT INTO active_generation_bindings (
             slot, active_generation_binding_id,
             generation_activation_decision_id,
             generation_qualification_id,
             target_generation_system_id,
             canonical_json
         ) VALUES (1, ?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(slot) DO UPDATE SET
             active_generation_binding_id = excluded.active_generation_binding_id,
             generation_activation_decision_id = excluded.generation_activation_decision_id,
             generation_qualification_id = excluded.generation_qualification_id,
             target_generation_system_id = excluded.target_generation_system_id,
             canonical_json = excluded.canonical_json",
        params![
            cited.id,
            cited.decision,
            cited.qualification,
            cited.target,
            json
        ],
    )?;
    Ok(())
}
