use std::collections::BTreeMap;

use serde::Deserialize;

use crate::{
    check::inspect::{
        DiffContext, SafeDiff,
        excerpt::{ExcerptHunk, is_combining_mark, reconstruct_output, reconstruct_source},
    },
    render::{contains_multiline_terminal_effect, escape_for_display},
};

const FIXTURE_JSON: &str = include_str!("../../../../../../fixtures/cli/diff-excerpt-30.json");

#[derive(Deserialize)]
struct FixtureCorpus {
    schema_version: u32,
    issue: u32,
    display_only: bool,
    fixtures: Vec<ParagraphFixture>,
}

#[derive(Deserialize)]
struct ParagraphFixture {
    id: String,
    category: String,
    edit_kind: String,
    word_count: usize,
    source: String,
    candidate: String,
    edited_source_text: String,
    edited_candidate_text: String,
    required_context_source: String,
    explanation: String,
}

#[derive(Default)]
struct ArmMetrics {
    rendered_chars: Vec<usize>,
    expanded_chars: Vec<usize>,
    context_covered: usize,
}

fn load_corpus() -> FixtureCorpus {
    serde_json::from_str(FIXTURE_JSON).expect("parse diff-excerpt-30.json")
}

fn median_usize(values: &[usize]) -> usize {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[mid]
    } else {
        usize::midpoint(sorted[mid - 1], sorted[mid])
    }
}

fn verify_hunk_invariants(fixture: &ParagraphFixture, hunk: &ExcerptHunk, mode: DiffContext) {
    let escaped_source_full = escape_for_display(&fixture.source);
    let escaped_candidate_full = escape_for_display(&fixture.candidate);
    assert_eq!(
        hunk.full_source, escaped_source_full,
        "{} ({mode:?}): full escaped source must stay available",
        fixture.id
    );
    assert_eq!(
        hunk.full_output, escaped_candidate_full,
        "{} ({mode:?}): full escaped output must stay available",
        fixture.id
    );

    // Zero lost edits: every byte outside the displayed excerpt must be byte-identical
    // between source and candidate, and the marked edited tokens must appear inside.
    let src_win = hunk.source_window.expect("source window");
    let out_win = hunk.output_window.expect("output window");
    let src_chars: Vec<char> = fixture.source.chars().collect();
    let cand_chars: Vec<char> = fixture.candidate.chars().collect();
    assert_eq!(src_win.total_chars, src_chars.len());
    assert_eq!(out_win.total_chars, cand_chars.len());
    assert_eq!(hunk.omitted_prefix_chars, src_win.start_col - 1);
    assert_eq!(hunk.omitted_prefix_chars, out_win.start_col - 1);
    assert_eq!(hunk.omitted_suffix_chars, src_chars.len() - src_win.end_col);
    assert_eq!(
        hunk.omitted_suffix_chars,
        cand_chars.len() - out_win.end_col
    );

    // Omitted prefix and suffix must be character-for-character identical between source and candidate.
    assert_eq!(
        &src_chars[..hunk.omitted_prefix_chars],
        &cand_chars[..hunk.omitted_prefix_chars],
        "{} ({mode:?}): omitted prefix differed (lost edit)",
        fixture.id
    );
    assert_eq!(
        &src_chars[src_win.end_col..],
        &cand_chars[out_win.end_col..],
        "{} ({mode:?}): omitted suffix differed (lost edit)",
        fixture.id
    );

    // Identical terminal escaping: reassembling escaped prefix + excerpt + suffix equals full escaped line.
    let escaped_prefix: String = src_chars[..hunk.omitted_prefix_chars].iter().collect();
    let escaped_suffix: String = src_chars[src_win.end_col..].iter().collect();
    assert_eq!(
        format!(
            "{}{}{}",
            escape_for_display(&escaped_prefix),
            hunk.source_excerpt,
            escape_for_display(&escaped_suffix)
        ),
        escaped_source_full,
        "{} ({mode:?}): source escaping mismatch",
        fixture.id
    );
    assert_eq!(
        format!(
            "{}{}{}",
            escape_for_display(&escaped_prefix),
            hunk.output_excerpt,
            escape_for_display(&escaped_suffix)
        ),
        escaped_candidate_full,
        "{} ({mode:?}): output escaping mismatch",
        fixture.id
    );

    // Combining marks must never be orphaned at the start of an excerpt.
    assert!(
        !hunk
            .source_excerpt
            .chars()
            .next()
            .is_some_and(is_combining_mark),
        "{} ({mode:?}): dangling combining mark at source excerpt start",
        fixture.id
    );
    assert!(
        !hunk
            .output_excerpt
            .chars()
            .next()
            .is_some_and(is_combining_mark),
        "{} ({mode:?}): dangling combining mark at output excerpt start",
        fixture.id
    );
    assert!(
        hunk.source_excerpt
            .contains(&escape_for_display(&fixture.edited_source_text)),
        "{} ({mode:?}): edited source token missing from excerpt",
        fixture.id
    );
    assert!(
        hunk.output_excerpt
            .contains(&escape_for_display(&fixture.edited_candidate_text)),
        "{} ({mode:?}): edited candidate token missing from excerpt",
        fixture.id
    );
}

