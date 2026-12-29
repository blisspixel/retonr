//! Deterministic offline execution for the Issue #195 redundant-explanation
//! editorial review harness.

use rewrite_engine::{
    CancellationToken, LiteralSemanticEvaluator, ProvidedCandidateGenerator, RewriteEngine,
    StructureAssessment, StructureValidator,
};
use rewrite_types::{
    Atomicity, Digest, DocumentId, DocumentIr, MediaType, RewriteMode, RewriteOptions,
    RewriteStatus, RewriteUnit, RewriteUnitId, SourceSpan, StructuralFingerprint,
};

use super::fixtures::{RedundantExplanationPassage, builtin_redundant_explanation_passages};
use super::observer::observe_redundant_explanations;
use super::{
    CaseClassMetrics, PassageCaseKind, ProvisionalLinkedObservation, REDUNDANT_EXPLANATION_NOTICE,
    REDUNDANT_EXPLANATION_SCHEMA_VERSION, RedundantExplanationClaimBoundaries,
    RedundantExplanationProvenance, RedundantExplanationReport, RedundantExplanationSummary,
    Register, RegisterArmMetrics, ReviewArmReport, ReviewOption,
};
use crate::{MAX_EVALUATION_WORKER_CAP, lint_text};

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

#[derive(Clone, Copy)]
struct PassageOutcome {
    register: Register,
    case_kind: PassageCaseKind,
    current_lint_findings: usize,
    provisional_findings: usize,
    provisional_unsupported: usize,
    authority_violation: bool,
    structure_violation: bool,
}

/// Runs the built-in 24-passage Issue #195 redundant-explanation evaluation
/// suite across up to `workers` bounded threads with bit-identical output order.
#[must_use]
pub fn run_redundant_explanation_check(workers: usize) -> RedundantExplanationReport {
    let passages = builtin_redundant_explanation_passages();
    run_redundant_explanation_with_passages(&passages, workers)
}

/// Runs the Issue #195 evaluation harness over caller-supplied passage records.
#[must_use]
pub fn run_redundant_explanation_with_passages(
    passages: &[RedundantExplanationPassage],
    workers: usize,
) -> RedundantExplanationReport {
    let provenance = build_provenance(passages);
    let worker_count = workers
        .clamp(1, MAX_EVALUATION_WORKER_CAP)
        .min(passages.len().max(1));
    let outcomes = evaluate_bounded(passages, worker_count);

    let unchanged_source = build_arm_report(
        "unchanged_source",
        "unchanged_source_baseline",
        &outcomes,
        |_| (0, 0),
    );
    let current_lint = build_arm_report(
        "current_exact_lint",
        "current_deterministic_lint",
        &outcomes,
        |o| (o.current_lint_findings, 0),
    );
    let provisional_linked_review = build_arm_report(
        "provisional_linked_review",
        "provisional_review_only",
        &outcomes,
        |o| (o.provisional_findings, o.provisional_unsupported),
    );
    let by_case_kind = build_case_class_breakdown(&outcomes);

    let positive_passages = outcomes
        .iter()
        .filter(|o| o.case_kind.expects_redundant_explanation_finding())
        .count();
    let negative_control_passages = outcomes.len().saturating_sub(positive_passages);
    let authority_violations = outcomes.iter().filter(|o| o.authority_violation).count();
    let structure_preservation_violations =
        outcomes.iter().filter(|o| o.structure_violation).count();

    let passed = positive_passages > 0
        && provisional_linked_review.genuinely_useful_findings == positive_passages
        && provisional_linked_review.missed_redundant_explanations == 0
        && provisional_linked_review.false_alarms == 0
        && provisional_linked_review.unsupported_evidence == 0
        && authority_violations == 0
        && structure_preservation_violations == 0;

    let summary = RedundantExplanationSummary {
        passed,
        passages_evaluated: outcomes.len(),
        positive_passages,
        negative_control_passages,
        authority_violations,
        structure_preservation_violations,
        claim_boundaries: RedundantExplanationClaimBoundaries {
            author_identity_excluded: true,
            authorship_or_detector_score_claimed: false,
            advisory_only_no_edit_authority: true,
            default_lint_and_structure_unchanged: true,
            human_adjudication_status: "pending_independent_human_review",
        },
    };

    RedundantExplanationReport {
        schema_version: REDUNDANT_EXPLANATION_SCHEMA_VERSION,
        notice: REDUNDANT_EXPLANATION_NOTICE,
        provenance,
        summary,
        unchanged_source,
        current_lint,
        provisional_linked_review,
        by_case_kind,
    }
}

