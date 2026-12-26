//! Deterministic rewrite planning, validation, selection, and abstention.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod change_share;
mod claim_comparison;
mod claim_shadow;
mod engine;
#[cfg(test)]
#[path = "engine_cancellation_tests.rs"]
mod engine_cancellation_tests;
#[cfg(test)]
#[path = "engine_layout_tests.rs"]
mod engine_layout_tests;
#[cfg(test)]
#[path = "engine_test_support.rs"]
mod engine_test_support;
#[cfg(test)]
#[path = "engine_tests.rs"]
mod engine_tests;
mod generator;
mod links;
pub mod lint;
mod meaning_invariants;
mod policy;
mod protection;
#[cfg(test)]
mod protection_tests;
#[cfg(test)]
mod scope_tests;
mod selection;
mod semantic;
#[cfg(test)]
mod semantic_binding_tests;
mod span_report;
mod structure;
mod style_observation;

pub use change_share::{ChangeShare, change_share};
pub use claim_comparison::{ClaimComparisonError, ClaimEvidenceComparator};
pub use claim_shadow::ClaimShadowObserver;
pub use engine::{
    EngineError, EngineOutcome, MAX_GENERATED_CANDIDATES, MAX_GENERATED_TEXT_BYTES, RewriteEngine,
};
pub use generator::{
    CandidateGenerator, GenerationError, GenerationRequest, PreparedCandidateGenerator,
    ProvidedCandidateGenerator,
};
pub use links::{
    LINK_RULE_CATALOG_VERSION, LinkCleanGroup, LinkCleanReport, LinkCleanScope, LinkError,
    LinkInventory, LinkParameter, LinkRuleCatalogEntry, LinkSkip, SIGNED_QUERY_REASON,
    SignatureIndicatorEntry, clean_links, inventory_links, link_rule_catalog,
    signed_query_indicators,
};
pub use meaning_invariants::{
    ClaimComparisonSemanticEvaluator, MEANING_INVARIANTS_GATE, MeaningInvariantReport,
    MeaningInvariantViolationKind, check_meaning_invariants, check_touch_up_invariants,
};
pub use policy::validate_rewrite_options;
pub use protection::{
    MAX_PROTECTED_OCCURRENCES, MAX_PROTECTED_TERM_BYTES, MAX_PROTECTED_TERM_TOTAL_BYTES,
    MAX_PROTECTED_TERMS, MAX_PROTECTED_TEXT_BYTES, ProtectedKind, ProtectedValue, ProtectionError,
    ProtectionPlan,
};
pub use rewrite_types::CancellationToken;
pub use selection::select_best;
pub use semantic::{LiteralSemanticEvaluator, SemanticEvaluator};
pub use structure::{StructureAssessment, StructureValidator};
pub use style_observation::{
    STYLE_DISTANCE_NOTICE, StyleDistance, StyleFeature, StyleSampleProfile,
};
