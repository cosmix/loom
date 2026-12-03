//! Clear records when a new feature takes a previously used name.

use anyhow::{Context, Result};

use super::{schema, Records, SchemaPart};
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::oplog::{self, OpEvent};

pub fn clear_rows(records: &Records, parts: &[SchemaPart], feature: &str) -> Result<usize> {
    records.write(|tx| {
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
        Ok::<_, anyhow::Error>(cleared)
    })
}

pub fn clear_feature(ctx: &PlanContext, name: &str) -> Result<()> {
    if let Some(records) = Records::of(ctx) {
        clear_rows(&records, &schema::all_parts(), name)?;
        records.run_feature_deleted(ctx, name);
        oplog::emit(&OpEvent::Note {
            message: format!("records of feature {name} cleared: a new feature took its name"),
        });
    }
    Ok(())
}
