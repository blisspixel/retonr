//! Read-only durable enumeration and schema-10/11 state inspection for qualification plans.
//!
//! Queries in this module are strictly read-only, bounded by explicit caller
//! ceilings, and grant no activation, qualification, or live-use authority.

use rewrite_model::{
    GenerationQualificationInterruptedPhaseV1,
    GenerationQualificationOperationFinalizationStatusV1, GenerationQualificationOperationPolicyId,
    GenerationQualificationOperationReceiptId, GenerationQualificationOperationTerminalStatusV1,
    GenerationQualificationPhaseCheckpointV1, GenerationQualificationPhaseInterruptionReasonV1,
    GenerationQualificationPhaseInterruptionRecordId, GenerationQualificationPlanId,
    MAX_PLANNED_GENERATION_ATTEMPTS, PlannedCandidateAttemptId,
};
use rusqlite::{Connection, OptionalExtension as _, params};
use serde::de::DeserializeOwned;

use super::ArtifactStateStore;
use super::candidate_generation_attempt_admission::{
    CandidateGenerationAttemptAdmissionV1, classify::read_admissions_optional_root,
};
use super::candidate_generation_evidence_storage::CandidateGenerationEvidenceStorageRootId;
use crate::{StoreError, StoreResult};

/// Indexed read-only summary of a persisted schema-11 terminal receipt and any
/// companion phase-interruption record for one qualification plan.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QualificationPlanTerminalReceiptSummaryV1 {
    /// Operation policy bound to this terminal receipt.
    pub operation_policy_id: GenerationQualificationOperationPolicyId,
    /// Exact persisted operation receipt identity.
    pub operation_receipt_id: GenerationQualificationOperationReceiptId,
    /// Terminal operation status recorded in indexed schema-11 columns.
    pub terminal_status: GenerationQualificationOperationTerminalStatusV1,
    /// Mandatory finalization status recorded in indexed schema-11 columns.
    pub finalization_status: GenerationQualificationOperationFinalizationStatusV1,
    /// Companion phase-interruption record identity, when present.
    pub phase_interruption_record_id: Option<GenerationQualificationPhaseInterruptionRecordId>,
    /// Interrupted phase recorded on the companion record, when present.
    pub interruption_phase: Option<GenerationQualificationInterruptedPhaseV1>,
    /// Interrupted checkpoint recorded on the companion record, when present.
    pub interruption_checkpoint: Option<GenerationQualificationPhaseCheckpointV1>,
    /// Primary interruption reason recorded on the companion record, when present.
    pub interruption_reason: Option<GenerationQualificationPhaseInterruptionReasonV1>,
}

/// Read-only durable reconciliation snapshot for one stored qualification plan.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QualificationPlanStoreSummaryV1 {
    /// Content-derived qualification plan identity.
    pub plan_id: GenerationQualificationPlanId,
    /// Associated preregistered operation policy identity, if preregistered.
    pub operation_policy_id: Option<GenerationQualificationOperationPolicyId>,
    /// Declared planned attempt count stored on the plan row.
    pub planned_attempt_count: usize,
    /// Plan-order schema-10 attempt admission classifications.
    pub attempts: Vec<CandidateGenerationAttemptAdmissionV1>,
    /// Whether schema-9/10 attempt metadata for this plan failed integrity checks.
    pub attempts_corrupt: bool,
    /// Persisted schema-11 terminal receipt summary, when present and consistent.
    pub terminal_receipt: Option<QualificationPlanTerminalReceiptSummaryV1>,
    /// Whether schema-11 terminal receipt or interruption rows are inconsistent.
    pub terminal_receipt_corrupt: bool,
    /// Whether a schema-17 qualification record exists for this plan's policy.
    pub has_qualification_record: bool,
}

