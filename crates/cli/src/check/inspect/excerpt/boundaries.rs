//! Alignment, windowing, sentence segmentation, and combining-mark boundary helpers.

use std::ops::Range;

use super::FallbackReason;

/// Default character context shown on each side of a changed span in fixed mode.
pub(super) const FIXED_CONTEXT_CHARS: usize = 80;

/// Maximum outward expansion to land on a word boundary in fixed mode.
const FIXED_WORD_SNAP_CHARS: usize = 12;

/// Minimum repeated overlap length (in scalar chars) treated as ambiguous even
/// without an embedded word boundary.
const LONG_REPEAT_AMBIGUITY_CHARS: usize = 8;

/// Common English abbreviations whose trailing period does not end a sentence.
const ABBREVIATIONS: &[&str] = &[
    "mr", "mrs", "ms", "dr", "prof", "sr", "jr", "st", "vs", "etc", "e.g", "i.e", "a.m", "p.m",
    "u.s", "u.k", "u.n", "ph.d", "fig", "no", "vol", "inc", "ltd", "corp", "dept", "gov", "sen",
    "rep", "jan", "feb", "mar", "apr", "aug", "sep", "sept", "oct", "nov", "dec", "sec", "ch",
    "pp", "ed", "al", "approx", "est", "min", "max", "rev", "ref", "art", "par",
];

pub(super) struct LineAlignment {
    pub(super) source_edit: Range<usize>,
    pub(super) output_edit: Range<usize>,
}

#[derive(Clone, Copy)]
pub(super) struct AlignedWindow {
    /// Identical omitted byte length at the start of both `source` and `output`.
    pub(super) prefix_bytes: usize,
    /// Identical omitted byte length at the end of both `source` and `output`.
    pub(super) suffix_bytes: usize,
}

pub(super) fn align_changed_span(
    source: &str,
    output: &str,
) -> Result<LineAlignment, FallbackReason> {
    let common_prefix = common_prefix_bytes(source, output);
    let common_suffix = common_suffix_bytes(source, output);
    let min_len = source.len().min(output.len());
    if common_prefix + common_suffix > min_len {
        let overlap = common_prefix + common_suffix - min_len;
        let overlap_start = common_prefix - overlap;
        if is_ambiguous_repeat(source, overlap_start..common_prefix) {
            return Err(FallbackReason::AmbiguousAlignment);
        }
    }
    let mut prefix = snap_cluster_start(source, common_prefix);
    prefix = prefix.min(snap_cluster_start(output, prefix));
    let remaining_min = min_len.saturating_sub(prefix);
    let mut suffix = common_suffix.min(remaining_min);
    let src_tail = snap_cluster_end(source, source.len() - suffix);
    let out_tail = snap_cluster_end(output, output.len() - suffix);
    suffix = (source.len() - src_tail).min(output.len() - out_tail);
    let source_end = source.len() - suffix;
    let output_end = output.len() - suffix;
    if prefix > source_end || prefix > output_end {
        return Err(FallbackReason::AmbiguousAlignment);
    }
    Ok(LineAlignment {
        source_edit: prefix..source_end,
        output_edit: prefix..output_end,
    })
}

pub(super) fn fixed_window(source: &str, output: &str, alignment: &LineAlignment) -> AlignedWindow {
    let raw_start = step_back_chars(source, alignment.source_edit.start, FIXED_CONTEXT_CHARS);
    let snapped_start = snap_word_start_left(source, raw_start, FIXED_WORD_SNAP_CHARS);
    let prefix_bytes = snap_cluster_start(source, snapped_start).min(alignment.source_edit.start);

    let raw_src_end = step_forward_chars(source, alignment.source_edit.end, FIXED_CONTEXT_CHARS);
    let snapped_src_end = snap_word_end_right(source, raw_src_end, FIXED_WORD_SNAP_CHARS);
    let aligned_src_end = snap_cluster_end(source, snapped_src_end).max(alignment.source_edit.end);

    let raw_out_end = step_forward_chars(output, alignment.output_edit.end, FIXED_CONTEXT_CHARS);
    let snapped_out_end = snap_word_end_right(output, raw_out_end, FIXED_WORD_SNAP_CHARS);
    let aligned_out_end = snap_cluster_end(output, snapped_out_end).max(alignment.output_edit.end);

    let suffix_bytes = (source.len() - aligned_src_end)
        .min(output.len() - aligned_out_end)
        .min(source.len() - alignment.source_edit.end);
    AlignedWindow {
        prefix_bytes,
        suffix_bytes,
    }
}

