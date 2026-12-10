# W2: the planner server's pressure driver and wire

Read `common.md` in this directory first. Load the `loom-rust` skill.

## Problem

The planning app refuses to offer or start a pressure test when the `codex` CLI or its pressure skill is missing
(`loom/src/plan_server/pressure/options.rs`, `first_disabled_reason`; `routes.rs`, `start`). When Codex runs and
leaves no review, the app still starts the `/address` session, which is told to stop and never writes its marker;
`wait_claude` (`loom/src/plan_server/pressure/driver/step.rs`) has no timeout for a Claude step, so the run hangs.

W1 changes the shared pipeline: it never calls `run_address` without a review, calls the new
`PressureDriver::address_skipped(round)`, and passes `codex: None` to `run_pressure` on a Claude-only run. You make
the app's driver, options, routes and wire follow.

## Files you own

- `loom/src/plan_server/pressure/**`
- `loom/src/plan_server/wire/pressure.rs`
- `loom/src/plan_server/wire/tests_pressure.rs`
- `loom/src/plan_session/sandbox/**` and `loom/tests/plan_session_sandbox_contracts.rs` (the marker rule and its pins)
- `web/src/plan/api/fixtures/pressure-options.json`
- `web/src/plan/api/fixtures/pressure-run.json`

`loom/src/pressure/**` and `loom/src/commands/pressure/**` belong to W1; `web/src/plan/api/schema-pressure.ts`
belongs to W3 (your wire test reads it with `include_str!`, so that test passes once W3 has finished).
`loom/src/plan_session/guard/**` is nobody's: do not edit it.

## Order

W1 writes the pinned interface of `loom/src/pressure/` first. Start with the wire, the options, the routes and the
sandbox rule, which need none of it but `CodexAvailability` and `marker_command`, and take the driver last.

## What to build

### Wire (`loom/src/plan_server/wire/pressure.rs`)

As pinned in `common.md`: `PressureOptions.codex_missing: Option<String>`, `StepState::Skipped`,
`PressureRunView.codex: bool`, and the two Codex constants of `disabled_reason` deleted. Update `tests_pressure.rs`
and both fixtures: `pressure-options.json` gains `"codex_missing": null` and `pressure-run.json` gains
`"codex": true`; add no step to `pressure-run.json` unless a test of yours needs one, and remove none. Neither new
field takes `skip_serializing_if`: the fixture tests compare with serde output.

### Options and routes

- `options.rs`: replace `options_with_prerequisites(ctx, browser, codex: bool, skill: bool)` with

  ```rust
  fn options_for(ctx: &PlanContext, browser: &BrowserId, codex: &CodexAvailability) -> PressureOptions
  ```

  `options()` calls it with `CodexAvailability::detect()`. `first_disabled_reason` loses its `codex` and `skill`
  parameters. `codex_missing` is `codex.missing_reason().map(str::to_owned)`.
- `routes.rs`, `start`: delete the two Codex refusals; pass `CodexAvailability::detect().path().map(Path::to_owned)`
  to `accept`. `accept` and `RunEnv.codex_path` (`driver.rs`) become `Option<PathBuf>`.
- Rewrite the existing tests that pinned the refusal (`options/tests.rs`, `tests/routes.rs`:
  `options_say_codex_is_missing_without_codex_on_path`, `options_say_the_skill_is_missing_with_an_empty_codex_home`)
  so they assert the new behaviour: the offer stays available and `codex_missing` carries the reason.
  `options_say_codex_is_missing_without_codex_on_path` returns early, as a pass, on a host with Codex at a system
  path; keep that guard, and make the empty-`CODEX_HOME` test the one that always runs. Rename
  `codex_skill_missing_precedes_read_only_and_running` (`options/tests.rs`) to
  `a_missing_skill_leaves_read_only_and_running_to_disable`: it asserts that those two reasons still disable the
  offer while a missing skill does not. The stage's acceptance finds no `codex_skill_missing` or `CODEX_MISSING` in
  `loom/src`, and no quoted `"codex_missing"` or `"codex_skill_missing"` in `routes.rs`.

### Driver (`driver.rs`, `driver/step.rs`, `view.rs`, `codex.rs`)

- `execute`: `PipelineInput.codex` is `env.codex_path.is_some()`.
- The run view's `codex` is set where the view is created, from `env.codex_path.is_some()`, and never changes
  (every place that builds a `PressureRunView`: `rg -n 'PressureRunView \{' loom/src/plan_server` lists `view.rs`,
  `driver/live.rs` and the `finished` helper of `tests.rs`).
- `classify` (`codex.rs`): decide `ReviewWritten` with `crate::pressure::review_present(&report.path)` in place of
  `report.path.is_file()`, so a blank file reads `NoReview` beside the skipped address step.
- `AppDriver::run_pressure(round, _claude, codex: Option<&str>)`: `Some(skill)` runs the present `pressure_step`;
  `None` runs a Claude-only step: `start_claude`, `wait_claude(&id, &dir, None)`, `end_claude`, and on
  `Waited::Marker` the same release and stop check `address_step` makes, with `codex_model_used: None`. No
  configuration snapshot and no Codex view entry on that path.
