//! Deterministic candidate check application service.

use rewrite_engine::{
    CancellationToken, CandidateGenerator, ChangeShare, ClaimShadowObserver, EngineError,
    LiteralSemanticEvaluator, ProtectionError, ProvidedCandidateGenerator, RewriteEngine,
    StructureAssessment, StructureValidator, StyleDistance, StyleSampleProfile, change_share,
};
use rewrite_text_adapter::{ParsedTextDocument, TextAdapter, TextAdapterError};
use rewrite_types::{
    ChangeBudget, Digest, EditLevel, LayoutConstraints, ReasonCode, RewriteMode, RewriteOptions,
    RewriteRecord, RewriteStatus, RewriteUnit,
};

use crate::{claim_extraction, source_inspection::MAX_CANDIDATE_CHECK_BYTES};

/// Owned input for the deterministic candidate-check workflow.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CandidateCheckRequest {
    /// Complete source bytes.
    pub source: Vec<u8>,
    /// Restored UTF-8 candidate text for the complete plain-text body.
    pub candidate: String,
    /// Exact caller-declared terms that must remain unchanged.
    pub protected_terms: Vec<String>,
    /// Optional layout constraints.
    pub layout: Option<LayoutConstraints>,
    /// Optional edit level.
    pub edit_level: Option<EditLevel>,
    /// Inclusive change-share limit. Absent means the share is reported only.
    pub max_change_percent: Option<u8>,
    /// Authorized samples pooled for a report-only style distance.
    pub style_samples: Option<StyleSampleProfile>,
}

impl CandidateCheckRequest {
    /// Creates a candidate check request with default layout and edit level.
    #[must_use]
    pub const fn new(source: Vec<u8>, candidate: String, protected_terms: Vec<String>) -> Self {
        Self {
            source,
            candidate,
            protected_terms,
            layout: None,
            edit_level: None,
            max_change_percent: None,
            style_samples: None,
        }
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

    /// Attaches an inclusive change-share budget.
    #[must_use]
    pub const fn with_change_budget(mut self, max_change_percent: u8) -> Self {
        self.max_change_percent = Some(max_change_percent);
        self
    }

    /// Attaches samples for a report-only style distance.
    ///
    /// The profile retains counts, not sample text. The distance cannot accept
    /// or reject the candidate.
    #[must_use]
    pub fn with_style_samples(mut self, samples: StyleSampleProfile) -> Self {
        self.style_samples = Some(samples);
        self
    }
}

/// Safe output and redacted audit record from candidate checking.
#[derive(Clone, Debug, PartialEq)]
pub struct CandidateCheckResult {
    /// Rewritten bytes, or the exact original bytes after abstention.
    pub output: Vec<u8>,
    /// Versioned transaction record without raw document content.
    pub record: RewriteRecord,
    /// Word and character change share of the candidate against the source.
    pub change: ChangeShare,
    /// Present only when the caller supplied authorized samples.
    pub style_distance: Option<StyleDistance>,
}

/// Operational application-service failure.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum AppError {
    /// Candidate exceeds the bounded plain-text workflow limit.
    #[error("candidate is {actual} bytes; the supported maximum is {maximum}")]
    CandidateTooLarge {
        /// Observed candidate length.
        actual: usize,
        /// Configured application limit.
        maximum: usize,
    },
    /// Plain-text ingestion or reconstruction failed.
    #[error(transparent)]
    TextAdapter(#[from] TextAdapterError),
    /// Rewrite-engine orchestration failed.
    #[error(transparent)]
    Engine(#[from] EngineError),
    /// Protected-value planning failed before grounded generation.
    #[error(transparent)]
    Protection(#[from] ProtectionError),
    /// Grounded candidate generation failed before validation.
    #[error(transparent)]
    Grounded(#[from] rewrite_grounded::GroundedError),
    /// No qualified local generation artifact is selected.
    #[error("grounded rewrite requires a selected qualified local artifact")]
    GroundedUnavailable,
    /// Only an inactive historical legacy v1 generation binding exists.
    #[error(
        "legacy v1 generation binding is inactive and deauthorized; a schema-20 qualified generation binding is required"
    )]
    GroundedLegacyBindingInactive,
    /// The active schema-20 generation binding's qualification was invalidated.
    #[error("active schema-20 generation binding has been invalidated")]
    GroundedBindingInvalidated,
    /// The active schema-20 generation binding failed integrity verification.
    #[error("active schema-20 generation binding failed integrity validation")]
    GroundedBindingCorrupt,
    /// Managed local generation requires Linux isolation and is unsupported on this host.
    #[error(
        "managed local generation requires Linux isolation and is unavailable on this host platform"
    )]
    GroundedUnsupportedPlatform,
    /// A schema-20 binding exists, but production runtime policy is unreviewed and
    /// no live generation operation authority is available.
    #[error(
        "grounded rewrite requires a reviewed production runtime policy and live generation operation authority"
    )]
    GroundedOperationAuthorityUnavailable,
    /// A requested artifact identity does not match the active generation binding.
    #[error("requested artifact is not the active qualified generation binding")]
    GroundedSelectionMismatch,
    /// A qualified generation artifact is selected, but no local runtime is attached.
    #[error("grounded rewrite requires an attached local runtime")]
    GroundedRuntimeUnavailable,
    /// The artifact repository could not be inspected for a generation binding.
    #[error("grounded rewrite could not inspect the artifact repository")]
    GroundedRepository,
    /// Independent claim extraction failed before an informational shadow join.
    #[error(transparent)]
    ClaimExtraction(#[from] claim_extraction::ClaimExtractionError),
}

