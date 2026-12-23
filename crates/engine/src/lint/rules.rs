//! Deterministic rule matching for editorial quality and anti-slop patterns.

use std::ops::Range;

use super::collector::FindingCollector;

use rewrite_types::EditorialFinding;

use super::slop_rules;
use super::style_rules;

/// Catalog of supported editorial rule identifiers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RuleCatalog {
    /// Prefabricated introductory scene-setting cliches.
    PrefabricatedSceneSetting,
    /// False or exaggerated contrastive reframes.
    ContrastiveReframe,
    /// Stacked tricolon lists and alliterative clusters.
    StackedTricolon,
    /// Unsubstantiated marketing superlatives and promotional puffery.
    PromotionalPuffery,
    /// Metaphorical ornamental abstractions.
    OrnamentalAbstraction,
    /// False reader segmentation formulas.
    ReaderSegmentation,
    /// Rhetorical question-answer pairs followed by buzzwords.
    PerformativeQuestionAnswer,
    /// Unsubstantiated claims of profound historical significance.
    EmptySignificance,
    /// Excessive piling-up of summary markers.
    SummaryPileup,
    /// Generic or ungrounded positive conclusions.
    GenericPositiveClose,
    /// Excessive consecutive sentence-initial transitional adverbs.
    TransitionPileup,
    /// Artificial calls for collaborative journeys.
    PerformativeCollaboration,
    /// Conversational residues like conversational openings or sign-offs.
    ConversationalResidue,
    /// Non-substantive throat-clearing preambles.
    ThroatClearing,
    /// Canned colloquial transitions.
    CannedTransition,
    /// Redundant repetition of full conclusion statements.
    RepeatedConclusion,
    /// Vague, unreferenced attribution formulas.
    VagueAttribution,
    /// Redundant modifying qualifiers.
    RedundantQualifier,
    /// Excessive exclamation marks.
    ExcessiveExclamation,
    /// Excessive dash punctuation density.
    ExcessiveDashDensity,
    /// Excessive emoji density.
    ExcessiveEmojiDensity,
    /// Sycophantic affirmation before the claim.
    SycophanticAffirmation,
    /// A careful-hedge opener before the claim.
    CarefulHedgeOpen,
    /// A first-person capability disclaimer.
    AssistantCapabilityDisclaimer,
    /// A packaged key-takeaway opener.
    KeyTakeawayPackaging,
    /// An empty both-sides frame.
    EmptyBothSides,
    /// Casual direct address in a finished note.
    CasualDirectAddress,
    /// A certainty-theater frame.
    CertaintyTheater,
    /// An offered follow-up the reader did not ask for.
    OfferedFollowups,
    /// A meta breakdown opener.
    BreakdownMetaOpener,
    /// A knowledge-cutoff disclaimer.
    KnowledgeCutoffDisclaimer,
    /// Speculation that fills a missing source.
    SourceGapSpeculation,
    /// A canned notability blurb.
    CannedNotabilityBlurb,
    /// Leftover paired template placeholders.
    PlaceholderTemplateResidue,
    /// Scientific-register padding.
    ScientificRegisterPadding,
    /// A roast aside before the claim.
    RoastAsidePadding,
    /// A decorative bold header that restates its label.
    InlineBoldHeaderList,
    /// An assistant role disclaimer.
    AssistantRoleDisclaimer,
    /// An empty it-depends scaffold.
    EmptyItDepends,
    /// A circumlocution in place of a direct clause.
    CircumlocutionPadding,
    /// Stacked hedges on one claim.
    HedgeStack,
    /// A pileup of canned disclaimers.
    DisclaimerPileup,
    /// Repeated anaphoric sentence openers.
    AnaphoricOpenerRepetition,
    /// A vacuous definitional opener.
    VacuousDefinitionalOpener,
    /// A roadmap meta-signpost.
    RoadmapMetaSignposting,
    /// A label that restates itself.
    BulletLabelTautology,
    /// A false consensus marker.
    FalseConsensusMarker,
}

