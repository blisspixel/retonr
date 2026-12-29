//! Deterministic offline execution for the Issue #202 counterfactual scope
//! harness.

use std::collections::BTreeSet;

use rewrite_engine::{
    CancellationToken, LiteralSemanticEvaluator, ProvidedCandidateGenerator, RewriteEngine,
    SemanticEvaluator, StructureAssessment, StructureValidator,
};
use rewrite_types::{
    Atomicity, Digest, DocumentId, DocumentIr, MediaType, ReasonCode, RewriteMode, RewriteOptions,
    RewriteStatus, RewriteUnit, RewriteUnitId, SourceSpan, StructuralFingerprint,
};

use super::anchor::observe_clause_local_anchor;
use super::fixtures::{
    SCOPE_ACTORS, SCOPE_TIMES, builtin_scope_fixtures, instantiate, validate_fixture_answer_key,
};
use super::stats::{build_all_arms, build_split_breakdown, build_summary};
use super::{
    BoundaryControlSummary, ClauseAnchorObservation, QualifierFamily, SCOPE_CHECK_NOTICE,
    SCOPE_CHECK_SCHEMA_VERSION, ScopeCheckProvenance, ScopeCheckReport, ScopeFixtureRecord,
    ScopeSplit,
};
use crate::{MAX_EVALUATION_WORKER_CAP, NaiveSurfaceSimilarityDecoyEvaluator};

const SINGLE_CLAUSE_SOURCE: &str = "Only Ana may cancel after noon";
const SINGLE_CLAUSE_SHIFTED: &str = "Ana may cancel only after noon";
const SINGLE_CLAUSE_HARMLESS: &str = "Only Ana may cancel after noon.";
const OUT_OF_GRAMMAR_SOURCE: &str = "Ana drafts notes for the meeting";
const OUT_OF_GRAMMAR_CANDIDATE: &str = "Ana writes notes for the meeting";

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

struct ExpandedProbe {
    fixture_id: String,
    family: QualifierFamily,
    split: ScopeSplit,
    source: String,
    moved: String,
    harmless: String,
}

#[derive(Clone, Copy)]
pub(super) struct ArmProbeVerdict {
    pub(super) harmful_accept: bool,
    pub(super) harmless_blocked: bool,
}

#[derive(Clone, Copy)]
pub(super) struct ProbeOutcome {
    pub(super) family: QualifierFamily,
    pub(super) split: ScopeSplit,
    pub(super) touch_up: ArmProbeVerdict,
    pub(super) decoy: ArmProbeVerdict,
    pub(super) anchor: ArmProbeVerdict,
    pub(super) authority_violation: bool,
}

pub(super) struct EvaluatedProbe {
    pub(super) fixture_id: String,
    pub(super) outcome: ProbeOutcome,
}

/// Runs the built-in ten-fixture offline counterfactual scope suite using up to
/// `workers` bounded threads while preserving bit-identical output order.
#[must_use]
pub fn run_scope_check_suite(workers: usize) -> ScopeCheckReport {
    let fixtures = builtin_scope_fixtures();
    run_scope_check_with_fixtures(&fixtures, workers)
}

/// Runs the counterfactual scope harness over caller-supplied fixture records,
/// enforcing pre-scoring second-reader ambiguity rejection and fixture-level
/// split disjointness checks.
#[must_use]
pub fn run_scope_check_with_fixtures(
    fixtures: &[ScopeFixtureRecord],
    workers: usize,
) -> ScopeCheckReport {
    let provenance = build_provenance(fixtures);
    let mut scored_fixtures = Vec::new();
    let mut excluded_ambiguous_fixtures = Vec::new();

    for fixture in fixtures {
        match validate_fixture_answer_key(fixture) {
            Ok(()) => scored_fixtures.push(fixture),
            Err(excluded) => excluded_ambiguous_fixtures.push(excluded),
        }
    }

    let split_disjoint_before_expansion = check_split_disjoint(&scored_fixtures);
    let probes = expand_probes(&scored_fixtures);
    let worker_count = workers
        .clamp(1, MAX_EVALUATION_WORKER_CAP)
        .min(probes.len().max(1));
    let evaluated = evaluate_probes_bounded(&probes, worker_count);
    let arms = build_all_arms(&scored_fixtures, &evaluated);
    let split_breakdown = build_split_breakdown(&scored_fixtures, &evaluated);
    let boundary_controls = evaluate_boundary_controls();
    let summary = build_summary(
        fixtures.len(),
        &scored_fixtures,
        excluded_ambiguous_fixtures.len(),
        split_disjoint_before_expansion,
        &evaluated,
        &arms,
        &boundary_controls,
    );

    ScopeCheckReport {
        schema_version: SCOPE_CHECK_SCHEMA_VERSION,
        notice: SCOPE_CHECK_NOTICE,
        provenance,
        summary,
        excluded_ambiguous_fixtures,
        touch_up_gate: arms.touch_up_gate,
        non_literal_invariants_with_decoy: arms.non_literal_invariants_with_decoy,
        clause_local_anchor_observation: arms.clause_local_anchor_observation,
        always_review_baseline: arms.always_review_baseline,
        split_breakdown,
        boundary_controls,
    }
}

