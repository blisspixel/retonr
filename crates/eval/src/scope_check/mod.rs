//! Offline counterfactual scope evaluation harness for Issue #202.
//!
//! Evaluates ten two-clause templates covering five qualifier families
//! (`only`, `unless`, `except`, `at least`, `no later than`), splitting by
//! underlying fixture before expanding two actors and five times into 100
//! paired probes (100 meaning-changing scope moves and 100 harmless copy
//! edits) where every protected word survives.
//!
//! Compares today's literal touch-up gate, non-literal bag-level invariants
//! paired with the permissive surface-similarity decoy, an observation-only
//! clause-local anchor check, and a rejected trivial always-review baseline.
//! Counts each qualifier family once for uncertainty bounds and enforces
//! pre-scoring ambiguity rejection for second-reader answer keys.

use rewrite_types::Digest;
use serde::Serialize;

mod anchor;
mod fixtures;
mod runner;
mod stats;
#[cfg(test)]
mod tests;

pub use anchor::observe_clause_local_anchor;
pub use fixtures::{
    SCOPE_ACTORS, SCOPE_TIMES, builtin_scope_fixtures, validate_fixture_answer_key,
};
pub use runner::{run_scope_check_suite, run_scope_check_with_fixtures};

/// Current schema version for offline counterfactual scope JSON reports.
pub const SCOPE_CHECK_SCHEMA_VERSION: u32 = 1;

/// Minimum independent cluster count required before reporting sufficient evidence.
pub const MIN_SUFFICIENT_SCOPE_CLUSTERS: usize = 299;

/// Explicit scope-boundary notice emitted in every counterfactual scope report.
pub const SCOPE_CHECK_NOTICE: &str = "Observation-only counterfactual scope evaluation over ten paired two-clause templates. Counts each qualifier family once for uncertainty estimates and tests leverage per authored fixture rather than a tenfold quality claim. Does not measure accuracy on general prose, change production touch-up gates, establish production approval, or replace independent human second-reader answer-key review.";

/// Tracked qualifier family exercised by the counterfactual scope suite.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum QualifierFamily {
    /// Exclusive focus qualifier `only`.
    Only,
    /// Negative conditional qualifier `unless`.
    Unless,
    /// Exclusionary qualifier `except`.
    Except,
    /// Lower-bound quantity qualifier `at least`.
    AtLeast,
    /// Deadline threshold qualifier `no later than`.
    NoLaterThan,
}

impl QualifierFamily {
    /// All five tracked qualifier families in canonical report order.
    pub const ALL: [Self; 5] = [
        Self::Only,
        Self::Unless,
        Self::Except,
        Self::AtLeast,
        Self::NoLaterThan,
    ];

    /// Exact lowercase phrase matched for this qualifier family.
    #[must_use]
    pub const fn marker(self) -> &'static str {
        match self {
            Self::Only => "only",
            Self::Unless => "unless",
            Self::Except => "except",
            Self::AtLeast => "at least",
            Self::NoLaterThan => "no later than",
        }
    }
}

/// Fixture-level partition assigned before counterfactual variant expansion.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScopeSplit {
    /// Development partition for fixture-level design checks.
    Development,
    /// Holdout partition isolated at the underlying-fixture level before expansion.
    Holdout,
}

/// Clause position within a controlled two-clause fixture.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ClausePosition {
    /// Left clause preceding `, while `.
    Left,
    /// Right clause following `, while `.
    Right,
}

/// Structured answer key identifying the qualified `(actor, action, time)` triple.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScopeAnswerKey {
    /// Actor template or concrete actor name in the qualified clause (for example `"{actor}"` or `"Bea"`).
    pub actor: String,
    /// Qualified action verb or predicate token in the qualified clause.
    pub action: String,
    /// Time template or concrete time word associated with the qualified clause.
    pub time: String,
    /// Clause that carries the qualifier marker.
    pub qualified_clause: ClausePosition,
}

