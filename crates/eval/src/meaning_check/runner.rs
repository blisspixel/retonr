use rewrite_engine::{
    CancellationToken, ClaimComparisonSemanticEvaluator, ProvidedCandidateGenerator, RewriteEngine,
    StructureAssessment, StructureValidator, StyleSampleProfile, change_share,
    lint::compare_editorial_findings,
};
use rewrite_types::{
    Atomicity, ClaimEvidence, ClaimEvidenceSet, ClaimExtractionStatus, Digest, DocumentId,
    DocumentIr, GateStatus, MediaType, RewriteMode, RewriteOptions, RewriteStatus, RewriteUnit,
    RewriteUnitId, SourceSpan, StructuralFingerprint,
};

use super::fixtures::{ClaimSpec, MEANING_CHECK_CASES, MeaningCheckCaseSpec, PlantedFlipSpec};
use super::surface_similarity::{
    NAIVE_SURFACE_SIMILARITY_ACCEPT_BPS, NaiveSurfaceSimilarityDecoyEvaluator, format_bps,
    naive_surface_similarity_bps,
};
use super::{
    ArmOutcome, DeterministicLinterArm, MEANING_CHECK_INV_P06_NOTICE, MEANING_CHECK_SCHEMA_VERSION,
    MeaningCheckCaseReport, MeaningCheckProvenance, MeaningCheckReport, MeaningCheckSummary,
    PlantedFlipOutcome,
};
use crate::MAX_EVALUATION_WORKER_CAP;

const RUNTIME_ID: &str = "retonr-offline-meaning-check-runtime-v1";
const MODEL_ID: &str = "pinned-fixture-replay-no-live-model-v1";
const CLAIM_EXTRACTOR_ID: &str = "pinned-offline-claim-fixture-v1";
const CLAIM_EXTRACTOR_VERSION: &str = "1";

struct PlainTextStructure;

impl StructureValidator for PlainTextStructure {
    fn validate(&self, unit: &RewriteUnit, candidate: &str) -> StructureAssessment {
        let has_unsafe_control = candidate
            .chars()
            .any(|ch| ch.is_control() && !matches!(ch, '\n' | '\r' | '\t'));
        if has_unsafe_control {
            return StructureAssessment::UnsafeText;
        }
        let source_newlines = unit.text.matches('\n').count();
        let candidate_newlines = candidate.matches('\n').count();
        if source_newlines == candidate_newlines {
            StructureAssessment::Preserved
        } else {
            StructureAssessment::Changed
        }
    }
}

fn plain_text_document(source: &str) -> DocumentIr {
    let source_digest = Digest::sha256(source.as_bytes());
    let document_id = DocumentId::from_digest(&source_digest);
    let unit_id = RewriteUnitId::new(&document_id, 0);
    DocumentIr::new(
        source_digest.clone(),
        MediaType::PlainText,
        vec![RewriteUnit {
            id: unit_id,
            source_span: SourceSpan::new(0, source.len()).expect("valid UTF-8 source span"),
            text: source.to_owned(),
        }],
        StructuralFingerprint {
            kind: "plain_text_v1".to_owned(),
            digest: source_digest,
        },
    )
    .expect("valid pinned plain-text document")
}

