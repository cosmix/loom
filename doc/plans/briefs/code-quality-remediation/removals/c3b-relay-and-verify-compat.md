# removals / C3b: merge-state, issue-history, relay, host-verify and adjudication-draft compatibility (codex unit)

Tier: codex gpt-6.2-sol, effort high. Wave 2. Read `doc/plans/briefs/code-quality-remediation/common.md` first.

Run no git, never touch `.loom/`, run no test that needs a git fixture, tmux, network or a confined child. Leave 10% under the size limits. Compile with `cargo check --manifest-path loom/Cargo.toml --all-targets`; errors in files you do not own come from a wave-mate (the unit that deletes `SessionType::BaseConflict` is mid-edit in the same wave).

Rule for every item: delete code whose only purpose is to read or tolerate state written by an older loom; where the code is current behaviour under a legacy name, rename it and reword its doc.

## Goal

The pre-guardian job group records, the relay-less adjudication draft path and the legacy request-id default are deleted; three legacy names (`legacy_disposition`, `RelayMode::Legacy`, the merge-state doc) are renamed or reworded because the behaviour is current.

## Files owned

- `loom/src/git/merge/status.rs`, `loom/src/stage_service/types.rs`
- `loom/src/models/stage/issue_history.rs`, `loom/src/models/stage/issue_history/**`, `loom/src/models/stage/mod.rs`
- `loom/src/host_verify/**`, `loom/src/relay/**`
- `loom/src/orchestrator/adjudication/{prompt,session,session_tests,record,mod}.rs`, `loom/src/orchestrator/adjudication/prompt/tests_golden.rs`
- `loom/src/status/data/{history,rounds,rounds_tests}.rs`
- `loom/src/fs/stage_request/tests/spool.rs` (step 3)
- `loom/src/orchestrator/adjudication/prompt/tests.rs`, `loom/src/orchestrator/signals/adjudication.rs` (step 5)
- `loom/src/commands/stage/{commit,complete_relay,adjudicate,state_relay}.rs`, `loom/src/commands/stage/merge/relay.rs`, `loom/src/commands/stage/contracts/freeze.rs`, `loom/src/commands/stage/tests/complete.rs`
- `loom/src/commands/verify_relay.rs`, `loom/src/commands/verify_relay_tests.rs`
- `loom/src/commands/subagents/native_start.rs`, `loom/src/commands/subagents/native_cli_tests.rs`
- `loom/tests/adjudication_e2e.rs`, `loom/tests/adjudication_e2e/kinds.rs`

## Steps

1. `git/merge/status.rs:24`: `MergeState::Unknown` is reachable today (git ancestry unavailable and no verifiable commit), so keep it. Reword the variant doc to "Cannot determine the merge state: no verifiable completed_commit".

2. `legacy_disposition` becomes `disposition_of_ending`: `issue_history/disposition.rs:35` and its test (`:103`), `models/stage/issue_history.rs:13`, `models/stage/mod.rs:34`, `status/data/history.rs:6,47`, `status/data/rounds.rs:22,119`, comment in `rounds_tests.rs:151`. It classifies the free-text ending of current records, so it stays. Replace its doc with "Classify the free-text ending of an archived issue or dispute round" and rename its test to match.

3. `stage_service/types.rs:72-78`: remove `#[serde(default)]` from `request_id` and reword the doc to "An append identity survives retries." `identity()` stays. Every spool line is written by `QueuedRequest::new`, which sets `request_id`; run `rg -n '"request":' loom/src loom/tests` and confirm no literal parsed as a `QueuedRequest` lacks it (`fs/stage_request/tests/apply.rs:228` carries one). That search cannot find a line serde produces, so also run `rg -n 'serde_json::to_string\(&(block|dispute|freeze)' loom/src/fs/stage_request`: `fs/stage_request/tests/spool.rs` test `blank_lines_are_ignored_not_counted_malformed` writes a bare `StageRequest` as a spool line (`serde_json::to_string(&block("surrounded by blanks"))`), which lacks `request_id` and would be skipped. Rewrite it to `serde_json::to_string(&QueuedRequest::new(block("surrounded by blanks")))` and import `crate::stage_service::QueuedRequest` in that file. Report any other literal that is parsed as a `QueuedRequest` without `request_id`.

