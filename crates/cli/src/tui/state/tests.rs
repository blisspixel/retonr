use super::*;

#[test]
fn reducer_navigation_help_reload_and_scroll_are_bounded() {
    let mut state = State::default();
    assert!(state.apply(Action::Reload));
    state.apply(Action::Previous);
    assert_eq!(state.pane, Pane::Candidate);
    state.apply(Action::Next);
    assert_eq!(state.pane, Pane::Findings);
    state.apply(Action::Scroll(-10));
    state.apply(Action::Horizontal(-10));
    assert_eq!(state.scroll, [0; 3]);
    assert_eq!(state.horizontal, [0; 3]);
    state.apply(Action::Scroll(i16::MAX));
    state.apply(Action::Scroll(i16::MAX));
    state.apply(Action::Scroll(10));
    assert_eq!(state.scroll[0], u16::MAX);
    state.apply(Action::Horizontal(i16::MAX));
    assert_eq!(state.horizontal[0], 0);
    state.apply(Action::ToggleWrap);
    state.apply(Action::Horizontal(i16::MAX));
    assert_eq!(state.horizontal[0], 32_767);
    state.apply(Action::Home);
    assert_eq!(state.scroll[0], 0);
    assert_eq!(state.horizontal[0], 0);
    state.apply(Action::Help);
    assert!(!state.apply(Action::Reload));
    state.apply(Action::Resize);
    state.apply(Action::None);
    state.apply(Action::Quit);
    assert!(state.quit);
}

#[test]
fn operation_identity_rejects_stale_responses_and_concurrent_requests() {
    let mut state = State::default();
    let first = state.begin().expect("operation");
    assert!(state.begin().is_none());
    assert!(!state.apply(Action::Reload));
    assert!(!state.complete(first + 1, Ok(Snapshot::default())));
    assert_eq!(state.pending, Some(first));
    assert!(state.complete(first, Err("read refused")));
    assert_eq!(state.snapshot.status, "Read failed: read refused");
    let second = state.begin().expect("next operation");
    assert!(!state.complete(first, Ok(Snapshot::default())));
    assert!(state.complete(second, Ok(Snapshot::default())));
    let reload = state.begin().expect("reload");
    assert!(state.complete(reload, Err("input changed")));
    assert!(
        state
            .snapshot
            .status
            .starts_with("Reload failed; previous snapshot retained:")
    );
    state.next_operation = u64::MAX;
    assert!(state.begin().is_none());
}

#[test]
fn failed_reload_retains_scroll_and_highlights_and_help_scroll_exceeds_24() {
    let mut state = State::default();
    let initial = state.begin().expect("initial");
    assert!(state.complete(
        initial,
        Ok(Snapshot {
            highlight_line: Some(10),
            candidate_highlight_line: Some(12),
            ..Snapshot::default()
        })
    ));
    state.scroll = [5, 7, 9];
    state.horizontal = [1, 2, 3];
    let reload = state.begin().expect("reload");
    assert!(state.complete(reload, Err("selected document is no longer available")));
    assert_eq!(state.scroll, [5, 7, 9]);
    assert_eq!(state.horizontal, [1, 2, 3]);
    assert_eq!(state.snapshot.highlight_line, Some(10));
    assert_eq!(state.snapshot.candidate_highlight_line, Some(12));

    state.apply(Action::Help);
    state.apply(Action::Scroll(40));
    assert_eq!(state.help_scroll, 40);
    state.apply(Action::Scroll(200));
    assert_eq!(state.help_scroll, 128);
}

#[test]
fn every_untrusted_preview_is_escaped_and_boundaries_are_utf8_safe() {
    let hostile = "\u{1b}]52;secret\u{7}\r\u{202e}\t";
    let snapshot = Snapshot {
        source_label: hostile.into(),
        candidate_label: Some(hostile.into()),
        source: hostile.repeat(TEXT_LIMIT),
        candidate: Some("界".repeat(TEXT_LIMIT)),
        findings: vec![hostile.repeat(1000); FINDING_LIMIT + 1],
        status: hostile.into(),
        highlight_line: Some(4),
        candidate_highlight_line: Some(4),
        directory: None,
    }
    .bounded();
    assert!(snapshot.source.len() <= TEXT_LIMIT);
    assert!(snapshot.candidate.as_ref().expect("candidate").len() <= TEXT_LIMIT);
    assert_eq!(snapshot.findings.len(), FINDING_LIMIT + 1);
    for text in [
        &snapshot.source_label,
        snapshot.candidate_label.as_ref().expect("label"),
        &snapshot.status,
    ] {
        assert!(!crate::render::contains_terminal_effect(text));
    }
    assert!(snapshot.source.ends_with("[Preview truncated]"));
    assert!(
        snapshot
            .findings
            .last()
            .expect("omission")
            .contains("omitted")
    );
    assert_eq!(safe_text("line\nnext", 100, true), "line\nnext");
    assert_eq!(safe_text("界", 2, false), " [");
    assert_eq!(snapshot.highlight_line, Some(4));
}

#[test]
fn escape_closes_help_before_quit_and_source_stays_locked_to_candidate() {
    let mut state = State::default();
    assert!(state.view.wrap);
    assert!(state.view.scroll_locked);
    state.apply(Action::Help);
    state.apply(Action::Dismiss);
    assert!(!state.help);
    assert!(!state.quit);
    state.apply(Action::Help);
    state.apply(Action::Quit);
    assert!(state.quit);

    let mut state = State {
        pane: Pane::Source,
        ..State::default()
    };
    state.apply(Action::Scroll(4));
    state.apply(Action::Home);
    assert_eq!(state.scroll, [0, 0, 0]);
    state.apply(Action::Scroll(2));
    assert_eq!(state.scroll, [0, 2, 2]);
    state.apply(Action::ToggleWrap);
    state.apply(Action::Horizontal(3));
    assert_eq!(state.horizontal, [0, 3, 3]);
    state.apply(Action::ToggleSync);
    state.apply(Action::Scroll(1));
    assert_eq!(state.scroll, [0, 3, 2]);
    state.pane = Pane::Findings;
    state.apply(Action::Scroll(5));
    assert_eq!(state.scroll, [5, 3, 2]);
    state.apply(Action::Dismiss);
    assert!(state.quit);
}
