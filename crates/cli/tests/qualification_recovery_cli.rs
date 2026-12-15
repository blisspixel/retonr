use std::{fs, path::Path};

use assert_cmd::Command;
use rewrite_app::CandidateGenerationEvidenceRepository;
use rewrite_model_store::ArtifactStateStore;
use rewrite_types::Digest;
use rusqlite::{Connection, params};
use tempfile::tempdir;

fn binary() -> Command {
    Command::cargo_bin("retonr").expect("compiled CLI")
}

fn digest_hex(label: &str) -> String {
    Digest::sha256(label.as_bytes()).as_str().to_owned()
}

fn init_empty_schema20_repo(data: &Path) -> String {
    fs::create_dir_all(data).expect("create data dir");
    fs::write(data.join(".artifact-repository.lock"), b"").expect("create repository lock");
    let store =
        ArtifactStateStore::open(&data.join("artifact-state.sqlite3")).expect("init schema 20");
    drop(store);
    let evidence =
        CandidateGenerationEvidenceRepository::initialize(data).expect("init evidence root");
    let root_id = evidence.root_id().as_str().to_owned();
    drop(evidence);
    root_id
}

struct SeededPlan {
    plan: String,
    policy: String,
    projection: String,
    suite: String,
    target_system: String,
    baseline_system: String,
    attempt: String,
}

