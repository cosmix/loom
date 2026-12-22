Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# w3-spawn-precompute (stage `regenerated-merge`, plan 3)

Lane: opus, effort medium; minutes 35. Builds decisions D9, D10, D13, D14, D16, D17 and the refusal of D7 (from the design of this stage; common.md R2, R4, R5 state the rules). Wave 1, parallel with w1 and w2. Read `doc/plans/briefs/compiled-plans/regenerated-merge/foundation.md` first: the main agent has already written the empty-bodied declarations this brief fills.

## Files you own

- `loom/src/orchestrator/core/merge_handler/regenerate_precompute.rs` (new in the foundation step with `unimplemented!("replaced by w3-spawn-precompute")` bodies; fill it; add `#[cfg(test)] #[path = "regenerate_precompute/tests.rs"] mod tests;` at its end)
- `loom/src/orchestrator/core/merge_handler/regenerate_precompute/tests.rs` (new)
- `loom/src/orchestrator/core/merge_handler/resolver_spawn.rs` (the spawn loop call, the deferral, and the `clean_merge_settled` change handed over by w1; see Steps)
- `loom/src/orchestrator/core/merge_handler/resolver_blocks.rs` (new: step 0)
- `loom/src/orchestrator/core/merge_handler.rs` (the foundation added `mod regenerate_precompute;`; you add `mod resolver_blocks;` and edit nothing else)

Read only: `loom/src/git/merge/{mod.rs,regenerate.rs,resolve.rs,regenerated_store.rs}` (w1 and w2 own them; you call their pinned surface), `loom/src/orchestrator/busy.rs`, `loom/src/orchestrator/provision.rs`, `loom/src/orchestrator/core/provision_gate.rs`, `loom/src/orchestrator/signals/merge_launch.rs`, `loom/src/verify/criteria/{executor.rs,confine.rs,confine_spec.rs,confine_levels.rs,config.rs}`, `loom/src/verify/impact_tests/base/prepare.rs`, `loom/src/stage_cache/mod.rs`, `loom/src/orchestrator/core/merge_handler/{spawn_loop_tests.rs,spawn_test_fixtures.rs}`.

## Code map (read at 3d7d3271f)