/// Entry point for model-free validation of one supplied candidate.
#[derive(Clone, Copy, Debug, Default)]
pub struct CandidateCheckService;

impl CandidateCheckService {
    /// Checks one candidate under literal-mode fidelity policy.
    ///
    /// The original bytes are returned exactly whenever the engine abstains or
    /// final adapter verification fails.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] for unsupported input or an operational engine
    /// failure. Candidate policy rejection is returned as a successful abstention.
    pub fn check(request: CandidateCheckRequest) -> Result<CandidateCheckResult, AppError> {
        Self::check_with_cancellation(request, &CancellationToken::new())
    }

    /// Checks one candidate and observes cancellation before engine work.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] for unsupported input or an operational engine
    /// failure. Cancellation is a successful abstention.
    pub fn check_with_cancellation(
        request: CandidateCheckRequest,
        cancellation: &CancellationToken,
    ) -> Result<CandidateCheckResult, AppError> {
        Self::check_with_claim_shadow(request, cancellation, None)
    }

    /// Checks one candidate and records independently produced claim comparison.
    ///
    /// A present observer cannot authorize a rewrite. Literal-token failure
    /// still abstains, and a claim conflict cannot reject a candidate that
    /// already passed the hard gates.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] for unsupported input or an operational engine
    /// failure. Candidate policy rejection is returned as a successful abstention.
    pub fn check_with_claim_shadow(
        request: CandidateCheckRequest,
        cancellation: &CancellationToken,
        claim_shadow: Option<&dyn ClaimShadowObserver>,
    ) -> Result<CandidateCheckResult, AppError> {
        if request.candidate.len() > MAX_CANDIDATE_CHECK_BYTES {
            return Err(AppError::CandidateTooLarge {
                actual: request.candidate.len(),
                maximum: MAX_CANDIDATE_CHECK_BYTES,
            });
        }
        let parsed = TextAdapter::parse(&request.source)?;
        let candidate = if parsed.metadata().has_utf8_bom {
            strip_utf8_bom_prefix(&request.candidate)
        } else {
            request.candidate
        };
        let source_text = parsed
            .document()
            .rewrite_units
            .first()
            .map_or("", |unit| unit.text.as_str());
        let (change, style_distance) = if cancellation.is_cancelled() {
            (
                ChangeShare {
                    changed_token_pct: 0,
                    changed_char_pct: 0,
                    changed_word_count: 0,
                },
                None,
            )
        } else {
            let change = change_share(source_text, &candidate);
            let style_distance = if cancellation.is_cancelled() {
                None
            } else {
                request
                    .style_samples
                    .as_ref()
                    .map(|samples| samples.distance(source_text, &candidate))
            };
            (change, style_distance)
        };
        let generator = ProvidedCandidateGenerator::new(vec![candidate]);
        let mut options = RewriteOptions {
            mode: RewriteMode::Literal,
            protected_terms: request.protected_terms,
            layout: request.layout,
            edit_level: request.edit_level,
            ..RewriteOptions::default()
        };
        if let Some(max_change_percent) = request.max_change_percent {
            options.change_budget = Some(ChangeBudget { max_change_percent });
        }
        let mut result =
            run_plain_text_transaction(&parsed, &generator, &options, claim_shadow, cancellation)?;
        result.change = change;
        result.style_distance = style_distance;
        Ok(result)
    }
}

