//! Safe explicit cleanup for orphaned `.staging` entries under exclusive locks.
//!
//! Cleanup never follows symbolic links, junctions, or reparse points, never
//! removes multi-link files, never runs while an active evidence-root lease is
//! held, and validates strict canonical containment inside `.staging`.

use std::{
    ffi::{OsStr, OsString},
    fs,
    path::{Path, PathBuf},
};

use rewrite_model::ArtifactSetRelativePath;
use rewrite_model_store::CandidateGenerationEvidenceStorageRootId;
use rewrite_types::CancellationToken;

use crate::{
    MAX_CANDIDATE_GENERATION_EVIDENCE_BUNDLE_STAGING_ROOTS,
    MAX_CANDIDATE_GENERATION_EVIDENCE_BUNDLE_TREE_ENTRIES,
    artifact_storage::{
        ManagedTreeEntryKind, ManagedTreeLimits, PinnedDirectory, is_indirect,
        remove_verified_managed_tree,
    },
};

use super::{
    BUNDLES_DIRECTORY, CandidateGenerationEvidenceRepository,
    CandidateGenerationEvidenceRepositoryError, LIFECYCLE_LOCK_FILE, MAX_DATA_DIRECTORY_ENTRIES,
    STAGING_DIRECTORY, STORAGE_DIRECTORY,
    layout::{
        FixedChildState, FixedEntryKind, fixed_child_state, require_named_directory_identity,
        validate_bundles_layout, validate_root_layout,
    },
    map_active_storage, map_exclusive_lock, map_initial_storage,
    marker::read_root_marker,
};

/// Explicit target selection for stale staging cleanup.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum QualificationStagingCleanupTarget {
    /// Clean every verified stale entry directly beneath `.staging`.
    All,
    /// Clean one exact verified single-component child directly beneath `.staging`.
    Entry(String),
}

/// Outcome disposition for explicit qualification staging cleanup.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QualificationStagingCleanupDisposition {
    /// One or more verified stale staging entries were removed.
    Cleaned,
    /// No matching stale staging entries existed; nothing was removed.
    AlreadyClean,
}

/// Structured, content-free receipt returned after safe explicit staging cleanup.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QualificationStagingCleanupReceipt {
    /// Verified local evidence storage root identity.
    pub storage_root_id: CandidateGenerationEvidenceStorageRootId,
    /// Whether entries were removed or staging was already clean.
    pub disposition: QualificationStagingCleanupDisposition,
    /// Total top-level staging entries removed.
    pub removed_entries: usize,
    /// Total regular files removed across top-level files and staged subtrees.
    pub removed_files: usize,
    /// Total directories removed across staged subtrees and top-level directories.
    pub removed_directories: usize,
    /// Total verified regular-file bytes removed.
    pub removed_bytes: u64,
}

struct VerifiedStagingCandidate {
    name: OsString,
    is_directory: bool,
    file_count: usize,
    directory_count: usize,
    byte_count: u64,
}

