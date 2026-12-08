//! Concise user-facing descriptions for every editorial lint rule family.

use super::rules::RuleCatalog;

impl RuleCatalog {
    /// Returns a concise, neutral description of this rule family.
    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::PrefabricatedSceneSetting => "Prefabricated introductory scene-setting cliches.",
            Self::ContrastiveReframe => "Artificial contrastive reframing formulas.",
            Self::StackedTricolon => "Stacked tricolons and parallel list accumulation.",
            Self::PromotionalPuffery => "Promotional puffery and unsubstantiated superlatives.",
            Self::OrnamentalAbstraction => "Ornamental metaphorical abstractions.",
            Self::ReaderSegmentation => "Formulaic reader-segmentation cliches.",
            Self::PerformativeQuestionAnswer => {
                "Performative rhetorical question-and-answer pairs."
            }
            Self::EmptySignificance => "Empty claims of historic or pivotal significance.",
            Self::SummaryPileup => "Excessive density of summary markers (3+ occurrences).",
            Self::GenericPositiveClose => "Ungrounded generic optimistic endings.",
            Self::TransitionPileup => "Pile-up of transitional adverbs (3+ occurrences).",
            Self::PerformativeCollaboration => "Performative calls to embark on a journey.",
            Self::ConversationalResidue => "Conversational assistant openings and sign-offs.",
            Self::ThroatClearing => "Non-substantive throat-clearing preambles.",
            Self::CannedTransition => "Canned colloquial transition phrases.",
            Self::RepeatedConclusion => "Redundant repetition of conclusion statements.",
            Self::VagueAttribution => "Vague, unreferenced attribution formulas.",
            Self::RedundantQualifier => "Redundant modifying qualifiers.",
            Self::ExcessiveExclamation => "Repeated exclamation punctuation (!!!).",
            Self::ExcessiveDashDensity => "High density of em, en, or spaced double dashes.",
            Self::ExcessiveEmojiDensity => "High density of listed ornamental emoji.",
            Self::SycophanticAffirmation => "Sycophantic affirmation openers before the point.",
            Self::CarefulHedgeOpen => "Formulaic careful-hedge openers.",
            Self::AssistantCapabilityDisclaimer => "First-person assistant capability disclaimers.",
            Self::KeyTakeawayPackaging => "Packaged takeaway headers and callouts.",
            Self::EmptyBothSides => "Empty both-sides framing formulas.",
            Self::CasualDirectAddress => "Casual direct-address openers.",
            Self::CertaintyTheater => "Performative certainty emphasis markers.",
            Self::OfferedFollowups => "Assistant follow-up offers at the end of text.",
            Self::BreakdownMetaOpener => "Meta-openers announcing a breakdown.",
            Self::KnowledgeCutoffDisclaimer => "Model knowledge-cutoff disclaimers.",
            Self::SourceGapSpeculation => "Speculative filler around missing source details.",
            Self::CannedNotabilityBlurb => "Canned promotional notability blurbs.",
            Self::PlaceholderTemplateResidue => "Unfilled template placeholders like [Company].",
            Self::ScientificRegisterPadding => "Stock academic-register padding phrases.",
            Self::RoastAsidePadding => "Conversational aside padding.",
            Self::InlineBoldHeaderList => "Repeated inline bold-header list lead-ins.",
            Self::AssistantRoleDisclaimer => "First-person AI or assistant role disclaimers.",
            Self::EmptyItDepends => "Empty one-size-fits-all or it-depends closes.",
            Self::CircumlocutionPadding => "Wordy circumlocution phrases.",
            Self::HedgeStack => "Stacked hedging qualifiers.",
            Self::DisclaimerPileup => "Pile-up of canned disclaimers (2+ occurrences).",
            Self::AnaphoricOpenerRepetition => "Repeated anaphoric openers (3+ occurrences).",
            Self::VacuousDefinitionalOpener => "Vacuous definitional openers.",
            Self::RoadmapMetaSignposting => "Meta-signposting announcing upcoming sections.",
            Self::BulletLabelTautology => "Bullet labels that restate themselves.",
            Self::FalseConsensusMarker => "Unbacked false-consensus claims.",
        }
    }
}
