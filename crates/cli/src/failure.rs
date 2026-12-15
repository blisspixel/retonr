use std::{io, path::Path, process::ExitCode};

use rewrite_app::{AppError, ClaimExtractionError, EngineError, ProtectionError};

use crate::contract::{
    CommandName, EXIT_CANCELLED, EXIT_COMPATIBILITY, EXIT_OPERATIONAL, EXIT_USAGE, ErrorBody,
    ErrorCategory, ErrorCode,
};

#[derive(Debug)]
pub(crate) struct RunFailure {
    pub command: CommandName,
    pub body: ErrorBody,
    pub exit_code: ExitCode,
    pub message: &'static str,
}

impl RunFailure {
    pub fn usage_for(command: CommandName) -> Self {
        Self {
            command,
            body: ErrorBody::new(ErrorCategory::Usage, ErrorCode::InvalidInvocation, false),
            exit_code: ExitCode::from(crate::contract::EXIT_USAGE),
            message: "command input is invalid",
        }
    }

    pub fn operational(command: CommandName) -> Self {
        Self {
            command,
            body: ErrorBody::new(
                ErrorCategory::Operational,
                ErrorCode::OperationalFailure,
                true,
            ),
            exit_code: ExitCode::from(EXIT_OPERATIONAL),
            message: "operation failed",
        }
    }

    pub fn cancelled(command: CommandName) -> Self {
        Self {
            command,
            body: ErrorBody::new(
                ErrorCategory::Cancelled,
                ErrorCode::OperationCancelled,
                false,
            ),
            exit_code: ExitCode::from(EXIT_CANCELLED),
            message: "operation was cancelled",
        }
    }

    /// Reports that a source changed after it was read and validated.
    pub fn concurrent_modification(command: CommandName) -> Self {
        Self {
            command,
            body: ErrorBody::new(
                ErrorCategory::Operational,
                ErrorCode::ConcurrentModification,
                true,
            ),
            exit_code: ExitCode::from(EXIT_OPERATIONAL),
            message: "source changed during the operation",
        }
    }

    pub fn check_read(error: &io::Error) -> Self {
        Self::input_read(CommandName::Check, error)
    }

    /// Names which check input could not be read, without echoing document bytes.
    pub fn check_read_at(role: InputRole, path: &Path, error: &io::Error) -> Self {
        let mut failure = Self::check_read(error);
        failure.body = failure.body.with_input_role(role_name(role));
        if failure.message == "input could not be read" {
            failure.message = match role {
                InputRole::Source => "source could not be read",
                InputRole::Candidate => "candidate could not be read",
                InputRole::StyleSample => "writing sample could not be read",
            };
        }
        if failure.body.diagnostic().is_none()
            && let Some(diagnostic) = path_diagnostic(path)
        {
            failure.body = failure.body.with_diagnostic(&diagnostic);
        }
        failure
    }

    pub fn input_read(command: CommandName, error: &io::Error) -> Self {
        if crate::file_input::is_changed(error) {
            return Self::concurrent_modification(command);
        }
        if error.kind() == io::ErrorKind::InvalidInput {
            return Self {
                command,
                body: ErrorBody::new(ErrorCategory::Usage, ErrorCode::InputUnreadable, false),
                exit_code: ExitCode::from(EXIT_USAGE),
                message: "input must be a regular file",
            };
        }
        if error.kind() == io::ErrorKind::InvalidData {
            Self {
                command,
                body: ErrorBody::new(
                    ErrorCategory::Compatibility,
                    ErrorCode::ResourceLimitExceeded,
                    false,
                ),
                exit_code: ExitCode::from(EXIT_COMPATIBILITY),
                message: "input exceeds the supported byte limit",
            }
        } else {
            Self {
                command,
                body: ErrorBody::new(
                    ErrorCategory::Operational,
                    ErrorCode::InputUnreadable,
                    false,
                ),
                exit_code: ExitCode::from(EXIT_OPERATIONAL),
                message: "input could not be read",
            }
        }
    }

    pub fn check_app(error: &AppError) -> Self {
        Self::app(CommandName::Check, error)
    }

