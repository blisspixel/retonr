//! Redacted structured JSON reports for offline zero-network protocol projection.

use rewrite_types::Digest;
use serde::Serialize;

use super::{
    ProjectedGenerationSuitePlan, ProjectedRepetitionOrder, ProtocolProjectionError,
    project_full_checked_in_editorial_suite, project_stage_one_smoke_suite,
    project_stage_two_editorial_suite, project_suite_repetitions,
};

/// Schema version for offline protocol-projection JSON reports.
pub const PROTOCOL_PROJECTION_REPORT_SCHEMA_VERSION: u32 = 1;

const REPETITION_ORDER_LIST_DOMAIN: &[u8] = b"retonr:protocol-repetition-order-list:v1\0";

/// Redacted summary of one preregistered repetition order.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ProjectedRepetitionSummary {
    /// Zero-based repetition ordinal.
    pub ordinal: u32,
    /// Ordering strategy label (`fixed`, `reversed`, `shuffled`).
    pub order_kind: &'static str,
    /// Content-derived schema-9 repetition identity.
    pub repetition_id: Digest,
    /// Number of ordered case identities in this repetition.
    pub ordered_case_count: usize,
    /// SHA-256 commitment to the exact ordered case-identity sequence.
    pub ordered_case_list_digest: Digest,
}

/// Redacted offline report for Stage 1 smoke protocol projection.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct StageOneSmokeProjectionReport {
    /// Report schema version.
    pub schema_version: u32,
    /// Fixed projection mode label.
    pub mode: &'static str,
    /// Network posture for this command (`denied`).
    pub network: &'static str,
    /// Execution classification label (`offline_deterministic_projection`).
    pub execution_mode: &'static str,
    /// Production approval disposition (`none`).
    pub production_approval: &'static str,
    /// Content-derived suite manifest identity.
    pub suite_manifest_id: Digest,
    /// Protocol digest committed into the suite manifest.
    pub protocol_digest: Digest,
    /// Count of distinct clusters in the projected suite.
    pub cluster_count: usize,
    /// Count of projected cases in semantic order.
    pub case_count: usize,
    /// Count of deterministic case contracts aligned with cases.
    pub contract_count: usize,
    /// Count of preregistered repetitions.
    pub repetition_count: usize,
    /// SHA-256 digest of the canonical projected plan summary bytes.
    pub projection_digest: Digest,
    /// Per-repetition summaries in ordinal order.
    pub repetitions: Vec<ProjectedRepetitionSummary>,
    /// `true` when two independent offline projections matched bit-for-bit.
    pub bit_identical_verified: bool,
}

/// Redacted summary of one projected editorial suite.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct EditorialProjectionSummary {
    /// Stable suite label.
    pub suite_label: &'static str,
    /// Content-derived suite manifest identity.
    pub suite_manifest_id: Digest,
    /// Protocol digest committed into the suite manifest.
    pub protocol_digest: Digest,
    /// Count of distinct clusters in the projected suite.
    pub cluster_count: usize,
    /// Count of projected cases in semantic order.
    pub case_count: usize,
    /// Count of deterministic case contracts aligned with cases.
    pub contract_count: usize,
    /// Count of preregistered repetitions derived for this suite.
    pub repetition_count: usize,
    /// SHA-256 digest of the canonical projected suite bytes.
    pub projection_digest: Digest,
    /// `true` when two independent offline projections matched bit-for-bit.
    pub bit_identical_verified: bool,
}

/// Redacted offline report for Stage 2 and full checked-in editorial projection.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct EditorialProjectionReport {
    /// Report schema version.
    pub schema_version: u32,
    /// Fixed projection mode label.
    pub mode: &'static str,
    /// Network posture for this command (`denied`).
    pub network: &'static str,
    /// Execution classification label (`offline_deterministic_projection`).
    pub execution_mode: &'static str,
    /// Production approval disposition (`none`).
    pub production_approval: &'static str,
    /// Stage 2 editorial projection summary (`editorial_quality_v1` + `editorial_slop_v1`).
    pub stage_two_editorial: EditorialProjectionSummary,
    /// Full five-corpus checked-in editorial projection summary.
    pub full_checked_in_editorial: EditorialProjectionSummary,
}

