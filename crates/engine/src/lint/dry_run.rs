//! Bounded verification dry run that applies and re-lints deterministic lint fixes.

use serde::Serialize;

use rewrite_types::{EditorialComparison, EditorialFinding, FindingSpan, ProposedActionKind};

use super::{FindingLimitExceeded, lint_text_bounded};
use crate::protection::protected_occurrences;

/// Maximum iterative passes before `--fix-dry-run` stops.
pub const MAX_DRY_RUN_PASSES: usize = 10;
/// Maximum single-document findings permitted during dry-run verification.
const MAX_DRY_RUN_FINDINGS: usize = 16_384;
/// Maximum per-action verification trials across one dry-run call.
const MAX_DRY_RUN_VERIFICATIONS: usize = 128;

/// Final status of one proposed action evaluated during [`lint_fix_dry_run`].
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DryRunActionStatus {
    /// Applied cleanly and verified to resolve its finding without side effects.
    Applied,
    /// Finding carries a review-only action without an automated edit.
    SkippedReviewOnly,
    /// Automated edit overlapped another automated edit in the same pass.
    SkippedOverlap,
    /// Automated edit stopped after hitting the verification trial cap.
    SkippedVerificationCap,
    /// Trial edit left its own finding present and was reverted.
    RevertedOwnFindingLeft,
    /// Trial edit introduced a new finding and was reverted.
    RevertedIntroducedFinding,
    /// Trial edit altered a protected value or line structure and was reverted.
    RevertedFidelityGuard,
}

/// Content-redacted record for one evaluated finding/action during a dry run.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct DryRunActionRecord {
    /// Rule identifier of the finding.
    pub rule_id: String,
    /// Proposed action kind.
    pub action_kind: ProposedActionKind,
    /// Location of the finding in the working text at evaluation time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub span: Option<FindingSpan>,
    /// Verification outcome.
    pub status: DryRunActionStatus,
}

/// Aggregate result of running [`lint_fix_dry_run`] over plain text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LintFixDryRunOutcome {
    /// Resulting candidate text after verified non-overlapping fixes.
    pub candidate: String,
    /// Number of iterative passes completed.
    pub passes: usize,
    /// Verified applied actions count.
    pub applied_count: usize,
    /// Skipped overlap actions count.
    pub skipped_overlap_count: usize,
    /// Remaining review-only findings count.
    pub skipped_review_count: usize,
    /// Skipped verification-cap count.
    pub skipped_cap_count: usize,
    /// Reverted actions count across all revert reasons.
    pub reverted_count: usize,
    /// Remaining findings on the resulting candidate.
    pub remaining_findings_count: usize,
    /// Redacted action records in evaluation order.
    pub actions: Vec<DryRunActionRecord>,
}

struct AutomatedCandidate {
    finding: EditorialFinding,
    start: usize,
    end: usize,
    replacement: String,
    kind: ProposedActionKind,
}

/// Applies deterministic lint fixes one by one, re-linting and checking
/// protected values and line breaks after every edit.
///
/// Never mutates the caller's input. Reverts any edit that leaves its own
/// finding, introduces a new finding, or alters protected values or newlines.
///
/// # Errors
///
/// Returns [`FindingLimitExceeded`] when the document exceeds the bounded
/// finding ceiling.
pub fn lint_fix_dry_run(
    source: &str,
    max_passes: usize,
) -> Result<LintFixDryRunOutcome, FindingLimitExceeded> {
    let pass_limit = max_passes.clamp(1, MAX_DRY_RUN_PASSES);
    let mut state = DryRunState {
        working: source.to_owned(),
        working_findings: lint_text_bounded(source, MAX_DRY_RUN_FINDINGS)?,
        passes: 0,
        verifications: 0,
        actions: Vec::new(),
        applied_count: 0,
        skipped_overlap_count: 0,
        skipped_review_count: 0,
        skipped_cap_count: 0,
        reverted_count: 0,
    };

    for _ in 0..pass_limit {
        if !run_dry_run_pass(&mut state)? {
            break;
        }
    }

    collect_skipped_reviews(&mut state);

    Ok(LintFixDryRunOutcome {
        candidate: state.working,
        passes: state.passes,
        applied_count: state.applied_count,
        skipped_overlap_count: state.skipped_overlap_count,
        skipped_review_count: state.skipped_review_count,
        skipped_cap_count: state.skipped_cap_count,
        reverted_count: state.reverted_count,
        remaining_findings_count: state.working_findings.len(),
        actions: state.actions,
    })
}

struct DryRunState {
    working: String,
    working_findings: Vec<EditorialFinding>,
    passes: usize,
    verifications: usize,
    actions: Vec<DryRunActionRecord>,
    applied_count: usize,
    skipped_overlap_count: usize,
    skipped_review_count: usize,
    skipped_cap_count: usize,
    reverted_count: usize,
}

fn run_dry_run_pass(state: &mut DryRunState) -> Result<bool, FindingLimitExceeded> {
    let mut automated = collect_automated(&state.working, &state.working_findings);
    if automated.is_empty() {
        return Ok(false);
    }
    state.passes += 1;
    automated.sort_by_key(|item| (item.start, item.end));
    let overlaps = compute_overlap_mask(&automated);
    let mut pass_applied = 0_usize;

    for (idx, item) in automated.into_iter().enumerate().rev() {
        if overlaps[idx] {
            state.skipped_overlap_count += 1;
            state
                .actions
                .push(record(&item, DryRunActionStatus::SkippedOverlap));
            continue;
        }
        if state.verifications >= MAX_DRY_RUN_VERIFICATIONS {
            state.skipped_cap_count += 1;
            if state.actions.len() < 1_024 {
                state
                    .actions
                    .push(record(&item, DryRunActionStatus::SkippedVerificationCap));
            }
            continue;
        }
        if verify_and_apply_candidate(state, &item)? {
            pass_applied += 1;
        }
    }

    Ok(pass_applied > 0)
}

