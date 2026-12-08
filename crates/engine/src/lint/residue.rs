//! Case-folded assistant residue that the exact corpus sentences do not catch.

use std::ops::Range;

use super::collector::FindingCollector;
use super::ordinal::ExactOrdinals;
use super::rules::{RuleCatalog, is_inside_quotes, push_finding};

const EXACT_SENTENCES: &[&str] = &[
    "Certainly!",
    "Let me know if you would like more detail.",
    "It is important to note that",
    "In today's rapidly evolving digital landscape",
    "groundbreaking, game-changing platform unlocks unparalleled productivity",
    "delve into the rich tapestry of a multifaceted landscape",
];

struct FoldedPattern {
    pattern: &'static str,
    rule: RuleCatalog,
    message: &'static str,
    line_start: bool,
    whole_word: bool,
    /// The match must close the sentence, so a following word stays unmatched.
    sentence_end: bool,
}

pub(crate) fn check_folded_residue(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
    excluded: Option<RuleCatalog>,
) {
    if findings.exceeded() {
        return;
    }
    let base = exact_covers(text, quotes);
    for pattern in folded_patterns() {
        if excluded == Some(pattern.rule) || findings.exceeded() {
            continue;
        }
        let mut covered = base.clone();
        covered.extend(findings.ranges_for(pattern.rule.id()));
        let covered = merge_ranges(covered);
        scan_pattern(text, quotes, &covered, findings, pattern);
    }
    if excluded != Some(RuleCatalog::PrefabricatedSceneSetting) && !findings.exceeded() {
        let mut covered = base;
        covered.extend(findings.ranges_for(RuleCatalog::PrefabricatedSceneSetting.id()));
        let covered = merge_ranges(covered);
        scan_todays_world(text, quotes, &covered, findings);
    }
}

const fn residue(
    pattern: &'static str,
    rule: RuleCatalog,
    message: &'static str,
    line_start: bool,
    whole_word: bool,
    sentence_end: bool,
) -> FoldedPattern {
    FoldedPattern {
        pattern,
        rule,
        message,
        line_start,
        whole_word,
        sentence_end,
    }
}

const OPENING: &str = "Conversational residue opening";
const CLOSING: &str = "Conversational residue closing";
const THROAT: &str = "Non-substantive throat-clearing preamble";
const ORNAMENT: &str = "Ornamental metaphorical abstraction";
const PUFFERY: &str = "Promotional puffery and unsubstantiated superlatives";

// "delves into" is the present-tense collocation. Past-tense "delved into"
// stays unmatched because ordinary narrative uses it, and a bare "delves"
// would flag names. "let's dive in" must end the sentence so "dive in the
// pool" and "dive into" stay unmatched.
static FOLDED_PATTERNS: &[FoldedPattern] = &[
    residue(
        "certainly",
        RuleCatalog::ConversationalResidue,
        OPENING,
        true,
        true,
        false,
    ),
    residue(
        "sure",
        RuleCatalog::ConversationalResidue,
        OPENING,
        true,
        true,
        false,
    ),
    residue(
        "great question",
        RuleCatalog::ConversationalResidue,
        OPENING,
        true,
        true,
        false,
    ),
    residue(
        "i hope this helps",
        RuleCatalog::ConversationalResidue,
        CLOSING,
        false,
        false,
        false,
    ),
    residue(
        "let me know if",
        RuleCatalog::ConversationalResidue,
        CLOSING,
        false,
        false,
        false,
    ),
    residue(
        "here's a revised version",
        RuleCatalog::ConversationalResidue,
        OPENING,
        false,
        false,
        false,
    ),
    residue(
        "here is a revised version",
        RuleCatalog::ConversationalResidue,
        OPENING,
        false,
        false,
        false,
    ),
    residue(
        "it's important to note",
        RuleCatalog::ThroatClearing,
        THROAT,
        false,
        false,
        false,
    ),
    residue(
        "it is important to note",
        RuleCatalog::ThroatClearing,
        THROAT,
        false,
        false,
        false,
    ),
    residue(
        "delve",
        RuleCatalog::OrnamentalAbstraction,
        ORNAMENT,
        false,
        true,
        false,
    ),
    residue(
        "delves into",
        RuleCatalog::OrnamentalAbstraction,
        ORNAMENT,
        false,
        true,
        false,
    ),
    residue(
        "rich tapestry",
        RuleCatalog::OrnamentalAbstraction,
        ORNAMENT,
        false,
        false,
        false,
    ),
    residue(
        "game-changer",
        RuleCatalog::PromotionalPuffery,
        PUFFERY,
        false,
        true,
        false,
    ),
    residue(
        "game changer",
        RuleCatalog::PromotionalPuffery,
        PUFFERY,
        false,
        true,
        false,
    ),
    residue(
        "let's dive in",
        RuleCatalog::ConversationalResidue,
        OPENING,
        false,
        true,
        true,
    ),
    residue(
        "lets dive in",
        RuleCatalog::ConversationalResidue,
        OPENING,
        false,
        true,
        true,
    ),
];

fn folded_patterns() -> &'static [FoldedPattern] {
    FOLDED_PATTERNS
}

fn scan_pattern(
    text: &str,
    quotes: &[Range<usize>],
    covered: &[(usize, usize)],
    findings: &mut FindingCollector,
    pattern: &FoldedPattern,
) {
    let mut ordinals = ExactOrdinals::new();
    let mut index = 0;
    while index < text.len() && !findings.exceeded() {
        if let Some(end) = match_folded(text, index, pattern.pattern) {
            let evidence = &text[index..end];
            let occurrence = ordinals.note(evidence, index);
            if accept_match(
                text,
                quotes,
                covered,
                index,
                end,
                pattern.line_start,
                pattern.whole_word,
            ) && (!pattern.sentence_end || sentence_closed(text, end))
            {
                push_finding(
                    findings,
                    text,
                    pattern.rule,
                    evidence,
                    index,
                    occurrence,
                    pattern.message,
                );
                if findings.exceeded() {
                    return;
                }
                index = end;
                continue;
            }
        }
        index += next_char_len(text, index);
    }
}

