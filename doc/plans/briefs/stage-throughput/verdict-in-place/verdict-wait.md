# Worker brief: `verdict-wait` (stage `verdict-in-place`, D6 command side)

Agent: `loom-software-engineer` (sonnet). Read `doc/plans/briefs/stage-throughput/common.md`
first; this stage covers D6 only. Every path below is relative to `loom/`. The daemon side is the
`resume` worker's (`doc/plans/briefs/stage-throughput/verdict-in-place/resume.md`); read its
"Settled mechanism" and "Pinned interfaces" sections, which this command relies on.

DEVIATION: D6 gives `--wait <secs>` no bound. One call is capped at 540 s, because the Claude
Code Bash tool kills a command at 600 s and a killed command skips the deadline handshake below.
The caller reruns on `pending`, as D6 says.

## Goal

`loom stage verdict <stage-id> --wait <secs>`, run in the foreground by a stage session after it
files one or more disputes: refuses while a worker of the session is out, holds the verdict-wait
lease the daemon probes, blocks until every open dispute of the stage has an applied verdict and
the daemon has resumed this session, then prints each ruling, the adjudicator feedback text,
every amended criterion with its new text and the current list it belongs to, and every frozen
contract file after a re-freeze. On timeout it prints `pending`. When the daemon is retiring the
session it prints `retired` and tells the agent to end its turn.

## Files owned

New:

- `src/commands/stage/verdict_wait.rs` (entry, request, wait loop)
- `src/commands/stage/verdict_wait/round.rs` (round state file)
- `src/commands/stage/verdict_wait/report.rs` (rendering)
- `src/commands/stage/verdict_wait/tests.rs`

Changed:

- `src/cli/types_stage.rs` (variant `Verdict`)
- `src/cli/dispatch_stage.rs` (one arm)
- `src/commands/stage/mod.rs` (`mod verdict_wait;`, `pub use verdict_wait::verdict_wait;`; the contract
  session adds the plain `#[cfg(test)] mod verdict_wait_contract_tests;` line)
- `src/fs/dispute_lock.rs` (one function for the session side)

Frozen (read, never edit; written by the contract session; `doc/plans/briefs/stage-throughput/verdict-in-place/contracts.md`
items 7 and 8 list what it asserts): `src/commands/stage/verdict_wait_contract_tests.rs`. It reaches `run_wait`, `WaitRequest` and
`WaitOutcome` through `super::verdict_wait::`, so they stay `pub(crate)` with the pinned fields and signature, and
the texts start `refused:` and `resumed:` as pinned below. The resume report with rulings, feedback and amendments is the frozen
contract `a_resumed_wait_prints_ruling_amendment_and_feedback`; do not repeat it.

## Files read-only

`src/fs/verdict_wait_lease.rs` and the `adjudication/mod.rs` re-exports (written by `resume`, step
5 there comes first), `src/commands/request/status.rs` (wait loop with injected clock),
`src/commands/hook/idle_stop.rs:120-215` (environment reads, child disposition call),
`src/orchestrator/core/loop_recovery/park.rs:70-84,256-280` (`session_child_disposition_in`),
`src/subagent_lifecycle/store.rs:34-38` (`ChildDisposition`), `src/models/dispute.rs:280-380`
(record types and path helpers), `src/orchestrator/adjudication/session.rs:348` (`read_request`),
`src/orchestrator/adjudication/plan_patch.rs:84-126` (`normalize`), `src/plan/amendment/**`
(`AmendmentField`, `AmendmentPatch`), `src/verify/contracts/store.rs:56-73,173-185`
(`FreezeRecord`, `load_freeze`), `src/fs/stage_admission.rs:36-53` (`flock_within`),
`src/relay/scratch.rs:95-140`, `src/orchestrator/adjudication/feedback.rs`.

Not yours: anything under `src/orchestrator/**` (the `resume` worker), `src/commands/verify_timing.rs`
(stage `early-gates`; not needed: `session_child_disposition_in` already gives the answer),
`src/commands/subagents/**` (stage `codex-lane`), skills, templates, `loom-hooks/**` and
`src/orchestrator/signals/**` (stage `doctrine`).

