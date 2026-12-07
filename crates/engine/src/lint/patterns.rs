//! Bounded variants for families that began as one corpus sentence.
//!
//! Each exact corpus phrase is recorded first. A variant skips any span already
//! claimed by the same rule, so the development evidence stays a single finding.
//! Windows are character counts, not a claim about sentence grammar.

use std::ops::Range;

use super::collector::FindingCollector;
use super::ordinal::Rate;
use super::residue::{char_limited_end, match_folded, next_char_len, word_bounded};
use super::rules::{RuleCatalog, is_inside_quotes};

const SCENE_OPENERS: [&str; 3] = ["in today's", "in the ever-evolving", "in an increasingly"];
const SCENE_CUES: [&str; 4] = ["landscape", "era", "climate", "world"];
const SCENE_PHRASES: [&str; 2] = ["in this day and age", "as we navigate the complexities"];
const CONTRASTIVE_OPENERS: [&str; 3] = ["not just", "not merely", "not only"];
const CONTRASTIVE_CLOSERS: [&str; 5] = ["; it is", ", but", "; but", ", it's", ", it is"];
const COPULA_OPENERS: [&str; 8] = [
    "it's not",
    "it is not",
    "it isn't",
    "this isn't",
    "this is not",
    "that's not",
    "that is not",
    "that isn't",
];
const COPULA_ARTICLES: [&str; 3] = ["a ", "an ", "the "];
const QUESTION_OPENERS: [&str; 3] = ["the result?", "the answer?", "the upshot?"];
const QUESTION_BUZZWORDS: [&str; 4] = ["seamless", "robust", "intuitive", "effortless"];
const PUFFERY: [&str; 7] = [
    "truly groundbreaking",
    "truly unparalleled",
    "incredibly groundbreaking",
    "incredibly unparalleled",
    "extremely groundbreaking",
    "extremely unparalleled",
    "unlock the power of",
];

pub(crate) fn scene_variants(text: &str, quotes: &[Range<usize>], findings: &mut FindingCollector) {
    super::ordinal::emit_phrases(
        text,
        quotes,
        findings,
        RuleCatalog::PrefabricatedSceneSetting,
        "Prefabricated introductory scene-setting cliche",
        &SCENE_PHRASES,
    );
    super::ordinal::emit_windows(
        text,
        quotes,
        findings,
        RuleCatalog::PrefabricatedSceneSetting,
        "Prefabricated introductory scene-setting cliche",
        scene_at,
    );
}

pub(crate) fn contrastive_variants(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
) {
    super::ordinal::emit_density_windows(
        text,
        quotes,
        findings,
        RuleCatalog::ContrastiveReframe,
        "Artificial contrastive reframing",
        Rate {
            floor: 1,
            per_thousand: 2,
        },
        contrastive_detect,
    );
}

pub(crate) fn tricolon_variants(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
) {
    super::ordinal::emit_density_windows(
        text,
        quotes,
        findings,
        RuleCatalog::StackedTricolon,
        "Stacked tricolons and parallel list accumulation",
        Rate {
            floor: 2,
            per_thousand: 2,
        },
        tricolon_at,
    );
}

pub(crate) fn puffery_variants(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
) {
    super::ordinal::emit_phrases(
        text,
        quotes,
        findings,
        RuleCatalog::PromotionalPuffery,
        "Promotional puffery and unsubstantiated superlatives",
        &PUFFERY,
    );
}

pub(crate) fn ornamental_variants(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
) {
    super::ordinal::emit_phrases(
        text,
        quotes,
        findings,
        RuleCatalog::OrnamentalAbstraction,
        "Ornamental metaphorical abstraction",
        &["nestled within", "the fabric of", "a vibrant tapestry"],
    );
}

pub(crate) fn reader_variants(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
) {
    super::ordinal::emit_windows(
        text,
        quotes,
        findings,
        RuleCatalog::ReaderSegmentation,
        "Formulaic reader segmentation cliche",
        reader_at,
    );
}

pub(crate) fn question_variants(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
) {
    super::ordinal::emit_windows(
        text,
        quotes,
        findings,
        RuleCatalog::PerformativeQuestionAnswer,
        "Performative rhetorical question-and-answer pair",
        question_at,
    );
}

pub(crate) fn significance_variants(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
) {
    super::ordinal::emit_phrases(
        text,
        quotes,
        findings,
        RuleCatalog::EmptySignificance,
        "Empty claim of historic significance",
        &[
            "pivotal moment",
            "significant milestone",
            "marks a new era",
            "historic turning point",
            "a testament to",
            "plays a crucial role",
            "plays a pivotal role",
            "plays a critical role",
        ],
    );
}