impl CandidateGenerationEvidenceRepository {
    /// Exclusively locks the evidence root and removes verified stale `.staging` entries.
    ///
    /// Fails closed with [`CandidateGenerationEvidenceRepositoryError::StorageInUse`]
    /// if any shared or exclusive operation lease currently holds the evidence root.
    /// Fails closed with [`CandidateGenerationEvidenceRepositoryError::UnsafeBoundary`]
    /// if any targeted entry is indirect (symlink/reparse point), escapes `.staging`,
    /// uses invalid path components, or contains a hardlink or nested indirect entry.
    ///
    /// # Errors
    ///
    /// Returns [`CandidateGenerationEvidenceRepositoryError`] on cancellation,
    /// active lease contention, missing root, identity mismatch, unsafe entry, or I/O error.
    pub fn clean_stale_staging(
        data_directory: impl AsRef<Path>,
        expected_root_id: Option<&CandidateGenerationEvidenceStorageRootId>,
        target: &QualificationStagingCleanupTarget,
        cancellation: &CancellationToken,
    ) -> Result<QualificationStagingCleanupReceipt, CandidateGenerationEvidenceRepositoryError>
    {
        if cancellation.is_cancelled() {
            return Err(CandidateGenerationEvidenceRepositoryError::StorageChanged);
        }
        if let QualificationStagingCleanupTarget::Entry(name) = target {
            validate_staging_component(name)?;
        }

        let data_path = std::path::absolute(data_directory.as_ref())
            .map_err(CandidateGenerationEvidenceRepositoryError::StorageIo)?;
        let pinned_data =
            PinnedDirectory::open_existing(&data_path).map_err(map_initial_storage)?;
        if fixed_child_state(
            &pinned_data,
            STORAGE_DIRECTORY,
            FixedEntryKind::Directory,
            MAX_DATA_DIRECTORY_ENTRIES,
        )? == FixedChildState::Absent
        {
            return Err(CandidateGenerationEvidenceRepositoryError::NotInitialized);
        }

        let root = pinned_data
            .open_child_directory(OsStr::new(STORAGE_DIRECTORY))
            .map_err(map_initial_storage)?;
        validate_root_layout(&root)?;

        let (lock_file, lock_fingerprint) = root
            .open_lock_file(OsStr::new(LIFECYCLE_LOCK_FILE))
            .map_err(map_initial_storage)?;
        if !lock_fingerprint.has_single_link() {
            return Err(CandidateGenerationEvidenceRepositoryError::UnsafeBoundary);
        }
        lock_file.try_lock().map_err(map_exclusive_lock)?;

        let bundles = root
            .open_child_directory(OsStr::new(BUNDLES_DIRECTORY))
            .map_err(map_initial_storage)?;
        validate_bundles_layout(&bundles)?;
        let (marker, root_id) = read_root_marker(&root)?;
        if let Some(expected) = expected_root_id
            && &root_id != expected
        {
            return Err(CandidateGenerationEvidenceRepositoryError::RootIdentityMismatch);
        }

        let staging = root
            .open_child_directory(OsStr::new(STAGING_DIRECTORY))
            .map_err(map_initial_storage)?;
        require_named_directory_identity(&root, STAGING_DIRECTORY, &staging)?;

        let staging_path = data_path.join(STORAGE_DIRECTORY).join(STAGING_DIRECTORY);
        let canonical_staging = canonicalize_staging_root(&staging_path)?;

        let candidates = collect_verified_candidates(
            &staging,
            &staging_path,
            &canonical_staging,
            target,
            cancellation,
        )?;
        let (removed_files, removed_directories, removed_bytes) =
            remove_verified_candidates(&staging, &candidates, cancellation)?;

        if !candidates.is_empty() {
            staging.sync().map_err(map_active_storage)?;
        }
        validate_root_layout(&root)?;
        require_named_directory_identity(&root, STAGING_DIRECTORY, &staging)?;
        drop(marker);
        lock_fingerprint.release();
        drop(lock_file);

        let disposition = if candidates.is_empty() {
            QualificationStagingCleanupDisposition::AlreadyClean
        } else {
            QualificationStagingCleanupDisposition::Cleaned
        };
        Ok(QualificationStagingCleanupReceipt {
            storage_root_id: root_id,
            disposition,
            removed_entries: candidates.len(),
            removed_files,
            removed_directories,
            removed_bytes,
        })
    }
}

fn remove_verified_candidates(
    staging: &PinnedDirectory,
    candidates: &[VerifiedStagingCandidate],
    cancellation: &CancellationToken,
) -> Result<(usize, usize, u64), CandidateGenerationEvidenceRepositoryError> {
    let mut removed_files = 0_usize;
    let mut removed_directories = 0_usize;
    let mut removed_bytes = 0_u64;
    let tree_limits = ManagedTreeLimits::new(MAX_CANDIDATE_GENERATION_EVIDENCE_BUNDLE_TREE_ENTRIES)
        .map_err(map_active_storage)?;

    for candidate in candidates {
        if cancellation.is_cancelled() {
            return Err(CandidateGenerationEvidenceRepositoryError::StorageChanged);
        }
        if candidate.is_directory {
            let child = staging
                .open_child_directory(&candidate.name)
                .map_err(map_active_storage)?;
            remove_verified_managed_tree(
                staging,
                &candidate.name,
                child,
                tree_limits,
                MAX_CANDIDATE_GENERATION_EVIDENCE_BUNDLE_STAGING_ROOTS,
            )
            .map_err(map_active_storage)?;
        } else {
            let managed = staging
                .open_managed_file_for_removal(
                    &candidate.name,
                    MAX_CANDIDATE_GENERATION_EVIDENCE_BUNDLE_STAGING_ROOTS,
                    cancellation,
                )
                .map_err(map_active_storage)?
                .ok_or(CandidateGenerationEvidenceRepositoryError::StorageChanged)?;
            if !managed.fingerprint.has_single_link() {
                return Err(CandidateGenerationEvidenceRepositoryError::UnsafeBoundary);
            }
            staging
                .remove_held_managed_file(
                    &candidate.name,
                    managed.file,
                    managed.fingerprint,
                    MAX_CANDIDATE_GENERATION_EVIDENCE_BUNDLE_STAGING_ROOTS,
                )
                .map_err(map_active_storage)?;
        }
        removed_files = removed_files.saturating_add(candidate.file_count);
        removed_directories = removed_directories.saturating_add(candidate.directory_count);
        removed_bytes = removed_bytes.saturating_add(candidate.byte_count);
    }
    Ok((removed_files, removed_directories, removed_bytes))
}

fn validate_staging_component(
    name: &str,
) -> Result<(), CandidateGenerationEvidenceRepositoryError> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.contains(':')
        || name.contains('\0')
        || name.chars().any(char::is_control)
    {
        return Err(CandidateGenerationEvidenceRepositoryError::UnsafeBoundary);
    }
    let relative = ArtifactSetRelativePath::new(name.to_owned())
        .map_err(|_| CandidateGenerationEvidenceRepositoryError::UnsafeBoundary)?;
    if relative.as_str() != name || relative.as_str().contains('/') {
        return Err(CandidateGenerationEvidenceRepositoryError::UnsafeBoundary);
    }
    Ok(())
}

