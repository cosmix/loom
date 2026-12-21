Read doc/plans/briefs/tail-and-shape/common.md first.

# w2-shape-core: compute the shape of a plan's implementation stages

Lane: agy helium (gemini-helium, effort high), estimated about 23 minutes, started by the stage's main agent. Wave 1, beside w1-tier-why and w4-dependency-why. w3-shape-wiring starts after the three return.

## Problem

Decision D1: `loom plan verify` prints the plan's shape: the number of implementation stages, the depth (the longest dependency chain among standard stages), the width of each level, the `loom run -p` value that runs the widest level at once, and for each dependency edge between two standard stages the `files:` entries they share, compared as `check_overlapping_files_without_dependency` compares them. You write the one function that computes it, from the stage definitions alone. It adds no warning and no error. w3 stores the result in the verify report and prints it.

## Files you own

- `loom/src/plan/schema/structural_checks/shape.rs` (new; the orchestrator created it holding one `//!` line)
- `loom/src/plan/schema/structural_checks/shape_tests.rs` (new; the orchestrator created it empty)

Never edit `worker_table.rs`, `validation.rs` (w1), `loom/src/plan/schema/structural_checks.rs`, `types.rs`, `dependency_why.rs` (w4: the orchestrator already declared `pub(super) mod shape;` and `#[cfg(test)] mod shape_tests;` there) or `loom/src/plan/schema/mod.rs`, `loom/src/plan_check/**` (w3).

## Read-only context

- `loom/src/plan/schema/structural_checks.rs`: `check_overlapping_files_without_dependency` (the overlap rule), `glob_prefixes_overlap` and `glob_prefix` (private to that file, usable from your child module as `super::glob_prefixes_overlap`), `transitive_dependencies(start, stages, &index_by_id) -> HashSet<usize>` (`pub(super)`, BFS over `dependencies`, safe on cycles).
- `loom/src/models/levels.rs`: `compute_all_levels(stages, get_id, get_dependencies) -> HashMap<String, usize>`. Level 0 for a stage with no dependencies, else 1 plus the largest level among its dependencies.
- `loom/src/plan/schema/detect.rs`: `detect_stage_type(&StageDefinition) -> StageType` (explicit `stage_type` first, then the id and name heuristics). Exported as `crate::plan::schema::{detect_stage_type, StageType, StageDefinition}`.
- `loom/src/plan/schema/tests/mod.rs`: `make_stage(id, name)`.

## Pinned interface (w3 compiles against it)

```rust
// loom/src/plan/schema/structural_checks/shape.rs (all pub; w3 re-exports them from plan::schema)

/// Worker rows on a floor lane and above it (see w1: worker_tier_counts).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TierCounts { pub floor: usize, pub above: usize }

/// A dependency edge between two implementation stages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShapeEdge {
    pub stage: String,       // the dependent stage
    pub depends_on: String,  // the stage it depends on
    pub shared: Vec<String>, // files entries the two share, see below; empty when none
    pub why: Option<String>, // the dependent stage's dependency_why entry for depends_on, trimmed; None when absent or blank
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanShape {
    pub implementation_stages: usize,
    pub depth: usize,              // level_widths.len()
    pub level_widths: Vec<usize>,  // stages per level, level 0 first
    pub run_parallel: usize,       // the widest level; 0 without implementation stages
    pub default_parallel: usize,   // the -p default, passed in
    pub edges: Vec<ShapeEdge>,
    pub workers: TierCounts,       // passed in
}

pub fn plan_shape(
    stages: &[StageDefinition],
    default_parallel: usize,
    workers: TierCounts,
) -> PlanShape;
```

Until w3 calls `plan_shape` the non-test build warns that it is unused. That is expected: no allow attribute.

## What to build

An implementation stage is a stage whose `detect_stage_type` is `StageType::Standard` (use `matches!`). Knowledge, knowledge-distill and integration-verify stages are not counted and have no edges.

### Levels

A standard stage's level is the longest chain of standard stages below it, counted through any stage in between. A standard stage that depends on a knowledge stage that depends on another standard stage sits one level above that stage. Compute it by reusing `compute_all_levels` over a graph that holds only the standard stages, each with its standard ancestors:

```rust
type Ancestors = (String, Vec<String>); // (stage id, ids of every standard stage in its transitive closure)

fn item_id(item: &Ancestors) -> &str { &item.0 }
fn item_dependencies(item: &Ancestors) -> &[String] { &item.1 }

fn level_widths(
    stages: &[StageDefinition],
    standard: &[usize],
    index_by_id: &HashMap<&str, usize>,
) -> Vec<usize> {
    let items: Vec<Ancestors> = standard
        .iter()
        .map(|&index| {
            let closure = transitive_dependencies(index, stages, index_by_id);
            let ancestors = standard
                .iter()
                .filter(|&&other| closure.contains(&other))
                .map(|&other| stages[other].id.clone())
                .collect();
            (stages[index].id.clone(), ancestors)
        })
        .collect();
    let levels = compute_all_levels(&items, item_id, item_dependencies);
    let depth = levels.values().max().map_or(0, |top| top + 1);
    let mut widths = vec![0; depth];
    for level in levels.values() {
        widths[*level] += 1;
    }
    widths
}
```

Pass plain `fn` items to `compute_all_levels`: `item_id` and `item_dependencies` return a borrow of their argument, and a plain `fn` states that without annotations (a closure that borrows straight from its argument also compiles, as `plan_check/checks.rs::dag_levels` shows). `index_by_id` is `stages.iter().enumerate().map(|(index, stage)| (stage.id.as_str(), index)).collect()`, built once in `plan_shape` and shared. `standard` is the list of indices in plan order.

### Edges

For each standard stage in plan order and each id in its `dependencies` in declared order: when the id names a stage in `standard`, push `ShapeEdge { stage, depends_on, shared: shared_files(&stage.files, &dependency.files), why: reason_for(stage, depends_on) }`. Edges to knowledge, distill or integration-verify stages are not listed, and neither are dependents of a standard stage that are not standard.

```rust
/// Entries of two stages' `files:` lists that overlap under the rule of
/// `check_overlapping_files_without_dependency`, in the dependent stage's order. An identical
/// pair shows once as the pattern; a prefix overlap shows as "<own> ~ <other>".
fn shared_files(own: &[String], other: &[String]) -> Vec<String> {
    let mut shared: Vec<String> = Vec::new();
    for mine in own {
        for theirs in other {
            if !glob_prefixes_overlap(mine, theirs) {
                continue;
            }
            let entry = if mine == theirs { mine.clone() } else { format!("{mine} ~ {theirs}") };
            if !shared.contains(&entry) {
                shared.push(entry);
            }
        }
    }
    shared
}
```

```rust
/// The stage's `dependency_why` entry for `depends_on`, trimmed; None when absent or blank.
fn reason_for(stage: &StageDefinition, depends_on: &str) -> Option<String> {
    stage
        .dependency_why
        .get(depends_on)
        .map(|why| why.trim())
        .filter(|why| !why.is_empty())
        .map(str::to_string)
}
```

`StageDefinition::dependency_why` is `BTreeMap<String, String>`; the orchestrator adds the field before any worker starts (decision D4; w4 owns the file `types.rs` afterwards). Call `glob_prefixes_overlap` from the parent; never copy its prefix logic. The rule is deliberately conservative: a pattern with no literal directory prefix (`**/*.rs`) overlaps everything, so it appears against every file entry of the other stage. That is the same answer the warning gives; do not "fix" it.

### plan_shape

Compute `standard`, `index_by_id`, `level_widths` and `edges` into locals first, then build the struct: `implementation_stages: standard.len()`, `depth: level_widths.len()`, `run_parallel: level_widths.iter().copied().max().unwrap_or(0)`, the rest as given. Each function stays under 50 lines; the file stays well under 400.

The module declares nothing else: `check_overlapping_files_without_dependency` and its warning are untouched, and nothing here pushes a warning or error.

## Tests to write (shape_tests.rs, `use super::shape::*;` plus a local `stage(id, deps, files, stage_type)` helper on `make_stage`)

