//! Offline context-aware editorial review harness for redundant explanations
//! (Issue #195).
//!
//! Evaluates a frozen set of original synthetic passages across three registers
//! (`report`, `email`, and `fiction`) covering five matched editorial classes
//! from Issue #195 plus clean exposition and technical-definition controls:
//! - `(a)` redundant explanation or moralizing restatement,
//! - `(b)` necessary qualification or counterexample,
//! - `(c)` intentional refrain or comedic timing,
//! - `(d)` required recap for a separate audience,
//! - `(e)` quoted or attributed language,
//! - clean narrative exposition, and
//! - technical definitions.
//!
//! Compares unchanged source, today's exact deterministic lint (`lint_text`),
//! and a provisional observation-only linked-span review check requiring two
//! exact source spans, a plain-language editorial explanation, brief
//! applicability, and a `retain` or `review` option only. Author identity is
//! excluded from labels, and no edit authority, automatic deletion, authorship
//! classification, detector score, or narrative restructuring is introduced.

use rewrite_types::{Digest, SourceSpan};
use serde::Serialize;

mod fixtures;
mod observer;
mod runner;
#[cfg(test)]
mod tests;

pub use fixtures::{RedundantExplanationPassage, builtin_redundant_explanation_passages};
pub use observer::observe_redundant_explanations;
pub use runner::{run_redundant_explanation_check, run_redundant_explanation_with_passages};

/// Current schema version for offline redundant-explanation review JSON reports.
pub const REDUNDANT_EXPLANATION_SCHEMA_VERSION: u32 = 1;

/// Explicit authority-boundary notice emitted in every redundant-explanation report.
pub const REDUNDANT_EXPLANATION_NOTICE: &str = "Provisional observation-only editorial review over a frozen synthetic passage set for Issue #195. Compares unchanged source, current exact lint, and source-linked redundant-explanation observations without changing default lint, touch-up fidelity gates, or edit authority. Contains no authorship inference, detector score, watermark analysis, or automatic deletion, and does not replace independent human preference review for clarity and voice preservation.";

/// Editorial register covered by the Issue #195 passage set.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Register {
    /// Analytical or status report prose.
    Report,
    /// Workplace or coordination email prose.
    Email,
    /// Short fictional narrative prose.
    Fiction,
}

impl Register {
    /// All three tracked registers in canonical report order.
    pub const ALL: [Self; 3] = [Self::Report, Self::Email, Self::Fiction];
}

/// Matched editorial case class from Issue #195 plus clean negative controls.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PassageCaseKind {
    /// `(a)` Later sentence unnecessarily restates or explains an earlier point.
    RedundantExplanation,
    /// `(b)` Later sentence adds a necessary qualification, caveat, or counterexample.
    NecessaryQualification,
    /// `(c)` Later sentence is an intentional refrain or comedic timing beat.
    IntentionalRefrain,
    /// `(d)` Later sentence provides a required recap for a separate audience.
    AudienceRecap,
    /// `(e)` Later sentence is quoted or explicitly attributed language.
    QuotedOrAttributed,
    /// Clean exposition advancing distinct facts or narrative events.
    CleanExposition,
    /// Technical definition clarifying a term, acronym, or formula.
    TechnicalDefinition,
}

impl PassageCaseKind {
    /// All seven case classes in canonical report order.
    pub const ALL: [Self; 7] = [
        Self::RedundantExplanation,
        Self::NecessaryQualification,
        Self::IntentionalRefrain,
        Self::AudienceRecap,
        Self::QuotedOrAttributed,
        Self::CleanExposition,
        Self::TechnicalDefinition,
    ];

    /// Returns `true` when this passage contains a genuinely redundant explanation.
    #[must_use]
    pub const fn expects_redundant_explanation_finding(self) -> bool {
        matches!(self, Self::RedundantExplanation)
    }
}

/// Minimal document-brief context guiding provisional review applicability.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct BriefContext {
    /// Register of the passage.
    pub register: Register,
    /// Whether the brief explicitly calls for a recap aimed at a second audience.
    pub allow_separate_audience_recap: bool,
    /// Whether deliberate refrains or comedic repetition are expected in this passage.
    pub preserve_intentional_refrain: bool,
    /// Whether the intended reader already shares baseline domain context.
    pub reader_has_baseline_context: bool,
}

