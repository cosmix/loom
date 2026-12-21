Read doc/plans/briefs/tail-and-shape/common.md first.

# w3-shape-wiring: store the shape in the verify report, print it, and wire the tier warning's counts

Lane: agy helium (gemini-helium, effort high), estimated about 23 minutes. Wave 2: queued with `--after codex:w1-tier-why --after agy:w2-shape-core --after codex:w4-dependency-why`, the orchestrator starts you after w1-tier-why, w2-shape-core and w4-dependency-why have returned, so their files are in your tree.

## Problem

w2 computes `PlanShape` (`plan_shape`) and w1 counts worker rows by tier (`worker_tier_counts`), but nothing calls them. You (1) re-export them from `plan::schema`, (2) compute the shape once in the verify checks and keep it on `VerifyReport`, (3) print it in the human output of `loom plan verify` between the stage levels and the summary line, with the reason of each edge (decision D4, `dependency_why`) beside the edge, and (4) prove it through the binary. The shape block adds no warning and no error, and the JSON output does not change.

## Files you own

- `loom/src/plan/schema/mod.rs` (edit: two re-export lines)
- `loom/src/plan_check/report.rs` (edit)
- `loom/src/plan_check/checks.rs` (edit)
- `loom/src/plan_check/report_tests.rs` (edit: three tests)
- `loom/src/commands/plan/verify.rs` (edit: two module lines)
- `loom/src/commands/plan/verify/human.rs` (edit)
- `loom/src/commands/plan/verify/shape_print.rs` (new)
- `loom/src/commands/plan/verify/shape_print_tests.rs` (new)
- `loom/src/commands/plan/verify/tests.rs` (edit: one struct literal)
- `loom/tests/integration/plan_verify.rs` (edit: one fixture, three tests)

## Read-only context

- w2's `loom/src/plan/schema/structural_checks/shape.rs`: `plan_shape(stages, default_parallel, workers: TierCounts) -> PlanShape`; types `PlanShape`, `ShapeEdge`, `TierCounts` with public fields (field names: `implementation_stages`, `depth`, `level_widths`, `run_parallel`, `default_parallel`, `edges`, `workers`; edge: `stage`, `depends_on`, `shared`, `why: Option<String>`; counts: `floor`, `above`).
- w1's `loom/src/plan/schema/structural_checks/worker_table/tier.rs`: `worker_tier_counts(stages) -> (usize, usize)`, re-exported by `worker_table.rs`.
- `loom/src/plan_check/report.rs`: `VerifyReport`, `VerifyReport::stopped`, `validate`. `loom/src/plan_check/checks.rs`: `soft_checks` (its only caller is `validate`).
- `loom/src/commands/plan/verify/human.rs`: `print_human` prints errors, warnings, levels, then the summary.
- `loom/src/orchestrator/core/orchestrator.rs`: `impl Default for OrchestratorConfig` sets `max_parallel_sessions: 4`, the `loom run -p` default (`loom/src/daemon/server/orchestrator.rs` falls back to it). `crate::orchestrator::OrchestratorConfig` is the public path.
- `loom/tests/integration/plan_verify.rs`: `write_plan`, `run_verify` and the fixtures above them; `loom/tests/integration/helpers.rs` `loom_cmd` (spawn the binary only through it: `loom/tests/integration/binary_spawn_guard.rs` forbids a direct spawn).

## What to build

### 1. Re-exports (loom/src/plan/schema/mod.rs)

Directly below `pub(crate) use structural_checks::{extract_brief_paths, extract_prefixed_paths};` add:

```rust
pub use structural_checks::shape::{plan_shape, PlanShape, ShapeEdge, TierCounts};
pub use structural_checks::worker_table::worker_tier_counts;
```

### 2. The report carries the shape (report.rs, checks.rs)

- `report.rs`: import `PlanShape` with `base_tree`, `LoomMetadata`, `ValidationError`. Add to `VerifyReport`, below `levels`:

