# Plan: Pressure tests without a Codex review, and a plan's statistics in a dialog

Implements: none

## Overview

Four operator reports, one implementation stage.

1. With the `codex` CLI not installed, `loom pressure` exits with "codex binary not found" after creating its work
   directory, `--dry-run` prints a `codex` command that cannot run, and the planning app disables the pressure-test
   offer. A missing Codex pressure skill is not checked by the terminal at all. After this plan a pressure test
   without Codex runs as a Claude-only review and says so in the terminal, the dry run, the app dialog and the
   plan's record.
2. With `codex` installed but its model unavailable to the account, Codex exits without a review, the pipeline still
   starts Claude `/address`, that session is told to stop and change nothing, never writes its completion marker,
   and both drivers wait for it with no timeout. After this plan `/address` does not start when there is no review
   to address, the run records the round as unreviewed by Codex, the terminal names the unavailable model, and the
   completion instruction also covers a command that ends early.
3. On the statistics view a plan's figures open only from its name, as an inline panel below the table, without the
   stage-count pill, archive file name and "Copy summary" of the end-of-plan overview. After this plan a click
   anywhere on a plan's row opens a closable dialog laid out like that overview.
4. The session's last act, `touch -- <marker>`, is an ordinary Bash call in an auto-mode session, and the
   auto-mode classifier sometimes refuses it, which leaves the driver waiting. The terminal grants nothing for it;
   the app grants `Bash(touch <marker>)`, which never matches the command the instruction asks for. After this plan
   exactly that command is allowed before the classifier is asked: by a hook in the terminal, and in the app by the
   permission rule, now rendered from the same function as the instruction.

## Goals

- A pressure test never waits on a session that has nothing to do.
- A missing or unusable Codex degrades a pressure test to what can run, visibly, and the record says what ran.
- A plan's archived statistics open from the statistics view in the end-of-plan overview's layout.
- Non-goals: a timeout on Claude pressure steps; new Codex model fallbacks; a per-plan view in the terminal UI; any
  change to the locked end-of-plan overview beyond sharing its body.

## Decisions

- **D1. Codex availability is one value, read once per run.** `CodexAvailability::detect()`
  (`loom/src/pressure/availability.rs`, new) wraps `find_codex_path` (`loom/src/codex.rs`) and
  `codex_skill_installed` (`loom/src/pressure/codex_run.rs`). The terminal (`loom/src/commands/pressure/mod.rs`,
  `execute`) and the app (`loom/src/plan_server/pressure/options.rs`, `routes.rs`) both read it. A missing binary
  wins over a missing skill. The reason texts are the two the app shows today.
- **D2. Without Codex the run is Claude-only.** `PipelineInput.codex` is false; `plan_steps` then emits, per round,
  the report deletion it emits today and one `Step::Pressure { codex: None }`, then the record and the final report
  cleanup, and no `Address` step: `/address` only folds in the Codex review (`commands/address.md`), and Claude
  `/pressure` edits the plan itself (`commands/pressure.md`). The per-round deletion stays so that a report left by
  an earlier interrupted run is removed, the step list differs from a Codex run only by the missing `Address`, and
  `dry_run_lists_the_record_step` (`loom/tests/pressure_pipeline_contracts.rs`), which runs the built binary and
  wants a deletion before and after the record, passes on a host with or without Codex. Chosen by the operator over
  refusing the run.
- **D3. `/address` runs only when a review exists.** At `Step::Address` (`loom/src/pressure/mod.rs`, `run_step`) the
  pipeline runs `/address` only when the report is a regular file with at least one non-whitespace byte. Otherwise
  it records the round in `missing_rounds` and calls the new
  `PressureDriver::address_skipped(round) -> Result<StepVerdict>`, and `run_step` returns that verdict. This is the
  shared owner of both drivers, so the terminal and the app are fixed together. The test is one function,
  `pub(crate) fn review_present(report: &Path) -> bool` in `loom/src/pressure/mod.rs`, and every place that says
  whether Codex wrote a review uses it: `run_step`, the terminal's `report_codex_review`
  (`loom/src/commands/pressure/terminal.rs`) and the app's `classify` (`loom/src/plan_server/pressure/codex.rs`).
  Both of those test `is_file()` today, so a blank file would be announced as "review written" beside a skipped
  `/address`. `review_present` reads the file in 8 KiB chunks and stops at the first non-whitespace byte (true) or
  at EOF (false): memory stays bounded, and no size limit decides the answer, so a finding after 64 KiB of
  whitespace still counts. A missing path, a directory and a read error are absent.
- **D3a. A Stop is honoured up to the record.** The run commits to recording at `Step::Record`; a Stop accepted
  before it ends the run `Stopped` with no record, as today. The present address step checks for Stop before its
  launch (`loom/src/plan_server/pressure/driver/step.rs`, `address_step`); the skip replaces that check, so the
  app's `address_skipped` publishes the skipped row and then returns `self.stop_verdict(..)` when `self.stopping()`,
  else `StepVerdict::Continue`. The terminal's returns `Continue` (its Stop is Ctrl-C, which ends the process). A
  test in `loom/src/plan_server/pressure/tests/runs.rs`,
  `a_stop_at_a_skipped_address_writes_no_record`, requests Stop while the last round's Codex step runs with a
  Codex that writes no review, and asserts the view ends stopped (no `Recorded` outcome) and the plan's bytes are
  unchanged.
- **D4. The record says what ran.** Codex ran: the present line. Claude-only:
  `- <date>: Claude <model>; <n> round(s), Claude review only (Codex not installed)`. Readers of the section
  (`loom/src/planning/pressure.rs`, `web/src/plan/trace/doc-model.ts`) parse the dated list item only.
- **D5. The completion instruction covers an early end.** `completion_instruction`
  (`loom/src/pressure/instruction.rs`) tells the session to write its marker also when its command stops without
  changes, and `commands/address.md` treats an empty review as missing and still ends the autonomous run. No
  timeout is added: with D3 no driver starts a session whose command tells it to stop. Two strings are pinned so a
  gate can find them: the instruction holds the words `or tells you to stop without changing anything`, and
  `commands/address.md` holds the sentence `An empty review file counts as missing.`
- **D6. The terminal names an unavailable model.** `print_fallbacks` (`loom/src/commands/pressure/terminal.rs`)
  prints its line whenever the candidates are exhausted, one-model families included.
- **D7. The app keeps the offer open.** `PressureOptions` gains `codex_missing: Option<String>`; the two Codex
  entries of `disabled_reason` and the two 409 refusals of `start` are deleted. `StepState` gains `Skipped` for an
  address step that did not run. The web schema is strict, so server, fixtures and schema change together.
- **D8. A plan's statistics open in a closable dialog.** `PlanDialog`
  (`web/src/components/statistics/plan-dialog.tsx`, new) replaces the inline `PlanDetail`. It shares
  `PlanOverviewSections` (body and footer) with the end-of-plan overview, which stays locked. The URL parameter
  `plan` still holds the open plan. No server change: `GET /api/statistics/plans/<id>` already serves the full
  record. Chosen by the operator over keeping the inline panel. Three details are settled here because the tree
  forces them. The dialog is built on `DialogContent` of `web/src/components/ui/dialog.tsx` with
  `showCloseButton={false}`: that component adds its own button named "Close" by default, and a second one beside
  the header's would make every query for the button named "Close" ambiguous. Focus returns to the plan's name
  button through `onCloseAutoFocus` (prevent the default, focus the button), as `web/src/components/help-dialog.tsx`
  does: a click on a row cell leaves focus on the body, and Radix restores focus on unmount after any earlier
  `focus()` call. Radix calls `onCloseAutoFocus` whenever the content unmounts, so Close, Escape, an outside click
  and Back (which clears `plan` in the URL) all pass through it. When the plan's name button is not in the document
  (a deep link to a plan past the first `FIRST_ROWS` rows, or one absent from the selection), focus goes to the
  Plans heading `#st-plans-title`, which gains `tabIndex={-1}`. The present `close` of `plans-table.tsx`, which
  focuses the button before clearing the URL, is deleted. W4's test
  `focus returns to the plan after the dialog closes` (`web/src/components/statistics/plan-dialog.test.tsx`)
  mounts `PlansTable` under a wrapper that holds `params` in state, and asserts the focused element after Close,
  Escape, an outside pointer-down, and a rerender with `plan` set to null (Back), and that a plan whose row is not
  shown returns focus to the Plans heading. The name button keeps no click handler of its own; its click bubbles to the row's handler, which
  sets `plan` to the row's id and never toggles, so one click opens the plan once and Enter or Space on the button
  still opens it.