pub(crate) fn close_variants(text: &str, quotes: &[Range<usize>], findings: &mut FindingCollector) {
    super::ordinal::emit_phrases(
        text,
        quotes,
        findings,
        RuleCatalog::GenericPositiveClose,
        "Ungrounded generic optimistic ending",
        &[
            "the sky is the limit",
            "the best is yet to come",
            "possibilities are endless",
            "the future is bright",
            "only time will tell",
        ],
    );
}

pub(crate) fn collaboration_variants(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
) {
    super::ordinal::emit_phrases(
        text,
        quotes,
        findings,
        RuleCatalog::PerformativeCollaboration,
        "Performative invitation to embark on a journey",
        &["join me on this journey", "embark on this journey"],
    );
}

pub(crate) fn throat_variants(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
) {
    super::ordinal::emit_phrases(
        text,
        quotes,
        findings,
        RuleCatalog::ThroatClearing,
        "Non-substantive throat-clearing preamble",
        &[
            "it should be noted that",
            "it is worth noting that",
            "it's worth noting that",
            "it is worth mentioning that",
            "it's worth mentioning that",
            "needless to say",
            "it goes without saying",
            "it bears mentioning that",
        ],
    );
}

pub(crate) fn canned_variants(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
) {
    super::ordinal::emit_phrases(
        text,
        quotes,
        findings,
        RuleCatalog::CannedTransition,
        "Canned conversational transition",
        &[
            "with that being said",
            "that being said",
            "with that said",
            "having said that",
            "be that as it may",
        ],
    );
}

pub(crate) fn attribution_variants(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
) {
    super::ordinal::emit_phrases(
        text,
        quotes,
        findings,
        RuleCatalog::VagueAttribution,
        "Vague or unreferenced attribution formula",
        &[
            "research shows",
            "studies show",
            "many believe",
            "experts agree that",
            "it is widely believed that",
        ],
    );
}

pub(crate) fn qualifier_variants(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
) {
    super::ordinal::emit_phrases(
        text,
        quotes,
        findings,
        RuleCatalog::RedundantQualifier,
        "Redundant modifying qualifier",
        &[
            "close proximity",
            "past history",
            "advance planning",
            "unexpected surprise",
            "added bonus",
            "basic fundamentals",
            "each and every",
            "first and foremost",
        ],
    );
}

pub(super) fn accept(
    text: &str,
    quotes: &[Range<usize>],
    findings: &FindingCollector,
    rule: RuleCatalog,
    start: usize,
    end: usize,
) -> bool {
    word_bounded(text, start, end)
        && !is_inside_quotes(start, end, quotes)
        && !findings.overlaps_rule(rule.id(), start, end)
}

fn scene_at(text: &str, index: usize) -> Option<(usize, usize)> {
    let opener_end = SCENE_OPENERS
        .iter()
        .find_map(|opener| match_folded(text, index, opener))?;
    if !word_bounded(text, index, opener_end) {
        return None;
    }
    let window_end = char_limited_end(text, opener_end, 80);
    let cue_end = SCENE_CUES
        .iter()
        .filter_map(|cue| earliest_word(text, opener_end, window_end, cue))
        .min()?;
    Some((index, cue_end))
}

fn contrastive_detect(text: &str, index: usize) -> Option<(usize, usize)> {
    contrastive_at(text, index).or_else(|| copula_contrast_at(text, index))
}

fn contrastive_at(text: &str, index: usize) -> Option<(usize, usize)> {
    let opener_end = CONTRASTIVE_OPENERS
        .iter()
        .find_map(|opener| match_folded(text, index, opener))?;
    if !word_bounded(text, index, opener_end) {
        return None;
    }
    let window_end = char_limited_end(text, opener_end, 80);
    let closer_end = CONTRASTIVE_CLOSERS
        .iter()
        .filter_map(|closer| earliest_ending(text, opener_end, window_end, closer))
        .min()?;
    Some((index, closer_end))
}

fn copula_contrast_at(text: &str, index: usize) -> Option<(usize, usize)> {
    let opener_end = COPULA_OPENERS
        .iter()
        .find_map(|opener| match_folded(text, index, opener))?;
    if !word_bounded(text, index, opener_end) || !text[opener_end..].starts_with(' ') {
        return None;
    }
    let after_article = COPULA_ARTICLES
        .iter()
        .find_map(|article| match_folded(text, opener_end + 1, article))?;
    let mut cursor = after_article;
    let mut words = 0;
    loop {
        let word_end = plain_word(text, cursor)?;
        words += 1;
        if words > 4 {
            return None;
        }
        if text[word_end..].starts_with(',') {
            cursor = word_end;
            break;
        }
        if words < 4 && text[word_end..].starts_with(' ') {
            cursor = word_end + 1;
            continue;
        }
        return None;
    }
    [", it's", ", it is"]
        .iter()
        .find_map(|closer| match_folded(text, cursor, closer))
        .filter(|end| {
            text[*end..]
                .chars()
                .next()
                .is_none_or(|character| !character.is_alphanumeric())
        })
        .map(|end| (index, end))
}

