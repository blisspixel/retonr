//! Naive surface-similarity decoy scoring used exclusively to demonstrate why
//! surface similarity alone falsely accepts meaning-flipping edits (`INV-P06`).

use rewrite_engine::SemanticEvaluator;
use rewrite_types::{
    GateStatus, RewriteMode, SemanticAssessment, SemanticEvidence, SemanticEvidenceCode,
};

/// Acceptance threshold in basis points (`8500` = `0.8500`) used by the naive
/// surface-similarity-only decoy.
pub const NAIVE_SURFACE_SIMILARITY_ACCEPT_BPS: u32 = 8_500;

/// Computes a deterministic naive surface-similarity score in basis points
/// (`0..=10_000`) combining normalized character Levenshtein similarity and
/// token Jaccard similarity.
///
/// This score is intentionally a decoy demonstrating why surface similarity
/// cannot detect negation, quantity, identifier, or modality flips (`INV-P06`).
#[must_use]
pub fn naive_surface_similarity_bps(source: &str, candidate: &str) -> u32 {
    let char_sim_bps = normalized_char_similarity_bps(source, candidate);
    let token_sim_bps = token_overlap_similarity_bps(source, candidate);
    // Use the higher of character edit similarity and token overlap to mirror
    // permissive surface-similarity heuristics.
    char_sim_bps.max(token_sim_bps)
}

/// Converts basis points (`0..=10_000`) to a four-decimal string such as `"0.9125"`.
#[must_use]
pub fn format_bps(bps: u32) -> String {
    let clamped = bps.min(10_000);
    format!("{}.{:04}", clamped / 10_000, clamped % 10_000)
}

fn normalized_char_similarity_bps(source: &str, candidate: &str) -> u32 {
    let left: Vec<char> = source.chars().collect();
    let right: Vec<char> = candidate.chars().collect();
    let max_len = left.len().max(right.len());
    if max_len == 0 {
        return 10_000;
    }
    let distance = levenshtein(&left, &right);
    let matched = max_len.saturating_sub(distance);
    u32::try_from(matched.saturating_mul(10_000) / max_len).unwrap_or(10_000)
}

fn levenshtein(left: &[char], right: &[char]) -> usize {
    let mut previous: Vec<usize> = (0..=right.len()).collect();
    let mut current = vec![0; right.len() + 1];
    for (i, left_ch) in left.iter().enumerate() {
        current[0] = i + 1;
        for (j, right_ch) in right.iter().enumerate() {
            let cost = usize::from(left_ch != right_ch);
            current[j + 1] = (previous[j + 1] + 1)
                .min(current[j] + 1)
                .min(previous[j] + cost);
        }
        core::mem::swap(&mut previous, &mut current);
    }
    previous[right.len()]
}

fn token_overlap_similarity_bps(source: &str, candidate: &str) -> u32 {
    let left = normalized_tokens(source);
    let right = normalized_tokens(candidate);
    let total = left.len() + right.len();
    if total == 0 {
        return 10_000;
    }
    let mut right_remaining = right;
    let mut shared = 0_usize;
    for token in &left {
        if let Some(pos) = right_remaining.iter().position(|other| other == token) {
            right_remaining.swap_remove(pos);
            shared += 1;
        }
    }
    // Dice coefficient: 2 * shared / (|left| + |right|)
    u32::try_from(shared.saturating_mul(20_000) / total).unwrap_or(10_000)
}

fn normalized_tokens(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|token| {
            token
                .trim_matches(|ch: char| !ch.is_alphanumeric())
                .to_lowercase()
        })
        .filter(|token| !token.is_empty())
        .collect()
}

/// Decoy [`SemanticEvaluator`] that naively approves any non-literal candidate
/// whose surface similarity meets [`NAIVE_SURFACE_SIMILARITY_ACCEPT_BPS`].
///
/// Used ONLY in the offline Issue #134 adversarial harness to prove that
/// Retonr's deterministic hard fidelity gates (`protected_values` +
/// `meaning_invariants`) still hard-reject planted meaning-flips even if a
/// surface-similarity evaluator approves them.
#[derive(Clone, Copy, Debug, Default)]
pub struct NaiveSurfaceSimilarityDecoyEvaluator;

impl SemanticEvaluator for NaiveSurfaceSimilarityDecoyEvaluator {
    fn id(&self) -> &'static str {
        "naive-surface-similarity-decoy-v1"
    }

    fn evaluate(&self, source: &str, candidate: &str, mode: RewriteMode) -> SemanticAssessment {
        if mode == RewriteMode::Literal {
            return SemanticAssessment {
                status: GateStatus::Uncertain,
                confidence: None,
                evidence: vec![SemanticEvidence::new(
                    SemanticEvidenceCode::UnsupportedMode,
                    None,
                )],
            };
        }
        let bps = naive_surface_similarity_bps(source, candidate);
        if bps >= NAIVE_SURFACE_SIMILARITY_ACCEPT_BPS {
            #[expect(
                clippy::cast_precision_loss,
                reason = "bounded 0..=10000 basis points convert losslessly to f32"
            )]
            let confidence = (bps as f32) / 10_000.0;
            SemanticAssessment {
                status: GateStatus::Pass,
                confidence: Some(confidence),
                evidence: vec![SemanticEvidence::new(
                    SemanticEvidenceCode::LiteralTokensEqual,
                    None,
                )],
            }
        } else {
            SemanticAssessment {
                status: GateStatus::Uncertain,
                confidence: None,
                evidence: vec![SemanticEvidence::new(
                    SemanticEvidenceCode::LiteralTokensChanged,
                    None,
                )],
            }
        }
    }
}
