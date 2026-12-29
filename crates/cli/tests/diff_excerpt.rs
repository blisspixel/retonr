use std::fs;

use assert_cmd::Command;
use predicates::prelude::*;
use serde::Deserialize;
use tempfile::tempdir;

const FIXTURE_JSON: &str = include_str!("../../../fixtures/cli/diff-excerpt-30.json");

#[derive(Deserialize)]
struct FixtureCorpus {
    fixtures: Vec<ParagraphFixture>,
}

#[derive(Deserialize)]
struct ParagraphFixture {
    id: String,
    edit_kind: String,
    source: String,
    candidate: String,
    edited_source_text: String,
    edited_candidate_text: String,
    required_context_source: String,
}

fn binary() -> Command {
    Command::cargo_bin("retonr").expect("compiled CLI")
}

fn load_corpus() -> FixtureCorpus {
    serde_json::from_str(FIXTURE_JSON).expect("parse diff-excerpt-30.json")
}

fn run_check_diff(
    source: &std::path::Path,
    candidate: &std::path::Path,
    context: Option<&str>,
) -> (String, String) {
    let mut cmd = binary();
    cmd.args(["--format", "json", "check", "--diff"]);
    if let Some(mode) = context {
        cmd.args(["--diff-context", mode]);
    }
    let output = cmd.arg(source).arg(candidate).output().expect("run check");
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
    let stderr = String::from_utf8(output.stderr).expect("utf8 stderr");
    (stdout, stderr)
}

fn verify_touch_up_fixture(directory: &std::path::Path, fixture: &ParagraphFixture) {
    let source = directory.join(format!("{}_source.txt", fixture.id));
    let candidate = directory.join(format!("{}_candidate.txt", fixture.id));
    fs::write(&source, format!("{}\n", fixture.source)).expect("write source");
    fs::write(&candidate, format!("{}\n", fixture.candidate)).expect("write candidate");

    let (default_stdout, default_stderr) = run_check_diff(&source, &candidate, None);
    assert!(
        default_stdout.contains("\"status\": \"rewritten\""),
        "{} must be accepted by touch-up check: {default_stdout}",
        fixture.id
    );

    let (_, full_stderr) = run_check_diff(&source, &candidate, Some("full"));
    assert_eq!(full_stderr, default_stderr, "{}", fixture.id);

    let (fixed_stdout, fixed_stderr) = run_check_diff(&source, &candidate, Some("fixed"));
    assert_eq!(fixed_stdout, default_stdout);
    assert!(fixed_stderr.contains("context: fixed"));
    assert!(fixed_stderr.contains("view=fixed"));
    assert!(fixed_stderr.contains("chars omitted..."));
    assert!(fixed_stderr.contains(&fixture.edited_source_text));
    assert!(fixed_stderr.contains(&fixture.edited_candidate_text));
    assert!(default_stderr.chars().count() >= fixed_stderr.chars().count() * 10);

    let (sentence_stdout, sentence_stderr) = run_check_diff(&source, &candidate, Some("sentence"));
    assert_eq!(sentence_stdout, default_stdout);
    assert!(sentence_stderr.contains("context: sentence"));
    assert!(sentence_stderr.contains("view=sentence"));
    assert!(sentence_stderr.contains("chars omitted..."));
    assert!(sentence_stderr.contains(&fixture.required_context_source));
    assert!(default_stderr.chars().count() >= sentence_stderr.chars().count() * 10);

    let (inline_stdout, inline_stderr) = run_check_diff(&source, &candidate, Some("inline"));
    assert_eq!(inline_stdout, default_stdout);
    assert!(inline_stderr.contains("context: inline"));
    assert!(inline_stderr.contains("view=inline"));
    assert!(inline_stderr.contains("anchors=1"));
    assert!(inline_stderr.contains("chars omitted..."));
    assert!(inline_stderr.contains("[-"));
    assert!(inline_stderr.contains("{+"));
    assert!(!inline_stderr.contains('\u{1b}'));
    assert!(default_stderr.chars().count() >= inline_stderr.chars().count() * 10);
    assert!(inline_stderr.chars().count() < sentence_stderr.chars().count());
}

#[test]
fn diff_context_on_long_touch_up_paragraphs_reduces_output_without_changing_acceptance() {
    let corpus = load_corpus();
    let touch_ups: Vec<&ParagraphFixture> = corpus
        .fixtures
        .iter()
        .filter(|fixture| fixture.edit_kind != "word_change")
        .collect();
    assert_eq!(touch_ups.len(), 6);

    let directory = tempdir().expect("temporary directory");
    for fixture in touch_ups {
        verify_touch_up_fixture(directory.path(), fixture);
    }
}

