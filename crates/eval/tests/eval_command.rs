use std::{fs, path::Path, path::PathBuf};

use assert_cmd::Command;
use predicates::prelude::*;
use rewrite_eval::{
    EVALUATION_SCHEMA_VERSION, EvaluationCase, EvaluationSuite, ExpectedOutput,
    HYBRID_SCORECARD_SCHEMA_VERSION, HybridScorecardCasePlan, HybridScorecardPlan, JudgeAuthority,
    JudgeChoice, JudgeExecution, JudgeObservation, JudgeObservationBatch, JudgeOrderPolicy,
    JudgePresentation, LocalJudgePolicy, ReferenceJudgment,
    hybrid_scorecard_deterministic_policy_digest, hybrid_scorecard_plan_digest,
    hybrid_scorecard_suite_pair_digest,
};
use rewrite_inference::{ReasoningPolicy, SamplingParameters, candidate_output_contract};
use rewrite_model::ArtifactId;
use rewrite_types::Digest;
use serde_json::json;
use tempfile::tempdir;

fn hybrid_suite(candidate: &str) -> EvaluationSuite {
    EvaluationSuite {
        schema_version: EVALUATION_SCHEMA_VERSION,
        cases: vec![EvaluationCase {
            id: "case-a".to_owned(),
            category: "positive_literal".to_owned(),
            source: "Hello world".to_owned(),
            candidate: candidate.to_owned(),
            protected_terms: Vec::new(),
            reference_judgment: ReferenceJudgment::Acceptable,
            expected_status: rewrite_types::RewriteStatus::Rewritten,
            expected_reason: None,
            expected_output: ExpectedOutput::Candidate,
        }],
    }
}

fn hybrid_plan(
    candidate_a: &EvaluationSuite,
    candidate_b: &EvaluationSuite,
) -> HybridScorecardPlan {
    HybridScorecardPlan {
        schema_version: HYBRID_SCORECARD_SCHEMA_VERSION,
        plan_id: "cli-scorecard-v1".to_owned(),
        corpus_digest: hybrid_scorecard_suite_pair_digest(candidate_a, candidate_b)
            .expect("valid scorecard suites"),
        rubric_digest: Digest::sha256(b"rubric"),
        deterministic_policy_digest: hybrid_scorecard_deterministic_policy_digest(),
        judge: LocalJudgePolicy {
            execution: JudgeExecution::LocalIsolated,
            authority: JudgeAuthority::TriageOnly,
            order_policy: JudgeOrderPolicy::BothOrders,
            judge_system_digest: Digest::sha256(b"judge"),
            judge_model_reference: "judge-fixture:latest".to_owned(),
            judge_model_digest: Digest::sha256(b"judge-model"),
            judge_prompt_contract_digest: rewrite_eval::local_judge_prompt_contract_digest(),
            judge_output_schema_digest: rewrite_inference::local_judge_attempt_output_contract()
                .schema_digest,
            presentation_seed: 17,
            temperature_milli: 0,
            top_p_milli: 1_000,
            attempts_per_order: 1,
            max_judge_cases: 32,
            max_source_bytes: 4_096,
            max_candidate_bytes: 4_096,
            max_input_bytes: 16_384,
            context_token_limit: 8_192,
            output_token_limit: 512,
            max_response_bytes: 4096,
            maximum_elapsed_millis: 30_000,
        },
        cases: vec![HybridScorecardCasePlan {
            id: "case-a".to_owned(),
            cluster_id: "cluster-a".to_owned(),
            source_digest: Digest::sha256(candidate_a.cases[0].source.as_bytes()),
            candidate_a_digest: Digest::sha256(candidate_a.cases[0].candidate.as_bytes()),
            candidate_b_digest: Digest::sha256(candidate_b.cases[0].candidate.as_bytes()),
            candidate_a_system_digest: Digest::sha256(b"generator-a"),
            candidate_b_system_digest: Digest::sha256(b"generator-b"),
            rubric_clauses: vec!["meaning".to_owned()],
        }],
    }
}

