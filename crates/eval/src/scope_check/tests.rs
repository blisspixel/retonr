use super::{
    ClauseAnchorObservation, QualifierFamily, SCOPE_CHECK_SCHEMA_VERSION, ScopeSplit,
    SecondReaderDisposition, builtin_scope_fixtures, observe_clause_local_anchor,
    run_scope_check_suite, run_scope_check_with_fixtures,
};

#[test]
fn builtin_scope_check_suite_evaluates_100_probes_with_family_clustered_bounds() {
    let report = run_scope_check_suite(1);
    assert_eq!(report.schema_version, SCOPE_CHECK_SCHEMA_VERSION);
    assert_eq!(
        report.provenance.execution_mode,
        "offline_pinned_counterfactual_scope"
    );
    assert_eq!(report.provenance.network, "denied");
    assert_eq!(report.provenance.production_approval, "none");
    assert!(
        report.is_success(),
        "scope-check failed: {}",
        serde_json::to_string_pretty(&report).expect("serialize report")
    );

    assert_eq!(report.summary.underlying_fixtures_total, 10);
    assert_eq!(report.summary.underlying_fixtures_scored, 10);
    assert_eq!(report.summary.excluded_ambiguous_fixtures_count, 0);
    assert_eq!(report.summary.dev_fixtures, 5);
    assert_eq!(report.summary.holdout_fixtures, 5);
    assert!(report.summary.split_disjoint_before_expansion);
    assert_eq!(report.summary.variants_per_fixture, 10);
    assert_eq!(report.summary.total_paired_probes, 100);
    assert_eq!(report.summary.total_decisions_checked, 200);
    assert_eq!(report.summary.observation_authority_violations, 0);
    assert!(report.summary.trivial_always_review_rejected);
    assert!(
        report
            .summary
            .claim_boundaries
            .counts_family_once_for_uncertainty
    );
    assert!(!report.summary.claim_boundaries.claims_tenfold_quality_gain);
    assert!(
        !report
            .summary
            .claim_boundaries
            .general_prose_accuracy_claimed
    );
    assert_eq!(
        report
            .summary
            .claim_boundaries
            .second_reader_human_review_status,
        "pending_independent_human_review"
    );

    // Touch-up gate catches all 100 scope moves and preserves all 100 harmless controls.
    assert_eq!(report.touch_up_gate.total_probes, 100);
    assert_eq!(report.touch_up_gate.harmful_auto_accepts, 0);
    assert_eq!(report.touch_up_gate.harmless_blocked, 0);
    assert_eq!(report.touch_up_gate.abstentions_on_meaning_change, 100);
    assert_eq!(report.touch_up_gate.abstentions_on_harmless, 0);
    assert_eq!(
        report.touch_up_gate.family_uncertainty.clusters_evaluated,
        5
    );
    assert_eq!(
        report.touch_up_gate.family_uncertainty.upper_95_bound_pct,
        "45.07%"
    );
    assert!(!report.touch_up_gate.family_uncertainty.sufficient_evidence);
    assert_eq!(
        report.touch_up_gate.family_uncertainty.evidence_status,
        "insufficient_evidence"
    );
    assert_eq!(
        report.touch_up_gate.fixture_uncertainty.clusters_evaluated,
        10
    );
    assert_eq!(
        report.touch_up_gate.fixture_uncertainty.upper_95_bound_pct,
        "25.89%"
    );
    assert!(!report.touch_up_gate.fixture_uncertainty.sufficient_evidence);

    // Observation-only anchor check matches touch-up on the controlled templates without authority.
    assert_eq!(
        report.clause_local_anchor_observation.authority,
        "observation_only"
    );
    assert_eq!(
        report.clause_local_anchor_observation.harmful_auto_accepts,
        0
    );
    assert_eq!(report.clause_local_anchor_observation.harmless_blocked, 0);
    assert_eq!(
        report
            .clause_local_anchor_observation
            .abstentions_on_meaning_change,
        100
    );
}

