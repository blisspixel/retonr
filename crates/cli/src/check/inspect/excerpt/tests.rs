use crate::{
    check::inspect::{
        DiffContext, SafeDiff,
        excerpt::{FallbackReason, is_combining_mark},
    },
    render::{contains_multiline_terminal_effect, escape_for_display},
};

fn long_paragraph(edit_word: &str) -> String {
    let mut parts = Vec::new();
    for idx in 0..24 {
        parts.push(format!(
            "During shift {idx} at the north depot, coordinators verified every regional ledger and sealed the daily intake folder."
        ));
    }
    parts.push(format!(
        "Dr. Elena Alvarez reviewed the north storage vault at 4.5 p.m. and confirmed the gate stayed locked. She scheduled {edit_word} inspections for the primary valve. However, emergency winter alerts bypass the normal waiting period."
    ));
    for idx in 24..48 {
        parts.push(format!(
            "During shift {idx} at the south depot, technicians archived the calibration charts and confirmed backup power readiness."
        ));
    }
    parts.join(" ")
}

#[test]
fn full_context_matches_legacy_render_text_byte_for_byte() {
    let source = long_paragraph("weekly");
    let output = long_paragraph("monthly");
    let diff = SafeDiff::compare(source.as_bytes(), output.as_bytes());
    assert_eq!(
        diff.render_text(),
        diff.render_text_with_context(DiffContext::Full)
    );
    assert!(diff.render_text().starts_with("diff: changed\nhunks: 1\n"));
}

#[test]
fn unchanged_documents_stay_identical_across_all_context_modes() {
    let source = long_paragraph("weekly");
    let diff = SafeDiff::compare(source.as_bytes(), source.as_bytes());
    for mode in [
        DiffContext::Full,
        DiffContext::Fixed,
        DiffContext::Sentence,
        DiffContext::Inline,
    ] {
        assert_eq!(
            diff.render_text_with_context(mode),
            "no diff: the original was kept\n"
        );
        let view = diff.excerpt_view(mode);
        assert!(!view.changed);
        assert_eq!(view.hunks.len(), 0);
    }
}

#[test]
fn sentence_context_keeps_antecedent_abbreviations_and_exception() {
    let source = long_paragraph("weekly");
    let output = long_paragraph("monthly");
    let diff = SafeDiff::compare(source.as_bytes(), output.as_bytes());

    let sentence = diff.excerpt_view(DiffContext::Sentence);
    assert_eq!(sentence.hunks.len(), 1);
    let hunk = &sentence.hunks[0];
    assert_eq!(hunk.applied_view, DiffContext::Sentence);
    assert_eq!(hunk.fallback, None);
    assert!(hunk.omitted_prefix_chars > 1_000);
    assert!(hunk.omitted_suffix_chars > 1_000);
    assert!(hunk.source_excerpt.contains("Dr. Elena Alvarez"));
    assert!(hunk.source_excerpt.contains("4.5 p.m."));
    assert!(hunk.source_excerpt.contains("weekly"));
    assert!(hunk.output_excerpt.contains("monthly"));
    assert!(
        hunk.source_excerpt
            .contains("However, emergency winter alerts")
    );
    assert_eq!(hunk.full_source, escape_for_display(&source));
    assert_eq!(hunk.full_output, escape_for_display(&output));

    let rendered = sentence.render_text();
    assert!(rendered.contains("context: sentence"));
    assert!(rendered.contains("view=sentence"));
    assert!(rendered.contains("source_cols="));
    assert!(rendered.contains("edit_source="));
    assert!(rendered.contains("chars omitted..."));
}

