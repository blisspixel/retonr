use rewrite_app::{ArtifactRepositoryPendingOperations, RegisteredArtifactBytes};
use rewrite_model::{ActiveArtifactBinding, ArtifactId, ArtifactRole, QualificationId};
use rewrite_types::Digest;

use super::{ModelOutput, RegisteredBytesSummary, partition_binding_roles, role_name};

#[test]
fn every_registered_byte_status_is_named_and_content_redacted() {
    let digest = Digest::sha256(b"unknown bytes");
    for (value, name) in [
        (RegisteredArtifactBytes::Verified, "verified"),
        (RegisteredArtifactBytes::Missing, "missing"),
        (RegisteredArtifactBytes::UnsafeEntry, "unsafe_entry"),
        (RegisteredArtifactBytes::AliasedEntry, "aliased_entry"),
        (
            RegisteredArtifactBytes::StateLayoutConflict,
            "state_layout_conflict",
        ),
        (
            RegisteredArtifactBytes::SizeConflict { observed_bytes: 7 },
            "size_conflict",
        ),
        (
            RegisteredArtifactBytes::DigestConflict {
                observed_digest: digest.clone(),
            },
            "digest_conflict",
        ),
        (
            RegisteredArtifactBytes::TooLargeToVerify { observed_bytes: 9 },
            "too_large_to_verify",
        ),
    ] {
        let summary = RegisteredBytesSummary::from(value);
        assert_eq!(summary.name(), name);
        let encoded = serde_json::to_string(&summary).expect("serialize byte status");
        assert!(!encoded.contains(digest.as_str()));
    }
}

#[test]
fn every_role_has_a_stable_name() {
    let names = ArtifactRole::ALL.map(role_name);
    assert_eq!(
        names,
        [
            "generation",
            "embedding",
            "speech_recognition",
            "voice_activity_detection",
            "speech_synthesis",
            "voice",
            "claim_extraction",
        ]
    );
}

#[test]
fn partition_binding_roles_never_reports_legacy_generation_as_active() {
    let digest = Digest::sha256(b"artifact");
    let bindings = vec![
        ActiveArtifactBinding {
            role: ArtifactRole::Generation,
            artifact_id: ArtifactId::from_digest(digest.clone()),
            artifact_digest: digest.clone(),
            qualification_id: QualificationId::from_digest(Digest::sha256(b"qual-gen")),
        },
        ActiveArtifactBinding {
            role: ArtifactRole::Embedding,
            artifact_id: ArtifactId::from_digest(digest.clone()),
            artifact_digest: digest,
            qualification_id: QualificationId::from_digest(Digest::sha256(b"qual-emb")),
        },
    ];
    let (active, legacy_inactive) = partition_binding_roles(&bindings);
    assert_eq!(active, vec!["embedding"]);
    assert_eq!(legacy_inactive, vec!["generation"]);
}

#[test]
fn pending_operation_output_is_actionable_and_redacted() {
    let key = rewrite_app::ArtifactInstallationKey::new(
        ArtifactId::from_digest(Digest::sha256(b"artifact")),
        7,
    )
    .expect("valid fixture key");
    let output = ModelOutput::pending_operations(&ArtifactRepositoryPendingOperations {
        artifact_removals: vec![key],
        artifact_set_removals: Vec::new(),
        qualification_reconciliation: rewrite_app::QualificationReconciliationInspection::empty(),
    });
    assert!(output.text.contains("pending_artifact_removals: 1"));
    assert!(output.text.contains("pending_artifact_set_removals: 0"));
    assert!(output.text.contains("generation=7"));
    assert_eq!(
        output.value["artifact_removals"][0]["installation_generation"],
        "7"
    );
    assert!(!output.text.contains("artifact-storage"));
    assert!(!output.value.to_string().contains("artifact-storage"));
}