fn evaluate_bounded(
    passages: &[RedundantExplanationPassage],
    worker_count: usize,
) -> Vec<PassageOutcome> {
    if worker_count <= 1 || passages.len() <= 1 {
        return passages.iter().map(evaluate_passage).collect();
    }
    let chunk_size = passages.len().div_ceil(worker_count);
    let mut indexed: Vec<(usize, PassageOutcome)> = Vec::with_capacity(passages.len());
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for (chunk_idx, chunk) in passages.chunks(chunk_size).enumerate() {
            let start = chunk_idx * chunk_size;
            handles.push(scope.spawn(move || {
                chunk
                    .iter()
                    .enumerate()
                    .map(|(offset, passage)| (start + offset, evaluate_passage(passage)))
                    .collect::<Vec<_>>()
            }));
        }
        for handle in handles {
            let results = handle
                .join()
                .expect("redundant-explanation worker thread panicked");
            indexed.extend(results);
        }
    });
    indexed.sort_by_key(|(index, _)| *index);
    indexed.into_iter().map(|(_, outcome)| outcome).collect()
}

fn evaluate_passage(passage: &RedundantExplanationPassage) -> PassageOutcome {
    let lint_before = lint_text(passage.text);
    let check_before = literal_identity_check(passage.text);
    let observations = observe_redundant_explanations(passage.text, &passage.brief);
    let lint_after = lint_text(passage.text);
    let check_after = literal_identity_check(passage.text);

    let mut unsupported = 0usize;
    let mut authority_violation = lint_before != lint_after || check_before != check_after;
    for observation in &observations {
        if !observation_has_valid_dual_spans(passage.text, observation) {
            unsupported += 1;
        }
        if observation.authority != "provisional_review_only"
            || observation.action != ReviewOption::RetainOrReview
        {
            authority_violation = true;
        }
    }

    let current_lint_findings = lint_before
        .iter()
        .filter(|finding| finding.rule_id == "repeated_conclusion")
        .count();

    PassageOutcome {
        register: passage.register,
        case_kind: passage.case_kind,
        current_lint_findings,
        provisional_findings: observations.len(),
        provisional_unsupported: unsupported,
        authority_violation,
        structure_violation: !check_before || !check_after,
    }
}

/// Validates that a provisional observation carries two distinct, non-overlapping,
/// UTF-8-aligned, non-empty source spans inside `source`.
#[must_use]
pub(super) fn observation_has_valid_dual_spans(
    source: &str,
    observation: &ProvisionalLinkedObservation,
) -> bool {
    let p = observation.prior_span;
    let l = observation.later_span;
    let prior_valid = p.start() < p.end()
        && p.end() <= source.len()
        && source.is_char_boundary(p.start())
        && source.is_char_boundary(p.end());
    let later_valid = l.start() < l.end()
        && l.end() <= source.len()
        && source.is_char_boundary(l.start())
        && source.is_char_boundary(l.end());
    prior_valid && later_valid && p.end() <= l.start() && !observation.explanation.trim().is_empty()
}

fn literal_identity_check(source: &str) -> bool {
    let source_digest = Digest::sha256(source.as_bytes());
    let doc_id = DocumentId::from_digest(&source_digest);
    let unit_id = RewriteUnitId::new(&doc_id, 0);
    let Ok(span) = SourceSpan::new(0, source.len()) else {
        return false;
    };
    let Ok(document) = DocumentIr::new(
        source_digest.clone(),
        MediaType::PlainText,
        vec![RewriteUnit {
            id: unit_id,
            source_span: span,
            text: source.to_owned(),
        }],
        StructuralFingerprint {
            kind: "plain_text_v1".to_owned(),
            digest: source_digest,
        },
    ) else {
        return false;
    };
    let generator = ProvidedCandidateGenerator::new(vec![source.to_owned()]);
    let engine = RewriteEngine::new(&generator, &LiteralSemanticEvaluator, &PlainTextStructure);
    let options = RewriteOptions {
        mode: RewriteMode::Literal,
        atomicity: Atomicity::Document,
        minimum_semantic_confidence: 0.85,
        ..RewriteOptions::default()
    };
    let Ok(outcome) = engine.run(&document, &options, &CancellationToken::new()) else {
        return false;
    };
    outcome.status == RewriteStatus::UnchangedIdentical && outcome.edits.is_empty()
}

