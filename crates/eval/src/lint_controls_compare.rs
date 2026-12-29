//! Predeclared rate-ceiling evaluation and baseline comparison for lint controls.

use std::collections::{BTreeMap, BTreeSet};

use rewrite_engine::lint::RuleCatalog;
use serde::{Deserialize, Serialize};

use super::math::format_hundredths;
use super::{
    FamilyRateSummary, LINT_CONTROLS_SCHEMA_VERSION, LintControlError, LintControlsReport,
};

/// Maximum serialized byte size of a saved [`LintControlsReport`] loaded for comparison.
pub const MAX_LINT_CONTROLS_REPORT_BYTES: usize = 8 * 1024 * 1024;

/// Per-family decision against a predeclared per-10,000-word rate ceiling.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct LintControlCeilingDecision {
    /// Stable rule family identifier.
    pub rule_id: String,
    /// Observed findings in the measured corpus.
    pub findings: usize,
    /// Observed firing rate per 10,000 words rounded to hundredths.
    pub observed_rate_per_10k_words_hundredths: u64,
    /// Human-readable observed firing rate per 10,000 words.
    pub observed_rate_per_10k_words: String,
    /// Exact one-sided 95% Poisson upper bound per 10,000 words (hundredths).
    pub upper_95_per_10k_words_hundredths: u64,
    /// Human-readable one-sided 95% Poisson upper bound per 10,000 words.
    pub upper_95_per_10k_words: String,
    /// `"exceeded_observed_rate"`, `"upper_bound_exceeds_ceiling"`, or `"within_ceiling"`.
    pub disposition: String,
}

/// Content-free evaluation of a [`LintControlsReport`] against a predeclared rate ceiling.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct LintControlCeilingReport {
    /// Contract schema version (`1`).
    pub schema_version: u32,
    /// Source identifier copied from the measured report.
    pub source_id: String,
    /// Predeclared maximum permitted rate per 10,000 words (hundredths).
    pub max_rate_per_10k_words_hundredths: u64,
    /// Human-readable maximum permitted rate per 10,000 words.
    pub max_rate_per_10k_words: String,
    /// Total rule families evaluated against the ceiling.
    pub families_checked: usize,
    /// Whether the underlying corpus meets volume and independence thresholds.
    pub sufficient_evidence: bool,
    /// `"sufficient"` or `"insufficient_evidence"`.
    pub evidence_status: String,
    /// True when zero families exceed the observed per-10,000-word ceiling.
    pub passed: bool,
    /// True when evidence is sufficient and every family's 95% upper bound stays within the ceiling.
    pub strict_upper_bound_passed: bool,
    /// Rule families whose observed rate exceeded the predeclared ceiling.
    pub exceeded_families: Vec<LintControlCeilingDecision>,
    /// Rule families whose observed rate is within the ceiling but whose 95% upper bound exceeds it.
    pub upper_bound_exceeded_count: usize,
}

/// Content-free delta for one rule family between a saved baseline report and a current report.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct LintControlFamilyDelta {
    /// Stable rule family identifier.
    pub rule_id: String,
    /// Baseline finding count.
    pub baseline_findings: usize,
    /// Current finding count.
    pub current_findings: usize,
    /// Baseline firing rate per 10,000 words (hundredths).
    pub baseline_rate_per_10k_words_hundredths: u64,
    /// Current firing rate per 10,000 words (hundredths).
    pub current_rate_per_10k_words_hundredths: u64,
    /// Human-readable baseline rate per 10,000 words.
    pub baseline_rate_per_10k_words: String,
    /// Human-readable current rate per 10,000 words.
    pub current_rate_per_10k_words: String,
    /// Baseline document firing share in hundredths of a percent.
    pub baseline_document_share_hundredths_pct: u64,
    /// Current document firing share in hundredths of a percent.
    pub current_document_share_hundredths_pct: u64,
    /// Human-readable baseline document firing share.
    pub baseline_document_share_pct: String,
    /// Human-readable current document firing share.
    pub current_document_share_pct: String,
}

/// Content-free regression comparison between a saved baseline and a current control report.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct LintControlComparisonReport {
    /// Contract schema version (`1`).
    pub schema_version: u32,
    /// Saved baseline source identifier.
    pub baseline_source_id: String,
    /// Current report source identifier.
    pub current_source_id: String,
    /// Whether both reports measured the same source identity, document count, clusters, and words.
    pub comparable_corpus: bool,
    /// Baseline total findings across all families.
    pub baseline_total_findings: usize,
    /// Current total findings across all families.
    pub current_total_findings: usize,
    /// True when the corpora are comparable and zero rule families regressed.
    pub passed: bool,
    /// Rule families whose firing count, rate, or document firing share increased.
    pub regressed_families: Vec<LintControlFamilyDelta>,
    /// Rule families whose firing count, rate, or document firing share decreased.
    pub improved_families: Vec<LintControlFamilyDelta>,
    /// Rule families with identical counts, rates, and document shares.
    pub unchanged_families_count: usize,
}

