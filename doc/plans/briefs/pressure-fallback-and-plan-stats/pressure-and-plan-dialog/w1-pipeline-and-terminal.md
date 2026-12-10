# W1: shared pressure pipeline and the terminal driver

Read `common.md` in this directory first. Load the `loom-rust` skill.

## Problem

1. `loom pressure` exits with "codex binary not found" when the `codex` CLI is missing, after creating
   `.loom/work/pressure/`, and never checks Codex's pressure skill. `--dry-run` returns before any lookup and prints a
   `codex` command that cannot run.
2. When Codex runs but writes no review (its model is unavailable to the account: exit 1, classified `Warn`), the
   pipeline still starts `/address`. `commands/address.md` tells that session to stop and change nothing; the
   completion instruction asks for the marker only "when the task is FULLY complete and the plan file is fully
   updated", so the session never writes its marker and the driver waits with no timeout
   (`loom/src/claude/session.rs`, the loop in `run_foreground`).
3. With a one-model family the terminal prints nothing that names the unavailable model: `print_fallbacks`
   (`loom/src/commands/pressure/terminal.rs`) prints its line only when `tried.len() > 1`.

## Files you own

- `loom/src/pressure/**` (new: `loom/src/pressure/availability.rs`)
- `loom/src/commands/pressure/**`
- `loom/src/commands/hook/**`
- under `loom/src/cli/`: `types_pressure.rs`, the file that declares `enum HookCommands` (`types_ops.rs` today; find
  it with `rg -n 'enum HookCommands' loom/src/cli`) and the file that holds `fn dispatch_hook` (`dispatch.rs` today;
  `rg -n 'fn dispatch_hook' loom/src/cli`). Another plan may have moved either since this brief was written.
- `commands/address.md`
- `loom/tests/pressure_pipeline_contracts.rs` and `loom/tests/pressure_pipeline_contracts/**`
- `loom/src/planning/tests/pressure_tests.rs`

`loom/src/plan_server/**` belongs to W2: it implements the same trait and builds `PipelineInput`. Do not edit it.

## Order

Your FIRST edit is the whole pinned interface of `loom/src/pressure/` from `common.md` (`availability.rs` complete,
the trait's new method and argument, `PipelineInput.codex`, `Step::Pressure.codex`, `plan_steps`' parameter,
`RecordLine.codex`, `review_present`), so that W2, who works beside you, compiles against real symbols. Then the
rest.

## What to build

Everything under "Pinned interfaces" of `common.md` for `loom/src/pressure/`, exactly as signed there, plus:

### Pipeline (`loom/src/pressure/mod.rs`, `steps.rs`, `record.rs`)

- `run_step`, `Step::Address`: replace the `report.is_file()` test with `review_present(report)` as `common.md` pins
  it (`pub(crate)`, in `mod.rs`): true only for a regular file with at least one non-whitespace byte (read in 8 KiB
  chunks, stopping at the first non-whitespace byte or EOF, with no size cap; a directory and an unreadable file are
  absent). When false: push the round to `missing_rounds`, return `driver.address_skipped(round)` (its
  `StepVerdict`) without calling `run_address`.
- `plan_steps(.., codex: false)` keeps the `DeleteReport` before each round and drops only `Address` (plan
  Decision D2).
- `Step::Pressure`: pass `codex.as_deref()` to `run_pressure`.
- `write_record`: set `RecordLine.codex` from `input.codex`.
- `RecordLine::render` with `codex == false`:
  `- <date>: Claude <claude_model>; <rounds> round(s), Claude review only (Codex not installed)` (singular "round"
  for 1, as the present line).
- Update the test drivers in `loom/src/pressure/tests.rs` and the record tests for the new trait method, the
  `Option<&str>` and the new field. Keep every existing assertion's meaning. The `RecordingDriver` there writes no
  report today, so after this change `test_pipeline_two_rounds_driver_call_order` and
  `test_record_failure_still_deletes_report_and_returns_error` would lose their `Call::Address` entries. Do NOT edit
  their expected call vectors: give the driver the report path and have its `run_pressure` write `1. a finding`
  there when `codex` is `Some`.
- The same three types are built outside `loom/src/pressure/`, in files you own: `FakeDriver`
  (`loom/tests/pressure_pipeline_contracts/support.rs`, `impl PressureDriver`, and its `RecordLine` literal), the
  `PipelineInput` literal of `loom/tests/pressure_pipeline_contracts.rs`, and the `RecordLine` literal of
  `loom/src/planning/tests/pressure_tests.rs`. Give each `codex: true` and the new trait method. Where a test of
  that integration file expects `/address` after a round whose `FakeDriver` wrote no review, have the driver write
  one, unless the test is about a missing review: that one now expects the skip.
  `dry_run_lists_the_record_step` there runs the built binary; it must pass with and without Codex on the host,
  which the kept per-round deletion gives.

### Completion instruction (`loom/src/pressure/instruction.rs`)

