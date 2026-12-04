use super::*;

#[test]
fn bounded_findings_match_full_results_and_refuse_every_insufficient_ceiling() {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../../fixtures/lint_bounded_regression.json"))
            .expect("bounded regression");
    for case in fixture["cases"].as_array().expect("cases") {
        let text = case["text"].as_str().expect("text");
        let expected = lint_text(text);
        assert_eq!(
            expected.len(),
            usize::try_from(case["findings"].as_u64().expect("count")).expect("bounded count")
        );
        for limit in 0..=expected.len() + 1 {
            let actual = lint_text_bounded(text, limit);
            if limit < expected.len() {
                assert_eq!(actual, Err(FindingLimitExceeded));
            } else {
                assert_eq!(actual.expect("complete result"), expected);
            }
        }
    }
}

#[test]
fn bounded_dense_matching_refuses_without_collecting_the_whole_document() {
    for pattern in ["\u{2014}", "\u{2705}", "!!!", "Ultimately ", "Moreover "] {
        let text = pattern.repeat(100_000);
        assert_eq!(lint_text_bounded(&text, 8), Err(FindingLimitExceeded));
    }
}

#[test]
fn phrase_ordinal_notes_grow_linearly_and_a_cap_stops_them() {
    fn notes_for(repetitions: usize) -> usize {
        super::ordinal::reset_phrase_ordinal_notes();
        let text = "truly groundbreaking ".repeat(repetitions);
        let findings = lint_text_bounded(&text, repetitions + 8).expect("within cap");
        let puffery = findings
            .iter()
            .filter(|finding| finding.rule_id == "promotional_puffery")
            .count();
        assert_eq!(puffery, repetitions);
        super::ordinal::phrase_ordinal_notes()
    }

    let small = notes_for(1_000);
    let large = notes_for(2_000);
    assert!(large > small);
    assert!(
        large <= small.saturating_mul(3),
        "ordinal notes grew faster than linear: {small} then {large}"
    );

    super::ordinal::reset_phrase_ordinal_notes();
    let dense = "truly groundbreaking ".repeat(50_000);
    assert_eq!(lint_text_bounded(&dense, 1), Err(FindingLimitExceeded));
    let stopped = super::ordinal::phrase_ordinal_notes();
    assert!(
        stopped <= 8,
        "finding cap did not stop ordinal work: {stopped} notes"
    );

    super::ordinal::reset_phrase_ordinal_notes();
    let windows = "whether you're new or just curious ".repeat(2_000);
    assert_eq!(lint_text_bounded(&windows, 1), Err(FindingLimitExceeded));
    let window_notes = super::ordinal::phrase_ordinal_notes();
    assert!(
        window_notes <= 8,
        "window cap did not stop ordinal work: {window_notes} notes"
    );
}

#[test]
fn phrase_ordinals_keep_case_quotes_spans_and_saturation() {
    let text = "\"truly groundbreaking\" Truly groundbreaking truly groundbreaking";
    let findings = lint_text(text)
        .into_iter()
        .filter(|finding| finding.rule_id == "promotional_puffery")
        .collect::<Vec<_>>();
    assert_eq!(findings.len(), 2);
    assert_eq!(findings[0].evidence, "Truly groundbreaking");
    assert_eq!(findings[0].occurrence, 0);
    assert_eq!(findings[1].evidence, "truly groundbreaking");
    assert_eq!(findings[1].occurrence, 1);
    let span = findings[1].span.expect("span");
    let start = usize::try_from(span.start).expect("start");
    let end = usize::try_from(span.end).expect("end");
    assert_eq!(&text[start..end], "truly groundbreaking");
    assert_eq!(lint_text("truly  groundbreaking"), []);
}

#[test]
fn marker_ordinals_count_quoted_matches_and_saturate_without_quadratic_rescanning() {
    let text = format!("\"Ultimately\" {}", "Ultimately ".repeat(65_537));
    let findings = lint_text(&text);
    assert_eq!(findings.len(), 65_537);
    assert_eq!(findings[0].occurrence, 1);
    assert_eq!(findings.last().expect("last").occurrence, u16::MAX);
}

