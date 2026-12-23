//! Verified deterministic `--fix-dry-run` workflow for single-document `lint`.

use std::{
    fmt::Write as _,
    io::{self, Write},
    path::Path,
    process::ExitCode,
};

use rewrite_app::{
    CandidateCheckRequest, CandidateCheckService, DryRunActionRecord, DryRunActionStatus,
    EditorialLintService, MAX_CANDIDATE_CHECK_BYTES, MAX_DRY_RUN_PASSES,
};
use rewrite_types::{CancellationToken, RewriteStatus};
use serde::Serialize;

use super::{LintRequest, lint_finding_limit, strip_utf8_bom};
use crate::{
    check::{
        self, ReportTarget, destination_report_target,
        replace::{Destination, validate_destination_preflight},
        report::{reason_name, semantic_note, status_name},
    },
    contract::{CommandName, EXIT_POLICY, ReportFormat, SuccessEnvelope, read_input_bounded},
    failure::{InputRole, RunFailure},
};

#[derive(Serialize)]
struct FixDryRunReport {
    check_status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    check_reason: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    semantic_note: Option<&'static str>,
    wrote_output: bool,
    passes: usize,
    applied_count: usize,
    skipped_overlap_count: usize,
    skipped_review_count: usize,
    skipped_cap_count: usize,
    reverted_count: usize,
    remaining_findings_count: usize,
    actions: Vec<DryRunActionRecord>,
}

pub(super) fn run(
    source_path: &Path,
    request: &LintRequest,
    output: Option<&Path>,
    format: ReportFormat,
) -> Result<ExitCode, RunFailure> {
    if request.candidate.is_some() {
        return Err(RunFailure::usage_with(
            CommandName::Lint,
            "--fix-dry-run cannot be combined with --candidate",
        ));
    }
    let sink = check::resolve_output_sink_for(output, CommandName::Lint)?;
    let destination = Destination::Sink(sink);
    validate_destination_preflight(&destination, false, CommandName::Lint)?;

    let source_bytes = read_input_bounded(source_path, MAX_CANDIDATE_CHECK_BYTES)
        .map_err(|error| RunFailure::lint_read_at(InputRole::Source, source_path, &error))?;
    let source_text = String::from_utf8(source_bytes.clone())
        .map_err(|_| RunFailure::invalid_utf8(CommandName::Lint, InputRole::Source, source_path))?;

    let had_bom = source_text.starts_with('\u{FEFF}');
    let stripped = strip_utf8_bom(&source_text);
    let outcome = EditorialLintService::fix_dry_run(stripped, MAX_DRY_RUN_PASSES)
        .map_err(|_| lint_finding_limit())?;
    let candidate = if had_bom {
        format!("\u{FEFF}{}", outcome.candidate)
    } else {
        outcome.candidate.clone()
    };

    let check_result = CandidateCheckService::check_with_cancellation(
        CandidateCheckRequest {
            source: source_bytes.clone(),
            candidate,
            protected_terms: Vec::new(),
            layout: None,
            edit_level: None,
            max_change_percent: None,
            style_samples: None,
        },
        &CancellationToken::new(),
    )
    .map_err(|error| RunFailure::app(CommandName::Lint, &error))?;

    let accepted = check_result.record.status == RewriteStatus::Rewritten;
    let output_requested = output.is_some();
    let mut wrote_output = false;
    if accepted && output_requested {
        let _ = check::emit_destination(
            &destination,
            source_path,
            &source_bytes,
            &check_result.output,
            false,
            false,
            CommandName::Lint,
        )?;
        wrote_output = true;
    }

    let report = FixDryRunReport {
        check_status: status_name(check_result.record.status),
        check_reason: check_result.record.reason.map(reason_name),
        semantic_note: semantic_note(check_result.record.reason),
        wrote_output,
        passes: outcome.passes,
        applied_count: outcome.applied_count,
        skipped_overlap_count: outcome.skipped_overlap_count,
        skipped_review_count: outcome.skipped_review_count,
        skipped_cap_count: outcome.skipped_cap_count,
        reverted_count: outcome.reverted_count,
        remaining_findings_count: outcome.remaining_findings_count,
        actions: outcome.actions,
    };

    let target = if output_requested {
        destination_report_target(&destination)
    } else {
        ReportTarget::Data
    };
    write_report(&report, target, request.color, format)
        .map_err(|_| RunFailure::operational(CommandName::Lint))?;

    if request.fail_on_findings && outcome.remaining_findings_count > 0 {
        Ok(ExitCode::from(EXIT_POLICY))
    } else {
        Ok(ExitCode::SUCCESS)
    }
}