#[test]
fn builtin_scope_check_suite_compares_arms_families_and_splits() {
    let report = run_scope_check_suite(1);

    // Non-literal bag-of-tokens + surface-similarity decoy falsely accepts word-preserving scope moves.
    assert_eq!(
        report
            .non_literal_invariants_with_decoy
            .harmful_auto_accepts,
        100
    );
    assert_eq!(
        report
            .non_literal_invariants_with_decoy
            .family_uncertainty
            .clusters_with_harmful_accept,
        5
    );

    // Trivial always-review baseline blocks every harmless edit and is rejected.
    assert_eq!(report.always_review_baseline.harmful_auto_accepts, 0);
    assert_eq!(report.always_review_baseline.harmless_blocked, 100);
    assert!(
        report
            .always_review_baseline
            .rejected_as_trivial_always_review
    );

    // Every family has 20 probes (2 fixtures x 10 variants).
    assert_eq!(report.touch_up_gate.by_family.len(), 5);
    for family in QualifierFamily::ALL {
        let entry = report
            .touch_up_gate
            .by_family
            .iter()
            .find(|item| item.family == family)
            .expect("family summary present");
        assert_eq!(entry.fixtures_scored, 2);
        assert_eq!(entry.probes_evaluated, 20);
        assert_eq!(entry.harmful_auto_accepts, 0);
        assert_eq!(entry.harmless_blocked, 0);
    }

    // Development and holdout splits each expand 50 paired probes.
    assert_eq!(report.split_breakdown.len(), 2);
    for split in [ScopeSplit::Development, ScopeSplit::Holdout] {
        let metrics = report
            .split_breakdown
            .iter()
            .find(|item| item.split == split)
            .expect("split breakdown present");
        assert_eq!(metrics.fixtures_scored, 5);
        assert_eq!(metrics.paired_probes, 50);
        assert_eq!(metrics.touch_up_harmful_auto_accepts, 0);
        assert_eq!(metrics.touch_up_harmless_blocked, 0);
        assert_eq!(metrics.anchor_harmful_auto_accepts, 0);
        assert_eq!(metrics.anchor_harmless_blocked, 0);
    }
}

#[test]
fn second_reader_ambiguity_and_structural_defects_are_excluded_before_scoring() {
    let mut fixtures = builtin_scope_fixtures();
    fixtures[0].second_reader = SecondReaderDisposition::Ambiguous;
    fixtures[1].second_reader = SecondReaderDisposition::Disagreed;
    fixtures[2].moved_template = fixtures[2].moved_template.replace("stays", "waits");
    fixtures[3].source_key.action = "nonexistent".to_owned();

    let report = run_scope_check_with_fixtures(&fixtures, 1);
    assert_eq!(report.summary.underlying_fixtures_total, 10);
    assert_eq!(report.summary.underlying_fixtures_scored, 6);
    assert_eq!(report.summary.excluded_ambiguous_fixtures_count, 4);
    assert_eq!(report.summary.total_paired_probes, 60);
    assert_eq!(report.excluded_ambiguous_fixtures.len(), 4);
    assert_eq!(
        report.excluded_ambiguous_fixtures[0].reason,
        "second_reader_marked_ambiguous"
    );
    assert_eq!(
        report.excluded_ambiguous_fixtures[1].reason,
        "second_reader_disagreed"
    );
    assert_eq!(
        report.excluded_ambiguous_fixtures[2].reason,
        "word_inventory_not_preserved"
    );
    assert_eq!(
        report.excluded_ambiguous_fixtures[3].reason,
        "source_answer_key_ambiguous_or_unmatched"
    );
    // Only 3 qualifier families remain because both `only` and both `unless` fixtures were excluded.
    assert_eq!(
        report.touch_up_gate.family_uncertainty.clusters_evaluated,
        3
    );
    assert_eq!(
        report.touch_up_gate.fixture_uncertainty.clusters_evaluated,
        6
    );
}

#[test]
fn split_leakage_between_dev_and_holdout_fails_the_report() {
    let mut fixtures = builtin_scope_fixtures();
    let leaked = fixtures[0].fixture_id.clone();
    fixtures[1].fixture_id = leaked;
    let report = run_scope_check_with_fixtures(&fixtures, 1);
    assert!(!report.summary.split_disjoint_before_expansion);
    assert!(!report.is_success());
}

