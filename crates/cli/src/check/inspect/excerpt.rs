//! Optional contextual excerpt views for long unwrapped lines in `SafeDiff`.
//!
//! This module is display-only and never participates in candidate approval,
//! rewriting, or byte emission. Default `--diff` remains full-line escaped text.

use std::{fmt::Write as _, ops::Range};

use crate::render::escape_for_display;

mod anchor;
mod boundaries;
#[cfg(test)]
mod comparison_tests;
mod inline;
#[cfg(test)]
mod negative_controls_tests;
#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) use anchor::AnchorKind;
pub(crate) use anchor::{InlineSegment, WordAnchor};
use anchor::{build_inline_plan, contains_inline_marker_syntax};
#[cfg(test)]
pub(crate) use boundaries::is_combining_mark;
use boundaries::{AlignedWindow, align_changed_span, fixed_window, sentence_window};
#[cfg(test)]
pub(crate) use inline::{reconstruct_output, reconstruct_source};

/// Do not replace a prefix or suffix this short with an omission marker.
const MIN_OMISSION_CHARS: usize = 32;

/// Optional display mode for `--diff` on long unwrapped lines.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum DiffContext {
    /// Complete escaped source and output lines (default contract).
    #[default]
    Full,
    /// Fixed-width character excerpt around each changed span.
    Fixed,
    /// Enclosing sentence and one immediate neighboring sentence on each available side.
    Sentence,
    /// Enclosing sentence and immediate neighbors with non-color-only inline word anchors.
    Inline,
}

impl DiffContext {
    /// Stable lowercase label used in rendered diff headers and hunk metadata.
    #[must_use]
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Fixed => "fixed",
            Self::Sentence => "sentence",
            Self::Inline => "inline",
        }
    }
}

/// Reason an excerpt mode fell back to displaying the full escaped line.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FallbackReason {
    /// Insert or delete hunk has no paired unchanged side to align against.
    UnpairedHunk,
    /// Line is short or excerpting would not omit enough characters to help.
    ShortOrNoSavings,
    /// Repeated-substring overlap makes edit placement ambiguous.
    AmbiguousAlignment,
    /// Sentence, quotation, or bracket boundaries are uncertain.
    UncertainBoundary,
    /// Excerpt prose already contains literal inline delimiter syntax (`[-`, `-]`, `{+`, `+}`).
    MarkerCollision,
}

impl FallbackReason {
    /// Stable lowercase fallback label used in rendered hunk metadata.
    #[must_use]
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::UnpairedHunk => "unpaired_hunk",
            Self::ShortOrNoSavings => "short_line",
            Self::AmbiguousAlignment => "ambiguous_alignment",
            Self::UncertainBoundary => "uncertain_boundary",
            Self::MarkerCollision => "marker_collision",
        }
    }
}

/// One-based Unicode scalar column span within a single display line.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct CharSpan {
    /// One-based start column, or `0` for an empty line.
    pub(crate) start_col: usize,
    /// One-based inclusive end column, or `0` when zero-width or empty.
    pub(crate) end_col: usize,
    /// Total Unicode scalar characters in the line.
    pub(crate) total_chars: usize,
    /// True when this span marks a zero-width insertion or deletion point.
    pub(crate) zero_width: bool,
}

impl CharSpan {
    pub(super) fn from_byte_range(line: &str, range: Range<usize>) -> Self {
        let total_chars = line.chars().count();
        let prefix_chars = line[..range.start].chars().count();
        let span_chars = line[range.start..range.end].chars().count();
        if span_chars == 0 {
            Self {
                start_col: prefix_chars.saturating_add(1),
                end_col: 0,
                total_chars,
                zero_width: true,
            }
        } else {
            Self {
                start_col: prefix_chars.saturating_add(1),
                end_col: prefix_chars.saturating_add(span_chars),
                total_chars,
                zero_width: false,
            }
        }
    }

    pub(super) fn format_window(self) -> String {
        if self.total_chars == 0 {
            return "0-0/0".to_owned();
        }
        format!("{}-{}/{}", self.start_col, self.end_col, self.total_chars)
    }

    pub(super) fn format_edit(self) -> String {
        if self.zero_width {
            format!("at:{}", self.start_col)
        } else {
            format!("{}-{}", self.start_col, self.end_col)
        }
    }
}

/// One raw unescaped diff hunk captured alongside `DiffHunk`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RawHunk {
    pub(crate) kind: &'static str,
    pub(crate) source_line: String,
    pub(crate) output_line: String,
    pub(crate) source: Option<String>,
    pub(crate) output: Option<String>,
}

