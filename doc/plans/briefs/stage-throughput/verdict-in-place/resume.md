# Worker brief: `resume` (stage `verdict-in-place`, D6 daemon side)

Agent: `loom-senior-software-engineer` (opus). Read `doc/plans/briefs/stage-throughput/common.md`
first; this stage covers D6 only. Every path below is relative to `loom/`.

DEVIATION: D6 lists "regenerate the signal in place" before "move the stage to `Executing`". The
move is part of the verdict's own stage transaction (`persist_verdict_result`), and the signal
needs the orchestrator, so the signal is regenerated right after the transaction, on the same
thread, before the next tick. The wait command's output carries every change the signal would,
so a crash between the two leaves an agent that already holds the current criteria.

DEVIATION: a kept session whose verdict escalates (`NeedsHumanReview`) or takes the held
completion path is retired AFTER the verdict's status write, inside the same dispute claim and
on the same thread. Every other exit from `NeedsAdjudication` keeps today's order (retire,
then write). The window is the time between two calls on the scheduling thread, and the waiting
agent's command treats both states as "retired" and exits without editing.

## Goal

At verdict apply, a stage session that is alive and holds the verdict-wait lease survives the
verdict. When the verdict would re-queue the stage and no sibling dispute is unanswered, the
stage moves `NeedsAdjudication -> Executing` with the same session, its signal file is rewritten
in place and its silence clock restarts. A session without a held lease is retired as today. A
verdict that holds the stage for the daemon's completion run, or escalates it, retires the kept
session and takes that path.

## Settled mechanism (both briefs quote this)

1. **Lease.** `loom stage verdict --wait` holds an exclusive `flock` on
   `$LOOM_SCRATCH_DIR/verdict-wait.lock` for its whole run and writes one JSON record naming the
   stage and session into it. The daemon resolves the same path from the session id
   (`session_scratch_dir`), opens it with `O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC`,
   requires a regular file with one link owned by the daemon's uid inside a scratch directory
   that passes `relay::validate_session_dir`, and tries `LOCK_SH | LOCK_NB`. `EWOULDBLOCK` plus a
   record that parses and names this stage and session is `Held`; anything else is not held.
   The kernel drops a `flock` when its last holder exits, so a dead session or an idle one (whose
   command has returned) cannot hold it. The pattern is `fs/daemon_state.rs::inspect_lock`. The
   subagent wait lease (`commands/subagents/wait/lease.rs`) lives under `std::env::temp_dir()` and
   the daemon never reads it, so it is not reused.
2. **Choice point.** `Orchestrator::apply_one_verdict`, after `verdict_needs_retirement` returns
   `true` under the dispute claim and before `retire_agents_for_verdict`. A kept session skips
   `retire_agents_for_verdict` entirely (no deferral can arise from it); every other case calls
   it exactly as today.
3. **Transition.** New edge `NeedsAdjudication -> Executing`, reachable only through
   `Stage::resume_from_verdict(session_id)`. `try_mark_executing` refuses `NeedsAdjudication`.
   The guard: the verdict's in-memory outcome is `Queued` (which `requeue_or_hold_for_remaining_disputes`
   produces only when no other dispute is unapplied), the daemon chose a kept session under the
   claim, and the fresh on-disk stage still names that session.
4. **Signal.** After the transaction, `refresh_resumed_session` rebuilds the signal with
   `generate_signal_with_skills` for the same `Session`, which publishes to the same
   `signals/<session-id>.md`.
5. **Precedence.** Held route and escalations leave the stage in `NeedsAdjudication` (no
   unapplied dispute) or `NeedsHumanReview`, naming the kept session; `settle_kept_session`
   retires it under the claim; `start_verdict_completions` then finds the held stage in the same
   pass. The wait command never reports `resumed` unless the stage file says `Executing` with its
   own session, so no race exists.
6. **Budgets.** The wait command caps one call at 540 s. A dispute always ends in an applied
   verdict or an escalation (judge spawn budget, stalled-judge watchdog, `MAX_APPLY_ATTEMPTS`,
   `MAX_EVIDENCE_ROUNDS`), and the wait command exits on either. A lease that is gone at apply
   time means today's retirement.