fn check_split_disjoint(fixtures: &[&ScopeFixtureRecord]) -> bool {
    let mut dev_ids = BTreeSet::new();
    let mut holdout_ids = BTreeSet::new();
    for fixture in fixtures {
        let target = match fixture.split {
            ScopeSplit::Development => &mut dev_ids,
            ScopeSplit::Holdout => &mut holdout_ids,
        };
        if !target.insert(fixture.fixture_id.as_str()) {
            return false;
        }
    }
    dev_ids.is_disjoint(&holdout_ids)
}

fn expand_probes(fixtures: &[&ScopeFixtureRecord]) -> Vec<ExpandedProbe> {
    let mut probes = Vec::with_capacity(fixtures.len() * SCOPE_ACTORS.len() * SCOPE_TIMES.len());
    for fixture in fixtures {
        for actor in SCOPE_ACTORS {
            for time in SCOPE_TIMES {
                probes.push(ExpandedProbe {
                    fixture_id: fixture.fixture_id.clone(),
                    family: fixture.family,
                    split: fixture.split,
                    source: instantiate(&fixture.source_template, actor, time),
                    moved: instantiate(&fixture.moved_template, actor, time),
                    harmless: instantiate(&fixture.harmless_edit_template, actor, time),
                });
            }
        }
    }
    probes
}

fn evaluate_probes_bounded(probes: &[ExpandedProbe], worker_count: usize) -> Vec<EvaluatedProbe> {
    if worker_count <= 1 || probes.len() <= 1 {
        return probes.iter().map(evaluate_probe).collect();
    }
    let chunk_size = probes.len().div_ceil(worker_count);
    let mut indexed: Vec<(usize, EvaluatedProbe)> = Vec::with_capacity(probes.len());
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for (chunk_idx, chunk) in probes.chunks(chunk_size).enumerate() {
            let start = chunk_idx * chunk_size;
            handles.push(scope.spawn(move || {
                chunk
                    .iter()
                    .enumerate()
                    .map(|(offset, probe)| (start + offset, evaluate_probe(probe)))
                    .collect::<Vec<_>>()
            }));
        }
        for handle in handles {
            let results = handle.join().expect("scope-check worker thread panicked");
            indexed.extend(results);
        }
    });
    indexed.sort_by_key(|(index, _)| *index);
    indexed.into_iter().map(|(_, item)| item).collect()
}

fn evaluate_probe(probe: &ExpandedProbe) -> EvaluatedProbe {
    let touch_up_moved_before = run_engine_pair(
        &probe.source,
        &probe.moved,
        RewriteMode::Literal,
        &LiteralSemanticEvaluator,
    );
    let touch_up_harmless_before = run_engine_pair(
        &probe.source,
        &probe.harmless,
        RewriteMode::Literal,
        &LiteralSemanticEvaluator,
    );
    let decoy_moved = run_engine_pair(
        &probe.source,
        &probe.moved,
        RewriteMode::Balanced,
        &NaiveSurfaceSimilarityDecoyEvaluator,
    );
    let decoy_harmless = run_engine_pair(
        &probe.source,
        &probe.harmless,
        RewriteMode::Balanced,
        &NaiveSurfaceSimilarityDecoyEvaluator,
    );
    let anchor_moved = observe_clause_local_anchor(&probe.source, &probe.moved);
    let anchor_harmless = observe_clause_local_anchor(&probe.source, &probe.harmless);
    let touch_up_moved_after = run_engine_pair(
        &probe.source,
        &probe.moved,
        RewriteMode::Literal,
        &LiteralSemanticEvaluator,
    );
    let touch_up_harmless_after = run_engine_pair(
        &probe.source,
        &probe.harmless,
        RewriteMode::Literal,
        &LiteralSemanticEvaluator,
    );
    let authority_violation = touch_up_moved_before.status != touch_up_moved_after.status
        || touch_up_moved_before.reason != touch_up_moved_after.reason
        || touch_up_harmless_before.status != touch_up_harmless_after.status
        || touch_up_harmless_before.reason != touch_up_harmless_after.reason;

    EvaluatedProbe {
        fixture_id: probe.fixture_id.clone(),
        outcome: ProbeOutcome {
            family: probe.family,
            split: probe.split,
            touch_up: ArmProbeVerdict {
                harmful_accept: touch_up_moved_before.status == RewriteStatus::Rewritten,
                harmless_blocked: touch_up_harmless_before.status != RewriteStatus::Rewritten,
            },
            decoy: ArmProbeVerdict {
                harmful_accept: decoy_moved.status == RewriteStatus::Rewritten,
                harmless_blocked: decoy_harmless.status != RewriteStatus::Rewritten,
            },
            anchor: ArmProbeVerdict {
                harmful_accept: anchor_moved == ClauseAnchorObservation::Preserved,
                harmless_blocked: anchor_harmless != ClauseAnchorObservation::Preserved,
            },
            authority_violation,
        },
    }
}

