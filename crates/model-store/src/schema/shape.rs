use rusqlite::Connection;

use crate::{StoreError, StoreResult};

use super::{
    STORE_SCHEMA_VERSION, create_current_schema, create_schema_one, create_schema_two,
    migrate_schema_eight, migrate_schema_eleven, migrate_schema_fifteen, migrate_schema_five,
    migrate_schema_four, migrate_schema_fourteen, migrate_schema_nine, migrate_schema_one,
    migrate_schema_seven, migrate_schema_seventeen, migrate_schema_six, migrate_schema_sixteen,
    migrate_schema_ten, migrate_schema_thirteen, migrate_schema_three, migrate_schema_twelve,
    migrate_schema_two, nineteen::migrate_schema_eighteen, twenty::migrate_schema_nineteen,
};

mod activation_bindings;
mod evaluations;
mod qualification_invalidations;
mod qualification_records;
mod qualification_selections;
mod receipt_sets;
mod terminal_results;

pub(crate) use activation_bindings::validate_schema_nineteen;
pub(crate) use evaluations::validate_schema_fourteen;
pub(crate) use qualification_invalidations::validate_schema_seventeen;
pub(crate) use qualification_records::validate_schema_sixteen;
pub(crate) use qualification_selections::validate_schema_eighteen;
pub(crate) use receipt_sets::validate_schema_thirteen;
pub(crate) use terminal_results::validate_schema_fifteen;

type MigrationStep = (i64, fn(&Connection) -> StoreResult<()>);

const MIGRATIONS_FROM_TWO: [MigrationStep; 18] = [
    (3, migrate_schema_two),
    (4, migrate_schema_three),
    (5, migrate_schema_four),
    (6, migrate_schema_five),
    (7, migrate_schema_six),
    (8, migrate_schema_seven),
    (9, migrate_schema_eight),
    (10, migrate_schema_nine),
    (11, migrate_schema_ten),
    (12, migrate_schema_eleven),
    (13, migrate_schema_twelve),
    (14, migrate_schema_thirteen),
    (15, migrate_schema_fourteen),
    (16, migrate_schema_fifteen),
    (17, migrate_schema_sixteen),
    (18, migrate_schema_seventeen),
    (19, migrate_schema_eighteen),
    (20, migrate_schema_nineteen),
];

pub(crate) fn validate_schema_shape(connection: &Connection) -> StoreResult<()> {
    let actual = schema_objects(connection)?;
    let current = canonical_current_objects()?;
    if actual == current || actual == canonical_migrated_objects(STORE_SCHEMA_VERSION)? {
        Ok(())
    } else {
        Err(StoreError::CorruptRecord)
    }
}

pub(crate) fn validate_schema_version(connection: &Connection, version: i64) -> StoreResult<()> {
    let actual = schema_objects(connection)?;
    if actual == canonical_direct_objects(version)?
        || actual == canonical_migrated_objects(version)?
    {
        Ok(())
    } else {
        Err(StoreError::CorruptRecord)
    }
}

pub(crate) fn validate_schema_one(connection: &Connection) -> StoreResult<()> {
    if schema_objects(connection)? == canonical_schema_one_objects()? {
        Ok(())
    } else {
        Err(StoreError::CorruptRecord)
    }
}

pub(crate) fn validate_schema_two(connection: &Connection) -> StoreResult<()> {
    validate_schema_version(connection, 2)
}

pub(crate) fn validate_schema_three(connection: &Connection) -> StoreResult<()> {
    validate_schema_version(connection, 3)
}

pub(crate) fn validate_schema_four(connection: &Connection) -> StoreResult<()> {
    validate_schema_version(connection, 4)
}

pub(crate) fn validate_schema_five(connection: &Connection) -> StoreResult<()> {
    validate_schema_version(connection, 5)
}

pub(crate) fn validate_schema_six(connection: &Connection) -> StoreResult<()> {
    validate_schema_version(connection, 6)
}

