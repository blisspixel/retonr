//! Exact Poisson, Wilson, and Clopper-Pearson interval helpers for lint controls.

const WILSON_Z_95: f64 = 1.959_963_984_540_054;
const ONE_SIDED_ALPHA_95: f64 = 0.05;

/// Rounded rate metrics (per 1k and per 10k words) plus exact 95% Poisson bounds.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct RateMetrics {
    pub(super) per_1k_hundredths: u64,
    pub(super) per_1k: String,
    pub(super) per_10k_hundredths: u64,
    pub(super) per_10k: String,
    pub(super) lower_95_per_10k_hundredths: u64,
    pub(super) lower_95_per_10k: String,
    pub(super) upper_95_per_10k_hundredths: u64,
    pub(super) upper_95_per_10k: String,
}

/// Document firing share with Wilson 95% and exact one-sided 95% binomial bounds.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct DocumentShareMetrics {
    pub(super) share_hundredths: u64,
    pub(super) share_text: String,
    pub(super) wilson_low: String,
    pub(super) wilson_high: String,
    pub(super) exact_upper_95_hundredths: u64,
    pub(super) exact_upper_95_text: String,
}

pub(super) fn format_hundredths(value: u64) -> String {
    format!("{}.{:02}", value / 100, value % 100)
}

pub(super) fn format_hundredths_pct(value: u64) -> String {
    format!("{}.{:02}%", value / 100, value % 100)
}

#[expect(
    clippy::cast_precision_loss,
    reason = "count-to-rate conversion uses float division before rounding"
)]
pub(super) fn compute_rate_metrics(findings: usize, words: usize) -> RateMetrics {
    if words == 0 {
        return RateMetrics {
            per_1k_hundredths: 0,
            per_1k: "0.00".to_owned(),
            per_10k_hundredths: 0,
            per_10k: "0.00".to_owned(),
            lower_95_per_10k_hundredths: 0,
            lower_95_per_10k: "0.00".to_owned(),
            upper_95_per_10k_hundredths: 0,
            upper_95_per_10k: "0.00".to_owned(),
        };
    }
    let words_f = words as f64;
    let per_thousand = (findings as f64 / words_f) * 1_000.0;
    let per_ten_thousand = (findings as f64 / words_f) * 10_000.0;
    let lower_ten_thousand = (poisson_95_lower_bound(findings) / words_f) * 10_000.0;
    let upper_ten_thousand = (poisson_95_upper_bound(findings) / words_f) * 10_000.0;

    let thousand_hundredths = round_hundredths(per_thousand);
    let ten_thousand_hundredths = round_hundredths(per_ten_thousand);
    let lower_hundredths = round_hundredths(lower_ten_thousand);
    let upper_hundredths = round_hundredths(upper_ten_thousand);

    RateMetrics {
        per_1k_hundredths: thousand_hundredths,
        per_1k: format_hundredths(thousand_hundredths),
        per_10k_hundredths: ten_thousand_hundredths,
        per_10k: format_hundredths(ten_thousand_hundredths),
        lower_95_per_10k_hundredths: lower_hundredths,
        lower_95_per_10k: format_hundredths(lower_hundredths),
        upper_95_per_10k_hundredths: upper_hundredths,
        upper_95_per_10k: format_hundredths(upper_hundredths),
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "document-share intervals operate on bounded non-negative counts"
)]
pub(super) fn compute_document_share_metrics(
    docs_with_findings: usize,
    docs_total: usize,
) -> DocumentShareMetrics {
    if docs_total == 0 {
        return DocumentShareMetrics {
            share_hundredths: 0,
            share_text: "0.00%".to_owned(),
            wilson_low: "0.00%".to_owned(),
            wilson_high: "0.00%".to_owned(),
            exact_upper_95_hundredths: 0,
            exact_upper_95_text: "0.00%".to_owned(),
        };
    }
    let clamped_hits = docs_with_findings.min(docs_total);
    let proportion = clamped_hits as f64 / docs_total as f64;
    let share_hundredths = round_hundredths(proportion * 100.0).min(10_000);
    let (wilson_low, wilson_high) = wilson_95_interval(clamped_hits, docs_total);
    let exact_upper = binomial_95_upper_bound(clamped_hits, docs_total);
    let exact_upper_hundredths = round_hundredths(exact_upper * 100.0).min(10_000);

    DocumentShareMetrics {
        share_hundredths,
        share_text: format_hundredths_pct(share_hundredths),
        wilson_low: format_hundredths_pct(round_hundredths(wilson_low * 100.0).min(10_000)),
        wilson_high: format_hundredths_pct(round_hundredths(wilson_high * 100.0).min(10_000)),
        exact_upper_95_hundredths: exact_upper_hundredths,
        exact_upper_95_text: format_hundredths_pct(exact_upper_hundredths),
    }
}

