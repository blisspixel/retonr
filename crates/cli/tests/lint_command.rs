use std::fs;

use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::tempdir;

#[test]
fn clean_document_reports_clean_status() {
    let directory = tempdir().expect("tempdir");
    let file = directory.path().join("clean.txt");
    fs::write(
        &file,
        "Retonr preserves layout bounds and protects factual claims.",
    )
    .expect("write clean document");

    Command::cargo_bin("retonr")
        .expect("compiled retonr binary")
        .args(["--format", "json", "lint"])
        .arg(&file)
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"clean\""))
        .stdout(predicate::str::contains("\"findings_count\": 0"));

    Command::cargo_bin("retonr")
        .expect("compiled retonr binary")
        .args(["--format", "text", "lint"])
        .arg(&file)
        .assert()
        .success()
        .stdout(predicate::str::contains("clean       no findings"));
}

#[test]
fn document_with_findings_detects_patterns() {
    let directory = tempdir().expect("tempdir");
    let file = directory.path().join("slop.txt");
    fs::write(
        &file,
        "Certainly! In today's rapidly evolving digital landscape, we build solutions.",
    )
    .expect("write slop document");

    Command::cargo_bin("retonr")
        .expect("compiled retonr binary")
        .args(["--format", "json", "lint"])
        .arg(&file)
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "\"status\": \"findings_detected\"",
        ))
        .stdout(predicate::str::contains("\"findings_count\": 2"))
        .stdout(predicate::str::contains("conversational_residue"))
        .stdout(predicate::str::contains("prefabricated_scene_setting"))
        .stdout(predicate::str::contains("\"span\""))
        .stdout(predicate::str::contains("\"line\": 1"));

    Command::cargo_bin("retonr")
        .expect("compiled retonr binary")
        .args(["--format", "text", "lint"])
        .arg(&file)
        .assert()
        .success()
        .stdout(predicate::str::starts_with("2 findings\n"))
        .stdout(predicate::str::contains(
            "line 1 col 1  conversational_residue",
        ))
        .stdout(predicate::str::contains("Certainly!"))
        .stdout(predicate::str::contains("prefabricated_scene_setting"));

    Command::cargo_bin("retonr")
        .expect("compiled retonr binary")
        .args(["--format", "json", "lint", "--fail-on-findings"])
        .arg(&file)
        .assert()
        .code(3)
        .stdout(predicate::str::contains(
            "\"status\": \"findings_detected\"",
        ));
}

#[test]
fn delve_and_dive_in_are_reported_and_literal_uses_stay_clean() {
    let directory = tempdir().expect("tempdir");
    let draft = directory.path().join("draft.txt");
    fs::write(
        &draft,
        "In today's fast-paced world, it's important to note that our team delves into the rich tapestry of data. Furthermore, this is not just a tool, it's a game-changer. Let's dive in!\n",
    )
    .expect("write draft");

    Command::cargo_bin("retonr")
        .expect("compiled retonr binary")
        .args(["--format", "text", "lint"])
        .arg(&draft)
        .assert()
        .success()
        .stdout(predicate::str::contains("ornamental_abstraction"))
        .stdout(predicate::str::contains("delves into"))
        .stdout(predicate::str::contains("conversational_residue"))
        .stdout(predicate::str::contains("Let's dive in"))
        .stdout(predicate::str::contains("Furthermore").not());

    let literal = directory.path().join("literal.txt");
    fs::write(
        &literal,
        "We delved into the archive yesterday. The children dive into the pool. John Delves filed the minutes.\n",
    )
    .expect("write literal prose");
    Command::cargo_bin("retonr")
        .expect("compiled retonr binary")
        .args(["--format", "text", "lint"])
        .arg(&literal)
        .assert()
        .success()
        .stdout(predicate::str::contains("clean       no findings"));
}

