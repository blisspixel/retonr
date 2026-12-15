use rewrite_model::{ActivationId, ActiveArtifactBinding, ArtifactRole, QualificationInvalidation};
use rewrite_types::Digest;
use tempfile::tempdir;

use super::{ArtifactStateStore, fixture, populate, qualification_id};
use crate::StoreError;

#[test]
fn legacy_v1_activate_rejects_generation_while_embedding_remains_supported() {
    let directory = tempdir().expect("temporary directory");
    let mut store =
        ArtifactStateStore::open(&directory.path().join("state.db")).expect("open store");
    let mut value = fixture();
    value.manifest.declared_capabilities.roles =
        vec![ArtifactRole::Generation, ArtifactRole::Embedding];
    value.qualification.supported_roles = vec![ArtifactRole::Generation, ArtifactRole::Embedding];
    populate(&mut store, &value);

    let rejected = store.activate(
        ActivationId::from_digest(Digest::sha256(b"legacy-generation-blocked")),
        ArtifactRole::Generation,
        &value.installed,
        &qualification_id(&value),
    );
    assert!(matches!(
        rejected,
        Err(StoreError::LegacyGenerationActivationDeauthorized)
    ));
    let decisions: i64 = store
        .connection()
        .query_row("SELECT COUNT(*) FROM activation_decisions", [], |row| {
            row.get(0)
        })
        .expect("count activation decisions");
    assert_eq!(decisions, 0);
    assert_eq!(
        store
            .legacy_v1_generation_binding()
            .expect("inspect legacy generation binding"),
        None
    );

    let embedding = store
        .activate(
            ActivationId::from_digest(Digest::sha256(b"embedding-still-works")),
            ArtifactRole::Embedding,
            &value.installed,
            &qualification_id(&value),
        )
        .expect("non-generation legacy role remains supported");
    assert_eq!(embedding.role, ArtifactRole::Embedding);
    assert_eq!(
        store
            .active_binding(ArtifactRole::Embedding, |_| true)
            .expect("recover embedding binding"),
        Some(embedding)
    );
}

#[test]
fn historical_legacy_v1_generation_binding_stays_readable_and_never_populates_schema_20() {
    let directory = tempdir().expect("temporary directory");
    let mut store =
        ArtifactStateStore::open(&directory.path().join("state.db")).expect("open store");
    let mut value = fixture();
    value.manifest.declared_capabilities.roles = vec![ArtifactRole::Generation];
    value.qualification.supported_roles = vec![ArtifactRole::Generation];
    populate(&mut store, &value);

    let qual_id = qualification_id(&value);
    let legacy_binding = ActiveArtifactBinding {
        role: ArtifactRole::Generation,
        artifact_id: value.installed.artifact_id.clone(),
        artifact_digest: value.installed.artifact_digest.clone(),
        qualification_id: qual_id.clone(),
    };
    let encoded = serde_json::to_string(&legacy_binding).expect("serialize legacy binding");
    store
        .connection()
        .execute(
            "INSERT INTO active_bindings (role, artifact_id, qualification_id, record_json)
             VALUES ('generation', ?1, ?2, ?3)",
            rusqlite::params![
                legacy_binding.artifact_id.digest().as_str(),
                qual_id.digest().as_str(),
                encoded
            ],
        )
        .expect("seed historical legacy v1 generation binding");

    // Historical legacy v1 row remains readable through read-only APIs.
    assert_eq!(
        store
            .legacy_v1_generation_binding()
            .expect("read legacy v1 generation row"),
        Some(legacy_binding.clone())
    );
    assert_eq!(
        store
            .active_binding(ArtifactRole::Generation, |_| true)
            .expect("historical active_binding remains readable"),
        Some(legacy_binding.clone())
    );
    let inventory = store.artifact_inventory(1).expect("read inventory");
    assert_eq!(inventory[0].active_bindings, vec![legacy_binding]);

    // Schema-20 cold loader MUST NEVER promote or translate legacy v1 rows.
    assert_eq!(
        store
            .load_active_generation_binding_v1()
            .expect("schema-20 slot 1 remains empty"),
        None
    );

    // Historical legacy v1 row can still be deactivated or invalidated cleanly.
    store
        .deactivate(
            ActivationId::from_digest(Digest::sha256(b"clear-historical-legacy")),
            ArtifactRole::Generation,
        )
        .expect("deactivate historical legacy v1 binding");
    assert_eq!(
        store
            .legacy_v1_generation_binding()
            .expect("legacy binding cleared"),
        None
    );
    store
        .invalidate(&QualificationInvalidation {
            qualification_id: qual_id,
            reason_code: "legacy_retired".to_owned(),
        })
        .expect("invalidate historical legacy qualification");
}
