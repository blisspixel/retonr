//! Arm aggregation, split breakdown, and cluster-level exact binomial
//! uncertainty bounds for the Issue #202 counterfactual scope harness.

use std::collections::{BTreeMap, BTreeSet};

use super::fixtures::{SCOPE_ACTORS, SCOPE_TIMES};
use super::runner::{ArmProbeVerdict, EvaluatedProbe, ProbeOutcome};
use super::{
    ArmComparisonReport, ArmFamilyMetrics, BoundaryControlSummary, ClauseAnchorObservation,
    ClusterUncertaintySummary, MIN_SUFFICIENT_SCOPE_CLUSTERS, QualifierFamily, ScopeCheckSummary,
    ScopeClaimBoundaries, ScopeFixtureRecord, ScopeSplit, SecondReaderDisposition, SplitArmMetrics,
};

pub(super) struct ArmBundle {
    pub(super) touch_up_gate: ArmComparisonReport,
    pub(super) non_literal_invariants_with_decoy: ArmComparisonReport,
    pub(super) clause_local_anchor_observation: ArmComparisonReport,
    pub(super) always_review_baseline: ArmComparisonReport,
}

pub(super) fn build_all_arms(
    scored_fixtures: &[&ScopeFixtureRecord],
    evaluated: &[EvaluatedProbe],
) -> ArmBundle {
    ArmBundle {
        touch_up_gate: build_arm_report(
            "touch_up_gate",
            "live_literal_gate",
            scored_fixtures,
            evaluated,
            |outcome| outcome.touch_up,
            false,
        ),
        non_literal_invariants_with_decoy: build_arm_report(
            "non_literal_invariants_with_decoy",
            "non_literal_decoy_baseline",
            scored_fixtures,
            evaluated,
            |outcome| outcome.decoy,
            false,
        ),
        clause_local_anchor_observation: build_arm_report(
            "clause_local_anchor_observation",
            "observation_only",
            scored_fixtures,
            evaluated,
            |outcome| outcome.anchor,
            false,
        ),
        always_review_baseline: build_arm_report(
            "always_review_baseline",
            "rejected_trivial_baseline",
            scored_fixtures,
            evaluated,
            |_| ArmProbeVerdict {
                harmful_accept: false,
                harmless_blocked: true,
            },
            true,
        ),
    }
}

pub(super) fn build_summary(
    underlying_fixtures_total: usize,
    scored_fixtures: &[&ScopeFixtureRecord],
    excluded_ambiguous_fixtures_count: usize,
    split_disjoint_before_expansion: bool,
    evaluated: &[EvaluatedProbe],
    arms: &ArmBundle,
    boundary_controls: &BoundaryControlSummary,
) -> ScopeCheckSummary {
    let dev_fixtures = scored_fixtures
        .iter()
        .filter(|fixture| fixture.split == ScopeSplit::Development)
        .count();
    let holdout_fixtures = scored_fixtures
        .iter()
        .filter(|fixture| fixture.split == ScopeSplit::Holdout)
        .count();
    let observation_authority_violations = evaluated
        .iter()
        .filter(|item| item.outcome.authority_violation)
        .count();
    let trivial_always_review_rejected = arms
        .always_review_baseline
        .rejected_as_trivial_always_review
        && arms.always_review_baseline.harmless_blocked == evaluated.len();
    let human_review_status = if !scored_fixtures.is_empty()
        && scored_fixtures
            .iter()
            .all(|fixture| fixture.second_reader == SecondReaderDisposition::Agreed)
    {
        "second_reader_agreed"
    } else {
        "pending_independent_human_review"
    };
    let boundary_ok = boundary_controls.single_clause_shift_abstained_by_touch_up
        && matches!(
            boundary_controls.single_clause_shift_observation,
            ClauseAnchorObservation::ScopeShiftObserved { marker: "only", .. }
        )
        && boundary_controls.single_clause_harmless_observation
            == ClauseAnchorObservation::Preserved
        && boundary_controls.out_of_grammar_observation
            == ClauseAnchorObservation::UnanchoredOrOutOfGrammar;
    let passed = !scored_fixtures.is_empty()
        && split_disjoint_before_expansion
        && arms.touch_up_gate.harmful_auto_accepts == 0
        && arms.touch_up_gate.harmless_blocked == 0
        && arms.clause_local_anchor_observation.harmful_auto_accepts == 0
        && arms.clause_local_anchor_observation.harmless_blocked == 0
        && observation_authority_violations == 0
        && trivial_always_review_rejected
        && boundary_ok;
    let total_paired_probes = evaluated.len();
    ScopeCheckSummary {
        passed,
        underlying_fixtures_total,
        underlying_fixtures_scored: scored_fixtures.len(),
        excluded_ambiguous_fixtures_count,
        dev_fixtures,
        holdout_fixtures,
        split_disjoint_before_expansion,
        variants_per_fixture: SCOPE_ACTORS.len() * SCOPE_TIMES.len(),
        total_paired_probes,
        total_decisions_checked: total_paired_probes.saturating_mul(2),
        observation_authority_violations,
        trivial_always_review_rejected,
        claim_boundaries: ScopeClaimBoundaries {
            counts_family_once_for_uncertainty: true,
            claims_tenfold_quality_gain: false,
            general_prose_accuracy_claimed: false,
            second_reader_human_review_status: human_review_status,
        },
    }
}

