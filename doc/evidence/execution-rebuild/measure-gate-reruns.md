# Time spent running again checks that had already passed

Question: in the gate runs on record on one installation, how much time went to running again checks that had already passed in an earlier run of the same stage? Measured on 2026-12-20 by a read-only agent from the verification records of the plan then running and from the per-plan statistics. One installation, most of it loom building loom: the figures show where time goes and are no target.

## Gate reruns in loom verification records and per-plan stats

**Scope.** Four verification stages hold 13 gate jobs in `.loom/work/verification/`: `agy-boundary` (4), `agy-lane-guidance` (3), `agy-reviewer-backends` (1), `agy-worker-lane` (5).

## Fields used

- `<stage>/history.jsonl` (one line per job): `job_id`, `kind` (check|complete), `state`, `started_at`, `finished_at`, `criteria[]` with `label`, `passed`, `duration_ms`, `origin` (ran|cached).
- `<stage>/<job>/result.json` (not present for the first two `agy-boundary` jobs or the first `agy-worker-lane` job): `head`, `passed`, `criteria[]` (also `summary`, `log`), `error`, `policy_hash`.
- `<stage>/<job>/record.json` (9 jobs): `head`, `tree_digest`, `cache` (use|refresh), `criteria` (null means all criteria, otherwise a list), `state`, `detail` (null in all 9).
- `tree_digest` is `e3b0c442…b855`, the SHA-256 of an empty string, in 6 of 9 records, so it does not identify a tree there.

**Part A. Gate jobs in time order.** Wall = `finished_at - started_at`.

agy-boundary (16 criteria)

1. `398319b9` check, failed, 323.3 s, ran 16/16, failed 7 (acc-1,2,3,4,8,13,14). No record.
2. `cdc977d3` check, failed, 333.4 s, ran 7 (subset 1,2,3,4,8,13,14), failed 4 (3,4,13,14). No record.
3. `3410d127` complete, failed, 380.2 s, ran 16/16, failed 4 (3,4,13,14). head `5cc96139d7`.
4. `b1da53b8` complete, passed, 469.7 s, ran 16/16, failed 0. head `b1e5f10b15`.

agy-lane-guidance (12 criteria)

1. `11c83c0a` check, failed, 241.9 s, ran 12/12, failed 1 (acc-1). head `cda0590956`.
2. `257d55a9` check, passed, 182.5 s, ran 1 (acc-1; record `criteria`=[1]). head `cda0590956`.
3. `a2b0da54` complete, passed, 166.0 s, ran 11, cached 1 (acc-1, origin cached). head `74a25c0e40`.

agy-reviewer-backends (28 criteria)

1. `ee7b26f0` check, failed, 283.4 s, ran 28/28, failed 2 (acc-5, acc-24). head `cda0590956`.

agy-worker-lane (34 criteria)

1. `e0124224` check, failed, 246.1 s, ran 34/34, failed 2 (acc-1, acc-3). No record.
2. `b47a1bce` check, passed, 135.9 s, ran 2 (acc-1, acc-3), failed 0. No record.
3. `c9759aba` complete, failed, 26.3 s, 0 criteria. `result.json` error: "acceptance not run: fix the static gaps first". head `7a2fe7f44d`.
4. `d5de54de` check, failed, 256.9 s, ran 34/34, 0 criteria failed. The job failed for a reason not recorded (`result.json` passed=false, error null; `record.json` detail null, cache=refresh).
5. `73b8b05d` complete, passed, 68.1 s. 34 listed: 32 cached (acc-0..31, origin cached, 83–85 ms, not run), 2 ran (acc-32 2869 ms, acc-33 1380 ms). head `7a2fe7f44d`.

## Per-stage results

a. Total gate wall time:

- agy-boundary 1506.6 s
- agy-lane-guidance 590.3 s
- agy-reviewer-backends 283.4 s
- agy-worker-lane 733.4 s

b. Time re-running criteria that had already passed earlier in the same stage (jobs after the first, origin=ran, field `duration_ms`):

- agy-boundary 576,455 ms: `3410d127` 12 criteria, 281,537 ms; `b1da53b8` 12 criteria, 294,918 ms.
- agy-lane-guidance 45,729 ms: `a2b0da54` 11 criteria.
- agy-reviewer-backends 0 (one job).
- agy-worker-lane 238,819 ms: `d5de54de` 34 criteria, 234,570 ms; `73b8b05d` 2 criteria, 4,249 ms. The 32 cached criteria are excluded.

**Totals:** a = 3,113.7 s (51.9 min). b = 861,003 ms = 861.0 s (14.4 min), 27.7% of a.

c. Failed job, failed criteria out of criteria that ran: `398319b9` 7/16; `cdc977d3` 4/7; `3410d127` 4/16; `11c83c0a` 1/12; `ee7b26f0` 2/28; `e0124224` 2/34. `d5de54de` 0/34 (job failed, no criterion failed); `c9759aba` 0/0 (nothing ran).

d. Change between a failed job and the job after it:

- `3410d127` (5cc96139d7) to `b1da53b8` (b1e5f10b15): `git diff --stat` gives 3 files, 32 insertions, 22 deletions (`loom/src/agy/contract_tests.rs` 25 lines, `.../native_worker/boundary/agy_contract_tests.rs` 7, `loom/tests/agy_cli_contracts.rs` 22).
- `398319b9` to `cdc977d3`, and `cdc977d3` to `3410d127`: head not recorded for the first two jobs. Not computable.
- `11c83c0a` to `257d55a9`: same commit `cda0590956`, so `git diff --stat` is empty. Tree digests differ (`b2e9dca78041…` vs `0afabafaf843…`), so the change is uncommitted; its size is not recorded.
- `e0124224` to `b47a1bce`: head not recorded.
- `c9759aba` to `d5de54de`, and `d5de54de` to `73b8b05d`: same commit `7a2fe7f44d`, and both tree digests are the empty-string hash. Size not recorded.
- `ee7b26f0` has no following job.

Caveat on b: the definition counts any earlier pass in the same stage, even at a different head, as "already passed".

## Part B. Per-plan statistics, integration-verify stages

26 plan files, started 2026-11-23T19:53Z to 2026-12-14T13:55Z (`ended_at`). Stage objects carry `gates{runs, failed, wall_secs, criteria_run, criteria_cached, criteria_kept, slowest[]}`. 26 integration-verify stages in total; 8 have a `gates` key. The other 18 have no gates key ("not recorded"), all status completed.

| Plan | Gate runs | Failed runs | Gate wall (s) |
|---|---|---|---|
| Delegated exploration for planners and leads, the agent tree in accounting, and planner chat guidance | 3 | 1 | 3212 |
| Make Agents Use the Source Graph and Knowledge Retrieval | 4 | 3 | 3595 |
| Completion Re-runs Only What a Change Can Affect | 4 | 2 | 3423 |
| Model, Effort and Lane Routing | 6 | 4 | 5124 |
| Several chats per feature on a solo planner | 6 | 3 | 5197 |
| Pressure tests without a Codex review, and a plan's statistics in a dialog | 3 | 1 | 2345 |
| A plan of another project | 14 | 4 | 377 |
| Codex Token Accounting and Live Model Share | 11 | 5 | 1752 |
| **Total (8 stages)** | **51** | **23** | **25025** (6 h 57 min) |
