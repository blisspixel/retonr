//! Schema 20 stores inert generation activation decisions and active bindings.
//!
//! Neither table grants launch, runtime, or live-use authority.
//! An active binding points to one exact `Qualified` qualification record
//! through its authorizing `Activate` decision.
//! This cohort does not alter schemas 7 through 19.

use rusqlite::Connection;

use super::thirteen::{hex_column, primary_key};
use crate::StoreResult;

pub(super) fn migrate_schema_nineteen(connection: &Connection) -> StoreResult<()> {
    create_decisions(connection)?;
    create_bindings(connection)?;
    connection.execute_batch("PRAGMA user_version = 20;")?;
    Ok(())
}

fn create_decisions(connection: &Connection) -> StoreResult<()> {
    let id = primary_key("generation_activation_decision_id");
    connection.execute_batch(&format!(
        "CREATE TABLE generation_activation_decisions (
             {id},
             action TEXT NOT NULL CHECK(action IN ('activate', 'deactivate')),
             generation_qualification_id TEXT
                 CHECK(generation_qualification_id IS NULL
                     OR (length(generation_qualification_id) = 64
                         AND generation_qualification_id NOT GLOB '*[^0-9a-f]*')),
             target_generation_system_id TEXT
                 CHECK(target_generation_system_id IS NULL
                     OR (length(target_generation_system_id) = 64
                         AND target_generation_system_id NOT GLOB '*[^0-9a-f]*')),
             canonical_json BLOB NOT NULL CHECK(length(canonical_json) BETWEEN 1 AND 16384),
             CHECK(
                 (action = 'activate'
                     AND generation_qualification_id IS NOT NULL
                     AND target_generation_system_id IS NOT NULL)
                 OR (action = 'deactivate'
                     AND generation_qualification_id IS NULL
                     AND target_generation_system_id IS NULL)
             ),
             FOREIGN KEY (generation_qualification_id)
                 REFERENCES generation_qualification_records(generation_qualification_id)
                 ON UPDATE RESTRICT ON DELETE RESTRICT,
             FOREIGN KEY (target_generation_system_id)
                 REFERENCES generation_system_records(generation_system_id)
                 ON UPDATE RESTRICT ON DELETE RESTRICT
         ) STRICT;"
    ))?;
    Ok(())
}

fn create_bindings(connection: &Connection) -> StoreResult<()> {
    let binding_id = hex_column("active_generation_binding_id");
    let decision_id = hex_column("generation_activation_decision_id");
    let qualification_id = hex_column("generation_qualification_id");
    let target_id = hex_column("target_generation_system_id");
    connection.execute_batch(&format!(
        "CREATE TABLE active_generation_bindings (
             slot INTEGER PRIMARY KEY NOT NULL CHECK(slot = 1),
             {binding_id},
             {decision_id},
             {qualification_id},
             {target_id},
             canonical_json BLOB NOT NULL CHECK(length(canonical_json) BETWEEN 1 AND 16384),
             UNIQUE (active_generation_binding_id),
             UNIQUE (generation_activation_decision_id),
             FOREIGN KEY (generation_activation_decision_id)
                 REFERENCES generation_activation_decisions(generation_activation_decision_id)
                 ON UPDATE RESTRICT ON DELETE RESTRICT,
             FOREIGN KEY (generation_qualification_id)
                 REFERENCES generation_qualification_records(generation_qualification_id)
                 ON UPDATE RESTRICT ON DELETE RESTRICT,
             FOREIGN KEY (target_generation_system_id)
                 REFERENCES generation_system_records(generation_system_id)
                 ON UPDATE RESTRICT ON DELETE RESTRICT
         ) STRICT;"
    ))?;
    Ok(())
}

#[cfg(test)]
pub(crate) fn create_schema_nineteen_fixture(connection: &Connection) -> StoreResult<()> {
    super::nineteen::create_schema_eighteen_fixture(connection)?;
    super::nineteen::migrate_schema_eighteen(connection)
}
