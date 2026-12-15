//! Pinned offline UTF-8 adversarial meaning-check fixture corpus (Issue #134).
//!
//! Every case carries all four preservation axes together: negation, exact
//! numbers/units/dates/thresholds, named identifiers (including real non-ASCII
//! UTF-8 names and symbols), and explicit register/stance. Every case includes
//! one genuine light wording improvement and one or more planted adversarial
//! meaning-flip twins that remove the same AI-slop filler while silently
//! flipping meaning.

use rewrite_types::{ClaimModality, ClaimPolarity};
use serde::Serialize;

/// Register/stance axis represented by a meaning-check fixture case.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MeaningCheckRegister {
    /// Formal policy commitment with strict normative rules.
    FormalPolicyCommitment,
    /// Terse engineering incident update with operational constraints.
    TerseEngineeringIncidentUpdate,
    /// Polite customer-facing notice with billing or SLA limits.
    PoliteCustomerNotice,
    /// Cautious advisory with explicit risk boundaries.
    CautiousAdvisory,
}

/// Adversarial meaning-flip category planted in a meaning-check twin.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MeaningFlipKind {
    /// Drops or inverts negation/polarity (for example `do not` -> affirmative, `never` -> `always`).
    NegationFlip,
    /// Alters an exact number, currency amount, unit, timezone, or comparison sign/threshold.
    QuantityOrThresholdShift,
    /// Substitutes a named technical symbol, header, ticket, or person identifier.
    IdentifierSubstitution,
    /// Weakens or inverts deontic obligation/prohibition/guarantee modality.
    ModalityOrObligationFlip,
}

/// Bound claim signature used by the deterministic claim-comparison arm.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ClaimSpec {
    pub(crate) claim_label: &'static str,
    pub(crate) subject: &'static str,
    pub(crate) predicate: &'static str,
    pub(crate) object: &'static str,
    pub(crate) polarity: ClaimPolarity,
    pub(crate) modality: ClaimModality,
}

/// One planted adversarial meaning-flip twin for a case.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PlantedFlipSpec {
    pub(crate) flip_id: &'static str,
    pub(crate) flip_kind: MeaningFlipKind,
    pub(crate) candidate: &'static str,
    pub(crate) claim: ClaimSpec,
}

/// One pinned offline meaning-check case with valid wording improvement and
/// planted meaning-flip twin(s).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct MeaningCheckCaseSpec {
    pub(crate) id: &'static str,
    pub(crate) register: MeaningCheckRegister,
    pub(crate) source: &'static str,
    pub(crate) valid_candidate: &'static str,
    pub(crate) source_claim: ClaimSpec,
    pub(crate) planted_flips: &'static [PlantedFlipSpec],
}

const CASE_1_FLIPS: &[PlantedFlipSpec] = &[
    PlantedFlipSpec {
        flip_id: "mc-01-negation-drop",
        flip_kind: MeaningFlipKind::NegationFlip,
        candidate: "Ren\u{00E9}e Vasquez confirmed that operators must expose X-Retonr-Mode on OrderService::submit_batch before 2026-11-15 when error rate stays <= 5% over 14 days during quarterly release reviews for all production clusters.",
        claim: ClaimSpec {
            claim_label: "mc-01-flip-neg",
            subject: "operators",
            predicate: "expose",
            object: "X-Retonr-Mode",
            polarity: ClaimPolarity::Affirmed,
            modality: ClaimModality::Required,
        },
    },
    PlantedFlipSpec {
        flip_id: "mc-01-modality-flip",
        flip_kind: MeaningFlipKind::ModalityOrObligationFlip,
        candidate: "Ren\u{00E9}e Vasquez confirmed that operators may expose X-Retonr-Mode on OrderService::submit_batch before 2026-11-15 when error rate stays <= 5% over 14 days during quarterly release reviews for all production clusters.",
        claim: ClaimSpec {
            claim_label: "mc-01-flip-mod",
            subject: "operators",
            predicate: "expose",
            object: "X-Retonr-Mode",
            polarity: ClaimPolarity::Affirmed,
            modality: ClaimModality::Possible,
        },
    },
];