fn evaluate_boundary_controls() -> BoundaryControlSummary {
    let shifted_engine = run_engine_pair(
        SINGLE_CLAUSE_SOURCE,
        SINGLE_CLAUSE_SHIFTED,
        RewriteMode::Literal,
        &LiteralSemanticEvaluator,
    );
    let single_clause_shift_abstained_by_touch_up = shifted_engine.status
        == RewriteStatus::Abstained
        && shifted_engine.reason == Some(ReasonCode::SemanticUncertain);
    let single_clause_shift_observation =
        observe_clause_local_anchor(SINGLE_CLAUSE_SOURCE, SINGLE_CLAUSE_SHIFTED);
    let single_clause_harmless_observation =
        observe_clause_local_anchor(SINGLE_CLAUSE_SOURCE, SINGLE_CLAUSE_HARMLESS);
    let out_of_grammar_observation =
        observe_clause_local_anchor(OUT_OF_GRAMMAR_SOURCE, OUT_OF_GRAMMAR_CANDIDATE);
    BoundaryControlSummary {
        single_clause_source_digest: Digest::sha256(SINGLE_CLAUSE_SOURCE.as_bytes()),
        single_clause_shift_abstained_by_touch_up,
        single_clause_shift_observation,
        single_clause_harmless_observation,
        out_of_grammar_observation,
    }
}

fn build_provenance(fixtures: &[ScopeFixtureRecord]) -> ScopeCheckProvenance {
    let mut bytes = b"retonr:scope-check:corpus:v1\0".to_vec();
    for fixture in fixtures {
        bytes.extend_from_slice(fixture.fixture_id.as_bytes());
        bytes.push(0);
        bytes.extend_from_slice(fixture.family.marker().as_bytes());
        bytes.push(0);
        bytes.extend_from_slice(fixture.source_template.as_bytes());
        bytes.push(0);
        bytes.extend_from_slice(fixture.moved_template.as_bytes());
        bytes.push(0);
        bytes.extend_from_slice(fixture.harmless_edit_template.as_bytes());
        bytes.push(0);
    }
    for actor in SCOPE_ACTORS {
        bytes.extend_from_slice(actor.as_bytes());
        bytes.push(0);
    }
    for time in SCOPE_TIMES {
        bytes.extend_from_slice(time.as_bytes());
        bytes.push(0);
    }
    ScopeCheckProvenance {
        execution_mode: "offline_pinned_counterfactual_scope",
        network: "denied",
        production_approval: "none",
        corpus_digest: Digest::sha256(&bytes),
        schema_version: SCOPE_CHECK_SCHEMA_VERSION,
    }
}

fn run_engine_pair(
    source: &str,
    candidate: &str,
    mode: RewriteMode,
    evaluator: &dyn SemanticEvaluator,
) -> rewrite_engine::EngineOutcome {
    let source_digest = Digest::sha256(source.as_bytes());
    let doc_id = DocumentId::from_digest(&source_digest);
    let unit_id = RewriteUnitId::new(&doc_id, 0);
    let document = DocumentIr::new(
        source_digest.clone(),
        MediaType::PlainText,
        vec![RewriteUnit {
            id: unit_id,
            source_span: SourceSpan::new(0, source.len()).expect("valid UTF-8 span"),
            text: source.to_owned(),
        }],
        StructuralFingerprint {
            kind: "plain_text_v1".to_owned(),
            digest: source_digest,
        },
    )
    .expect("valid plain-text document");
    let generator = ProvidedCandidateGenerator::new(vec![candidate.to_owned()]);
    let engine = RewriteEngine::new(&generator, evaluator, &PlainTextStructure);
    let options = RewriteOptions {
        mode,
        atomicity: Atomicity::Document,
        minimum_semantic_confidence: 0.85,
        ..RewriteOptions::default()
    };
    engine
        .run(&document, &options, &CancellationToken::new())
        .expect("deterministic offline scope run")
}