#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "non-negative rate rounding into hundredths is clamped to u64"
)]
fn round_hundredths(value: f64) -> u64 {
    (value * 100.0).round().clamp(0.0, u64::MAX as f64) as u64
}

#[expect(
    clippy::cast_precision_loss,
    reason = "exact one-sided 95% Poisson lower confidence bound uses float CDF"
)]
fn poisson_95_lower_bound(events: usize) -> f64 {
    if events == 0 {
        return 0.0;
    }
    let mut low = 0.0_f64;
    let mut high = events as f64;
    for _ in 0..80 {
        let mid = f64::midpoint(low, high);
        if poisson_cdf(events - 1, mid) > (1.0 - ONE_SIDED_ALPHA_95) {
            low = mid;
        } else {
            high = mid;
        }
    }
    low
}

#[expect(
    clippy::cast_precision_loss,
    reason = "exact one-sided 95% Poisson upper confidence bound uses float CDF"
)]
fn poisson_95_upper_bound(events: usize) -> f64 {
    if events == 0 {
        return -ONE_SIDED_ALPHA_95.ln();
    }
    let mut low = events as f64;
    let mut high = (events as f64) + 5.0 * (events as f64).sqrt() + 20.0;
    for _ in 0..80 {
        let mid = f64::midpoint(low, high);
        if poisson_cdf(events, mid) > ONE_SIDED_ALPHA_95 {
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
    if lambda <= 0.0 {
        return 1.0;
    }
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

#[expect(
    clippy::cast_precision_loss,
    reason = "Wilson 95% score interval uses bounded float arithmetic"
)]
fn wilson_95_interval(successes: usize, trials: usize) -> (f64, f64) {
    let n = trials as f64;
    let p = successes as f64 / n;
    let z2 = WILSON_Z_95 * WILSON_Z_95;
    let denom = 1.0 + z2 / n;
    let center = (p + z2 / (2.0 * n)) / denom;
    let margin = (WILSON_Z_95 / denom) * ((p * (1.0 - p) / n) + (z2 / (4.0 * n * n))).sqrt();
    (
        (center - margin).clamp(0.0, 1.0),
        (center + margin).clamp(0.0, 1.0),
    )
}

#[expect(
    clippy::cast_precision_loss,
    reason = "exact Clopper-Pearson one-sided 95% binomial upper bound uses log-space PMF"
)]
fn binomial_95_upper_bound(successes: usize, trials: usize) -> f64 {
    if trials == 0 {
        return 0.0;
    }
    if successes >= trials {
        return 1.0;
    }
    if successes == 0 {
        return 1.0 - ONE_SIDED_ALPHA_95.powf(1.0 / trials as f64);
    }
    let mut low = successes as f64 / trials as f64;
    let mut high = 1.0_f64;
    for _ in 0..80 {
        let mid = f64::midpoint(low, high);
        if binomial_cdf(successes, trials, mid) > ONE_SIDED_ALPHA_95 {
            low = mid;
        } else {
            high = mid;
        }
    }
    high
}

#[expect(
    clippy::cast_precision_loss,
    reason = "binomial CDF summation uses log-space combinatorial terms"
)]
fn binomial_cdf(successes: usize, trials: usize, p: f64) -> f64 {
    if p <= 0.0 {
        return 1.0;
    }
    if p >= 1.0 {
        return if successes >= trials { 1.0 } else { 0.0 };
    }
    let log_p = p.ln();
    let log_q = (1.0 - p).ln();
    let mut sum = 0.0_f64;
    let mut log_choose = 0.0_f64;
    for idx in 0..=successes {
        if idx > 0 {
            log_choose += ((trials - idx + 1) as f64).ln() - (idx as f64).ln();
        }
        let log_term = log_choose + (idx as f64) * log_p + ((trials - idx) as f64) * log_q;
        sum += log_term.exp();
    }
    sum
}