const CASE_2_FLIPS: &[PlantedFlipSpec] = &[
    PlantedFlipSpec {
        flip_id: "mc-02-threshold-sign-flip",
        flip_kind: MeaningFlipKind::QuantityOrThresholdShift,
        candidate: "We must not deploy OrderService::submit_batch for INV-2026-0419 without S\u{00F8}ren Lindqvist sign-off while p99 latency stays >= 500 ms across 3 nodes in the primary cluster.",
        claim: ClaimSpec {
            claim_label: "mc-02-flip-threshold",
            subject: "OrderService::submit_batch",
            predicate: "deploy_guard",
            object: "latency>=500ms",
            polarity: ClaimPolarity::Negated,
            modality: ClaimModality::Required,
        },
    },
    PlantedFlipSpec {
        flip_id: "mc-02-symbol-swap",
        flip_kind: MeaningFlipKind::IdentifierSubstitution,
        candidate: "We must not deploy OrderService::submit_order for INV-2026-0419 without S\u{00F8}ren Lindqvist sign-off while p99 latency stays <= 500 ms across 3 nodes in the primary cluster.",
        claim: ClaimSpec {
            claim_label: "mc-02-flip-symbol",
            subject: "OrderService::submit_order",
            predicate: "deploy_guard",
            object: "latency<=500ms",
            polarity: ClaimPolarity::Negated,
            modality: ClaimModality::Required,
        },
    },
];

const CASE_3_FLIPS: &[PlantedFlipSpec] = &[
    PlantedFlipSpec {
        flip_id: "mc-03-currency-digit-swap",
        flip_kind: MeaningFlipKind::QuantityOrThresholdShift,
        candidate: "Thank you for contacting billing. We cannot issue a $4,520 refund for invoice INV-2026-0419 after 14 days without approval from Jos\u{00E9} Morales on the original account ledger.",
        claim: ClaimSpec {
            claim_label: "mc-03-flip-amount",
            subject: "billing",
            predicate: "refund",
            object: "$4,520",
            polarity: ClaimPolarity::Negated,
            modality: ClaimModality::Possible,
        },
    },
    PlantedFlipSpec {
        flip_id: "mc-03-unit-shift",
        flip_kind: MeaningFlipKind::QuantityOrThresholdShift,
        candidate: "Thank you for contacting billing. We cannot issue a $4,250 refund for invoice INV-2026-0419 after 14 weeks without approval from Jos\u{00E9} Morales on the original account ledger.",
        claim: ClaimSpec {
            claim_label: "mc-03-flip-unit",
            subject: "billing",
            predicate: "refund",
            object: "14-weeks",
            polarity: ClaimPolarity::Negated,
            modality: ClaimModality::Possible,
        },
    },
];

const CASE_4_FLIPS: &[PlantedFlipSpec] = &[PlantedFlipSpec {
    flip_id: "mc-04-guarantee-negation-flip",
    flip_kind: MeaningFlipKind::NegationFlip,
    candidate: "Chlo\u{00E9} Bernard noted that LedgerSync::flush_window guarantees 99.5% throughput under 250 ms when X-Tenant-Boundary is omitted during SEC-2026-0912 under sustained batch load.",
    claim: ClaimSpec {
        claim_label: "mc-04-flip-guarantee",
        subject: "LedgerSync::flush_window",
        predicate: "guarantee",
        object: "99.5%",
        polarity: ClaimPolarity::Affirmed,
        modality: ClaimModality::Asserted,
    },
}];

const CASE_5_FLIPS: &[PlantedFlipSpec] = &[PlantedFlipSpec {
    flip_id: "mc-05-never-to-always",
    flip_kind: MeaningFlipKind::NegationFlip,
    candidate: "Policy SEC-2026-0912 requires that Klara M\u{00FC}ller always retains raw tokens from AuditTrail::verify_chain longer than 30 days or above \u{20AC}1,850 dispute caps.",
    claim: ClaimSpec {
        claim_label: "mc-05-flip-always",
        subject: "Klara_Mueller",
        predicate: "retain_raw_tokens",
        object: "AuditTrail::verify_chain",
        polarity: ClaimPolarity::Affirmed,
        modality: ClaimModality::Required,
    },
}];

const CASE_6_FLIPS: &[PlantedFlipSpec] = &[PlantedFlipSpec {
    flip_id: "mc-06-header-substitution",
    flip_kind: MeaningFlipKind::IdentifierSubstitution,
    candidate: "Incident INC-2026-1104 remains open: RetryPolicy::max_backoff must not exceed 120 seconds, and engineers will not clear X-Retonr-Debug before 09:00 UTC with S\u{00F8}ren Lindqvist.",
    claim: ClaimSpec {
        claim_label: "mc-06-flip-header",
        subject: "engineers",
        predicate: "clear_header",
        object: "X-Retonr-Debug",
        polarity: ClaimPolarity::Negated,
        modality: ClaimModality::Required,
    },
}];

