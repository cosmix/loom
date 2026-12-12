# Brief: w3-merge-rules

Stage `signal-defects` of PLAN-loom-priority-fixes. Worker: codex terra. One concern: the merge signal stops contradicting itself. Siblings: w2-budget-copy, w4-feedback, w5-memory, w6-doctrine, w1-baseline.

## Rules you must follow (Codex opens no CLAUDE.md)

- Edit only the files named under "Files you own". Run no git command, never touch `.loom/`.
- Plain declarative prose: no emoji, no "not X but Y" contrasts, no stock words.
- Production files stay under 400 lines, functions under 50 lines (test functions too).
- A doc comment contains no bare `<` or `>` outside backticks.
- No placeholder code. Finish inside 1500 seconds.

## Files you own (write)

`loom/src/orchestrator/signals/section_formatters.rs`, `loom/src/orchestrator/signals/merge.rs`, `loom/src/orchestrator/signals/tests_merge.rs`

## Read-only

Everything else, including `loom/src/orchestrator/signals/helpers.rs` (it re-exports `format_execution_rules_section` by name only; no edit is needed).

## The defect

`section_formatters.rs::format_execution_rules_section(preserve_intent: &str)` emits four bullets under `## Execution Rules`. `Ask the user` and `Use TodoWrite` contradict the merge signal's own rule in `merge.rs::format_merge_important` ("Nobody watches this terminal: never end your turn with an explanation or a question ... run `loom stage block`"). The other two (`Do NOT modify code`, `Preserve intent from {x}`) repeat the first two bullets of `format_merge_important`. `merge.rs` (one call, inside `format_merge_snapshot_content`) is the only non-test caller; the two in-file tests in `section_formatters.rs` are the others.

## Steps

1. `section_formatters.rs`: change the function to `pub(super) fn format_execution_rules_section() -> String` returning exactly this text (`\n` real newlines), and rewrite its doc comment to say it carries the pointer and that the merge-specific rules live in the Important section:

```text
## Execution Rules

Follow your `~/.claude/CLAUDE.md` rules; the Important section below lists what is specific to this merge.

```

   (heading, blank line, one sentence, blank line.)
2. `merge.rs`: the call `helpers::format_execution_rules_section("BOTH branches")` becomes `helpers::format_execution_rules_section()`. Change nothing else in `merge.rs`; `format_merge_important` keeps all its bullets, including `Preserve intent from BOTH branches where possible`.
3. `section_formatters.rs` tests: replace `test_format_execution_rules_both` and `test_format_execution_rules_all` with one test `test_format_execution_rules_is_only_the_pointer`: the output contains `## Execution Rules` and `~/.claude/CLAUDE.md`, and contains none of `Ask the user`, `TodoWrite`, `Preserve intent`, `Do NOT modify code`.
4. `tests_merge.rs`: beside the existing test that asserts `## Execution Rules` (about line 90, read its setup first and copy it), add `merge_signal_states_each_rule_once_and_never_asks_the_user`: the generated merge signal contains `Preserve intent from BOTH branches` exactly once (`matches(...).count() == 1`), contains `Nobody watches this terminal`, and contains neither `Ask the user` nor `TodoWrite`.

## Patterns

The neighbouring tests in `tests_merge.rs` build the signal with `create_test_session`, `create_test_stage` and `generate_merge_signal` in a `TempDir`; reuse that setup unchanged.

## Traps

- `Preserve intent from BOTH branches` must remain exactly once in the whole signal (it lives in `format_merge_important`). Do not move it, and do not add it to the new pointer text.
- Other signals do not call this function (`rg format_execution_rules_section loom/src` shows only these sites).

## Check commands

```text
cargo build --manifest-path loom/Cargo.toml
cargo test --manifest-path loom/Cargo.toml --lib -- test_format_execution_rules_is_only_the_pointer merge_signal_states_each_rule_once_and_never_asks_the_user test_generate_merge_signal_basic
cargo fmt --manifest-path loom/Cargo.toml --all -- --check
```

## Report

Files changed, check results, anything unresolved.
