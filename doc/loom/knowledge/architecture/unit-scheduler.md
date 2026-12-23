# Unit Scheduler

> Unit queue, claims, tick, checks

## The Unit Queue

A standard stage with units runs from a queue the daemon owns: `<work dir>/units/<stage>/queue.json` (`units/queue.rs`, `QUEUE_VERSION` 1, at most 1 MiB), one file per stage, written by the daemon only. Beside it sit `admitted/`, `claimed/`, `attempts/`, `checks/`, `evidence/` and `stray.json`. The signal writers gate unit text on `Stage::has_unit_queue`; `loom run --manual` fills no queue although that answers true, so writers go through `Orchestrator::signal_stage`.

| Entry field | Values |
| --- | --- |
| kind | `implement`, `review`, `fix`, `lead` |
| state | `waiting`, `admitted`, `started`, `ended` |
| verdict | `checking`, `unconfirmed`, `passed`, `exhausted`, `undecided` |
| attempt end | `passed`, `own-failure`, `throttled`, `lost` |
| worker | `claude {agent_id}`, `native {invocation_id}`, `unbound {agent_type, since}` |

`units/decide/fill.rs` makes one waiting entry per plan unit, rooting `owns` at the repository through the stage's working directory. `ready.rs` holds the held flag, `after` and the throttle retry time; the queue is drained when every writer passed and no review is out.

## Tokens, Claim and Binding

A Claude entry is admitted by writing `admitted/<unit>.json` (`units/token.rs::ClaimToken`: unit, attempt, kind, agent type, model, effort, review scope, and `prompt_head`, the one line the spawn prompt must start with). The session spawns exactly what `loom subagents watch --queue` prints. The spawn guard runs `loom hook unit-claim` (`loom-hooks/_unit_queue.sh`), which compares the call with the token and moves it to `claimed/`, stamping the mtime before the rename so a tick never reads a claimed file with its admission time. The guard fails closed: only a stage without a queue file, and a reviewer once the queue drained, pass without a claim. `Explore`, `loom-logic-prober` and `loom-advisor` are exempt, and a lead engineer's own team works inside the lead's unit.

`units/bind/tick.rs::bind_starts` ties a claim to a start row by the transcript's first line (the prompt head; `MAX_HEAD_BYTES` 256 KiB). An unreadable or symlinked transcript binds nothing. After `CLAIM_GRACE_SECS` (120 s) a lone unbound entry pairs with a lone leftover row of its agent type, only when no claim of that type is still in its grace and rows naming a settled attempt are dropped; a later start naming the unit by prompt head replaces that pairing (`BindReport::rebindings`). A claim that cannot be tied to a row becomes `unbound`; a claim nobody spawned is given back. `units/bind/ends.rs` reads the end from the transcript.

## The Dispatch Tick

`Orchestrator::tick_units` (`orchestrator/core/unit_dispatch.rs`) runs after `tick_native_workers`. It reads the ceiling keys, returns when no stage has a queue, then runs `stage_pass` for every executing standard stage with a queue (stage admission lock, then queue lock) and one `place_pass` over all of them.

`stage_pass` applies holds and ownership, starts, throttle marks, ends, checks and reviews in one write of the queue. `place_pass` feeds [admission](unit-admission.md) with the tick's signals and ends, places the ready entries of all stages, and records each start in the queue before its token or native worker exists, so a crash leaves a start the next tick finishes. A native unit is admitted by the daemon ([codex concurrency](codex-concurrency.md#admission-and-ingress)); a throttled or lost attempt is requeued on the same rung at most `MAX_SAME_RUNG_REQUEUES` (2) times, a throttled one after 60 s and then 120 s.

## Checks, Escalation and Reviews

When a worker returns, its unit's `check` commands run as host test jobs (`check_jobs.rs`, at most `MAX_STAGE_TEST_JOBS` 12 per stage); the run file holds the job ids, so a restart runs nothing twice. A command passes by the assertions the gate uses over the job's streams (`decide/checks.rs::passes`).

- A failure is never charged on its first showing: the failed command is run again, submitted only on a quiet tick.
- A failure is the unit's own only when the confirming rerun fails and every failing job is **attributable**: no other writer was out during its span (`checks.rs::attributable`). Three overlapped reruns (`MAX_VOID_CONFIRMATIONS`) or three lost runs end `undecided`.
- An own failure climbs one rung on the unit's own ladder (`units/lane.rs`: haiku, sonnet, opus; luna, terra, sol, astra; helium, neon, carbon), with every attempt and its evidence in the new brief. Above the top rung the daemon queues a lead entry on Claude opus (`loom-senior-software-engineer`, effort high).
- A failing output that names a path another writer owns queues a `loom-lead-engineer` entry owning both. An entry with empty `owns` (a fix) has no conflict and climbs the ladder first.
- A lead or review entry has no higher rung: its failure exhausts it.

