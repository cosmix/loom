# doctrine / skeleton-surface

Stage `doctrine` needs nothing from stage `queue-skeleton` to start its workers in a compiling tree: no type, no stub, no clap entry, no registration line and no empty file. Its workers edit text, text constants, fixtures and tests that exist at 62beb743c, one new contract file, and the live tick tests of worker w7, which declares its own module line in `loom/src/orchestrator/core/unit_dispatch.rs`.

## What the stage's main agent writes before any worker starts

It removes two module lines from `loom/src/orchestrator/signals/mod.rs`, each with its `#[cfg(test)]` line:

- `mod routing_signal_contract_tests;` (worker w3 deletes that file);
- `mod effort_doctrine_contract_tests;` (worker w3 deletes that file).

The file is shared with stage `admission`, which may remove the lines of the budget contract test modules it deletes: the edits touch different lines.

The stage's contract file, `loom/src/orchestrator/signals/native_units_doctrine_contract_tests.rs`, and its module line come from the skeleton. The stage's contract writer fills the file. The main agent and the workers never create, empty or edit it.

## What the stage reads from other stages (no declaration needed)

- Plan 3's `append_units_section` in `loom/src/orchestrator/signals/units_section.rs`: w1 edits one sentence of its text and w6's first contract renders it. If the function is absent at the stage base, both skip that part and say so.
- The skeleton's configuration keys (SK7) by name only, in text: `ceilings.claude_workers`, `ceilings.codex_workers`, `ceilings.agy_workers`, `ceilings.shift_percent`, `native.codex_subagents`, `native.agy_subagents`. The existing `ceilings.max_parallel` is the key for stages at once (DP11). Worker w5 reads their defaults from the registry.
