use std::{fs, path::Path};

use assert_cmd::Command;
use predicates::prelude::*;
use rewrite_model::{
    ARTIFACT_MANIFEST_SCHEMA_VERSION, ArtifactId, ArtifactManifest, ArtifactRole, ArtifactSource,
    DeclaredCapabilities, LicenseRecord,
};
use rewrite_types::Digest;
use rusqlite::Connection;
use serde_json::Value;
use tempfile::tempdir;

const ARTIFACT_BYTES: &[u8] = b"model bytes for migration process tests";

fn initialize_repository(root: &Path, data: &Path, fixture_name: &str) {
    let digest = Digest::sha256(ARTIFACT_BYTES);
    let manifest = ArtifactManifest {
        schema_version: ARTIFACT_MANIFEST_SCHEMA_VERSION,
        artifact_id: ArtifactId::from_digest(digest.clone()),
        source: ArtifactSource {
            origin: "fixture/model".to_owned(),
            revision: "fixture-revision".to_owned(),
        },
        artifact_digest: digest,
        byte_size: u64::try_from(ARTIFACT_BYTES.len()).expect("fixture size"),
        format: "gguf".to_owned(),
        family: "fixture".to_owned(),
        architecture: Some("transformer".to_owned()),
        quantization: Some("q4".to_owned()),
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
    };
    let source = root.join(format!("{fixture_name}.gguf"));
    let manifest_path = root.join(format!("{fixture_name}.json"));
    fs::write(&source, ARTIFACT_BYTES).expect("write source");
    fs::write(
        &manifest_path,
        serde_json::to_vec(&manifest).expect("encode manifest"),
    )
    .expect("write manifest");
    Command::cargo_bin("retonr")
        .expect("compiled CLI")
        .arg("--data-dir")
        .arg(data)
        .args(["model", "import"])
        .arg(source)
        .arg("--manifest")
        .arg(manifest_path)
        .assert()
        .success();
}

fn downgrade_to_schema_two(data: &Path) {
    let connection =
        Connection::open(data.join("artifact-state.sqlite3")).expect("open current state fixture");
    drop_schema_twenty(&connection);
    drop_schema_nineteen(&connection);
    drop_schema_eighteen(&connection);
    drop_schema_seventeen(&connection);
    drop_schema_sixteen(&connection);
    drop_schema_fifteen(&connection);
    drop_schema_fourteen(&connection);
    drop_schema_thirteen(&connection);
    drop_schema_twelve(&connection);
    drop_schema_eleven(&connection);
    drop_schema_ten(&connection);
    drop_schema_nine(&connection);
    connection
        .execute_batch(
            "DROP TABLE generation_system_records;
             DROP TABLE effective_package_evidence_v2;
             DROP TABLE generation_qualification_request_projections;
             DROP TABLE generation_qualification_operation_policies;
             DROP TABLE native_load_observations;
             DROP TABLE model_package_manifests;
             DROP TABLE runtime_package_manifests;
             DROP TABLE artifact_set_removals;
             DROP TABLE installed_artifact_sets;
             DROP TABLE qualification_v2_records;
             DROP TABLE effective_package_evidence;
             DROP TABLE effective_runtime_states;
             DROP TABLE runtime_build_identities;
             DROP TABLE artifact_set_manifests;
             PRAGMA user_version = 2;",
        )
        .expect("restore canonical schema two shape");
}

fn downgrade_to_schema_three(data: &Path) {
    let connection =
        Connection::open(data.join("artifact-state.sqlite3")).expect("open current state fixture");
    drop_schema_twenty(&connection);
    drop_schema_nineteen(&connection);
    drop_schema_eighteen(&connection);
    drop_schema_seventeen(&connection);
    drop_schema_sixteen(&connection);
    drop_schema_fifteen(&connection);
    drop_schema_fourteen(&connection);
    drop_schema_thirteen(&connection);
    drop_schema_twelve(&connection);
    drop_schema_eleven(&connection);
    drop_schema_ten(&connection);
    drop_schema_nine(&connection);
    connection
        .execute_batch(
            "DROP TABLE generation_system_records;
             DROP TABLE effective_package_evidence_v2;
             DROP TABLE generation_qualification_request_projections;
             DROP TABLE generation_qualification_operation_policies;
             DROP TABLE native_load_observations;
             DROP TABLE model_package_manifests;
             DROP TABLE runtime_package_manifests;
             DROP TABLE artifact_set_removals;
             DROP TABLE installed_artifact_sets;
             PRAGMA user_version = 3;",
        )
        .expect("restore canonical schema three shape");
}