    pub fn app(command: CommandName, error: &AppError) -> Self {
        match error {
            AppError::CandidateTooLarge { .. }
            | AppError::ClaimExtraction(ClaimExtractionError::TextTooLarge { .. }) => Self {
                command,
                body: ErrorBody::new(
                    ErrorCategory::Compatibility,
                    ErrorCode::ResourceLimitExceeded,
                    false,
                ),
                exit_code: ExitCode::from(EXIT_COMPATIBILITY),
                message: "input exceeds the supported byte limit",
            },
            AppError::TextAdapter(_) => Self {
                command,
                body: ErrorBody::new(ErrorCategory::Usage, ErrorCode::InputUnreadable, false),
                exit_code: ExitCode::from(EXIT_USAGE),
                message: "source text is not a supported UTF-8 document",
            },
            AppError::Engine(EngineError::Protection(ProtectionError::ResourceLimit))
            | AppError::Protection(ProtectionError::ResourceLimit) => Self {
                command,
                body: ErrorBody::new(
                    ErrorCategory::Compatibility,
                    ErrorCode::ResourceLimitExceeded,
                    false,
                ),
                exit_code: ExitCode::from(EXIT_COMPATIBILITY),
                message: "input exceeds the supported protection limit",
            },
            AppError::Engine(EngineError::Protection(ProtectionError::MatcherBuild))
            | AppError::Protection(ProtectionError::MatcherBuild)
            | AppError::Grounded(_)
            | AppError::GroundedRepository => Self::operational(command),
            AppError::Engine(_) | AppError::Protection(_) => Self {
                command,
                body: ErrorBody::new(ErrorCategory::Usage, ErrorCode::InvalidInvocation, false),
                exit_code: ExitCode::from(EXIT_USAGE),
                message: "command input is invalid",
            },
            AppError::GroundedUnavailable => Self::policy_refusal(
                command,
                "no_qualified_artifact",
                "grounded rewrite requires a selected qualified local artifact",
            ),
            AppError::GroundedLegacyBindingInactive => Self::policy_refusal(
                command,
                "legacy_generation_binding_inactive",
                "legacy v1 generation bindings are inactive and deauthorized; schema-20 generation activation is required",
            ),
            AppError::GroundedBindingInvalidated => Self::policy_refusal(
                command,
                "active_generation_invalidated",
                "active schema-20 generation binding has been invalidated",
            ),
            AppError::GroundedBindingCorrupt => Self::policy_refusal(
                command,
                "active_generation_corrupt",
                "active schema-20 generation binding is corrupt or incomplete",
            ),
            AppError::GroundedUnsupportedPlatform => Self::policy_refusal(
                command,
                "unsupported_host_platform",
                "managed generation isolation is unsupported on this host platform",
            ),
            AppError::GroundedOperationAuthorityUnavailable => Self::policy_refusal(
                command,
                "unreviewed_runtime_policy",
                "grounded rewrite requires a reviewed production runtime policy and live generation operation authority",
            ),
            AppError::GroundedSelectionMismatch => Self {
                command,
                body: ErrorBody::new(ErrorCategory::Compatibility, ErrorCode::Unsupported, false),
                exit_code: ExitCode::from(EXIT_COMPATIBILITY),
                message: "requested artifact is not the active qualified generation binding",
            },
            AppError::GroundedRuntimeUnavailable => Self {
                command,
                body: ErrorBody::new(ErrorCategory::Compatibility, ErrorCode::Unsupported, false),
                exit_code: ExitCode::from(EXIT_COMPATIBILITY),
                message: "grounded rewrite requires an attached local runtime",
            },
            AppError::ClaimExtraction(ClaimExtractionError::Cancelled) => Self::cancelled(command),
            AppError::ClaimExtraction(
                ClaimExtractionError::InvalidRequest | ClaimExtractionError::ManifestMismatch,
            ) => Self::usage_for(command),
            AppError::ClaimExtraction(ClaimExtractionError::Unavailable) => Self {
                command,
                body: ErrorBody::new(ErrorCategory::Compatibility, ErrorCode::Unsupported, false),
                exit_code: ExitCode::from(EXIT_COMPATIBILITY),
                message: "backend is not available for claim pair extraction",
            },
            AppError::ClaimExtraction(_) => Self::operational(command),
        }
    }

