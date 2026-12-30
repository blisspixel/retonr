use std::{
    future::Future,
    path::Path,
    task::{Context, Poll, Waker},
    time::Instant,
};

use rewrite_engine::{
    ClaimShadowObserver, PreparedCandidateGenerator, ProtectedKind, ProtectionError,
    ProtectionPlan, validate_rewrite_options,
};
#[cfg(any(test, feature = "test-support"))]
use rewrite_grounded::{GROUNDED_POLICY_SCHEMA_VERSION, GroundedPolicy};
use rewrite_grounded::{
    GroundedError, GroundedRequest, GroundedSentinel, GroundedSentinelKind, GroundedStrategy,
    GroundedTrace,
};
use rewrite_inference::{
    ConformanceInferenceBackend, InferenceBackend, InferenceErrorKind, OperationContext,
};
#[cfg(any(test, feature = "test-support"))]
use rewrite_inference::{ReasoningPolicy, SamplingParameters, candidate_output_contract};
use rewrite_model::ArtifactId;
use rewrite_model_store::VerifiedActiveGenerationBindingSnapshot;
use rewrite_text_adapter::{ParsedTextDocument, TextAdapter};
use rewrite_types::{
    CancellationToken, EditLevel, GENERATION_PROVENANCE_SCHEMA_VERSION, GeneratedCandidate,
    GenerationProvenance, GenerationRuntimeProvenance, GenerationUsageProvenance,
    LayoutConstraints, MARKING_ASSURANCE_UNRESOLVED, RewriteMode, RewriteOptions, RewriteRecord,
    RewriteUnitId,
};

use crate::{
    AppError, ArtifactRepository, ArtifactRepositoryErrorKind, CandidateCheckResult,
    ClaimExtractionContext, ClaimExtractionError, ClaimShadowJoinBinding, ClaimShadowJoinService,
    PreparedClaimShadowSet, Schema20ActiveGenerationState, run_plain_text_transaction,
};

/// Owned plain-text input for grounded local rewriting.
#[derive(Clone, Debug, PartialEq)]
pub struct GroundedRewriteRequest {
    /// Complete source bytes.
    pub source: Vec<u8>,
    /// Exact caller-declared terms that must remain unchanged.
    pub protected_terms: Vec<String>,
    /// Requested rewrite strength.
    pub mode: RewriteMode,
    /// Explicit style context, or an empty string when unavailable.
    pub style_context: String,
    /// Optional extractor binding for informational shadow comparison.
    ///
    /// Absence, backend unavailability, or incomplete extraction leaves the
    /// hard gates unchanged. A recorded conflict cannot reject a candidate.
    pub claim_shadow: Option<ClaimShadowJoinBinding>,
    /// Optional layout constraints.
    pub layout: Option<LayoutConstraints>,
    /// Optional edit level.
    pub edit_level: Option<EditLevel>,
}

impl GroundedRewriteRequest {
    /// Creates a new grounded rewrite request with default layout and edit level.
    #[must_use]
    pub const fn new(
        source: Vec<u8>,
        protected_terms: Vec<String>,
        mode: RewriteMode,
        style_context: String,
    ) -> Self {
        Self {
            source,
            protected_terms,
            mode,
            style_context,
            claim_shadow: None,
            layout: None,
            edit_level: None,
        }
    }

    /// Attaches an informational claim-shadow extractor binding.
    #[must_use]
    pub fn with_claim_shadow(mut self, claim_shadow: Option<ClaimShadowJoinBinding>) -> Self {
        self.claim_shadow = claim_shadow;
        self
    }

    /// Attaches layout constraints.
    #[must_use]
    pub fn with_layout(mut self, layout: Option<LayoutConstraints>) -> Self {
        self.layout = layout;
        self
    }

    /// Attaches an edit level.
    #[must_use]
    pub const fn with_edit_level(mut self, edit_level: Option<EditLevel>) -> Self {
        self.edit_level = edit_level;
        self
    }
}

