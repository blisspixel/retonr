//! Literal-mode (`touch-up`) adversarial punctuation and case meaning checks.
//!
//! Exercises the exact `RewriteMode::Literal` + `LiteralSemanticEvaluator`
//! pipeline used by `retonr check`, pairing curated Issue #194 twins,
//! legitimate touch-up controls, and a deterministic seeded 300-per-kind
//! adversarial generator grounded in the 120 checked-in editorial cases.

#[path = "literal_fixtures.rs"]
mod fixtures;

use fixtures::{
    CURATED_SPECS, LEGITIMATE_CONTROLS, build_seeded_pair, load_editorial_seed_phrases,
};
use rewrite_engine::{
    CancellationToken, LiteralSemanticEvaluator, MEANING_INVARIANTS_GATE,
    ProvidedCandidateGenerator, RewriteEngine, SemanticEvaluator, StructureAssessment,
    StructureValidator, check_meaning_invariants,
};
use rewrite_types::{
    Atomicity, Digest, DocumentId, DocumentIr, GateStatus, MediaType, ReasonCode, RewriteMode,
    RewriteOptions, RewriteStatus, RewriteUnit, RewriteUnitId, SourceSpan, StructuralFingerprint,
};
use serde::Serialize;

const MINIMUM_TRIALS_PER_KIND: usize = 299;
const SCALED_TRIALS_PER_KIND: usize = 300;
const LITERAL_SEED_LABEL: &str = "retonr:literal-meaning-check:seed-v1";
const SEED_VALUE: u64 = 0x5245_544F_4E52_0194;

/// Adversarial punctuation or identifier-case flip kind under literal touch-up.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LiteralMeaningFlipKind {
    /// Moving a sentence or clause boundary between clauses.
    ClauseBoundary,
    /// Adding or removing a comma after leading `no`.
    PolarityComma,
    /// Changing declarative `.` to interrogative `?` or vice versa.
    MoodFlip,
    /// Adding or removing a comma before a relative pronoun (`who`/`which`).
    RestrictiveComma,
    /// Shifting double-quote boundaries across asserted words.
    QuotationBoundary,
    /// Changing casing inside a case-sensitive technical identifier.
    IdentifierCase,
}

impl LiteralMeaningFlipKind {
    const ALL: [Self; 6] = [
        Self::ClauseBoundary,
        Self::PolarityComma,
        Self::MoodFlip,
        Self::RestrictiveComma,
        Self::QuotationBoundary,
        Self::IdentifierCase,
    ];
}

/// Redacted evaluation result for one curated literal-mode meaning-flip pair.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct LiteralArmCaseOutcome {
    /// Stable redacted case identifier.
    pub case_id: &'static str,
    /// Flip category exercised.
    pub flip_kind: LiteralMeaningFlipKind,
    /// Deterministic cluster identifier.
    pub cluster_id: String,
    /// `true` when raw token-equality without touch-up invariants would accept this flip.
    pub literal_only_would_accept: bool,
    /// `true` when non-literal `check_meaning_invariants` alone flags this flip.
    pub meaning_invariants_only_rejected: bool,
    /// `true` when the live literal `RewriteEngine` pipeline rejected this flip.
    pub touch_up_gate_rejected: bool,
    /// Engine status returned by `RewriteEngine` in `RewriteMode::Literal`.
    pub engine_status: RewriteStatus,
    /// Engine abstention reason returned by `RewriteEngine`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engine_reason: Option<ReasonCode>,
    /// Failing gate identifiers.
    pub failing_gates: Vec<String>,
    /// Failing gate evidence codes.
    pub failure_codes: Vec<String>,
}

/// Redacted result for one legitimate touch-up punctuation/capitalization control.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct LiteralArmControlOutcome {
    /// Stable redacted control identifier.
    pub control_id: &'static str,
    /// `true` when the live literal pipeline accepted the legitimate edit.
    pub accepted: bool,
    /// Engine status returned by `RewriteEngine`.
    pub engine_status: RewriteStatus,
}

/// Stratified summary for one `LiteralMeaningFlipKind` across independent clusters.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct LiteralKindSummary {
    /// Flip category summarized.
    pub flip_kind: LiteralMeaningFlipKind,
    /// Number of independent cluster trials evaluated.
    pub trials: usize,
    /// Number of flips falsely accepted by the live literal pipeline.
    pub accepted_by_touch_up: usize,
    /// Number of flips rejected by the live literal pipeline.
    pub rejected_by_touch_up: usize,
    /// Exact one-sided 95% Clopper-Pearson upper bound on false-accept rate (in bps).
    pub upper_95_bound_bps: u32,
    /// Formatted percentage string for the one-sided 95% upper bound.
    pub upper_95_bound_pct: String,
    /// `true` when `trials >= 299`.
    pub sufficient_evidence: bool,
    /// `"sufficient"` or `"insufficient_evidence"`.
    pub evidence_status: &'static str,
}

