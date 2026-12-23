use std::collections::{BTreeMap, VecDeque};

use super::{EditorialComparison, EditorialFinding, FindingSpan};

pub(super) fn compute_for_texts(
    source_text: &str,
    candidate_text: &str,
    source_findings: Vec<EditorialFinding>,
    candidate_findings: Vec<EditorialFinding>,
) -> EditorialComparison {
    let source_wide: Vec<(String, String)> = source_findings
        .iter()
        .map(|finding| context_pair(source_text, finding.span))
        .collect();
    let candidate_wide: Vec<(String, String)> = candidate_findings
        .iter()
        .map(|finding| context_pair(candidate_text, finding.span))
        .collect();
    let source_tokens: Vec<(String, String)> = source_findings
        .iter()
        .map(|finding| token_context_pair(source_text, finding.span))
        .collect();
    let candidate_tokens: Vec<(String, String)> = candidate_findings
        .iter()
        .map(|finding| token_context_pair(candidate_text, finding.span))
        .collect();

    let mut source_matched = vec![false; source_findings.len()];
    let mut candidate_matched = vec![false; candidate_findings.len()];

    match_exact_context(
        &source_findings,
        &candidate_findings,
        &source_wide,
        &candidate_wide,
        &mut source_matched,
        &mut candidate_matched,
    );
    match_exact_context(
        &source_findings,
        &candidate_findings,
        &source_tokens,
        &candidate_tokens,
        &mut source_matched,
        &mut candidate_matched,
    );
    for use_after in [true, false] {
        match_by_side(
            &source_findings,
            &candidate_findings,
            &source_wide,
            &candidate_wide,
            &mut source_matched,
            &mut candidate_matched,
            use_after,
        );
    }
    for use_after in [true, false] {
        match_by_side(
            &source_findings,
            &candidate_findings,
            &source_tokens,
            &candidate_tokens,
            &mut source_matched,
            &mut candidate_matched,
            use_after,
        );
    }
    match_remaining(
        &source_findings,
        &candidate_findings,
        &mut source_matched,
        &mut candidate_matched,
    );

    let mut resolved = Vec::new();
    let mut retained = Vec::new();
    for (s_idx, finding) in source_findings.iter().enumerate() {
        if source_matched[s_idx] {
            retained.push(finding.clone());
        } else {
            resolved.push(finding.clone());
        }
    }
    let mut introduced = Vec::new();
    for (c_idx, finding) in candidate_findings.iter().enumerate() {
        if !candidate_matched[c_idx] {
            introduced.push(finding.clone());
        }
    }

    EditorialComparison {
        source_findings,
        candidate_findings,
        resolved_findings: resolved,
        introduced_findings: introduced,
        retained_findings: retained,
    }
}

fn match_exact_context(
    source_findings: &[EditorialFinding],
    candidate_findings: &[EditorialFinding],
    source_contexts: &[(String, String)],
    candidate_contexts: &[(String, String)],
    source_matched: &mut [bool],
    candidate_matched: &mut [bool],
) {
    let mut exact_queues: BTreeMap<(&str, &str, &str, &str), VecDeque<usize>> = BTreeMap::new();
    for (c_idx, finding) in candidate_findings.iter().enumerate() {
        if candidate_matched[c_idx] {
            continue;
        }
        let (ref before, ref after) = candidate_contexts[c_idx];
        exact_queues
            .entry((
                finding.rule_id.as_str(),
                finding.evidence.as_str(),
                before.as_str(),
                after.as_str(),
            ))
            .or_default()
            .push_back(c_idx);
    }
    for (s_idx, finding) in source_findings.iter().enumerate() {
        if source_matched[s_idx] {
            continue;
        }
        let (ref before, ref after) = source_contexts[s_idx];
        let key = (
            finding.rule_id.as_str(),
            finding.evidence.as_str(),
            before.as_str(),
            after.as_str(),
        );
        if let Some(c_idx) = exact_queues.get_mut(&key).and_then(VecDeque::pop_front) {
            source_matched[s_idx] = true;
            candidate_matched[c_idx] = true;
        }
    }
}

