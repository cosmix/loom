# Measurement: stage overhead and concurrency limits

- Question: Which concurrency limits exist, which phases of a stage are separate sessions, and how much parallelism do real runs achieve?
- Date: 2026-12-20
- Scope: one installation: its completed runs and 30 days of session transcripts. Most runs are loom building loom. No data from other installations exists.
- Tree: the repository between commits 9740b8c7a and 27253c181. File and line references drift, so read the code again before relying on one.
- Produced by: a read-only subagent (sonnet)
- Status: evidence, not instructions

Plan stats carry no per-stage subagent counts and no merge-conflict counts, so those two figures are not recorded. They are marked as such in sections 3 and 5.

## 1. Concurrency limits

- **Stages at once.** I found no `config.toml` key for this; it is the `loom run -p/--max-parallel` flag, default 4 (doctrine/default, `loom/src/cli/types_runtime.rs:70-72`, `loom/src/orchestrator/core/orchestrator.rs:71`, `loom/src/daemon/server/orchestrator.rs:290-292`).
  - The scheduler counts sessions, not stages: `active_sessions.len() >= max_parallel_sessions` leaves the stage queued with `BlockReason::ConcurrencyLimit` (`loom/src/orchestrator/core/stage_executor.rs:121-130`).
  - Contract writers and merge resolvers are sessions too, so they appear to use the same 4 slots. This is my reading; I did not verify it.
- **Claude subagents.** No count cap exists in code.
  - `loom-hooks/spawn-guard.sh:119-198` denies only untyped spawns and model or effort mismatches.
  - The 2-level tree limit is policy prose in the worker preamble, "enforced via the WORKER PREAMBLE prose, not code" (`patterns/subagent-hierarchy.md`).
  - `loom-lead-engineer` may lead "at most 3" subagents, by doctrine (`agents/loom-lead-engineer.md:4`, `spawn-guard.sh:122`).
  - `loom subagents watch` allows one lease per parent session (`commands/subagents/wait/lease.rs::acquire`). That limits waiting, not spawning.
- **Codex.**
  - `MAX_ACTIVE_PER_STAGE = 6` (`loom/src/native_worker/ids.rs:8`), refused at `native_worker/admission.rs:205`.
  - 32 queued units and 8 predecessors per unit, with a 1500 s unit deadline (`architecture/codex-concurrency.md:7,33`).
  - The signal tells the main agent to run "up to 6 workers at once" (`orchestrator/signals/format/codex_native.rs:136`).
- **Coordinator fan-out.**
  - The plan-writer says to use a hierarchical table above about 6 workers (`skills/loom-plan-writer/references/parallelization.md:20`). This is doctrine only.
  - A coordinator cannot start codex units, because only the main agent can (`references/codex-implementers.md:195`).
- **Quota pressure.** It changes no scheduling.
  - A grep of `orchestrator/core` for quota, pressure and throttle found no hits.
  - Above `QUOTA_PRESSURE_PERCENT = 75.0` the stage signal gains a routing sentence: move well-specified pieces to the other provider or to haiku (`orchestrator/signals/format/budget.rs:5-9`).
  - `busy::while_busy` (`stage_executor.rs:148`) is a status marker only.
  - `loom pressure` is the plan pressure-test command, not a throttle.
  - Today's quota (`loom usage --quota`): Claude 7d 47% used, Codex 0%.

## 2. Lifecycle of one v2 standard stage

Sources: `architecture/contract-phase.md`, `architecture/verification-v2-gates.md`, `architecture/merge-flow.md`, `architecture/orchestrator-loop.md:18-44`.