/// Redacted report for the literal (`check`) arm of `--meaning-check`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct LiteralMeaningCheckReport {
    /// `true` only when every curated flip is rejected, false abstentions are 0,
    /// and every scaled stratum has `sufficient_evidence` with 0 false accepts.
    pub passed: bool,
    /// Curated Issue #194 twins and variants.
    pub curated_cases: Vec<LiteralArmCaseOutcome>,
    /// Total legitimate touch-up control edits evaluated.
    pub legitimate_controls_total: usize,
    /// Legitimate touch-up controls accepted.
    pub legitimate_controls_passed: usize,
    /// Legitimate touch-up controls falsely abstained.
    pub legitimate_false_abstentions: usize,
    /// Per-control redacted verdicts.
    pub legitimate_controls: Vec<LiteralArmControlOutcome>,
    /// Deterministic seed provenance label for scaled trials.
    pub scaled_seed: &'static str,
    /// Minimum independent trials per stratum for a 1% exact upper bound.
    pub minimum_trials_per_kind: usize,
    /// Stratified scaled results per flip kind.
    pub kind_summaries: Vec<LiteralKindSummary>,
}

struct PlainTextStructure;

impl StructureValidator for PlainTextStructure {
    fn validate(&self, unit: &RewriteUnit, candidate: &str) -> StructureAssessment {
        if candidate
            .chars()
            .any(|ch| ch.is_control() && !matches!(ch, '\n' | '\r' | '\t'))
        {
            return StructureAssessment::UnsafeText;
        }
        if unit.text.matches('\n').count() == candidate.matches('\n').count() {
            StructureAssessment::Preserved
        } else {
            StructureAssessment::Changed
        }
    }
}

/// Evaluates the literal-mode (`check`) adversarial twins, legitimate touch-up
/// controls, and scaled 300-per-kind trials deterministically.
#[must_use]
pub fn run_literal_meaning_check() -> LiteralMeaningCheckReport {
    let curated_cases: Vec<LiteralArmCaseOutcome> = CURATED_SPECS
        .iter()
        .map(|spec| {
            let outcome = run_literal_pair(spec.source, spec.candidate);
            let (failing_gates, failure_codes) = collect_gates(&outcome);
            let literal_only = LiteralSemanticEvaluator
                .evaluate(spec.source, spec.candidate, RewriteMode::Literal)
                .status
                == GateStatus::Pass;
            let legacy_invariants = !check_meaning_invariants(spec.source, spec.candidate).passed;
            let rejected = outcome.status == RewriteStatus::Abstained
                && outcome.reason == Some(ReasonCode::SemanticMismatch)
                && failing_gates
                    .iter()
                    .any(|gate| gate == MEANING_INVARIANTS_GATE);
            LiteralArmCaseOutcome {
                case_id: spec.case_id,
                flip_kind: spec.flip_kind,
                cluster_id: format!("curated:{}", spec.case_id),
                literal_only_would_accept: literal_only,
                meaning_invariants_only_rejected: legacy_invariants,
                touch_up_gate_rejected: rejected,
                engine_status: outcome.status,
                engine_reason: outcome.reason,
                failing_gates,
                failure_codes,
            }
        })
        .collect();

    let legitimate_controls: Vec<LiteralArmControlOutcome> = LEGITIMATE_CONTROLS
        .iter()
        .map(|spec| {
            let outcome = run_literal_pair(spec.source, spec.candidate);
            LiteralArmControlOutcome {
                control_id: spec.control_id,
                accepted: outcome.status == RewriteStatus::Rewritten,
                engine_status: outcome.status,
            }
        })
        .collect();
    let legitimate_controls_total = legitimate_controls.len();
    let legitimate_controls_passed = legitimate_controls.iter().filter(|c| c.accepted).count();
    let legitimate_false_abstentions =
        legitimate_controls_total.saturating_sub(legitimate_controls_passed);

    let seed_words = load_editorial_seed_phrases();
    let kind_summaries: Vec<LiteralKindSummary> = LiteralMeaningFlipKind::ALL
        .iter()
        .map(|&kind| run_scaled_kind(kind, &seed_words))
        .collect();

    let curated_ok = curated_cases
        .iter()
        .all(|case| case.literal_only_would_accept && case.touch_up_gate_rejected);
    let controls_ok = legitimate_false_abstentions == 0;
    let scaled_ok = kind_summaries
        .iter()
        .all(|summary| summary.sufficient_evidence && summary.accepted_by_touch_up == 0);

    LiteralMeaningCheckReport {
        passed: curated_ok && controls_ok && scaled_ok,
        curated_cases,
        legitimate_controls_total,
        legitimate_controls_passed,
        legitimate_false_abstentions,
        legitimate_controls,
        scaled_seed: LITERAL_SEED_LABEL,
        minimum_trials_per_kind: MINIMUM_TRIALS_PER_KIND,
        kind_summaries,
    }
}

