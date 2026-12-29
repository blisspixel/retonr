//! Model-free, observation-only context-aware detector for redundant
//! explanations with strict two-span grounding and exclusion guards.

use std::collections::BTreeSet;
use std::ops::Range;

use rewrite_types::SourceSpan;

use super::{BriefApplicability, BriefContext, ProvisionalLinkedObservation, ReviewOption};

const RESTATEMENT_CUES: &[&str] = &[
    "in other words",
    "put simply",
    "simply put",
    "that is to say",
    "which is to say",
    "to put it plainly",
    "what this means is",
    "this means that",
    "that means",
    "in plain terms",
    "to reiterate",
    "the point is that",
    "this shows that",
    "in short,",
    "essentially,",
    "to be clear,",
];

const QUALIFICATION_CUES: &[&str] = &[
    "however",
    "unless",
    "except",
    "although",
    "though",
    "whereas",
    "by contrast",
    "on the other hand",
    "only if",
    "only when",
    "at least",
    "no later than",
    "counterexample",
    "caveat",
    "still,",
    "yet,",
    "instead,",
    "unlike ",
    "even so,",
    "provided that",
];

const AUDIENCE_RECAP_CUES: &[&str] = &[
    "for finance",
    "for operations",
    "for stakeholders",
    "for the on-call",
    "for readers skipping",
    "for executives",
    "for legal",
    "for new hires",
    "summary for ",
    "recap for ",
    "briefing for ",
];

const ATTRIBUTION_CUES: &[&str] = &[
    "according to",
    "the auditor wrote",
    "the contract states",
    "she replied",
    "he replied",
    "she said",
    "he said",
    "they wrote",
    "as noted in the filing",
    "the memo reads",
    "quoted in",
];

const TECHNICAL_DEFINITION_CUES: &[&str] = &[
    "is defined as",
    "refers to",
    "denotes ",
    "is calculated as",
    "stands for",
    "is the ratio of",
    "formula:",
    "rfc ",
    "iso ",
    "u+",
];

const STOP_WORDS: &[&str] = &[
    "about",
    "after",
    "again",
    "also",
    "been",
    "before",
    "being",
    "between",
    "both",
    "could",
    "does",
    "doing",
    "down",
    "during",
    "each",
    "even",
    "from",
    "have",
    "having",
    "here",
    "into",
    "just",
    "more",
    "most",
    "much",
    "must",
    "only",
    "other",
    "over",
    "plain",
    "plainly",
    "point",
    "reiterate",
    "same",
    "should",
    "shows",
    "simply",
    "some",
    "such",
    "than",
    "that",
    "their",
    "them",
    "then",
    "there",
    "these",
    "they",
    "this",
    "those",
    "through",
    "under",
    "very",
    "what",
    "when",
    "where",
    "which",
    "while",
    "will",
    "with",
    "words",
    "would",
    "your",
];

struct SentenceRecord<'a> {
    range: Range<usize>,
    text: &'a str,
    folded: String,
    word_count: usize,
    content_stems: BTreeSet<String>,
    numbers: BTreeSet<String>,
    quoted: bool,
}

/// Inspects `text` under `brief` and returns provisional linked observations
/// for sentences that unnecessarily restate or over-explain an earlier sentence
/// without altering the source text or authorizing edits.
#[must_use]
pub fn observe_redundant_explanations(
    text: &str,
    brief: &BriefContext,
) -> Vec<ProvisionalLinkedObservation> {
    let sentences = split_sentences(text);
    if sentences.len() < 2 {
        return Vec::new();
    }

    let mut observations = Vec::new();
    for later_idx in 1..sentences.len() {
        let later = &sentences[later_idx];
        if is_excluded_control(later, *brief) {
            continue;
        }
        let has_cue = contains_any(&later.folded, RESTATEMENT_CUES);
        if let Some((prior_idx, shared_count, overlap_pct)) =
            best_matching_prior(&sentences[..later_idx], later, has_cue)
        {
            let prior = &sentences[prior_idx];
            if is_short_intentional_refrain(prior, later, *brief) {
                continue;
            }
            if introduces_new_numeric_constraint(prior, later) {
                continue;
            }
            let applicability = if brief.reader_has_baseline_context {
                BriefApplicability::AppliesToBrief
            } else {
                BriefApplicability::DeferredByBrief
            };
            let explanation = if has_cue {
                format!(
                    "Later sentence opens with a restatement cue and reuses {shared_count} core terms ({overlap_pct}% overlap) already established in an earlier sentence without adding a new qualification, exception, or audience handoff."
                )
            } else {
                format!(
                    "Later sentence restates {shared_count} core terms ({overlap_pct}% overlap) already established in an earlier sentence without introducing a new claim, condition, or numeric constraint."
                )
            };
            let (Ok(prior_span), Ok(later_span)) = (
                SourceSpan::new(prior.range.start, prior.range.end),
                SourceSpan::new(later.range.start, later.range.end),
            ) else {
                continue;
            };
            observations.push(ProvisionalLinkedObservation {
                observation_kind: "redundant_explanation",
                authority: "provisional_review_only",
                prior_span,
                later_span,
                explanation,
                brief_applicability: applicability,
                action: ReviewOption::RetainOrReview,
            });
        }
    }
    observations
}

