# native-skeleton / n4-launch-reducers

Lane: codex terra, effort high; common.md rule 13 binds you.

Read `doc/plans/briefs/native-units-and-admission/common.md` (rule 10, SK1 to SK8, NS1 to NS9), `queue-skeleton/shared-types.md` and `queue-skeleton/merge-list.md` first. The merge list's settlements S1 to S9 bind you. Statements about the tree were read at 62beb743c: read each file again at your stage base and anchor every edit by symbol name or a sentinel for `rg -F`, never by line number. A declaration that does not compile against the base is reported, never bent. This worker belongs to stage `native-skeleton`, which shares no file with stage `queue-skeleton` and does not depend on it: name nothing of `crate::units`.

## Goal

NS2 (the launch carries the decision), NS5, NS8 and NS9 call sites: the Codex launch argument, the agy client capability argument, the supervisor reading the manifest, and the two reducers calling their inert children modules. Every new function body is inert and does what the tree does at 62beb743c.

## Files you own

- `loom/src/native_worker/boundary/mod.rs`, `boundary/launch_spec.rs`, and the callers of `BoundarySpec::codex`: `boundary/codex_home_tests.rs`, `boundary/read_roots_contract_tests.rs`, `boundary/seatbelt_profile_kernel_tests.rs`, `boundary/seatbelt_profile_kernel_cargo_tests.rs`, `boundary/probe_mac_fixture.rs`
- `loom/src/native_worker/supervisor/mod.rs`, `supervisor/session.rs`, `supervisor/io.rs`
- `loom/src/native_worker/acp/mod.rs`, `acp/wire.rs`, `acp/answers.rs`, `acp/prompts.rs`, `acp/close.rs`, `acp/children.rs` (new), `acp/test_support.rs`, `loom/tests/agy_acp_contracts.rs`
- `loom/src/native_worker/machine/mod.rs`, `machine/turns.rs`, `machine/children.rs` (new)

## Read first

- `native-subagents/skeleton-surface.md` sections 2 (supervisor lines), 6, 8, 9 and 10 (`CAPPED_MARKER`); copy each block.
- `queue-skeleton/merge-list.md` S5 (a).
- Worker n1's report: `NativeManifest.subagents`, `NativeEvent::Usage.child`.

## What to build

1. Section 6 as written: `app_server_args` (inert), `BoundarySpec::codex` and `ProviderLaunch::codex` gain a last `subagents: bool`; put `#[allow(clippy::too_many_arguments)]` on `BoundarySpec::codex`, which then takes 8 arguments; the five test callers pass `false`; `supervisor/mod.rs::launch_spec` passes `manifest.subagents`. `AcpConfig` gains `pub subagents: bool` last; `supervisor/session.rs::driver_for` sets `subagents: manifest.subagents`; `acp/test_support.rs::config` and `loom/tests/agy_acp_contracts.rs::config` set `false`. `acp/wire.rs::initialize` gains `subagents: bool` with `let _ = subagents;` first and the inert doc line; `on_start` passes `self.config.subagents`.
2. Section 8 (Codex reducer) and section 9 (agy reducer) as written, with one change (S5 a): where the surface passes `crate::units::throttle::classify_text`, pass a private function of the same file:

```rust
/// The marker table's stand-in for the children modules.
/// Inert: no marker table until replaced by stage throttle-signals.
fn no_throttle_marker(_code: Option<&str>, _text: &str) -> bool {
    false
}
```

   one copy in `machine/turns.rs` and one in `acp/mod.rs`. Stage `throttle-signals` replaces the argument with `classify_text` and deletes both.
3. `acp/answers.rs`: the filtered `wire::usage` line of section 9 (the `Usage` literal of `usage_action` already holds `child: None`, written by worker n1). `acp/prompts.rs`: the three lines at the head of the `wire::Update::Usage` arm (section 9, "One source per turn"); `own_calls_counted` is inert and false, so `acp/tests_usage.rs` passes unchanged. `loom/tests/agy_acp_contracts.rs`: the `Usage` literal at the sentinel `let expected = NativeEvent::Usage {` takes `child: None`.
4. `acp/close.rs::on_deadline`: the cancel line of section 9. `supervisor/io.rs`: `CAPPED_MARKER` becomes `pub(crate)`.

## Tests to write

None new: `codex_home_tests.rs::argv_disables_multi_agent`, the acp and machine tests and `agy_acp_contracts` pass unchanged, which proves each inert body changed nothing.

Contract files (merge list, "Contract files the skeleton declares"): you declare and create, each with one doc line and its `#[cfg(test)] mod` line in the parent the table names: `loom/src/native_worker/machine/throttle_contract_tests.rs`, `loom/src/native_worker/acp/throttle_contract_tests.rs`, `loom/src/native_worker/boundary/launch_switch_contract_tests.rs`, `loom/src/native_worker/acp/wire_contract_tests.rs`, `loom/src/native_worker/acp/children_contract_tests.rs`, `loom/src/native_worker/machine/children_contract_tests.rs`. The parent files of those lines are yours for that line.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib native_worker::acp
cargo test --manifest-path loom/Cargo.toml --lib native_worker::machine
cargo test --manifest-path loom/Cargo.toml --lib native_worker::boundary
cargo test --manifest-path loom/Cargo.toml --test agy_acp_contracts
rg -n "BoundarySpec::codex\(|AcpConfig \{" loom/src loom/tests
```

Start after worker n1. Workers n2, n3 and n5 edit other files at the same time, and a test target compiles only when all of their edits are in: errors in their files are expected, and a command that cannot pass for that reason is named in your report; the main agent runs it after every worker has returned.

The seatbelt and `probe_mac_fixture` files compile only on macOS: edit them by text and confirm each call by reading it.

## Traps

- `supervisor/mod.rs` is at 369 lines at 92a48901c; the argument adds one.
- An inert body changes no frame loom sends today: the `initialize` frame stays byte-equal.

## Report

Files changed; lines added and deleted outside tests.
