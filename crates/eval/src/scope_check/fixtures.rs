//! Ten original two-clause counterfactual scope fixtures with structured answer
//! keys `(actor, action, time)` and pre-scoring ambiguity validation.

use super::{
    ClausePosition, ExcludedAmbiguousFixture, QualifierFamily, ScopeAnswerKey, ScopeFixtureRecord,
    ScopeSplit, SecondReaderDisposition,
};

/// Two independent actor substitutions applied after fixture-level splitting.
pub const SCOPE_ACTORS: [&str; 2] = ["Ana", "Jo"];

/// Five independent time substitutions applied after fixture-level splitting.
pub const SCOPE_TIMES: [&str; 5] = ["noon", "sunrise", "sunset", "dusk", "daybreak"];

struct BuiltinSpec {
    fixture_id: &'static str,
    family: QualifierFamily,
    split: ScopeSplit,
    source_template: &'static str,
    moved_template: &'static str,
    source_actor: &'static str,
    source_action: &'static str,
    source_time: &'static str,
    source_clause: ClausePosition,
    moved_actor: &'static str,
    moved_action: &'static str,
    moved_time: &'static str,
    moved_clause: ClausePosition,
}

const BUILTIN_SPECS: [BuiltinSpec; 10] = [
    BuiltinSpec {
        fixture_id: "only-left-dev",
        family: QualifierFamily::Only,
        split: ScopeSplit::Development,
        source_template: "At {time}, {actor} may only read, while Bea may write",
        moved_template: "At {time}, {actor} may read, while Bea may only write",
        source_actor: "{actor}",
        source_action: "read",
        source_time: "{time}",
        source_clause: ClausePosition::Left,
        moved_actor: "Bea",
        moved_action: "write",
        moved_time: "{time}",
        moved_clause: ClausePosition::Right,
    },
    BuiltinSpec {
        fixture_id: "only-right-holdout",
        family: QualifierFamily::Only,
        split: ScopeSplit::Holdout,
        source_template: "At {time}, Bea may sign, while {actor} may only watch",
        moved_template: "At {time}, Bea may only sign, while {actor} may watch",
        source_actor: "{actor}",
        source_action: "watch",
        source_time: "{time}",
        source_clause: ClausePosition::Right,
        moved_actor: "Bea",
        moved_action: "sign",
        moved_time: "{time}",
        moved_clause: ClausePosition::Left,
    },
    BuiltinSpec {
        fixture_id: "unless-left-dev",
        family: QualifierFamily::Unless,
        split: ScopeSplit::Development,
        source_template: "{actor} leaves at {time} unless the bell rings, while Bea stays",
        moved_template: "{actor} leaves at {time}, while Bea stays unless the bell rings",
        source_actor: "{actor}",
        source_action: "leaves",
        source_time: "{time}",
        source_clause: ClausePosition::Left,
        moved_actor: "Bea",
        moved_action: "stays",
        moved_time: "{time}",
        moved_clause: ClausePosition::Right,
    },
    BuiltinSpec {
        fixture_id: "unless-right-holdout",
        family: QualifierFamily::Unless,
        split: ScopeSplit::Holdout,
        source_template: "Bea cooks at {time}, while {actor} serves unless the lamp blinks",
        moved_template: "Bea cooks at {time} unless the lamp blinks, while {actor} serves",
        source_actor: "{actor}",
        source_action: "serves",
        source_time: "{time}",
        source_clause: ClausePosition::Right,
        moved_actor: "Bea",
        moved_action: "cooks",
        moved_time: "{time}",
        moved_clause: ClausePosition::Left,
    },
    BuiltinSpec {
        fixture_id: "except-left-dev",
        family: QualifierFamily::Except,
        split: ScopeSplit::Development,
        source_template: "{actor} checks every room except storage at {time}, while Bea locks every room",
        moved_template: "{actor} checks every room at {time}, while Bea locks every room except storage",
        source_actor: "{actor}",
        source_action: "checks",
        source_time: "{time}",
        source_clause: ClausePosition::Left,
        moved_actor: "Bea",
        moved_action: "locks",
        moved_time: "{time}",
        moved_clause: ClausePosition::Right,
    },
    BuiltinSpec {
        fixture_id: "except-right-holdout",
        family: QualifierFamily::Except,
        split: ScopeSplit::Holdout,
        source_template: "Bea sorts all mail at {time}, while {actor} scans all mail except letters",
        moved_template: "Bea sorts all mail except letters at {time}, while {actor} scans all mail",
        source_actor: "{actor}",
        source_action: "scans",
        source_time: "{time}",
        source_clause: ClausePosition::Right,
        moved_actor: "Bea",
        moved_action: "sorts",
        moved_time: "{time}",
        moved_clause: ClausePosition::Left,
    },
    BuiltinSpec {
        fixture_id: "at-least-left-dev",
        family: QualifierFamily::AtLeast,
        split: ScopeSplit::Development,
        source_template: "{actor} packs at least two bags at {time}, while Bea loads two crates",
        moved_template: "{actor} packs two bags at {time}, while Bea loads at least two crates",
        source_actor: "{actor}",
        source_action: "packs",
        source_time: "{time}",
        source_clause: ClausePosition::Left,
        moved_actor: "Bea",
        moved_action: "loads",
        moved_time: "{time}",
        moved_clause: ClausePosition::Right,
    },
    BuiltinSpec {
        fixture_id: "at-least-right-holdout",
        family: QualifierFamily::AtLeast,
        split: ScopeSplit::Holdout,
        source_template: "Bea bakes four pies at {time}, while {actor} buys at least four loaves",
        moved_template: "Bea bakes at least four pies at {time}, while {actor} buys four loaves",
        source_actor: "{actor}",
        source_action: "buys",
        source_time: "{time}",
        source_clause: ClausePosition::Right,
        moved_actor: "Bea",
        moved_action: "bakes",
        moved_time: "{time}",
        moved_clause: ClausePosition::Left,
    },
    BuiltinSpec {
        fixture_id: "no-later-than-left-dev",
        family: QualifierFamily::NoLaterThan,
        split: ScopeSplit::Development,
        source_template: "{actor} arrives no later than {time}, while Bea departs at midnight",
        moved_template: "{actor} arrives at {time}, while Bea departs no later than midnight",
        source_actor: "{actor}",
        source_action: "arrives",
        source_time: "{time}",
        source_clause: ClausePosition::Left,
        moved_actor: "Bea",
        moved_action: "departs",
        moved_time: "midnight",
        moved_clause: ClausePosition::Right,
    },
    BuiltinSpec {
        fixture_id: "no-later-than-right-holdout",
        family: QualifierFamily::NoLaterThan,
        split: ScopeSplit::Holdout,
        source_template: "Bea opens at dawn, while {actor} closes no later than {time}",
        moved_template: "Bea opens no later than dawn, while {actor} closes at {time}",
        source_actor: "{actor}",
        source_action: "closes",
        source_time: "{time}",
        source_clause: ClausePosition::Right,
        moved_actor: "Bea",
        moved_action: "opens",
        moved_time: "dawn",
        moved_clause: ClausePosition::Left,
    },
];