fn is_excluded_control(sentence: &SentenceRecord<'_>, brief: BriefContext) -> bool {
    if sentence.quoted || contains_any(&sentence.folded, ATTRIBUTION_CUES) {
        return true;
    }
    if contains_any(&sentence.folded, QUALIFICATION_CUES) {
        return true;
    }
    if contains_any(&sentence.folded, AUDIENCE_RECAP_CUES) {
        return true;
    }
    if contains_any(&sentence.folded, TECHNICAL_DEFINITION_CUES) {
        return true;
    }
    if sentence.text.contains('`') || sentence.text.contains('=') {
        return true;
    }
    if brief.allow_separate_audience_recap
        && (sentence.folded.starts_with("recap:")
            || sentence.folded.starts_with("summary:")
            || sentence.folded.contains("for readers who"))
    {
        return true;
    }
    false
}

fn is_short_intentional_refrain(
    prior: &SentenceRecord<'_>,
    later: &SentenceRecord<'_>,
    brief: BriefContext,
) -> bool {
    if brief.preserve_intentional_refrain && later.word_count <= 9 {
        return true;
    }
    later.folded.trim_end_matches(['.', '!', '?']) == prior.folded.trim_end_matches(['.', '!', '?'])
        && later.word_count <= 8
}

fn introduces_new_numeric_constraint(
    prior: &SentenceRecord<'_>,
    later: &SentenceRecord<'_>,
) -> bool {
    later
        .numbers
        .iter()
        .any(|number| !prior.numbers.contains(number))
}

fn best_matching_prior(
    priors: &[SentenceRecord<'_>],
    later: &SentenceRecord<'_>,
    has_cue: bool,
) -> Option<(usize, usize, usize)> {
    if later.content_stems.is_empty() {
        return None;
    }
    let mut best: Option<(usize, usize, usize)> = None;
    for (idx, prior) in priors.iter().enumerate() {
        if prior.quoted || prior.content_stems.is_empty() {
            continue;
        }
        let shared = later
            .content_stems
            .iter()
            .filter(|stem| prior.content_stems.contains(*stem))
            .count();
        let overlap_pct = shared.saturating_mul(100) / later.content_stems.len();
        let qualifies = if has_cue {
            shared >= 2 && overlap_pct >= 25
        } else {
            shared >= 4 && overlap_pct >= 55 && later.word_count >= 7
        };
        if qualifies
            && best.is_none_or(|(_, best_shared, best_pct)| {
                (overlap_pct, shared) > (best_pct, best_shared)
            })
        {
            best = Some((idx, shared, overlap_pct));
        }
    }
    best
}

fn split_sentences(text: &str) -> Vec<SentenceRecord<'_>> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut in_double_quote = false;
    let bytes = text.as_bytes();
    let mut idx = 0usize;

    while idx < text.len() {
        let Some(ch) = text[idx..].chars().next() else {
            break;
        };
        let len = ch.len_utf8();
        if matches!(ch, '"' | '\u{201C}' | '\u{201D}') {
            in_double_quote = !in_double_quote;
        }
        let is_newline = ch == '\n';
        let is_terminal = !in_double_quote
            && matches!(ch, '.' | '!' | '?')
            && (idx + len >= bytes.len()
                || matches!(bytes[idx + len], b' ' | b'\t' | b'\r' | b'\n' | b'"' | b')'));
        if is_terminal || is_newline {
            let end = if is_newline { idx } else { idx + len };
            push_sentence(text, start, end, &mut out);
            start = idx + len;
        }
        idx += len;
    }
    if start < text.len() {
        push_sentence(text, start, text.len(), &mut out);
    }
    out
}

fn push_sentence<'a>(
    text: &'a str,
    raw_start: usize,
    raw_end: usize,
    out: &mut Vec<SentenceRecord<'a>>,
) {
    let slice = &text[raw_start..raw_end];
    let trimmed_start = slice.len() - slice.trim_start().len();
    let trimmed_end = slice.trim_end().len();
    if trimmed_start >= trimmed_end {
        return;
    }
    let start = raw_start + trimmed_start;
    let end = raw_start + trimmed_end;
    let sent = &text[start..end];
    let quoted = sent.contains('"') || sent.contains('\u{201C}') || sent.contains('\u{201D}');
    let (word_count, content_stems, numbers) = extract_tokens(sent);
    out.push(SentenceRecord {
        range: start..end,
        text: sent,
        folded: sent.to_ascii_lowercase(),
        word_count,
        content_stems,
        numbers,
        quoted,
    });
}

fn extract_tokens(sentence: &str) -> (usize, BTreeSet<String>, BTreeSet<String>) {
    let mut word_count = 0usize;
    let mut stems = BTreeSet::new();
    let mut numbers = BTreeSet::new();
    for raw in sentence.split(|c: char| !c.is_alphanumeric() && c != '\'') {
        let token = raw.trim_matches('\'');
        if token.is_empty() {
            continue;
        }
        word_count += 1;
        if token.chars().any(|c| c.is_ascii_digit()) {
            numbers.insert(token.to_ascii_lowercase());
            continue;
        }
        let lower = token.to_ascii_lowercase();
        if lower.len() < 4 || STOP_WORDS.contains(&lower.as_str()) {
            continue;
        }
        let stem = light_stem(&lower);
        if stem.len() >= 3 {
            stems.insert(stem);
        }
    }
    (word_count, stems, numbers)
}

fn light_stem(word: &str) -> String {
    for suffix in [
        "ingly", "edly", "ment", "tion", "ness", "ing", "ied", "ies", "ed", "es", "ly", "s",
    ] {
        if let Some(base) = word.strip_suffix(suffix)
            && base.len() >= 4
        {
            return base.to_owned();
        }
    }
    word.to_owned()
}

fn contains_any(folded: &str, patterns: &[&str]) -> bool {
    patterns.iter().any(|pattern| folded.contains(pattern))
}