## Files owned

New:

- `src/fs/verdict_wait_lease.rs`
- `src/fs/verdict_wait_lease_tests.rs`
- `src/models/stage/verdict_resume.rs` (method and its unit tests in a `#[cfg(test)] mod tests`)
- `src/orchestrator/adjudication/apply_persist.rs` (moved `persist_verdict_result`)
- `src/orchestrator/core/verdict_resume.rs`
- `src/orchestrator/core/verdict_resume_tests.rs`

Changed:

- `src/fs/mod.rs` (one `pub(crate) mod verdict_wait_lease;` line; the contract session adds the contract's own plain `mod` line)
- `src/models/stage/mod.rs` (one `mod verdict_resume;` line)
- `src/models/stage/transitions.rs`
- `src/models/stage/lifecycle.rs` (`try_mark_executing` only)
- `src/orchestrator/adjudication/apply.rs`
- `src/orchestrator/adjudication/requeue.rs`
- `src/orchestrator/adjudication/mod.rs` (re-exports, pinned below)
- `src/orchestrator/adjudication/scan.rs` (visibility of `read_verdict_record` only)
- `src/orchestrator/adjudication/closed_disputes.rs` (visibility of `is_closed` only)
- `src/orchestrator/adjudication/plan_patch.rs` (visibility of `normalize` only)
- `src/orchestrator/core/verdict_apply.rs`
- `src/orchestrator/core/verdict_completion.rs`
- `src/orchestrator/terminal/launch/prepare/host.rs`, `src/orchestrator/terminal/launch/prepare.rs`,
  `src/orchestrator/terminal/launch/mod.rs` (`session_scratch_dir`)
- Test modules that pin changed behaviour: `src/models/stage/transitions.rs` (policy test),
  `src/orchestrator/core/verdict_apply_tests.rs`, `src/orchestrator/core/event_handler/verdict_retirement_tests.rs`
  (only if a helper must become `pub(super)`), every caller of `apply_verdict_claimed`.

Frozen (read, never edit; written by the contract session, which also adds their plain `mod` lines;
`doc/plans/briefs/stage-throughput/verdict-in-place/contracts.md` lists what each asserts):
`src/orchestrator/core/event_handler/verdict_resume_contract_tests.rs` (declared in `event_handler.rs`) and
`src/fs/verdict_wait_lease_contract_tests.rs` (declared in `src/fs/mod.rs`). The lease contracts compile against
`VerdictWaitLease::acquire`, `probe`, `LeaseProbe` and `LEASE_FILE` exactly as pinned below, and the resume contracts against
`session_scratch_dir`; none of these may change name, path or signature.

## Files read-only

`src/orchestrator/core/event_handler/stage_takedown.rs` (`retire_stage_agents`, `retirable_agents`,
`confirm_session_gone`), `src/orchestrator/adjudication/apply_kinds.rs`, `apply_accept.rs`,
`src/orchestrator/core/stage_spawn_signal.rs`, `src/orchestrator/signals/generate.rs`,
`src/orchestrator/core/event_handler/contract_phase.rs` (`spawn_on_stage_worktree`),
`src/orchestrator/monitor/heartbeat.rs`, `heartbeat_store.rs`, `hung_latch.rs`, `foreground.rs`,
`src/orchestrator/core/event_handler/recover_hung.rs`, `src/orchestrator/core/crash_handler.rs`,
`src/orchestrator/monitor/detection.rs`, `src/commands/hook/idle_stop.rs`,
`src/orchestrator/core/coherence.rs`, `src/fs/daemon_state.rs`, `src/fs/stage_admission.rs`,
`src/relay/scratch.rs`, `src/handoff/generator/lookup.rs`.

Not yours: `src/commands/**` (the `verdict-wait` worker), `src/orchestrator/signals/**` text and
`src/commands/stage/dispute_transport.rs` wording (stage `doctrine`), `src/commands/verify_timing.rs`
(stage `early-gates`), `src/commands/subagents/**` (stage `codex-lane`), `loom-hooks/**`.

## Pinned interfaces (the `verdict-wait` worker codes against these)

```rust
// src/fs/verdict_wait_lease.rs
pub(crate) const LEASE_FILE: &str = "verdict-wait.lock";

/// Holds LOCK_EX on `<scratch_dir>/verdict-wait.lock` until dropped.
pub(crate) struct VerdictWaitLease { /* private: the open File */ }

impl VerdictWaitLease {
    /// Validate `scratch_dir` (relay::validate_session_dir with the current uid), open or create
    /// the lease file (O_RDWR | O_CREAT | O_NOFOLLOW | O_CLOEXEC, mode 0600), take LOCK_EX within
    /// 2 s (fs::stage_admission::flock_within), then truncate and write the record.
    /// Err names "another `loom stage verdict --wait` of this session holds the lease" when the
    /// lock stays taken.
    pub(crate) fn acquire(scratch_dir: &Path, stage_id: &str, session_id: &str)
        -> anyhow::Result<VerdictWaitLease>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LeaseProbe {
    /// A live process holds the lock and the record names this stage and session.
    Held,
    /// No file, or the lock was free.
    Free,
    /// Locked, but the record is missing, malformed or names another stage or session.
    Foreign,
    /// The directory or file failed a check, or the probe errored.
    Unreadable,
}

pub(crate) fn probe(scratch_dir: &Path, stage_id: &str, session_id: &str) -> LeaseProbe;

// src/orchestrator/terminal/launch/mod.rs re-export of prepare/host.rs
pub(crate) fn session_scratch_dir(work_dir: &Path, session_id: &str) -> anyhow::Result<PathBuf>;

// src/orchestrator/adjudication/mod.rs re-exports
pub(crate) use closed_disputes::is_closed;                      // fn is_closed(dispute_dir: &Path) -> bool
pub(crate) use plan_patch::normalize as normalize_plan_patch;   // fn(&Value) -> Result<(AmendmentField, Vec<AmendmentPatch>, Option<String>), String>
pub(crate) use requeue::{hand_back_held_stage, is_held_for_completion, is_verdict_held, unapplied_dispute_count};
pub(crate) use scan::{dispute_ids, read_verdict_record};        // fn read_verdict_record(path: &Path) -> Result<DisputeVerdictRecord>

// src/orchestrator/adjudication/requeue.rs (the private `unapplied_open_disputes`, renamed and exposed)
pub(crate) fn unapplied_dispute_count(work_dir: &Path, stage: &Stage) -> usize;
```

Record format, one line of JSON: `{"v":1,"stage_id":"<id>","session_id":"<id>","pid":<u32>}`.
`probe` reads at most 4096 bytes and parses with `#[serde(deny_unknown_fields)]`; `pid` is
informational and never trusted.

## Changes

### 1. Lease module (`src/fs/verdict_wait_lease.rs`)

- Read `src/fs/daemon_state.rs:23-53` (`inspect_lock`) and `src/fs/stage_admission.rs:36-53`
  (`flock_within`), `src/relay/scratch.rs:95-140` (`session_dir`, `validate_session_dir`).
- Follow `inspect_lock`: open without following links, shared non-blocking probe, `WouldBlock`
  means held. Do NOT copy its `Indeterminate`-means-fail-closed polarity: here every doubt maps
  to "not held", which leads to today's retirement.
- Add `fstat` checks on the opened descriptor: regular file, `st_nlink == 1`, `st_uid` equals
  `libc::geteuid()`. A hard link to another locked file (for example the daemon's own
  `orchestrator.lock`) fails both the link count and the record parse.
- Check: `cargo test --lib fs::verdict_wait_lease` passes.

### 2. Scratch directory accessor

- Read `src/orchestrator/terminal/launch/prepare/host.rs:262-275` (`host_scratch_root`). Add
  `pub(crate) fn session_scratch_dir(work_dir, session_id) -> Result<PathBuf>` returning
  `crate::relay::session_dir(&host_scratch_root(work_dir)?, session_id)`; re-export it through
  `prepare.rs:27` and `launch/mod.rs:47`. Under `cfg(test)` it resolves to
  `<abs work_dir>/scratch/<session-id>`, which is where tests create the directory (mode 0700).
- Check: `cargo build` succeeds.

### 3. Stage model

- `src/models/stage/transitions.rs:64`: `NeedsAdjudication => &[Queued, Executing, Completed, NeedsHumanReview]`.
  Update the policy test row for `NeedsAdjudication` (index 12) from `2058` to `2062`.
- New `src/models/stage/verdict_resume.rs`, pattern `verdict_completion.rs:28-48`
  (`complete_from_verdict`):

```rust
impl Stage {
    /// NeedsAdjudication -> Executing for a session that waited for its verdict; the only
    /// caller of that edge. Refuses any other status and a stage that does not name
    /// `session_id`. Starts no new attempt and keeps `started_at`.
    pub fn resume_from_verdict(&mut self, session_id: &str) -> anyhow::Result<()>;
}
```

  Do NOT copy `complete_from_verdict`'s `session.is_none()` requirement; this edge requires the
  session to be named. Do not call `begin_attempt`.
- `src/models/stage/lifecycle.rs:103` `try_mark_executing`: bail on `NeedsAdjudication`, with
  a message naming `resume_from_verdict`, the same way `try_transition_to_completed`
  (`verdict_completion.rs:18-26`) guards its edge. Callers that rely on the refusal:
  `session_adoption.rs:202`, `session_lifecycle.rs:128`, `stage_spawn.rs:160`,
  `verify/contracts/refusal.rs:197`.
- Check: `cargo test --lib models::stage` passes.

### 4. Apply carries the kept session

- `src/orchestrator/adjudication/apply.rs` is at 400 lines. Move `persist_verdict_result`
  (`apply.rs:196-249`) into `apply_persist.rs`, declared from `apply.rs` with
  `#[path = "apply_persist.rs"] mod persist;`, before changing anything.
- Signature after the change:

```rust
pub(crate) fn apply_verdict_claimed(
    &self, work_dir: &Path, stage_id: &str, dispute_id: u32,
    lifecycle: &OwnedFd, keep: Option<&str>,
) -> Result<()>;
```

  `apply_verdict` locks and passes `&lifecycle, None`. Thread `keep` through
  `apply_reserved_verdict` and `apply_verdict_once` to `persist_verdict_result`.
- In `persist_verdict_result`, when `keep == Some(k)` and the in-memory `stage.status` is
  `Queued`, the locked write calls `s.resume_from_verdict(k)` instead of
  `s.try_transition(Queued)`. Every other status is written as today. A refused resume returns
  the error; the apply budget counts it and the next tick decides again.
- Check: `rg -n 'apply_verdict_claimed\(' src tests` lists only updated callers;
  `cargo test --lib orchestrator::adjudication` passes unchanged.

### 5. Requeue helpers and re-exports

- `src/orchestrator/adjudication/requeue.rs:44`: rename `unapplied_open_disputes` to
  `unapplied_dispute_count`, make it `pub(crate)`, update its two callers in the file.
- Visibility: `scan.rs:197 read_verdict_record`, `closed_disputes.rs:35 is_closed`,
  `plan_patch.rs:91 normalize` become `pub(crate)`. Add the re-exports pinned above to
  `adjudication/mod.rs:104-109`. Do this step first: the `verdict-wait` worker compiles against it.
- Check: `cargo build` succeeds with no unused-import warning.

### 6. Orchestrator: choose, settle, refresh (`src/orchestrator/core/verdict_resume.rs`)

Declare it from `verdict_apply.rs` with `#[path = "verdict_resume.rs"] mod resume;` and the tests
with `#[cfg(test)] #[path = "verdict_resume_tests.rs"] mod resume_tests;`. Methods:

```rust
impl Orchestrator {
    /// The stage's only retirable agent when it is a `SessionType::Stage` session, `Running`,
    /// named by `stage.session`, confirmed alive by `self.backend.is_session_alive`, and its
    /// scratch lease probes `Held`. `None` in every other case, including any error.
    pub(super) fn waiting_session_to_keep(&self, stage_id: &str) -> Option<Session>;

    /// After an apply attempt with a kept session, still under the dispute claim. Reloads the
    /// stage: `Executing` naming the session -> refresh its heartbeat and return it;
    /// `NeedsAdjudication` with `unapplied_dispute_count == 0`, or `NeedsHumanReview`, naming
    /// it -> `retire_stage_agents(stage_id, <that status>)`, reporting survivors as
    /// `retire_agents_for_verdict` does; otherwise nothing.
    pub(super) fn settle_kept_session(&mut self, stage_id: &str, dispute_id: u32, kept: &Session)
        -> Option<Session>;

    /// After the claim drops: rewrite the resumed session's signal in place and bring the
    /// graph node to Executing. A failure is logged and changes no stage state.
    pub(super) fn refresh_resumed_session(&mut self, stage_id: &str, session: &Session);
}
```

- `waiting_session_to_keep`: read `stage_takedown.rs:339-366` (`retirable_agents`) and use it;
  keep only when it returns exactly one agent. Read `confirm_session_gone` (`:255-271`) for the
  backend probe. Do NOT copy its wait loop: one probe, and an `Err` means "do not keep".
- `settle_kept_session`: the retirement reuses `retire_stage_agents` (`stage_takedown.rs:292-331`),
  which writes the `Retired` handoff, kills with `SessionExitReason::Replaced` and releases the
  session only while the status still matches. The heartbeat refresh reads
  `heartbeat_path(work_dir, stage_id)`; when it names this session it sets `timestamp` and
  `progress_at` to now and `activity_kind` to `Progress`, keeping every other field; otherwise
  it writes `Heartbeat::new(stage_id, session_id).with_activity("resumed after a verdict")`.
  Write with `write_heartbeat`. The watcher then reports `progress_advanced`, which clears the
  hung latch (`detection.rs:270-276`).
- `refresh_resumed_session`: follow `stage_spawn_signal.rs:43-89` for `SignalInputs` and
  `busy::while_busy(.., Phase::Spawning, BusyOp::BriefGeneration, ..)`; take the worktree as
  `contract_phase.rs:326-340` does; the handoff is
  `find_continuation_handoff_name(stage_id, None, work_dir)` (the stage's newest handoff, the
  one the session started from unless it wrote one itself), `None` on error. Do NOT copy
  `continuation_handoff_or_block` or `block_and_undo_session`: the session is alive and
  `Executing`, and a signal failure must never block or undo it. Then `mark_graph_executing`
  (`recovery_sync.rs:65-74`).
- Check: `cargo test --lib orchestrator::core::verdict_apply` passes.

### 7. `apply_one_verdict` (`src/orchestrator/core/verdict_apply.rs:94-140`)

Order, all on the scheduling thread:

```text
claim = lock_stage_dispute_dir_for_daemon            (unchanged)
retire = verdict_needs_retirement(.., &claim)        (unchanged)
keep = if retire { waiting_session_to_keep(stage) } else { None }
if retire && keep.is_none() && !retire_agents_for_verdict(..) { return }   (today's deferral)
judge = verdict_session_id(..)                       (unchanged)
applied = apply_verdict_claimed(.., &claim, keep.id)
resumed = keep.and_then(|k| settle_kept_session(stage, dispute, &k))      (claim still held)
drop(claim)
applied -> retire_adjudicator | warn                 (unchanged)
if let Some(s) = resumed { refresh_resumed_session(stage, &s) }
```

`settle_kept_session` runs after every apply attempt with a kept session, whatever its result:
an apply-cap escalation (`finish_apply_cap`) writes `NeedsHumanReview` from inside the apply.
Keep the function under 50 lines by moving the claim and the error report into a helper.
Update the doc comment of `apply_pending_verdicts` (`:61-72`) to state the kept-session case.
- Check: `cargo test --lib orchestrator::core::verdict_apply orchestrator::core::event_handler::verdict_retirement_tests`
  passes.

### 8. Sweep for a session left on a settled stage (`src/orchestrator/core/verdict_completion.rs:36-53`)

In the existing stage loop, before `is_verdict_held`: a stage in `NeedsAdjudication` that names a
session and has `unapplied_dispute_count == 0` gets, under `lock_stage_dispute_dir_for_daemon`
taken and dropped inside the call, a re-check and `retire_disputing_agents`; then reload the
stage file and continue with `is_verdict_held`. This covers a crash between a held verdict's
transaction and its retirement, and a retirement that left survivors. Keep the file comment's
lock-order paragraph true: the dispute lock is dropped before `start_verdict_completion` takes
the admission lock.
- Check: `cargo test --lib orchestrator::core::verdict_completion` passes.

## INVARIANTS

- INVARIANTS:
  - A stage leaves `NeedsAdjudication` for `Queued` only with no session named; a stage never sits
    `Queued` while a session it named is alive.
  - Only `Stage::resume_from_verdict` takes the edge `NeedsAdjudication -> Executing`; it requires
    the stage to name that session and starts no new attempt.
  - The daemon keeps a session only when, under the dispute claim, it is the stage's sole
    retirable agent, a `Stage` session, `Running`, alive by the backend probe, and its lease
    probes `Held` with a record naming this stage and session.
  - A resume happens only when the verdict's outcome is a re-queue, which
    `requeue_or_hold_for_remaining_disputes` produces only with no other unapplied dispute.
  - A verdict that holds the stage for completion, or escalates it, retires the kept session in
    the same dispute claim; `is_verdict_held` still requires `session.is_none()`.
  - A session without a held lease is retired before apply exactly as today, including the
    deferral on a survivor.
  - The adjudication session, merge resolver and contract writer are never kept and never
    retired by this path.
  - Adoption still fills only a `Queued` stage; `try_mark_executing` refuses `NeedsAdjudication`.
  - A resumed session's heartbeat shows progress at the resume time, so the silence watchdog
    measures from the resume.
  - Signal regeneration failure changes no stage or session state.
  - `AdjudicatorRegistry::apply_verdict` and `apply_pending_verdicts` (the registry's) keep their
    signatures and behave as today (`keep = None`).

How the five recorded mistakes stay fixed:

| Mistake (`mistakes/adjudication-autonomy-deadlock.md`) | How this design avoids it |
| --- | --- |
| Adoption matched sessions by `stage_id` alone | The kept session is identified by id from `stage.session`, filtered to `SessionType::Stage` through `retirable_agents` (which drops `Adjudication` and `Merge`); adoption is untouched and still requires `Queued`. |
| A verdict re-queued the stage while another dispute was unanswered | Resume converts only the `Queued` outcome, which the sibling count already gates; with siblings unanswered the stage stays `NeedsAdjudication` and the session keeps waiting. |
| The disputing agent was never retired | Every session is retired unless it proves, at apply time, a live process blocked in the wait command; a kept session is either resumed with the verdict's changes printed and its signal rewritten, or retired. |
| No watchdog covered "Executing with nobody working" | Resume requires a live session holding the lease; the heartbeat is refreshed at resume; `reconcile_executing_stages`, crash handling and the silence watchdog all see an `Executing` stage naming a live `Stage` session. |
| Escalation left the disputing agent alive, and approve re-attached it | `escalate_dispute` is unchanged (retires first). Escalations inside apply (reject, caps) are followed by `settle_kept_session`'s retirement in the same claim; survivors are reported with `loom stage reset <id> --kill-session`; `--approve` still refuses a live worker. |

What every `Executing`-keyed check sees between filing and resume: the stage is
`NeedsAdjudication`, so `crash_applicable` (`crash_handler.rs:27`) ignores a crash,
`detect_backstop_crossing` (`detection.rs:225-232`) does not fire, `idle_stop::decide` does not
block, `recover_stalled_stage` (`recover_hung.rs:209`) only prints the silence warning, and
`reconcile_executing_stages` skips the stage. After resume all of them apply again to a live
session with a fresh heartbeat. None of these files changes.

## Tests to add

The four daemon-side behaviours of the frozen contract file (`a_session_holding_the_lease_survives_the_verdict`,
`a_live_session_without_the_lease_is_retired`, `an_unanswered_sibling_keeps_the_stage_in_adjudication`,
`a_held_verdict_retires_the_kept_session`) are not repeated here. In `src/orchestrator/core/verdict_resume_tests.rs` (fixtures: `super::verdict_apply_tests`
helpers `stage_needing_adjudication`, `write_dispute_request`, `write_verdict`, made
`pub(super)`; live session as `event_handler/verdict_retirement_tests.rs:31-45` builds it with
`orphan()` and `write_test_pid_identity`; lease via `session_scratch_dir` +
`std::fs::DirBuilder::new().mode(0o700).recursive(true)` + `VerdictWaitLease::acquire`):

| Test | Setup | Assertion | Wrong implementation it fails |
| --- | --- | --- | --- |
| `a_reject_retires_the_kept_session` | criterion reject | status `NeedsHumanReview`, process dead, `session` `None` | leaving an agent alive behind an escalation |
| `a_lease_naming_another_session_is_not_kept` | lease record for session B in A's scratch dir | A retired | trusting the lock without the record |
| `a_second_live_agent_disables_keeping` | two `Running` stage sessions | both retired, `Queued` | keeping one of several writers |
| `the_sweep_retires_a_session_left_on_a_settled_stage` | `NeedsAdjudication`, session named and alive, dispute 1 applied | after `apply_pending_verdicts` the process is dead | leaving a crash window permanent |

In `src/fs/verdict_wait_lease_tests.rs`: held / dropped-lease-is-free / foreign record /
hard-linked file (`nlink 2`) is not `Held` / a directory with mode 0755 is `Unreadable`. The two cases a lease file
without a live holder reads `Free` and a symlinked lease file is never `Held` (`Unreadable`) are the frozen contracts
`a_lease_file_without_a_live_holder_reads_free` and `a_symlinked_lease_file_is_never_held`; do not repeat them.

In `src/models/stage/verdict_resume.rs`: resume from `NeedsAdjudication` naming the session;
refused for another session, for no session, for `Queued`; `started_at` and attempt count
unchanged; `try_mark_executing` refused from `NeedsAdjudication`.

Existing tests that change: `transitions.rs` policy row 12 (`2058 -> 2062`). Every test of
`verdict_apply_tests.rs`, `verdict_apply_held_tests.rs`, `verdict_retirement_tests.rs`,
`adjudication/*tests*.rs`, `tests/adjudication_e2e/**` must pass unchanged (none holds a lease);
a failure there is a regression, not a test to edit.

## Traps

- `flock` descriptors in one process conflict. The test holds the lease on one descriptor and the
  daemon's probe opens another: that is the intended `Held`. Never probe while holding the
  dispute claim on the same file, and never take the dispute lock inside `settle_kept_session`
  (the caller holds it).
- `retire_stage_agents` returns early when the status differs from `expected`; pass the status
  the transaction left (`NeedsAdjudication` or `NeedsHumanReview`).
- `persist_verdict_result` re-applies verdict-owned fields onto the fresh on-disk stage. The
  resume must also be decided on the fresh copy: `s.session` there must equal `keep`.
- `retire_issues_of` runs on entering `Executing` (`issue_history/disposition.rs:3-13` maps it to
  `Resolved`), which archives the dispute's review reason. That is intended.
- `refresh_resumed_session` can take minutes (knowledge pack). It runs after the claim drops so
  the wait command's deadline handshake and new filings are not held up.
- Keep `apply.rs` at or below 400 lines and every function at or below 50; lower any
  `loom/maintainability-baseline.txt` row you shrink, never raise one.
- Do not touch the dispute-filing text or `STAGE_EXIT_RULES`; stage `doctrine` changes them.

## Test filters

```bash
cargo test --lib fs::verdict_wait_lease
cargo test --lib models::stage
cargo test --lib orchestrator::adjudication
cargo test --lib orchestrator::core::verdict_apply
cargo test --lib orchestrator::core::verdict_completion
cargo test --lib orchestrator::core::event_handler::verdict_retirement_tests
cargo test --lib orchestrator::core::event_handler::verdict_resume_contract_tests
cargo test --lib fs::verdict_wait_lease_contract_tests
cargo test --lib orchestrator::monitor::hung_latch
cargo test --lib commands::hook::idle_stop
cargo test --test adjudication_e2e
cargo test --test maintainability
```