## Pinned interfaces

Consumed (from `resume`):

```rust
crate::fs::verdict_wait_lease::VerdictWaitLease::acquire(scratch_dir: &Path, stage_id: &str, session_id: &str) -> anyhow::Result<VerdictWaitLease>
crate::fs::verdict_wait_lease::{probe, LeaseProbe}            // tests only
crate::orchestrator::adjudication::{dispute_ids, is_closed, normalize_plan_patch, read_verdict_record, unapplied_dispute_count}
crate::orchestrator::adjudication::session::read_request
crate::orchestrator::Orchestrator::session_child_disposition_in(work_dir, stage_id, session_id) -> ChildDisposition
```

Provided:

```rust
// src/commands/stage/verdict_wait.rs
pub(crate) const MAX_VERDICT_WAIT_SECS: u64 = 540;
pub(crate) const POLL_INTERVAL: Duration = Duration::from_secs(2);
pub(crate) const HANDSHAKE_LIMIT: Duration = Duration::from_secs(20);

pub(crate) struct WaitRequest<'a> {
    pub work_dir: &'a Path,     // canonical state directory (.loom/work resolved)
    pub scratch_dir: &'a Path,  // $LOOM_SCRATCH_DIR
    pub stage_id: &'a str,
    pub session_id: &'a str,
    pub timeout: Duration,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum WaitOutcome {
    Resumed(String),  // rendered text, first line starts "resumed:"
    Pending(String),  // first line starts "pending:"
    Retired(String),  // first line starts "retired:"
    Refused(String),  // first line starts "refused:"
}

pub(crate) fn run_wait(
    request: &WaitRequest<'_>,
    now: &mut dyn FnMut() -> Instant,
    sleep: &mut dyn FnMut(Duration),
) -> anyhow::Result<WaitOutcome>;

/// CLI entry: resolves the work dir and environment, calls `run_wait` with the real clock,
/// prints the text, exits 2 on `Refused`, 0 otherwise.
pub fn verdict_wait(stage_id: String, wait_secs: u64) -> anyhow::Result<()>;

// src/fs/dispute_lock.rs
/// The stage dispute lock for a stage session, which cannot write the state directory: opens
/// the existing `.lock` read-only (O_RDONLY | O_NOFOLLOW | O_CLOEXEC, never creates it) and
/// takes LOCK_EX within `limit` (`flock_within`).
pub(crate) fn lock_stage_dispute_dir_for_session(stage_dir: &Path, limit: Duration) -> anyhow::Result<OwnedFd>;
```

CLI: `StageCommands::Verdict { stage_id: String (clap_id_validator), #[arg(long, value_parser =
clap::value_parser!(u64).range(1..=540))] wait: u64 }`, help text: "Wait for the verdicts on this
stage's open disputes and resume this session in place (run in the foreground from the stage
session)".

## Behaviour

```text
start (no lease yet)
  LOOM_SESSION_ID and LOOM_SCRATCH_DIR set, else refused ("run this from the stage session")
  LOOM_STAGE_ID, when set, equals <stage-id>, else refused
  stage file names this session, else refused
  session_child_disposition_in: Active or Unknown -> refused, naming what is out
  round = Round::load_or_new(scratch_dir, stage_id, session_id) ∪ open dispute ids
  round empty and stage Executing -> refused ("no open dispute: confirm the filing with
      loom request status <id> --wait 90, then run this again")
  lease = VerdictWaitLease::acquire(..)   (Err -> refused, with the error text)
  round.save()
loop
  observe -> Resumed | Retired(reason) | Waiting
  Resumed or Retired: round.remove(); return with the report
  Waiting before the deadline: sleep(POLL_INTERVAL)
deadline handshake
  lock = lock_stage_dispute_dir_for_session(disputes/<stage>, HANDSHAKE_LIMIT)  (Err: go on without it)
  observe again under the lock; Resumed or Retired -> as above
  drop(lease) while the lock is held, then drop(lock)
  return Pending
```