#[test]
fn terminal_escaping_is_identical_across_all_modes_and_strips_raw_controls() {
    let mut source = long_paragraph("weekly");
    let mut output = long_paragraph("monthly");
    source = source.replace("primary valve", "\x1b[31mprimary\u{202e}valve\t\u{e0001}");
    output = output.replace("primary valve", "\x1b[31mprimary\u{202e}valve\t\u{e0001}");

    let diff = SafeDiff::compare(source.as_bytes(), output.as_bytes());
    let expected_escaped = escape_for_display("\x1b[31mprimary\u{202e}valve\t\u{e0001}");
    assert_eq!(
        expected_escaped,
        "\\e[31mprimary\\u{202e}valve\\t\\u{e0001}"
    );

    for mode in [
        DiffContext::Full,
        DiffContext::Fixed,
        DiffContext::Sentence,
        DiffContext::Inline,
    ] {
        let view = diff.excerpt_view(mode);
        let rendered = view.render_text();
        assert!(
            !contains_multiline_terminal_effect(&rendered),
            "mode {mode:?} leaked terminal control"
        );
        assert!(view.hunks[0].source_excerpt.contains(&expected_escaped));
        assert!(view.hunks[0].output_excerpt.contains(&expected_escaped));
        assert!(view.hunks[0].full_source.contains(&expected_escaped));
        assert!(view.hunks[0].full_output.contains(&expected_escaped));
    }
}

#[test]
fn combining_marks_are_never_split_at_edit_or_excerpt_boundaries() {
    let prefix = "Archive note ".repeat(40);
    let suffix = " archive tail".repeat(40);
    let source = format!("{prefix}near cafe\u{0301} and re\u{0301}sume\u{0301} menu{suffix}");
    let output = format!("{prefix}near cafe and re\u{0301}sume\u{0301} menu{suffix}");

    let diff = SafeDiff::compare(source.as_bytes(), output.as_bytes());
    for mode in [
        DiffContext::Fixed,
        DiffContext::Sentence,
        DiffContext::Inline,
    ] {
        let view = diff.excerpt_view(mode);
        let hunk = &view.hunks[0];
        assert!(
            !hunk
                .source_excerpt
                .chars()
                .next()
                .is_some_and(is_combining_mark),
            "excerpt must not begin with a dangling combining mark"
        );
        assert!(
            !hunk
                .output_excerpt
                .chars()
                .next()
                .is_some_and(is_combining_mark),
            "excerpt must not begin with a dangling combining mark"
        );
        assert!(hunk.source_excerpt.contains("cafe\u{0301}"));
        assert!(hunk.output_excerpt.contains("cafe and"));
    }
}

#[test]
fn uncertain_boundaries_fall_back_to_whole_line_in_sentence_mode() {
    let unbalanced_quote_src = format!(
        "{} She began, \"Open quote never closed. Next sentence weekly. {}",
        "Routine ledger entry stays clear. ".repeat(15),
        "Routine footer entry stays clear. ".repeat(15)
    );
    let unbalanced_quote_out = unbalanced_quote_src.replace("weekly", "monthly");
    let quote_diff = SafeDiff::compare(
        unbalanced_quote_src.as_bytes(),
        unbalanced_quote_out.as_bytes(),
    );
    let quote_view = quote_diff.excerpt_view(DiffContext::Sentence);
    assert_eq!(quote_view.hunks[0].applied_view, DiffContext::Full);
    assert_eq!(
        quote_view.hunks[0].fallback,
        Some(FallbackReason::UncertainBoundary)
    );
    assert_eq!(
        quote_view.hunks[0].source_excerpt,
        quote_view.hunks[0].full_source
    );
    assert!(
        quote_view
            .render_text()
            .contains("view=full fallback=uncertain_boundary")
    );

    let unbalanced_paren_src = format!(
        "{} Note (unclosed clause here. Next word weekly. {}",
        "Routine ledger entry stays clear. ".repeat(15),
        "Routine footer entry stays clear. ".repeat(15)
    );
    let unbalanced_paren_out = unbalanced_paren_src.replace("weekly", "monthly");
    let paren_diff = SafeDiff::compare(
        unbalanced_paren_src.as_bytes(),
        unbalanced_paren_out.as_bytes(),
    );
    let paren_view = paren_diff.excerpt_view(DiffContext::Sentence);
    assert_eq!(
        paren_view.hunks[0].fallback,
        Some(FallbackReason::UncertainBoundary)
    );

    let unpunctuated_src = format!("{} alpha {}", "token ".repeat(120), "entry ".repeat(120));
    let unpunctuated_out = unpunctuated_src.replace("alpha", "beta");
    let unpunct_diff = SafeDiff::compare(unpunctuated_src.as_bytes(), unpunctuated_out.as_bytes());
    let unpunct_view = unpunct_diff.excerpt_view(DiffContext::Sentence);
    assert_eq!(unpunct_view.hunks[0].applied_view, DiffContext::Full);
    assert_eq!(
        unpunct_view.hunks[0].fallback,
        Some(FallbackReason::UncertainBoundary)
    );
}

