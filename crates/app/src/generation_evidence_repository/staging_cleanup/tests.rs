use std::fs;

use rewrite_model_store::CandidateGenerationEvidenceStorageRootId;
use rewrite_types::{CancellationToken, Digest};

use super::{QualificationStagingCleanupDisposition, QualificationStagingCleanupTarget};
use crate::{
    CandidateGenerationEvidenceRepository, CandidateGenerationEvidenceRepositoryError,
    symlink_test_support::skip_unavailable_link,
};

fn init_root(
    label: &str,
) -> (
    std::path::PathBuf,
    CandidateGenerationEvidenceStorageRootId,
    tempfile::TempDir,
) {
    let temporary = tempfile::tempdir().expect("tempdir");
    let data = temporary.path().join(label);
    fs::create_dir(&data).expect("create data dir");
    let repo = CandidateGenerationEvidenceRepository::initialize(&data).expect("init evidence");
    let root_id = repo.root_id().clone();
    drop(repo);
    (data, root_id, temporary)
}

#[test]
fn cleans_stale_file_and_nested_directory_and_is_idempotent() {
    let (data, root_id, _tmp) = init_root("clean-all");
    let staging = data.join("generation-evidence").join(".staging");
    let token = CancellationToken::new();

    let already = CandidateGenerationEvidenceRepository::clean_stale_staging(
        &data,
        Some(&root_id),
        &QualificationStagingCleanupTarget::All,
        &token,
    )
    .expect("clean empty staging");
    assert_eq!(
        already.disposition,
        QualificationStagingCleanupDisposition::AlreadyClean
    );
    assert_eq!(already.removed_entries, 0);

    fs::write(staging.join("leftover.tmp"), b"abcde").expect("write stale file");
    let nested = staging.join(".set-import-deadbeef").join("sub");
    fs::create_dir_all(&nested).expect("create stale tree");
    fs::write(nested.join("payload.bin"), b"0123456789").expect("write nested payload");

    let receipt = CandidateGenerationEvidenceRepository::clean_stale_staging(
        &data,
        Some(&root_id),
        &QualificationStagingCleanupTarget::All,
        &token,
    )
    .expect("clean stale staging");
    assert_eq!(receipt.storage_root_id, root_id);
    assert_eq!(
        receipt.disposition,
        QualificationStagingCleanupDisposition::Cleaned
    );
    assert_eq!(receipt.removed_entries, 2);
    assert_eq!(receipt.removed_files, 2);
    assert_eq!(receipt.removed_directories, 2);
    assert_eq!(receipt.removed_bytes, 15);
    assert!(staging.read_dir().expect("read staging").next().is_none());

    let repeat = CandidateGenerationEvidenceRepository::clean_stale_staging(
        &data,
        Some(&root_id),
        &QualificationStagingCleanupTarget::All,
        &token,
    )
    .expect("repeat clean");
    assert_eq!(
        repeat.disposition,
        QualificationStagingCleanupDisposition::AlreadyClean
    );
    assert_eq!(repeat.removed_entries, 0);
}

#[test]
fn cleans_single_selected_entry_and_leaves_others_untouched() {
    let (data, root_id, _tmp) = init_root("clean-entry");
    let staging = data.join("generation-evidence").join(".staging");
    fs::write(staging.join("keep.tmp"), b"keep").expect("keep");
    fs::write(staging.join("drop.tmp"), b"drop123").expect("drop");

    let receipt = CandidateGenerationEvidenceRepository::clean_stale_staging(
        &data,
        Some(&root_id),
        &QualificationStagingCleanupTarget::Entry("drop.tmp".to_owned()),
        &CancellationToken::new(),
    )
    .expect("clean single entry");
    assert_eq!(
        receipt.disposition,
        QualificationStagingCleanupDisposition::Cleaned
    );
    assert_eq!(receipt.removed_entries, 1);
    assert_eq!(receipt.removed_bytes, 7);
    assert!(staging.join("keep.tmp").is_file());
    assert!(!staging.join("drop.tmp").exists());
}

#[test]
fn refuses_cleanup_when_active_operation_lease_or_wrong_root_id_is_present() {
    let (data, root_id, _tmp) = init_root("busy-lease");
    let staging = data.join("generation-evidence").join(".staging");
    fs::write(staging.join("active.tmp"), b"busy").expect("write active");

    let active_lease =
        CandidateGenerationEvidenceRepository::open_existing(&data, &root_id).expect("lease");
    let error = CandidateGenerationEvidenceRepository::clean_stale_staging(
        &data,
        Some(&root_id),
        &QualificationStagingCleanupTarget::All,
        &CancellationToken::new(),
    )
    .expect_err("active shared lease must block exclusive cleanup");
    assert!(matches!(
        error,
        CandidateGenerationEvidenceRepositoryError::StorageInUse
    ));
    assert!(staging.join("active.tmp").is_file());
    drop(active_lease);

    let wrong_id =
        CandidateGenerationEvidenceStorageRootId::new(Digest::sha256(b"wrong-root-id").as_str())
            .expect("wrong root id");
    let mismatch = CandidateGenerationEvidenceRepository::clean_stale_staging(
        &data,
        Some(&wrong_id),
        &QualificationStagingCleanupTarget::All,
        &CancellationToken::new(),
    )
    .expect_err("mismatched root id must fail closed");
    assert!(matches!(
        mismatch,
        CandidateGenerationEvidenceRepositoryError::RootIdentityMismatch
    ));
    assert!(staging.join("active.tmp").is_file());
}

