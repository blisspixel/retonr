//! Stable domain contracts shared by every product interface.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod bounded_serde;
mod cancellation;
mod claim;
mod claim_comparison;
mod digest;
mod document;
mod extractor;
mod lint;
pub mod profile;
mod record;
mod rewrite;
mod text_safety;
mod validation;

pub use cancellation::{CancellationToken, Cancelled};
pub use claim::{
    CLAIM_CONFIDENCE_PARTS_PER_MILLION, CLAIM_EVIDENCE_SCHEMA_VERSION, ClaimEvidence,
    ClaimEvidenceError, ClaimEvidenceSet, ClaimExtractionStatus, ClaimModality, ClaimPolarity,
    MAX_CLAIMS_PER_UNIT, MAX_EVIDENCE_SPANS_PER_CLAIM, MAX_EXTRACTOR_ID_BYTES,
};
pub use claim_comparison::{
    CLAIM_COMPARATOR_VERSION, CLAIM_COMPARISON_SCHEMA_VERSION, ClaimComparisonCounts,
    ClaimComparisonEvidence,
};
pub use digest::{Digest, DigestError};
pub use document::{
    DocumentError, DocumentId, DocumentIr, IdentifierError, MediaType, RewriteUnit, RewriteUnitId,
    SourceSpan, SpanError, StructuralFingerprint,
};
pub use extractor::{
    EXTRACTOR_MANIFEST_SCHEMA_VERSION, ExtractorManifest, ExtractorManifestError,
    MAX_EXTRACTOR_MANIFEST_JSON_BYTES,
};
pub use lint::{
    EditorialComparison, EditorialFinding, FindingSpan, ProposedAction, ProposedActionKind,
};
pub use profile::{
    BRAND_CONSTRAINT_PROFILE_SCHEMA_VERSION, BrandConstraintProfile, CopyRules, DirectnessLevel,
    EDITORIAL_BRIEF_SCHEMA_VERSION, EditorialBrief, FormalityLevel,
    PERSONAL_VOICE_PROFILE_SCHEMA_VERSION, PersonalVoiceProfile, ProfileValidationError,
    VocabularyPreference,
};
pub use record::{
    GENERATION_PROVENANCE_SCHEMA_VERSION, GenerationProvenance, GenerationRuntimeProvenance,
    GenerationUsageProvenance, MARKING_ASSURANCE_UNRESOLVED, REWRITE_RECORD_SCHEMA_VERSION,
    RewriteRecord,
};
pub use rewrite::{
    AcceptedEdit, Atomicity, CandidateId, CandidateIdError, CandidateRank, CandidateTextKind,
    ChangeBudget, CharacterBudget, EditLevel, GeneratedCandidate, LayoutConstraints, LineBudget,
    PlannedUnit, ReasonCode, RewriteMode, RewriteOptions, RewriteStatus, TransformationPlan,
};
pub use text_safety::{
    TextSafetyFault, first_text_safety_fault, is_bidi_mark, is_hard_unsafe_text_character,
    is_other_invisible_mark, is_retained_invisible_character, is_tag_character,
    is_variation_selector, is_zero_width_mark, replacement_preserves_text_safety,
};
pub use validation::{
    CandidateAssessment, EvidenceContractError, GateEvidence, GateEvidenceDetails, GateResult,
    GateStatus, InvariantEvidenceSummary, MAX_GATE_EVIDENCE_CODE_BYTES,
    MAX_GATE_EVIDENCE_MESSAGE_BYTES, MAX_GATES_PER_CANDIDATE, MAX_SEMANTIC_EVIDENCE_ITEMS,
    MAX_SPAN_FAILURES, SemanticAssessment, SemanticEvidence, SemanticEvidenceCode,
    SemanticEvidenceDetails, Severity, SpanChange, SpanFailure, TextPoint,
};

/// Current schema version for in-memory and serialized prototype contracts.
pub const SCHEMA_VERSION: u32 = 1;