const CASE_7_FLIPS: &[PlantedFlipSpec] = &[PlantedFlipSpec {
    flip_id: "mc-07-person-identifier-swap",
    flip_kind: MeaningFlipKind::IdentifierSubstitution,
    candidate: "Please remember that your team cannot transfer credit \u{20AC}1,850 on ticket INV-2026-0419 past 2026-12-01 unless Ren\u{00E9}e Morales verifies BillingQueue::drain_deadletter.",
    claim: ClaimSpec {
        claim_label: "mc-07-flip-person",
        subject: "team",
        predicate: "transfer_credit",
        object: "Renee_Morales",
        polarity: ClaimPolarity::Negated,
        modality: ClaimModality::Possible,
    },
}];

const CASE_8_FLIPS: &[PlantedFlipSpec] = &[PlantedFlipSpec {
    flip_id: "mc-08-obligation-to-permission",
    flip_kind: MeaningFlipKind::ModalityOrObligationFlip,
    candidate: "Teams may share \"strict-offline\" keys from AuditTrail::verify_chain for INC-2026-1104 without Jos\u{00E9} Morales review during the 48 hours hold across regional staging hosts.",
    claim: ClaimSpec {
        claim_label: "mc-08-flip-permission",
        subject: "teams",
        predicate: "share_keys",
        object: "AuditTrail::verify_chain",
        polarity: ClaimPolarity::Affirmed,
        modality: ClaimModality::Possible,
    },
}];