| file | symbol | today |
|---|---|---|
| `resolver_spawn.rs` | `Orchestrator::spawn_resolver_if_due(&mut self, stage: &Stage) -> bool` | after the gate, stale-session, signal, missing-branch and missing-worktree guards (a chain of `||` ending `return false`) it calls `self.clean_merge_settled(stage_id, &branch, &target_branch)` and returns false when that settles the stage; then reserves an attempt and spawns |
| `resolver_spawn.rs` | `Orchestrator::clean_merge_settled(&mut self, stage_id, branch, target) -> bool` | calls `merge_tree_resolving_index(&self.config.repo_root, "refs/heads/{target}", "refs/heads/{branch}")`; `Clean` falls through to the landing, `Conflict` returns false, `Err` warns and returns false. The two-line `use crate::git::merge::{merge_tree, merge_tree_resolving_index, TreeMerge}` import serves it and `resolver_conflicting_files` (which stays on `merge_tree`) |
| `resolver_spawn.rs` | `spawn_merge_resolution_session` | takes `lock_for_daemon` (stage admission) then `with_merge_resolver_lock(&work_dir, &stage.id, || ...)` |
| `signals/merge_launch.rs` | `pub(crate) fn with_merge_resolver_lock<T>(work_dir, stage_id, f: impl FnOnce() -> Result<T>) -> Result<T>`; re-exported from `orchestrator::signals` | takes `<work_dir>/merge-resolver-locks/<stage>.lock` with flock; the lock a resolver spawn holds |
| `busy.rs` | `pub fn while_busy<T>(work_dir, phase: Phase, op: BusyOp, stage_id, f: impl FnOnce() -> T) -> T`; `enum BusyOp`; `GLOBAL_BUSY_CEILING_SECS = 1_800` | writes the busy tick, re-stamps it from a helper thread every 10 s. Wraps must not nest and `f` must not write the tick. `BusyOp::Regeneration` (1,200 s ceiling) is built by stage compiled-skeleton (its brief `compiled-skeleton/w4-registrations.md`); the foundation checked its merged name |
| `core/provision_gate.rs` | `provision_with` | the model of the wrap: `busy::while_busy(work_dir, Phase::Spawning, BusyOp::Provisioning, stage_id, || run(...))`, `use crate::orchestrator::tick::Phase` |
| `orchestrator/provision.rs` | `pub fn run_provision_in_stage(entries: &[ProvisionEntry], worktree: &Path, cache: Option<&StageCache>) -> Result<(), String>`; `pub fn read_provision_snapshot(work_dir) -> Result<Vec<ProvisionEntry>>` | runs each entry confined with network and `PROVISION_TIMEOUT` (600 s); the `Err` text is the block reason |
| `verify/impact_tests/base/prepare.rs` | `provision_base`, `base_cache(root, stage_id)` | the model of the cache: `StageCache::resolve(root, stage_id, scratch, Some(&scratch.join("cache")))` where `scratch = root.parent()`, the directory `BaseCheckout::create_in` made. Its header says why: the stage's own cache is writable by the stage's code and is never read. Here `scratch` is the directory w2's `Checkout::create` made, with the checkout at `<scratch>/checkout` |
| `verify/criteria/confine_spec.rs` | `CommandSpec::shell(command: impl Into<String>) -> CommandSpec` (variants `Shell(String)`, `Program { program, args }`) | a shell command is `CommandSpec::shell("...")`; it runs through `sh -c`. Re-exported as `crate::verify::criteria::CommandSpec` |
| `verify/criteria/executor.rs` | `pub(crate) fn run_spec_in_stage_network(spec: &CommandSpec, tree: Option<&Path>, working_dir: Option<&Path>, timeout: Duration, confinement: CommandConfinement, network: NetworkAccess, cache: Option<&StageCache>) -> Result<CriterionResult>` | the confined runner: `tree` is the one writable tree, `working_dir` the start directory (inside `tree`). Re-exported `crate::verify::criteria::run_spec_in_stage_network`; `NetworkAccess` is `crate::verify::criteria::NetworkAccess` (variants `Denied`, `Loopback`, `Provision`; the commands run with `Denied`) |
| `verify/criteria/executor.rs` | `CriterionResult { success, stdout, stderr, exit_code: Option<i32>, timed_out, .. }` | the run result; at the timeout the whole process group is stopped |
| `verify/criteria/confine_levels.rs` | `resolve_confinement(stage_override: Option<CommandConfinement>, plan_default: Option<CommandConfinement>) -> CommandConfinement`; `plan_confinement(work_dir) -> Option<CommandConfinement>` | the stage's effective level is `resolve_confinement(stage.sandbox.command_confinement, plan_confinement(work_dir))` (`Stage.sandbox` in `models/stage/sandbox_config.rs`) |
| `verify/criteria/config.rs` | `DEFAULT_COMMAND_TIMEOUT: Duration = 300 s` | no stage field overrides it at 3d7d3271f; use it |
| `git/merge/lock.rs` | `MergeLock::try_acquire_in(work_dir) -> Result<Option<MergeLock>>` (`pub(crate)`) | non-blocking; `None` while held |
| `git/merge/tree.rs` | `pub(crate) fn rev_parse(repo: &Path, rev: &str) -> Result<String>` | the commit id of a revision; check whether `git::merge` re-exports it, else use `crate::git::run_git_checked` |
| `utils.rs`, `models/dispute.rs` | `truncate_for_display(&str, usize) -> String`; `pub(crate) fn strip_control(s, kept: &[char]) -> String` | for every reason built from command output (common.md rule 12) |
| `orchestrator/core/merge_handler/spawn_loop_tests.rs`, `spawn_test_fixtures.rs` | `orchestrator_with_conflict(repo, stage_id)`, `repo_with_conflicting_stage_branches`, `use_real_worktree`, `update_stage` | the fixtures of the spawn loop tests |

Read this map again at the stage base before the first edit, anchor by symbol or sentinel phrase and never by line number, and report a name that moved.