#[test]
fn thirty_synthetic_paragraphs_meet_corpus_and_phenomenon_requirements() {
    let corpus = load_corpus();
    assert_eq!(corpus.schema_version, 1);
    assert_eq!(corpus.issue, 204);
    assert!(corpus.display_only);
    assert_eq!(corpus.fixtures.len(), 30);

    let mut by_category: BTreeMap<String, usize> = BTreeMap::new();
    let mut touch_up_count = 0_usize;
    let mut word_change_count = 0_usize;

    for fixture in &corpus.fixtures {
        let actual_words = fixture.source.split_whitespace().count();
        assert_eq!(actual_words, fixture.word_count, "{}", fixture.id);
        assert!(
            (500..=1_500).contains(&actual_words),
            "{} word count {actual_words} outside 500..=1500",
            fixture.id
        );
        assert!(!fixture.source.contains('\n'), "{}", fixture.id);
        assert!(!fixture.source.contains('\r'), "{}", fixture.id);
        assert!(!fixture.candidate.contains('\n'), "{}", fixture.id);
        assert!(!fixture.candidate.contains('\r'), "{}", fixture.id);
        assert_ne!(fixture.source, fixture.candidate, "{}", fixture.id);
        assert!(!fixture.explanation.is_empty(), "{}", fixture.id);
        assert!(fixture.source.contains(&fixture.required_context_source));
        *by_category.entry(fixture.category.clone()).or_insert(0) += 1;
        if fixture.edit_kind == "word_change" {
            word_change_count += 1;
        } else {
            touch_up_count += 1;
        }
    }

    for required in [
        "repeated_phrases",
        "shared_names_pronouns",
        "quotes",
        "exceptions",
        "combining_marks",
        "near_ends",
    ] {
        assert_eq!(
            by_category.get(required).copied().unwrap_or(0),
            5,
            "expected 5 fixtures in category {required}"
        );
    }
    assert_eq!(word_change_count, 24);
    assert_eq!(touch_up_count, 6);
}

fn verify_inline_hunk(fixture: &ParagraphFixture, hunk: &ExcerptHunk) {
    let segments = hunk
        .inline_segments
        .as_deref()
        .expect("inline mode must populate segments");
    assert_eq!(
        reconstruct_source(segments),
        hunk.source_excerpt,
        "{}: inline source reconstruction mismatch",
        fixture.id
    );
    assert_eq!(
        reconstruct_output(segments),
        hunk.output_excerpt,
        "{}: inline output reconstruction mismatch",
        fixture.id
    );
    assert_eq!(
        hunk.anchors.len(),
        1,
        "{}: single-edit fixture must emit exactly 1 word anchor",
        fixture.id
    );
    if fixture.edit_kind != "touch_up_punctuation" {
        assert_eq!(
            hunk.anchors[0].source_word,
            escape_for_display(&fixture.edited_source_text),
            "{}: source word anchor must cover full edited word",
            fixture.id
        );
        assert_eq!(
            hunk.anchors[0].output_word,
            escape_for_display(&fixture.edited_candidate_text),
            "{}: output word anchor must cover full edited word",
            fixture.id
        );
    }
}