impl ArtifactStateStore {
    /// Enumerates stored qualification plans and their schema-10/11 state
    /// without mutating durable rows.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::InvalidLimit`] when `maximum_plans` is zero or out
    /// of SQLite range, [`StoreError::RecordTooLarge`] when stored plans exceed
    /// `maximum_plans`, or another [`StoreError`] on database failure.
    pub fn list_qualification_plan_reconciliation_v1(
        &self,
        storage_root_id: Option<&CandidateGenerationEvidenceStorageRootId>,
        maximum_plans: usize,
    ) -> StoreResult<Vec<QualificationPlanStoreSummaryV1>> {
        let query_limit = checked_query_limit(maximum_plans)?;
        let before = self.connection.total_changes();
        let transaction = self.connection.unchecked_transaction()?;
        let plan_ids = load_plan_ids(&transaction, query_limit)?;
        if plan_ids.len() > maximum_plans {
            return Err(StoreError::RecordTooLarge);
        }
        let mut summaries = Vec::with_capacity(plan_ids.len());
        for plan_id in &plan_ids {
            let summary = load_plan_summary(&transaction, plan_id, storage_root_id)?
                .ok_or(StoreError::CorruptRecord)?;
            summaries.push(summary);
        }
        transaction.commit()?;
        ensure_unchanged(&self.connection, before)?;
        Ok(summaries)
    }

    /// Inspects one stored qualification plan and its schema-10/11 state
    /// without mutating durable rows.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on database or integrity errors. Returns
    /// `Ok(None)` when the plan does not exist in durable storage.
    pub fn inspect_qualification_plan_reconciliation_v1(
        &self,
        plan_id: &GenerationQualificationPlanId,
        storage_root_id: Option<&CandidateGenerationEvidenceStorageRootId>,
    ) -> StoreResult<Option<QualificationPlanStoreSummaryV1>> {
        let before = self.connection.total_changes();
        let transaction = self.connection.unchecked_transaction()?;
        let summary = load_plan_summary(&transaction, plan_id, storage_root_id)?;
        transaction.commit()?;
        ensure_unchanged(&self.connection, before)?;
        Ok(summary)
    }
}

fn checked_query_limit(maximum_plans: usize) -> StoreResult<i64> {
    if maximum_plans == 0 {
        return Err(StoreError::InvalidLimit);
    }
    maximum_plans
        .checked_add(1)
        .and_then(|value| i64::try_from(value).ok())
        .ok_or(StoreError::InvalidLimit)
}

fn ensure_unchanged(connection: &Connection, before: u64) -> StoreResult<()> {
    if connection.total_changes() == before {
        Ok(())
    } else {
        Err(StoreError::CorruptRecord)
    }
}

fn load_plan_ids(
    connection: &Connection,
    query_limit: i64,
) -> StoreResult<Vec<GenerationQualificationPlanId>> {
    let mut statement = connection.prepare(
        "SELECT generation_qualification_plan_id
         FROM generation_qualification_plans
         ORDER BY generation_qualification_plan_id ASC
         LIMIT ?1",
    )?;
    let rows = statement.query_map(params![query_limit], |row| row.get::<_, String>(0))?;
    let mut ids = Vec::new();
    for row in rows {
        let raw = row?;
        let id = parse_typed_id(&raw)?;
        ids.push(id);
    }
    Ok(ids)
}

fn load_plan_summary(
    connection: &Connection,
    plan_id: &GenerationQualificationPlanId,
    storage_root_id: Option<&CandidateGenerationEvidenceStorageRootId>,
) -> StoreResult<Option<QualificationPlanStoreSummaryV1>> {
    let Some(declared_count) = connection
        .query_row(
            "SELECT planned_attempt_count
             FROM generation_qualification_plans
             WHERE generation_qualification_plan_id = ?1",
            params![plan_id.digest().as_str()],
            |row| row.get::<_, i64>(0),
        )
        .optional()?
    else {
        return Ok(None);
    };
    let planned_attempt_count =
        usize::try_from(declared_count).map_err(|_| StoreError::CorruptRecord)?;
    let (terminal_receipt, terminal_receipt_corrupt) = load_terminal_receipt(connection, plan_id)?;
    let operation_policy_id = match &terminal_receipt {
        Some(receipt) => Some(receipt.operation_policy_id.clone()),
        None => load_operation_policy_id(connection, plan_id)?,
    };
    let has_qualification_record = match &operation_policy_id {
        Some(policy_id) => qualification_record_exists(connection, policy_id)?,
        None => false,
    };
    let (attempts, attempts_corrupt) = load_plan_attempts(
        connection,
        plan_id,
        storage_root_id,
        terminal_receipt.is_some(),
    )?;
    Ok(Some(QualificationPlanStoreSummaryV1 {
        plan_id: plan_id.clone(),
        operation_policy_id,
        planned_attempt_count,
        attempts,
        attempts_corrupt,
        terminal_receipt,
        terminal_receipt_corrupt,
        has_qualification_record,
    }))
}

