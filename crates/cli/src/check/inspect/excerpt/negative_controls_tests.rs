use crate::{
    check::inspect::{
        DiffContext, SafeDiff,
        excerpt::{
            AnchorKind, FallbackReason, InlineSegment, is_combining_mark, reconstruct_output,
            reconstruct_source,
        },
    },
    render::{contains_multiline_terminal_effect, escape_for_display},
};

fn build_unwrapped_paragraph(sentences: &[String]) -> String {
    let joined = sentences.join(" ");
    assert!(!joined.contains('\n'));
    assert!(!joined.contains('\r'));
    assert!(
        joined.split_whitespace().count() >= 100,
        "planted negative control must be >= 100 words"
    );
    joined
}

fn filler_sentence(index: usize) -> String {
    format!(
        "During shift {index} at depot {index}, regional stewards audited every archived intake ledger and verified all backup storage seals before handoff."
    )
}

fn strip_ansi_sgr(text: &str) -> String {
    let mut cleaned = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\u{1b}' && chars.peek() == Some(&'[') {
            let _ = chars.next();
            for code_ch in chars.by_ref() {
                if code_ch == 'm' {
                    break;
                }
            }
            continue;
        }
        cleaned.push(ch);
    }
    cleaned
}

fn slice_by_char_span(line: &str, start_col: usize, end_col: usize) -> String {
    line.chars()
        .skip(start_col - 1)
        .take(end_col - start_col + 1)
        .collect()
}

#[test]
fn single_word_edits_across_start_middle_and_end_of_long_unwrapped_paragraphs() {
    let mut base = Vec::new();
    base.push(
        "Inspectors scheduled quarterly reviews for the north annex gate before winter.".to_owned(),
    );
    for idx in 1..=6 {
        base.push(filler_sentence(idx));
    }
    base.push(
        "Dr. Elena Alvarez verified the north valve seal after the overnight pressure drop."
            .to_owned(),
    );
    for idx in 7..=12 {
        base.push(filler_sentence(idx));
    }
    base.push("Final dispatch logs were approved by the harbor supervisor before dusk.".to_owned());

    let source = build_unwrapped_paragraph(&base);
    let cases = [
        ("quarterly", "annual", "north annex gate"),
        ("north valve", "south valve", "Dr. Elena Alvarez"),
        ("approved", "deferred", "harbor supervisor"),
    ];

    for (old_phrase, new_phrase, required_context) in cases {
        let output = source.replacen(old_phrase, new_phrase, 1);
        let diff = SafeDiff::compare(source.as_bytes(), output.as_bytes());
        let view = diff.excerpt_view(DiffContext::Inline);
        assert_eq!(view.hunks.len(), 1);
        let hunk = &view.hunks[0];
        assert_eq!(hunk.applied_view, DiffContext::Inline);
        assert_eq!(hunk.fallback, None);
        assert_eq!(hunk.anchors.len(), 1);

        let anchor = &hunk.anchors[0];
        let old_word = old_phrase.split_whitespace().next().expect("old word");
        let new_word = new_phrase.split_whitespace().next().expect("new word");
        assert_eq!(anchor.kind, AnchorKind::Replace);
        assert_eq!(anchor.source_word, old_word);
        assert_eq!(anchor.output_word, new_word);
        assert_eq!(
            slice_by_char_span(
                &source,
                anchor.source_span.start_col,
                anchor.source_span.end_col
            ),
            old_word
        );
        assert_eq!(
            slice_by_char_span(
                &output,
                anchor.output_span.start_col,
                anchor.output_span.end_col
            ),
            new_word
        );

        let segments = hunk.inline_segments.as_deref().expect("inline segments");
        assert_eq!(reconstruct_source(segments), hunk.source_excerpt);
        assert_eq!(reconstruct_output(segments), hunk.output_excerpt);

        let rendered = view.render_text();
        assert!(!contains_multiline_terminal_effect(&rendered));
        assert!(rendered.contains(&format!("[-{old_word}-]{{+{new_word}+}}")));
        assert!(rendered.contains(required_context));
        assert!(rendered.contains("anchors=1"));
        assert!(rendered.contains("chars omitted..."));

        // Planted anti-truncation control: naive 120-char head truncation loses mid/end edits.
        if old_word != "quarterly" {
            let naive_src_head: String = source.chars().take(120).collect();
            let naive_out_head: String = output.chars().take(120).collect();
            assert_eq!(
                naive_src_head, naive_out_head,
                "naive line-head truncation misses mid/end single-word edit {old_word}->{new_word}"
            );
        }
    }
}

