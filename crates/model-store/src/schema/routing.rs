use rusqlite::Connection;

use crate::{StoreError, StoreResult};

use super::{
    STORE_SCHEMA_VERSION, migrate_schema_eight, migrate_schema_eleven, migrate_schema_fifteen,
    migrate_schema_five, migrate_schema_four, migrate_schema_fourteen, migrate_schema_nine,
    migrate_schema_seven, migrate_schema_seventeen, migrate_schema_six, migrate_schema_sixteen,
    migrate_schema_ten, migrate_schema_thirteen, migrate_schema_three, migrate_schema_twelve,
    migrate_schema_two, nineteen::migrate_schema_eighteen, twenty::migrate_schema_nineteen,
    validate_schema_eight, validate_schema_eighteen, validate_schema_eleven,
    validate_schema_fifteen, validate_schema_five, validate_schema_four, validate_schema_fourteen,
    validate_schema_nine, validate_schema_nineteen, validate_schema_one, validate_schema_seven,
    validate_schema_seventeen, validate_schema_shape, validate_schema_six, validate_schema_sixteen,
    validate_schema_ten, validate_schema_thirteen, validate_schema_three, validate_schema_twelve,
    validate_schema_two,
};

pub(super) fn migrate_schema_one(connection: &Connection) -> StoreResult<()> {
    connection.execute_batch(
        "ALTER TABLE installed_artifacts
                 ADD COLUMN installation_epoch INTEGER NOT NULL DEFAULT 1
                 CHECK(installation_epoch BETWEEN 1 AND 9223372036854775807);

             CREATE TABLE artifact_removals (
                 artifact_id TEXT PRIMARY KEY NOT NULL CHECK(length(artifact_id) = 64),
                 installation_epoch INTEGER NOT NULL
                     CHECK(installation_epoch BETWEEN 1 AND 9223372036854775807),
                 phase TEXT NOT NULL CHECK(phase IN ('prepared', 'completed')),
                 record_json TEXT NOT NULL
                     CHECK(length(CAST(record_json AS BLOB)) <= 1048576),
                 FOREIGN KEY(artifact_id) REFERENCES artifact_manifests(artifact_id)
             ) STRICT;

             PRAGMA user_version = 2;",
    )?;
    Ok(())
}

type SchemaStep = fn(&Connection) -> StoreResult<()>;

const MIGRATION_STEPS: [(i64, SchemaStep, SchemaStep); 19] = [
    (1, validate_schema_one, migrate_schema_one),
    (2, validate_schema_two, migrate_schema_two),
    (3, validate_schema_three, migrate_schema_three),
    (4, validate_schema_four, migrate_schema_four),
    (5, validate_schema_five, migrate_schema_five),
    (6, validate_schema_six, migrate_schema_six),
    (7, validate_schema_seven, migrate_schema_seven),
    (8, validate_schema_eight, migrate_schema_eight),
    (9, validate_schema_nine, migrate_schema_nine),
    (10, validate_schema_ten, migrate_schema_ten),
    (11, validate_schema_eleven, migrate_schema_eleven),
    (12, validate_schema_twelve, migrate_schema_twelve),
    (13, validate_schema_thirteen, migrate_schema_thirteen),
    (14, validate_schema_fourteen, migrate_schema_fourteen),
    (15, validate_schema_fifteen, migrate_schema_fifteen),
    (16, validate_schema_sixteen, migrate_schema_sixteen),
    (17, validate_schema_seventeen, migrate_schema_seventeen),
    (18, validate_schema_eighteen, migrate_schema_eighteen),
    (19, validate_schema_nineteen, migrate_schema_nineteen),
];

pub(super) fn migrate_existing_transaction(
    connection: &Connection,
    expected_version: i64,
) -> StoreResult<()> {
    let observed: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if observed != expected_version {
        return Err(StoreError::CorruptRecord);
    }
    crate::integrity::validate_database_integrity(connection)?;
    migrate_supported_schema(connection, observed)?;
    validate_schema_shape(connection)?;
    crate::integrity::validate_database_integrity(connection)
}

fn migrate_supported_schema(connection: &Connection, version: i64) -> StoreResult<()> {
    if version == 0 {
        return Err(StoreError::MigrationRequired {
            found: version,
            current: STORE_SCHEMA_VERSION,
        });
    }
    if version == STORE_SCHEMA_VERSION {
        return validate_schema_shape(connection);
    }
    if !(1..STORE_SCHEMA_VERSION).contains(&version) {
        return Err(StoreError::UnsupportedSchema(version));
    }
    let mut current = version;
    for (step_version, validate, migrate) in MIGRATION_STEPS {
        if current == step_version {
            validate(connection)?;
            migrate(connection)?;
            current += 1;
        }
    }
    debug_assert_eq!(current, STORE_SCHEMA_VERSION);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routing_rejects_version_mismatch_zero_and_future_without_mutation() {
        let connection = Connection::open_in_memory().expect("open memory database");
        assert!(matches!(
            migrate_existing_transaction(&connection, 1),
            Err(StoreError::CorruptRecord)
        ));
        assert!(matches!(
            migrate_supported_schema(&connection, 0),
            Err(StoreError::MigrationRequired {
                found: 0,
                current: STORE_SCHEMA_VERSION
            })
        ));
        assert!(matches!(
            migrate_supported_schema(&connection, STORE_SCHEMA_VERSION + 1),
            Err(StoreError::UnsupportedSchema(value)) if value == STORE_SCHEMA_VERSION + 1
        ));
    }
}
