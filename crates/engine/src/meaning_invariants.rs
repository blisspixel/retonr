//! Deterministic hard fidelity invariants for meaning preservation and bound
//! claim-comparison evaluation.
//!
//! These deterministic checks reject polarity/negation flips, deontic modality
//! shifts, number-unit/threshold inversions, technical/named identifier drift,
//! and quoted-span alterations before any semantic evaluator can approve a
//! non-literal candidate. Per `INV-P06`, no probabilistic or surface-similarity
//! score is ever claimed to provide formal equivalence guarantees.

use std::collections::{BTreeMap, BTreeSet};

use rewrite_types::{
    ClaimEvidenceSet, Digest, GateEvidence, GateResult, GateStatus, ReasonCode, RewriteMode,
    SemanticAssessment, SemanticEvidence, SemanticEvidenceCode, SemanticEvidenceDetails, Severity,
};

use crate::{ClaimEvidenceComparator, SemanticEvaluator};

mod profiles;
mod quantities;
mod touch_up;

pub use touch_up::check_touch_up_invariants;
pub(crate) use touch_up::evaluate_touch_up_invariants_gate;

/// Gate identifier emitted by the deterministic meaning-invariant hard gate.
pub const MEANING_INVARIANTS_GATE: &str = "meaning_invariants";

/// Typed deterministic meaning-invariant violation category.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum MeaningInvariantViolationKind {
    /// Negation, polarity, or prohibition/permission polarity changed.
    NegationChanged,
    /// Deontic or commitment modality strength changed (for example `must` vs `may`).
    ModalityChanged,
    /// Technical, structured, or named identifier set changed.
    IdentifierChanged,
    /// Number-adjacent unit/scale/timezone or comparison threshold direction changed.
    QuantityUnitChanged,
    /// Exact quoted span content changed.
    QuotedSpanChanged,
    /// Mid-line sentence or clause boundary punctuation changed.
    SentenceBoundaryChanged,
    /// Interrogative mood changed via question-mark presence.
    MoodChanged,
    /// Pause punctuation after a leading `no` changed polarity meaning.
    PolarityCommaChanged,
    /// Comma before a relative pronoun altered restrictive clause scope.
    RestrictiveCommaChanged,
}

impl MeaningInvariantViolationKind {
    /// Returns the stable machine-readable violation code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::NegationChanged => "negation_changed",
            Self::ModalityChanged => "modality_changed",
            Self::IdentifierChanged => "identifier_changed",
            Self::QuantityUnitChanged => "quantity_unit_changed",
            Self::QuotedSpanChanged => "quoted_span_changed",
            Self::SentenceBoundaryChanged => "sentence_boundary_changed",
            Self::MoodChanged => "mood_changed",
            Self::PolarityCommaChanged => "polarity_comma_changed",
            Self::RestrictiveCommaChanged => "restrictive_comma_changed",
        }
    }

    /// Returns a content-free human-readable description of the violation.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::NegationChanged => {
                "negation or polarity markers changed between source and candidate"
            }
            Self::ModalityChanged => {
                "deontic or commitment modality changed between source and candidate"
            }
            Self::IdentifierChanged => {
                "structured or named identifiers changed between source and candidate"
            }
            Self::QuantityUnitChanged => {
                "numeric unit, timezone, or comparison threshold direction changed"
            }
            Self::QuotedSpanChanged => "quoted span content changed between source and candidate",
            Self::SentenceBoundaryChanged => {
                "sentence or clause boundary punctuation changed at touch-up"
            }
            Self::MoodChanged => "sentence mood punctuation changed between source and candidate",
            Self::PolarityCommaChanged => {
                "polarity punctuation changed between source and candidate"
            }
            Self::RestrictiveCommaChanged => {
                "restrictive relative-clause comma changed between source and candidate"
            }
        }
    }
}

/// Deterministic, content-free outcome of [`check_meaning_invariants`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MeaningInvariantReport {
    /// `true` only when every deterministic meaning-preservation invariant holds.
    pub passed: bool,
    /// Ordered deduplicated list of violated invariant categories.
    pub violations: Vec<MeaningInvariantViolationKind>,
}

/// Evaluates deterministic meaning-preservation invariants between `source` and `candidate`.
///
/// The check is purely deterministic, UTF-8 safe, and content-redacted in its
/// returned report. Passing this check is necessary (never sufficient on its
/// own) for non-literal candidate eligibility.
#[must_use]
pub fn check_meaning_invariants(source: &str, candidate: &str) -> MeaningInvariantReport {
    let mut violations = BTreeSet::new();

    if profiles::negation_profile(source) != profiles::negation_profile(candidate) {
        violations.insert(MeaningInvariantViolationKind::NegationChanged);
    }
    if profiles::modality_profile(source) != profiles::modality_profile(candidate) {
        violations.insert(MeaningInvariantViolationKind::ModalityChanged);
    }
    if profiles::identifier_profile(source) != profiles::identifier_profile(candidate) {
        violations.insert(MeaningInvariantViolationKind::IdentifierChanged);
    }
    if quantities::quantity_unit_profile(source) != quantities::quantity_unit_profile(candidate)
        || quantities::comparator_profile(source) != quantities::comparator_profile(candidate)
    {
        violations.insert(MeaningInvariantViolationKind::QuantityUnitChanged);
    }
    if quantities::quoted_span_profile(source) != quantities::quoted_span_profile(candidate) {
        violations.insert(MeaningInvariantViolationKind::QuotedSpanChanged);
    }

    let violations: Vec<_> = violations.into_iter().collect();
    MeaningInvariantReport {
        passed: violations.is_empty(),
        violations,
    }
}