#[test]
fn shared_prefix_and_suffix_single_word_edits_anchor_full_words() {
    let mut parts = Vec::new();
    for idx in 1..=5 {
        parts.push(filler_sentence(idx));
    }
    parts.push(
        "Coordinators noted \"December\" schedules, weekly drills, forty-eight valves, enabled alarms, and one cat near the pier."
            .to_owned(),
    );
    for idx in 6..=10 {
        parts.push(filler_sentence(idx));
    }
    let source = build_unwrapped_paragraph(&parts);

    let pairs = [
        ("December", "November"),
        ("weekly", "monthly"),
        ("forty-eight", "forty-five"),
        ("enabled", "disabled"),
        ("cat", "cats"),
    ];

    for (old_word, new_word) in pairs {
        let output = source.replacen(old_word, new_word, 1);
        let diff = SafeDiff::compare(source.as_bytes(), output.as_bytes());
        let view = diff.excerpt_view(DiffContext::Inline);
        let hunk = &view.hunks[0];
        assert_eq!(hunk.applied_view, DiffContext::Inline);
        assert_eq!(hunk.anchors.len(), 1);
        assert_eq!(hunk.anchors[0].source_word, old_word);
        assert_eq!(hunk.anchors[0].output_word, new_word);

        let rendered = view.render_text();
        assert!(
            rendered.contains(&format!("[-{old_word}-]{{+{new_word}+}}")),
            "expected full-word anchor for {old_word}->{new_word}, got: {rendered}"
        );
    }
}

#[test]
fn repeated_identical_word_edit_localizes_only_the_edited_occurrence() {
    let mut sentences = Vec::new();
    for idx in 1..=6 {
        sentences.push(format!(
            "Station {idx} logs weekly pressure readings for feeder line {idx} and files every signed verification sheet promptly."
        ));
    }
    let source = build_unwrapped_paragraph(&sentences);
    let mut edited_sentences = sentences;
    edited_sentences[3] = edited_sentences[3].replace("weekly", "monthly");
    let output = edited_sentences.join(" ");

    let diff = SafeDiff::compare(source.as_bytes(), output.as_bytes());
    let view = diff.excerpt_view(DiffContext::Inline);
    let hunk = &view.hunks[0];
    assert_eq!(hunk.applied_view, DiffContext::Inline);
    assert_eq!(hunk.anchors.len(), 1);
    assert_eq!(hunk.anchors[0].source_word, "weekly");
    assert_eq!(hunk.anchors[0].output_word, "monthly");
    assert_eq!(
        slice_by_char_span(
            &source,
            hunk.anchors[0].source_span.start_col,
            hunk.anchors[0].source_span.end_col
        ),
        "weekly"
    );

    let rendered = view.render_text();
    assert_eq!(rendered.matches("[-weekly-]{+monthly+}").count(), 1);
    assert!(rendered.contains("Station 4 logs [-weekly-]{+monthly+} pressure readings"));
    assert!(rendered.contains("Station 3 logs weekly"));
    assert!(rendered.contains("Station 5 logs weekly"));
}

#[test]
fn single_word_insertion_and_deletion_preserve_negation_and_exception_context() {
    let mut parts = Vec::new();
    for idx in 1..=5 {
        parts.push(filler_sentence(idx));
    }
    parts.push("The night operator must unlock the auxiliary bypass before sunrise.".to_owned());
    parts.push("However, winter freeze notices suspend that rule until noon.".to_owned());
    for idx in 6..=10 {
        parts.push(filler_sentence(idx));
    }
    let source = build_unwrapped_paragraph(&parts);

    // Single-word insertion ("not").
    let inserted = source.replacen("must unlock", "must not unlock", 1);
    let insert_diff = SafeDiff::compare(source.as_bytes(), inserted.as_bytes());
    let insert_view = insert_diff.excerpt_view(DiffContext::Inline);
    let insert_hunk = &insert_view.hunks[0];
    assert_eq!(insert_hunk.applied_view, DiffContext::Inline);
    assert_eq!(insert_hunk.anchors.len(), 1);
    assert_eq!(insert_hunk.anchors[0].kind, AnchorKind::Insert);
    assert!(insert_hunk.anchors[0].source_span.zero_width);
    assert_eq!(insert_hunk.anchors[0].output_word, "not");
    let insert_segments = insert_hunk
        .inline_segments
        .as_deref()
        .expect("insert segments");
    assert_eq!(
        reconstruct_source(insert_segments),
        insert_hunk.source_excerpt
    );
    assert_eq!(
        reconstruct_output(insert_segments),
        insert_hunk.output_excerpt
    );
    let insert_rendered = insert_view.render_text();
    assert!(insert_rendered.contains("{+not +}"));
    assert!(insert_rendered.contains("However, winter freeze notices suspend that rule"));

    // Single-word deletion ("not").
    let delete_diff = SafeDiff::compare(inserted.as_bytes(), source.as_bytes());
    let delete_view = delete_diff.excerpt_view(DiffContext::Inline);
    let delete_hunk = &delete_view.hunks[0];
    assert_eq!(delete_hunk.applied_view, DiffContext::Inline);
    assert_eq!(delete_hunk.anchors.len(), 1);
    assert_eq!(delete_hunk.anchors[0].kind, AnchorKind::Delete);
    assert!(delete_hunk.anchors[0].output_span.zero_width);
    assert_eq!(delete_hunk.anchors[0].source_word, "not");
    let delete_segments = delete_hunk
        .inline_segments
        .as_deref()
        .expect("delete segments");
    assert_eq!(
        reconstruct_source(delete_segments),
        delete_hunk.source_excerpt
    );
    assert_eq!(
        reconstruct_output(delete_segments),
        delete_hunk.output_excerpt
    );
    let delete_rendered = delete_view.render_text();
    assert!(delete_rendered.contains("[-not -]"));
    assert!(delete_rendered.contains("However, winter freeze notices suspend that rule"));
}