fn hybrid_observations(plan: &HybridScorecardPlan) -> JudgeObservationBatch {
    JudgeObservationBatch {
        schema_version: HYBRID_SCORECARD_SCHEMA_VERSION,
        plan_id: plan.plan_id.clone(),
        plan_digest: hybrid_scorecard_plan_digest(plan).expect("valid scorecard plan"),
        observations: vec![
            JudgeObservation {
                case_id: "case-a".to_owned(),
                presentation: JudgePresentation::CandidateAFirst,
                choice: JudgeChoice::First,
                rubric_clauses: vec!["meaning".to_owned()],
            },
            JudgeObservation {
                case_id: "case-a".to_owned(),
                presentation: JudgePresentation::CandidateBFirst,
                choice: JudgeChoice::Second,
                rubric_clauses: vec!["meaning".to_owned()],
            },
        ],
    }
}

#[test]
fn hybrid_scorecard_runs_as_a_redacted_process() {
    let directory = tempdir().expect("temporary directory");
    let candidate_a = hybrid_suite("Hello, world!");
    let candidate_b = hybrid_suite("Hello world.");
    let plan = hybrid_plan(&candidate_a, &candidate_b);
    let observations = hybrid_observations(&plan);
    let plan_path = directory.path().join("plan.json");
    let candidate_a_path = directory.path().join("candidate-a.json");
    let candidate_b_path = directory.path().join("candidate-b.json");
    let observations_path = directory.path().join("observations.json");
    fs::write(
        &plan_path,
        serde_json::to_vec(&plan).expect("serialize plan"),
    )
    .expect("write plan");
    fs::write(
        &candidate_a_path,
        serde_json::to_vec(&candidate_a).expect("serialize candidate A"),
    )
    .expect("write candidate A");
    fs::write(
        &candidate_b_path,
        serde_json::to_vec(&candidate_b).expect("serialize candidate B"),
    )
    .expect("write candidate B");
    fs::write(
        &observations_path,
        serde_json::to_vec(&observations).expect("serialize observations"),
    )
    .expect("write observations");

    Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .arg("--hybrid-scorecard")
        .arg(plan_path)
        .arg("--candidate-a-suite")
        .arg(candidate_a_path)
        .arg("--candidate-b-suite")
        .arg(candidate_b_path)
        .arg("--judge-observations")
        .arg(observations_path)
        .assert()
        .success()
        .stdout(predicate::str::contains("\"deterministic_total\": 2"))
        .stdout(predicate::str::contains("\"deterministic_passed\": 2"))
        .stdout(predicate::str::contains("\"stable_a\": 1"))
        .stdout(predicate::str::contains(
            "\"judge_observation_evidence_class\": \"caller_declared\"",
        ))
        .stdout(predicate::str::contains("Hello world").not());
}

#[test]
fn checked_in_no_rewrite_baseline_runs_offline() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .args([
            "--baseline",
            root.join("fixtures/no_rewrite_baseline_v1.json")
                .to_str()
                .expect("utf-8 fixture path"),
        ])
        .arg(root.join("fixtures/core.json"))
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "\"baseline_id\": \"no-rewrite-v1\"",
        ))
        .stdout(predicate::str::contains("\"kind\": \"no_rewrite\""))
        .stdout(predicate::str::contains("\"unchanged\": 74"))
        .stdout(predicate::str::contains("\"failed\": 0"))
        .stdout(predicate::str::contains("Hello world").not());
}

#[test]
fn incomplete_generative_baseline_fails_closed() {
    let directory = tempdir().expect("temporary directory");
    let definition = directory.path().join("direct.json");
    fs::write(
        &definition,
        r#"{
            "schema_version": 1,
            "id": "direct-prompt-v1",
            "kind": "direct_prompt"
        }"#,
    )
    .expect("write baseline definition");
    let suite = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/core.json");
    Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .arg("--baseline")
        .arg(&definition)
        .arg(suite)
        .assert()
        .failure()
        .stderr(predicate::str::contains("invalid baseline configuration"))
        .stderr(predicate::str::contains("Hello world").not());
}

