//! Domain contracts for editorial lint findings and comparative assessments.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[path = "lint/comparison.rs"]
mod comparison;

/// Half-open location of the matched phrase.
///
/// `start` and `end` are byte offsets. `line` and `column` locate `start`.
/// The column counts bytes in the line. The span is the phrase a later edit
/// can change. It is not a sentence copy and it is not an authorship signal.
#[derive(Clone, Copy, Debug, Eq, JsonSchema, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FindingSpan {
    /// Inclusive byte offset of the matched phrase.
    pub start: u32,
    /// Exclusive byte offset of the matched phrase.
    pub end: u32,
    /// One-based line of `start`.
    pub line: u32,
    /// One-based byte column of `start`.
    pub column: u32,
}

/// Closed set of editorial actions an automated proposer may attach to a finding.
#[derive(Clone, Copy, Debug, Eq, JsonSchema, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposedActionKind {
    /// Keep the source span unchanged after review.
    Retain,
    /// Requires human judgment; no safe deterministic edit is proposed.
    Review,
    /// Replace the byte range with a deterministic replacement string.
    Replace,
    /// Combine adjacent spans.
    Combine,
    /// Split a span into smaller units.
    Split,
    /// Remove the matched phrase (with optional capitalization or separator splice).
    Remove,
}

/// Deterministic edit proposal attached to an [`EditorialFinding`].
#[derive(Clone, Debug, Eq, JsonSchema, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProposedAction {
    /// Closed action category.
    pub kind: ProposedActionKind,
    /// Inclusive UTF-8 byte offset of the edit range for automated actions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<u32>,
    /// Exclusive UTF-8 byte offset of the edit range for automated actions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<u32>,
    /// Replacement UTF-8 text spliced at `start..end` for automated actions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replacement: Option<String>,
}

impl ProposedAction {
    /// Marks a finding as review-only with no automated replacement.
    #[must_use]
    pub const fn review() -> Self {
        Self {
            kind: ProposedActionKind::Review,
            start: None,
            end: None,
            replacement: None,
        }
    }

    /// Creates a deterministic removal action splicing `start..end` to `replacement`.
    #[must_use]
    pub fn remove(start: u32, end: u32, replacement: impl Into<String>) -> Self {
        Self {
            kind: ProposedActionKind::Remove,
            start: Some(start),
            end: Some(end),
            replacement: Some(replacement.into()),
        }
    }

    /// Creates a deterministic replacement action splicing `start..end` to `replacement`.
    #[must_use]
    pub fn replace(start: u32, end: u32, replacement: impl Into<String>) -> Self {
        Self {
            kind: ProposedActionKind::Replace,
            start: Some(start),
            end: Some(end),
            replacement: Some(replacement.into()),
        }
    }
}

/// Diagnostic finding identified by deterministic editorial rules.
///
/// `rule_id` is the family identifier. Comparison identity is `rule_id`,
/// `evidence`, and `occurrence`. The span locates the phrase and is not part
/// of that identity.
#[derive(Clone, Debug, Eq, JsonSchema, PartialEq, Serialize, Deserialize)]
pub struct EditorialFinding {
    /// Identifier of the violated rule.
    pub rule_id: String,
    /// Exact matched substring in the text.
    pub evidence: String,
    /// Zero-based occurrence of this evidence substring, saturated at `u16::MAX`.
    /// Repeated saturated findings retain their full multiplicity in comparisons.
    pub occurrence: u16,
    /// Human-readable explanation of why this pattern is flagged.
    pub message: String,
    /// Phrase location. Absent when a caller built the finding without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span: Option<FindingSpan>,
    /// Optional proposed action for this finding.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<ProposedAction>,
}

impl EditorialFinding {
    /// Creates a new editorial finding.
    #[must_use]
    pub fn new(
        rule_id: impl Into<String>,
        evidence: impl Into<String>,
        occurrence: u16,
        message: impl Into<String>,
    ) -> Self {
        Self {
            rule_id: rule_id.into(),
            evidence: evidence.into(),
            occurrence,
            message: message.into(),
            span: None,
            action: None,
        }
    }
}

