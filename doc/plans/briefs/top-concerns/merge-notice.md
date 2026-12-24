# merge-notice: tell the operator once when a merge stays held

Read `common.md` beside this file first. `merge-guidance` has finished: `MergeBlock::needs_operator()` exists.

**Defect.** A merge held by uncommitted edits waited 8h45m with no notification. `blocked_retry.rs` skips the retry while the inputs are unchanged and never escalates.

**Owns:** `loom/src/orchestrator/core/merge_handler/held_notice.rs` (new), `loom/src/orchestrator/core/merge_handler.rs`, `loom/src/orchestrator/core/merge_handler/blocked_retry.rs`, `loom/src/orchestrator/core/orchestrator.rs`.

**Changes**

1. New `held_notice.rs`, declared in `merge_handler.rs`, which re-exports `HeldMerge` for `orchestrator.rs`:
   - `const HELD_MERGE_NOTICE_AFTER: Duration = Duration::from_secs(10 * 60);`
   - `pub(in crate::orchestrator::core) struct HeldMerge { kind: std::mem::Discriminant<MergeBlock>, since: Instant, told: bool }`
   - `impl Orchestrator { pub(super) fn notice_held_merge(&mut self, stage_id: &str, now: Instant) -> bool }`
   - It reloads the stage. Not `MergeBlocked`, no typed block, or a block that does not need the operator: remove the entry, return `false`. A read error leaves the entry alone. A different kind of block starts a new entry. Past the threshold and not told: set `told`, call `clear_status_line()`, print one `eprintln!` naming the stage and the block's sentence, call `crate::orchestrator::notify::send_desktop_notification(title, body)`, return `true`.
   - Key on the discriminant, so a changing path list neither restarts the clock nor notifies again.
2. `merge_handler.rs`: call it right after `self.retry_blocked_merge(&stage)`, with `Instant::now()`. Never inside `retry_blocked_merge_at`, which returns early for a held target, a quarantine, the refusal interval and the memo: the cases that need the notice.
3. `orchestrator.rs` (390 lines, so add only the field and its initialiser): `held_merges: HashMap<String, HeldMerge>` beside `refused_merge_attempts`.
4. `prune_retry_memos` in `blocked_retry.rs` also chains `held_merges.keys()` and removes from it, so a stage that leaves and re-enters a block is announced again.

A daemon restart restarts the clock; that is accepted. Do not call `announce_needs_human_review`: its text and command are about reviews. The body passes through `notify.rs`, which escapes it.

**Tests**, in an inline `#[cfg(test)] mod held_notice_tests` of `blocked_retry.rs`, the only place that can reach `super::tests::blocked_stage`: an overlap block returns `false` at t0, `true` at t0 plus ten minutes, `false` after; a target-moved block never returns `true`; a stage that left the block and came back is announced again.

**Done:** `cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::merge_handler::` passes.