    /// A document that is not UTF-8 is an input failure, with the path and role.
    pub fn invalid_utf8(command: CommandName, role: InputRole, path: &Path) -> Self {
        let message = match role {
            InputRole::Source => {
                "source text is not a supported UTF-8 document; save the file as UTF-8 or run retonr inspect"
            }
            InputRole::Candidate => {
                "candidate text is not a supported UTF-8 document; save the file as UTF-8 or run retonr inspect"
            }
            InputRole::StyleSample => {
                "writing sample is not a supported UTF-8 document; save the file as UTF-8 or run retonr inspect"
            }
        };
        let mut body = ErrorBody::new(
            ErrorCategory::Operational,
            ErrorCode::InputUnreadable,
            false,
        )
        .with_input_role(role_name(role));
        if let Some(diagnostic) = path_diagnostic(path) {
            body = body.with_diagnostic(&diagnostic);
        }
        Self {
            command,
            body,
            exit_code: ExitCode::from(EXIT_OPERATIONAL),
            message,
        }
    }

    /// Names which lint input could not be read, without echoing document bytes.
    pub fn lint_read_at(role: InputRole, path: &Path, error: &io::Error) -> Self {
        let mut failure = Self::check_read_at(role, path, error);
        failure.command = CommandName::Lint;
        failure
    }

    /// Paste and clipboard rewrite stay closed until a qualified local model exists.
    ///
    /// The refusal runs before any file or clipboard access.
    pub fn rewrite_clipboard_unavailable() -> Self {
        Self {
            command: CommandName::Rewrite,
            body: ErrorBody::new(ErrorCategory::Policy, ErrorCode::PolicyRefusal, false)
                .with_reason("clipboard_unavailable"),
            exit_code: ExitCode::from(crate::contract::EXIT_POLICY),
            message: "paste and clipboard rewrite are unavailable until wave 10 qualifies a local model",
        }
    }

    /// Refuses to replace an existing destination file.
    pub fn output_exists_for(command: CommandName) -> Self {
        Self {
            command,
            body: ErrorBody::new(ErrorCategory::Policy, ErrorCode::OutputExists, false),
            exit_code: ExitCode::from(crate::contract::EXIT_POLICY),
            message: "output destination already exists",
        }
    }

    /// Refuses to replace an existing destination file, naming the path safely.
    pub fn output_exists_at(command: CommandName, path: &Path) -> Self {
        let mut failure = Self::output_exists_for(command);
        failure.body = failure.body.with_diagnostic(&path.to_string_lossy());
        failure
    }

    /// Returns a usage error with a specific static explanation.
    pub fn usage_with(command: CommandName, message: &'static str) -> Self {
        Self {
            command,
            body: ErrorBody::new(ErrorCategory::Usage, ErrorCode::InvalidInvocation, false),
            exit_code: ExitCode::from(crate::contract::EXIT_USAGE),
            message,
        }
    }

    fn policy_refusal(command: CommandName, reason: &'static str, message: &'static str) -> Self {
        Self {
            command,
            body: ErrorBody::new(ErrorCategory::Policy, ErrorCode::PolicyRefusal, false)
                .with_reason(reason),
            exit_code: ExitCode::from(crate::contract::EXIT_POLICY),
            message,
        }
    }

    pub fn from_model(error: crate::model::ModelFailure) -> Self {
        Self {
            command: error.command,
            body: error.body,
            exit_code: error.exit_code,
            message: error.message,
        }
    }
}

const fn role_name(role: InputRole) -> &'static str {
    match role {
        InputRole::Source => "source",
        InputRole::Candidate => "candidate",
        InputRole::StyleSample => "style_sample",
    }
}

fn path_diagnostic(path: &Path) -> Option<String> {
    let text = path.to_str()?;
    let escaped = crate::render::escape_inline_for_display(text);
    let mut bounded = String::new();
    for character in escaped.chars() {
        let next = character.len_utf8();
        if bounded.len() + next > 512 {
            break;
        }
        bounded.push(character);
    }
    if bounded.is_empty() {
        None
    } else {
        Some(bounded)
    }
}

/// Which paired document a check input error refers to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum InputRole {
    /// The original document.
    Source,
    /// The supplied candidate.
    Candidate,
    /// An authorized writing sample for the style-distance report.
    StyleSample,
}

#[cfg(test)]
mod tests;
