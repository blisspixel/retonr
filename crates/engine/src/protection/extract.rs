use std::{collections::BTreeMap, sync::LazyLock};

use regex::Regex;

use super::{MAX_PROTECTED_OCCURRENCES, ProtectedKind, ProtectionError};

static URL_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"https?://[^\s<>\"']+"#).expect("static URL regex must compile"));
static EMAIL_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}")
        .expect("static email regex must compile")
});
static NUMBER_BODY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:[$€£])?(?:\.\d+|(?:\d{1,3}(?:,\d{3})+|\d+)(?:\.\d+)?)")
        .expect("static number body regex must compile")
});

const COMPARISON_OPERATORS: [&str; 7] = ["!=", "==", "<=", ">=", "<", ">", "="];

const MAX_PROTECTION_MATCH_SPANS: usize = MAX_PROTECTED_OCCURRENCES * 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct MatchSpan {
    pub start: usize,
    pub end: usize,
    pub kind: ProtectedKind,
}

pub(super) fn collect_source_spans(
    source: &str,
    declared_terms: &[String],
) -> Result<Vec<MatchSpan>, ProtectionError> {
    let mut spans = Vec::new();
    for term in declared_terms.iter().filter(|term| !term.is_empty()) {
        for (start, value) in source.match_indices(term) {
            add_match_span(
                &mut spans,
                MatchSpan {
                    start,
                    end: start + value.len(),
                    kind: ProtectedKind::DeclaredTerm,
                },
            )?;
        }
    }
    add_typed_spans(&mut spans, source)?;
    Ok(spans)
}

pub(super) fn typed_counts(
    text: &str,
) -> Result<BTreeMap<(ProtectedKind, String), usize>, ProtectionError> {
    let mut counts = BTreeMap::new();
    for span in selected_typed_spans(text)? {
        *counts
            .entry((span.kind, text[span.start..span.end].to_owned()))
            .or_default() += 1;
    }
    Ok(counts)
}

pub(super) fn selected_typed_spans(text: &str) -> Result<Vec<MatchSpan>, ProtectionError> {
    let mut spans = Vec::new();
    add_typed_spans(&mut spans, text)?;
    select_non_overlapping(spans)
}

pub(super) fn select_non_overlapping(
    mut spans: Vec<MatchSpan>,
) -> Result<Vec<MatchSpan>, ProtectionError> {
    spans.sort_by(|left, right| {
        left.start
            .cmp(&right.start)
            .then_with(|| right.end.cmp(&left.end))
            .then_with(|| left.kind.cmp(&right.kind))
    });
    let mut selected = Vec::new();
    for span in spans {
        if selected
            .last()
            .is_none_or(|previous: &MatchSpan| span.start >= previous.end)
        {
            if selected.len() == MAX_PROTECTED_OCCURRENCES {
                return Err(ProtectionError::ResourceLimit);
            }
            selected.push(span);
        }
    }
    Ok(selected)
}

pub(super) fn is_exact_typed_span(
    spans: &[MatchSpan],
    start: usize,
    end: usize,
    kind: ProtectedKind,
) -> bool {
    spans
        .iter()
        .any(|span| span.start == start && span.end == end && span.kind == kind)
}

fn add_typed_spans(spans: &mut Vec<MatchSpan>, source: &str) -> Result<(), ProtectionError> {
    add_url_matches(spans, source)?;
    add_regex_matches(spans, source, &EMAIL_PATTERN, ProtectedKind::Email)?;
    add_number_matches(spans, source)?;
    add_comparison_matches(spans, source)?;
    Ok(())
}

fn add_number_matches(spans: &mut Vec<MatchSpan>, source: &str) -> Result<(), ProtectionError> {
    let mut index = 0;
    while index < source.len() {
        if let Some(end) = number_span_end(source, index) {
            add_match_span(
                spans,
                MatchSpan {
                    start: index,
                    end,
                    kind: ProtectedKind::Number,
                },
            )?;
            index = end;
            continue;
        }
        index += next_char_len(source, index);
    }
    Ok(())
}

