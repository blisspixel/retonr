//! Bounded deterministic word-level change anchoring for contextual excerpts.
//!
//! Operates strictly on display slices already aligned by `boundaries.rs`,
//! preserving exact character-for-character reconstruction and combining-mark
//! cluster safety without adding external dependencies.

use std::ops::Range;

use crate::render::escape_for_display;

use super::{
    CharSpan,
    boundaries::{is_combining_mark, snap_cluster_end, snap_cluster_start},
};

/// Maximum differing middle tokens aligned via dynamic programming LCS before
/// falling back to a single bounded replacement span.
const MAX_MIDDLE_LCS_TOKENS: usize = 256;

/// Kind of anchored word-level change inside an excerpt.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AnchorKind {
    /// Source token(s) replaced by output token(s).
    Replace,
    /// Output token(s) inserted at a zero-width source location.
    Insert,
    /// Source token(s) deleted at a zero-width output location.
    Delete,
}

/// One anchored word-level edit with exact 1-based line column coordinates.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordAnchor {
    pub(crate) kind: AnchorKind,
    pub(crate) source_span: CharSpan,
    pub(crate) output_span: CharSpan,
    pub(crate) source_word: String,
    pub(crate) output_word: String,
}

/// One terminal-escaped segment of an inline-anchored contextual excerpt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum InlineSegment {
    /// Unchanged surrounding context text (already escaped via `escape_for_display`).
    Unchanged(String),
    /// Deleted text present only in source (already escaped via `escape_for_display`).
    Deleted(String),
    /// Inserted text present only in output (already escaped via `escape_for_display`).
    Inserted(String),
    /// Replaced text pairing source and output (both escaped via `escape_for_display`).
    Replaced { source: String, output: String },
}

/// Word-level anchors and lossless inline segments for one excerpt window.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct InlineAnchorPlan {
    pub(crate) anchors: Vec<WordAnchor>,
    pub(crate) segments: Vec<InlineSegment>,
}

/// Returns whether raw text contains any literal inline diff delimiter sequence.
#[must_use]
pub(super) fn contains_inline_marker_syntax(text: &str) -> bool {
    text.contains("[-") || text.contains("-]") || text.contains("{+") || text.contains("+}")
}

/// Builds bounded word-level anchors and lossless inline segments for an aligned excerpt.
#[must_use]
pub(super) fn build_inline_plan(
    full_source: &str,
    full_output: &str,
    window_start: usize,
    source_window_end: usize,
    output_window_end: usize,
) -> InlineAnchorPlan {
    let source_slice = &full_source[window_start..source_window_end];
    let output_slice = &full_output[window_start..output_window_end];
    let src_tokens = tokenize_units(source_slice);
    let out_tokens = tokenize_units(output_slice);

    let mut prefix = 0_usize;
    let min_tokens = src_tokens.len().min(out_tokens.len());
    while prefix < min_tokens
        && source_slice[src_tokens[prefix].clone()] == output_slice[out_tokens[prefix].clone()]
    {
        prefix += 1;
    }

    let mut suffix = 0_usize;
    let remaining_src = src_tokens.len() - prefix;
    let remaining_out = out_tokens.len() - prefix;
    let max_suffix = remaining_src.min(remaining_out);
    while suffix < max_suffix
        && source_slice[src_tokens[src_tokens.len() - 1 - suffix].clone()]
            == output_slice[out_tokens[out_tokens.len() - 1 - suffix].clone()]
    {
        suffix += 1;
    }

    let mut raw_ops = Vec::new();
    if prefix > 0 {
        let end_src = src_tokens[prefix - 1].end;
        let end_out = out_tokens[prefix - 1].end;
        raw_ops.push(RawOp::Equal(0..end_src, 0..end_out));
    }

    let mid_src = &src_tokens[prefix..src_tokens.len() - suffix];
    let mid_out = &out_tokens[prefix..out_tokens.len() - suffix];
    align_middle_tokens(source_slice, output_slice, mid_src, mid_out, &mut raw_ops);

    if suffix > 0 {
        let start_src = src_tokens[src_tokens.len() - suffix].start;
        let start_out = out_tokens[out_tokens.len() - suffix].start;
        raw_ops.push(RawOp::Equal(
            start_src..source_slice.len(),
            start_out..output_slice.len(),
        ));
    }

    materialize_plan(
        full_source,
        full_output,
        window_start,
        source_slice,
        output_slice,
        &raw_ops,
    )
}

