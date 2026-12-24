# merge-guidance: an operator-caused merge hold asks the operator to act

Read `common.md` beside this file first.

**Defect.** `merge_block_guidance` (`loom/src/status/attention_model/merge.rs`) returns `Guidance::automatic` for every typed merge block, so status, the TUI and the browser notification treat a hold only the operator can clear as handled by loom.

**Owns:** `loom/src/git/merge/tree.rs`, `loom/src/models/stage/merge_block.rs`, `loom/src/status/data/mod.rs`, `loom/src/status/data/collector.rs`, `loom/src/status/data/merge_note.rs`, `loom/src/status/attention_model.rs`, `loom/src/status/attention_model/merge.rs`, `loom/src/status/attention_model_tests.rs`, `loom/src/commands/status/web/model_tests_stages.rs`.

**Changes**

1. `loom/src/models/stage/merge_block.rs`, in `impl MergeBlock`: `pub fn needs_operator(&self) -> bool`. An exhaustive `match` with no wildcard: `TargetMoved` is `false`; `OperatorOperation`, `TargetCheckedOutElsewhere`, `UncommittedOverlap`, `FastForwardRefused`, `CheckoutRestoreIncomplete` and `TargetHeld` are `true`.
2. `StageSummary` (`status/data/mod.rs`) gains `pub merge_block_needs_operator: bool` with `#[serde(default, skip_serializing_if = "std::ops::Not::not")]`. Set it in `collector.rs` through a helper in `merge_note.rs`: true when the status is `MergeBlocked` and the typed block `needs_operator()`. `collector.rs` is 388 lines and `mod.rs` 380: add at most one line to the first and three to the second.
3. `merge_block_guidance(sentence: &str, needs_operator: bool) -> Guidance`. True: `Guidance::manual` with `"{sentence}; clear that cause, and loom then retries the merge on its own"`. False: today's automatic text, byte for byte. Update the call in `attention_model.rs` and the doc comment.
4. `loom/src/git/merge/tree.rs`, the `OperatorOperation` arm of `Display`. A stage session can create `rebase-merge/` in the shared git directory, so the text must not send an operator into continuing it. New text: `the main checkout has an operation in progress ({marker}); finish or abort your own operation first, and if you did not start it, do not continue it (a rebase todo list can run commands): inspect it, then drop it with that operation's --quit`. `--quit` is deliberate: `--abort` restores refs from files the session could have written.

Never classify by sentence text. The web change is another unit's; the JSON field name is exactly `merge_block_needs_operator`.

**Tests** in `attention_model_tests.rs`: an overlap sentence naming `a.rs` with the flag set is not automatic and names `a.rs`; a target-moved block stays automatic with today's text. In `tree.rs`: the operation sentence contains `do not continue it`. In `merge_block.rs`: every variant's `needs_operator`.

**Contract file (never write):** `loom/src/models/stage/held_block_contract_tests.rs`.

**Done:** `cargo test --manifest-path loom/Cargo.toml --lib status::` and `... --lib git::merge::` pass.
