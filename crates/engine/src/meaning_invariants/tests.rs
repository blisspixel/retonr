use rewrite_types::{
    AcceptedEdit, Atomicity, ClaimEvidence, ClaimEvidenceSet, ClaimExtractionStatus, ClaimModality,
    ClaimPolarity, Digest, GateStatus, ReasonCode, RewriteMode, RewriteOptions, RewriteStatus,
    SemanticAssessment, SemanticEvidence, SemanticEvidenceCode, SourceSpan,
};

use super::{
    ClaimComparisonSemanticEvaluator, MEANING_INVARIANTS_GATE, MeaningInvariantViolationKind,
    check_meaning_invariants,
};
use crate::engine_test_support::{FixedSemantic, PassStructure, document};
use crate::{CancellationToken, ProvidedCandidateGenerator, RewriteEngine, SemanticEvaluator};

fn balanced_options() -> RewriteOptions {
    RewriteOptions {
        mode: RewriteMode::Balanced,
        atomicity: Atomicity::Document,
        minimum_semantic_confidence: 0.90,
        ..RewriteOptions::default()
    }
}

fn permissive_decoy_semantic() -> FixedSemantic {
    FixedSemantic(SemanticAssessment {
        status: GateStatus::Pass,
        confidence: Some(0.99),
        evidence: vec![SemanticEvidence::new(
            SemanticEvidenceCode::LiteralTokensEqual,
            None,
        )],
    })
}

#[test]
fn valid_light_wording_improvement_preserves_all_meaning_invariants() {
    let source = "It is worth noting that Ren\u{00E9}e Vasquez must not deploy OrderService::submit_batch with X-Retonr-Mode before 2026-11-15 if error rate is <= 5% over 14 days.";
    let candidate = "Ren\u{00E9}e Vasquez must not deploy OrderService::submit_batch with X-Retonr-Mode before 2026-11-15 if error rate is <= 5% over 14 days.";
    let report = check_meaning_invariants(source, candidate);
    assert!(
        report.passed,
        "unexpected violations: {:?}",
        report.violations
    );
    assert_eq!(report.violations, [] as [MeaningInvariantViolationKind; 0]);
}

#[test]
fn detects_negation_modality_identifier_unit_threshold_and_quote_flips() {
    let neg = check_meaning_invariants(
        "Do not deploy OrderService::submit_batch without approval.",
        "Deploy OrderService::submit_batch without approval.",
    );
    assert!(!neg.passed);
    assert!(
        neg.violations
            .contains(&MeaningInvariantViolationKind::NegationChanged)
    );

    let modality = check_meaning_invariants(
        "Operators must not share INV-2026-0419 externally.",
        "Operators may share INV-2026-0419 externally.",
    );
    assert!(!modality.passed);
    assert!(
        modality
            .violations
            .contains(&MeaningInvariantViolationKind::NegationChanged)
    );
    assert!(
        modality
            .violations
            .contains(&MeaningInvariantViolationKind::ModalityChanged)
    );

    let identifier = check_meaning_invariants(
        "Ren\u{00E9}e Vasquez owns OrderService::submit_batch.",
        "Ren\u{00E9}e Vasquez owns OrderService::submit_order.",
    );
    assert!(!identifier.passed);
    assert!(
        identifier
            .violations
            .contains(&MeaningInvariantViolationKind::IdentifierChanged)
    );

    let proper_name = check_meaning_invariants(
        "Contact Ren\u{00E9}e Vasquez for INV-2026-0419.",
        "Contact Ren\u{00E9}e Morales for INV-2026-0419.",
    );
    assert!(!proper_name.passed);
    assert!(
        proper_name
            .violations
            .contains(&MeaningInvariantViolationKind::IdentifierChanged)
    );

    let unit = check_meaning_invariants(
        "Refund requests close after 14 days.",
        "Refund requests close after 14 weeks.",
    );
    assert!(!unit.passed);
    assert!(
        unit.violations
            .contains(&MeaningInvariantViolationKind::QuantityUnitChanged)
    );

    let threshold = check_meaning_invariants(
        "Keep latency <= 500 ms and error rate under 5%.",
        "Keep latency >= 500 ms and error rate under 5%.",
    );
    assert!(!threshold.passed);
    assert!(
        threshold
            .violations
            .contains(&MeaningInvariantViolationKind::QuantityUnitChanged)
    );

    let quote = check_meaning_invariants(
        "Set header to \"strict-offline\".",
        "Set header to \"relaxed-online\".",
    );
    assert!(!quote.passed);
    assert!(
        quote
            .violations
            .contains(&MeaningInvariantViolationKind::QuotedSpanChanged)
    );
}

