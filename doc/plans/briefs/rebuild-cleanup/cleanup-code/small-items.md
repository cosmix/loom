Read doc/plans/briefs/rebuild-cleanup/common.md first: its rules 5, 9, 13 and 15 and the section on stage `cleanup-code`.

# cleanup-code / small-items

Lane: codex luna; common.md rule 15 binds you. Every decision is settled below. Estimate: 12 minutes. Line numbers were read at a70818d95; find each place by its symbol.

Three deletions of at most ten lines each. They share one unit because they compile in one crate and each is smaller than its own check.

## Files you own

```text
loom/src/commands/subagents/wait/native.rs
loom/src/commands/subagents/wait/mod.rs
loom/src/commands/subagents/wait/output.rs
loom/src/codex.rs
loom/src/codex/limits.rs
loom/src/codex/limits_contract_tests.rs
loom/src/models/stage/implementers.rs
loom/src/plan/schema/tests/implementer_tests.rs
loom/src/commands/init/tests.rs
loom/tests/integration/implementer_defaults.rs
```

The contract file `loom/tests/unread_code_contracts.rs` is off limits from the start.

Search first: `rg -n -w -e queued_after -e queued_line -e UNIT_DEADLINE_MS -e is_mixed loom/src loom/tests`. When a file outside your list uses one outside a test, leave that item and report it.

## 1. The queued line of the worker watch

The native lane holds no queued unit, so `queued_after` is always empty.

- `native.rs`: in `ActiveProgress` delete the field `queued_after` with its doc comment (lines 112 and 113); in `active_progress` delete `queued_after: Vec::new(),` (line 150).
- `mod.rs`, `emit_active_native_progress`: replace the `let line = if ... else ...;` expression (lines 267 to 271) with `let line = output::progress_line(&name, progress.age_secs);`. In the function's doc comment, the first sentence becomes "Write one line per active native worker saying how long ago its provider last made progress."; the rest stays.
- `output.rs`: delete `queued_line` with its doc comment (lines 75 to 78). `progress_line` stays.
- No test changes.

## 2. The deadline constant of the codex module

- Delete the file `loom/src/codex/limits.rs`: `UNIT_DEADLINE_MS` is all it holds. The source of the deadline is `NATIVE_DEADLINE_SECS` in `loom/src/native_worker/ids.rs`, which stays.
- `codex.rs`: delete `pub mod limits;` (line 199). `mod limits_contract_tests;` with its `#[cfg(test)]` stays.
- `limits_contract_tests.rs`: delete the import of `UNIT_DEADLINE_MS` and the assertion `assert_eq!(UNIT_DEADLINE_MS, NATIVE_DEADLINE_SECS * 1_000);`. The test keeps its name and its two assertions on the template and the skill. The next stage changes the template half; you do not.

## 3. `Implementers::is_mixed`

- `implementers.rs`: delete the method with its doc comment (lines 91 to 94).
- `implementer_tests.rs`: in `implementers_codex_only_parses` and in `implementers_defaults_to_claude_when_omitted` replace `assert!(!lanes.is_mixed());` with `assert!(!lanes.includes_agy());`; in `implementers_mixed_parses_and_preserves_preference_order` delete `assert!(lanes.is_mixed());`, because the next two assertions name both lanes.
- `init/tests.rs`, `stage_definition_preserves_runtime_options`: replace `mixed_stage.implementers.is_mixed(),` with `mixed_stage.implementers.includes_codex(),`; the message stays.
- `implementer_defaults.rs`: in `stage_file_without_implementers_loads_with_claude_lane` replace `assert!(!stage.implementers.is_mixed());` with `assert!(!stage.implementers.includes_agy());`; in `stage_file_with_mixed_implementers_round_trips` delete `assert!(stage.implementers.is_mixed());`.

## Check

```bash
rustfmt --edition 2021 <each file you edited>
loom test -- cargo test --manifest-path loom/Cargo.toml --lib commands::subagents::wait::
loom test -- cargo test --manifest-path loom/Cargo.toml --lib codex::
loom test -- cargo test --manifest-path loom/Cargo.toml --lib plan::schema::tests::implementer_tests
loom test -- cargo test --manifest-path loom/Cargo.toml --test integration implementer_defaults
```

Three other units edit the same checkout: a compile error in a file you do not own is theirs. Finish your edits and name it in your report.

## Report

Files changed and deleted, assertions removed or changed.