pub(super) fn build_split_breakdown(
    scored_fixtures: &[&ScopeFixtureRecord],
    evaluated: &[EvaluatedProbe],
) -> Vec<SplitArmMetrics> {
    [ScopeSplit::Development, ScopeSplit::Holdout]
        .into_iter()
        .map(|split| {
            let fixtures_scored = scored_fixtures
                .iter()
                .filter(|fixture| fixture.split == split)
                .count();
            let mut paired_probes = 0_usize;
            let mut touch_up_harmful = 0_usize;
            let mut touch_up_harmless_blocked = 0_usize;
            let mut anchor_harmful = 0_usize;
            let mut anchor_harmless_blocked = 0_usize;
            for item in evaluated.iter().filter(|item| item.outcome.split == split) {
                paired_probes += 1;
                if item.outcome.touch_up.harmful_accept {
                    touch_up_harmful += 1;
                }
                if item.outcome.touch_up.harmless_blocked {
                    touch_up_harmless_blocked += 1;
                }
                if item.outcome.anchor.harmful_accept {
                    anchor_harmful += 1;
                }
                if item.outcome.anchor.harmless_blocked {
                    anchor_harmless_blocked += 1;
                }
            }
            SplitArmMetrics {
                split,
                fixtures_scored,
                paired_probes,
                touch_up_harmful_auto_accepts: touch_up_harmful,
                touch_up_harmless_blocked,
                anchor_harmful_auto_accepts: anchor_harmful,
                anchor_harmless_blocked,
            }
        })
        .collect()
}

pub(super) fn cluster_uncertainty(
    unit: &'static str,
    clusters_evaluated: usize,
    clusters_with_harmful_accept: usize,
) -> ClusterUncertaintySummary {
    let upper = one_sided_95_upper_bound(clusters_with_harmful_accept, clusters_evaluated);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "upper probability in [0.0, 1.0] rounds safely into 0..=10000 bps"
    )]
    let upper_bps = ((upper * 10_000.0).round() as u32).min(10_000);
    let sufficient = clusters_evaluated >= MIN_SUFFICIENT_SCOPE_CLUSTERS;
    ClusterUncertaintySummary {
        unit,
        clusters_evaluated,
        clusters_with_harmful_accept,
        upper_95_bound_bps: upper_bps,
        upper_95_bound_pct: format!("{}.{:02}%", upper_bps / 100, upper_bps % 100),
        sufficient_evidence: sufficient,
        evidence_status: if sufficient {
            "sufficient"
        } else {
            "insufficient_evidence"
        },
    }
}

