//! Unit tests for offline SHA-256 lint control verification and firing-rate measurement.

use serde_json::json;
use tempfile::tempdir;

use super::*;
use crate::parse_writing_sample_library;

const PRE_AI_HUMAN_LIBRARY: &str =
    include_str!("../fixtures/writing_samples/licensed_pre_ai_human_v1.json");

#[test]
fn renamed_copies_cannot_inflate_the_lint_control_sample() {
    let digest = sha256_hex(b"original");
    let make_entry = |id: &str, slice: &str| {
        json!({
            "sample_id": id,
            "relative_path": format!("{id}.txt"),
            "register": "technical_prose",
            "language": "en",
            "license": "test-only",
            "raw_file_sha256": sha256_hex(id.as_bytes()),
            "measured_slice_sha256": slice,
            "word_count": 1
        })
    };
    let manifest = |second: &str| {
        json!({
            "schema_version": 1,
            "manifest_id": "distinct-controls",
            "redistribution": "none",
            "entries": [make_entry("first", &digest), make_entry("second", second)]
        })
        .to_string()
    };
    for repeated in [digest.clone(), digest.to_ascii_uppercase()] {
        assert!(matches!(
            parse_lint_control_manifest(&manifest(&repeated)),
            Err(LintControlError::InvalidField("duplicate_measured_slice"))
        ));
    }
    assert!(parse_lint_control_manifest(&manifest(&sha256_hex(b"distinct"))).is_ok());
}

#[test]
fn verified_manifest_measures_rates_without_leaking_prose_and_refuses_tampering() {
    let dir = tempdir().expect("tempdir");
    let text =
        "Records from 1999\u{2013}2003 show clear latency measurements across three nodes.\n";
    let file_path = dir.path().join("sample.txt");
    fs::write(&file_path, text).expect("write control");

    let digest = sha256_hex(text.as_bytes());
    let words = count_words(text);
    let manifest_path = dir.path().join("manifest.json");
    let manifest_json = json!({
        "schema_version": 1,
        "manifest_id": "test-controls-v1",
        "redistribution": "none",
        "entries": [{
            "sample_id": "doc-1",
            "relative_path": "sample.txt",
            "register": "technical_prose",
            "language": "en",
            "license": "test-only",
            "raw_file_sha256": digest,
            "measured_slice_sha256": digest,
            "word_count": words
        }]
    });
    fs::write(&manifest_path, manifest_json.to_string()).expect("write manifest");

    let report =
        verify_and_measure_lint_controls(&manifest_path, dir.path()).expect("verified controls");
    assert_eq!(report.documents_total, 1);
    assert_eq!(report.total_words, words);
    assert_eq!(report.total_findings, 0);
    assert_eq!(report.evidence_status, "insufficient_evidence");
    assert!(!report.sufficient_evidence);

    let serialized = serde_json::to_string(&report).expect("serialize");
    assert!(!serialized.contains("Records from"));

    fs::write(&file_path, format!("{text}Moreover, extra prose.\n")).expect("tamper file");
    let mismatch = verify_and_measure_lint_controls(&manifest_path, dir.path())
        .expect_err("tampered digest must fail");
    assert!(matches!(
        mismatch,
        LintControlError::DigestMismatch {
            role: "raw_file",
            ..
        }
    ));
}