#[expect(
    clippy::too_many_lines,
    reason = "seeds one foreign-key-valid schema-20 plan and policy fixture"
)]
fn seed_preregistered_plan(db: &Path, label: &str) -> SeededPlan {
    let stub = b"{\"schema_version\":1}".as_slice();
    let runtime_set = digest_hex(&format!("{label}-rt-set"));
    let runtime_pkg = digest_hex(&format!("{label}-rt-pkg"));
    let runtime_build = digest_hex(&format!("{label}-rt-build"));
    let runtime_state = digest_hex(&format!("{label}-rt-state"));
    let model_set = digest_hex(&format!("{label}-mdl-set"));
    let model_pkg = digest_hex(&format!("{label}-mdl-pkg"));
    let model_art = digest_hex(&format!("{label}-mdl-art"));
    let eff_pkg = digest_hex(&format!("{label}-eff-pkg"));
    let target_sys = digest_hex(&format!("{label}-target-sys"));
    let baseline_sys = digest_hex(&format!("{label}-baseline-sys"));
    let cluster = digest_hex(&format!("{label}-cluster"));
    let contract = digest_hex(&format!("{label}-contract"));
    let case_id = digest_hex(&format!("{label}-case"));
    let suite = digest_hex(&format!("{label}-suite"));
    let repetition = digest_hex(&format!("{label}-rep"));
    let attempt = digest_hex(&format!("{label}-attempt"));
    let selection = digest_hex(&format!("{label}-selection"));
    let plan = digest_hex(&format!("{label}-plan"));
    let policy = digest_hex(&format!("{label}-policy"));
    let projection = digest_hex(&format!("{label}-projection"));

    let conn = Connection::open(db).expect("open sqlite");
    conn.execute_batch("PRAGMA foreign_keys = ON;")
        .expect("enable fk");
    conn.execute(
        "INSERT INTO artifact_set_manifests (artifact_set_id, record_json) VALUES (?1, ?2)",
        params![&runtime_set, "{}"],
    )
    .expect("runtime set");
    conn.execute(
        "INSERT INTO artifact_set_manifests (artifact_set_id, record_json) VALUES (?1, ?2)",
        params![&model_set, "{}"],
    )
    .expect("model set");
    conn.execute(
        "INSERT INTO runtime_package_manifests (
            runtime_package_manifest_id, artifact_set_id, record_json
        ) VALUES (?1, ?2, ?3)",
        params![&runtime_pkg, &runtime_set, "{}"],
    )
    .expect("runtime pkg");
    conn.execute(
        "INSERT INTO runtime_build_identities (
            runtime_build_id, record_json
        ) VALUES (?1, ?2)",
        params![&runtime_build, "{}"],
    )
    .expect("runtime build");
    conn.execute(
        "INSERT INTO effective_runtime_states (
            effective_runtime_state_id, runtime_build_id, record_json
        ) VALUES (?1, ?2, ?3)",
        params![&runtime_state, &runtime_build, "{}"],
    )
    .expect("runtime state");
    conn.execute(
        "INSERT INTO model_package_manifests (
            model_package_manifest_id, artifact_set_id, record_json
        ) VALUES (?1, ?2, ?3)",
        params![&model_pkg, &model_set, "{}"],
    )
    .expect("model pkg");
    conn.execute(
        "INSERT INTO effective_package_evidence_v2 (
            effective_package_evidence_v2_id, artifact_set_id, runtime_build_id,
            effective_runtime_state_id, member_count, canonical_json
        ) VALUES (?1, ?2, ?3, ?4, 1, ?5)",
        params![&eff_pkg, &model_set, &runtime_build, &runtime_state, stub],
    )
    .expect("effective pkg");
    for sys in [&target_sys, &baseline_sys] {
        conn.execute(
            "INSERT INTO generation_system_records (
                generation_system_id, runtime_package_manifest_id, runtime_build_id,
                effective_runtime_state_id, model_artifact_set_id, model_package_manifest_id,
                model_artifact_id, effective_package_evidence_v2_id, canonical_json
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                sys,
                &runtime_pkg,
                &runtime_build,
                &runtime_state,
                &model_set,
                &model_pkg,
                &model_art,
                &eff_pkg,
                stub
            ],
        )
        .expect("system record");
    }
    conn.execute(
        "INSERT INTO generation_cluster_records (generation_cluster_id, canonical_json)
         VALUES (?1, ?2)",
        params![&cluster, stub],
    )
    .expect("cluster");
    conn.execute(
        "INSERT INTO generation_deterministic_case_contracts (contract_digest, canonical_json)
         VALUES (?1, ?2)",
        params![&contract, stub],
    )
    .expect("contract");
    conn.execute(
        "INSERT INTO generation_case_manifests (
            generation_case_id, generation_cluster_id, deterministic_case_contract_digest,
            canonical_json
        ) VALUES (?1, ?2, ?3, ?4)",
        params![&case_id, &cluster, &contract, stub],
    )
    .expect("case");
    conn.execute(
        "INSERT INTO generation_suite_manifests (
            generation_suite_manifest_id, case_count, canonical_json
        ) VALUES (?1, 1, ?2)",
        params![&suite, stub],
    )
    .expect("suite");
    conn.execute(
        "INSERT INTO generation_repetition_records (
            generation_repetition_id, generation_suite_manifest_id, repetition_ordinal,
            canonical_json
        ) VALUES (?1, ?2, 0, ?3)",
        params![&repetition, &suite, stub],
    )
    .expect("repetition");
    conn.execute(
        "INSERT INTO planned_candidate_attempts (
            planned_candidate_attempt_id, generation_suite_manifest_id, generation_case_id,
            generation_cluster_id, generation_repetition_id, generation_system_id,
            attempt_ordinal, canonical_json
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7)",
        params![
            &attempt,
            &suite,
            &case_id,
            &cluster,
            &repetition,
            &target_sys,
            stub
        ],
    )
    .expect("planned attempt");
    conn.execute(
        "INSERT INTO candidate_selection_policies (
            candidate_selection_policy_id, generation_suite_manifest_id, entry_count,
            canonical_json
        ) VALUES (?1, ?2, 1, ?3)",
        params![&selection, &suite, stub],
    )
    .expect("selection policy");
    conn.execute(
        "INSERT INTO generation_qualification_plans (
            generation_qualification_plan_id, generation_suite_manifest_id,
            candidate_selection_policy_id, repetition_count, generation_system_count,
            planned_attempt_count, canonical_json
        ) VALUES (?1, ?2, ?3, 1, 2, 1, ?4)",
        params![&plan, &suite, &selection, stub],
    )
    .expect("plan");
    conn.execute(
        "INSERT INTO generation_qualification_plan_systems (
            generation_qualification_plan_id, plan_ordinal, generation_system_id
        ) VALUES (?1, 0, ?2)",
        params![&plan, &target_sys],
    )
    .expect("plan system");
    conn.execute(
        "INSERT INTO generation_qualification_plan_attempts (
            generation_qualification_plan_id, plan_ordinal, planned_candidate_attempt_id
        ) VALUES (?1, 0, ?2)",
        params![&plan, &attempt],
    )
    .expect("plan attempt");
    conn.execute(
        "INSERT INTO generation_qualification_operation_policies (
            operation_policy_id, generation_qualification_plan_id, suite_manifest_id,
            target_generation_system_id, baseline_generation_system_id, canonical_json
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![&policy, &plan, &suite, &target_sys, &baseline_sys, stub],
    )
    .expect("policy");
    conn.execute(
        "INSERT INTO generation_qualification_request_projections (
            request_projection_id, operation_policy_id, generation_qualification_plan_id,
            suite_manifest_id, target_generation_system_id, baseline_generation_system_id,
            entry_count, canonical_json
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7)",
        params![
            &projection,
            &policy,
            &plan,
            &suite,
            &target_sys,
            &baseline_sys,
            stub
        ],
    )
    .expect("projection");

    SeededPlan {
        plan,
        policy,
        projection,
        suite,
        target_system: target_sys,
        baseline_system: baseline_sys,
        attempt,
    }
}