impl RuleCatalog {
    /// Returns the stable string identifier for this rule.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::PrefabricatedSceneSetting => "prefabricated_scene_setting",
            Self::ContrastiveReframe => "contrastive_reframe",
            Self::StackedTricolon => "stacked_tricolon",
            Self::PromotionalPuffery => "promotional_puffery",
            Self::OrnamentalAbstraction => "ornamental_abstraction",
            Self::ReaderSegmentation => "reader_segmentation",
            Self::PerformativeQuestionAnswer => "performative_question_answer",
            Self::EmptySignificance => "empty_significance",
            Self::SummaryPileup => "summary_pileup",
            Self::GenericPositiveClose => "generic_positive_close",
            Self::TransitionPileup => "transition_pileup",
            Self::PerformativeCollaboration => "performative_collaboration",
            Self::ConversationalResidue => "conversational_residue",
            Self::ThroatClearing => "throat_clearing",
            Self::CannedTransition => "canned_transition",
            Self::RepeatedConclusion => "repeated_conclusion",
            Self::VagueAttribution => "vague_attribution",
            Self::RedundantQualifier => "redundant_qualifier",
            Self::ExcessiveExclamation => "excessive_exclamation",
            Self::ExcessiveDashDensity => "excessive_dash_density",
            Self::ExcessiveEmojiDensity => "excessive_emoji_density",
            Self::SycophanticAffirmation => "sycophantic_affirmation",
            Self::CarefulHedgeOpen => "careful_hedge_open",
            Self::AssistantCapabilityDisclaimer => "assistant_capability_disclaimer",
            Self::KeyTakeawayPackaging => "key_takeaway_packaging",
            Self::EmptyBothSides => "empty_both_sides",
            Self::CasualDirectAddress => "casual_direct_address",
            Self::CertaintyTheater => "certainty_theater",
            Self::OfferedFollowups => "offered_followups",
            Self::BreakdownMetaOpener => "breakdown_meta_opener",
            Self::KnowledgeCutoffDisclaimer => "knowledge_cutoff_disclaimer",
            Self::SourceGapSpeculation => "source_gap_speculation",
            Self::CannedNotabilityBlurb => "canned_notability_blurb",
            Self::PlaceholderTemplateResidue => "placeholder_template_residue",
            Self::ScientificRegisterPadding => "scientific_register_padding",
            Self::RoastAsidePadding => "roast_aside_padding",
            Self::InlineBoldHeaderList => "inline_bold_header_list",
            Self::AssistantRoleDisclaimer => "assistant_role_disclaimer",
            Self::EmptyItDepends => "empty_it_depends",
            Self::CircumlocutionPadding => "circumlocution_padding",
            Self::HedgeStack => "hedge_stack",
            Self::DisclaimerPileup => "disclaimer_pileup",
            Self::AnaphoricOpenerRepetition => "anaphoric_opener_repetition",
            Self::VacuousDefinitionalOpener => "vacuous_definitional_opener",
            Self::RoadmapMetaSignposting => "roadmap_meta_signposting",
            Self::BulletLabelTautology => "bullet_label_tautology",
            Self::FalseConsensusMarker => "false_consensus_marker",
        }
    }

    /// Every catalog family, in matcher order.
    pub const ALL: [Self; 47] = [
        Self::PrefabricatedSceneSetting,
        Self::ContrastiveReframe,
        Self::StackedTricolon,
        Self::PromotionalPuffery,
        Self::OrnamentalAbstraction,
        Self::ReaderSegmentation,
        Self::PerformativeQuestionAnswer,
        Self::EmptySignificance,
        Self::SummaryPileup,
        Self::GenericPositiveClose,
        Self::TransitionPileup,
        Self::PerformativeCollaboration,
        Self::ConversationalResidue,
        Self::ThroatClearing,
        Self::CannedTransition,
        Self::RepeatedConclusion,
        Self::VagueAttribution,
        Self::RedundantQualifier,
        Self::ExcessiveExclamation,
        Self::ExcessiveDashDensity,
        Self::ExcessiveEmojiDensity,
        Self::SycophanticAffirmation,
        Self::CarefulHedgeOpen,
        Self::AssistantCapabilityDisclaimer,
        Self::KeyTakeawayPackaging,
        Self::EmptyBothSides,
        Self::CasualDirectAddress,
        Self::CertaintyTheater,
        Self::OfferedFollowups,
        Self::BreakdownMetaOpener,
        Self::KnowledgeCutoffDisclaimer,
        Self::SourceGapSpeculation,
        Self::CannedNotabilityBlurb,
        Self::PlaceholderTemplateResidue,
        Self::ScientificRegisterPadding,
        Self::RoastAsidePadding,
        Self::InlineBoldHeaderList,
        Self::AssistantRoleDisclaimer,
        Self::EmptyItDepends,
        Self::CircumlocutionPadding,
        Self::HedgeStack,
        Self::DisclaimerPileup,
        Self::AnaphoricOpenerRepetition,
        Self::VacuousDefinitionalOpener,
        Self::RoadmapMetaSignposting,
        Self::BulletLabelTautology,
        Self::FalseConsensusMarker,
    ];
}

