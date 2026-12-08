use std::fs;

use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::Value;
use tempfile::tempdir;

fn binary() -> Command {
    Command::cargo_bin("retonr").expect("compiled retonr binary")
}

#[test]
fn check_rejects_style_sample_stdin_collision_and_json_stdout_diff_corruption() {
    let directory = tempdir().expect("tempdir");
    let candidate = directory.path().join("candidate.txt");
    let source = directory.path().join("source.txt");
    fs::write(&source, "Hello world.\n").expect("source");
    fs::write(&candidate, "Hello, world.\n").expect("candidate");

    binary()
        .args(["check", "-"])
        .arg(&candidate)
        .args(["--style-sample", "-"])
        .write_stdin("Hello world.\n")
        .assert()
        .code(2)
        .stderr(predicate::str::contains(
            "at most one input may read standard input (-)",
        ));

    binary()
        .args(["--format", "json", "check"])
        .arg(&source)
        .arg(&candidate)
        .args(["-o", "-", "--diff"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("\"code\": \"invalid_invocation\""));
}

#[test]
fn check_rejects_candidate_bom_injection_and_reports_accurate_structure_and_line_budgets() {
    let directory = tempdir().expect("tempdir");
    let source = directory.path().join("no_bom.txt");
    let candidate = directory.path().join("with_bom.txt");
    fs::write(&source, b"Hello world.\n").expect("source");
    fs::write(&candidate, b"\xEF\xBB\xBFHello, world.\n").expect("bom candidate");

    let output = binary()
        .args(["--format", "json", "check"])
        .arg(&source)
        .arg(&candidate)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let parsed: Value = serde_json::from_slice(&output).expect("json");
    assert_eq!(parsed["result"]["status"], "abstained");
    assert_eq!(parsed["result"]["reason"], "unsafe_text");

    let one_line = directory.path().join("one_line.txt");
    let one_line_cand = directory.path().join("one_line_cand.txt");
    fs::write(&one_line, b"Hello world.\n").expect("one line");
    fs::write(&one_line_cand, b"Hello, world.\n").expect("one line cand");
    let budget_ok = binary()
        .args(["--format", "json", "check", "--max-lines", "1"])
        .arg(&one_line)
        .arg(&one_line_cand)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let budget_ok: Value = serde_json::from_slice(&budget_ok).expect("json");
    assert_eq!(budget_ok["result"]["status"], "rewritten");

    let cr_two_lines = directory.path().join("cr_two.txt");
    let cr_two_cand = directory.path().join("cr_two_cand.txt");
    fs::write(&cr_two_lines, b"Line one.\rLine two.\r").expect("cr source");
    fs::write(&cr_two_cand, b"Line one!\rLine two.\r").expect("cr cand");
    let cr_budget = binary()
        .args(["--format", "json", "check", "--max-lines", "1"])
        .arg(&cr_two_lines)
        .arg(&cr_two_cand)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let cr_budget: Value = serde_json::from_slice(&cr_budget).expect("json");
    assert_eq!(cr_budget["result"]["status"], "abstained");
    assert_eq!(cr_budget["result"]["reason"], "line_budget_exceeded");

    // Changing line 1 length while dropping line 2's newline should report Missing at line 2,
    // not Moved at line 1.
    let struct_src = directory.path().join("struct_src.txt");
    let struct_cand = directory.path().join("struct_cand.txt");
    fs::write(&struct_src, b"Hello world\nSecond line\nThird line\n").expect("struct src");
    fs::write(&struct_cand, b"Hello, world!\nSecond line Third line\n").expect("struct cand");
    let struct_out = binary()
        .args(["--format", "text", "check"])
        .arg(&struct_src)
        .arg(&struct_cand)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let struct_text = String::from_utf8(struct_out).expect("utf8");
    assert!(
        struct_text.contains("structure missing") && !struct_text.contains("structure moved"),
        "expected missing newline rather than line 1 structure moved, got:\n{struct_text}"
    );
}

#[test]
fn parse_errors_escape_bidi_controls_and_invalid_format_defaults_to_text() {
    let bidi_arg = "--bogus\u{202e}evil";
    let bidi_out = binary()
        .arg(bidi_arg)
        .assert()
        .code(2)
        .get_output()
        .stderr
        .clone();
    let bidi_stderr = String::from_utf8(bidi_out).expect("utf8");
    assert!(
        !bidi_stderr.contains('\u{202e}'),
        "raw RLO leaked to stderr"
    );
    assert!(bidi_stderr.contains("\\u{202e}") || bidi_stderr.contains("command input is invalid"));

    let bad_format = binary()
        .args(["--format", "yaml", "check"])
        .assert()
        .code(2)
        .get_output()
        .stderr
        .clone();
    let bad_format_text = String::from_utf8(bad_format).expect("utf8");
    assert!(
        bad_format_text.starts_with("error:"),
        "invalid --format value should emit text error, got: {bad_format_text}"
    );
}

#[test]
fn directory_lint_ignores_link_limit_on_linkless_numeric_files_and_tui_accepts_short_r() {
    let directory = tempdir().expect("tempdir");
    // 5,000 numbers and 0 URLs exceeds MAX_PROTECTED_OCCURRENCES (4,096) for typed spans.
    let mut numeric = String::new();
    for value in 0..5_000 {
        numeric.push_str(&value.to_string());
        numeric.push(' ');
    }
    numeric.push('\n');
    fs::write(directory.path().join("numbers.txt"), &numeric).expect("write numbers");

    binary()
        .args(["--format", "json", "lint", "-r"])
        .arg(directory.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"clean\""));

    binary()
        .args(["tui", "-r", "--plain"])
        .arg(directory.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("numbers.txt"));
}
