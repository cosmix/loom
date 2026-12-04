//! Clear records when a new feature takes a previously used name.

use anyhow::{Context, Result};
use rusqlite::Transaction;

use super::{schema, SchemaPart};

pub(in crate::plan_server) fn clear_feature(tx: &Transaction<'_>, feature: &str) -> Result<usize> {
    clear_rows_in(tx, &schema::all_parts(), feature)
}

fn clear_rows_in(tx: &Transaction<'_>, parts: &[SchemaPart], feature: &str) -> Result<usize> {
    let mut cleared = 0;
    for table in parts.iter().flat_map(|part| part.feature_tables) {
        let name = table.table.replace('"', "\"\"");
        let column = table.column.replace('"', "\"\"");
        // Qualifying the column makes SQLite reject a missing column instead of
        // interpreting its quoted name as a string.
        let sql =
            format!(r#"DELETE FROM "{name}" AS feature_row WHERE feature_row."{column}" = ?1"#);
        cleared += tx
            .execute(&sql, [feature])
            .with_context(|| format!("clear feature rows from {}", table.table))?;
    }
    Ok(cleared)
}

#[cfg(test)]
pub(super) fn clear_rows(
    records: &super::Records,
    parts: &[SchemaPart],
    feature: &str,
) -> Result<usize> {
    records.write(|tx| clear_rows_in(tx, parts, feature))
}