/// One hunk rendered under a requested `DiffContext`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ExcerptHunk {
    pub(crate) kind: &'static str,
    pub(crate) source_line: String,
    pub(crate) output_line: String,
    pub(crate) applied_view: DiffContext,
    pub(crate) fallback: Option<FallbackReason>,
    pub(crate) source_window: Option<CharSpan>,
    pub(crate) output_window: Option<CharSpan>,
    pub(crate) source_edit: Option<CharSpan>,
    pub(crate) output_edit: Option<CharSpan>,
    pub(crate) omitted_prefix_chars: usize,
    pub(crate) omitted_suffix_chars: usize,
    pub(crate) source_excerpt: String,
    pub(crate) output_excerpt: String,
    pub(crate) full_source: String,
    pub(crate) full_output: String,
    pub(crate) anchors: Vec<WordAnchor>,
    pub(crate) inline_segments: Option<Vec<InlineSegment>>,
}

/// Structured display-only excerpt view for a `SafeDiff`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ExcerptView {
    pub(crate) changed: bool,
    pub(crate) requested: DiffContext,
    pub(crate) hunks: Vec<ExcerptHunk>,
}

impl ExcerptView {
    /// Builds a structured view for `mode` while retaining full escaped text.
    #[must_use]
    pub(crate) fn build(changed: bool, raw_hunks: &[RawHunk], mode: DiffContext) -> Self {
        if !changed {
            return Self {
                changed: false,
                requested: mode,
                hunks: Vec::new(),
            };
        }
        let hunks = raw_hunks.iter().map(|raw| build_hunk(raw, mode)).collect();
        Self {
            changed: true,
            requested: mode,
            hunks,
        }
    }

    /// Renders this view as terminal-safe text.
    ///
    /// `DiffContext::Full` preserves the exact legacy `SafeDiff::render_text`
    /// output contract byte for byte.
    #[must_use]
    pub(crate) fn render_text(&self) -> String {
        self.render_text_with_color(false)
    }

    /// Renders this view as terminal-safe text with optional additive ANSI styling.
    ///
    /// `DiffContext::Full`, `DiffContext::Fixed`, and `DiffContext::Sentence`
    /// always emit plain escaped text. `DiffContext::Inline` always emits
    /// non-color-only `[-...-]` / `{+...+}` markers and adds SGR styling only
    /// when `color` is true.
    #[must_use]
    pub(crate) fn render_text_with_color(&self, color: bool) -> String {
        if !self.changed {
            return "no diff: the original was kept\n".to_owned();
        }
        if self.requested == DiffContext::Full {
            let mut text = format!("diff: changed\nhunks: {}\n", self.hunks.len());
            for hunk in &self.hunks {
                let _ = writeln!(
                    text,
                    "{} source_line={} output_line={} source={} output={}",
                    hunk.kind,
                    hunk.source_line,
                    hunk.output_line,
                    hunk.full_source,
                    hunk.full_output
                );
            }
            return text;
        }
        let mut text = format!(
            "diff: changed\ncontext: {}\nhunks: {}\n",
            self.requested.as_str(),
            self.hunks.len()
        );
        for hunk in &self.hunks {
            if self.requested == DiffContext::Inline {
                inline::render_inline_hunk(&mut text, hunk, color);
            } else {
                render_contextual_hunk(&mut text, hunk);
            }
        }
        text
    }
}