```rust
    /// The shape of the plan's implementation stages; None while verification stopped, schema
    /// validation failed or the dependency graph is invalid. The human output prints it; the
    /// JSON document omits it.
    #[serde(skip)]
    pub shape: Option<PlanShape>,
```

  Add `shape: None,` to the literal in `VerifyReport::stopped`. In `validate` declare `let mut shape = None;` beside `levels` and change the call to `(warnings, levels, shape) = checks::soft_checks(metadata, repo_root, &mut errors, &mut notes);`; add `shape,` to the final `VerifyReport {…}` literal. `validate` is 45 lines at e15c51f46: it must stay under 50.

- `checks.rs`: `soft_checks` returns `(VerifyWarnings, Vec<Vec<VerifyStageLevel>>, Option<PlanShape>)`. Replace its tail with:

```rust
    let mut levels = Vec::new();
    let mut shape = None;
    match dag_levels(stages) {
        Ok(by_level) => {
            levels = by_level;
            shape = Some(shape_of(stages));
        }
        Err(error) => hard_errors.push(error),
    }
    (warnings, levels, shape)
```

  and add (imports: `crate::orchestrator::OrchestratorConfig` and, from `crate::plan::schema`, `plan_shape`, `worker_tier_counts`, `PlanShape`, `TierCounts`):

```rust
/// The plan's shape. The -p default is the orchestrator's own, so the verify output never
/// disagrees with what `loom run` does.
fn shape_of(stages: &[StageDefinition]) -> PlanShape {
    let (floor, above) = worker_tier_counts(stages);
    let default_parallel = OrchestratorConfig::default().max_parallel_sessions;
    plan_shape(stages, default_parallel, TierCounts { floor, above })
}
```

  Update the `soft_checks` doc comment: it also returns the shape.

- `tests.rs` (`loom/src/commands/plan/verify/tests.rs`): the `ran()` helper builds a `VerifyReport` literal: add `shape: None,`.

### 3. The printer (shape_print.rs, human.rs, verify.rs)

`verify.rs`: add `mod shape_print;` beside `mod human;` and `#[cfg(test)] mod shape_print_tests;` beside `#[cfg(test)] mod tests;`. `human.rs`: `use super::shape_print::print_shape;` and, in `print_human`, `print_shape(report.shape.as_ref());` on the line after `print_levels(&report.levels);`.

`shape_print.rs`, in full:

```rust
//! The plan-shape block of `loom plan verify`.

use colored::Colorize;

use crate::models::dispute::strip_control;
use crate::plan::schema::PlanShape;

/// Shared entries shown per edge before the list is cut.
const SHARED_SHOWN: usize = 5;

/// Print the block after the stage levels; nothing when the plan has no shape.
pub(super) fn print_shape(shape: Option<&PlanShape>) {
    let Some(shape) = shape else { return };
    println!("{}", "Plan shape".bold());
    for line in shape_lines(shape) {
        println!("  {line}");
    }
    println!();
}

/// The block's lines without the heading and the common two-space indent; an edge line
/// carries two spaces of its own.
pub(super) fn shape_lines(shape: &PlanShape) -> Vec<String> {
    let mut lines = vec![format!("Implementation stages: {}", shape.implementation_stages)];
    if shape.implementation_stages > 0 {
        let widths: Vec<String> = shape.level_widths.iter().map(usize::to_string).collect();
        lines.push(format!("Depth: {}", shape.depth));
        lines.push(format!("Width by level: {}", widths.join(", ")));
        lines.push(format!(
            "loom run -p {} runs the widest level at once (default: {})",
            shape.run_parallel, shape.default_parallel
        ));
        lines.extend(edge_lines(shape));
    }
    let workers = shape.workers;
    if workers.floor + workers.above > 0 {
        lines.push(format!(
            "Workers: {} on a floor lane, {} above it",
            workers.floor, workers.above
        ));
    }
    lines
}

fn edge_lines(shape: &PlanShape) -> Vec<String> {
    if shape.edges.is_empty() {
        return vec!["Edges between implementation stages: none".to_string()];
    }
    let mut lines = vec!["Edges between implementation stages:".to_string()];
    for edge in &shape.edges {
        lines.push(format!(
            "  {} depends on {}: {}{}",
            edge.stage,
            edge.depends_on,
            shared_text(&edge.shared),
            why_text(edge.why.as_deref())
        ));
    }
    lines
}

/// The reason of an edge, printed beside it; control characters of the plan text are removed.
fn why_text(why: Option<&str>) -> String {
    match why {
        Some(reason) => format!(" (why: {})", strip_control(reason, &[])),
        None => String::new(),
    }
}

fn shared_text(shared: &[String]) -> String {
    if shared.is_empty() {
        return "shares no files".to_string();
    }
    let shown = shared.iter().take(SHARED_SHOWN).cloned().collect::<Vec<_>>().join(", ");
    match shared.len().saturating_sub(SHARED_SHOWN) {
        0 => format!("shares {shown}"),
        more => format!("shares {shown}, +{more} more"),
    }
}
```

