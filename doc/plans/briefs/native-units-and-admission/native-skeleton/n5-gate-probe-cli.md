# native-skeleton / n5-gate-probe-cli

Lane: codex terra, effort high; common.md rule 13 binds you.

Read `doc/plans/briefs/native-units-and-admission/common.md` (rule 10, SK1 to SK8, NS1 to NS9), `queue-skeleton/shared-types.md` and `queue-skeleton/merge-list.md` first. The merge list's settlements S1 to S9 bind you. Statements about the tree were read at 62beb743c: read each file again at your stage base and anchor every edit by symbol name or a sentinel for `rg -F`, never by line number. A declaration that does not compile against the base is reported, never bent. This worker belongs to stage `native-skeleton`, which shares no file with stage `queue-skeleton` and does not depend on it: name nothing of `crate::units`.

## Goal

NS2/NS3 surfaces (gate and probe: types real, bodies stubs, three inert), NL1's pinned `admit_unit` stub with `UnitStart` and the moved brief reader (real), the child token stub (NS7), the `loom subagents probe` entry, `loom subagents watch --queue` (CU5 entry, stub) and the status lines of NS5.

## Files you own

- `loom/src/native_worker/mod.rs`, `native_worker/subagent_gate.rs` (new), `native_worker/subagent_probe.rs` (new)
- `loom/src/native_worker/admission.rs`, `admission_brief.rs`, `admission_unit.rs` (new), `admission_unit_tests.rs` (new)
- `loom/src/tokens/mod.rs`, `loom/src/tokens/children.rs` (new)
- `loom/src/commands/subagents/mod.rs`, `commands/subagents/probe.rs` (new), `commands/subagents/wait/mod.rs`, `commands/subagents/native_view.rs`

## Read first

- `native-subagents/skeleton-surface.md` sections 3, 4, 5 and 11 (the `native_view.rs` lines); `native-lane/skeleton-surface.md` sections `admission.rs`, `admission_brief.rs`, `admission_unit.rs`; `claude-units/skeleton-surface.md` section 5.
- Worker n1's report: `NativeChild`, `NativeManifest.{subagents, subagents_off}`, `index::children_line`.

## What to build

1. `native_worker/mod.rs`: `pub mod subagent_gate;` and `pub mod subagent_probe;` in name order. Both files as section 3 and 4 write them. Inert, with `replaced by stage native-subagents` in the doc comment (merge list S3): `launch_decision` (off, `"no probe yet"`), `state_lines` (`Vec::new()`), `subagent_probe::ensure_probed` and `subagent_probe::audit_unit` (empty bodies). Every other body `todo!("replaced by stage native-subagents")` with underscored parameters.
2. `tokens/mod.rs`: `pub mod children;`. `tokens/children.rs`: section 5; `unreported_units` is inert and returns `0` (doc: `Inert: returns 0 until replaced by stage native-subagent-tokens.`), and `foreign_rollouts` is inert, with the signature and the inert return value that section 5 gives; the other two `todo!("replaced by stage native-subagent-tokens")`.
3. The native-lane surface: `admission_brief.rs::read_brief` becomes `pub fn read_worktree_brief(work_dir, stage, brief_path, brief_sha256)` with the same body; `canonical_worktree` becomes `pub(super)`; `admission.rs` gains `#[path = "admission_unit.rs"] mod unit;`, `pub use brief::read_worktree_brief;`, `pub use unit::{admit_unit, UnitStart};` and the call-site change in `admit_start` (its `NativeManifest` literal already holds the two subagent fields, written by worker n1). `admission_unit.rs` as written (`admit_unit`: `todo!("replaced by stage native-lane")`); `admission_unit_tests.rs` holds one doc line.
4. `commands/subagents/mod.rs`: the `Probe` variant of section 4 beside `Supervise`, `mod probe;`, and the arm `SubagentsCommand::Probe { provider } => finish(probe::run(&provider)?),`; `probe.rs` with `todo!("replaced by stage native-subagents")`. The `queue` flag of claude-units section 5 on `Watch` and passed into `WatchRequest`; `wait/mod.rs`: `pub queue: bool,` and the `todo!("replaced by stage claude-units")` first line of `run`.
5. `native_view.rs`: the `status_text`, `status_json` and `write_result` lines of section 11. Every manifest of the existing tests has `subagents: false` and no reason, so output is unchanged.

## Tests to write

None new beyond what the surfaces pin: `native_cli_view_tests.rs::status_text_and_json_fields` and `result_full_prints_everything` pass unchanged; `admit_start`'s tests pass unchanged (the brief reader moved, its body did not).

Contract files (merge list, "Contract files the skeleton declares"): you declare and create, each with one doc line and its `#[cfg(test)] mod` line in the parent the table names: `loom/src/native_worker/unit_admission_contract_tests.rs`, `loom/src/hooks/guard/relay/control_subagents/fix_request_contract_tests.rs`, `loom/src/native_worker/subagent_gate_contract_tests.rs`, `loom/src/native_worker/subagent_probe_contract_tests.rs`, `loom/src/tokens/discover_children_contract_tests.rs`, `loom/src/commands/usage/codex_scope_children_contract_tests.rs`, `loom/src/native_worker/index_children_contract_tests.rs` (declared in `loom/src/native_worker/mod.rs`, not in `index_children.rs`). The parent files of those lines are yours for that line.

`loom/src/native_worker/mod.rs` also holds the line `mod journal_contract_tests;` of this stage's contract writer, who works in this worktree: keep exactly one such line, add it if it is absent, and never create, empty or edit `journal_contract_tests.rs`.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib native_worker::admission
cargo test --manifest-path loom/Cargo.toml --lib commands::subagents
cargo run --manifest-path loom/Cargo.toml -q -- subagents probe --help
cargo run --manifest-path loom/Cargo.toml -q -- subagents watch --help
cargo clippy --manifest-path loom/Cargo.toml --lib --tests -- -D warnings
```

Start after worker n1. Workers n2, n3 and n4 edit other files at the same time, and a test target compiles only when all of their edits are in: errors in their files are expected, and a command that cannot pass for that reason is named in your report; the main agent runs it after every worker has returned.

## Traps

- `loom/src/commands/usage/mod.rs` holds 389 lines at 92a48901c against the limit of 400: the contract module line is the only thing you add there. `loom/src/tokens/mod.rs` gained two `pub(crate) use` lines at 30ecfcef1; put `pub mod children;` among the module lines, in name order.

- `native_cli_tests.rs` matches `SubagentsCommand` with a `_` arm; the new variant needs no arm there.
- An inert stub's doc comment holds the exact words `replaced by stage <id>`: the plan's final search depends on them.

## Report

Files changed; lines added and deleted outside tests.