#[derive(Clone, Debug)]
enum RawOp {
    Equal(Range<usize>, Range<usize>),
    Change(Range<usize>, Range<usize>),
}

/// Splits `text` into contiguous alternating whitespace and non-whitespace runs.
fn tokenize_units(text: &str) -> Vec<Range<usize>> {
    let mut tokens = Vec::new();
    let mut chars = text.char_indices();
    let Some((mut start, first_char)) = chars.next() else {
        return tokens;
    };
    let mut in_whitespace = first_char.is_whitespace();
    for (byte_index, ch) in chars {
        if ch.is_whitespace() != in_whitespace {
            tokens.push(start..byte_index);
            start = byte_index;
            in_whitespace = ch.is_whitespace();
        }
    }
    tokens.push(start..text.len());
    tokens
}

fn align_middle_tokens(
    source_slice: &str,
    output_slice: &str,
    mid_src: &[Range<usize>],
    mid_out: &[Range<usize>],
    ops: &mut Vec<RawOp>,
) {
    if mid_src.is_empty() && mid_out.is_empty() {
        return;
    }
    let src_bounds = token_slice_bounds(mid_src, ops, true);
    let out_bounds = token_slice_bounds(mid_out, ops, false);
    if mid_src.is_empty() || mid_out.is_empty() || (mid_src.len() == 1 && mid_out.len() == 1) {
        ops.push(RawOp::Change(src_bounds, out_bounds));
        return;
    }
    if mid_src.len() > MAX_MIDDLE_LCS_TOKENS || mid_out.len() > MAX_MIDDLE_LCS_TOKENS {
        ops.push(RawOp::Change(src_bounds, out_bounds));
        return;
    }

    let rows = mid_src.len() + 1;
    let cols = mid_out.len() + 1;
    let mut table = vec![0_u16; rows * cols];
    for i in (0..mid_src.len()).rev() {
        for j in (0..mid_out.len()).rev() {
            let value = if source_slice[mid_src[i].clone()] == output_slice[mid_out[j].clone()] {
                table[(i + 1) * cols + (j + 1)] + 1
            } else {
                table[(i + 1) * cols + j].max(table[i * cols + (j + 1)])
            };
            table[i * cols + j] = value;
        }
    }

    collect_lcs_ops(
        source_slice,
        output_slice,
        mid_src,
        mid_out,
        &table,
        cols,
        ops,
    );
}

fn token_slice_bounds(tokens: &[Range<usize>], ops: &[RawOp], is_source: bool) -> Range<usize> {
    if let (Some(first), Some(last)) = (tokens.first(), tokens.last()) {
        return first.start..last.end;
    }
    let cursor = ops.last().map_or(0, |op| match op {
        RawOp::Equal(src, out) | RawOp::Change(src, out) => {
            if is_source {
                src.end
            } else {
                out.end
            }
        }
    });
    cursor..cursor
}