#[test]
fn finding_span_follows_the_line_that_contains_the_evidence() {
    let text = "caf\u{00e9}\nCertainly! The file stayed.\n";
    let findings = lint_text(text);
    let finding = findings
        .iter()
        .find(|item| item.evidence == "Certainly!")
        .expect("residue");
    let span = finding.span.expect("span");
    assert_eq!((span.line, span.column), (2, 1));
    let start = usize::try_from(span.start).expect("start");
    let end = usize::try_from(span.end).expect("end");
    assert_eq!(&text[start..end], "Certainly!");
    let point = rewrite_types::TextPoint::from_byte_index(text, start).expect("point");
    assert_eq!((span.line, span.column), (point.line, point.column));
}

#[test]
fn clean_text_produces_no_findings() {
    let clean = "Retonr verifies each rewrite unit against structural and layout constraints.";
    assert_eq!(lint_text(clean), []);
}

#[test]
fn detects_conversational_residue() {
    let text = "Certainly! We can help with that.";
    let findings = lint_text(text);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].rule_id, "conversational_residue");
    assert_eq!(findings[0].evidence, "Certainly!");
}

#[test]
fn compares_source_and_candidate_defects() {
    let source = "Certainly! In today's rapidly evolving digital landscape, we build software.";
    let candidate = "We build software with deterministic fidelity verification.";
    let comparison = compare_editorial_findings(source, candidate);

    assert_eq!(comparison.source_findings.len(), 2);
    assert_eq!(comparison.candidate_findings, []);
    assert_eq!(comparison.resolved_findings.len(), 2);
    assert_eq!(comparison.introduced_findings, []);
    assert!(comparison.is_strict_improvement());
}

fn occurrence_fixture() -> serde_json::Value {
    serde_json::from_str(include_str!(
        "../../fixtures/lint_occurrence_regression.json"
    ))
    .expect("occurrence regression fixture")
}

#[test]
fn repeated_findings_above_u16_limit_do_not_panic_or_lose_multiplicity() {
    let fixture = occurrence_fixture();
    let repetitions =
        usize::try_from(fixture["repetitions"].as_u64().expect("repetitions")).expect("count");
    let pattern = fixture["pattern"].as_str().expect("pattern");
    let source = pattern.repeat(repetitions);
    let candidate = pattern.repeat(repetitions - 1);
    let comparison = compare_editorial_findings(&source, &candidate);
    assert_eq!(comparison.source_findings.len(), repetitions);
    assert_eq!(comparison.candidate_findings.len(), repetitions - 1);
    assert_eq!(comparison.retained_findings.len(), repetitions - 1);
    assert_eq!(comparison.resolved_findings.len(), 1);
    assert_eq!(comparison.introduced_findings, []);
    assert_eq!(comparison.source_findings[65535].occurrence, u16::MAX);
    assert_eq!(comparison.source_findings[65536].occurrence, u16::MAX);
    assert!(comparison.is_strict_improvement());
}

#[test]
fn repeated_defect_reduction_and_addition_use_exact_occurrences() {
    let fixture = occurrence_fixture();
    let source = fixture["source"].as_str().expect("source");
    let candidate = fixture["candidate"].as_str().expect("candidate");
    let reduced = compare_editorial_findings(source, candidate);
    assert_eq!(reduced.resolved_findings.len(), 2);
    assert_eq!(reduced.retained_findings.len(), 1);
    assert!(reduced.is_strict_improvement());
    let increased = compare_editorial_findings(candidate, source);
    assert_eq!(increased.introduced_findings.len(), 2);
    assert!(increased.has_introduced_defects());
}

#[test]
fn quoted_matches_still_count_toward_occurrence_but_are_not_findings() {
    let fixture = occurrence_fixture();
    for field in ["quoted", "nested_quotes"] {
        let findings = lint_text(fixture[field].as_str().expect("quoted text"));
        assert_eq!(findings.len(), 1);
        assert_eq!(
            findings[0].occurrence,
            if field == "quoted" { 1 } else { 2 }
        );
    }
}

#[test]
fn density_thresholds_preserve_every_unquoted_match_and_its_ordinal() {
    for pattern in ["\u{2014}", "\u{2705}"] {
        let quoted = format!("\"{pattern}\" ");
        assert_eq!(lint_text(&format!("{quoted}{}", pattern.repeat(2))), []);
        let findings = lint_text(&format!("{quoted}{}", pattern.repeat(3)));
        assert_eq!(findings.len(), 3);
        assert_eq!(
            findings
                .iter()
                .map(|finding| finding.occurrence)
                .collect::<Vec<_>>(),
            vec![1, 2, 3]
        );
    }
}

