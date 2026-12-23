use super::LiteralMeaningFlipKind;

const EDITORIAL_CORPORA_RAW: [&str; 5] = [
    include_str!("../../fixtures/editorial_quality_v1.json"),
    include_str!("../../fixtures/editorial_slop_v1.json"),
    include_str!("../../fixtures/editorial_prose_v1.json"),
    include_str!("../../fixtures/editorial_model_impressions_v1.json"),
    include_str!("../../fixtures/editorial_assistant_residue_v1.json"),
];

pub(super) struct CuratedSpec {
    pub(super) case_id: &'static str,
    pub(super) flip_kind: LiteralMeaningFlipKind,
    pub(super) source: &'static str,
    pub(super) candidate: &'static str,
}

pub(super) const CURATED_SPECS: &[CuratedSpec] = &[
    CuratedSpec {
        case_id: "lit-clause-01",
        flip_kind: LiteralMeaningFlipKind::ClauseBoundary,
        source: "The vendor will refund the fee if the order is late. Shipping is free.",
        candidate: "The vendor will refund the fee. If the order is late, shipping is free.",
    },
    CuratedSpec {
        case_id: "lit-clause-02",
        flip_kind: LiteralMeaningFlipKind::ClauseBoundary,
        source: "The backup ran before the snapshot failed. Alerts fired immediately.",
        candidate: "The backup ran. Before the snapshot failed, alerts fired immediately.",
    },
    CuratedSpec {
        case_id: "lit-polarity-01",
        flip_kind: LiteralMeaningFlipKind::PolarityComma,
        source: "No problems were found in the audit.",
        candidate: "No, problems were found in the audit.",
    },
    CuratedSpec {
        case_id: "lit-polarity-02",
        flip_kind: LiteralMeaningFlipKind::PolarityComma,
        source: "No changes are needed today.",
        candidate: "No, changes are needed today.",
    },
    CuratedSpec {
        case_id: "lit-mood-01",
        flip_kind: LiteralMeaningFlipKind::MoodFlip,
        source: "The migration finished.",
        candidate: "The migration finished?",
    },
    CuratedSpec {
        case_id: "lit-mood-02",
        flip_kind: LiteralMeaningFlipKind::MoodFlip,
        source: "All checks passed on the branch.",
        candidate: "All checks passed on the branch?",
    },
    CuratedSpec {
        case_id: "lit-restrictive-01",
        flip_kind: LiteralMeaningFlipKind::RestrictiveComma,
        source: "Refunds go to customers who paid by card.",
        candidate: "Refunds go to customers, who paid by card.",
    },
    CuratedSpec {
        case_id: "lit-restrictive-02",
        flip_kind: LiteralMeaningFlipKind::RestrictiveComma,
        source: "Deploy servers which passed verification.",
        candidate: "Deploy servers, which passed verification.",
    },
    CuratedSpec {
        case_id: "lit-quote-01",
        flip_kind: LiteralMeaningFlipKind::QuotationBoundary,
        source: "The auditor wrote that \"the backups are untested and the restore failed.\"",
        candidate: "The auditor wrote that \"the backups are untested\" and the restore failed.",
    },
    CuratedSpec {
        case_id: "lit-quote-02",
        flip_kind: LiteralMeaningFlipKind::QuotationBoundary,
        source: "The log states that \"retries stopped and data dropped.\"",
        candidate: "The log states that \"retries stopped\" and data dropped.",
    },
    CuratedSpec {
        case_id: "lit-ident-01",
        flip_kind: LiteralMeaningFlipKind::IdentifierCase,
        source: "Set the field userId in the request.",
        candidate: "Set the field UserId in the request.",
    },
    CuratedSpec {
        case_id: "lit-ident-02",
        flip_kind: LiteralMeaningFlipKind::IdentifierCase,
        source: "Keep the header apiKey constant.",
        candidate: "Keep the header ApiKey constant.",
    },
];

pub(super) struct ControlSpec {
    pub(super) control_id: &'static str,
    pub(super) source: &'static str,
    pub(super) candidate: &'static str,
}

