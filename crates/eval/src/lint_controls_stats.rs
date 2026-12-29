//! Statistical aggregation for offline SHA-256 lint control firing-rate reports.

use std::collections::{BTreeMap, BTreeSet};

use rewrite_engine::lint::RuleCatalog;
use serde::{Deserialize, Serialize};

use super::math::{compute_document_share_metrics, compute_rate_metrics};
use super::{LINT_CONTROLS_SCHEMA_VERSION, MIN_SUFFICIENT_DOCUMENTS, MIN_SUFFICIENT_WORDS};

/// Content-free firing-rate report across verified offline control texts.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct LintControlsReport {
    /// Contract schema version (`1`).
    pub schema_version: u32,
    /// Input mode: `"local_control_manifest"` or `"writing_sample_library"`.
    pub source_kind: String,
    /// Declared manifest or library identifier.
    pub source_id: String,
    /// Total verified documents measured.
    pub documents_total: usize,
    /// Distinct independence clusters (`cluster_id`, defaulting to `sample_id`).
    #[serde(default)]
    pub distinct_clusters: usize,
    /// Distinct documents that triggered at least one editorial finding.
    #[serde(default)]
    pub documents_with_any_finding: usize,
    /// Total alphanumeric whitespace-delimited words measured.
    pub total_words: usize,
    /// Total editorial lint findings observed across all verified texts.
    pub total_findings: usize,
    /// Number of rule families that fired at least once.
    pub triggered_families_count: usize,
    /// Total rule families in [`RuleCatalog::ALL`].
    pub total_catalog_rules: usize,
    /// Aggregate rate per 1,000 words rounded to hundredths.
    #[serde(default)]
    pub findings_per_1k_words_hundredths: u64,
    /// Human-readable aggregate rate per 1,000 words.
    #[serde(default)]
    pub findings_per_1k_words: String,
    /// Aggregate rate per 10,000 words rounded to hundredths.
    pub findings_per_10k_words_hundredths: u64,
    /// Human-readable aggregate rate per 10,000 words.
    pub findings_per_10k_words: String,
    /// Exact one-sided 95% Poisson lower confidence bound per 10,000 words (hundredths).
    #[serde(default)]
    pub lower_95_per_10k_words_hundredths: u64,
    /// Human-readable one-sided 95% lower bound per 10,000 words.
    #[serde(default)]
    pub lower_95_per_10k_words: String,
    /// Exact one-sided 95% Poisson upper confidence bound per 10,000 words (hundredths).
    pub upper_95_per_10k_words_hundredths: u64,
    /// Human-readable one-sided 95% upper bound per 10,000 words.
    pub upper_95_per_10k_words: String,
    /// Share of documents with at least one finding in hundredths of a percent.
    #[serde(default)]
    pub document_firing_share_hundredths_pct: u64,
    /// Human-readable share of documents with at least one finding.
    #[serde(default)]
    pub document_firing_share_pct: String,
    /// Wilson 95% lower bound for document firing share.
    #[serde(default)]
    pub document_share_wilson_low_pct: String,
    /// Wilson 95% upper bound for document firing share.
    #[serde(default)]
    pub document_share_wilson_high_pct: String,
    /// Exact one-sided 95% Clopper-Pearson binomial upper bound in hundredths of a percent.
    #[serde(default)]
    pub document_share_exact_upper_95_hundredths_pct: u64,
    /// Human-readable exact one-sided 95% binomial upper bound for document firing share.
    #[serde(default)]
    pub document_share_exact_upper_95_pct: String,
    /// Whether sample volume meets `>= 100,000` words and `>= 30` distinct clusters.
    pub sufficient_evidence: bool,
    /// `"sufficient"` or `"insufficient_evidence"`.
    pub evidence_status: String,
    /// Per-register breakdown sorted by register name.
    pub by_register: Vec<RegisterRateSummary>,
    /// Per-era breakdown sorted by period label.
    #[serde(default)]
    pub by_period: Vec<StratumRateSummary>,
    /// Per-language breakdown sorted by BCP 47 tag.
    #[serde(default)]
    pub by_language: Vec<StratumRateSummary>,
    /// Per-document-length-band breakdown sorted by band key.
    #[serde(default)]
    pub by_length_band: Vec<StratumRateSummary>,
    /// Triggered rule-family breakdown sorted by finding count descending, then `rule_id`.
    pub by_family: Vec<FamilyRateSummary>,
    /// Complete rule-family breakdown across all 47 [`RuleCatalog::ALL`] families.
    #[serde(default)]
    pub all_families: Vec<FamilyRateSummary>,
    /// Per-document counts without prose excerpts or matched strings.
    pub documents: Vec<DocumentRateSummary>,
}

