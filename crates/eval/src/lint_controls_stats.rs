//! Statistical aggregation and Poisson upper-bound helpers for offline lint controls.

use std::collections::BTreeMap;

use rewrite_engine::lint::RuleCatalog;
use serde::Serialize;

use super::LINT_CONTROLS_SCHEMA_VERSION;
use super::{MIN_SUFFICIENT_DOCUMENTS, MIN_SUFFICIENT_WORDS};

/// Content-free firing-rate report across verified offline control texts.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct LintControlsReport {
    /// Contract schema version (`1`).
    pub schema_version: u32,
    /// Input mode: `"local_control_manifest"` or `"writing_sample_library"`.
    pub source_kind: &'static str,
    /// Declared manifest or library identifier.
    pub source_id: String,
    /// Total verified documents measured.
    pub documents_total: usize,
    /// Total alphanumeric whitespace-delimited words measured.
    pub total_words: usize,
    /// Total editorial lint findings observed across all verified texts.
    pub total_findings: usize,
    /// Number of rule families that fired at least once.
    pub triggered_families_count: usize,
    /// Total rule families in [`RuleCatalog::ALL`].
    pub total_catalog_rules: usize,
    /// Aggregate rate per 10,000 words rounded to hundredths.
    pub findings_per_10k_words_hundredths: u64,
    /// Human-readable aggregate rate per 10,000 words.
    pub findings_per_10k_words: String,
    /// Exact one-sided 95% Poisson upper confidence bound per 10,000 words (hundredths).
    pub upper_95_per_10k_words_hundredths: u64,
    /// Human-readable one-sided 95% upper bound per 10,000 words.
    pub upper_95_per_10k_words: String,
    /// Whether sample volume meets `>= 100,000` words and `>= 30` documents.
    pub sufficient_evidence: bool,
    /// `"sufficient"` or `"insufficient_evidence"`.
    pub evidence_status: &'static str,
    /// Per-register breakdown sorted by register name.
    pub by_register: Vec<RegisterRateSummary>,
    /// Triggered rule-family breakdown sorted by finding count descending, then `rule_id`.
    pub by_family: Vec<FamilyRateSummary>,
    /// Per-document counts without prose excerpts or matched strings.
    pub documents: Vec<DocumentRateSummary>,
}

/// Content-free firing-rate summary for one prose register.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct RegisterRateSummary {
    /// Register label.
    pub register: String,
    /// Document count in this register.
    pub documents: usize,
    /// Total words in this register.
    pub words: usize,
    /// Total findings in this register.
    pub findings: usize,
    /// Findings per 10,000 words rounded to hundredths.
    pub rate_per_10k_words_hundredths: u64,
    /// Human-readable rate per 10,000 words.
    pub rate_per_10k_words: String,
    /// Exact one-sided 95% Poisson upper bound per 10,000 words (hundredths).
    pub upper_95_per_10k_words_hundredths: u64,
    /// Human-readable one-sided 95% upper bound per 10,000 words.
    pub upper_95_per_10k_words: String,
    /// Whether this register alone meets evidence volume thresholds.
    pub sufficient_evidence: bool,
    /// `"sufficient"` or `"insufficient_evidence"`.
    pub evidence_status: &'static str,
}

/// Content-free firing-rate summary for one triggered rule family.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct FamilyRateSummary {
    /// Stable rule identifier.
    pub rule_id: String,
    /// Total findings triggered across all measured documents.
    pub findings: usize,
    /// Distinct documents where this rule fired at least once.
    pub documents_with_findings: usize,
    /// Findings per 10,000 words rounded to hundredths.
    pub rate_per_10k_words_hundredths: u64,
    /// Human-readable rate per 10,000 words.
    pub rate_per_10k_words: String,
    /// Exact one-sided 95% Poisson upper bound per 10,000 words (hundredths).
    pub upper_95_per_10k_words_hundredths: u64,
    /// Human-readable one-sided 95% upper bound per 10,000 words.
    pub upper_95_per_10k_words: String,
}

/// Content-free count record for one verified document.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct DocumentRateSummary {
    /// Declared sample identifier.
    pub sample_id: String,
    /// Declared register label.
    pub register: String,
    /// Declared BCP 47 language tag.
    pub language: String,
    /// Measured word count.
    pub words: usize,
    /// Total findings produced on the verified slice.
    pub findings: usize,
}

pub(super) struct MeasuredDocument {
    pub(super) sample_id: String,
    pub(super) register: String,
    pub(super) language: String,
    pub(super) words: usize,
    pub(super) findings_by_rule: BTreeMap<String, usize>,
    pub(super) total_findings: usize,
}

