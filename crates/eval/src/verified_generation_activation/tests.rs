//! Unit tests for verified generation activation compiler and error surface.

use super::*;

#[test]
fn error_display_and_equality() {
    let variants = [
        (
            VerifiedGenerationActivationError::Cancelled,
            "verified generation activation was cancelled",
        ),
        (
            VerifiedGenerationActivationError::NotQualified,
            "generation activation requires a qualified record",
        ),
        (
            VerifiedGenerationActivationError::JoinAuthority,
            "generation activation live authority failed",
        ),
        (
            VerifiedGenerationActivationError::DerivationFailed,
            "generation activation contract derivation failed",
        ),
        (
            VerifiedGenerationActivationError::QualificationInvalidated,
            "generation qualification record has been invalidated",
        ),
        (
            VerifiedGenerationActivationError::Conflict,
            "generation activation conflicted with durable state",
        ),
        (
            VerifiedGenerationActivationError::DurableVerification,
            "generation activation durable verification failed",
        ),
    ];

    for (error, expected) in variants {
        assert_eq!(error, error);
        assert_eq!(error.to_string(), expected);
    }
}

#[test]
fn compiler_traits_and_debug() {
    let compiler = VerifiedGenerationActivationCompiler;
    let copy = compiler;
    assert_eq!(format!("{compiler:?}"), format!("{copy:?}"));
    assert!(format!("{compiler:?}").contains("VerifiedGenerationActivationCompiler"));
}