`observe` reads the stage file and the dispute directory, never the daemon socket:

| Stage file | `unapplied_dispute_count` | Result |
| --- | --- | --- |
| `session` is not this session | any | `Retired`: the daemon released this session |
| `Executing`, this session | 0 | `Resumed` |
| `NeedsAdjudication`, this session | 0 | `Retired`: every dispute has a verdict and the daemon completes the stage without this session |
| `NeedsAdjudication` or `Executing`, this session | > 0 | `Waiting` |
| any other status | any | `Retired`, naming the status (`NeedsHumanReview`: a verdict escalated the stage) |

Open dispute ids: `dispute_ids(disputes/<stage>)` filtered to a `request.md` that exists, not
`is_closed`, no `applied.marker`. The round file `$LOOM_SCRATCH_DIR/verdict-wait-round.json`
(`{"v":1,"stage_id":..,"session_id":..,"disputes":[..]}`) carries the ids across a `pending`
rerun, so a verdict applied during an earlier call is still reported; it is removed on
`resumed` and `retired`, and replaced when it names another stage or session.

Report (`report.rs`), for each id of the round in ascending order whose verdict file parses:

```text
resumed: stage <id> is Executing again with this session. What follows replaces what your
signal said about these entries; the signal file is rewritten to match.
dispute <n> (<kind name>): <accept|reject|needs-more-evidence|rulings|contract-rulings>
  reasoning: <text, control characters stripped, at most 2048 bytes>
  question: <each question>                      (needs-more-evidence)
  finding <id>: <uphold|dismiss|defer>           (rulings)
  contract <id>: <accept|reject>                 (contract-rulings)
  amended <field>[<index>] <op>: <value>         (each patch from normalize_plan_patch)
<field> now:                                     (each amended field, from the stage file)
  [<i>] <entry>
frozen contract files now:                       (when any contract ruling accepts; load_freeze)
  <path> sha256 <hex>
  An accepted replacement is in the worktree uncommitted: stage it with git add and commit it.
feedback (disputes/<stage>/feedback.md):
<file content as written>
```

`pending:` names how many disputes of the round have an applied verdict, prints the rulings that
have, and ends with `run loom stage verdict <id> --wait <secs> again`. `retired:` gives the
reason, prints the rulings known, and ends with `End your turn now and make no further edits.`
`refused:` names the cause and the command that clears it.

## Steps

1. Add `lock_stage_dispute_dir_for_session` to `src/fs/dispute_lock.rs`, following
   `open_lock_file` (`:27-39`) without `O_CREAT` and with `O_RDONLY`. Do NOT copy its
   `create_dir_all`: the session cannot write `.loom/work`. Check: a unit test in the same file
   takes it on a `.lock` the daemon path created and times out while another descriptor holds it.
2. Add the CLI variant and dispatch arm; add `src/commands/stage/verdict_wait.rs` with
   `verdict_wait` and an empty `run_wait` returning `Refused`. Check: `cargo build`, then
   `loom stage verdict --help` lists `--wait`.
3. `round.rs`: load, union, save (write to a temporary name in the scratch directory, then
   rename), remove. Check: `cargo test --lib commands::stage::verdict_wait`.
4. `run_wait` start checks and the loop with `observe`, following
   `src/commands/request/status.rs` (`wait_for` with injected `now` and `sleep`). Do NOT copy its
   final single-line print: the report is multi-line. Check: the loop tests below.
5. The deadline handshake. Check: `a_deadline_during_apply_reports_the_resume`.
6. `report.rs`. Check: the report tests below.

## INVARIANTS

- INVARIANTS:
  - The command never writes under `.loom/work`; it reads stage, dispute, freeze and subagent
    files and writes only `$LOOM_SCRATCH_DIR/verdict-wait.lock` and
    `$LOOM_SCRATCH_DIR/verdict-wait-round.json`.
  - It holds the lease only after every start check passed, and only while it is blocked
    waiting; no lease is ever held while a worker of the session is out.
  - It prints `resumed` only when the stage file says `Executing`, names this session, and no
    dispute of the stage is unapplied.
  - At its own deadline it releases the lease only while holding the stage dispute lock, so the
    daemon either sees the lease and resumes (and the command reports it) or sees no lease and
    retires the session.
  - Every `retired` report tells the agent to end its turn and edit nothing.
  - One call never exceeds 540 s of waiting plus the 20 s handshake.
  - It never relays a request and never reaches the daemon socket.