- `AppDriver::address_skipped(round)`: publish a `claude_address` step for that round in state `Skipped` (a new
  `RunView::skip_address(round, model, effort)` in `view.rs`; `started_ms` and `ended_ms` both now, no session id).
  It starts no session. Then, as `address_step` did before its launch, it returns `self.stop_verdict(..)` when
  `self.stopping()`, else `StepVerdict::Continue` (plan Decision D3a: a Stop accepted before the record writes no
  record).
- A Claude-only run's `PressureRunView` has no Codex step and no address step.

`driver/step.rs` is 398 lines and `codex.rs` 381: put the Claude-only step in a new file under
`loom/src/plan_server/pressure/driver/` and keep every file under 400 lines.

### Marker permission (Decision D11, `loom/src/plan_session/sandbox/permissions.rs`)

The auto-mode classifier sometimes refuses a pressure session's `touch -- <marker>`. The cause in the app: `pressure`
(`permissions.rs`) grants `Bash(touch <marker>)`, built from `marker.display()`, while the instruction asks for
`touch -- <marker>` (`marker_command`, `loom/src/pressure/instruction.rs`). A rule without `*` matches one exact
command, so this one has never matched.

- Replace that allow entry with `format!("Bash({})", crate::pressure::instruction::marker_command(&marker))` and
  correct the comment above it (it names a function that moved; the command is `marker_command`'s).
  `permissions.rs` is exactly 400 lines: change the two lines in place, spell the path in full and add no `use`
  line.
- Do NOT touch `loom/src/plan_session/guard/`, `PRE_TOOL_USE_MATCHER` or the hook registration: the guard is
  registered for the file tools only, never answers allow, and `sandbox/assert.rs` refuses any other matcher.
  `assert.rs` recognises a pressure session by an allow entry starting `Bash(touch `, which the new text still
  does; update its doc comments and its sample rule to the new spelling.
- Update the three pins of the rule text to `Bash(touch -- <marker>)`: `pressure_whole_json_snapshot`
  (`sandbox/tests_kinds.rs`), the `touch` assertion of `sandbox/tests_kinds_more.rs`, and the `wanted` list of
  `loom/tests/plan_session_sandbox_contracts.rs` (an integration test: it cannot call the `pub(crate)`
  `marker_command`, so it spells the text).
- A frozen contract (`loom/src/plan_session/sandbox/fallback_contract_tests.rs`) holds the rule to the
  instruction's text and the PreToolUse matcher to its present value.

### Tests to add or extend (`loom/src/plan_server/pressure/tests/`)

Use the `Fixture`, the shell-script Codex of `fixtures/codex.sh` and `FakeSessions` as the existing tests do.

- Extend `an_unavailable_codex_model_without_siblings_is_tried_once_and_shown` (`tests/runs.rs`): the run starts no
  `/address` session, its view holds a `claude_address` step in state `Skipped` and `codex: true`, and it still ends
  `Recorded` with a line naming the missing round.
- New, named `a_run_without_codex_starts_no_codex_and_no_address` (`tests/runs.rs`; the stage's acceptance looks
  for the name): a run accepted with no Codex path starts one pressure session per round and no other, its view has
  `codex: false`, no Codex step and no address step, and it ends `Recorded` with a line ending "Claude review only
  (Codex not installed)". It also asserts that nothing Codex-side was written: the fake Codex's `pids` file (it
  appends to it at every spawn, `fixtures/codex.sh`) does not exist, and neither do the configuration snapshot nor
  the baseline that `CodexHalf::start` writes.
- New: a blank report (the fake Codex writes only spaces and a newline) gives a Codex step that does not read
  `ReviewWritten` and a skipped address step.
- New, named `a_stop_at_a_skipped_address_writes_no_record` (`tests/runs.rs`; the acceptance looks for the name):
  one round, a fake Codex that exits cleanly without a review, Stop requested while the Codex step runs; the run
  ends stopped with no `Recorded` outcome, the view's address step reads `skipped`, and the plan file's bytes equal
  those before the run.
- `a_run_without_codex_starts_no_codex_and_no_address` also asserts that the run paused the open chats, as
  `authoring_stays_paused_from_the_claim_to_the_run_end` (`tests/authoring.rs`) does for a Codex run: keep the
  `pause_authoring` call in `accept` (`driver.rs`) on the Claude-only start.
- New: `start` answers 202 with `CODEX_HOME` set to an empty directory (deterministic on every host, unlike hiding
  the binary).

## Check before reporting

```bash
cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path loom/Cargo.toml --lib pressure
cargo test --manifest-path loom/Cargo.toml --lib plan_session::sandbox::
cargo test --manifest-path loom/Cargo.toml --test plan_session_sandbox_contracts
cargo fmt --manifest-path loom/Cargo.toml --all
```

The crate compiles only once W1's half is in the tree; until then use `cargo check` and report errors that sit in
`loom/src/pressure/` or `loom/src/commands/pressure/` as W1's.

## Report

Files changed, tests added or rewritten (name each rewritten assertion and why), and any other consumer of the
deleted constants or of `options_with_prerequisites` you found outside your files.
