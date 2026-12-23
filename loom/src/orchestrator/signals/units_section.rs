//! The units section of a stage signal.

use std::path::Path;

use crate::models::stage::{AcceptanceCriterion, Stage, UnitSpec};
use crate::unit_claims::UnitClaims;
use crate::verify::contracts::normalize;

const MAX_UNITS: usize = 40;
const MAX_BYTES: usize = 8 * 1024;
const MAX_CHECKS_PER_UNIT: usize = 3;
const MAX_REASON_BYTES: usize = 1024;

const INTRO: &str = "The units below are listed for orientation. The daemon's queue decides when \
each one starts, on which provider and rung: spawn what the queue names, as named \
(`loom subagents watch --queue`; \"In a daemon-run stage\" of the loom-orchestration skill has the exits). You never \
pick a tier, a provider or a number of workers. After the watch exits 7 you spawn each re-review \
yourself, briefed from `loom stage review status`.\n\n\
A held unit failed its claim check at stage start: nothing starts it until an amendment releases \
it (advisory: the main agent doing the work itself is not stopped).\n\n";

const AMEND_RULE: &str = "Amend with only the flags for the claim that failed. Each flag replaces \
that whole list, so repeat it for every entry the unit keeps.\n\n";

/// Append the `## Units` section when the daemon fills a queue for the stage.
pub(crate) fn append_units_section(content: &mut String, stage: &Stage, work_dir: &Path) {
    if !stage.has_unit_queue() {
        return;
    }
    let claims = crate::unit_claims::load(work_dir, &stage.id).ok().flatten();
    let mut out = String::new();
    out.push_str("\n## Units\n\n");
    out.push_str(INTRO);
    out.push_str("| Unit | Lane | Waits for | Brief | Checks |\n");
    out.push_str("| --- | --- | --- | --- | --- |\n");

    let listed = append_unit_rows(&mut out, &stage.unit_record.units, claims.as_ref());
    if let Some(claims) = claims.as_ref() {
        append_held_block(&mut out, stage, claims);
    }
    append_omitted_count(&mut out, &stage.id, stage.unit_record.units.len() - listed);
    content.push_str(&out);
}

fn cell(value: &str) -> String {
    super::contract::table_cell(&crate::utils::text::single_line(value)).replace('`', "'")
}

fn append_unit_rows(out: &mut String, units: &[UnitSpec], claims: Option<&UnitClaims>) -> usize {
    let mut listed = 0;
    for unit in units.iter().take(MAX_UNITS) {
        let is_held = claims.is_some_and(|record| record.is_held(&unit.id));
        let row = format_unit_row(unit, is_held);
        if out.len() + row.len() > MAX_BYTES {
            break;
        }
        out.push_str(&row);
        listed += 1;
    }
    listed
}

fn format_unit_row(unit: &UnitSpec, is_held: bool) -> String {
    let id = cell(&unit.id);
    let unit_col = if is_held {
        format!("`{id}` (held)")
    } else {
        format!("`{id}`")
    };
    let lane_col = cell(unit.lane.as_str());
    let after_col = format_after(&unit.after);
    // Show the plan's brief for orientation; admitted attempts can name a different one.
    let brief_col = format!("`{}`", cell(&normalize(&unit.brief)));
    let checks_col = format_checks(&unit.check);
    format!("| {unit_col} | {lane_col} | {after_col} | {brief_col} | {checks_col} |\n")
}

fn format_after(after: &[String]) -> String {
    if after.is_empty() {
        return "-".to_string();
    }
    after
        .iter()
        .map(|entry| cell(entry))
        .collect::<Vec<_>>()
        .join(", ")
}

fn format_checks(check: &[AcceptanceCriterion]) -> String {
    if check.is_empty() {
        return "-".to_string();
    }
    let shown = check
        .iter()
        .take(MAX_CHECKS_PER_UNIT)
        .map(|criterion| format!("`{}`", cell(criterion.command())))
        .collect::<Vec<_>>()
        .join("<br>");
    let extra = check.len().saturating_sub(MAX_CHECKS_PER_UNIT);
    if extra > 0 {
        format!("{shown}<br>and {extra} more")
    } else {
        shown
    }
}

fn append_held_block(out: &mut String, stage: &Stage, claims: &UnitClaims) {
    let stage_id = cell(&stage.id);
    let units: Vec<String> = stage
        .unit_record
        .units
        .iter()
        .filter(|unit| claims.is_held(&unit.id))
        .map(|unit| {
            let failures = claims
                .units
                .get(&unit.id)
                .map(|claim| claim.failures.as_slice())
                .unwrap_or(&[]);
            held_bullet(&stage_id, &unit.id, failures)
        })
        .collect();
    let notes: Vec<String> = claims
        .notes
        .iter()
        .map(|note| format!("- {}\n", cell(note)))
        .collect();
    if units.is_empty() && notes.is_empty() {
        return;
    }
    out.push_str("\n### Held units\n\n");
    if !units.is_empty() {
        out.push_str(AMEND_RULE);
    }
    let left_units = push_within_cap(out, units);
    let left_notes = push_within_cap(out, notes);
    for (left, what) in [(left_units, "held units"), (left_notes, "notes")] {
        if left > 0 {
            out.push_str(&format!(
                "\nand {left} more {what}: loom stage units show {stage_id}\n"
            ));
        }
    }
}

/// Append each bullet the section still has room for; returns how many it left out.
fn push_within_cap(out: &mut String, bullets: Vec<String>) -> usize {
    let mut left = 0;
    for bullet in bullets {
        if out.len() + bullet.len() > MAX_BYTES {
            left += 1;
        } else {
            out.push_str(&bullet);
        }
    }
    left
}

fn held_bullet(stage_id: &str, unit_id: &str, failures: &[String]) -> String {
    let id = cell(unit_id);
    let reasons = if failures.is_empty() {
        "no reason recorded".to_string()
    } else {
        failures
            .iter()
            .map(|failure| cell(failure))
            .collect::<Vec<_>>()
            .join("; ")
    };
    let reasons = bounded(reasons);
    format!(
        "- `{id}` is held: {reasons}. Run `loom stage units amend {stage_id} {id} [--owns <path>]... \
         [--creates <symbol>]... [--changes <symbol>]...`; the queue takes it once it is released. \
         `loom stage units show {stage_id}` prints the record.\n"
    )
}

/// One unit's reasons, short enough that its amend command still fits.
fn bounded(mut reasons: String) -> String {
    if reasons.len() > MAX_REASON_BYTES {
        reasons.truncate(reasons.floor_char_boundary(MAX_REASON_BYTES));
        reasons.push_str("...");
    }
    reasons
}

fn append_omitted_count(out: &mut String, stage_id: &str, omitted: usize) {
    if omitted > 0 {
        out.push_str(&format!(
            "\nand {omitted} more units: loom stage units show {}\n",
            cell(stage_id)
        ));
    }
}

#[cfg(test)]
#[path = "units_section_tests.rs"]
mod tests;
