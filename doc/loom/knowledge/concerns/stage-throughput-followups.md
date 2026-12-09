# Stage Throughput Followups
>
> Open suggestions, gaps and proposed checks after the throughput plan

## Codex Lane

- **Hand-off report renders as incomplete.** `commands/subagents/render_native.rs` appends `[incomplete: the worker ended without a final answer]` under `TIMED OUT: partial work`, which is redundant and partly wrong. Skip it when the report starts with `HANDOFF_REPORT_HEADER`.
- **One unreadable record freezes a stage's queue.** `runner_chain.rs::advance_queues` skips the whole stage, so queued units there are neither dequeued nor cancelled, `cancel.json` included. Honour cancel files for the records that load.
- **`status --json` exposes `startable_since`** (`commands/subagents/native_view.rs`), an internal recovery timestamp.
- **A turn error during the hand-off** (`machine/turns.rs`): any `turn/start` error then counts as the hand-off's refusal, a late reply to the original request included. Match the hand-off's request id.
- **A daemon death between `Dequeued` and start**, restarted past the claim grace, settles the unit `Unknown`: a chained unit starts at most once.
- **Fix-lane refusal is CLI only.** `fix_lane.rs` returns `Ok(None)` without a stage id or work dir, daemon admission (`inbox_drain/worker_control.rs::apply_start`) does not re-check rounds.
- **Rounds from an earlier attempt** refuse every codex start of a retried stage with no override (`loom check` has `--force`), and a re-split of a timed-out unit after a full round is refused as a fix although it is a job with no usable work.
- **Web job chip.** `web/src/lib/codex-jobs.ts` reads running or overdue for a queued job; the TUI reads `queued`. The web view needs the same arm and a test.
- **Wording.** "a terra unit that failed once" (`format/codex_native.rs`, `format/codex.rs`, `README.md`) can read as a fix route; "returned no usable work" would not.
- **Open question for the operator:** the operator stated that debugging and fix work goes to opus rather than codex; the doctrine starts a codex-code fix at `loom-software-engineer` (sonnet) and escalates.

## Verdict Wait

- **Held-race crash.** A daemon crash after the write that leaves a held `Queued` stage and before `settle_kept_session` leaves that stage naming a live session; `is_settled_with_session` covers only `NeedsAdjudication`. On release the executor may adopt a session told to end its turn.
- **Survivor never retried.** After held-verdict survivors plus a newer orphaned request closed by `settle_orphaned_request`, the newest dispute has no `applied.marker`, so the sweep never retries (unconfirmed).
- **Escalation survivors** stay named on a `NeedsHumanReview` stage; the operator is told to reset.
- **Degenerate verdict** (`orchestrator/adjudication/record.rs`) escalates with no retirement; the waiting session prints `retired` and idles alive.
- **Orphan on an `Executing` stage** is never closed: `settle_orphaned_request` runs only under adjudication. The wait skips it as a crashed filing.
- **Test gap.** No case in `apply_persistence_tests.rs` passes `keep = Some(..)` with a held fresh copy or a non-`Queued` status.
- **Unpaired-start liveness is age only.** `subagent_lifecycle/claude_running.rs::unpaired_start_bound` (stage `subagent_timeout_secs` times 3) stops counting a Claude subagent that runs past the bound; the session then relies on the once-per-session background notice. Starts rows lack the worker transcript path, so transcript growth cannot be used yet.
- **Re-woken agent stop is `Unknown`.** A second `SubagentStart` row for one agent id with a different `ts` makes `StartedAgentTypeIndex` (`provider_data/ledger.rs`) see conflicting `started_at` values, so that agent's stop record fails validation and `session_child_disposition` returns `Unknown`: idle-stop never blocks the session and park escalates instead of parking.

## Gates, Reviews and Contracts

- `commands/verify_timing.rs::round_recorded` uses `unwrap_or(false)`, so one unreadable round file switches off the one-full-check refusal. Fail closed (`--force` remains).
- `goal_backward/static_gaps.rs::source_absent` duplicates the glob logic of `wiring_v2`; in a v1 plan a bracketed literal source (`[id].tsx`) is wrongly deferred.
- `choices_validate.rs` checks that `package.json` exists at base but judges the runner from the live file.
- `VerificationChecks` is built field by field in `complete_pipeline.rs` and `verify_static.rs`; a constructor would remove the copies.
- `loom check --static` in a session computes test integrity and the review note from a session-computed fingerprint, so a false integrity gap is possible (unverified).
- A scoped round closes a finding only when `finding.file` equals a scope entry byte for byte; a finding recorded relative to the working directory stays open. Reviewers should write worktree-relative paths.
- `skills/project.rs::package_runner_in` returns only its argument; a bool would do, keeping the name.
- `skills/project/runners.rs` yields only the first declared of vitest, jest, mocha, so a package declaring two is a package root for the first only without a runner config.
- The unresolved-specifier capture (`testrun/unresolved.rs`) is unbounded within a line and quoted twice into the freeze refusal; cap it near 214 bytes.
- The oversize-stage warning repeats the stage prefix (display adds it, the message carries it).

