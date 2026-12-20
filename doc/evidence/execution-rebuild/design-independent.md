# Design: independent architecture review

- Question: What structural causes slow loom plans down and let defects through, judged independently from the measured facts?
- Date: 2026-12-20
- Scope: one installation: its completed runs and 30 days of session transcripts. Most runs are loom building loom. No data from other installations exists.
- Tree: the repository between commits 9740b8c7a and 27253c181. File and line references drift, so read the code again before relying on one.
- Produced by: a read-only subagent (opus)
- Status: evidence, not instructions

## Loom architecture review: what slows plans down and lets defects through

Each statement is tagged [code] (read from the code), [kb] (read from the knowledge base), [given] (from your measured facts) or [inf] (my inference).

### 1. Structural causes

**C1. A dependency edge waits for the whole upstream stage to finish and merge.** A stage is ready only when every dependency has `status == Completed` and `merged == true` (`loom/src/plan/graph/scheduling.rs:13,30-43`) [code]. Finishing includes the contract phase, review rounds, the gate and disputes. So an edge that exists because two stages write the same file (Q2, `skills/loom-plan-writer/SKILL.md:242`) costs the entire upstream lifecycle, about 77 minutes at the median [given]. About 130 of the 185 edges overlap on files, and 62 of them on two paths or fewer, usually ledgers and registries such as `maintainability-baseline.txt` (22 edges) [given]. These edges explain why summed stage time divided by plan time has a median of 1.00, and why 34 plans are pure chains [inf]. A conflict on one registry line is treated as if it were a real dependency on the other stage's work [inf].

**C2. The stage is used for four things at once: isolation, verification, review and merge.** That makes each stage expensive. The skill then tells planners to avoid stages ("STAGES ARE EXPENSIVE", "AS FEW SUBAGENTS AS POSSIBLE", `SKILL.md:221-223`) and to cap them at 500k tokens and 90 minutes (`SKILL.md:217,244`) [code]. Both pressures act together, so plans end up with one large serial stage or a chain of them, and a median of 4 workers [given]. Cost is fixed per stage and the doctrine treats that cost as given. Nothing in the doctrine or the defect log ever merges stages: about 10 fixes added a stage, a wave or an edge, and none merged or removed one [given].

**C3. Contracts freeze while they still fail to compile, and fixing a frozen test is slow and paid for in review rounds.** `judge_run` accepts a compiler rejection as a valid red (`verify/contracts/freeze.rs:104`; `RED_OUTCOMES` in `contracts/mod.rs:60`) [code]. A test that does not compile proves nothing about its fixtures, its run directory or the environment. In the running stage, 16 of 19 contracts froze as `build_failed` [given]. The writer's stubs, which would have exercised those fixtures, are thrown away [given].

The freeze also runs in a different environment from the gate. The writer runs in a session sandbox and the gate runs in a daemon host job with umask 002 [given]. The running stage's failure is a cause already written down in `mistakes/dispute-guards-delivery.md:125-129` [kb]. Once a frozen test is wrong, replacing it costs a trial, a dispute, an adjudicator session, a re-freeze, a new gate run and another counted review round, against a cap of `MAX_COUNTED_REVIEW_ROUNDS = 4` (`verify/review/churn.rs:9`) [code]. This explains the 3-hour running stage and the 47-minute tail of the 5.9-hour stage [given/kb].

**C4. Verification comes last and runs in series, and an LLM schedules it.** The logic probe is "doctrine only… no gate checks that it ran" (`verification-v2-gates.md`, "Logic Probe") [kb]. The worker table is free prose: code parses it only to emit ownership warnings (`plan/schema/structural_checks/worker_table.rs:18`), and the main agent decides the waves [code].

In the 5.9-hour stage, the first review started at minute 193 and found 7 major defects, and the completion blockers came out one at a time (`mistakes/stage-throughput.md`) [kb]. The defect class that is cheapest to catch, wrong claims about code, sits at 150 entries during pressure testing [given]. Loom catches most defects at review or at the gate, the most expensive points [inf].

**C5. All workers of a stage edit one shared working tree.** There are about 25 logged cases of workers in the same wave that could not compile because of each other's edits [given]. The doctrine's answer, foundation workers and pinned interfaces, makes the worker chains longer [inf].

### 2. Major changes

**M1. Wait for the work a stage needs, not for the upstream merge.**

- Delete: Q2 (file overlap) as a reason for a separate stage, and the line-count ledger as a shared hand-edited file.
- Add:
  - The daemon computes edges from declared symbols and interfaces, not from overlapping `files:` entries.
  - Append-only or generated registries (ledgers, route and schema tables, `lib.rs` module lists) are regenerated at merge by a deterministic step for the target language.
  - A downstream stage may start from the upstream branch tip once the upstream stage has frozen its contracts and its interface; it rebases at merge.
- Reuse: `merge_tree` conflict detection (`git/merge/tree.rs`) and the existing re-verification at merge.

**M2. Let code schedule and verify, and make the stage a cheap unit of isolation.**

