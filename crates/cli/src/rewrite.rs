//! Grounded rewrite command with the shared document output policy.

use std::{path::PathBuf, process::ExitCode};

mod directory;

use rewrite_app::{GroundedRewriteRequest, GroundedRewriteSelection, MAX_CANDIDATE_CHECK_BYTES};
use rewrite_types::{CancellationToken, ReasonCode, RewriteMode};

use crate::{
    check::{
        CheckInspection, destination_report_target, emit_destination, inspect, replace, report,
        require_not_cancelled, validate_trace_destination,
    },
    contract::{ArtifactIdArgument, CommandName, ReportFormat, read_input_bounded},
    failure::RunFailure,
};

/// Owned arguments for one grounded rewrite invocation.
pub(crate) struct RewriteRequest {
    pub(crate) source: PathBuf,
    pub(crate) output: Option<PathBuf>,
    pub(crate) in_place: crate::check::replace::InPlaceFlags,
    pub(crate) data_directory: Option<PathBuf>,
    pub(crate) artifact_id: Option<ArtifactIdArgument>,
    pub(crate) protected_terms: Vec<String>,
    pub(crate) fail_on_abstain: bool,
    pub(crate) raw_terminal: bool,
    pub(crate) confirmed: bool,
    pub(crate) inspection: CheckInspection,
    pub(crate) directory: DirectoryFlags,
    pub(crate) format: ReportFormat,
    pub(crate) report: crate::check::HumanReport,
}

/// Directory discovery and destination-root options.
pub(crate) struct DirectoryFlags {
    pub(crate) recursive: bool,
    pub(crate) output_dir: Option<PathBuf>,
}

/// Reads one source document and fails closed unless a qualified schema-20
/// active generation binding and live operation authority are present.
///
/// The command uses the same output-destination and inspection policy as `check`.
/// `--diff`, `--dry-run`, and `--trace` do not change acceptance. A directory
/// source is a dry-run destination manifest and does not mutate. An existing
/// file is never replaced unless `--in-place` retains a sibling copy of the
/// original first. Historical legacy v1 generation bindings are always refused
/// as inactive and deauthorized. Production rewrite never attaches a synthetic
/// fake backend, opens a network path, or invents an unreviewed runtime policy.
pub(crate) fn run(request: &RewriteRequest) -> Result<ExitCode, RunFailure> {
    if directory::is_real_directory(&request.source) {
        return directory::run(request);
    }
    if request.directory.output_dir.is_some() || request.directory.recursive {
        return Err(RunFailure::usage_for(CommandName::Rewrite));
    }
    if request.artifact_id.is_some() && request.data_directory.is_none() {
        return Err(RunFailure::usage_for(CommandName::Rewrite));
    }
    let destination = replace::resolve_destination(
        &request.source,
        request.output.as_deref(),
        request.in_place,
        CommandName::Rewrite,
    )?;
    if request.format == ReportFormat::Json
        && request.inspection.diff
        && destination_report_target(&destination) == crate::check::ReportTarget::Diagnostic
    {
        return Err(RunFailure::usage_with(
            CommandName::Rewrite,
            "--format json cannot be combined with --output - and --diff",
        ));
    }
    replace::validate_destination_preflight(
        &destination,
        request.inspection.dry_run,
        CommandName::Rewrite,
    )?;
    validate_trace_destination(
        &destination,
        request.inspection.trace.as_deref(),
        request.inspection.dry_run,
        CommandName::Rewrite,
    )?;
    let source = read_input_bounded(&request.source, MAX_CANDIDATE_CHECK_BYTES)
        .map_err(|error| RunFailure::input_read(CommandName::Rewrite, &error))?;
    GroundedRewriteSelection::validate_source(&source)
        .map_err(|error| RunFailure::app(CommandName::Rewrite, &error))?;
    let requested = request
        .artifact_id
        .as_ref()
        .map(ArtifactIdArgument::to_artifact_id);
    let attached = GroundedRewriteSelection::require_ready(
        request.data_directory.as_deref(),
        requested.as_ref(),
    )
    .map_err(|error| RunFailure::app(CommandName::Rewrite, &error))?;
    let cancellation = CancellationToken::new();
    let signal_cancellation = cancellation.clone();
    ctrlc::try_set_handler(move || signal_cancellation.cancel())
        .map_err(|_| RunFailure::operational(CommandName::Rewrite))?;
    let result = attached
        .rewrite(
            GroundedRewriteRequest::new(
                source.clone(),
                request.protected_terms.clone(),
                RewriteMode::Literal,
                String::new(),
            ),
            &cancellation,
            None,
        )
        .map_err(|error| RunFailure::app(CommandName::Rewrite, &error))?;
    if result.record.reason == Some(ReasonCode::Cancelled) {
        return Err(RunFailure::cancelled(CommandName::Rewrite));
    }
    require_not_cancelled(&cancellation, CommandName::Rewrite)?;
    let backup = if request.inspection.dry_run {
        None
    } else {
        emit_destination(
            &destination,
            &request.source,
            &source,
            &result.output,
            request.raw_terminal,
            request.confirmed,
            CommandName::Rewrite,
        )?
    };
    if let Some(trace) = request.inspection.trace.as_ref() {
        inspect::write_trace(trace, &result.record, CommandName::Rewrite)?;
    }
    publish_rewrite(request, &destination, backup.as_deref(), &source, &result)?;
    Ok(crate::check::exit_status(
        result.record.status,
        result.record.reason,
        request.fail_on_abstain,
    ))
}