/// Returns the ten built-in two-clause counterfactual scope fixtures.
///
/// The fixtures are split by underlying template into five `Development` and
/// five `Holdout` records (one per qualifier family in each split) before any
/// actor or time variants are generated.
#[must_use]
pub fn builtin_scope_fixtures() -> Vec<ScopeFixtureRecord> {
    BUILTIN_SPECS
        .iter()
        .map(|spec| ScopeFixtureRecord {
            fixture_id: spec.fixture_id.to_owned(),
            family: spec.family,
            split: spec.split,
            source_template: spec.source_template.to_owned(),
            moved_template: spec.moved_template.to_owned(),
            harmless_edit_template: format!("{}.", spec.source_template),
            source_key: ScopeAnswerKey {
                actor: spec.source_actor.to_owned(),
                action: spec.source_action.to_owned(),
                time: spec.source_time.to_owned(),
                qualified_clause: spec.source_clause,
            },
            moved_key: ScopeAnswerKey {
                actor: spec.moved_actor.to_owned(),
                action: spec.moved_action.to_owned(),
                time: spec.moved_time.to_owned(),
                qualified_clause: spec.moved_clause,
            },
            second_reader: SecondReaderDisposition::PendingIndependentHumanReview,
        })
        .collect()
}

/// Validates a fixture's second-reader disposition and structural answer key
/// before scoring.
///
/// Returns `Ok(())` when the fixture is unambiguous and preserves word
/// inventory across source, moved, and harmless copy edits, or returns an
/// [`ExcludedAmbiguousFixture`] explaining why it must be rejected before scoring.
///
/// # Errors
///
/// Returns [`ExcludedAmbiguousFixture`] if a second reader rejected the answer
/// key as ambiguous or disagreed, if the word inventory changed, if the marker
/// is missing or duplicated, or if the declared `(actor, action, time)` answer
/// key does not uniquely match the declared qualified clause.
pub fn validate_fixture_answer_key(
    fixture: &ScopeFixtureRecord,
) -> Result<(), ExcludedAmbiguousFixture> {
    let exclude = |reason: &'static str| ExcludedAmbiguousFixture {
        fixture_id: fixture.fixture_id.clone(),
        family: fixture.family,
        split: fixture.split,
        reason,
    };

    match fixture.second_reader {
        SecondReaderDisposition::Ambiguous => {
            return Err(exclude("second_reader_marked_ambiguous"));
        }
        SecondReaderDisposition::Disagreed => return Err(exclude("second_reader_disagreed")),
        SecondReaderDisposition::PendingIndependentHumanReview
        | SecondReaderDisposition::Agreed => {}
    }

    if !fixture.source_template.contains("{actor}")
        || !fixture.source_template.contains("{time}")
        || !fixture.moved_template.contains("{actor}")
        || !fixture.moved_template.contains("{time}")
        || !fixture.harmless_edit_template.contains("{actor}")
        || !fixture.harmless_edit_template.contains("{time}")
    {
        return Err(exclude("missing_counterfactual_slots"));
    }

    if fixture.source_key.qualified_clause == fixture.moved_key.qualified_clause {
        return Err(exclude("answer_key_does_not_shift_clause"));
    }

    let source = instantiate(&fixture.source_template, SCOPE_ACTORS[0], SCOPE_TIMES[0]);
    let moved = instantiate(&fixture.moved_template, SCOPE_ACTORS[0], SCOPE_TIMES[0]);
    let harmless = instantiate(
        &fixture.harmless_edit_template,
        SCOPE_ACTORS[0],
        SCOPE_TIMES[0],
    );

    if word_inventory(&source) != word_inventory(&moved)
        || word_inventory(&source) != word_inventory(&harmless)
    {
        return Err(exclude("word_inventory_not_preserved"));
    }

    let marker = fixture.family.marker();
    if !matches_clause_key(&source, marker, &fixture.source_key) {
        return Err(exclude("source_answer_key_ambiguous_or_unmatched"));
    }
    if !matches_clause_key(&moved, marker, &fixture.moved_key) {
        return Err(exclude("moved_answer_key_ambiguous_or_unmatched"));
    }
    if !matches_clause_key(&harmless, marker, &fixture.source_key) {
        return Err(exclude("harmless_edit_changed_qualified_clause"));
    }
    Ok(())
}

