# W3 — TUI "BY MODEL" block: cost-weighted share and a line for hidden models

Tier: sonnet (`loom-software-engineer`). You are a leaf worker: spawn no subagents, run no git,
touch only the files you own. Load `loom-frontend-design` (through `/loom-skills`) and `loom-rust`
before starting. The frozen contract file is read-only.

## Files you own

- `loom/src/tokens/model.rs`
- `loom/src/tokens/model_tests.rs`
- `loom/src/commands/status/ui/tui/ledger/tokens_models.rs`
- `loom/src/commands/status/ui/tui/ledger/tokens_models_tests.rs`
- `loom/src/commands/status/ui/tui/ledger/tokens_pane_models_tests.rs`

Read-only (frozen contract):
`loom/src/commands/status/ui/tui/ledger/tokens_models/contract_tests.rs`.

## Design brief (shared verbatim with W4)

The live "By model" view ranks and sizes models by cost-weighted tokens: input 1, cache write
1.25, output 5, cache read 0.1 per token, the weights the web Mix bar already uses
(`web/src/lib/tokens.ts:56-64`). Raw token counts stay visible beside the share. Keep the existing
design language: the web block keeps its `eyebrow`, hairline borders, `font-mono` and
`tabular-nums` classes and its colours; the TUI block keeps `Theme::dimmed()` for secondary text
and the same bar glyphs. No new colour, component or dependency. The caption names the metric:
web `weighted share`, TUI ` BY MODEL · weighted share · fresh so far`.

## 1. `TokenUsage::weighted` (`loom/src/tokens/model.rs`)

Next to `fresh` (`model.rs:49-53`) add:

```rust
/// Cost-weighted tokens: input 1, cache write 1.25, output 5, cache read 0.1
/// per token, the ratios the web dashboard's `COST_WEIGHT` uses.
pub fn weighted(&self) -> u64
```

Compute `(20*input + 25*cache_write + 100*output + 2*cache_read) / 20` in `u128` and saturate to
`u64`. Unit-test it: the four weights one at a time, and `u64::MAX` in every field not
overflowing.

## 2. Weighted share (`tokens_models.rs`)

- `Group` (`:23-27`) gains `weighted: u64`, summed per model like `fresh`.
- `group_models` (`:61-79`) sorts by `weighted` descending, then model name ascending.
- `model_lines` (`:31-58`): the sum, the empty check, the bar and the percent use `weighted`. The
  right-hand number of a model row stays the model's fresh tokens (`compact_tokens(group.fresh)`).
  The block is empty when the weighted sum is 0.
- Title becomes ` BY MODEL · weighted share · fresh so far`.
- Effort rows are unchanged.

## 3. A line for hidden models (`tokens_models.rs`)

Today `lines.truncate(MODEL_BLOCK_MAX_ROWS)` (`:56`) drops the smallest models without a trace.
Rule: when the block has more than `MODEL_BLOCK_MAX_ROWS` lines, keep the first
`MODEL_BLOCK_MAX_ROWS - 1` and append one dim line `  +N more models` (`  +1 more model` for
one), where N counts the groups whose model row is not among the kept lines. The result is always
at most `MODEL_BLOCK_MAX_ROWS` lines and never wider than `width` (`cut_line`). A block that fits
is unchanged. Effort rows of the last shown model may be cut by the limit; its model row and the
count line are what must be right.

`tokens_pane.rs` clips the whole pane to `max_rows` from the bottom (`tokens_pane.rs:93-100`);
its only caller passes the full height, so leave it alone.

## Tests

`tokens_models_tests.rs` pins the fresh-based order and the silent cut
(`test_title_and_model_rows_in_share_order` `:53`, `test_rows_are_cut_to_the_block_maximum`
`:106`, and others that read percents). Re-derive each expectation under the weights by hand and
state the arithmetic in a comment where it is not obvious. `tokens_pane_models_tests.rs` may
assert the title text or the last rows; update it the same way. Add a test at each width the
existing tests use (narrow without a bar, 60 columns, wide) that the count line fits the width.

## Checks

```bash
cargo fmt --manifest-path loom/Cargo.toml
cargo test --manifest-path loom/Cargo.toml --lib tokens::model
cargo test --manifest-path loom/Cargo.toml --lib commands::status::ui::tui::ledger
cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings
```

Never run the full suite. Record mistakes and surprises with `loom memory note` at once. Report:
files changed, each check with its result, anything unresolved.