/// Allowed editorial action for a provisional linked observation.
///
/// Provisional observations never authorize automatic deletion or restructuring.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewOption {
    /// Retain the author's wording as written or review it manually.
    RetainOrReview,
}

/// Applicability of a provisional observation to the active document brief.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BriefApplicability {
    /// Applies directly under the brief's assumed reader context.
    AppliesToBrief,
    /// Suppressed or deferred because the brief protects deliberate repetition or audience recaps.
    DeferredByBrief,
}

/// Provisional source-linked editorial observation connecting two exact spans.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ProvisionalLinkedObservation {
    /// Stable observation kind identifier (`"redundant_explanation"`).
    pub observation_kind: &'static str,
    /// Authority posture (`"provisional_review_only"`).
    pub authority: &'static str,
    /// Exact byte span of the earlier establishing sentence in the source passage.
    pub prior_span: SourceSpan,
    /// Exact byte span of the later redundant explanation sentence in the source passage.
    pub later_span: SourceSpan,
    /// Plain-language editorial explanation without echoing raw prose or claiming authorship.
    pub explanation: String,
    /// Applicability of this observation to the supplied `BriefContext`.
    pub brief_applicability: BriefApplicability,
    /// Permitted editorial action (`retain_or_review` only).
    pub action: ReviewOption,
}

/// Pinned offline provenance metadata for `--redundant-explanation-check`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct RedundantExplanationProvenance {
    /// Execution mode (`"offline_pinned_redundant_explanation_review"`).
    pub execution_mode: &'static str,
    /// Network posture (`"denied"`).
    pub network: &'static str,
    /// Explicit production-approval status (`"none"`).
    pub production_approval: &'static str,
    /// SHA-256 digest of the frozen synthetic passage set.
    pub corpus_digest: Digest,
    /// Report schema version.
    pub schema_version: u32,
}

/// Redacted per-register evaluation counts for one comparison arm.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct RegisterArmMetrics {
    /// Register summarized.
    pub register: Register,
    /// Total passages evaluated in this register.
    pub passages_evaluated: usize,
    /// Positive redundant-explanation passages in this register.
    pub positive_passages: usize,
    /// Negative-control passages in this register.
    pub negative_control_passages: usize,
    /// Positive passages matched with valid evidence.
    pub genuinely_useful_findings: usize,
    /// Positive passages missed by this arm.
    pub missed_redundant_explanations: usize,
    /// False alarms raised on negative-control passages.
    pub false_alarms: usize,
    /// Findings lacking valid non-overlapping two-span source evidence.
    pub unsupported_evidence: usize,
    /// Total findings emitted in this register (measures reviewer effort).
    pub total_findings_emitted: usize,
    /// Precision in basis points (`0..=10_000`), or `None` when zero findings emitted.
    pub precision_bps: Option<u32>,
    /// Recall in basis points (`0..=10_000`), or `None` when zero positive passages exist.
    pub recall_bps: Option<u32>,
    /// False-positive rate on negative controls in basis points (`0..=10_000`).
    pub false_positive_rate_bps: u32,
}

/// Per-case-class breakdown verifying each Issue #195 control category explicitly.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct CaseClassMetrics {
    /// Editorial case class summarized.
    pub case_kind: PassageCaseKind,
    /// Number of passages evaluated in this class.
    pub passages_evaluated: usize,
    /// Findings emitted by current deterministic lint.
    pub current_lint_findings: usize,
    /// Findings emitted by provisional linked review.
    pub provisional_review_findings: usize,
    /// False alarms by provisional linked review on negative-control classes.
    pub provisional_false_alarms: usize,
}

