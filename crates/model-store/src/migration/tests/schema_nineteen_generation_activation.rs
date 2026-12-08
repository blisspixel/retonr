use std::path::Path;

use rusqlite::{Connection, params};
use tempfile::tempdir;

use super::super::super::{reserve_file, schema_version};
use crate::{ArtifactStateStore, StoreError, StoreMigrationDisposition};

const DECISIONS_TABLE: &str = "generation_activation_decisions";
const BINDINGS_TABLE: &str = "active_generation_bindings";

#[test]
fn schema_twenty_fresh_database_is_inert_and_adds_only_activation_tables() {
    let mut current = Connection::open_in_memory().expect("open memory database");
    crate::schema::initialize_empty(&mut current).expect("initialize current schema");
    let version: i64 = current
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("read schema version");
    assert_eq!(version, 20);

    let prior = Connection::open_in_memory().expect("open schema nineteen");
    crate::schema::create_schema_nineteen_fixture(&prior).expect("create schema nineteen");
    let mut added = table_names(&current);
    let prior_names = table_names(&prior);
    added.retain(|name| !prior_names.contains(name));
    assert_eq!(
        added,
        vec![BINDINGS_TABLE.to_owned(), DECISIONS_TABLE.to_owned()]
    );

    let decisions_sql = table_sql(&current, DECISIONS_TABLE);
    assert!(decisions_sql.contains("STRICT"));
    assert!(decisions_sql.contains("CHECK(action IN ('activate', 'deactivate'))"));
    assert!(decisions_sql.contains("CHECK(length(canonical_json) BETWEEN 1 AND 16384)"));
    assert!(decisions_sql.contains("generation_qualification_records"));
    assert!(decisions_sql.contains("generation_system_records"));
    assert_eq!(
        decisions_sql
            .matches("ON UPDATE RESTRICT ON DELETE RESTRICT")
            .count(),
        2
    );

    let bindings_sql = table_sql(&current, BINDINGS_TABLE);
    assert!(bindings_sql.contains("STRICT"));
    assert!(bindings_sql.contains("CHECK(slot = 1)"));
    assert!(bindings_sql.contains("UNIQUE (active_generation_binding_id)"));
    assert!(bindings_sql.contains("UNIQUE (generation_activation_decision_id)"));
    assert!(bindings_sql.contains("CHECK(length(canonical_json) BETWEEN 1 AND 16384)"));
    assert_eq!(
        bindings_sql
            .matches("ON UPDATE RESTRICT ON DELETE RESTRICT")
            .count(),
        3
    );

    assert_eq!(row_count(&current, DECISIONS_TABLE), 0);
    assert_eq!(row_count(&current, BINDINGS_TABLE), 0);
    assert_eq!(foreign_key_violations(&current), 0);
}

#[test]
fn populated_schema_nineteen_migrates_after_verified_byte_preserving_backup() {
    let directory = tempdir().expect("temporary directory");
    let source = directory.path().join("schema-nineteen.db");
    let backup = directory.path().join("schema-nineteen-backup.db");
    seed_schema_nineteen(&source);
    let mut backup_file = reserve_file(&backup);
    let mut session = ArtifactStateStore::begin_existing_migration(&source)
        .expect("begin schema-nineteen migration");
    assert_eq!(
        (
            session.schema_status().found,
            session.schema_status().current
        ),
        (19, 20)
    );
    session
        .backup_to(&mut backup_file, 16 * 1024 * 1024, || false)
        .expect("write verified backup");
    let result = session.migrate().expect("migrate schema nineteen");
    assert_eq!((result.from_schema, result.to_schema), (19, 20));
    assert_eq!(result.disposition, StoreMigrationDisposition::Migrated);
    assert_eq!(schema_version(&source), 20);
    assert_eq!(schema_version(&backup), 19);
    let migrated = Connection::open(&source).expect("reopen migrated source");
    assert_eq!(cluster_json(&migrated), b"{\"schema_version\":1}");
    assert!(table_exists(&migrated, DECISIONS_TABLE));
    assert!(table_exists(&migrated, BINDINGS_TABLE));
    assert_eq!(row_count(&migrated, DECISIONS_TABLE), 0);
    assert_eq!(row_count(&migrated, BINDINGS_TABLE), 0);
    assert_eq!(foreign_key_violations(&migrated), 0);
    let retained = Connection::open(&backup).expect("reopen schema-nineteen backup");
    assert!(!table_exists(&retained, DECISIONS_TABLE));
    assert!(!table_exists(&retained, BINDINGS_TABLE));
}