fn drop_schema_twenty(connection: &Connection) {
    connection
        .execute_batch(
            "DROP TABLE active_generation_bindings;
             DROP TABLE generation_activation_decisions;",
        )
        .expect("drop schema-twenty tables");
}

fn drop_schema_nineteen(connection: &Connection) {
    connection
        .execute_batch("DROP TABLE generation_qualification_selections;")
        .expect("drop schema-nineteen table");
}

fn drop_schema_eighteen(connection: &Connection) {
    connection
        .execute_batch("DROP TABLE generation_qualification_invalidations;")
        .expect("drop schema-eighteen table");
}

fn drop_schema_seventeen(connection: &Connection) {
    connection
        .execute_batch("DROP TABLE generation_qualification_records;")
        .expect("drop schema-seventeen table");
}

fn drop_schema_sixteen(connection: &Connection) {
    connection
        .execute_batch("DROP TABLE generation_repeatability_terminal_result_records;")
        .expect("drop schema-sixteen table");
}

fn drop_schema_fifteen(connection: &Connection) {
    connection
        .execute_batch("DROP TABLE candidate_deterministic_evaluation_records;")
        .expect("drop schema-fifteen table");
}

fn drop_schema_fourteen(connection: &Connection) {
    connection
        .execute_batch("DROP TABLE candidate_generation_receipt_sets;")
        .expect("drop schema-fourteen table");
}

fn drop_schema_thirteen(connection: &Connection) {
    connection
        .execute_batch(
            "DROP TABLE generation_human_adjudication_policy_denial_records;
             DROP TABLE generation_resource_policy_denial_records;
             DROP TABLE generation_resource_attempt_result_records;",
        )
        .expect("drop schema-thirteen tables");
}

fn drop_schema_twelve(connection: &Connection) {
    connection
        .execute_batch(
            "DROP TABLE candidate_judge_join_records;
             DROP TABLE managed_local_judge_receipts;
             DROP TABLE candidate_judge_observation_batches;
             DROP TABLE candidate_judge_response_aggregates;
             DROP TABLE candidate_judge_request_aggregates;
             DROP TABLE candidate_judge_schedules;
             DROP TABLE candidate_judge_plans;",
        )
        .expect("drop schema-twelve tables");
}

fn drop_schema_eleven(connection: &Connection) {
    connection
        .execute_batch(
            "DROP TABLE generation_qualification_phase_interruption_records;
             DROP TABLE generation_qualification_operation_receipts;
             DROP TABLE generation_repeatability_result_records;
             DROP TABLE generation_human_adjudication_evidence_manifests;
             DROP TABLE generation_resource_evidence_manifests;
             DROP TABLE generation_repeatability_evidence_manifests;
             DROP TABLE generation_attempt_ledger_manifests;
             DROP TABLE generation_qualification_license_evidence;
             DROP TABLE generation_qualification_platform_evidence;",
        )
        .expect("drop schema-eleven tables");
}

fn drop_schema_ten(connection: &Connection) {
    connection
        .execute_batch(
            "DROP TABLE candidate_generation_attempt_records;
             DROP TABLE candidate_generation_receipts;
             DROP TABLE generation_evidence_bundle_readbacks;
             DROP TABLE generation_evidence_bundle_storage;
             DROP TABLE generation_evidence_bundles;
             DROP TABLE candidate_generation_cleanup_records;
             DROP TABLE managed_candidate_generation_evidence;
             DROP TABLE candidate_generation_attempt_precursors;",
        )
        .expect("drop schema-ten tables");
}

fn drop_schema_nine(connection: &Connection) {
    connection
        .execute_batch(
            "DROP TABLE generation_qualification_plan_attempts;
             DROP TABLE generation_qualification_plan_systems;
             DROP TABLE generation_qualification_plan_repetitions;
             DROP TABLE generation_qualification_plans;
             DROP TABLE candidate_selection_policies;
             DROP TABLE planned_candidate_attempts;
             DROP TABLE generation_repetition_records;
             DROP TABLE generation_suite_cases;
             DROP TABLE generation_suite_manifests;
             DROP TABLE generation_case_manifests;
             DROP TABLE generation_deterministic_case_contracts;
             DROP TABLE generation_cluster_records;",
        )
        .expect("drop schema-nine tables");
}

fn assert_backup(data: &Path, backup_key: &str) {
    let relative = Path::new(backup_key);
    assert!(!relative.is_absolute());
    assert_eq!(relative.components().count(), 1);
    let metadata = fs::symlink_metadata(data.join(relative)).expect("retained backup exists");
    assert!(metadata.is_file());
    assert!(!metadata.file_type().is_symlink());
}