fn verify_and_apply_candidate(
    state: &mut DryRunState,
    item: &AutomatedCandidate,
) -> Result<bool, FindingLimitExceeded> {
    let still_present = state.working_findings.iter().any(|finding| {
        finding.rule_id == item.finding.rule_id && finding.span == item.finding.span
    });
    if !still_present
        || item.start > item.end
        || item.end > state.working.len()
        || !state.working.is_char_boundary(item.start)
        || !state.working.is_char_boundary(item.end)
    {
        return Ok(false);
    }
    state.verifications += 1;

    let mut trial = state.working.clone();
    trial.replace_range(item.start..item.end, &item.replacement);

    if !preserves_fidelity(&state.working, &trial) {
        state.reverted_count += 1;
        state
            .actions
            .push(record(item, DryRunActionStatus::RevertedFidelityGuard));
        return Ok(false);
    }

    let trial_findings = lint_text_bounded(&trial, MAX_DRY_RUN_FINDINGS)?;
    let comparison = EditorialComparison::compute_for_texts(
        &state.working,
        &trial,
        state.working_findings.clone(),
        trial_findings.clone(),
    );
    let own_left = comparison.retained_findings.iter().any(|retained| {
        retained.rule_id == item.finding.rule_id && retained.span == item.finding.span
    });
    if own_left {
        state.reverted_count += 1;
        state
            .actions
            .push(record(item, DryRunActionStatus::RevertedOwnFindingLeft));
        return Ok(false);
    }
    if !comparison.introduced_findings.is_empty() {
        state.reverted_count += 1;
        state
            .actions
            .push(record(item, DryRunActionStatus::RevertedIntroducedFinding));
        return Ok(false);
    }

    state.working = trial;
    state.working_findings = trial_findings;
    state.applied_count += 1;
    state
        .actions
        .push(record(item, DryRunActionStatus::Applied));
    Ok(true)
}

fn collect_skipped_reviews(state: &mut DryRunState) {
    for finding in &state.working_findings {
        let is_review = finding.action.as_ref().is_none_or(|action| {
            matches!(
                action.kind,
                ProposedActionKind::Review | ProposedActionKind::Retain
            )
        });
        if is_review {
            state.skipped_review_count += 1;
            state.actions.push(DryRunActionRecord {
                rule_id: finding.rule_id.clone(),
                action_kind: finding
                    .action
                    .as_ref()
                    .map_or(ProposedActionKind::Review, |action| action.kind),
                span: finding.span,
                status: DryRunActionStatus::SkippedReviewOnly,
            });
        }
    }
}

fn record(item: &AutomatedCandidate, status: DryRunActionStatus) -> DryRunActionRecord {
    DryRunActionRecord {
        rule_id: item.finding.rule_id.clone(),
        action_kind: item.kind,
        span: item.finding.span,
        status,
    }
}

fn collect_automated(text: &str, findings: &[EditorialFinding]) -> Vec<AutomatedCandidate> {
    let mut out = Vec::new();
    for finding in findings {
        let Some(action) = finding.action.as_ref() else {
            continue;
        };
        if !matches!(
            action.kind,
            ProposedActionKind::Remove | ProposedActionKind::Replace
        ) {
            continue;
        }
        let (Some(start), Some(end), Some(replacement)) =
            (action.start, action.end, action.replacement.as_deref())
        else {
            continue;
        };
        let start_usize = usize::try_from(start).unwrap_or(usize::MAX);
        let end_usize = usize::try_from(end).unwrap_or(usize::MAX);
        if start_usize <= end_usize
            && end_usize <= text.len()
            && text.is_char_boundary(start_usize)
            && text.is_char_boundary(end_usize)
        {
            out.push(AutomatedCandidate {
                finding: finding.clone(),
                start: start_usize,
                end: end_usize,
                replacement: replacement.to_owned(),
                kind: action.kind,
            });
        }
    }
    out
}

fn compute_overlap_mask(items: &[AutomatedCandidate]) -> Vec<bool> {
    let mut mask = vec![false; items.len()];
    let mut max_end = 0_usize;
    let mut max_idx = 0_usize;
    for (idx, item) in items.iter().enumerate() {
        if idx > 0 && item.start < max_end {
            mask[idx] = true;
            mask[max_idx] = true;
        }
        if item.end > max_end {
            max_end = item.end;
            max_idx = idx;
        }
    }
    mask
}

fn preserves_fidelity(before: &str, after: &str) -> bool {
    if !newline_events_match(before, after) {
        return false;
    }
    let Ok(left) = protected_occurrences(before, &[]) else {
        return false;
    };
    let Ok(right) = protected_occurrences(after, &[]) else {
        return false;
    };
    if left.len() != right.len() {
        return false;
    }
    left.iter()
        .zip(right.iter())
        .all(|(l, r)| l.kind == r.kind && before.get(l.start..l.end) == after.get(r.start..r.end))
}

fn newline_events_match(left: &str, right: &str) -> bool {
    let collect = |text: &str| -> Vec<u8> {
        let bytes = text.as_bytes();
        let mut out = Vec::new();
        let mut i = 0;
        while i < bytes.len() {
            match bytes[i] {
                b'\r' if bytes.get(i + 1) == Some(&b'\n') => {
                    out.push(b'C');
                    i += 2;
                }
                b'\r' => {
                    out.push(b'R');
                    i += 1;
                }
                b'\n' => {
                    out.push(b'L');
                    i += 1;
                }
                _ => i += 1,
            }
        }
        out
    };
    collect(left) == collect(right)
}
