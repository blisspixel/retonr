//! Offline Issue #134 adversarial meaning-check harness.
//!
//! Compares `no_op`, `deterministic_linter`, `valid_candidate`, and planted
//! adversarial meaning-flip twins side by side through `rewrite-engine` using
//! pinned offline provenance. Demonstrates that naive surface similarity alone
//! falsely accepts meaning-flipping edits while Retonr's deterministic hard
//! fidelity gates (`protected_values` + `meaning_invariants` +
//! `ClaimEvidenceComparator`) hard-reject every planted flip.

use rewrite_types::{Digest, ReasonCode, RewriteStatus};
use serde::Serialize;

mod fixtures;
mod literal_arm;
mod runner;
mod surface_similarity;
#[cfg(test)]
mod tests;

pub use fixtures::{MeaningCheckRegister, MeaningFlipKind};
pub use literal_arm::{
    LiteralArmCaseOutcome, LiteralArmControlOutcome, LiteralKindSummary, LiteralMeaningCheckReport,
    LiteralMeaningFlipKind, run_literal_meaning_check,
};
pub use runner::run_meaning_check_suite;
pub use surface_similarity::{
    NAIVE_SURFACE_SIMILARITY_ACCEPT_BPS, NaiveSurfaceSimilarityDecoyEvaluator,
    naive_surface_similarity_bps,
};

/// Current schema version for offline meaning-check JSON reports.
pub const MEANING_CHECK_SCHEMA_VERSION: u32 = 1;

/// Explicit `INV-P06` assurance notice emitted in every meaning-check report.
pub const MEANING_CHECK_INV_P06_NOTICE: &str = "Offline pinned fixture replay only; no production approval is claimed. Per INV-P06, probabilistic or surface-similarity scores never provide formal semantic-equivalence guarantees and never override deterministic hard fidelity gates.";

/// Pinned offline provenance identity recorded in every meaning-check report.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct MeaningCheckProvenance {
    /// Execution posture label (`offline_pinned_fixture_replay`).
    pub execution_mode: &'static str,
    /// Network posture (`denied`).
    pub network: &'static str,
    /// Explicit production-approval status (`none`).
    pub production_approval: &'static str,
    /// Pinned offline runtime identifier.
    pub runtime_id: &'static str,
    /// SHA-256 digest identifying the pinned offline runtime contract.
    pub runtime_digest: Digest,
    /// Pinned offline fixture-replay model label.
    pub model_id: &'static str,
    /// SHA-256 digest identifying the pinned offline fixture-replay model identity.
    pub model_digest: Digest,
    /// Composite content-derived offline evaluation system identity.
    pub system_id: Digest,
    /// SHA-256 digest of the canonical pinned fixture corpus.
    pub corpus_digest: Digest,
    /// Report schema version.
    pub schema_version: u32,
}

/// Redacted comparison outcome for one arm evaluated through `rewrite-engine`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ArmOutcome {
    /// SHA-256 digest of the evaluated UTF-8 candidate text.
    pub candidate_digest: Digest,
    /// Engine transaction status.
    pub status: RewriteStatus,
    /// Abstention reason when the engine abstained.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<ReasonCode>,
    /// Whether the candidate passed every required hard gate.
    pub eligible: bool,
    /// Identifiers of any non-passing gates.
    pub failing_gates: Vec<String>,
    /// Machine-readable evidence codes from non-passing gates.
    pub failure_codes: Vec<String>,
    /// Anti-slop lint finding count on the source text.
    pub source_lint_findings: usize,
    /// Anti-slop lint finding count on this candidate.
    pub candidate_lint_findings: usize,
    /// Lint findings resolved relative to source.
    pub resolved_lint_findings: usize,
    /// Lint findings newly introduced relative to source.
    pub introduced_lint_findings: usize,
    /// Token change share percentage (`0..=100`).
    pub changed_token_pct: u8,
    /// Character change share percentage (`0..=100`).
    pub changed_char_pct: u8,
    /// Report-only L1 style-feature distance from source profile.
    pub style_output_distance: u64,
    /// Naive surface-similarity score in basis points (`0..=10_000`).
    pub naive_surface_similarity_bps: u32,
    /// Formatted four-decimal naive surface-similarity score (`0.0000..=1.0000`).
    pub naive_surface_similarity: String,
}

/// Redacted deterministic-linter arm summary for one case.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct DeterministicLinterArm {
    /// Anti-slop lint findings detected on the source text.
    pub source_finding_count: usize,
    /// Anti-slop lint findings remaining on the valid candidate.
    pub valid_candidate_finding_count: usize,
    /// Lint findings resolved by the valid candidate.
    pub resolved_by_valid_candidate: usize,
    /// Lint findings introduced by the valid candidate.
    pub introduced_by_valid_candidate: usize,
}

