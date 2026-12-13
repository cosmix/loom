# Code Quality And Hook Debt

> Debt

## Oversized Rust Units Remain Controlled Debt

Production code has no row in `loom/maintainability-baseline.txt`: the ledger holds only
over-50-line test functions. `loom/tests/maintainability.rs` rejects a new row, growth of an
existing one and a stale one, and CI runs it. A test file has no file-length cap
(`loom/tests/maintainability/scanner.rs::is_test_path`,
[Code Size Limits](../conventions/code-style-and-structure.md)). The 300-line limit on an `impl`
block is a convention nothing measures. The gate walks only the crate's Rust files, so hook
scripts have no enforced cap.

## Hooks Ship Only Through the Embedded-Assets Binary

Remote releases deliver hooks through the embedded-assets binary. `install.sh::main` downloads or builds the binary and then invokes `loom install-assets --skills "$SKILLS_MODE"`. There is no `install_hooks_remote` function or separate per-hook release download. Hook inventory comes from `LOOM_HOOKS` in `loom/src/fs/permissions/constants.rs`, consumed by the asset installer.

## No-Verify Doctrine Block Carries Only a Rust Example

The shared no-verify doctrine is pinned across signals, `loom-hooks/_subagent-preamble.txt`, and the guard refusal. It carries one scoped-command example, using `cargo`; a blocked Python or Go subagent therefore sees a Rust example. Language-specific examples can be appended as hook-local guidance outside the pinned block.

## Hook responsibility boundaries and file sizes