fn collect_lcs_ops(
    source_slice: &str,
    output_slice: &str,
    mid_src: &[Range<usize>],
    mid_out: &[Range<usize>],
    table: &[u16],
    cols: usize,
    ops: &mut Vec<RawOp>,
) {
    let mut i = 0_usize;
    let mut j = 0_usize;
    let mut src_cursor = mid_src[0].start;
    let mut out_cursor = mid_out[0].start;

    while i < mid_src.len() || j < mid_out.len() {
        if i < mid_src.len()
            && j < mid_out.len()
            && source_slice[mid_src[i].clone()] == output_slice[mid_out[j].clone()]
        {
            let eq_src = mid_src[i].clone();
            let eq_out = mid_out[j].clone();
            push_merged_op(ops, RawOp::Equal(eq_src.clone(), eq_out.clone()));
            src_cursor = eq_src.end;
            out_cursor = eq_out.end;
            i += 1;
            j += 1;
            continue;
        }
        let change_src_start = src_cursor;
        let change_out_start = out_cursor;
        while i < mid_src.len() || j < mid_out.len() {
            if i < mid_src.len()
                && j < mid_out.len()
                && source_slice[mid_src[i].clone()] == output_slice[mid_out[j].clone()]
            {
                break;
            }
            let take_src = if i >= mid_src.len() {
                false
            } else if j >= mid_out.len() {
                true
            } else {
                table[(i + 1) * cols + j] >= table[i * cols + (j + 1)]
            };
            if take_src {
                src_cursor = mid_src[i].end;
                i += 1;
            } else {
                out_cursor = mid_out[j].end;
                j += 1;
            }
        }
        push_merged_op(
            ops,
            RawOp::Change(change_src_start..src_cursor, change_out_start..out_cursor),
        );
    }
}

fn push_merged_op(ops: &mut Vec<RawOp>, next: RawOp) {
    match (ops.last_mut(), next) {
        (Some(RawOp::Equal(prev_src, prev_out)), RawOp::Equal(next_src, next_out))
        | (Some(RawOp::Change(prev_src, prev_out)), RawOp::Change(next_src, next_out)) => {
            prev_src.end = next_src.end;
            prev_out.end = next_out.end;
        }
        (_, other) => ops.push(other),
    }
}

fn materialize_plan(
    full_source: &str,
    full_output: &str,
    window_start: usize,
    source_slice: &str,
    output_slice: &str,
    ops: &[RawOp],
) -> InlineAnchorPlan {
    let mut anchors = Vec::new();
    let mut segments = Vec::new();

    for op in ops {
        match op {
            RawOp::Equal(src_range, _) => {
                push_unchanged(&mut segments, &source_slice[src_range.clone()]);
            }
            RawOp::Change(src_range, out_range) => {
                materialize_change(
                    full_source,
                    full_output,
                    window_start,
                    source_slice,
                    output_slice,
                    src_range.clone(),
                    out_range.clone(),
                    &mut anchors,
                    &mut segments,
                );
            }
        }
    }

    InlineAnchorPlan { anchors, segments }
}

#[expect(
    clippy::too_many_arguments,
    reason = "internal helper assembling segments and anchors from validated ranges"
)]
fn materialize_change(
    full_source: &str,
    full_output: &str,
    window_start: usize,
    source_slice: &str,
    output_slice: &str,
    src_range: Range<usize>,
    out_range: Range<usize>,
    anchors: &mut Vec<WordAnchor>,
    segments: &mut Vec<InlineSegment>,
) {
    let (prefix_bytes, core_src, core_out, suffix_bytes) =
        trim_identical_outer_punctuation(source_slice, output_slice, src_range, out_range);

    if prefix_bytes > 0 {
        let prefix_start = core_src.start - prefix_bytes;
        push_unchanged(segments, &source_slice[prefix_start..core_src.start]);
    }

    let raw_src = &source_slice[core_src.clone()];
    let raw_out = &output_slice[core_out.clone()];
    let anchor_src = trim_anchor_whitespace(source_slice, core_src.clone());
    let anchor_out = trim_anchor_whitespace(output_slice, core_out.clone());
    let full_src_range = (window_start + anchor_src.start)..(window_start + anchor_src.end);
    let full_out_range = (window_start + anchor_out.start)..(window_start + anchor_out.end);

    let kind = match (raw_src.is_empty(), raw_out.is_empty()) {
        (false, false) => {
            segments.push(InlineSegment::Replaced {
                source: escape_for_display(raw_src),
                output: escape_for_display(raw_out),
            });
            AnchorKind::Replace
        }
        (true, false) => {
            segments.push(InlineSegment::Inserted(escape_for_display(raw_out)));
            AnchorKind::Insert
        }
        (false, true) => {
            segments.push(InlineSegment::Deleted(escape_for_display(raw_src)));
            AnchorKind::Delete
        }
        (true, true) => return,
    };

    anchors.push(WordAnchor {
        kind,
        source_span: CharSpan::from_byte_range(full_source, full_src_range),
        output_span: CharSpan::from_byte_range(full_output, full_out_range),
        source_word: escape_for_display(&source_slice[anchor_src]),
        output_word: escape_for_display(&output_slice[anchor_out]),
    });

    if suffix_bytes > 0 {
        let suffix_end = core_src.end + suffix_bytes;
        push_unchanged(segments, &source_slice[core_src.end..suffix_end]);
    }
}