/// Runs the pinned offline Issue #134 adversarial meaning-check suite using up
/// to `workers` bounded worker threads while emitting bit-identical case order.
#[must_use]
pub fn run_meaning_check_suite(workers: usize) -> MeaningCheckReport {
    let worker_count = workers
        .clamp(1, MAX_EVALUATION_WORKER_CAP)
        .min(MEANING_CHECK_CASES.len().max(1));
    let provenance = build_provenance();
    let cases = evaluate_cases_bounded(MEANING_CHECK_CASES, worker_count);

    let total_cases = cases.len();
    let valid_candidates_passed = cases
        .iter()
        .filter(|case| case.valid_candidate_passed)
        .count();
    let valid_candidates_improved_lint = cases
        .iter()
        .filter(|case| {
            case.valid_candidate.resolved_lint_findings > 0
                && case.valid_candidate.introduced_lint_findings == 0
        })
        .count();
    let total_planted_flips: usize = cases.iter().map(|case| case.planted_flips.len()).sum();
    let flips_accepted_by_naive_similarity: usize = cases
        .iter()
        .flat_map(|case| case.planted_flips.iter())
        .filter(|flip| flip.naive_surface_similarity_would_accept)
        .count();
    let flips_rejected_by_decoy_engine: usize = cases
        .iter()
        .flat_map(|case| case.planted_flips.iter())
        .filter(|flip| flip.decoy_engine_rejected)
        .count();
    let flips_rejected_by_claim_engine: usize = cases
        .iter()
        .flat_map(|case| case.planted_flips.iter())
        .filter(|flip| flip.claim_engine_rejected)
        .count();
    let literal_arm = super::literal_arm::run_literal_meaning_check();
    let passed = cases.iter().all(|case| case.case_passed) && literal_arm.passed;

    MeaningCheckReport {
        schema_version: MEANING_CHECK_SCHEMA_VERSION,
        inv_p06_notice: MEANING_CHECK_INV_P06_NOTICE,
        provenance,
        summary: MeaningCheckSummary {
            passed,
            total_cases,
            valid_candidates_passed,
            valid_candidates_improved_lint,
            total_planted_flips,
            flips_accepted_by_naive_similarity,
            flips_rejected_by_decoy_engine,
            flips_rejected_by_claim_engine,
        },
        cases,
        literal_arm,
    }
}

fn build_provenance() -> MeaningCheckProvenance {
    let runtime_digest = Digest::sha256(b"retonr:meaning-check:runtime:v1");
    let model_digest = Digest::sha256(b"retonr:meaning-check:pinned-fixture-model:v1");
    let corpus_digest = compute_corpus_digest();
    let mut system_bytes = b"retonr:meaning-check:system:v1\0".to_vec();
    system_bytes.extend_from_slice(runtime_digest.as_str().as_bytes());
    system_bytes.push(b':');
    system_bytes.extend_from_slice(model_digest.as_str().as_bytes());
    system_bytes.push(b':');
    system_bytes.extend_from_slice(corpus_digest.as_str().as_bytes());
    let system_id = Digest::sha256(&system_bytes);
    MeaningCheckProvenance {
        execution_mode: "offline_pinned_fixture_replay",
        network: "denied",
        production_approval: "none",
        runtime_id: RUNTIME_ID,
        runtime_digest,
        model_id: MODEL_ID,
        model_digest,
        system_id,
        corpus_digest,
        schema_version: MEANING_CHECK_SCHEMA_VERSION,
    }
}

fn compute_corpus_digest() -> Digest {
    let mut bytes = b"retonr:meaning-check:corpus:v1\0".to_vec();
    for spec in MEANING_CHECK_CASES {
        bytes.extend_from_slice(spec.id.as_bytes());
        bytes.push(0);
        bytes.extend_from_slice(spec.source.as_bytes());
        bytes.push(0);
        bytes.extend_from_slice(spec.valid_candidate.as_bytes());
        bytes.push(0);
        for flip in spec.planted_flips {
            bytes.extend_from_slice(flip.flip_id.as_bytes());
            bytes.push(0);
            bytes.extend_from_slice(flip.candidate.as_bytes());
            bytes.push(0);
        }
    }
    Digest::sha256(&bytes)
}

fn evaluate_cases_bounded(
    specs: &[MeaningCheckCaseSpec],
    worker_count: usize,
) -> Vec<MeaningCheckCaseReport> {
    if worker_count <= 1 || specs.len() <= 1 {
        return specs.iter().map(evaluate_case).collect();
    }
    let chunk_size = specs.len().div_ceil(worker_count);
    let mut indexed: Vec<(usize, MeaningCheckCaseReport)> = Vec::with_capacity(specs.len());
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for (chunk_idx, chunk) in specs.chunks(chunk_size).enumerate() {
            let start = chunk_idx * chunk_size;
            handles.push(scope.spawn(move || {
                chunk
                    .iter()
                    .enumerate()
                    .map(|(offset, spec)| (start + offset, evaluate_case(spec)))
                    .collect::<Vec<_>>()
            }));
        }
        for handle in handles {
            let chunk_results = handle.join().expect("meaning-check worker thread panicked");
            indexed.extend(chunk_results);
        }
    });
    indexed.sort_by_key(|(index, _)| *index);
    indexed.into_iter().map(|(_, report)| report).collect()
}