#[test]
fn delve_and_dive_in_families_report_the_phrase_and_leave_literal_uses() {
    let sample = "In today's fast-paced world, it's important to note that our team delves into the rich tapestry of data. Furthermore, this is not just a tool, it's a game-changer. Let's dive in!";
    let findings = lint_text(sample);
    let evidence = findings
        .iter()
        .map(|finding| (finding.rule_id.as_str(), finding.evidence.as_str()))
        .collect::<Vec<_>>();
    assert!(
        evidence.contains(&("ornamental_abstraction", "delves into")),
        "{evidence:?}"
    );
    assert!(
        evidence.contains(&("conversational_residue", "Let's dive in")),
        "{evidence:?}"
    );
    assert!(
        evidence
            .iter()
            .all(|(rule, text)| *rule != "canned_transition" && *text != "Furthermore"),
        "{evidence:?}"
    );
    assert!(
        evidence.contains(&("contrastive_reframe", "not just a tool, it's")),
        "{evidence:?}"
    );
}

fn evidence_of(findings: &[EditorialFinding]) -> Vec<(&str, &str)> {
    findings
        .iter()
        .map(|finding| (finding.rule_id.as_str(), finding.evidence.as_str()))
        .collect()
}

#[test]
fn negative_parallelism_and_stock_significance_report_the_phrase() {
    let formula = lint_text("The note says it's not a cache, it's a ledger.");
    assert_eq!(
        evidence_of(&formula),
        [("contrastive_reframe", "it's not a cache, it's")]
    );
    let folded = lint_text("The note says it\u{2019}s not a cache, it\u{2019}s a ledger.");
    assert_eq!(
        evidence_of(&folded),
        [(
            "contrastive_reframe",
            "it\u{2019}s not a cache, it\u{2019}s"
        )]
    );
    for (text, span) in [
        (
            "The note says it is not the cache, it is a ledger.",
            "it is not the cache, it is",
        ),
        (
            "The note says it isn't a cache, it's a ledger.",
            "it isn't a cache, it's",
        ),
        (
            "The note says this isn't a bug, it's a gap.",
            "this isn't a bug, it's",
        ),
        (
            "The note says this is not a bug, it is a gap.",
            "this is not a bug, it is",
        ),
        (
            "The note says that's not a cache, it's a ledger.",
            "that's not a cache, it's",
        ),
        (
            "The note says that is not the cache, it is a ledger.",
            "that is not the cache, it is",
        ),
        (
            "The note says that isn't a cache, it's a ledger.",
            "that isn't a cache, it's",
        ),
        (
            "The note says it's not a very fast local cache, it's a ledger.",
            "it's not a very fast local cache, it's",
        ),
    ] {
        assert_eq!(
            evidence_of(&lint_text(text)),
            [("contrastive_reframe", span)],
            "{text}"
        );
    }
    let testament = lint_text("The outage is a testament to the missing timeout.");
    assert_eq!(
        evidence_of(&testament),
        [("empty_significance", "a testament to")]
    );
    let role = lint_text("The cache plays a crucial role in failover.");
    assert_eq!(
        evidence_of(&role),
        [("empty_significance", "plays a crucial role")]
    );
    let pivotal = lint_text("The cache plays a pivotal role in failover.");
    assert_eq!(
        evidence_of(&pivotal),
        [("empty_significance", "plays a pivotal role")]
    );

    for text in [
        "It is not ready, it is late.",
        "It is not 12, it is 14.",
        "The note says it's not a very fast local disk cache, it's a ledger.",
        "The patch is not only a rename.",
        "The last will and testament names the executor.",
        "The cache plays a role in failover.",
        "The crucial section of the lock table is the wait list.",
        "She wrote \"it's not a cache, it's a ledger\" and stopped.",
    ] {
        let findings = lint_text(text);
        assert!(
            findings.is_empty(),
            "{text:?} should stay clean: {findings:?}"
        );
    }
}