fn load_operation_policy_id(
    connection: &Connection,
    plan_id: &GenerationQualificationPlanId,
) -> StoreResult<Option<GenerationQualificationOperationPolicyId>> {
    let raw = connection
        .query_row(
            "SELECT operation_policy_id
             FROM generation_qualification_operation_policies
             WHERE generation_qualification_plan_id = ?1
             ORDER BY operation_policy_id ASC
             LIMIT 1",
            params![plan_id.digest().as_str()],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    raw.as_deref().map(parse_typed_id).transpose()
}

fn qualification_record_exists(
    connection: &Connection,
    policy_id: &GenerationQualificationOperationPolicyId,
) -> StoreResult<bool> {
    Ok(connection.query_row(
        "SELECT EXISTS(
             SELECT 1 FROM generation_qualification_records
             WHERE operation_policy_id = ?1
         )",
        params![policy_id.digest().as_str()],
        |row| row.get::<_, bool>(0),
    )?)
}

fn load_plan_attempts(
    connection: &Connection,
    plan_id: &GenerationQualificationPlanId,
    storage_root_id: Option<&CandidateGenerationEvidenceStorageRootId>,
    has_terminal_receipt: bool,
) -> StoreResult<(Vec<CandidateGenerationAttemptAdmissionV1>, bool)> {
    let limit = i64::try_from(MAX_PLANNED_GENERATION_ATTEMPTS.saturating_add(1))
        .map_err(|_| StoreError::CorruptRecord)?;
    let mut statement = connection.prepare(
        "SELECT planned_candidate_attempt_id
         FROM generation_qualification_plan_attempts
         WHERE generation_qualification_plan_id = ?1
         ORDER BY plan_ordinal ASC
         LIMIT ?2",
    )?;
    let rows = statement.query_map(params![plan_id.digest().as_str(), limit], |row| {
        row.get::<_, String>(0)
    })?;
    let mut planned_attempt_ids: Vec<PlannedCandidateAttemptId> = Vec::new();
    for row in rows {
        let raw = row?;
        let Ok(attempt_id) = parse_typed_id(&raw) else {
            return Ok((Vec::new(), true));
        };
        planned_attempt_ids.push(attempt_id);
    }
    if planned_attempt_ids.is_empty() {
        let has_attempt_rows = plan_has_schema_ten_rows(connection, plan_id)?;
        return Ok((Vec::new(), !has_terminal_receipt || has_attempt_rows));
    }
    if planned_attempt_ids.len() > MAX_PLANNED_GENERATION_ATTEMPTS {
        return Ok((Vec::new(), true));
    }
    match read_admissions_optional_root(connection, plan_id, &planned_attempt_ids, storage_root_id)
    {
        Ok(attempts) => Ok((attempts, false)),
        Err(StoreError::CorruptRecord | StoreError::RecordTooLarge) => Ok((Vec::new(), true)),
        Err(error) => Err(error),
    }
}

fn plan_has_schema_ten_rows(
    connection: &Connection,
    plan_id: &GenerationQualificationPlanId,
) -> StoreResult<bool> {
    let key = plan_id.digest().as_str();
    let count: i64 = connection.query_row(
        "SELECT
             (SELECT COUNT(*) FROM candidate_generation_attempt_precursors
              WHERE generation_qualification_plan_id = ?1) +
             (SELECT COUNT(*) FROM candidate_generation_attempt_records
              WHERE generation_qualification_plan_id = ?1) +
             (SELECT COUNT(*) FROM generation_evidence_bundle_storage
              WHERE generation_qualification_plan_id = ?1) +
             (SELECT COUNT(*) FROM candidate_generation_receipts
              WHERE generation_qualification_plan_id = ?1)",
        params![key],
        |row| row.get(0),
    )?;
    Ok(count > 0)
}

struct RawReceiptRow {
    receipt_id: String,
    policy_id: String,
    terminal_status: String,
    finalization_status: String,
}

struct RawInterruptionRow {
    record_id: String,
    receipt_id: String,
    policy_id: String,
    phase: String,
    checkpoint: String,
    reason: String,
    terminal_status: String,
}