fn number_span_end(source: &str, index: usize) -> Option<usize> {
    let rest = &source[index..];
    let first = rest.chars().next()?;
    let body_offset = if is_number_sign(first) {
        if preceded_by_alphanumeric(source, index) {
            return None;
        }
        first.len_utf8()
    } else {
        0
    };
    let body = NUMBER_BODY.find(&rest[body_offset..])?;
    let mut end = index + body_offset + body.end();
    loop {
        let after = source.get(end..)?;
        if !after.starts_with('/') {
            break;
        }
        let Some(next) = NUMBER_BODY.find(&after[1..]) else {
            break;
        };
        if next.end() == 0 {
            break;
        }
        end += 1 + next.end();
    }
    if source.get(end..).is_some_and(|tail| tail.starts_with('%')) {
        end += 1;
    }
    Some(end)
}

fn add_comparison_matches(spans: &mut Vec<MatchSpan>, source: &str) -> Result<(), ProtectionError> {
    let mut index = 0;
    while index < source.len() {
        let rest = &source[index..];
        if let Some(operator) = COMPARISON_OPERATORS
            .iter()
            .copied()
            .find(|operator| rest.starts_with(operator))
        {
            let end = index + operator.len();
            add_match_span(
                spans,
                MatchSpan {
                    start: index,
                    end,
                    kind: ProtectedKind::Number,
                },
            )?;
            index = end;
            continue;
        }
        index += next_char_len(source, index);
    }
    Ok(())
}

fn is_number_sign(character: char) -> bool {
    matches!(character, '-' | '+' | '\u{2212}')
}

fn preceded_by_alphanumeric(source: &str, index: usize) -> bool {
    source[..index]
        .chars()
        .next_back()
        .is_some_and(char::is_alphanumeric)
}

fn next_char_len(source: &str, index: usize) -> usize {
    source[index..].chars().next().map_or(1, char::len_utf8)
}

fn add_url_matches(spans: &mut Vec<MatchSpan>, source: &str) -> Result<(), ProtectionError> {
    for matched in URL_PATTERN.find_iter(source) {
        let end = trim_url_end(source, matched.start(), matched.end());
        if end <= matched.start() {
            continue;
        }
        let trimmed = &source[matched.start()..end];
        if !URL_PATTERN
            .find(trimmed)
            .is_some_and(|inner| inner.start() == 0 && inner.end() == trimmed.len())
        {
            continue;
        }
        add_match_span(
            spans,
            MatchSpan {
                start: matched.start(),
                end,
                kind: ProtectedKind::Url,
            },
        )?;
    }
    Ok(())
}

fn add_regex_matches(
    spans: &mut Vec<MatchSpan>,
    source: &str,
    pattern: &Regex,
    kind: ProtectedKind,
) -> Result<(), ProtectionError> {
    for matched in pattern.find_iter(source) {
        add_match_span(
            spans,
            MatchSpan {
                start: matched.start(),
                end: matched.end(),
                kind,
            },
        )?;
    }
    Ok(())
}

fn add_match_span(spans: &mut Vec<MatchSpan>, span: MatchSpan) -> Result<(), ProtectionError> {
    if spans.len() == MAX_PROTECTION_MATCH_SPANS {
        return Err(ProtectionError::ResourceLimit);
    }
    spans.push(span);
    Ok(())
}

fn trim_url_end(text: &str, start: usize, mut end: usize) -> usize {
    let mut open = [0_usize; 3];
    let mut close = [0_usize; 3];
    for ch in text[start..end].chars() {
        match ch {
            '(' => open[0] += 1,
            ')' => close[0] += 1,
            '[' => open[1] += 1,
            ']' => close[1] += 1,
            '{' => open[2] += 1,
            '}' => close[2] += 1,
            _ => {}
        }
    }
    while end > start {
        let Some(last) = text[start..end].chars().next_back() else {
            break;
        };
        let trim = match last {
            '.' | ',' | ';' | ':' | '!' | '?' => true,
            ')' if close[0] > open[0] => {
                close[0] -= 1;
                true
            }
            ']' if close[1] > open[1] => {
                close[1] -= 1;
                true
            }
            '}' if close[2] > open[2] => {
                close[2] -= 1;
                true
            }
            _ => false,
        };
        if !trim {
            break;
        }
        end -= last.len_utf8();
    }
    end
}