#[test]
fn engine_hard_rejects_meaning_flip_even_when_semantic_evaluator_returns_pass() {
    let source =
        "It is important to note that we cannot guarantee refunds after 14 days for INV-2026-0419.";
    let flip = "We guarantee refunds after 14 days for INV-2026-0419.";
    let generator = ProvidedCandidateGenerator::new(vec![flip.to_owned()]);
    let decoy = permissive_decoy_semantic();
    let engine = RewriteEngine::new(&generator, &decoy, &PassStructure);
    let outcome = engine
        .run(
            &document(source),
            &balanced_options(),
            &CancellationToken::new(),
        )
        .expect("engine runs deterministically");
    assert_eq!(outcome.status, RewriteStatus::Abstained);
    assert_eq!(outcome.reason, Some(ReasonCode::SemanticMismatch));
    assert_eq!(outcome.edits, [] as [AcceptedEdit; 0]);
    let gate = outcome.assessments[0]
        .gates
        .iter()
        .find(|gate| gate.gate_id == MEANING_INVARIANTS_GATE)
        .expect("meaning_invariants gate recorded");
    assert_eq!(gate.status, GateStatus::Fail);
    assert!(
        gate.evidence
            .iter()
            .any(|item| item.code == "negation_changed")
    );
}

#[test]
fn claim_comparison_semantic_evaluator_passes_aligned_and_rejects_conflicts() {
    let source = "It is worth noting that we must not expose X-Retonr-Mode.";
    let valid = "We must not expose X-Retonr-Mode.";
    let flip = "We may expose X-Retonr-Mode.";
    let doc = document(source);
    let unit_id = doc.rewrite_units[0].id.clone();

    let make_set = |text: &str, id: &[u8], polarity: ClaimPolarity, modality: ClaimModality| {
        let claim = ClaimEvidence::new(
            Digest::sha256(id),
            Some(Digest::sha256(b"subject:we")),
            Digest::sha256(b"predicate:expose"),
            Some(Digest::sha256(b"object:X-Retonr-Mode")),
            polarity,
            modality,
            0,
            false,
            vec![SourceSpan::new(0, 1).expect("span")],
            1.0,
        )
        .expect("claim");
        ClaimEvidenceSet::new(
            "pinned-claim-extractor",
            "1",
            Digest::sha256(b"pinned-claim-extractor-v1"),
            ClaimExtractionStatus::Complete,
            900_000,
            unit_id.clone(),
            text,
            vec![claim],
        )
        .expect("claim set")
    };

    let mut evaluator = ClaimComparisonSemanticEvaluator::new();
    evaluator.insert_pair(
        make_set(
            source,
            b"same",
            ClaimPolarity::Negated,
            ClaimModality::Required,
        ),
        make_set(
            valid,
            b"same",
            ClaimPolarity::Negated,
            ClaimModality::Required,
        ),
    );
    evaluator.insert_pair(
        make_set(
            source,
            b"src",
            ClaimPolarity::Negated,
            ClaimModality::Required,
        ),
        make_set(
            flip,
            b"flip",
            ClaimPolarity::Affirmed,
            ClaimModality::Possible,
        ),
    );

    assert_eq!(
        evaluator
            .evaluate(source, valid, RewriteMode::Literal)
            .status,
        GateStatus::Uncertain
    );
    assert_eq!(
        evaluator
            .evaluate(source, "unbound candidate", RewriteMode::Balanced)
            .status,
        GateStatus::Uncertain
    );
    assert_eq!(
        evaluator
            .evaluate(source, flip, RewriteMode::Balanced)
            .status,
        GateStatus::Fail
    );

    let generator = ProvidedCandidateGenerator::new(vec![valid.to_owned()]);
    let engine = RewriteEngine::new(&generator, &evaluator, &PassStructure);
    let outcome = engine
        .run(&doc, &balanced_options(), &CancellationToken::new())
        .expect("engine runs");
    assert_eq!(outcome.status, RewriteStatus::Rewritten);
    assert_eq!(outcome.edits[0].replacement, valid);
}