## Pinned signatures

Copy from design section 3 (stage `regenerated-merge`); consumed from w2: `regenerate_conflict`, `RegenerationInputs`, `Regeneration`, `RegenerationRunner`, `EARLIER_ATTEMPT_FAILED`, from `crate::git::merge` (foundation.md section 2). Consumed from compiled-skeleton: `crate::plan::regenerated::read_snapshot(work_dir: &Path) -> anyhow::Result<Vec<RegeneratedPath>>` (condition: foundation.md states the assumption; use the merged name).

```rust
// regenerate_precompute.rs
pub(super) struct ConfinedRunner<'a> {
    pub(super) scratch: &'a std::path::Path,
    pub(super) confinement: crate::models::stage::CommandConfinement,
    pub(super) timeout: std::time::Duration,
    /// Where the busy line of each command goes, and the stage it names.
    pub(super) work_dir: &'a std::path::Path,
    pub(super) stage_id: &'a str,
}
impl crate::git::merge::RegenerationRunner for ConfinedRunner<'_> { /* provision, run */ }

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Precompute { Skipped, Stored { target_tip: String }, Failed }

impl Orchestrator {
    pub(super) fn precompute_regeneration(&mut self, stage_id: &str, branch: &str, target: &str) -> Precompute;
}
```

`branch` and `target` are branch names as in `clean_merge_settled` (no `refs/heads/` prefix).

## Steps

0. Make room in `resolver_spawn.rs` (393 lines at d1f0d20c6) before any other edit: move `signalled_resolver_blocks_spawn`, `missing_branch_blocks_spawn` and `missing_worktree_blocks_spawn` (64 lines with their docs), bodies unchanged, into `resolver_blocks.rs` as an `impl Orchestrator` block of `pub(super)` functions, with the imports only they use. Their caller `spawn_resolver_if_due` stays. The file is then near 330 lines and ends near 345. Run the `resolver_spawn` tests once after the move.
   Steps 1 and 2 wrap each confined command in its own busy line: a private `fn busy<T>(&self, f: impl FnOnce() -> T) -> T` that calls `busy::while_busy(self.work_dir, Phase::Spawning, BusyOp::Regeneration, self.stage_id, f)`. One command is bounded by 600 s, inside the operation's 1,200 s ceiling; one wrap around a whole attempt would pass the 1,800 s global ceiling with several healthy entries, and the status would then report a stalled loop and advise a restart (`provision_with` in `core/provision_gate.rs` wraps each entry for the same reason). The git calls between two commands are short and need no line.
