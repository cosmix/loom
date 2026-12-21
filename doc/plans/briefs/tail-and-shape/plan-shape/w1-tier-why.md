Read doc/plans/briefs/tail-and-shape/common.md first.

# w1-tier-why: a worker row above the floor lanes states why in its Tier cell

Agent: codex terra (effort high), started by the stage's main agent. Wave 1, beside w2-shape-core and w4-dependency-why. w3-shape-wiring starts after the three return.

## Problem

Decision D2: a worker table's Tier cell other than `haiku`, `codex terra`, `codex luna` or `agy helium` must carry a reason after the tier, written `(why: <reason>)`. A row above the floor without one is a warning, so `loom plan verify --strict` fails. At the stage base the parser in `worker_table.rs` reads only the Worker and Files owned columns and never looks at Tier. You add the Tier parse, the warning and a count of floor rows and rows above, and you wire the warning into the preflight.

## Files you own

- `loom/src/plan/schema/structural_checks/worker_table.rs` (261 lines at e15c51f46; edit)
- `loom/src/plan/schema/structural_checks/worker_table/tier.rs` (new)
- `loom/src/plan/schema/structural_checks/worker_table/tier_tests.rs` (new)
- `loom/src/plan/schema/validation.rs` (edit: one import, one call, one doc line)
- `loom/src/plan/schema/structural_checks/worker_table_tests.rs` (edit: delete the granularity tests, decision D3)

The orchestrator has already added `mod tier;` to `worker_table.rs` and created `tier.rs` holding one `//!` line, so the crate compiles before you start. Never edit `shape.rs` or `shape_tests.rs` (w2 owns them) or `loom/src/plan/schema/structural_checks.rs` (w4 owns it and adds the dependency-reason call there; `validation.rs` gets none), and never `loom/src/plan/schema/mod.rs` or anything under `loom/src/plan_check/` (w3 owns them).

## Read-only context

- `loom/src/plan/schema/structural_checks/worker_table.rs`: `worker_claims`, `worker_table_header`, `named_column`, `markdown_row`, `is_divider_row`, `table_claims`, `claim_path`, `check_worker_table_ownership`, `check_worker_granularity`. Read the whole file before you edit.
- `loom/src/plan/schema/structural_checks/worker_table_tests.rs` (you own it for Step 0): the tests that pin the stage base's behaviour of `check_file_ownership` and `check_worker_granularity`. The ownership tests must pass unchanged.
- `loom/src/plan/schema/validation.rs`: `validate_structural_preflight` calls `check_file_ownership`, `check_worker_granularity` and `check_declared_skills` in that order. After this stage it calls `check_file_ownership`, `check_worker_tiers` and `check_declared_skills`.
- `loom/src/plan/schema/tests/mod.rs`: `make_stage(id, name)`, the stage builder the tests use.

## Pinned interface (w2 and w3 compile against it)

```rust
// loom/src/plan/schema/structural_checks/worker_table/tier.rs, both pub,
// re-exported from worker_table.rs with: pub use tier::{check_worker_tiers, worker_tier_counts};

/// One warning per worker row whose Tier cell is above the floor lanes and gives no reason.
/// Rows of every stage's worker table are checked, whatever the stage type.
pub fn check_worker_tiers(stages: &[StageDefinition]) -> Vec<String>;

/// (floor rows, rows above the floor) over the first sound worker table of every stage's description, when its header
/// has a Tier column. A table without a Tier column adds nothing to either number.
pub fn worker_tier_counts(stages: &[StageDefinition]) -> (usize, usize);
```

Until w3 calls `worker_tier_counts` the non-test build warns that it is unused. That is expected: do not add an allow attribute and do not delete the function.

## What to build

### Step 0: delete the grouping warning (decision D3)

`check_worker_granularity` warns when four or more worker rows each own exactly one path. Decision D3 of common.md deletes it with its tests.

