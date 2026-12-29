//! Frozen original synthetic passage set for Issue #195 across three registers
//! (`report`, `email`, and `fiction`) and all matched editorial control classes.
//!
//! Author identity is intentionally absent from every passage label.

use super::{BriefContext, PassageCaseKind, Register};

/// One original synthetic passage record in the frozen Issue #195 evaluation set.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RedundantExplanationPassage {
    /// Stable redacted passage identifier (holds no author identity).
    pub passage_id: &'static str,
    /// Editorial register of this passage.
    pub register: Register,
    /// Matched editorial case class (`(a)-(e)`, clean exposition, or technical definition).
    pub case_kind: PassageCaseKind,
    /// Brief context under which provisional review applicability is evaluated.
    pub brief: BriefContext,
    /// Original synthetic passage text (never echoed into redacted JSON reports).
    pub text: &'static str,
}

const REPORT_BRIEF: BriefContext = BriefContext {
    register: Register::Report,
    allow_separate_audience_recap: true,
    preserve_intentional_refrain: false,
    reader_has_baseline_context: true,
};

const EMAIL_BRIEF: BriefContext = BriefContext {
    register: Register::Email,
    allow_separate_audience_recap: true,
    preserve_intentional_refrain: false,
    reader_has_baseline_context: true,
};

const FICTION_BRIEF: BriefContext = BriefContext {
    register: Register::Fiction,
    allow_separate_audience_recap: false,
    preserve_intentional_refrain: true,
    reader_has_baseline_context: true,
};

/// Returns the frozen 24-passage synthetic evaluation set for Issue #195
/// (8 matched passages in each of `report`, `email`, and `fiction`: 2 positive
/// redundant explanations and 6 negative controls per register).
#[must_use]
pub fn builtin_redundant_explanation_passages() -> Vec<RedundantExplanationPassage> {
    let mut passages = Vec::with_capacity(24);
    passages.extend(report_passages());
    passages.extend(email_passages());
    passages.extend(fiction_passages());
    passages
}

fn report_passages() -> [RedundantExplanationPassage; 8] {
    [
        // --- REPORT REGISTER (8 passages: 2 positives, 6 negative controls) ---
        RedundantExplanationPassage {
            passage_id: "report_redundant_cue_01",
            register: Register::Report,
            case_kind: PassageCaseKind::RedundantExplanation,
            brief: REPORT_BRIEF,
            text: "The nightly backup archive failed checksum verification on node four before replication began. In other words, the nightly backup archive on node four failed checksum verification prior to replication.",
        },
        RedundantExplanationPassage {
            passage_id: "report_redundant_restatement_02",
            register: Register::Report,
            case_kind: PassageCaseKind::RedundantExplanation,
            brief: REPORT_BRIEF,
            text: "Quarterly warehouse shipments slowed after regional port cranes stalled for repairs. Regional warehouse shipments slowed because port cranes stalled for repairs during the quarter.",
        },
        RedundantExplanationPassage {
            passage_id: "report_qualification_01",
            register: Register::Report,
            case_kind: PassageCaseKind::NecessaryQualification,
            brief: REPORT_BRIEF,
            text: "The nightly backup archive failed checksum verification on node four before replication began. However, nodes one through three completed verification within 12 minutes without packet loss.",
        },
        RedundantExplanationPassage {
            passage_id: "report_refrain_01",
            register: Register::Report,
            case_kind: PassageCaseKind::IntentionalRefrain,
            brief: REPORT_BRIEF,
            text: "Verify every checksum before release. Verify every checksum before release.",
        },
        RedundantExplanationPassage {
            passage_id: "report_audience_recap_01",
            register: Register::Report,
            case_kind: PassageCaseKind::AudienceRecap,
            brief: REPORT_BRIEF,
            text: "The nightly backup archive failed checksum verification on node four before replication began. For finance reviewers skipping the engineering trace, the outage triggered zero billing adjustments.",
        },
        RedundantExplanationPassage {
            passage_id: "report_quoted_01",
            register: Register::Report,
            case_kind: PassageCaseKind::QuotedOrAttributed,
            brief: REPORT_BRIEF,
            text: "The nightly backup archive failed checksum verification on node four before replication began. The auditor wrote, \"In other words, the nightly backup archive failed checksum verification before replication.\"",
        },
        RedundantExplanationPassage {
            passage_id: "report_clean_exposition_01",
            register: Register::Report,
            case_kind: PassageCaseKind::CleanExposition,
            brief: REPORT_BRIEF,
            text: "The regional warehouse completed its annual inventory audit on Tuesday morning. Receiving teams then rebalanced pallet slots across aisles three and seven.",
        },
        RedundantExplanationPassage {
            passage_id: "report_technical_def_01",
            register: Register::Report,
            case_kind: PassageCaseKind::TechnicalDefinition,
            brief: REPORT_BRIEF,
            text: "The recovery plan tracks mean time to detect across every cluster shard. Mean time to detect is defined as the elapsed interval between fault injection and operator alert.",
        },
    ]
}

