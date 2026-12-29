//! Non-color-only inline contextual diff rendering and lossless reconstruction.
//!
//! Plain output marks every word-level deletion with `[-...-]` and every
//! insertion with `{+...+}`. When optional terminal color is enabled, ANSI SGR
//! styling is strictly additive around those delimiters so stripping color
//! recovers the exact plain output byte for byte.

use std::fmt::Write as _;

use crate::presentation::{Role, paint};

use super::{
    ExcerptHunk,
    anchor::{InlineSegment, WordAnchor},
    format_with_omissions,
};

/// Renders one `DiffContext::Inline` hunk line with non-color-only markers.
pub(super) fn render_inline_hunk(text: &mut String, hunk: &ExcerptHunk, color: bool) {
    let _ = write!(
        text,
        "{} source_line={} output_line={} view={}",
        hunk.kind,
        hunk.source_line,
        hunk.output_line,
        hunk.applied_view.as_str()
    );
    if let Some(reason) = hunk.fallback {
        let _ = write!(text, " fallback={}", reason.as_str());
    }
    if let (Some(src_win), Some(out_win)) = (hunk.source_window, hunk.output_window) {
        let _ = write!(
            text,
            " source_cols={} output_cols={}",
            src_win.format_window(),
            out_win.format_window()
        );
    }
    if let (Some(src_edit), Some(out_edit)) = (hunk.source_edit, hunk.output_edit) {
        let _ = write!(
            text,
            " edit_source={} edit_output={}",
            src_edit.format_edit(),
            out_edit.format_edit()
        );
    }
    if !hunk.anchors.is_empty() {
        let _ = write!(
            text,
            " word_source={} word_output={} anchors={}",
            format_anchor_spans(&hunk.anchors, true),
            format_anchor_spans(&hunk.anchors, false),
            hunk.anchors.len()
        );
    }
    if hunk.omitted_prefix_chars > 0 || hunk.omitted_suffix_chars > 0 {
        let _ = write!(
            text,
            " omitted_prefix_chars={} omitted_suffix_chars={}",
            hunk.omitted_prefix_chars, hunk.omitted_suffix_chars
        );
    }
    if let Some(segments) = hunk.inline_segments.as_deref() {
        let body = render_inline_segments(segments, color);
        let inline_rendered =
            format_with_omissions(&body, hunk.omitted_prefix_chars, hunk.omitted_suffix_chars);
        let _ = writeln!(text, " inline={inline_rendered}");
    } else {
        let source_rendered = format_with_omissions(
            &hunk.source_excerpt,
            hunk.omitted_prefix_chars,
            hunk.omitted_suffix_chars,
        );
        let output_rendered = format_with_omissions(
            &hunk.output_excerpt,
            hunk.omitted_prefix_chars,
            hunk.omitted_suffix_chars,
        );
        let _ = writeln!(text, " source={source_rendered} output={output_rendered}");
    }
}

/// Formats inline segments with non-color-only `[-...-]` / `{+...+}` delimiters.
#[must_use]
pub(super) fn render_inline_segments(segments: &[InlineSegment], color: bool) -> String {
    let mut rendered = String::new();
    for segment in segments {
        match segment {
            InlineSegment::Unchanged(value) => rendered.push_str(value),
            InlineSegment::Deleted(source) => {
                let marked = format!("[-{source}-]");
                rendered.push_str(&paint(color, Role::Error, &marked));
            }
            InlineSegment::Inserted(output) => {
                let marked = format!("{{+{output}+}}");
                rendered.push_str(&paint(color, Role::Success, &marked));
            }
            InlineSegment::Replaced { source, output } => {
                let deleted = format!("[-{source}-]");
                let inserted = format!("{{+{output}+}}");
                rendered.push_str(&paint(color, Role::Error, &deleted));
                rendered.push_str(&paint(color, Role::Success, &inserted));
            }
        }
    }
    rendered
}

/// Reconstructs the exact escaped source excerpt from inline segments.
#[cfg(test)]
#[must_use]
pub(crate) fn reconstruct_source(segments: &[InlineSegment]) -> String {
    let mut out = String::new();
    for segment in segments {
        match segment {
            InlineSegment::Unchanged(value)
            | InlineSegment::Deleted(value)
            | InlineSegment::Replaced { source: value, .. } => out.push_str(value),
            InlineSegment::Inserted(_) => {}
        }
    }
    out
}

/// Reconstructs the exact escaped output excerpt from inline segments.
#[cfg(test)]
#[must_use]
pub(crate) fn reconstruct_output(segments: &[InlineSegment]) -> String {
    let mut out = String::new();
    for segment in segments {
        match segment {
            InlineSegment::Unchanged(value)
            | InlineSegment::Inserted(value)
            | InlineSegment::Replaced { output: value, .. } => out.push_str(value),
            InlineSegment::Deleted(_) => {}
        }
    }
    out
}

fn format_anchor_spans(anchors: &[WordAnchor], is_source: bool) -> String {
    let mut formatted = String::new();
    for (index, anchor) in anchors.iter().enumerate() {
        if index > 0 {
            formatted.push(',');
        }
        let span = if is_source {
            anchor.source_span
        } else {
            anchor.output_span
        };
        formatted.push_str(&span.format_edit());
    }
    formatted
}