fn insert_precursor(db: &Path, seeded: &SeededPlan, label: &str) {
    let conn = Connection::open(db).expect("open sqlite");
    conn.execute_batch("PRAGMA foreign_keys = ON;")
        .expect("enable fk");
    conn.execute(
        "INSERT INTO candidate_generation_attempt_precursors (
            candidate_generation_attempt_precursor_id, generation_qualification_plan_id,
            planned_candidate_attempt_id, structured_request_binding_id, canonical_json
        ) VALUES (?1, ?2, ?3, ?4, X'7B7D')",
        params![
            digest_hex(&format!("{label}-precursor")),
            &seeded.plan,
            &seeded.attempt,
            digest_hex(&format!("{label}-struct-req")),
        ],
    )
    .expect("insert precursor");
}

#[expect(
    clippy::too_many_lines,
    reason = "inserts one foreign-key-valid schema-11 non-completed terminal receipt fixture"
)]
fn insert_noncompleted_terminal_receipt(db: &Path, seeded: &SeededPlan, label: &str) {
    let stub = b"{\"schema_version\":1}".as_slice();
    let plat = digest_hex(&format!("{label}-plat"));
    let lic = digest_hex(&format!("{label}-lic"));
    let ledger = digest_hex(&format!("{label}-ledger"));
    let rep = digest_hex(&format!("{label}-rep-manifest"));
    let res = digest_hex(&format!("{label}-res-manifest"));
    let human = digest_hex(&format!("{label}-human-manifest"));
    let receipt = digest_hex(&format!("{label}-receipt"));
    let interruption = digest_hex(&format!("{label}-interruption"));

    let conn = Connection::open(db).expect("open sqlite");
    conn.execute_batch("PRAGMA foreign_keys = ON;")
        .expect("enable fk");
    conn.execute(
        "INSERT INTO generation_qualification_platform_evidence (
            generation_qualification_platform_evidence_id, operation_policy_id,
            request_projection_id, target_generation_system_id, status, reason, canonical_json
        ) VALUES (?1, ?2, ?3, ?4, 'supported', 'reviewed_managed_linux_native_cpu', ?5)",
        params![
            &plat,
            &seeded.policy,
            &seeded.projection,
            &seeded.target_system,
            stub
        ],
    )
    .expect("platform");
    conn.execute(
        "INSERT INTO generation_qualification_license_evidence (
            generation_qualification_license_evidence_id, operation_policy_id,
            request_projection_id, target_generation_system_id, permission, decision, reason,
            canonical_json
        ) VALUES (?1, ?2, ?3, ?4, 'local_generation', 'local_use_only',
                  'approved_local_generation', ?5)",
        params![
            &lic,
            &seeded.policy,
            &seeded.projection,
            &seeded.target_system,
            stub
        ],
    )
    .expect("license");
    for (table, col, id) in [
        (
            "generation_attempt_ledger_manifests",
            "generation_attempt_ledger_manifest_id",
            &ledger,
        ),
        (
            "generation_repeatability_evidence_manifests",
            "generation_repeatability_evidence_manifest_id",
            &rep,
        ),
        (
            "generation_resource_evidence_manifests",
            "generation_resource_evidence_manifest_id",
            &res,
        ),
        (
            "generation_human_adjudication_evidence_manifests",
            "generation_human_adjudication_evidence_manifest_id",
            &human,
        ),
    ] {
        let sql = format!(
            "INSERT INTO {table} (
                {col}, generation_system_id, generation_qualification_plan_id,
                generation_suite_manifest_id, evidence_item_count, status, canonical_json
            ) VALUES (?1, ?2, ?3, ?4, 0, 'skipped', ?5)"
        );
        conn.execute(
            &sql,
            params![id, &seeded.target_system, &seeded.plan, &seeded.suite, stub],
        )
        .expect("phase manifest");
    }
    conn.execute(
        "INSERT INTO generation_qualification_operation_receipts (
            generation_qualification_operation_receipt_id, operation_policy_id,
            request_projection_id, generation_qualification_plan_id, generation_suite_manifest_id,
            target_generation_system_id, baseline_generation_system_id,
            generation_qualification_platform_evidence_id,
            generation_qualification_license_evidence_id,
            generation_attempt_ledger_manifest_id,
            generation_repeatability_evidence_manifest_id,
            generation_resource_evidence_manifest_id,
            generation_human_adjudication_evidence_manifest_id,
            elapsed_nanoseconds, peak_concurrent_attempts,
            terminal_status, finalization_status, canonical_json
        ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13,
            1000000, 0, 'cancelled', 'not_required', ?14
        )",
        params![
            &receipt,
            &seeded.policy,
            &seeded.projection,
            &seeded.plan,
            &seeded.suite,
            &seeded.target_system,
            &seeded.baseline_system,
            &plat,
            &lic,
            &ledger,
            &rep,
            &res,
            &human,
            stub,
        ],
    )
    .expect("cancelled receipt");
    conn.execute(
        "INSERT INTO generation_qualification_phase_interruption_records (
            generation_qualification_phase_interruption_record_id,
            generation_qualification_operation_receipt_id, operation_policy_id,
            target_generation_system_id, generation_qualification_plan_id,
            generation_suite_manifest_id, phase, checkpoint, planned_candidate_attempt_id,
            reason, terminal_status, canonical_json
        ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6, 'attempt_ledger', 'evidence_acquisition', ?7,
            'cancelled', 'cancelled', ?8
        )",
        params![
            &interruption,
            &receipt,
            &seeded.policy,
            &seeded.target_system,
            &seeded.plan,
            &seeded.suite,
            &seeded.attempt,
            stub
        ],
    )
    .expect("interruption");
}