- **D11. The marker command is allowed before the classifier is asked, by the mechanism each driver has.**
  `marker_command(marker)` (`loom/src/pressure/instruction.rs`) is the one renderer of the command, for the
  instruction and for both grants.
  - **App.** A pressure session's generated settings already carry an allow rule meant for the marker,
    `Bash(touch <marker>)` (`pressure`, `loom/src/plan_session/sandbox/permissions.rs`). The instruction asks for
    `touch -- <marker>`, and a rule without `*` matches one exact command, so the rule has never matched and the
    classifier decided. The rule becomes `format!("Bash({})", crate::pressure::instruction::marker_command(&marker))`.
    An exact allow rule is decided before the auto-mode classifier (Claude Code documentation, permission modes:
    actions matching an allow rule resolve immediately, and narrow rules stay in effect in auto mode). The app's
    PreToolUse guard (`loom/src/plan_session/guard/`) is NOT changed and gets no allow: it is registered for the
    file tools only (`PRE_TOOL_USE_MATCHER`, `loom/src/plan_session/sandbox/mod.rs`), so no Bash call reaches it;
    its module comment states that it only ever denies or stays silent; and `sandbox/assert.rs` refuses any other
    matcher and `sandbox/permissions.rs` any second PreToolUse hook.
  - **Terminal.** The terminal generates no settings file, and its marker sits under the repository root, a path
    that may need shell quoting, which a permission rule cannot be relied on to match. The terminal passes `claude`
    one `--settings` argument, an inline JSON value holding one PreToolUse hook for the `Bash` matcher whose command
    is `<loom binary> hook pressure-marker <marker>`, both paths shell-escaped with `shell_escape::escape` as
    `hook_command` (`loom/src/plan_session/sandbox/mod.rs`) escapes its paths. The loom binary is
    `crate::host_verify::runner::installed_binary(std::env::current_exe()?)`, resolved once in `execute`. The hook
    answers `hookSpecificOutput.permissionDecision: "allow"` only when the tool is `Bash` and
    `is_marker_command(command, marker)` holds, which is true only for the exact text `marker_command(marker)`
    renders, surrounding whitespace aside; for anything else, malformed input included, it prints nothing and exits
    0. Hook entries given through `--settings` merge with the user's and replace none. This follows the recorded fix
    for `loom stage complete` (`doc/loom/knowledge/mistakes/completion-runner-blocks.md`, "The Exact Pinned
    Completion Was Left to the Auto-Mode Classifier"; the code is `pinned_allow`,
    `loom/src/hooks/guard/finish/control_complete/mod.rs`).
  - No second completion route (a Write of the file) is added: a second route is a second thing to keep true.
  - Known limits, which knowledge-distill records as concerns. Claude Code's documentation states that an allow
    rule is decided before the classifier; for a hook's allow on a Bash call it states only that the permission
    prompt is skipped, and this repository's own precedent is the evidence that the classifier is skipped too. A
    host whose settings disable hooks leaves the terminal's marker command to the classifier, as today. An app
    marker path that needs shell quoting may not match its rule; the session directory is under the runtime
    directory, which needs none in practice.