#[test]
fn comparative_lint_reports_resolution_and_improvement() {
    let directory = tempdir().expect("tempdir");
    let source = directory.path().join("source.txt");
    let candidate = directory.path().join("candidate.txt");

    fs::write(
        &source,
        "Certainly! In today's rapidly evolving digital landscape, we build software.",
    )
    .expect("write source");
    fs::write(
        &candidate,
        "We build software with deterministic fidelity verification.",
    )
    .expect("write candidate");

    Command::cargo_bin("retonr")
        .expect("compiled retonr binary")
        .args(["--format", "json", "lint"])
        .arg(&source)
        .arg("--candidate")
        .arg(&candidate)
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"clean\""))
        .stdout(predicate::str::contains("\"resolved_count\": 2"))
        .stdout(predicate::str::contains("\"introduced_count\": 0"))
        .stdout(predicate::str::contains("\"is_strict_improvement\": true"));

    Command::cargo_bin("retonr")
        .expect("compiled retonr binary")
        .args(["--format", "text", "lint"])
        .arg(&source)
        .arg("--candidate")
        .arg(&candidate)
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "comparison: 2 resolved, 0 introduced, 0 retained (strict improvement: true)",
        ));
}

#[test]
fn comparative_lint_fails_when_defects_are_introduced() {
    let directory = tempdir().expect("tempdir");
    let source = directory.path().join("source.txt");
    let candidate = directory.path().join("candidate.txt");

    fs::write(
        &source,
        "We build software with deterministic verification.",
    )
    .expect("write source");
    fs::write(
        &candidate,
        "Certainly! Let's embark on this journey together and unlock the power.",
    )
    .expect("write candidate");

    Command::cargo_bin("retonr")
        .expect("compiled retonr binary")
        .args(["--format", "json", "lint", "--fail-on-findings"])
        .arg(&source)
        .arg("--candidate")
        .arg(&candidate)
        .assert()
        .code(3)
        .stdout(predicate::str::contains(
            "\"status\": \"findings_detected\"",
        ))
        .stdout(predicate::str::contains("\"introduced_count\": 2"));
}

#[test]
fn lint_reads_from_stdin() {
    Command::cargo_bin("retonr")
        .expect("compiled retonr binary")
        .args(["lint", "-"])
        .write_stdin("Certainly! This came from stdin.")
        .assert()
        .success()
        .stdout(predicate::str::contains("conversational_residue"));
}

#[test]
fn rejects_duplicate_stdin_streams() {
    Command::cargo_bin("retonr")
        .expect("compiled retonr binary")
        .args(["--format", "json", "lint", "-", "--candidate", "-"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("invalid_invocation"));

    Command::cargo_bin("retonr")
        .expect("compiled retonr binary")
        .args(["--format", "text", "lint", "-", "--candidate", "-"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains(
            "source and candidate cannot both read standard input",
        ));
}

fn folder_result(path: &std::path::Path, recursive: bool) -> serde_json::Value {
    let mut command = Command::cargo_bin("retonr").expect("binary");
    command.args(["--format", "json", "lint"]).arg(path);
    if recursive {
        command.arg("--recursive");
    }
    let output = command.assert().success().get_output().stdout.clone();
    serde_json::from_slice::<serde_json::Value>(&output).expect("JSON")["result"].clone()
}

#[test]
fn folder_lint_is_sorted_read_only_and_recursion_is_explicit() {
    let root = tempdir().expect("temporary directory");
    fs::write(root.path().join("z.txt"), "Certainly! Draft.").expect("write draft");
    fs::write(root.path().join("a.txt"), "A clear sentence.").expect("write clean");
    fs::write(root.path().join("binary.dat"), [0xff, 0xfe, 0x00]).expect("write binary");
    fs::write(root.path().join(".hidden.txt"), "Certainly! Hidden.").expect("write hidden");
    fs::create_dir(root.path().join("nested")).expect("create nested");
    fs::write(root.path().join("nested/child.txt"), "Certainly! Child.").expect("write child");
    fs::create_dir(root.path().join("target")).expect("create ignored");
    fs::write(
        root.path().join("target/ignored.txt"),
        "Certainly! Ignored.",
    )
    .expect("write ignored");
    let before = fs::read(root.path().join("z.txt")).expect("read source");
    let flat = folder_result(root.path(), false);
    assert_eq!(flat["document_count"], 2);
    assert_eq!(flat["documents"][0]["relative_path"], "a.txt");
    assert_eq!(flat["documents"][1]["relative_path"], "z.txt");
    assert_eq!(flat["findings_count"], 1);
    let nested = folder_result(root.path(), true);
    assert_eq!(nested["document_count"], 3);
    assert_eq!(nested["findings_count"], 2);
    assert_eq!(nested["documents"][1]["relative_path"], "nested/child.txt");
    assert!(
        nested["skipped"]
            .as_array()
            .expect("skips")
            .iter()
            .any(|entry| entry["reason"] == "unsupported_encoding")
    );
    assert_eq!(
        before,
        fs::read(root.path().join("z.txt")).expect("source unchanged")
    );
    Command::cargo_bin("retonr")
        .expect("binary")
        .args(["lint", "--recursive", "--fail-on-findings"])
        .arg(root.path())
        .assert()
        .code(3);
    Command::cargo_bin("retonr")
        .expect("binary")
        .args(["-f", "text", "lint", "-r"])
        .arg(root.path())
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "document nested/child.txt status=findings_detected findings=1",
        ));
}