4. Pre-guardian job groups (`host_verify`). Delete `report_uncontrolled_groups` and its call in `signals.rs` (`signal_groups`, lines 36-75), `load_uncontrolled_groups` (`store/groups.rs:253-273`), its re-export (`store.rs:245`) and its use in the prune condition (`store.rs:313`), the `retirement-pending.json` file name, and `tests_runner_legacy.rs` with its `mod` line (`mod.rs:97`). Keep `load_groups`, `load_group_anchors`, `append_group` and the test `recovery_does_not_signal_a_reused_or_legacy_group` (it proves a raw group line is never signalled; do not rename it). Reword the docs at `signals.rs:29-30` and `store/groups.rs:220-222` to say a group line that is not a guardian anchor is never signalled.

5. Adjudication draft path. Delete `verdict_draft_file` and the constant `VERDICT_DRAFT_FILENAME` (`adjudication/session.rs:48-56,184-190`, its re-export `mod.rs:112`, its test `session_tests.rs:29`). `prompt.rs` `draft_location(dispute_id)` loses its second parameter (caller `prompt.rs:106-109`, where `KindPromptInput.work_dir` stays: other builders read it) and says: the draft file is `$LOOM_SCRATCH_DIR/verdict-<n>.json`, the only place this session may write it; print the directory with `printf '%s\n' "${LOOM_SCRATCH_DIR:-}"`. Update `prompt/tests_golden.rs:79` and any golden text. The e2e tests call the deleted function: in `tests/adjudication_e2e.rs:167` and `tests/adjudication_e2e/kinds.rs:379` use `work.join(scratch_verdict_file_name(dispute_id))` (public in `loom::orchestrator::adjudication`) as the draft path; `record_verdict` reads any path it is given, and the parent directory already exists (the tests create it with `create_dir_all`, keep that call or drop it as the compiler allows). Fix the import at `adjudication_e2e.rs:14`. `tests/adjudication_e2e.rs` is ledgered (`tests/adjudication_e2e/kinds.rs` has no ledger row): do not add lines to the ledgered file. Two more tests pin the deleted draft path and are yours to rewrite: `orchestrator/adjudication/prompt/tests.rs`, test `build_tells_the_session_how_to_record_the_verdict` (it builds `work.join("disputes/demo/1/verdict.json")` and asserts `p.instructions` contains it; assert that `p.instructions` contains `$LOOM_SCRATCH_DIR/verdict-1.json` instead and drop the `draft` variable), and `orchestrator/signals/adjudication.rs`, the test that asserts `content.contains("verdict.json")` (the signal embeds `prompt::build`; assert `content.contains("$LOOM_SCRATCH_DIR/verdict-")` instead). `rg -n 'verdict\.json' loom/src/orchestrator/adjudication loom/src/orchestrator/signals/adjudication.rs` must print nothing afterward. Reword `record.rs:3` ("in operator mode") and `adjudicate.rs:13,58,64` (the arm `RelayMode::NoScratch | RelayMode::Operator`).

6. `RelayMode::Legacy` becomes `RelayMode::NoScratch`: `LOOM_SESSION_ID` is set and `LOOM_SCRATCH_DIR` is not. The wrapper exports the scratch directory in every session loom starts, but a session whose environment lost it must still refuse host-run commands, so the behaviour stays. Rename in `relay/emit.rs:93-113`, `relay/emit/tests_mode.rs:24-26` (test `legacy_when_scratch_dir_is_absent` becomes `no_scratch_when_scratch_dir_is_absent`), `commands/stage/commit.rs:60,243`, `complete_relay.rs:6,54`, `contracts/freeze.rs:85,109`, `adjudicate.rs:58`, `verify_relay.rs:4,42`, `subagents/native_start.rs:116`, `native_cli_tests.rs:258`, `stage/tests/complete.rs:324`; the constant `LEGACY_REFUSAL` becomes `NO_SCRATCH_REFUSAL` in `verify_relay.rs:25` and `verify_relay_tests.rs:6,13`; reword the comments that say "Legacy and Operator mode" in `commands/stage/merge/relay.rs:16` and `commands/stage/state_relay.rs:4,16` to "NoScratch and Operator mode". In `commands/stage/merge/relay.rs` also rename the closure parameter `legacy` (lines 19, 31, 37 and its call sites) to `direct`, and the tests `relay_mode_writes_exactly_one_empty_payload_ticket_and_never_calls_legacy` and `legacy_mode_never_touches_the_scratch_directory` to `relay_mode_writes_exactly_one_empty_payload_ticket_and_never_calls_the_direct_path` and `no_scratch_mode_never_touches_the_scratch_directory`, and fix the doc at line 15 ("`legacy` is today's `merge_resolved`" becomes "`direct` is today's `merge_resolved`"); in `commands/stage/tests/complete.rs` rename `a_legacy_session_is_refused_and_pointed_at_the_operator_shell` (line 321) to `a_no_scratch_session_is_refused_and_pointed_at_the_operator_shell`; in `commands/subagents/native_cli_tests.rs` rename `start_refusal!(legacy_mode, ...)` (around line 257) to `start_refusal!(no_scratch_mode, ...)`. Check with `rg -n -i 'legacy' <each file>` that no remaining hit names the relay mode. Reword the variant doc to describe the environment, not "a session spawned before the relay upgrade". Messages stay byte-identical.