fn evaluate_excerpt_arm(
    fixture: &ParagraphFixture,
    diff: &SafeDiff,
    mode: DiffContext,
    full_len: usize,
    metrics: &mut ArmMetrics,
) {
    let view = diff.excerpt_view(mode);
    assert_eq!(view.hunks.len(), 1, "{}", fixture.id);
    let hunk = &view.hunks[0];
    assert_eq!(
        hunk.applied_view, mode,
        "{} unexpectedly fell back in {mode:?}: {:?}",
        fixture.id, hunk.fallback
    );
    verify_hunk_invariants(fixture, hunk, mode);
    if mode == DiffContext::Inline {
        verify_inline_hunk(fixture, hunk);
    }

    let rendered = view.render_text();
    assert!(!contains_multiline_terminal_effect(&rendered));
    let rendered_len = rendered.chars().count();
    metrics.rendered_chars.push(rendered_len);

    let covered = hunk
        .source_excerpt
        .contains(&escape_for_display(&fixture.required_context_source));
    if covered {
        metrics.context_covered += 1;
        metrics.expanded_chars.push(rendered_len);
    } else {
        // Count full-line expansion in total characters read when required context is missing.
        metrics.expanded_chars.push(rendered_len + full_len);
    }
}

#[test]
fn offline_three_arm_comparison_achieves_ten_x_reduction_and_preserves_context() {
    let corpus = load_corpus();
    let mut full_metrics = ArmMetrics::default();
    let mut fixed_metrics = ArmMetrics::default();
    let mut sentence_metrics = ArmMetrics::default();
    let mut inline_metrics = ArmMetrics::default();

    for fixture in &corpus.fixtures {
        let diff = SafeDiff::compare(fixture.source.as_bytes(), fixture.candidate.as_bytes());
        let full_text = diff.render_text_with_context(DiffContext::Full);
        assert_eq!(full_text, diff.render_text());
        assert!(!contains_multiline_terminal_effect(&full_text));
        let full_len = full_text.chars().count();
        full_metrics.rendered_chars.push(full_len);
        full_metrics.expanded_chars.push(full_len);
        full_metrics.context_covered += 1;

        for (mode, metrics) in [
            (DiffContext::Fixed, &mut fixed_metrics),
            (DiffContext::Sentence, &mut sentence_metrics),
            (DiffContext::Inline, &mut inline_metrics),
        ] {
            evaluate_excerpt_arm(fixture, &diff, mode, full_len, metrics);
        }

        let unchanged = SafeDiff::compare(fixture.source.as_bytes(), fixture.source.as_bytes());
        for mode in [
            DiffContext::Full,
            DiffContext::Fixed,
            DiffContext::Sentence,
            DiffContext::Inline,
        ] {
            assert_eq!(
                unchanged.render_text_with_context(mode),
                "no diff: the original was kept\n"
            );
        }
    }

    let full_median = median_usize(&full_metrics.rendered_chars);
    let fixed_median = median_usize(&fixed_metrics.rendered_chars);
    let sentence_median = median_usize(&sentence_metrics.rendered_chars);
    let inline_median = median_usize(&inline_metrics.rendered_chars);
    let fixed_expanded_median = median_usize(&fixed_metrics.expanded_chars);
    let sentence_expanded_median = median_usize(&sentence_metrics.expanded_chars);
    let inline_expanded_median = median_usize(&inline_metrics.expanded_chars);

    assert!(full_median >= fixed_median * 10);
    assert!(full_median >= sentence_median * 10);
    assert!(full_median >= inline_median * 10);
    assert!(inline_median < sentence_median);
    assert_eq!(full_median, 15_072);
    assert_eq!(fixed_median, 699);
    assert_eq!(sentence_median, 1_203);
    assert_eq!(inline_median, 785);
    assert_eq!(fixed_metrics.context_covered, 1);
    assert_eq!(sentence_metrics.context_covered, 30);
    assert_eq!(inline_metrics.context_covered, 30);
    assert_eq!(fixed_expanded_median, 15_138);
    assert_eq!(sentence_expanded_median, sentence_median);
    assert_eq!(inline_expanded_median, inline_median);
    assert_eq!(full_metrics.rendered_chars.iter().sum::<usize>(), 448_804);
    assert_eq!(fixed_metrics.rendered_chars.iter().sum::<usize>(), 20_116);
    assert_eq!(
        sentence_metrics.rendered_chars.iter().sum::<usize>(),
        34_672
    );
    assert_eq!(fixed_metrics.expanded_chars.iter().sum::<usize>(), 446_929);
    assert_eq!(
        sentence_metrics.expanded_chars.iter().sum::<usize>(),
        34_672
    );
    let inline_total: usize = inline_metrics.rendered_chars.iter().sum();
    let inline_expanded_total: usize = inline_metrics.expanded_chars.iter().sum();
    assert_eq!(inline_total, 22_839);
    assert_eq!(inline_expanded_total, inline_total);
}
