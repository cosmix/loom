Read `doc/plans/briefs/native-units-and-admission/common.md`, `queue-skeleton/shared-types.md` and `native-lane/skeleton-surface.md` first.

# native-lane / c1-cli-request

Lane: codex sol, effort high; common.md rule 13 binds you, about 30 minutes. Wave 1: starts in one message with u1, g2 and r1. You and g2 compile only together: you reshape `WorkerControlPayload::Start`, g2 rewrites its one consumer (`inbox_drain/worker_control.rs`). Neither of you carries a check of its own in the plan; the main agent compiles and runs the checks below when both have returned. While you work, `cargo check --manifest-path loom/Cargo.toml --lib --profile test` may show errors in `worker_control.rs`: they are g2's edit not yet in the tree.

## Goal

Item NL4, the session side. `loom subagents start` stops starting native units. It becomes the stage session's request for a fix unit: `--unit-id <id> --brief <path>`, optional `--mechanical`, repeatable `--check <command>`. `--provider`, `--model`, `--effort` and `--after` go with their payload fields. `fix_lane.rs` goes with its tests. The view stops printing the chain's predecessors.

## Files you own

- `loom/src/commands/subagents/native_start.rs`
- `loom/src/commands/subagents/native_args.rs`
- `loom/src/commands/subagents/mod.rs` (three lines: `mod fix_lane;`, the `native_cli_fix_lane_contract_tests` module and the doc comment of `SubagentsCommand::Start`). The skeleton added the `--queue` flag of `watch` and the clap entry of `loom subagents probe` to this file before your stage: keep both untouched.
- `loom/src/commands/subagents/fix_lane.rs` (deleted), `fix_lane_tests.rs` (deleted), `native_cli_fix_lane_contract_tests.rs` (deleted)
- `loom/src/commands/subagents/native_cli_tests.rs`, `native_cli_parse_tests.rs`, `native_cli_view_tests.rs`
- `loom/src/commands/subagents/native_view.rs`
- `loom/src/relay/payload.rs`, `loom/src/relay/payload_tests.rs`
- `loom/tests/integration/subagents_dispatch_e2e.rs`

## Read first (at 3d7d3271f; read again at the stage base, anchor by symbol)

- `native_args.rs`: `StartArgs`; `parse_worker` and `refuse` stay (message and cancel use them).
- `native_start.rs`: `run_start`, `start_in` (relay context, then `fix_lane::refusal`, then `start_payload`, then `relay_request`), `resolve_model`, `start_payload`, `predecessor_units`, `read_text_file`, the inline `mod tests` (model resolution only).
- `relay/payload.rs`: `WorkerControlPayload`, `decode_payload`'s `WorkerControl` arm, the bound helpers (`bound_choices`, `bound_replacements`) as the pattern for a cheap wire bound.
- `native_view.rs`: `status_json` (keys `after` and `startable_since`), `status_text`, `write_after_line`.
- The skeleton's `crate::units::queue::is_unit_id`, `crate::units::request::{check_refusal, MAX_FIX_CHECKS}`.

## The change

1. `native_args.rs`, `StartArgs` becomes:

```rust
#[derive(Debug, clap::Args)]
pub struct StartArgs {
    /// The fix unit's id: lower-case letters, digits and `-`, at most 64 bytes.
    #[arg(long = "unit-id")]
    pub unit: String,
    /// Absolute path of the fix brief inside the stage worktree.
    #[arg(long)]
    pub brief: PathBuf,
    /// The fix is mechanical: the daemon starts it on haiku.
    #[arg(long)]
    pub mechanical: bool,
    /// A command that confirms the fix; repeat for each (at most 8).
    #[arg(long = "check", value_name = "command")]
    pub check: Vec<String>,
}
```

2. `native_start.rs`: `start_in` loses the provider parse and the `fix_lane::refusal` call. `start_payload(args: StartArgs) -> Result<WorkerControlPayload>`: `is_unit_id(&args.unit)` or bail `--unit-id must be lower-case letters, digits and -, starting with a letter or digit, at most 64 bytes`; the brief checks as today (absolute, regular file and no symlink, at most `MAX_BRIEF_BYTES`, UTF-8, sha256); `check_refusal(&args.check)` gives the bail text; then `WorkerControlPayload::Start { unit_id, brief_path, brief_sha256, mechanical, check }`. Delete `resolve_model`, `predecessor_units` and the inline `mod tests`, and every import they alone used. `relay_context`, `relay_request`, `run_message`, `message_in`, `message_payload` and `read_text_file` stay.

3. `relay/payload.rs`, the variant:

```rust
/// The stage session's request for a fix unit (`loom subagents start`).
Start {
    unit_id: String,
    brief_path: PathBuf,
    brief_sha256: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    mechanical: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    check: Vec<String>,
},
```

`deny_unknown_fields` stays, so a payload naming `provider`, `model`, `effort` or `after` is refused. `decode_payload`'s `WorkerControl` arm calls a new private `decode_worker`: decode, then for `Start` refuse a unit id `is_unit_id` rejects (`a fix request's unit_id must be a unit id`) and any `check_refusal` text. `Message` and `Cancel` keep `provider`. The enum doc becomes `Stage-session commands: a fix request, and messages and cancels to native workers.`

4. `commands/subagents/mod.rs`: delete `mod fix_lane;` and the `#[cfg(test)] mod native_cli_fix_lane_contract_tests;` pair; the doc of `Start` becomes `/// Ask the daemon for a fix unit on Claude from a stage session: \`--unit-id\`, \`--brief\`, optional \`--mechanical\` and \`--check\`.`. Delete the three fix-lane files.