#[test]
fn schema_nineteen_migration_requires_backup_and_rolls_back() {
    let directory = tempdir().expect("temporary directory");
    let source = directory.path().join("schema-nineteen-unbacked.db");
    seed_schema_nineteen(&source);
    let session =
        ArtifactStateStore::begin_existing_migration(&source).expect("begin unbacked migration");
    assert!(matches!(session.migrate(), Err(StoreError::BackupRequired)));
    assert_eq!(schema_version(&source), 19);
    let connection = Connection::open(&source).expect("reopen unmigrated source");
    assert!(!table_exists(&connection, DECISIONS_TABLE));
    assert!(!table_exists(&connection, BINDINGS_TABLE));
}

#[test]
fn inspection_rejects_altered_schema_twenty_shape() {
    let directory = tempdir().expect("temporary directory");
    let current = directory.path().join("altered-schema-twenty.db");
    drop(Connection::open(&current).expect("create empty database"));
    drop(
        ArtifactStateStore::open_existing_or_initialize_empty(&current)
            .expect("create current schema"),
    );
    rewrite_table_sql(
        &current,
        BINDINGS_TABLE,
        "CHECK(slot = 1)",
        "CHECK(slot = 2)",
    );
    assert!(matches!(
        ArtifactStateStore::inspect_existing_schema(&current),
        Err(StoreError::CorruptRecord)
    ));
    assert_eq!(schema_version(&current), 20);
}

#[test]
fn activation_table_checks_reject_illegal_actions_slots_and_identities() {
    let connection = open_unchecked();
    assert!(
        insert_decision(
            &connection,
            &digest('a', 1),
            "activate",
            Some(&digest('b', 1)),
            Some(&digest('c', 1)),
            16
        )
        .is_ok()
    );
    assert!(insert_decision(&connection, &digest('a', 2), "deactivate", None, None, 16).is_ok());
    assert!(
        insert_decision(
            &connection,
            &digest('a', 3),
            "activate",
            None,
            Some(&digest('c', 3)),
            16
        )
        .is_err()
    );
    assert!(
        insert_decision(
            &connection,
            &digest('a', 4),
            "deactivate",
            Some(&digest('b', 4)),
            None,
            16
        )
        .is_err()
    );
    assert!(insert_decision(&connection, &digest('a', 5), "promote", None, None, 16).is_err());
    assert!(insert_decision(&connection, &digest('a', 6), "deactivate", None, None, 0).is_err());
    assert!(
        insert_decision(
            &connection,
            &digest('a', 7),
            "deactivate",
            None,
            None,
            16_385
        )
        .is_err()
    );

    assert!(
        insert_binding(
            &connection,
            1,
            &digest('d', 1),
            &digest('a', 1),
            &digest('b', 1),
            &digest('c', 1),
            16
        )
        .is_ok()
    );
    assert!(
        insert_binding(
            &connection,
            2,
            &digest('d', 2),
            &digest('a', 2),
            &digest('b', 2),
            &digest('c', 2),
            16
        )
        .is_err()
    );
    assert!(
        insert_binding(
            &connection,
            1,
            &digest('d', 3),
            &digest('a', 3),
            &digest('b', 3),
            &digest('c', 3),
            0
        )
        .is_err()
    );
}