/// Combined CLI output when ceiling evaluation or baseline comparison is requested.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct LintControlsEvaluationEnvelope {
    /// Measured content-free firing-rate report.
    pub report: LintControlsReport,
    /// Optional evaluation against `--max-rate-per-10k`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ceiling_evaluation: Option<LintControlCeilingReport>,
    /// Optional regression comparison against `--compare-lint-controls`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baseline_comparison: Option<LintControlComparisonReport>,
    /// True when every requested check passed.
    pub passed: bool,
}

/// Parses a previously saved content-free [`LintControlsReport`] from JSON text.
///
/// # Errors
///
/// Returns [`LintControlError`] if the JSON exceeds [`MAX_LINT_CONTROLS_REPORT_BYTES`],
/// cannot be decoded, or declares an unsupported schema version.
pub fn parse_lint_controls_report(input: &str) -> Result<LintControlsReport, LintControlError> {
    if input.len() > MAX_LINT_CONTROLS_REPORT_BYTES {
        return Err(LintControlError::ManifestTooLarge {
            limit: MAX_LINT_CONTROLS_REPORT_BYTES,
        });
    }
    let report: LintControlsReport = serde_json::from_str(input)?;
    if report.schema_version != LINT_CONTROLS_SCHEMA_VERSION {
        return Err(LintControlError::UnsupportedSchemaVersion(
            report.schema_version,
        ));
    }
    Ok(report)
}

/// Parses a non-negative decimal per-10,000-word rate ceiling (at most 2 decimal places)
/// into integer hundredths.
///
/// # Errors
///
/// Returns [`LintControlError::InvalidField`] when the string is empty, negative,
/// non-numeric, overflows, or specifies more than two fractional digits.
pub fn parse_rate_per_10k_hundredths(raw: &str) -> Result<u64, LintControlError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(LintControlError::InvalidField("max_rate_per_10k"));
    }
    let mut parts = trimmed.split('.');
    let whole_str = parts
        .next()
        .ok_or(LintControlError::InvalidField("max_rate_per_10k"))?;
    let frac_str = parts.next();
    if parts.next().is_some()
        || whole_str.is_empty()
        || !whole_str.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(LintControlError::InvalidField("max_rate_per_10k"));
    }
    let whole: u64 = whole_str
        .parse()
        .map_err(|_| LintControlError::InvalidField("max_rate_per_10k"))?;
    let frac: u64 = match frac_str {
        None => 0,
        Some(digits)
            if !digits.is_empty()
                && digits.len() <= 2
                && digits.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            let parsed: u64 = digits
                .parse()
                .map_err(|_| LintControlError::InvalidField("max_rate_per_10k"))?;
            if digits.len() == 1 {
                parsed * 10
            } else {
                parsed
            }
        }
        Some(_) => return Err(LintControlError::InvalidField("max_rate_per_10k")),
    };
    whole
        .checked_mul(100)
        .and_then(|scaled| scaled.checked_add(frac))
        .ok_or(LintControlError::InvalidField("max_rate_per_10k"))
}

/// Evaluates every rule family in a report against a predeclared per-10,000-word rate ceiling.
#[must_use]
pub fn evaluate_lint_control_ceiling(
    report: &LintControlsReport,
    max_rate_per_10k_words_hundredths: u64,
) -> LintControlCeilingReport {
    let families = effective_families(report);
    let mut exceeded_families = Vec::new();
    let mut upper_bound_exceeded_count = 0_usize;

    for family in families {
        if family.rate_per_10k_words_hundredths > max_rate_per_10k_words_hundredths {
            exceeded_families.push(LintControlCeilingDecision {
                rule_id: family.rule_id.clone(),
                findings: family.findings,
                observed_rate_per_10k_words_hundredths: family.rate_per_10k_words_hundredths,
                observed_rate_per_10k_words: family.rate_per_10k_words.clone(),
                upper_95_per_10k_words_hundredths: family.upper_95_per_10k_words_hundredths,
                upper_95_per_10k_words: family.upper_95_per_10k_words.clone(),
                disposition: "exceeded_observed_rate".to_owned(),
            });
        } else if family.upper_95_per_10k_words_hundredths > max_rate_per_10k_words_hundredths {
            upper_bound_exceeded_count += 1;
        }
    }

    let passed = exceeded_families.is_empty();
    let strict_upper_bound_passed =
        report.sufficient_evidence && passed && upper_bound_exceeded_count == 0;

    LintControlCeilingReport {
        schema_version: LINT_CONTROLS_SCHEMA_VERSION,
        source_id: report.source_id.clone(),
        max_rate_per_10k_words_hundredths,
        max_rate_per_10k_words: format_hundredths(max_rate_per_10k_words_hundredths),
        families_checked: families.len(),
        sufficient_evidence: report.sufficient_evidence,
        evidence_status: report.evidence_status.clone(),
        passed,
        strict_upper_bound_passed,
        exceeded_families,
        upper_bound_exceeded_count,
    }
}

