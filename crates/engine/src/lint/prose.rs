//! Closed phrases and repetition floors from the structural prose corpus.
//!
//! Each family reports the matched phrase. A quoted phrase stays unmatched.
//! One canned disclaimer stays quiet, and two anaphoric openers stay quiet.
//! These rules do not identify a model, a vendor, or an author.

use std::ops::Range;

use super::collector::FindingCollector;
use super::ordinal::ExactOrdinals;
use super::patterns::accept;
use super::residue::{match_folded, next_char_len, word_bounded};
use super::rules::{RuleCatalog, is_inside_quotes, push_finding};

struct Phrase {
    pattern: &'static str,
    sentence_start: bool,
}

struct Family {
    patterns: &'static [Phrase],
    rule: RuleCatalog,
    message: &'static str,
    minimum: usize,
}

pub(super) fn check_prose_rules(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
    excluded: Option<RuleCatalog>,
) {
    for family in FAMILIES {
        if excluded == Some(family.rule) || findings.exceeded() {
            continue;
        }
        emit_family(text, quotes, findings, family);
    }
    if excluded != Some(RuleCatalog::BulletLabelTautology) && !findings.exceeded() {
        emit_bullet_tautology(text, quotes, findings);
    }
    if excluded != Some(RuleCatalog::EmptySignificance) && !findings.exceeded() {
        emit_trailing_importance(text, quotes, findings);
    }
}

const FAMILIES: &[Family] = &[
    Family {
        patterns: CIRCUMLOCUTION,
        rule: RuleCatalog::CircumlocutionPadding,
        message: "Circumlocution in place of a direct clause",
        minimum: 1,
    },
    Family {
        patterns: HEDGE_STACK,
        rule: RuleCatalog::HedgeStack,
        message: "Stacked hedges on one claim",
        minimum: 1,
    },
    Family {
        patterns: DISCLAIMER,
        rule: RuleCatalog::DisclaimerPileup,
        message: "Canned disclaimer pileup",
        minimum: 2,
    },
    Family {
        patterns: ANAPHORIC,
        rule: RuleCatalog::AnaphoricOpenerRepetition,
        message: "Repeated anaphoric sentence opener",
        minimum: 3,
    },
    Family {
        patterns: VACUOUS,
        rule: RuleCatalog::VacuousDefinitionalOpener,
        message: "Vacuous definitional opener",
        minimum: 1,
    },
    Family {
        patterns: ROADMAP,
        rule: RuleCatalog::RoadmapMetaSignposting,
        message: "Roadmap meta-signpost",
        minimum: 1,
    },
    Family {
        patterns: CONSENSUS,
        rule: RuleCatalog::FalseConsensusMarker,
        message: "False consensus marker",
        minimum: 1,
    },
];

const CIRCUMLOCUTION: &[Phrase] = &[
    phrase("due to the fact that"),
    phrase("owing to the fact that"),
    phrase("at this point in time"),
    phrase("at this moment in time"),
    phrase("for all intents and purposes"),
    phrase("in spite of the fact that"),
    phrase("until such time as"),
    phrase("in light of the fact that"),
    phrase("at the present time"),
];

const HEDGE_STACK: &[Phrase] = &[
    phrase("may possibly suggest"),
    phrase("might possibly suggest"),
    phrase("could potentially suggest"),
];

const DISCLAIMER: &[Phrase] = &[
    phrase("this list is not exhaustive."),
    phrase("results may vary by environment."),
    phrase("your situation may differ."),
];

const ANAPHORIC: &[Phrase] = &[
    Phrase {
        pattern: "this means",
        sentence_start: true,
    },
    Phrase {
        pattern: "this ensures",
        sentence_start: true,
    },
    Phrase {
        pattern: "this allows",
        sentence_start: true,
    },
    Phrase {
        pattern: "this highlights",
        sentence_start: true,
    },
    Phrase {
        pattern: "this demonstrates",
        sentence_start: true,
    },
];

const VACUOUS: &[Phrase] = &[
    phrase("is a term used to describe"),
    phrase("is a word used to describe"),
    phrase("is a phrase used to describe"),
];

const ROADMAP: &[Phrase] = &[
    phrase("in this section we will explore"),
    phrase("in this section, we will explore"),
    phrase("in this essay we will explore"),
    phrase("in this paper we will explore"),
    phrase("in this chapter we will explore"),
];

const CONSENSUS: &[Phrase] = &[
    phrase("everyone knows that"),
    phrase("everybody knows that"),
    phrase("it is well known that"),
    phrase("it is common knowledge that"),
];

const fn phrase(pattern: &'static str) -> Phrase {
    Phrase {
        pattern,
        sentence_start: false,
    }
}

fn emit_family(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
    family: &Family,
) {
    if findings.exceeded() {
        return;
    }
    let Some(hits) = collect_matches(
        text,
        quotes,
        family.patterns,
        family.minimum,
        findings.remaining(),
    ) else {
        findings.refuse();
        return;
    };
    if hits.len() < family.minimum {
        return;
    }
    let mut ordinals = ExactOrdinals::new();
    for (start, end) in hits {
        if findings.exceeded() {
            return;
        }
        let evidence = &text[start..end];
        let occurrence = ordinals.note(evidence, start);
        if accept(text, quotes, findings, family.rule, start, end) {
            push_finding(
                findings,
                text,
                family.rule,
                evidence,
                start,
                occurrence,
                family.message,
            );
        }
    }
}

