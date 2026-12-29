//! Unit and regression tests for the Issue #195 redundant-explanation review
//! harness and planted negative controls.

use rewrite_types::SourceSpan;

use super::runner::observation_has_valid_dual_spans;
use super::{
    BriefApplicability, BriefContext, PassageCaseKind, ProvisionalLinkedObservation, Register,
    ReviewOption, builtin_redundant_explanation_passages, observe_redundant_explanations,
    run_redundant_explanation_check,
};

#[test]
fn frozen_suite_achieves_full_recall_and_zero_false_alarms_across_all_registers() {
    let report = run_redundant_explanation_check(1);
    assert!(report.is_success());
    assert_eq!(report.summary.passages_evaluated, 24);
    assert_eq!(report.summary.positive_passages, 6);
    assert_eq!(report.summary.negative_control_passages, 18);
    assert_eq!(report.summary.authority_violations, 0);
    assert_eq!(report.summary.structure_preservation_violations, 0);
    assert!(report.summary.claim_boundaries.author_identity_excluded);
    assert!(
        !report
            .summary
            .claim_boundaries
            .authorship_or_detector_score_claimed
    );
    assert!(
        report
            .summary
            .claim_boundaries
            .advisory_only_no_edit_authority
    );
    assert!(
        report
            .summary
            .claim_boundaries
            .default_lint_and_structure_unchanged
    );

    // Arm 1: unchanged source emits zero findings.
    assert_eq!(report.unchanged_source.total_findings_emitted, 0);

    // Arm 2: today's exact `repeated_conclusion` lint misses context-aware
    // redundant explanations that do not start with "In conclusion".
    assert_eq!(report.current_lint.genuinely_useful_findings, 0);
    assert_eq!(report.current_lint.missed_redundant_explanations, 6);

    // Arm 3: provisional linked review catches all 6 positive passages with
    // 0 false alarms across all 18 negative controls and 0 unsupported spans.
    let prov = &report.provisional_linked_review;
    assert_eq!(prov.genuinely_useful_findings, 6);
    assert_eq!(prov.missed_redundant_explanations, 0);
    assert_eq!(prov.false_alarms, 0);
    assert_eq!(prov.unsupported_evidence, 0);
    assert_eq!(prov.precision_bps, Some(10_000));
    assert_eq!(prov.recall_bps, 10_000);
    assert_eq!(prov.false_positive_rate_bps, 0);
    assert_eq!(prov.by_register.len(), 3);
    for reg in &prov.by_register {
        assert_eq!(reg.passages_evaluated, 8);
        assert_eq!(reg.genuinely_useful_findings, 2);
        assert_eq!(reg.false_alarms, 0);
        assert_eq!(reg.unsupported_evidence, 0);
    }
    for class in &report.by_case_kind {
        assert_eq!(class.provisional_false_alarms, 0);
        if class.case_kind == PassageCaseKind::RedundantExplanation {
            assert_eq!(class.provisional_review_findings, 6);
        } else {
            assert_eq!(class.provisional_review_findings, 0);
        }
    }
}

#[test]
fn linked_observations_always_carry_exact_dual_source_spans_and_retain_review_action() {
    for passage in builtin_redundant_explanation_passages() {
        let observations = observe_redundant_explanations(passage.text, &passage.brief);
        if passage.case_kind.expects_redundant_explanation_finding() {
            assert_eq!(
                observations.len(),
                1,
                "expected 1 finding for {}",
                passage.passage_id
            );
            let obs = &observations[0];
            assert!(observation_has_valid_dual_spans(passage.text, obs));
            assert_eq!(obs.authority, "provisional_review_only");
            assert_eq!(obs.action, ReviewOption::RetainOrReview);
            assert_eq!(obs.brief_applicability, BriefApplicability::AppliesToBrief);
            let prior = &passage.text[obs.prior_span.start()..obs.prior_span.end()];
            let later = &passage.text[obs.later_span.start()..obs.later_span.end()];
            assert_ne!(prior, "");
            assert_ne!(later, "");
            assert_ne!(prior, later);
        } else {
            assert!(
                observations.is_empty(),
                "false alarm on control {}: {observations:?}",
                passage.passage_id
            );
        }
    }
}

#[test]
fn unsupported_evidence_guard_rejects_overlapping_or_out_of_bounds_spans() {
    let source = "First sentence establishes the rule. Second sentence restates it.";
    let bad_overlap = ProvisionalLinkedObservation {
        observation_kind: "redundant_explanation",
        authority: "provisional_review_only",
        prior_span: SourceSpan::new(0, 40).expect("valid span"),
        later_span: SourceSpan::new(30, 60).expect("valid span"),
        explanation: "Overlapping spans must be rejected.".to_owned(),
        brief_applicability: BriefApplicability::AppliesToBrief,
        action: ReviewOption::RetainOrReview,
    };
    assert!(!observation_has_valid_dual_spans(source, &bad_overlap));

    let bad_oob = ProvisionalLinkedObservation {
        later_span: SourceSpan::new(37, 999).expect("valid span"),
        ..bad_overlap
    };
    assert!(!observation_has_valid_dual_spans(source, &bad_oob));
}

#[test]
fn brief_context_marks_observation_deferred_when_reader_lacks_baseline_context() {
    let brief = BriefContext {
        register: Register::Report,
        allow_separate_audience_recap: true,
        preserve_intentional_refrain: false,
        reader_has_baseline_context: false,
    };
    let text = "The nightly backup archive failed checksum verification on node four before replication began. In other words, the nightly backup archive on node four failed checksum verification prior to replication.";
    let observations = observe_redundant_explanations(text, &brief);
    assert_eq!(observations.len(), 1);
    assert_eq!(
        observations[0].brief_applicability,
        BriefApplicability::DeferredByBrief
    );
}

#[test]
fn report_is_bit_identical_across_workers_and_contains_no_raw_prose_or_authorship_labels() {
    let single = run_redundant_explanation_check(1);
    let multi = run_redundant_explanation_check(4);
    let json_single = serde_json::to_string_pretty(&single).expect("serialize single-worker JSON");
    let json_multi = serde_json::to_string_pretty(&multi).expect("serialize multi-worker JSON");
    assert_eq!(json_single, json_multi);

    // Content-free guarantee: raw passage prose must never leak into the JSON report.
    assert!(!json_single.contains("brass compass"));
    assert!(!json_single.contains("vendor invoice"));
    assert!(!json_single.contains("nightly backup archive"));
    assert!(!json_single.contains("RFC 5545"));
    assert!(!json_single.contains("rarity_score"));
    assert!(!json_single.contains("ai_probability"));
}