fn render_contextual_hunk(text: &mut String, hunk: &ExcerptHunk) {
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
    if hunk.omitted_prefix_chars > 0 || hunk.omitted_suffix_chars > 0 {
        let _ = write!(
            text,
            " omitted_prefix_chars={} omitted_suffix_chars={}",
            hunk.omitted_prefix_chars, hunk.omitted_suffix_chars
        );
    }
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

pub(super) fn format_with_omissions(
    excerpt: &str,
    prefix_omitted: usize,
    suffix_omitted: usize,
) -> String {
    let mut rendered = String::with_capacity(excerpt.len() + 64);
    if prefix_omitted > 0 {
        let _ = write!(rendered, "[...{prefix_omitted} chars omitted...] ");
    }
    rendered.push_str(excerpt);
    if suffix_omitted > 0 {
        let _ = write!(rendered, " [...{suffix_omitted} chars omitted...]");
    }
    rendered
}

fn build_hunk(raw: &RawHunk, mode: DiffContext) -> ExcerptHunk {
    let full_source = raw
        .source
        .as_deref()
        .map_or_else(String::new, escape_for_display);
    let full_output = raw
        .output
        .as_deref()
        .map_or_else(String::new, escape_for_display);
    if mode == DiffContext::Full {
        return full_hunk(raw, None, None, None, Vec::new(), full_source, full_output);
    }
    let (Some(source), Some(output)) = (raw.source.as_deref(), raw.output.as_deref()) else {
        return full_hunk(
            raw,
            Some(FallbackReason::UnpairedHunk),
            None,
            None,
            Vec::new(),
            full_source,
            full_output,
        );
    };
    let alignment = match align_changed_span(source, output) {
        Ok(aligned) => aligned,
        Err(reason) => {
            return full_hunk(
                raw,
                Some(reason),
                None,
                None,
                Vec::new(),
                full_source,
                full_output,
            );
        }
    };
    let source_edit = CharSpan::from_byte_range(source, alignment.source_edit.clone());
    let output_edit = CharSpan::from_byte_range(output, alignment.output_edit.clone());
    let window = match mode {
        DiffContext::Fixed => Ok(fixed_window(source, output, &alignment)),
        DiffContext::Sentence | DiffContext::Inline => sentence_window(source, output, &alignment),
        DiffContext::Full => unreachable!("handled above"),
    };
    let window = match window {
        Ok(window) => window,
        Err(reason) => {
            let fallback_anchors =
                build_inline_plan(source, output, 0, source.len(), output.len()).anchors;
            return full_hunk(
                raw,
                Some(reason),
                Some(source_edit),
                Some(output_edit),
                fallback_anchors,
                full_source,
                full_output,
            );
        }
    };
    materialize_window(
        raw,
        mode,
        source,
        output,
        window,
        source_edit,
        output_edit,
        full_source,
        full_output,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "internal helper assembling one ExcerptHunk from validated spans"
)]
fn materialize_window(
    raw: &RawHunk,
    mode: DiffContext,
    source: &str,
    output: &str,
    window: AlignedWindow,
    source_edit: CharSpan,
    output_edit: CharSpan,
    full_source: String,
    full_output: String,
) -> ExcerptHunk {
    let mut start = window.prefix_bytes;
    let mut suffix = window.suffix_bytes;
    let mut omitted_prefix_chars = source[..start].chars().count();
    let mut omitted_suffix_chars = source[source.len() - suffix..].chars().count();
    if omitted_prefix_chars <= MIN_OMISSION_CHARS {
        start = 0;
        omitted_prefix_chars = 0;
    }
    if omitted_suffix_chars <= MIN_OMISSION_CHARS {
        suffix = 0;
        omitted_suffix_chars = 0;
    }
    if omitted_prefix_chars == 0 && omitted_suffix_chars == 0 {
        let fallback_anchors =
            build_inline_plan(source, output, 0, source.len(), output.len()).anchors;
        return full_hunk(
            raw,
            Some(FallbackReason::ShortOrNoSavings),
            Some(source_edit),
            Some(output_edit),
            fallback_anchors,
            full_source,
            full_output,
        );
    }
    let source_end = source.len() - suffix;
    let output_end = output.len() - suffix;
    let plan = build_inline_plan(source, output, start, source_end, output_end);
    if mode == DiffContext::Inline
        && (contains_inline_marker_syntax(&source[start..source_end])
            || contains_inline_marker_syntax(&output[start..output_end]))
    {
        return full_hunk(
            raw,
            Some(FallbackReason::MarkerCollision),
            Some(source_edit),
            Some(output_edit),
            plan.anchors,
            full_source,
            full_output,
        );
    }
    let source_excerpt = escape_for_display(&source[start..source_end]);
    let output_excerpt = escape_for_display(&output[start..output_end]);
    let inline_segments = (mode == DiffContext::Inline).then_some(plan.segments);
    ExcerptHunk {
        kind: raw.kind,
        source_line: raw.source_line.clone(),
        output_line: raw.output_line.clone(),
        applied_view: mode,
        fallback: None,
        source_window: Some(CharSpan::from_byte_range(source, start..source_end)),
        output_window: Some(CharSpan::from_byte_range(output, start..output_end)),
        source_edit: Some(source_edit),
        output_edit: Some(output_edit),
        omitted_prefix_chars,
        omitted_suffix_chars,
        source_excerpt,
        output_excerpt,
        full_source,
        full_output,
        anchors: plan.anchors,
        inline_segments,
    }
}

fn full_hunk(
    raw: &RawHunk,
    fallback: Option<FallbackReason>,
    source_edit: Option<CharSpan>,
    output_edit: Option<CharSpan>,
    anchors: Vec<WordAnchor>,
    full_source: String,
    full_output: String,
) -> ExcerptHunk {
    let source_window = raw
        .source
        .as_deref()
        .map(|line| CharSpan::from_byte_range(line, 0..line.len()));
    let output_window = raw
        .output
        .as_deref()
        .map(|line| CharSpan::from_byte_range(line, 0..line.len()));
    ExcerptHunk {
        kind: raw.kind,
        source_line: raw.source_line.clone(),
        output_line: raw.output_line.clone(),
        applied_view: DiffContext::Full,
        fallback,
        source_window,
        output_window,
        source_edit,
        output_edit,
        omitted_prefix_chars: 0,
        omitted_suffix_chars: 0,
        source_excerpt: full_source.clone(),
        output_excerpt: full_output.clone(),
        full_source,
        full_output,
        anchors,
        inline_segments: None,
    }
}
