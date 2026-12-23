use rewrite_types::{
    AcceptedEdit, Atomicity, CandidateAssessment, CandidateTextKind, DocumentError, DocumentIr,
    GateEvidenceDetails, GateResult, GateStatus, GeneratedCandidate, ReasonCode, RewriteMode,
    RewriteOptions, RewriteStatus, RewriteUnit, RewriteUnitId, Severity,
};
use thiserror::Error;

use crate::policy::{candidate_batch_reason, preferred_reason, validate_rewrite_options};
use crate::selection::compare_candidates;
use crate::{
    CancellationToken, CandidateGenerator, ClaimShadowObserver, GenerationError, GenerationRequest,
    ProtectionError, ProtectionPlan, SemanticEvaluator, StructureAssessment, StructureValidator,
};

mod support;

use crate::change_share::validate_change_budget;
use support::{
    EligibleCandidate, EvaluatedCandidate, PROTECTED_GATE, SEMANTIC_GATE, SENTINEL_GATE,
    UnitProgress, ineligible, invalid_semantic_gate, protected_values_pass, protection_failure,
    protection_reason, semantic_evidence, surface_edit_cost, validate_candidate_metadata,
    validate_layout_constraints,
};

/// Maximum candidates accepted from one generation request.
pub const MAX_GENERATED_CANDIDATES: usize = 16;
/// Maximum generated candidate text size for one rewrite unit.
pub const MAX_GENERATED_TEXT_BYTES: usize = 16 * 1024 * 1024;
const MAX_EDITORIAL_RANKING_FINDINGS: usize = 16_384;
/// Deterministic result produced before an adapter commits edits.
#[derive(Clone, Debug, PartialEq)]
pub struct EngineOutcome {
    /// Transaction status.
    pub status: RewriteStatus,
    /// Stable reason when the engine abstained.
    pub reason: Option<ReasonCode>,
    /// Fully restored edits accepted by every required gate.
    pub edits: Vec<AcceptedEdit>,
    /// Redacted assessment records for all generated candidates.
    pub assessments: Vec<CandidateAssessment>,
    /// Selected candidate identifiers in rewrite-unit order.
    pub selected_candidates: Vec<rewrite_types::CandidateId>,
}

impl EngineOutcome {
    fn abstained(reason: ReasonCode, assessments: Vec<CandidateAssessment>) -> Self {
        Self {
            status: RewriteStatus::Abstained,
            reason: Some(reason),
            edits: Vec::new(),
            assessments,
            selected_candidates: Vec::new(),
        }
    }
}