#[test]
fn manifest_refuses_traversal_redistribution_and_word_count_mismatch() {
    let dir = tempdir().expect("tempdir");
    let text = "Short technical note.\n";
    let file_path = dir.path().join("note.txt");
    fs::write(&file_path, text).expect("write note");
    let digest = sha256_hex(text.as_bytes());

    let bad_redist = json!({
        "schema_version": 1,
        "manifest_id": "bad",
        "redistribution": "public",
        "entries": [{
            "sample_id": "n1",
            "relative_path": "note.txt",
            "register": "notes",
            "language": "en",
            "license": "cc0",
            "raw_file_sha256": digest,
            "measured_slice_sha256": digest,
            "word_count": 3
        }]
    });
    assert!(matches!(
        parse_lint_control_manifest(&bad_redist.to_string()),
        Err(LintControlError::RedistributionMustBeNone(_))
    ));

    let bad_path = dir.path().join("traversal.json");
    fs::write(
        &bad_path,
        json!({
            "schema_version": 1,
            "manifest_id": "traversal",
            "redistribution": "none",
            "entries": [{
                "sample_id": "n1",
                "relative_path": "../escape.txt",
                "register": "notes",
                "language": "en",
                "license": "cc0",
                "raw_file_sha256": digest,
                "measured_slice_sha256": digest,
                "word_count": 3
            }]
        })
        .to_string(),
    )
    .expect("write traversal manifest");
    assert!(matches!(
        verify_and_measure_lint_controls(&bad_path, dir.path()),
        Err(LintControlError::UnsafePath(_))
    ));

    let bad_words = dir.path().join("words.json");
    fs::write(
        &bad_words,
        json!({
            "schema_version": 1,
            "manifest_id": "words",
            "redistribution": "none",
            "entries": [{
                "sample_id": "n1",
                "relative_path": "note.txt",
                "register": "notes",
                "language": "en",
                "license": "cc0",
                "raw_file_sha256": digest,
                "measured_slice_sha256": digest,
                "word_count": 99
            }]
        })
        .to_string(),
    )
    .expect("write bad word count");
    assert!(matches!(
        verify_and_measure_lint_controls(&bad_words, dir.path()),
        Err(LintControlError::WordCountMismatch { .. })
    ));

    let bad_bidi = json!({
        "schema_version": 1,
        "manifest_id": "bidi-test",
        "redistribution": "none",
        "entries": [{
            "sample_id": "doc-\u{202E}bad",
            "relative_path": "note.txt",
            "register": "notes",
            "language": "en",
            "license": "cc0",
            "raw_file_sha256": digest,
            "measured_slice_sha256": digest,
            "word_count": 3
        }]
    });
    assert!(matches!(
        parse_lint_control_manifest(&bad_bidi.to_string()),
        Err(LintControlError::InvalidField("sample_id"))
    ));
}

#[test]
fn checked_in_pre_ai_human_library_reports_all_families_periods_and_no_prose() {
    let library = parse_writing_sample_library(PRE_AI_HUMAN_LIBRARY).expect("parse library");
    let report = measure_writing_sample_library_lint_rates(&library).expect("measure library");
    assert_eq!(report.source_kind, "writing_sample_library");
    assert_eq!(report.documents_total, 8);
    assert_eq!(report.distinct_clusters, 8);
    assert_eq!(report.total_words, 1_210);
    assert_eq!(report.total_findings, 0);
    assert_eq!(report.total_catalog_rules, 47);
    assert_eq!(report.all_families.len(), 47);
    assert_eq!(report.by_family.len(), 0);
    assert_eq!(report.findings_per_1k_words, "0.00");
    assert_eq!(report.findings_per_10k_words, "0.00");
    assert_eq!(report.lower_95_per_10k_words, "0.00");
    assert_eq!(report.upper_95_per_10k_words, "24.76");
    assert_eq!(report.document_firing_share_pct, "0.00%");
    assert_eq!(report.document_share_exact_upper_95_pct, "31.23%");
    assert!(!report.sufficient_evidence);
    assert_eq!(report.evidence_status, "insufficient_evidence");
    assert_ne!(report.by_register, []);
    let periods: Vec<&str> = report
        .by_period
        .iter()
        .map(|row| row.stratum.as_str())
        .collect();
    assert_eq!(periods, vec!["1980s", "1990s", "2000s"]);

    let json = serde_json::to_string(&report).expect("serialize");
    for sample in &library.samples {
        let first_line = sample.excerpt.lines().next().unwrap_or(&sample.excerpt);
        assert!(
            !json.contains(first_line),
            "report leaked excerpt from {}",
            sample.id
        );
    }

    let roundtrip = parse_lint_controls_report(&json).expect("parse saved report");
    assert_eq!(roundtrip, report);
}

