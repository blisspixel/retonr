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

#[test]
fn round_two_cli_security_and_ux_regressions() {
    let directory = tempdir().expect("tempdir");
    let source = directory.path().join("source.txt");
    let candidate = directory.path().join("candidate.txt");

    let mut words = vec!["word"; 300];
    let source_text = format!("{}\n", words.join(" "));
    words[0] = "Word";
    let candidate_text = format!("{}\n", words.join(" "));
    fs::write(&source, &source_text).expect("source");
    fs::write(&candidate, &candidate_text).expect("candidate");

    // --format json -o - --diff rejected on rewrite
    binary()
        .args(["--format", "json", "rewrite"])
        .arg(&source)
        .args(["-o", "-", "--diff"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("\"code\": \"invalid_invocation\""));

    // --trace - rejected without creating literal ./-
    binary()
        .current_dir(directory.path())
        .args(["check"])
        .arg(&source)
        .arg(&candidate)
        .args(["--trace", "-"])
        .assert()
        .code(2);
    assert!(!directory.path().join("-").exists());

    // --max-change-pct 0 rejects a 1-of-300-word edit that rounds down to 0%
    let zero_out = binary()
        .args(["--format", "json", "check", "--max-change-pct", "0"])
        .arg(&source)
        .arg(&candidate)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let zero_json: Value = serde_json::from_slice(&zero_out).expect("json");
    assert_eq!(zero_json["result"]["status"], "abstained");
    assert_eq!(zero_json["result"]["reason"], "change_budget_exceeded");

    // Directory check text output includes edit_level_requested
    let src_dir = directory.path().join("src_dir");
    let cand_dir = directory.path().join("cand_dir");
    fs::create_dir(&src_dir).expect("src_dir");
    fs::create_dir(&cand_dir).expect("cand_dir");
    fs::write(src_dir.join("note.txt"), "Hello world.\n").expect("note src");
    fs::write(cand_dir.join("note.txt"), "Hello, world.\n").expect("note cand");
    binary()
        .args(["check", "--dry-run", "--edit-level", "voice-pass"])
        .arg(&src_dir)
        .arg(&cand_dir)
        .assert()
        .success()
        .stdout(predicate::str::contains("edit_level_requested: voice-pass"));

    // Directory rewrite blocks ancestor file collision and rejects --raw-terminal/--yes/--data-dir
    let nested_src = directory.path().join("nested_src");
    let nested_out = directory.path().join("nested_out");
    fs::create_dir_all(nested_src.join("sub")).expect("nested src");
    fs::create_dir(&nested_out).expect("nested out");
    fs::write(nested_src.join("sub/doc.txt"), "Hello world.\n").expect("sub doc");
    fs::write(nested_out.join("sub"), "blocking file").expect("ancestor file");
    let plan_out = binary()
        .args(["--format", "json", "rewrite", "--dry-run", "-r"])
        .arg(&nested_src)
        .args(["--output-dir"])
        .arg(&nested_out)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let plan_json: Value = serde_json::from_slice(&plan_out).expect("plan json");
    assert_eq!(plan_json["result"]["planned_count"], "0");
    assert_eq!(plan_json["result"]["blocked_count"], "1");
    assert_eq!(plan_json["result"]["blocked"][0]["reason"], "collision");

    binary()
        .args(["rewrite", "--dry-run", "--raw-terminal"])
        .arg(&nested_src)
        .args(["--output-dir"])
        .arg(&nested_out)
        .assert()
        .code(2);
}