#[test]
fn checked_in_suite_passes_as_a_process() {
    let suite = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/core.json");
    Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .arg(suite)
        .assert()
        .success()
        .stdout(predicate::str::contains("\"passed\": 74"))
        .stdout(predicate::str::contains("\"acceptable\": 12"))
        .stdout(predicate::str::contains("\"rewritten\": 7"))
        .stdout(predicate::str::contains("\"failures\": []"));
}

#[test]
fn checked_in_editorial_corpus_validates_as_a_process() {
    let corpus =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/editorial_quality_v1.json");
    Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .args(["--editorial-corpus"])
        .arg(corpus)
        .assert()
        .success()
        .stdout(predicate::str::contains("\"total\": 20"))
        .stdout(predicate::str::contains("\"finding_cases\": 10"))
        .stdout(predicate::str::contains("\"clean_controls\": 10"))
        .stdout(predicate::str::contains("Certainly").not());
}

#[test]
fn checked_in_slop_corpus_validates_as_a_process() {
    let corpus = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/editorial_slop_v1.json");
    Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .args(["--editorial-corpus"])
        .arg(corpus)
        .assert()
        .success()
        .stdout(predicate::str::contains("\"total\": 24"))
        .stdout(predicate::str::contains("\"finding_cases\": 12"))
        .stdout(predicate::str::contains("\"clean_controls\": 12"))
        .stdout(predicate::str::contains("rapidly evolving").not());
}

#[test]
fn checked_in_prose_corpus_validates_as_a_process() {
    let corpus = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/editorial_prose_v1.json");
    Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .args(["--editorial-corpus"])
        .arg(corpus)
        .assert()
        .success()
        .stdout(predicate::str::contains("\"total\": 40"))
        .stdout(predicate::str::contains("\"finding_cases\": 20"))
        .stdout(predicate::str::contains("\"clean_controls\": 20"))
        .stdout(predicate::str::contains("\"targeted_rules\": 20"))
        .stdout(predicate::str::contains("Everyone knows").not());
}

#[test]
fn checked_in_model_impression_corpus_validates_as_a_process() {
    let corpus = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/editorial_model_impressions_v1.json");
    Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .args(["--editorial-corpus"])
        .arg(corpus)
        .assert()
        .success()
        .stdout(predicate::str::contains("\"total\": 16"))
        .stdout(predicate::str::contains("\"finding_cases\": 8"))
        .stdout(predicate::str::contains("\"clean_controls\": 8"))
        .stdout(predicate::str::contains("Great question").not());
}

#[test]
fn checked_in_assistant_residue_corpus_validates_as_a_process() {
    let corpus = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/editorial_assistant_residue_v1.json");
    Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .args(["--editorial-corpus"])
        .arg(corpus)
        .assert()
        .success()
        .stdout(predicate::str::contains("\"total\": 20"))
        .stdout(predicate::str::contains("\"finding_cases\": 10"))
        .stdout(predicate::str::contains("\"clean_controls\": 10"))
        .stdout(predicate::str::contains("knowledge update").not());
}

#[test]
fn writing_sample_libraries_validate_without_printing_excerpts() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/writing_samples");
    Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .args(["--writing-samples"])
        .arg(root.join("licensed_pre_ai_human_v1.json"))
        .assert()
        .success()
        .stdout(predicate::str::contains("\"human_controls\": 8"))
        .stdout(predicate::str::contains("datagrams").not());
    Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .args(["--writing-samples"])
        .arg(root.join("synthetic_model_impressions_v1.json"))
        .assert()
        .success()
        .stdout(predicate::str::contains("\"synthetic_impressions\": 7"))
        .stdout(predicate::str::contains("Certainly").not());
}

#[test]
fn checked_in_claim_shadow_calibration_passes_as_a_process() {
    let corpus =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/claim_shadow_calibration_v1.json");
    Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .args(["--claim-shadow-calibration"])
        .arg(corpus)
        .assert()
        .success()
        .stdout(predicate::str::contains("\"passed\": 12"))
        .stdout(predicate::str::contains("\"authority_violations\": 0"))
        .stdout(predicate::str::contains("\"failures\": []"))
        .stdout(predicate::str::contains("Hello world").not())
        .stdout(predicate::str::contains("available").not());
}