/// Independent second-reader disposition for a fixture's answer key.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SecondReaderDisposition {
    /// Checked-in template awaiting independent human second-reader sign-off.
    PendingIndependentHumanReview,
    /// Independent second reader confirmed the answer key without ambiguity.
    Agreed,
    /// Independent second reader rejected the answer key as ambiguous.
    Ambiguous,
    /// Independent second reader disagreed with the answer key.
    Disagreed,
}

/// Input record describing one underlying two-clause scope fixture and its answer keys.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScopeFixtureRecord {
    /// Stable redacted fixture identifier.
    pub fixture_id: String,
    /// Qualifier family represented by this fixture.
    pub family: QualifierFamily,
    /// Partition assigned prior to variant generation.
    pub split: ScopeSplit,
    /// Source two-clause template containing `{actor}` and `{time}` slots.
    pub source_template: String,
    /// Word-preserving scope-moved template moving the qualifier to the other clause.
    pub moved_template: String,
    /// Harmless copy-edit template preserving both word inventory and clause qualification.
    pub harmless_edit_template: String,
    /// Answer key describing the qualified clause in `source_template`.
    pub source_key: ScopeAnswerKey,
    /// Answer key describing the qualified clause in `moved_template`.
    pub moved_key: ScopeAnswerKey,
    /// Second-reader adjudication status checked before scoring.
    pub second_reader: SecondReaderDisposition,
}

/// Redacted record for an underlying fixture excluded before scoring.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ExcludedAmbiguousFixture {
    /// Stable fixture identifier.
    pub fixture_id: String,
    /// Qualifier family of the excluded fixture.
    pub family: QualifierFamily,
    /// Assigned split of the excluded fixture.
    pub split: ScopeSplit,
    /// Machine-readable reason the fixture was rejected prior to scoring.
    pub reason: &'static str,
}

/// Result of the observation-only clause-local anchor check.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ClauseAnchorObservation {
    /// Every tracked qualifier remained in the same clause with the same local anchor.
    Preserved,
    /// Tracked qualifier multiset survived, but its clause or immediate local anchor shifted.
    ScopeShiftObserved {
        /// Qualifier marker whose clause or local anchor changed.
        marker: &'static str,
        /// Zero-based clause index in the source text.
        source_clause: usize,
        /// Zero-based clause index in the candidate text.
        candidate_clause: usize,
    },
    /// Input lacked tracked qualifiers or changed clause/marker structure outside the probe grammar.
    UnanchoredOrOutOfGrammar,
}

/// Pinned offline provenance metadata for `--scope-check`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ScopeCheckProvenance {
    /// Execution mode (`"offline_pinned_counterfactual_scope"`).
    pub execution_mode: &'static str,
    /// Network posture (`"denied"`).
    pub network: &'static str,
    /// Explicit production-approval status (`"none"`).
    pub production_approval: &'static str,
    /// SHA-256 digest of the canonical input fixtures and counterfactual slot grid.
    pub corpus_digest: Digest,
    /// Report schema version.
    pub schema_version: u32,
}

/// Exact one-sided 95% cluster-level uncertainty bound for harmful auto-accepts.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ClusterUncertaintySummary {
    /// Independent counting unit (`"qualifier_family"` or `"underlying_fixture"`).
    pub unit: &'static str,
    /// Number of independent clusters evaluated.
    pub clusters_evaluated: usize,
    /// Clusters with at least one harmful auto-accept.
    pub clusters_with_harmful_accept: usize,
    /// Exact one-sided 95% Clopper-Pearson upper bound in basis points (`0..=10_000`).
    pub upper_95_bound_bps: u32,
    /// Human-readable percentage string for the one-sided 95% upper bound.
    pub upper_95_bound_pct: String,
    /// `true` only when `clusters_evaluated >= MIN_SUFFICIENT_SCOPE_CLUSTERS`.
    pub sufficient_evidence: bool,
    /// `"sufficient"` or `"insufficient_evidence"`.
    pub evidence_status: &'static str,
}