fn trim_identical_outer_punctuation(
    source_slice: &str,
    output_slice: &str,
    mut src: Range<usize>,
    mut out: Range<usize>,
) -> (usize, Range<usize>, Range<usize>, usize) {
    let mut prefix_bytes = 0_usize;
    let mut suffix_bytes = 0_usize;
    if src.is_empty() || out.is_empty() {
        return (0, src, out, 0);
    }

    while let (Some(src_ch), Some(out_ch)) = (
        source_slice[src.clone()].chars().next(),
        output_slice[out.clone()].chars().next(),
    ) {
        if src_ch != out_ch || !is_leading_outer_punct(src_ch) {
            break;
        }
        let step = src_ch.len_utf8();
        if src.start + step >= src.end || out.start + step >= out.end {
            break;
        }
        if source_slice[src.start + step..src.end]
            .chars()
            .next()
            .is_some_and(is_combining_mark)
            || output_slice[out.start + step..out.end]
                .chars()
                .next()
                .is_some_and(is_combining_mark)
        {
            break;
        }
        src.start += step;
        out.start += step;
        prefix_bytes += step;
    }

    while let (Some(src_ch), Some(out_ch)) = (
        source_slice[src.clone()].chars().next_back(),
        output_slice[out.clone()].chars().next_back(),
    ) {
        if src_ch != out_ch || !is_trailing_outer_punct(src_ch) {
            break;
        }
        let step = src_ch.len_utf8();
        if src.end - step <= src.start || out.end - step <= out.start {
            break;
        }
        src.end -= step;
        out.end -= step;
        suffix_bytes += step;
    }

    let safe_src_start = snap_cluster_start(source_slice, src.start);
    let safe_out_start = snap_cluster_start(output_slice, out.start);
    if safe_src_start != src.start || safe_out_start != out.start {
        src.start -= prefix_bytes;
        out.start -= prefix_bytes;
        prefix_bytes = 0;
    }
    let safe_src_end = snap_cluster_end(source_slice, src.end);
    let safe_out_end = snap_cluster_end(output_slice, out.end);
    if safe_src_end != src.end || safe_out_end != out.end {
        src.end += suffix_bytes;
        out.end += suffix_bytes;
        suffix_bytes = 0;
    }

    (prefix_bytes, src, out, suffix_bytes)
}

const fn is_leading_outer_punct(ch: char) -> bool {
    matches!(ch, '(' | '[' | '{' | '"' | '\'' | '\u{201c}' | '\u{2018}')
}

const fn is_trailing_outer_punct(ch: char) -> bool {
    matches!(
        ch,
        '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '}' | '"' | '\'' | '\u{201d}' | '\u{2019}'
    )
}

/// Trims boundary whitespace from an anchor span unless the entire span is whitespace.
fn trim_anchor_whitespace(slice: &str, range: Range<usize>) -> Range<usize> {
    let text = &slice[range.clone()];
    if text.is_empty() || text.chars().all(char::is_whitespace) {
        return range;
    }
    let trimmed_start = text.len() - text.trim_start().len();
    let trimmed_end = text.trim_end().len();
    (range.start + trimmed_start)..(range.start + trimmed_end)
}

fn push_unchanged(segments: &mut Vec<InlineSegment>, raw: &str) {
    if raw.is_empty() {
        return;
    }
    let escaped = escape_for_display(raw);
    if let Some(InlineSegment::Unchanged(existing)) = segments.last_mut() {
        existing.push_str(&escaped);
    } else {
        segments.push(InlineSegment::Unchanged(escaped));
    }
}