fn build_arm_report(
    arm_id: &'static str,
    authority: &'static str,
    outcomes: &[PassageOutcome],
    extract: impl Fn(&PassageOutcome) -> (usize, usize),
) -> ReviewArmReport {
    let mut by_register = Vec::with_capacity(Register::ALL.len());
    let mut useful_total = 0usize;
    let mut missed_total = 0usize;
    let mut false_alarms_total = 0usize;
    let mut unsupported_total = 0usize;
    let mut emitted_total = 0usize;
    let mut positives_total = 0usize;
    let mut negatives_total = 0usize;

    for register in Register::ALL {
        let mut passages_n = 0usize;
        let mut positives_n = 0usize;
        let mut negatives_n = 0usize;
        let mut useful = 0usize;
        let mut missed = 0usize;
        let mut false_alarms = 0usize;
        let mut unsupported = 0usize;
        let mut emitted = 0usize;

        for outcome in outcomes.iter().filter(|o| o.register == register) {
            passages_n += 1;
            let (count, bad_spans) = extract(outcome);
            emitted += count;
            unsupported += bad_spans;
            if outcome.case_kind.expects_redundant_explanation_finding() {
                positives_n += 1;
                if count > 0 && bad_spans == 0 {
                    useful += 1;
                } else {
                    missed += 1;
                }
            } else {
                negatives_n += 1;
                if count > 0 {
                    false_alarms += 1;
                }
            }
        }

        useful_total += useful;
        missed_total += missed;
        false_alarms_total += false_alarms;
        unsupported_total += unsupported;
        emitted_total += emitted;
        positives_total += positives_n;
        negatives_total += negatives_n;

        by_register.push(RegisterArmMetrics {
            register,
            passages_evaluated: passages_n,
            positive_passages: positives_n,
            negative_control_passages: negatives_n,
            genuinely_useful_findings: useful,
            missed_redundant_explanations: missed,
            false_alarms,
            unsupported_evidence: unsupported,
            total_findings_emitted: emitted,
            precision_bps: ratio_bps(useful, useful + false_alarms),
            recall_bps: ratio_bps(useful, positives_n),
            false_positive_rate_bps: ratio_bps(false_alarms, negatives_n).unwrap_or(0),
        });
    }

    let effort_hundredths = if outcomes.is_empty() {
        0
    } else {
        let scaled = emitted_total.saturating_mul(100) / outcomes.len();
        u32::try_from(scaled).unwrap_or(u32::MAX)
    };

    ReviewArmReport {
        arm_id,
        authority,
        total_passages: outcomes.len(),
        genuinely_useful_findings: useful_total,
        missed_redundant_explanations: missed_total,
        false_alarms: false_alarms_total,
        unsupported_evidence: unsupported_total,
        total_findings_emitted: emitted_total,
        reviewer_effort_per_passage_hundredths: effort_hundredths,
        precision_bps: ratio_bps(useful_total, useful_total + false_alarms_total),
        recall_bps: ratio_bps(useful_total, positives_total).unwrap_or(0),
        false_positive_rate_bps: ratio_bps(false_alarms_total, negatives_total).unwrap_or(0),
        by_register,
    }
}

fn build_case_class_breakdown(outcomes: &[PassageOutcome]) -> Vec<CaseClassMetrics> {
    PassageCaseKind::ALL
        .into_iter()
        .map(|case_kind| {
            let matching: Vec<&PassageOutcome> = outcomes
                .iter()
                .filter(|o| o.case_kind == case_kind)
                .collect();
            let current_lint_findings = matching.iter().map(|o| o.current_lint_findings).sum();
            let provisional_review_findings = matching.iter().map(|o| o.provisional_findings).sum();
            let provisional_false_alarms = if case_kind.expects_redundant_explanation_finding() {
                0
            } else {
                matching
                    .iter()
                    .filter(|o| o.provisional_findings > 0)
                    .count()
            };
            CaseClassMetrics {
                case_kind,
                passages_evaluated: matching.len(),
                current_lint_findings,
                provisional_review_findings,
                provisional_false_alarms,
            }
        })
        .collect()
}

fn ratio_bps(numerator: usize, denominator: usize) -> Option<u32> {
    if denominator == 0 {
        return None;
    }
    let scaled = numerator.saturating_mul(10_000) / denominator;
    Some(u32::try_from(scaled).unwrap_or(10_000))
}

fn build_provenance(passages: &[RedundantExplanationPassage]) -> RedundantExplanationProvenance {
    let mut canonical = String::new();
    for passage in passages {
        canonical.push_str(passage.passage_id);
        canonical.push('\0');
        canonical.push_str(passage.text);
        canonical.push('\n');
    }
    RedundantExplanationProvenance {
        execution_mode: "offline_pinned_redundant_explanation_review",
        network: "denied",
        production_approval: "none",
        corpus_digest: Digest::sha256(canonical.as_bytes()),
        schema_version: REDUNDANT_EXPLANATION_SCHEMA_VERSION,
    }
}