fn write_report(
    report: &FixDryRunReport,
    target: ReportTarget,
    color: crate::presentation::ColorChoice,
    format: ReportFormat,
) -> io::Result<()> {
    let bytes = match format {
        ReportFormat::Json => {
            let mut bytes = crate::render::to_safe_pretty_json(&SuccessEnvelope::new(
                CommandName::Lint,
                report,
            ))
            .map_err(io::Error::other)?;
            bytes.push(b'\n');
            bytes
        }
        ReportFormat::Text => render_text(report, target, color).into_bytes(),
    };
    match target {
        ReportTarget::Data => {
            let mut stream = io::stdout().lock();
            stream.write_all(&bytes)?;
            stream.flush()
        }
        ReportTarget::Diagnostic => {
            let mut stream = io::stderr().lock();
            stream.write_all(&bytes)?;
            stream.flush()
        }
    }
}

fn render_text(
    report: &FixDryRunReport,
    target: ReportTarget,
    color: crate::presentation::ColorChoice,
) -> String {
    let verdict = match report.check_status {
        "rewritten" if report.wrote_output => "accepted    fix dry-run passed; output written",
        "rewritten" => "accepted    fix dry-run passed; nothing written (use -o)",
        "abstained" => "abstained   original kept unchanged",
        "unchanged_identical" | "unchanged_no_eligible_content" => {
            "unchanged   no deterministic fixes applied"
        }
        _ => "failed      fix dry-run did not finish",
    };
    let mut text = String::new();
    let _ = writeln!(text, "{verdict}");
    if let Some(reason) = report.check_reason {
        let _ = writeln!(text, "reason: {reason}");
    }
    if let Some(note) = report.semantic_note {
        let _ = writeln!(text, "semantic_note: {note}");
    }
    let _ = writeln!(
        text,
        "passes: {}, applied: {}, skipped_overlap: {}, skipped_review: {}, skipped_cap: {}, reverted: {}, remaining_findings: {}",
        report.passes,
        report.applied_count,
        report.skipped_overlap_count,
        report.skipped_review_count,
        report.skipped_cap_count,
        report.reverted_count,
        report.remaining_findings_count
    );
    for item in &report.actions {
        let location = item.span.as_ref().map_or_else(
            || "line ? col ?".to_owned(),
            |span| format!("line {} col {}", span.line, span.column),
        );
        let _ = writeln!(
            text,
            "{location}  {}  {}  {}",
            item.rule_id,
            action_kind_name(item.action_kind),
            action_status_name(item.status)
        );
    }
    let is_tty = match target {
        ReportTarget::Data => crate::presentation::stdout_is_terminal(),
        ReportTarget::Diagnostic => crate::presentation::stderr_is_terminal(),
    };
    let wrapped = crate::presentation::wrap(&text, crate::presentation::terminal_width(is_tty));
    crate::presentation::paint_report(&wrapped, crate::presentation::color_enabled(color, is_tty))
}

const fn action_kind_name(kind: rewrite_types::ProposedActionKind) -> &'static str {
    match kind {
        rewrite_types::ProposedActionKind::Retain => "retain",
        rewrite_types::ProposedActionKind::Review => "review",
        rewrite_types::ProposedActionKind::Replace => "replace",
        rewrite_types::ProposedActionKind::Combine => "combine",
        rewrite_types::ProposedActionKind::Split => "split",
        rewrite_types::ProposedActionKind::Remove => "remove",
    }
}

const fn action_status_name(status: DryRunActionStatus) -> &'static str {
    match status {
        DryRunActionStatus::Applied => "applied",
        DryRunActionStatus::SkippedReviewOnly => "skipped_review_only",
        DryRunActionStatus::SkippedOverlap => "skipped_overlap",
        DryRunActionStatus::SkippedVerificationCap => "skipped_verification_cap",
        DryRunActionStatus::RevertedOwnFindingLeft => "reverted_own_finding_left",
        DryRunActionStatus::RevertedIntroducedFinding => "reverted_introduced_finding",
        DryRunActionStatus::RevertedFidelityGuard => "reverted_fidelity_guard",
    }
}
