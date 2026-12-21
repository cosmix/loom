# doctrine / skeleton-surface

Stage `doctrine` needs nothing from stage `queue-skeleton` to start its workers in a compiling tree: no type, no stub, no clap entry, no registration line and no empty file. Its workers edit text, text constants, fixtures and tests that exist at 62beb743c, and one new test file.

## What the stage's main agent writes before any worker starts

One module line pair in `loom/src/orchestrator/signals/mod.rs`, among the other contract test modules. The file is shared with stage `admission`, which may remove the lines of the budget contract test modules it deletes: the two edits touch different lines.

```rust
#[cfg(test)]
mod native_units_doctrine_contract_tests;
```

and the removal of `mod routing_signal_contract_tests;` with its `#[cfg(test)]` line (worker w3 deletes that file; the file would otherwise fail to compile once deleted). The main agent also creates `loom/src/orchestrator/signals/native_units_doctrine_contract_tests.rs` with one line:

```rust
//! Contract tests for the doctrine of the native-units-and-admission plan.
```

Worker w6 owns the file's contents from there.

## What the stage reads from other stages (no declaration needed)

- Plan 3's `append_units_section` in `loom/src/orchestrator/signals/units_section.rs`: w1 edits one sentence of its text and w6's first contract renders it. If the function is absent at the stage base, both skip that part and say so.
- The skeleton's configuration keys (SK7) by name only, in text: `ceilings.claude_workers`, `ceilings.codex_workers`, `ceilings.agy_workers`, `ceilings.shift_percent`, `ceilings.stages_at_once`, `native.codex_subagents`, `native.agy_subagents`. Worker w5 reads their defaults from the registry.
