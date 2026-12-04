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
fn prose_corpus_stays_ahead_of_the_catalog_except_one_shipped_phrase() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/editorial_prose_v1.json");
    let content = std::fs::read_to_string(&path).expect("read corpus");
    let corpus = parse_editorial_corpus(&content).expect("parse corpus");
    let mut actual = Vec::new();
    for case in &corpus.cases {
        for finding in lint_text(&case.source) {
            actual.push((
                case.id.clone(),
                finding.rule_id.clone(),
                finding.evidence.clone(),
            ));
        }
    }
    assert_eq!(
        actual,
        [(
            "finding-unsourced-quantified-claim".to_owned(),
            "vague_attribution".to_owned(),
            "Studies show".to_owned(),
        )]
    );
}

#[test]
fn clean_text_produces_no_findings() {
    let text = "The compiler verifies memory safety and reports typed errors.";
    let findings = lint_text(text);
    assert_eq!(findings, []);
}