/// Content-free firing-rate summary for one prose register.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RegisterRateSummary {
    /// Register label.
    pub register: String,
    /// Document count in this register.
    pub documents: usize,
    /// Distinct independence clusters in this register.
    #[serde(default)]
    pub distinct_clusters: usize,
    /// Documents with at least one finding in this register.
    #[serde(default)]
    pub documents_with_findings: usize,
    /// Total words in this register.
    pub words: usize,
    /// Total findings in this register.
    pub findings: usize,
    /// Findings per 1,000 words rounded to hundredths.
    #[serde(default)]
    pub rate_per_1k_words_hundredths: u64,
    /// Human-readable rate per 1,000 words.
    #[serde(default)]
    pub rate_per_1k_words: String,
    /// Findings per 10,000 words rounded to hundredths.
    pub rate_per_10k_words_hundredths: u64,
    /// Human-readable rate per 10,000 words.
    pub rate_per_10k_words: String,
    /// Exact one-sided 95% Poisson lower bound per 10,000 words (hundredths).
    #[serde(default)]
    pub lower_95_per_10k_words_hundredths: u64,
    /// Human-readable one-sided 95% lower bound per 10,000 words.
    #[serde(default)]
    pub lower_95_per_10k_words: String,
    /// Exact one-sided 95% Poisson upper bound per 10,000 words (hundredths).
    pub upper_95_per_10k_words_hundredths: u64,
    /// Human-readable one-sided 95% upper bound per 10,000 words.
    pub upper_95_per_10k_words: String,
    /// Document firing share in hundredths of a percent.
    #[serde(default)]
    pub document_firing_share_hundredths_pct: u64,
    /// Human-readable document firing share.
    #[serde(default)]
    pub document_firing_share_pct: String,
    /// Wilson 95% lower bound for document firing share.
    #[serde(default)]
    pub document_share_wilson_low_pct: String,
    /// Wilson 95% upper bound for document firing share.
    #[serde(default)]
    pub document_share_wilson_high_pct: String,
    /// Exact one-sided 95% binomial upper bound in hundredths of a percent.
    #[serde(default)]
    pub document_share_exact_upper_95_hundredths_pct: u64,
    /// Human-readable exact one-sided 95% binomial upper bound.
    #[serde(default)]
    pub document_share_exact_upper_95_pct: String,
    /// Whether this register alone meets volume and cluster independence thresholds.
    pub sufficient_evidence: bool,
    /// `"sufficient"` or `"insufficient_evidence"`.
    pub evidence_status: String,
    /// Triggered rule-family breakdown inside this register.
    #[serde(default)]
    pub by_family: Vec<FamilyRateSummary>,
}

