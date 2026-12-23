//! Unit and held-out verification tests for comparative location matching and lint dry-run actions.

use std::collections::BTreeSet;

use rewrite_types::ProposedActionKind;

use super::held_out::held_out;
use super::{MAX_DRY_RUN_PASSES, compare_editorial_findings, lint_fix_dry_run, lint_text};

#[test]
fn comparison_reports_true_locations_when_earlier_instance_is_removed() {
    let source = "First!!! Second!!! Third!!!";
    let candidate = "First. Second!!! Third!!!";
    let comparison = compare_editorial_findings(source, candidate);
    assert_eq!(comparison.resolved_findings.len(), 1);
    assert_eq!(
        comparison.resolved_findings[0].span.expect("span").column,
        6
    );
    assert_eq!(comparison.retained_findings.len(), 2);
    assert_eq!(
        comparison.retained_findings[0].span.expect("span").column,
        16
    );
    assert_eq!(
        comparison.retained_findings[1].span.expect("span").column,
        25
    );
    assert_eq!(comparison.introduced_findings, []);
}

#[test]
fn lint_fix_dry_run_applies_verified_edits_skips_overlaps_and_recapitalizes() {
    let opener = "That said, the parser preserves line endings.";
    let outcome = lint_fix_dry_run(opener, MAX_DRY_RUN_PASSES).expect("dry run succeeds");
    assert_eq!(outcome.candidate, "The parser preserves line endings.");
    assert_eq!(outcome.applied_count, 1);
    assert_eq!(outcome.reverted_count, 0);
    assert_eq!(outcome.remaining_findings_count, 0);

    let overlapping = "The cache runs due to the fact that it works. In conclusion, the cache runs due to the fact that it works.";
    let overlap_outcome = lint_fix_dry_run(overlapping, MAX_DRY_RUN_PASSES).expect("dry run");
    assert_eq!(overlap_outcome.skipped_overlap_count, 2);
    assert_eq!(overlap_outcome.applied_count, 1);

    let review_only = "In today's rapidly evolving digital landscape, we build software.";
    let review_outcome = lint_fix_dry_run(review_only, MAX_DRY_RUN_PASSES).expect("dry run");
    assert_eq!(review_outcome.candidate, review_only);
    assert_eq!(review_outcome.skipped_review_count, 1);
    assert_eq!(review_outcome.applied_count, 0);
}

#[test]
fn held_out_automated_actions_clear_their_family_without_new_findings() {
    let held_out = held_out();
    let mut automated_families = BTreeSet::new();
    for family in &held_out.families {
        let initial = lint_text(&family.positive.text);
        let has_automated = initial.iter().any(|finding| {
            finding.action.as_ref().is_some_and(|action| {
                matches!(
                    action.kind,
                    ProposedActionKind::Remove | ProposedActionKind::Replace
                )
            })
        });
        if !has_automated {
            continue;
        }
        automated_families.insert(family.rule_id.as_str());
        let dry =
            lint_fix_dry_run(&family.positive.text, MAX_DRY_RUN_PASSES).expect("dry run succeeds");
        assert!(
            dry.applied_count >= 1,
            "{} applied zero actions: {:?}",
            family.rule_id,
            dry.actions
        );
        assert_eq!(
            dry.reverted_count, 0,
            "{} reverted actions: {:?}",
            family.rule_id, dry.actions
        );
        assert_eq!(
            dry.remaining_findings_count, dry.skipped_review_count,
            "{} left automated findings after fix ({}): {:?}",
            family.rule_id, dry.candidate, dry.actions
        );
        assert!(
            dry.remaining_findings_count < initial.len(),
            "{} failed to reduce findings ({} -> {}): {:?}",
            family.rule_id,
            initial.len(),
            dry.remaining_findings_count,
            dry.actions
        );
        assert_eq!(
            compare_editorial_findings(&family.positive.text, &dry.candidate).introduced_findings,
            [],
            "{} introduced findings ({}): {:?}",
            family.rule_id,
            dry.candidate,
            dry.actions
        );
    }
    assert!(
        automated_families.len() >= 12,
        "expected >= 12 automated families, got {}",
        automated_families.len()
    );
}

#[test]
fn numeric_en_dash_ranges_and_long_doc_transition_spacing_stay_clean() {
    let ranges = "Records span 1999\u{2013}2003, 2004\u{2013}2008, 10\u{2013}20, and 30\u{2013}40.";
    assert_eq!(lint_text(ranges), []);

    let spaced = "North \u{2013} south \u{2013} east \u{2013} west.";
    assert_eq!(
        lint_text(spaced)
            .iter()
            .filter(|finding| finding.rule_id == "excessive_dash_density")
            .count(),
        3
    );

    let filler = "word ".repeat(1_050);
    let spaced_transitions =
        format!("Moreover, a. {filler}Furthermore, b. {filler}Additionally, c.");
    assert_eq!(lint_text(&spaced_transitions), []);

    let spaced_summaries =
        format!("In summary, a. {filler}Ultimately, b. {filler}In conclusion, c.");
    assert_eq!(lint_text(&spaced_summaries), []);

    let short_pileup = "Moreover, a. Furthermore, b. Additionally, c.";
    assert_eq!(lint_text(short_pileup).len(), 3);

    let opener_that = "Research shows THAT the cache holds.";
    let outcome_that = lint_fix_dry_run(opener_that, MAX_DRY_RUN_PASSES).expect("dry run");
    assert_eq!(outcome_that.candidate, "The cache holds.");
}
