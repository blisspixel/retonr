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

#[test]
fn literal_check_abstaining_reference_revisions_locate_all_word_changes() {
    let corpora = [
        "editorial_quality_v1.json",
        "editorial_slop_v1.json",
        "editorial_prose_v1.json",
        "editorial_model_impressions_v1.json",
        "editorial_assistant_residue_v1.json",
    ];
    let mut reference_count = 0_usize;
    let mut abstained_semantic = 0_usize;
    let mut protected_changed = 0_usize;
    let mut rewritten = 0_usize;
    let mut located_changes = 0_usize;

    for name in corpora {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures")
            .join(name);
        let content = std::fs::read_to_string(&path).expect("read corpus");
        let corpus = parse_editorial_corpus(&content).expect("parse corpus");
        for case in &corpus.cases {
            if let Some(reference) = case.reference_revision.as_deref() {
                reference_count += 1;
                match replay_literal_abstention(case, reference) {
                    ReplayResult::SemanticAbstained(located) => {
                        abstained_semantic += 1;
                        located_changes += located;
                    }
                    ReplayResult::ProtectedChanged => protected_changed += 1,
                    ReplayResult::Rewritten => rewritten += 1,
                }
            }
        }
    }
    assert_eq!(reference_count, 59);
    assert_eq!(rewritten, 2);
    assert_eq!(protected_changed, 17);
    assert_eq!(abstained_semantic, 40);
    assert_eq!(located_changes, 90);
}

enum ReplayResult {
    SemanticAbstained(usize),
    ProtectedChanged,
    Rewritten,
}

fn replay_literal_abstention(
    case: &crate::editorial_corpus::EditorialCase,
    reference: &str,
) -> ReplayResult {
    use rewrite_engine::{
        CancellationToken, LiteralSemanticEvaluator, ProvidedCandidateGenerator, RewriteEngine,
        StructureAssessment, StructureValidator,
    };
    use rewrite_types::{
        Atomicity, Digest, DocumentId, DocumentIr, GateEvidenceDetails, MediaType, ReasonCode,
        RewriteMode, RewriteOptions, RewriteStatus, RewriteUnit, RewriteUnitId, SourceSpan,
        StructuralFingerprint,
    };

    struct NewlineStructure;
    impl StructureValidator for NewlineStructure {
        fn validate(&self, unit: &RewriteUnit, candidate: &str) -> StructureAssessment {
            if unit.text.matches('\n').count() == candidate.matches('\n').count() {
                StructureAssessment::Preserved
            } else {
                StructureAssessment::Changed
            }
        }
    }

    let digest = Digest::sha256(case.source.as_bytes());
    let doc_id = DocumentId::from_digest(&digest);
    let document = DocumentIr::new(
        digest.clone(),
        MediaType::PlainText,
        vec![RewriteUnit {
            id: RewriteUnitId::new(&doc_id, 0),
            source_span: SourceSpan::new(0, case.source.len()).expect("span"),
            text: case.source.clone(),
        }],
        StructuralFingerprint {
            kind: "plain_text_v1".to_owned(),
            digest,
        },
    )
    .expect("valid document");
    let generator = ProvidedCandidateGenerator::new(vec![reference.to_owned()]);
    let engine = RewriteEngine::new(&generator, &LiteralSemanticEvaluator, &NewlineStructure);
    let options = RewriteOptions {
        mode: RewriteMode::Literal,
        atomicity: Atomicity::Document,
        protected_terms: case.protected_terms.clone(),
        ..RewriteOptions::default()
    };
    let outcome = engine
        .run(&document, &options, &CancellationToken::new())
        .expect("engine runs");
    match (outcome.status, outcome.reason) {
        (RewriteStatus::Rewritten, None) => return ReplayResult::Rewritten,
        (RewriteStatus::Abstained, Some(ReasonCode::ProtectedValueChanged)) => {
            return ReplayResult::ProtectedChanged;
        }
        (RewriteStatus::Abstained, Some(ReasonCode::SemanticUncertain)) => {}
        other => panic!("unexpected verdict for {}: {other:?}", case.id),
    }
    let mut case_failures = Vec::new();
    for assessment in &outcome.assessments {
        for gate in &assessment.gates {
            if gate.gate_id == "semantic_fidelity" {
                for ev in &gate.evidence {
                    if let Some(GateEvidenceDetails::SpanFailures {
                        failures,
                        alignment_truncated,
                        ..
                    }) = &ev.details
                    {
                        assert!(!*alignment_truncated, "{}", case.id);
                        case_failures.extend(failures.iter().cloned());
                    }
                }
            }
        }
    }
    assert!(
        !case_failures.is_empty(),
        "missing word_changed spans for {}",
        case.id
    );
    for failure in &case_failures {
        assert_eq!(failure.kind, "word_changed", "{}", case.id);
        if let Some(pt) = failure.source {
            assert!(pt.line >= 1 && pt.column >= 1);
        }
        if let Some(pt) = failure.candidate {
            assert!(pt.line >= 1 && pt.column >= 1);
        }
    }
    ReplayResult::SemanticAbstained(case_failures.len())
}

#[test]
fn lint_fix_dry_run_over_120_editorial_cases_is_deterministic_and_preserves_fidelity() {
    let corpora = [
        "editorial_quality_v1.json",
        "editorial_slop_v1.json",
        "editorial_prose_v1.json",
        "editorial_model_impressions_v1.json",
        "editorial_assistant_residue_v1.json",
    ];
    let mut total_cases = 0_usize;
    let mut applied_total = 0_usize;
    let mut reverted_total = 0_usize;
    let mut exact_ref_matches = 0_usize;

    for name in corpora {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures")
            .join(name);
        let content = std::fs::read_to_string(&path).expect("read corpus");
        let corpus = parse_editorial_corpus(&content).expect("parse corpus");
        for case in &corpus.cases {
            total_cases += 1;
            let first = rewrite_engine::lint::lint_fix_dry_run(
                &case.source,
                rewrite_engine::lint::MAX_DRY_RUN_PASSES,
            )
            .expect("first dry run");
            let second = rewrite_engine::lint::lint_fix_dry_run(
                &case.source,
                rewrite_engine::lint::MAX_DRY_RUN_PASSES,
            )
            .expect("second dry run");
            assert_eq!(first, second, "non-deterministic dry run on {}", case.id);
            applied_total += first.applied_count;
            reverted_total += first.reverted_count;
            if let Some(reference) = case.reference_revision.as_deref()
                && normalize_words(&first.candidate) == normalize_words(reference)
            {
                exact_ref_matches += 1;
            }
        }
    }
    assert_eq!(total_cases, 120);
    assert!(applied_total >= 15, "applied_total={applied_total}");
    assert_eq!(reverted_total, 0, "reverted_total={reverted_total}");
    assert!(
        exact_ref_matches >= 7,
        "expected >= 7 reference word matches, got {exact_ref_matches}"
    );
}

fn normalize_words(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        })
        .filter(|w| !w.is_empty())
        .collect()
}