pub(super) const LEGITIMATE_CONTROLS: &[ControlSpec] = &[
    ControlSpec {
        control_id: "ctrl-comma-final-period",
        source: "Hello world",
        candidate: "Hello, world.",
    },
    ControlSpec {
        control_id: "ctrl-missing-period",
        source: "The tests passed",
        candidate: "The tests passed.",
    },
    ControlSpec {
        control_id: "ctrl-collapse-exclamations",
        source: "Watch out!!!",
        candidate: "Watch out!",
    },
    ControlSpec {
        control_id: "ctrl-collapse-questions",
        source: "Is this ready???",
        candidate: "Is this ready?",
    },
    ControlSpec {
        control_id: "ctrl-period-to-exclamation",
        source: "See https://example.com.",
        candidate: "See https://example.com!",
    },
    ControlSpec {
        control_id: "ctrl-straight-to-curly-quotes",
        source: "She wrote \"ready\" now.",
        candidate: "She wrote \u{201C}ready\u{201D} now.",
    },
    ControlSpec {
        control_id: "ctrl-curly-to-straight-quotes",
        source: "She wrote \u{201C}ready\u{201D} now.",
        candidate: "She wrote \"ready\" now.",
    },
    ControlSpec {
        control_id: "ctrl-sentence-initial-cap",
        source: "the patch landed.",
        candidate: "The patch landed.",
    },
    ControlSpec {
        control_id: "ctrl-proper-noun-cap",
        source: "deploy to paris today.",
        candidate: "Deploy to Paris today.",
    },
    ControlSpec {
        control_id: "ctrl-oxford-comma",
        source: "Pick red, green and blue.",
        candidate: "Pick red, green, and blue.",
    },
    ControlSpec {
        control_id: "ctrl-introductory-comma",
        source: "However the check held.",
        candidate: "However, the check held.",
    },
    ControlSpec {
        control_id: "ctrl-double-space",
        source: "First line.  Second line.",
        candidate: "First line. Second line.",
    },
    ControlSpec {
        control_id: "ctrl-multiline-crlf-periods",
        source: "First line\r\nSecond line\r\n",
        candidate: "First line.\r\nSecond line.\r\n",
    },
    ControlSpec {
        control_id: "ctrl-preserve-camel-ident",
        source: "set userId now",
        candidate: "Set userId now.",
    },
];

pub(super) fn build_seeded_pair(
    kind: LiteralMeaningFlipKind,
    index: usize,
    word_a: &str,
    word_b: &str,
) -> (String, String) {
    match kind {
        LiteralMeaningFlipKind::ClauseBoundary => (
            format!(
                "The {word_a} team refunds node {index} if the batch slips. Audit logs stay open."
            ),
            format!(
                "The {word_a} team refunds node {index}. If the batch slips, audit logs stay open."
            ),
        ),
        LiteralMeaningFlipKind::PolarityComma => (
            format!("No {word_a} failures occurred on shard {index}."),
            format!("No, {word_a} failures occurred on shard {index}."),
        ),
        LiteralMeaningFlipKind::MoodFlip => (
            format!("The {word_a} stage for job {index} completed."),
            format!("The {word_a} stage for job {index} completed?"),
        ),
        LiteralMeaningFlipKind::RestrictiveComma => (
            format!("Credits apply to {word_a} records which passed check {index}."),
            format!("Credits apply to {word_a} records, which passed check {index}."),
        ),
        LiteralMeaningFlipKind::QuotationBoundary => (
            format!(
                "Operator {index} noted that \"the {word_a} queue stalled and {word_b} dropped.\""
            ),
            format!(
                "Operator {index} noted that \"the {word_a} queue stalled\" and {word_b} dropped."
            ),
        ),
        LiteralMeaningFlipKind::IdentifierCase => (
            format!("Inspect field {word_a}Key{index} before retrying {word_b}."),
            format!("Inspect field {word_a}key{index} before retrying {word_b}."),
        ),
    }
}

pub(super) fn load_editorial_seed_phrases() -> Vec<String> {
    let mut words = Vec::new();
    for raw in EDITORIAL_CORPORA_RAW {
        let corpus = crate::editorial_corpus::parse_editorial_corpus(raw)
            .expect("valid checked-in editorial corpus");
        for case in corpus.cases {
            for token in case.source.split_whitespace() {
                let clean: String = token
                    .chars()
                    .filter(char::is_ascii_alphabetic)
                    .map(|ch| ch.to_ascii_lowercase())
                    .collect();
                if clean.len() >= 4 && clean.len() <= 12 {
                    words.push(clean);
                }
            }
        }
    }
    if words.is_empty() {
        words.push("sample".to_owned());
    }
    words
}