#[test]
fn two_separate_word_edits_in_one_long_paragraph_highlight_only_changed_words() {
    let mut parts = Vec::new();
    for idx in 1..=5 {
        parts.push(filler_sentence(idx));
    }
    parts.push(
        "Inspectors checked the north turbine pressure gauge while archival clerks recorded every unchanged baseline calibration figure across the main floor and east wing."
            .to_owned(),
    );
    for idx in 6..=10 {
        parts.push(filler_sentence(idx));
    }
    let source = build_unwrapped_paragraph(&parts);
    let output = source
        .replacen("north turbine", "south turbine", 1)
        .replacen("east wing", "west wing", 1);

    let diff = SafeDiff::compare(source.as_bytes(), output.as_bytes());
    let view = diff.excerpt_view(DiffContext::Inline);
    let hunk = &view.hunks[0];
    assert_eq!(hunk.applied_view, DiffContext::Inline);
    assert_eq!(hunk.anchors.len(), 2);
    assert_eq!(hunk.anchors[0].source_word, "north");
    assert_eq!(hunk.anchors[0].output_word, "south");
    assert_eq!(hunk.anchors[1].source_word, "east");
    assert_eq!(hunk.anchors[1].output_word, "west");

    let segments = hunk.inline_segments.as_deref().expect("inline segments");
    assert_eq!(reconstruct_source(segments), hunk.source_excerpt);
    assert_eq!(reconstruct_output(segments), hunk.output_excerpt);
    assert!(segments.iter().any(|segment| {
        matches!(
            segment,
            InlineSegment::Unchanged(text) if text.contains("every unchanged baseline calibration figure")
        )
    }));

    let rendered = view.render_text();
    assert!(rendered.contains("anchors=2"));
    assert!(rendered.contains("[-north-]{+south+}"));
    assert!(rendered.contains("[-east-]{+west+}"));
}

#[test]
fn nfd_combining_marks_in_long_paragraph_stay_whole_words_and_cluster_safe() {
    let mut parts = Vec::new();
    for idx in 1..=5 {
        parts.push(filler_sentence(idx));
    }
    parts.push(
        "The regional coordinator reviewed cafe\u{0301} receipts alongside re\u{0301}sume\u{0301} folders before closing the vault."
            .to_owned(),
    );
    for idx in 6..=10 {
        parts.push(filler_sentence(idx));
    }
    let source = build_unwrapped_paragraph(&parts);
    let output = source.replacen("cafe\u{0301}", "cafe", 1);

    let diff = SafeDiff::compare(source.as_bytes(), output.as_bytes());
    let view = diff.excerpt_view(DiffContext::Inline);
    let hunk = &view.hunks[0];
    assert_eq!(hunk.applied_view, DiffContext::Inline);
    assert_eq!(hunk.anchors.len(), 1);
    assert_eq!(hunk.anchors[0].source_word, "cafe\u{0301}");
    assert_eq!(hunk.anchors[0].output_word, "cafe");

    let segments = hunk.inline_segments.as_deref().expect("inline segments");
    for segment in segments {
        let pieces: Vec<&str> = match segment {
            InlineSegment::Unchanged(value)
            | InlineSegment::Deleted(value)
            | InlineSegment::Inserted(value) => vec![value.as_str()],
            InlineSegment::Replaced { source, output } => vec![source.as_str(), output.as_str()],
        };
        for piece in pieces {
            assert!(
                !piece.chars().next().is_some_and(is_combining_mark),
                "segment began with an orphaned combining mark: {piece:?}"
            );
        }
    }
    assert_eq!(reconstruct_source(segments), hunk.source_excerpt);
    assert_eq!(reconstruct_output(segments), hunk.output_excerpt);
}