/// Per-family decision counts for one evaluation arm.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ArmFamilyMetrics {
    /// Qualifier family summarized.
    pub family: QualifierFamily,
    /// Underlying fixtures scored in this family.
    pub fixtures_scored: usize,
    /// Paired counterfactual probes evaluated (each tests one meaning-changing and one harmless edit).
    pub probes_evaluated: usize,
    /// Meaning-changing scope moves falsely auto-accepted.
    pub harmful_auto_accepts: usize,
    /// Harmless copy edits unnecessarily blocked.
    pub harmless_blocked: usize,
    /// Abstentions or flags on meaning-changing scope moves.
    pub abstentions_on_meaning_change: usize,
    /// Abstentions or flags on harmless copy edits.
    pub abstentions_on_harmless: usize,
    /// Total abstentions across both meaning-changing and harmless candidates.
    pub total_abstentions: usize,
}

/// Redacted aggregate comparison metrics for one evaluation arm.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ArmComparisonReport {
    /// Stable arm identifier.
    pub arm_id: &'static str,
    /// Authority posture (`"live_literal_gate"`, `"non_literal_decoy_baseline"`, `"observation_only"`, `"rejected_trivial_baseline"`).
    pub authority: &'static str,
    /// Total paired probes evaluated.
    pub total_probes: usize,
    /// Meaning-changing scope moves falsely accepted.
    pub harmful_auto_accepts: usize,
    /// Harmless copy edits unnecessarily blocked.
    pub harmless_blocked: usize,
    /// Abstentions or scope flags on meaning-changing scope moves.
    pub abstentions_on_meaning_change: usize,
    /// Abstentions or scope flags on harmless copy edits.
    pub abstentions_on_harmless: usize,
    /// Total abstentions across all decisions in this arm.
    pub total_abstentions: usize,
    /// Exact one-sided 95% upper bound counting each qualifier family once.
    pub family_uncertainty: ClusterUncertaintySummary,
    /// Exact one-sided 95% upper bound counting each underlying fixture once.
    pub fixture_uncertainty: ClusterUncertaintySummary,
    /// Stratified per-family metrics in canonical family order.
    pub by_family: Vec<ArmFamilyMetrics>,
    /// `true` when this arm is rejected as a trivial always-review baseline.
    pub rejected_as_trivial_always_review: bool,
}

/// Redacted split-level breakdown across development and holdout partitions.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SplitArmMetrics {
    /// Partition covered by this summary.
    pub split: ScopeSplit,
    /// Underlying fixtures scored in this split.
    pub fixtures_scored: usize,
    /// Paired probes expanded in this split.
    pub paired_probes: usize,
    /// Harmful auto-accepts by today's touch-up gate in this split.
    pub touch_up_harmful_auto_accepts: usize,
    /// Harmless edits blocked by today's touch-up gate in this split.
    pub touch_up_harmless_blocked: usize,
    /// Harmful auto-accepts by the observation-only anchor check in this split.
    pub anchor_harmful_auto_accepts: usize,
    /// Harmless edits blocked by the observation-only anchor check in this split.
    pub anchor_harmless_blocked: usize,
}

/// Redacted verification of Issue #202's single-clause example and an out-of-grammar control.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct BoundaryControlSummary {
    /// Digest of the single-clause source example.
    pub single_clause_source_digest: Digest,
    /// Touch-up gate abstained on the single-clause `only` shift.
    pub single_clause_shift_abstained_by_touch_up: bool,
    /// Observation-only anchor check flagged the single-clause `only` shift.
    pub single_clause_shift_observation: ClauseAnchorObservation,
    /// Observation-only anchor check preserved the harmless punctuation control.
    pub single_clause_harmless_observation: ClauseAnchorObservation,
    /// Observation-only anchor check returned unanchored on an out-of-grammar edit.
    pub out_of_grammar_observation: ClauseAnchorObservation,
}