5. `native_view.rs`, the subagent and children lines of stage `native-subagents` (its design; the line text and `index::children_line` are that stage's, a stub returning `None` in your worktree). A unit without children and with subagents off by default prints exactly what it prints today, so the key list of `status_text_and_json_fields` and the bytes of `result_full_prints_everything` stay as they are (apart from your removal of `after`).
   - `status_text`, after the `thread:` line:

```rust
if state.manifest.subagents {
    writeln!(out, "subagents: on")?;
}
if let Some(line) = index::children_line(&state.children) {
    writeln!(out, "{line}")?;
}
```

   - `status_json`: `let mut value = json!({..});` then `if state.manifest.subagents || state.manifest.subagents_off.is_some() { value["subagents"] = json!({"on": state.manifest.subagents, "off_reason": state.manifest.subagents_off}); }` and `if !state.children.is_empty() { value["children"] = json!(state.children); }`; return `value`.
   - `write_result`, text branch, after the truncation note: `if let Some(line) = index::children_line(&state.children) { if !truncated && !report.ends_with('\n') { writeln!(out)?; } writeln!(out, "{line}")?; }`; JSON branch: the `children` key as in `status_json`.
   - A run with subagents off prints no new text line; its reason is in the JSON. Tests in `native_cli_view_tests.rs`: `status_prints_subagents_on_for_a_run_launched_with_them` (manifest `subagents: true`: the text holds `subagents: on`, the JSON `subagents.on` true) and `status_json_carries_the_off_reason` (`subagents_off: Some("no probe yet")`: JSON `subagents.off_reason`; the text has no `subagents:` line). The `children:` line's text belongs to stage `native-subagents` (`children_line`); you test only that nothing prints while it answers `None`.

6. `native_view.rs`: delete the `"after"` key of `status_json` (keep `startable_since`), the `write_after_line(state, out)?` call and the `write_after_line` function. They read `NativeUnitState.after`, which worker m1 deletes in wave 3.

## Tests

- `native_cli_tests.rs`: `start_args` builds the new `StartArgs` (`unit: "unit"`, `brief`, `mechanical: false`, `check: vec![]`). Delete `queued_record`, `PREDECESSOR_INV`, `start_after_refusals_exit_3`, `start_payload_carries_after_selectors`, `agy_args`, `agy_start_payload_carries_provider_model_and_effort`, `agy_start_refuses_bad_pairs`, `cross_provider_after_is_forwarded_verbatim`, and the `unknown_model` and `unknown_effort` refusal cases. Change `invalid_unit_id` to also refuse `Unit` (upper case). Add `start_payload_carries_mechanical_and_checks` (`mechanical: true`, two checks in order; the payload holds both) and `start_refuses_bad_checks` (nine checks; an empty check; a check with a newline; each exit 3, text from `check_refusal`, no ticket). Remove imports the deletions left unused.
- `native_cli_parse_tests.rs`: replace `provider_must_be_codex` and `start_parses_repeated_after` with `start_parses_unit_brief_mechanical_and_repeated_check` and `start_refuses_the_removed_native_flags` (each of `--provider codex`, `--model m`, `--effort high`, `--after codex:a` fails to parse).
- `native_cli_view_tests.rs`: drop `"after"` from the key list of `assert_status_json`; delete `status_shows_queued_phase_and_predecessors` and `result_of_cancelled_unit_names_the_predecessor`.
- `payload_tests.rs`: replace `start_without_after_serializes_as_before` with `a_plain_fix_request_omits_mechanical_and_check` (no `mechanical` and no `check` key) and `a_fix_request_with_a_provider_is_refused` (each removed key refused); in `provider_round_trips_on_every_op` keep message and cancel only; add `a_fix_request_with_bad_checks_or_id_is_refused` through `decode_payload`.
- `subagents_dispatch_e2e.rs`: delete `start`, `start_with_provider_agy_emits_the_agy_pair`, `start_codex_ticket_is_unchanged`, `start_refuses_a_codex_model_under_agy`; add `start_emits_a_fix_request` (`--unit-id u1 --brief <abs> --mechanical --check 'make test' --check lint`: the ticket's payload carries every field, the sha of the brief) and `start_refuses_the_removed_flags` (`--provider codex`: clap exit 2, no ticket).

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib commands::subagents::native_cli_tests
cargo test --manifest-path loom/Cargo.toml --lib relay::payload
cargo test --manifest-path loom/Cargo.toml --test integration subagents_dispatch_e2e
cargo test --manifest-path loom/Cargo.toml --test layering_contracts
rustfmt --edition 2021 --check loom/src/commands/subagents/native_start.rs loom/src/commands/subagents/native_args.rs loom/src/relay/payload.rs loom/src/commands/subagents/native_view.rs
```

These are the main agent's checks, run once you and g2 have both returned. Run them yourself only when g2's `worker_control.rs` is already in the tree.

## Traps

- Every doctrine text naming `--provider` stays as it is: the doctrine stage owns it. Do not edit `orchestrator/signals/**`, skills or hooks.
- `message`, `cancel`, `release`, `status`, `result`, `list`, `harvest` and `watch` keep their flags.
- `relay/mod.rs` is not yours: add no export. The helpers you need live in `crate::units`.

## Report

Files changed with line counts; the commands above and their results; production lines added and deleted (expected about 60 added, 150 deleted outside the three deleted files of 37, 115 and 129 lines); any sentence you saw that now names a removed flag, with its file.