- Delete:
  - The "STAGES ARE EXPENSIVE" and "AS FEW SUBAGENTS" doctrine.
  - Q4 as a reason to split a stage.
  - The prose worker table.
  - Waves run by the main agent.
  - The logic probe as a separate step that snapshots and restores the tree.
- Add:
  - A typed `workers:` schema: id, files, tier, brief, `after`.
  - The daemon spawns the workers of every stage as one global DAG, under per-provider token budgets (the Codex admission model in `native_worker/admission.rs:205`, generalised to every provider).
  - Each worker gets its own worktree and its own scoped review. The probe's checks become part of that per-unit review.
  - A stage becomes only a merge boundary.
- Raise the default `max_parallel_sessions`, currently 4 (`orchestrator/core/orchestrator.rs:71`) [code], to a limit set by the provider budgets.
- Reuse: the Codex chain runner, `--after`, and the stage admission lock.

**M3. Freeze contracts only when they compile against stubs, run where the gate runs.**

- Delete: `build_failed` as an accepted red. Also delete the separate session-sandbox freeze check: the freeze becomes the gate's own host job, with the same umask and the same confinement.
- Add:
  - The writer commits a compiling stub (signatures only) as a frozen-at-boundary scaffold. The freeze must then fail on assertions only.
  - A failure that a contract's fixture or harness causes (environment markers, permission errors, hangs past a timeout) goes back to the contract writer automatically, before the implementer starts.
- Reuse: the `Freeze` host job (`host_verify/freeze.rs`) and `refuse_unresolved`.

**M4. Repair failures with code, quickly.**

- Delete:
  - Adjudicator sessions for contract fixture faults.
  - The review-round charge for edits to contract files.
  - Blockers surfaced one at a time.
- Add:
  - `loom check` returns every blocker in one run.
  - A frozen-file defect whose replacement keeps the test names and passes on the stub and the implementation is accepted mechanically: no new session, and the round budget is untouched.
  - Before a gate retries, retrieval forces in the mistake topics that match the failure's text.
- Reuse: the trial path (`--contracts --replacement`) and `kept passes`.

**M5. Check plan claims against the code before the plan runs.**

- Add a deterministic pass in `loom plan verify` that resolves every symbol, path and signature a plan or brief names, using `loom map --find-all` and `--impact`, and fails the plan on a mismatch.
- The defect log's top classes, unverified claims about code (150) and ownership gaps (120), become machine checks, not review rounds [inf].

### 3. Ranking

Rank = (wall-clock saved × confidence) ÷ build cost. All figures are assumptions.

| Rank | Change | Saved / confidence / cost | Reasoning |
|---|---|---|---|
| 1 | M3 | 30-90 min per stage with contracts / 0.8 / small | One branch to delete in `judge_run`, and one job type to reuse |
| 2 | M4 | 30-60 min per failed gate / 0.7 / medium | The dissected tail was 47 min; the running stage repeated it for hours |
| 3 | M1 | 25-50% of plan wall time / 0.6 / medium-large | Assumes most of the ~130 file-overlap edges are ledger or registry overlaps, not semantic ones. Only the 62 small overlaps are measured. |
| 4 | M5 | Fewer pressure rounds and first-review defects / 0.6 / small | Cuts planning time more than run time |
| 5 | M2 | 30-60% of the `executing` phase / 0.5 / large | Assumes provider quota allows about 2× today's concurrency. The `executing` phase is not broken down in the statistics, so the gain is uncertain. |

### 4. Risks, and what would prove me wrong

- **M1:** starting a stage from an upstream tip before it merges invites rebase churn. I am wrong if more than half of the overlap edges carry real semantic dependencies. Check this by sampling 20 of the 62 small-overlap edges.
- **M2:** worktrees and cold builds multiply (`concerns/worktree-build-cold-start.md`), and quota throttling may cap any gain from parallelism. I am wrong if the peak of 9 concurrent subagents already hits provider 429s. `loom usage` history would show it.
- **M3:** stubs cost the writer time, and for some languages a stub means scaffolding. I am wrong if most refused freezes and disputes come from assertion logic, not from fixtures, run directories or the environment. The 12 disputes and 11 refused freezes can be classified to test this.
- **M4:** mechanical acceptance could let a weakened test through. The rule requires identical test names and assertion bodies, and an exception only for fixtures.

### 5. Smallest experiment with the largest expected gain

Rerun one completed multi-stage plan that has two or more stages chained only by ledger or registry overlap, with two changes:

1. Freeze only on assertion failures, using compiling stubs, run in the host-job environment.
2. Drop the ledger edges and regenerate the ledger at merge.

Do it by hand-editing the plan copy plus a one-line patch to `freeze.rs:104`. Compare its wall time, failed gates and review rounds with the recorded `~/.loom/stats/plans/*.json` entry for the same plan.

### Critical files for implementation

- loom/src/plan/graph/scheduling.rs
- loom/src/verify/contracts/freeze.rs
- loom/src/host_verify/freeze.rs
- skills/loom-plan-writer/SKILL.md
- loom/src/native_worker/admission.rs