/// Applies all rule checks against input text.
#[must_use]
pub fn apply_all_rules(text: &str) -> Vec<EditorialFinding> {
    collect_rules(text, usize::MAX, None).into_findings()
}

pub(super) fn apply_rules_except(text: &str, excluded: RuleCatalog) -> Vec<EditorialFinding> {
    collect_rules(text, usize::MAX, Some(excluded)).into_findings()
}

pub(super) fn apply_bounded_rules(
    text: &str,
    maximum: usize,
) -> Result<Vec<EditorialFinding>, super::FindingLimitExceeded> {
    collect_rules(text, maximum, None).finish()
}

pub(super) fn apply_capped_rules(text: &str, maximum: usize) -> Vec<EditorialFinding> {
    collect_rules(text, maximum, None).into_findings()
}

fn collect_rules(text: &str, maximum: usize, excluded: Option<RuleCatalog>) -> FindingCollector {
    let quotes = quoted_spans(text);
    let mut findings = FindingCollector::new(text, maximum);
    collect_slop(text, &quotes, &mut findings, excluded);
    if !findings.exceeded() {
        collect_style(text, &quotes, &mut findings, excluded);
    }
    findings
}

fn enabled(excluded: Option<RuleCatalog>, rule: RuleCatalog) -> bool {
    excluded != Some(rule)
}

fn collect_slop(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
    excluded: Option<RuleCatalog>,
) {
    if enabled(excluded, RuleCatalog::PrefabricatedSceneSetting) {
        slop_rules::check_prefabricated_scene_setting(text, quotes, findings);
    }
    if enabled(excluded, RuleCatalog::ContrastiveReframe) {
        slop_rules::check_contrastive_reframe(text, quotes, findings);
    }
    if enabled(excluded, RuleCatalog::StackedTricolon) {
        slop_rules::check_stacked_tricolon(text, quotes, findings);
    }
    if enabled(excluded, RuleCatalog::PromotionalPuffery) {
        slop_rules::check_promotional_puffery(text, quotes, findings);
    }
    if enabled(excluded, RuleCatalog::OrnamentalAbstraction) {
        slop_rules::check_ornamental_abstraction(text, quotes, findings);
    }
    if enabled(excluded, RuleCatalog::ReaderSegmentation) {
        slop_rules::check_reader_segmentation(text, quotes, findings);
    }
    if enabled(excluded, RuleCatalog::PerformativeQuestionAnswer) {
        slop_rules::check_performative_question_answer(text, quotes, findings);
    }
    if enabled(excluded, RuleCatalog::EmptySignificance) {
        slop_rules::check_empty_significance(text, quotes, findings);
    }
    if enabled(excluded, RuleCatalog::SummaryPileup) {
        slop_rules::check_summary_pileup(text, quotes, findings);
    }
    if enabled(excluded, RuleCatalog::GenericPositiveClose) {
        slop_rules::check_generic_positive_close(text, quotes, findings);
    }
    if enabled(excluded, RuleCatalog::TransitionPileup) {
        slop_rules::check_transition_pileup(text, quotes, findings);
    }
    if enabled(excluded, RuleCatalog::PerformativeCollaboration) {
        slop_rules::check_performative_collaboration(text, quotes, findings);
    }
}

