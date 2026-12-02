# file-shape / T5b: usage, subagent, hook and handoff commands

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md`, then `doc/plans/briefs/code-quality-remediation/file-shape/shape.md`. Paths are relative to `loom/`. No git, no `.loom/`; run no test that needs a git fixture, tmux, network or a confined child.

## Goal

This territory holds no ledger row. Its work is two single-caller fragments merged away (`subagents/render_forward.rs` into `render.rs`; `usage/forward_join_native.rs` into a new receipts file that also takes the receipt-reading functions of `forward_join.rs`, because folding it into the parent alone would pass 400 lines), one parameter struct (`Observed`) and one stale `clippy::too_many_arguments` allow removed.

## Files owned

`src/commands/hook/**`, `src/commands/usage/**`, `src/commands/subagents/**`, `src/commands/handoff/**`. Create `src/commands/usage/forward_join_receipts.rs`. Delete `src/commands/usage/forward_join_native.rs` and `src/commands/subagents/render_forward.rs`. You edit no file outside these paths. T5a owns `src/commands/stage/**`; do not edit it.

## Start from

```bash
fd -e rs 'forward_join_native|render_forward' src/commands
rg -n 'clippy::too_many_arguments' src/commands/hook src/commands/handoff src/commands/usage src/commands/subagents
rg -n 'forward_join_native|forward::append_missing_summaries|observation\(' src/commands -g '*.rs'
```

## Steps

1. `usage/forward_join_native.rs` plus `usage/forward_join.rs` (392 lines; the plain merge gives about 414, over the cap): create `forward_join_receipts.rs` (`//!` comment: reading forward and native receipt records from disk) holding `native_threads` (from the fragment, `pub(super)`), `load_root` (`pub(super)`), `receipt_subagent_entries`, `receipt_files` and `MAX_STAGE_RECEIPT_FILES`, declared in `forward_join.rs` as `#[path = "forward_join_receipts.rs"] mod receipts;`. `ForwardJoin::load` calls `receipts::load_root(root, &mut load_diagnostics)` and `receipts::native_threads(root, &mut result.load_diagnostics)`. The new file reaches `ReceiptThread` through `super::ReceiptThread` and `ProviderDiagnostics` through `super::ProviderDiagnostics`. Delete `forward_join_native.rs` and its `#[path] mod` lines in `forward_join.rs`. The test file `forward_join_native_tests.rs` keeps its declaration (`mod native_tests`). The tests of `forward_join_tests.rs` use `fs::`, `receipts_path` and `HashSet` through `use super::*;`: when an import is left unused in `forward_join.rs`, delete it there and add the name to the test file's own `use` lines instead.
2. `subagents/render_forward.rs` (25 lines, one function `append_missing_summaries`) into `render.rs` (305 lines) per shape.md job (b): append the function as a private function after `render.rs`'s own items and before the `#[cfg(test)]` lines, copy the `ledger` import of `render_forward.rs` as it reads when you start (the ledger lives at `crate::provider_data::ledger`, so it is a `crate::provider_data` path, not `super::ledger`) into `render.rs`'s import block, merged into an existing `use crate::provider_data::{..}` line of `render.rs` when one exists (`classify`, `forward_jobs`, `SubagentSummary` and `Path` are already imported; the `super::super::` paths of the fragment, such as `forward_jobs`, become `super::`), delete the `#[path = "render_forward.rs"] mod forward;` lines, and change the two calls `forward::append_missing_summaries(..)` in `render.rs` to `append_missing_summaries(..)`. `classify::forward::missing_summary` keeps its path. `render_forward_tests.rs` keeps its `forward_tests` declaration.
3. `hook/forward_receipt.rs`: add private `struct Observed { state: ForwardState, observed_at: DateTime<Utc>, exit_code: Option<i32>, codex_thread_id: Option<String>, locator: Option<String> }` and change `observation(identity: &ForwardIdentity, call: &ForwardingInvocation, start: &StartMarker, observed: Observed) -> ForwardObservation`; the body maps the five fields into the same `ForwardObservation` fields. Its two callers sit in the same file (the `Running` observation with `call.timestamp`, `None` and clones of `backend.thread` and `backend.locator`; the terminal observation with `result.timestamp`, `exit_code`, `backend.thread` and `backend.locator`); each builds an `Observed` literal with those values. Delete the allow.
4. `handoff/create.rs`: `execute_with_mode` has 7 parameters, below clippy's threshold of 8; delete its allow and change nothing else.
5. `rustfmt --edition 2021` on every file you touched; `cargo check --all-targets`.

## Traps

- A file loaded through `#[path]` looks up its nested `mod x;` next to itself, not under a directory named after it.
- `scope_available` and the diagnostics counters (`forward_receipt_files_seen`, `truncated_forward_receipt_files`, `forward_receipt_scope_unavailable`) read what `load_root` records; moving the functions must not change the order of those increments.
- `Observed` stays private to `forward_receipt.rs`; `observation` has no other caller.
- `ForwardReceipt` values keep their field names; the receipt schema is a wire format.

## Done when

`forward_join_native.rs` and `render_forward.rs` do not exist; no `clippy::too_many_arguments` remains under your globs; no file passes 400 lines.

## Proof

```bash
cargo check --all-targets
cargo test --lib commands::usage::
cargo test --lib commands::hook::forward
cargo test --lib commands::subagents::render
cargo test --test maintainability
```