#[test]
fn folder_candidate_and_single_document_recursion_are_refused() {
    let root = tempdir().expect("temporary directory");
    let draft = root.path().join("draft.txt");
    fs::write(&draft, "A clear sentence.").expect("write draft");
    Command::cargo_bin("retonr")
        .expect("binary")
        .arg("lint")
        .arg(root.path())
        .arg("--candidate")
        .arg(&draft)
        .assert()
        .code(2);
    Command::cargo_bin("retonr")
        .expect("binary")
        .args(["--format", "json", "lint", "--recursive"])
        .arg(&draft)
        .assert()
        .code(2);
    let empty = tempdir().expect("empty directory");
    assert_eq!(folder_result(empty.path(), true)["status"], "clean");
}

#[cfg(unix)]
#[test]
fn folder_lint_does_not_follow_links_and_escapes_report_paths() {
    use std::os::unix::fs::symlink;
    let root = tempdir().expect("temporary directory");
    let outside = tempdir().expect("outside directory");
    fs::write(outside.path().join("outside.txt"), "Certainly! Outside.").expect("write outside");
    symlink(outside.path(), root.path().join("linked")).expect("link directory");
    Command::cargo_bin("retonr")
        .expect("binary")
        .arg("lint")
        .arg(root.path().join("linked"))
        .assert()
        .code(2)
        .stdout(predicate::str::is_empty());
    fs::write(root.path().join("draft\u{202e}\n.txt"), "Certainly! Draft.")
        .expect("write escaped path");
    let result = folder_result(root.path(), true);
    assert_eq!(result["document_count"], 1);
    assert!(
        result["skipped"]
            .as_array()
            .expect("skips")
            .iter()
            .any(|entry| entry["reason"] == "symlink")
    );
    let output = Command::cargo_bin("retonr")
        .expect("binary")
        .args(["-f", "text", "lint", "-r"])
        .arg(root.path())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(output).expect("UTF-8");
    assert!(text.contains("draft\\u{202e}\\n.txt"));
    assert!(!text.contains('\u{202e}'));
}

#[test]
fn folder_lint_escapes_bidi_filenames_in_text_and_json() {
    let root = tempdir().expect("temporary directory");
    let name = "draft\u{202e}.txt";
    fs::write(root.path().join(name), "Certainly! Draft.").expect("write bidi filename");
    for format in ["text", "json"] {
        let output = Command::cargo_bin("retonr")
            .expect("binary")
            .args(["-f", format, "lint"])
            .arg(root.path())
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        let text = String::from_utf8(output).expect("UTF-8");
        assert!(!text.contains('\u{202e}'));
        if format == "json" {
            let value: serde_json::Value = serde_json::from_str(&text).expect("JSON");
            assert_eq!(value["result"]["documents"][0]["relative_path"], name);
        } else {
            assert!(text.contains("draft\\u{202e}.txt"));
        }
    }
}

#[test]
fn folder_lint_refuses_oversized_files_without_partial_results() {
    let root = tempdir().expect("temporary directory");
    fs::write(root.path().join("a.txt"), "A clear sentence.").expect("write valid file");
    let oversized = fs::File::create(root.path().join("z.txt")).expect("create oversized file");
    oversized
        .set_len(u64::try_from(rewrite_app::MAX_CANDIDATE_CHECK_BYTES).expect("limit") + 1)
        .expect("set file size");
    Command::cargo_bin("retonr")
        .expect("binary")
        .args(["--format", "json", "lint"])
        .arg(root.path())
        .assert()
        .code(4)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("resource_limit_exceeded"));
}

