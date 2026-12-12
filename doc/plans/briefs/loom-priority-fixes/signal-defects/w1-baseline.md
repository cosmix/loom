# Brief: w1-baseline

Stage `signal-defects` of PLAN-loom-priority-fixes. Worker tier: `loom-software-engineer` (sonnet, effort high). You are spawned TWICE as two fresh sessions: pass 1 before the Codex wave (w2 to w6) starts, pass 2 after it has returned. The orchestrator tells you which pass. Pass 2 also fixes the pins of files the Codex rows wrote (a fix round never goes back to Codex): when the orchestrator names a failing test in another row's file, you take over that file for the fix only.

## Files you own (write)

`loom/src/orchestrator/signals/format/sections_contract_tests.rs`, `loom/src/orchestrator/signals/tests_size.rs`

## Read-only

Everything else in pass 1; in pass 2 production code stays read-only and a test file of a Codex row may be edited only to repair a pin the stage legitimately moved (never to weaken an assertion). Frozen contract file: `loom/tests/signal_defects_contracts.rs` (never edit). Never raise a ceiling above the measured size.

## Pass 1: make the tree compile for w5-memory

`sections_contract_tests.rs` imports `super::sections::semi_stable::STAGE_MEMORY_TABLE`, which w5-memory deletes (the trigger table moves to the recitation). Remove that `use` line, delete `fn check_stage_memory_table` and its call in `signal_sections_keep_their_bytes`, and change the module doc to: `Contract: the semi-stable, dynamic and recitation sections keep their bytes. Each section is compared by length and SHA-256 to recorded values; a deliberate text change re-records them.` Change nothing else. Run:

```text
cargo test --manifest-path loom/Cargo.toml --lib -- orchestrator::signals::format::sections_contract_tests
cargo fmt --manifest-path loom/Cargo.toml --all -- --check
```

The test still passes (the production text has not changed yet). Report and stop.

## Pass 2: re-record, set the floor, converge

Precondition: `rg -qF STALL_ESCALATION_MULTIPLIER loom/src/orchestrator/signals/format/helpers.rs` and `rg -qF is_resumed loom/src/orchestrator/signals/types.rs` both succeed. If one fails, stop and report which.

1. Digests. Run `cargo test --manifest-path loom/Cargo.toml --lib -- orchestrator::signals::format::sections_contract_tests::signal_sections_keep_their_bytes`. It fails; the `assert_eq!` output prints `left` (actual) as `(label, length, sha256)` tuples. Expected changes, and only these: `standard semi-stable` (the trigger table left it; the budget copy changed), `standard recitation`, `distill recitation`, `knowledge recitation`. Copy those four tuples (length and hash, from the LEFT side) into `RECORDED`. The five others (`standard dynamic`, `distill semi-stable`, `distill dynamic`, `knowledge semi-stable`, `knowledge dynamic`) must keep their recorded hashes; if one moved, do not record it, report which. Run the test again: it passes. The old shared recitation hash of `standard recitation` and `distill recitation` no longer holds; they differ now.
2. Floor ceiling in `tests_size.rs`. Set `STANDARD_SIGNAL_BOILERPLATE_FLOOR_MAX_BYTES` to the measured floor of the default non-Codex standard signal: temporarily lower the constant to 1, run `cargo test --manifest-path loom/Cargo.toml --lib -- orchestrator::signals::tests_size`, read `floor ... regrew to {floor} bytes` from the failure message, then write exactly that number (no headroom, as the original was exact). Leave `STABLE_PREFIX_MAX_BYTES`, `CLAUDE_MD_TEMPLATE_MAX_BYTES`, `ORCHESTRATION_SKILL_MAX_BYTES` and `PLAN_OVERVIEW_MAX_BYTES` alone. The constant's doc comment still names the execution-path box, which stays: no comment edit is needed.
3. Converge. Run, one command at a time, and fix what fails:

```text
cargo test --manifest-path loom/Cargo.toml --lib -- orchestrator::signals:: stage_service::contracts::contracts_choices::tests
cargo test --manifest-path loom/Cargo.toml --test signal_defects_contracts --test doctrine_guard_contracts
cargo test --manifest-path loom/Cargo.toml --test signal_replay -- --ignored
cargo fmt --manifest-path loom/Cargo.toml --all -- --check
```

   The two new freeze tests in `stage_service/contracts_choices_tests.rs` (w4-feedback) run here for the first time; if `a_refused_freeze_keeps_the_refusal_notice` does not refuse with its chosen input, pick an input that makes `prepare` fail (a hash mismatch in `verified`) and say so. A failure in production code is reported to the orchestrator, not fixed by you.

## Traps

- `assert_eq!` prints `left` first: copy the LEFT tuples (actual), not the right (recorded).
- Do not touch the `STABLE_PREFIX_MAX_BYTES` ceiling or any prefix pin: no prefix block changes in this stage.
- `tests_guidance_manifest.rs` and `terminal/launch/tests_launch.rs` pin prefix bytes this stage does not touch; if one fails the cause is in another row's code, report it.

## Report

Pass 1: result of the two commands. Pass 2: the nine `(label, length)` pairs before and after, the measured floor, test results of the four commands, every pin you repaired in another row's file, anything unresolved.