fn plain_word(text: &str, start: usize) -> Option<usize> {
    let mut length = 0_usize;
    for character in text.get(start..)?.chars() {
        if !character.is_ascii_alphabetic() {
            break;
        }
        length += character.len_utf8();
        if length > 16 {
            return None;
        }
    }
    (2..=16).contains(&length).then_some(start + length)
}

fn reader_at(text: &str, index: usize) -> Option<(usize, usize)> {
    let opener_end = match_folded(text, index, "whether you're")
        .or_else(|| match_folded(text, index, "whether you are"))?;
    if !word_bounded(text, index, opener_end) {
        return None;
    }
    let window_end = char_limited_end(text, opener_end, 90);
    let or_just = earliest_word(text, opener_end, window_end, "or just")?;
    let next = next_word_end(text, or_just)?;
    Some((index, next))
}

fn question_at(text: &str, index: usize) -> Option<(usize, usize)> {
    let opener_end = QUESTION_OPENERS
        .iter()
        .find_map(|opener| match_folded(text, index, opener))?;
    if !word_bounded(text, index, opener_end) {
        return None;
    }
    let window_end = char_limited_end(text, opener_end, 60);
    let buzzword = QUESTION_BUZZWORDS
        .iter()
        .filter_map(|word| earliest_word(text, opener_end, window_end, word))
        .min()?;
    Some((index, buzzword))
}

fn tricolon_at(text: &str, index: usize) -> Option<(usize, usize)> {
    if !at_word_start(text, index) {
        return None;
    }
    let first_end = short_token(text, index)?;
    let second_start = comma_space(text, first_end)?;
    let second_end = short_token(text, second_start)?;
    let third_start = comma_space(text, second_end)?;
    let and_end = match_folded(text, third_start, "and ")?;
    let third_end = short_token(text, and_end)?;
    if !ends_item(text, third_end) {
        return None;
    }
    Some((index, third_end))
}

fn at_word_start(text: &str, index: usize) -> bool {
    text[..index]
        .chars()
        .next_back()
        .is_none_or(|character| !character.is_alphanumeric())
}

fn earliest_ending(text: &str, from: usize, to: usize, phrase: &str) -> Option<usize> {
    let limit = to.min(text.len());
    let mut index = from;
    while index < limit {
        if let Some(end) = match_folded(text, index, phrase)
            && end <= limit
            && text[end..]
                .chars()
                .next()
                .is_none_or(|character| !character.is_alphanumeric())
        {
            return Some(end);
        }
        index += next_char_len(text, index);
    }
    None
}

fn earliest_word(text: &str, from: usize, to: usize, phrase: &str) -> Option<usize> {
    let limit = to.min(text.len());
    let mut index = from;
    while index < limit {
        if let Some(end) = match_folded(text, index, phrase)
            && end <= limit
            && word_bounded(text, index, end)
        {
            return Some(end);
        }
        index += next_char_len(text, index);
    }
    None
}

fn next_word_end(text: &str, from: usize) -> Option<usize> {
    let rest = text.get(from..)?;
    let skipped = rest.len() - rest.trim_start().len();
    let start = from + skipped;
    let mut length = 0_usize;
    for character in text[start..].chars() {
        if !character.is_ascii_alphabetic() {
            break;
        }
        length += character.len_utf8();
        if length > 12 {
            return None;
        }
    }
    (2..=12).contains(&length).then_some(start + length)
}

fn short_token(text: &str, start: usize) -> Option<usize> {
    let mut length = 0_usize;
    let mut count = 0_usize;
    for character in text.get(start..)?.chars() {
        if count == 0 && !character.is_ascii_alphabetic() {
            return None;
        }
        if character.is_ascii_alphabetic() || character == '-' || character == '\'' {
            length += character.len_utf8();
            count += 1;
            if count > 24 {
                return None;
            }
            continue;
        }
        break;
    }
    (count >= 3).then_some(start + length)
}

fn comma_space(text: &str, index: usize) -> Option<usize> {
    text.get(index..)?.starts_with(", ").then_some(index + 2)
}

fn ends_item(text: &str, end: usize) -> bool {
    !text[end..]
        .trim_start()
        .chars()
        .next()
        .is_some_and(|character| character.is_ascii_alphabetic())
}