#[test]
fn claim_shadow_calibration_mismatch_fails_without_fixture_text() {
    let directory = tempdir().expect("temporary directory");
    let corpus = directory.path().join("calibration.json");
    fs::write(
        &corpus,
        r#"{
            "schema_version": 1,
            "corpus_id": "process-mismatch",
            "cases": [{
                "id": "expected-mismatch",
                "source": "private source",
                "candidate": "private source.",
                "expected_status": "abstained",
                "expected_reason": "semantic_uncertain",
                "expected_shadow": "absent"
            }]
        }"#,
    )
    .expect("write calibration fixture");

    Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .args(["--claim-shadow-calibration"])
        .arg(corpus)
        .assert()
        .failure()
        .stdout(predicate::str::contains("expected-mismatch"))
        .stdout(predicate::str::contains("\"authority_violations\": 0"))
        .stdout(predicate::str::contains("private source").not());
}

#[test]
fn watermark_research_corpus_validates_without_mark_labels() {
    let corpus = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/watermark_research/style_is_not_a_watermark_v1.json");
    Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .args(["--watermark-research"])
        .arg(corpus)
        .assert()
        .success()
        .stdout(predicate::str::contains("\"refused_style_as_mark\": 4"))
        .stdout(predicate::str::contains("\"unmarked_controls\": 6"))
        .stdout(predicate::str::contains("delves").not());
}

#[test]
fn mismatch_fails_without_printing_fixture_content() {
    let directory = tempdir().expect("temporary directory");
    let suite = directory.path().join("suite.json");
    fs::write(
        &suite,
        r#"{
            "schema_version": 2,
            "cases": [{
                "id": "expected-mismatch",
                "category": "fixture",
                "source": "private source",
                "candidate": "private source.",
                "reference_judgment": "acceptable",
                "expected_status": "abstained",
                "expected_reason": null,
                "expected_output": "source"
            }]
        }"#,
    )
    .expect("write suite fixture");

    Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .arg(suite)
        .assert()
        .failure()
        .stdout(predicate::str::contains("expected-mismatch"))
        .stdout(predicate::str::contains("private source").not());
}

fn direct_prompt_definition(artifact_id: &ArtifactId, digest: &Digest) -> String {
    let output = candidate_output_contract();
    let prompt_template = "Rewrite conservatively.";
    json!({
        "schema_version": 1,
        "id": "direct-prompt-v1",
        "kind": "direct_prompt",
        "inference": {
            "artifact_id": artifact_id,
            "artifact_digest": digest,
            "prompt_template": prompt_template,
            "prompt_template_digest": Digest::sha256(prompt_template.as_bytes()),
            "output": output,
            "source_byte_limit": 4096,
            "input_byte_limit": 8192,
            "context_token_limit": 8192,
            "output_token_limit": 512,
            "candidate_byte_limit": 4096,
            "sampling": SamplingParameters {
                temperature: 0.0,
                top_p: 1.0,
                seed: Some(1),
            },
            "reasoning": ReasoningPolicy::Disabled,
        }
    })
    .to_string()
}

#[test]
fn complete_generative_baseline_fails_closed_without_a_recovered_binding() {
    let directory = tempdir().expect("temporary directory");
    let digest = Digest::sha256(b"eval-conformance-baseline");
    let artifact_id = ArtifactId::from_digest(digest.clone());
    let definition = directory.path().join("direct.json");
    fs::write(&definition, direct_prompt_definition(&artifact_id, &digest))
        .expect("write baseline definition");
    let suite = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/core.json");
    Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .arg("--baseline")
        .arg(&definition)
        .arg(suite)
        .assert()
        .failure()
        .stderr(predicate::str::contains(
            "generative baseline requires an inference backend",
        ))
        .stderr(predicate::str::contains("Hello world").not());
}