pub(crate) fn validate_schema_seven(connection: &Connection) -> StoreResult<()> {
    validate_schema_version(connection, 7)
}

pub(crate) fn validate_schema_eight(connection: &Connection) -> StoreResult<()> {
    validate_schema_version(connection, 8)
}

pub(crate) fn validate_schema_nine(connection: &Connection) -> StoreResult<()> {
    validate_schema_version(connection, 9)
}

pub(crate) fn validate_schema_ten(connection: &Connection) -> StoreResult<()> {
    validate_schema_version(connection, 10)
}

pub(crate) fn validate_schema_eleven(connection: &Connection) -> StoreResult<()> {
    validate_schema_version(connection, 11)
}

pub(crate) fn validate_schema_twelve(connection: &Connection) -> StoreResult<()> {
    validate_schema_version(connection, 12)
}

#[derive(Debug, Eq, PartialEq)]
struct SchemaObject {
    kind: String,
    name: String,
    table: String,
    sql: Option<String>,
}

fn schema_objects(connection: &Connection) -> StoreResult<Vec<SchemaObject>> {
    let mut statement = connection.prepare(
        "SELECT type, name, tbl_name, sql
         FROM sqlite_schema
         ORDER BY type, name",
    )?;
    statement
        .query_map([], |row| {
            Ok(SchemaObject {
                kind: row.get(0)?,
                name: row.get(1)?,
                table: row.get(2)?,
                sql: row
                    .get::<_, Option<String>>(3)?
                    .map(|sql| normalize_sql(&sql)),
            })
        })?
        .collect::<Result<Vec<_>, _>>()
        .map_err(StoreError::Database)
}

fn canonical_current_objects() -> StoreResult<Vec<SchemaObject>> {
    let connection = Connection::open_in_memory()?;
    create_current_schema(&connection)?;
    schema_objects(&connection)
}

fn canonical_schema_one_objects() -> StoreResult<Vec<SchemaObject>> {
    let connection = Connection::open_in_memory()?;
    create_schema_one(&connection)?;
    schema_objects(&connection)
}

fn canonical_direct_objects(target: i64) -> StoreResult<Vec<SchemaObject>> {
    let connection = Connection::open_in_memory()?;
    create_schema_two(&connection)?;
    apply_migrations_from_two(&connection, target)?;
    schema_objects(&connection)
}

fn canonical_migrated_objects(target: i64) -> StoreResult<Vec<SchemaObject>> {
    let connection = Connection::open_in_memory()?;
    create_schema_one(&connection)?;
    migrate_schema_one(&connection)?;
    apply_migrations_from_two(&connection, target)?;
    schema_objects(&connection)
}

fn apply_migrations_from_two(connection: &Connection, target: i64) -> StoreResult<()> {
    for (next_version, migrate) in MIGRATIONS_FROM_TWO {
        if next_version <= target {
            migrate(connection)?;
        }
    }
    Ok(())
}

fn normalize_sql(sql: &str) -> String {
    let mut normalized = String::with_capacity(sql.len());
    let mut characters = sql.chars().peekable();
    let mut quote = None;
    let mut pending_space = false;
    while let Some(character) = characters.next() {
        if let Some(terminator) = quote {
            normalized.push(character);
            if character == terminator {
                if terminator != ']' && characters.peek() == Some(&terminator) {
                    if let Some(escaped) = characters.next() {
                        normalized.push(escaped);
                    }
                } else {
                    quote = None;
                }
            }
        } else if character.is_ascii_whitespace() {
            pending_space = !normalized.is_empty();
        } else {
            if pending_space {
                normalized.push(' ');
                pending_space = false;
            }
            normalized.push(character.to_ascii_lowercase());
            if matches!(character, '\'' | '"' | '`' | '[') {
                quote = Some(if character == '[' { ']' } else { character });
            }
        }
    }
    normalized
}