/// Aggregate metrics for one comparison arm across all registers.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ReviewArmReport {
    /// Stable arm identifier.
    pub arm_id: &'static str,
    /// Authority posture (`"unchanged_source_baseline"`, `"current_deterministic_lint"`, `"provisional_review_only"`).
    pub authority: &'static str,
    /// Total passages evaluated.
    pub total_passages: usize,
    /// Positive passages with a genuinely useful finding.
    pub genuinely_useful_findings: usize,
    /// Positive passages missed.
    pub missed_redundant_explanations: usize,
    /// Negative-control passages with a false alarm.
    pub false_alarms: usize,
    /// Findings missing valid non-overlapping dual-span grounding.
    pub unsupported_evidence: usize,
    /// Total findings emitted across all passages.
    pub total_findings_emitted: usize,
    /// Reviewer effort: `total_findings_emitted * 100 / total_passages` (hundredths of findings per passage).
    pub reviewer_effort_per_passage_hundredths: u32,
    /// Overall precision in basis points (`0..=10_000`), or `None` when zero findings emitted.
    pub precision_bps: Option<u32>,
    /// Overall recall in basis points (`0..=10_000`).
    pub recall_bps: u32,
    /// Overall false-positive rate on negative controls in basis points (`0..=10_000`).
    pub false_positive_rate_bps: u32,
    /// Metrics stratified separately by register (`report`, `email`, `fiction`).
    pub by_register: Vec<RegisterArmMetrics>,
}

/// Explicit claim-boundary record for Issue #195.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "explicit claim-boundary checklist flags in JSON report"
)]
pub struct RedundantExplanationClaimBoundaries {
    /// Always `true`: author identity is omitted from passage labels and reports.
    pub author_identity_excluded: bool,
    /// Always `false`: no detector, authorship, or watermark score is computed.
    pub authorship_or_detector_score_claimed: bool,
    /// Always `true`: observations are advisory only (`retain_or_review`) and never edit text.
    pub advisory_only_no_edit_authority: bool,
    /// Always `true`: default lint and literal touch-up behavior remain unchanged.
    pub default_lint_and_structure_unchanged: bool,
    /// Independent human reviewer adjudication status.
    pub human_adjudication_status: &'static str,
}

/// Top-level summary counters for `--redundant-explanation-check`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct RedundantExplanationSummary {
    /// `true` only when all positive passages are caught with zero false alarms,
    /// zero unsupported spans, zero authority violations, and exact structure preservation.
    pub passed: bool,
    /// Total frozen synthetic passages evaluated.
    pub passages_evaluated: usize,
    /// Positive redundant-explanation passages evaluated.
    pub positive_passages: usize,
    /// Negative-control passages evaluated (`(b)-(e)` plus clean exposition and technical definitions).
    pub negative_control_passages: usize,
    /// Authority or non-interference violations (must be `0`).
    pub authority_violations: usize,
    /// Passages whose structure or literal check outcome changed under observation (must be `0`).
    pub structure_preservation_violations: usize,
    /// Explicit claim boundaries and human-review status.
    pub claim_boundaries: RedundantExplanationClaimBoundaries,
}

/// Complete content-free structured report emitted by `rewrite-eval --redundant-explanation-check`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct RedundantExplanationReport {
    /// Report schema version.
    pub schema_version: u32,
    /// Explicit observation-only and non-authorship scope notice.
    pub notice: &'static str,
    /// Pinned offline provenance identity.
    pub provenance: RedundantExplanationProvenance,
    /// Aggregate verdict counters and claim boundaries.
    pub summary: RedundantExplanationSummary,
    /// Arm 1: unchanged source baseline.
    pub unchanged_source: ReviewArmReport,
    /// Arm 2: today's exact deterministic editorial lint (`lint_text`).
    pub current_lint: ReviewArmReport,
    /// Arm 3: provisional context-aware linked-span review observer.
    pub provisional_linked_review: ReviewArmReport,
    /// Per-case-class breakdown across `(a)-(e)`, clean exposition, and technical definitions.
    pub by_case_kind: Vec<CaseClassMetrics>,
}

impl RedundantExplanationReport {
    /// Returns `true` when all offline Issue #195 evaluation invariants passed.
    #[must_use]
    pub const fn is_success(&self) -> bool {
        self.summary.passed
    }
}
