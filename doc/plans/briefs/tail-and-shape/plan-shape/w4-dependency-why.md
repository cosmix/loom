Read doc/plans/briefs/tail-and-shape/common.md first.

# w4-dependency-why: a dependency that makes a plan deeper than two states its reason (decision D4)

Agent: codex terra (effort high), started by the stage's main agent. Wave 1, beside w1-tier-why and w2-shape-core. Estimated about 22 minutes. w3-shape-wiring starts after the three return.

## Problem

Decision D4: for every dependency of a standard stage B on a standard stage A, where A itself has a standard stage among its dependencies (directly, or through stages that are not standard: the rule of D1's levels, so A sits on level 1 or above and B on level 2 or above), B carries a reason for that edge. The reason sits in a new optional stage key, `dependency_why`, a map from the dependency's id to one sentence naming what B needs from A's finished work: behaviour its tests call, or output its text quotes. A missing or blank reason is a structural warning, so `loom plan verify --strict` fails it. A reason for an id that is not a dependency of the stage is a warning too. A reason on any other edge is accepted and changes nothing. The key is plan metadata: `StageDefinition` reads it, a stage record does not carry it. You write the check and its tests; w2 puts each reason on its shape edge and w3 prints it.

Why: 34 of 70 multi-stage plans on the measured installation were one chain, and 17 of 37 edges studied were forced by a shared file or symbol alone. A reason on each deep edge makes the author name the behaviour the next stage must see finished, or move the shared file or type into the first stage and drop the edge.

## Files you own

- `loom/src/plan/schema/structural_checks/dependency_why.rs` (new; the orchestrator created it holding one `//!` line)
- `loom/src/plan/schema/structural_checks/dependency_why_tests.rs` (new; the orchestrator created it holding one `//!` line)
- `loom/src/plan/schema/structural_checks.rs` (one call line in `check_file_ownership` and its doc comment; the orchestrator already added `pub(super) mod dependency_why;` and `#[cfg(test)] mod dependency_why_tests;` beside the lines for `shape`)
- `loom/src/plan/schema/types.rs` (the field `dependency_why` on `StageDefinition`; the orchestrator already added it, with its doc comment and the `BTreeMap` import, so w2 compiles beside you; you change nothing unless the doc comment is wrong)
- `loom/src/fs/tests_stage_loading_round_trip.rs` (the orchestrator already added `dependency_why: BTreeMap::new(),` to the literal of `build_full_stage_definition`; you add one test)

Never edit `worker_table*`, `validation.rs` (w1), `shape*.rs` (w2) or `loom/src/plan/schema/mod.rs` and anything under `loom/src/plan_check/` and `loom/src/commands/plan/` (w3).

## Read-only context

- `structural_checks.rs`: `check_file_ownership` (collects `check_overlapping_files_without_dependency`, `worker_table::check_worker_table_ownership` and `check_missing_summaries`), `transitive_dependencies(start, stages, &index_by_id) -> HashSet<usize>` (`pub(super)`, BFS over `dependencies`, safe on cycles, ignores ids naming no stage, never contains `start` unless a cycle returns to it).
- `loom/src/plan/schema/detect.rs`: `detect_stage_type(&StageDefinition) -> StageType` (explicit `stage_type` first, then the id and name heuristics), exported as `crate::plan::schema::{detect_stage_type, StageType, StageDefinition}`.
- `loom/src/plan/schema/tests/mod.rs`: `make_stage(id, name)`. `loom/src/plan/schema/tests/stage_type_tests.rs` shows how a test parses a plan with `crate::yaml::from_str::<LoomMetadata>`.
- `loom/src/plan/schema/types.rs`: `StageDefinition` is `#[serde(deny_unknown_fields)]`, so the key must exist on the struct for a plan to parse; that is why the field is declared before any worker starts.
- `loom/src/fs/tests_stage_loading_round_trip.rs`: `build_full_stage_definition`, `round_tripped_stage_definition`, `saved_stage_file`; `StageDefinition` has no `PartialEq`, so fields are asserted one by one.
- `loom/src/plan/schema/validation.rs::validate_structural_preflight` calls `check_file_ownership`; it is how the warning reaches `loom plan verify` and `loom init`. You do not edit that file.

## Pinned interface (w3's report test and the contracts rely on it)

```rust
// loom/src/plan/schema/structural_checks/dependency_why.rs
/// One warning per edge from a standard stage to a standard stage that itself has a standard
/// stage among its dependencies, when the dependent stage's dependency_why holds no non-blank
/// reason for it; one warning per dependency_why key that is no dependency of its stage.
pub(super) fn check_dependency_reasons(stages: &[StageDefinition]) -> Vec<String>
```

Called as `warnings.extend(dependency_why::check_dependency_reasons(stages));` in `check_file_ownership`, after `check_missing_summaries`. Until then the function is unused in the non-test build; add no allow attribute.

## What to build

An implementation stage is a stage whose `detect_stage_type` is `StageType::Standard` (use `matches!`). Compute `index_by_id` once.

1. For each implementation stage B in plan order and each id in its `dependencies` in declared order, skipping an id already seen for B: when the id names an implementation stage A and `has_standard_ancestor(A)`, and B's `dependency_why` holds no entry for the id or an entry that is blank after trimming, push the missing-reason warning below. `has_standard_ancestor(A)` is true when `transitive_dependencies(A, ..)` holds the index of any implementation stage. An id naming a stage that is not standard (knowledge, distill, integration-verify) never asks for a reason, and neither does a dependent stage that is not standard.
2. For each stage of any type and each key of its `dependency_why` in map order: when the key is not in the stage's `dependencies`, push the stray-reason warning below.
3. The two warning texts, exactly (`{b}` the dependent stage's id, `{a}` the dependency's id, `{x}` the key):

   ```text
   Stage '{b}': depends on stage '{a}', which itself depends on an implementation stage, so this edge makes the plan deeper than two levels, and dependency_why has no reason for it. State what '{b}' needs from the finished work of '{a}' (behaviour its tests call, or output its text quotes) in dependency_why: {{ {a}: "<one sentence>" }}, or move the shared file or type into the first stage and drop the dependency.
   Stage '{b}': dependency_why names '{x}', which is not a dependency of '{b}'; remove the entry or add the dependency.
   ```

   In the Rust source the first text is a `format!` string, so the braces around the example are doubled as shown. Nothing here touches the disk: it reads ids, stage types, dependencies and the map.
4. Add `dependency_why::check_dependency_reasons(stages)` to `check_file_ownership` and extend its doc comment by "and the reason each deep dependency edge states".
5. Keep each function under 50 lines and each file under 400.

## Tests to write

In `dependency_why_tests.rs` (a local `stage(id, deps, why, stage_type)` helper on `make_stage`):

- `a_second_level_edge_without_a_reason_warns_once`: skeleton, api (depends on skeleton), docs (depends on api), all standard: one warning, naming `docs` and `api`, and none for api on skeleton.
- `a_reason_silences_the_edge`: the same with docs carrying `{api: "the docs build reads the registry the api fills"}`: no warning.
- `a_first_level_edge_needs_no_reason`: skeleton and api only: no warning.
- `a_dependency_behind_a_knowledge_stage_counts_as_second_level`: skeleton (standard), checkpoint (explicit knowledge, depends on skeleton), api (standard, depends on checkpoint), docs (standard, depends on api): docs on api warns; api's own dependency is a knowledge stage, so it is not an edge between two implementation stages and does not warn.
- `a_fan_in_of_two_first_level_stages_needs_no_reason`: alpha and beta (standard, no dependencies), join (standard, depends on both): no warning.
- `a_blank_reason_is_no_reason`: the entry is `"  "`: the missing-reason warning.
- `a_reason_for_a_non_dependency_warns`: a stage whose map names an id outside its `dependencies` (also for a knowledge stage): the stray-reason warning, naming the stage and the key.
- `non_standard_stages_are_never_asked`: an integration-verify stage that depends on a deep standard stage, and a knowledge stage depending on one: no warning.
- `the_warning_names_the_edge_and_both_remedies`: the missing-reason text holds `'docs'`, `'api'`, `dependency_why`, `state what 'docs' needs from the finished work of 'api'`, `output its text quotes` and `move the shared file or type into the first stage` (compare lowercase).
- `a_stage_definition_reads_dependency_why`: a plan parsed with `crate::yaml::from_str::<LoomMetadata>` whose stage carries `dependency_why: { api: "the docs build reads the registry the api fills" }` holds that entry; the same plan with an unknown key beside it still fails to parse.
- `a_stage_without_the_key_serialises_without_it`: a round trip through `crate::yaml` of a default stage does not contain `dependency_why`.

In `tests_stage_loading_round_trip.rs`: `dependency_why_stays_in_the_plan_and_not_in_the_stage_record`: a definition with one entry, through `Stage::from_definition`, `serialize_stage_to_markdown` and `extract_stage_definition`, comes back with an empty `dependency_why` (the key is plan metadata, decision D4); every other assertion of the file stays as it is.

## Check before reporting

```text
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --check --edition 2021 loom/src/plan/schema/structural_checks/dependency_why.rs loom/src/plan/schema/structural_checks/dependency_why_tests.rs loom/src/plan/schema/structural_checks.rs loom/src/fs/tests_stage_loading_round_trip.rs
```

The orchestrator runs the tests after you return: `cargo test --manifest-path loom/Cargo.toml --lib plan::schema::structural_checks::dependency_why` and `--lib fs::tests_stage_loading_round_trip`. Do not run git. The frozen contract target `loom/tests/plan_shape_contracts.rs` does not compile until w3 has returned: do not run it and do not edit it.

## Traps

- `transitive_dependencies` returns the dependencies of `start` only; a standard stage that depends on a knowledge stage that depends on a standard stage has a standard ancestor.
- The edge needs a reason when its dependency has a standard ancestor; the dependent's own level never decides: the first edge of a chain never asks, the second always does.
- The check reads `detect_stage_type`; an explicit `stage_type` wins over the id and name, as in D1.
- Do not add the warning to `validation.rs` (w1 owns it) or print anything: the shape block shows the reason, and w3 writes the printer.
- Nothing here may depend on Rust, Cargo or this repository's layout: it reads ids, stage types, dependencies and the map.

## Report

Files changed; the exact two warning texts as formatted; the compile output tail; anything unresolved. Record mistakes with `loom memory note`.
