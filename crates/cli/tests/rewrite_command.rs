use std::fs;

use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::tempdir;

fn binary() -> Command {
    let mut command = Command::cargo_bin("retonr").expect("built binary");
    command.env_remove("RETONR_DATA_DIR");
    command
}

#[test]
fn rewrite_fails_closed_without_a_qualified_artifact() {
    let directory = tempdir().expect("temporary directory");
    let source = directory.path().join("source.txt");
    let output = directory.path().join("out.txt");
    fs::write(&source, "Hello world\n").expect("write source");

    binary()
        .args(["--format", "json", "rewrite"])
        .arg(&source)
        .arg("--output")
        .arg(&output)
        .assert()
        .code(3)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("\"command\": \"rewrite\""))
        .stderr(predicate::str::contains("\"code\": \"policy_refusal\""))
        .stderr(predicate::str::contains(
            "\"reason\": \"no_qualified_artifact\"",
        ));
    assert!(!output.exists(), "failure must not create --output");
    assert_eq!(fs::read(&source).expect("source remains"), b"Hello world\n");
}

#[test]
fn rewrite_clipboard_flags_refuse_before_any_file_or_clipboard_access() {
    let directory = tempdir().expect("temporary directory");
    let source = directory.path().join("source.txt");
    let output = directory.path().join("out.txt");
    let missing = directory.path().join("missing.txt");
    let data = directory.path().join("missing-data");
    fs::write(&source, "Hello world\n").expect("write source");

    binary()
        .args(["--format", "json", "rewrite", "--clipboard"])
        .assert()
        .code(3)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("\"command\": \"rewrite\""))
        .stderr(predicate::str::contains("\"code\": \"policy_refusal\""))
        .stderr(predicate::str::contains(
            "\"reason\": \"clipboard_unavailable\"",
        ));

    binary()
        .args(["--format", "json", "rewrite", "--copy-output"])
        .assert()
        .code(3)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains(
            "\"reason\": \"clipboard_unavailable\"",
        ));

    binary()
        .arg("--data-dir")
        .arg(&data)
        .args([
            "--format",
            "json",
            "rewrite",
            "--clipboard",
            "--copy-output",
            "--in-place",
        ])
        .arg(&source)
        .arg("--output")
        .arg(&output)
        .assert()
        .code(3)
        .stderr(predicate::str::contains(
            "\"reason\": \"clipboard_unavailable\"",
        ));
    assert!(
        !output.exists(),
        "clipboard refusal must not create --output"
    );
    assert!(
        !data.exists(),
        "clipboard refusal must not open a repository"
    );
    assert!(!directory.path().join("source.txt.retonr-backup").exists());
    assert_eq!(fs::read(&source).expect("source remains"), b"Hello world\n");

    binary()
        .args(["--format", "json", "rewrite", "--clipboard"])
        .arg(&missing)
        .assert()
        .code(3)
        .stderr(predicate::str::contains(
            "\"reason\": \"clipboard_unavailable\"",
        ));

    binary()
        .args(["--format", "text", "rewrite", "--copy-output"])
        .assert()
        .code(3)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains(
            "paste and clipboard rewrite are unavailable until wave 10 qualifies a local model",
        ));

    binary()
        .args(["--format", "json", "rewrite"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("\"code\": \"invalid_invocation\""));

    binary()
        .args(["rewrite", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--clipboard"))
        .stdout(predicate::str::contains("--copy-output"))
        .stdout(predicate::str::contains("does not read the clipboard"))
        .stdout(predicate::str::contains("does not write the clipboard"));
}

#[test]
fn rewrite_refuses_an_existing_destination_before_generation() {
    let directory = tempdir().expect("temporary directory");
    let source = directory.path().join("source.txt");
    let output = directory.path().join("out.txt");
    fs::write(&source, "Hello world\n").expect("write source");
    fs::write(&output, "keep\n").expect("write existing dest");

    binary()
        .args(["--format", "json", "rewrite"])
        .arg(&source)
        .arg("--output")
        .arg(&output)
        .assert()
        .code(3)
        .stderr(predicate::str::contains("\"command\": \"rewrite\""))
        .stderr(predicate::str::contains("\"code\": \"output_exists\""));
    assert_eq!(fs::read(&output).expect("dest remains"), b"keep\n");
}

#[test]
fn rewrite_artifact_id_without_data_dir_is_usage() {
    let directory = tempdir().expect("temporary directory");
    let source = directory.path().join("source.txt");
    fs::write(&source, "Hello world\n").expect("write source");
    let artifact_id = "0".repeat(64);

    binary()
        .args(["--format", "json", "rewrite"])
        .arg(&source)
        .args(["--artifact-id", &artifact_id])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("\"command\": \"rewrite\""))
        .stderr(predicate::str::contains("\"code\": \"invalid_invocation\""));
}

#[test]
fn rewrite_inspects_a_repository_without_starting_a_runtime() {
    let directory = tempdir().expect("temporary directory");
    let source = directory.path().join("source.txt");
    fs::write(&source, "Hello world\n").expect("write source");
    let data = directory.path().join("missing-data");

    binary()
        .arg("--data-dir")
        .arg(&data)
        .args(["--format", "json", "rewrite"])
        .arg(&source)
        .assert()
        .code(3)
        .stderr(predicate::str::contains("\"command\": \"rewrite\""))
        .stderr(predicate::str::contains("\"code\": \"policy_refusal\""));
    assert!(!data.exists(), "rewrite must not initialize a repository");
}

#[test]
fn rewrite_directory_requires_output_dir_and_dry_run() {
    let directory = tempdir().expect("temporary directory");
    let source = directory.path().join("docs");
    fs::create_dir(&source).expect("create docs");
    fs::write(source.join("a.txt"), "alpha\n").expect("write a");

    binary()
        .args(["--format", "json", "rewrite"])
        .arg(&source)
        .assert()
        .code(2)
        .stderr(predicate::str::contains("\"code\": \"invalid_invocation\""));

    binary()
        .args(["--format", "json", "rewrite"])
        .arg(&source)
        .arg("--output-dir")
        .arg(directory.path().join("out"))
        .assert()
        .code(4)
        .stderr(predicate::str::contains("\"code\": \"unsupported\""));
    assert!(!directory.path().join("out").exists());
}

#[test]
fn rewrite_directory_dry_run_maps_destinations_without_mutation() {
    let directory = tempdir().expect("temporary directory");
    let source = directory.path().join("docs");
    let output = directory.path().join("rewritten");
    fs::create_dir(&source).expect("create docs");
    fs::write(source.join("a.txt"), "alpha\n").expect("write a");
    fs::create_dir(source.join("nested")).expect("create nested");
    fs::write(source.join("nested").join("inner.txt"), "inner\n").expect("write nested");
    fs::create_dir(source.join("target")).expect("create target");
    fs::write(source.join("target").join("built.txt"), "built\n").expect("write ignored");

    let result = binary()
        .args([
            "--format",
            "json",
            "rewrite",
            "-r",
            "--dry-run",
            "--output-dir",
        ])
        .arg(&output)
        .arg(&source)
        .output()
        .expect("run directory dry-run");
    assert!(result.status.success());
    let text = String::from_utf8(result.stdout).expect("UTF-8");
    assert!(text.contains("\"command\": \"rewrite\""));
    assert!(text.contains("\"mode\": \"dry_run\""));
    assert!(text.contains("\"source\": \"a.txt\""));
    assert!(text.contains("\"destination\": \"nested/inner.txt\""));
    assert!(text.contains("\"reason\": \"ignored\""));
    assert!(!text.contains("built.txt"));
    assert!(!text.contains("alpha"));
    assert!(!text.contains(&source.display().to_string()));
    assert!(!output.exists(), "dry-run must not create output-dir");
    assert_eq!(
        fs::read(source.join("a.txt")).expect("source remains"),
        b"alpha\n"
    );

    binary()
        .args([
            "--format",
            "text",
            "rewrite",
            "-r",
            "--dry-run",
            "--output-dir",
        ])
        .arg(&output)
        .arg(&source)
        .assert()
        .success()
        .stdout(predicate::str::contains("planned a.txt destination=a.txt"))
        .stdout(predicate::str::contains(
            "planned nested/inner.txt destination=nested/inner.txt",
        ))
        .stdout(predicate::str::contains("skipped target reason=ignored"));
}

#[test]
fn rewrite_directory_dry_run_reports_collisions_and_refuses_nested_roots() {
    let directory = tempdir().expect("temporary directory");
    let source = directory.path().join("docs");
    let output = directory.path().join("rewritten");
    fs::create_dir(&source).expect("create docs");
    fs::create_dir(&output).expect("create output");
    fs::write(source.join("a.txt"), "alpha\n").expect("write a");
    fs::write(output.join("a.txt"), "keep\n").expect("write collision");

    binary()
        .args(["--format", "json", "rewrite", "--dry-run", "--output-dir"])
        .arg(&output)
        .arg(&source)
        .assert()
        .success()
        .stdout(predicate::str::contains("\"reason\": \"collision\""))
        .stdout(predicate::str::contains("\"planned_count\": \"0\""));
    assert_eq!(
        fs::read(output.join("a.txt")).expect("dest remains"),
        b"keep\n"
    );

    binary()
        .args(["--format", "json", "rewrite", "--dry-run", "--output-dir"])
        .arg(source.join("nested-out"))
        .arg(&source)
        .assert()
        .code(3)
        .stderr(predicate::str::contains("\"code\": \"policy_refusal\""));
}

#[test]
fn rewrite_directory_rejects_in_place_and_file_output_dir() {
    let directory = tempdir().expect("temporary directory");
    let source = directory.path().join("docs");
    let file = directory.path().join("draft.txt");
    fs::create_dir(&source).expect("create docs");
    fs::write(source.join("a.txt"), "alpha\n").expect("write a");
    fs::write(&file, "Hello world\n").expect("write file");

    binary()
        .args([
            "--format",
            "json",
            "rewrite",
            "-i",
            "--dry-run",
            "--output-dir",
        ])
        .arg(directory.path().join("out"))
        .arg(&source)
        .assert()
        .code(2)
        .stderr(predicate::str::contains("\"code\": \"invalid_invocation\""));

    binary()
        .args(["--format", "json", "rewrite", "--dry-run", "--output-dir"])
        .arg(directory.path().join("out"))
        .arg(&file)
        .assert()
        .code(2)
        .stderr(predicate::str::contains("\"code\": \"invalid_invocation\""));
}

#[test]
fn rewrite_directory_reports_escape_directionality() {
    let directory = tempdir().expect("temporary directory");
    let source = directory.path().join("docs");
    let output = directory.path().join("rewritten");
    let name = "report\u{202e}.txt";
    fs::create_dir(&source).expect("create docs");
    fs::write(source.join(name), "safe\n").expect("write source");

    let text_output = binary()
        .args(["--format", "text", "rewrite", "--dry-run", "--output-dir"])
        .arg(&output)
        .arg(&source)
        .output()
        .expect("run text plan");
    assert!(text_output.status.success());
    let text = String::from_utf8(text_output.stdout).expect("UTF-8 text plan");
    assert!(text.contains("report\\u{202e}.txt"));
    assert!(!text.contains('\u{202e}'));

    let json_output = binary()
        .args(["--format", "json", "rewrite", "--dry-run", "--output-dir"])
        .arg(&output)
        .arg(&source)
        .output()
        .expect("run JSON plan");
    assert!(json_output.status.success());
    let json_text = String::from_utf8(json_output.stdout.clone()).expect("UTF-8 JSON plan");
    assert!(json_text.contains("report\\u202e.txt"));
    assert!(!json_text.contains('\u{202e}'));
    let value: serde_json::Value =
        serde_json::from_slice(&json_output.stdout).expect("valid JSON plan");
    assert_eq!(value["result"]["planned"][0]["source"], name);
}

#[cfg(unix)]
#[test]
fn rewrite_directory_blocks_dangling_destination_links() {
    use std::os::unix::fs::symlink;

    let directory = tempdir().expect("temporary directory");
    let source = directory.path().join("docs");
    let output = directory.path().join("rewritten");
    fs::create_dir(&source).expect("create docs");
    fs::create_dir(&output).expect("create output");
    fs::write(source.join("a.txt"), "safe\n").expect("write source");
    symlink(output.join("missing.txt"), output.join("a.txt"))
        .expect("create dangling destination link");

    binary()
        .args(["--format", "json", "rewrite", "--dry-run", "--output-dir"])
        .arg(&output)
        .arg(&source)
        .assert()
        .success()
        .stdout(predicate::str::contains("\"reason\": \"collision\""))
        .stdout(predicate::str::contains("\"planned_count\": \"0\""));
}

#[cfg(unix)]
#[test]
fn rewrite_directory_refuses_an_output_root_aliased_inside_source() {
    use std::os::unix::fs::symlink;

    let directory = tempdir().expect("temporary directory");
    let source = directory.path().join("docs");
    let alias = directory.path().join("alias");
    fs::create_dir(&source).expect("create docs");
    fs::write(source.join("a.txt"), "safe\n").expect("write source");
    symlink(&source, &alias).expect("create source alias");

    binary()
        .args(["--format", "json", "rewrite", "--dry-run", "--output-dir"])
        .arg(alias.join("nested-output"))
        .arg(&source)
        .assert()
        .code(3)
        .stderr(predicate::str::contains("\"code\": \"policy_refusal\""));
}

#[test]
fn rewrite_standard_input_is_accepted_then_refused() {
    binary()
        .args(["--format", "json", "rewrite", "-"])
        .write_stdin(b"Hello world\n".to_vec())
        .assert()
        .code(3)
        .stderr(predicate::str::contains("\"command\": \"rewrite\""))
        .stderr(predicate::str::contains("\"code\": \"policy_refusal\""));
}

fn fake_generation_qualification(
    installed: &rewrite_model::InstalledArtifact,
) -> rewrite_model::QualificationRecord {
    use rewrite_model::{
        ArtifactRole, HardwareTier, LicenseDecision, QUALIFICATION_SCHEMA_VERSION,
        QualificationRecord, QualificationStatus, RuntimeIdentity,
    };
    use rewrite_types::Digest;

    QualificationRecord {
        schema_version: QUALIFICATION_SCHEMA_VERSION,
        artifact_id: installed.artifact_id.clone(),
        artifact_digest: installed.artifact_digest.clone(),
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

fn seed_historical_legacy_v1_generation(
    root: &std::path::Path,
) -> (std::path::PathBuf, String, String) {
    use rewrite_model::{
        ARTIFACT_MANIFEST_SCHEMA_VERSION, ActivationId, ArtifactId, ArtifactManifest, ArtifactRole,
        ArtifactSource, DeclaredCapabilities, InstalledArtifact, LicenseRecord,
    };
    use rewrite_model_store::{ArtifactStateStore, StoreError};
    use rewrite_types::Digest;

    let artifact_bytes = b"cli conformance artifact";
    let artifact_file = root.join("model.gguf");
    fs::write(&artifact_file, artifact_bytes).expect("write artifact");
    let digest = Digest::sha256(artifact_bytes);
    let artifact_id = ArtifactId::from_digest(digest.clone());
    let manifest = ArtifactManifest {
        schema_version: ARTIFACT_MANIFEST_SCHEMA_VERSION,
        artifact_id: artifact_id.clone(),
        source: ArtifactSource {
            origin: "fixture/model".to_owned(),
            revision: "fixture".to_owned(),
        },
        artifact_digest: digest.clone(),
        byte_size: u64::try_from(artifact_bytes.len()).expect("fixture size"),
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
    };
    let manifest_path = root.join("manifest.json");
    fs::write(
        &manifest_path,
        serde_json::to_vec(&manifest).expect("encode manifest"),
    )
    .expect("write manifest");
    let data = root.join("data");
    binary()
        .arg("--data-dir")
        .arg(&data)
        .args(["model", "import"])
        .arg(&artifact_file)
        .arg("--manifest")
        .arg(&manifest_path)
        .assert()
        .success();
    let installed = InstalledArtifact {
        artifact_id: artifact_id.clone(),
        artifact_digest: digest.clone(),
        byte_size: u64::try_from(artifact_bytes.len()).expect("fixture size"),
        storage_key: format!("artifacts/{}", artifact_id.digest().as_str()),
    };
    let qualification = fake_generation_qualification(&installed);
    let qualification_id = qualification
        .qualification_id()
        .expect("fixture qualification");
    let db_path = data.join("artifact-state.sqlite3");
    let mut store = ArtifactStateStore::open_existing_writable_exact(&db_path).expect("open store");
    store
        .put_qualification(&qualification)
        .expect("store qualification");
    assert!(matches!(
        store.activate(
            ActivationId::from_digest(Digest::sha256(b"cli-conformance")),
            ArtifactRole::Generation,
            &installed,
            &qualification_id,
        ),
        Err(StoreError::LegacyGenerationActivationDeauthorized)
    ));
    drop(store);

    insert_historical_legacy_v1_binding(
        &db_path,
        artifact_id.digest().as_str(),
        digest.as_str(),
        qualification_id.digest().as_str(),
    );
    (
        data,
        artifact_id.digest().as_str().to_owned(),
        qualification_id.digest().as_str().to_owned(),
    )
}

fn insert_historical_legacy_v1_binding(
    db_path: &std::path::Path,
    artifact_id: &str,
    artifact_digest: &str,
    qualification_id: &str,
) {
    use rusqlite::{Connection, params};

    let record_json = serde_json::json!({
        "role": "generation",
        "artifact_id": artifact_id,
        "artifact_digest": artifact_digest,
        "qualification_id": qualification_id,
    });
    let conn = Connection::open(db_path).expect("open sqlite");
    conn.execute(
        "INSERT INTO active_bindings (role, artifact_id, qualification_id, record_json)
         VALUES ('generation', ?1, ?2, ?3)",
        params![artifact_id, qualification_id, record_json.to_string()],
    )
    .expect("seed historical legacy v1 row");
}

#[test]
fn rewrite_refuses_historical_legacy_v1_generation_binding() {
    let directory = tempdir().expect("temporary directory");
    let source_doc = directory.path().join("source.txt");
    let output = directory.path().join("out.txt");
    fs::write(&source_doc, "Hello world\n").expect("write source");
    let (data, _, _) = seed_historical_legacy_v1_generation(directory.path());
    binary()
        .arg("--data-dir")
        .arg(&data)
        .args(["--format", "json", "rewrite"])
        .arg(&source_doc)
        .arg("--output")
        .arg(&output)
        .assert()
        .code(3)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("\"command\": \"rewrite\""))
        .stderr(predicate::str::contains("\"code\": \"policy_refusal\""))
        .stderr(predicate::str::contains(
            "\"reason\": \"legacy_generation_binding_inactive\"",
        ))
        .stderr(predicate::str::contains("Hello world").not());
    assert!(!output.exists(), "refused rewrite must not create output");
}

#[test]
fn legacy_v1_binding_is_reported_inactive_and_marking_assurance_stays_unresolved() {
    let directory = tempdir().expect("temporary directory");
    let (data, artifact_id, qualification_id) =
        seed_historical_legacy_v1_generation(directory.path());

    let doctor = binary()
        .arg("--data-dir")
        .arg(&data)
        .args(["--format", "json", "doctor"])
        .output()
        .expect("run doctor");
    assert!(doctor.status.success());
    let doctor_text = String::from_utf8(doctor.stdout).expect("utf-8 doctor output");
    let doctor_json: serde_json::Value = serde_json::from_str(&doctor_text).expect("doctor json");
    let doctor_result = &doctor_json["result"];
    assert_eq!(doctor_result["marking_assurance"], "unresolved");
    assert_eq!(
        doctor_result["repository"]["active_generation"]["status"],
        "absent"
    );
    assert_eq!(
        doctor_result["repository"]["active_generation"]["legacy_v1_generation_binding"]["status"],
        "inactive_deauthorized"
    );
    assert_eq!(
        doctor_result["repository"]["active_generation"]["legacy_v1_generation_binding"]["artifact_id"],
        artifact_id
    );
    assert_eq!(
        doctor_result["repository"]["active_generation"]["legacy_v1_generation_binding"]["qualification_id"],
        qualification_id
    );
    assert!(!doctor_text.contains("\"status\": \"present\""));
    assert!(!doctor_text.contains("No known intentional marker"));
    assert!(!doctor_text.contains("absent_by_direct_inspection"));

    binary()
        .arg("--data-dir")
        .arg(&data)
        .args(["--format", "text", "doctor"])
        .assert()
        .success()
        .stdout(predicate::str::contains("marking_assurance: unresolved"))
        .stdout(predicate::str::contains("active_generation: absent"))
        .stdout(predicate::str::contains(
            "legacy_v1_generation_binding: inactive_deauthorized",
        ));
}

#[test]
fn legacy_v1_binding_model_inspection_never_reports_generation_active() {
    let directory = tempdir().expect("temporary directory");
    let (data, artifact_id, _) = seed_historical_legacy_v1_generation(directory.path());

    let listed = binary()
        .arg("--data-dir")
        .arg(&data)
        .args(["--format", "json", "model", "list"])
        .output()
        .expect("run model list");
    assert!(listed.status.success());
    let listed_json: serde_json::Value =
        serde_json::from_slice(&listed.stdout).expect("parse model list");
    assert_eq!(
        listed_json["result"]["artifacts"][0]["active_roles"],
        serde_json::json!([])
    );
    assert_eq!(
        listed_json["result"]["artifacts"][0]["legacy_inactive_roles"],
        serde_json::json!(["generation"])
    );
    assert_eq!(
        listed_json["result"]["active_generation"]["status"],
        "absent"
    );
    assert_eq!(
        listed_json["result"]["active_generation"]["legacy_v1_generation_binding"]["status"],
        "inactive_deauthorized"
    );

    let inspected = binary()
        .arg("--data-dir")
        .arg(&data)
        .args(["--format", "json", "model", "inspect", &artifact_id])
        .output()
        .expect("run model inspect");
    assert!(inspected.status.success());
    let inspected_json: serde_json::Value =
        serde_json::from_slice(&inspected.stdout).expect("parse model inspect");
    assert_eq!(
        inspected_json["result"]["active_roles"],
        serde_json::json!([])
    );
    assert_eq!(
        inspected_json["result"]["legacy_inactive_roles"],
        serde_json::json!(["generation"])
    );
    assert_eq!(
        inspected_json["result"]["active_generation"]["status"],
        "absent"
    );

    let inventory = binary()
        .arg("--data-dir")
        .arg(&data)
        .args(["--format", "json", "model", "inventory"])
        .output()
        .expect("run model inventory");
    assert!(inventory.status.success());
    let inventory_json: serde_json::Value =
        serde_json::from_slice(&inventory.stdout).expect("parse model inventory");
    assert_eq!(
        inventory_json["result"]["registered"][0]["active_roles"],
        serde_json::json!([])
    );
    assert_eq!(
        inventory_json["result"]["registered"][0]["legacy_inactive_roles"],
        serde_json::json!(["generation"])
    );
    assert_eq!(
        inventory_json["result"]["active_generation"]["status"],
        "absent"
    );
}

#[test]
fn rewrite_dry_run_and_existing_output_refusal_are_non_replacing() {
    let directory = tempdir().expect("temporary directory");
    let source_doc = directory.path().join("source.txt");
    let output = directory.path().join("out.txt");
    let trace = directory.path().join("trace.json");
    fs::write(&source_doc, "Hello world\n").expect("write source");
    let (data, _, _) = seed_historical_legacy_v1_generation(directory.path());

    binary()
        .arg("-D")
        .arg(&data)
        .args(["--format", "json", "rewrite", "--diff", "--dry-run"])
        .arg(&source_doc)
        .arg("-o")
        .arg(&output)
        .arg("--trace")
        .arg(&trace)
        .assert()
        .code(3)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("\"command\": \"rewrite\""))
        .stderr(predicate::str::contains(
            "\"reason\": \"legacy_generation_binding_inactive\"",
        ))
        .stderr(predicate::str::contains("Hello world").not());
    assert!(!output.exists(), "refused dry-run must not create --output");
    assert!(!trace.exists(), "refused dry-run must not create --trace");
    assert_eq!(
        fs::read(&source_doc).expect("source remains"),
        b"Hello world\n"
    );

    fs::write(&output, b"keep existing").expect("write existing destination");
    binary()
        .arg("-D")
        .arg(&data)
        .args(["--format", "json", "rewrite"])
        .arg(&source_doc)
        .arg("-o")
        .arg(&output)
        .assert()
        .code(3)
        .stderr(predicate::str::contains("\"command\": \"rewrite\""))
        .stderr(predicate::str::contains("\"code\": \"output_exists\""));
    assert_eq!(fs::read(&output).expect("dest remains"), b"keep existing");
}

#[test]
fn rewrite_in_place_dry_run_with_legacy_binding_does_not_mutate() {
    let directory = tempdir().expect("temporary directory");
    let source_doc = directory.path().join("draft.txt");
    fs::write(&source_doc, "Hello world\n").expect("write source");
    let (data, _, _) = seed_historical_legacy_v1_generation(directory.path());

    binary()
        .arg("-D")
        .arg(&data)
        .args(["--format", "json", "rewrite", "-i", "--dry-run"])
        .arg(&source_doc)
        .assert()
        .code(3)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains(
            "\"reason\": \"legacy_generation_binding_inactive\"",
        ));
    assert_eq!(
        fs::read(&source_doc).expect("source remains"),
        b"Hello world\n"
    );
    assert!(!directory.path().join("draft.txt.retonr-backup").exists());
}