/// Content-free firing-rate summary for one era, language, or length-band stratum.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct StratumRateSummary {
    /// Stratum value label (for example, `"1990s"`, `"en"`, or `"under_250_words"`).
    pub stratum: String,
    /// Document count in this stratum.
    pub documents: usize,
    /// Distinct independence clusters in this stratum.
    pub distinct_clusters: usize,
    /// Documents with at least one finding in this stratum.
    pub documents_with_findings: usize,
    /// Total words in this stratum.
    pub words: usize,
    /// Total findings in this stratum.
    pub findings: usize,
    /// Findings per 1,000 words rounded to hundredths.
    pub rate_per_1k_words_hundredths: u64,
    /// Human-readable rate per 1,000 words.
    pub rate_per_1k_words: String,
    /// Findings per 10,000 words rounded to hundredths.
    pub rate_per_10k_words_hundredths: u64,
    /// Human-readable rate per 10,000 words.
    pub rate_per_10k_words: String,
    /// Exact one-sided 95% Poisson lower bound per 10,000 words (hundredths).
    pub lower_95_per_10k_words_hundredths: u64,
    /// Human-readable one-sided 95% lower bound per 10,000 words.
    pub lower_95_per_10k_words: String,
    /// Exact one-sided 95% Poisson upper bound per 10,000 words (hundredths).
    pub upper_95_per_10k_words_hundredths: u64,
    /// Human-readable one-sided 95% upper bound per 10,000 words.
    pub upper_95_per_10k_words: String,
    /// Document firing share in hundredths of a percent.
    pub document_firing_share_hundredths_pct: u64,
    /// Human-readable document firing share.
    pub document_firing_share_pct: String,
    /// Wilson 95% lower bound for document firing share.
    pub document_share_wilson_low_pct: String,
    /// Wilson 95% upper bound for document firing share.
    pub document_share_wilson_high_pct: String,
    /// Exact one-sided 95% binomial upper bound in hundredths of a percent.
    pub document_share_exact_upper_95_hundredths_pct: u64,
    /// Human-readable exact one-sided 95% binomial upper bound.
    pub document_share_exact_upper_95_pct: String,
    /// Whether this stratum meets evidence volume and cluster independence thresholds.
    pub sufficient_evidence: bool,
    /// `"sufficient"` or `"insufficient_evidence"`.
    pub evidence_status: String,
    /// Triggered rule-family breakdown inside this stratum.
    #[serde(default)]
    pub by_family: Vec<FamilyRateSummary>,
}

/// Content-free firing-rate summary for one rule family.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct FamilyRateSummary {
    /// Stable rule identifier.
    pub rule_id: String,
    /// Total findings triggered across all measured documents.
    pub findings: usize,
    /// Distinct documents where this rule fired at least once.
    pub documents_with_findings: usize,
    /// Total documents in the denominator for document firing share.
    #[serde(default)]
    pub documents_total: usize,
    /// Findings per 1,000 words rounded to hundredths.
    #[serde(default)]
    pub rate_per_1k_words_hundredths: u64,
    /// Human-readable rate per 1,000 words.
    #[serde(default)]
    pub rate_per_1k_words: String,
    /// Findings per 10,000 words rounded to hundredths.
    pub rate_per_10k_words_hundredths: u64,
    /// Human-readable rate per 10,000 words.
    pub rate_per_10k_words: String,
    /// Exact one-sided 95% Poisson lower bound per 10,000 words (hundredths).
    #[serde(default)]
    pub lower_95_per_10k_words_hundredths: u64,
    /// Human-readable one-sided 95% lower bound per 10,000 words.
    #[serde(default)]
    pub lower_95_per_10k_words: String,
    /// Exact one-sided 95% Poisson upper bound per 10,000 words (hundredths).
    pub upper_95_per_10k_words_hundredths: u64,
    /// Human-readable one-sided 95% upper bound per 10,000 words.
    pub upper_95_per_10k_words: String,
    /// Document firing share in hundredths of a percent.
    #[serde(default)]
    pub document_firing_share_hundredths_pct: u64,
    /// Human-readable document firing share.
    #[serde(default)]
    pub document_firing_share_pct: String,
    /// Wilson 95% lower bound for document firing share.
    #[serde(default)]
    pub document_share_wilson_low_pct: String,
    /// Wilson 95% upper bound for document firing share.
    #[serde(default)]
    pub document_share_wilson_high_pct: String,
    /// Exact one-sided 95% binomial upper bound in hundredths of a percent.
    #[serde(default)]
    pub document_share_exact_upper_95_hundredths_pct: u64,
    /// Human-readable exact one-sided 95% binomial upper bound.
    #[serde(default)]
    pub document_share_exact_upper_95_pct: String,
}

/// Content-free count record for one verified document.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct DocumentRateSummary {
    /// Declared sample identifier.
    pub sample_id: String,
    /// Independence cluster identifier (`cluster_id` or fallback `sample_id`).
    #[serde(default)]
    pub cluster_id: String,
    /// Declared register label.
    pub register: String,
    /// Declared or derived publication era/period label.
    #[serde(default)]
    pub period: String,
    /// Declared BCP 47 language tag.
    pub language: String,
    /// Document length band (`"under_250_words"`, `"250_to_999_words"`, or `"1000_plus_words"`).
    #[serde(default)]
    pub length_band: String,
    /// Measured word count.
    pub words: usize,
    /// Total findings produced on the verified slice.
    pub findings: usize,
}