/// Comparative assessment of editorial findings between source and candidate.
#[derive(Clone, Debug, Default, Eq, JsonSchema, PartialEq, Serialize, Deserialize)]
pub struct EditorialComparison {
    /// Findings observed in the source text.
    pub source_findings: Vec<EditorialFinding>,
    /// Findings observed in the candidate replacement.
    pub candidate_findings: Vec<EditorialFinding>,
    /// Findings present in the source that were eliminated in the candidate.
    pub resolved_findings: Vec<EditorialFinding>,
    /// New findings introduced by the candidate that did not exist in the source.
    pub introduced_findings: Vec<EditorialFinding>,
    /// Findings that persisted unchanged between source and candidate.
    pub retained_findings: Vec<EditorialFinding>,
}

impl EditorialComparison {
    /// Computes resolved, introduced, and retained findings from source and candidate.
    #[must_use]
    pub fn compute(
        source_findings: Vec<EditorialFinding>,
        candidate_findings: Vec<EditorialFinding>,
    ) -> Self {
        let mut candidate_remaining = finding_counts(&candidate_findings);
        let mut source_remaining = finding_counts(&source_findings);
        let mut resolved = Vec::new();
        let mut retained = Vec::new();
        for source in &source_findings {
            if consume_finding(&mut candidate_remaining, source) {
                retained.push(source.clone());
            } else {
                resolved.push(source.clone());
            }
        }
        let mut introduced = Vec::new();
        for candidate in &candidate_findings {
            if !consume_finding(&mut source_remaining, candidate) {
                introduced.push(candidate.clone());
            }
        }

        Self {
            source_findings,
            candidate_findings,
            resolved_findings: resolved,
            introduced_findings: introduced,
            retained_findings: retained,
        }
    }

    /// Computes partitions while matching identical `(rule_id, evidence)` findings
    /// by local text context so removing earlier occurrences keeps later locations exact.
    #[must_use]
    pub fn compute_for_texts(
        source_text: &str,
        candidate_text: &str,
        source_findings: Vec<EditorialFinding>,
        candidate_findings: Vec<EditorialFinding>,
    ) -> Self {
        comparison::compute_for_texts(
            source_text,
            candidate_text,
            source_findings,
            candidate_findings,
        )
    }

    /// Returns whether the candidate introduced any new editorial defects.
    #[must_use]
    pub fn has_introduced_defects(&self) -> bool {
        !self.introduced_findings.is_empty()
    }

    /// Returns whether the candidate improved editorial quality by resolving defects
    /// without introducing new ones.
    #[must_use]
    pub fn is_strict_improvement(&self) -> bool {
        !self.resolved_findings.is_empty() && self.introduced_findings.is_empty()
    }
}

fn finding_counts(findings: &[EditorialFinding]) -> BTreeMap<(&str, &str, u16), usize> {
    let mut counts = BTreeMap::new();
    for finding in findings {
        *counts
            .entry((
                finding.rule_id.as_str(),
                finding.evidence.as_str(),
                finding.occurrence,
            ))
            .or_default() += 1;
    }
    counts
}