- **D12. The run view says whether the Codex review is part of the run.** `PressureRunView`
  (`loom/src/plan_server/wire/pressure.rs`) gains `codex: bool` (wire `"codex"`), set once when the run is accepted,
  from the availability the start route read. The browser needs it while the run is live: it counts three steps a
  round (`STEPS_PER_ROUND`, `web/src/plan/chat/pressure/steps.ts`), draws a queued Codex stop and a queued address
  stop for every live round (`stopOf`, `web/src/plan/chat/pressure/rail-model.ts`) and holds a round open until its
  address step is `done` (`roundTook`, same file). Without the field a Claude-only run shows two stops queued
  forever and a progress bar that ends at a third. With `codex` false a round is one step, has no Codex or address
  stop, and is over when its `claude_pressure` step is done. With `codex` true a round is also over when its address
  step is `skipped`. `codex_missing` of the options is no substitute: it is detected again at every options fetch
  and can differ from what the run chose at its start. The field travels in every snapshot and broadcast of the
  view, the opening one included, because each carries the whole `PressureRunView`; interruption recovery
  (`recover.rs`) rebuilds no view. The recorded summary (`RecordedSummary`, `web/src/plan/chat/pressure/pressure-done.tsx`)
  heads "Both rounds addressed" / "<n> rounds addressed" only when `codex` is true and every round's
  `claude_address` step is `done`; otherwise it heads "Both rounds reviewed" / "<n> rounds reviewed". W3's test
  `the summary says reviewed when an address step did not run` (beside `pressure-done`'s tests) covers a recorded
  two-round Claude-only run and a two-round Codex run with one skipped address step, and that a run with both
  address steps done still reads "Both rounds addressed".
- **D9. One implementation stage.** The five workers' files are disjoint; no piece needs another merged first
  (stage necessity test Q1 to Q4 all answer no). W1 and W2 share a compile-order dependency only, pinned in the
  common brief. To let both test before they report, W1's first edit is the pinned interface of
  `loom/src/pressure/` (the new `availability.rs`, the trait, `PipelineInput.codex`, `Step::Pressure.codex`,
  `plan_steps`, `RecordLine.codex`), and W2 starts with the wire, the options and the routes and takes the driver
  last.
- **D10. Claude lanes only.** Codex quota was at 90% of its week when the plan was written; confirmed by the
  operator.

## Before running, and other plans

- `loom run` refuses to start while a plan input is uncommitted. Commit this plan and the six files under
  `doc/plans/briefs/pressure-fallback-and-plan-stats/pressure-and-plan-dialog/` first.
- `IN_PROGRESS-PLAN-solo-multi-chat.md` edits `web/src/plan/chat/pressure/` and
  `loom/src/plan_server/pressure/driver*`. Run this plan after it has completed. Its acceptance looks for the test
  title `the pressure dialog says it pauses the open chats` in `web/src/plan`
  (`web/src/plan/chat/pressure/solo-pressure-dialog.test.tsx`): W3 keeps that test, its title and the dialog's pause
  sentence. Its driver pause (`runs.sessions.pause_authoring(PAUSE_REASON)` in `accept`,
  `loom/src/plan_server/pressure/driver.rs`) runs before the Codex path matters; W2 keeps it on the Claude-only
  start, and `a_run_without_codex_starts_no_codex_and_no_address` also asserts that the run paused the open chats
  (as the existing pause test of `loom/src/plan_server/pressure/tests/` asserts it for a Codex run). If that plan
  has not completed when this one starts, the later of the two rebases on the merged tree and reruns
  `cargo test --manifest-path loom/Cargo.toml --lib plan_server::pressure` and the pressure vitest directory.
- Pending plans write files this plan also writes: `PLAN-loom-ui-mods.md` adds a `HookCommands` variant and a
  `dispatch_hook` arm, `PLAN-web-host-graft-followthrough.md` splits `loom/src/cli/dispatch.rs` into new files,
  `PLAN-model-router-hooks.md`, `PLAN-live-test-lane.md` and `PLAN-autonomous-recovery.md` edit `dispatch.rs`, and
  `PLAN-ignored-plan-inputs.md` edits `doc/product/feat-planner/section_11.md`. None consumes a symbol this plan
  changes. Never run this plan beside one of them; whichever runs later works on the merged tree. For that reason
  every edit here is anchored by symbol or sentence: W1 finds the enum with `rg -n 'enum HookCommands' loom/src/cli`
  and the arm with `rg -n 'fn dispatch_hook' loom/src/cli`, and the stage's `files:` lists `loom/src/cli/**`.
- No plan in `doc/plans/` or its archive has built any part of this one: `CodexAvailability`, `address_skipped`,
  `is_marker_command`, `pressure-marker`, `PlanDialog` and `PlanOverviewSections` do not occur in the tree.

## Execution Diagram

```mermaid
graph LR
    pressure-and-plan-dialog --> integration-verify
    integration-verify --> knowledge-distill
```

There is no knowledge-bootstrap stage: the tier-1 knowledge files describe this codebase.

## Stages

### 1. pressure-and-plan-dialog

Five workers in one wave, briefs under
`doc/plans/briefs/pressure-fallback-and-plan-stats/pressure-and-plan-dialog/`:

| Worker | Builds | Tier and why |
| --- | --- | --- |
| W1 | availability, pipeline skip, record line, completion instruction, `/address` text, terminal driver and dry run, the `loom hook pressure-marker` subcommand, the integration tests that implement the driver trait | sonnet: must converge the existing pressure tests in `loom/src` and `loom/tests` |
| W2 | planner options, routes, driver, wire (the run view's `codex` field included), fixtures, the marker allow rule of the session sandbox, server tests | sonnet: the Claude-only step and the fixture-backed run tests need exploration of the driver |
| W3 | pressure dialog, run view, web schema, every reader of the run view under `web/src/plan` | sonnet: UI states and every reader of the step state and of the run view must be found |
| W4 | plan statistics dialog, shared overview sections, plans table, the planner entry's bundle rule | sonnet: dialog accessibility choice and moved tests |
| W5 | README and product sections 01 and 11 | haiku: every edit is written out in the brief |

No worker is expected to run past 30 minutes. The crate builds only once W1's interface and W2's driver are both
in the tree; Decision D9 orders the two so that this happens early, and each brief says how to check alone.

Risk checklist walk:

- Process I/O and lifecycle (area 5): a round without a review, a blank review, a run without Codex. Contracts
  `a-round-without-a-review-skips-address`, `a-blank-review-counts-as-missing`, `a-run-without-codex-is-claude-only`.
- Configuration propagation (area 4): the availability value must reach the dry run and the options. Contracts
  `the-dry-run-says-codex-is-missing`, `a-missing-codex-leaves-the-offer-open`.
- External data (area 7): the browser's strict schema against the server's new fields. Contracts
  `a-missing-codex-leaves-the-dialog-startable`, `a-skipped-address-step-parses`,
  `a-claude-only-run-counts-one-step-a-round`.
- Reachability (area 6): the dialog is mounted by the plans table and opened from a row. Contracts
  `a-plan-opens-in-a-closable-dialog`, `a-click-anywhere-on-a-row-opens-the-plan`.
- Cancellation: a Stop accepted at a skipped address step must still prevent the record (Decision D3a). Named
  test `a_stop_at_a_skipped_address_writes_no_record`.
- Check-then-use (area 8): the review is judged by the pipeline, not by the session it would start. Contract
  `a-written-review-is-addressed` guards the other side.
- Untrusted input (area 1): the hook allows a command a model wrote. Contract
  `only-the-exact-marker-command-is-allowed` rejects a prefix or substring match, a second line and a chained
  command. Contract `the-marker-rule-is-the-instructed-command` holds the app's rule to the instruction's text.
- Filesystem paths: no new parsing or path handling; the plan id reaches the server through the
  existing validated route.

The stage's Rust acceptance names one test filter per module it changes, and the full suite runs once, in
integration-verify, as the repository's plans do. `cargo test --lib pressure` alone would skip the session
sandbox, the hook's CLI surface and the three integration test files this stage edits or depends on.

### Integration Verification

Rebuilds the web bundle, runs the full Rust and web suites, reviews the stage, and proves both features from the
built binary: `loom pressure --dry-run` with no Codex on the path, and the statistics view in a browser where the
sandbox allows one.

### Knowledge Distillation

Rewrites the knowledge sections that describe the pressure prerequisites, the fallback notice and the statistics
plan breakdown to the new truth, and curates the run's memories.

---

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  ratchet_files:
    - loom/maintainability-baseline.txt
    - doc/loom/knowledge/check-baseline.txt
  provision:
    - working_dir: "web"
      command: "test ! -e .npmrc && test ! -L .npmrc && bun install --frozen-lockfile --ignore-scripts --backend=copyfile --config=/dev/null"
  sandbox:
    enabled: true
    auto_allow: true
    filesystem:
      deny_read: ["~/.ssh/**", "~/.aws/**", "~/.config/gcloud/**", "~/.gnupg/**"]
    network:
      allowed_domains: ["crates.io", "index.crates.io", "static.crates.io", "registry.npmjs.org"]
      allow_local_binding: true
      allow_unix_sockets: []
  stages:
    - id: pressure-and-plan-dialog
      name: "Pressure fallback and the plan statistics dialog"
      summary: "A pressure test runs Claude-only when Codex is not installed, skips the address step when Codex leaves no review instead of hanging, and says what happened. On the statistics view, clicking a plan opens its statistics in a dialog laid out like the end-of-plan overview."
      stage_type: standard
      skills: ["loom-rust", "loom-typescript", "loom-react", "loom-frontend-design"]
      implementers: ["claude"]
      subagent_timeout_secs: 1800
      working_dir: "."
      dependencies: []
      description: |
        Fix three pressure-test defects (no Codex, no review, the refused marker command) and replace the statistics view's inline plan breakdown with a dialog, per Decisions D1 to D12 of the plan (doc/plans/PLAN-pressure-fallback-and-plan-stats.md; loom renames it while it runs). doc/plans/briefs/pressure-fallback-and-plan-stats/pressure-and-plan-dialog/common.md holds the pinned interfaces, the design brief and the rules every worker keeps; every worker reads it first.
        Use parallel subagents and skills to maximize performance.
        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker and codex brief. The design brief is the section "Design brief" of common.md; it keeps the design language of web/src/plan/ui/DESIGN.md and web/src/plan/ui/design.css for the planner, and of web/src/index.css, web/src/components/statistics/statistics*.css and web/src/components/plan-overview/plan-overview*.css for the dashboard, and sets no new direction. Verify rendered output at the skill's viewport widths in both themes where the session can launch a browser; where it cannot, record that with loom memory as not verified, never as passed.
        WHERE A BRIEF AND THE PLAN DIFFER, THE PLAN IS RIGHT: tell each worker so in its prompt.
        PATHS: working_dir is the repository root; Rust runs through --manifest-path loom/Cargo.toml, web commands through cd web.
        Territories below are DISJOINT. Workers NEVER spawn subagents. Spawn every row BY AGENT TYPE, ALL in ONE message (W1 to W4 loom-software-engineer, W5 loom-software-developer), each with the fixed prompt plus "Your brief: <path>. Read it in full before anything else." W1 and W2 change one trait from both sides: the crate builds only once W1's interface and W2's driver are both in the tree. ORDER INSIDE THE WAVE (Decision D9; say it in both prompts): W1's FIRST edit is the pinned interface of loom/src/pressure/ (availability.rs, the trait, PipelineInput.codex, Step::Pressure.codex, plan_steps, RecordLine.codex, review_present); W2 starts with the wire, the options, the routes and the sandbox rule and takes the driver last. Each runs its test commands before reporting if the crate builds by then, and otherwise reports the remaining errors with the file each sits in.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | W1 | shared pipeline, record, completion instruction, address command, terminal driver, marker hook subcommand | sonnet | loom/src/pressure/**; loom/src/commands/pressure/**; loom/src/commands/hook/**; loom/src/cli/**; commands/address.md; loom/tests/pressure_pipeline_contracts.rs; loom/tests/pressure_pipeline_contracts/**; loom/src/planning/tests/pressure_tests.rs | common.md | doc/plans/briefs/pressure-fallback-and-plan-stats/pressure-and-plan-dialog/w1-pipeline-and-terminal.md |
        | W2 | planner options, routes, driver, wire, fixtures, marker allow rule | sonnet | loom/src/plan_server/pressure/**; loom/src/plan_server/wire/pressure.rs; loom/src/plan_server/wire/tests_pressure.rs; loom/src/plan_session/sandbox/**; loom/tests/plan_session_sandbox_contracts.rs; web/src/plan/api/fixtures/pressure-options.json; web/src/plan/api/fixtures/pressure-run.json | common.md | doc/plans/briefs/pressure-fallback-and-plan-stats/pressure-and-plan-dialog/w2-planner-server.md |
        | W3 | pressure dialog, run view, web schema, every reader of the run view | sonnet | web/src/plan/** | common.md | doc/plans/briefs/pressure-fallback-and-plan-stats/pressure-and-plan-dialog/w3-pressure-web.md |
        | W4 | plan statistics dialog, shared overview sections, planner bundle rule | sonnet | web/src/components/statistics/**; web/src/components/plan-overview/**; web/src/routes/statistics.test.tsx; web/scripts/bundle-rules.json | common.md | doc/plans/briefs/pressure-fallback-and-plan-stats/pressure-and-plan-dialog/w4-plan-statistics-dialog.md |
        | W5 | README and product sections 01 and 11 | haiku | README.md; doc/product/feat-planner/section_01.md; doc/product/feat-planner/section_11.md | common.md | doc/plans/briefs/pressure-fallback-and-plan-stats/pressure-and-plan-dialog/w5-docs.md |

        NARROWER THAN THE TABLE: under loom/src/cli/ W1 edits only types_pressure.rs, the file declaring enum HookCommands (types_ops.rs today) and the file holding fn dispatch_hook (dispatch.rs today); under web/src/plan/ W3 never edits the two fixtures of W2's row.
        NOT TOUCHED BY ANYONE: loom/src/plan_session/guard/** (Decision D11: the guard stays deny-only and never sees a Bash call) and web/src/routes/statistics.tsx (it already keeps the plan in the URL).
        AFTER THE WAVE (main agent, in order): cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings; the cargo test commands of this stage's acceptance other than the maintainability one; cd web && node_modules/.bin/tsc -b --noEmit; the vitest command of this stage's acceptance. A consumer outside every worker's files that a worker reported (a pin of commands/address.md, a user of the deleted disabled_reason constants, a builder of PipelineInput, RecordLine or the driver trait that the briefs do not name) is fixed by ONE loom-software-engineer fix worker, briefed with the reports. Send every failure, with its output, to ONE loom-software-engineer fix worker (a second failure of the same test goes to loom-senior-software-engineer, briefed with both attempts; never for a visual or CSS fix). Then cargo fmt --manifest-path loom/Cargo.toml --all; cd web && node_modules/.bin/oxfmt; cargo test --manifest-path loom/Cargo.toml --test maintainability; one loom check beside the final review round (loom-code-reviewer). Nobody edits loom/maintainability-baseline.txt by hand: the commit hook tightens its rows and stages it. Do NOT rebuild web/dist; integration-verify does.
        INVARIANTS: (1) no Claude session is started for /address unless the report is a regular file with at least one non-whitespace byte at that moment. (2) Every pressure session a driver starts is told how to end, and its command never tells it to stop without the completion instruction covering that end. (3) A run with Codex present and a review written behaves as before: same steps, same record line, same view. (4) The report is deleted on every exit path it is deleted on today. (5) Codex is never spawned when availability is Missing, and the configuration snapshot and baseline of the app are not written on a Claude-only run. (6) The record line states truthfully whether Codex ran. (7) The end-of-plan overview stays locked: role alertdialog, no close control, Escape and outside events swallowed. (8) The URL parameter plan still opens and closes the plan's statistics, and Back closes it. (9) The planner entry never loads a statistics or plan-overview module: W4 adds "src/components/statistics/**" and "src/components/plan-overview/**" to the forbidModules of plan.html in web/scripts/bundle-rules.json (today they are not there, so nothing enforces it), and integration-verify's bundle-check passes. (10) The terminal's hook allows a Bash command only when it is exactly the session's own marker command and prints nothing for anything else; the app's allow rule is the text Bash(<marker_command(marker)>) for a pressure session and nothing wider; every other command gets the decision it got before; loom/src/plan_session/guard/ is unchanged and the planning sessions' PreToolUse matcher still excludes Bash. (11) Whether a review exists is decided by review_present alone: in the pipeline, in the terminal's report line and in the app's Codex status. (12) A run view's codex field is true exactly when the run was accepted with a Codex path, and never changes during the run. (13) A Claude-only run deletes the report before each round and after the record, as a run with Codex does. (14) A Stop accepted before Step::Record ends the run Stopped with no record, a skipped address step included (Decision D3a): the app's address_skipped returns the stop verdict when stopping. (15) A Claude-only start pauses the open chats exactly as a Codex start does (the pause in accept of loom/src/plan_server/pressure/driver.rs is kept).
        REVIEW FOCUS (paste into the reviewer prompt, with the design brief, the INVARIANTS and INTEGRITY lines): the terminal's hook decides through is_marker_command and never by prefix, substring, first line or pattern; the app's rule is rendered by marker_command and no code in loom/src/plan_session/guard/ changed; the terminal's --settings value is one argv element of valid JSON, built from the same marker path as the instruction, whose hook command shell-escapes the loom binary path and the marker (a path with spaces or quotes survives sh -c); loom hook pressure-marker prints nothing and exits 0 for any other command, another tool or malformed input, and is reachable from the built binary; review_present reads in bounded chunks up to the first non-whitespace byte or EOF (no size cap decides it), treats an unreadable file and a directory as absent, and is the only test of a review's presence in loom/src/pressure, loom/src/commands/pressure and loom/src/plan_server/pressure (no report.is_file() or path.is_file() decides it any more); the terminal and the app implement address_skipped and the None arm of run_pressure, and neither starts Codex on it; the app's address_skipped returns the stop verdict when a Stop was accepted, so no record follows it; a Claude-only start pauses the open chats; RecordedSummary says addressed only when every round's address step is done; the app's Claude-only run writes no configuration snapshot and no baseline and its view carries codex false; rail-model.ts and steps.ts read the run's codex field and count a skipped address step as the end of its round; the terminal's interrupted notice names no Codex review on a Claude-only run; CodexAvailability::detect is called once per terminal run and once per app start, never per round; no caller of find_codex_path or codex_skill_installed is left in loom/src/commands/pressure or loom/src/plan_server/pressure outside that function; the deleted disabled_reason constants and the 409 codes codex_missing and codex_skill_missing have no reader left in loom/src or web/src; fixtures, Rust wire types and the web schema agree; every switch over the step state in web/src/plan has a skipped arm; the plan dialog has exactly one button named Close, closes by Escape, by Close and by an outside click, returns focus to the plan's name button also after a row-cell click opened it and after Back, and to the Plans heading when the plan's row is not shown, and a click on the name button opens the plan once; plan.html's forbidModules in web/scripts/bundle-rules.json name both dashboard directories; PlanOverviewDialog renders PlanOverviewSections and its tests are unedited; plan-detail.tsx is deleted with its CSS; README and section 11 say what the code does; judge each frozen contract against its rejects text.
        INTEGRITY: edits to existing tests are expected in loom/src/pressure/tests.rs and loom/src/pressure/record/ (the driver trait's new method, the Option<&str> argument, RecordLine.codex, plan_steps' new parameter, and test_completion_instruction_workspace_preserves_original_text and test_completion_instruction_plan_session_uses_session_marker_home, whose pinned instruction text gains the early-end sentence of Decision D5; the RecordingDriver's run_pressure is given the report path and writes "1. a finding" to it when its codex argument is Some, so that test_pipeline_two_rounds_driver_call_order and test_record_failure_still_deletes_report_and_returns_error keep their expected call vectors byte for byte: deleting Call::Address from an expected vector is NOT an allowed edit), in loom/src/commands/pressure/tests.rs (render_dry_run takes a DryRun; the clean-exit message; claude_args gains the loom binary parameter and the --settings argument in test_claude_args_shape and the dry-run argv tests; the second test_completion_instruction_workspace_preserves_original_text, which pins the same instruction text as its twin in loom/src/pressure/tests.rs), in loom/tests/pressure_pipeline_contracts.rs and loom/tests/pressure_pipeline_contracts/support.rs (FakeDriver gains address_skipped and the Option<&str> argument, the PipelineInput and RecordLine literals gain codex: true; a test that expected /address after a round without a review now expects the skip, and every other test keeps its expectation by having the FakeDriver write a review), in loom/src/planning/tests/pressure_tests.rs (the RecordLine literal gains codex: true), in loom/src/plan_session/sandbox/tests_kinds.rs, loom/src/plan_session/sandbox/tests_kinds_more.rs and loom/tests/plan_session_sandbox_contracts.rs (the expected marker rule reads Bash(touch -- <marker>): Decision D11), in loom/src/plan_server/pressure/options/tests.rs and loom/src/plan_server/pressure/tests/routes.rs (the offer is no longer disabled and start no longer refused when Codex is missing: Decision D7; codex_skill_missing_precedes_read_only_and_running is renamed a_missing_skill_leaves_read_only_and_running_to_disable and asserts that those two reasons still disable the offer while a missing skill does not), in loom/src/plan_server/pressure/tests.rs and its tests/ directory (every PressureRunView built or expected there gains codex: Decision D12), in loom/src/plan_server/pressure/tests/runs.rs (an_unavailable_codex_model_without_siblings_is_tried_once_and_shown now asserts that no address session starts: Decision D3), in loom/src/plan_server/wire/tests_pressure.rs and web/src/plan/api/schema-pressure.test.ts (the new wire fields), in the tests and test kits under web/src/plan that build a run view or count its steps (each literal gains codex: true; web/src/plan/chat/pressure/steps.test.ts and the rail tests gain the Claude-only and skipped cases: Decision D12), in web/src/components/statistics/plan-detail.test.tsx (deleted; its assertions move to plan-dialog.test.tsx against the dialog) and web/src/components/statistics/plans-table.test.tsx and web/src/routes/statistics.test.tsx (the inline breakdown is a dialog, and the name button loses aria-expanded and aria-controls, so the assertions on aria-expanded in plans-table.test.tsx become assertions on the dialog: Decision D8). Each changed assertion must still assert what the operator sees or what is sent. Any other lost assertion is a defect. The test-integrity events these edits raise are filed together in ONE loom stage dispute-integrity pressure-and-plan-dialog after the final review (copy the ids from loom stage review integrity pressure-and-plan-dialog), with this paragraph as the reason.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER auto-memory.

        CONTRACT SURFACE (the contract session writes these before any code; a contract file holds only contract tests and their private helpers; each test at most 50 lines; Rust files rustfmt-clean, web files oxfmt-clean; every signature below is pinned in common.md under "Pinned interfaces"):
        - loom/src/pressure/fallback_contract_tests.rs is a child module of crate::pressure. It defines its own recording driver implementing the PressureDriver trait as common.md pins it, keeping every call in one ordered list (delete_report records itself and removes the file; run_pressure(round, claude, codex: Option<&str>) records the round and whether codex was Some, and writes the report with the bytes the test chose, or nothing; run_address records the round; address_skipped records the round and returns Ok(StepVerdict::Continue)), and calls crate::pressure::run_pipeline(&mut driver, &PipelineInput { rounds, invocation, report, plan_path, claude_model: "opus", today, codex }). The plan file is a small markdown file in a tempfile::TempDir and the report path a sibling of it, set up as loom/src/pressure/tests.rs sets up test_pipeline_two_rounds_driver_call_order (its input helper and its recording driver). The outcome is PipelineOutcome::Recorded { line }.
        - The same file also calls crate::pressure::instruction::is_marker_command(command: &str, marker: &Path) -> bool, the existing pub(crate) crate::pressure::instruction::marker_command(marker: &Path) -> String, and the existing crate::pressure::completion_instruction(marker: &Path, home: crate::pressure::MarkerHome) -> String.
        - loom/src/commands/pressure/fallback_contract_tests.rs is a child module of crate::commands::pressure. It calls super::render_dry_run(&DryRun { rounds, invocation, report, repo_root, marker, codex_log, models, codex, loom_bin }) (loom_bin: &Path is the loom binary the marker hook names, any absolute path in a test; DryRun is pub(super) or wider and nameable from this module as super::DryRun or through the path the implementer re-exports it at; the contract imports it with use super::*), building PressureModels the way the test_render_dry_run_ tests of loom/src/commands/pressure/tests.rs do, and CodexAvailability with crate::pressure::availability::CodexAvailability::from_parts(None, false) and from_parts(Some(PathBuf::from("/usr/bin/codex")), true). It also calls super::spawn::claude_args(slash: &str, marker: &Path, model: &str, effort: &str, loom_bin: &Path) -> Vec<String> (pub(super)). The expected hook command is computed in the test with shell_escape::escape, a dependency of the crate.
        - NOT A CONTRACT, a named test W1 writes beside the terminal driver's tests (the stage has 16 contracts, the most one stage carries): fallback_lines_names_a_single_unavailable_model, which calls fallback_lines(outcome: &crate::pressure::codex_run::CodexOutcome) -> Vec<String> of loom/src/commands/pressure/terminal.rs with a failed status (std::os::unix::process::ExitStatusExt::from_raw(256)), model_used "gpt-9-x", no notes, tried ["gpt-9-x"] and exhausted true, and asserts that the last line contains "gpt-9-x" and "is not available to this account", and that the same outcome with exhausted false gives no lines. The acceptance looks for the test by name and the scoped test run executes it.
        - loom/src/plan_session/sandbox/fallback_contract_tests.rs is a child module of crate::plan_session::sandbox. It builds the settings of a pressure session the way pressure_whole_json_snapshot of loom/src/plan_session/sandbox/tests_kinds.rs builds them (its Fixture is pub(super) in that file), and reads /permissions/allow of the result.
        - loom/src/plan_server/pressure/options/fallback_contract_tests.rs is a child module of crate::plan_server::pressure::options. It builds the PlanContext and the holder's BrowserId the way loom/src/plan_server/pressure/options/tests.rs builds them for its available case (the call that today passes true, true), and calls super::options_for(&ctx, &browser, &availability).
        - web/src/plan/chat/pressure/contracts/codex-missing.contract.test.tsx: every contract is a top-level it() whose title is exactly its test string; no describe wraps them. It mounts the pressure dialog the way web/src/plan/chat/pressure/pressure-dialog.test.tsx does, with the options of web/src/plan/api/fixtures/pressure-options.json overridden to available true, disabled_reason null and codex_missing "The codex CLI is not installed.", and finds the start button as that test finds it (the button named "Start pressure test"). The helpers of that test file (holderStore, mount, stubFetch) are local to it and exported nowhere: the contract file carries its own copies. Opening the dialog fetches /api/pressure/options again, so the contract's fetch stub must answer with the overridden options, or the refetch puts codex_missing back to the fixture's value. The schema contract parses with the schema web/src/plan/api/schema-pressure.test.ts uses for web/src/plan/api/fixtures/pressure-run.json. The step-count contract calls pressureProgress of web/src/plan/chat/pressure/steps.ts on the fixture's object with fields replaced.
        - web/src/components/statistics/plan-dialog.contract.test.tsx: top-level it() per contract, no describe. It renders PlansTable the way web/src/components/statistics/plans-table.test.tsx does, with a client whose plan() resolves sampleRecord of web/src/components/plan-overview/sample-record.ts or rejects with new StatisticsError(404, "statistics fetch failed: HTTP 404") of web/src/api/statistics.ts, and an onParams spy. The row, view, client and mount helpers of plans-table.test.tsx are local to it: the contract file carries its own copies, built on the exported stats and viewOf of web/src/lib/statistics/test-data and DEFAULT_PARAMS of web/src/lib/statistics/params. Every row of those builders has the same project, so a row is found by its plan name first and the cell inside that row. Queries go through findBy. countsText comes from web/src/components/plan-overview/plan-math.
        The contracts are red at freeze: the trait has no address_skipped, PipelineInput no codex field, DryRun, options_for and is_marker_command do not exist, claude_args takes four arguments, the instruction has no early-end words, the sandbox rule reads "touch <marker>" without "--", the options schema refuses codex_missing, pressureProgress counts three steps a round, and the plan breakdown is an inline section with no dialog role.
      files:
        - "loom/src/pressure/**"
        - "loom/src/commands/pressure/**"
        - "loom/src/commands/hook/**"
        - "loom/src/cli/**"
        - "commands/address.md"
        - "loom/tests/pressure_pipeline_contracts.rs"
        - "loom/tests/pressure_pipeline_contracts/**"
        - "loom/src/planning/tests/pressure_tests.rs"
        - "loom/src/plan_session/sandbox/**"
        - "loom/tests/plan_session_sandbox_contracts.rs"
        - "loom/src/plan_server/pressure/**"
        - "loom/src/plan_server/wire/pressure.rs"
        - "loom/src/plan_server/wire/tests_pressure.rs"
        - "web/src/plan/**"
        - "web/src/components/statistics/**"
        - "web/src/components/plan-overview/**"
        - "web/src/routes/statistics.test.tsx"
        - "web/scripts/bundle-rules.json"
        - "README.md"
        - "doc/product/feat-planner/section_01.md"
        - "doc/product/feat-planner/section_11.md"
        - "loom/maintainability-baseline.txt"
      before_stage:
        - command: "rg -q 'fn options_with_prerequisites' loom/src/plan_server/pressure/options.rs"
          description: "the options seam this stage replaces with options_for is in the tree"
        - command: "test -f web/src/components/statistics/plan-detail.tsx"
          description: "the inline plan breakdown this stage replaces with a dialog is in the tree"
      after_stage:
        - command: "rg -q 'fn address_skipped' loom/src/pressure/mod.rs"
          description: "the driver trait carries the skipped-address notification"
        - command: "test ! -e web/src/components/statistics/plan-detail.tsx"
          description: "the inline plan breakdown is gone"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib pressure"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_session::sandbox::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::hook::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test pressure_pipeline_contracts --test plan_session_sandbox_contracts --test planning_guidance_contracts"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check"
        - command: "cd web && node_modules/.bin/vitest run src/plan/chat src/plan/api src/plan/header src/plan/help src/plan/run src/plan/files src/components/statistics src/components/plan-overview src/routes"
          timeout_secs: 1800
        - "web/node_modules/.bin/markdownlint-cli2 README.md doc/product/feat-planner/section_01.md doc/product/feat-planner/section_11.md"
        - "rg -n 'CODEX_MISSING|CODEX_SKILL_MISSING|codex_skill_missing|options_with_prerequisites' loom/src web/src; test $? -eq 1"
        - "rg -n '\"codex_(skill_)?missing\"' loom/src/plan_server/pressure/routes.rs; test $? -eq 1"
        - "rg -n -e '\\bPlanDetail\\b' -e 'plan-detail' web/src; test $? -eq 1"
        - "rg -q 'fn the_marker_hook_allows_only_the_marker_command' loom/tests/pressure_pipeline_contracts.rs"
        - "rg -q 'fn fallback_lines_names_a_single_unavailable_model' loom/src/commands/pressure"
        - "rg -q 'fn a_run_without_codex_starts_no_codex_and_no_address' loom/src/plan_server/pressure/tests/runs.rs"
        - "rg -q 'fn a_stop_at_a_skipped_address_writes_no_record' loom/src/plan_server/pressure/tests/runs.rs"
        - "rg -q 'fn review_present_finds_a_finding_after_64_kib_of_whitespace' loom/src/pressure"
        - "rg -qF 'focus returns to the plan after the dialog closes' web/src/components/statistics/plan-dialog.test.tsx"
        - "rg -qF 'the summary says reviewed when an address step did not run' web/src/plan/chat/pressure/pressure-done.test.tsx"
        - "rg -qF 'src/components/plan-overview/**' web/scripts/bundle-rules.json"
        - "rg -qF 'An empty review file counts as missing.' commands/address.md"
        - "rg -n 'Requires both the' README.md; test $? -eq 1"
        - "rg -n 'the run fails and shows the codex error' README.md; test $? -eq 1"
        - "rg -qF 'Claude review only (Codex not installed)' README.md"
        - "rg -qF 'Claude review only (Codex not installed)' doc/product/feat-planner/section_01.md"
        - "rg -qF 'does not disable the offer' doc/product/feat-planner/section_11.md"
      artifacts:
        - "loom/src/pressure/availability.rs"
        - "web/src/components/statistics/plan-dialog.tsx"
        - "web/src/components/plan-overview/plan-overview-sections.tsx"
      wiring:
        - source: "loom/src/commands/pressure/mod.rs"
          pattern: "CodexAvailability::detect()"
          literal: true
          description: "execute, which stays in this file, reads Codex availability before the dry run and the run"
        - source: "loom/src/plan_server/pressure/routes.rs"
          pattern: "CodexAvailability::detect()"
          literal: true
          description: "the app's start route reads Codex availability instead of refusing"
        - source: "loom/src/plan_session/sandbox/permissions.rs"
          pattern: "marker_command("
          literal: true
          description: "the app's marker allow rule is rendered by the function that renders the instruction's command"
        - source: "loom/src/commands/hook/*.rs"
          pattern: "is_marker_command("
          literal: true
          description: "the terminal's PreToolUse hook decides through the exact comparison; the built-binary test of loom/tests/pressure_pipeline_contracts.rs proves the subcommand is reachable"
        - source: "loom/src/commands/pressure/spawn.rs"
          pattern: "pressure-marker"
          literal: true
          description: "claude_args builds the settings that register the marker hook; contract the-claude-argv-registers-the-marker-hook proves the argv"
        - source: "loom/src/commands/pressure/terminal.rs"
          pattern: "review_present("
          literal: true
          description: "the terminal's report line uses the pipeline's test of a review"
        - source: "loom/src/plan_server/pressure/codex.rs"
          pattern: "review_present("
          literal: true
          description: "the app's Codex status uses the pipeline's test of a review"
        - source: "loom/src/commands/pressure/terminal.rs"
          pattern: "fallback_lines("
          literal: true
          description: "print_fallbacks prints what fallback_lines renders, so the tested single-model notice reaches the terminal"
        - source: "web/src/components/statistics/plans-table.tsx"
          pattern: "<PlanDialog"
          literal: true
          description: "the plans table mounts the plan statistics dialog"
        - source: "web/src/components/plan-overview/plan-overview-dialog.tsx"
          pattern: "<PlanOverviewSections"
          literal: true
          description: "the end-of-plan overview renders the shared body and footer"
      contracts:
        - id: a-round-without-a-review-skips-address
          file: loom/src/pressure/fallback_contract_tests.rs
          test: pressure::fallback_contract_tests::a_round_without_a_review_skips_address
          scenario: "a recording driver whose run_pressure writes no report, run through run_pipeline with rounds 2 and codex true: run_address is never called, address_skipped is called for round 1 and round 2 in order, and the outcome is Recorded with a line containing 'Codex review missing in round 1, 2'"
          rejects: "a pipeline that still starts /address when the report is absent, so a session told to stop and change nothing never writes its marker and the driver waits forever"
        - id: a-blank-review-counts-as-missing
          file: loom/src/pressure/fallback_contract_tests.rs
          test: pressure::fallback_contract_tests::a_blank_review_counts_as_missing
          scenario: "a recording driver whose run_pressure writes the report as a file holding only spaces and newlines, one round, codex true: run_address is never called and address_skipped is called for round 1"
          rejects: "a pipeline that tests only that the report is a file, so an empty file a failed Codex left starts /address with nothing to address"
        - id: a-written-review-is-addressed
          file: loom/src/pressure/fallback_contract_tests.rs
          test: pressure::fallback_contract_tests::a_written_review_is_addressed
          scenario: "a recording driver whose run_pressure writes the report with the text '1. a finding', one round, codex true: run_pressure received Some codex invocation starting with '$pressure ', run_address is called once for round 1, address_skipped is never called, and the recorded line ends with 'review addressed'"
          rejects: "a pipeline that skips /address always, or that calls address_skipped as well as run_address"
        - id: a-run-without-codex-is-claude-only
          file: loom/src/pressure/fallback_contract_tests.rs
          test: pressure::fallback_contract_tests::a_run_without_codex_is_claude_only
          scenario: "a recording driver, rounds 2, codex false, with a file holding '1. stale' already at the report path: run_pressure is called twice and both times its codex argument is None; run_address and address_skipped are never called; the ordered calls are delete_report, pressure 1, delete_report, pressure 2, delete_report; the report file does not exist afterwards; the recorded line ends with '2 rounds, Claude review only (Codex not installed)' and does not contain ', Codex '"
          rejects: "a pipeline that ignores PipelineInput.codex and hands the driver a Codex invocation it cannot run, a record that names a Codex model or a missing review for a run where Codex was never started, or a Claude-only step list that drops the report deletions and leaves an earlier run's report beside the plan"
        - id: only-the-exact-marker-command-is-allowed
          file: loom/src/pressure/fallback_contract_tests.rs
          test: pressure::fallback_contract_tests::only_the_exact_marker_command_is_allowed
          scenario: "for two markers, the path /w/.loom/work/pressure/claude-1.done and a path holding a space and an apostrophe (/w with space/it's/claude-1.done), is_marker_command is true for marker_command(marker) and for the same text with a leading space and a trailing newline; it is false for that text followed by '; rm -rf x', followed by ' && rm -rf x', followed by a newline and 'rm -rf x', followed by ' /etc/passwd', for 'touch -- ' followed by another path, for marker_command of the other marker, and for the empty string"
          rejects: "a hook that allows any command starting with touch, containing the marker path or whose first line is the marker command, so a session can chain an arbitrary command behind the marker and have it pre-approved"
        - id: the-instruction-names-the-early-end
          file: loom/src/pressure/fallback_contract_tests.rs
          test: pressure::fallback_contract_tests::the_instruction_names_the_early_end
          scenario: "completion_instruction for a marker, for MarkerHome::Workspace and for MarkerHome::PlanSession: each text contains marker_command(marker), the words 'or tells you to stop without changing anything', and the words 'after every subagent has finished'"
          rejects: "an instruction that asks for the marker only when the task is fully complete, so a session whose command ends early never writes it and its driver waits forever"
        - id: the-dry-run-says-codex-is-missing
          file: loom/src/commands/pressure/fallback_contract_tests.rs
          test: commands::pressure::fallback_contract_tests::the_dry_run_says_codex_is_missing
          scenario: "render_dry_run for one round with codex CodexAvailability::from_parts(None, false): the text contains 'The codex CLI is not installed.', 'Claude review only' and '/pressure', and contains none of '$pressure', '/address' and 'Codex report'; the same call with from_parts(Some(path), true) contains '$pressure' and '/address'"
          rejects: "a dry run that never looks for Codex and prints a codex command and an /address step the real run will not execute"
        - id: the-claude-argv-registers-the-marker-hook
          file: loom/src/commands/pressure/fallback_contract_tests.rs
          test: commands::pressure::fallback_contract_tests::the_claude_argv_registers_the_marker_hook
          scenario: "claude_args for the slash '/pressure doc/plans/PLAN-a.md', a marker path holding a space and an apostrophe (/w with space/it's/claude-1.done) and the loom binary '/opt/my tools/loom': the argv holds '--settings' exactly once, the element after it parses as JSON, its hooks.PreToolUse is an array of one entry whose matcher is 'Bash' and whose hooks array holds one entry of type 'command' whose command equals the escaped binary, ' hook pressure-marker ' and the escaped marker joined (each escaped with shell_escape::escape); the last argv element is still the slash"
          rejects: "a hook command built by plain string formatting, which a path with a space or a quote breaks when the shell runs it, a settings value that never reaches the claude argv, or a matcher wider than Bash"
        - id: the-marker-rule-is-the-instructed-command
          file: loom/src/plan_session/sandbox/fallback_contract_tests.rs
          test: plan_session::sandbox::fallback_contract_tests::the_marker_rule_is_the_instructed_command
          scenario: "the settings of a pressure session, built as pressure_whole_json_snapshot builds them: exactly one entry of /permissions/allow starts with 'Bash(touch '; the text between its leading 'Bash(' and its final ')' equals crate::pressure::instruction::marker_command(&session.marker()) and occurs in crate::pressure::completion_instruction(&session.marker(), MarkerHome::PlanSession); /hooks/PreToolUse still has one entry and its matcher does not contain 'Bash'"
          rejects: "the present rule 'Bash(touch <marker>)', which the instructed 'touch -- <marker>' never matches, or a fix that routes Bash calls to the deny-only planning guard"
        - id: a-missing-codex-leaves-the-offer-open
          file: loom/src/plan_server/pressure/options/fallback_contract_tests.rs
          test: plan_server::pressure::options::fallback_contract_tests::a_missing_codex_leaves_the_offer_open
          scenario: "options_for for the holder's browser on a context where the offer is otherwise available: with CodexAvailability::from_parts(None, false) the result has available true, disabled_reason None and codex_missing Some('The codex CLI is not installed.'); with from_parts(Some(path), false) codex_missing is Some of a text that contains 'pressure skill is not installed' and available is true; with from_parts(Some(path), true) codex_missing is None"
          rejects: "options that still disable the offer when Codex is missing, or that report the binary as missing when only the skill is"
        - id: a-missing-codex-leaves-the-dialog-startable
          file: web/src/plan/chat/pressure/contracts/codex-missing.contract.test.tsx
          test: "a missing codex leaves the pressure dialog startable as a Claude-only run"
          scenario: "the pressure dialog mounted with options whose available is true, disabled_reason null and codex_missing 'The codex CLI is not installed.': the text 'The codex CLI is not installed.' and a text matching /Claude review only/ are shown and the start button is enabled; with codex_missing null no text matching /Claude review only/ is shown"
          rejects: "a dialog that ignores codex_missing and promises a second review, or a schema that refuses the options because of the new field so the dialog never opens"
        - id: a-skipped-address-step-parses
          file: web/src/plan/chat/pressure/contracts/codex-missing.contract.test.tsx
          test: "a run view with a skipped address step parses"
          scenario: "the run fixture web/src/plan/api/fixtures/pressure-run.json with one of its steps changed to kind 'claude_address', state 'skipped' and session_id null parses with the run view schema; the same object with state 'bogus' does not parse"
          rejects: "a strict step state enum left without 'skipped', so the browser drops the whole run view the moment the server skips an address step"
        - id: a-claude-only-run-counts-one-step-a-round
          file: web/src/plan/chat/pressure/contracts/codex-missing.contract.test.tsx
          test: "a Claude-only run counts one step a round and queues no Codex or address stop"
          scenario: "the object of web/src/plan/api/fixtures/pressure-run.json with codex false, rounds 2, round 1, ended null and steps replaced by one claude_pressure step of round 1 in state done: pressureProgress gives done 1 and total 2, and the round-1 entry of railRounds has second null and address null; the same object with codex true gives total 6 and a round-1 entry whose second and address are queued stops"
          rejects: "a run view without the codex field, or a rail and a progress count that ignore it, so a Claude-only run shows a Codex review and an address step queued forever and a bar that ends at a third"
        - id: a-plan-opens-in-a-closable-dialog
          file: web/src/components/statistics/plan-dialog.contract.test.tsx
          test: "an open plan shows its statistics in a closable dialog"
          scenario: "PlansTable rendered with params.plan set to a listed plan's id and a client whose plan() resolves sampleRecord: an element with role dialog whose accessible name is sampleRecord.plan_name appears; inside it are the text countsText(sampleRecord), a region named 'Plan statistics', a button named 'Copy summary' and a text starting with 'Saved to'; the document holds exactly one region named 'Plan statistics', exactly one button named 'Close' and no region named 'Plan breakdown'; no element has role alertdialog and no text contains 'This view stays open'; pressing Escape calls onParams with plan null, and so does pressing the button named 'Close'"
          rejects: "the locked end-of-plan overview mounted as it is (no way out, the loom init note), or the inline breakdown section kept under the table"
        - id: a-click-anywhere-on-a-row-opens-the-plan
          file: web/src/components/statistics/plan-dialog.contract.test.tsx
          test: "a click anywhere on a plan row opens that plan"
          scenario: "PlansTable rendered with params.plan null and an onParams spy: the row is found by its plan's name, and clicking the cell of that row that shows the project calls onParams once with plan equal to that row's id; clicking the plan's name button on a fresh render also calls onParams exactly once with that id"
          rejects: "a table where only the name text opens the plan, or a row handler and a button handler that both fire for one click"
        - id: a-plan-gone-from-the-archive-says-so
          file: web/src/components/statistics/plan-dialog.contract.test.tsx
          test: "a plan missing from the archive says so in the dialog"
          scenario: "PlansTable rendered with params.plan set and a client whose plan() rejects with a StatisticsError of status 404: inside an element with role dialog the text 'This plan is no longer in the archive' and a button named 'Close' appear, and no region named 'Plan statistics' is rendered"
          rejects: "a dialog that renders nothing or stays on its loading line when the record cannot be read, leaving no way to close it"

    - id: integration-verify
      name: "Integration Verification"
      summary: "Rebuilds the web bundle, runs the full Rust and web suites, reviews the stage, and proves a Claude-only dry run and the plan statistics dialog from the built binary; what a person still has to confirm with a real Codex account is listed in the run review."
      stage_type: integration-verify
      skills: ["loom-rust", "loom-typescript", "loom-react", "loom-frontend-design"]
      working_dir: "."
      dependencies: ["pressure-and-plan-dialog"]
      description: |
        Final verification of the plan (doc/plans/, the plan whose name ends pressure-fallback-and-plan-stats.md). Verify FUNCTIONAL INTEGRATION; passing tests alone do not prove it. NEVER auto-memory.
        Use parallel subagents and skills to maximize performance.
        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker and codex brief. The design brief is the section "Design brief" of doc/plans/briefs/pressure-fallback-and-plan-stats/pressure-and-plan-dialog/common.md.
        CONTEXT: read the plan's Overview and Decisions, that common.md, loom memory show --all, doc/loom/knowledge/INDEX.md and only the pressure and statistics sections it points to.
        GATES NOT RUN HERE: cargo audit needs the advisory database from github.com, which the sandbox's allowed_domains exclude, and this plan adds no dependency (no manifest or lock file changes), so its result is that of main's CI run, which runs it on every push; scripts/flake-check.sh repeats the quota::, process::, verdict_apply_tests:: and stalled_judge_tests:: filters, none of which this plan touches, and CI runs it too. Record both with loom memory as not run here, never as passed.
        FIRST: cd web && bun run build, so web/dist matches the merged sources, then cargo build --manifest-path loom/Cargo.toml (the binary embeds web/dist); then run loom check integration-verify once. Zero tolerance; nothing is pre-existing. AFTER ANY LATER CHANGE to a file under web/ that is no test, run both builds again before the next check: loom/tests/web_bundle_fresh.rs compares the stamp web/dist/.source-hash, which only bun run build writes, with the sources.
        LOGIC PROBE: before loom check and the reviewers, one logic prober over loom/src/pressure/mod.rs, loom/src/pressure/steps.rs, loom/src/commands/pressure/terminal.rs and loom/src/plan_server/pressure/driver/ with the stage's INVARIANTS 1 to 6 and 10 to 13 (plan stage pressure-and-plan-dialog); its Probe Report goes into the first-round reviewer brief that covers those files.
        CODE REVIEW: spawn parallel loom-code-reviewer subagents: pipeline and drivers (no path starts /address without a review; no path spawns Codex when it is missing; the report is deleted on every exit; a Stop during a Claude-only round writes no record; the app's Claude-only step releases its session; review_present alone decides whether a review exists; the terminal's hook allows only the exact marker command, the app's rule is rendered by marker_command, and loom/src/plan_session/guard/ is unchanged against the stage's base), wire and web (fixtures, Rust types and schema agree; every reader of the step state handles skipped and every reader of the run view its codex field; the dialog's words match the design brief), and the statistics dialog (accessibility: name, focus on open, focus return, Escape, outside click; the locked overview unchanged; the lazy statistics route still loads the plan-overview sheets). Fix every finding with an engineer agent of the tier the fix needs; every finding is fixed or disputed, never deferred. Weigh every pending reviewer suggestion; resolve each implemented one with loom memory resolve <id> --outcome implemented --reason <what changed>.
        FUNCTIONAL (from this session's shell, after the builds): (1) Claude-only dry run: make an empty directory under $TMPDIR and run env CODEX_HOME=<that directory> loom/target/debug/loom pressure --dry-run <a PLAN file under doc/plans> (the dry run needs no claude binary). The empty CODEX_HOME makes the pressure skill missing whether or not the host has the codex binary, so the output must give one of the two reasons of MissingCodex, name the Claude review only, and list no codex command and no /address step. Both dry runs show a --settings argument that names hook pressure-marker. (2) the same command without CODEX_HOME set, on a host with Codex and its pressure skill installed, lists the codex command and the /address step; on a host without them record that with loom memory as not run, never as passed. (3) Marker hook from the built binary: with m=/w/claude-1.done, printf '{"tool_name":"Bash","tool_input":{"command":"touch -- /w/claude-1.done"}}' piped into loom/target/debug/loom hook pressure-marker "$m" prints a JSON object whose hookSpecificOutput.permissionDecision is "allow"; the same with the command "touch -- /w/claude-1.done; id" and with the input "not json" prints nothing; all three exit 0. (4) Statistics dialog: where a browser can launch, start loom/target/debug/loom status --web against a scratch LOOM_HOME holding one archived record: the record is the object at .status.plan_stats of web/src/api/fixtures/plan-stats-snapshot.json (not the whole file), written as stats/plans/<its plan_id>.json under LOOM_HOME, the layout the fixture of loom/src/commands/status/web/tests/statistics.rs writes; the record is dated in the past, so open /statistics?range=all (the default range is the last 30 days and would list no row), and first confirm with curl of /api/statistics that the plan id is listed, so a missing row is told apart from a browser or loopback refusal; then click a plan row away from its name, and check the dialog at the skill's viewport widths in both themes, Escape, Close, outside click, Back and focus return. Where no browser can launch or no loopback bind is allowed, record the refusing output line with loom memory as refused by the sandbox, never as passed. The run review lists, as still to be confirmed by a person: a real loom pressure run with Codex installed and an account that lacks the chosen model (the round continues, /address is skipped, the terminal names the model, the run ends and records the round), the same from the planning app, that the marker command of a real pressure session runs without a permission prompt or a classifier refusal in both drivers, a real Claude-only run on a host without Codex (terminal and app: the app's rail shows one step a round and its progress bar fills), and the statistics dialog in a browser when step 4 was refused.
        Record discoveries to loom memory for knowledge-distill, including every knowledge file contradicted by the tree: loom memory note "stale-knowledge: <file>#<heading> claims X; the tree does Y (file:line). Correction: <text>".
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast"
          timeout_secs: 3600
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo build --manifest-path loom/Cargo.toml && loom/target/debug/loom --version"
          timeout_secs: 1800
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check"
        - command: "cd web && node_modules/.bin/vitest run"
          timeout_secs: 2400
        - command: 'cd web && d=$(mktemp -d "${TMPDIR:-/tmp}/dashboard-dist.XXXXXX") && node_modules/.bin/vite build --outDir "$d" --emptyOutDir --logLevel error && diff -r -x .source-hash "$d" dist && LOOM_BUNDLE_CHECK_DIST="$d" node scripts/bundle-check.mjs'
          timeout_secs: 900
        - "git ls-files '*.md' | rg -v '^doc/plans/' | rg -v '^loom/tests/fixtures/' | xargs web/node_modules/.bin/markdownlint-cli2"
      files:
        - "web/dist/**"
        - "loom/**"
        - "web/src/**"
        - "web/scripts/**"
        - "commands/**"
        - "README.md"
        - "doc/product/feat-planner/**"

    - id: knowledge-distill
      name: "Knowledge Distillation"
      summary: "Rewrites the knowledge on pressure prerequisites, the Codex fallback notice and the statistics plan view to what the tree now does, and records the run's mistakes and decisions."
      stage_type: knowledge-distill
      working_dir: "."
      dependencies: ["integration-verify"]
      description: |
        Curate all stage memories into permanent knowledge; update user docs. NEVER auto-memory.
        SINGLE-AGENT: do NOT spawn subagents; memories are compact summaries; lean on them and keep code spot-reads narrow.
        START with loom memory pending --group; read the plan's Overview and Decisions and the knowledge sections they touch: architecture/remote-control.md (the loom pressure command section: prerequisites, the per-round sequence, the status lines), conventions/model-and-effort-config.md (Codex Model Fallback: what prints when no candidate is available, and that the round continues without /address), stack.md (External Agent Binaries: Codex is optional for loom pressure), architecture/global-statistics.md (Overview and Routes and Access: the plan's statistics open in a dialog, PlanDialog and PlanOverviewSections), concerns/global-statistics-followups.md (the item about the duplicate Totals group in the plan breakdown), architecture/plan-lifecycle-and-fields.md (Finished-Plan Statistics and the Plan Overview: the shared sections component), architecture/planning-session-sandbox.md (the pressure row of the session table and every other mention of the marker rule: it reads Bash(touch -- <marker>), rendered by marker_command; the guard and its matcher are unchanged), architecture/planning-document-model.md and architecture/plan-server.md where they describe the pressure pipeline's steps or the run view (review_present, the Claude-only step list, the run view's codex field, the skipped step state), and mistakes/completion-runner-blocks.md, "The Exact Pinned Completion Was Left to the Auto-Mode Classifier": its Fix line names emit_pinned_allow, which is not in the tree; the code is pinned_allow (loom/src/hooks/guard/finish/control_complete/mod.rs) rendered by pinned_output (loom/src/hooks/guard/entry.rs).
        CORRECTIONS FIRST: apply every stale-knowledge memory in place with loom knowledge replace-section <file> "<heading>" "<body>", never loom knowledge update; confirm no heading got duplicated. Every sentence that says loom pressure requires the codex CLI, that the app disables the offer without Codex, that /address runs without a review, or that names the inline plan breakdown is stale after this plan: rewrite its section to the current truth, with no history words outside the mistakes files.
        Then curate mistakes (prevention rules), patterns, decisions and conventions via loom knowledge update. Record the hang as a mistake (What happened, Why, Prevention, Fix): a pipeline started a session whose command told it to stop while its completion instruction covered only full completion, and the driver waited without a timeout; prevention: a driver that waits on a marker never starts a session whose command can end without it, and the instruction names every end. Record a second mistake: the app's allow rule for the marker read "touch <marker>" while the instruction asked for "touch -- <marker>", so the rule never matched and the classifier decided; prevention: a permission rule for a command a prompt dictates is rendered by the function that renders the prompt's command, and a test compares the two. Record as concerns, each with the condition that would justify it: Claude pressure steps still have no timeout; the session has one completion route, the marker command, allowed by a hook in the terminal and by a rule in the app, with no fallback if the hook does not run (a host that disables hooks) or the rule does not match (an app marker path that needs shell quoting); Claude Code's documentation states that an allow rule is decided before the auto-mode classifier and does not state it for a hook's allow on a Bash call, so the terminal rests on this repository's precedent; the app shows an unavailable model only through the log tail; the terminal UI has no per-plan view of archived statistics; whatever the run review lists as still to be confirmed by a person. TIER ROUTING: about 40 lines or fewer inline in the tier-1 file; larger via loom knowledge update <category>/<slug> with a 2-4 line tier-1 summary plus link.
        Update README sections only if integration-verify left a gap; if nothing more is needed, record why in memory.
        SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its topic, then resolve it promoted, merged or discarded.
        RECEIPTS: every memory taken into knowledge gets loom memory resolve <id> --outcome promoted|merged|discarded|deferred right after the write that used it; finish with loom memory pending --strict.
        LAST, if this stage removed structural issues: loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
        - "loom memory pending --strict"
      files: ["doc/loom/knowledge/**", "README.md", "CONTRIBUTING.md"]
```

<!-- END loom METADATA -->

## Pressure tests

- 2026-12-10: Claude fable, Codex gpt-6.2-astra; 1 round, review addressed
