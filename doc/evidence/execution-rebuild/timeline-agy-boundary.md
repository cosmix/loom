# Forensic timeline: stage agy-boundary

- Question: What happened minute by minute in the stage agy-boundary, the stage studied in detail, from the contract session to the last recorded state?
- Date: 2026-12-20
- Scope: one installation: its completed runs and 30 days of session transcripts. Most runs are loom building loom. No data from other installations exists.
- Tree: the repository between commits 9740b8c7a and 27253c181. File and line references drift, so read the code again before relying on one.
- Produced by: a read-only subagent (sonnet)
- Status: evidence, not instructions

Minute 0 is the contract session start, 08:21:57 UTC. "Now" is about 11:23 UTC, minute 241. `loom status` shows the stage at 2h59m, executing.

Sources: `.loom/work` files plus the Claude transcripts in the `<transcript directory of stage agy-boundary>`. I abbreviate that directory as `<proj>`. The transcript files are:

- `<session>` is the contract session.
- `<session>` is stage session 1.
- `<session>` is stage session 2.
- `<session>` is stage session 3.

## 1. Timeline

| Min | UTC | Event | Evidence |
|---|---|---|---|
| 0 | 08:21:57 | Contract session `<session>` starts | `stage-events.jsonl` line 1 |
| 12–14 | 08:34–08:36 | Writer's three contract files written after about 12 min of reading | `<session>` Write calls |
| 31.7 | 08:53:41 | Freeze. Host job `<job>` passed at 08:53:38 | `contracts/agy-boundary/freeze.json` |
| 31.8 | 08:53:44 | Stage session 1 (`<session>`) starts | `stage-events.jsonl` |
| 32.5 | 08:54:27–08:54:37 | Six workers spawned in parallel. w1, w2, w3 are opus senior engineers. w4 and w6 are sonnet. w5 is haiku. | `subagents/agy-boundary/spawns.jsonl` |
| 61 | 09:03:21 | w5 done | session-1 transcript |
| 85 | 09:26:40 | w2 done | session-1 transcript |
| 90 | 09:32:03–09:32:10 | w6 and w4 done | session-1 transcript |
| 90 | 09:32:13 | w1's final text is written. The harness reports it only as "waiting on its own background work". | `<proj>/4567b33e…/subagents/agent-aad813….jsonl` |
| 95 | 09:36:38 | w3 done | session-1 transcript |
| 152.8 | 09:54:43 | Session 1 handed off as stalled. The orchestrator log says "silent for 1350s … last: subagent aad813… finished". | `orchestrator.log:22-26`, `handoffs/…-002.md` |
| 153 | 09:54:50 | Stage session 2 (`<session>`) starts | `stage-events.jsonl` |
| 156–167 | 09:57:57–10:08:50 | Logic probe (opus). The main agent runs `sleep 600`. | spawns.jsonl, session-2 transcript |
| 167–170 | 10:09:11–10:12:11 | Review round 1 (opus, full): 2 findings | `reviews/round-1.json` |
| 167–173 | 10:09:16–10:14:39 | Gate run #1, `loom check agy-boundary`, running beside review 1 | `verification/history.jsonl` |
| 173–187 | 10:15:27–10:29:08 | Fix worker (opus) | spawns.jsonl, lifecycle.jsonl |
| 188–197 | 10:29–10:38:43 | Replacement-contract trials: jobs `<job>` (failed 10:31:51), `<job>` (failed 10:32:48), `<job>` (passed 10:38:43) | `orchestrator.log:43-50` |
| 197–202 | 10:38:48–10:44:21 | Gate run #2, criteria 1, 2, 3, 4, 8, 13, 14 | `verification/cdc977…` |
| 203 | 10:44:54–10:45:15 | Review round 2 (sonnet): 0 findings | `reviews/round-2.json` |
| 208 | 10:50:13–10:50:27 | Review round 3 (sonnet): 0 findings | `reviews/round-3.json` |
| 213 | 10:54:25–10:54:38 | `loom stage complete` refused by the test-integrity gate | session-2 transcript |
| 213 | 10:55:01 | `dispute-integrity` filed. Its verdict is accept, from adjudication session `<session>` (sonnet), 10:55:15–10:55:41. | `disputes/agy-boundary/1/verdict.md` |
| 213 | 10:55:08 | `dispute-contract` filed. Refused at 10:55:17 with "the replacement for 'loom/src/agy/contract_tests.rs' changes contracts this filing does not dispute". | `orchestrator.log:64` |
| 213.7 | 10:55:41 | Stage session 3 (`<session>`) starts | `stage-events.jsonl` |
| 214–215 | 10:56:16–10:57:21 | Review round 4 (sonnet): 0 findings. The review gate had refused completion at 10:56:41 because the tree had changed since round 3. | `orchestrator.log:~75`, `reviews/round-4.json` |
| 216–222 | 10:57:51–11:04:12 | `loom stage complete` host job `<job>`: failed on criteria 3, 4, 13, 14 | `verification/…/<job>/result.json` |
| 223–231 | 11:04:46–11:12:35 | sonnet engineer writes replacement fixtures | spawns.jsonl |
| 231–236 | 11:12:44–11:17:31 | Contracts trial `<job>`: passed | `verification/…/<job>/record.json` |
| 235.7 | 11:17:35 | `dispute-contract` filed again. Refused at 11:17:41 with the same "changes contracts this filing does not dispute" reason. | `orchestrator.log:~91` |
| 236 | 11:17:48 | Session 3 ends its turn. A "hung (300s)" warning followed. | session-3 transcript, `orchestrator.log` tail |

