//! Deterministic proposed actions for editorial lint findings.

use rewrite_types::{FindingSpan, ProposedAction};

/// Proposes a deterministic action for one matched finding, or `Review`.
#[must_use]
pub(crate) fn propose_action(
    text: &str,
    rule_id: &str,
    evidence: &str,
    span: Option<FindingSpan>,
) -> ProposedAction {
    let Some(span) = span else {
        return ProposedAction::review();
    };
    let start = usize::try_from(span.start).unwrap_or(usize::MAX);
    let end = usize::try_from(span.end).unwrap_or(usize::MAX);
    if start >= end
        || end > text.len()
        || !text.is_char_boundary(start)
        || !text.is_char_boundary(end)
    {
        return ProposedAction::review();
    }

    let lower = fold_ascii_apostrophes(evidence);
    match rule_id {
        "excessive_exclamation" => replace_action(start, end, "!"),
        "redundant_qualifier" => propose_redundant_qualifier(text, start, end, evidence, &lower),
        "circumlocution_padding" => propose_circumlocution(start, end, evidence, &lower),
        "hedge_stack" => propose_hedge_stack(start, end, evidence, &lower),
        "promotional_puffery" => propose_puffery(start, end, evidence, &lower),
        "conversational_residue" => propose_conversational_residue(text, start, end, &lower),
        "throat_clearing"
        | "canned_transition"
        | "key_takeaway_packaging"
        | "casual_direct_address"
        | "roast_aside_padding"
        | "false_consensus_marker" => remove_clause_opener(text, start, end),
        "certainty_theater" if lower == "in short," => remove_clause_opener(text, start, end),
        "sycophantic_affirmation" => propose_sycophancy(text, start, end, &lower),
        "vague_attribution" => propose_vague_attribution(text, start, end, &lower),
        "repeated_conclusion" => remove_trailing_sentence(text, start, end),
        _ => ProposedAction::review(),
    }
}

fn propose_redundant_qualifier(
    text: &str,
    start: usize,
    end: usize,
    evidence: &str,
    lower: &str,
) -> ProposedAction {
    if lower == "first and foremost" {
        if at_sentence_start(text, start) && text[end..].starts_with(',') {
            return remove_clause_opener(text, start, end);
        }
        return replace_with_case(start, end, evidence, "first");
    }
    let replacement = match lower {
        "completely unanimous" => Some("unanimous"),
        "close proximity" => Some("proximity"),
        "past history" => Some("history"),
        "advance planning" => Some("planning"),
        "unexpected surprise" => Some("surprise"),
        "added bonus" => Some("bonus"),
        "basic fundamentals" => Some("fundamentals"),
        "each and every" => Some("every"),
        _ => None,
    };
    replacement.map_or_else(ProposedAction::review, |word| {
        replace_with_case(start, end, evidence, word)
    })
}

fn propose_circumlocution(start: usize, end: usize, evidence: &str, lower: &str) -> ProposedAction {
    let replacement = match lower {
        "due to the fact that" | "owing to the fact that" => Some("because"),
        "in spite of the fact that" => Some("although"),
        "in light of the fact that" => Some("since"),
        "until such time as" => Some("until"),
        "at this point in time" | "at this moment in time" | "at the present time" => Some("now"),
        "for all intents and purposes" => Some("effectively"),
        _ => None,
    };
    replacement.map_or_else(ProposedAction::review, |word| {
        replace_with_case(start, end, evidence, word)
    })
}

fn propose_hedge_stack(start: usize, end: usize, evidence: &str, lower: &str) -> ProposedAction {
    let replacement = match lower {
        "may possibly suggest" => Some("may suggest"),
        "might possibly suggest" => Some("might suggest"),
        "could potentially suggest" => Some("could suggest"),
        _ => None,
    };
    replacement.map_or_else(ProposedAction::review, |word| {
        replace_with_case(start, end, evidence, word)
    })
}

fn propose_puffery(start: usize, end: usize, evidence: &str, lower: &str) -> ProposedAction {
    let replacement = match lower {
        "truly groundbreaking" | "incredibly groundbreaking" | "extremely groundbreaking" => {
            Some("groundbreaking")
        }
        "truly unparalleled" | "incredibly unparalleled" | "extremely unparalleled" => {
            Some("unparalleled")
        }
        _ => None,
    };
    replacement.map_or_else(ProposedAction::review, |word| {
        replace_with_case(start, end, evidence, word)
    })
}

fn propose_conversational_residue(
    text: &str,
    start: usize,
    end: usize,
    lower: &str,
) -> ProposedAction {
    match lower {
        "let me know if you would like more detail." => remove_trailing_sentence(text, start, end),
        "i hope this helps" => {
            let after = consume_sentence_end_mark(&text[end..]);
            if after > 0 && at_clause_or_line_end(&text[end + after..]) {
                remove_trailing_sentence(text, start, end + after)
            } else {
                ProposedAction::review()
            }
        }
        "let's dive in" | "lets dive in" => {
            let after = consume_sentence_end_mark(&text[end..]);
            let rest = &text[end + after..];
            if at_clause_or_line_end(rest) {
                remove_trailing_sentence(text, start, end + after)
            } else if at_sentence_start(text, start) {
                remove_clause_opener(text, start, end + after)
            } else {
                ProposedAction::review()
            }
        }
        "certainly!" | "certainly" | "sure" | "great question" => {
            if at_sentence_start(text, start) {
                remove_clause_opener(text, start, end)
            } else {
                ProposedAction::review()
            }
        }
        _ => ProposedAction::review(),
    }
}