fn strip_utf8_bom_prefix(candidate: &str) -> String {
    candidate
        .strip_prefix('\u{FEFF}')
        .unwrap_or(candidate)
        .to_owned()
}

pub(crate) fn run_plain_text_transaction(
    parsed: &ParsedTextDocument,
    generator: &dyn CandidateGenerator,
    options: &RewriteOptions,
    claim_shadow: Option<&dyn ClaimShadowObserver>,
    cancellation: &CancellationToken,
) -> Result<CandidateCheckResult, AppError> {
    let structure = PlainTextStructure { parsed };
    let mut engine = RewriteEngine::new(generator, &LiteralSemanticEvaluator, &structure);
    if let Some(observer) = claim_shadow {
        engine = engine.with_claim_shadow(observer);
    }
    let outcome = engine.run(parsed.document(), options, cancellation)?;
    let proposed = TextAdapter::apply(parsed, &outcome.edits)?;
    let verification = TextAdapter::verify(parsed, &proposed, &outcome.edits);

    let (output, status, reason, selected_candidates) = if verification.valid {
        (
            proposed,
            outcome.status,
            outcome.reason,
            outcome.selected_candidates,
        )
    } else {
        (
            parsed.original().to_vec(),
            RewriteStatus::Abstained,
            Some(ReasonCode::ReassemblyVerification),
            Vec::new(),
        )
    };
    let record = RewriteRecord::new(
        parsed.document().document_id.clone(),
        parsed.document().source_digest.clone(),
        Digest::sha256(&output),
        status,
        reason,
        selected_candidates,
        outcome.assessments,
    );
    // Candidate check overwrites the share with the reviewed candidate. Other
    // transactions do not report a style distance.
    Ok(CandidateCheckResult {
        output,
        record,
        change: ChangeShare {
            changed_token_pct: 0,
            changed_char_pct: 0,
            changed_word_count: 0,
        },
        style_distance: None,
    })
}

struct PlainTextStructure<'a> {
    parsed: &'a ParsedTextDocument,
}

impl StructureValidator for PlainTextStructure<'_> {
    fn validate(&self, unit: &RewriteUnit, candidate: &str) -> StructureAssessment {
        if !TextAdapter::replacement_preserves_text_safety(&unit.text, candidate) {
            return StructureAssessment::UnsafeText;
        }
        if TextAdapter::replacement_preserves_structure(self.parsed, candidate) {
            StructureAssessment::Preserved
        } else {
            StructureAssessment::Changed
        }
    }
}

#[cfg(test)]
mod tests {
    use rewrite_types::{ReasonCode, RewriteStatus};

    use super::{
        AppError, CandidateCheckRequest, CandidateCheckService, MAX_CANDIDATE_CHECK_BYTES,
    };

    fn request(source: &[u8], candidate: &str) -> CandidateCheckRequest {
        CandidateCheckRequest::new(source.to_vec(), candidate.to_owned(), Vec::new())
    }

    #[test]
    fn accepts_punctuation_and_preserves_bom_and_newline() {
        let result = CandidateCheckService::check(request(
            b"\xEF\xBB\xBFHello world\r\n",
            "\u{feff}Hello, world!\r\n",
        ))
        .expect("valid deterministic request");
        assert_eq!(result.record.status, RewriteStatus::Rewritten);
        assert_eq!(result.output, b"\xEF\xBB\xBFHello, world!\r\n");
        assert_eq!(
            result.record.output_digest,
            rewrite_types::Digest::sha256(&result.output)
        );
    }

    #[test]
    fn changed_literal_abstains_with_exact_original() {
        let source = b"Version 2 costs $10.";
        let result = CandidateCheckService::check(request(source, "Version 3 costs $10."))
            .expect("candidate rejection is not an operational error");
        assert_eq!(result.record.status, RewriteStatus::Abstained);
        assert_eq!(
            result.record.reason,
            Some(ReasonCode::ProtectedValueChanged)
        );
        assert_eq!(result.output, source);
        assert_eq!(result.record.selected_candidates, []);
    }

