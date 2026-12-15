use std::fmt::Write as _;

use rewrite_app::{
    ArtifactRepositoryPendingOperations, QualificationPlanReconciliationReport,
    QualificationReconciliationInspection, QualificationRecoveryAction,
    QualificationStagingInspection,
};
use rewrite_model::GenerationQualificationOperationTerminalStatusV1;
use serde::Serialize;

use super::ModelOutput;
use crate::contract::{ArtifactSelectionDto, ArtifactSetSelectionDto};

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct QualificationStagingSummaryDto {
    pub(crate) status: &'static str,
    pub(crate) orphaned_entries: String,
    pub(crate) unsafe_entries: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) storage_root_id: Option<String>,
}

impl QualificationStagingSummaryDto {
    pub(crate) fn from_inspection(staging: &QualificationStagingInspection) -> Self {
        Self {
            status: staging.status.as_str(),
            orphaned_entries: staging.orphaned_entry_count.to_string(),
            unsafe_entries: staging.unsafe_entry_count.to_string(),
            storage_root_id: staging
                .storage_root_id
                .as_ref()
                .map(|root| root.as_str().to_owned()),
        }
    }

    pub(crate) fn has_findings(&self) -> bool {
        self.orphaned_entries != "0"
            || self.unsafe_entries != "0"
            || matches!(
                self.status,
                "orphaned_entries" | "unsafe_entries" | "unavailable"
            )
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct QualificationPlanSummaryDto {
    pub(crate) plan_id: String,
    pub(crate) state: &'static str,
    pub(crate) has_terminal_receipt: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) terminal_status: Option<&'static str>,
    pub(crate) closeout_eligible: bool,
    pub(crate) has_publication_orphans: bool,
    pub(crate) recommended_actions: Vec<&'static str>,
}

impl QualificationPlanSummaryDto {
    pub(crate) fn from_report(report: &QualificationPlanReconciliationReport) -> Self {
        Self {
            plan_id: report.plan_id.digest().as_str().to_owned(),
            state: report.state.as_str(),
            has_terminal_receipt: report.has_terminal_receipt(),
            terminal_status: report.terminal_status.map(terminal_status_name),
            closeout_eligible: report.closeout_eligible,
            has_publication_orphans: report.has_publication_orphans,
            recommended_actions: report
                .recommended_actions
                .iter()
                .copied()
                .map(QualificationRecoveryAction::as_str)
                .collect(),
        }
    }
}

pub(crate) fn summarize_qualification_plans(
    inspection: &QualificationReconciliationInspection,
) -> Vec<QualificationPlanSummaryDto> {
    inspection
        .non_pristine_plans()
        .map(QualificationPlanSummaryDto::from_report)
        .collect()
}

pub(crate) fn write_qualification_text(
    text: &mut String,
    actionable_count: usize,
    staging: &QualificationStagingSummaryDto,
    plans: &[QualificationPlanSummaryDto],
) {
    if actionable_count == 0 && !staging.has_findings() && plans.is_empty() {
        return;
    }
    writeln!(
        text,
        "pending_qualification_plans: {actionable_count}\nqualification_staging: {} orphaned_entries={} unsafe_entries={}",
        staging.status, staging.orphaned_entries, staging.unsafe_entries
    )
    .expect("writing to a String cannot fail");
    for plan in plans {
        let actions = if plan.recommended_actions.is_empty() {
            "none".to_owned()
        } else {
            plan.recommended_actions.join(",")
        };
        let terminal = if plan.has_terminal_receipt {
            "yes"
        } else {
            "no"
        };
        let eligible = if plan.closeout_eligible { "yes" } else { "no" };
        writeln!(
            text,
            "qualification_plan {} state={} terminal_receipt={} closeout_eligible={} actions={}",
            plan.plan_id, plan.state, terminal, eligible, actions
        )
        .expect("writing to a String cannot fail");
    }
}

#[derive(Serialize)]
struct PendingOperationsResult {
    artifact_removals: Vec<ArtifactSelectionDto>,
    artifact_set_removals: Vec<ArtifactSetSelectionDto>,
    qualification_staging: QualificationStagingSummaryDto,
    qualification_plans: Vec<QualificationPlanSummaryDto>,
}

pub(crate) fn format_pending_operations(
    result: &ArtifactRepositoryPendingOperations,
) -> ModelOutput {
    let artifact_removals: Vec<_> = result
        .artifact_removals
        .iter()
        .map(ArtifactSelectionDto::from)
        .collect();
    let artifact_set_removals: Vec<_> = result
        .artifact_set_removals
        .iter()
        .map(ArtifactSetSelectionDto::from)
        .collect();
    let qualification_staging = QualificationStagingSummaryDto::from_inspection(
        &result.qualification_reconciliation.staging,
    );
    let qualification_plans = summarize_qualification_plans(&result.qualification_reconciliation);
    let actionable_count = result
        .qualification_reconciliation
        .actionable_plans()
        .count();

    let mut text = format!(
        "pending_artifact_removals: {}\npending_artifact_set_removals: {}\n",
        artifact_removals.len(),
        artifact_set_removals.len()
    );
    for selection in &artifact_removals {
        writeln!(
            text,
            "artifact_removal {} generation={}",
            selection.artifact_id, selection.installation_generation
        )
        .expect("writing to a String cannot fail");
    }
    for selection in &artifact_set_removals {
        writeln!(
            text,
            "artifact_set_removal {} generation={}",
            selection.artifact_set_id, selection.installation_generation
        )
        .expect("writing to a String cannot fail");
    }
    write_qualification_text(
        &mut text,
        actionable_count,
        &qualification_staging,
        &qualification_plans,
    );

    let value = serde_json::to_value(PendingOperationsResult {
        artifact_removals,
        artifact_set_removals,
        qualification_staging,
        qualification_plans,
    })
    .expect("pending-operations DTO serialization is infallible");
    ModelOutput {
        value,
        text,
        findings: false,
    }
}

const fn terminal_status_name(
    status: GenerationQualificationOperationTerminalStatusV1,
) -> &'static str {
    match status {
        GenerationQualificationOperationTerminalStatusV1::Completed => "completed",
        GenerationQualificationOperationTerminalStatusV1::Failed => "failed",
        GenerationQualificationOperationTerminalStatusV1::Cancelled => "cancelled",
        GenerationQualificationOperationTerminalStatusV1::DeadlineExceeded => "deadline_exceeded",
    }
}