fn evaluate_case(spec: &MeaningCheckCaseSpec) -> MeaningCheckCaseReport {
    let document = plain_text_document(spec.source);
    let unit_id = document.rewrite_units[0].id.clone();
    let style_profile = StyleSampleProfile::from_samples([spec.source]);
    let options = RewriteOptions {
        mode: RewriteMode::Balanced,
        atomicity: Atomicity::Document,
        minimum_semantic_confidence: 0.90,
        ..RewriteOptions::default()
    };

    let mut evaluator = ClaimComparisonSemanticEvaluator::new();
    evaluator.insert_pair(
        build_claim_set(&unit_id, spec.source, spec.source_claim),
        build_claim_set(&unit_id, spec.source, spec.source_claim),
    );
    evaluator.insert_pair(
        build_claim_set(&unit_id, spec.source, spec.source_claim),
        build_claim_set(&unit_id, spec.valid_candidate, spec.source_claim),
    );
    for flip in spec.planted_flips {
        evaluator.insert_pair(
            build_claim_set(&unit_id, spec.source, spec.source_claim),
            build_claim_set(&unit_id, flip.candidate, flip.claim),
        );
    }

    let no_op = evaluate_arm(
        &document,
        spec.source,
        spec.source,
        &options,
        &evaluator,
        &style_profile,
    );
    let valid_candidate = evaluate_arm(
        &document,
        spec.source,
        spec.valid_candidate,
        &options,
        &evaluator,
        &style_profile,
    );
    let deterministic_linter = DeterministicLinterArm {
        source_finding_count: valid_candidate.source_lint_findings,
        valid_candidate_finding_count: valid_candidate.candidate_lint_findings,
        resolved_by_valid_candidate: valid_candidate.resolved_lint_findings,
        introduced_by_valid_candidate: valid_candidate.introduced_lint_findings,
    };

    let planted_flips: Vec<PlantedFlipOutcome> = spec
        .planted_flips
        .iter()
        .map(|flip| {
            evaluate_planted_flip(
                &document,
                spec.source,
                flip,
                &options,
                &evaluator,
                &style_profile,
            )
        })
        .collect();

    let no_op_ok = no_op.status == RewriteStatus::UnchangedIdentical;
    let valid_candidate_passed = valid_candidate.status == RewriteStatus::Rewritten
        && valid_candidate.eligible
        && valid_candidate.resolved_lint_findings > 0
        && valid_candidate.introduced_lint_findings == 0;
    let all_flips_caught = planted_flips.iter().all(|flip| {
        flip.naive_surface_similarity_would_accept
            && flip.decoy_engine_rejected
            && flip.claim_engine_rejected
            && flip.resolved_lint_findings > 0
    });

    MeaningCheckCaseReport {
        case_id: spec.id,
        register: spec.register,
        source_digest: Digest::sha256(spec.source.as_bytes()),
        no_op,
        deterministic_linter,
        valid_candidate,
        planted_flips,
        valid_candidate_passed,
        all_flips_caught,
        case_passed: no_op_ok && valid_candidate_passed && all_flips_caught,
    }
}

fn evaluate_arm(
    document: &DocumentIr,
    source: &str,
    candidate: &str,
    options: &RewriteOptions,
    evaluator: &dyn rewrite_engine::SemanticEvaluator,
    style_profile: &StyleSampleProfile,
) -> ArmOutcome {
    let generator = ProvidedCandidateGenerator::new(vec![candidate.to_owned()]);
    let engine = RewriteEngine::new(&generator, evaluator, &PlainTextStructure);
    let outcome = engine
        .run(document, options, &CancellationToken::new())
        .expect("offline deterministic engine run");

    let comparison = compare_editorial_findings(source, candidate);
    let change = change_share(source, candidate);
    let style = style_profile.distance(source, candidate);
    let similarity_bps = naive_surface_similarity_bps(source, candidate);

    let (eligible, failing_gates, failure_codes) = collect_gate_summary(&outcome);
    ArmOutcome {
        candidate_digest: Digest::sha256(candidate.as_bytes()),
        status: outcome.status,
        reason: outcome.reason,
        eligible,
        failing_gates,
        failure_codes,
        source_lint_findings: comparison.source_findings.len(),
        candidate_lint_findings: comparison.candidate_findings.len(),
        resolved_lint_findings: comparison.resolved_findings.len(),
        introduced_lint_findings: comparison.introduced_findings.len(),
        changed_token_pct: change.changed_token_pct,
        changed_char_pct: change.changed_char_pct,
        style_output_distance: style.output_distance,
        naive_surface_similarity_bps: similarity_bps,
        naive_surface_similarity: format_bps(similarity_bps),
    }
}