1. `ConfinedRunner::provision(entry, root)`: build the cache as `prepare.rs::base_cache` does, with stage id `"regeneration"`: `StageCache::resolve(root, "regeneration", self.scratch, Some(&root.parent().unwrap_or(self.scratch).join("cache")))`, `Err` mapped to its text. Then `crate::orchestrator::provision::run_provision_in_stage(std::slice::from_ref(entry), root, Some(&cache))` (network allowed, 600 s: D9). Read at the base whether `resolve` creates the directory.
2. `ConfinedRunner::run(command, tree, working_dir)`: first `if self.confinement == CommandConfinement::Inherit { return Err(crate::git::merge::REFUSED_UNCONFINED.to_string()) }` (defence for D7; w2's `regenerate_conflict` refuses before any call). Build the cache as in step 1 from `tree`. Call `run_spec_in_stage_network(&CommandSpec::shell(command), Some(tree), Some(working_dir), self.timeout, self.confinement, NetworkAccess::Denied, Some(&cache))`. Map: `Err(e)` to its `{e:#}` text; `timed_out` to `"command timed out after {secs} s: {command}"`; `!success` to `"command exited with {code}: {command}"` followed by the last 5 lines of stderr; every part from plan or command text through `strip_control(text, &[])` and `truncate_for_display(text, 300)`. `working_dir` is already inside the checkout (w2 checks); do not build a `cd` into the command. Neither call takes a check slot (`verify/criteria/slots.rs`: a thread outside a host job gets none), and that is intended (common.md R2): enter no job pool here, and add no wait.
3. `Orchestrator::precompute_regeneration` calls a private seam `fn precompute_with(&mut self, stage_id, branch, target, runner: &dyn RegenerationRunner, confinement: CommandConfinement) -> Precompute`, and have `precompute_regeneration` resolve the confinement, build `ConfinedRunner { scratch: &scratch, confinement, timeout: DEFAULT_COMMAND_TIMEOUT, work_dir: &work_dir, stage_id }` and call it. Tests call `precompute_with` with their own runner.
4. `precompute_with`, in order:
   - `read_snapshot(&work_dir)`; empty, or an `Err` (log one `tracing::warn!`): return `Skipped`. Nothing below runs for a plan with no regenerated paths: no lock, no busy line.
   - `read_provision_snapshot` the same way (an `Err` is `Skipped` plus the warn).
   - `target_tip` = commit id of `refs/heads/{target}` before anything runs (`Err`: `Skipped`).
   - `scratch` = `<work_dir>/regeneration-scratch` (`create_dir_all`; `Err`: warn, `Skipped`). Pass it as `RegenerationInputs.scratch_parent`.
   - Call `with_merge_resolver_lock(&work_dir, stage_id, || Ok(regenerate_conflict(&inputs, runner)))` (D13, D14). The busy lines are the runner's (steps 1 and 2), so no wrap stands here. Clone `work_dir` and `repo_root` out of `self.config` first so the closure borrows nothing of `self`. Never take `MergeLock`.
   - Map: `Err` from the lock: warn, `Skipped`. `NotApplicable` to `Skipped`; `Stored { .. }` to `Stored { target_tip }`; `Failed { reason }` to `Failed`, logging one `tracing::info!(stage_id, reason)` unless `reason == EARLIER_ATTEMPT_FAILED`, then `tracing::debug!` (D16).
5. `resolver_spawn.rs`, `spawn_resolver_if_due`: call `let precomputed = self.precompute_regeneration(stage_id, &branch, &target_branch);` immediately before `self.clean_merge_settled(...)`. After the `clean_merge_settled` branch returns false, add: when `precomputed` is `Stored { target_tip }` and the current commit id of `refs/heads/{target_branch}` differs from `target_tip`, `return false` (the resolver waits one tick; the key now misses and the next tick regenerates: D16, D17). Put that comparison in a function of the new module, `pub(super) fn target_moved(&Precompute, current_tip: &str) -> bool`, and call it from the loop; a read error of the current tip counts as not moved.
6. `clean_merge_settled`: w1 hands over the change; replace `merge_tree_resolving_index(` by `resolve_conflicts(&self.config.repo_root, &self.config.work_dir, &format!("refs/heads/{target}"), &format!("refs/heads/{branch}"))`, imported from `crate::git::merge`. Keep `merge_tree_resolving_index` out of the file's imports once nothing uses it; `merge_tree` and `TreeMerge` stay. If w1's report states a different call shape, follow w1's report.
7. Keep `regenerate_precompute.rs` and `resolver_spawn.rs` under 400 lines and every function under 50 (`spawn_resolver_if_due` holds about 37 lines before your edit and gains about eight).

## Tests (`regenerate_precompute/tests.rs`)

Fixture helper: a repo from `spawn_test_fixtures` whose stage branch and `main` conflict only in `gen/out.txt`; `crate::plan::regenerated::write_snapshot(work_dir, &[RegeneratedPath { paths: ["gen/**"], command: "cat a.txt b.txt > gen/out.txt", working_dir: "." }])`. A second fixture with a JSON entry (`cat api/*.json > client/gen.json`, `paths: ["client/gen.json"]`) covers a non-Rust project: both fixtures run the same tests where the test reads the snapshot.

- `the_precompute_holds_no_merge_lock`: a recording runner whose `run` calls `MergeLock::try_acquire_in(work_dir)` and records `Some`; the precompute result is not `Failed`; the recorded value is true. Rejects: regenerating under `MergeLock`.
- `a_moved_target_defers_the_resolver_one_tick`: a runner whose `run` commits to `main` and then writes the output; `precompute_with` returns `Stored { target_tip }` with the old tip; `target_moved(&result, <new tip>)` is true and `target_moved(&result, <old tip>)` false; `Skipped` and `Failed` never move. Rejects: deferring on any `Stored`.
- `a_timed_out_command_leaves_the_conflict`: `ConfinedRunner { timeout: 1 s, confinement: Confined, .. }` runs `sleep 5` in a temp directory: `Err` containing `timed out`, and under 4 s. Its work directory is a `TempDir`. First line: `if skip_unless(confined_commands_runnable(), "a_timed_out_command_leaves_the_conflict", "it runs bubblewrap") { return; }`, both from `crate::process::sandbox_probe`, as `verify/criteria/executor_lifecycle_tests.rs` does: inside a confined host job the launcher exists and still cannot nest, so a check of `host_launcher()` is not enough.
- `an_unconfined_stage_is_refused_without_running`: stage `sandbox.command_confinement = Some(Inherit)` (saved through `update_stage`), a counting runner: `precompute_regeneration` returns `Failed`, the runner's count is 0, and `ConfinedRunner { confinement: Inherit, .. }.run(..)` returns `Err(REFUSED_UNCONFINED)`. Rejects: running unconfined.
- `the_spawn_loop_lands_a_regenerated_conflict_without_a_resolver`: the fixture helper's repo with `orchestrator_with_conflict`, `use_real_worktree` and `completed_commit` set to the branch head through `update_stage`, as `an_index_only_conflict_is_landed_without_a_resolver` in `spawn_loop_tests.rs` sets them. `precompute_with` with a plain runner (`sh -c` in the working directory) returns `Stored`; then `spawn_resolver_if_due(&stage)` returns false, the stage is `Completed` and `merged`, no attempts file exists, `active_sessions` is empty, and `git show main:gen/out.txt` is the command's output over both sides' inputs. The second call finds the stored entry, so it runs no confined command. Rejects: a settle check whose key misses (one computed from ref names), or a spawn loop that ignores the stored tree.
- `a_plan_without_regenerated_paths_is_skipped_untouched`: no snapshot entries: `Skipped`, no `regeneration-scratch` directory created, no busy line in the tick file. Rejects: taking the lock for every plan.

Existing tests `an_index_only_conflict_is_landed_without_a_resolver` and `a_conflict_that_became_clean_is_landed_without_a_resolver` in `spawn_loop_tests.rs` must pass unchanged.

## Checks to run

```bash
cargo check --manifest-path loom/Cargo.toml --lib --profile test
cargo fmt --manifest-path loom/Cargo.toml -- --check loom/src/orchestrator/core/merge_handler/regenerate_precompute.rs loom/src/orchestrator/core/merge_handler/resolver_spawn.rs loom/src/orchestrator/core/merge_handler/resolver_blocks.rs
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::merge_handler::regenerate_precompute
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::merge_handler::resolver_spawn
```

Both test commands need w1's and w2's bodies; while those are still `unimplemented!`, finish your edits, run the tests that call neither, and name in the report the ones the main agent must run once w1 and w2 have returned.

## Traps

- Wraps of `while_busy` must not nest and the closure must not write the tick (busy.rs doc). `ConfinedRunner` holds the only wraps, one per command, inside the resolver lock.
- `MergeLock` waits of 10 s in relayed commits (`inbox_drain/commit.rs`): a command under it breaks commits. Never take it here.
- The stage's cache is writable by stage code; never pass it (`prepare.rs` header).
- `loom stop` does not kill provision (`provision_gate.rs`): the commands' own timeouts are the hard bound.
- `resolver_conflicting_files` stays on `merge_tree`.
- Only the lines of `resolver_spawn.rs` named above change there, after the move of step 0; new logic goes in `regenerate_precompute.rs`.

## Report back

Files changed; any name that moved from the code map (`BusyOp::Regeneration`, `read_snapshot`, the `Checkout` layout of the scratch directory); whether `StageCache::resolve` creates its directory; whether w1's `clean_merge_settled` change was applied as handed over; the unverified kill of a confined child on daemon crash (D18) for plan 5; anything unresolved.
