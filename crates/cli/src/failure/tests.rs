use std::process::ExitCode;

use rewrite_app::{AppError, EngineError, ProtectionError};

use super::{InputRole, RunFailure};
use crate::contract::{
    CommandName, EXIT_CANCELLED, EXIT_COMPATIBILITY, EXIT_OPERATIONAL, EXIT_POLICY, ErrorBody,
    ErrorCategory, ErrorCode,
};

#[test]
fn check_read_classifies_limit_and_missing_inputs() {
    let limit = RunFailure::check_read(&std::io::Error::new(
        std::io::ErrorKind::InvalidData,
        "input exceeds the supported byte limit",
    ));
    assert_eq!(limit.command, CommandName::Check);
    assert_eq!(
        limit.body,
        ErrorBody::new(
            ErrorCategory::Compatibility,
            ErrorCode::ResourceLimitExceeded,
            false
        )
    );

    let missing = RunFailure::check_read(&std::io::Error::new(
        std::io::ErrorKind::NotFound,
        "missing",
    ));
    assert_eq!(
        missing.body,
        ErrorBody::new(
            ErrorCategory::Operational,
            ErrorCode::InputUnreadable,
            false
        )
    );
}

#[test]
fn check_app_maps_protection_limits_and_cancellation() {
    let limit = RunFailure::check_app(&AppError::Engine(EngineError::Protection(
        ProtectionError::ResourceLimit,
    )));
    assert_eq!(
        limit.body,
        ErrorBody::new(
            ErrorCategory::Compatibility,
            ErrorCode::ResourceLimitExceeded,
            false
        )
    );
    assert_eq!(limit.exit_code, ExitCode::from(EXIT_COMPATIBILITY));

    let cancelled = RunFailure::cancelled(CommandName::Check);
    assert_eq!(
        cancelled.body,
        ErrorBody::new(
            ErrorCategory::Cancelled,
            ErrorCode::OperationCancelled,
            false
        )
    );
    assert_eq!(cancelled.exit_code, ExitCode::from(EXIT_CANCELLED));
}

#[test]
fn concurrent_source_changes_are_retryable_operational_failures() {
    let failure = RunFailure::concurrent_modification(CommandName::Rewrite);
    assert_eq!(
        failure.body,
        ErrorBody::new(
            ErrorCategory::Operational,
            ErrorCode::ConcurrentModification,
            true
        )
    );
    assert_eq!(failure.exit_code, ExitCode::from(EXIT_OPERATIONAL));
    assert!(failure.message.contains("source changed"));
}

#[test]
fn claim_extraction_failures_map_to_stable_exit_categories() {
    let cancelled = RunFailure::app(
        CommandName::Rewrite,
        &AppError::ClaimExtraction(rewrite_app::ClaimExtractionError::Cancelled),
    );
    assert_eq!(cancelled.exit_code, ExitCode::from(EXIT_CANCELLED));
    assert_eq!(
        cancelled.body,
        ErrorBody::new(
            ErrorCategory::Cancelled,
            ErrorCode::OperationCancelled,
            false
        )
    );

    let unavailable = RunFailure::app(
        CommandName::Rewrite,
        &AppError::ClaimExtraction(rewrite_app::ClaimExtractionError::Unavailable),
    );
    assert_eq!(unavailable.exit_code, ExitCode::from(EXIT_COMPATIBILITY));
    assert_eq!(
        unavailable.body,
        ErrorBody::new(ErrorCategory::Compatibility, ErrorCode::Unsupported, false)
    );
}

#[test]
fn grounded_policy_refusals_emit_distinct_reasons_and_exit_three() {
    for (error, expected_reason) in [
        (AppError::GroundedUnavailable, "no_qualified_artifact"),
        (
            AppError::GroundedLegacyBindingInactive,
            "legacy_generation_binding_inactive",
        ),
        (
            AppError::GroundedBindingInvalidated,
            "active_generation_invalidated",
        ),
        (
            AppError::GroundedBindingCorrupt,
            "active_generation_corrupt",
        ),
        (
            AppError::GroundedUnsupportedPlatform,
            "unsupported_host_platform",
        ),
        (
            AppError::GroundedOperationAuthorityUnavailable,
            "unreviewed_runtime_policy",
        ),
    ] {
        let failure = RunFailure::app(CommandName::Rewrite, &error);
        assert_eq!(failure.command, CommandName::Rewrite);
        assert_eq!(failure.exit_code, ExitCode::from(EXIT_POLICY));
        assert_eq!(
            failure.body,
            ErrorBody::new(ErrorCategory::Policy, ErrorCode::PolicyRefusal, false)
                .with_reason(expected_reason)
        );
    }
}

#[test]
fn invalid_utf8_is_operational_and_names_the_path_and_role() {
    let failure = RunFailure::invalid_utf8(
        CommandName::Lint,
        InputRole::Source,
        std::path::Path::new("latin1.txt"),
    );
    assert_eq!(failure.exit_code, ExitCode::from(EXIT_OPERATIONAL));
    assert_eq!(
        failure.body,
        ErrorBody::new(
            ErrorCategory::Operational,
            ErrorCode::InputUnreadable,
            false
        )
        .with_input_role("source")
        .with_diagnostic("latin1.txt")
    );
    assert!(
        failure
            .message
            .contains("source text is not a supported UTF-8 document")
    );
    assert!(failure.message.contains("retonr inspect"));
}

#[test]
fn lint_read_at_attaches_diagnostic_and_input_role_message() {
    let missing = std::io::Error::new(std::io::ErrorKind::NotFound, "missing");
    let source_failure = RunFailure::lint_read_at(
        InputRole::Source,
        std::path::Path::new("missing.txt"),
        &missing,
    );
    assert_eq!(source_failure.command, CommandName::Lint);
    assert_eq!(source_failure.message, "source could not be read");
    assert_eq!(
        source_failure.body,
        ErrorBody::new(
            ErrorCategory::Operational,
            ErrorCode::InputUnreadable,
            false
        )
        .with_input_role("source")
        .with_diagnostic("missing.txt")
    );

    let candidate_failure = RunFailure::lint_read_at(
        InputRole::Candidate,
        std::path::Path::new("candidate.txt"),
        &missing,
    );
    assert_eq!(candidate_failure.command, CommandName::Lint);
    assert_eq!(candidate_failure.message, "candidate could not be read");
    assert_eq!(
        candidate_failure.body,
        ErrorBody::new(
            ErrorCategory::Operational,
            ErrorCode::InputUnreadable,
            false
        )
        .with_input_role("candidate")
        .with_diagnostic("candidate.txt")
    );
}
