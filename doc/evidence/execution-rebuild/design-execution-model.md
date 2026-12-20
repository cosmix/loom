# Design: execution model

- Question: Should loom schedule work per worker instead of per stage, and which changes to dependency handling would remove the most lost time?
- Date: 2026-12-20
- Scope: one installation: its completed runs and 30 days of session transcripts. Most runs are loom building loom. No data from other installations exists.
- Tree: the repository between commits 9740b8c7a and 27253c181. File and line references drift, so read the code again before relying on one.
- Produced by: a read-only subagent (opus)
- Status: evidence, not instructions

I recommend building candidate B and dropping A. A dependent stage should start once its dependency's code is reviewed, not once it is merged. Most of the remaining lost time is inside each stage, not between stages.

Each statement is tagged: [code] read from the source, [kn] read from the knowledge base, [data] measured from `~/.loom/stats/plans`, [inf] my inference.

**New measurement.** I merged the start-to-end times of all stages in each of the 26 runs. In 18 runs the time when no stage was running was under 300 s. The large idle gaps were parked runs: 50,792 s, 21,535 s, 11,141 s and 7,328 s [data]. So the handoff from a merged stage to the next costs about a minute. Plans are slow because they are chains of stages and because each stage ends in a long serial tail. In the 5.9 h stage, 215 of 352 minutes (61%) came after implementation: verification 56, review 112, completion 47 [kn: mistakes/stage-throughput.md "One Stage Took 5.9 Hours"].

## 1. Verdicts

**A. Unit DAG (one worktree per worker-table row): reject.**

- Disk and cold builds. Every new worktree builds its own code from cold, and a loom worktree takes 17–20 GB [kn: concerns/worktree-build-cold-start.md, "Constraints set by the operator"]. The operator forbids copying build directories and forbids a worktree pool, both recorded there [kn]. `node_modules`, `.venv` and framework build output also live inside the worktree [kn, "What stays cold"]. With a median of 4 rows per stage and 6 stages wide, that is 24 cold worktrees [inf].
- No headless Claude worker exists. The only `claude -p` launch, `loom ask`, runs with `--tools ""` (loom/src/commands/ask/backend.rs:119-135) [code]. Interactive Claude cannot be captured or made to exit by itself [kn: mistakes/subagent-orchestration.md, "Interactive Claude cannot be captured"]. So a daemon-run Claude unit would be a full tmux session paying the same boot cost as a stage session [inf].
- Everything is keyed by stage: 112 hook references to LOOM_STAGE_ID or LOOM_SESSION_ID; one `worktree`/`session` per Stage (models/stage/types.rs:39-40); commit scopes bound to `loom/<stage-id>` [kn: daemon-owned-commits.md "Scopes"]; stage cache keyed by stage id [kn: stage-build-cache.md].
- The one real gain, units that cannot compile because of each other, can be had without a worktree per unit (see section 2).

**B. Pipelined dependencies: keep, with changes.**

- The gate sits in one place: lifecycle_snapshot.rs:96-103 requires `dep.status == Completed && dep.merged` [code].
- Base selection already handles one completed, unmerged dependency by branching from its branch (git/worktree/base.rs:121-127). It refuses more than one (base.rs:129) [code].
- The review gate already keeps a review valid after the base moves (verify/review/base_move.rs, DESIGN D12) [code].
- Change 1: start on "dependency reviewed", meaning its first clean review round is recorded, not on its first commit. An unreviewed interface churns, and the dependent's frozen contracts would be written against it [inf].
- Change 2: a dependent must never land before its dependencies. Its branch contains their commits [inf].

**C. Provider-aware admission: change.**

- `max_parallel_sessions: 4` (orchestrator/core/orchestrator.rs:71) is a single count across all providers. It is checked once per tick in stage_executor.rs:122 [code].
- Today it rarely binds: only 12 plans ever have three or more stages ready at once [given].
- Build per-provider budgets fed by the quota pollers. Let the daemon choose the lane per stage and per Codex unit. Do not choose lanes per Claude subagent, which needs A.

**D. Doctrine only: keep, but it is not enough alone.**

- It is needed: plans are chains, and summed stage time over wall time is 1.00 at the median [given].
- It cannot get a chain below the sum of its stages' serial tails. It also pushes against the shared hot files, which currently force order on most edges [inf].

## 2. The design to build

"Reviewed-dependency pipelining with a parallel tail."

**Delete**

- The `merged` condition in lifecycle_snapshot.rs:96-103 and in `are_all_dependencies_satisfied_cached` (orchestrator/core/stage_launch_policy.rs:14).
- The single-dependency limit in git/worktree/base.rs:129.
- The single `max_parallel_sessions` number, and the routing sentence in signals/format/budget.rs.
- In skills/loom-plan-writer/SKILL.md section 5: "STAGES ARE EXPENSIVE", "AS FEW SUBAGENTS AS POSSIBLE", and Q2/Q4 of the Stage Necessity Test as reasons to merge stages.
- `loom/maintainability-baseline.txt` as a hand-edited committed file (22 edges).

**Add**