/// Safe transaction result with any redacted generation provenance in its record.
#[derive(Clone, Debug, PartialEq)]
pub struct GroundedRewriteResult {
    /// Rewritten bytes, or the exact original bytes after abstention.
    pub output: Vec<u8>,
    /// Common versioned transaction record without raw content.
    pub record: RewriteRecord,
}

/// Product prompt used by the in-process fake-backend conformance path.
pub const CONFORMANCE_PROMPT_TEMPLATE: &str = "Rewrite conservatively and preserve every sentinel.";

/// Recovered generation binding attached to in-process fake-backend conformance.
pub struct AttachedConformanceRewrite {
    strategy: GroundedStrategy,
    backend: ConformanceInferenceBackend,
}

impl AttachedConformanceRewrite {
    /// Constructs an in-process fake-backend conformance runner strictly for
    /// tests and explicit conformance harnesses.
    ///
    /// Production code never invokes this seam and never accepts synthetic
    /// fixtures or legacy v1 generation bindings.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] when the grounded policy or conformance backend
    /// binding fails validation.
    #[cfg(any(test, feature = "test-support"))]
    pub fn for_conformance_test(
        artifact_id: ArtifactId,
        artifact_digest: rewrite_types::Digest,
        runtime: rewrite_model::RuntimeIdentity,
        source_byte_limit: u64,
        context_token_limit: u32,
    ) -> Result<Self, AppError> {
        let output = candidate_output_contract();
        let prompt_template = CONFORMANCE_PROMPT_TEMPLATE.to_owned();
        let strategy = GroundedStrategy::new(GroundedPolicy {
            schema_version: GROUNDED_POLICY_SCHEMA_VERSION,
            artifact_id: artifact_id.clone(),
            artifact_digest: artifact_digest.clone(),
            prompt_template_digest: rewrite_types::Digest::sha256(prompt_template.as_bytes()),
            prompt_template,
            output,
            candidate_count: 1,
            source_byte_limit,
            input_byte_limit: source_byte_limit.saturating_add(8_192),
            context_token_limit,
            output_token_limit: 256,
            candidate_byte_limit: source_byte_limit,
            sampling: SamplingParameters {
                temperature: 0.0,
                top_p: 1.0,
                seed: Some(1),
            },
            reasoning: ReasoningPolicy::Disabled,
        })?;
        let backend =
            ConformanceInferenceBackend::bind(artifact_id, artifact_digest, runtime, None)
                .map_err(|_| AppError::GroundedRuntimeUnavailable)?;
        Ok(Self { strategy, backend })
    }

    /// Returns the bound in-process fake backend.
    #[must_use]
    pub fn backend(&self) -> &dyn InferenceBackend {
        &self.backend
    }

    /// Returns the recovered generation artifact bound to this path.
    #[must_use]
    pub fn artifact_id(&self) -> &ArtifactId {
        &self.strategy.policy().artifact_id
    }

    /// Runs grounded generation and the common gates without starting a runtime.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] for invalid input, backend failure, or engine failure.
    pub fn rewrite(
        &self,
        request: GroundedRewriteRequest,
        cancellation: &CancellationToken,
        deadline: Option<Instant>,
    ) -> Result<GroundedRewriteResult, AppError> {
        let service = GroundedRewriteService::new(self.strategy.clone(), &self.backend);
        block_ready(service.rewrite(request, cancellation, deadline))
    }
}

/// Current grounded-rewrite selection.
pub struct GroundedRewriteSelection;

impl GroundedRewriteSelection {
    /// Requires a selected qualified local generation artifact.
    ///
    /// When no repository is supplied this fails closed. It does not start a
    /// runtime, access the network, or invent a production backend.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::GroundedUnavailable`].
    pub const fn require_selected() -> Result<(), AppError> {
        Err(AppError::GroundedUnavailable)
    }