- `a_plan_without_implementation_stages_has_depth_zero`: only a knowledge stage and an integration-verify stage: stages 0, depth 0, widths empty, run_parallel 0, no edges.
- `depth_and_widths_count_standard_stages_only`: knowledge-bootstrap, skeleton (depends on it), api and ui (depend on skeleton), docs (depends on api), integration-verify, knowledge-distill: stages 4, depth 3, widths [1, 2, 1], run_parallel 2.
- `a_chain_through_a_knowledge_stage_still_orders_two_standard_stages`: api (standard, no dependencies), checkpoint (explicit `stage_type: Some(StageType::Knowledge)`, depends on api), late (standard, depends only on checkpoint): depth 2, widths [1, 1]. Add a second standard stage `other` with no dependencies: widths [2, 1].
- `a_serial_chain_has_width_one`: four standard stages in a line: depth 4, widths [1, 1, 1, 1], run_parallel 1.
- `edges_list_only_standard_to_standard_dependencies`: the plan of the second test: three edges (api and ui on skeleton, docs on api) in plan order; no edge names the bootstrap, integration-verify or distill stage.
- `shared_files_follow_the_overlap_checks_prefix_rule`: dependent `src/api/**` against dependency `src/api/mod.rs` gives `src/api/** ~ src/api/mod.rs`; identical `src/a.rs` on both gives `src/a.rs` once; `src/ui/**` against `src/api/mod.rs` gives none; `**/*.rs` against `src/x/y.rs` gives `**/*.rs ~ src/x/y.rs` (empty prefix overlaps everything).
- `shared_entries_are_not_repeated`: two entries that produce the same string list it once.
- `a_stage_type_decides_not_the_name`: a stage with `stage_type: Some(StageType::Knowledge)` and id `docs` is not counted; a stage with no explicit type and id `knowledge-bootstrap` is not counted; an explicit standard stage named `integration-verify-helper` is counted.
- `an_edge_carries_its_reason`: docs depends on api with `dependency_why` `{api: "the docs build reads the registry the api fills"}`: the docs-on-api edge has `why` equal to that sentence, trimmed; the api-on-skeleton edge has `why` None.
- `a_blank_or_absent_reason_is_none_in_the_shape`: an entry of `"  "` and an edge with no entry both give `why` None; an entry for an id that is not a dependency appears on no edge.
- `default_parallel_and_workers_pass_through_unchanged`: `plan_shape(&stages, 7, TierCounts { floor: 3, above: 2 })` returns `default_parallel 7` and the same counts.

## Check before reporting

```text
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --check --edition 2021 loom/src/plan/schema/structural_checks/shape.rs loom/src/plan/schema/structural_checks/shape_tests.rs
```

The orchestrator runs the tests after you return: `cargo test --manifest-path loom/Cargo.toml --lib plan::schema::structural_checks::shape`. Do not run git.

The frozen contract target `loom/tests/plan_shape_contracts.rs` names `PlanShape` through `loom::plan::schema` and `report.shape`, which w3 adds: it does not compile until w3 has returned. `cargo check --lib --profile test` does not build it, so use that command meanwhile; do not run `--test plan_shape_contracts` and do not edit the file.

## Traps

- `transitive_dependencies` returns the dependencies of `start` only, not `start` itself, and ignores ids that name no stage.
- A knowledge stage can sit between two standard stages; the closure handles it. Do not compute levels from the `levels` that `loom plan verify` already prints: they count the bookends.
- `compute_all_levels` takes plain level numbers from 0; `depth` is the highest plus one, never the count of stages.
- The edge comparison uses `files:` patterns as strings, exactly like the overlap warning. Do not expand globs on disk.
- Plain `pub` types in a `pub(super) mod` are re-exported by w3; do not widen the module's visibility.
- Nothing here may depend on Rust, Cargo or this repository's layout: it reads stage ids, types, dependencies and `files:` strings.

## Report

Files changed; any deviation from the pinned types (there should be none); the compile output tail; anything unresolved. Record mistakes with `loom memory note`.
