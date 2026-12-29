//! Planted negative controls and CLI integration tests for offline hash-only lint controls.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use assert_cmd::Command;
use rewrite_eval::{
    LintControlsEvaluationEnvelope, LintControlsReport, compare_lint_control_reports,
    evaluate_lint_control_ceiling, parse_lint_controls_report, verify_and_measure_lint_controls,
};
use serde_json::json;
use sha2::{Digest as _, Sha256};
use tempfile::tempdir;

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn count_words(text: &str) -> usize {
    text.split_whitespace()
        .filter(|token| token.chars().any(char::is_alphanumeric))
        .count()
}

fn write_manifest(dir: &Path, manifest_name: &str, value: &serde_json::Value) -> PathBuf {
    let path = dir.join(manifest_name);
    fs::write(&path, serde_json::to_string_pretty(value).expect("json")).expect("write manifest");
    path
}

fn write_planted_pair(dir: &Path) -> PathBuf {
    let clean_text = concat!(
        "CANARY_CLEAN_ZEBRA_8412 measurements from 1999\u{2013}2003 cover three storage nodes. ",
        "Packet latency stayed steady across all forty intervals in 2001\u{2013}2002.\n"
    );
    let planted_text = concat!(
        "CANARY_SLOP_QUARTZ_9173 begins with In the ever-evolving landscape of distributed systems, ",
        "it is worth mentioning that operators track queues. ",
        "With that being said, each node writes a compact checkpoint ",
        "\u{2014} fast \u{2014} steady \u{2014} repeatable \u{2014} clear. ",
        "Moreover, the queue drains cleanly. ",
        "Furthermore, the snapshot finishes on schedule. ",
        "Additionally, the archive verifies every digest.\n"
    );

    fs::write(dir.join("clean.txt"), clean_text).expect("write clean");
    fs::write(dir.join("planted.txt"), planted_text).expect("write planted");

    write_manifest(
        dir,
        "manifest.json",
        &json!({
            "schema_version": 1,
            "manifest_id": "planted-negative-controls-v1",
            "redistribution": "none",
            "entries": [
                {
                    "sample_id": "clean-control",
                    "cluster_id": "cluster-clean",
                    "relative_path": "clean.txt",
                    "register": "technical_prose",
                    "period": "1990s",
                    "language": "en",
                    "license": "test-only",
                    "raw_file_sha256": sha256_hex(clean_text.as_bytes()),
                    "measured_slice_sha256": sha256_hex(clean_text.as_bytes()),
                    "word_count": count_words(clean_text)
                },
                {
                    "sample_id": "planted-violator",
                    "cluster_id": "cluster-planted",
                    "relative_path": "planted.txt",
                    "register": "essay",
                    "period": "2000s",
                    "language": "en",
                    "license": "test-only",
                    "raw_file_sha256": sha256_hex(planted_text.as_bytes()),
                    "measured_slice_sha256": sha256_hex(planted_text.as_bytes()),
                    "word_count": count_words(planted_text)
                }
            ]
        }),
    )
}

#[test]
fn planted_violations_fire_across_families_without_leaking_prose_or_evidence() {
    let dir = tempdir().expect("tempdir");
    let manifest_path = write_planted_pair(dir.path());

    let report =
        verify_and_measure_lint_controls(&manifest_path, dir.path()).expect("measure controls");
    assert_eq!(report.documents_total, 2);
    assert_eq!(report.distinct_clusters, 2);
    assert_eq!(report.documents_with_any_finding, 1);
    assert_eq!(report.document_firing_share_pct, "50.00%");
    assert_eq!(report.all_families.len(), 47);
    assert!(report.total_findings >= 5);

    let triggered_ids: Vec<&str> = report
        .by_family
        .iter()
        .map(|row| row.rule_id.as_str())
        .collect();
    for expected_rule in [
        "prefabricated_scene_setting",
        "throat_clearing",
        "canned_transition",
        "excessive_dash_density",
        "transition_pileup",
    ] {
        assert!(
            triggered_ids.contains(&expected_rule),
            "expected planted rule `{expected_rule}` in {triggered_ids:?}"
        );
    }

    let clean_doc = report
        .documents
        .iter()
        .find(|doc| doc.sample_id == "clean-control")
        .expect("clean doc");
    assert_eq!(clean_doc.findings, 0);

    let serialized = serde_json::to_string(&report).expect("serialize report");
    for forbidden in [
        "CANARY_CLEAN_ZEBRA_8412",
        "CANARY_SLOP_QUARTZ_9173",
        "ever-evolving",
        "worth mentioning",
        "With that being said",
        "Moreover",
        "Furthermore",
        "Additionally",
        "storage nodes",
    ] {
        assert!(
            !serialized.contains(forbidden),
            "hash-only report leaked `{forbidden}`"
        );
    }

    let ceiling = evaluate_lint_control_ceiling(&report, 100);
    assert!(!ceiling.passed);
    assert!(!ceiling.strict_upper_bound_passed);
    assert!(ceiling.exceeded_families.len() >= 5);
}