fn email_passages() -> [RedundantExplanationPassage; 8] {
    [
        // --- EMAIL REGISTER (8 passages: 2 positives, 6 negative controls) ---
        RedundantExplanationPassage {
            passage_id: "email_redundant_cue_01",
            register: Register::Email,
            case_kind: PassageCaseKind::RedundantExplanation,
            brief: EMAIL_BRIEF,
            text: "Please freeze vendor invoice approvals until Thursday afternoon while accounting reconciles the ledger. Put simply, freeze vendor invoice approvals until Thursday afternoon while accounting reconciles the ledger.",
        },
        RedundantExplanationPassage {
            passage_id: "email_redundant_restatement_02",
            register: Register::Email,
            case_kind: PassageCaseKind::RedundantExplanation,
            brief: EMAIL_BRIEF,
            text: "Our onboarding team moved the workshop from room ten to the auditorium so guests have seating. The onboarding workshop moved from room ten to the auditorium for guest seating.",
        },
        RedundantExplanationPassage {
            passage_id: "email_qualification_01",
            register: Register::Email,
            case_kind: PassageCaseKind::NecessaryQualification,
            brief: EMAIL_BRIEF,
            text: "Please freeze vendor invoice approvals until Thursday afternoon while accounting reconciles the ledger. Except for urgent cold-storage freight bills under 500 dollars, hold all outbound transfers.",
        },
        RedundantExplanationPassage {
            passage_id: "email_refrain_01",
            register: Register::Email,
            case_kind: PassageCaseKind::IntentionalRefrain,
            brief: EMAIL_BRIEF,
            text: "No deploy without a rollback plan. No deploy without a rollback plan.",
        },
        RedundantExplanationPassage {
            passage_id: "email_audience_recap_01",
            register: Register::Email,
            case_kind: PassageCaseKind::AudienceRecap,
            brief: EMAIL_BRIEF,
            text: "Please freeze vendor invoice approvals until Thursday afternoon while accounting reconciles the ledger. Summary for operations: warehouse deliveries continue normally during the accounting freeze.",
        },
        RedundantExplanationPassage {
            passage_id: "email_quoted_01",
            register: Register::Email,
            case_kind: PassageCaseKind::QuotedOrAttributed,
            brief: EMAIL_BRIEF,
            text: "Please freeze vendor invoice approvals until Thursday afternoon while accounting reconciles the ledger. According to procurement policy, vendor invoice approvals freeze during ledger reconciliation.",
        },
        RedundantExplanationPassage {
            passage_id: "email_clean_exposition_01",
            register: Register::Email,
            case_kind: PassageCaseKind::CleanExposition,
            brief: EMAIL_BRIEF,
            text: "Thanks for sending the updated catering headcount before noon. I reserved the side courtyard and confirmed microphone batteries with facilities.",
        },
        RedundantExplanationPassage {
            passage_id: "email_technical_def_01",
            register: Register::Email,
            case_kind: PassageCaseKind::TechnicalDefinition,
            brief: EMAIL_BRIEF,
            text: "We switched the calendar feed to RFC 5545 recurrence tokens this morning. RFC 5545 refers to the standard iCalendar serialization format used by desktop mail clients.",
        },
    ]
}

fn fiction_passages() -> [RedundantExplanationPassage; 8] {
    [
        // --- FICTION REGISTER (8 passages: 2 positives, 6 negative controls) ---
        RedundantExplanationPassage {
            passage_id: "fiction_redundant_cue_01",
            register: Register::Fiction,
            case_kind: PassageCaseKind::RedundantExplanation,
            brief: FICTION_BRIEF,
            text: "Mara left the brass compass behind on the harbor bench when the ferry horn blew. This shows that Mara deliberately left the brass compass on the harbor bench as the ferry departed.",
        },
        RedundantExplanationPassage {
            passage_id: "fiction_redundant_restatement_02",
            register: Register::Fiction,
            case_kind: PassageCaseKind::RedundantExplanation,
            brief: FICTION_BRIEF,
            text: "The lantern chimney blackened after damp cedar shavings smoldered inside the stove overnight. Damp cedar shavings smoldered inside the stove overnight and blackened the lantern chimney.",
        },
        RedundantExplanationPassage {
            passage_id: "fiction_qualification_01",
            register: Register::Fiction,
            case_kind: PassageCaseKind::NecessaryQualification,
            brief: FICTION_BRIEF,
            text: "Mara left the brass compass behind on the harbor bench when the ferry horn blew. Still, she kept the folded tide chart tucked inside her wool coat pocket.",
        },
        RedundantExplanationPassage {
            passage_id: "fiction_refrain_01",
            register: Register::Fiction,
            case_kind: PassageCaseKind::IntentionalRefrain,
            brief: FICTION_BRIEF,
            text: "The kettle hissed, the floorboards creaked, and nobody answered the door. Nobody answered the door.",
        },
        RedundantExplanationPassage {
            passage_id: "fiction_audience_recap_01",
            register: Register::Fiction,
            case_kind: PassageCaseKind::AudienceRecap,
            brief: FICTION_BRIEF,
            text: "Mara left the brass compass behind on the harbor bench when the ferry horn blew. For readers skipping ahead from chapter two, the compass carried her brother's harbor bearings.",
        },
        RedundantExplanationPassage {
            passage_id: "fiction_quoted_01",
            register: Register::Fiction,
            case_kind: PassageCaseKind::QuotedOrAttributed,
            brief: FICTION_BRIEF,
            text: "Mara left the brass compass behind on the harbor bench when the ferry horn blew. She replied, \"In other words, I left the brass compass on the harbor bench on purpose.\"",
        },
        RedundantExplanationPassage {
            passage_id: "fiction_clean_exposition_01",
            register: Register::Fiction,
            case_kind: PassageCaseKind::CleanExposition,
            brief: FICTION_BRIEF,
            text: "Rain rattled against the boathouse shutters while the tide climbed the stone steps. Tomas coiled the mooring line around an iron cleat and locked the shed.",
        },
        RedundantExplanationPassage {
            passage_id: "fiction_technical_def_01",
            register: Register::Fiction,
            case_kind: PassageCaseKind::TechnicalDefinition,
            brief: FICTION_BRIEF,
            text: "The harbormaster logged a three-knot ebb across the outer breakwater channel. Ebb tide denotes the outgoing tidal current moving seaward after high water.",
        },
    ]
}