pub(super) struct MeasuredDocument {
    pub(super) sample_id: String,
    pub(super) cluster_id: String,
    pub(super) register: String,
    pub(super) period: String,
    pub(super) language: String,
    pub(super) words: usize,
    pub(super) findings_by_rule: BTreeMap<String, usize>,
    pub(super) total_findings: usize,
}

#[derive(Default)]
struct StratumAccumulator<'a> {
    docs: usize,
    docs_hit: usize,
    words: usize,
    findings: usize,
    clusters: BTreeSet<&'a str>,
    families: BTreeMap<&'a str, (usize, usize)>,
}

impl<'a> StratumAccumulator<'a> {
    fn record(&mut self, doc: &'a MeasuredDocument) {
        self.docs += 1;
        if doc.total_findings > 0 {
            self.docs_hit += 1;
        }
        self.words = self.words.saturating_add(doc.words);
        self.findings = self.findings.saturating_add(doc.total_findings);
        self.clusters.insert(doc.cluster_id.as_str());
        for (rule_id, count) in &doc.findings_by_rule {
            let entry = self.families.entry(rule_id.as_str()).or_default();
            entry.0 = entry.0.saturating_add(*count);
            entry.1 += 1;
        }
    }

    fn into_stratum_summary(self, label: &str) -> StratumRateSummary {
        let rates = compute_rate_metrics(self.findings, self.words);
        let share = compute_document_share_metrics(self.docs_hit, self.docs);
        let distinct_clusters = self.clusters.len();
        let sufficient =
            self.words >= MIN_SUFFICIENT_WORDS && distinct_clusters >= MIN_SUFFICIENT_DOCUMENTS;
        let by_family = build_triggered_families(&self.families, self.words, self.docs);

        StratumRateSummary {
            stratum: label.to_owned(),
            documents: self.docs,
            distinct_clusters,
            documents_with_findings: self.docs_hit,
            words: self.words,
            findings: self.findings,
            rate_per_1k_words_hundredths: rates.per_1k_hundredths,
            rate_per_1k_words: rates.per_1k,
            rate_per_10k_words_hundredths: rates.per_10k_hundredths,
            rate_per_10k_words: rates.per_10k,
            lower_95_per_10k_words_hundredths: rates.lower_95_per_10k_hundredths,
            lower_95_per_10k_words: rates.lower_95_per_10k,
            upper_95_per_10k_words_hundredths: rates.upper_95_per_10k_hundredths,
            upper_95_per_10k_words: rates.upper_95_per_10k,
            document_firing_share_hundredths_pct: share.share_hundredths,
            document_firing_share_pct: share.share_text,
            document_share_wilson_low_pct: share.wilson_low,
            document_share_wilson_high_pct: share.wilson_high,
            document_share_exact_upper_95_hundredths_pct: share.exact_upper_95_hundredths,
            document_share_exact_upper_95_pct: share.exact_upper_95_text,
            sufficient_evidence: sufficient,
            evidence_status: evidence_status(sufficient).to_owned(),
            by_family,
        }
    }

    fn into_register_summary(self, register: &str) -> RegisterRateSummary {
        let summary = self.into_stratum_summary(register);
        RegisterRateSummary {
            register: summary.stratum,
            documents: summary.documents,
            distinct_clusters: summary.distinct_clusters,
            documents_with_findings: summary.documents_with_findings,
            words: summary.words,
            findings: summary.findings,
            rate_per_1k_words_hundredths: summary.rate_per_1k_words_hundredths,
            rate_per_1k_words: summary.rate_per_1k_words,
            rate_per_10k_words_hundredths: summary.rate_per_10k_words_hundredths,
            rate_per_10k_words: summary.rate_per_10k_words,
            lower_95_per_10k_words_hundredths: summary.lower_95_per_10k_words_hundredths,
            lower_95_per_10k_words: summary.lower_95_per_10k_words,
            upper_95_per_10k_words_hundredths: summary.upper_95_per_10k_words_hundredths,
            upper_95_per_10k_words: summary.upper_95_per_10k_words,
            document_firing_share_hundredths_pct: summary.document_firing_share_hundredths_pct,
            document_firing_share_pct: summary.document_firing_share_pct,
            document_share_wilson_low_pct: summary.document_share_wilson_low_pct,
            document_share_wilson_high_pct: summary.document_share_wilson_high_pct,
            document_share_exact_upper_95_hundredths_pct: summary
                .document_share_exact_upper_95_hundredths_pct,
            document_share_exact_upper_95_pct: summary.document_share_exact_upper_95_pct,
            sufficient_evidence: summary.sufficient_evidence,
            evidence_status: summary.evidence_status,
            by_family: summary.by_family,
        }
    }
}