The Bash command guards are built into the binary
([Built-in Guards](../architecture/hook-system.md#built-in-guards-loom-hook-run)). `loom-hooks/credential-guard.sh` exceeds 400 lines. Refactor by responsibility while preserving shell sourcing order and hook registration. `loom_hook_deny_or_warn` (`_read_discipline.sh`) has no caller left in `loom-hooks/*.sh`, and in
`_worktree_policy.sh` neither do `loom_policy_git_tokens`, `loom_policy_git_fallback` and their helpers;
two `_parser_scan.sh` helpers are reached only from `tests/common-token-helpers.sh`.

`loom/src/fs/permissions/constants.rs` embeds hook sources and lists `LOOM_HOOKS`; the hook configuration builder registers invoked hooks, and asset tests check installed inventory. `install.sh` invokes the binary asset installer and has no duplicated `all_hooks` arrays. Add a new embedded helper to the inventory, and register it as an event hook only if it is invoked directly.

## Low-Severity Cleanups Deferred From the Verification Gate

- `delivery::plan_key` falls back to a `default` namespace when a stage file lacks `plan_id`,
  while `commands/context/record_edit::active_plan` and `MergeLifecycle::plan_id` both read
  `config.plan_id()`. They agree today, but a legacy stage file without `plan_id` would file
  delivery records under a different namespace than the graph overlay and dirty paths. Route
  all three through one derivation.

## Context Telemetry Delivery Evidence

`orchestrator/core/stage_telemetry.rs::record_context_telemetry` uses the strict delivery
observer to distinguish an absent record from an unreadable or corrupt ledger. The ordinary
retrieval loader remains tolerant; the observer treats any corrupt ledger row as unavailable.

## Ledger TUI: Tech Debt From the Live-Ledger-Dashboard Plan

- **Apparently unused:** `pub use theme::{StatusColors,
Theme}` (`commands/status/ui/mod.rs`, every consumer imports `ui::theme::Theme` directly) and `pub use
app::TuiApp` (`commands/status/ui/tui/mod.rs`, used only by `run_tui` in the same file).
- **The stage-id path-component check exists in several independent forms.** Rust
  `status/data/sanitize.rs::valid_stage_id` (used by `execution_models_for_stage`) rejects `.`, any `..`
  and characters outside `[A-Za-z0-9._-]`; `commands/memory/handlers/work_dir.rs::validate_stage_id` rejects only
  path separators and `..` (a lone `.` passes); the shell writers use a leading-alphanumeric regex
  (`loom-hooks/_read_discipline.sh`) or an explicit `.`/`..` case
  (`loom-hooks/spawn-guard.sh::record_spawn`) — see mistakes.md for the divergence history. Candidate for one
  shared helper.
- **Model-name display normalization (strip `claude-` prefix, strip trailing `-YYYYMMDD`) is
  implemented twice**: `commands/subagents/table.rs::display_model`/`strip_date_suffix` and
  `status/data/execution_models.rs::normalize_model`. The status/ copy was written
  independently because `commands/subagents/table.rs` sits outside the payload-parity stage's declared files. Worth
  collapsing into one shared helper in a stage that owns both paths.
- **`commands/status/ui/tui/app.rs` is below the 400-line file cap.** Its live daemon reader keeps partial frames
  across idle polls in `daemon/wire.rs`; focused split-frame tests live in `daemon/wire_response_frame_tests.rs`.
  `TuiApp::reconnect_after_read_error` cannot get a
  narrow unit test without mocking a live Unix socket plus a real
  `Terminal<CrosstermBackend<Stdout>>` — `TuiApp` owns both directly with no trait seam — so it is
  covered only by the full build.
- **The ledger footer's error branch has zero test coverage.** `TuiApp.last_error` is wired end to end
  from daemon exit / `Response::Error` through to `panels::render_footer`, but no ledger test ever
  sets it non-`None` (`commands/status/ui/tui/ledger/tests.rs::fixture`, `commands/status/ui/tui/ledger/layout.rs::notice_below_minimum` both pass `None`).

## Memory and Hook Follow-Ups After the Doctrine-Truth Plan

Reviewer suggestions the plan left unimplemented:

- `fs/memory/parser.rs::parse_journal` keeps a `## Summary` branch that no code writes. The no-backward-compatibility rule argues for deleting it.
- `orchestrator/signals/tests_doctrine_commands.rs` scans the signal templates and skills but not `README.md`, `agents/*.md` or `loom-hooks/_subagent-preamble.txt`, which also teach loom commands.
- `fs/plan_lifecycle.rs::archive_run_state_before_done` repeats `archive_state_dir`'s two-line plan-id lookup because it already holds a `WorkDir` and an explicit main root; take a plan-id helper from `fs/memory/archive.rs` if a third caller appears. `archive_state_dir` has no direct test for its derived plan id and main root: the clean and init tests only check that an archive appears, so an archive named `default-<ts>` would pass them.
- `v2_lints/bookends.rs` imports `StageDefinition` and `StageType` on separate lines from `crate::plan::schema`; one `use crate::plan::schema::{StageDefinition, StageType};` matches the test file.

## Execution Graph And Forward Guard Gaps

> recovery sync resets a finished node; macOS forward-guard branches unrun

## Execution Graph: Recovery Sync Resets a Finished Node

`ExecutionGraph::mark_queued` (`loom/src/plan/graph/mod.rs::mark_queued`) refuses a node whose own
status cannot move to `Queued` (`Completed`, `Skipped`, `WaitingForInput`, `MergeConflict`);
`Executing` is allowed for the handoff requeue. `project_stage`
(`loom/src/orchestrator/core/recovery_sync.rs::project_stage`) treats any `mark_queued` error as
`force_status(WaitingForDeps)`, so a stale graph node that is `Completed` or `Skipped` while its
stage file says `Queued` is still reset and later re-promoted by `refresh_ready_status`. The stage
file is authoritative there by design; if the stale-graph case matters, skip the force when the
node is already terminal.

## Pinned Git Gitlink Route Is Unverified

The route is closed in the runner and has its fixtures: `without_gitlink_recursion` (`git/runner.rs`) adds `--ignore-submodules=dirty` behind every global option form, so a pinned or unpinned `git status` or `git diff` starts nothing inside a gitlink (`git/runner/tests.rs`, `git/runner/global_option_tests.rs`). `git stash create` and `git stash push` have no such option, so no loom code path runs them. The cost: uncommitted content inside a gitlink no longer shows in `status`, `diff` or the completion check; a moved gitlink commit still shows.

## Observer Source Uses Path-Only Locate

- `loom/src/verify/review/observer.rs::source` `source()` calls `locate(worktree)` on the given path, not `enclosing_stage`; a subdirectory of a stage worktree would get `WorktreeGit::discovered`. Every current caller passes the worktree root. Open, low.

## Redundant Canonicalize In Observer

- `loom/src/verify/review/observer.rs::checkout_git` canonicalizes again in `enclosing_stage`, and `locate` canonicalizes each ancestor. Correct, redundant syscalls. Open, low.

## Wait Request State After Writeln Failure

- `loom/src/host_verify/wait.rs::request`: a failed `requested` write after `write_state` leaves the request state, so a rerun follows a ticket never relayed until `REQUEST_GRACE` ends. Needs closed stdout to trigger. Open, low.

## Hook Rejects Commands That Name Stage Completion

- The `loom-control-complete` guard rejects any Bash command whose text contains a stage-completion-like phrase, such as a Python heredoc that mentions "complete" near "request" or "stage", or one naming the shell completions subcommand. Put the edit script in a scratch file with the Write tool, or use the Edit tool.
- A subagent Bash command that names `src/commands/stage/complete_relay.rs` is refused as an unpinned `stage complete` call. Read such files with the Read tool.
- `subagent-verify-guard` lets a subagent compile (`cargo check`, `cargo build`, `cargo test --no-run`) but refuses `cargo clippy`, `cargo fmt` (every form, `--check` included), project-wide builds with `--all-targets` and an unfiltered `cargo test`, even when the brief asks for them, and it blocks the whole command line, chained `loom memory` calls included. A worker brief names `rustfmt --check --edition <crate edition>` on the owned files and module-filtered tests.

## Guidance-and-Gate-Output Plan Follow-Ups

Reviewer suggestions and findings the plan left unimplemented, with no fix in the plan.

**Hooks**

- **`post-tool-use.sh` size (Rule 17).** A large addition that would pass 400 lines moves `_loom_main_edit_advisory` into a sourced helper, as `_read_ledger.sh` was split for size; a new embedded helper costs the four hook-registration surfaces (`fs/permissions/constants.rs`, the hook configuration builder, the asset tests, `install.sh`).
- **The advisory's tally is heavier than it needs to be.** It runs three `jq` processes per edit call (agent id, file path, line count), computes the ledger path twice and re-extracts the edited path that the EDIT RECORDING block already extracts. One `jq` call and a shared ledger-path helper would cut the hot-path cost; the recording block needs the `loom` binary and the tally must not, so the extractor cannot simply be shared.
- **Worktree containment is a lexical prefix test.** A symlinked spelling of the worktree never tallies, unlike `is_within` in `worktree-file-guard.sh`, which canonicalizes with `pwd -P`. Risk is low because `terminal/launch/wrapper.rs` canonicalizes `LOOM_WORKTREE_PATH`.
- **The `warned` check and the `warned` append are not locked.** Two parallel main-agent edit calls that both cross the limit can each print the advisory once. Rare duplicate, no data loss.
- **`rejection_reason` (`hooks/guard/finish/control_complete/detect/mod.rs`) tests the unquoted-heredoc pattern first and against the raw command.** A refused command with an inner `cat <<X` inside a quoted body, or a `<<n` shift, reports "quote the delimiter" instead of the real cause (a separator, a relative path, a shell wrapper). Message text only; the refusal is unchanged.
- **`loom-hooks/session-start.sh` opens its re-anchor with "Context was compacted."** even for source `resume`, which template Rule 3b now routes to the same message; the wording could name both.
- **The Rule 14 recipe logs to `${LOOM_SCRATCH_DIR:-${TMPDIR:-/tmp}}/<step>.log`.** With neither variable set that is a predictable name in shared `/tmp` (symlink clobbering on a multi-user host), and Rule 10 forbids reading outside the worktree while the Read tool cannot read scratch ([completion-runner-blocks.md](../mistakes/completion-runner-blocks.md)), so Bash `rg` is the only reader. The template has headroom under `CLAUDE_MD_TEMPLATE_MAX_BYTES`, so a "scratch excepted" clause fits. `skills/loom-debugging/SKILL.md` still shows a `for ...; do cargo test ... 2>&1 | tee /tmp/run || break; done` loop whose `|| break` tests `tee`.
- **A subagent `git rm --cached` has now happened twice** ([subagent-orchestration.md](../mistakes/subagent-orchestration.md)). A rule in the `commit-filter` or `git-add-guard` guard that denies `git rm --cached` and `git restore --staged` for a subagent would replace the brief sentence.

**Doctrine text**

- **Review dimension 3 (`signals/cache/blocks.rs`) hands a reviewer "`loom check` output plus ALL stderr"** while the preamble forbids reviewers from running the gate; nothing tells the orchestrator to pass the check summary and the full-log paths to that reviewer.
- **`ORCHESTRATOR_GATE` says "for each failed criterion"**, which reads as one run per criterion; the repeatable `--criterion <n>` survives only in `README.md` and the CLI help (`commands/verify.rs`). "One run with a repeated `--criterion <n>`" would be exact.
- **The knowledge (bootstrap) stable prefix never carried BLOCK-F**, and template Rule 13 lacks "Filing ends this session" and "Commit before filing". Decide whether bootstrap sessions carry `STAGE_EXIT_RULES`.
- **BLOCK-F's "Commit before filing" and `append_commit_timing_rules` disagree**; see [agent-rule-bending-hardening.md](agent-rule-bending-hardening.md).

**Tests**

- **`tests_guidance_manifest.rs` has gaps.** `RELOCATIONS` has no length assertion while `FROZEN_LINES` is pinned at 40 lines and 21 headings, so deleting an entry together with its home text passes silently. Old template Rule 3's "committing nothing unverified (Rule 4)" has no entry. `the_writing_style_heading_is_still_mandatory` repeats `a_deleted_frozen_heading_fails_the_manifest_check` for a different heading and could fold into one table-driven test.
- **`CLAUDE_MD_TEMPLATE` and `ORCHESTRATION_SKILL` `include_str!` constants are declared in seven test files.** A shared test-constants module would remove it.
- **Go skill triggers.** `skills/loom-golang/SKILL.md` keeps the two-word triggers `go code`, `go test`, `go mod` and `in go` as weight-2 solo qualifiers; an imperative-"go" Rust prompt could hit them. `error` and `sync` are dropped by the indexer's `STOPWORDS` (`skills/keyword_index.rs`). `hooks_skill_trigger_evidence.rs` skips silently when `python3` is missing (`skip_unless_python3`); run the gate with `LOOM_TEST_REQUIRE_SANDBOX_FREE=1` so a skip fails. The Go test fails only when two or more removed bare words return, since one bare hit scores 1 against `MIN_SCORE` 2 (`skill-trigger.sh`); asserting that the built `skill-keywords.json` has no bare key for the ten removed words would catch a single one.

## The Binary Spawn Guard Runs Only in integration-verify

`tests/integration/binary_spawn_guard.rs` fails a test target that spawns the loom binary without scrubbing every `LOOM_*` variable or without joining `SANCTIONED_SPAWNERS`, but no stage gate runs it before integration-verify, so two consecutive plans (checklist-check's contract, plan-server-core's `plan_server_cli.rs` and `plan_server_contracts.rs`, the redesign's owner-watch test `plan_owner_watch_session.rs`) found the failure last ([Plan-Server Delivery](../mistakes/plan-server-delivery.md)). Proposal: have `loom plan verify` warn on a stage whose `files` list a `loom/tests/*.rs` that uses `CARGO_BIN_EXE_loom` and whose acceptance lacks `cargo test --test integration binary_spawn_guard`.

## Proposal: Run the Maintainability Test for Any File Within a Few Lines of a Size Limit

A worker whose one narrow check is a lib filter never runs `tests/maintainability.rs`, so a function grown past 50 lines or a file past 400 is caught only by the stage's full gate; it happened twice ([contract-autonomy-delivery](../mistakes/contract-autonomy-delivery.md#a-workers-one-scoped-check-missed-its-consumers-and-the-maintainability-test), [briefs-and-bug-reports](../mistakes/briefs-and-bug-reports.md#a-workers-compile-signal-never-existed)). Proposal, not built: a PostToolUse or `loom check` pre-step that compares the edited file and function lengths with `loom/maintainability-baseline.txt` and prints the offending function while the worker can still fix it; until then a brief for a function near the limit names `cargo test --manifest-path loom/Cargo.toml --test maintainability` as the worker's check.

## Hook False-Positive Plan Follow-Ups

State after the hook-guards work; the guard behaviour itself is in [Hook System](../architecture/hook-system.md#what-each-changed-guard-decides).

- **Blocks the ledger does not record.** `credential-guard.sh`, `spawn-guard.sh`, `plans-path-guard.sh`, and `stage-terminal-guard.sh` never call `loom_record_block`, so `loom hook blocks` undercounts them. Codex-lane hooks cannot write the ledger at all: their sandbox denies `<repo>/.loom`, and both writers return early on `LOOM_CODEX_FORWARD`. Infrastructure exits are also unrecorded in `worktree-file-guard.sh` (policy-load and `pwd` failures). The ledger records `role: main` for an unknown verdict; recording `unknown` would keep the by-rule main/subagent counts exact. A subject can still carry Unicode bidi format characters (U+202A-202E, U+2066-2069), which `char::is_control` does not replace in `blocks.rs`.
- **A `.git` gitfile in a scratch repository retargets plain git** just as in-worktree git shares refs. The scratch exemption reads repository state at hook time and rejects words naming a `.git` component, but a script or git hook the command runs can still reach elsewhere. The exemption is best-effort; the capsule stays the write boundary. A redirected git segment (`git commit -qm x 2>&1 | tail -3`) never gets the exemption, so a subagent hits a block there.
- **File-guard residuals.** `allow_tmpdir` refuses another session's uuid directory only at depth 2; sibling stages' temp files directly under `/tmp/claude-<uid>` stay readable to the Read tool. `allow_tmpdir` and `allow_tool_results` leave a gap between the hook's check and the harness read (a symlink swapped in by a background process); Bash already reads the target, so no capability is added, but a comment should name it. In `_containment.sh`, `~` expands to the hook's `HOME`, and a git global-option scan in `_worktree_policy.sh` stops at an unlisted option that takes a separate value, hiding a following `-C`.
- **`subagent-verify-guard` gap.** `tsc --noEmit false` is read as tsc with file argument `false` and passes although tsc emits the whole project; only `tsc --noEmit false -p .` is pinned as blocked. `-p`/`--package` counts as scoped (`hooks/guard/verify/matchers/mod.rs::scoped`), so in a one-package project the main agent can run the whole suite through it.
- **`spawn-guard.sh` header is stale.** It says Claude Code discards an `updatedInput` that carries no `permissionDecision`; Claude Code 2.1.319 no longer does.
- **Test and portability gaps.**
  - No gate exercises bash 3.2 for the shell hooks: the `LOOM_HOOK_TEST_BSD=1` run shims only `wc`, `stat` and `date`, and `check-hook-syntax.sh` uses the host `bash -n`. Sourcing `loom-hooks/tests/_bsd_path.sh` from zsh leaves `BASH_SOURCE` empty and installs no shim while tests still pass, so run it from bash.
  - `loom/src/commands/hook/tests_blocks.rs`'s FIFO test would hang until the suite timeout, not fail, if `O_NONBLOCK` regressed; bound it with a thread join. `loom/tests/read_gate_contracts.rs::control_inputs_are_exempt` runs the exemption only against the warn path.
  - `loom-hooks/tests/_fixture_base.sh` leaves an empty `/tmp/claude-<uid>/loom-fixtures/<uuid>` directory after each run.
  - `loom/tests/integration/hooks_subagent_verify_guard.rs` and the guard's helper tests panic when `TMPDIR` contains `claude`, as the Claude Code sandbox's does; run them with `TMPDIR` set to a claude-free writable directory (`$LOOM_SCRATCH_DIR`).
  - `loom-hooks/tests/run-all.sh` cannot run with every `LOOM_*` variable unset from a stage session: the `commit-filter` guard blocks unsetting `LOOM_MAIN_AGENT_PID`.

## Hook Tests That Rebuild PATH Keep Leaking `LOOM_HOOK_PATH`

`LOOM_HOOK_PATH` leaked into a hook test a second time: `loom-hooks/tests/require-jq-advisory.sh` printed `FAIL: expected exit 1 when jq is missing, got 0` from a live stage shell, because `_read_discipline.sh` restores `PATH="${LOOM_HOOK_PATH:-$PATH}"` over the test's `path_without` PATH (it passed in the host job, where the variable is unset). Each new test must remember its own `unset`. Proposal: `loom-hooks/tests/_path_without.sh` unsets `LOOM_HOOK_PATH` itself, or `run-all.sh` runs every test under `env -u LOOM_HOOK_PATH -u LOOM_WORK_DIR -u LOOM_SESSION_ID -u LOOM_STAGE_ID`, so no test can forget. The mistake is in [Hook Tests Inherit the Live Session's Environment](../mistakes/hooks-shell-portability.md#hook-tests-inherit-the-live-sessions-environment-2026-09-19).

## Budget and Routing Followups

- **Rounding.** `budget.rs` prints `{:.0}` (half to even) while `under_pressure` compares the raw
  percent, so 74.6% shows "75% used" with no routing line. Rounding once and comparing the rounded
  value flips the unfrozen `budget_tests.rs:48` case (74.9, 1801 s, false); decide whether the 75%
  threshold applies to the raw or the displayed value first.
- **Future readings.** `fresh()` treats an `observed_at` in the future as fresh indefinitely
  (negative age); `quota/cache.rs` `sanitize` does not clamp it. Only constant routing text is
  affected. Treat `observed_at` beyond now plus a skew as stale.
- **No omission test.** Knowledge and contract signals read the quota cache for a `model_budget`
  they never render (`signals/knowledge.rs:33`), and no test pins that they omit `## Model Budget`.
- **`first_listed()`** (`models/stage/implementers.rs:70`) has only test callers; remove it or mark
  it test-only. `implementer_tests.rs:36,60-64` still names "preference order" in a test name and
  comments; rename to listed-order wording.

## Usage Attribution Limits

- `discovery.rs::filter_stages` matches `ends_with("-worktrees-<stage>")`, so `--stage b` also
  selects the slug of stage `a-b`; reuse `stage_from_project_slug` for one rule.
- With `--all` or no readable work dir `ParentSpawns` holds no stage set, so `.worktrees/foo/loom`
  yields stage `foo-loom`, marked known (`parent_spawns.rs:52`). Leave the stage null when
  `work_dir` is `None`, or document the limit at `:31-35`; revisit if `--all` gains per-repo stage
  lists.
- A transcript from a session started in a worktree subdirectory has slug
  `<repo>--worktrees-<stage>-loom`; the recorded-stage check turns it into no stage. If Claude Code
  maps `_` to `-` in slugs (unverified), `a_b` parses as `a-b`.
- The 10-byte-needle byte-window `contains` in `parent_spawns.rs:125` and `git/hooks.rs:214` is the
  same idiom; share a helper only if a third caller appears.

## Spawn Guard and Hook Fixture Edges

- A non-object `tool_input` makes the `. + {model}` merge in the `"" | general-purpose | claude | Plan)` arm of `spawn-guard.sh` fail; the hook
  exits non-zero and fails open without the sonnet rewrite. Claude Code always sends an object.
- `loom-hooks/tests/_fixture_base.sh:25`: `mkdir -p` in the `/tmp/claude-<uid>` branch has no
  explicit failure check, and inside a command substitution `errexit` may not propagate. Add
  `|| return 1`.
- The prefer-modern-tools hook warns after a `grep` inside `bash -c` has run. A blocking check on
  the wrapper form would stop the recurrence recorded in
  [review-integration-verification](../mistakes/review-integration-verification.md).

## Other Open Observations

- Adjudication prompt builders re-inline the `## Dispute` header: `push_dispute_header`
  (`orchestrator/adjudication/prompt/criterion.rs:310`) exists, but `findings.rs:64`, `impact.rs:66`,
  `integrity.rs:61`, `contract.rs:252` and `freeze_refusal_evidence.rs:62` do not call it.
- The design record for the chat background line (`ui/DESIGN.md`, Chat) was not in this tree to
  check against the widened `waitsOnBackground` condition; compare it when the file is next edited.

- The poll guard's repeat-poll and repeat-watch blocks need `[hooks] deny_enabled = true` (off by default), so they only warn; removing a name from `PRE_TOOL_HOOKS` also drops it from `guard_names()`, so installed rows of it are no longer recognised as loom's.
- Codex 0.177 app-server writes several sqlite files, `tmp/arg0-macos`, `skills/`, `shell_snapshots/` and `installation_id` under `CODEX_HOME` at start and calls `CFPreferencesAppSynchronize`, which under Seatbelt needs the `cfprefsd` mach name and `ipc-posix-shm-read*` rules (`seatbelt_profile.rs`); `sandbox-exec` denials are not in `log show`, so bisect with the ignored probe test.
- Regenerating `web/src/api/fixtures/config.json` needs an absolute in-worktree `REGEN_FIXTURE` path (a `../` path is refused), fails by design on the first run, and then runs again without the variable after `oxfmt`.

## The Retry Silence Report Mirrors `MAX_STALL_RECOVERIES`

`commands/stage/skip_retry_silence.rs` imports `MAX_STALL_RECOVERIES` from the orchestrator, but derives the escalation threshold by probing `never_worked::is_escalation`, because `STALL_ESCALATION_MULTIPLIER` is private to `orchestrator/monitor/stall_line.rs`. A change to that multiplier changes the retry report without a failing test.

## Tests Shell Out to Perl and Python

Rust tests reach other languages for helper programs. Four files under `loom/src/verify/criteria` run `perl`, all in macOS-only tests: three by absolute path (`confine_seatbelt_tests.rs`, `confine_seatbelt_loopback_tests.rs`, `confine_stage_cache_tests.rs`) and `confine_seatbelt_signal_tests.rs` by bare name. Five `.rs` files spawn `python3` (three integration tests of `loom-hooks/skill-trigger.sh`, which is itself Python, plus `confine_warm_cache_tests.rs` and `stage_cache/toolchain_tests/python.rs`). Each language adds an interpreter the test host and the sandbox must provide (macOS `/usr/bin/python3` is an xcrun shim). A probe that needs a real process inside a boundary can re-run the test binary itself instead (`std::env::current_exe()` with a hidden mode), as `escapees_tests.rs`, `confine_host_tests.rs` and `process/host_job_lane_tests.rs` do. Open: migrate the remaining Perl helpers on a macOS host.

## Hook Proposals From Recurring Orchestrator Mistakes

Two mistakes recurred across plans, so they get a mechanical guard proposal instead of another paragraph.

- **Editing the tree while `loom-code-reviewer` runs** ([first record](../mistakes/planner-follow-ups-delivery.md#editing-a-file-while-the-code-reviewer-ran-skipped-its-round), again in `open-github-issues`: four reviewers each ended as `review_harvest_failed.worktree_changed`, no round was recorded, and the findings had to be carried into the fix brief by hand; again in the gate-pass-reuse plan, where the writer was a functional test worker). The review hook binds a round to the tree fingerprint at spawn. Proposal: a PreToolUse guard that refuses `Edit` and `Write` while a `loom-code-reviewer` of the stage has not returned, and refuses a reviewer spawn while a writing worker is out, naming the outstanding agent; `loom check` failures are fixed before spawning.
- **A Bash command whose text holds both `stage` and `complete` is refused as an unpinned completion** ([first record](../mistakes/codex-worker-briefing.md#verification-loops-hid-the-tool-they-called), again twice in `open-github-issues`: a Python heredoc mentioning `completed_stages`, an inline script mentioning `stageCounts(record).completed`, and an edit script about plan completion; twice in the gate-pass-reuse plan: probe source in a heredoc and a script that quoted the command while distilling). The text scan in the `loom-control-complete` guard cannot tell prose from a command. Proposal: scan only the command's first word and arguments for the exact `loom stage complete` shape, never heredoc bodies or quoted script text. Until then read file ranges with the Read tool, and write edit scripts with the Write tool to the scratch directory before running them.

- **Briefs name commands the subagent guard refuses** (recurrence of [codex-worker-briefing](../mistakes/codex-worker-briefing.md#briefs-named-project-wide-commands-the-subagent-guard-blocks-and-the-wrong-edition-2026-12-02)): `cargo fmt --all`, `cargo check` or `fmt` with `--manifest-path`, and chains of lint and format. Proposal: have `loom plan verify` scan worker briefs for commands the guard would refuse; until then a brief asks for `rustfmt --edition 2021 <files>` plus separate build and scoped test calls, and leaves project-wide lint to the main agent.
- **Native Codex units cannot create a here-document temp file** in some stages (`operation not permitted`), so a brief that needs a scratch script produces no edits (seen in three stages). Proposal: probe `TMPDIR` writability before admitting a unit; until then brief Codex with direct file edits.
- **`loom stage verdict` refused with "mismatched Claude evidence: no exact SubagentStart row"** although every worker had handed back, twice; the refusal tells the session to end its turn so the daemon replaces it. Cause not traced.
- `loom stage review status | head` panics with "failed printing to stdout: Broken pipe".

## Efficiency-Plan Debt: Hook File Size, Unwired False Positives, Baseline Pressure

- **The stage-completion unwired-file detector uses the resolved source graph.**
  `verify/wiring_detection.rs` inspects resolved edges, marks missing or incomplete graph
  evidence uncertain, and excludes conventional test paths. `#[path]` support depends on graph
  extraction and resolution; any remaining false positive needs a current fixture with its graph
  evidence. It is not a grep of importable names in `mod.rs`.
- **Two masked-exit shapes are still misjudged** (`plan/schema/validation/criterion_hazards/masked_exit.rs`): `cargo build && (cargo test ||
true)` is flagged although a failing build still fails it, and `cmd || true 2>/dev/null` is not flagged. Both are rare;
  they are recorded in [plan-lifecycle-and-fields](../architecture/plan-lifecycle-and-fields.md).
- **Test-integrity move detection misses two shapes** (`verify/integrity/moves_collect.rs`, `edits.rs`):
  a destination declared under `cfg(all(test, target_os|unix))` or behind two `#[path]` hops, and a
  test file declared by a parent-directory file. A byte-identical move then raises TI-edit and needs
  a `loom stage dispute-integrity` filing. Fix: resolve declaring files from the parent directory and
  accept platform-gated declarations.

## Non-Serial Tests Race Process-Wide State Their Serial Siblings Rewrite

`serial_test` orders a `#[serial]` test only against other `#[serial]` tests. `verify::criteria::confine::host::seatbelt::provision_tests::provisioning_denies_the_stage_roots_and_the_scratch_base` failed once under the full suite because `provision_network_rules` reads `HOME` (`confine_seatbelt.rs`) and the test reads it again (`confine_provision_tests.rs`) while serial tests repoint it (`test_cache_env.rs`, `scratch_home.rs`); marking the reader `#[serial_test::serial]` fixed it. This is the third instance of the pattern in [test-concurrency-and-fixtures](../mistakes/test-concurrency-and-fixtures.md#a-non-serial-test-read-an-env-var-a-serial-sibling-mutates-2026-09-03). Proposal: a `loom plan verify` or lint check that lists every test reading `HOME`, `PATH` or `LOOM_HOME` outside `#[serial]` in a binary where a `#[serial]` test sets it, so the fix is not found one flaky run at a time.

## Fixture-Replay Test Helper Leftovers

Reviewer suggestions on `plan_session/bridge/fixture_replay.rs` and its tests, left open because none is a defect: `consumed()` at `tests_background.rs:34` is redundant after the `wait_until` on both tasks (harmless, kept for symmetry); `consumed()` proves spool application only, so a test asserting transcript-derived state right after it (for example the agent steps at `tests_background.rs:57`) can race; the per-`received_at` count match over-counts for two same-millisecond lines that differ only outside the payload. Revisit when a test asserts on transcript state straight after `consumed()`.

## Built-In Guard Gaps

Unfixed review suggestions on `loom/src/hooks/guard/` and `loom/src/parser/shell_lex/`. The guards are best effort; the sandbox is the write boundary.

**Commands the guards do not see or misread**

- Substitutions in an unquoted heredoc body run in bash and no guard parses them (`shell_lex/command.rs`).
- Newlines after `[[`, `&&` and `||` inside `[[ .. ]]` are legal bash; ending the conditional there turns a later `<` or `>` into a redirection (`shell_lex/syntax.rs`).
- Inside `$(..)` the `[[ $c =~ ^(a|b)$ ]]` alternation yields `a` and `b` as commands, which `subagent-verify-guard` may block; marking commands found inside a conditional would let guards skip them.
- `eval \git commit` or `eval g''it commit` passes the isolation-bypass check because the match is on raw words (`git/commit_filter/mod.rs`); matching on word values and refusing `eval` with expanding arguments would close it.
- `git-add-guard` matches only exact `--all` and `-A` bundles; git also accepts `--al`, `--no-ignore-removal`, and `./` is not treated like `.` (`git/git_add.rs`).
- `loom-control-complete` skips only `NAME=` and `env` before the command word (`finish/control_complete/detect/mod.rs`), so `time`, `nohup`, `exec` or `timeout N` before `loom stage complete` goes undetected; `loom-control-subagents` handles them.
- `poll-guard` classifies only `cat`, `head`, `tail` and `sed -n`; `nl`, `less`, `awk` and `$PWD/` paths pass, and `tail -n +1 f` or `head -n -0 f` read as ranges (`discipline/poll_guard/reads.rs`).

**Valid commands the guards refuse**

- `if !(cmd); then` is refused as ambiguous although extglob is off by default; the message should suggest `! (cmd)`.
- `$'..'` inside `"${..}"` is refused even without a backslash (`shell_lex/expand.rs`).
- A lexer refusal blocks only a `Blocking` guard whose needles the command names (`guard/registry/interest.rs`, `entry.rs::refuse_unparsed`); `worktree-isolation`, `poll-guard`, `prefer-modern-tools` and `graph-answer` allow an unparsed command.
- `sh -c` and `env -S` scripts parse up to 4 levels and 131072 bytes (`parser/shell_lex/parse.rs`); past that the script is refused.
- `echo "${PATH//:/$'\n'}"` and `echo "${x//'$('/')'}"` are refused as ambiguous, and a heredoc body in a process substitution holding only `$HOME` or `(x)` is refused although bash runs it (`shell_lex/{expand,quoted,heredoc}.rs`); a multi-line `<(..)` or `$(..)` holding a `case` pattern without `(` is refused, which bash 4+ accepts (`shell_lex/{syntax,bash32}.rs`).
- A quoted array subscript `a['$(cmd)']=1`, bash 5.3 `${ cmd; }`, and an escaped substitution inside arithmetic (`$(( a[\$(cmd)] ))`) are not reported (`shell_lex/expand.rs`).
- A glob passed to a wrapper as the command (`exec @(echo) x`, `command !(x) y`, `exec g?t`) parses as an argument; `ParseError::ExtglobCommand` covers only a glob in command position.
- `control_subagents/detect.rs` needs `loom` in the raw text on the unparsed path while the parsed path blocks a relative binary of any name.
- The `bash_differential_tests.rs` `agrees` helper passes when bash prints nothing, and only bash 3.2 behaviour was confirmed locally; CI's bash 5 has not been compared on the `#` inside `<(` cases.

**Hardening and tests**

- `session_ledger.rs` sets permissions by path after an `O_NOFOLLOW` open, `read_regular` opens without `O_NOFOLLOW`, and `private_dir` accepts a directory another user created under `/tmp/loom-<kind>/`.
- No test pins the deadline expiry's tag, ledger row and exit status (`guard/entry.rs::overran`).
- Only `git-add-guard`'s and the advisory registry rows are pinned; one table test over `registry::names()` would pin `on_bad_payload` and `requires_env` for the rest.
- Registrations name the absolute binary path; a moved or deleted binary makes every guard exit 127, which does not block. `loom repair` or session start could check that the registered path exists.
- Fail-closed errors the shell hooks printed untagged now carry `[<guard>/control-error]` and write a ledger row; no reader parses the untagged form.
- Several guard files are under 60 lines (`tools/modern_tools/warnings.rs`, `isolation/worktree_isolation/{cross_worktree,main_checkout}.rs`, `paths/git_target/command.rs`) and could merge into their parents. `loom-hooks/_read_discipline.sh` has overlong comment lines to rewrap.

## macOS-Gated Code Was Type-Checked From Linux Only

Code under `cfg(target_os = "macos")` moved or edited by the code-quality remediation was linted from Linux for `aarch64-apple-darwin` and never executed:

- `os_confine/{mod,developer_tools,scratch,roots}.rs`, `os_confine/scratch/{reclaim,removable,linked_home}.rs`
- `verify/criteria/{mod,confine_host,confine_seatbelt}.rs`
- `native_worker/boundary/macos_spec.rs`, `native_worker/supervisor/{mod,teardown}.rs`

Not proven: `sandbox-exec` accepting the criteria profile with its twin and data-volume spellings, the macOS-only `confine_seatbelt` test modules, the macOS branches of `stage_cache` contract tests, and cache identity under a real `/private/var` scratch.

**Before a release is cut from the merged branch**, the macOS CI jobs must pass on it: `test-macos` of `.github/workflows/nightly.yml` (dispatch with `gh workflow run nightly.yml --ref <branch> -f jobs=macos`), and `lint-macos` and `hooks-macos` of `.github/workflows/ci.yml`. The tests that skip without `LOOM_TEST_REQUIRE_SANDBOX_FREE=1`, `bun run test:browser` and the `Web dashboard` and `Hook syntax` jobs are not covered by a stage run either.

## Remediation Cleanups Left Open

Reviewer suggestions with no behaviour at stake.

- `orchestrator/core/event_handler/session_dispatch.rs`: `handle_session_silence_event` is a third dispatcher whose nested `unreachable!` arms panic if an outer pattern and an inner match drift.
- Duplicates: `sorted_by_level` and level counts (`commands/status/render/graph.rs`, `commands/graph/tree.rs`); `push_assignment` (`signals/knowledge.rs`, `format/sections/dynamic.rs`); the file and function limit filter (`tests/maintainability/{scanner,baseline}.rs`); `native_worker/ids.rs::validate_stage_id` repeats `validate_id`'s checks to keep its error variants.
- `native_worker/supervisor/teardown.rs::retire_mac` can be private; `commands/subagents/render.rs::append_missing_summaries` lost its summary doc; `models/stage/defaults.rs` group comments mislabel fields; `fs/work_integrity.rs` repeats the `.loom/work` display literal.
- The test filename `web/src/plan/chat/offer-handlers.test.ts` still names a deleted module.
- `fs/permissions/hooks/ownership.rs` has a binding that can be one expression; `sandbox/settings.rs::generate_settings_json` has no production caller.
- `models/stage/mod.rs` holds the status transitions that would sit better in a child file; `fs/stage_loading.rs` builds with `Default` plus `copy_shared_stage_fields!`, so a field missing from the macro silently takes its default and only the round-trip test catches it.
- `fs/knowledge/dir.rs::refresh_index` warns "the content was written" when `sync` or `bootstrap` call it; `commands/knowledge/bootstrap/mod.rs` lost rationale comments (why a symlinked `.loom` is refused); the `INDEX.md`-exists guard in `commands/knowledge/check.rs` and `verify/completion/knowledge.rs` serves a layout that is gone.
- `fs/permissions/state_root.rs` still strips deny rules older loom versions wrote, an exception to the no-compatibility rule to keep or remove.
- `.gitignore` and `git-add-guard` no longer cover `.work`, so a leftover `.work/admin.token` (stale) can be staged; operators should delete leftover `.work/` directories.
- Test gaps: `git/worktree/main_identity_tests.rs` asserts only `is_ok()` for the discovered pair; `daemon/server/dispute_kinds_tests.rs` no longer covers the socket serve path; `tests/integration/hooks_skill_trigger_evidence.rs` still names `skill_index.rs` in a message; `signals/tests_doctrine_waiting.rs` lets a pinned phrase and its test constant change together; `verify/criteria/confine_host_tests.rs` copies the whole test binary per run (a hard link would do); `escapees_tests.rs` starts the full debug binary inside a 1 s criterion timeout, so confirm its two timeout tests run without `SKIP`.

## Proposals From Recurred Mistakes: Rustdoc, Removed Tests, Repeated Full Checks

- **A private intra-doc link in a public doc comment** failed the commit hook a third time ([verification-v2](../mistakes/verification-v2-delivery.md)). Proposal: `loom check --static` runs `RUSTDOCFLAGS='-D warnings' cargo doc --no-deps` for Rust stages, or the generated fix brief names it whenever the diff touches doc comments.
- **A fix that removes a function took its tests with it**, because the brief said "never delete a test" and nothing about tests of removed code ([earlier](../mistakes/planner-review-fixes.md#removing-a-page-removed-tests-of-behaviour-it-shared)). Proposal: the subagent preamble tells a worker removing code to move its assertions to the replacement or report them for `dispute-integrity`.
- **The full suite ran twice mid-stage** while review findings were certain to change the code, and the operator objected ([gate runs](../mistakes.md)). Proposal: `loom check` without `--criterion` or `--static` warns when the stage already has a passing full run on a tree that review has not closed; until then, use module tests and static checks mid-stage and leave the full suite to completion.

## Stage Practice Limits Seen Running the Planner Plans

- `subagent-verify-guard` blocks a project-wide `bun run typecheck` in a subagent even when its brief asks for it; `cd web && bunx tsc --noEmit -p tsconfig.app.json` is allowed and checks the app with its tests.
- A full disk shows as `ld terminated with signal 7 [Bus error]`: check `df` before the code. `loom/target/debug/incremental` grows to several GB; `CARGO_INCREMENTAL=0` or `cargo clean` frees it.
- In a shared worktree another unit has left uncompilable, verify one unit by building `git archive HEAD` plus that unit's diff in `$TMPDIR` with its own `CARGO_TARGET_DIR`.
- `AskUserQuestion` in a stage moves it to `WaitingForInput`; queued `stage commit` and `stage block` requests processed in that state are refused and must be filed again.
- Open: the orchestrator loop stopped ticking after a review fix round and a queued check request was never processed. `loom subagents watch` exited 5 ("no exact SubagentStart row") for four Claude workers that had handed back; the task notifications were the only completion signal. Neither is diagnosed.
- `plan_session_confinement` real-sandbox tests print SKIP and pass where `srt` cannot nest, so a green run in a stage proves no confinement.

## Control Hook Matches Quoted Heredoc Text

The PreToolUse control hook rejects a Bash heredoc whose quoted text only resembles a stage completion call (error
`loom-control-complete/not-pinned`), for example a script carrying prose about that command. Work around it by writing
the script with a file tool; the fix is to strip heredoc bodies before matching
([hook content stripping](../patterns/hook-content-stripping.md)).

It recurs with any heredoc or multi-line script whose text names stage completion or control files; write such files with the file tools.

## The Pre-Commit Maintainability Gate Reads the Working Tree

`loom/.githooks/pre-commit` runs `cargo test --test maintainability` against the working tree, unstaged edits included. A commit of unrelated staged files in the main checkout is refused when another session sharing that checkout has an unstaged function over the limit. The partial-staging guard covers only staged paths. Open option: run the gate on the index (a temporary checkout of the staged tree), so unstaged work outside the commit cannot block it.