| Phase | Separate model session? | Once per stage regardless of size? |
|---|---|---|
| Queued, then worktree creation (`start_worktree_stage`, `stage_executor.rs:33`) | no, daemon | yes |
| Provisioning: a cold worktree build (`concerns/worktree-build-cold-start.md:5`) | no, daemon | yes. The contract freeze pays the first build. |
| Contract writer | yes, an opus session. `SessionType::Contract` runs first, only if the stage has `contracts` | yes. Respawns are capped at 3 (`core/contract_budget.rs:19`). |
| Freeze host job: runs every contract, copies files, writes `freeze.json` | no, daemon job | yes |
| Implementation: the main agent (sonnet in all 35 recent stages) plus its subagents and codex workers | yes, a fresh `Stage` session | yes. Subagent count scales with the brief. |
| Logic probe: one opus `loom-logic-prober`, 12 probes at most | yes | yes, once, only for logic-risk files or an `INVARIANTS:` line |
| Review rounds: `loom-code-reviewer` subagents | yes, each a session | the full-change budget is 4 rounds (`verify/review/churn.rs:9`). Scoped rounds are free. |
| `loom check <stage-id>`: one full run, beside the final review | no, a host job | yes |
| `loom stage complete`: host job on the final tree | no | yes. Passes already in the cache are reused. |
| Adjudication, only on a dispute | yes, a judge session, plus a fresh stage session unless the verdict changes nothing (`patterns/stage-lifecycle-and-verification.md`) | no, only when disputed |
| Merge: `merge_tree` and `commit-tree`, run by the daemon | no | yes. A conflict spawns a resolver session. |

The model-selection report calls every v2 stage's contract writer "opus (17/18 recent runs)" and the merge resolvers "hardcoded opus/high" (`doc/REPORT-agy-2026-12-09-model-selection.md:29`).

## 3. Measured timings

Command: `loom usage --since 30d`, which reads transcripts (read-only).

**Data source.** There is no `loom stats` command. Completed-plan data is in `~/.loom/stats/plans/*.json`. It holds 26 plans (2026-11-23 to 2026-12-14) and 85 completed standard stages. The schema is `loom/src/plan_stats/record.rs:27-110`. I extracted the figures below with the REPL scripts I ran over those files.

**Standard stage wall-clock** (measured, 84 stages; one record had an invalid span and was dropped):

| Statistic | Seconds | Minutes |
|---|---|---|
| Median | 4622 | 77 |
| p90 | 12131 | 202 |
| Max | 37672 | 628 |

Other stage types:

- **integration-verify:** median 6656 s (111 min), p90 11032 s, n=25.
- **knowledge-distill:** median 666 s, p90 1504 s.

**Phase shares.** Phase spans are only `contract`, `executing`, `adjudication`, `waiting` and `retry`. "Executing" lumps implementation, logic probe, reviews and gates together, so the real split of review versus implementation is not recorded.

| Phase | Share of summed phase time |
|---|---|
| executing | 83.8% |
| contract | 11.5% (median stage 620 s) |
| waiting | 2.4% |
| adjudication | 1.7% |
| retry | 0.7% |

- Waiting is mostly merge blocks after completion (`mistakes/plan-stats-phase-timing.md`).
- Gate wall time is recorded only in recent plans. Summed over all stages it is 2.0% of stage wall, with median 0 and p90 559 s, so treat it as a lower bound.
- The "outside implementation" share is therefore at least 16% from phases alone, plus an unknown part of the "executing" phase.

**Parallelism achieved.** Median plan `execution_secs / wall_secs` is 1.00 and max 2.23. Median standard stages per plan is 2. Plans with 11 to 14 stages exist (5 of the 26 have 11 or more).

**Subagents per stage.** Plan stats record no subagent count per stage.

- The nearest figure is distinct agents per plan divided by all stages in the plan, counting main, contract, reviewer, worker and codex agents. It is median 10 per stage, max 24.6 (estimate).
- Peak concurrent working agents per plan, from the 30 s bucket series: subagents median 6, max 9; main sessions median 2, max 6; codex median 0, max 7.
- `loom usage --plan/--stage` works only for the active plan ("requested plan does not match the active plan"), so it cannot give per-stage counts for the completed ones.