fn collect_style(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
    excluded: Option<RuleCatalog>,
) {
    if enabled(excluded, RuleCatalog::ConversationalResidue) {
        style_rules::check_conversational_residue(text, quotes, findings);
    }
    if enabled(excluded, RuleCatalog::ThroatClearing) {
        style_rules::check_throat_clearing(text, quotes, findings);
    }
    super::residue::check_folded_residue(text, quotes, findings, excluded);
    if enabled(excluded, RuleCatalog::CannedTransition) {
        style_rules::check_canned_transition(text, quotes, findings);
    }
    if enabled(excluded, RuleCatalog::RepeatedConclusion) {
        style_rules::check_repeated_conclusion(text, quotes, findings);
    }
    if enabled(excluded, RuleCatalog::VagueAttribution) {
        style_rules::check_vague_attribution(text, quotes, findings);
    }
    if enabled(excluded, RuleCatalog::RedundantQualifier) {
        style_rules::check_redundant_qualifier(text, quotes, findings);
    }
    if enabled(excluded, RuleCatalog::ExcessiveExclamation) {
        style_rules::check_excessive_exclamation(text, quotes, findings);
    }
    if enabled(excluded, RuleCatalog::ExcessiveDashDensity) {
        style_rules::check_excessive_dash_density(text, quotes, findings);
    }
    if enabled(excluded, RuleCatalog::ExcessiveEmojiDensity) {
        style_rules::check_excessive_emoji_density(text, quotes, findings);
    }
    super::impression::check_impression_rules(text, quotes, findings, excluded);
    super::prose::check_prose_rules(text, quotes, findings, excluded);
}

pub(crate) fn quoted_spans(text: &str) -> Vec<Range<usize>> {
    let mut spans = Vec::new();
    let mut in_ascii = None;
    let mut in_curly = None;
    for (idx, ch) in text.char_indices() {
        if ch == '"' {
            if let Some(start) = in_ascii.take() {
                spans.push(start..idx + ch.len_utf8());
            } else {
                in_ascii = Some(idx);
            }
        } else if ch == '\u{201C}' {
            in_curly = Some(idx);
        } else if ch == '\u{201D}'
            && let Some(start) = in_curly.take()
        {
            spans.push(start..idx + ch.len_utf8());
        }
    }
    spans.sort_by_key(|span| span.start);
    let mut maximum_end = 0;
    for span in &mut spans {
        maximum_end = maximum_end.max(span.end);
        span.end = maximum_end;
    }
    spans
}

pub(crate) fn is_inside_quotes(start: usize, end: usize, quotes: &[Range<usize>]) -> bool {
    let index = quotes.partition_point(|span| span.start <= start);
    index > 0 && end <= quotes[index - 1].end
}

pub(crate) fn add_exact_matches(
    text: &str,
    quotes: &[Range<usize>],
    findings: &mut FindingCollector,
    rule: RuleCatalog,
    pattern: &str,
    message: &str,
) {
    for (occurrence, (pos, _)) in text.match_indices(pattern).enumerate() {
        if findings.exceeded() {
            return;
        }
        if !is_inside_quotes(pos, pos + pattern.len(), quotes) {
            push_finding(
                findings,
                text,
                rule,
                pattern,
                pos,
                u16::try_from(occurrence).unwrap_or(u16::MAX),
                message,
            );
        }
    }
}

pub(crate) fn add_finding(
    findings: &mut FindingCollector,
    text: &str,
    rule: RuleCatalog,
    evidence: &str,
    match_start: usize,
    message: &str,
) {
    let occurrence = count_previous_occurrences(text, evidence, match_start);
    push_finding(
        findings,
        text,
        rule,
        evidence,
        match_start,
        occurrence,
        message,
    );
}

pub(crate) fn push_finding(
    findings: &mut FindingCollector,
    text: &str,
    rule: RuleCatalog,
    evidence: &str,
    match_start: usize,
    occurrence: u16,
    message: &str,
) {
    let mut finding = EditorialFinding::new(rule.id(), evidence, occurrence, message);
    finding.span = findings.locate(
        text,
        match_start,
        match_start.saturating_add(evidence.len()),
    );
    finding.action = Some(super::actions::propose_action(
        text,
        rule.id(),
        evidence,
        finding.span,
    ));
    findings.push(finding);
}

fn count_previous_occurrences(text: &str, evidence: &str, match_start: usize) -> u16 {
    let mut count = 0_u16;
    let mut offset = 0;
    while let Some(pos) = text[offset..].find(evidence) {
        let abs_pos = offset + pos;
        if abs_pos >= match_start {
            break;
        }
        count = count.saturating_add(1);
        offset = abs_pos + evidence.len();
    }
    count
}
