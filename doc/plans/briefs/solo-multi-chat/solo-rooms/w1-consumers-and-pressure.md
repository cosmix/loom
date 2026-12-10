# W1: stream consumers and the pressure run

Where this brief and the plan differ, the plan is right.

Role: `loom-software-engineer`. Read `common.md` in this directory first.

## Files you own

```text
loom/src/plan_server/pressure/**
loom/src/plan_server/review/**
loom/src/plan_server/commands/**
loom/src/plan_server/live/**
loom/src/plan_server/files/texts.rs
loom/src/plan_server/files/texts/**        (new code goes here)
loom/src/plan_server/summaries/rebuilds.rs
loom/src/plan_server/summaries/rebuilds/** (includes tests_bridge.rs)
```

First edit: set `closing_write_on_recovery: true` and `standing_host_grants: true` in the
`BridgeConfig` literal of `summaries/rebuilds/tests_bridge.rs` (common.md; a struct literal has
no default). S1 and L1 set theirs; your own `cargo check` fails until all three have.

## Problem

After this stage the bridge runs rooms mode on a solo planner, so `bridge.chat_session_id()`,
`bridge.chat_snapshot(..)`, `bridge.last_chat_owner()`, `bridge.subscribe_chat(..)` and
`bridge.turn_running()` answer for a chat that never exists, as they do on a hosted planner
today. Each consumer in your files already has a hosted branch that reads the per-session API.
Make that branch the only one. The stage ends with no production read of the single chat under
`loom/src/plan_server/`; an acceptance command checks it.

## Steps

1. Consumers. Each selects sessions by the kinds D8's table gives it (`Authoring` for grace
   expiry, the pressure close and pause, the rebuild suspension; `Authoring` and `Pressure` as
   `!kind.is_background()` for the authoring release, the turn-running guard of Restore, cost
   groups, `commands/owner.rs` and session access; `Authoring` and `Pressure` for rebuild
   attribution). For each site, delete the solo branch and keep the per-session one
   (`bridge.sessions()`, `chat_snapshot_of(id)` or the per-session stream):
   - `pressure/driver.rs` (the `chat_snapshot(for_holder)` method of the sessions trait and its
     `Bridge` impl) and `pressure/driver/step.rs` `end_claude` (`step_usage` reads
     `chat_snapshot_of(id)` in both modes);
   - `review/turn_routes.rs`: the predicate is already `!kind.is_background()`; what moves is
     the solo arm of `turn_running`, which reads `Bridge::turn_running()`, onto the arm hosted
     uses: a turn runs when any session that is a chat is `Starting`, `Working` or
     `Permission`, in both modes. After this move `Bridge::turn_running` has no production
     caller; `server-cleanup` deletes it;
   - `commands/owner.rs`: its predicate is already `!kind.is_background()` on the launch spec;
     keep it and move any solo-only read of the single chat onto the per-session API;
   - `live/disk/install.rs` and `live/presence/install.rs`: subscribe to the per-session stream
     in both modes; `live/presence/install.rs` `chat_name` reads the per-session API.

   Run `loom map --impact chat_session_id`, `--impact chat_snapshot` and `--impact subscribe_chat`
   and report any production caller left in your files.
2. `pressure/driver/chat.rs` `close_chat` (D13): end the sessions `Bridge::pause_authoring`
   returned first, each with `EndMode::FinalWrite, EndCause::Paused` (today `EndCause::Holder`,
   one session at a time), then wait for the whole set against one deadline of the closing write's bound, tracking ends by
   session id and counting a session that is already gone as ended. Waiting for one session at a
   time would let the others start new turns and would cost one bound per chat. `Paused` leaves
   the chat's room open and dormant; `Holder` would end it for good. The returned queue of a
   session that is no room still goes back with `QueueReturnCause::Pressure`.
   The run pauses the bridge and resumes it (S1 builds `pause_authoring(&'static str) ->
   Vec<String>` and `resume_authoring`, pinned in `common.md`): call
   `pause_authoring("A pressure run is in progress.")` right after the run's claim and before
   `close_chat`, and `resume_authoring` wherever the claim is released: the run's end, its
   failure and a refused start (`pressure/driver.rs` `accept`, `pressure/install.rs` `end` and
   `unclaim`, and `pressure/recover.rs` where a run is taken up again). A start is then either in
   the returned set and paused with the others, or refused; none launches beside the run.