#[test]
fn shared_cluster_id_blocks_sufficiency_while_distinct_clusters_reach_sufficient() {
    let dir = tempdir().expect("tempdir");
    let mut shared_entries = Vec::new();
    let mut distinct_entries = Vec::new();
    let sentence = "Plain technical prose records steady throughput across replicated local storage partitions without ornament. ";
    let repeated = sentence.repeat(260);

    for idx in 0..30_usize {
        let filename = format!("doc_{idx:02}.txt");
        let text = format!("Chapter {idx} report. {repeated}\n");
        fs::write(dir.path().join(&filename), &text).expect("write doc");
        let digest = sha256_hex(text.as_bytes());
        let words = count_words(&text);

        shared_entries.push(json!({
            "sample_id": format!("doc-{idx:02}"),
            "cluster_id": "single-book-cluster",
            "relative_path": filename,
            "register": "technical_prose",
            "period": "1990s",
            "language": "en",
            "license": "test-only",
            "raw_file_sha256": digest,
            "measured_slice_sha256": digest,
            "word_count": words
        }));
        distinct_entries.push(json!({
            "sample_id": format!("doc-{idx:02}"),
            "cluster_id": format!("distinct-work-{idx:02}"),
            "relative_path": format!("doc_{idx:02}.txt"),
            "register": "technical_prose",
            "period": "1990s",
            "language": "en",
            "license": "test-only",
            "raw_file_sha256": digest,
            "measured_slice_sha256": digest,
            "word_count": words
        }));
    }

    let shared_manifest = write_manifest(
        dir.path(),
        "shared_cluster.json",
        &json!({
            "schema_version": 1,
            "manifest_id": "cluster-inflation-control",
            "redistribution": "none",
            "entries": shared_entries
        }),
    );
    let shared_report =
        verify_and_measure_lint_controls(&shared_manifest, dir.path()).expect("shared report");
    assert_eq!(shared_report.documents_total, 30);
    assert!(shared_report.total_words >= 100_000);
    assert_eq!(shared_report.distinct_clusters, 1);
    assert!(!shared_report.sufficient_evidence);
    assert_eq!(shared_report.evidence_status, "insufficient_evidence");

    let distinct_manifest = write_manifest(
        dir.path(),
        "distinct_clusters.json",
        &json!({
            "schema_version": 1,
            "manifest_id": "distinct-clusters-control",
            "redistribution": "none",
            "entries": distinct_entries
        }),
    );
    let distinct_report =
        verify_and_measure_lint_controls(&distinct_manifest, dir.path()).expect("distinct report");
    assert_eq!(distinct_report.documents_total, 30);
    assert_eq!(distinct_report.distinct_clusters, 30);
    assert_eq!(distinct_report.total_findings, 0);
    assert!(distinct_report.sufficient_evidence);
    assert_eq!(distinct_report.evidence_status, "sufficient");
    assert_eq!(distinct_report.document_share_exact_upper_95_pct, "9.50%");

    let ceiling = evaluate_lint_control_ceiling(&distinct_report, 100);
    assert!(ceiling.passed);
    assert!(ceiling.strict_upper_bound_passed);
}

fn write_single_planted_cli_fixture(dir: &Path) -> PathBuf {
    let planted_text = concat!(
        "CANARY_CLI_TEXT_5521 In the ever-evolving landscape of archival tools, ",
        "it is worth mentioning that operators track digests.\n"
    );
    fs::write(dir.join("doc.txt"), planted_text).expect("write doc");
    write_manifest(
        dir,
        "manifest.json",
        &json!({
            "schema_version": 1,
            "manifest_id": "cli-gate-v1",
            "redistribution": "none",
            "entries": [{
                "sample_id": "d1",
                "relative_path": "doc.txt",
                "register": "essay",
                "period": "2000s",
                "language": "en",
                "license": "test-only",
                "raw_file_sha256": sha256_hex(planted_text.as_bytes()),
                "measured_slice_sha256": sha256_hex(planted_text.as_bytes()),
                "word_count": count_words(planted_text)
            }]
        }),
    )
}

