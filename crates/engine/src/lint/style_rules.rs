//! Deterministic rule matchers for conversational residue and style defects.

use std::ops::Range;

use super::collector::FindingCollector;

use super::rules::{RuleCatalog, add_exact_matches, is_inside_quotes, push_finding};

pub(crate) fn check_conversational_residue(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
) {
    let openings = ["Certainly!"];
    for opening in openings {
        add_exact_matches(
            text,
            quotes,
            findings,
            RuleCatalog::ConversationalResidue,
            opening,
            "Conversational residue opening",
        );
    }
    let closings = ["Let me know if you would like more detail."];
    for closing in closings {
        add_exact_matches(
            text,
            quotes,
            findings,
            RuleCatalog::ConversationalResidue,
            closing,
            "Conversational residue closing",
        );
    }
}

pub(crate) fn check_throat_clearing(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
) {
    add_exact_matches(
        text,
        quotes,
        findings,
        RuleCatalog::ThroatClearing,
        "It is important to note that",
        "Non-substantive throat-clearing preamble",
    );
    super::patterns::throat_variants(text, quotes, findings);
}

pub(crate) fn check_canned_transition(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
) {
    add_exact_matches(
        text,
        quotes,
        findings,
        RuleCatalog::CannedTransition,
        "That said,",
        "Canned conversational transition",
    );
    super::patterns::canned_variants(text, quotes, findings);
}

pub(crate) fn check_repeated_conclusion(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
) {
    super::conclusion::repeated_conclusions(text, quotes, findings);
}

pub(crate) fn check_vague_attribution(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
) {
    add_exact_matches(
        text,
        quotes,
        findings,
        RuleCatalog::VagueAttribution,
        "Experts agree",
        "Vague or unreferenced attribution formula",
    );
    super::patterns::attribution_variants(text, quotes, findings);
}

pub(crate) fn check_redundant_qualifier(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
) {
    let pattern = "completely unanimous";
    for (occurrence, (pos, _)) in text.match_indices(pattern).enumerate() {
        if findings.exceeded() {
            return;
        }
        if !is_inside_quotes(pos, pos + pattern.len(), quotes)
            && !is_definitional_context(text, pos, pos + pattern.len())
        {
            push_finding(
                findings,
                text,
                RuleCatalog::RedundantQualifier,
                pattern,
                pos,
                u16::try_from(occurrence).unwrap_or(u16::MAX),
                "Redundant modifying qualifier",
            );
        }
    }
    super::patterns::qualifier_variants(text, quotes, findings);
}

fn is_definitional_context(text: &str, start: usize, end: usize) -> bool {
    let before = text[..start].trim_end();
    let after = text[end..].trim_start();
    (before.ends_with("defines") || before.ends_with("define") || before.ends_with("defined"))
        && after.starts_with("as ")
}

pub(crate) fn check_excessive_exclamation(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
) {
    repeated_findings(
        text,
        quotes,
        findings,
        RuleCatalog::ExcessiveExclamation,
        "!!!",
        1,
        "Excessive exclamation punctuation",
    );
}

pub(crate) fn check_excessive_dash_density(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
) {
    super::density::dash_density(text, quotes, findings);
}

pub(crate) fn check_excessive_emoji_density(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
) {
    super::density::emoji_density(text, quotes, findings);
}

fn repeated_findings(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
    rule: RuleCatalog,
    evidence: &str,
    minimum: usize,
    message: &str,
) {
    let mut pending = Vec::with_capacity(minimum);
    let mut eligible = 0;
    for (occurrence, (start, _)) in text.match_indices(evidence).enumerate() {
        if is_inside_quotes(start, start + evidence.len(), quotes) {
            continue;
        }
        eligible += 1;
        let mut finding = rewrite_types::EditorialFinding::new(
            rule.id(),
            evidence,
            u16::try_from(occurrence).unwrap_or(u16::MAX),
            message,
        );
        finding.span = findings.locate(text, start, start.saturating_add(evidence.len()));
        finding.action = Some(super::actions::propose_action(
            text,
            rule.id(),
            evidence,
            finding.span,
        ));
        if eligible < minimum {
            pending.push(finding);
        } else {
            for previous in pending.drain(..) {
                findings.push(previous);
            }
            findings.push(finding);
            if findings.exceeded() {
                return;
            }
        }
    }
}
