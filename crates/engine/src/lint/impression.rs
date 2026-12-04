//! Phrase families annotated by the model-impression and assistant-residue corpora.
//!
//! Each family reports the matched phrase. A quoted phrase stays unmatched.
//! These rules do not identify a model, a vendor, or an author.

use std::ops::Range;

use super::collector::FindingCollector;
use super::ordinal::ExactOrdinals;
use super::patterns::accept;
use super::residue::{match_folded, next_char_len, word_bounded};
use super::rules::{RuleCatalog, is_inside_quotes, push_finding};

struct Phrase {
    pattern: &'static str,
    rule: RuleCatalog,
    message: &'static str,
    sentence_start: bool,
}

pub(super) fn check_impression_rules(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
    excluded: Option<RuleCatalog>,
) {
    for phrase in PHRASES {
        if excluded == Some(phrase.rule) || findings.exceeded() {
            continue;
        }
        emit_phrase(text, quotes, findings, phrase);
    }
    if excluded != Some(RuleCatalog::AssistantCapabilityDisclaimer) {
        emit_capability_disclaimer(text, quotes, findings);
    }
    if excluded != Some(RuleCatalog::PlaceholderTemplateResidue) {
        emit_placeholder_pair(text, quotes, findings);
    }
    if excluded != Some(RuleCatalog::InlineBoldHeaderList) {
        emit_bold_tautology(text, quotes, findings);
    }
}

const PHRASES: &[Phrase] = &[
    phrase(
        "great question! you are absolutely right",
        RuleCatalog::SycophanticAffirmation,
        "Sycophantic affirmation before the claim",
        false,
    ),
    phrase(
        "you are absolutely right",
        RuleCatalog::SycophanticAffirmation,
        "Sycophantic affirmation before the claim",
        false,
    ),
    phrase(
        "you're absolutely right",
        RuleCatalog::SycophanticAffirmation,
        "Sycophantic affirmation before the claim",
        false,
    ),
    phrase(
        "i want to be careful here",
        RuleCatalog::CarefulHedgeOpen,
        "Careful-hedge opener before the claim",
        false,
    ),
    phrase(
        "here are the key takeaways:",
        RuleCatalog::KeyTakeawayPackaging,
        "Packaged key-takeaway opener",
        false,
    ),
    phrase(
        "on the one hand",
        RuleCatalog::EmptyBothSides,
        "Empty both-sides frame",
        true,
    ),
    phrase(
        "on one hand",
        RuleCatalog::EmptyBothSides,
        "Empty both-sides frame",
        true,
    ),
    phrase(
        "on the other hand",
        RuleCatalog::EmptyBothSides,
        "Empty both-sides frame",
        true,
    ),
    phrase(
        "look,",
        RuleCatalog::CasualDirectAddress,
        "Casual direct address in a finished note",
        true,
    ),
    phrase(
        "honestly,",
        RuleCatalog::CasualDirectAddress,
        "Casual direct address in a finished note",
        true,
    ),
    phrase(
        "the short answer is",
        RuleCatalog::CertaintyTheater,
        "Certainty-theater frame",
        false,
    ),
    phrase(
        "in short,",
        RuleCatalog::CertaintyTheater,
        "Certainty-theater frame",
        true,
    ),
    phrase(
        "if you would like, i can also",
        RuleCatalog::OfferedFollowups,
        "Offered follow-up the reader did not ask for",
        false,
    ),
    phrase(
        "if you'd like, i can also",
        RuleCatalog::OfferedFollowups,
        "Offered follow-up the reader did not ask for",
        false,
    ),
    phrase(
        "here is a breakdown of",
        RuleCatalog::BreakdownMetaOpener,
        "Meta breakdown opener",
        false,
    ),
    phrase(
        "as of my last knowledge update",
        RuleCatalog::KnowledgeCutoffDisclaimer,
        "Knowledge-cutoff disclaimer",
        false,
    ),
    phrase(
        "while specific details are limited in available sources",
        RuleCatalog::SourceGapSpeculation,
        "Speculation that fills a missing source",
        false,
    ),
    phrase(
        "independent coverage in trade publications",
        RuleCatalog::CannedNotabilityBlurb,
        "Canned notability blurb",
        false,
    ),
    phrase(
        "causal, empirical correlate",
        RuleCatalog::ScientificRegisterPadding,
        "Scientific-register padding",
        false,
    ),
    phrase(
        "buckle up:",
        RuleCatalog::RoastAsidePadding,
        "Roast aside before the claim",
        false,
    ),
    phrase(
        "as an ai language model",
        RuleCatalog::AssistantRoleDisclaimer,
        "Assistant role disclaimer",
        false,
    ),
    phrase(
        "there is no one-size-fits-all answer",
        RuleCatalog::EmptyItDepends,
        "Empty it-depends scaffold",
        false,
    ),
];

const fn phrase(
    pattern: &'static str,
    rule: RuleCatalog,
    message: &'static str,
    sentence_start: bool,
) -> Phrase {
    Phrase {
        pattern,
        rule,
        message,
        sentence_start,
    }
}

