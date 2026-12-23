//! The dynamic signal section only plan-version-2 stages get (DESIGN D16).
//!
//! One function per block, each deciding for itself whether its stage gets
//! it. v1 stages get none of them, so their signals stay exactly as they were.

use std::path::Path;

use crate::models::stage::{Stage, StageType};
use crate::verify::contracts::store::{effective_contract, load_freeze};

use super::contract::table_cell;
use crate::context::untrusted::inline_safe;

#[path = "v2_section_review.rs"]
mod review;

/// Append every v2 block that applies to `stage`. A no-op for v1 stages.
pub(super) fn append_v2_section(content: &mut String, stage: &Stage, work_dir: &Path) {
    if stage.plan_version != 2 {
        return;
    }
    append_frozen_contracts(content, stage, work_dir);
    super::units_section::append_units_section(content, stage, work_dir);
    review::append_review_gate(content, stage, work_dir);
    review::append_reviewer_suggestions(content, stage, work_dir);
    super::handoffs::append_plan_handoffs(content, stage, work_dir);
    review::append_unimplemented_suggestions(content, stage);
}

/// A standard stage's frozen contracts: what they are, that they are not to
/// be edited, and the commands that show and restore them. Rendered once the
/// freeze record exists, while the contract writer works beside the stage
/// session until then. Each contract shows the test the freeze ran (the writer's
/// choice over the plan's hint), not the bare plan spec.
fn append_frozen_contracts(content: &mut String, stage: &Stage, work_dir: &Path) {
    if stage.stage_type != StageType::Standard || stage.contracts.is_empty() {
        return;
    }
    let record = match load_freeze(work_dir, &stage.id) {
        Ok(Some(record)) => record,
        Ok(None) => {
            append_unfrozen_contracts(content, stage);
            return;
        }
        Err(_) => return,
    };
    content.push_str("\n## Frozen Contracts\n\n");
    content.push_str(
        "A contract writer wrote and froze these tests and has ended. You never edit a \
         contract file or a path under the harness globs. They fail now; your \
         implementation makes them pass.",
    );
    if stage.has_unit_queue() {
        content.push_str(" The units section of this signal lists your workers.");
    }
    content.push_str("\n\n");
    content.push_str("| Contract | File | Test |\n| --- | --- | --- |\n");
    for contract in &stage.contracts {
        let effective = effective_contract(&record, contract);
        content.push_str(&format!(
            "| `{}` | `{}` | `{}` |\n",
            table_cell(&effective.id),
            table_cell(&effective.file),
            table_cell(effective.test.as_deref().unwrap_or("(unrecorded)")),
        ));
    }
    content.push('\n');
    if !stage.harness.is_empty() {
        content.push_str(&format!(
            "Files matching the harness globs {} were frozen with them.\n\n",
            harness_globs(stage)
        ));
    }
    append_frozen_contract_commands(content, &stage.id);
}

/// The stage's harness globs as a comma-separated list of code spans.
fn harness_globs(stage: &Stage) -> String {
    let globs: Vec<String> = stage
        .harness
        .iter()
        .map(|glob| format!("`{}`", inline_safe(glob)))
        .collect();
    globs.join(", ")
}

/// What a stage session started before the freeze is told: the tests its
/// contract writer is writing beside it, and what holds until they freeze.
fn append_unfrozen_contracts(content: &mut String, stage: &Stage) {
    content.push_str(
        "\n## Contracts\n\nA contract writer, a second loom session, works beside you in this \
         worktree and writes these tests. They are not frozen yet.\n\n\
         | Contract | File | Scenario |\n| --- | --- | --- |\n",
    );
    for contract in &stage.contracts {
        content.push_str(&format!(
            "| `{}` | `{}` | {} |\n",
            table_cell(&contract.id),
            table_cell(&contract.file),
            table_cell(&contract.scenario),
        ));
    }
    let id = &stage.id;
    if !stage.harness.is_empty() {
        content.push_str(&format!("\nHarness globs: {}.\n", harness_globs(stage)));
    }
    let start = if stage.has_unit_queue() {
        "your units"
    } else {
        "your work"
    };
    content.push_str(&format!(
        "\n- Start {start} now; do not wait for the writer.\n\
         - Never write a contract file or a path under the stage's harness globs: before the \
         freeze a commit that touches one is refused, and after it one that changes a frozen \
         file is. Commit the unchanged frozen files with your work.\n\
         - Until the freeze `loom check {id}` names the contract writer and starts nothing, \
         and `loom stage complete {id}` is refused. Do not pass `--force`: keep working, then \
         repeat the command.\n\
         - `loom stage contracts show {id}` prints the freeze record once it exists; from then \
         on the rules below hold.\n",
    ));
    append_frozen_contract_commands(content, id);
}

/// The rules and commands for frozen files: never edit one, show or restore
/// them, and file a dispute or a replacement when a contract is wrong.
fn append_frozen_contract_commands(content: &mut String, id: &str) {
    content.push_str(&format!(
        "- Never edit a frozen file. `loom stage complete` compares every frozen file with its \
         frozen hash and fails on any change.\n\
         - `loom stage contracts show {id}` prints the freeze record and the frozen files.\n\
         - `loom stage contracts restore {id}` copies the frozen content back into the \
         worktree (`--contract <id>` for one contract). When it says that this session may \
         not write the file, stage the file and run `loom stage commit`: loom refuses that \
         commit and puts the frozen copy back; then stage it again.\n\
         - `loom stage dispute-contract {id} --contract <contract-id> [--contract <contract-id> \
         ...] --reason \"...\"` files a dispute when a frozen contract itself is wrong. One filing \
         names every contract with the same cause. A filing is refused while a frozen file in \
         the worktree is edited: restore it first.\n\
         - Every change to a frozen file travels as a replacement. Copy the frozen file to \
         `$LOOM_SCRATCH_DIR`, edit the copy there, run the stage's formatter check on it, trial \
         it with `loom check {id} --contracts --replacement <frozen-file>=<path>` (one \
         `--replacement` for each file), and when the trial passes file ONE `loom stage \
         dispute-contract {id} --replacement <frozen-file>=<path> --reason \"...\"` with the \
         same `--replacement` values; loom names the contracts of each replaced file. On accept \
         the daemon writes it into the worktree, uncommitted: stage it with `git add` and commit \
         it. It is then an intact frozen file, \
         not due for review while the latest unscoped review round is on the current merge base.\n\
         - The gate's `loom check {id}` runs the contracts once review is clean (`--contracts` \
         runs them alone). A contract that fails there for a reason no implementation can \
         change is disputed at once with a replacement that checks the same scenario in a form \
         that runs under confinement, trialled and filed as above.\n"
    ));
}

#[cfg(test)]
#[path = "v2_section_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "v2_section_effective_tests.rs"]
mod effective_tests;
