//! Observation-only clause-local anchor probe for Issue #202.
//!
//! This probe inspects clause boundaries and immediate post-marker anchors for
//! the five tracked qualifier families (`only`, `unless`, `except`, `at least`,
//! `no later than`). It is strictly observation-only, never alters
//! `RewriteEngine` eligibility, and returns `UnanchoredOrOutOfGrammar` when a
//! draft falls outside its narrow tracked marker structure.

use super::{ClauseAnchorObservation, QualifierFamily};

const CLAUSE_DELIMITERS: [&str; 5] = [", while ", ", whereas ", ", although ", ", but ", "; "];

const MARKER_PATTERNS: [(QualifierFamily, &[&str]); 5] = [
    (QualifierFamily::NoLaterThan, &["no", "later", "than"]),
    (QualifierFamily::AtLeast, &["at", "least"]),
    (QualifierFamily::Only, &["only"]),
    (QualifierFamily::Unless, &["unless"]),
    (QualifierFamily::Except, &["except"]),
];

#[derive(Clone, Debug, Eq, PartialEq)]
struct MarkerAnchor {
    family: QualifierFamily,
    clause_index: usize,
    local_anchor_token: Option<String>,
}

/// Runs the deterministic observation-only clause-local anchor check on
/// `(source, candidate)`.
///
/// The check splits each text on explicit clause delimiters, locates tracked
/// qualifier markers, and compares each marker's `(clause_index, local_anchor_token)`.
/// It never changes production rewriting or touch-up approval.
#[must_use]
pub fn observe_clause_local_anchor(source: &str, candidate: &str) -> ClauseAnchorObservation {
    let source_clauses = split_clauses(source);
    let candidate_clauses = split_clauses(candidate);
    if source_clauses.len() != candidate_clauses.len() {
        return ClauseAnchorObservation::UnanchoredOrOutOfGrammar;
    }

    let source_anchors = extract_anchors(&source_clauses);
    let candidate_anchors = extract_anchors(&candidate_clauses);
    if source_anchors.is_empty() || source_anchors.len() != candidate_anchors.len() {
        return ClauseAnchorObservation::UnanchoredOrOutOfGrammar;
    }

    let mut source_families: Vec<QualifierFamily> =
        source_anchors.iter().map(|anchor| anchor.family).collect();
    let mut candidate_families: Vec<QualifierFamily> = candidate_anchors
        .iter()
        .map(|anchor| anchor.family)
        .collect();
    source_families.sort_unstable();
    candidate_families.sort_unstable();
    if source_families != candidate_families {
        return ClauseAnchorObservation::UnanchoredOrOutOfGrammar;
    }

    let mut matched = vec![false; candidate_anchors.len()];
    for src in &source_anchors {
        if let Some((idx, _)) = candidate_anchors
            .iter()
            .enumerate()
            .find(|(idx, cand)| !matched[*idx] && *cand == src)
        {
            matched[idx] = true;
            continue;
        }
        let shifted_clause = candidate_anchors
            .iter()
            .enumerate()
            .find(|(idx, cand)| !matched[*idx] && cand.family == src.family)
            .map_or(src.clause_index, |(_, cand)| cand.clause_index);
        return ClauseAnchorObservation::ScopeShiftObserved {
            marker: src.family.marker(),
            source_clause: src.clause_index,
            candidate_clause: shifted_clause,
        };
    }

    ClauseAnchorObservation::Preserved
}

fn split_clauses(text: &str) -> Vec<String> {
    let lower = text.to_lowercase();
    let mut clauses = Vec::new();
    let mut start = 0_usize;
    let mut cursor = 0_usize;
    while cursor < lower.len() {
        if let Some(delim) = CLAUSE_DELIMITERS
            .iter()
            .find(|delim| lower[cursor..].starts_with(**delim))
        {
            clauses.push(lower[start..cursor].to_owned());
            cursor += delim.len();
            start = cursor;
        } else if let Some(ch) = lower[cursor..].chars().next() {
            cursor += ch.len_utf8();
        } else {
            break;
        }
    }
    clauses.push(lower[start..].to_owned());
    clauses
}

fn extract_anchors(clauses: &[String]) -> Vec<MarkerAnchor> {
    let mut anchors = Vec::new();
    for (clause_index, clause) in clauses.iter().enumerate() {
        let tokens: Vec<&str> = clause
            .split(|ch: char| !ch.is_alphanumeric())
            .filter(|segment| !segment.is_empty())
            .collect();
        let mut idx = 0_usize;
        while idx < tokens.len() {
            if let Some((family, pattern)) = MARKER_PATTERNS.iter().find(|(_, pat)| {
                idx + pat.len() <= tokens.len() && tokens[idx..idx + pat.len()] == **pat
            }) {
                let next_idx = idx + pattern.len();
                let local_anchor_token = tokens.get(next_idx).map(|tok| (*tok).to_owned());
                anchors.push(MarkerAnchor {
                    family: *family,
                    clause_index,
                    local_anchor_token,
                });
                idx = next_idx;
            } else {
                idx += 1;
            }
        }
    }
    anchors
}
