use rewrite_model::{
    ActiveArtifactBinding, ArtifactId, ArtifactRole, HardwareTier, InstalledArtifact,
    LicenseDecision, QUALIFICATION_SCHEMA_VERSION, QualificationRecord, QualificationStatus,
    RuntimeIdentity,
};
use rewrite_model_store::ArtifactStateStore;
use rewrite_types::Digest;
use tempfile::tempdir;

use super::{ARTIFACT_BYTES, imported_repository};
use crate::{
    ArtifactRepository, ArtifactRepositoryError, LegacyV1GenerationBindingSummary,
    Schema20ActiveGenerationState, artifact_storage::managed_storage_key,
};

#[test]
fn imported_artifact_is_not_an_active_generation_binding() {
    let (_directory, repository, _imported) = imported_repository();
    let binding = repository
        .active_generation_binding()
        .expect("imported repository is inspectable");
    assert!(binding.is_none());
}

#[test]
fn missing_repository_has_no_generation_binding() {
    let directory = tempdir().expect("temporary directory");
    let repository =
        ArtifactRepository::new(directory.path().join("missing")).expect("derive repository");
    assert!(matches!(
        repository.active_generation_binding(),
        Err(ArtifactRepositoryError::NotInitialized)
    ));
}

#[test]
fn historical_legacy_v1_generation_binding_is_ignored_by_schema_20_selection() {
    let (directory, repository, imported) = imported_repository();
    let installed = InstalledArtifact {
        artifact_id: imported.key.artifact_id().clone(),
        artifact_digest: imported.key.artifact_id().digest().clone(),
        byte_size: u64::try_from(ARTIFACT_BYTES.len()).expect("fixture size"),
        storage_key: managed_storage_key(imported.key.artifact_id().digest()),
    };
    let qualification = generation_qualification(&installed);
    let qualification_id = qualification
        .qualification_id()
        .expect("fixture qualification");
    {
        let store = ArtifactStateStore::open_existing_writable_exact(&repository.state_database())
            .expect("open writable store");
        store
            .put_qualification(&qualification)
            .expect("store qualification");
    }
    let legacy_binding = ActiveArtifactBinding {
        role: ArtifactRole::Generation,
        artifact_id: installed.artifact_id.clone(),
        artifact_digest: installed.artifact_digest.clone(),
        qualification_id: qualification_id.clone(),
    };
    let conn = rusqlite::Connection::open(repository.state_database()).expect("open sqlite");
    conn.execute(
        "INSERT INTO active_bindings (role, artifact_id, qualification_id, record_json)
         VALUES ('generation', ?1, ?2, ?3)",
        rusqlite::params![
            legacy_binding.artifact_id.digest().as_str(),
            qualification_id.digest().as_str(),
            serde_json::to_string(&legacy_binding).expect("encode legacy binding"),
        ],
    )
    .expect("seed historical legacy v1 generation binding");
    drop(conn);

    assert_eq!(
        repository
            .active_generation_binding()
            .expect("schema-20 binding remains absent despite legacy v1 row"),
        None
    );
    let inspection = repository
        .inspect_generation_binding()
        .expect("inspect combined generation state");
    assert_eq!(inspection.schema_20, Schema20ActiveGenerationState::Absent);
    assert_eq!(
        inspection.legacy_v1_generation,
        Some(LegacyV1GenerationBindingSummary {
            artifact_id: installed.artifact_id.clone(),
            qualification_id,
        })
    );
    let data = directory.path().join("data");
    assert!(matches!(
        crate::GroundedRewriteSelection::require_ready(Some(&data), None),
        Err(crate::AppError::GroundedLegacyBindingInactive)
    ));
    assert!(matches!(
        crate::GroundedRewriteSelection::require_ready(Some(&data), Some(&installed.artifact_id)),
        Err(crate::AppError::GroundedLegacyBindingInactive)
    ));
    let other = ArtifactId::from_digest(Digest::sha256(b"other"));
    assert!(matches!(
        crate::GroundedRewriteSelection::require_ready(Some(&data), Some(&other)),
        Err(crate::AppError::GroundedSelectionMismatch)
    ));
}

#[test]
fn schema_20_active_generation_binding_is_inspected_and_fails_closed_for_rewrite() {
    let harness =
        crate::generation_operation_authority::tests::support::ActiveSchema20Harness::new(true);
    let snapshot = harness
        .repository
        .active_generation_binding()
        .expect("inspect schema-20 binding")
        .expect("active schema-20 snapshot");
    assert_eq!(
        snapshot.active_generation_binding_id().digest().as_str(),
        harness.binding_id_hex
    );
    assert_eq!(
        snapshot.generation_system().model_artifact_id(),
        &harness.model_artifact_id
    );
    let selected = crate::GroundedRewriteSelection::select(
        Some(&harness.data_dir),
        Some(&harness.model_artifact_id),
    )
    .expect("select schema-20 binding");
    assert_eq!(selected, snapshot);

    let other = ArtifactId::from_digest(Digest::sha256(b"other"));
    assert!(matches!(
        crate::GroundedRewriteSelection::require_ready(Some(&harness.data_dir), Some(&other)),
        Err(crate::AppError::GroundedSelectionMismatch)
    ));
    #[cfg(not(target_os = "linux"))]
    assert!(matches!(
        crate::GroundedRewriteSelection::require_ready(Some(&harness.data_dir), None),
        Err(crate::AppError::GroundedUnsupportedPlatform)
    ));
    #[cfg(target_os = "linux")]
    assert!(matches!(
        crate::GroundedRewriteSelection::require_ready(Some(&harness.data_dir), None),
        Err(crate::AppError::GroundedOperationAuthorityUnavailable)
    ));

    harness.invalidate_active_qualification();
    assert!(matches!(
        harness.repository.active_generation_binding(),
        Err(ArtifactRepositoryError::ActiveGenerationLoad(
            rewrite_model_store::ActiveGenerationBindingLoadError::QualificationInvalidated { .. }
        ))
    ));
    assert!(matches!(
        crate::GroundedRewriteSelection::require_ready(Some(&harness.data_dir), None),
        Err(crate::AppError::GroundedBindingInvalidated)
    ));
}

fn generation_qualification(installed: &InstalledArtifact) -> QualificationRecord {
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