#[test]
fn ambiguous_repeated_substring_alignment_falls_back_to_whole_line() {
    let repeated = "The audit committee approved the seasonal ledger. ";
    let prefix = "Opening summary remains unchanged for all teams. ".repeat(12);
    let suffix = "Closing summary remains unchanged for all teams. ".repeat(12);
    let source = format!("{prefix}{repeated}{repeated}{suffix}");
    let output = format!("{prefix}{repeated}{suffix}");

    let diff = SafeDiff::compare(source.as_bytes(), output.as_bytes());
    for mode in [
        DiffContext::Fixed,
        DiffContext::Sentence,
        DiffContext::Inline,
    ] {
        let view = diff.excerpt_view(mode);
        assert_eq!(view.hunks[0].applied_view, DiffContext::Full);
        assert_eq!(
            view.hunks[0].fallback,
            Some(FallbackReason::AmbiguousAlignment)
        );
        assert_eq!(view.hunks[0].omitted_prefix_chars, 0);
        assert_eq!(view.hunks[0].omitted_suffix_chars, 0);
        assert_eq!(view.hunks[0].source_excerpt, view.hunks[0].full_source);
        assert_eq!(view.hunks[0].output_excerpt, view.hunks[0].full_output);
        assert!(
            view.render_text()
                .contains("view=full fallback=ambiguous_alignment")
        );
    }
}

#[test]
fn insert_delete_and_short_lines_fall_back_safely_without_losing_edits() {
    let insert_diff = SafeDiff::compare(b"line one\n", b"line one\nbrand new inserted line\n");
    let insert_view = insert_diff.excerpt_view(DiffContext::Sentence);
    assert_eq!(insert_view.hunks[0].applied_view, DiffContext::Full);
    assert_eq!(
        insert_view.hunks[0].fallback,
        Some(FallbackReason::UnpairedHunk)
    );
    assert!(
        insert_view.hunks[0]
            .output_excerpt
            .contains("brand new inserted line")
    );

    let short_diff = SafeDiff::compare(b"Hello world.\n", b"Hello, world!\n");
    for mode in [
        DiffContext::Fixed,
        DiffContext::Sentence,
        DiffContext::Inline,
    ] {
        let view = short_diff.excerpt_view(mode);
        assert_eq!(view.hunks[0].applied_view, DiffContext::Full);
        assert!(matches!(
            view.hunks[0].fallback,
            Some(FallbackReason::ShortOrNoSavings | FallbackReason::UncertainBoundary)
        ));
        assert_eq!(view.hunks[0].source_excerpt, "Hello world.");
        assert_eq!(view.hunks[0].output_excerpt, "Hello, world!");
    }
}

#[test]
fn zero_width_punctuation_insertion_reports_exact_column_and_context() {
    let source = long_paragraph("weekly");
    let output = source.replace("She scheduled weekly", "She scheduled, weekly");
    let diff = SafeDiff::compare(source.as_bytes(), output.as_bytes());
    let view = diff.excerpt_view(DiffContext::Sentence);
    let hunk = &view.hunks[0];
    assert_eq!(hunk.applied_view, DiffContext::Sentence);
    let src_edit = hunk.source_edit.expect("source edit span");
    let out_edit = hunk.output_edit.expect("output edit span");
    assert!(src_edit.zero_width);
    assert!(!out_edit.zero_width);
    assert_eq!(out_edit.start_col, out_edit.end_col);
    assert!(view.render_text().contains("edit_source=at:"));
}
