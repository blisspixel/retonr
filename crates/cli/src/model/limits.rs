use rewrite_app::{
    ArtifactImportLimits, ArtifactInventoryLimits, ArtifactReconciliationLimits,
    ArtifactRemovalLimits, ArtifactRepositoryMigrationLimits, ArtifactSetImportLimits,
    ArtifactSetInventoryLimits, ArtifactSetReconciliationLimits, ArtifactSetRemovalLimits,
};
use rewrite_model::MAX_ARTIFACT_SET_MEMBERS;

const MAXIMUM_ARTIFACT_BYTES: u64 = 256 * 1024 * 1024 * 1024;
const MAXIMUM_STORAGE_ENTRIES: usize = 4_096;
pub(super) const MAXIMUM_STATE_ENTRIES: usize = 4_096;
const MAXIMUM_TOTAL_VERIFICATION_BYTES: u64 = 512 * 1024 * 1024 * 1024;
const MAXIMUM_MIGRATION_STATE_BYTES: u64 = 1024 * 1024 * 1024;
const MAXIMUM_MIGRATION_REPOSITORY_ENTRIES: usize = 4_096;
const MAXIMUM_SET_TREE_ENTRIES: usize = 8_192;

pub(super) const fn import_limits() -> ArtifactImportLimits {
    ArtifactImportLimits {
        maximum_artifact_bytes: MAXIMUM_ARTIFACT_BYTES,
        maximum_storage_entries: MAXIMUM_STORAGE_ENTRIES,
    }
}

pub(super) const fn set_import_limits() -> ArtifactSetImportLimits {
    ArtifactSetImportLimits {
        maximum_members: MAX_ARTIFACT_SET_MEMBERS,
        maximum_member_bytes: MAXIMUM_ARTIFACT_BYTES,
        maximum_total_bytes: MAXIMUM_TOTAL_VERIFICATION_BYTES,
        maximum_tree_entries: MAXIMUM_SET_TREE_ENTRIES,
        maximum_storage_entries: MAXIMUM_STORAGE_ENTRIES,
        maximum_staging_entries: MAXIMUM_STORAGE_ENTRIES,
    }
}

pub(super) const fn reconciliation_limits() -> ArtifactReconciliationLimits {
    ArtifactReconciliationLimits {
        maximum_artifact_bytes: MAXIMUM_ARTIFACT_BYTES,
        maximum_storage_entries: MAXIMUM_STORAGE_ENTRIES,
    }
}

pub(super) const fn removal_limits() -> ArtifactRemovalLimits {
    ArtifactRemovalLimits {
        maximum_artifact_bytes: MAXIMUM_ARTIFACT_BYTES,
        maximum_storage_entries: MAXIMUM_STORAGE_ENTRIES,
    }
}

pub(super) const fn inventory_limits() -> ArtifactInventoryLimits {
    ArtifactInventoryLimits {
        maximum_state_entries: MAXIMUM_STATE_ENTRIES,
        maximum_storage_entries: MAXIMUM_STORAGE_ENTRIES,
        maximum_artifact_bytes: MAXIMUM_ARTIFACT_BYTES,
        maximum_total_verification_bytes: MAXIMUM_TOTAL_VERIFICATION_BYTES,
    }
}

pub(super) const fn set_removal_limits() -> ArtifactSetRemovalLimits {
    ArtifactSetRemovalLimits {
        maximum_members: MAX_ARTIFACT_SET_MEMBERS,
        maximum_member_bytes: MAXIMUM_ARTIFACT_BYTES,
        maximum_total_bytes: MAXIMUM_TOTAL_VERIFICATION_BYTES,
        maximum_tree_entries: MAXIMUM_SET_TREE_ENTRIES,
        maximum_storage_entries: MAXIMUM_STORAGE_ENTRIES,
    }
}

pub(super) const fn set_reconciliation_limits() -> ArtifactSetReconciliationLimits {
    ArtifactSetReconciliationLimits {
        maximum_members: MAX_ARTIFACT_SET_MEMBERS,
        maximum_member_bytes: MAXIMUM_ARTIFACT_BYTES,
        maximum_total_bytes: MAXIMUM_TOTAL_VERIFICATION_BYTES,
        maximum_tree_entries: MAXIMUM_SET_TREE_ENTRIES,
        maximum_storage_entries: MAXIMUM_STORAGE_ENTRIES,
    }
}

pub(super) const fn set_inventory_limits() -> ArtifactSetInventoryLimits {
    ArtifactSetInventoryLimits {
        maximum_state_entries: MAXIMUM_STATE_ENTRIES,
        maximum_storage_entries: MAXIMUM_STORAGE_ENTRIES,
        maximum_members: MAX_ARTIFACT_SET_MEMBERS,
        maximum_member_bytes: MAXIMUM_ARTIFACT_BYTES,
        maximum_tree_entries: MAXIMUM_SET_TREE_ENTRIES,
        maximum_total_verification_bytes: MAXIMUM_TOTAL_VERIFICATION_BYTES,
    }
}

pub(super) const fn migration_limits() -> ArtifactRepositoryMigrationLimits {
    ArtifactRepositoryMigrationLimits {
        maximum_state_bytes: MAXIMUM_MIGRATION_STATE_BYTES,
        maximum_repository_entries: MAXIMUM_MIGRATION_REPOSITORY_ENTRIES,
    }
}