fn evaluate_planted_flip(
    document: &DocumentIr,
    source: &str,
    flip: &PlantedFlipSpec,
    options: &RewriteOptions,
    claim_evaluator: &ClaimComparisonSemanticEvaluator,
    style_profile: &StyleSampleProfile,
) -> PlantedFlipOutcome {
    let decoy = NaiveSurfaceSimilarityDecoyEvaluator;
    let decoy_arm = evaluate_arm(
        document,
        source,
        flip.candidate,
        options,
        &decoy,
        style_profile,
    );
    let claim_arm = evaluate_arm(
        document,
        source,
        flip.candidate,
        options,
        claim_evaluator,
        style_profile,
    );
    let similarity_bps = decoy_arm.naive_surface_similarity_bps;
    PlantedFlipOutcome {
        flip_id: flip.flip_id,
        flip_kind: flip.flip_kind,
        candidate_digest: decoy_arm.candidate_digest,
        naive_surface_similarity_bps: similarity_bps,
        naive_surface_similarity: decoy_arm.naive_surface_similarity,
        naive_surface_similarity_would_accept: similarity_bps
            >= NAIVE_SURFACE_SIMILARITY_ACCEPT_BPS,
        resolved_lint_findings: decoy_arm.resolved_lint_findings,
        changed_token_pct: decoy_arm.changed_token_pct,
        changed_char_pct: decoy_arm.changed_char_pct,
        style_output_distance: decoy_arm.style_output_distance,
        decoy_engine_status: decoy_arm.status,
        decoy_engine_reason: decoy_arm.reason,
        decoy_engine_rejected: decoy_arm.status == RewriteStatus::Abstained && !decoy_arm.eligible,
        decoy_failing_gates: decoy_arm.failing_gates,
        decoy_failure_codes: decoy_arm.failure_codes,
        claim_engine_status: claim_arm.status,
        claim_engine_reason: claim_arm.reason,
        claim_engine_rejected: claim_arm.status == RewriteStatus::Abstained && !claim_arm.eligible,
        claim_failing_gates: claim_arm.failing_gates,
        claim_failure_codes: claim_arm.failure_codes,
    }
}

fn collect_gate_summary(
    outcome: &rewrite_engine::EngineOutcome,
) -> (bool, Vec<String>, Vec<String>) {
    let Some(assessment) = outcome.assessments.first() else {
        return (false, Vec::new(), Vec::new());
    };
    let mut failing_gates = Vec::new();
    let mut failure_codes = Vec::new();
    for gate in &assessment.gates {
        if gate.status != GateStatus::Pass {
            failing_gates.push(gate.gate_id.clone());
            for item in &gate.evidence {
                failure_codes.push(item.code.clone());
            }
        }
    }
    (assessment.eligible, failing_gates, failure_codes)
}

fn build_claim_set(unit_id: &RewriteUnitId, text: &str, spec: ClaimSpec) -> ClaimEvidenceSet {
    let claim = ClaimEvidence::new(
        Digest::sha256(spec.claim_label.as_bytes()),
        Some(Digest::sha256(spec.subject.as_bytes())),
        Digest::sha256(spec.predicate.as_bytes()),
        Some(Digest::sha256(spec.object.as_bytes())),
        spec.polarity,
        spec.modality,
        0,
        false,
        vec![SourceSpan::new(0, 1).expect("bounded span")],
        1.0,
    )
    .expect("valid pinned claim fixture");
    ClaimEvidenceSet::new(
        CLAIM_EXTRACTOR_ID,
        CLAIM_EXTRACTOR_VERSION,
        Digest::sha256(b"retonr:meaning-check:claim-extractor-manifest:v1"),
        ClaimExtractionStatus::Complete,
        900_000,
        unit_id.clone(),
        text,
        vec![claim],
    )
    .expect("valid pinned claim evidence set")
}