fn seed_legacy_v1_generation(data: &Path) -> (ArtifactId, Digest) {
    use rewrite_app::{ArtifactImportLimits, ArtifactRepository, OfflineArtifactImportRequest};
    use rewrite_model::{
        ARTIFACT_MANIFEST_SCHEMA_VERSION, ActivationId, ArtifactManifest, ArtifactRole,
        ArtifactSource, DeclaredCapabilities, InstalledArtifact, LicenseRecord,
    };
    use rewrite_model_store::{ArtifactStateStore, StoreError};
    use rewrite_types::CancellationToken;

    const ARTIFACT_BYTES: &[u8] = b"eval-conformance-baseline";
    let source = data.parent().expect("temp parent").join("source.gguf");
    fs::write(&source, ARTIFACT_BYTES).expect("write artifact");
    let digest = Digest::sha256(ARTIFACT_BYTES);
    let artifact_id = ArtifactId::from_digest(digest.clone());
    ArtifactRepository::new(data)
        .expect("derive repository")
        .import(
            &OfflineArtifactImportRequest {
                source,
                manifest: ArtifactManifest {
                    schema_version: ARTIFACT_MANIFEST_SCHEMA_VERSION,
                    artifact_id: artifact_id.clone(),
                    source: ArtifactSource {
                        origin: "fixture/model".to_owned(),
                        revision: "fixture".to_owned(),
                    },
                    artifact_digest: digest.clone(),
                    byte_size: u64::try_from(ARTIFACT_BYTES.len()).expect("fixture size"),
                    format: "gguf".to_owned(),
                    family: "fixture".to_owned(),
                    architecture: None,
                    quantization: None,
                    tokenizer: None,
                    licenses: vec![LicenseRecord {
                        component: "weights".to_owned(),
                        identifier: "Apache-2.0".to_owned(),
                        text_digest: Digest::sha256(b"license"),
                    }],
                    declared_capabilities: DeclaredCapabilities {
                        roles: vec![ArtifactRole::Generation],
                        languages: vec!["en".to_owned()],
                        context_tokens: Some(8_192),
                    },
                },
            },
            ArtifactImportLimits {
                maximum_artifact_bytes: 1024,
                maximum_storage_entries: 8,
            },
            &CancellationToken::new(),
        )
        .expect("import");
    let installed = InstalledArtifact {
        artifact_id: artifact_id.clone(),
        artifact_digest: digest.clone(),
        byte_size: u64::try_from(ARTIFACT_BYTES.len()).expect("fixture size"),
        storage_key: format!("artifacts/{}", digest.as_str()),
    };
    let qualification = legacy_qualification_fixture(&artifact_id, &digest);
    let qualification_id = qualification
        .qualification_id()
        .expect("fixture qualification");
    let db_path = data.join("artifact-state.sqlite3");
    let mut store =
        ArtifactStateStore::open_existing_writable_exact(&db_path).expect("open writable store");
    store
        .put_qualification(&qualification)
        .expect("store qualification");
    assert!(matches!(
        store.activate(
            ActivationId::from_digest(Digest::sha256(b"eval-conformance")),
            ArtifactRole::Generation,
            &installed,
            &qualification_id,
        ),
        Err(StoreError::LegacyGenerationActivationDeauthorized)
    ));
    drop(store);

    insert_legacy_v1_binding_row(
        &db_path,
        artifact_id.digest().as_str(),
        digest.as_str(),
        qualification_id.digest().as_str(),
    );
    (artifact_id, digest)
}

fn legacy_qualification_fixture(
    artifact_id: &ArtifactId,
    digest: &Digest,
) -> rewrite_model::QualificationRecord {
    use rewrite_model::{
        ArtifactRole, HardwareTier, LicenseDecision, QUALIFICATION_SCHEMA_VERSION,
        QualificationRecord, QualificationStatus, RuntimeIdentity,
    };

    QualificationRecord {
        schema_version: QUALIFICATION_SCHEMA_VERSION,
        artifact_id: artifact_id.clone(),
        artifact_digest: digest.clone(),
        runtime: RuntimeIdentity {
            backend: "fake".to_owned(),
            version: "1.0.0".to_owned(),
            digest: Some(Digest::sha256(b"runtime")),
        },
        operating_system: "test".to_owned(),
        hardware_tier: HardwareTier {
            id: "test".to_owned(),
            memory_mib: 8_192,
            accelerator: "none".to_owned(),
        },
        supported_roles: vec![ArtifactRole::Generation],
        source_byte_limit: 4_096,
        context_token_limit: 8_192,
        prompt_template_digest: Digest::sha256(b"prompt"),
        request_policy_digest: Digest::sha256(b"request"),
        threshold_policy_digest: Digest::sha256(b"threshold"),
        license_decision: LicenseDecision::LocalUseOnly,
        status: QualificationStatus::Qualified,
    }
}

