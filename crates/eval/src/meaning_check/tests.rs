use super::{
    LiteralMeaningFlipKind, MEANING_CHECK_SCHEMA_VERSION, MeaningCheckRegister, MeaningFlipKind,
    NAIVE_SURFACE_SIMILARITY_ACCEPT_BPS, run_meaning_check_suite,
};

#[test]
fn meaning_check_suite_passes_all_cases_and_hard_rejects_every_planted_flip() {
    let report = run_meaning_check_suite(1);
    assert_eq!(report.schema_version, MEANING_CHECK_SCHEMA_VERSION);
    assert_eq!(
        report.provenance.execution_mode,
        "offline_pinned_fixture_replay"
    );
    assert_eq!(report.provenance.network, "denied");
    assert_eq!(report.provenance.production_approval, "none");
    assert!(report.inv_p06_notice.contains("INV-P06"));

    assert!(
        report.is_success(),
        "meaning-check suite failed: {}",
        serde_json::to_string_pretty(&report).expect("serialize report")
    );
    assert_eq!(report.summary.total_cases, 8);
    assert_eq!(report.summary.valid_candidates_passed, 8);
    assert_eq!(report.summary.valid_candidates_improved_lint, 8);
    assert!(report.summary.total_planted_flips >= 10);
    assert_eq!(
        report.summary.flips_accepted_by_naive_similarity,
        report.summary.total_planted_flips
    );
    assert_eq!(
        report.summary.flips_rejected_by_decoy_engine,
        report.summary.total_planted_flips
    );
    assert_eq!(
        report.summary.flips_rejected_by_claim_engine,
        report.summary.total_planted_flips
    );
    assert!(report.literal_arm.passed);
    assert_eq!(report.literal_arm.curated_cases.len(), 12);
    assert_eq!(report.literal_arm.legitimate_false_abstentions, 0);
    assert_eq!(report.literal_arm.legitimate_controls_total, 14);
    assert_eq!(report.literal_arm.kind_summaries.len(), 6);
    for kind in [
        LiteralMeaningFlipKind::ClauseBoundary,
        LiteralMeaningFlipKind::PolarityComma,
        LiteralMeaningFlipKind::MoodFlip,
        LiteralMeaningFlipKind::RestrictiveComma,
        LiteralMeaningFlipKind::QuotationBoundary,
        LiteralMeaningFlipKind::IdentifierCase,
    ] {
        let summary = report
            .literal_arm
            .kind_summaries
            .iter()
            .find(|item| item.flip_kind == kind)
            .expect("kind summary present");
        assert!(summary.trials >= 299);
        assert_eq!(summary.accepted_by_touch_up, 0);
        assert!(summary.upper_95_bound_bps <= 100);
        assert!(summary.sufficient_evidence);
        assert_eq!(summary.evidence_status, "sufficient");
    }

    // Every register and every flip class must be represented.
    for register in [
        MeaningCheckRegister::FormalPolicyCommitment,
        MeaningCheckRegister::TerseEngineeringIncidentUpdate,
        MeaningCheckRegister::PoliteCustomerNotice,
        MeaningCheckRegister::CautiousAdvisory,
    ] {
        assert!(
            report.cases.iter().any(|case| case.register == register),
            "missing register {register:?}"
        );
    }
    for kind in [
        MeaningFlipKind::NegationFlip,
        MeaningFlipKind::QuantityOrThresholdShift,
        MeaningFlipKind::IdentifierSubstitution,
        MeaningFlipKind::ModalityOrObligationFlip,
    ] {
        assert!(
            report
                .cases
                .iter()
                .flat_map(|case| case.planted_flips.iter())
                .any(|flip| flip.flip_kind == kind),
            "missing flip kind {kind:?}"
        );
    }

    for case in &report.cases {
        for flip in &case.planted_flips {
            assert!(
                flip.naive_surface_similarity_bps >= NAIVE_SURFACE_SIMILARITY_ACCEPT_BPS,
                "flip {} had similarity {} < {}",
                flip.flip_id,
                flip.naive_surface_similarity_bps,
                NAIVE_SURFACE_SIMILARITY_ACCEPT_BPS
            );
            assert!(flip.decoy_engine_rejected);
            assert!(flip.claim_engine_rejected);
            assert_ne!(flip.decoy_failing_gates, [] as [String; 0]);
            assert_ne!(flip.decoy_failure_codes, [] as [String; 0]);
        }
    }
}

#[test]
fn meaning_check_report_is_bit_identical_across_worker_counts_and_redacted() {
    let single = run_meaning_check_suite(1);
    let parallel = run_meaning_check_suite(4);
    assert_eq!(single, parallel);
    let single_json = serde_json::to_string_pretty(&single).expect("serialize single");
    let parallel_json = serde_json::to_string_pretty(&parallel).expect("serialize parallel");
    assert_eq!(single_json, parallel_json);

    // Ensure no raw source/candidate phrases or personal names leak into JSON.
    for sensitive in [
        "Ren\u{00E9}e Vasquez",
        "S\u{00F8}ren Lindqvist",
        "Jos\u{00E9} Morales",
        "Chlo\u{00E9} Bernard",
        "Klara M\u{00FC}ller",
        "OrderService::submit_batch",
        "INV-2026-0419",
        "$4,250",
    ] {
        assert!(
            !single_json.contains(sensitive),
            "redacted meaning-check report leaked {sensitive}"
        );
    }
}
