//! Repeated conclusions: an opener whose tail repeats an earlier four-word run.
//!
//! A lone closing sentence is not a finding. The evidence runs from the opener
//! through the sentence terminator, which keeps the development corpus phrase.

use std::collections::HashSet;
use std::ops::Range;

use super::collector::FindingCollector;
use super::ordinal::ExactOrdinals;
use super::patterns::accept;
use super::residue::{char_limited_end, match_folded, next_char_len, word_bounded};
use super::rules::{RuleCatalog, push_finding};

const CONCLUSION_OPENERS: [&str; 3] = ["in conclusion", "to conclude", "in closing"];

pub(crate) fn repeated_conclusions(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
) {
    let words = conclusion_words(text);
    let mut earlier_windows: HashSet<[&str; 4]> = HashSet::new();
    let mut indexed_words = 0_usize;
    let mut ordinals = ExactOrdinals::new();
    let mut index = 0;

    while index < text.len() && !findings.exceeded() {
        while indexed_words < words.len() && words[indexed_words].end <= index {
            if indexed_words >= 3 {
                earlier_windows.insert([
                    words[indexed_words - 3].folded.as_str(),
                    words[indexed_words - 2].folded.as_str(),
                    words[indexed_words - 1].folded.as_str(),
                    words[indexed_words].folded.as_str(),
                ]);
            }
            indexed_words += 1;
        }

        if let Some((opener_end, sentence_end)) = conclusion_at(text, index)
            && let Some(evidence_end) =
                repeated_tail(&words, &earlier_windows, opener_end, sentence_end)
            && accept(
                text,
                quotes,
                findings,
                RuleCatalog::RepeatedConclusion,
                index,
                evidence_end,
            )
        {
            let evidence = &text[index..evidence_end];
            let occurrence = ordinals.note(evidence, index);
            push_finding(
                findings,
                text,
                RuleCatalog::RepeatedConclusion,
                evidence,
                index,
                occurrence,
                "Verbatim repetition of an earlier statement as a conclusion",
            );
            if findings.exceeded() {
                return;
            }
            index = evidence_end;
            continue;
        }
        index += next_char_len(text, index);
    }
}

struct ConclusionWord {
    start: usize,
    end: usize,
    folded: String,
}

fn conclusion_words(text: &str) -> Vec<ConclusionWord> {
    let mut words = Vec::new();
    let mut index = 0;
    while index < text.len() {
        let Some(character) = text[index..].chars().next() else {
            break;
        };
        if character.is_alphanumeric() {
            let start = index;
            while let Some(next) = text[index..].chars().next()
                && next.is_alphanumeric()
            {
                index += next.len_utf8();
            }
            words.push(ConclusionWord {
                start,
                end: index,
                folded: text[start..index].to_ascii_lowercase(),
            });
            continue;
        }
        index += character.len_utf8();
    }
    words
}

fn conclusion_at(text: &str, index: usize) -> Option<(usize, usize)> {
    if !at_sentence_start(text, index) {
        return None;
    }
    let opener_end = CONCLUSION_OPENERS
        .iter()
        .find_map(|opener| match_folded(text, index, opener))?;
    if !word_bounded(text, index, opener_end) {
        return None;
    }
    let limited = char_limited_end(text, index, 160);
    let sentence_end = text[index..limited]
        .find(['.', '?', '!'])
        .map_or(limited, |relative| index + relative + 1);
    Some((opener_end, sentence_end))
}

fn at_sentence_start(text: &str, index: usize) -> bool {
    let before = text[..index].trim_end_matches([' ', '\t']);
    before.is_empty() || before.ends_with(['.', '?', '!', '\n', '\r'])
}

fn repeated_tail(
    words: &[ConclusionWord],
    earlier_windows: &HashSet<[&str; 4]>,
    opener_end: usize,
    sentence_end: usize,
) -> Option<usize> {
    let tail_start = words.partition_point(|word| word.start < opener_end);
    let tail_end = words.partition_point(|word| word.start < sentence_end);
    if tail_end.saturating_sub(tail_start) < 4 {
        return None;
    }
    let repeated = (tail_start..=tail_end - 4).any(|idx| {
        earlier_windows.contains(&[
            words[idx].folded.as_str(),
            words[idx + 1].folded.as_str(),
            words[idx + 2].folded.as_str(),
            words[idx + 3].folded.as_str(),
        ])
    });
    repeated.then_some(sentence_end)
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::super::lint_text;

    #[test]
    fn repeated_conclusion_scales_linearly_on_many_distinct_openers() {
        let mut doc = String::new();
        for idx in 0..2_000 {
            let _ = write!(
                doc,
                "In conclusion uniquealpha{idx} uniquebeta{idx} uniquegamma{idx} uniquedelta{idx}. "
            );
        }
        let clean = lint_text(&doc);
        assert!(
            clean
                .iter()
                .all(|finding| finding.rule_id != "repeated_conclusion")
        );

        let repeated =
            "The cache lease expires quickly. In conclusion, the cache lease expires quickly.";
        assert_eq!(
            lint_text(repeated)
                .iter()
                .filter(|finding| finding.rule_id == "repeated_conclusion")
                .count(),
            1
        );
    }
}