fn load_terminal_receipt(
    connection: &Connection,
    plan_id: &GenerationQualificationPlanId,
) -> StoreResult<(Option<QualificationPlanTerminalReceiptSummaryV1>, bool)> {
    let receipts = query_receipt_rows(connection, plan_id)?;
    let interruptions = query_interruption_rows(connection, plan_id)?;
    if receipts.len() > 1 || interruptions.len() > 1 {
        return Ok((None, true));
    }
    let Some(receipt) = receipts.first() else {
        return Ok((None, !interruptions.is_empty()));
    };
    let Ok(summary) = decode_receipt_summary(receipt, interruptions.first()) else {
        return Ok((None, true));
    };
    Ok((Some(summary), false))
}

fn query_receipt_rows(
    connection: &Connection,
    plan_id: &GenerationQualificationPlanId,
) -> StoreResult<Vec<RawReceiptRow>> {
    let mut statement = connection.prepare(
        "SELECT generation_qualification_operation_receipt_id, operation_policy_id,
                terminal_status, finalization_status
         FROM generation_qualification_operation_receipts
         WHERE generation_qualification_plan_id = ?1
         ORDER BY generation_qualification_operation_receipt_id ASC
         LIMIT 2",
    )?;
    let rows = statement.query_map(params![plan_id.digest().as_str()], |row| {
        Ok(RawReceiptRow {
            receipt_id: row.get(0)?,
            policy_id: row.get(1)?,
            terminal_status: row.get(2)?,
            finalization_status: row.get(3)?,
        })
    })?;
    let mut result = Vec::new();
    for row in rows {
        result.push(row?);
    }
    Ok(result)
}

fn query_interruption_rows(
    connection: &Connection,
    plan_id: &GenerationQualificationPlanId,
) -> StoreResult<Vec<RawInterruptionRow>> {
    let mut statement = connection.prepare(
        "SELECT generation_qualification_phase_interruption_record_id,
                generation_qualification_operation_receipt_id,
                operation_policy_id, phase, checkpoint, reason, terminal_status
         FROM generation_qualification_phase_interruption_records
         WHERE generation_qualification_plan_id = ?1
         ORDER BY generation_qualification_phase_interruption_record_id ASC
         LIMIT 2",
    )?;
    let rows = statement.query_map(params![plan_id.digest().as_str()], |row| {
        Ok(RawInterruptionRow {
            record_id: row.get(0)?,
            receipt_id: row.get(1)?,
            policy_id: row.get(2)?,
            phase: row.get(3)?,
            checkpoint: row.get(4)?,
            reason: row.get(5)?,
            terminal_status: row.get(6)?,
        })
    })?;
    let mut result = Vec::new();
    for row in rows {
        result.push(row?);
    }
    Ok(result)
}

fn decode_receipt_summary(
    receipt: &RawReceiptRow,
    interruption: Option<&RawInterruptionRow>,
) -> StoreResult<QualificationPlanTerminalReceiptSummaryV1> {
    let operation_policy_id = parse_typed_id(&receipt.policy_id)?;
    let operation_receipt_id = parse_typed_id(&receipt.receipt_id)?;
    let terminal_status = parse_terminal_status(&receipt.terminal_status)?;
    let finalization_status = parse_finalization_status(&receipt.finalization_status)?;
    let Some(interruption) = interruption else {
        return Ok(QualificationPlanTerminalReceiptSummaryV1 {
            operation_policy_id,
            operation_receipt_id,
            terminal_status,
            finalization_status,
            phase_interruption_record_id: None,
            interruption_phase: None,
            interruption_checkpoint: None,
            interruption_reason: None,
        });
    };
    if terminal_status == GenerationQualificationOperationTerminalStatusV1::Completed
        || interruption.receipt_id != receipt.receipt_id
        || interruption.policy_id != receipt.policy_id
        || interruption.terminal_status != receipt.terminal_status
    {
        return Err(StoreError::CorruptRecord);
    }
    Ok(QualificationPlanTerminalReceiptSummaryV1 {
        operation_policy_id,
        operation_receipt_id,
        terminal_status,
        finalization_status,
        phase_interruption_record_id: Some(parse_typed_id(&interruption.record_id)?),
        interruption_phase: Some(parse_interrupted_phase(&interruption.phase)?),
        interruption_checkpoint: Some(parse_checkpoint(&interruption.checkpoint)?),
        interruption_reason: Some(parse_interruption_reason(&interruption.reason)?),
    })
}

