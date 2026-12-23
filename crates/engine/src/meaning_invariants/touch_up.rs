use std::collections::BTreeSet;

use rewrite_types::{GateEvidence, GateResult, GateStatus, ReasonCode, Severity};

use super::{MEANING_INVARIANTS_GATE, MeaningInvariantReport, MeaningInvariantViolationKind};
use crate::semantic::{LexicalToken, lexical_token_spans};

/// Evaluates touch-up punctuation, boundary, quotation, and identifier-case
/// invariants when source and candidate share the same lowercased token sequence.
///
/// When token sequences differ, the literal semantic evaluator already rejects the
/// candidate as `semantic_uncertain`, so this function treats differing token lists
/// as out of scope and passes without masking word-change diagnostics.
#[must_use]
pub fn check_touch_up_invariants(source: &str, candidate: &str) -> MeaningInvariantReport {
    let source_tokens = lexical_token_spans(source);
    let candidate_tokens = lexical_token_spans(candidate);
    if !tokens_match(&source_tokens, &candidate_tokens) {
        return MeaningInvariantReport {
            passed: true,
            violations: Vec::new(),
        };
    }

    let source_gaps = collect_gaps(source, &source_tokens);
    let candidate_gaps = collect_gaps(candidate, &candidate_tokens);
    let source_quoted = quoted_token_groups(&source_gaps, source_tokens.len());
    let candidate_quoted = quoted_token_groups(&candidate_gaps, candidate_tokens.len());

    let mut violations = BTreeSet::new();
    if source_quoted != candidate_quoted {
        violations.insert(MeaningInvariantViolationKind::QuotedSpanChanged);
    }

    for index in 0..=source_tokens.len() {
        let s_gap = source_gaps[index];
        let c_gap = candidate_gaps[index];
        if has_question_mark(s_gap) != has_question_mark(c_gap) {
            violations.insert(MeaningInvariantViolationKind::MoodChanged);
        }
        if is_midline_internal_gap(&source_tokens, index)
            && has_sentence_terminal(s_gap) != has_sentence_terminal(c_gap)
        {
            violations.insert(MeaningInvariantViolationKind::SentenceBoundaryChanged);
        }
    }

    for (index, token) in source_tokens.iter().enumerate() {
        if token.text == "\n" {
            continue;
        }
        if token.text == "no"
            && let Some(next) = source_tokens.get(index + 1)
            && next.text != "\n"
            && has_pause(source_gaps[index + 1]) != has_pause(candidate_gaps[index + 1])
        {
            violations.insert(MeaningInvariantViolationKind::PolarityCommaChanged);
        }
        if index > 0
            && is_relative_pronoun(&token.text)
            && source_tokens[index - 1].text != "\n"
            && source_gaps[index].contains(',') != candidate_gaps[index].contains(',')
        {
            violations.insert(MeaningInvariantViolationKind::RestrictiveCommaChanged);
        }
        let Some(s_surface) = source.get(token.at..token.end) else {
            continue;
        };
        let c_tok = &candidate_tokens[index];
        let Some(c_surface) = candidate.get(c_tok.at..c_tok.end) else {
            continue;
        };
        let adjacent_separator = has_identifier_separator(&source_gaps, &source_tokens, index)
            || has_identifier_separator(&candidate_gaps, &candidate_tokens, index);
        if (adjacent_separator
            || is_case_sensitive_identifier(s_surface)
            || is_case_sensitive_identifier(c_surface))
            && s_surface != c_surface
        {
            violations.insert(MeaningInvariantViolationKind::IdentifierChanged);
        }
    }

    let violations: Vec<_> = violations.into_iter().collect();
    MeaningInvariantReport {
        passed: violations.is_empty(),
        violations,
    }
}