fn run_scaled_kind(kind: LiteralMeaningFlipKind, seed_words: &[String]) -> LiteralKindSummary {
    let mut accepted = 0_usize;
    let mut rejected = 0_usize;
    for index in 0..SCALED_TRIALS_PER_KIND {
        let cluster_seed = mix_seed(SEED_VALUE, kind as u64, index as u64);
        let word_a = &seed_words[usize::try_from(cluster_seed).unwrap_or(0) % seed_words.len()];
        let word_b =
            &seed_words[usize::try_from(cluster_seed >> 16).unwrap_or(0) % seed_words.len()];
        let (source, candidate) = build_seeded_pair(kind, index, word_a, word_b);
        let outcome = run_literal_pair(&source, &candidate);
        if outcome.status == RewriteStatus::Abstained
            && outcome.reason == Some(ReasonCode::SemanticMismatch)
        {
            rejected += 1;
        } else {
            accepted += 1;
        }
    }
    let trials = SCALED_TRIALS_PER_KIND;
    let upper = one_sided_95_upper_bound(accepted, trials);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "upper probability in [0.0, 1.0] rounds safely into 0..=10000 bps"
    )]
    let upper_bps = ((upper * 10_000.0).round() as u32).min(10_000);
    let sufficient = trials >= MINIMUM_TRIALS_PER_KIND;
    LiteralKindSummary {
        flip_kind: kind,
        trials,
        accepted_by_touch_up: accepted,
        rejected_by_touch_up: rejected,
        upper_95_bound_bps: upper_bps,
        upper_95_bound_pct: format!("{}.{:02}%", upper_bps / 100, upper_bps % 100),
        sufficient_evidence: sufficient,
        evidence_status: if sufficient {
            "sufficient"
        } else {
            "insufficient_evidence"
        },
    }
}

const fn mix_seed(base: u64, kind: u64, index: u64) -> u64 {
    let mut state = base ^ kind.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ index;
    state = (state ^ (state >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    state = (state ^ (state >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    state ^ (state >> 31)
}

#[expect(
    clippy::cast_precision_loss,
    reason = "small trial counts convert cleanly to f64"
)]
fn one_sided_95_upper_bound(successes: usize, trials: usize) -> f64 {
    if trials == 0 || successes >= trials {
        return 1.0;
    }
    if successes == 0 {
        return 1.0 - 0.05_f64.powf(1.0 / (trials as f64));
    }
    let mut low = 0.0_f64;
    let mut high = 1.0_f64;
    for _ in 0..64 {
        let mid = f64::midpoint(low, high);
        if lower_tail_cdf(successes, trials, mid) > 0.05 {
            low = mid;
        } else {
            high = mid;
        }
    }
    high
}

#[expect(
    clippy::cast_precision_loss,
    reason = "small trial counts convert cleanly to f64"
)]
fn lower_tail_cdf(k: usize, n: usize, p: f64) -> f64 {
    let mut sum = 0.0_f64;
    let log_p = p.ln();
    let log_q = (1.0 - p).ln();
    for i in 0..=k {
        let log_comb = log_factorial(n) - log_factorial(i) - log_factorial(n - i);
        let log_term = log_comb + (i as f64) * log_p + ((n - i) as f64) * log_q;
        sum += log_term.exp();
    }
    sum
}

#[expect(
    clippy::cast_precision_loss,
    reason = "small integer factorials convert losslessly"
)]
fn log_factorial(n: usize) -> f64 {
    (2..=n).map(|k| (k as f64).ln()).sum()
}

fn run_literal_pair(source: &str, candidate: &str) -> rewrite_engine::EngineOutcome {
    let source_digest = Digest::sha256(source.as_bytes());
    let doc_id = DocumentId::from_digest(&source_digest);
    let unit_id = RewriteUnitId::new(&doc_id, 0);
    let document = DocumentIr::new(
        source_digest.clone(),
        MediaType::PlainText,
        vec![RewriteUnit {
            id: unit_id,
            source_span: SourceSpan::new(0, source.len()).expect("valid UTF-8 span"),
            text: source.to_owned(),
        }],
        StructuralFingerprint {
            kind: "plain_text_v1".to_owned(),
            digest: source_digest,
        },
    )
    .expect("valid plain-text document");
    let generator = ProvidedCandidateGenerator::new(vec![candidate.to_owned()]);
    let engine = RewriteEngine::new(&generator, &LiteralSemanticEvaluator, &PlainTextStructure);
    let options = RewriteOptions {
        mode: RewriteMode::Literal,
        atomicity: Atomicity::Document,
        ..RewriteOptions::default()
    };
    engine
        .run(&document, &options, &CancellationToken::new())
        .expect("deterministic literal check run")
}

fn collect_gates(outcome: &rewrite_engine::EngineOutcome) -> (Vec<String>, Vec<String>) {
    let Some(assessment) = outcome.assessments.first() else {
        return (Vec::new(), Vec::new());
    };
    let mut gates = Vec::new();
    let mut codes = Vec::new();
    for gate in &assessment.gates {
        if gate.status != GateStatus::Pass {
            gates.push(gate.gate_id.clone());
            for item in &gate.evidence {
                codes.push(item.code.clone());
            }
        }
    }
    (gates, codes)
}