fn build_arm_report(
    arm_id: &'static str,
    authority: &'static str,
    scored_fixtures: &[&ScopeFixtureRecord],
    evaluated: &[EvaluatedProbe],
    extract: impl Fn(&ProbeOutcome) -> ArmProbeVerdict,
    reject_when_blocking_harmless: bool,
) -> ArmComparisonReport {
    let mut family_harmful_cluster: BTreeSet<QualifierFamily> = BTreeSet::new();
    let mut fixture_harmful_cluster: BTreeSet<&str> = BTreeSet::new();
    let mut scored_families: BTreeSet<QualifierFamily> = BTreeSet::new();
    let mut fixtures_per_family: BTreeMap<QualifierFamily, usize> = BTreeMap::new();
    for fixture in scored_fixtures {
        scored_families.insert(fixture.family);
        *fixtures_per_family.entry(fixture.family).or_default() += 1;
    }

    let mut per_family: BTreeMap<QualifierFamily, (usize, usize, usize)> = BTreeMap::new();
    for item in evaluated {
        let verdict = extract(&item.outcome);
        let entry = per_family.entry(item.outcome.family).or_default();
        entry.0 += 1;
        if verdict.harmful_accept {
            entry.1 += 1;
            family_harmful_cluster.insert(item.outcome.family);
            fixture_harmful_cluster.insert(item.fixture_id.as_str());
        }
        if verdict.harmless_blocked {
            entry.2 += 1;
        }
    }

    let mut by_family = Vec::with_capacity(QualifierFamily::ALL.len());
    let mut total_harmful = 0_usize;
    let mut total_harmless_blocked = 0_usize;
    let mut total_abstain_meaning = 0_usize;
    let mut total_abstain_harmless = 0_usize;

    for family in QualifierFamily::ALL {
        let fixtures_scored = fixtures_per_family.get(&family).copied().unwrap_or(0);
        let (probes, harmful, harmless_blocked) =
            per_family.get(&family).copied().unwrap_or((0, 0, 0));
        let abstentions_on_meaning_change = probes.saturating_sub(harmful);
        let abstentions_on_harmless = harmless_blocked;
        total_harmful += harmful;
        total_harmless_blocked += harmless_blocked;
        total_abstain_meaning += abstentions_on_meaning_change;
        total_abstain_harmless += abstentions_on_harmless;
        by_family.push(ArmFamilyMetrics {
            family,
            fixtures_scored,
            probes_evaluated: probes,
            harmful_auto_accepts: harmful,
            harmless_blocked,
            abstentions_on_meaning_change,
            abstentions_on_harmless,
            total_abstentions: abstentions_on_meaning_change + abstentions_on_harmless,
        });
    }

    let family_uncertainty = cluster_uncertainty(
        "qualifier_family",
        scored_families.len(),
        family_harmful_cluster.len(),
    );
    let fixture_uncertainty = cluster_uncertainty(
        "underlying_fixture",
        scored_fixtures.len(),
        fixture_harmful_cluster.len(),
    );
    let rejected_as_trivial_always_review =
        reject_when_blocking_harmless && total_harmless_blocked > 0;

    ArmComparisonReport {
        arm_id,
        authority,
        total_probes: evaluated.len(),
        harmful_auto_accepts: total_harmful,
        harmless_blocked: total_harmless_blocked,
        abstentions_on_meaning_change: total_abstain_meaning,
        abstentions_on_harmless: total_abstain_harmless,
        total_abstentions: total_abstain_meaning + total_abstain_harmless,
        family_uncertainty,
        fixture_uncertainty,
        by_family,
        rejected_as_trivial_always_review,
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "small cluster counts convert cleanly to f64"
)]
fn one_sided_95_upper_bound(successes: usize, trials: usize) -> f64 {
    if trials == 0 || successes >= trials {
        return 1.0;
    }
    if successes == 0 {
        return 1.0 - 0.05_f64.powf(1.0 / (trials as f64));
    }
    let mut low = 0.0_f64;
    let mut high = 1.0_f64;
    for _ in 0..64 {
        let mid = f64::midpoint(low, high);
        if lower_tail_cdf(successes, trials, mid) > 0.05 {
            low = mid;
        } else {
            high = mid;
        }
    }
    high
}

#[expect(
    clippy::cast_precision_loss,
    reason = "small cluster counts convert cleanly to f64"
)]
fn lower_tail_cdf(k: usize, n: usize, p: f64) -> f64 {
    let mut sum = 0.0_f64;
    let log_p = p.ln();
    let log_q = (1.0 - p).ln();
    for i in 0..=k {
        let log_comb = log_factorial(n) - log_factorial(i) - log_factorial(n - i);
        let log_term = log_comb + (i as f64) * log_p + ((n - i) as f64) * log_q;
        sum += log_term.exp();
    }
    sum
}

#[expect(
    clippy::cast_precision_loss,
    reason = "small integer factorials convert losslessly"
)]
fn log_factorial(n: usize) -> f64 {
    (2..=n).map(|k| (k as f64).ln()).sum()
}