fn collect_matches(
    text: &str,
    quotes: &[Range<usize>],
    patterns: &[Phrase],
    minimum: usize,
    remaining: usize,
) -> Option<Vec<(usize, usize)>> {
    let mut hits = Vec::new();
    let mut index = 0;
    while index < text.len() {
        if let Some(end) = match_at(text, index, patterns)
            && word_bounded(text, index, end)
            && !is_inside_quotes(index, end, quotes)
        {
            hits.push((index, end));
            if hits.len() >= minimum && hits.len() > remaining {
                return None;
            }
            index = end;
            continue;
        }
        index += next_char_len(text, index);
    }
    Some(hits)
}

fn match_at(text: &str, index: usize, patterns: &[Phrase]) -> Option<usize> {
    let mut best: Option<usize> = None;
    for phrase in patterns {
        if phrase.sentence_start && !sentence_start(text, index) {
            continue;
        }
        if let Some(end) = match_folded(text, index, phrase.pattern) {
            best = Some(best.map_or(end, |current| current.max(end)));
        }
    }
    best
}

const TRAILING_IMPORTANCE: &[&str] = &[
    "highlighting the importance",
    "underscoring the importance",
    "reflecting a broader",
];

fn emit_trailing_importance(text: &str, quotes: &[Range<usize>], findings: &mut FindingCollector) {
    let mut ordinals = ExactOrdinals::new();
    let mut index = 0;
    while index < text.len() && !findings.exceeded() {
        let Some(end) = trailing_importance_at(text, index) else {
            index += next_char_len(text, index);
            continue;
        };
        let evidence = &text[index..end];
        let occurrence = ordinals.note(evidence, index);
        if accept(
            text,
            quotes,
            findings,
            RuleCatalog::EmptySignificance,
            index,
            end,
        ) {
            push_finding(
                findings,
                text,
                RuleCatalog::EmptySignificance,
                evidence,
                index,
                occurrence,
                "Empty claim of historic significance",
            );
            if findings.exceeded() {
                return;
            }
        }
        index = end;
    }
}

/// A trailing participial after a comma. The loose ", improving performance"
/// shape stays quiet.
fn trailing_importance_at(text: &str, index: usize) -> Option<usize> {
    let end = TRAILING_IMPORTANCE
        .iter()
        .find_map(|phrase| match_folded(text, index, phrase))?;
    if !word_bounded(text, index, end) {
        return None;
    }
    let before = text[..index].trim_end_matches([' ', '\t']);
    before.ends_with(',').then_some(end)
}

fn emit_bullet_tautology(text: &str, quotes: &[Range<usize>], findings: &mut FindingCollector) {
    let mut ordinals = ExactOrdinals::new();
    let mut index = 0;
    while index < text.len() && !findings.exceeded() {
        let byte = text.as_bytes()[index];
        if byte.is_ascii_alphabetic() {
            if let Some(end) = bullet_tautology_at(text, index) {
                let evidence = &text[index..end];
                let occurrence = ordinals.note(evidence, index);
                if accept(
                    text,
                    quotes,
                    findings,
                    RuleCatalog::BulletLabelTautology,
                    index,
                    end,
                ) {
                    push_finding(
                        findings,
                        text,
                        RuleCatalog::BulletLabelTautology,
                        evidence,
                        index,
                        occurrence,
                        "Label that restates itself",
                    );
                    if findings.exceeded() {
                        return;
                    }
                    index = end;
                    continue;
                }
            }
            while index < text.len() && text.as_bytes()[index].is_ascii_alphabetic() {
                index += 1;
            }
            continue;
        }
        index += next_char_len(text, index);
    }
}

fn bullet_tautology_at(text: &str, index: usize) -> Option<usize> {
    let label_end = text[index..]
        .char_indices()
        .find(|(_, character)| !character.is_ascii_alphabetic())
        .map_or(text.len(), |(offset, _)| index + offset);
    if label_end == index {
        return None;
    }
    let after_label = match_folded(text, label_end, ": the system is ")?;
    let word_end = text[after_label..]
        .char_indices()
        .find(|(_, character)| !character.is_ascii_alphabetic())
        .map_or(text.len(), |(offset, _)| after_label + offset);
    if word_end == after_label || !same_stem(&text[index..label_end], &text[after_label..word_end])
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

#[cfg(test)]
mod later_phrases {
    use super::super::lint_text;

    #[test]
    fn later_closed_phrases_match_and_near_misses_stay_quiet() {
        for (text, rule, span) in [
            (
                "Be that as it may, stop.",
                "canned_transition",
                "Be that as it may",
            ),
            (
                "It bears mentioning that it works.",
                "throat_clearing",
                "It bears mentioning that",
            ),
            (
                "Paused in spite of the fact that demand fell.",
                "circumlocution_padding",
                "in spite of the fact that",
            ),
            (
                "Paused until such time as demand returns.",
                "circumlocution_padding",
                "until such time as",
            ),
            (
                "Paused in light of the fact that demand fell.",
                "circumlocution_padding",
                "in light of the fact that",
            ),
            (
                "The cache is optional at the present time.",
                "circumlocution_padding",
                "at the present time",
            ),
        ] {
            let found = lint_text(text);
            assert_eq!(found.len(), 1, "{text}");
            assert_eq!(found[0].rule_id, rule, "{text}");
            assert_eq!(found[0].evidence, span, "{text}");
        }
        for text in [
            "Be that as it was, stop.",
            "It bears mentioning the cache size.",
            "Paused in spite of the delay.",
            "Wait until such time.",
            "Note: \"until such time as demand returns.\"",
            "Paused in light of the delay.",
            "At the present, the checksum matches.",
            "Note: \"in light of the fact that demand fell.\"",
        ] {
            assert_eq!(lint_text(text), [], "{text}");
        }
    }

    #[test]
    fn long_ascii_letter_run_stays_linear_with_no_tautology_findings() {
        let text = "a".repeat(200_000);
        assert_eq!(lint_text(&text), []);
    }
}