#[test]
fn migration_requires_confirmation_and_reports_current_state() {
    let directory = tempdir().expect("temporary directory");
    let data = directory.path().join("repository");
    Command::cargo_bin("retonr")
        .expect("compiled CLI")
        .arg("--data-dir")
        .arg(&data)
        .args(["--format", "json", "model", "migrate"])
        .assert()
        .code(3)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("confirmation_required"));
    Command::cargo_bin("retonr")
        .expect("compiled CLI")
        .arg("--data-dir")
        .arg(&data)
        .args(["--format", "json", "model", "migrate", "--yes"])
        .assert()
        .code(1)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("\"command\": \"model.migrate\""))
        .stderr(predicate::str::contains("repository_not_initialized"));

    initialize_repository(directory.path(), &data, "current");
    Command::cargo_bin("retonr")
        .expect("compiled CLI")
        .args(["--format", "text", "--data-dir"])
        .arg(&data)
        .args(["model", "migrate", "--yes"])
        .assert()
        .success()
        .stderr(predicate::str::is_empty())
        .stdout(predicate::eq(
            "disposition: already_current\nfrom_schema: 20\nto_schema: 20\n",
        ));
}

#[test]
fn migrates_schema_two_with_backup_then_inventory_opens_exact_state() {
    let directory = tempdir().expect("temporary directory");
    let data = directory.path().join("repository");
    initialize_repository(directory.path(), &data, "legacy");
    downgrade_to_schema_two(&data);

    Command::cargo_bin("retonr")
        .expect("compiled CLI")
        .arg("--data-dir")
        .arg(&data)
        .args(["--format", "json", "doctor"])
        .assert()
        .code(4)
        .stderr(predicate::str::is_empty())
        .stdout(predicate::str::contains("\"command\": \"doctor\""))
        .stdout(predicate::str::contains(
            "\"status\": \"migration_required\"",
        ))
        .stdout(predicate::str::contains("\"recovery_actions\": ["))
        .stdout(predicate::str::contains("model.migrate"))
        .stdout(predicate::str::contains("pending_operations").not());

    let output = Command::cargo_bin("retonr")
        .expect("compiled CLI")
        .arg("--data-dir")
        .arg(&data)
        .args(["--format", "json", "model", "migrate", "--yes"])
        .output()
        .expect("migrate schema two");
    assert!(output.status.success());
    assert_eq!(output.stderr, [] as [u8; 0]);
    let text = String::from_utf8(output.stdout.clone()).expect("UTF-8 migration output");
    assert!(!text.contains(&data.display().to_string()));
    let output: Value = serde_json::from_slice(&output.stdout).expect("parse migration JSON");
    assert_eq!(output["command"], "model.migrate");
    assert_eq!(output["result"]["disposition"], "migrated");
    assert_eq!(output["result"]["from_schema"], 2);
    assert_eq!(output["result"]["to_schema"], 20);
    let backup_key = output["result"]["backup_key"]
        .as_str()
        .expect("opaque backup key");
    assert_backup(&data, backup_key);

    Command::cargo_bin("retonr")
        .expect("compiled CLI")
        .arg("--data-dir")
        .arg(&data)
        .args(["--format", "json", "model", "inventory"])
        .assert()
        .success()
        .stderr(predicate::str::is_empty())
        .stdout(predicate::str::contains("\"health\": \"clean\""));
}

#[test]
fn migrates_schema_three_with_a_schema_three_backup() {
    let directory = tempdir().expect("temporary directory");
    let data = directory.path().join("repository");
    initialize_repository(directory.path(), &data, "schema-three");
    downgrade_to_schema_three(&data);

    let output = Command::cargo_bin("retonr")
        .expect("compiled CLI")
        .arg("--data-dir")
        .arg(&data)
        .args(["--format", "json", "model", "migrate", "--yes"])
        .output()
        .expect("migrate schema three");
    assert!(output.status.success());
    assert_eq!(output.stderr, [] as [u8; 0]);
    let output: Value = serde_json::from_slice(&output.stdout).expect("parse migration JSON");
    assert_eq!(output["result"]["from_schema"], 3);
    assert_eq!(output["result"]["to_schema"], 20);
    let backup_key = output["result"]["backup_key"]
        .as_str()
        .expect("opaque backup key");
    assert_backup(&data, backup_key);
    let backup = data.join(backup_key);
    let backup = Connection::open(backup).expect("open schema-three backup");
    assert_eq!(
        backup
            .query_row("PRAGMA user_version", [], |row| row.get::<_, u32>(0))
            .expect("inspect schema-three backup"),
        3
    );
}