A passed writer gets a scoped review entry when files are due, up to `MAX_REVIEW_SCOPE` 100 files; one unscoped review `review-final` follows, and re-reviews after it belong to the session (`decide/reviews.rs`).

## Fix Requests

`loom subagents start --unit-id <id> --brief <absolute path> [--mechanical] [--check <command>]...` relays a fix request; `units/request.rs::request_unit` adds a `fix` entry. It starts on Claude (haiku when `--mechanical`). The id of an exhausted, undecided or cannot-start unit takes that unit over, keeping its `owns`, `after` and attempts; any other queued id and a review are refused. `check_refusal` is the one home of the `--check` rule, shared by the CLI, the relay decoder and the guard.

## Queue Watch and Stop Rule

`loom subagents watch --queue` answers (`units/watch.rs`) with admitted Claude units (exit 0), drained (7) or entries needing a decision (8: exhausted, undecided, held, cannot start, or ended processes not proven stopped), and waits while any entry moves without the session. A native start refused for `REFUSED_GRACE_SECS` (60 s) stops counting as moving.

The Stop hook blocks a session's stop while admitted units wait to be spawned, at most `MAX_UNIT_STOP_BLOCKS` (3) times per session (`commands/hook/idle_stop_units.rs`). The hung latch does not escalate a silent session while its queue moves by itself: a check running or waiting, or a ready unit waiting for room (`monitor/hung_latch/queue_hold.rs`).

## Doctrine

The session never picks a tier, a provider or a number of workers for a unit: the plan names the lane and the daemon applies the ladder. The signal text is `orchestrator/signals/format/native_doctrine.rs` and the skill text `skills/loom-orchestration/SKILL.md`. `agy_lane_contract_tests::codex_section_unchanged_for_every_list` pins a digest of the whole Codex signal section, so a wording change there needs a contract dispute.

## Open Gaps

Unimplemented review suggestions, and limits kept on purpose:

- Binding: a lead engineer's own subagent can be paired with a claimed unit whose spawn never started; an unbound worker that is resumed leaves the claim window (`units/bind/tick.rs`); an unreadable-head row of the same agent type explains a claim however late.
- When `loom hook reviewer-model` fails, the pin only warns and `unit-claim` leaves a review token's model and effort to it.
- The unscoped review's stray list recomputes only when `stray.json` is unreadable, not when absent or stale (`review_pass.rs`).
- Job streams over 4 MiB are dropped while the gate captures 10 MiB, so an output assertion can hold at the gate and fail the unit.
- A narrowed go, jest or parametrised pytest command is not re-recognised on rerun (a wasted job; the final verdict is right).
- `names_foreign` accepts the tail of an absolute path; `contract_writer_seen` is not reset when the flagged job is dropped.
- A started native entry whose record cannot be read only logs and counts as moving (`stage_pass/marks.rs`, same at `place_pass/start.rs`).
- Code shape: the `QueueEntry` literal is written out three times, the empty `CheckRun` twice, the refusal grace compared three ways; `request_unit` takes an unused `_session_id`; `check_run_path` is public, panics on a bad id and only tests call it.
- The `loom_native_lane_refusal` text says `--brief <path>` although the CLI requires an absolute path.
- The recovery-signal rewrite for a manual spawn re-parses the old signal for `stage_id` (an odd operator answer can fail it), and a rewritten no-queue signal keeps its `recovery-` id.

## Gotchas for Code on the Queue

- A worktree's `.loom/work` is a symlink, and `safe_open_dirfd` and `open_regular_no_follow` refuse a symlinked root: open it with `host_verify::store_fs::open_root`, which canonicalises first.
- `units::queue::load` answers `Ok(None)` for a missing work directory too, so `loom hook unit-claim` checks the directory exists first; a wrong `LOOM_WORK_DIR` would otherwise pass every spawn.
- `claude_running::started_workers` reads a refused, symlinked or oversized `starts.jsonl` as no rows: check the ledger is readable before concluding there is no start row.
- `queue_hold` reads the queue first and the admitted tokens second, so a unit admitted between the reads reads as unclaimed and never holds a session that must spawn.
- `stage_pass` returns an empty report when the queue file is gone under the admission lock, because `queue::update` would create an empty one that never drains.
- `loom stage retry` drops the queue after the requeue is saved; a failed discard leaves the old queue and tokens under a startable stage (`commands/stage/skip_retry.rs`).
- A native worker's provider is in `manifest.json` only, so a provider assertion over `events.jsonl` can only be an absence check.