3. Add `pub(crate) fn run_active(ctx: &PlanContext) -> bool` to `pressure`: true from the moment
   a run claims its slot until it ends or fails, read from the run registry
   `pressure/install.rs` keeps. L1's `refuse_claude` calls it to refuse a message for Claude
   during a run. On a hosted planner, where pressure is not installed, it answers false.
4. The rebuild suspension (D8), `summaries/rebuilds.rs` and `summaries/rebuilds/session.rs`: the
   rebuild controller keeps the set of open `(session, turn)` pairs of `Authoring` sessions in
   place of one `open_turn`. It suspends the scheduler when the set gains its first member and
   resumes it when the set empties; `chat_idle` removes a session's pairs. `summaries/scheduler.rs`
   does not change. This fixes hosted too.
5. The `shared` mark (D9), in both modes. `files/texts.rs` records, for each turn, the turns that
   were open at any moment while it was (`begin_turn` adds the new turn to every open turn's set
   and theirs to its own); put the new code in a new module under `files/texts/`. A changed path
   of a turn is `shared` when a turn of that set also lists the path as changed. The mark is set
   at whichever of the two turns ends second, on both, and is kept with the pins. A turn whose
   concurrent turn has fallen out of the 64 kept turns keeps the marks it has.
   `review/turn_routes.rs` reports `shared: true` on such a file of "What a turn changed".
   `review/restore.rs` `restore_file` refuses it, before any write, with `Another chat's turn ran
   while this file changed. Restore is not available for it.` A file changed by a turn that
   overlapped no other turn that changed it restores as today.
6. `review/commands.rs` (Send to author) and `review/setup.rs` stay solo-only and unchanged.

## Named tests

Function names are pinned; any module of your territory. A Rust function with a pinned name that is
no test fails `clippy` as dead code.

| Test | Proves |
| --- | --- |
| `close_chat_pauses_every_open_session` | two open sessions are ended with `Paused` before either is awaited, and both ends are awaited against one deadline |
| `restore_is_refused_for_a_file_two_turns_overlapped` | turns A and B of two sessions are open together and the file changes once while both are; both turns list it with `shared`, `restore_file` from A answers the refusal text of D9 and the file on disk still holds the new text; a file changed in a turn no other turn overlapped restores |
| `rebuilds_wait_for_every_open_authoring_turn` | with turns A and B open the scheduler stays suspended after B ends and resumes after A ends, and the same in the other order |

## Invariants

- A pressure run never starts while a chat's turn is running: `close_chat` waits for every
  session's end before the first step.
- A run that fails to close a chat within its bound still reports `the open chat did not end
  within its closing write's bound`.
- Restore stays refused while any turn of an `Authoring` or `Pressure` session runs.
- A pressure step takes no turn slot.
- Never remove or weaken a `require_live_profile` or `require_facility` guard in a test file you
  edit.

## Tests

- A solo test for each consumer in step 1 with two live sessions (the hosted test of the same
  consumer is the pattern).
- `pause_authoring` is set while a run holds its claim and cleared on the run's end, its failure
  and a refused start.
- `run_active` is false before a run, true during it, false after it ends or fails.
- Focused runs: `cargo test --manifest-path loom/Cargo.toml --lib plan_server::pressure::`,
  `--lib plan_server::review::`, `--lib plan_server::commands::`, `--lib plan_server::live::`, `--lib plan_server::files::` and
  `--lib plan_server::summaries::`.

## Done

The focused runs, `cargo build --manifest-path loom/Cargo.toml` and
`cargo test --manifest-path loom/Cargo.toml --test maintainability` pass. Report the files
changed, each test whose assertion changed and why, and any caller you could not move.