pub(super) fn aggregate_measurements(
    source_kind: &'static str,
    source_id: String,
    measured: &[MeasuredDocument],
) -> LintControlsReport {
    let mut total_acc = StratumAccumulator::default();
    let mut register_acc: BTreeMap<&str, StratumAccumulator<'_>> = BTreeMap::new();
    let mut period_acc: BTreeMap<&str, StratumAccumulator<'_>> = BTreeMap::new();
    let mut language_acc: BTreeMap<&str, StratumAccumulator<'_>> = BTreeMap::new();
    let mut length_acc: BTreeMap<&str, StratumAccumulator<'_>> = BTreeMap::new();
    let mut documents = Vec::with_capacity(measured.len());

    for doc in measured {
        let band = length_band_for_words(doc.words);
        total_acc.record(doc);
        register_acc
            .entry(doc.register.as_str())
            .or_default()
            .record(doc);
        period_acc
            .entry(doc.period.as_str())
            .or_default()
            .record(doc);
        language_acc
            .entry(doc.language.as_str())
            .or_default()
            .record(doc);
        length_acc.entry(band).or_default().record(doc);

        documents.push(DocumentRateSummary {
            sample_id: doc.sample_id.clone(),
            cluster_id: doc.cluster_id.clone(),
            register: doc.register.clone(),
            period: doc.period.clone(),
            language: doc.language.clone(),
            length_band: band.to_owned(),
            words: doc.words,
            findings: doc.total_findings,
        });
    }

    let by_register = register_acc
        .into_iter()
        .map(|(register, acc)| acc.into_register_summary(register))
        .collect();
    let by_period = period_acc
        .into_iter()
        .map(|(period, acc)| acc.into_stratum_summary(period))
        .collect();
    let by_language = language_acc
        .into_iter()
        .map(|(lang, acc)| acc.into_stratum_summary(lang))
        .collect();
    let by_length_band = length_acc
        .into_iter()
        .map(|(band, acc)| acc.into_stratum_summary(band))
        .collect();

    let by_family = build_triggered_families(&total_acc.families, total_acc.words, total_acc.docs);
    let all_families =
        build_all_catalog_families(&total_acc.families, total_acc.words, total_acc.docs);
    let rates = compute_rate_metrics(total_acc.findings, total_acc.words);
    let share = compute_document_share_metrics(total_acc.docs_hit, total_acc.docs);
    let distinct_clusters = total_acc.clusters.len();
    let sufficient =
        total_acc.words >= MIN_SUFFICIENT_WORDS && distinct_clusters >= MIN_SUFFICIENT_DOCUMENTS;

    LintControlsReport {
        schema_version: LINT_CONTROLS_SCHEMA_VERSION,
        source_kind: source_kind.to_owned(),
        source_id,
        documents_total: total_acc.docs,
        distinct_clusters,
        documents_with_any_finding: total_acc.docs_hit,
        total_words: total_acc.words,
        total_findings: total_acc.findings,
        triggered_families_count: by_family.len(),
        total_catalog_rules: RuleCatalog::ALL.len(),
        findings_per_1k_words_hundredths: rates.per_1k_hundredths,
        findings_per_1k_words: rates.per_1k,
        findings_per_10k_words_hundredths: rates.per_10k_hundredths,
        findings_per_10k_words: rates.per_10k,
        lower_95_per_10k_words_hundredths: rates.lower_95_per_10k_hundredths,
        lower_95_per_10k_words: rates.lower_95_per_10k,
        upper_95_per_10k_words_hundredths: rates.upper_95_per_10k_hundredths,
        upper_95_per_10k_words: rates.upper_95_per_10k,
        document_firing_share_hundredths_pct: share.share_hundredths,
        document_firing_share_pct: share.share_text,
        document_share_wilson_low_pct: share.wilson_low,
        document_share_wilson_high_pct: share.wilson_high,
        document_share_exact_upper_95_hundredths_pct: share.exact_upper_95_hundredths,
        document_share_exact_upper_95_pct: share.exact_upper_95_text,
        sufficient_evidence: sufficient,
        evidence_status: evidence_status(sufficient).to_owned(),
        by_register,
        by_period,
        by_language,
        by_length_band,
        by_family,
        all_families,
        documents,
    }
}

