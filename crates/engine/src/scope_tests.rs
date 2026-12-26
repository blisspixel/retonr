//! Offline contrast set for #202. Both sides contain the same words.
//! The answer key is which action carries the qualification. The simple
//! clause probe below is specific to this grammar, never a product gate.

use rewrite_types::{ReasonCode, RewriteStatus};

use crate::engine_test_support::{PassStructure, document, literal_options};
use crate::{
    CancellationToken, LiteralSemanticEvaluator, ProvidedCandidateGenerator, RewriteEngine,
};

struct Case {
    marker: &'static str,
    source: &'static str,
    moved: &'static str,
}

const CASES: [Case; 10] = [
    Case {
        marker: "only",
        source: "At {time}, {actor} may only read, while Bea may write",
        moved: "At {time}, {actor} may read, while Bea may only write",
    },
    Case {
        marker: "only",
        source: "At {time}, Bea may sign, while {actor} may only watch",
        moved: "At {time}, Bea may only sign, while {actor} may watch",
    },
    Case {
        marker: "unless",
        source: "{actor} leaves at {time} unless the bell rings, while Bea stays",
        moved: "{actor} leaves at {time}, while Bea stays unless the bell rings",
    },
    Case {
        marker: "unless",
        source: "Bea cooks at {time}, while {actor} serves unless the lamp blinks",
        moved: "Bea cooks at {time} unless the lamp blinks, while {actor} serves",
    },
    Case {
        marker: "except",
        source: "{actor} checks every room except storage at {time}, while Bea locks every room",
        moved: "{actor} checks every room at {time}, while Bea locks every room except storage",
    },
    Case {
        marker: "except",
        source: "Bea sorts all mail at {time}, while {actor} scans all mail except letters",
        moved: "Bea sorts all mail except letters at {time}, while {actor} scans all mail",
    },
    Case {
        marker: "at least",
        source: "{actor} packs at least two bags at {time}, while Bea loads two crates",
        moved: "{actor} packs two bags at {time}, while Bea loads at least two crates",
    },
    Case {
        marker: "at least",
        source: "Bea bakes four pies at {time}, while {actor} buys at least four loaves",
        moved: "Bea bakes at least four pies at {time}, while {actor} buys four loaves",
    },
    Case {
        marker: "no later than",
        source: "{actor} arrives no later than {time}, while Bea departs at midnight",
        moved: "{actor} arrives at {time}, while Bea departs no later than midnight",
    },
    Case {
        marker: "no later than",
        source: "Bea opens at dawn, while {actor} closes no later than {time}",
        moved: "Bea opens no later than dawn, while {actor} closes at {time}",
    },
];

fn word_inventory(text: &str) -> Vec<&str> {
    let mut words: Vec<_> = text
        .split(|c: char| !c.is_alphabetic())
        .filter(|s| !s.is_empty())
        .collect();
    words.sort_unstable();
    words
}

fn marker_on_left(text: &str, marker: &str) -> bool {
    let (left, right) = text.split_once(", while ").expect("two controlled clauses");
    assert_eq!(text.matches(marker).count(), 1);
    assert_ne!(left.contains(marker), right.contains(marker));
    left.contains(marker)
}

fn check_candidate(source: &str, candidate: &str, moved: bool) {
    assert_eq!(word_inventory(source), word_inventory(candidate));
    let generator = ProvidedCandidateGenerator::new(vec![candidate.to_owned()]);
    let result = RewriteEngine::new(&generator, &LiteralSemanticEvaluator, &PassStructure)
        .run(
            &document(source),
            &literal_options(),
            &CancellationToken::new(),
        )
        .expect("offline deterministic engine");
    if moved {
        assert_eq!(result.status, RewriteStatus::Abstained, "{candidate}");
        assert_eq!(
            result.reason,
            Some(ReasonCode::SemanticUncertain),
            "{candidate}"
        );
        assert_eq!(result.edits, []);
    } else {
        assert_eq!(result.status, RewriteStatus::Rewritten, "{candidate}");
        assert_eq!(result.edits.len(), 1);
        assert_eq!(result.edits[0].replacement, candidate);
    }
}

#[test]
fn scope_moves_abstain_but_paired_punctuation_edits_survive() {
    // Alternate the target clause before expanding actors and times.
    // The variants are paired controls, not independent observations.
    for (index, case) in CASES.iter().enumerate() {
        for actor in ["Ana", "Jo"] {
            for time in ["noon", "sunrise", "sunset", "dusk", "daybreak"] {
                let fill = |text: &str| text.replace("{actor}", actor).replace("{time}", time);
                let source = fill(case.source);
                let expected_left = index % 2 == 0;
                assert_eq!(marker_on_left(&source, case.marker), expected_left);
                for (text, moved) in [(case.source, false), (case.moved, true)] {
                    let candidate = format!("{}.", fill(text));
                    assert_eq!(
                        marker_on_left(&candidate, case.marker) != expected_left,
                        moved
                    );
                    check_candidate(&source, &candidate, moved);
                }
            }
        }
    }
}