fn parse_typed_id<T: DeserializeOwned>(value: &str) -> StoreResult<T> {
    serde_json::from_value(serde_json::Value::String(value.to_owned()))
        .map_err(|_| StoreError::CorruptRecord)
}

fn parse_terminal_status(
    value: &str,
) -> StoreResult<GenerationQualificationOperationTerminalStatusV1> {
    match value {
        "completed" => Ok(GenerationQualificationOperationTerminalStatusV1::Completed),
        "cancelled" => Ok(GenerationQualificationOperationTerminalStatusV1::Cancelled),
        "deadline_exceeded" => {
            Ok(GenerationQualificationOperationTerminalStatusV1::DeadlineExceeded)
        }
        "failed" => Ok(GenerationQualificationOperationTerminalStatusV1::Failed),
        _ => Err(StoreError::CorruptRecord),
    }
}

fn parse_finalization_status(
    value: &str,
) -> StoreResult<GenerationQualificationOperationFinalizationStatusV1> {
    match value {
        "not_required" => Ok(GenerationQualificationOperationFinalizationStatusV1::NotRequired),
        "passed" => Ok(GenerationQualificationOperationFinalizationStatusV1::Passed),
        "failed" => Ok(GenerationQualificationOperationFinalizationStatusV1::Failed),
        _ => Err(StoreError::CorruptRecord),
    }
}

fn parse_interrupted_phase(value: &str) -> StoreResult<GenerationQualificationInterruptedPhaseV1> {
    match value {
        "attempt_ledger" => Ok(GenerationQualificationInterruptedPhaseV1::AttemptLedger),
        "repeatability" => Ok(GenerationQualificationInterruptedPhaseV1::Repeatability),
        "resource_evidence" => Ok(GenerationQualificationInterruptedPhaseV1::ResourceEvidence),
        "human_adjudication" => Ok(GenerationQualificationInterruptedPhaseV1::HumanAdjudication),
        _ => Err(StoreError::CorruptRecord),
    }
}

fn parse_checkpoint(value: &str) -> StoreResult<GenerationQualificationPhaseCheckpointV1> {
    match value {
        "before_phase" => Ok(GenerationQualificationPhaseCheckpointV1::BeforePhase),
        "evidence_acquisition" => Ok(GenerationQualificationPhaseCheckpointV1::EvidenceAcquisition),
        "evidence_compilation" => Ok(GenerationQualificationPhaseCheckpointV1::EvidenceCompilation),
        "manifest_compilation" => Ok(GenerationQualificationPhaseCheckpointV1::ManifestCompilation),
        "final_authority_revalidation" => {
            Ok(GenerationQualificationPhaseCheckpointV1::FinalAuthorityRevalidation)
        }
        "mandatory_finalization" => {
            Ok(GenerationQualificationPhaseCheckpointV1::MandatoryFinalization)
        }
        _ => Err(StoreError::CorruptRecord),
    }
}

fn parse_interruption_reason(
    value: &str,
) -> StoreResult<GenerationQualificationPhaseInterruptionReasonV1> {
    match value {
        "cancelled" => Ok(GenerationQualificationPhaseInterruptionReasonV1::Cancelled),
        "deadline_exceeded" => {
            Ok(GenerationQualificationPhaseInterruptionReasonV1::DeadlineExceeded)
        }
        "authority_drift" => Ok(GenerationQualificationPhaseInterruptionReasonV1::AuthorityDrift),
        "required_observation_missing" => {
            Ok(GenerationQualificationPhaseInterruptionReasonV1::RequiredObservationMissing)
        }
        "required_observation_invalid" => {
            Ok(GenerationQualificationPhaseInterruptionReasonV1::RequiredObservationInvalid)
        }
        "measurement_overflow" => {
            Ok(GenerationQualificationPhaseInterruptionReasonV1::MeasurementOverflow)
        }
        "evidence_compilation_failed" => {
            Ok(GenerationQualificationPhaseInterruptionReasonV1::EvidenceCompilationFailed)
        }
        "cleanup_failed" => Ok(GenerationQualificationPhaseInterruptionReasonV1::CleanupFailed),
        _ => Err(StoreError::CorruptRecord),
    }
}

#[cfg(test)]
#[path = "qualification_reconciliation/tests.rs"]
mod tests;