fn build_triggered_families(
    families: &BTreeMap<&str, (usize, usize)>,
    words: usize,
    docs_total: usize,
) -> Vec<FamilyRateSummary> {
    let mut rows: Vec<FamilyRateSummary> = families
        .iter()
        .map(|(rule_id, (findings, docs_hit))| {
            make_family_summary(rule_id, *findings, *docs_hit, words, docs_total)
        })
        .collect();
    sort_family_summaries(&mut rows);
    rows
}

fn build_all_catalog_families(
    families: &BTreeMap<&str, (usize, usize)>,
    words: usize,
    docs_total: usize,
) -> Vec<FamilyRateSummary> {
    let mut rule_ids: BTreeSet<&str> = RuleCatalog::ALL.iter().map(|rule| rule.id()).collect();
    rule_ids.extend(families.keys().copied());
    let mut rows: Vec<FamilyRateSummary> = rule_ids
        .into_iter()
        .map(|rule_id| {
            let (findings, docs_hit) = families.get(rule_id).copied().unwrap_or((0, 0));
            make_family_summary(rule_id, findings, docs_hit, words, docs_total)
        })
        .collect();
    sort_family_summaries(&mut rows);
    rows
}

fn make_family_summary(
    rule_id: &str,
    findings: usize,
    docs_hit: usize,
    words: usize,
    docs_total: usize,
) -> FamilyRateSummary {
    let rates = compute_rate_metrics(findings, words);
    let share = compute_document_share_metrics(docs_hit, docs_total);
    FamilyRateSummary {
        rule_id: rule_id.to_owned(),
        findings,
        documents_with_findings: docs_hit,
        documents_total: docs_total,
        rate_per_1k_words_hundredths: rates.per_1k_hundredths,
        rate_per_1k_words: rates.per_1k,
        rate_per_10k_words_hundredths: rates.per_10k_hundredths,
        rate_per_10k_words: rates.per_10k,
        lower_95_per_10k_words_hundredths: rates.lower_95_per_10k_hundredths,
        lower_95_per_10k_words: rates.lower_95_per_10k,
        upper_95_per_10k_words_hundredths: rates.upper_95_per_10k_hundredths,
        upper_95_per_10k_words: rates.upper_95_per_10k,
        document_firing_share_hundredths_pct: share.share_hundredths,
        document_firing_share_pct: share.share_text,
        document_share_wilson_low_pct: share.wilson_low,
        document_share_wilson_high_pct: share.wilson_high,
        document_share_exact_upper_95_hundredths_pct: share.exact_upper_95_hundredths,
        document_share_exact_upper_95_pct: share.exact_upper_95_text,
    }
}

fn sort_family_summaries(rows: &mut [FamilyRateSummary]) {
    rows.sort_by(|left, right| {
        right
            .findings
            .cmp(&left.findings)
            .then_with(|| left.rule_id.cmp(&right.rule_id))
    });
}

const fn length_band_for_words(words: usize) -> &'static str {
    if words < 250 {
        "under_250_words"
    } else if words < 1_000 {
        "250_to_999_words"
    } else {
        "1000_plus_words"
    }
}

const fn evidence_status(sufficient: bool) -> &'static str {
    if sufficient {
        "sufficient"
    } else {
        "insufficient_evidence"
    }
}