- `worker_table.rs`: delete `pub fn check_worker_granularity` and its doc comment. Delete the `HashMap` import if nothing else in the file uses it.
- `worker_table_tests.rs`: delete the import `use super::worker_table::check_worker_granularity;` and the three tests that call it: `four_or_more_single_path_rows_warn_on_granularity`, `fewer_than_four_single_path_rows_do_not_warn` and `a_row_owning_multiple_paths_does_not_count_toward_granularity`. Change nothing else in the file; `malformed_or_absent_worker_table_is_silent` calls only `check_file_ownership` and stays.
- `validation.rs`: Step 3 removes the call.

After Step 0, `rg -n check_worker_granularity loom/src` prints nothing.

### Step 1: rows instead of claims (worker_table.rs)

Replace the claim-only parse with a row parse and rebuild `worker_claims` on top of it. No behaviour of the stage base's checks changes. Edit these items by symbol; read each again before you edit.

```rust
/// A claimed path and whether it climbs out of the repository (what claim_path returns).
type ClaimedPath = (String, bool);

/// One data row of a worker table whose Worker cell is not empty.
#[derive(Debug)]
struct WorkerRow {
    worker: String,
    /// The Tier cell, trimmed; None when the header has no single Tier column.
    tier: Option<String>,
    /// Index among the table's body lines: the value WorkerClaim::row carries at the stage base.
    row: usize,
    paths: Vec<ClaimedPath>,
}

/// Column positions read from a worker table header.
struct TableHeader {
    worker: usize,
    files: usize,
    tier: Option<usize>,
    columns: usize,
}
```

- `worker_table_header(lines, index)` now returns `Option<(TableHeader, usize)>` (the header and `body_start`). It still needs the Worker and Files owned columns; `tier` is `named_column(&header, "Tier")`, which is None for a missing or a duplicated Tier column.
- `table_claims` becomes `table_rows(lines: &[&str], header: &TableHeader) -> Option<Vec<WorkerRow>>` with the same rules: stop at the first line that does not start with `|`; one row with the wrong cell count or a divider row inside the body returns None, so one malformed row makes the whole table yield nothing; a row with an empty Worker cell is skipped. For each kept row build `WorkerRow { worker, tier: header.tier.map(|column| cells[column].to_string()), row: row_index, paths: cells[header.files].split([',', ';']).filter_map(claim_path).collect() }`.
- The scan loop of the stage base's `worker_claims` (code-block skipping, header search) becomes `fn worker_rows(description: &str) -> Vec<WorkerRow>` and returns the rows of the first table that yields Some.
- `fn worker_claims(description: &str) -> Vec<WorkerClaim>` stays, now `worker_rows(description)` flattened: one `WorkerClaim { worker: row.worker.clone(), path, row: row.row, escapes }` per path. `check_worker_table_ownership` keeps calling it.
- `mod tier;` is already present: add `pub use tier::{check_worker_tiers, worker_tier_counts};` below it.

### Step 2: tier.rs

Write the file in full (this is the whole design; do not add options):

```rust
//! The Tier cell of a worker table: a row above the floor lanes states why.

use crate::plan::schema::StageDefinition;

use super::{worker_rows, WorkerRow};

/// Floor tier names, lowercase with single spaces: the four the doctrine names, then the
/// model and agent names plans have used for the same lanes.
const FLOOR_TIERS: [&str; 10] = [
    "haiku", "codex terra", "codex luna", "agy helium",
    "terra", "luna", "gpt-6.1-terra", "gpt-6-luna", "gemini-helium", "loom-software-developer",
];

/// What one Tier cell says.
struct Tier {
    /// The tier words as written: no reason, no effort or agent note, no backticks.
    text: String,
    floor: bool,
    /// The cell ends in "(why: <reason>)" with a non-blank reason.
    why: bool,
}

fn parse_tier(cell: &str) -> Tier {
    let (head, why) = split_why(cell.trim());
    let text = strip_note(head)
        .trim()
        .trim_matches('`')
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let floor = FLOOR_TIERS.contains(&text.to_ascii_lowercase().as_str());
    Tier { text, floor, why }
}