#[test]
fn folder_lint_refuses_excessive_findings_without_a_partial_clean_report() {
    let root = tempdir().expect("temporary directory");
    fs::write(root.path().join("dense.txt"), "!!! ".repeat(16_385))
        .expect("write repeated findings");
    Command::cargo_bin("retonr")
        .expect("binary")
        .args(["--format", "json", "lint"])
        .arg(root.path())
        .assert()
        .code(4)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("resource_limit_exceeded"));
}

#[test]
fn phrase_ordinals_agree_for_a_file_and_a_folder() {
    let text = "\"truly groundbreaking\" truly groundbreaking truly groundbreaking";
    let root = tempdir().expect("temporary directory");
    let file = root.path().join("draft.txt");
    fs::write(&file, text).expect("write draft");

    let single = Command::cargo_bin("retonr")
        .expect("binary")
        .args(["--format", "json", "lint"])
        .arg(&file)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let single: serde_json::Value = serde_json::from_slice(&single).expect("JSON");
    let findings = single["result"]["findings"].as_array().expect("findings");
    assert_eq!(findings.len(), 2);
    assert_eq!(findings[0]["occurrence"], 1);
    assert_eq!(findings[1]["occurrence"], 2);
    assert_eq!(findings[1]["evidence"], "truly groundbreaking");

    let folder = folder_result(root.path(), false);
    assert_eq!(folder["documents"][0]["findings"][0]["occurrence"], 1);
    assert_eq!(folder["documents"][0]["findings"][1]["occurrence"], 2);
}

#[test]
fn comparative_lint_counts_removed_and_introduced_repeated_findings() {
    let root = tempdir().expect("temporary directory");
    let source = root.path().join("source.txt");
    let candidate = root.path().join("candidate.txt");
    fs::write(&source, "First!!! Second!!! Third!!!").expect("write source");
    fs::write(&candidate, "First!!! Second. Third.").expect("write candidate");
    Command::cargo_bin("retonr")
        .expect("binary")
        .args(["--format", "json", "lint"])
        .arg(&source)
        .arg("--candidate")
        .arg(&candidate)
        .assert()
        .success()
        .stdout(predicate::str::contains("\"resolved_count\": 2"))
        .stdout(predicate::str::contains("\"retained_count\": 1"));
    Command::cargo_bin("retonr")
        .expect("binary")
        .args(["--format", "json", "lint", "--fail-on-findings"])
        .arg(&candidate)
        .arg("--candidate")
        .arg(&source)
        .assert()
        .code(3)
        .stdout(predicate::str::contains("\"introduced_count\": 2"));
}

#[test]
fn invalid_utf8_lint_names_the_path_and_role() {
    let directory = tempdir().expect("temporary directory");
    let source = directory.path().join("latin1.txt");
    let candidate = directory.path().join("candidate.txt");
    let valid = directory.path().join("valid.txt");
    fs::write(&source, b"caf\xE9 au lait\n").expect("write latin1");
    fs::write(&candidate, b"a\xFF").expect("write invalid candidate");
    fs::write(&valid, "A clear sentence.\n").expect("write valid");

    Command::cargo_bin("retonr")
        .expect("binary")
        .args(["--format", "json", "lint"])
        .arg(&source)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("\"category\": \"operational\""))
        .stderr(predicate::str::contains("\"code\": \"input_unreadable\""))
        .stderr(predicate::str::contains("\"input_role\": \"source\""))
        .stderr(predicate::str::contains("latin1.txt"));

    Command::cargo_bin("retonr")
        .expect("binary")
        .args(["--format", "text", "lint"])
        .arg(&valid)
        .arg("--candidate")
        .arg(&candidate)
        .assert()
        .code(1)
        .stderr(predicate::str::contains(
            "candidate text is not a supported UTF-8 document",
        ))
        .stderr(predicate::str::contains("retonr inspect"))
        .stderr(predicate::str::contains("candidate.txt"));
}