pub(super) fn sentence_window(
    source: &str,
    output: &str,
    alignment: &LineAlignment,
) -> Result<AlignedWindow, FallbackReason> {
    let source_sentences = segment_sentences(source)?;
    let output_sentences = segment_sentences(output)?;
    let src_range = enclosing_with_neighbors(&source_sentences, alignment.source_edit.clone())?;
    let out_range = enclosing_with_neighbors(&output_sentences, alignment.output_edit.clone())?;

    let prefix_bytes = snap_cluster_start(source, src_range.start.min(out_range.start))
        .min(alignment.source_edit.start);
    let src_suffix = source.len().saturating_sub(src_range.end);
    let out_suffix = output.len().saturating_sub(out_range.end);
    let raw_suffix = src_suffix
        .min(out_suffix)
        .min(source.len().saturating_sub(alignment.source_edit.end));
    let safe_src_end = snap_cluster_end(source, source.len() - raw_suffix);
    let suffix_bytes = source.len() - safe_src_end;
    Ok(AlignedWindow {
        prefix_bytes,
        suffix_bytes,
    })
}

/// Returns whether `ch` is a Unicode combining mark that attaches to a preceding base char.
pub(crate) fn is_combining_mark(ch: char) -> bool {
    matches!(
        ch,
        '\u{0300}'..='\u{036f}'
            | '\u{0483}'..='\u{0489}'
            | '\u{0591}'..='\u{05bd}'
            | '\u{05bf}'
            | '\u{05c1}'..='\u{05c2}'
            | '\u{05c4}'..='\u{05c5}'
            | '\u{05c7}'
            | '\u{0610}'..='\u{061a}'
            | '\u{064b}'..='\u{065f}'
            | '\u{0670}'
            | '\u{0900}'..='\u{0903}'
            | '\u{093a}'..='\u{094f}'
            | '\u{0951}'..='\u{0957}'
            | '\u{0962}'..='\u{0963}'
            | '\u{1ab0}'..='\u{1aff}'
            | '\u{1dc0}'..='\u{1dff}'
            | '\u{20d0}'..='\u{20ff}'
            | '\u{fe20}'..='\u{fe2f}'
    )
}

fn is_ambiguous_repeat(line: &str, overlap: Range<usize>) -> bool {
    let overlap_slice = &line[overlap.clone()];
    if overlap_slice.chars().all(char::is_whitespace) {
        return false;
    }
    if overlap_slice.chars().count() >= LONG_REPEAT_AMBIGUITY_CHARS {
        return true;
    }
    let trim_left = overlap_slice.len() - overlap_slice.trim_start().len();
    let trim_right = overlap_slice.trim_end().len();
    let core_start = overlap.start + trim_left;
    let core_end = overlap.start + trim_right;
    let left_is_boundary = line[..core_start]
        .chars()
        .next_back()
        .is_none_or(|ch| !ch.is_alphanumeric() && !is_combining_mark(ch));
    let right_is_boundary = line[core_end..]
        .chars()
        .next()
        .is_none_or(|ch| !ch.is_alphanumeric() && !is_combining_mark(ch));
    left_is_boundary && right_is_boundary
}

fn common_prefix_bytes(left: &str, right: &str) -> usize {
    let mut matched = 0_usize;
    for (left_char, right_char) in left.chars().zip(right.chars()) {
        if left_char != right_char {
            break;
        }
        matched += left_char.len_utf8();
    }
    matched
}

fn common_suffix_bytes(left: &str, right: &str) -> usize {
    let mut matched = 0_usize;
    for (left_char, right_char) in left.chars().rev().zip(right.chars().rev()) {
        if left_char != right_char {
            break;
        }
        matched += left_char.len_utf8();
    }
    matched
}

