use rusqlite::Connection;

use super::validate_schema_version;
use crate::StoreResult;

pub(crate) fn validate_schema_nineteen(connection: &Connection) -> StoreResult<()> {
    validate_schema_version(connection, 19)
}