#[test]
fn missing_lint_inputs_name_the_unreadable_side_and_path() {
    let directory = tempdir().expect("temporary directory");
    let missing_source = directory.path().join("missing_source.txt");
    let missing_candidate = directory.path().join("missing_candidate.txt");
    let real_file = directory.path().join("real.txt");
    fs::write(&real_file, "A clear sentence.").expect("write real file");

    // Single document lint in text format.
    Command::cargo_bin("retonr")
        .expect("binary")
        .args(["--format", "text", "lint"])
        .arg(&missing_source)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("error: source could not be read:"))
        .stderr(predicate::str::contains("missing_source.txt"));

    // Single document lint in JSON format.
    Command::cargo_bin("retonr")
        .expect("binary")
        .args(["--format", "json", "lint"])
        .arg(&missing_source)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("\"code\": \"input_unreadable\""))
        .stderr(predicate::str::contains("\"diagnostic\":"))
        .stderr(predicate::str::contains("missing_source.txt"));

    // Comparative lint with missing candidate in text format.
    Command::cargo_bin("retonr")
        .expect("binary")
        .args(["--format", "text", "lint"])
        .arg(&real_file)
        .arg("--candidate")
        .arg(&missing_candidate)
        .assert()
        .code(1)
        .stderr(predicate::str::contains(
            "error: candidate could not be read:",
        ))
        .stderr(predicate::str::contains("missing_candidate.txt"));

    // Comparative lint with missing candidate in JSON format.
    Command::cargo_bin("retonr")
        .expect("binary")
        .args(["--format", "json", "lint"])
        .arg(&real_file)
        .arg("--candidate")
        .arg(&missing_candidate)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("\"code\": \"input_unreadable\""))
        .stderr(predicate::str::contains("\"diagnostic\":"))
        .stderr(predicate::str::contains("missing_candidate.txt"));

    // Comparative lint with missing source in text and JSON format.
    Command::cargo_bin("retonr")
        .expect("binary")
        .args(["--format", "text", "lint"])
        .arg(&missing_source)
        .arg("--candidate")
        .arg(&real_file)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("error: source could not be read:"))
        .stderr(predicate::str::contains("missing_source.txt"));

    Command::cargo_bin("retonr")
        .expect("binary")
        .args(["--format", "json", "lint"])
        .arg(&missing_source)
        .arg("--candidate")
        .arg(&real_file)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("\"code\": \"input_unreadable\""))
        .stderr(predicate::str::contains("\"diagnostic\":"))
        .stderr(predicate::str::contains("missing_source.txt"));
}

#[test]
fn lint_list_rules_bom_and_retained_comparative_regressions() {
    let json_output = Command::cargo_bin("retonr")
        .expect("compiled retonr binary")
        .args(["--format", "json", "lint", "--list-rules"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let catalog: serde_json::Value = serde_json::from_slice(&json_output).expect("valid JSON");
    assert_eq!(catalog["command"], "lint");
    assert_eq!(catalog["result"]["rules_count"], 47);

    Command::cargo_bin("retonr")
        .expect("compiled retonr binary")
        .args(["--format", "text", "lint", "--list-rules"])
        .assert()
        .success()
        .stdout(predicate::str::contains("editorial_lint_rules: 47"))
        .stdout(predicate::str::contains("conversational_residue"));

    let directory = tempdir().expect("tempdir");
    let bom_file = directory.path().join("bom.txt");
    fs::write(
        &bom_file,
        b"\xEF\xBB\xBFCertainly! \"That said,\" is quoted. That said, the unquoted phrase still matches.\n",
    )
    .expect("write bom fixture");

    Command::cargo_bin("retonr")
        .expect("compiled retonr binary")
        .args(["--format", "text", "lint"])
        .arg(&bom_file)
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "line 1 col 1  conversational_residue",
        ))
        .stdout(predicate::str::contains("canned_transition"));

    Command::cargo_bin("retonr")
        .expect("compiled retonr binary")
        .args(["--format", "text", "lint"])
        .arg(&bom_file)
        .arg("--candidate")
        .arg(&bom_file)
        .assert()
        .success()
        .stdout(predicate::str::contains("retained:"))
        .stdout(predicate::str::contains("conversational_residue"));
}