fn propose_sycophancy(text: &str, start: usize, end: usize, lower: &str) -> ProposedAction {
    if lower == "great question! you are absolutely right" {
        let after = consume_sentence_end_mark(&text[end..]);
        return if at_clause_or_line_end(&text[end + after..]) {
            remove_trailing_sentence(text, start, end + after)
        } else {
            remove_clause_opener(text, start, end + after)
        };
    }
    if matches!(
        lower,
        "you are absolutely right" | "you're absolutely right"
    ) {
        let rest = &text[end..];
        if let Some(after_that) = strip_leading_that(rest) {
            return remove_clause_opener(text, start, end + after_that);
        }
        if rest.starts_with(',') {
            return remove_clause_opener(text, start, end);
        }
        let after = consume_sentence_end_mark(rest);
        if after > 0 {
            return remove_clause_opener(text, start, end + after);
        }
    }
    ProposedAction::review()
}

fn propose_vague_attribution(text: &str, start: usize, end: usize, lower: &str) -> ProposedAction {
    if matches!(lower, "experts agree that" | "it is widely believed that") {
        return remove_clause_opener(text, start, end);
    }
    if matches!(lower, "research shows" | "studies show" | "many believe")
        && let Some(after_that) = strip_leading_that(&text[end..])
    {
        return remove_clause_opener(text, start, end + after_that);
    }
    ProposedAction::review()
}

fn strip_leading_that(rest: &str) -> Option<usize> {
    let bytes = rest.as_bytes();
    if bytes.len() >= 5 && bytes[0] == b' ' && rest[1..].to_ascii_lowercase().starts_with("that") {
        let after = 5;
        let next = rest[after..].chars().next();
        if next.is_some_and(|ch| ch == ' ' || ch == '\t') {
            return Some(after);
        }
    }
    None
}

fn remove_clause_opener(text: &str, start: usize, end: usize) -> ProposedAction {
    let sentence_start = at_sentence_start(text, start);
    let mut splice_end = end;

    if let Some(next_ch) = text[splice_end..].chars().next()
        && matches!(next_ch, ',' | ':' | '!' | ';')
    {
        splice_end += next_ch.len_utf8();
    }
    while let Some(next_ch) = text[splice_end..].chars().next()
        && matches!(next_ch, ' ' | '\t')
    {
        splice_end += next_ch.len_utf8();
    }

    let mut replacement = String::new();
    if sentence_start
        && let Some(next_ch) = text[splice_end..].chars().next()
        && next_ch.is_ascii_lowercase()
    {
        replacement.push(next_ch.to_ascii_uppercase());
        splice_end += next_ch.len_utf8();
    }

    let mut splice_start = start;
    if splice_end == text.len() || matches!(text[splice_end..].chars().next(), Some('\n' | '\r')) {
        splice_start = trim_left_horizontal(text, start);
    }

    let (Ok(s), Ok(e)) = (u32::try_from(splice_start), u32::try_from(splice_end)) else {
        return ProposedAction::review();
    };
    ProposedAction::remove(s, e, replacement)
}

fn remove_trailing_sentence(text: &str, start: usize, end: usize) -> ProposedAction {
    let splice_start = trim_left_horizontal(text, start);
    let mut splice_end = end;
    if splice_start == 0 {
        while let Some(next_ch) = text[splice_end..].chars().next()
            && matches!(next_ch, ' ' | '\t')
        {
            splice_end += next_ch.len_utf8();
        }
    }
    let (Ok(s), Ok(e)) = (u32::try_from(splice_start), u32::try_from(splice_end)) else {
        return ProposedAction::review();
    };
    ProposedAction::remove(s, e, "")
}

fn trim_left_horizontal(text: &str, mut start: usize) -> usize {
    while start > 0 {
        let Some(prev) = text[..start].chars().next_back() else {
            break;
        };
        if !matches!(prev, ' ' | '\t') {
            break;
        }
        start -= prev.len_utf8();
    }
    start
}

fn consume_sentence_end_mark(rest: &str) -> usize {
    match rest.chars().next() {
        Some('!' | '.') => 1,
        _ => 0,
    }
}

fn at_clause_or_line_end(rest: &str) -> bool {
    let trimmed = rest.trim_start_matches([' ', '\t']);
    trimmed.is_empty() || trimmed.starts_with(['\n', '\r'])
}

fn at_sentence_start(text: &str, index: usize) -> bool {
    let before = text[..index].trim_end_matches([' ', '\t']);
    before.is_empty() || before.ends_with(['.', '!', '?', '\n', '\r'])
}

fn replace_action(start: usize, end: usize, replacement: &str) -> ProposedAction {
    let (Ok(s), Ok(e)) = (u32::try_from(start), u32::try_from(end)) else {
        return ProposedAction::review();
    };
    ProposedAction::replace(s, e, replacement)
}

fn replace_with_case(start: usize, end: usize, evidence: &str, base: &str) -> ProposedAction {
    let mut adjusted = String::with_capacity(base.len());
    let capitalize = evidence.chars().next().is_some_and(char::is_uppercase);
    for (idx, ch) in base.chars().enumerate() {
        if idx == 0 && capitalize {
            adjusted.extend(ch.to_uppercase());
        } else {
            adjusted.push(ch);
        }
    }
    replace_action(start, end, &adjusted)
}

fn fold_ascii_apostrophes(evidence: &str) -> String {
    evidence
        .chars()
        .map(|ch| match ch {
            '\u{2019}' | '\u{2018}' | '`' | '\u{00B4}' => '\'',
            other => other.to_ascii_lowercase(),
        })
        .collect()
}