fn insert_decision(
    connection: &Connection,
    id: &str,
    action: &str,
    qualification_id: Option<&str>,
    target_id: Option<&str>,
    json_len: usize,
) -> rusqlite::Result<usize> {
    connection.execute(
        "INSERT INTO generation_activation_decisions (
             generation_activation_decision_id, action,
             generation_qualification_id, target_generation_system_id, canonical_json
         ) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            id,
            action,
            qualification_id,
            target_id,
            vec![b'x'; json_len]
        ],
    )
}

fn insert_binding(
    connection: &Connection,
    slot: i64,
    binding_id: &str,
    decision_id: &str,
    qualification_id: &str,
    target_id: &str,
    json_len: usize,
) -> rusqlite::Result<usize> {
    connection.execute(
        "INSERT INTO active_generation_bindings (
             slot, active_generation_binding_id, generation_activation_decision_id,
             generation_qualification_id, target_generation_system_id, canonical_json
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            slot,
            binding_id,
            decision_id,
            qualification_id,
            target_id,
            vec![b'x'; json_len]
        ],
    )
}

fn seed_schema_nineteen(path: &Path) {
    let connection = Connection::open(path).expect("create schema nineteen");
    crate::schema::create_schema_nineteen_fixture(&connection).expect("create schema nineteen");
    connection
        .execute(
            "INSERT INTO generation_cluster_records
                 (generation_cluster_id, canonical_json) VALUES (?1, ?2)",
            params![digest('a', 0), b"{\"schema_version\":1}"],
        )
        .expect("insert retained schema-nineteen row");
}

fn cluster_json(connection: &Connection) -> Vec<u8> {
    connection
        .query_row(
            "SELECT canonical_json FROM generation_cluster_records
             WHERE generation_cluster_id = ?1",
            [digest('a', 0)],
            |row| row.get(0),
        )
        .expect("read retained cluster row")
}

fn open_unchecked() -> Connection {
    let mut connection = Connection::open_in_memory().expect("open memory database");
    crate::schema::initialize_empty(&mut connection).expect("initialize current schema");
    connection
        .execute_batch("PRAGMA foreign_keys = OFF;")
        .expect("disable foreign keys");
    connection
}

fn rewrite_table_sql(path: &Path, table: &str, from: &str, to: &str) {
    let connection = Connection::open(path).expect("reopen schema");
    connection
        .execute_batch("PRAGMA writable_schema = ON;")
        .expect("enable shape mutation");
    let changed = connection
        .execute(
            "UPDATE sqlite_schema SET sql = replace(sql, ?1, ?2) WHERE name = ?3",
            params![from, to, table],
        )
        .expect("alter table shape");
    assert_eq!(changed, 1);
    connection
        .execute_batch("PRAGMA writable_schema = OFF;")
        .expect("disable shape mutation");
}

fn row_count(connection: &Connection, table: &str) -> i64 {
    connection
        .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
            row.get(0)
        })
        .expect("count table")
}

fn foreign_key_violations(connection: &Connection) -> i64 {
    connection
        .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| {
            row.get(0)
        })
        .expect("check foreign keys")
}

fn table_names(connection: &Connection) -> Vec<String> {
    let mut statement = connection
        .prepare(
            "SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%'
             ORDER BY name",
        )
        .expect("prepare table names");
    statement
        .query_map([], |row| row.get(0))
        .expect("query table names")
        .collect::<Result<Vec<_>, _>>()
        .expect("read table names")
}

fn table_sql(connection: &Connection, table: &str) -> String {
    connection
        .query_row(
            "SELECT sql FROM sqlite_schema WHERE type = 'table' AND name = ?1",
            [table],
            |row| row.get(0),
        )
        .expect("read table SQL")
}

fn table_exists(connection: &Connection, table: &str) -> bool {
    connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = ?1)",
            [table],
            |row| row.get(0),
        )
        .expect("inspect table existence")
}

fn digest(label: char, slot: u8) -> String {
    let mut value = format!("{slot:02x}{label}").repeat(21);
    value.push('0');
    value
}
