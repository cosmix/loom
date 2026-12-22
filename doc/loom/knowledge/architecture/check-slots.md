# Check Slots

> Check ceiling, exclusive, concurrency

## Check Slots: One Ceiling on Project Commands

`ceilings.check_commands` (default 4, 1 to 256, project file over user file; `user_config/ceilings.rs`) bounds how many project check commands run at once across every host job of one project (`verify/criteria/slots.rs`).

- A slot is an `flock` on `<state root>/check-slots/slot-<i>`, so a dead holder frees it. A taker decides under the `gate` file's lock; a taker of every slot keeps the gate while it holds them, so it waits only for commands already running. A taker of one slot never needs the gate while holding, a thread never holds two, and all-slot takers lock in ascending order.
- The ceiling is read at each attempt. A host job enters the pool once per process (`host_verify/child_pool.rs::enter_pool`); the daemon and a check outside a job take no slot.
- One command holds one slot. Every slot is held by each command of an `integration-verify` stage, by a criterion marked `exclusive: true` (`TruthCheck.exclusive`, extended form, outside the criterion's contract digest) and by a test job submitted with `TestRequest.exclusive`. `loom test` has no flag for it.
- There is no job-count limit: the runner starts every queued job. One current and one pending gate job per stage still holds.
- Slot waits are saved per job (`host_verify/slot_wait.rs`) and excluded from the job deadline and from each criterion's duration.

## Concurrent Criteria

In a gate job of a `standard` stage the selected criteria run at the same time (`verify/criteria/runner_parallel.rs`), each on its own thread holding a slot. Outcomes are released in criterion order. They share the checkout, the stage cache and whatever the project's tools keep there, so a check needing a port, database or device is marked `exclusive`. Under Seatbelt or `inherit` confinement a double-forked orphan of a timed-out command that ran beside a sibling survives the timeout, because session orphans cannot be attributed to one of two commands.

## Waiting Figure

`loom config --list`, the settings screen and the dashboard print how long gate jobs waited for a slot over the last 20 finished plans of the project beside the key (`plan_stats/waits.rs`).

## Open Limits

- `host_verify/child_base.rs::base_config` builds on `acceptance_config`, so a flag set there (concurrent criteria) also applies to a job that runs criteria at the stage's base.
- Waiting figure wording and reach (`plan_stats/waits.rs`): when the 200 newest archive files all belong to other projects the line says the project has no finished plan (`ArchiveScan.truncated` could avoid that); "(N of them recorded no waits)" can read as contradicting the wait just stated, and its text is pinned by a test.
- Settings screen (`commands/config/tui/render/`): `wrapped_rows` may reserve one blank row too many after an over-wide word; around 14 rows the grown strip takes the table's last key rows; under about 10 rows the figure clips.
- In a linked worktree `.loom/work` is a symlink, so `waits::project_of_workspace` must canonicalize before taking two parents.