fn emit_phrase(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
    phrase: &Phrase,
) {
    let mut ordinals = ExactOrdinals::new();
    let mut index = 0;
    while index < text.len() {
        if let Some(end) = match_folded(text, index, phrase.pattern)
            && (!phrase.sentence_start || sentence_start(text, index))
        {
            let evidence = &text[index..end];
            let occurrence = ordinals.note(evidence, index);
            if accept(text, quotes, findings, phrase.rule, index, end) {
                push_finding(
                    findings,
                    text,
                    phrase.rule,
                    evidence,
                    index,
                    occurrence,
                    phrase.message,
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

fn emit_capability_disclaimer(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
) {
    const PREFIXES: [&str; 2] = ["i don't have access", "i do not have access"];
    let mut ordinals = ExactOrdinals::new();
    let mut index = 0;
    while index < text.len() {
        if let Some(prefix_end) = PREFIXES
            .iter()
            .find_map(|prefix| match_folded(text, index, prefix))
        {
            let end = clause_end(text, prefix_end);
            let evidence = &text[index..end];
            let occurrence = ordinals.note(evidence, index);
            if accept(
                text,
                quotes,
                findings,
                RuleCatalog::AssistantCapabilityDisclaimer,
                index,
                end,
            ) {
                push_finding(
                    findings,
                    text,
                    RuleCatalog::AssistantCapabilityDisclaimer,
                    evidence,
                    index,
                    occurrence,
                    "First-person capability disclaimer",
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

fn emit_placeholder_pair(text: &str, quotes: &[Range<usize>], findings: &mut FindingCollector) {
    let company = first_outside(text, quotes, "[company]");
    let value = first_outside(text, quotes, "[value]");
    if company.is_none() || value.is_none() {
        return;
    }
    for (start, end) in [company, value].into_iter().flatten() {
        if findings.exceeded() {
            return;
        }
        let evidence = &text[start..end];
        if accept(
            text,
            quotes,
            findings,
            RuleCatalog::PlaceholderTemplateResidue,
            start,
            end,
        ) {
            push_finding(
                findings,
                text,
                RuleCatalog::PlaceholderTemplateResidue,
                evidence,
                start,
                0,
                "Leftover paired template placeholder",
            );
        }
    }
}

fn emit_bold_tautology(text: &str, quotes: &[Range<usize>], findings: &mut FindingCollector) {
    let mut ordinals = ExactOrdinals::new();
    let mut index = 0;
    while index < text.len() {
        if let Some(end) = bold_tautology_at(text, index) {
            let evidence = &text[index..end];
            let occurrence = ordinals.note(evidence, index);
            if accept(
                text,
                quotes,
                findings,
                RuleCatalog::InlineBoldHeaderList,
                index,
                end,
            ) {
                push_finding(
                    findings,
                    text,
                    RuleCatalog::InlineBoldHeaderList,
                    evidence,
                    index,
                    occurrence,
                    "Decorative bold header that restates its label",
                );
                if findings.exceeded() {
                    return;
                }
            }
            index = end;
            continue;
        }
        index += next_char_len(text, index);
    }
}

fn bold_tautology_at(text: &str, index: usize) -> Option<usize> {
    let label_start = match_folded(text, index, "**")?;
    let label_end = text[label_start..]
        .char_indices()
        .find(|(_, character)| !character.is_ascii_alphabetic())
        .map(|(offset, _)| label_start + offset)?;
    if label_end == label_start {
        return None;
    }
    let after_label = match_folded(text, label_end, ":** the system is ")?;
    let word_end = text[after_label..]
        .char_indices()
        .find(|(_, character)| !character.is_ascii_alphabetic())
        .map_or(text.len(), |(offset, _)| after_label + offset);
    if word_end == after_label
        || !same_stem(&text[label_start..label_end], &text[after_label..word_end])
    {
        return None;
    }
    let mut end = word_end;
    if text[end..].starts_with('.') {
        end += 1;
    }
    Some(end)
}

fn same_stem(label: &str, word: &str) -> bool {
    let label = label.to_ascii_lowercase();
    let word = word.to_ascii_lowercase();
    let length = label.len().min(word.len()).min(5);
    length >= 4 && label.as_bytes()[..length] == word.as_bytes()[..length]
}

fn first_outside(text: &str, quotes: &[Range<usize>], pattern: &str) -> Option<(usize, usize)> {
    let mut index = 0;
    while index < text.len() {
        if let Some(end) = match_folded(text, index, pattern)
            && word_bounded(text, index, end)
            && !is_inside_quotes(index, end, quotes)
        {
            return Some((index, end));
        }
        index += next_char_len(text, index);
    }
    None
}

fn clause_end(text: &str, prefix_end: usize) -> usize {
    let mut end = prefix_end;
    let mut seen = 0;
    while end < text.len() && seen < 80 {
        let Some(character) = text[end..].chars().next() else {
            break;
        };
        if matches!(
            character,
            ',' | '.' | '!' | '?' | ';' | '\n' | '\r' | '"' | '\u{201C}' | '\u{201D}'
        ) {
            break;
        }
        end += character.len_utf8();
        seen += 1;
    }
    while end > prefix_end && text.as_bytes()[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    end
}

fn sentence_start(text: &str, index: usize) -> bool {
    let mut cursor = index;
    while cursor > 0 {
        let Some(character) = text[..cursor].chars().next_back() else {
            break;
        };
        cursor -= character.len_utf8();
        if character == '\n' || character == '\r' {
            return true;
        }
        if character.is_whitespace() {
            continue;
        }
        return matches!(character, '.' | '!' | '?');
    }
    true
}