1. **Readiness on "reviewed".** A dependency is ready when its review store has a clean round over its current commit. The fingerprint from verify/review/fingerprint.rs already identifies that commit.
2. **A combined base for several dependencies.** The daemon builds it with `merge-tree --write-tree` plus `commit-tree`, the same two calls `merge_stage` uses (git/merge/tree.rs, signing.rs). A conflict here routes to the existing resolver session.
3. **Keeping dependents current.** When a dependency's branch moves (fix rounds), the daemon merges the new tip into each running dependent with the same merge-tree path. It merges rather than rebases, so `base_move` keeps prior reviews valid. The session is told through its inbox.
4. **A landing rule.** `try_auto_merge` (merge_handler/auto_merge_dispatch.rs) holds a stage until all its dependencies have merged.
5. **Generated files resolved at merge.** The landing already regenerates `knowledge/INDEX.md` on conflict instead of opening a resolver session (git/merge/index_conflict.rs) [code]. Generalise this into a plan-declared list of regenerable paths, each with a regeneration command: the maintainability baseline, `web/dist/**`, schema and route registries. The completion generated-output policy already exists [kn: merge-flow.md]. This works for any language.
6. **Module roots and registries.** Plan doctrine: a foundation stage creates every registration point, such as `mod` lines, the dispatch arm and route entries, with stubs. Later stages then touch only their own files. Doctrine shape: foundation, then N parallel stages, then wiring.
7. **Per-provider admission.** `[admission] claude = N, codex = M, agy = K`, lowered by the quota pollers. It replaces `--max-parallel`.
8. **Parallel tail inside a stage.** Run the logic probe and a scoped review per unit as each unit finishes. Run `loom check --static` with all completion checks in one pass that reports every blocker together, instead of one dispute per session.
9. **Shared-tree breakage.** For a fix worker that cannot compile, give it a detached worktree of HEAD sharing the stage's target directory. This is the documented fix [kn: codex-lane-rogue-wrapper.md "Review rounds looped…"]. Doctrine: workers in one wave must compile on their own, or be chained.

**Reuse:** merge-tree landing, resolver sessions, `base_move`, daemon-owned commits, the stage cache, native Codex units (unchanged), and the stage as the unit of session, worktree and gate.

**Modules affected:** orchestrator/core/{lifecycle_snapshot, stage_launch_policy, stage_executor, merge_handler}, git/worktree/base.rs, git/merge/{tree, index_conflict}, verify/review, orchestrator/signals, skills/loom-plan-writer, skills/loom-orchestration.

## 3. Expected effect

- **A chain of two median stages (77 min each)** drops from about 154 min to about 113 min. Assumption [inf]: the first clean review arrives at about 55% of the stage, scaled from the dissected stage where review began at minute 193 of 352. The dependent then starts at minute 42 instead of 77.
- **Fan-out plans.** The critical path becomes foundation + the slowest parallel stage + wiring. A plan that is a 4-stage chain today, reshaped as 1 + 2 parallel + 1, goes from about 4×77 to about 3×77 before pipelining and about 2.2×77 with it [inf, assumes the doctrine reshapes plans that way]. Summed time over wall time should rise from 1.00 to between 1.5 and 2.5 [inf].
- **Tail inside a stage.** Running the verification and review passes alongside implementation and finding every completion blocker at once could save 40–80 min at p90. Assumption [inf]: the overlap seen in the 5.9 h stage applies generally.
- **Sessions per stage:** unchanged, at about 2 plus disputes. Disputes should fall because blockers arrive together [inf].
- **Tokens:** about 10–20% more per plan. Each extra stage costs about a 10-minute contract session and a session boot [given]. Re-merges when a dependency moves add some rework [inf]. Tokens per stage do not change.

## 4. Risks, and what would prove the design wrong

- **Rework cascade.** A dependency's fix round changes an interface after its dependent started. Waiting for a clean review limits this but does not remove it.
- **Disk and cold builds.** Wider plans mean more cold worktrees; for Rust that is 17–20 GB each [kn]. Admission needs a per-machine worktree budget.
- **Merge conflicts.** More concurrent stages mean more resolver sessions until the regenerable-file mechanism and stub-first registration are in place.
- **Quota pressure.** Higher concurrency is not proven against provider limits. The knowledge base records no 429 measurements [kn: none found].
- **Proof it is wrong:** in a pilot, more than about 25% of pipelined dependents need a restart or a resolver because their dependency moved. Or summed time over wall time stays below 1.2 after the doctrine change, meaning the work really is serial.

## 5. Smallest first step

Two changes:

1. In lifecycle_snapshot.rs:96-103 and stage_launch_policy, accept a single dependency that is Executing or Completed and has a clean review round recorded. The existing base.rs path then branches from its branch.
2. In `try_auto_merge`, hold a stage until its dependency has merged.

Re-plan one of the 34 pure-chain plans as two stages and run it. Compare wall time and resolver count against its recorded statistics run.

## 6. What the candidates miss

- **The serial tail is the biggest lever, not scheduling.** 61% of the dissected stage came after implementation [kn], while handoff between stages costs about a minute [data].
- **Gates run twice.** Integration-verify (median 111 min) repeats what every stage gate already checks [given]. Each stage's completion should run only the impact-selected tests (verify/impact_tests already exists [code]). Integration-verify should be the one full gate.
- **Contracts block implementation.** The contract session (median about 10 min, 25 in the dissected stage) runs before any implementation starts. The freeze could check that contracts fail against the base commit, so implementation workers start at the same time [inf].
- **Hot files.** Most dependency edges exist only because stages share generated or registry files. Regenerating those at merge removes more forced ordering than any scheduler change [inf, from the 130 of 185 edges with overlapping `files:`].

### Critical Files for Implementation

- loom/src/orchestrator/core/lifecycle_snapshot.rs
- loom/src/git/worktree/base.rs
- loom/src/orchestrator/core/merge_handler/auto_merge_dispatch.rs
- loom/src/git/merge/index_conflict.rs
- skills/loom-plan-writer/SKILL.md