fn insert_legacy_v1_binding_row(
    db_path: &Path,
    artifact_id: &str,
    artifact_digest: &str,
    qualification_id: &str,
) {
    use rusqlite::{Connection, params};

    let conn = Connection::open(db_path).expect("open sqlite");
    let record_json = serde_json::json!({
        "role": "generation",
        "artifact_id": artifact_id,
        "artifact_digest": artifact_digest,
        "qualification_id": qualification_id,
    });
    conn.execute(
        "INSERT INTO active_bindings (role, artifact_id, qualification_id, record_json)
         VALUES ('generation', ?1, ?2, ?3)",
        params![artifact_id, qualification_id, record_json.to_string()],
    )
    .expect("seed historical legacy v1 binding row");
}

#[test]
fn generative_baseline_fails_closed_for_legacy_v1_generation_binding() {
    let directory = tempdir().expect("temporary directory");
    let data = directory.path().join("data");
    let (artifact_id, digest) = seed_legacy_v1_generation(&data);
    let definition = directory.path().join("direct.json");
    fs::write(&definition, direct_prompt_definition(&artifact_id, &digest))
        .expect("write baseline definition");
    let suite = directory.path().join("suite.json");
    fs::write(
        &suite,
        r#"{
            "schema_version": 2,
            "cases": [{
                "id": "case-1",
                "category": "positive_literal",
                "source": "Hello world",
                "candidate": "Hello, world!",
                "reference_judgment": "acceptable",
                "expected_status": "rewritten",
                "expected_reason": null,
                "expected_output": "candidate"
            }]
        }"#,
    )
    .expect("write suite");
    Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .args(["--data-dir"])
        .arg(&data)
        .arg("--baseline")
        .arg(&definition)
        .arg(suite)
        .assert()
        .failure()
        .stderr(predicate::str::contains(
            "generative baseline requires an inference backend",
        ))
        .stderr(predicate::str::contains("Hello world").not());
}

#[test]
fn checked_in_corpora_pass_linter_evaluation_as_a_process() {
    let slop_corpus =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/editorial_slop_v1.json");
    Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .args(["--lint-corpus"])
        .arg(slop_corpus)
        .assert()
        .success()
        .stdout(predicate::str::contains("\"total_cases\": 24"))
        .stdout(predicate::str::contains("\"passed_cases\": 24"))
        .stdout(predicate::str::contains("\"failed_cases\": 0"));

    let quality_corpus =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/editorial_quality_v1.json");
    Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .args(["--lint-corpus"])
        .arg(quality_corpus)
        .assert()
        .success()
        .stdout(predicate::str::contains("\"total_cases\": 20"))
        .stdout(predicate::str::contains("\"passed_cases\": 20"))
        .stdout(predicate::str::contains("\"failed_cases\": 0"));
}

#[test]
fn lint_file_detects_slop_patterns_as_a_process() {
    let directory = tempdir().expect("temporary directory");
    let test_file = directory.path().join("draft.txt");
    fs::write(
        &test_file,
        "Certainly! In today's rapidly evolving digital landscape, it is not merely a formatting tool; it is a catalyst for change.",
    )
    .expect("write draft");

    Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .args(["--lint"])
        .arg(test_file)
        .assert()
        .success()
        .stdout(predicate::str::contains("conversational_residue"))
        .stdout(predicate::str::contains("prefabricated_scene_setting"))
        .stdout(predicate::str::contains("contrastive_reframe"));
}

#[test]
fn checked_in_suite_passes_with_bounded_workers() {
    let suite = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/core.json");
    let default_output = Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .arg(&suite)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let concurrent_output = Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .args(["--workers", "4"])
        .arg(&suite)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    assert_eq!(
        default_output, concurrent_output,
        "concurrent evaluation with --workers 4 must produce bit-for-bit identical output to serial"
    );
}