fn publish_rewrite(
    request: &RewriteRequest,
    destination: &crate::check::replace::Destination,
    backup: Option<&str>,
    source: &[u8],
    result: &rewrite_app::GroundedRewriteResult,
) -> Result<(), RunFailure> {
    let target = destination_report_target(destination);
    let stream_is_terminal = match target {
        crate::check::ReportTarget::Data => crate::presentation::stdout_is_terminal(),
        crate::check::ReportTarget::Diagnostic => crate::presentation::stderr_is_terminal(),
    };
    let writes_document = !matches!(
        destination,
        crate::check::replace::Destination::Sink(crate::check::OutputSink::None)
    );
    report::write(
        CommandName::Rewrite,
        &result.record,
        &report::ReportContext {
            format: request.format,
            target,
            backup,
            fidelity: None,
            measurement: None,
            verbose: request.report.verbose,
            color: crate::presentation::color_enabled(request.report.color, stream_is_terminal),
            width: crate::presentation::terminal_width(stream_is_terminal),
            emission: report::emission(request.inspection.dry_run, writes_document),
        },
    )
    .map_err(|_| RunFailure::operational(CommandName::Rewrite))?;
    if request.inspection.diff {
        let diff_color = crate::presentation::color_enabled(
            request.report.color,
            crate::presentation::stderr_is_terminal(),
        );
        inspect::write_diff(
            &inspect::SafeDiff::compare(source, &result.output),
            request.inspection.diff_context,
            diff_color,
            crate::check::ReportTarget::Diagnostic,
            CommandName::Rewrite,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::process::ExitCode;

    use rewrite_app::AppError;

    use crate::contract::{
        CommandName, EXIT_COMPATIBILITY, EXIT_POLICY, ErrorBody, ErrorCategory, ErrorCode,
    };
    use crate::failure::RunFailure;

    #[test]
    fn missing_selection_is_a_policy_refusal() {
        let failure = RunFailure::app(CommandName::Rewrite, &AppError::GroundedUnavailable);
        assert_eq!(failure.command, CommandName::Rewrite);
        assert_eq!(failure.exit_code, ExitCode::from(EXIT_POLICY));
        assert_eq!(
            failure.body,
            ErrorBody::new(ErrorCategory::Policy, ErrorCode::PolicyRefusal, false)
                .with_reason("no_qualified_artifact")
        );
        assert!(failure.message.contains("qualified local artifact"));
    }

    #[test]
    fn clipboard_rewrite_is_a_policy_refusal() {
        let failure = RunFailure::rewrite_clipboard_unavailable();
        assert_eq!(failure.command, CommandName::Rewrite);
        assert_eq!(failure.exit_code, ExitCode::from(EXIT_POLICY));
        assert_eq!(
            failure.body,
            ErrorBody::new(ErrorCategory::Policy, ErrorCode::PolicyRefusal, false)
                .with_reason("clipboard_unavailable")
        );
        assert!(failure.message.contains("clipboard"));
        assert!(failure.message.contains("wave 10"));
    }

    #[test]
    fn selected_artifact_without_runtime_is_a_compatibility_refusal() {
        let failure = RunFailure::app(CommandName::Rewrite, &AppError::GroundedRuntimeUnavailable);
        assert_eq!(failure.exit_code, ExitCode::from(EXIT_COMPATIBILITY));
        assert!(failure.message.contains("attached local runtime"));
    }

    #[test]
    fn requested_mismatch_is_a_compatibility_refusal() {
        let failure = RunFailure::app(CommandName::Rewrite, &AppError::GroundedSelectionMismatch);
        assert_eq!(failure.exit_code, ExitCode::from(EXIT_COMPATIBILITY));
        assert!(
            failure
                .message
                .contains("active qualified generation binding")
        );
    }
}