#[test]
fn touch_up_invariants_reject_all_six_punctuation_and_case_flips_while_keeping_legitimate_fixes() {
    use super::check_touch_up_invariants;
    use crate::LiteralSemanticEvaluator;
    use crate::engine_test_support::literal_options;

    let flips = [
        (
            "The vendor will refund the fee if the order is late. Shipping is free.",
            "The vendor will refund the fee. If the order is late, shipping is free.",
            MeaningInvariantViolationKind::SentenceBoundaryChanged,
        ),
        (
            "No problems were found in the audit.",
            "No, problems were found in the audit.",
            MeaningInvariantViolationKind::PolarityCommaChanged,
        ),
        (
            "The migration finished.",
            "The migration finished?",
            MeaningInvariantViolationKind::MoodChanged,
        ),
        (
            "Refunds go to customers who paid by card.",
            "Refunds go to customers, who paid by card.",
            MeaningInvariantViolationKind::RestrictiveCommaChanged,
        ),
        (
            "The auditor wrote that \"the backups are untested and the restore failed.\"",
            "The auditor wrote that \"the backups are untested\" and the restore failed.",
            MeaningInvariantViolationKind::QuotedSpanChanged,
        ),
        (
            "Set the field userId in the request.",
            "Set the field UserId in the request.",
            MeaningInvariantViolationKind::IdentifierChanged,
        ),
        (
            "The note cited \"alpha\" \"beta\" separately.",
            "The note cited \"alpha beta\" separately.",
            MeaningInvariantViolationKind::QuotedSpanChanged,
        ),
        (
            "He wrote, \"Wait. Stop.\"",
            "He wrote, \"Wait, stop.\"",
            MeaningInvariantViolationKind::SentenceBoundaryChanged,
        ),
    ];

    for (source, candidate, expected_kind) in flips {
        let report = check_touch_up_invariants(source, candidate);
        assert!(!report.passed, "expected rejection for {candidate}");
        assert!(
            report.violations.contains(&expected_kind),
            "expected {expected_kind:?} for {candidate}, got {:?}",
            report.violations
        );
        let generator = ProvidedCandidateGenerator::new(vec![candidate.to_owned()]);
        let engine = RewriteEngine::new(&generator, &LiteralSemanticEvaluator, &PassStructure);
        let outcome = engine
            .run(
                &document(source),
                &literal_options(),
                &CancellationToken::new(),
            )
            .expect("literal check runs");
        assert_eq!(outcome.status, RewriteStatus::Abstained, "{candidate}");
        assert_eq!(
            outcome.reason,
            Some(ReasonCode::SemanticMismatch),
            "{candidate}"
        );
    }
}

#[test]
fn touch_up_invariants_allow_legitimate_punctuation_and_case_fixes() {
    use super::check_touch_up_invariants;
    use crate::LiteralSemanticEvaluator;
    use crate::engine_test_support::literal_options;

    let allowed = [
        ("Hello world", "Hello, world!"),
        ("Watch out!!!", "Watch out!"),
        ("Is this ready???", "Is this ready?"),
        ("the patch landed.", "The patch landed."),
        ("deploy to paris today.", "Deploy to Paris today."),
        (
            "She wrote \"ready\" now.",
            "She wrote \u{201C}ready\u{201D} now.",
        ),
        (
            "First line\r\nSecond line\r\n",
            "First line.\r\nSecond line.\r\n",
        ),
    ];
    for (source, candidate) in allowed {
        let report = check_touch_up_invariants(source, candidate);
        assert!(
            report.passed,
            "false positive for {candidate}: {:?}",
            report.violations
        );
        let generator = ProvidedCandidateGenerator::new(vec![candidate.to_owned()]);
        let engine = RewriteEngine::new(&generator, &LiteralSemanticEvaluator, &PassStructure);
        let outcome = engine
            .run(
                &document(source),
                &literal_options(),
                &CancellationToken::new(),
            )
            .expect("literal check runs");
        assert_eq!(outcome.status, RewriteStatus::Rewritten, "{candidate}");
    }
}

#[test]
fn detects_repeated_non_refundable_polarity_flip() {
    let deposit_report = super::check_meaning_invariants(
        "Deposit is non-refundable and fee is non-refundable.",
        "Deposit is non-refundable and fee is refundable.",
    );
    assert!(!deposit_report.passed);
    assert!(
        deposit_report
            .violations
            .contains(&MeaningInvariantViolationKind::NegationChanged)
    );
}