fn canonicalize_staging_root(
    staging_path: &Path,
) -> Result<PathBuf, CandidateGenerationEvidenceRepositoryError> {
    let metadata = fs::symlink_metadata(staging_path)
        .map_err(CandidateGenerationEvidenceRepositoryError::StorageIo)?;
    if !metadata.is_dir() || is_indirect(&metadata) {
        return Err(CandidateGenerationEvidenceRepositoryError::UnsafeBoundary);
    }
    fs::canonicalize(staging_path).map_err(CandidateGenerationEvidenceRepositoryError::StorageIo)
}

fn verify_canonical_containment(
    staging_path: &Path,
    canonical_staging: &Path,
    entry_name: &str,
) -> Result<(), CandidateGenerationEvidenceRepositoryError> {
    let candidate_path = staging_path.join(entry_name);
    let metadata = fs::symlink_metadata(&candidate_path)
        .map_err(CandidateGenerationEvidenceRepositoryError::StorageIo)?;
    if is_indirect(&metadata) {
        return Err(CandidateGenerationEvidenceRepositoryError::UnsafeBoundary);
    }
    let canonical_candidate = fs::canonicalize(&candidate_path)
        .map_err(CandidateGenerationEvidenceRepositoryError::StorageIo)?;
    if canonical_candidate.parent() != Some(canonical_staging)
        || !canonical_candidate.starts_with(canonical_staging)
    {
        return Err(CandidateGenerationEvidenceRepositoryError::UnsafeBoundary);
    }
    Ok(())
}

fn collect_verified_candidates(
    staging: &PinnedDirectory,
    staging_path: &Path,
    canonical_staging: &Path,
    target: &QualificationStagingCleanupTarget,
    cancellation: &CancellationToken,
) -> Result<Vec<VerifiedStagingCandidate>, CandidateGenerationEvidenceRepositoryError> {
    let raw_entries = staging
        .raw_entries(
            MAX_CANDIDATE_GENERATION_EVIDENCE_BUNDLE_STAGING_ROOTS,
            cancellation,
        )
        .map_err(map_active_storage)?;
    let tree_limits = ManagedTreeLimits::new(MAX_CANDIDATE_GENERATION_EVIDENCE_BUNDLE_TREE_ENTRIES)
        .map_err(map_active_storage)?;
    let mut verified = Vec::new();
    for entry in raw_entries {
        let Some(name_str) = entry.name.to_str() else {
            return Err(CandidateGenerationEvidenceRepositoryError::UnsafeBoundary);
        };
        let selected = match target {
            QualificationStagingCleanupTarget::All => true,
            QualificationStagingCleanupTarget::Entry(requested) => name_str == requested,
        };
        if !selected {
            continue;
        }
        validate_staging_component(name_str)?;
        if entry.indirect {
            return Err(CandidateGenerationEvidenceRepositoryError::UnsafeBoundary);
        }
        verify_canonical_containment(staging_path, canonical_staging, name_str)?;
        if entry.direct_regular_file {
            let managed = staging
                .open_managed_file_for_removal(
                    &entry.name,
                    MAX_CANDIDATE_GENERATION_EVIDENCE_BUNDLE_STAGING_ROOTS,
                    cancellation,
                )
                .map_err(map_active_storage)?
                .ok_or(CandidateGenerationEvidenceRepositoryError::StorageChanged)?;
            if !managed.fingerprint.has_single_link() {
                return Err(CandidateGenerationEvidenceRepositoryError::UnsafeBoundary);
            }
            let byte_count = managed.byte_size;
            drop(managed);
            verified.push(VerifiedStagingCandidate {
                name: entry.name,
                is_directory: false,
                file_count: 1,
                directory_count: 0,
                byte_count,
            });
        } else {
            let child = staging
                .open_child_directory(&entry.name)
                .map_err(map_active_storage)?;
            let snapshot = child
                .enumerate_tree(tree_limits, cancellation)
                .map_err(map_active_storage)?;
            let mut file_count = 0_usize;
            let mut directory_count = 1_usize;
            let mut byte_count = 0_u64;
            for desc in snapshot.entries() {
                match desc.kind() {
                    ManagedTreeEntryKind::RegularFile => {
                        if !desc.has_single_link() {
                            return Err(CandidateGenerationEvidenceRepositoryError::UnsafeBoundary);
                        }
                        file_count = file_count.saturating_add(1);
                        byte_count = byte_count.saturating_add(desc.byte_size());
                    }
                    ManagedTreeEntryKind::Directory => {
                        directory_count = directory_count.saturating_add(1);
                    }
                }
            }
            drop(snapshot);
            drop(child);
            verified.push(VerifiedStagingCandidate {
                name: entry.name,
                is_directory: true,
                file_count,
                directory_count,
                byte_count,
            });
        }
    }
    Ok(verified)
}

#[cfg(test)]
#[path = "staging_cleanup/tests.rs"]
mod tests;