fn consume_finding<'a>(
    counts: &mut BTreeMap<(&'a str, &'a str, u16), usize>,
    finding: &'a EditorialFinding,
) -> bool {
    let key = (
        finding.rule_id.as_str(),
        finding.evidence.as_str(),
        finding.occurrence,
    );
    if let Some(count) = counts.get_mut(&key)
        && *count > 0
    {
        *count -= 1;
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editorial_finding_round_trips() {
        let finding = EditorialFinding::new(
            "conversational_residue",
            "Certainly!",
            0,
            "Conversational residue opening",
        );
        let serialized = serde_json::to_string(&finding).expect("serialize");
        let deserialized: EditorialFinding =
            serde_json::from_str(&serialized).expect("deserialize");
        assert_eq!(finding, deserialized);
        assert!(deserialized.span.is_none());
    }

    #[test]
    fn finding_span_round_trips_and_old_json_defaults_to_none() {
        let legacy = r#"{"rule_id":"r","evidence":"e","occurrence":0,"message":"m"}"#;
        let restored: EditorialFinding = serde_json::from_str(legacy).expect("legacy finding");
        assert!(restored.span.is_none());

        let mut finding = EditorialFinding::new("r", "e", 0, "m");
        finding.span = Some(FindingSpan {
            start: 4,
            end: 5,
            line: 2,
            column: 3,
        });
        let serialized = serde_json::to_string(&finding).expect("serialize span");
        assert!(serialized.contains("\"start\":4"));
        let deserialized: EditorialFinding =
            serde_json::from_str(&serialized).expect("deserialize span");
        assert_eq!(finding, deserialized);
    }

    #[test]
    fn editorial_comparison_computes_partitions() {
        let f1 = EditorialFinding::new("r1", "e1", 0, "m1");
        let f2 = EditorialFinding::new("r2", "e2", 0, "m2");
        let f3 = EditorialFinding::new("r3", "e3", 0, "m3");

        let source = vec![f1.clone(), f2.clone()];
        let candidate = vec![f2.clone(), f3.clone()];

        let comparison = EditorialComparison::compute(source, candidate);
        assert_eq!(comparison.resolved_findings, vec![f1]);
        assert_eq!(comparison.retained_findings, vec![f2]);
        assert_eq!(comparison.introduced_findings, vec![f3]);
        assert!(comparison.has_introduced_defects());
        assert!(!comparison.is_strict_improvement());
    }

    #[test]
    fn strict_improvement_when_defects_resolved_and_none_introduced() {
        let f1 = EditorialFinding::new("r1", "e1", 0, "m1");
        let source = vec![f1];
        let candidate = Vec::new();

        let comparison = EditorialComparison::compute(source, candidate);
        assert_eq!(comparison.resolved_findings.len(), 1);
        assert_eq!(comparison.introduced_findings, []);
        assert!(!comparison.has_introduced_defects());
        assert!(comparison.is_strict_improvement());
    }
    #[test]
    fn occurrence_identity_and_duplicate_multiplicity_are_preserved() {
        let first = EditorialFinding::new("r", "e", 0, "m");
        let second = EditorialFinding::new("r", "e", 1, "m");
        let saturated = EditorialFinding::new("r", "e", u16::MAX, "m");
        let comparison = EditorialComparison::compute(
            vec![
                first.clone(),
                second.clone(),
                saturated.clone(),
                saturated.clone(),
            ],
            vec![second.clone(), saturated.clone()],
        );
        assert_eq!(
            comparison.retained_findings,
            vec![second, saturated.clone()]
        );
        assert_eq!(comparison.resolved_findings, vec![first, saturated]);
        assert_eq!(comparison.introduced_findings, []);
        assert!(comparison.is_strict_improvement());
    }

    #[test]
    fn compute_for_texts_locates_retained_and_resolved_when_earlier_instance_removed() {
        let source = "First!!! Second!!! Third!!!";
        let candidate = "First. Second!!! Third!!!";
        let make = |text: &str| -> Vec<EditorialFinding> {
            text.match_indices("!!!")
                .enumerate()
                .map(|(occ, (at, _))| {
                    let mut f = EditorialFinding::new(
                        "excessive_exclamation",
                        "!!!",
                        u16::try_from(occ).unwrap_or(u16::MAX),
                        "Excessive exclamation punctuation",
                    );
                    f.span = Some(FindingSpan {
                        start: u32::try_from(at).unwrap_or(u32::MAX),
                        end: u32::try_from(at + 3).unwrap_or(u32::MAX),
                        line: 1,
                        column: u32::try_from(at + 1).unwrap_or(u32::MAX),
                    });
                    f
                })
                .collect()
        };
        let comparison = EditorialComparison::compute_for_texts(
            source,
            candidate,
            make(source),
            make(candidate),
        );
        assert_eq!(comparison.resolved_findings.len(), 1);
        assert_eq!(comparison.resolved_findings[0].span.expect("span").start, 5);
        assert_eq!(comparison.retained_findings.len(), 2);
        assert_eq!(
            comparison.retained_findings[0].span.expect("span").start,
            15
        );
        assert_eq!(
            comparison.retained_findings[1].span.expect("span").start,
            24
        );
        assert_eq!(comparison.introduced_findings, []);
    }
}