#[test]
fn cli_enforces_rate_ceiling_and_writing_sample_honesty() {
    let dir = tempdir().expect("tempdir");
    let manifest_path = write_single_planted_cli_fixture(dir.path());

    let breach_out = Command::cargo_bin("rewrite-eval")
        .expect("binary")
        .arg("--lint-controls")
        .arg(&manifest_path)
        .arg("--controls-dir")
        .arg(dir.path())
        .arg("--max-rate-per-10k")
        .arg("1.0")
        .output()
        .expect("run ceiling breach");
    assert!(!breach_out.status.success());
    let breach_stdout = String::from_utf8(breach_out.stdout).expect("utf8");
    assert!(!breach_stdout.contains("CANARY_CLI_TEXT_5521"));
    let breach_env: LintControlsEvaluationEnvelope =
        serde_json::from_str(&breach_stdout).expect("parse breach envelope");
    assert!(!breach_env.passed);
    assert_ne!(
        breach_env
            .ceiling_evaluation
            .expect("ceiling")
            .exceeded_families
            .len(),
        0
    );

    let lib_out = Command::cargo_bin("rewrite-eval")
        .expect("binary")
        .arg("--lint-writing-samples")
        .arg("fixtures/writing_samples/licensed_pre_ai_human_v1.json")
        .arg("--max-rate-per-10k")
        .arg("1.0")
        .output()
        .expect("run writing samples ceiling");
    assert!(lib_out.status.success());
    let lib_env: LintControlsEvaluationEnvelope =
        serde_json::from_slice(&lib_out.stdout).expect("parse lib envelope");
    assert!(lib_env.passed);
    let lib_ceiling = lib_env.ceiling_evaluation.expect("lib ceiling");
    assert!(lib_ceiling.passed);
    assert!(!lib_ceiling.strict_upper_bound_passed);
    assert_eq!(lib_ceiling.families_checked, 47);

    let bad_cli = Command::cargo_bin("rewrite-eval")
        .expect("binary")
        .arg("--meaning-check")
        .arg("--max-rate-per-10k")
        .arg("1.0")
        .output()
        .expect("run invalid cli combo");
    assert!(!bad_cli.status.success());
}

#[test]
fn cli_enforces_baseline_regression_and_corpus_comparability() {
    let dir = tempdir().expect("tempdir");
    let manifest_path = write_single_planted_cli_fixture(dir.path());

    let base_out = Command::cargo_bin("rewrite-eval")
        .expect("binary")
        .arg("--lint-controls")
        .arg(&manifest_path)
        .arg("--controls-dir")
        .arg(dir.path())
        .output()
        .expect("run baseline");
    assert!(base_out.status.success());
    let base_stdout = String::from_utf8(base_out.stdout).expect("utf8");
    let base_report = parse_lint_controls_report(&base_stdout).expect("parse baseline");
    assert_eq!(base_report.all_families.len(), 47);

    let baseline_path = dir.path().join("baseline_report.json");
    fs::write(&baseline_path, &base_stdout).expect("write baseline");

    let same_out = Command::cargo_bin("rewrite-eval")
        .expect("binary")
        .arg("--lint-controls")
        .arg(&manifest_path)
        .arg("--controls-dir")
        .arg(dir.path())
        .arg("--compare-lint-controls")
        .arg(&baseline_path)
        .output()
        .expect("run same compare");
    assert!(same_out.status.success());
    let same_env: LintControlsEvaluationEnvelope =
        serde_json::from_slice(&same_out.stdout).expect("parse envelope");
    assert!(same_env.passed);
    let cmp = same_env.baseline_comparison.expect("comparison");
    assert!(cmp.comparable_corpus);
    assert_eq!(cmp.regressed_families.len(), 0);
    assert_eq!(cmp.unchanged_families_count, 47);

    let mut lower_baseline: LintControlsReport = base_report.clone();
    lower_baseline.total_findings = 0;
    lower_baseline.by_family.clear();
    for fam in &mut lower_baseline.all_families {
        fam.findings = 0;
        fam.documents_with_findings = 0;
        fam.rate_per_10k_words_hundredths = 0;
        fam.rate_per_10k_words = "0.00".to_owned();
        fam.document_firing_share_hundredths_pct = 0;
        fam.document_firing_share_pct = "0.00%".to_owned();
    }
    let lower_path = dir.path().join("lower_baseline.json");
    fs::write(
        &lower_path,
        serde_json::to_string_pretty(&lower_baseline).expect("serialize lower"),
    )
    .expect("write lower baseline");

    let reg_out = Command::cargo_bin("rewrite-eval")
        .expect("binary")
        .arg("--lint-controls")
        .arg(&manifest_path)
        .arg("--controls-dir")
        .arg(dir.path())
        .arg("--compare-lint-controls")
        .arg(&lower_path)
        .output()
        .expect("run regression compare");
    assert!(!reg_out.status.success());
    let reg_env: LintControlsEvaluationEnvelope =
        serde_json::from_slice(&reg_out.stdout).expect("parse reg envelope");
    assert!(!reg_env.passed);
    let reg_cmp = reg_env.baseline_comparison.expect("reg comparison");
    assert!(reg_cmp.comparable_corpus);
    assert!(!reg_cmp.passed);
    assert!(
        reg_cmp
            .regressed_families
            .iter()
            .any(|delta| delta.rule_id == "throat_clearing")
    );

    let mut mismatched = base_report.clone();
    mismatched.source_id = "different-corpus".to_owned();
    let mismatched_cmp = compare_lint_control_reports(&mismatched, &base_report);
    assert!(!mismatched_cmp.comparable_corpus);
    assert!(!mismatched_cmp.passed);
}