7. `SessionType::BaseConflict` in `relay/**`. Another unit deletes the variant in this wave and does not own `relay/**`, so you remove every use of it here. `relay/matrix.rs`: every `| SessionType::BaseConflict` alternative and every `SessionType::BaseConflict |` head in the `policy_*` functions (`:71,83,91,100,109,121,132,143,154,163,175`), and the docs at `:27-30` and `:45` that describe a base-conflict session. `relay/emit/session_type.rs`: the `"base_conflict" => Ok(SessionType::BaseConflict)` arm (`:17`), the module doc lines 5-8 that use `base_conflict` as the example (use `merge` or `knowledge`) and the variant in its test list (`:34`). `relay/tests_matrix.rs`: every `SessionType::BaseConflict` list element and tuple row (`:110-140,195,260,282,304,325,345`), with the `[(SessionType, MatrixVerdict); N]` columns shrunk to match. In `relay/tests_matrix.rs` the test `matches_the_full_six_by_nine_writer_matrix` asserts `EXPECTED.len() == 54` with the message `6 session types x 9 kinds`: after the nine `BaseConflict` rows go, the length is 45, the message is `5 session types x 9 kinds` and the test is renamed `matches_the_full_five_by_nine_writer_matrix`. Until the other unit finishes, `cargo check` reports a non-exhaustive match or an unknown variant in the files of that unit; that is expected.

## Traps

- Do not remove `RelayMode::NoScratch`'s behaviour, `MergeState::Unknown`, `handoff` parsing, or anything under `loom/src/handoff/`; another unit edits those.
- `escalation_tests.rs` and `governor_retry_tests.rs` are not yours: the handoff unit rewrites them.
- Step 6: `RelayMode` has three variants after the rename (`Relay`, `NoScratch`, `Operator`); keep every `match` exhaustive and keep every message string byte-identical.
- In `relay/matrix.rs` each `policy_*` function matches every `SessionType` exhaustively. Delete only the `BaseConflict` alternative (step 7); a verdict that was `Refuse` for the remaining kinds stays `Refuse`.
- `prompt/tests_golden.rs` is a golden text: change it only where the draft-path sentence changed.
- Deleting a function can leave an import or helper unused; clippy runs with `-D warnings`.

## Done when

`rg -n --glob '*.rs' 'legacy_disposition|RelayMode::Legacy|LEGACY_REFUSAL|load_uncontrolled_groups|verdict_draft_file' loom/src loom/tests` prints nothing, and `rg -n 'BaseConflict|base_conflict' loom/src/relay` prints nothing.

## Proof

```bash
cargo check --manifest-path loom/Cargo.toml --all-targets
cargo test --manifest-path loom/Cargo.toml --lib relay::
cargo test --manifest-path loom/Cargo.toml --lib models::stage::issue_history
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::adjudication::prompt
cargo test --manifest-path loom/Cargo.toml --lib host_verify::tests_store
```

Files that need a git fixture or tmux (`tests/adjudication_e2e`): compile them with the first command and say in the report that you did not run them. The relay tests need the other unit's variant deletion to compile; if `relay::` fails only on `SessionType::BaseConflict` elsewhere, say so in the report.