pub(super) fn aggregate_measurements(
    source_kind: &'static str,
    source_id: String,
    measured: &[MeasuredDocument],
) -> LintControlsReport {
    let mut total_words = 0_usize;
    let mut total_findings = 0_usize;
    let mut register_acc: BTreeMap<&str, (usize, usize, usize)> = BTreeMap::new();
    let mut family_acc: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    let mut documents = Vec::with_capacity(measured.len());

    for doc in measured {
        total_words = total_words.saturating_add(doc.words);
        total_findings = total_findings.saturating_add(doc.total_findings);

        let reg = register_acc.entry(doc.register.as_str()).or_default();
        reg.0 += 1;
        reg.1 = reg.1.saturating_add(doc.words);
        reg.2 = reg.2.saturating_add(doc.total_findings);

        for (rule_id, count) in &doc.findings_by_rule {
            let fam = family_acc.entry(rule_id.as_str()).or_default();
            fam.0 = fam.0.saturating_add(*count);
            fam.1 += 1;
        }
        documents.push(DocumentRateSummary {
            sample_id: doc.sample_id.clone(),
            register: doc.register.clone(),
            language: doc.language.clone(),
            words: doc.words,
            findings: doc.total_findings,
        });
    }

    let by_register = register_acc
        .into_iter()
        .map(|(register, (docs, words, findings))| {
            let (rate_h, rate_s, upper_h, upper_s) = rate_and_upper(findings, words);
            let sufficient = words >= MIN_SUFFICIENT_WORDS && docs >= MIN_SUFFICIENT_DOCUMENTS;
            RegisterRateSummary {
                register: register.to_owned(),
                documents: docs,
                words,
                findings,
                rate_per_10k_words_hundredths: rate_h,
                rate_per_10k_words: rate_s,
                upper_95_per_10k_words_hundredths: upper_h,
                upper_95_per_10k_words: upper_s,
                sufficient_evidence: sufficient,
                evidence_status: evidence_status(sufficient),
            }
        })
        .collect();

    let mut by_family: Vec<FamilyRateSummary> = family_acc
        .into_iter()
        .map(|(rule_id, (findings, docs_hit))| {
            let (rate_h, rate_s, upper_h, upper_s) = rate_and_upper(findings, total_words);
            FamilyRateSummary {
                rule_id: rule_id.to_owned(),
                findings,
                documents_with_findings: docs_hit,
                rate_per_10k_words_hundredths: rate_h,
                rate_per_10k_words: rate_s,
                upper_95_per_10k_words_hundredths: upper_h,
                upper_95_per_10k_words: upper_s,
            }
        })
        .collect();
    by_family.sort_by(|left, right| {
        right
            .findings
            .cmp(&left.findings)
            .then_with(|| left.rule_id.cmp(&right.rule_id))
    });

    let (agg_rate_h, agg_rate_s, agg_upper_h, agg_upper_s) =
        rate_and_upper(total_findings, total_words);
    let sufficient =
        total_words >= MIN_SUFFICIENT_WORDS && measured.len() >= MIN_SUFFICIENT_DOCUMENTS;

    LintControlsReport {
        schema_version: LINT_CONTROLS_SCHEMA_VERSION,
        source_kind,
        source_id,
        documents_total: measured.len(),
        total_words,
        total_findings,
        triggered_families_count: by_family.len(),
        total_catalog_rules: RuleCatalog::ALL.len(),
        findings_per_10k_words_hundredths: agg_rate_h,
        findings_per_10k_words: agg_rate_s,
        upper_95_per_10k_words_hundredths: agg_upper_h,
        upper_95_per_10k_words: agg_upper_s,
        sufficient_evidence: sufficient,
        evidence_status: evidence_status(sufficient),
        by_register,
        by_family,
        documents,
    }
}

const fn evidence_status(sufficient: bool) -> &'static str {
    if sufficient {
        "sufficient"
    } else {
        "insufficient_evidence"
    }
}

#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "count-to-rate conversion rounds non-negative rates into hundredths"
)]
fn rate_and_upper(findings: usize, words: usize) -> (u64, String, u64, String) {
    if words == 0 {
        return (0, "0.00".to_owned(), 0, "0.00".to_owned());
    }
    let rate = (findings as f64 / words as f64) * 10_000.0;
    let upper_count = poisson_95_upper_bound(findings);
    let upper_rate = (upper_count / words as f64) * 10_000.0;
    let rate_h = (rate * 100.0).round().clamp(0.0, u64::MAX as f64) as u64;
    let upper_h = (upper_rate * 100.0).round().clamp(0.0, u64::MAX as f64) as u64;
    (
        rate_h,
        format!("{}.{:02}", rate_h / 100, rate_h % 100),
        upper_h,
        format!("{}.{:02}", upper_h / 100, upper_h % 100),
    )
}

#[expect(
    clippy::cast_precision_loss,
    reason = "exact one-sided 95% Poisson upper confidence bound uses float CDF"
)]
fn poisson_95_upper_bound(events: usize) -> f64 {
    if events == 0 {
        return -0.05_f64.ln();
    }
    let mut low = events as f64;
    let mut high = (events as f64) + 5.0 * (events as f64).sqrt() + 20.0;
    for _ in 0..80 {
        let mid = f64::midpoint(low, high);
        if poisson_cdf(events, mid) > 0.05 {
            low = mid;
        } else {
            high = mid;
        }
    }
    high
}

#[expect(
    clippy::cast_precision_loss,
    reason = "Poisson CDF summation uses bounded float arithmetic"
)]
fn poisson_cdf(events: usize, lambda: f64) -> f64 {
    let mut sum = 0.0_f64;
    let mut log_fact = 0.0_f64;
    let log_lambda = lambda.ln();
    for idx in 0..=events {
        if idx > 1 {
            log_fact += (idx as f64).ln();
        }
        let log_term = -lambda + (idx as f64) * log_lambda - log_fact;
        sum += log_term.exp();
    }
    sum
}