/// Projects the Stage 1 smoke suite twice offline and emits a verified redacted report.
///
/// # Errors
///
/// Returns [`ProtocolProjectionError`] if offline projection or bit-identity verification fails.
pub fn build_stage_one_smoke_projection_report()
-> Result<StageOneSmokeProjectionReport, ProtocolProjectionError> {
    let first = project_stage_one_smoke_suite()?;
    let second = project_stage_one_smoke_suite()?;
    let first_digest = suite_plan_digest(&first.suite_plan, &first.repetitions);
    let second_digest = suite_plan_digest(&second.suite_plan, &second.repetitions);
    let bit_identical_verified = first == second && first_digest == second_digest;
    if !bit_identical_verified {
        return Err(ProtocolProjectionError::ContractRejected);
    }

    let repetitions = summarize_repetitions(&first.repetitions);
    Ok(StageOneSmokeProjectionReport {
        schema_version: PROTOCOL_PROJECTION_REPORT_SCHEMA_VERSION,
        mode: "stage_one_smoke",
        network: "denied",
        execution_mode: "offline_deterministic_projection",
        production_approval: "none",
        suite_manifest_id: first.suite_plan.suite.suite_manifest_id().digest().clone(),
        protocol_digest: first.suite_plan.suite.protocol_digest().clone(),
        cluster_count: first.suite_plan.clusters.len(),
        case_count: first.suite_plan.cases.len(),
        contract_count: first.suite_plan.contracts.len(),
        repetition_count: repetitions.len(),
        projection_digest: first_digest,
        repetitions,
        bit_identical_verified,
    })
}

/// Projects Stage 2 and full checked-in editorial suites twice offline and emits
/// a verified redacted report.
///
/// # Errors
///
/// Returns [`ProtocolProjectionError`] if offline projection or bit-identity verification fails.
pub fn build_editorial_projection_report()
-> Result<EditorialProjectionReport, ProtocolProjectionError> {
    let stage_two = summarize_editorial("stage_two_editorial", project_stage_two_editorial_suite)?;
    let full_checked_in = summarize_editorial(
        "full_checked_in_editorial",
        project_full_checked_in_editorial_suite,
    )?;
    Ok(EditorialProjectionReport {
        schema_version: PROTOCOL_PROJECTION_REPORT_SCHEMA_VERSION,
        mode: "editorial",
        network: "denied",
        execution_mode: "offline_deterministic_projection",
        production_approval: "none",
        stage_two_editorial: stage_two,
        full_checked_in_editorial: full_checked_in,
    })
}

fn summarize_editorial(
    suite_label: &'static str,
    project: fn() -> Result<ProjectedGenerationSuitePlan, ProtocolProjectionError>,
) -> Result<EditorialProjectionSummary, ProtocolProjectionError> {
    let first = project()?;
    let second = project()?;
    let first_reps = project_suite_repetitions(&first.suite)?;
    let second_reps = project_suite_repetitions(&second.suite)?;
    let first_digest = suite_plan_digest(&first, &first_reps);
    let second_digest = suite_plan_digest(&second, &second_reps);
    let bit_identical_verified =
        first == second && first_reps == second_reps && first_digest == second_digest;
    if !bit_identical_verified {
        return Err(ProtocolProjectionError::ContractRejected);
    }
    Ok(EditorialProjectionSummary {
        suite_label,
        suite_manifest_id: first.suite.suite_manifest_id().digest().clone(),
        protocol_digest: first.suite.protocol_digest().clone(),
        cluster_count: first.clusters.len(),
        case_count: first.cases.len(),
        contract_count: first.contracts.len(),
        repetition_count: first_reps.len(),
        projection_digest: first_digest,
        bit_identical_verified,
    })
}

fn summarize_repetitions(
    repetitions: &[ProjectedRepetitionOrder],
) -> Vec<ProjectedRepetitionSummary> {
    repetitions
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            let mut order_bytes = REPETITION_ORDER_LIST_DOMAIN.to_vec();
            for case_id in &entry.ordered_case_ids {
                order_bytes.extend_from_slice(case_id.digest().as_str().as_bytes());
                order_bytes.push(b'\n');
            }
            ProjectedRepetitionSummary {
                ordinal: u32::try_from(index).unwrap_or(u32::MAX),
                order_kind: entry.order_kind.as_str(),
                repetition_id: entry.repetition.repetition_id().digest().clone(),
                ordered_case_count: entry.ordered_case_ids.len(),
                ordered_case_list_digest: Digest::sha256(&order_bytes),
            }
        })
        .collect()
}

fn suite_plan_digest(
    plan: &ProjectedGenerationSuitePlan,
    repetitions: &[ProjectedRepetitionOrder],
) -> Digest {
    let mut payload = Vec::new();
    payload.extend_from_slice(plan.suite.suite_manifest_id().digest().as_str().as_bytes());
    payload.push(b'\n');
    for cluster in &plan.clusters {
        payload.extend_from_slice(cluster.cluster_id().digest().as_str().as_bytes());
        payload.push(b'\n');
    }
    for case in &plan.cases {
        payload.extend_from_slice(case.case_id().digest().as_str().as_bytes());
        payload.push(b'\n');
    }
    for contract in &plan.contracts {
        payload.extend_from_slice(contract.contract_digest().as_str().as_bytes());
        payload.push(b'\n');
    }
    for rep in repetitions {
        payload.extend_from_slice(rep.repetition.repetition_id().digest().as_str().as_bytes());
        payload.push(b'\n');
    }
    Digest::sha256(&payload)
}