/// Operational failure that prevents a safe engine decision.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum EngineError {
    /// Minimum semantic confidence is not finite or outside zero to one.
    #[error("minimum semantic confidence must be finite and between zero and one")]
    InvalidSemanticConfidence,
    /// Protected-term configuration is empty, oversized, or too numerous.
    #[error("protected terms violate count or byte limits")]
    InvalidProtectedTerms,
    /// Layout budget bounds are invalid.
    #[error("layout budget bounds must be valid")]
    InvalidLayoutBudget,
    /// The requested change-share budget is above 100 percent.
    #[error("change budget percent must be from 0 through 100")]
    InvalidChangeBudget,
    /// Document IR violates its versioned structural contract.
    #[error(transparent)]
    InvalidDocument(#[from] DocumentError),
    /// Candidate generation backend failed.
    #[error(transparent)]
    Generation(#[from] GenerationError),
    /// Source protection planning failed.
    #[error(transparent)]
    Protection(#[from] ProtectionError),
}

/// Orchestrates candidate generation, independent gates, and deterministic
/// selection without owning document-format reconstruction.
pub struct RewriteEngine<'a> {
    generator: &'a dyn CandidateGenerator,
    semantic: &'a dyn SemanticEvaluator,
    structure: &'a dyn StructureValidator,
    claim_shadow: Option<&'a dyn ClaimShadowObserver>,
}

impl<'a> RewriteEngine<'a> {
    /// Creates an engine from independently replaceable ports.
    #[must_use]
    pub const fn new(
        generator: &'a dyn CandidateGenerator,
        semantic: &'a dyn SemanticEvaluator,
        structure: &'a dyn StructureValidator,
    ) -> Self {
        Self {
            generator,
            semantic,
            structure,
            claim_shadow: None,
        }
    }

    /// Records independently produced claim comparison without changing eligibility.
    ///
    /// The observer cannot authorize a rewrite. Literal-token failure still
    /// abstains, and a claim conflict cannot reject a candidate that already
    /// passed the hard gates.
    #[must_use]
    pub const fn with_claim_shadow(mut self, observer: &'a dyn ClaimShadowObserver) -> Self {
        self.claim_shadow = Some(observer);
        self
    }

    /// Evaluates a document and returns edits only when all units are eligible.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError`] when protection planning or the generation port
    /// fails operationally. Policy rejections are represented as abstentions.
    pub fn run(
        &self,
        document: &DocumentIr,
        options: &RewriteOptions,
        cancellation: &CancellationToken,
    ) -> Result<EngineOutcome, EngineError> {
        validate_rewrite_options(options)?;
        document.validate()?;
        if options.atomicity != Atomicity::Document {
            return Ok(EngineOutcome::abstained(
                ReasonCode::UnsupportedAtomicity,
                Vec::new(),
            ));
        }
        if cancellation.is_cancelled() {
            return Ok(EngineOutcome::abstained(ReasonCode::Cancelled, Vec::new()));
        }
        if document.rewrite_units.is_empty() {
            return Ok(EngineOutcome {
                status: RewriteStatus::UnchangedNoEligibleContent,
                reason: None,
                edits: Vec::new(),
                assessments: Vec::new(),
                selected_candidates: Vec::new(),
            });
        }

        let mut edits = Vec::with_capacity(document.rewrite_units.len());
        let mut assessments = Vec::new();
        let mut selected_candidates = Vec::with_capacity(document.rewrite_units.len());

        for unit in &document.rewrite_units {
            match self.evaluate_unit(unit, options, cancellation, assessments)? {
                Err(outcome) => return Ok(outcome),
                Ok(progress) => {
                    assessments = progress.assessments;
                    if let Some(replacement) = progress.replacement {
                        edits.push(AcceptedEdit {
                            unit_id: unit.id.clone(),
                            replacement,
                        });
                    }
                    selected_candidates.push(progress.selected);
                }
            }
        }

        if cancellation.is_cancelled() {
            return Ok(EngineOutcome::abstained(ReasonCode::Cancelled, assessments));
        }

        let status = if !edits.is_empty() {
            RewriteStatus::Rewritten
        } else if document.rewrite_units.is_empty() {
            RewriteStatus::UnchangedNoEligibleContent
        } else {
            RewriteStatus::UnchangedIdentical
        };
        Ok(EngineOutcome {
            status,
            reason: None,
            edits,
            assessments,
            selected_candidates,
        })
    }

    fn evaluate_unit(
        &self,
        unit: &RewriteUnit,
        options: &RewriteOptions,
        cancellation: &CancellationToken,
        mut assessments: Vec<CandidateAssessment>,
    ) -> Result<Result<UnitProgress, EngineOutcome>, EngineError> {
        if cancellation.is_cancelled() {
            return Ok(Err(EngineOutcome::abstained(
                ReasonCode::Cancelled,
                assessments,
            )));
        }

        let protection = match ProtectionPlan::build(&unit.text, &options.protected_terms) {
            Ok(protection) => protection,
            Err(
                ProtectionError::ReservedTokenInSource | ProtectionError::AmbiguousSurfaceMapping,
            ) => {
                return Ok(Err(EngineOutcome::abstained(
                    ReasonCode::SentinelIntegrity,
                    assessments,
                )));
            }
            Err(error) => return Err(error.into()),
        };
        if cancellation.is_cancelled() {
            return Ok(Err(EngineOutcome::abstained(
                ReasonCode::Cancelled,
                assessments,
            )));
        }
        let request = GenerationRequest {
            unit_id: unit.id.clone(),
            masked_source: protection.masked_source().to_owned(),
            protected_values: protection.values().to_vec(),
            mode: options.mode,
        };
        let candidates = match self.generator.generate(&request, cancellation) {
            Ok(candidates) => candidates,
            Err(GenerationError::Cancelled) => {
                return Ok(Err(EngineOutcome::abstained(
                    ReasonCode::Cancelled,
                    assessments,
                )));
            }
            Err(error) => return Err(error.into()),
        };
        if cancellation.is_cancelled() {
            return Ok(Err(EngineOutcome::abstained(
                ReasonCode::Cancelled,
                assessments,
            )));
        }
        if let Some(reason) = candidate_batch_reason(&unit.id, &candidates) {
            return Ok(Err(EngineOutcome::abstained(reason, assessments)));
        }

        let mut eligible = Vec::new();
        let mut unit_reason = None;
        for candidate in candidates {
            let evaluated = self.assess_candidate(unit, candidate, &protection, options);
            if evaluated.assessment.eligible {
                eligible.push(evaluated.candidate);
            } else if let Some(reason) = evaluated.reason {
                unit_reason = Some(preferred_reason(unit_reason, reason));
            }
            assessments.push(evaluated.assessment);
            if cancellation.is_cancelled() {
                return Ok(Err(EngineOutcome::abstained(
                    ReasonCode::Cancelled,
                    assessments,
                )));
            }
        }

        let Some(selected_item) = eligible
            .iter()
            .max_by(|left, right| compare_candidates(&left.generated, &right.generated))
        else {
            return Ok(Err(EngineOutcome::abstained(
                unit_reason.unwrap_or(ReasonCode::NoCandidate),
                assessments,
            )));
        };
        Ok(Ok(UnitProgress {
            selected: selected_item.generated.id.clone(),
            replacement: (selected_item.restored != unit.text)
                .then(|| selected_item.restored.clone()),
            assessments,
        }))
    }

    fn assess_candidate(
        &self,
        unit: &RewriteUnit,
        candidate: GeneratedCandidate,
        protection: &ProtectionPlan,
        options: &RewriteOptions,
    ) -> EvaluatedCandidate {
        let mut gates = Vec::new();
        let mut candidate = match validate_candidate_metadata(unit, candidate, &mut gates) {
            Ok(candidate) => candidate,
            Err(evaluated) => return *evaluated,
        };

        let masked = match candidate.text_kind {
            CandidateTextKind::Masked => protection
                .validate_masked(&candidate.text)
                .map(|()| candidate.text.clone()),
            CandidateTextKind::Raw => protection.mask_raw_candidate(&candidate.text),
        };
        let masked = match masked {
            Ok(masked) => {
                gates.push(GateResult::pass(SENTINEL_GATE));
                masked
            }
            Err(error) => {
                return reject_unprotected(candidate, unit, options, &error, gates);
            }
        };

        let restored = match protection.restore(&masked) {
            Ok(restored) => {
                gates.push(protected_values_pass(protection));
                restored
            }
            Err(error) => {
                gates.push(protection_failure(PROTECTED_GATE, &error));
                return ineligible(
                    candidate,
                    unit.id.clone(),
                    String::new(),
                    gates,
                    protection_reason(&error),
                );
            }
        };

        let structure = self.structure.validate(unit, &restored);
        let (mut structure_gate, structure_reason) = crate::structure::retained_gate(structure);
        let structure_passed = structure == StructureAssessment::Preserved;
        annotate_structure_gate(&mut structure_gate, structure, &unit.text, &restored);
        gates.push(structure_gate);
        if !structure_passed {
            self.attach_claim_shadow(&unit.id, &unit.text, &restored, &mut gates);
            return ineligible(
                candidate,
                unit.id.clone(),
                restored,
                gates,
                structure_reason,
            );
        }

        if let Some(reason) =
            self.assess_budgets_and_semantics(unit, &restored, options, &mut gates)
        {
            return ineligible(candidate, unit.id.clone(), restored, gates, reason);
        }

        candidate.rank.edit_cost = surface_edit_cost(&unit.text, &restored);
        candidate.rank.editorial_penalty = u32::try_from(
            crate::lint::lint_text_capped(&restored, MAX_EDITORIAL_RANKING_FINDINGS).len(),
        )
        .unwrap_or(u32::MAX);
        EvaluatedCandidate {
            assessment: CandidateAssessment {
                candidate_id: candidate.id.clone(),
                unit_id: candidate.unit_id.clone(),
                eligible: true,
                gates,
            },
            candidate: EligibleCandidate {
                generated: candidate,
                restored,
            },
            reason: None,
        }
    }

    fn assess_budgets_and_semantics(
        &self,
        unit: &RewriteUnit,
        restored: &str,
        options: &RewriteOptions,
        gates: &mut Vec<GateResult>,
    ) -> Option<ReasonCode> {
        if let Some((layout_gate, layout_reason)) =
            validate_layout_constraints(unit, restored, options)
        {
            let layout_passed = layout_gate.status == GateStatus::Pass;
            gates.push(layout_gate);
            if !layout_passed {
                return Some(layout_reason);
            }
        }

        if let Some((change_gate, change_reason)) = validate_change_budget(unit, restored, options)
        {
            let change_passed = change_gate.status == GateStatus::Pass;
            gates.push(change_gate);
            if !change_passed {
                return Some(change_reason);
            }
        }

        if options.mode != RewriteMode::Literal {
            let (meaning_gate, meaning_passed, meaning_reason) =
                crate::meaning_invariants::evaluate_meaning_invariants_gate(&unit.text, restored);
            gates.push(meaning_gate);
            if !meaning_passed {
                self.attach_claim_shadow(&unit.id, &unit.text, restored, gates);
                return Some(meaning_reason);
            }
        }

        let (semantic_gate, semantic_passed, semantic_reason) =
            self.semantic_gate(&unit.id, &unit.text, restored, options);
        gates.push(semantic_gate);
        self.attach_claim_shadow(&unit.id, &unit.text, restored, gates);
        if !semantic_passed {
            return Some(semantic_reason);
        }

        if options.mode == RewriteMode::Literal {
            let (touch_up_gate, touch_up_passed, touch_up_reason) =
                crate::meaning_invariants::evaluate_touch_up_invariants_gate(&unit.text, restored);
            gates.push(touch_up_gate);
            if !touch_up_passed {
                return Some(touch_up_reason);
            }
        }

        None
    }

    fn attach_claim_shadow(
        &self,
        unit_id: &RewriteUnitId,
        source: &str,
        candidate: &str,
        gates: &mut Vec<GateResult>,
    ) {
        if let Some(observer) = self.claim_shadow
            && let Some(gate) =
                crate::claim_shadow::shadow_gate(observer, unit_id, source, candidate)
        {
            gates.push(gate);
        }
    }

    fn semantic_gate(
        &self,
        unit_id: &RewriteUnitId,
        source: &str,
        candidate: &str,
        options: &RewriteOptions,
    ) -> (GateResult, bool, ReasonCode) {
        let semantic = self.semantic.evaluate(source, candidate, options.mode);
        if semantic.validate().is_err()
            || !crate::semantic::evidence_matches(&semantic, unit_id, source, candidate)
        {
            return invalid_semantic_gate();
        }
        let confidence_passed = semantic
            .confidence
            .is_some_and(|value| value >= options.minimum_semantic_confidence);
        let passed = semantic.status == GateStatus::Pass && confidence_passed;
        let status = if semantic.status == GateStatus::Pass && !confidence_passed {
            GateStatus::Uncertain
        } else {
            semantic.status
        };
        let reason = if status == GateStatus::Fail {
            ReasonCode::SemanticMismatch
        } else {
            ReasonCode::SemanticUncertain
        };
        let mut gate = GateResult {
            gate_id: SEMANTIC_GATE.to_owned(),
            gate_version: self.semantic.id().to_owned(),
            status,
            severity: Severity::Error,
            evidence: semantic
                .evidence
                .into_iter()
                .map(semantic_evidence)
                .collect(),
            confidence: semantic.confidence,
        };
        if !passed
            && gate
                .evidence
                .iter()
                .any(|item| item.code == "literal_tokens_changed")
        {
            attach_span_details(
                &mut gate,
                crate::span_report::literal_token_details(source, candidate),
            );
        }
        if gate.validate().is_err() {
            invalid_semantic_gate()
        } else {
            (gate, passed, reason)
        }
    }
}

fn reject_unprotected(
    candidate: GeneratedCandidate,
    unit: &RewriteUnit,
    options: &RewriteOptions,
    error: &ProtectionError,
    mut gates: Vec<GateResult>,
) -> EvaluatedCandidate {
    let mut gate = protection_failure(SENTINEL_GATE, error);
    if *error == ProtectionError::ProtectedOccurrenceCount
        && candidate.text_kind == CandidateTextKind::Raw
    {
        attach_span_details(
            &mut gate,
            crate::span_report::protection_details(
                &unit.text,
                &candidate.text,
                &options.protected_terms,
            ),
        );
    }
    gates.push(gate);
    ineligible(
        candidate,
        unit.id.clone(),
        String::new(),
        gates,
        protection_reason(error),
    )
}

fn annotate_structure_gate(
    gate: &mut GateResult,
    structure: StructureAssessment,
    source: &str,
    restored: &str,
) {
    if structure == StructureAssessment::Preserved {
        return;
    }
    let details = match structure {
        StructureAssessment::UnsafeText => crate::span_report::unsafe_details(source, restored),
        StructureAssessment::Changed => crate::span_report::structure_details(source, restored),
        StructureAssessment::Preserved => None,
    };
    attach_span_details(gate, details);
}

fn attach_span_details(gate: &mut GateResult, details: Option<GateEvidenceDetails>) {
    if let Some(details) = details
        && let Some(evidence) = gate.evidence.first_mut()
    {
        evidence.details = Some(details);
    }
}