pub(crate) fn evaluate_meaning_invariants_gate(
    source: &str,
    candidate: &str,
) -> (GateResult, bool, ReasonCode) {
    let report = check_meaning_invariants(source, candidate);
    if report.passed {
        return (
            GateResult::pass(MEANING_INVARIANTS_GATE),
            true,
            ReasonCode::SemanticMismatch,
        );
    }
    let evidence = report
        .violations
        .iter()
        .map(|violation| GateEvidence {
            code: violation.code().to_owned(),
            message: violation.message().to_owned(),
            details: None,
        })
        .collect();
    let gate = GateResult {
        gate_id: MEANING_INVARIANTS_GATE.to_owned(),
        gate_version: "1".to_owned(),
        status: GateStatus::Fail,
        severity: Severity::Error,
        evidence,
        confidence: None,
    };
    (gate, false, ReasonCode::SemanticMismatch)
}

/// Deterministic [`SemanticEvaluator`] backed by exact digest-bound
/// [`ClaimEvidenceSet`] pairs compared via [`ClaimEvidenceComparator`].
///
/// Fails closed with [`GateStatus::Uncertain`] when no exact claim-evidence
/// pair is bound for `(source, candidate)` or when comparison retains
/// uncertainty, and fails closed with [`GateStatus::Fail`] on any claim
/// conflict.
#[derive(Clone, Debug, Default)]
pub struct ClaimComparisonSemanticEvaluator {
    pairs: BTreeMap<(String, String), (ClaimEvidenceSet, ClaimEvidenceSet)>,
}

impl ClaimComparisonSemanticEvaluator {
    /// Creates an empty evaluator with no bound claim pairs.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            pairs: BTreeMap::new(),
        }
    }

    /// Binds one exact `(source, candidate)` claim-evidence pair by text digests.
    pub fn insert_pair(&mut self, source: ClaimEvidenceSet, candidate: ClaimEvidenceSet) {
        let key = (
            source.text_digest().as_str().to_owned(),
            candidate.text_digest().as_str().to_owned(),
        );
        self.pairs.insert(key, (source, candidate));
    }
}

impl SemanticEvaluator for ClaimComparisonSemanticEvaluator {
    fn id(&self) -> &'static str {
        "claim-comparison-v1"
    }

    fn evaluate(&self, source: &str, candidate: &str, mode: RewriteMode) -> SemanticAssessment {
        if mode == RewriteMode::Literal {
            return SemanticAssessment {
                status: GateStatus::Uncertain,
                confidence: None,
                evidence: vec![SemanticEvidence::new(
                    SemanticEvidenceCode::UnsupportedMode,
                    None,
                )],
            };
        }
        let key = (
            Digest::sha256(source.as_bytes()).as_str().to_owned(),
            Digest::sha256(candidate.as_bytes()).as_str().to_owned(),
        );
        let Some((source_claims, candidate_claims)) = self.pairs.get(&key) else {
            return SemanticAssessment {
                status: GateStatus::Uncertain,
                confidence: None,
                evidence: vec![SemanticEvidence::new(
                    SemanticEvidenceCode::ClaimComparisonUncertain,
                    None,
                )],
            };
        };
        let Ok(comparison) = ClaimEvidenceComparator::compare(source_claims, candidate_claims)
        else {
            return SemanticAssessment {
                status: GateStatus::Uncertain,
                confidence: None,
                evidence: vec![SemanticEvidence::new(
                    SemanticEvidenceCode::ClaimComparisonUncertain,
                    None,
                )],
            };
        };
        let counts = comparison.counts();
        let has_conflicts = counts.missing_claims > 0
            || counts.novel_claims > 0
            || counts.polarity_conflicts > 0
            || counts.modality_conflicts > 0
            || counts.relationship_conflicts > 0;
        if has_conflicts {
            SemanticAssessment {
                status: GateStatus::Fail,
                confidence: Some(1.0),
                evidence: vec![SemanticEvidence::new(
                    SemanticEvidenceCode::ClaimComparisonConflict,
                    Some(SemanticEvidenceDetails::ClaimComparison(comparison)),
                )],
            }
        } else if counts.has_uncertainty() {
            SemanticAssessment {
                status: GateStatus::Uncertain,
                confidence: None,
                evidence: vec![SemanticEvidence::new(
                    SemanticEvidenceCode::ClaimComparisonUncertain,
                    Some(SemanticEvidenceDetails::ClaimComparison(comparison)),
                )],
            }
        } else {
            SemanticAssessment {
                status: GateStatus::Pass,
                confidence: Some(1.0),
                evidence: vec![SemanticEvidence::new(
                    SemanticEvidenceCode::ClaimComparisonPreserved,
                    Some(SemanticEvidenceDetails::ClaimComparison(comparison)),
                )],
            }
        }
    }
}

#[cfg(test)]
mod tests;