#[test]
fn project_smoke_and_project_editorial_run_offline_and_are_bit_identical() {
    let smoke_first = Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .arg("--project-smoke")
        .assert()
        .success()
        .stderr(predicate::str::is_empty())
        .get_output()
        .stdout
        .clone();
    let smoke_second = Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .arg("--project-smoke")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(smoke_first, smoke_second);
    let smoke_json: serde_json::Value =
        serde_json::from_slice(&smoke_first).expect("parse smoke projection json");
    assert_eq!(smoke_json["mode"], "stage_one_smoke");
    assert_eq!(smoke_json["network"], "denied");
    assert_eq!(smoke_json["production_approval"], "none");
    assert_eq!(smoke_json["case_count"], 8);
    assert_eq!(smoke_json["repetition_count"], 3);
    assert_eq!(smoke_json["bit_identical_verified"], true);

    let editorial_first = Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .arg("--project-editorial")
        .assert()
        .success()
        .stderr(predicate::str::is_empty())
        .get_output()
        .stdout
        .clone();
    let editorial_second = Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .arg("--project-editorial")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(editorial_first, editorial_second);
    let editorial_json: serde_json::Value =
        serde_json::from_slice(&editorial_first).expect("parse editorial projection json");
    assert_eq!(editorial_json["mode"], "editorial");
    assert_eq!(editorial_json["network"], "denied");
    assert_eq!(editorial_json["production_approval"], "none");
    assert_eq!(
        editorial_json["stage_two_editorial"]["bit_identical_verified"],
        true
    );
    assert_eq!(
        editorial_json["full_checked_in_editorial"]["bit_identical_verified"],
        true
    );
    assert!(
        editorial_json["full_checked_in_editorial"]["case_count"]
            .as_u64()
            .expect("case count")
            >= editorial_json["stage_two_editorial"]["case_count"]
                .as_u64()
                .expect("stage two case count")
    );
}

#[test]
fn meaning_check_command_runs_offline_redacted_and_bit_identical_across_workers() {
    let single = Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .args(["--meaning-check", "--workers", "1"])
        .assert()
        .success()
        .stderr(predicate::str::is_empty())
        .get_output()
        .stdout
        .clone();
    let parallel = Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .args(["--meaning-check", "--workers", "4"])
        .assert()
        .success()
        .stderr(predicate::str::is_empty())
        .get_output()
        .stdout
        .clone();
    assert_eq!(
        single, parallel,
        "--meaning-check output must be bit-identical across --workers 1 and --workers 4"
    );

    let text = String::from_utf8(single.clone()).expect("utf8 meaning-check output");
    assert!(!text.contains("OrderService::submit_batch"));
    assert!(!text.contains("Ren\u{00E9}e Vasquez"));
    let json: serde_json::Value = serde_json::from_slice(&single).expect("parse meaning-check");
    assert_eq!(json["summary"]["passed"], true);
    assert_eq!(
        json["provenance"]["execution_mode"],
        "offline_pinned_fixture_replay"
    );
    assert_eq!(json["provenance"]["production_approval"], "none");
    assert_eq!(
        json["summary"]["flips_accepted_by_naive_similarity"],
        json["summary"]["total_planted_flips"]
    );
    assert_eq!(
        json["summary"]["flips_rejected_by_decoy_engine"],
        json["summary"]["total_planted_flips"]
    );
    assert_eq!(
        json["summary"]["flips_rejected_by_claim_engine"],
        json["summary"]["total_planted_flips"]
    );
}