fn match_remaining(
    source_findings: &[EditorialFinding],
    candidate_findings: &[EditorialFinding],
    source_matched: &mut [bool],
    candidate_matched: &mut [bool],
) {
    let mut rem_occ: BTreeMap<(&str, &str, u16), VecDeque<usize>> = BTreeMap::new();
    for (c_idx, finding) in candidate_findings.iter().enumerate() {
        if !candidate_matched[c_idx] {
            rem_occ
                .entry((
                    finding.rule_id.as_str(),
                    finding.evidence.as_str(),
                    finding.occurrence,
                ))
                .or_default()
                .push_back(c_idx);
        }
    }
    for (s_idx, finding) in source_findings.iter().enumerate() {
        if source_matched[s_idx] {
            continue;
        }
        let key = (
            finding.rule_id.as_str(),
            finding.evidence.as_str(),
            finding.occurrence,
        );
        if let Some(c_idx) = rem_occ.get_mut(&key).and_then(VecDeque::pop_front) {
            source_matched[s_idx] = true;
            candidate_matched[c_idx] = true;
        }
    }

    let mut rem_group: BTreeMap<(&str, &str), VecDeque<usize>> = BTreeMap::new();
    for (c_idx, finding) in candidate_findings.iter().enumerate() {
        if !candidate_matched[c_idx] {
            rem_group
                .entry((finding.rule_id.as_str(), finding.evidence.as_str()))
                .or_default()
                .push_back(c_idx);
        }
    }
    for (s_idx, finding) in source_findings.iter().enumerate() {
        if source_matched[s_idx] {
            continue;
        }
        let key = (finding.rule_id.as_str(), finding.evidence.as_str());
        if let Some(c_idx) = rem_group.get_mut(&key).and_then(VecDeque::pop_front) {
            source_matched[s_idx] = true;
            candidate_matched[c_idx] = true;
        }
    }
}

fn match_by_side(
    source_findings: &[EditorialFinding],
    candidate_findings: &[EditorialFinding],
    source_contexts: &[(String, String)],
    candidate_contexts: &[(String, String)],
    source_matched: &mut [bool],
    candidate_matched: &mut [bool],
    use_after: bool,
) {
    let mut queues: BTreeMap<(&str, &str, &str), VecDeque<usize>> = BTreeMap::new();
    for (c_idx, finding) in candidate_findings.iter().enumerate() {
        if candidate_matched[c_idx] {
            continue;
        }
        let side = if use_after {
            candidate_contexts[c_idx].1.as_str()
        } else {
            candidate_contexts[c_idx].0.as_str()
        };
        if side.is_empty() {
            continue;
        }
        queues
            .entry((finding.rule_id.as_str(), finding.evidence.as_str(), side))
            .or_default()
            .push_back(c_idx);
    }
    for (s_idx, finding) in source_findings.iter().enumerate() {
        if source_matched[s_idx] {
            continue;
        }
        let side = if use_after {
            source_contexts[s_idx].1.as_str()
        } else {
            source_contexts[s_idx].0.as_str()
        };
        if side.is_empty() {
            continue;
        }
        let key = (finding.rule_id.as_str(), finding.evidence.as_str(), side);
        if let Some(c_idx) = queues.get_mut(&key).and_then(VecDeque::pop_front) {
            source_matched[s_idx] = true;
            candidate_matched[c_idx] = true;
        }
    }
}

fn token_context_pair(text: &str, span: Option<FindingSpan>) -> (String, String) {
    let Some(span) = span else {
        return (String::new(), String::new());
    };
    let start = usize::try_from(span.start)
        .unwrap_or(usize::MAX)
        .min(text.len());
    let end = usize::try_from(span.end)
        .unwrap_or(usize::MAX)
        .min(text.len());
    if start > end || !text.is_char_boundary(start) || !text.is_char_boundary(end) {
        return (String::new(), String::new());
    }
    let trimmed_before = text[..start].trim_end();
    let before_token = trimmed_before
        .rsplit(char::is_whitespace)
        .next()
        .unwrap_or_default();
    let before_clamped =
        &before_token[ceil_char_boundary(before_token, before_token.len().saturating_sub(24))..];
    let trimmed_after = text[end..].trim_start();
    let after_token = trimmed_after
        .split(char::is_whitespace)
        .next()
        .unwrap_or_default();
    let after_clamped = &after_token[..floor_char_boundary(after_token, 24)];
    (before_clamped.to_owned(), after_clamped.to_owned())
}

fn context_pair(text: &str, span: Option<FindingSpan>) -> (String, String) {
    let Some(span) = span else {
        return (String::new(), String::new());
    };
    let start = usize::try_from(span.start)
        .unwrap_or(usize::MAX)
        .min(text.len());
    let end = usize::try_from(span.end)
        .unwrap_or(usize::MAX)
        .min(text.len());
    if start > end || !text.is_char_boundary(start) || !text.is_char_boundary(end) {
        return (String::new(), String::new());
    }
    let before_start = floor_char_boundary(text, start.saturating_sub(24));
    let after_end = ceil_char_boundary(text, end.saturating_add(24).min(text.len()));
    (
        collapse_ctx(&text[before_start..start]),
        collapse_ctx(&text[end..after_end]),
    )
}

fn floor_char_boundary(text: &str, mut index: usize) -> usize {
    index = index.min(text.len());
    while index > 0 && !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

fn ceil_char_boundary(text: &str, mut index: usize) -> usize {
    index = index.min(text.len());
    while index < text.len() && !text.is_char_boundary(index) {
        index += 1;
    }
    index
}

fn collapse_ctx(slice: &str) -> String {
    let mut out = String::with_capacity(slice.len());
    let mut last_space = false;
    for ch in slice.chars() {
        if ch.is_whitespace() {
            if !last_space {
                out.push(' ');
                last_space = true;
            }
        } else {
            out.push(ch);
            last_space = false;
        }
    }
    out
}