For this example plan the printed block is exactly (heading, then two-space indent per line, then a blank line):

```text
Plan shape
  Implementation stages: 4
  Depth: 3
  Width by level: 1, 2, 1
  loom run -p 2 runs the widest level at once (default: 4)
  Edges between implementation stages:
    api depends on skeleton: shares src/api/** ~ src/api/mod.rs
    ui depends on skeleton: shares no files
    docs depends on api: shares no files (why: the docs build reads the registry the api fills)
  Workers: 1 on a floor lane, 1 above it
```

The plan: `knowledge-bootstrap` (knowledge), `skeleton` (standard, depends on the bootstrap, `files: ["src/lib.rs", "src/api/mod.rs"]`, a worker table with one `haiku` row and one `sonnet (why: the registry order is undecided)` row), `api` (depends on skeleton, `files: ["src/api/**"]`), `ui` (depends on skeleton, `files: ["src/ui/**"]`), `docs` (depends on api, `files: ["docs/**"]`, `dependency_why: { api: "the docs build reads the registry the api fills" }`), `integration-verify` (depends on docs and ui, with `acceptance: ["true"]`) and `knowledge-distill` (depends on integration-verify). Every standard stage carries `acceptance: ["true"]`; the knowledge stages carry none.

## Tests to write

The plan's integration-verify stage requires `test_verify_prints_the_plan_shape`, `test_tier_above_the_floor_needs_a_reason` and `test_dependency_reason_is_required_past_depth_two` by name (its acceptance checks `test_verify_prints_the_plan_shape ... ok` and the others): the names are pinned there and must not change.

`shape_print_tests.rs` (build `PlanShape` literals; assert on `shape_lines`, never on captured stdout; colour is off outside a terminal but the block must not depend on it):

- `the_example_plan_prints_its_block`: the nine lines above, edge lines with their two extra spaces, as one `Vec<String>` equality.
- `a_plan_without_implementation_stages_prints_the_count_only`: `["Implementation stages: 0"]`; with workers (2, 1) the same plus `"Workers: 2 on a floor lane, 1 above it"`.
- `a_plan_without_edges_says_none`: the line `"Edges between implementation stages: none"` and no edge lines.
- `a_long_shared_list_is_cut_after_five_entries`: seven entries `a1` to `a7` give `"shares a1, a2, a3, a4, a5, +2 more"`.
- `an_edge_prints_its_reason_beside_it`: an edge with `why` `Some("the docs build reads the registry the api fills")` prints, indented two spaces, `docs depends on api: shares no files (why: the docs build reads the registry the api fills)`; an edge with `None` prints no `(why:`.
- `a_reason_is_printed_without_control_characters`: a reason holding an escape character (U+001B) prints without it.
- `workers_are_absent_when_no_table_has_a_tier_column`: floor 0 and above 0 give no `Workers:` line.

`plan_check/report_tests.rs` (reuse `verify_text`; build a small plan: bootstrap, `a`, `b` depending on `a`, both standard with `acceptance: ["true"]`):

- `verify_text_fills_the_shape_of_a_valid_plan`: `shape.implementation_stages == 2`, `depth == 2`, `level_widths == [1, 1]`, `default_parallel == 4`, one edge `b` on `a` whose `why` is the stage's `dependency_why` entry for `a`.
- `a_plan_with_validation_errors_has_no_shape`: two stages that depend on each other: `report.shape.is_none()`.
- `the_json_report_has_no_shape_key`: `serde_json::to_string(&report)` of a valid plan does not contain `"shape"`.