#[test]
fn abstained_and_unchanged_controls_remain_untouched_across_all_diff_context_modes() {
    let corpus = load_corpus();
    let word_change = corpus
        .fixtures
        .iter()
        .find(|fixture| fixture.edit_kind == "word_change")
        .expect("word change fixture");

    let directory = tempdir().expect("temporary directory");
    let source = directory.path().join("source.txt");
    let candidate = directory.path().join("candidate.txt");
    fs::write(&source, format!("{}\n", word_change.source)).expect("write source");
    fs::write(&candidate, format!("{}\n", word_change.candidate)).expect("write candidate");

    for mode in ["full", "fixed", "sentence", "inline"] {
        // Word change abstains under touch-up -> original kept -> no diff.
        let abstained = binary()
            .args([
                "--format",
                "json",
                "check",
                "--diff",
                "--diff-context",
                mode,
            ])
            .arg(&source)
            .arg(&candidate)
            .output()
            .expect("run abstained check");
        assert!(abstained.status.success());
        let stdout = String::from_utf8(abstained.stdout).expect("stdout");
        let stderr = String::from_utf8(abstained.stderr).expect("stderr");
        assert!(stdout.contains("\"status\": \"abstained\""));
        assert!(stdout.contains("\"reason\": \"semantic_uncertain\""));
        assert_eq!(stderr, "no diff: the original was kept\n");

        // Unchanged control -> identical no diff.
        let unchanged = binary()
            .args([
                "--format",
                "json",
                "check",
                "--diff",
                "--diff-context",
                mode,
            ])
            .arg(&source)
            .arg(&source)
            .output()
            .expect("run unchanged check");
        assert!(unchanged.status.success());
        let unchanged_stderr = String::from_utf8(unchanged.stderr).expect("stderr");
        assert_eq!(unchanged_stderr, "no diff: the original was kept\n");
    }
}

#[test]
fn diff_context_requires_diff_and_rejects_stream_collisions() {
    let directory = tempdir().expect("temporary directory");
    let source = directory.path().join("source.txt");
    let candidate = directory.path().join("candidate.txt");
    fs::write(&source, "Hello world\n").expect("write source");
    fs::write(&candidate, "Hello, world!\n").expect("write candidate");

    binary()
        .args(["check", "--diff-context", "sentence"])
        .arg(&source)
        .arg(&candidate)
        .assert()
        .code(2)
        .stderr(predicate::str::contains("usage:"));

    binary()
        .args([
            "--format",
            "json",
            "check",
            "-o",
            "-",
            "--diff",
            "--diff-context",
            "sentence",
        ])
        .arg(&source)
        .arg(&candidate)
        .assert()
        .code(2)
        .stderr(predicate::str::contains("invalid_invocation"));
}

#[test]
fn inline_diff_context_obeys_no_color_term_dumb_and_additive_color() {
    let corpus = load_corpus();
    let touch_up = corpus
        .fixtures
        .iter()
        .find(|fixture| fixture.edit_kind == "touch_up_capitalization")
        .expect("capitalization touch-up fixture");

    let directory = tempdir().expect("temporary directory");
    let source = directory.path().join("source.txt");
    let candidate = directory.path().join("candidate.txt");
    fs::write(&source, format!("{}\n", touch_up.source)).expect("write source");
    fs::write(&candidate, format!("{}\n", touch_up.candidate)).expect("write candidate");

    let plain_output = binary()
        .args([
            "--color",
            "never",
            "--format",
            "json",
            "check",
            "--diff",
            "--diff-context",
            "inline",
        ])
        .arg(&source)
        .arg(&candidate)
        .output()
        .expect("run plain inline check");
    assert!(plain_output.status.success());
    let plain_stderr = String::from_utf8(plain_output.stderr).expect("utf8 stderr");
    assert!(!plain_stderr.contains('\u{1b}'));
    assert!(plain_stderr.contains(&format!(
        "[-{}-]{{+{}+}}",
        touch_up.edited_source_text, touch_up.edited_candidate_text
    )));
    let expected_inline_context = touch_up.required_context_source.replacen(
        &touch_up.edited_source_text,
        &format!(
            "[-{}-]{{+{}+}}",
            touch_up.edited_source_text, touch_up.edited_candidate_text
        ),
        1,
    );
    assert!(plain_stderr.contains(&expected_inline_context));

    for (key, value) in [("NO_COLOR", "1"), ("TERM", "dumb")] {
        let blocked = binary()
            .env(key, value)
            .args([
                "--color",
                "always",
                "--format",
                "json",
                "check",
                "--diff",
                "--diff-context",
                "inline",
            ])
            .arg(&source)
            .arg(&candidate)
            .output()
            .expect("run color-blocked inline check");
        assert!(blocked.status.success());
        let blocked_stderr = String::from_utf8(blocked.stderr).expect("utf8 stderr");
        assert_eq!(
            blocked_stderr, plain_stderr,
            "{key}={value} must stay plain"
        );
    }

    let colored = binary()
        .env_remove("NO_COLOR")
        .env("TERM", "xterm-256color")
        .args([
            "--color",
            "always",
            "--format",
            "json",
            "check",
            "--diff",
            "--diff-context",
            "inline",
        ])
        .arg(&source)
        .arg(&candidate)
        .output()
        .expect("run colored inline check");
    assert!(colored.status.success());
    let colored_stderr = String::from_utf8(colored.stderr).expect("utf8 stderr");
    assert!(colored_stderr.contains("\u{1b}[31m[-"));
    assert!(colored_stderr.contains("\u{1b}[32m{+"));
    let stripped: String = colored_stderr
        .replace("\u{1b}[31m", "")
        .replace("\u{1b}[32m", "")
        .replace("\u{1b}[0m", "");
    assert_eq!(stripped, plain_stderr);
}