#[test]
fn literal_marker_collision_falls_back_deterministically_without_ambiguous_delimiters() {
    let mut parts = Vec::new();
    for idx in 1..=5 {
        parts.push(filler_sentence(idx));
    }
    parts.push(
        "Archived template tags such as [-legacy-] and {+note+} remain unchanged when weekly schedules shift."
            .to_owned(),
    );
    for idx in 6..=10 {
        parts.push(filler_sentence(idx));
    }
    let source = build_unwrapped_paragraph(&parts);
    let output = source.replacen("weekly", "monthly", 1);

    let diff = SafeDiff::compare(source.as_bytes(), output.as_bytes());
    let view = diff.excerpt_view(DiffContext::Inline);
    let hunk = &view.hunks[0];
    assert_eq!(hunk.applied_view, DiffContext::Full);
    assert_eq!(hunk.fallback, Some(FallbackReason::MarkerCollision));
    assert!(hunk.inline_segments.is_none());
    assert_eq!(hunk.source_excerpt, hunk.full_source);
    assert_eq!(hunk.output_excerpt, hunk.full_output);
    assert_eq!(hunk.anchors.len(), 1);
    assert_eq!(hunk.anchors[0].source_word, "weekly");
    assert_eq!(hunk.anchors[0].output_word, "monthly");

    let rendered = view.render_text();
    assert!(rendered.contains("view=full fallback=marker_collision"));
    assert!(rendered.contains("source="));
    assert!(rendered.contains("output="));
    assert!(!rendered.contains(" inline="));
}

#[test]
fn hostile_terminal_controls_and_optional_color_preserve_non_color_markers() {
    let mut parts = Vec::new();
    for idx in 1..=5 {
        parts.push(filler_sentence(idx));
    }
    parts.push(
        "Inspectors logged \u{9b}31mweekly\u{202e}checks\u{200b} near valve\u{e0001} seven before dusk."
            .to_owned(),
    );
    for idx in 6..=10 {
        parts.push(filler_sentence(idx));
    }
    let source = build_unwrapped_paragraph(&parts);
    let output = source.replacen("weekly", "monthly", 1);

    let diff = SafeDiff::compare(source.as_bytes(), output.as_bytes());
    let view = diff.excerpt_view(DiffContext::Inline);
    let hunk = &view.hunks[0];
    assert_eq!(hunk.applied_view, DiffContext::Inline);

    let plain = view.render_text_with_color(false);
    assert!(!contains_multiline_terminal_effect(&plain));
    let expected_src = escape_for_display("\u{9b}31mweekly\u{202e}checks\u{200b}");
    let expected_out = escape_for_display("\u{9b}31mmonthly\u{202e}checks\u{200b}");
    assert!(plain.contains(&format!("[-{expected_src}-]{{+{expected_out}+}}")));
    assert!(plain.contains("valve\\u{e0001}"));

    let colored = view.render_text_with_color(true);
    assert!(colored.contains("\u{1b}[31m[-"));
    assert!(colored.contains("\u{1b}[32m{+"));
    assert!(colored.contains("\u{1b}[0m"));
    assert_eq!(
        strip_ansi_sgr(&colored),
        plain,
        "optional color must be strictly additive on top of non-color markers"
    );
    assert!(!contains_multiline_terminal_effect(&strip_ansi_sgr(
        &colored
    )));

    // Unbalanced ANSI CSI `\x1b[31m` has an unclosed `[`, so inline mode fails closed
    // to full-line escaped output without leaking raw ESC.
    let csi_source = source.replace("\u{9b}31m", "\x1b[31m");
    let csi_output = output.replace("\u{9b}31m", "\x1b[31m");
    let csi_diff = SafeDiff::compare(csi_source.as_bytes(), csi_output.as_bytes());
    let csi_view = csi_diff.excerpt_view(DiffContext::Inline);
    assert_eq!(csi_view.hunks[0].applied_view, DiffContext::Full);
    assert_eq!(
        csi_view.hunks[0].fallback,
        Some(FallbackReason::UncertainBoundary)
    );
    let csi_plain = csi_view.render_text_with_color(false);
    assert!(!contains_multiline_terminal_effect(&csi_plain));
    assert!(csi_plain.contains("\\e[31mweekly"));
    assert!(csi_plain.contains("\\e[31mmonthly"));
}