`loom/tests/integration/plan_verify.rs`: add a fixture `fn shape_plan(tier: &str, docs_why: &str) -> String` holding the example plan above as a `version: 1` plan with `summary` on every stage, `working_dir: "."`, `acceptance: ["true"]` and, in `skeleton`'s `description: |`, a table `| Worker | Role | Tier | Files owned | Shared context | Brief path |` with a divider row, one row `| w1 | Stubs | haiku | src/lib.rs | - | - |` and one `| w2 | Registry | {tier} | src/api/mod.rs | - | - |`; `docs_why` is spliced into the `docs` stage as a line, either empty or `dependency_why: { api: "the docs build reads the registry the api fills" }`. Then:

- `test_verify_prints_the_plan_shape`: `shape_plan("sonnet (why: the registry order is undecided)", <the reason line>)` through `run_verify(&plan, &["--no-color"])`: exit 0, and stdout contains the whole block above as one multi-line string (heading and indent included).
- `test_tier_above_the_floor_needs_a_reason`: with `"sonnet"` and the reason line: exit 0 without `--strict` and stdout contains `above the floor lanes`; with `--strict` the exit is non-zero; with `"sonnet (why: the registry order is undecided)"` stdout does not contain `above the floor lanes`.
- `test_dependency_reason_is_required_past_depth_two`: `shape_plan("haiku", "")`: exit 0 without `--strict`, stdout contains `dependency_why`, `docs` and `api`; with `--strict` the exit is non-zero; with the reason line stdout does not contain `dependency_why` and the block holds `(why: the docs build reads the registry the api fills)` on the docs edge.

## Check before reporting

```text
rustfmt --check --edition 2021 loom/src/plan/schema/mod.rs loom/src/plan_check/report.rs loom/src/plan_check/checks.rs loom/src/plan_check/report_tests.rs loom/src/commands/plan/verify.rs loom/src/commands/plan/verify/human.rs loom/src/commands/plan/verify/shape_print.rs loom/src/commands/plan/verify/shape_print_tests.rs loom/src/commands/plan/verify/tests.rs loom/tests/integration/plan_verify.rs
cargo check --manifest-path loom/Cargo.toml --lib --profile test
cargo test --manifest-path loom/Cargo.toml --lib commands::plan::verify::
cargo test --manifest-path loom/Cargo.toml --lib plan_check::
cargo test --manifest-path loom/Cargo.toml --test integration plan_verify::
cargo test --manifest-path loom/Cargo.toml --test layering_contracts
cargo test --manifest-path loom/Cargo.toml --test plan_shape_contracts
```

The last command is the frozen contract file: it compiles only now that w1, w2 and your edits exist. Run it last and report its tail; if a contract fails because of w1's or w2's code, report which one and change nothing outside your files; never edit the contract file.

## Traps

- `VerifyReport` literals: `report.rs` (`stopped` and `validate`) and `verify/tests.rs` (`ran`) only. Run `rg -n "VerifyReport \{" loom/src loom/tests` before and after.
- The field is `#[serde(skip)]`: the JSON bytes pinned by `json_bytes_of_a_valid_report` and its neighbours in `verify/tests.rs` must not change, and no web type changes (the plan panel reads the same JSON). Do not edit those expected strings.
- `plan_check` reading `OrchestratorConfig::default()` is allowed; `loom/tests/layering_contracts.rs` is the proof. If it objects, stop and report the rule it names; do not move the read.
- Spawn the binary only through `loom_cmd()` (`binary_spawn_guard`). Do not add a new test target that spawns `CARGO_BIN_EXE_loom`.
- `shape_lines` does not colour; `print_shape` colours only the heading.
- Do not add any warning for the shape block itself (deep chains, width 1, shared files on an edge): it is information only, and `shape_of` and the printer push nothing. The one new warning of the stage besides the tier warning, the missing reason of decision D4, comes from w4's `check_dependency_reasons` through the structural preflight; your code adds none.
- `human.rs` was 107 lines at e15c51f46; keep every function under 50 lines and every new file under 400.

## Report

Files changed; the output tails of the five test commands; anything unresolved. Record mistakes with `loom memory note`.