    #[test]
    fn structural_change_abstains_with_exact_original() {
        let source = b"Hello\nworld\n";
        let result = CandidateCheckService::check(request(source, "Hello world\n"))
            .expect("candidate rejection is not an operational error");
        assert_eq!(result.record.reason, Some(ReasonCode::StructureChanged));
        assert_eq!(result.output, source);
    }

    #[test]
    fn empty_source_is_unchanged() {
        let result = CandidateCheckService::check(request(b"", "ignored"))
            .expect("empty UTF-8 is supported");
        assert_eq!(
            result.record.status,
            RewriteStatus::UnchangedNoEligibleContent
        );
        assert_eq!(result.output, [] as [u8; 0]);
    }

    #[test]
    fn rejects_invalid_utf8() {
        let error = CandidateCheckService::check(request(b"a\xFF", "a"))
            .expect_err("invalid UTF-8 must not enter the engine");
        assert!(matches!(error, AppError::TextAdapter(_)));
    }

    #[test]
    fn rejects_unsafe_control_with_exact_original() {
        let source = b"Hello world";
        let result = CandidateCheckService::check(request(source, "Hello\u{1b} world"))
            .expect("unsafe candidate is a policy rejection");
        assert_eq!(result.record.reason, Some(ReasonCode::UnsafeText));
        assert_eq!(result.output, source);
    }

    #[test]
    fn protected_literals_reject_extensions_and_leading_decimal_changes() {
        let cases = [
            (
                "See https://example.com now",
                "See https://example.com/ now",
            ),
            ("Pay 10 now", "Pay $10 now"),
            ("Rate 50 now", "Rate 50% now"),
            ("Value is .5.", "Value is 5."),
            ("Pay 10 now", "Pay 10.0 now"),
        ];
        for (source, candidate) in cases {
            let result = CandidateCheckService::check(request(source.as_bytes(), candidate))
                .expect("policy rejection is not an operational error");
            assert_eq!(
                result.record.reason,
                Some(ReasonCode::ProtectedValueChanged),
                "{source} -> {candidate}"
            );
            assert_eq!(result.output, source.as_bytes());
        }
    }

    #[test]
    fn trailing_url_punctuation_may_change() {
        let source = b"See https://example.com.";
        let result = CandidateCheckService::check(request(source, "See https://example.com!"))
            .expect("URL wrapper punctuation is eligible");
        assert_eq!(result.record.status, RewriteStatus::Rewritten);
        assert_eq!(result.output, b"See https://example.com!");
    }

    #[test]
    fn protection_occurrence_overflow_is_a_limit_error() {
        use rewrite_engine::{EngineError, MAX_PROTECTED_OCCURRENCES, ProtectionError};

        let source = "1 ".repeat(MAX_PROTECTED_OCCURRENCES + 1);
        let error = CandidateCheckService::check(request(source.as_bytes(), &source))
            .expect_err("occurrence overflow must not enter a rewrite decision");
        assert!(matches!(
            error,
            AppError::Engine(EngineError::Protection(ProtectionError::ResourceLimit))
        ));
    }

    #[test]
    fn cancelled_check_abstains_without_rewriting() {
        use rewrite_types::CancellationToken;

        let cancellation = CancellationToken::new();
        cancellation.cancel();
        let result = CandidateCheckService::check_with_cancellation(
            request(b"Hello world", "Hello, world!"),
            &cancellation,
        )
        .expect("cancellation is a policy outcome");
        assert_eq!(result.record.status, RewriteStatus::Abstained);
        assert_eq!(result.record.reason, Some(ReasonCode::Cancelled));
        assert_eq!(result.output, b"Hello world");
    }

    #[test]
    fn rejects_oversized_candidate() {
        let error = CandidateCheckService::check(request(
            b"short",
            &"a".repeat(MAX_CANDIDATE_CHECK_BYTES + 1),
        ))
        .expect_err("candidate limit is enforced");
        assert!(matches!(error, AppError::CandidateTooLarge { .. }));
    }