Reword `completion_instruction` so the marker is also written when the session's command ends early. Only its
second sentence changes, to:

```text
When the task is FULLY complete and the plan file is fully updated (after every subagent has finished), or when your command finds nothing to do or tells you to stop without changing anything, your FINAL action MUST be to run exactly this shell command and nothing after it: <marker command>.
```

A frozen contract looks for the words `or tells you to stop without changing anything` and
`after every subagent has finished` in the rendered text. Three tests pin the present text: in
`loom/src/pressure/tests.rs`, `test_completion_instruction_workspace_preserves_original_text` and
`test_completion_instruction_plan_session_uses_session_marker_home`; in `loom/src/commands/pressure/tests.rs`, a
second `test_completion_instruction_workspace_preserves_original_text`. Update their expected text to the new
wording and keep everything else they assert.

### Marker permission (Decision D11)

The auto-mode classifier sometimes refuses the session's `touch -- <marker>`, and the driver then waits forever.

- `is_marker_command` in `loom/src/pressure/instruction.rs`, as `common.md` pins it: compare the trimmed command
  with `marker_command(marker)` for equality.
- A new hook subcommand `loom hook pressure-marker <marker>` beside the existing ones in `loom/src/commands/hook/`
  (a `HookCommands::PressureMarker { marker: PathBuf }` variant and a `dispatch_hook` arm, the way `ReviewerBrief` is
  registered). The file declaring the enum is at 390 of its 400 lines: the variant with its doc comment takes at
  most six lines, and all logic lives in a new `loom/src/commands/hook/pressure_marker.rs`. It reads the PreToolUse
  event JSON on stdin; when `tool_name` is `Bash` and `is_marker_command(tool_input.command, marker)` it prints
  `{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"allow","permissionDecisionReason":"<one sentence>"}}`,
  the shape `pinned_output` (`loom/src/hooks/guard/entry.rs`) prints; for anything else, malformed input included,
  it prints nothing. It always exits 0. `hook` is already in `MACHINE_PROTOCOL_COMMANDS` (`loom/src/main.rs`), so
  stdout carries nothing else.
- `claude_args` (`loom/src/commands/pressure/spawn.rs`) takes the loom binary as `common.md` pins it and adds
  `--settings <json>`: one argv element, built with `serde_json`, of the form
  `{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"<command>"}]}]}}`, where
  `<command>` is `<escape(loom_bin)> hook pressure-marker <escape(marker)>` with `shell_escape::escape` on each
  path (Claude Code runs a hook command through `sh -c`). The slash invocation stays the last element. `--settings`
  accepts an inline JSON string, and hook entries given this way merge with the user's and replace none.
- The loom binary: `execute` resolves it once as
  `crate::host_verify::runner::installed_binary(std::env::current_exe()?)` (`pub(crate)`; it also handles a binary
  replaced on disk under the running process) and hands it to the dry run (`DryRun.loom_bin`) and to
  `TerminalDriver`, which passes it to `run_claude_foreground`. Do not use `loom_binary()` of
  `loom/src/fs/permissions/`: it is private to that module, which is not yours.
- Update `test_claude_args_shape` and the dry-run tests for the new parameter and argument. Add tests beside the
  subcommand: it allows the exact command, and prints nothing for another command, another tool and unparsable
  input. Add to `loom/tests/pressure_pipeline_contracts.rs` the test
  `the_marker_hook_allows_only_the_marker_command`, which runs the built binary (`env!("CARGO_BIN_EXE_loom")`, as
  `run_loom` of its `support.rs` does, plus stdin) as `loom hook pressure-marker <marker>` three times: with the
  exact marker command in a Bash payload (stdout parses as JSON with `permissionDecision` `allow`), with that
  command followed by `; id` (empty stdout) and with `not json` (empty stdout); exit code 0 every time. The stage's
  acceptance looks for that test by name.

### `/address` command (`commands/address.md`)