fn enclosing_with_neighbors(
    sentences: &[Range<usize>],
    edit: Range<usize>,
) -> Result<Range<usize>, FallbackReason> {
    let mut first = None;
    let mut last = None;
    for (index, sentence) in sentences.iter().enumerate() {
        let touches = if edit.is_empty() {
            sentence.start <= edit.start && edit.start <= sentence.end
        } else {
            sentence.start < edit.end && edit.start < sentence.end
        };
        if touches {
            first.get_or_insert(index);
            last = Some(index);
        }
    }
    let (Some(first_index), Some(last_index)) = (first, last) else {
        return Err(FallbackReason::UncertainBoundary);
    };
    let start_index = first_index.saturating_sub(1);
    let end_index = (last_index + 1).min(sentences.len() - 1);
    Ok(sentences[start_index].start..sentences[end_index].end)
}

#[derive(Default)]
struct DelimiterState {
    in_straight_double_quote: bool,
    curly_double_depth: usize,
    paren_depth: usize,
    bracket_depth: usize,
}

impl DelimiterState {
    fn is_balanced(&self) -> bool {
        !self.in_straight_double_quote
            && self.curly_double_depth == 0
            && self.paren_depth == 0
            && self.bracket_depth == 0
    }

    fn observe(&mut self, ch: char) -> Result<bool, FallbackReason> {
        let was_open = !self.is_balanced();
        match ch {
            '"' => self.in_straight_double_quote = !self.in_straight_double_quote,
            '\u{201c}' => self.curly_double_depth += 1,
            '\u{201d}' => {
                self.curly_double_depth = self
                    .curly_double_depth
                    .checked_sub(1)
                    .ok_or(FallbackReason::UncertainBoundary)?;
            }
            '(' => self.paren_depth += 1,
            ')' => {
                self.paren_depth = self
                    .paren_depth
                    .checked_sub(1)
                    .ok_or(FallbackReason::UncertainBoundary)?;
            }
            '[' => self.bracket_depth += 1,
            ']' => {
                self.bracket_depth = self
                    .bracket_depth
                    .checked_sub(1)
                    .ok_or(FallbackReason::UncertainBoundary)?;
            }
            _ => {}
        }
        Ok(was_open && self.is_balanced())
    }
}

fn segment_sentences(line: &str) -> Result<Vec<Range<usize>>, FallbackReason> {
    let mut state = DelimiterState::default();
    let mut sentences = Vec::new();
    let mut sentence_start = 0_usize;
    let mut prev_char: Option<char> = None;
    let mut chars = line.char_indices().peekable();

    while let Some((byte_index, ch)) = chars.next() {
        let just_closed = state.observe(ch)?;
        let split_end = sentence_split_end(line, byte_index, ch, prev_char, just_closed, &state);
        if let Some(end) = split_end
            && let Some(space_len) = leading_ascii_spaces_before_text(&line[end..])
        {
            sentences.push(sentence_start..end);
            sentence_start = end + space_len;
            while chars.peek().is_some_and(|(idx, _)| *idx < sentence_start) {
                let _ = chars.next();
            }
        }
        prev_char = Some(ch);
    }

    if !state.is_balanced() {
        return Err(FallbackReason::UncertainBoundary);
    }
    if sentence_start < line.len() {
        sentences.push(sentence_start..line.len());
    }
    if sentences.len() < 2 {
        return Err(FallbackReason::UncertainBoundary);
    }
    Ok(sentences)
}

fn sentence_split_end(
    line: &str,
    byte_index: usize,
    ch: char,
    prev_char: Option<char>,
    just_closed: bool,
    state: &DelimiterState,
) -> Option<usize> {
    if state.is_balanced() && matches!(ch, '.' | '!' | '?') {
        if ch == '.' && is_non_terminal_dot(line, byte_index) {
            return None;
        }
        return Some(byte_index + ch.len_utf8());
    }
    if just_closed && prev_char.is_some_and(|prev| matches!(prev, '.' | '!' | '?')) {
        let end = byte_index + ch.len_utf8();
        if !next_starts_lowercase_continuation(&line[end..]) {
            return Some(end);
        }
    }
    None
}