**Tokens per stage** (measured): median output 271k and p90 712k. Cache reads were median 44.5M and p90 122M.

**Transcripts, last 30 days** (`loom usage`):

- 1583 subagent transcripts, 1557 of them with a brief.
- Peak context per subagent: p50 125k, p90 279k.
- Requests before a subagent's first edit: median 9, p90 64.
- 1100 subagents carry the rule-5 preamble and 85 the worker preamble. Briefs are targeted, not the full context (doctrine: `CLAUDE.md.template:104`; measured: `lifecycle.brief`).

Other measured timings:

- One integration-verify logic probe took 7.7 min and about 84k subagent tokens (`verification-v2-gates.md`).
- One anomalous stage took 5.9 h; its breakdown is in section 4.
- Codex unit sizing is a doctrine estimate: terra at about 1 min per file-sized change, sol at about 3 min (`codex_native.rs:117-120`).

## 4. Knowledge-base causes of slow stages

`mistakes/stage-throughput.md` (one 5.9 h stage):

1. Review fixes were routed to cold codex jobs.
2. One unit was built as five serial cold codex jobs (79 min) behind wave barriers, each wave waiting for its slowest job.
3. Verification passes ran serially at the end: the mutation pass took 35 min and the logic probe 13 min, and the first review came at minute 193.
4. Completion blockers surfaced one at a time, each dispute replacing the session.
5. A hook refusal on a help call.
6. The contract session took 25 min and froze three contracts with the wrong run directory.

The prevention rules include: plan under 90 minutes of critical path, and `plan verify` warns past 16 contracts.

Still open, in `concerns/stage-throughput-followups.md`:

- Codex-lane defects: an unreadable record freezes the stage queue, fix-lane refusal is CLI-only, and a retried stage's codex starts are refused (rounds from an earlier attempt carry over).
- Verdict-wait gaps: a held-race crash, a survivor that is never retried, and an orphan on an `Executing` stage that is never closed.
- Gate and guard inconsistencies: `ORCHESTRATOR_GATE` treats `--criterion <n> ... --static` as one command, and the worktree guard blocks reading `logic-probe.md`.
- Recurrences:
  - completion refuses a build output the host job wrote while building;
  - a new lint allow is caught only at integration-verify;
  - contract files with no `mod` line are not collected.

Cold-start cost (`concerns/worktree-build-cold-start.md:21-27`): the stage cache warms dependencies but not a stage's own crates, `node_modules` or framework build output.

- Operator constraints there: parallel stages are common, no per-worktree build copies, and no worktree pool.
- The doc flags "revisit when measured first build exceeds budget". No number is recorded.

## 5. Two parallel stages touching the same file

- **At plan verify.** It is only a warning, not a refusal (`loom/src/plan/schema/structural_checks.rs:95-135`).
  - It fires when two stages have no dependency path and their `files:` glob literal prefixes overlap.
  - It compares glob strings, not files on disk.
  - The plan-writer doctrine says to chain such stages with `dependencies` (`plan-template.md:189`).
- **At merge.**
  - The merge runs `git merge-tree --write-tree`. A clean tree gets a daemon-made merge commit (`merge-flow.md:36-53`).
  - A conflict puts the stage in `MergeConflict` and the daemon spawns a resolver session. The cap is 6 attempts (`merge_handler/resolver_attempts.rs:39`).
  - A resolver whose content fails completion is handed back to a stage session, at most 2 times (`resolver_handback.rs:18`). After that the stage needs human review.
  - A conflict confined to `INDEX.md` is resolved without a session (`git/merge/index_conflict.rs`).
- **Frequency.** No conflict or resolver count is recorded in plan stats, which have no merge phase. Only individual incidents appear, in `mistakes/planner-ui-repair.md` and `mistakes/phantom-merges.md`. The only quantitative note I found is that merge-resolver sessions are "hardcoded opus/high" (model-selection report). The stats show no merge-conflict rate.