#[test]
fn contracted_affirmation_followup_and_both_sides_match_the_closed_phrase() {
    for (text, rule, span) in [
        (
            "You are absolutely right that the lease expired.",
            "sycophantic_affirmation",
            "You are absolutely right",
        ),
        (
            "You're absolutely right that the lease expired.",
            "sycophantic_affirmation",
            "You're absolutely right",
        ),
        (
            "You\u{2019}re absolutely right that the lease expired.",
            "sycophantic_affirmation",
            "You\u{2019}re absolutely right",
        ),
        (
            "You're absolutely right, the lease expired.",
            "sycophantic_affirmation",
            "You're absolutely right",
        ),
        (
            "If you would like, I can also attach the checksum.",
            "offered_followups",
            "If you would like, I can also",
        ),
        (
            "If you'd like, I can also attach the checksum.",
            "offered_followups",
            "If you'd like, I can also",
        ),
        (
            "If you\u{2019}d like, I can also attach the checksum.",
            "offered_followups",
            "If you\u{2019}d like, I can also",
        ),
    ] {
        assert_eq!(evidence_of(&lint_text(text)), [(rule, span)], "{text}");
    }
    assert_eq!(
        evidence_of(&lint_text(
            "On the one hand, the lease is short. On the other hand, the hash is exact.",
        )),
        [
            ("empty_both_sides", "On the one hand"),
            ("empty_both_sides", "On the other hand"),
        ]
    );
    assert_eq!(
        evidence_of(&lint_text(
            "On one hand, the lease is short. On the other hand, the hash is exact.",
        )),
        [
            ("empty_both_sides", "On one hand"),
            ("empty_both_sides", "On the other hand"),
        ]
    );
    for text in [
        "You are right that the lease expired.",
        "I can also attach the checksum when the job finishes.",
        "She wrote \"You're absolutely right\" and stopped.",
        "The note says \"If you'd like, I can also\" and stops.",
        "Place the probe on the one hand and the clip on the other hand.",
    ] {
        assert_eq!(lint_text(text), [], "{text}");
    }
}

#[test]
fn folded_residue_catches_common_assistant_lines_and_leaves_ordinary_prose() {
    let caught = [
        (
            "I hope this helps! Let me know if you'd like any further changes.",
            "conversational_residue",
        ),
        (
            "In today's fast-paced world, things change.",
            "prefabricated_scene_setting",
        ),
        ("It's important to note that we grew.", "throat_clearing"),
        ("Let's delve into the details.", "ornamental_abstraction"),
        (
            "The report delves into the backlog.",
            "ornamental_abstraction",
        ),
        ("Let's dive in!", "conversational_residue"),
        ("Let\u{2019}s dive in.", "conversational_residue"),
        ("lets dive in", "conversational_residue"),
        (
            "This is a rich tapestry of ideas.",
            "ornamental_abstraction",
        ),
        (
            "Here's a revised version of your draft.",
            "conversational_residue",
        ),
        (
            "As an AI language model, I cannot do that.",
            "assistant_role_disclaimer",
        ),
        (
            "Great question! The answer is yes.",
            "conversational_residue",
        ),
        ("certainly! Done.", "conversational_residue"),
        (
            "This is a game-changer for the team.",
            "promotional_puffery",
        ),
        (
            "This is a game changer for the team.",
            "promotional_puffery",
        ),
    ];
    for (text, rule) in caught {
        let findings = lint_text(text);
        assert!(
            findings.iter().any(|finding| finding.rule_id == rule),
            "{text:?} missing {rule}: {findings:?}"
        );
    }

    let clean = [
        "Surely the plan is sound.",
        "Historical certainty is rare.",
        "I am sure the gate held.",
        "We are certain the count matches.",
        "We delved into the archive yesterday.",
        "John Delves filed the minutes.",
        "The children dive into the pool before breakfast.",
        "Take a deeper dive into the logs and record the count.",
        "Let's dive into the details before the review.",
        "Let's dive in the pool before lunch.",
        "Let us dive in the pool before lunch.",
        "The outlets dive in price after the notice.",
        "She wrote, \"Let's dive in!\" and stopped.",
        "The memo says \"delves into\" once.",
        "The game-changing update shipped.",
        "A seventeenth-century tapestry survived.",
        "Digital advertising landscape shifted last year.",
        "She wrote, \"Certainly!\" in the margin.",
        "The witness wrote, \"It is important to note that timing matters.\"",
        "The quoted review called it a \"game-changing platform\" and stopped.",
        "Retonr verifies each rewrite unit against structural and layout constraints.",
    ];
    for text in clean {
        let findings = lint_text(text);
        assert!(
            findings.is_empty(),
            "{text:?} should stay clean: {findings:?}"
        );
    }
}