fn scan_todays_world(
    text: &str,
    quotes: &[Range<usize>],
    covered: &[(usize, usize)],
    findings: &mut FindingCollector,
) {
    let mut ordinals = ExactOrdinals::new();
    let mut index = 0;
    while index < text.len() && !findings.exceeded() {
        if let Some(phrase_end) = match_folded(text, index, "in today's")
            && let Some(world_end) = world_within(text, phrase_end)
        {
            let evidence = &text[index..world_end];
            let occurrence = ordinals.note(evidence, index);
            if accept_match(text, quotes, covered, index, world_end, false, false) {
                push_finding(
                    findings,
                    text,
                    RuleCatalog::PrefabricatedSceneSetting,
                    evidence,
                    index,
                    occurrence,
                    "Prefabricated introductory scene-setting cliche",
                );
                if findings.exceeded() {
                    return;
                }
                index = world_end;
                continue;
            }
        }
        index += next_char_len(text, index);
    }
}

fn world_within(text: &str, from: usize) -> Option<usize> {
    let window_end = char_limited_end(text, from, 80);
    let window = text.get(from..window_end)?;
    let mut offset = 0;
    while offset < window.len() {
        if let Some(end) = match_folded(window, offset, "world") {
            let absolute = from + offset;
            let absolute_end = from + end;
            if word_bounded(text, absolute, absolute_end) {
                return Some(absolute_end);
            }
        }
        offset += next_char_len(window, offset);
    }
    None
}

pub(crate) fn char_limited_end(text: &str, from: usize, limit: usize) -> usize {
    let mut end = from;
    for (seen, character) in text[from..].chars().enumerate() {
        if seen == limit {
            break;
        }
        end += character.len_utf8();
    }
    end
}

fn accept_match(
    text: &str,
    quotes: &[Range<usize>],
    covered: &[(usize, usize)],
    start: usize,
    end: usize,
    line_start: bool,
    whole_word: bool,
) -> bool {
    if is_inside_quotes(start, end, quotes) || overlaps(start, end, covered) {
        return false;
    }
    if line_start && !at_line_start(text, start) {
        return false;
    }
    if whole_word && !word_bounded(text, start, end) {
        return false;
    }
    true
}

/// True when the match ends the sentence: end of text, a line break, or punctuation.
fn sentence_closed(text: &str, end: usize) -> bool {
    let rest = text[end..].trim_start_matches([' ', '\t']);
    matches!(
        rest.chars().next(),
        None | Some('\n' | '\r' | '.' | '!' | '?' | ':' | ';' | ',')
    )
}

fn exact_covers(text: &str, quotes: &[Range<usize>]) -> Vec<(usize, usize)> {
    let mut covered = Vec::new();
    for sentence in EXACT_SENTENCES {
        let mut offset = 0;
        while let Some(position) = text[offset..].find(sentence) {
            let start = offset + position;
            let end = start + sentence.len();
            if !is_inside_quotes(start, end, quotes) {
                covered.push((start, end));
            }
            offset = end;
        }
    }
    covered
}

pub(crate) fn match_folded(text: &str, start: usize, pattern: &str) -> Option<usize> {
    let mut end = start;
    for expected in pattern.chars() {
        let character = text[end..].chars().next()?;
        if fold_char(character) != expected {
            return None;
        }
        end += character.len_utf8();
    }
    Some(end)
}

fn fold_char(character: char) -> char {
    match character {
        '\u{2019}' | '\u{2018}' | '`' | '\u{00B4}' => '\'',
        other => other.to_ascii_lowercase(),
    }
}

fn at_line_start(text: &str, index: usize) -> bool {
    let line_start = text[..index]
        .rfind(['\n', '\r'])
        .map_or(0, |position| position + 1);
    text[line_start..index].chars().all(char::is_whitespace)
}

pub(crate) fn word_bounded(text: &str, start: usize, end: usize) -> bool {
    let before = text[..start].chars().next_back();
    let after = text[end..].chars().next();
    before.is_none_or(|character| !character.is_alphanumeric())
        && after.is_none_or(|character| !character.is_alphanumeric())
}

fn merge_ranges(mut ranges: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
    if ranges.len() <= 1 {
        return ranges;
    }
    ranges.sort_unstable_by_key(|&(start, end)| (start, end));
    let mut merged: Vec<(usize, usize)> = Vec::with_capacity(ranges.len());
    for (start, end) in ranges {
        if let Some(last) = merged.last_mut()
            && start <= last.1
        {
            last.1 = last.1.max(end);
        } else {
            merged.push((start, end));
        }
    }
    merged
}

fn overlaps(start: usize, end: usize, covered: &[(usize, usize)]) -> bool {
    let index = covered.partition_point(|&(_, covered_end)| covered_end <= start);
    covered
        .get(index)
        .is_some_and(|&(covered_start, _)| covered_start < end)
}

pub(crate) fn next_char_len(text: &str, index: usize) -> usize {
    text[index..].chars().next().map_or(1, char::len_utf8)
}

#[cfg(test)]
mod tests {
    use super::super::{FindingLimitExceeded, lint_text_bounded};

    #[test]
    fn dense_folded_residue_respects_finding_limit_without_quadratic_scan() {
        let dense = "delve ".repeat(5_000);
        assert_eq!(lint_text_bounded(&dense, 128), Err(FindingLimitExceeded));
    }
}