#[test]
fn comparative_lint_reports_retained_locations_after_earlier_fix_and_fix_dry_run_respects_check() {
    let directory = tempdir().expect("tempdir");
    let source = directory.path().join("multi_exclaim_source.txt");
    let candidate = directory.path().join("multi_exclaim_candidate.txt");
    fs::write(&source, "First!!! Second!!! Third!!!").expect("write source");
    fs::write(&candidate, "First. Second!!! Third!!!").expect("write candidate");

    let text = Command::cargo_bin("retonr")
        .expect("compiled retonr binary")
        .args(["--format", "text", "lint"])
        .arg(&source)
        .arg("--candidate")
        .arg(&candidate)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stdout = String::from_utf8(text).expect("utf-8");
    assert!(stdout.contains("comparison: 1 resolved, 0 introduced, 2 retained"));
    assert!(stdout.contains("line 1 col 16  excessive_exclamation"));
    assert!(stdout.contains("line 1 col 25  excessive_exclamation"));
    assert!(!stdout.contains("line 1 col 6"));

    // Punctuation-only fix passes `check` at touch-up and writes --output.
    let punct_source = directory.path().join("punct.txt");
    let punct_out = directory.path().join("punct_out.txt");
    fs::write(&punct_source, "Watch out!!!").expect("write punct source");
    let punct_json = Command::cargo_bin("retonr")
        .expect("compiled retonr binary")
        .args(["--format", "json", "lint", "--fix-dry-run", "-o"])
        .arg(&punct_out)
        .arg(&punct_source)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let punct_val: serde_json::Value = serde_json::from_slice(&punct_json).expect("json");
    assert_eq!(punct_val["result"]["check_status"], "rewritten");
    assert_eq!(punct_val["result"]["wrote_output"], true);
    assert_eq!(punct_val["result"]["applied_count"], 1);
    assert_eq!(
        fs::read_to_string(&punct_out).expect("read out"),
        "Watch out!"
    );
    assert_eq!(
        fs::read_to_string(&punct_source).expect("source intact"),
        "Watch out!!!"
    );

    // Word-removing fix abstains under touch-up `check` and refuses to write --output.
    let word_source = directory.path().join("word.txt");
    let word_out = directory.path().join("word_out.txt");
    fs::write(&word_source, "Certainly! The build passed.").expect("write word source");
    Command::cargo_bin("retonr")
        .expect("compiled retonr binary")
        .args(["--format", "text", "lint", "--fix-dry-run", "-o"])
        .arg(&word_out)
        .arg(&word_source)
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "abstained   original kept unchanged",
        ))
        .stdout(predicate::str::contains("reason: semantic_uncertain"))
        .stdout(predicate::str::contains(
            "line 1 col 1  conversational_residue  remove  applied",
        ));
    assert!(
        !word_out.exists(),
        "must not write output when check abstains"
    );

    // `-o -` abstention writes report to stderr and leaves stdout empty.
    let stdout_out = Command::cargo_bin("retonr")
        .expect("compiled retonr binary")
        .args(["--format", "text", "lint", "--fix-dry-run", "-o", "-"])
        .arg(&word_source)
        .output()
        .expect("fix-dry-run to stdout");
    assert!(stdout_out.status.success());
    assert_eq!(stdout_out.stdout, b"");
    let stderr = String::from_utf8(stdout_out.stderr).expect("utf-8 stderr");
    assert!(stderr.contains("abstained   original kept unchanged"));

    // Protection limit errors under `lint --fix-dry-run --format json` report `command: "lint"`.
    let flood_source = directory.path().join("flood.txt");
    fs::write(&flood_source, "1 ".repeat(4_097)).expect("write flood");
    let flood_out = Command::cargo_bin("retonr")
        .expect("compiled retonr binary")
        .args(["--format", "json", "lint", "--fix-dry-run"])
        .arg(&flood_source)
        .output()
        .expect("flood fix-dry-run");
    assert!(!flood_out.status.success());
    assert_eq!(flood_out.stdout, b"");
    let flood_json: serde_json::Value =
        serde_json::from_slice(&flood_out.stderr).expect("valid error JSON");
    assert_eq!(flood_json["command"], "lint");
}
