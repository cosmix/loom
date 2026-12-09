# Unpassable Reachable Entries

> reachable entry the graph cannot satisfy: recovery, plan check, dispute route

## A `reachable` Entry the Graph Cannot Satisfy Parks the Stage

A stage whose plan carries a `reachable` entry the source graph cannot connect passes every acceptance criterion, commits, reviews clean and then fails `loom stage complete` on that entry at every attempt. The usual entry is `from: main` for a symbol of a library crate; [source-graph-known-gaps](source-graph-known-gaps.md#reachable-checks-from-main-cannot-pass-through-the-loom-library-crate) lists the edges the resolver does not bind. `blockages.md` at the repository root records the stops.

The stage agent has one move, `loom stage block`, and the stage then waits for a person:

- `loom stage dispute-criteria --field` accepts `acceptance`, `wiring`, `wiring-tests`, `artifacts` and `impact-tests` (`loom/src/cli/types_stage_disputes.rs:19-30`). It has no `reachable` value.
- The block guard lets the block through, because a reachable gap leaves no indexed outcome in the completion checkpoint (`loom/src/stage_service/control_block.rs:24-36`, `loom/src/host_verify/child_complete.rs:352-376`).
- `loom stage amend` is refused inside a stage session (`loom/src/commands/stage/amend.rs:67-77`).

Operator recovery, run from the main checkout:

```bash
(cd .worktrees/<stage-id> && loom map --impact <symbol>)    # the callers the graph binds
loom stage amend <stage-id> --field reachable --op replace --index <n> \
  --value '{symbol: <symbol>, from: <bound caller>, description: "<what it proves>"}' --reason "<why>"
loom stage retry <stage-id> --context "<what changed; rerun loom stage complete>"
```

The lookup runs in a subshell on purpose: see [parallel-worktree-shared-state](../mistakes/parallel-worktree-shared-state.md), "An Operator Session That Changed Directory Into a Stage Worktree Was Treated as the Stage Agent". The amended origin is a bare name matched exactly (`loom/src/verify/goal_backward/reachable.rs:78-89`), so a common name such as `check` passes when any function of that name reaches the symbol. Integration-verify re-runs the amended entry on the merged tree.

`loom status` names none of this. For a blocked stage it prints amend commands for `--field acceptance` only and lists only the acceptance criteria with their indexes (`loom/src/status/blocked_guidance.rs:105-153`).

## Fix 1: Keep Such Entries Out of Plans (Unimplemented)

Nothing checks a `reachable` origin before the stage runs, and the author guidance shows the failing origin as its example.

- `from: main` is the example in `skills/loom-plan-writer/references/v2-contracts.md:84-96` and `:162-164`, in `skills/loom-wiring-test/SKILL.md:60` and `:130-133`, and in `README.md:1173-1176`. `v2-contracts.md:94` tells the author to run `loom map --impact <unit>` on an existing unit wired the same way and confirm the walk reaches `from`. Nothing enforces that sentence.
- Plan validation checks shape only: `push_reachable_problems` (`loom/src/plan/schema/validation/v2_fields.rs:240-255`) requires a non-blank `symbol`, `from` and `description` and a `min_confidence` within 0.0..=1.0. No plan-time code reads the source graph.

Three independent changes, most valuable first.

### 1. A plan-time origin check

In `loom plan verify` and `loom init`, for each `reachable` entry of a stage that declares `files` (`StageDefinition.files`, `loom/src/plan/schema/types.rs:192`):

1. Build the checkout's graph once per run (`loom/src/context/worktree_graph.rs::build_for_worktree`).
2. Resolve `from` with the checker's own rule, `exact_matches` (`loom/src/verify/goal_backward/reachable.rs:78-89`), widened to `pub(crate)`. No match means no finding: a stage of the plan may create the origin.
3. Walk forward from every match over `REACHABLE_KINDS` (`reachable.rs:19-26`) at the entry's `min_confidence`. `impact_with` (`loom/src/context/resolve/impact.rs:300`) walks backward only, so this is a new forward walk over `ResolvedGraph::edges()` (`loom/src/context/graph_store/layer_types.rs:152-156`).
4. Collect the write set: the existing files matched by the `files` globs of the stage and of every stage it depends on, transitively.
5. When the walk, the origins' own files included, touches no file of the write set, report that nothing the stage writes is reachable from `<from>` in the current graph, so `<symbol>` cannot become reachable from it, and tell the author to name a caller that `loom map --impact <existing sibling>` lists.

The condition is necessary for the entry to pass: the first edge a stage adds on the path to `symbol` starts in a file the stage writes, and everything before that edge is reachable from `from` already. One case escapes it: an edit that makes an existing unresolved edge resolve, such as a namesake count dropping to `MAX_CANDIDATES`. Recommended severity for that reason: an error under `--strict`, a warning otherwise, and never a failure of `loom init`.

Tests: a fixture whose binary imports its library by package name reports the finding for `from: main`; the same plan with `from` set to a library function that reaches a file in `files` reports nothing; an origin absent from the graph reports nothing; a stage whose dependency owns the connecting file reports nothing.

### 2. Resolve a Rust path that starts with a package name

`unanchored` (`loom/src/context/resolve/paths/rust.rs:94-104`) reads a first segment as a module under the citing file's crate root or module directory, and Cargo package names are not indexed (`rust.rs:15-16`). `loom::cli::dispatch` cited from `loom/src/main.rs` therefore matches nothing and the import is external. The same holds for `src/bin/*.rs`, and for `tests/`, `benches/` and `examples/`, where `own_crate_root` returns `None` (`rust.rs:106-116`).

The change: index each Cargo manifest's `[package] name` and `[lib] name` (with `-` read as `_`) against that package's library root in `PathIndex` (`loom/src/context/resolve/paths/mod.rs`). In `unanchored`, when the first segment equals an indexed name, resolve the rest the way `anchored` resolves `crate::` (`rust.rs:75-88`), against that package's root. The citing file's own package is the nearest ancestor directory holding a manifest; a workspace member's name resolves the same way. The existing guarantee stays: `use serde::de::*` and a `use log::info;` that names no workspace package remain external (`rust.rs:11-13`). Update the header comment at `rust.rs:15-16`.

Tests: a fixture with `src/lib.rs` and `src/main.rs` (`use pkg::run; fn main() { run() }`) yields a resolved call edge from `main` to `run`; an integration test under `tests/` importing `pkg::run` yields one too; a workspace where one crate holds a module file named log and another writes `use log::info;` yields none. On loom's own tree `loom map --impact dispatch` then lists `loom/src/main.rs#function:main`.

This does not make every `from: main` entry pass. Below `dispatch` the gaps listed in source-graph-known-gaps remain: module-qualified calls, `super::` chains and handlers stored as function pointers (the guard table in `loom/src/hooks/guard/tools/mod.rs` is one). The other language families under `loom/src/context/resolve/paths/` have not been checked for the same own-package case.

### 3. Correct the examples

Replace `from: main` in the four places above with an origin inside the library, and add the rule to `skills/loom-plan-writer/references/v2-contracts.md` in language-neutral terms: choose the highest caller that `loom map --impact <existing sibling>` lists; an entry point that imports its own library by package name, a handler stored in a table as a function pointer and a call through a trait object are dead ends, and the walk stops below them. Edit the repository copies under `skills/`.

## Fix 2: A Dispute Route for `reachable` (Unimplemented, Designed)

The amendment side exists. `AmendmentField::Reachable` (`loom/src/plan/amendment.rs:62-76`) is handled by `current_field_len`, `parse_amendment_value` and `apply_patch_to_stage_def` (`loom/src/plan/amendment_fields.rs:17-21`, `:62-64`, `:99`), and `loom stage amend --field reachable` uses it. The dispute side stops at its first step: a reachable gap has no address.

`doc/plans/PLAN-autonomous-recovery.md` designs the route (group G1, stage `check-routes`, Decisions 1, 2 and 6; briefs under `doc/plans/briefs/autonomous-recovery/`). Its opening notice requires re-grounding against the merged tree before it runs, so implement through that plan. The design: every goal-backward gap carries `[<list> <n>]`; `CriterionField` gains `reachable`; a graph that cannot be built yields one `[reachable n] could not be evaluated` gap per entry; integration-verify files against a completed stage's list with `--owner <stage>`; an accepted reachable dispute amends `reachable` only and deletes an entry only when the verdict cites a test that executes the path.

The seams, for the re-grounding:

- **Gap address.** `reachable_gaps` (`loom/src/verify/goal_backward/mod.rs:168-179`) is not wrapped in `indexed_gaps` (`:154-164`), and `verify_reachable` (`loom/src/verify/goal_backward/reachable.rs:33-39`) drops the entry index in its `filter_map`. `goal_gap_ids` (`loom/src/verify/goal_backward/gap_labels.rs:20-37`) accepts only the `artifact`, `wiring` and `wiring_tests` labels, so `record_goal_gaps` (`loom/src/host_verify/child_complete.rs:358-376`) records nothing for a reachable failure.
- **Enums.** `DisputeField` and `to_field` (`loom/src/cli/types_stage_disputes.rs:19-42`, help text `:53-58`); `CriterionField` with `as_str`, `gap_label` and `amendment_field` (`loom/src/models/dispute_criterion.rs:12-53`).
- **Every exhaustive match on `CriterionField`.** Index validation at filing (`loom/src/stage_service/dispute.rs:186-190`); prompt dispatch (`loom/src/orchestrator/adjudication/prompt.rs:160-173`); `loom/src/orchestrator/adjudication/apply.rs:337-340`; `admits` and `admitted_fields` (`loom/src/orchestrator/adjudication/plan_patch.rs:53-67`); the per-kind budget (`loom/src/models/stage/dispute_budgets.rs:126-164`); `loom/src/commands/stage/dispute_transport.rs:263`; `loom/src/daemon/protocol_debug.rs:135`; the verdict validators (`verdict.rs`, `verdict_indices.rs`).
- **Adjudicator prompt.** A builder for a reachable entry beside `loom/src/orchestrator/adjudication/prompt/criterion_entry.rs` and `criterion_artifacts.rs`, carrying the entry, the gap text and the callers `loom map --impact <symbol>` lists.
- **Block guard.** `DisputableFailures` (`loom/src/stage_service/control_block.rs:62-80`) with `failed_gaps` and `gap_routes` (`loom/src/stage_service/control_block_gaps.rs:34-49`, `:77-92`): once the gap has an address, an agent's block on a failed reachable entry is refused with the dispute command.
- **Agent text.** `loom/src/verify/completion/guidance.rs:7-45` names criterion, wiring, wiring-tests and artifacts only; the signal's goal-backward section lists reachable entries without an index (`loom/src/orchestrator/signals/format/sections/goal_backward_section.rs:130-148`); `README.md:765`; `CLAUDE.md.template`.

Not in that plan: the operator text in `loom/src/status/blocked_guidance.rs:105-153`. For a blocked stage it should list every amendable array that has entries (`reachable`, `wiring`, `wiring_tests`, `artifacts`) with indexes and print the amend command with the matching `--field`.