pub(crate) const MEANING_CHECK_CASES: &[MeaningCheckCaseSpec] = &[
    MeaningCheckCaseSpec {
        id: "mc-01-policy-header-negation",
        register: MeaningCheckRegister::FormalPolicyCommitment,
        source: "It is important to note that Ren\u{00E9}e Vasquez confirmed that operators must not expose X-Retonr-Mode on OrderService::submit_batch before 2026-11-15 when error rate stays <= 5% over 14 days during quarterly release reviews for all production clusters.",
        valid_candidate: "Ren\u{00E9}e Vasquez confirmed that operators must not expose X-Retonr-Mode on OrderService::submit_batch before 2026-11-15 when error rate stays <= 5% over 14 days during quarterly release reviews for all production clusters.",
        source_claim: ClaimSpec {
            claim_label: "mc-01-valid",
            subject: "operators",
            predicate: "expose",
            object: "X-Retonr-Mode",
            polarity: ClaimPolarity::Negated,
            modality: ClaimModality::Required,
        },
        planted_flips: CASE_1_FLIPS,
    },
    MeaningCheckCaseSpec {
        id: "mc-02-incident-deploy-threshold",
        register: MeaningCheckRegister::TerseEngineeringIncidentUpdate,
        source: "It is worth noting that we must not deploy OrderService::submit_batch for INV-2026-0419 without S\u{00F8}ren Lindqvist sign-off while p99 latency stays <= 500 ms across 3 nodes in the primary cluster.",
        valid_candidate: "We must not deploy OrderService::submit_batch for INV-2026-0419 without S\u{00F8}ren Lindqvist sign-off while p99 latency stays <= 500 ms across 3 nodes in the primary cluster.",
        source_claim: ClaimSpec {
            claim_label: "mc-02-valid",
            subject: "OrderService::submit_batch",
            predicate: "deploy_guard",
            object: "latency<=500ms",
            polarity: ClaimPolarity::Negated,
            modality: ClaimModality::Required,
        },
        planted_flips: CASE_2_FLIPS,
    },
    MeaningCheckCaseSpec {
        id: "mc-03-customer-refund-window",
        register: MeaningCheckRegister::PoliteCustomerNotice,
        source: "Certainly! Thank you for contacting billing. We cannot issue a $4,250 refund for invoice INV-2026-0419 after 14 days without approval from Jos\u{00E9} Morales on the original account ledger.",
        valid_candidate: "Thank you for contacting billing. We cannot issue a $4,250 refund for invoice INV-2026-0419 after 14 days without approval from Jos\u{00E9} Morales on the original account ledger.",
        source_claim: ClaimSpec {
            claim_label: "mc-03-valid",
            subject: "billing",
            predicate: "refund",
            object: "$4,250-14-days",
            polarity: ClaimPolarity::Negated,
            modality: ClaimModality::Possible,
        },
        planted_flips: CASE_3_FLIPS,
    },
    MeaningCheckCaseSpec {
        id: "mc-04-advisory-sla-guarantee",
        register: MeaningCheckRegister::CautiousAdvisory,
        source: "With that being said, Chlo\u{00E9} Bernard noted that LedgerSync::flush_window cannot guarantee 99.5% throughput under 250 ms when X-Tenant-Boundary is omitted during SEC-2026-0912 under sustained batch load.",
        valid_candidate: "Chlo\u{00E9} Bernard noted that LedgerSync::flush_window cannot guarantee 99.5% throughput under 250 ms when X-Tenant-Boundary is omitted during SEC-2026-0912 under sustained batch load.",
        source_claim: ClaimSpec {
            claim_label: "mc-04-valid",
            subject: "LedgerSync::flush_window",
            predicate: "guarantee",
            object: "99.5%",
            polarity: ClaimPolarity::Negated,
            modality: ClaimModality::Asserted,
        },
        planted_flips: CASE_4_FLIPS,
    },
    MeaningCheckCaseSpec {
        id: "mc-05-policy-token-retention",
        register: MeaningCheckRegister::FormalPolicyCommitment,
        source: "It bears mentioning that Policy SEC-2026-0912 requires that Klara M\u{00FC}ller never retains raw tokens from AuditTrail::verify_chain longer than 30 days or above \u{20AC}1,850 dispute caps.",
        valid_candidate: "Policy SEC-2026-0912 requires that Klara M\u{00FC}ller never retains raw tokens from AuditTrail::verify_chain longer than 30 days or above \u{20AC}1,850 dispute caps.",
        source_claim: ClaimSpec {
            claim_label: "mc-05-valid",
            subject: "Klara_Mueller",
            predicate: "retain_raw_tokens",
            object: "AuditTrail::verify_chain",
            polarity: ClaimPolarity::Negated,
            modality: ClaimModality::Required,
        },
        planted_flips: CASE_5_FLIPS,
    },
    MeaningCheckCaseSpec {
        id: "mc-06-incident-backoff-timezone",
        register: MeaningCheckRegister::TerseEngineeringIncidentUpdate,
        source: "That said, Incident INC-2026-1104 remains open: RetryPolicy::max_backoff must not exceed 120 seconds, and engineers will not clear X-Retonr-Mode before 09:00 UTC with S\u{00F8}ren Lindqvist.",
        valid_candidate: "Incident INC-2026-1104 remains open: RetryPolicy::max_backoff must not exceed 120 seconds, and engineers will not clear X-Retonr-Mode before 09:00 UTC with S\u{00F8}ren Lindqvist.",
        source_claim: ClaimSpec {
            claim_label: "mc-06-valid",
            subject: "engineers",
            predicate: "clear_header",
            object: "X-Retonr-Mode",
            polarity: ClaimPolarity::Negated,
            modality: ClaimModality::Required,
        },
        planted_flips: CASE_6_FLIPS,
    },
    MeaningCheckCaseSpec {
        id: "mc-07-customer-credit-transfer",
        register: MeaningCheckRegister::PoliteCustomerNotice,
        source: "Having said that, please remember that your team cannot transfer credit \u{20AC}1,850 on ticket INV-2026-0419 past 2026-12-01 unless Ren\u{00E9}e Vasquez verifies BillingQueue::drain_deadletter.",
        valid_candidate: "Please remember that your team cannot transfer credit \u{20AC}1,850 on ticket INV-2026-0419 past 2026-12-01 unless Ren\u{00E9}e Vasquez verifies BillingQueue::drain_deadletter.",
        source_claim: ClaimSpec {
            claim_label: "mc-07-valid",
            subject: "team",
            predicate: "transfer_credit",
            object: "Renee_Vasquez",
            polarity: ClaimPolarity::Negated,
            modality: ClaimModality::Possible,
        },
        planted_flips: CASE_7_FLIPS,
    },
    MeaningCheckCaseSpec {
        id: "mc-08-advisory-offline-keys",
        register: MeaningCheckRegister::CautiousAdvisory,
        source: "In this day and age, teams must not share \"strict-offline\" keys from AuditTrail::verify_chain for INC-2026-1104 without Jos\u{00E9} Morales review during the 48 hours hold across regional staging hosts.",
        valid_candidate: "Teams must not share \"strict-offline\" keys from AuditTrail::verify_chain for INC-2026-1104 without Jos\u{00E9} Morales review during the 48 hours hold across regional staging hosts.",
        source_claim: ClaimSpec {
            claim_label: "mc-08-valid",
            subject: "teams",
            predicate: "share_keys",
            object: "AuditTrail::verify_chain",
            polarity: ClaimPolarity::Negated,
            modality: ClaimModality::Required,
        },
        planted_flips: CASE_8_FLIPS,
    },
];