**Current state:** session 3 is still marked executing. Work is committed at `5cc96139d`. Review is clean. The contract dispute has been refused twice and is not on file. No handoff or session record exists after 11:17:44. `handoffs/` also holds 003, 005 and 006, which I did not open.

Total elapsed is about 241 min.

## 2. Failures

1. **Frozen fixtures with 0775 directories.**
   - Cause: the fixtures use `tempfile::tempdir` and `create_dir_all`, which give 0775 under umask 002. `private_fs::trusted_directory` refuses them as "writable by other users".
   - Affected contracts: `agy-launch-forces-file-tokens`, `print-launch-keeps-the-prompt-off-argv`, `run-home-copies-only-tokens`, `sweep-removes-only-dead-owners`, `agy-root-reclaim-moves-no-rollout`, `status-starts-no-agy`.
   - Earliest possible detection: the first time real implementation code existed alongside the frozen tests. That was about minute 57 (09:18:39), when w3 ran `agy::contract_tests` and saw the same six fail. This is my inference. In that sandbox, though, `/` was owned by uid 65534, so the message was "/ is owned by another user" instead (w3, 09:20:02 and 09:20:32). The 0775 cause was not distinguishable there.
   - Detected as failing: gate run #1, minute 172.7 (10:14:39).
   - Cause identified: minute 187 (10:28:38). The fix worker wrote the memory note "gotcha: the frozen agy contracts … 0775".
   - Handling: a replacement was trialled and passed at minute 197. The dispute was refused at 10:55:17. Session 3 re-ran the whole cycle: new replacements, a trial that passed at 11:17:31, and a second refusal at 11:17:41.
   - Elapsed from first gate detection to now: about 68 min, unresolved.
2. **`child.wait()` with no bound** at `agy/contract_tests.rs:354`, hit by criterion 14. It appears in gate runs #1, #2 and #3. The memory note and the fixes treat it separately from failure 1. I did not trace the exact moment it was first seen.
3. **Test-integrity gate.** The policy/tests.rs and settings/tests.rs assertion edits were flagged "not accepted" in gate run #1 (10:14:39). The main agent ran `loom stage review integrity` at 10:14:44. The dispute was filed at 10:55:01, about 40 min later. The adjudicator accepted it within 31 s.
4. **Criteria 1, 2 and 8** failed in gate run #1 and passed in run #2. This was a fixable implementation or lint issue. The fix worker handled it at 10:15–10:29.
5. **Review gate fingerprint.** The `cargo doc` edits at 10:53 to home.rs, home_sweep.rs and launch.rs invalidated round 3. That forced round 4 and a 215-minute completion restart.

**Found one at a time by successive long runs:** the same four criteria (3, 4, 13, 14) failed identically in all three gate runs: #1 (10:09), #2 (10:38) and complete (10:57). They were known to fail from run #1 (10:14:39).

## 3. Long runs (over 3 min)

**Host jobs**

| Job | Window | Length (min) | Result |
|---|---|---|---|
| Gate run #1 | 10:09:16–10:14:39 | 5.4 | failed |
| Gate run #2 | 10:38:48–10:44:21 | 5.6 | failed |
| `loom stage complete` | 10:57:51–11:04:12 | 6.35 | failed |
| Trial `<job>` | ~10:35:14–10:38:43 | ~3.5 | passed |
| Trial `<job>` | 11:12:44–11:17:31 | 4.8 | passed |

- All five were host jobs started by the main agent. That is about 26 min. The two failed trials at 10:31 and 10:32 each ran about 1 min.
- Criterion 2, the aarch64 clippy run, took 122 s, then 160 s, then 161 s. Criterion 1, clippy, took 139 s, then 73 s, then 76 s. Criterion 3 took 86 s and 49 s on the later runs.
- Every run shows `origin: ran`, so none was served from the cache. The tree changed between runs #2 and complete (edits at 10:46 and 10:53), so I cannot say they repeated work on an unchanged tree.
- The re-run of criteria 3, 4, 13 and 14 repeated known failures.

**Workers in session 1.** Between them they made about 55 foreground Bash calls of 60 s or more:

| Worker | Calls | Minutes |
|---|---|---|
| w4 | 12 | 28 |
| w3 | 9 | 22 |
| w2 | 9 | 20 |
| w1 | 10 | 25 |
| w6 | 12 | 34 |
| w5 | 3 | 7 |

The six workers shared one worktree and one `target`. w6 and w4 each logged three "Blocking waiting for file lock" lines. Many calls hit the 180 s ceiling. This is the same cargo build or test of the shared tree.

