use crate::semantic::{LiteralTokenChange, literal_token_changes};
use crate::span_report::literal_token_details;
use rewrite_types::{GateEvidenceDetails, SpanChange};

#[test]
fn alignment_locates_swap_index_shift_deleted_sentence_and_overflow() {
    let swapped = literal_token_changes("Alpha beta. Gamma delta.", "Gamma delta. Alpha beta.", 32)
        .expect("swap differs");
    assert_eq!(swapped.total_changes, Some(1));
    assert!(matches!(
        swapped.changes.as_slice(),
        [LiteralTokenChange::Moved { .. }]
    ));

    let shifted = literal_token_changes(
        "First stays. Second old word.",
        "Inserted prefix. First stays. Second new word.",
        32,
    )
    .expect("shift differs");
    assert_eq!(shifted.total_changes, Some(2));
    assert_eq!(
        shifted.changes,
        vec![
            LiteralTokenChange::Added { candidate_at: 0 },
            LiteralTokenChange::Altered {
                source_at: "First stays. Second ".len(),
                candidate_at: "Inserted prefix. First stays. Second ".len(),
            },
        ]
    );

    let deleted_sentence = literal_token_changes(
        "Opening line. Deleted middle sentence here. Closing unchanged sentence.",
        "Opening line. Closing unchanged sentence.",
        32,
    )
    .expect("deleted sentence differs");
    assert_eq!(deleted_sentence.total_changes, Some(1));
    assert_eq!(
        deleted_sentence.changes,
        vec![LiteralTokenChange::Missing {
            source_at: "Opening line. ".len(),
        }]
    );

    let mut left_33 = Vec::new();
    let mut right_33 = Vec::new();
    for i in 0..33 {
        left_33.push(format!("keep{i} old{i}"));
        right_33.push(format!("keep{i} new{i}"));
    }
    let overflow = literal_token_changes(&left_33.join(" "), &right_33.join(" "), 32)
        .expect("overflow differs");
    assert_eq!(overflow.total_changes, Some(33));
    assert_eq!(overflow.changes.len(), 32);

    let details =
        literal_token_details(&left_33.join(" "), &right_33.join(" ")).expect("span details");
    assert!(matches!(
        details,
        GateEvidenceDetails::SpanFailures {
            failures,
            total_failures: Some(33),
            alignment_truncated: false,
        } if failures.len() == 32 && failures[0].change == SpanChange::Altered
    ));
}

#[test]
fn alignment_truncates_safely_on_16_mib_all_changed_input() {
    let source = "aaaaaaaa ".repeat(1_800_000);
    let candidate = "bbbbbbbb ".repeat(1_800_000);
    assert!(source.len() > 15 * 1024 * 1024);
    let aligned = literal_token_changes(&source, &candidate, 32).expect("all changed");
    assert_eq!(aligned.total_changes, None);
    assert_eq!(aligned.changes.len(), 1);
    let details = literal_token_details(&source, &candidate).expect("truncated details");
    assert!(matches!(
        details,
        GateEvidenceDetails::SpanFailures {
            failures,
            total_failures: None,
            alignment_truncated: true,
        } if failures.len() == 1
    ));
}