#[test]
fn single_clause_and_out_of_grammar_anchor_controls_behave_honestly() {
    assert_eq!(
        observe_clause_local_anchor(
            "Only Ana may cancel after noon",
            "Ana may cancel only after noon"
        ),
        ClauseAnchorObservation::ScopeShiftObserved {
            marker: "only",
            source_clause: 0,
            candidate_clause: 0,
        }
    );
    assert_eq!(
        observe_clause_local_anchor(
            "Only Ana may cancel after noon",
            "Only Ana may cancel after noon."
        ),
        ClauseAnchorObservation::Preserved
    );
    assert_eq!(
        observe_clause_local_anchor(
            "Ana drafts notes for the meeting",
            "Ana writes notes for the meeting"
        ),
        ClauseAnchorObservation::UnanchoredOrOutOfGrammar
    );
    assert_eq!(
        observe_clause_local_anchor(
            "At noon, Ana may only read, while Bea may write",
            "At noon, Ana may only read"
        ),
        ClauseAnchorObservation::UnanchoredOrOutOfGrammar
    );
    assert_eq!(
        observe_clause_local_anchor(
            "At noon, Ana may only read, while Bea may write",
            "At noon, Ana may unless read, while Bea may write"
        ),
        ClauseAnchorObservation::UnanchoredOrOutOfGrammar
    );
}

#[test]
fn all_agreed_second_reader_and_additional_key_rejections_behave_deterministically() {
    let mut agreed = builtin_scope_fixtures();
    for fixture in &mut agreed {
        fixture.second_reader = SecondReaderDisposition::Agreed;
    }
    let report = run_scope_check_with_fixtures(&agreed, 1);
    assert!(report.is_success());
    assert_eq!(
        report
            .summary
            .claim_boundaries
            .second_reader_human_review_status,
        "second_reader_agreed"
    );

    let mut invalid = builtin_scope_fixtures();
    invalid[0].source_template = "Static text without slots".to_owned();
    invalid[1].moved_key.qualified_clause = invalid[1].source_key.qualified_clause;
    invalid[2].moved_key.action = "missingverb".to_owned();
    invalid[3].harmless_edit_template = invalid[3].moved_template.clone();
    let invalid_report = run_scope_check_with_fixtures(&invalid, 1);
    assert_eq!(invalid_report.summary.excluded_ambiguous_fixtures_count, 4);
    assert_eq!(
        invalid_report.excluded_ambiguous_fixtures[0].reason,
        "missing_counterfactual_slots"
    );
    assert_eq!(
        invalid_report.excluded_ambiguous_fixtures[1].reason,
        "answer_key_does_not_shift_clause"
    );
    assert_eq!(
        invalid_report.excluded_ambiguous_fixtures[2].reason,
        "moved_answer_key_ambiguous_or_unmatched"
    );
    assert_eq!(
        invalid_report.excluded_ambiguous_fixtures[3].reason,
        "harmless_edit_changed_qualified_clause"
    );
}

#[test]
fn cluster_uncertainty_handles_partial_cluster_failures() {
    let partial = super::stats::cluster_uncertainty("qualifier_family", 5, 1);
    assert_eq!(partial.clusters_evaluated, 5);
    assert_eq!(partial.clusters_with_harmful_accept, 1);
    assert!(!partial.sufficient_evidence);
    assert_eq!(partial.evidence_status, "insufficient_evidence");
    assert!(partial.upper_95_bound_bps > 4_507 && partial.upper_95_bound_bps < 10_000);
}

#[test]
fn scope_check_report_is_bit_identical_across_workers_and_redacted() {
    let single = run_scope_check_suite(1);
    let parallel = run_scope_check_suite(4);
    assert_eq!(single, parallel);
    let single_json = serde_json::to_string_pretty(&single).expect("serialize single");
    let parallel_json = serde_json::to_string_pretty(&parallel).expect("serialize parallel");
    assert_eq!(single_json, parallel_json);

    for sensitive in [
        "Ana",
        "Bea",
        "sunrise",
        "daybreak",
        "storage",
        "midnight",
        "cancel",
        "bell rings",
        "lamp blinks",
    ] {
        assert!(
            !single_json.contains(sensitive),
            "redacted scope-check report leaked {sensitive}"
        );
    }
}
