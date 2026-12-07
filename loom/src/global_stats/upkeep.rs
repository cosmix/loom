//! What summary rebuilds cost, summed from every project's cost ledger.

use std::collections::BTreeMap;

use chrono::DateTime;

use super::digest::hour_start;
use super::wire::UpkeepRow;
use super::ProjectDir;
use crate::context::untrusted::inline_safe;
use crate::plan_stats::{DISPLAYABLE_SECS, MAX_SAFE_INTEGER};
use crate::planning::runtime::project_name_of_key;
use crate::planning::summary::cost::{read_log_at, CostLine, TokenVector, Trigger};
use crate::tokens::TokenUsage;

/// `(hour, project, trigger, model)`: the order the rows are served in.
type Key = (i64, String, &'static str, Option<String>);

/// A ledger that cannot be read leaves its project out.
pub(super) fn rows(projects: &[ProjectDir]) -> Vec<UpkeepRow> {
    let mut totals: BTreeMap<Key, TokenUsage> = BTreeMap::new();
    for project in projects {
        let lines = match read_log_at(&project.path.join("summary-cost.jsonl")) {
            Ok(lines) => lines,
            Err(error) => {
                tracing::debug!("cannot read a summary cost ledger: {error:#}");
                continue;
            }
        };
        let name = inline_safe(project_name_of_key(&project.name));
        lines
            .into_iter()
            .for_each(|line| add(&mut totals, &name, line));
    }
    totals.into_iter().map(row).collect()
}

/// A line without a readable time, or one the browser cannot represent, has no hour to
/// belong to and is left out.
fn add(totals: &mut BTreeMap<Key, TokenUsage>, project: &str, line: CostLine) {
    let Ok(time) = DateTime::parse_from_rfc3339(&line.time) else {
        return;
    };
    if !DISPLAYABLE_SECS.contains(&time.timestamp()) {
        return;
    }
    let key = (
        hour_start(time.timestamp()),
        project.to_string(),
        trigger_name(line.trigger),
        line.model.as_deref().map(inline_safe),
    );
    totals.entry(key).or_default().add(&usage(line.tokens));
}

/// The trigger's serialized name.
fn trigger_name(trigger: Trigger) -> &'static str {
    match trigger {
        Trigger::Refinement => "refinement",
        Trigger::Background => "background",
        Trigger::Button => "button",
    }
}

/// Unknown usage counts as none.
fn usage(tokens: TokenVector) -> TokenUsage {
    TokenUsage {
        input: tokens.fresh_input.unwrap_or(0),
        cache_write: tokens.cache_write.unwrap_or(0),
        cache_read: tokens.cache_read.unwrap_or(0),
        output: tokens.output.unwrap_or(0),
    }
}

fn row(((at, project, trigger, model), tokens): (Key, TokenUsage)) -> UpkeepRow {
    UpkeepRow {
        project,
        at,
        trigger: trigger.to_string(),
        model,
        tokens: TokenUsage {
            input: tokens.input.min(MAX_SAFE_INTEGER),
            cache_write: tokens.cache_write.min(MAX_SAFE_INTEGER),
            cache_read: tokens.cache_read.min(MAX_SAFE_INTEGER),
            output: tokens.output.min(MAX_SAFE_INTEGER),
        },
    }
}