## Tests to add (`src/commands/stage/verdict_wait/tests.rs`)

Fixtures: a `TempDir` work dir with `stages/` (`create_stage`), a scratch dir
`<tmp>/scratch/<session-id>` created with mode 0700, dispute files written as
`src/orchestrator/core/verdict_apply_tests.rs:54-97` writes them, `applied.marker` touched. The
injected `sleep` plays the daemon: on its first call it writes the verdict, marker, feedback and
stage changes.

| Test | Setup | Assertion | Wrong implementation it fails |
| --- | --- | --- | --- |
| `refuses_without_session_environment` | call `verdict_wait` path with no env (test the env parser as a pure fn) | `Refused` | waiting for a session that is not one |
| `refuses_when_a_codex_worker_is_out` | lifecycle journal with an active codex child of the session (fixture: `orchestrator/core/loop_recovery/park_disposition_tests.rs`); the Claude-subagent form is the frozen contract `a_wait_with_a_worker_out_is_refused_and_holds_no_lease` | `Refused`; `probe` reports `Free` afterwards | taking the lease while a worker edits |
| `refuses_when_no_dispute_is_open` | stage `Executing`, no dispute | `Refused` naming `loom request status` | returning `resumed` before the filing arrived |
| `holds_the_lease_while_waiting` | sleep closure calls `probe` | `Held` inside the loop, `Free` after return | a lease the daemon cannot see |
| `a_sibling_keeps_waiting_then_pending` | two disputes, sleep applies one | `Pending` listing 1 of 2; round file keeps both ids | resuming on the first verdict |
| `a_rerun_reports_the_verdict_from_the_earlier_call` | round file holds id 1 (applied), id 2 open; sleep applies 2 and resumes | report contains rulings 1 and 2 | losing rulings across reruns |
| `held_completion_reports_retired` | sleep applies an integrity accept, leaves `NeedsAdjudication` naming the session | `Retired` with "end your turn" | telling the agent to continue |
| `escalation_reports_retired` | sleep sets `NeedsHumanReview` | `Retired` naming the status | a wait that loops to its deadline |
| `a_deadline_during_apply_reports_the_resume` | a second descriptor holds the dispute lock at the deadline; another thread sets `Executing` then drops it | `Resumed` | releasing the lease before the daemon finishes |
| `contract_accept_lists_frozen_files` | contract-rulings accept and a `freeze.json` | each frozen path and digest, and the `git add` line | omitting re-frozen contracts |

## Traps

- `.loom/work` in a worktree is a symlink; canonicalize the work dir as
  `request/status.rs:56-61` does.
- Two `flock` descriptors in one process conflict; the handshake test relies on it. Do not take
  the dispute lock anywhere except the deadline handshake: the daemon's claim waits only 250 ms
  and reports a stage it cannot claim.
- `session_child_disposition_in` counts reviewers too; the refusal is stricter than
  `loom check`'s, which is intended (the session is about to block).
- The lease and the round file live in `$LOOM_SCRATCH_DIR`; `VerdictWaitLease::acquire` validates
  that directory (name equals the session id, mode 0700, owned by the user). Tests create it
  that way.
- Do not classify the command in `loom-hooks/_progress-classification.sh` or add a relay kind:
  it relays nothing, and the daemon refreshes the heartbeat at resume.
- Files stay at or below 400 lines and functions at or below 50.

## Test filters

```bash
cargo test --lib commands::stage::verdict_wait
cargo test --lib commands::stage::verdict_wait_contract_tests
cargo test --lib fs::dispute_lock
cargo test --lib fs::verdict_wait_lease
cargo test --test maintainability
```