## 4. Contract writer

- **Stubs.** Yes, it wrote them.
  - At 08:39:57 a python script created `src/agy/mod.rs` and `native_worker/boundary/launch_spec.rs` with `todo!()` bodies and placeholder constants. These files are in the worktree, not a scratch path (cwd is `.worktrees/agy-boundary/loom`).
  - The writer's `$TMPDIR/stub.log` and `run.log` are the only scratch evidence. The stubs themselves are in the worktree.
- **Where it ran.** The tests ran in the writer's own session shell, not a host job. Tool call `<tool call>`, 08:46:59 to 08:49:49, executed `cargo test --lib -- agy::contract_tests native_worker::boundary::agy_contract_tests`.
- **Outcome.** 15 failed and 1 passed (`codex_launch_unchanged`).
  - Every failure was a `todo!()` panic, so no test reached any directory-permission check. That is my inference from the stub shape, since the failure text was not shown.
- **Umask.** I found no umask or directory-mode output in the writer's transcript, so nothing to quote. In session 3 the stage shell reports `umask 002` (11:04:14). The writer ran as the same user, so it likely had the same value. That is inferred.
- **Unbounded wait.** I found no run of the contract writer that executed `child.wait()` against a real implementation.
- **Stub removal.** The stubs were reverted before the freeze:
  - 08:51:44: it overwrote `agy/mod.rs` with only `#[cfg(test)] mod contract_tests;`.
  - 08:52:05: a python edit and `git diff --stat` showed only `lib.rs` and `boundary/mod.rs` changed.
  - First freeze attempt (08:51:36) was refused: "none of loom/src/agy/mod.rs … exists".
- **Recorded outcomes.** `freeze.json` records 16 contracts as `build_failed` and 3 as `failed`.

## 5. Where the time went

Approximate wall-clock minutes:

| Phase | Min |
|---|---|
| Contract phase | 32 |
| Workers writing code (08:54:27 to 09:36:38) | 42 |
| Dead wait after w1 and w3 finished (09:36:38 to 09:54:43) | 18 |
| Session-2 start and probe | 14 |
| Waiting on gates and trials (overlapping with other work) | ~26 |
| Review rounds (3 + 0.4 + 0.2 + 1 min) | ~5 |
| Fix rounds (fix worker 14, helper-move edits and build about 6, engineer 8) | ~28 |
| Contract-dispute work and waits (replacements trials and dispute filings) | ~14 |

- **Idle or blocked:** about 18 min of dead wait in session 1.
- **Subagents:** 13 spawns in `spawns.jsonl`: 6 workers, 1 logic probe, 4 reviewers, 1 fix worker and 1 engineer. The first review and the fix worker are what I counted. The lifecycle log has 14 stop events because `a179…` stopped twice.
- **Maximum running at once:** 6, from 08:54:37 to 09:03:21. Probe, review rounds, fix worker and engineer each ran alone, apart from review 1 running beside gate run #1.
- **Tokens, `loom usage --stage agy-boundary`:**
  - 798 requests.
  - 113,274,285 cache reads.
  - 2,813,547 cache creation.
  - 636,217 output.
  - Fresh input is 1,631.
  - Opus subagents account for 455 requests and 69,628,124 cache reads.

## 6. Cause class for each delay of 10 min or more

| Delay | Class |
|---|---|
| Contract phase, 32 min | Required by the contract-writer step (agent work) |
| Session 1 worker phase, 42 min, with build and lock contention | Agent choice: six workers sharing one worktree and `target` |
| 09:36:38 to 09:54:43 dead wait, 18 min | Loom defect. The main agent waited for w1 while w1 sat on a background child (`b65ghdrob`); the stall detector then fired. This reading is inferred from the transcripts and log. |
| Logic probe, 11 min (main idle) | Agent choice, following the orchestration order |
| Gate run #1, 5.4 min | Required by loom's rule. `SKILL.md:279` says "run `loom check` once beside the final review", and the main agent did exactly that. |
| Fix worker, 14 min | The first fixes cover the real findings, but part of the cycle exists because of the faulty frozen contract |
| 10:29–10:38:43 replacement trials, 9 min | Faulty frozen contract |
| Gate run #2, 5.6 min | Agent choice, following the rule: after the fix worker, re-check failures with `--criterion` |
| 10:14:44 to 10:55:01 integrity dispute delay, about 40 min | Agent choice. The integrity gate failure was visible at 10:14 and was disputed only at 10:55. |
| `loom stage complete` run, 6.35 min | Required by loom's rule, but it repeated known failures from a faulty frozen contract |
| 11:04:46–11:17:48 second replacement cycle, 13 min | Faulty frozen contract, plus a loom defect: the same refusal ("changes contracts this filing does not dispute") occurred at 10:55:17 and again at 11:17:41 |

**What I could not find:**

- The contract writer's umask or directory modes.
- Whether the three handoffs I did not open (003, 005, 006) add events.
- A direct trace of the `child.wait()` failure's first detection.
- The exact scope (full or scoped) of each review round beyond `loom stage review status`, which says 4 of 4 full-change rounds are used.