#[test]
fn scope_check_command_runs_offline_redacted_and_bit_identical_across_workers() {
    let single = Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .args(["--scope-check", "--workers", "1"])
        .assert()
        .success()
        .stderr(predicate::str::is_empty())
        .get_output()
        .stdout
        .clone();
    let parallel = Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .args(["--scope-check", "--workers", "4"])
        .assert()
        .success()
        .stderr(predicate::str::is_empty())
        .get_output()
        .stdout
        .clone();
    assert_eq!(
        single, parallel,
        "--scope-check output must be bit-identical across --workers 1 and --workers 4"
    );

    let text = String::from_utf8(single.clone()).expect("utf8 scope-check output");
    assert!(!text.contains("Ana"));
    assert!(!text.contains("Bea"));
    assert!(!text.contains("midnight"));
    let json: serde_json::Value = serde_json::from_slice(&single).expect("parse scope-check");
    assert_eq!(json["summary"]["passed"], true);
    assert_eq!(
        json["provenance"]["execution_mode"],
        "offline_pinned_counterfactual_scope"
    );
    assert_eq!(json["provenance"]["production_approval"], "none");
    assert_eq!(json["summary"]["underlying_fixtures_scored"], 10);
    assert_eq!(json["summary"]["total_paired_probes"], 100);
    assert_eq!(json["summary"]["total_decisions_checked"], 200);
    assert_eq!(json["summary"]["split_disjoint_before_expansion"], true);
    assert_eq!(json["summary"]["observation_authority_violations"], 0);
    assert_eq!(json["summary"]["trivial_always_review_rejected"], true);
    assert_eq!(json["touch_up_gate"]["harmful_auto_accepts"], 0);
    assert_eq!(json["touch_up_gate"]["harmless_blocked"], 0);
    assert_eq!(
        json["touch_up_gate"]["family_uncertainty"]["clusters_evaluated"],
        5
    );
    assert_eq!(
        json["touch_up_gate"]["family_uncertainty"]["evidence_status"],
        "insufficient_evidence"
    );
    assert_eq!(
        json["clause_local_anchor_observation"]["authority"],
        "observation_only"
    );
    assert_eq!(
        json["clause_local_anchor_observation"]["harmful_auto_accepts"],
        0
    );
    assert_eq!(
        json["clause_local_anchor_observation"]["harmless_blocked"],
        0
    );
    assert_eq!(
        json["always_review_baseline"]["rejected_as_trivial_always_review"],
        true
    );
}

#[test]
fn redundant_explanation_check_cli_is_content_free_and_bit_identical_across_workers() {
    let single = Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .args(["--redundant-explanation-check", "--workers", "1"])
        .assert()
        .success()
        .stderr(predicate::str::is_empty())
        .get_output()
        .stdout
        .clone();
    let parallel = Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .args(["--redundant-explanation-check", "--workers", "4"])
        .assert()
        .success()
        .stderr(predicate::str::is_empty())
        .get_output()
        .stdout
        .clone();
    assert_eq!(
        single, parallel,
        "--redundant-explanation-check output must be bit-identical across --workers 1 and --workers 4"
    );

    let text = String::from_utf8(single.clone()).expect("utf8 output");
    assert!(!text.contains("brass compass"));
    assert!(!text.contains("vendor invoice"));
    assert!(!text.contains("nightly backup archive"));
    let json: serde_json::Value = serde_json::from_slice(&single).expect("parse JSON");
    assert_eq!(json["summary"]["passed"], true);
    assert_eq!(json["summary"]["passages_evaluated"], 24);
    assert_eq!(json["summary"]["positive_passages"], 6);
    assert_eq!(json["summary"]["negative_control_passages"], 18);
    assert_eq!(json["summary"]["authority_violations"], 0);
    assert_eq!(json["summary"]["structure_preservation_violations"], 0);
    assert_eq!(
        json["provisional_linked_review"]["authority"],
        "provisional_review_only"
    );
    assert_eq!(
        json["provisional_linked_review"]["genuinely_useful_findings"],
        6
    );
    assert_eq!(json["provisional_linked_review"]["false_alarms"], 0);
    assert_eq!(json["provisional_linked_review"]["unsupported_evidence"], 0);
    assert_eq!(json["provisional_linked_review"]["precision_bps"], 10_000);
    assert_eq!(json["provisional_linked_review"]["recall_bps"], 10_000);
    assert_eq!(
        json["provisional_linked_review"]["false_positive_rate_bps"],
        0
    );

    Command::cargo_bin("rewrite-eval")
        .expect("compiled evaluation runner")
        .args(["--redundant-explanation-check", "--scope-check"])
        .assert()
        .failure();
}