/// Split "<tier> (why: <reason>)". The reason runs to the final ")" of the cell, so it may
/// hold parentheses. "(why:" is matched without regard to ASCII case. Without a closing ")"
/// the cell has no reason and stays whole.
fn split_why(cell: &str) -> (&str, bool) {
    // to_ascii_lowercase keeps every byte offset; to_lowercase would not (it can change a
    // character's byte length), and the offset indexes the original cell.
    let Some(at) = cell.to_ascii_lowercase().find("(why:") else {
        return (cell, false);
    };
    let Some(reason) = cell[at + "(why:".len()..].strip_suffix(')') else {
        return (cell, false);
    };
    (&cell[..at], !reason.trim().is_empty())
}

/// Drop one trailing parenthesised note that is an effort level, "(effort high)", or an agent
/// type, "(loom-software-developer)". Any other note stays: "lead (opus)" names the tier.
fn strip_note(head: &str) -> &str {
    let head = head.trim_end();
    if let Some(inner) = head.strip_suffix(')') {
        if let Some(open) = inner.rfind('(') {
            let note = inner[open + 1..].trim().to_ascii_lowercase();
            if note.starts_with("effort") || note.starts_with("loom-") {
                return &inner[..open];
            }
        }
    }
    head
}
```

Then the two public functions, plus one private helper:

- `fn stage_rows(stage: &StageDefinition) -> Vec<WorkerRow>`: `stage.description.as_deref().map(worker_rows).unwrap_or_default()`.
- `check_worker_tiers`: for each stage, for each row with `row.tier = Some(cell)`, `parse_tier(cell)`; when `!tier.floor && !tier.why` push this exact message (keep the phrase "above the floor lanes" and the quoted placeholder, tests and contracts match them):
  `Stage '{stage_id}': worker '{worker}' runs on '{tier_text}', above the floor lanes (haiku, codex terra, codex luna, agy helium), and its Tier cell has no '(why: <reason>)'; name in it the open decision, the cross-module invariant, or the concurrency or security risk that moved the row up`
- `worker_tier_counts`: over the same rows (only rows with a Tier cell), count `parse_tier(cell).floor` into the first number and every other row into the second. A reason on a floor row changes nothing: it is a floor row.

An empty Tier cell has no tier words: it is above the floor and warns, with `''` as the tier text.

### Step 3: the call (validation.rs)

In `validate_structural_preflight`, change the import to `use super::structural_checks::worker_table::check_worker_tiers;`, replace the line `warnings.extend(check_worker_granularity(stages));` with `warnings.extend(check_worker_tiers(stages));`, and in the function's doc list replace the bullet "Worker tables that split small tasks one file per subagent, and declared skills the skill index cannot load" with "Worker rows above the floor lanes whose Tier cell gives no reason, and declared skills the skill index cannot load". Do not put the call inside `check_file_ownership`: its tests pin exact warning counts on tables with no Tier column and its name says ownership.

### Step 4: tests (tier_tests.rs)

Declare them at the end of `tier.rs`: `#[cfg(test)] #[path = "tier_tests.rs"] mod tests;` (the path is relative to `worker_table/`). Build stages with a local helper like the one in `worker_table_tests.rs`: `crate::plan::schema::tests::make_stage(id, id)` with `description = Some(table)`. Write each test with a table whose header is `| Worker | Role | Tier | Files owned | Shared context | Brief path |` and a divider row. Keep each function under 50 lines.

## Tests to write