/// Compares a current hash-only report against a saved baseline report for per-family regressions.
#[must_use]
pub fn compare_lint_control_reports(
    baseline: &LintControlsReport,
    current: &LintControlsReport,
) -> LintControlComparisonReport {
    let comparable_corpus = baseline.source_id == current.source_id
        && baseline.documents_total == current.documents_total
        && baseline.distinct_clusters == current.distinct_clusters
        && baseline.total_words == current.total_words;

    let base_map = index_families(baseline);
    let curr_map = index_families(current);
    let mut rule_ids: BTreeSet<&str> = RuleCatalog::ALL.iter().map(|rule| rule.id()).collect();
    rule_ids.extend(base_map.keys().copied());
    rule_ids.extend(curr_map.keys().copied());

    let mut regressed_families = Vec::new();
    let mut improved_families = Vec::new();
    let mut unchanged_families_count = 0_usize;

    for rule_id in rule_ids {
        let base_snap = FamilySnapshot::from_summary(base_map.get(rule_id).copied());
        let curr_snap = FamilySnapshot::from_summary(curr_map.get(rule_id).copied());

        let regressed = curr_snap.findings > base_snap.findings
            || curr_snap.rate_hundredths > base_snap.rate_hundredths
            || curr_snap.share_hundredths > base_snap.share_hundredths;
        let improved = curr_snap.findings < base_snap.findings
            || curr_snap.rate_hundredths < base_snap.rate_hundredths
            || curr_snap.share_hundredths < base_snap.share_hundredths;
        let delta = LintControlFamilyDelta {
            rule_id: rule_id.to_owned(),
            baseline_findings: base_snap.findings,
            current_findings: curr_snap.findings,
            baseline_rate_per_10k_words_hundredths: base_snap.rate_hundredths,
            current_rate_per_10k_words_hundredths: curr_snap.rate_hundredths,
            baseline_rate_per_10k_words: base_snap.rate_text,
            current_rate_per_10k_words: curr_snap.rate_text,
            baseline_document_share_hundredths_pct: base_snap.share_hundredths,
            current_document_share_hundredths_pct: curr_snap.share_hundredths,
            baseline_document_share_pct: base_snap.share_text,
            current_document_share_pct: curr_snap.share_text,
        };
        if regressed {
            regressed_families.push(delta);
        } else if improved {
            improved_families.push(delta);
        } else {
            unchanged_families_count += 1;
        }
    }

    let passed = comparable_corpus && regressed_families.is_empty();
    LintControlComparisonReport {
        schema_version: LINT_CONTROLS_SCHEMA_VERSION,
        baseline_source_id: baseline.source_id.clone(),
        current_source_id: current.source_id.clone(),
        comparable_corpus,
        baseline_total_findings: baseline.total_findings,
        current_total_findings: current.total_findings,
        passed,
        regressed_families,
        improved_families,
        unchanged_families_count,
    }
}

struct FamilySnapshot {
    findings: usize,
    rate_hundredths: u64,
    rate_text: String,
    share_hundredths: u64,
    share_text: String,
}

impl FamilySnapshot {
    fn from_summary(summary: Option<&FamilyRateSummary>) -> Self {
        match summary {
            Some(item) => Self {
                findings: item.findings,
                rate_hundredths: item.rate_per_10k_words_hundredths,
                rate_text: item.rate_per_10k_words.clone(),
                share_hundredths: item.document_firing_share_hundredths_pct,
                share_text: item.document_firing_share_pct.clone(),
            },
            None => Self {
                findings: 0,
                rate_hundredths: 0,
                rate_text: "0.00".to_owned(),
                share_hundredths: 0,
                share_text: "0.00%".to_owned(),
            },
        }
    }
}

fn effective_families(report: &LintControlsReport) -> &[FamilyRateSummary] {
    if report.all_families.is_empty() {
        &report.by_family
    } else {
        &report.all_families
    }
}

fn index_families(report: &LintControlsReport) -> BTreeMap<&str, &FamilyRateSummary> {
    effective_families(report)
        .iter()
        .map(|summary| (summary.rule_id.as_str(), summary))
        .collect()
}
