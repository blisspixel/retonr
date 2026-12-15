//! Durable `SQLite` storage for artifact lifecycle authority and inert model evidence.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod artifact_set_installation;
mod artifact_set_removal;
mod binding;
mod error;
mod integrity;
mod lifecycle;
mod migration;
mod record;
mod removal;
mod schema;
mod store;

pub use artifact_set_installation::{
    ArtifactSetInstallationEpoch, ArtifactSetInstallationWriteDisposition,
    StoredArtifactSetInstallation,
};
pub use artifact_set_removal::StoredArtifactSetRemoval;
pub use error::{StoreError, StoreResult};
pub use lifecycle::ExclusiveArtifactLifecycleLock;
pub use migration::{
    ExistingStoreMigration, StoreMigrationDisposition, StoreMigrationResult, StoreSchemaStatus,
    required_store_schema_version,
};
pub use removal::{
    ArtifactInstallationEpoch, ArtifactRemovalPhase, StoredArtifactInstallation,
    StoredArtifactRemoval,
};
pub use store::candidate_deterministic_evaluation::{
    CandidateDeterministicEvaluationV1Input, CandidateDeterministicEvaluationV1ReadInput,
    CandidateDeterministicEvaluationV1TransactionError,
};
pub use store::candidate_generation_attempt_admission::{
    CandidateGenerationAttemptAdmissionClassV1, CandidateGenerationAttemptAdmissionV1,
};
pub use store::candidate_generation_attempt_precursor::{
    CandidateGenerationAttemptPrecursorCheckpointV1Input,
    CandidateGenerationAttemptPrecursorCheckpointV1Readback,
    CandidateGenerationAttemptPrecursorCheckpointV1TransactionError,
    CandidateGenerationAttemptPrecursorCheckpointV1WriteDisposition,
};
pub use store::candidate_generation_evidence_storage::{
    CandidateGenerationEvidenceBundleStorageV1, CandidateGenerationEvidenceStorageContractError,
    CandidateGenerationEvidenceStorageRootId, CandidateGenerationEvidenceStorageV1Limits,
    MAX_CANDIDATE_GENERATION_EVIDENCE_STORAGE_AGGREGATE_BYTES,
    MAX_CANDIDATE_GENERATION_EVIDENCE_STORAGE_TREE_DEPTH,
    MAX_CANDIDATE_GENERATION_EVIDENCE_STORAGE_TREE_ENTRIES,
};
pub use store::candidate_generation_execution::{
    CandidateGenerationExecutionV1Input, CandidateGenerationExecutionV1ReadInput,
    CandidateGenerationExecutionV1Readback, CandidateGenerationExecutionV1TransactionError,
    CandidateGenerationExecutionV1WriteDisposition, StoredCandidateGenerationExecutionV1,
};
pub use store::candidate_generation_execution_state::CandidateGenerationExecutionV1State;
pub use store::candidate_generation_receipt_set::{
    CandidateGenerationReceiptSetV1Input, CandidateGenerationReceiptSetV1ReadInput,
    CandidateGenerationReceiptSetV1TransactionError,
};
pub use store::candidate_judge_execution::{
    CandidateJudgeExecutionV1Input, CandidateJudgeExecutionV1ReadInput,
    CandidateJudgeExecutionV1TransactionError, CandidateJudgeExecutionV1WriteDisposition,
    CandidateJudgeObservationFactV1, StoredCandidateJudgeExecutionV1,
};
pub use store::generation_activation::{
    ActiveGenerationBindingLoadError, ActiveGenerationBindingV1ReadInput,
    GenerationActivationDecisionV1Input, GenerationActivationDecisionV1ReadInput,
    GenerationActivationV1TransactionError, VerifiedActiveGenerationBindingSnapshot,
};
pub use store::generation_qualification_invalidation::{
    GenerationQualificationInvalidationV1Input, GenerationQualificationInvalidationV1ReadInput,
    GenerationQualificationInvalidationV1TransactionError,
};
pub use store::generation_qualification_plan_foundation::{
    GenerationQualificationPlanFoundationV1, GenerationQualificationPlanFoundationV1Input,
    GenerationQualificationPlanFoundationV1Readback,
    GenerationQualificationPlanFoundationV1TransactionError,
    GenerationQualificationPlanFoundationV1WriteDisposition,
};
pub use store::generation_qualification_preregistration::{
    GenerationQualificationPreregistrationFoundationV1Input,
    GenerationQualificationPreregistrationReadInput,
    GenerationQualificationPreregistrationReadback,
    GenerationQualificationPreregistrationTransactionError,
    GenerationQualificationPreregistrationV1Input,
    GenerationQualificationPreregistrationWriteDisposition,
    StoredGenerationQualificationPreregistration,
};
pub use store::generation_qualification_record::{
    GenerationQualificationRecordV1Input, GenerationQualificationRecordV1ReadInput,
    GenerationQualificationRecordV1TransactionError,
};
pub use store::generation_qualification_selection::{
    GenerationQualificationSelectionV1Input, GenerationQualificationSelectionV1ReadInput,
    GenerationQualificationSelectionV1TransactionError,
};
pub use store::generation_qualification_terminal_evidence::{
    GenerationQualificationTerminalCloseoutV1Input, GenerationQualificationTerminalEvidenceV1Input,
    GenerationQualificationTerminalEvidenceV1ReadInput,
    GenerationQualificationTerminalEvidenceV1TransactionError,
    GenerationQualificationTerminalEvidenceV1WriteDisposition, GenerationResourceRejectionV1Input,
    StoredGenerationQualificationTerminalEvidenceV1,
};
pub use store::generation_repeatability_terminal_result::{
    GenerationRepeatabilityTerminalResultV1Input, GenerationRepeatabilityTerminalResultV1ReadInput,
    GenerationRepeatabilityTerminalResultV1TransactionError,
};
pub use store::generation_system_foundation::{
    GenerationSystemFoundationV1, GenerationSystemFoundationV1Input,
    GenerationSystemFoundationV1Readback, GenerationSystemFoundationV1TransactionError,
    GenerationSystemFoundationV1WriteDisposition,
};
pub use store::phase_policy_denial::{
    GenerationHumanAdjudicationPolicyDenialV1Input,
    GenerationHumanAdjudicationPolicyDenialV1ReadInput, GenerationResourcePolicyDenialV1Input,
    GenerationResourcePolicyDenialV1ReadInput, PhasePolicyDenialV1TransactionError,
};
pub use store::qualification_reconciliation::{
    QualificationPlanStoreSummaryV1, QualificationPlanTerminalReceiptSummaryV1,
};
pub use store::resource_attempt_result::{
    GenerationResourceAttemptResultV1Input, GenerationResourceAttemptResultV1ReadInput,
    GenerationResourceAttemptResultV1TransactionError,
};
pub use store::{
    ArtifactStateStore, InstallationWriteDisposition, RemovalCompletionDisposition,
    RemovalPreparationDisposition, StoredArtifactSetState, StoredArtifactState, WriteDisposition,
};

pub use store::generation_attempt_ledger::{
    GenerationAttemptLedgerV1Input, GenerationAttemptLedgerV1TransactionError,
    GenerationRepeatabilityPhaseParentV1, GenerationRepeatabilityPhaseV1Input,
    GenerationRepeatabilityPhaseV1TransactionError,
};

pub use store::generation_resource_phase::{
    GenerationResourcePhaseV1Disposition, GenerationResourcePhaseV1Input,
    GenerationResourcePhaseV1TransactionError, StoredGenerationResourcePhaseV1,
};