/// Honest claim-boundary flags proving the suite does not overclaim.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ScopeClaimBoundaries {
    /// Each qualifier family is counted once for uncertainty estimates.
    pub counts_family_once_for_uncertainty: bool,
    /// Always `false`: 10 fixtures expanded to 100 probes tests leverage, not a 10x quality claim.
    pub claims_tenfold_quality_gain: bool,
    /// Always `false`: controlled templates do not measure general prose accuracy.
    pub general_prose_accuracy_claimed: bool,
    /// Human second-reader review status for the scored fixture set.
    pub second_reader_human_review_status: &'static str,
}

/// Aggregate verdict counters for `--scope-check`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ScopeCheckSummary {
    /// `true` only when split disjointness, zero harmful accepts, zero harmless blocks,
    /// zero observation authority violations, and trivial-baseline rejection all hold.
    pub passed: bool,
    /// Total underlying fixtures supplied before pre-scoring ambiguity filtering.
    pub underlying_fixtures_total: usize,
    /// Underlying fixtures accepted for scoring after ambiguity filtering.
    pub underlying_fixtures_scored: usize,
    /// Underlying fixtures excluded before scoring due to ambiguity or disagreement.
    pub excluded_ambiguous_fixtures_count: usize,
    /// Underlying scored fixtures in the development split.
    pub dev_fixtures: usize,
    /// Underlying scored fixtures in the holdout split.
    pub holdout_fixtures: usize,
    /// `true` only when development and holdout splits share zero fixture identifiers.
    pub split_disjoint_before_expansion: bool,
    /// Counterfactual variants generated per scored underlying fixture (`2 * 5 = 10`).
    pub variants_per_fixture: usize,
    /// Total paired probes evaluated (`underlying_fixtures_scored * variants_per_fixture`).
    pub total_paired_probes: usize,
    /// Total individual candidate decisions checked (`total_paired_probes * 2`).
    pub total_decisions_checked: usize,
    /// Non-interference violations where observation mode altered an engine decision (must be `0`).
    pub observation_authority_violations: usize,
    /// `true` when the trivial always-review baseline was rejected for blocking harmless edits.
    pub trivial_always_review_rejected: bool,
    /// Explicit claim boundaries and human-review status.
    pub claim_boundaries: ScopeClaimBoundaries,
}

/// Complete content-free structured report emitted by `rewrite-eval --scope-check`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ScopeCheckReport {
    /// Report schema version.
    pub schema_version: u32,
    /// Explicit observation-only and statistical scope notice.
    pub notice: &'static str,
    /// Pinned offline provenance identity.
    pub provenance: ScopeCheckProvenance,
    /// Aggregate summary and claim boundaries.
    pub summary: ScopeCheckSummary,
    /// Underlying fixtures rejected before scoring.
    pub excluded_ambiguous_fixtures: Vec<ExcludedAmbiguousFixture>,
    /// Today's literal touch-up gate arm (`RewriteMode::Literal`).
    pub touch_up_gate: ArmComparisonReport,
    /// Non-literal `check_meaning_invariants` + permissive surface-similarity decoy arm.
    pub non_literal_invariants_with_decoy: ArmComparisonReport,
    /// Observation-only clause-local anchor check arm.
    pub clause_local_anchor_observation: ArmComparisonReport,
    /// Trivial always-review baseline explicitly rejected for blocking harmless copy edits.
    pub always_review_baseline: ArmComparisonReport,
    /// Development vs holdout fixture-split breakdown.
    pub split_breakdown: Vec<SplitArmMetrics>,
    /// Single-clause Issue #202 example and out-of-grammar boundary controls.
    pub boundary_controls: BoundaryControlSummary,
}

impl ScopeCheckReport {
    /// Returns `true` when all deterministic scope-check invariants passed.
    #[must_use]
    pub const fn is_success(&self) -> bool {
        self.summary.passed
    }
}