    /// Evaluates schema-20 active generation preflight and fails closed until a
    /// live generation operation authority exists on a supported host platform.
    ///
    /// Production paths never start an unreviewed runtime, accept synthetic
    /// fixtures, or promote historical legacy v1 generation bindings.
    ///
    /// # Errors
    ///
    /// Returns:
    /// - [`AppError::GroundedUnavailable`] when no schema-20 active binding
    ///   exists and no legacy v1 binding is present,
    /// - [`AppError::GroundedLegacyBindingInactive`] when no schema-20 active
    ///   binding exists and only an inactive legacy v1 binding is present,
    /// - [`AppError::GroundedBindingInvalidated`] when the schema-20 binding's
    ///   qualification has been invalidated,
    /// - [`AppError::GroundedBindingCorrupt`] when the schema-20 binding failed
    ///   cross-table integrity verification,
    /// - [`AppError::GroundedSelectionMismatch`] when a requested artifact
    ///   identity disagrees with the active binding,
    /// - [`AppError::GroundedUnsupportedPlatform`] on non-Linux hosts where
    ///   managed Linux isolation is unavailable,
    /// - [`AppError::GroundedOperationAuthorityUnavailable`] when a valid
    ///   schema-20 binding exists on Linux but production runtime policy is
    ///   unreviewed and no live operation authority is attached,
    /// - [`AppError::GroundedRepository`] when the repository cannot be opened.
    pub fn require_ready(
        data_directory: Option<&Path>,
        requested: Option<&ArtifactId>,
    ) -> Result<AttachedConformanceRewrite, AppError> {
        let _snapshot = Self::select(data_directory, requested)?;
        #[cfg(not(target_os = "linux"))]
        {
            Err(AppError::GroundedUnsupportedPlatform)
        }
        #[cfg(target_os = "linux")]
        {
            Err(AppError::GroundedOperationAuthorityUnavailable)
        }
    }

    /// Cold-loads the active schema-20 generation binding without attaching a runtime.
    ///
    /// Historical legacy v1 generation bindings are reported as inactive and
    /// never returned as active generation authority.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] when no schema-20 binding is active, only an inactive
    /// legacy v1 binding exists, the schema-20 binding is invalidated or corrupt,
    /// the requested identity disagrees, or the repository cannot be inspected.
    pub fn select(
        data_directory: Option<&Path>,
        requested: Option<&ArtifactId>,
    ) -> Result<VerifiedActiveGenerationBindingSnapshot, AppError> {
        let Some(data_directory) = data_directory else {
            return if requested.is_some() {
                Err(AppError::GroundedSelectionMismatch)
            } else {
                Err(AppError::GroundedUnavailable)
            };
        };
        let repository =
            ArtifactRepository::new(data_directory).map_err(|_| AppError::GroundedRepository)?;
        let inspection = match repository.inspect_generation_binding() {
            Ok(inspection) => inspection,
            Err(error) if error.kind() == ArtifactRepositoryErrorKind::NotInitialized => {
                return if requested.is_some() {
                    Err(AppError::GroundedSelectionMismatch)
                } else {
                    Err(AppError::GroundedUnavailable)
                };
            }
            Err(_) => return Err(AppError::GroundedRepository),
        };
        match inspection.schema_20 {
            Schema20ActiveGenerationState::Active(snapshot) => {
                if requested.is_some_and(|artifact_id| {
                    artifact_id != snapshot.generation_system().model_artifact_id()
                }) {
                    Err(AppError::GroundedSelectionMismatch)
                } else {
                    Ok(*snapshot)
                }
            }
            Schema20ActiveGenerationState::Absent => {
                match (inspection.legacy_v1_generation, requested) {
                    (Some(legacy), Some(artifact_id)) if artifact_id == &legacy.artifact_id => {
                        Err(AppError::GroundedLegacyBindingInactive)
                    }
                    (Some(_), None) => Err(AppError::GroundedLegacyBindingInactive),
                    (_, Some(_)) => Err(AppError::GroundedSelectionMismatch),
                    (None, None) => Err(AppError::GroundedUnavailable),
                }
            }
            Schema20ActiveGenerationState::Invalidated { .. } => {
                Err(AppError::GroundedBindingInvalidated)
            }
            Schema20ActiveGenerationState::Corrupt => Err(AppError::GroundedBindingCorrupt),
        }
    }

    /// Validates one plain-text source without generating candidates.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::TextAdapter`] when the source is not a supported
    /// UTF-8 document.
    pub fn validate_source(source: &[u8]) -> Result<(), AppError> {
        TextAdapter::parse(source)?;
        Ok(())
    }
}