fn assert_doctor_checkpoint_and_staging_output(data: &Path) {
    let doctor_json_out = binary()
        .arg("--data-dir")
        .arg(data)
        .args(["--format", "json", "doctor"])
        .output()
        .expect("run doctor json");
    assert_eq!(doctor_json_out.status.code(), Some(5));
    assert_eq!(doctor_json_out.stderr, [] as [u8; 0]);
    let doctor_json: serde_json::Value =
        serde_json::from_slice(&doctor_json_out.stdout).expect("parse doctor json");
    let doctor_result = &doctor_json["result"];
    let actions = doctor_result["repository"]["recovery_actions"]
        .as_array()
        .expect("recovery_actions array");
    let action_strings: Vec<&str> = actions.iter().filter_map(|v| v.as_str()).collect();
    assert!(action_strings.contains(&"qualification.closeout_interrupted"));
    assert!(action_strings.contains(&"qualification.clean_staging"));
    assert_eq!(
        doctor_result["repository"]["pending_operations"]["qualification_plans"],
        "1"
    );
    assert_eq!(
        doctor_result["repository"]["pending_operations"]["qualification_staging"]["status"],
        "orphaned_entries"
    );
    assert_eq!(
        doctor_result["repository"]["pending_operations"]["qualification_staging"]["orphaned_entries"],
        "1"
    );
    assert_eq!(
        doctor_result["repository"]["pending_operations"]["qualification_plan_details"][0]["state"],
        "checkpoint_only"
    );
    assert_eq!(
        doctor_result["repository"]["pending_operations"]["qualification_plan_details"][0]["closeout_eligible"],
        true
    );

    let doctor_text_out = binary()
        .arg("--data-dir")
        .arg(data)
        .args(["--format", "text", "doctor"])
        .output()
        .expect("run doctor text");
    assert_eq!(doctor_text_out.status.code(), Some(5));
    let doctor_text = String::from_utf8(doctor_text_out.stdout).expect("utf8 doctor text");
    assert!(doctor_text.contains("pending_qualification_plans: 1"));
    assert!(doctor_text.contains("qualification_staging: orphaned_entries orphaned_entries=1"));
    assert!(doctor_text.contains("state=checkpoint_only"));
    assert!(doctor_text.contains("qualification.closeout_interrupted"));
    assert!(doctor_text.contains("qualification.clean_staging"));
}