pub(crate) fn evaluate_touch_up_invariants_gate(
    source: &str,
    candidate: &str,
) -> (GateResult, bool, ReasonCode) {
    let report = check_touch_up_invariants(source, candidate);
    if report.passed {
        return (
            GateResult::pass(MEANING_INVARIANTS_GATE),
            true,
            ReasonCode::SemanticMismatch,
        );
    }
    let evidence = report
        .violations
        .iter()
        .map(|violation| GateEvidence {
            code: violation.code().to_owned(),
            message: violation.message().to_owned(),
            details: None,
        })
        .collect();
    let gate = GateResult {
        gate_id: MEANING_INVARIANTS_GATE.to_owned(),
        gate_version: "1".to_owned(),
        status: GateStatus::Fail,
        severity: Severity::Error,
        evidence,
        confidence: None,
    };
    (gate, false, ReasonCode::SemanticMismatch)
}

fn tokens_match(left: &[LexicalToken], right: &[LexicalToken]) -> bool {
    left.len() == right.len() && left.iter().zip(right.iter()).all(|(l, r)| l.text == r.text)
}

fn collect_gaps<'a>(text: &'a str, tokens: &[LexicalToken]) -> Vec<&'a str> {
    let mut gaps = Vec::with_capacity(tokens.len() + 1);
    let mut cursor = 0_usize;
    for token in tokens {
        gaps.push(&text[cursor..token.at]);
        cursor = token.end;
    }
    gaps.push(&text[cursor..]);
    gaps
}

fn quoted_token_groups(gaps: &[&str], token_count: usize) -> Vec<Option<u32>> {
    let mut groups = Vec::with_capacity(token_count);
    let mut in_ascii = false;
    let mut in_curly = false;
    let mut group_id = 0_u32;
    for gap in gaps.iter().take(token_count) {
        update_quote_state(gap, &mut in_ascii, &mut in_curly, &mut group_id);
        groups.push((in_ascii || in_curly).then_some(group_id));
    }
    groups
}

fn update_quote_state(gap: &str, in_ascii: &mut bool, in_curly: &mut bool, group_id: &mut u32) {
    for ch in gap.chars() {
        let was_quoted = *in_ascii || *in_curly;
        match ch {
            '"' => *in_ascii = !*in_ascii,
            '\u{201C}' => *in_curly = true,
            '\u{201D}' => *in_curly = false,
            _ => continue,
        }
        if !was_quoted && (*in_ascii || *in_curly) {
            *group_id = group_id.saturating_add(1);
        }
    }
}

fn is_midline_internal_gap(tokens: &[LexicalToken], gap_index: usize) -> bool {
    gap_index > 0
        && gap_index < tokens.len()
        && tokens[gap_index - 1].text != "\n"
        && tokens[gap_index].text != "\n"
}

fn has_question_mark(gap: &str) -> bool {
    gap.contains('?') || gap.contains('\u{FF1F}')
}

fn has_sentence_terminal(gap: &str) -> bool {
    gap.contains('.') || gap.contains('!') || gap.contains('?') || gap.contains('\u{FF1F}')
}

fn has_pause(gap: &str) -> bool {
    gap.contains(',')
        || gap.contains(';')
        || gap.contains(':')
        || gap.contains('\u{2014}')
        || gap.contains('\u{2013}')
        || gap.contains("--")
}

fn is_relative_pronoun(token: &str) -> bool {
    matches!(token, "who" | "whom" | "whose" | "which")
}

fn has_identifier_separator(gaps: &[&str], tokens: &[LexicalToken], index: usize) -> bool {
    let before = index > 0 && tokens[index - 1].text != "\n" && matches!(gaps[index], "_" | "::");
    let after = index + 1 < tokens.len()
        && tokens[index + 1].text != "\n"
        && matches!(gaps[index + 1], "_" | "::");
    before || after
}

fn is_case_sensitive_identifier(surface: &str) -> bool {
    let has_internal_upper =
        surface.chars().skip(1).any(char::is_uppercase) && surface.chars().any(char::is_lowercase);
    if has_internal_upper {
        return true;
    }
    let upper_count = surface.chars().filter(char::is_ascii_uppercase).count();
    upper_count >= 2
        && surface
            .chars()
            .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit())
}