## Testing and Runner Gaps

- Vitest 1.3.1 prefixes the full test name, so any anchored `-t` pattern selects nothing (`testrun/command.rs`).
- `subagent-verify-guard` blocks `vitest run <file>` without `-t`, and `vitest --version`, even in a scratch package.
- `fs::permissions::drift::tests::repair_converges_on_a_malformed_hooks_block` failed once in a parallel lib run and passes alone (undiagnosed flake).
- No test pins a literal `--` before a help word (`loom stage block s1 -- -h`) in `relay_guard/help_tests.rs`.

## Guards and Completion

- The native worker guard (`hooks/guard/relay/control_subagents/`) refuses `loom subagents start --help`: the help exemption lives only in the relay guard.
- The worktree file guard blocks a stage session from reading `skills/loom-orchestration/references/logic-probe.md` under the user's Claude directory, though the signal tells it to follow that file.
- `ORCHESTRATOR_GATE` (`signals/cache/blocks.rs`) reads `--criterion <n> ...` and `--static` as one command, which the CLI refuses, and its "never check while a worker is out" does not exempt `--static`.
- The settled-completion line (`signals/helpers.rs`) omits the `--static` exception.
- The environment-failure `dispute-criteria` form (signal and template Rule 13) omits the required `--reason`.
- The queued-filing next step (`dispute_next_step.rs`) says to poll `loom status` and gives no exit when the daemon refuses the spooled filing.

## Recurrences: Proposed Checks

- **Completion refuses a gitignored build output** (three stages of the throughput plan, [before](../mistakes/completion-runtime.md#stage-completion-refused-on-an-untracked-target-file-its-own-build-wrote-2026-10-28), and again in the gate-pass-reuse plan on `target/debug/deps/*.rcgu.o` while the host job was building). `handoff/completion/content.rs::reject_untracked` takes the untracked inputs from ONE `git ls-files --others` listing with the committed ignore excludes (`generated::COMMITTED_EXCLUDES`); the ignored listing feeds only `reject_declared_output` (`handoff/completion/generated.rs`). A file a build writes mid-run therefore cannot read as an input. No deterministic race test exists (it would need a seam in `WorktreeGit::run`); the single listing is the guard. A rerun fired while the host job is still building also cancels that job, and one follow-up job can report the digest of empty input (`e3b0c442...`): wait for a pending job with one rerun at a time.
- **A doctrine edit misses a byte mirror** (`KNOWLEDGE_CONSUMPTION_CONTRACT`, recitation digests, `loom/tests` copies). Proposal: `loom plan verify` warns when a stage owns `CLAUDE.md.template` or a hook text and none of the tests that pin their bytes.
- **A heredoc that mentions completion is refused** by the completion guard. Proposal and count: [Hook Proposals](code-quality-and-hook-debt.md#hook-proposals-from-recurring-orchestrator-mistakes).
- **A new lint allow is caught only at integration-verify.** Proposal: standard-stage acceptance in this repository runs `--test file_shape_contracts`.
- **The contract signal says "No scaffold edits: every contract file is already collected" for writer-chosen test files that have no `mod` line** (again in `reviewer_brief_contract_tests.rs` and `retrieval_guidance_contract_tests.rs`; earlier occurrences in [Planner Hosted Review Delivery](../mistakes/planner-hosted-review-delivery.md), [CI Gate Rollout](../mistakes/ci-gate-rollout.md) and [Review Integration Verification](../mistakes/review-integration-verification.md)). The contract writer added the `#[cfg(test)] mod` lines in `commands/hook/mod.rs` and `orchestrator/signals/mod.rs`. Proposal: the signal derives the scaffold for every file a contract lists, or `loom plan verify` warns on a contract file that no `mod` line collects.
- **A field added to a `pub(crate)` struct breaks construction sites no worker owns** (`PackRequest.changed_paths` broke literals in `retrieve/request.rs`, `pack/required.rs` and five test fixtures; one haiku worker applied the mechanical edits). Proposal: `loom plan verify` warns when a stage that adds a struct field names none of the files `rg` finds constructing it.

## A Passing Knowledge Check Does Not Prove INDEX.md Is Current

`loom knowledge check --strict` passed on a tree whose `INDEX.md` line counts were one short after the last writes, and the completion `knowledge` gate then refused it as stale. Cause not established. Before the knowledge commit, run `loom check <stage-id> --static`; if it reports the index stale, run `loom knowledge sync` and commit `INDEX.md`. Proposal: `knowledge check --strict` compares the index too.

## Keeping Passes Proved Only by a Check

A retried completion keeps passes from its own previous run only ([Kept Passes](../architecture/verification-v2-gates.md#kept-passes-after-a-failed-completion)); a `loom check` job neither reads nor writes them, so a pass proved only by a check on another tree is never kept. Whether to keep those too stays open, to be judged from the gate statistics (`StageStats.gates`: runs, failed runs, cached and kept criteria, gate wall time). Other open items of that work: [gate-pass-reuse-followups](gate-pass-reuse-followups.md).