/// Application service joining grounded generation to the common validation path.
pub struct GroundedRewriteService<'a> {
    strategy: GroundedStrategy,
    backend: &'a dyn InferenceBackend,
}

impl<'a> GroundedRewriteService<'a> {
    /// Creates a service from an already validated strategy and backend port.
    #[must_use]
    pub const fn new(strategy: GroundedStrategy, backend: &'a dyn InferenceBackend) -> Self {
        Self { strategy, backend }
    }

    /// Generates candidates and applies output only after the common gates pass.
    ///
    /// Cancellation returns the original bytes with a cancelled abstention. Other
    /// backend failures remain operational errors and never produce output bytes.
    /// An optional claim-shadow binding records independently produced comparison
    /// without changing hard-gate eligibility.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] for invalid input or policy, backend failure, engine
    /// failure, adapter failure, or an invalid claim-shadow binding. Candidate
    /// rejection is a successful abstention.
    pub async fn rewrite(
        &self,
        request: GroundedRewriteRequest,
        cancellation: &CancellationToken,
        deadline: Option<Instant>,
    ) -> Result<GroundedRewriteResult, AppError> {
        let parsed = TextAdapter::parse(&request.source)?;
        let options = RewriteOptions {
            mode: request.mode,
            protected_terms: request.protected_terms,
            layout: request.layout,
            edit_level: request.edit_level,
            ..RewriteOptions::default()
        };
        validate_rewrite_options(&options)?;
        let Some(unit) = parsed.document().rewrite_units.first() else {
            return empty_transaction(&parsed, &options, cancellation);
        };
        let protection = match ProtectionPlan::build(&unit.text, &options.protected_terms) {
            Ok(protection) => protection,
            Err(
                ProtectionError::ReservedTokenInSource | ProtectionError::AmbiguousSurfaceMapping,
            ) => {
                return empty_transaction(&parsed, &options, cancellation);
            }
            Err(error) => return Err(error.into()),
        };
        let (masked_source, protected_values) = protection.clone().into_parts();
        let strategy_request = GroundedRequest {
            unit_id: unit.id.clone(),
            masked_source,
            sentinels: protected_values
                .into_iter()
                .map(|value| GroundedSentinel {
                    token: value.token,
                    kind: map_protected_kind(value.kind),
                })
                .collect(),
            mode: request.mode,
            style_context: request.style_context,
        };
        let generation = match self
            .strategy
            .generate(
                &strategy_request,
                self.backend,
                OperationContext::new(cancellation, deadline),
            )
            .await
        {
            Ok(generation) => generation,
            Err(error) if is_cancelled(&error) => {
                return cancelled_transaction(&parsed, Vec::new(), &options, None);
            }
            Err(error) => return Err(error.into()),
        };
        let shadow = match prepare_claim_shadow(
            self.backend,
            request.claim_shadow.as_ref(),
            unit.id.clone(),
            &unit.text,
            &protection,
            &generation.candidates,
            cancellation,
            deadline,
        )
        .await
        {
            Ok(shadow) => shadow,
            Err(ClaimExtractionError::Cancelled) => {
                return cancelled_transaction(
                    &parsed,
                    generation.candidates,
                    &options,
                    Some(generation.trace),
                );
            }
            Err(error) => return Err(error.into()),
        };
        let generator = PreparedCandidateGenerator::new(generation.candidates);
        let transaction = run_plain_text_transaction(
            &parsed,
            &generator,
            &options,
            shadow
                .as_ref()
                .map(|observer| observer as &dyn ClaimShadowObserver),
            cancellation,
        )?;
        Ok(with_trace(transaction, Some(generation.trace)))
    }
}

fn empty_transaction(
    parsed: &ParsedTextDocument,
    options: &RewriteOptions,
    cancellation: &CancellationToken,
) -> Result<GroundedRewriteResult, AppError> {
    let generator = PreparedCandidateGenerator::new(Vec::new());
    let transaction = run_plain_text_transaction(parsed, &generator, options, None, cancellation)?;
    Ok(with_trace(transaction, None))
}