In the paragraph that begins "IF THAT REVIEW FILE DOES NOT EXIST, STOP", add the sentence
`An empty review file counts as missing.` word for word (the stage's acceptance looks for it), and that after the
reply an autonomous run still ends as its system prompt instructs (it runs the completion command). The file has
one copy: the plugin and the installer embed it (`loom/src/planning/guidance/plugin.rs`,
`loom/src/assets/`), and the two tests that touch it (`loom/tests/planning_guidance_contracts.rs`,
`loom/src/assets/tests/write_assets.rs`) compare copies with the file, never its text, so they need no edit. Report
any other pin you find.

### Terminal driver (`loom/src/commands/pressure/mod.rs`, `terminal.rs`, `spawn.rs`)

- `execute`: call `CodexAvailability::detect()` once, before the dry-run branch. Replace `find_codex_path()?`.
  `TerminalDriver.codex_path` becomes `Option<&Path>`. `PipelineInput.codex` is `availability.path().is_some()`.
- A pure `fn codex_notice(codex: &CodexAvailability) -> Option<String>` returning, for a missing Codex,
  `"<reason> Running the Claude review only: no Codex review and no /address."`. `execute` prints it with the yellow
  `!` marker before the run header; the header's `codex=` part reads `codex=not installed`.
- Dry run: `render_dry_run` takes one struct so it stays under clippy's argument limit:

  ```rust
  pub(super) struct DryRun<'a> {
      pub rounds: u32,
      pub invocation: &'a str,
      pub report: &'a Path,
      pub repo_root: &'a Path,
      pub marker: &'a Path,
      pub codex_log: &'a Path,
      pub models: &'a PressureModels,
      pub codex: &'a CodexAvailability,
      /// The loom binary the marker hook names in the printed claude argv.
      pub loom_bin: &'a Path,
  }
  fn render_dry_run(run: &DryRun<'_>) -> String;
  ```

  `execute` and `render_dry_run` stay in `loom/src/commands/pressure/mod.rs` (a wiring check reads that file); a
  helper module may hold the rendering's parts.

  With a missing Codex the output holds the reason sentence and "Claude review only", lists steps from
  `plan_steps(.., false)`, and prints no `codex` command line, no `/address` line and no "Codex report" or "Codex
  log" header line.
- `run_pressure` with `codex == None`: run `run_claude_foreground` alone; the verdict comes from
  `claude_should_stop`; `codex_model_used` is `None`.
- `address_skipped`: print `! round <n>: Codex wrote no review; /address skipped` and return
  `Ok(StepVerdict::Continue)`. The test drivers' `address_skipped` (`RecordingDriver`, `FakeDriver`) also return
  `Continue`.
- `report_codex_review`: decide with `crate::pressure::review_present(report)` in place of `report.is_file()`, so a
  blank file is not announced as written; the clean-exit-without-review line ends "; /address is skipped" in place
  of "/address will run without it".
- `interrupted_notice`: on a Claude-only run it names no Codex review (drop the clause about the review's path).
- `print_fallbacks`: move the text into the pure `pub(super) fn fallback_lines(outcome: &CodexOutcome) -> Vec<String>`
  that `common.md` pins. When `outcome.exhausted`, whatever `tried.len()` is, it ends with
  `codex: model <tried, comma-separated> is not available to this account; this round has no Codex review (choose another with --codex-model or pressure.codex_model)`.
- `loom/src/cli/types_pressure.rs`: the command's help text says the Codex review is skipped when `codex` or its
  pressure skill is not installed.

### Tests to add (beside the existing ones, never in a contract file)

- `fallback_lines_names_a_single_unavailable_model` (this exact name: the stage's acceptance looks for it):
  `fallback_lines` for an outcome with a failed status
  (`std::os::unix::process::ExitStatusExt::from_raw(256)`), `model_used` "gpt-9-x", no notes, `tried` ["gpt-9-x"]
  and `exhausted` true ends with a line holding "gpt-9-x" and "is not available to this account"; the same outcome
  with `exhausted` false gives no lines.
- `codex_notice` is `None` for `Ready` and names the reason for each `MissingCodex`.
- `review_present`: missing file, empty file, whitespace-only file, a directory at the path, a file with text, and
  `review_present_finds_a_finding_after_64_kib_of_whitespace` (this exact name: the stage's acceptance looks for it;
  70 KiB of spaces and newlines, then `1. a finding`, is present).
- `report_codex_review`: a clean Codex exit that leaves a whitespace-only report prints the no-review line, never
  the written one.
- A terminal-driver test, in the style of `loom/src/commands/pressure/terminal_tests.rs`, that a `None` codex
  starts no Codex process.

## Size notes

`loom/src/commands/pressure/mod.rs` is 270 lines, `terminal.rs` 217, `loom/src/pressure/codex_run.rs` 380, and the
file declaring `HookCommands` 390. `fallback_lines` stays in `terminal.rs` and `execute` and `render_dry_run` in
`mod.rs` (a frozen contract, the plan and a wiring check name them there); put `codex_notice` and the parts of the dry-run
rendering where each file stays under 400 lines; a new `loom/src/commands/pressure/dry_run.rs` is fine.

## Check before reporting

```bash
cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path loom/Cargo.toml --lib pressure
cargo test --manifest-path loom/Cargo.toml --lib commands::hook::
cargo test --manifest-path loom/Cargo.toml --test pressure_pipeline_contracts
cargo fmt --manifest-path loom/Cargo.toml --all
```

`clippy --all-targets` also builds `loom/tests/`, where your `FakeDriver` lives.

The crate compiles only once W2's half is in the tree. If W2 has not finished, run
`cargo check --manifest-path loom/Cargo.toml` and report the errors that sit in `loom/src/plan_server/` as W2's.

## Report

Files changed, the tests added, every pin of `commands/address.md` you found, and anything in `plan_server` that
your signatures break beyond what `common.md` pins.
