use rewrite_model::{
    ActiveGenerationBindingV1, GenerationActivationDecisionV1,
    MAX_ACTIVE_GENERATION_BINDING_JSON_BYTES, MAX_GENERATION_ACTIVATION_DECISION_JSON_BYTES,
};
use rusqlite::{Connection, Row, params};

use super::parents::{self, CitedBinding, CitedDecision, QualifiedParentMode};
use crate::{StoreError, StoreResult};

const DECISION_COLUMNS: &str = "generation_activation_decision_id, action,
    generation_qualification_id, target_generation_system_id,
    typeof(canonical_json), length(canonical_json), canonical_json";

const BINDING_COLUMNS: &str = "active_generation_binding_id,
    generation_activation_decision_id, generation_qualification_id,
    target_generation_system_id,
    typeof(canonical_json), length(canonical_json), canonical_json";

pub(super) struct DecisionRow {
    pub(super) id: String,
    pub(super) action: String,
    pub(super) qualification: Option<String>,
    pub(super) target: Option<String>,
    pub(super) bytes: Vec<u8>,
}

impl DecisionRow {
    pub(super) fn is_matching_activate(&self, cited: &CitedBinding<'_>) -> bool {
        self.action == "activate"
            && self.qualification.as_deref() == Some(cited.qualification)
            && self.target.as_deref() == Some(cited.target)
    }
}

pub(super) struct BindingRow {
    pub(super) id: String,
    pub(super) decision: String,
    pub(super) qualification: String,
    pub(super) target: String,
    pub(super) bytes: Vec<u8>,
}

pub(super) fn load_decision(
    connection: &Connection,
    record: &GenerationActivationDecisionV1,
) -> StoreResult<Option<GenerationActivationDecisionV1>> {
    let cited = CitedDecision::from_record(record);
    let json = serde_json::to_vec(record)?;
    let by_id = load_decision_by_id(connection, cited.id)?;
    let owner = decision_json_owner(connection, &json)?;
    match (by_id, owner) {
        (None, None) => Ok(None),
        (Some(row), Some(owner_id))
            if row.id == owner_id && decision_matches(&row, &cited, &json) =>
        {
            Ok(Some(record.clone()))
        }
        _ => Err(StoreError::CorruptRecord),
    }
}

pub(super) fn load_binding(
    connection: &Connection,
    record: &ActiveGenerationBindingV1,
) -> StoreResult<Option<ActiveGenerationBindingV1>> {
    let Some(row) = load_slot_one(connection)? else {
        return Ok(None);
    };
    let cited = CitedBinding::from_record(record);
    let json = serde_json::to_vec(record)?;
    if !binding_matches(&row, &cited, &json) {
        return Err(StoreError::CorruptRecord);
    }
    parents::require_activate_decision_row(connection, &cited)?;
    parents::require_qualified_parent(
        connection,
        cited.qualification,
        cited.target,
        QualifiedParentMode::ReadActiveBinding,
    )?;
    Ok(Some(record.clone()))
}

pub(super) fn load_slot_one(connection: &Connection) -> StoreResult<Option<BindingRow>> {
    let sql = format!(
        "SELECT {BINDING_COLUMNS}
         FROM active_generation_bindings
         WHERE slot = 1"
    );
    let mut statement = connection.prepare(&sql)?;
    let mut rows = statement.query([])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };
    let stored = read_binding_row(row)?;
    if rows.next()?.is_some() {
        Err(StoreError::CorruptRecord)
    } else {
        Ok(Some(stored))
    }
}

pub(super) fn load_decision_by_id(
    connection: &Connection,
    id: &str,
) -> StoreResult<Option<DecisionRow>> {
    let sql = format!(
        "SELECT {DECISION_COLUMNS}
         FROM generation_activation_decisions
         WHERE generation_activation_decision_id = ?1"
    );
    let mut statement = connection.prepare(&sql)?;
    let mut rows = statement.query(params![id])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };
    let stored = read_decision_row(row)?;
    if rows.next()?.is_some() {
        Err(StoreError::CorruptRecord)
    } else {
        Ok(Some(stored))
    }
}

pub(super) fn decision_json_owner(
    connection: &Connection,
    json: &[u8],
) -> StoreResult<Option<String>> {
    let mut statement = connection.prepare(
        "SELECT generation_activation_decision_id
         FROM generation_activation_decisions
         WHERE canonical_json = ?1",
    )?;
    let mut rows = statement.query(params![json])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };
    let id: String = row.get(0)?;
    if rows.next()?.is_some() {
        Err(StoreError::CorruptRecord)
    } else {
        Ok(Some(id))
    }
}

pub(super) fn decision_matches(row: &DecisionRow, cited: &CitedDecision<'_>, json: &[u8]) -> bool {
    row.id == cited.id
        && row.action == cited.action
        && row.qualification.as_deref() == cited.qualification
        && row.target.as_deref() == cited.target
        && row.bytes == json
}

pub(super) fn binding_matches(row: &BindingRow, cited: &CitedBinding<'_>, json: &[u8]) -> bool {
    row.id == cited.id
        && row.decision == cited.decision
        && row.qualification == cited.qualification
        && row.target == cited.target
        && row.bytes == json
}

fn read_decision_row(row: &Row<'_>) -> StoreResult<DecisionRow> {
    let kind: String = row.get(4)?;
    let length: i64 = row.get(5)?;
    let bytes: Vec<u8> = row.get(6)?;
    Ok(DecisionRow {
        id: row.get(0)?,
        action: row.get(1)?,
        qualification: row.get(2)?,
        target: row.get(3)?,
        bytes: blob(
            &kind,
            length,
            bytes,
            MAX_GENERATION_ACTIVATION_DECISION_JSON_BYTES,
        )?,
    })
}

fn read_binding_row(row: &Row<'_>) -> StoreResult<BindingRow> {
    let kind: String = row.get(4)?;
    let length: i64 = row.get(5)?;
    let bytes: Vec<u8> = row.get(6)?;
    Ok(BindingRow {
        id: row.get(0)?,
        decision: row.get(1)?,
        qualification: row.get(2)?,
        target: row.get(3)?,
        bytes: blob(
            &kind,
            length,
            bytes,
            MAX_ACTIVE_GENERATION_BINDING_JSON_BYTES,
        )?,
    })
}

fn blob(kind: &str, length: i64, bytes: Vec<u8>, maximum: usize) -> StoreResult<Vec<u8>> {
    let bounded = usize::try_from(length).is_ok_and(|value| (1..=maximum).contains(&value));
    if kind == "blob" && bounded && i64::try_from(bytes.len()).ok() == Some(length) {
        Ok(bytes)
    } else {
        Err(StoreError::CorruptRecord)
    }
}