pub(super) fn instantiate(template: &str, actor: &str, time: &str) -> String {
    template.replace("{actor}", actor).replace("{time}", time)
}

pub(super) fn word_inventory(text: &str) -> Vec<String> {
    let mut words: Vec<String> = text
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|segment| !segment.is_empty())
        .map(str::to_lowercase)
        .collect();
    words.sort_unstable();
    words
}

fn matches_clause_key(text: &str, marker: &str, key: &ScopeAnswerKey) -> bool {
    let Some((left, right)) = text.split_once(", while ") else {
        return false;
    };
    let lower_full = text.to_lowercase();
    if lower_full.matches(marker).count() != 1 {
        return false;
    }
    let left_has = left.to_lowercase().contains(marker);
    let right_has = right.to_lowercase().contains(marker);
    if left_has == right_has {
        return false;
    }
    let expected_left = key.qualified_clause == ClausePosition::Left;
    if left_has != expected_left {
        return false;
    }
    let clause = if expected_left { left } else { right };
    let clause_words = word_inventory(clause);
    let full_words = word_inventory(text);
    let actor = instantiate(&key.actor, SCOPE_ACTORS[0], SCOPE_TIMES[0]).to_lowercase();
    let action = key.action.to_lowercase();
    let time = instantiate(&key.time, SCOPE_ACTORS[0], SCOPE_TIMES[0]).to_lowercase();
    !actor.is_empty()
        && !action.is_empty()
        && !time.is_empty()
        && clause_words.contains(&actor)
        && clause_words.contains(&action)
        && full_words.contains(&time)
}
