use std::path::PathBuf;

use super::{evaluate_corpus_against_linter, lint_text};
use crate::editorial_corpus::parse_editorial_corpus;

#[test]
fn linter_passes_all_cases_in_editorial_quality_corpus() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/editorial_quality_v1.json");
    let content = std::fs::read_to_string(&path).expect("read editorial quality fixture");
    let corpus = parse_editorial_corpus(&content).expect("parse editorial quality corpus");
    let report = evaluate_corpus_against_linter(&corpus);
    assert_eq!(report.total_cases, 20);
    assert_eq!(report.passed_cases, 20);
    assert_eq!(report.failed_cases, 0);
    assert_eq!(report.failures, []);
}

#[test]
fn linter_passes_all_cases_in_editorial_slop_corpus() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/editorial_slop_v1.json");
    let content = std::fs::read_to_string(&path).expect("read editorial slop fixture");
    let corpus = parse_editorial_corpus(&content).expect("parse editorial slop corpus");
    let report = evaluate_corpus_against_linter(&corpus);

    assert_eq!(report.total_cases, 24);
    assert_eq!(report.passed_cases, 24);
    assert_eq!(report.failed_cases, 0);
    assert_eq!(report.failures, []);
}

#[test]
fn model_impression_and_assistant_residue_corpora_pass() {
    for (name, cases) in [
        ("editorial_model_impressions_v1.json", 16),
        ("editorial_assistant_residue_v1.json", 20),
    ] {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures")
            .join(name);
        let content = std::fs::read_to_string(&path).expect("read corpus");
        let corpus = parse_editorial_corpus(&content).expect("parse corpus");
        let report = evaluate_corpus_against_linter(&corpus);
        assert_eq!(report.total_cases, cases, "{name}");
        assert_eq!(report.failures, [], "{name}");
        assert_eq!(report.passed_cases, cases, "{name}");
        for case in &corpus.cases {
            if case.kind == crate::editorial_corpus::EditorialCaseKind::CleanControl {
                assert_eq!(lint_text(&case.source), [], "{}", case.id);
            }
        }
    }
}

#[test]
fn prose_corpus_scores_closed_phrases_and_leaves_structural_families_quiet() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/editorial_prose_v1.json");
    let content = std::fs::read_to_string(&path).expect("read corpus");
    let corpus = parse_editorial_corpus(&content).expect("parse corpus");
    assert_eq!(corpus.cases.len(), 40);
    let mut actual = Vec::new();
    for case in &corpus.cases {
        for finding in lint_text(&case.source) {
            actual.push((
                case.id.clone(),
                finding.rule_id.clone(),
                finding.evidence.clone(),
            ));
        }
        if case.kind == crate::editorial_corpus::EditorialCaseKind::CleanControl {
            assert_eq!(lint_text(&case.source), [], "{}", case.id);
        }
    }
    let expect = [
        "finding-circumlocution-padding circumlocution_padding due to the fact that",
        "finding-circumlocution-padding circumlocution_padding at this point in time",
        "finding-hedge-stack hedge_stack may possibly suggest",
        "finding-disclaimer-pileup disclaimer_pileup This list is not exhaustive.",
        "finding-disclaimer-pileup disclaimer_pileup Results may vary by environment.",
        "finding-disclaimer-pileup disclaimer_pileup Your situation may differ.",
        "finding-anaphoric-opener-repetition anaphoric_opener_repetition This means",
        "finding-anaphoric-opener-repetition anaphoric_opener_repetition This ensures",
        "finding-anaphoric-opener-repetition anaphoric_opener_repetition This allows",
        "finding-vacuous-definitional-opener vacuous_definitional_opener is a term used to describe",
        "finding-roadmap-meta-signposting roadmap_meta_signposting In this section we will explore",
        "finding-bullet-label-tautology bullet_label_tautology Scalability: the system is scalable.",
        "finding-bullet-label-tautology bullet_label_tautology Reliability: the system is reliable.",
        "finding-bullet-label-tautology bullet_label_tautology Security: the system is secure.",
        "finding-unsourced-quantified-claim vague_attribution Studies show",
        "finding-false-consensus-marker false_consensus_marker Everyone knows that",
    ];
    let actual: Vec<String> = actual
        .iter()
        .map(|(id, rule, evidence)| format!("{id} {rule} {evidence}"))
        .collect();
    assert_eq!(actual, expect);
}

#[test]
fn clean_text_produces_no_findings() {
    let text = "The compiler verifies memory safety and reports typed errors.";
    let findings = lint_text(text);
    assert_eq!(findings, []);
}