fn leading_ascii_spaces_before_text(rest: &str) -> Option<usize> {
    let mut spaces = 0_usize;
    for ch in rest.chars() {
        if ch == ' ' || ch == '\t' {
            spaces += ch.len_utf8();
        } else {
            return (spaces > 0).then_some(spaces);
        }
    }
    None
}

fn next_starts_lowercase_continuation(rest: &str) -> bool {
    let trimmed = rest.trim_start_matches([' ', '\t']);
    trimmed
        .chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_lowercase())
}

fn is_non_terminal_dot(line: &str, dot_byte: usize) -> bool {
    let after = &line[dot_byte + 1..];
    if !after.starts_with([' ', '\t']) {
        return true;
    }
    if line[..dot_byte].ends_with('.') && next_starts_lowercase_continuation(after) {
        return true;
    }
    is_abbreviation_before_dot(line, dot_byte)
}

fn is_abbreviation_before_dot(line: &str, dot_byte: usize) -> bool {
    let prefix = &line[..dot_byte];
    let token_start = prefix
        .rfind(|ch: char| ch.is_whitespace())
        .map_or(0, |idx| idx + 1);
    let token =
        prefix[token_start..].trim_start_matches(['"', '\'', '(', '[', '\u{201c}', '\u{2018}']);
    if token.is_empty() {
        return false;
    }
    if token.len() == 1 && token.as_bytes()[0].is_ascii_uppercase() {
        return true;
    }
    let lowered = token.to_ascii_lowercase();
    ABBREVIATIONS.contains(&lowered.as_str())
}

fn step_back_chars(text: &str, byte_offset: usize, count: usize) -> usize {
    let mut current = byte_offset;
    for (index, (char_byte, _)) in text[..byte_offset].char_indices().rev().enumerate() {
        current = char_byte;
        if index + 1 >= count {
            break;
        }
    }
    current
}

fn step_forward_chars(text: &str, byte_offset: usize, count: usize) -> usize {
    let mut current = byte_offset;
    for (index, (rel_byte, ch)) in text[byte_offset..].char_indices().enumerate() {
        current = byte_offset + rel_byte + ch.len_utf8();
        if index + 1 >= count {
            break;
        }
    }
    current
}

fn snap_word_start_left(text: &str, start: usize, max_expand: usize) -> usize {
    if start == 0
        || text[..start]
            .chars()
            .next_back()
            .is_some_and(char::is_whitespace)
    {
        return start;
    }
    for (steps, (char_byte, ch)) in text[..start].char_indices().rev().enumerate() {
        if ch.is_whitespace() {
            return char_byte + ch.len_utf8();
        }
        if steps + 1 >= max_expand {
            break;
        }
    }
    start
}

fn snap_word_end_right(text: &str, end: usize, max_expand: usize) -> usize {
    if end >= text.len() || text[end..].chars().next().is_some_and(char::is_whitespace) {
        return end.min(text.len());
    }
    for (steps, (rel_byte, ch)) in text[end..].char_indices().enumerate() {
        if ch.is_whitespace() {
            return end + rel_byte;
        }
        if steps + 1 >= max_expand {
            break;
        }
    }
    end
}

pub(super) fn snap_cluster_start(text: &str, mut offset: usize) -> usize {
    while offset > 0 && !text.is_char_boundary(offset) {
        offset -= 1;
    }
    if offset == 0 || offset >= text.len() {
        return offset.min(text.len());
    }
    if text[offset..].chars().next().is_some_and(is_combining_mark) {
        for (char_byte, ch) in text[..offset].char_indices().rev() {
            offset = char_byte;
            if !is_combining_mark(ch) {
                break;
            }
        }
    }
    offset
}

pub(super) fn snap_cluster_end(text: &str, mut offset: usize) -> usize {
    while offset < text.len() && !text.is_char_boundary(offset) {
        offset += 1;
    }
    while let Some(ch) = text[offset..].chars().next() {
        if !is_combining_mark(ch) {
            break;
        }
        offset += ch.len_utf8();
    }
    offset
}