#[test]
fn doctor_and_pending_operations_surface_checkpoint_and_staging_read_only() {
    let directory = tempdir().expect("tempdir");
    let data = directory.path().join("repo");
    let _root_id = init_empty_schema20_repo(&data);
    let db = data.join("artifact-state.sqlite3");
    let seeded = seed_preregistered_plan(&db, "checkpoint");
    insert_precursor(&db, &seeded, "checkpoint");
    let staging_file = data
        .join("generation-evidence")
        .join(".staging")
        .join("stale-stage.bin");
    fs::write(&staging_file, b"stale staging bytes").expect("write stale staging");

    let db_before = fs::read(&db).expect("db before");
    let staging_before = fs::read(&staging_file).expect("staging before");

    assert_doctor_checkpoint_and_staging_output(&data);

    let pending_json_out = binary()
        .arg("--data-dir")
        .arg(&data)
        .args(["--format", "json", "model", "pending-operations"])
        .output()
        .expect("run pending-operations json");
    assert!(pending_json_out.status.success());
    let pending_json: serde_json::Value =
        serde_json::from_slice(&pending_json_out.stdout).expect("parse pending json");
    let pending_result = &pending_json["result"];
    assert_eq!(
        pending_result["qualification_staging"]["status"],
        "orphaned_entries"
    );
    assert_eq!(
        pending_result["qualification_plans"][0]["plan_id"],
        seeded.plan
    );
    assert_eq!(
        pending_result["qualification_plans"][0]["state"],
        "checkpoint_only"
    );

    let pending_text_out = binary()
        .arg("--data-dir")
        .arg(&data)
        .args(["--format", "text", "model", "pending-operations"])
        .output()
        .expect("run pending-operations text");
    assert!(pending_text_out.status.success());
    let pending_text = String::from_utf8(pending_text_out.stdout).expect("utf8 pending text");
    assert!(pending_text.contains("pending_qualification_plans: 1"));
    assert!(pending_text.contains("state=checkpoint_only"));
    assert!(pending_text.contains("closeout_eligible=yes"));

    // Strictly read-only: neither SQLite nor disk staging bytes changed.
    assert_eq!(fs::read(&db).expect("db after"), db_before);
    assert_eq!(
        fs::read(&staging_file).expect("staging after"),
        staging_before
    );
}

#[test]
fn doctor_reports_publication_orphan_and_clean_closed_terminal_plan_accurately() {
    let directory = tempdir().expect("tempdir");
    let data = directory.path().join("repo");
    let _root_id = init_empty_schema20_repo(&data);
    let db = data.join("artifact-state.sqlite3");
    let seeded = seed_preregistered_plan(&db, "orphan");
    let bundle_hex = digest_hex("orphan-bundle");
    let orphan_dir = data
        .join("generation-evidence")
        .join("bundles")
        .join("v1")
        .join(&seeded.plan)
        .join(&seeded.attempt)
        .join(&bundle_hex);
    fs::create_dir_all(&orphan_dir).expect("create orphan bundle dir");

    let db_before = fs::read(&db).expect("db before");
    let out = binary()
        .arg("--data-dir")
        .arg(&data)
        .args(["--format", "json", "doctor"])
        .output()
        .expect("run doctor on publication orphan");
    assert_eq!(out.status.code(), Some(5));
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).expect("parse json");
    let result = &json["result"];
    assert_eq!(
        result["repository"]["pending_operations"]["qualification_plan_details"][0]["state"],
        "publication_orphan"
    );
    assert_eq!(
        result["repository"]["pending_operations"]["qualification_plan_details"][0]["has_publication_orphans"],
        true
    );
    assert_eq!(fs::read(&db).expect("db after"), db_before);
    assert!(orphan_dir.is_dir());

    // After explicit schema-11 non-completed closeout, doctor exits 0 with no recovery actions.
    insert_noncompleted_terminal_receipt(&db, &seeded, "orphan");
    let closed_out = binary()
        .arg("--data-dir")
        .arg(&data)
        .args(["--format", "json", "doctor"])
        .output()
        .expect("run doctor after terminal closeout");
    assert!(closed_out.status.success());
    let closed_json: serde_json::Value =
        serde_json::from_slice(&closed_out.stdout).expect("parse closed json");
    let closed_result = &closed_json["result"];
    assert_eq!(
        closed_result["repository"]["recovery_actions"],
        serde_json::json!([])
    );
    assert_eq!(
        closed_result["repository"]["pending_operations"]["qualification_plans"],
        "0"
    );
    assert_eq!(
        closed_result["repository"]["pending_operations"]["qualification_plan_details"][0]["state"],
        "terminal_failed"
    );
    assert_eq!(
        closed_result["repository"]["pending_operations"]["qualification_plan_details"][0]["has_terminal_receipt"],
        true
    );
    assert_eq!(
        closed_result["repository"]["pending_operations"]["qualification_plan_details"][0]["terminal_status"],
        "cancelled"
    );
}