    #[test]
    fn layout_character_budget_overflow_abstains_with_exact_original() {
        use rewrite_types::{CharacterBudget, LayoutConstraints};

        let source = b"Short headline";
        let layout = LayoutConstraints {
            character_budget: Some(CharacterBudget {
                min_characters: None,
                max_characters: Some(10),
                max_expansion_percent: None,
            }),
            line_budget: None,
        };
        let request = CandidateCheckRequest::new(
            source.to_vec(),
            "A much longer candidate headline".to_owned(),
            Vec::new(),
        )
        .with_layout(Some(layout));
        let result = CandidateCheckService::check(request).expect("layout check abstains safely");
        assert_eq!(result.record.status, RewriteStatus::Abstained);
        assert_eq!(
            result.record.reason,
            Some(ReasonCode::CharacterBudgetExceeded)
        );
        assert_eq!(result.output, source);
    }

    #[test]
    fn layout_line_preservation_abstains_with_exact_original() {
        use rewrite_types::{LayoutConstraints, LineBudget};

        let source = b"Line one\nLine two\n";
        let layout = LayoutConstraints {
            character_budget: None,
            line_budget: Some(LineBudget {
                max_lines: Some(1),
                preserve_line_count: false,
            }),
        };
        let request = CandidateCheckRequest::new(
            source.to_vec(),
            "Line one\nLine two\n".to_owned(),
            Vec::new(),
        )
        .with_layout(Some(layout));
        let result =
            CandidateCheckService::check(request).expect("line budget check abstains safely");
        assert_eq!(result.record.status, RewriteStatus::Abstained);
        assert_eq!(result.record.reason, Some(ReasonCode::LineBudgetExceeded));
        assert_eq!(result.output, source);
    }

    #[test]
    fn change_budget_reports_share_and_style_distance_cannot_accept() {
        use rewrite_engine::StyleSampleProfile;

        let (source, small) = case_edit(2);
        let (_, large) = case_edit(10);
        let accepted = CandidateCheckService::check(
            CandidateCheckRequest::new(source.as_bytes().to_vec(), small, Vec::new())
                .with_change_budget(2)
                .with_style_samples(StyleSampleProfile::from_samples(["qxsampletokenqx"])),
        )
        .expect("two percent case edit passes");
        assert_eq!(accepted.record.status, RewriteStatus::Rewritten);
        assert!(accepted.record.reason.is_none());
        assert_eq!(accepted.change.changed_token_pct, 2);
        assert_eq!(accepted.change.changed_char_pct, 2);
        let style = accepted.style_distance.expect("samples were supplied");
        assert!(style.source_distance > 0);
        let encoded = format!("{style:?}");
        assert!(!encoded.contains("qxsampletokenqx"));

        let rejected = CandidateCheckService::check(
            CandidateCheckRequest::new(source.as_bytes().to_vec(), large, Vec::new())
                .with_change_budget(2)
                .with_style_samples(StyleSampleProfile::from_samples([source.as_str()])),
        )
        .expect("ten percent case edit abstains");
        assert_eq!(rejected.record.status, RewriteStatus::Abstained);
        assert_eq!(
            rejected.record.reason,
            Some(ReasonCode::ChangeBudgetExceeded)
        );
        assert_eq!(rejected.output, source.as_bytes());
        assert_eq!(rejected.change.changed_token_pct, 10);

        let lexical = CandidateCheckService::check(
            CandidateCheckRequest::new(b"word word".to_vec(), "word bird".to_owned(), Vec::new())
                .with_style_samples(StyleSampleProfile::from_samples(["word bird"])),
        )
        .expect("lexical change still abstains");
        assert_eq!(lexical.record.status, RewriteStatus::Abstained);
        assert_eq!(lexical.record.reason, Some(ReasonCode::SemanticUncertain));
        assert!(lexical.style_distance.is_some());
    }

    fn case_edit(changes: usize) -> (String, String) {
        let mut source = String::new();
        let mut candidate = String::new();
        for index in 0..100 {
            if index > 0 {
                source.push(' ');
                candidate.push(' ');
            }
            source.push_str("word");
            if index < changes {
                candidate.push_str("Word");
            } else {
                candidate.push_str("word");
            }
        }
        (source, candidate)
    }
}