#[test]
fn rejects_path_escape_and_hardlink_escape_without_touching_outside_files() {
    let (data, root_id, tmp) = init_root("escape-checks");
    let staging = data.join("generation-evidence").join(".staging");
    let token = CancellationToken::new();

    for bad_name in [
        "",
        ".",
        "..",
        "../bundles",
        "a/b",
        r"a\b",
        "c:foo",
        "bad\0name",
    ] {
        let error = CandidateGenerationEvidenceRepository::clean_stale_staging(
            &data,
            Some(&root_id),
            &QualificationStagingCleanupTarget::Entry(bad_name.to_owned()),
            &token,
        )
        .expect_err("path escape name must fail closed");
        assert!(
            matches!(
                error,
                CandidateGenerationEvidenceRepositoryError::UnsafeBoundary
            ),
            "bad_name={bad_name:?} produced {error:?}"
        );
    }

    let outside = tmp.path().join("outside-secret.txt");
    fs::write(&outside, b"do not delete").expect("outside file");
    let hardlink = staging.join("linked.tmp");
    fs::hard_link(&outside, &hardlink).expect("create hardlink");
    let error = CandidateGenerationEvidenceRepository::clean_stale_staging(
        &data,
        Some(&root_id),
        &QualificationStagingCleanupTarget::All,
        &token,
    )
    .expect_err("multi-link hardlink must be rejected");
    assert!(matches!(
        error,
        CandidateGenerationEvidenceRepositoryError::UnsafeBoundary
    ));
    assert!(outside.is_file());
    assert!(hardlink.is_file());
    fs::remove_file(&hardlink).expect("cleanup hardlink");
}

#[test]
fn rejects_symlink_escape_inside_staging_and_nested_staging_directory() {
    let (data, root_id, tmp) = init_root("symlink-escape");
    let staging = data.join("generation-evidence").join(".staging");
    let outside_dir = tmp.path().join("outside-dir");
    fs::create_dir(&outside_dir).expect("outside dir");
    let outside_file = outside_dir.join("keep.txt");
    fs::write(&outside_file, b"untouched").expect("outside file");

    let link_path = staging.join("escape-link");
    #[cfg(unix)]
    let link_result = std::os::unix::fs::symlink(&outside_dir, &link_path);
    #[cfg(windows)]
    let link_result = std::os::windows::fs::symlink_dir(&outside_dir, &link_path);
    if let Err(error) = link_result {
        if skip_unavailable_link("staging symlink escape", &error) {
            return;
        }
        panic!("create symlink: {error}");
    }

    let error = CandidateGenerationEvidenceRepository::clean_stale_staging(
        &data,
        Some(&root_id),
        &QualificationStagingCleanupTarget::All,
        &CancellationToken::new(),
    )
    .expect_err("symlink inside staging must fail closed");
    assert!(matches!(
        error,
        CandidateGenerationEvidenceRepositoryError::UnsafeBoundary
    ));
    assert!(outside_file.is_file());

    fs::remove_dir(&link_path)
        .or_else(|_| fs::remove_file(&link_path))
        .expect("remove top-level symlink");

    let nested_dir = staging.join("nested-stage");
    fs::create_dir(&nested_dir).expect("nested dir");
    let nested_link = nested_dir.join("inner-escape");
    #[cfg(unix)]
    let nested_result = std::os::unix::fs::symlink(&outside_file, &nested_link);
    #[cfg(windows)]
    let nested_result = std::os::windows::fs::symlink_file(&outside_file, &nested_link);
    if let Err(error) = nested_result {
        if skip_unavailable_link("nested staging symlink escape", &error) {
            return;
        }
        panic!("create nested symlink: {error}");
    }

    let nested_error = CandidateGenerationEvidenceRepository::clean_stale_staging(
        &data,
        Some(&root_id),
        &QualificationStagingCleanupTarget::All,
        &CancellationToken::new(),
    )
    .expect_err("nested symlink inside staging dir must fail closed");
    assert!(matches!(
        nested_error,
        CandidateGenerationEvidenceRepositoryError::UnsafeBoundary
    ));
    assert!(outside_file.is_file());
}