#[test]
fn statistical_bounds_match_reference_table_and_brackets() {
    let cases = [
        (0, 8, "31.23%"),
        (0, 30, "9.50%"),
        (0, 100, "2.95%"),
        (0, 300, "0.99%"),
        (8, 8, "100.00%"),
    ];
    for (hits, total, expected_upper) in cases {
        let metrics = math::compute_document_share_metrics(hits, total);
        assert_eq!(
            metrics.exact_upper_95_text, expected_upper,
            "mismatch for {hits}/{total}"
        );
    }

    let partial = math::compute_document_share_metrics(2, 10);
    assert_eq!(partial.share_text, "20.00%");
    assert!(partial.exact_upper_95_hundredths > 2_000);
    assert!(partial.exact_upper_95_hundredths < 6_000);

    let zero_rate = math::compute_rate_metrics(0, 10_000);
    assert_eq!(zero_rate.per_1k, "0.00");
    assert_eq!(zero_rate.per_10k, "0.00");
    assert_eq!(zero_rate.lower_95_per_10k, "0.00");
    assert_eq!(zero_rate.upper_95_per_10k, "3.00");

    let nonzero_rate = math::compute_rate_metrics(5, 10_000);
    assert_eq!(nonzero_rate.per_1k, "0.50");
    assert_eq!(nonzero_rate.per_10k, "5.00");
    assert!(nonzero_rate.lower_95_per_10k_hundredths > 0);
    assert!(nonzero_rate.lower_95_per_10k_hundredths < nonzero_rate.per_10k_hundredths);
    assert!(nonzero_rate.upper_95_per_10k_hundredths > nonzero_rate.per_10k_hundredths);
}

#[test]
fn governance_metadata_validates_and_rate_ceiling_parser_rejects_malformed_inputs() {
    let digest = sha256_hex(b"hello world");
    let valid = json!({
        "schema_version": 1,
        "manifest_id": "gov-v1",
        "redistribution": "none",
        "entries": [{
            "sample_id": "s1",
            "relative_path": "s1.txt",
            "register": "essay",
            "language": "en",
            "license": "CC-BY-4.0",
            "raw_file_sha256": digest,
            "measured_slice_sha256": digest,
            "word_count": 2,
            "cluster_id": "work-1",
            "period": "1990s",
            "source_title": "Sample Work",
            "canonical_url": "https://example.invalid/work-1",
            "retrieval_date": "2026-04-01",
            "permitted_purpose": "offline_lint_rate_audit",
            "attribution": "Author (1995), CC-BY-4.0",
            "reviewer_decision": "approved_local_only",
            "slice_rule": "full_document"
        }]
    });
    assert!(parse_lint_control_manifest(&valid.to_string()).is_ok());

    let bad_cluster = json!({
        "schema_version": 1,
        "manifest_id": "gov-bad",
        "redistribution": "none",
        "entries": [{
            "sample_id": "s1",
            "relative_path": "s1.txt",
            "register": "essay",
            "language": "en",
            "license": "CC-BY-4.0",
            "raw_file_sha256": digest,
            "measured_slice_sha256": digest,
            "word_count": 2,
            "cluster_id": "bad-\u{202E}cluster"
        }]
    });
    assert!(matches!(
        parse_lint_control_manifest(&bad_cluster.to_string()),
        Err(LintControlError::InvalidField("cluster_id"))
    ));

    assert_eq!(parse_rate_per_10k_hundredths("0").expect("0"), 0);
    assert_eq!(parse_rate_per_10k_hundredths("1").expect("1"), 100);
    assert_eq!(parse_rate_per_10k_hundredths("1.5").expect("1.5"), 150);
    assert_eq!(parse_rate_per_10k_hundredths("2.75").expect("2.75"), 275);
    for invalid in ["", "-1", "1.234", "NaN", "1.", ".5", "abc"] {
        assert!(
            parse_rate_per_10k_hundredths(invalid).is_err(),
            "expected `{invalid}` to fail"
        );
    }
}