fn cancelled_transaction(
    parsed: &ParsedTextDocument,
    candidates: Vec<GeneratedCandidate>,
    options: &RewriteOptions,
    trace: Option<GroundedTrace>,
) -> Result<GroundedRewriteResult, AppError> {
    let cancelled = CancellationToken::new();
    cancelled.cancel();
    let generator = PreparedCandidateGenerator::new(candidates);
    let transaction = run_plain_text_transaction(parsed, &generator, options, None, &cancelled)?;
    Ok(with_trace(transaction, trace))
}

#[expect(
    clippy::too_many_arguments,
    reason = "the helper binds one optional shadow join after generation"
)]
async fn prepare_claim_shadow(
    backend: &dyn InferenceBackend,
    binding: Option<&ClaimShadowJoinBinding>,
    unit_id: RewriteUnitId,
    source: &str,
    protection: &ProtectionPlan,
    candidates: &[GeneratedCandidate],
    cancellation: &CancellationToken,
    deadline: Option<Instant>,
) -> Result<Option<PreparedClaimShadowSet>, ClaimExtractionError> {
    let Some(binding) = binding else {
        return Ok(None);
    };
    let restored: Vec<String> = candidates
        .iter()
        .filter_map(|candidate| protection.restore(&candidate.text).ok())
        .collect();
    let set = ClaimShadowJoinService::new(backend)
        .prepare_for_candidates(
            binding,
            unit_id,
            source,
            restored.iter().map(String::as_str),
            ClaimExtractionContext {
                cancellation,
                deadline,
            },
        )
        .await?;
    if set.is_empty() {
        Ok(None)
    } else {
        Ok(Some(set))
    }
}

const fn map_protected_kind(kind: ProtectedKind) -> GroundedSentinelKind {
    match kind {
        ProtectedKind::DeclaredTerm => GroundedSentinelKind::DeclaredTerm,
        ProtectedKind::Url => GroundedSentinelKind::Url,
        ProtectedKind::Email => GroundedSentinelKind::Email,
        ProtectedKind::Number => GroundedSentinelKind::Number,
    }
}

fn block_ready<T>(future: impl Future<Output = T>) -> T {
    let mut future = std::pin::pin!(future);
    let waker = Waker::noop();
    let mut context = Context::from_waker(waker);
    match future.as_mut().poll(&mut context) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("conformance-backed rewrite must complete immediately"),
    }
}

fn is_cancelled(error: &GroundedError) -> bool {
    matches!(
        error,
        GroundedError::Discovery(error) | GroundedError::Generation(error)
            if error.kind == InferenceErrorKind::Cancelled
    )
}

fn with_trace(
    mut transaction: CandidateCheckResult,
    trace: Option<GroundedTrace>,
) -> GroundedRewriteResult {
    if let Some(trace) = trace {
        transaction.record = transaction.record.with_generation(map_trace(trace));
    }
    GroundedRewriteResult {
        output: transaction.output,
        record: transaction.record,
    }
}

fn map_trace(trace: GroundedTrace) -> GenerationProvenance {
    GenerationProvenance {
        schema_version: GENERATION_PROVENANCE_SCHEMA_VERSION,
        strategy_id: trace.strategy_id,
        runtime: GenerationRuntimeProvenance {
            backend: trace.runtime.backend,
            version: trace.runtime.version,
            digest: trace.runtime.digest,
        },
        artifact_id: trace.artifact_id.digest().clone(),
        artifact_digest: trace.artifact_digest,
        prompt_template_digest: trace.prompt_template_digest,
        input_digest: trace.input_digest,
        output_schema_digest: trace.output_schema_digest,
        candidate_count: trace.candidate_count,
        usage: GenerationUsageProvenance {
            input_tokens: trace.usage.input_tokens,
            output_tokens: trace.usage.output_tokens,
            generation_micros: trace.usage.generation_micros,
        },
        marking_assurance: Some(MARKING_ASSURANCE_UNRESOLVED.to_owned()),
    }
}

#[cfg(test)]
mod tests;