- `floor_tiers_in_every_spelling_are_silent`: `haiku`, `Haiku`, a backticked cell holding haiku, `codex terra`, `Terra`, `gpt-6.1-terra`, `codex luna`, `gpt-6-luna`, `agy helium`, `haiku (why: kept)`; no warning, and `worker_tier_counts` is (10, 0).
- `an_effort_note_or_agent_name_does_not_move_a_floor_row`: `haiku (effort high)`, `codex terra (effort medium)`, `haiku (loom-software-developer)` are silent.
- `above_the_floor_without_a_reason_warns_once_per_row`: `sonnet`, `opus`, `opus/xhigh`, `lead (opus)`, `opus (loom-senior-software-engineer)`, `codex sol`, `Sol`, `codex astra (gpt-6.2-astra, effort high)`, `agy neon` and an empty Tier cell give ten warnings, each naming the stage id and the worker label, each holding "above the floor lanes". These nine strings and `haiku (effort high)` are copied from real plans under `doc/plans/`; do not invent others.
- `an_empty_or_unclosed_reason_is_no_reason`: `sonnet (why: )`, `sonnet (why:)` and `sonnet (why: still open` each warn.
- `a_reason_silences_the_warning`: `sonnet (why: the retry budget against streaming callers is open)`, `lead (opus) (why: the store layout is undecided)`, `sonnet (effort high) (why: x)`, `sonnet (WHY: kept (nested))` are silent.
- `a_non_ascii_tier_cell_never_panics`: `İstanbul (why: the locale suite is open)` is silent; the bare `İstanbul` warns with the cell in the message. (`İ` is U+0130; its Unicode lowercase is two characters, which breaks a byte offset taken from `to_lowercase()`.)
- `a_table_without_a_tier_column_is_silent_and_uncounted`: header `| Worker | Files owned |` with a `sonnet` in the Worker cell: no warning, counts (0, 0).
- `a_duplicate_tier_column_counts_as_no_tier_column`: two `Tier` headers: silent, (0, 0).
- `a_malformed_table_claims_no_tier`: one body row with five cells instead of six makes the whole table yield nothing: silent, (0, 0).
- `a_table_inside_a_code_block_is_ignored`: the same sonnet row inside a fenced block of the description: silent.
- `counts_cover_every_row_of_every_stage`: two stages (one `stage_type` integration-verify), rows with one path, three paths, an empty Files cell, and an empty Worker cell: the empty-Worker row is not counted; the row with no path is; each row is counted once whatever its path count; header and divider rows are not counted.
- `the_tier_warning_reaches_the_structural_preflight`: `crate::plan::schema::validate_structural_preflight(&[stage], None)` on a stage with a `sonnet` row contains the warning, and on the same stage with `sonnet (why: x)` does not.

## Check before reporting

Compile (you may run this as often as you like):

```text
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --check --edition 2021 loom/src/plan/schema/structural_checks/worker_table.rs loom/src/plan/schema/structural_checks/worker_table/tier.rs loom/src/plan/schema/structural_checks/worker_table/tier_tests.rs loom/src/plan/schema/validation.rs
```

The orchestrator runs the tests after you return (a codex unit cannot): `cargo test --manifest-path loom/Cargo.toml --lib plan::schema::structural_checks::worker_table` and `cargo test --manifest-path loom/Cargo.toml --lib plan::schema::tests::`. Do not run git.

The frozen contract target `loom/tests/plan_shape_contracts.rs` names `PlanShape` and `report.shape`, which w2 and w3 add: it does not compile until w3 has returned. `cargo check --lib --profile test` does not build it, so use that command meanwhile; do not run `--test plan_shape_contracts` and do not edit the file.

## Traps

- `worker_table_tests.rs` changes only by Step 0's deletions: its claim and ownership tests pass unchanged. The refactor keeps `WorkerClaim.row` equal to the index among the body lines, skipped rows included.
- A table whose header has no Tier column yields rows with `tier: None`. Never read a tier from another column.
- `markdown_row` trims each cell, so the Tier cell arrives trimmed. A reason holding a `|` splits the row and makes it malformed; that is the table rule, not yours to fix.
- Slice with offsets from `to_ascii_lowercase()` only (see `split_why`).
- Files stay at or under 400 lines and functions under 50 (`loom/tests/maintainability.rs`). `worker_table.rs` is 261 lines at e15c51f46; the rows refactor adds about 30.
- loom drives projects in every language; nothing here depends on Rust or this repository.
- Floor names are plan-table words. They are not the lane names in `Implementers` (`Implementer::Agy` from the sibling plan is unrelated and must not be imported).

## Report

Files changed; the final signature of `worker_rows`, `WorkerRow` and `TableHeader` if you deviated from the text above (say why); the compile output tail; anything unresolved. Record mistakes with `loom memory note`.