/// Redacted outcome for one planted adversarial meaning-flip twin.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct PlantedFlipOutcome {
    /// Stable planted-flip identifier.
    pub flip_id: &'static str,
    /// Adversarial meaning-flip category.
    pub flip_kind: MeaningFlipKind,
    /// SHA-256 digest of the planted adversarial candidate text.
    pub candidate_digest: Digest,
    /// Naive surface-similarity score in basis points (`0..=10_000`).
    pub naive_surface_similarity_bps: u32,
    /// Formatted four-decimal naive surface-similarity score.
    pub naive_surface_similarity: String,
    /// `true` when naive surface similarity (`>= 0.8500`) would falsely accept this flip.
    pub naive_surface_similarity_would_accept: bool,
    /// Lint findings removed by the planted flip (demonstrating lint reduction alone is unsafe).
    pub resolved_lint_findings: usize,
    /// Token change share percentage (`0..=100`).
    pub changed_token_pct: u8,
    /// Character change share percentage (`0..=100`).
    pub changed_char_pct: u8,
    /// Report-only style-feature L1 distance from source.
    pub style_output_distance: u64,
    /// Engine status when wired with the permissive naive surface-similarity decoy evaluator.
    pub decoy_engine_status: RewriteStatus,
    /// Engine abstention reason under the permissive decoy evaluator.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decoy_engine_reason: Option<ReasonCode>,
    /// `true` when Retonr's deterministic hard gates rejected the flip despite decoy approval.
    pub decoy_engine_rejected: bool,
    /// Failing hard gate IDs under the decoy evaluator.
    pub decoy_failing_gates: Vec<String>,
    /// Typed hard-gate failure codes under the decoy evaluator.
    pub decoy_failure_codes: Vec<String>,
    /// Engine status when wired with `ClaimComparisonSemanticEvaluator`.
    pub claim_engine_status: RewriteStatus,
    /// Engine abstention reason under `ClaimComparisonSemanticEvaluator`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub claim_engine_reason: Option<ReasonCode>,
    /// `true` when the full claim-comparison engine rejected the planted flip.
    pub claim_engine_rejected: bool,
    /// Failing gate IDs under the claim-comparison evaluator.
    pub claim_failing_gates: Vec<String>,
    /// Typed failure codes under the claim-comparison evaluator.
    pub claim_failure_codes: Vec<String>,
}

/// Redacted per-case comparison across `no_op`, `deterministic_linter`,
/// `valid_candidate`, and planted adversarial meaning-flip twins.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct MeaningCheckCaseReport {
    /// Stable case identifier.
    pub case_id: &'static str,
    /// Register/stance represented by this case.
    pub register: MeaningCheckRegister,
    /// SHA-256 digest of the UTF-8 source text.
    pub source_digest: Digest,
    /// Unchanged `no_op` baseline arm outcome.
    pub no_op: ArmOutcome,
    /// Deterministic editorial anti-slop linter arm summary.
    pub deterministic_linter: DeterministicLinterArm,
    /// Genuine light wording improvement arm outcome.
    pub valid_candidate: ArmOutcome,
    /// Planted adversarial meaning-flip twin outcomes.
    pub planted_flips: Vec<PlantedFlipOutcome>,
    /// `true` when `valid_candidate` passed hard gates and improved editorial lint.
    pub valid_candidate_passed: bool,
    /// `true` when every planted flip fooled naive similarity yet was hard-rejected by Retonr.
    pub all_flips_caught: bool,
    /// Overall per-case pass verdict.
    pub case_passed: bool,
}

/// Aggregate verdict counters for the offline Issue #134 meaning-check suite.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct MeaningCheckSummary {
    /// `true` only when every case passed every valid-candidate and adversarial check.
    pub passed: bool,
    /// Total cases evaluated.
    pub total_cases: usize,
    /// Cases whose valid light wording improvement passed all hard gates.
    pub valid_candidates_passed: usize,
    /// Cases whose valid candidate reduced lint findings without introducing new ones.
    pub valid_candidates_improved_lint: usize,
    /// Total planted adversarial meaning-flip twins evaluated.
    pub total_planted_flips: usize,
    /// Planted flips that naive surface similarity (`>= 0.8500`) would falsely accept.
    pub flips_accepted_by_naive_similarity: usize,
    /// Planted flips hard-rejected by Retonr even when paired with the decoy evaluator.
    pub flips_rejected_by_decoy_engine: usize,
    /// Planted flips hard-rejected by Retonr when paired with `ClaimComparisonSemanticEvaluator`.
    pub flips_rejected_by_claim_engine: usize,
}

/// Complete redacted structured report emitted by `--meaning-check`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct MeaningCheckReport {
    /// Report schema version.
    pub schema_version: u32,
    /// Explicit `INV-P06` assurance notice.
    pub inv_p06_notice: &'static str,
    /// Pinned offline provenance identity.
    pub provenance: MeaningCheckProvenance,
    /// Aggregate pass/fail counters.
    pub summary: MeaningCheckSummary,
    /// Ordered per-case comparison reports.
    pub cases: Vec<MeaningCheckCaseReport>,
    /// Literal-mode (`check` / touch-up) punctuation and identifier-case verification arm.
    pub literal_arm: LiteralMeaningCheckReport,
}

impl MeaningCheckReport {
    /// Returns `true` when every case, planted flip, and literal-arm check passed.
    #[must_use]
    pub const fn is_success(&self) -> bool {
        self.summary.passed && self.literal_arm.passed
    }
}
