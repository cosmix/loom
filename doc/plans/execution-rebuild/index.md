# Execution Rebuild Metaplan

This file is the hand-over for a program that changes how loom executes plans. An agent with no other context can write each remaining plan from it when that plan's turn comes. It is not a loom plan. Plan 1 is written: [PLAN-tail-and-shape.md](PLAN-tail-and-shape.md), with its briefs under `doc/plans/briefs/tail-and-shape/`. Plans 2 to 5 are sections below. Each is authored with `/loom-plan-writer` just before it runs, against the tree the earlier plans leave.

The evidence behind every figure and decision is in [doc/evidence/execution-rebuild/](../../evidence/execution-rebuild/README.md).

## Status

| Plan | State |
| --- | --- |
| 1. Tail and shape | Written. Pressure-tested on 2026-12-20 (67 findings, folded in). Passes `loom plan verify --strict`. Not dry-run. Runs after `PLAN-agy-support`. |
| 2. Verification core | Section below. Waits on decisions O2.1 and O2.2. |
| 3. Compiled plans | Section below. Waits on the plan-time decision. |
| 4. Native units and admission | Section below. Waits on its five decisions. |
| 5. Cleanup | Section below. Written last. |

Whoever writes, runs or merges a plan updates this table and corrects any section the merge made untrue.

## How to use this file

1. Read "Objective", "Evidence and its limits", "Why loom is slow" and "Target". They hold the reasoning every plan shares.
2. Read the section of the plan you are about to write, then the evidence files it cites. The evidence is dated 2026-12-20 and comes from one installation. File and line references in it drift.
3. Check the section's "Depends on": the earlier plans are merged and the operator has installed the result. A stage session and the gate run the installed loom, hooks and skills, never the worktree's.
4. Put every question under "Decisions the operator must make" to the operator before you write. Do not pick a branch yourself.
5. Run the investigations under "Ground first" against the tree as it stands. Every code map names the commit it was read at: read the files again.
6. Write the plan the way plan 1 was written:
   - map the territory into stages whose file sets are disjoint;
   - write the settled decisions of every stage in one file, `doc/plans/briefs/<plan>/common.md`, and start every brief from it;
   - give each stage to an author that grounds it in the code and writes its briefs: sonnet for mechanical stages, opus for state machines, concurrency and security;
   - assemble one plan file, run `loom plan verify --strict`, then `--dry-run` from a host shell, then `/pressure`, and fold the validated findings in.
7. Shape every plan skeleton first: a skeleton stage, then stages side by side, then one doctrine stage that owns every doctrine text. Every worker row or unit starts on a floor lane and states why when it is above it.

The operator's standing instructions for this program:

- The operator asked for one plan. On 2026-12-20 the operator accepted this file as the hand-over for plans 2 to 5. Do not split or re-scope further without asking.
- The main agent thinks about the system and delegates the features. Context comes from `loom knowledge` first. Exploration goes to subagents with specific questions: haiku first, then sonnet, then opus when an answer does not satisfy. Design goes to opus (operator, 2026-12-20).
- For every proposed change, state the measured cost it removes. Drop a change that has none.
- Before building on a platform feature, name the loom mechanism that already does the job. Headless Claude Code and the Agent SDK were proposed and rejected on that ground.
- Figures from one installation are one sample. Acceptance bars are structural.
- A plan's text is never out of date: a statement about the repository names the commit it was read at or is written as a condition.
- loom is written in Rust and often builds itself. It is also used by dozens of people on hundreds of projects in many languages and environments. A text argued in the terms of one toolchain (`cargo`, `clippy`) reads as written without knowing that (operator, 2026-12-20). State every problem, decision and example in terms that hold for any language and runner. A toolchain name belongs in the acceptance commands of a plan that changes loom's own code, or beside a second example from another ecosystem.
- The requirement that comes first: stages stop running every test again, repeatedly, for minor defects that are fixed in seconds. It has cost hundreds of hours (operator, 2026-12-20).
- After `PLAN-agy-support`, the five plans of this program run next and nothing else does. They are specified together with the operator: for each plan a summary of what it does and its open questions. Other unstarted plans are ignored, and no order against them is set (operator, 2026-12-20).

## Objective

- Dozens of workers write code at the same time, wherever the work allows it.
- No check runs twice on unchanged input, and a failure is repaired once.
- Every piece runs on the cheapest lane that can do it: `haiku`, `codex terra`, `codex luna`, `agy helium` first.
- Work is spread over Anthropic, OpenAI and Google by quota headroom, and concurrency backs off before a provider throttles.
- Fewer defects reach review, and those that do are fixed by the worker that still holds the context.
- Every plan in this program deletes more mechanism than it adds.

## Evidence and its limits

The reports are under `doc/evidence/execution-rebuild/`; its `README.md` lists each file with the question it answers.

Every figure in this file comes from one installation: 26 completed runs with statistics, most of them loom building loom, and the session transcripts of the last 30 days. loom has many users and no analytics. On larger codebases every per-run cost below is higher: a cold build per worktree, a full-suite run, an exploration pass. The figures show where time goes. They are not targets, and no plan in this program is accepted on a number of minutes. Acceptance bars are structural: dependency depth, checks repeated on an unchanged tree, sessions replaced, work that waits on work it does not need.

| Fact (this installation) | Value |
| --- | --- |
| Plans on disk | 109; 39 have one implementation stage; 34 of the other 70 are one chain; 12 have three or more stages at one level |
| Summed stage time over plan wall time, 26 runs | median 1.00, max 2.23 |
| Six real plans redrawn at worker level | 3 to 7 workers deep, 10 to 36 wide; as planned, 4 to 9 stages deep |
| Dependency edges between stages, six plans | 37: 8 forced only by a registry, generated or documentation file; 9 by a symbol alone; 20 by an implementation file both stages edit |
| Standard stage, 20 most recent | median 57 min: contract session 8, implementation 18, logic probe 8, review 5, fixes 6, gate waits 3 |
| Time after the last implementer returns | median 45% of a stage |
| Failed gate run followed by another full run | 18 of 20 stages |
| Passes kept by the kept-pass ledger | 0 in all 25 stages that record it |
| Integration-verify, 6 runs | median 99 min; 51% waiting on gate runs; median 6 gate runs, 3.5 failed |
| Review findings, 501 sampled | 63% in round 1; later rounds nearly as severe; brief silent on the defect in 83% of 35 cases read; 7% catchable by an existing tool |
| Implementers in 20 stages | Claude: 54 sonnet, 6 opus, 4 haiku. Codex: 37 sol, 10 terra, 7 astra, 0 luna |
| One spawn | about 28,000 tokens of boot; a median stage reads 44.5M cached tokens |
| Throttling in 30 days | no 429 and no usage-limit event; six 529 responses; up to 23 agents in one minute without an error |
| Weekly quota on the day | Claude 49% used, Codex 0% |

## Why loom is slow

1. **The stage is the only unit.** One stage is the unit of isolation, contract writing, review, gate and merge at once. A dependent stage is ready only when its dependency is completed and merged (`loom/src/plan/graph/scheduling.rs`, `loom/src/orchestrator/core/lifecycle_snapshot.rs`), so one shared file or one imported type costs the dependency's whole life. The planning doctrine then splits work by a size cap and chains the pieces by file overlap. The work itself is wide; the plan makes the chains.
2. **A model session schedules the tail from prose.** After the code is written, the stage's main agent runs probe, review, gate, fixes and disputes one after another, following about 47 KB of doctrine. In the stage studied in detail the workers finished at minute 95 and the first gate run started at minute 167; the gate named four failing contracts and printed none of their output; the cause was already recorded in the knowledge base; a stalled wait and then a verdict each replaced the session.
3. **Checks are repeated.** The pass cache is keyed on the whole tree, so any edit reruns everything. The kept-pass ledger that was built to avoid this is bound to a session id and has kept nothing. Integration-verify runs the full suite about six times.
4. **Contracts are written blind, frozen on a build failure and repaired in court.** The contract writer works from the stage description before any code exists. A compile failure counts as red, so a frozen test's setup first runs against real code at the gate. Replacing a frozen file takes scratch copies, a trial, a filing, a judge session, a verdict wait and a re-freeze.
5. **Staffing follows habit.** Worker tiers are chosen by the plan author and the stage's main agent. Nothing checks the doctrine's own rule that a row starts on the cheapest lane. The doctrine treats a spawn's cost as the reason to keep workers few, while a spawn is a small fraction of a stage's tokens.
6. **Nothing adapts to the providers.** Admission is three fixed numbers: 4 sessions per run, 6 Codex units per stage, 2 host jobs for the whole daemon. Quota pressure changes one sentence in a prompt. The binding limit observed is the weekly quota of one provider while another sits idle.

## Target

| Decision | What changes | What it removes |
| --- | --- | --- |
| **Plans are wide by construction** | A plan with more than one stage starts with a skeleton stage that merges every shared signature, type and registration line; every other stage depends on it alone. `loom plan verify` prints depth and width. Later the plan carries typed units and, if the operator decides so, a skeleton compiled at plan time. | Chains; the Stage Necessity Test; the two "few" banners; waves and foundation workers; most compile-order failures between workers |
| **The daemon runs the choreography** | The gate starts when a stage's last worker returns. One wait covers a dispute's filing and its verdict, and the session that waits is kept. Later the daemon decides when every unit starts and on which lane and tier; the stage session spawns exactly the Claude units the daemon queues, and the spawn guard refuses any other spawn. | Check-timing rules and refusals; session replacement on a verdict; the scheduling, waiting and routing doctrine a model follows today |
| **One result per input** | A check result, pass or fail, is recorded against what it read and is returned instead of rerun. A failed report carries the failing output and the recorded causes that match it. | The kept-pass ledger; repeated full runs; reruns made only to see why a test failed |
| **Tests are owned and repairable** | A setup repair that keeps every assertion is judged in seconds on the fast slot and the session keeps working. Later, contracts live in the skeleton and test integrity protects them. | The contract court for fixture faults; the serial contract session; frozen files that cannot run |
| **Cheapest eligible lane** | `loom plan verify` fails a worker row above the floor that states no reason. Later the daemon assigns the lane: the cheapest one the unit is eligible for, on the provider with the most headroom, and moves a failed unit up one tier with its evidence. | Tier chosen by habit; routing prose; the idle second provider |
| **Admission that adapts** | Per-provider concurrency grows while a provider answers cleanly and halves on a throttle signal, under the quota windows the pollers already read. | `--max-parallel 4`, the fixed caps, the pressure sentence |

## Plans

### 1. Tail and shape (written)

[PLAN-tail-and-shape.md](PLAN-tail-and-shape.md). Changes that need no new execution model. Four code stages run side by side, then one doctrine stage.

- `dispute-fast-path`: a contract dispute names its contracts itself, so `--contract` is optional with a `--replacement`; one wait covers the filing and the verdict; a verdict never replaces a session that waits for it, including when the daemon completes the stage itself; a setup repair that keeps every assertion is judged on the fast slot.
- `gate-evidence`: a failing check prints the failing output; a failed gate report lists the recorded mistakes that match it.
- `gate-autorun`: the daemon starts the gate once a stage's last worker has returned and no writer has been out for 90 seconds, and one quiet period after integration-verify starts; a check the daemon started is not charged to the stage's failed-run budget until a session joins it or reads it; an unchanged tree (HEAD, tree digest and gate inputs, which include the target branch's commit and the memory journal) is never checked twice; three check refusals go.
- `plan-shape`: `loom plan verify` prints depth, width and the files each dependency edge shares; a worker row above the floor lanes must state why; the warning that asks authors to group single-file workers goes.
- `doctrine`: skeleton-first plan shape; one worker per independent piece; floor lanes including `codex luna` and `agy helium`; the gate and dispute text rewritten to match.

Acceptance, on any installation: the plan-writer doctrine teaches depth two unless the prose names a behaviour dependency, and `loom plan verify` prints the depth (no check refuses a deeper plan; whether new plans follow it is read from plan statistics later); no check job runs twice on one tree; no dispute filing is refused for a missing contract id; no verdict starts a fresh session while one waits; integration-verify has its first full result before its first review round returns.

It runs after `PLAN-agy-support` (operator decision, 2026-12-20). The sibling plan changes the same doctrine files, signal text, plan schema and daemon core, so the briefs anchor by symbol and sentinel. Commit the plan and its briefs (`loom run` refuses an uncommitted plan), then rerun `loom plan verify --strict --dry-run` on it after the sibling plan merges and before `loom run`. The plan's "Sibling plans" section lists the unstarted plans that share files with it (`PLAN-autonomous-recovery`, `PLAN-live-test-lane`, `PLAN-loom-ui-mods`, `PLAN-vm-test-devices`, `PLAN-web-host-graft-followthrough`, `PLAN-ignored-plan-inputs`, and `PLAN-model-router-hooks` through its integration-verify and knowledge stages); the operator sets the order, and whichever runs second re-reads the shared files and is re-verified. After plan 1 merges, those plans' worker rows above the floor lanes need `(why: ...)` to pass `--strict`.

### 2. Verification core

**What this plan changes.** A check result, pass or fail, is recorded per check against the files that check reads, and is returned instead of rerun while those files are unchanged, in any session and in any worktree holding the same content. The kept-pass ledger and the impact gate's vouching machinery that fed it are deleted. Review coverage is computed per file from the content hashes every review round already records, so a round over the files due counts toward the gate. A worker runs the tests it acts on with `loom test -- <command>`, which the daemon runs as a host job in the stage worktree under the gate's confinement; the shell-token test guard is deleted. Criteria of one job run concurrently across build locks, and host-job slots follow the running stages.

It leaves alone: contracts, the freeze and disputes (plan 3); the plan schema, except what decision O2.1 may need; who launches workers (plan 4); the confinement profile, umask included (open, see "Directions rejected"); the impact-selected tests gate as a check of its own.

**Depends on.** `PLAN-agy-support` and plan 1 (`PLAN-tail-and-shape.md`) merged, and the binary installed by the operator with `./dev-install.sh`:

- Plan 1's `gate-autorun` rewrites the files this plan owns (`host_verify/{mod,submit*,wait,wait_state,runner*,digest,history}.rs`, `commands/verify*.rs`, `orchestrator/core/host_jobs.rs`) and adds the job-level record this plan generalises: `host_verify/submit_recorded.rs`, `verification/<stage>/recorded-<key>.json`, `loom check --rerun`.
- Plan 1's `gate-evidence` puts the failure excerpt in `CriterionOutcome.summary`; a recorded failure carries it unchanged.
- Plan 1's `doctrine` stage removes the check-timing prose this plan's doctrine builds on.
- `PLAN-agy-support` widens native units to agy; `loom test` must serve them (ground question 4).

**Problem and evidence.** Evidence files are under `doc/evidence/execution-rebuild/`.

1. The kept-pass ledger kept nothing: `criteria_kept` is 0 in all 25 standard stages with gate statistics, 18 of them after the ledger merged (`design-verification.md` section 0). It is counted in `plan_stats/gates.rs::count` from `RunOrigin::Kept`.
2. Why it kept nothing, read from the code at e15c51f46 and from the running plan's `.loom/work/verification/` records on 2026-12-20 (summarised in `doc/evidence/execution-rebuild/kept-pass-diagnosis.md`; the records themselves were not kept):
   - Only a `complete` job keeps; a `check` job only records (`child_kept.rs::record_check_passes`, `run_keeping`). A completion discards the stored ledger unless its `KeptBinding { session_id, policy, base }` equals the check's (`kept.rs::kept_indices`).
   - Sessions change exactly at the tail. In `agy-worker-lane` the last check ran in one session and the two completions in two others, within 11 minutes. In `agy-boundary` the passing completion's session ran no check.
   - On a passing completion a kept pass skips its run only in `kept::must_run`, and only for a test-runner criterion (`child_kept.rs::is_test_runner`). That needs an adapter answering `selection_equivalent` and `selection_closed`; only `testrun/adapters/cargo_test.rs` does, for `cargo test --lib` of one package with no path dependency and no other workspace member (`cargo_test/closed.rs`). Clippy, fmt, `--test` targets, shell, bun, go, pytest and every other runner rerun.
   - The impact gate must also be conclusive and vouch for every file changed since the pass (`verify/impact_tests/reach/vouch.rs::classify`). It never vouches for prose, manifests, configuration, fixtures, a file without symbol-level graph coverage, a file with inline tests or item-level macros, or a file whose tests were served from the pass cache.
   - A pass held while another criterion fails is reported as kept, but the job fails anyway. On an unchanged tree the pass cache already answers: `agy-worker-lane`'s passing completion served 32 of 34 criteria as `cached`, none as `kept`.
   - Consequence for scoped reuse: impact selection can prove a criterion's inputs unchanged only for `cargo test --lib` of a single-package Cargo crate, over files with symbol-level graph coverage. For every other language and criterion kind it proves nothing, so the input set of a check cannot come from it.
3. The pass cache keys on the whole tree (`map-gate-cache-contracts.md` Area 2). `verify/criteria/cache_fingerprint.rs::capture_with_budget` hashes the absolute `acceptance_dir` and `repo_root`, a manifest of every tracked and untracked file (`cache_manifest.rs`) and the `HEAD` text, which names the branch (`cache_git_state.rs::hash_git_state`). Any edit voids every criterion, no result moves between worktrees, and only passes are stored.
4. Criteria run one after another: `verify/criteria/runner.rs::run_acceptance_with_config` is a plain loop. In `agy-boundary` per-criterion durations summed to 301 of 323 s (`design-verification.md` section 0).
5. `host_verify/runner.rs::DEFAULT_SLOTS = 2` for the whole daemon; each stage has one current and one pending job, and a new request cancels the current one (`host_verify/submit.rs`; `map-gate-cache-contracts.md` Area 1). Integration-verify spends a median 51% of its 99 minutes waiting on gate runs, median 6 runs (`measure-stage-time.md`).
6. Only an unscoped round counts, and any code edit since the latest one forces another (`verify/review/store_scope.rs::counts_for_gate`, `gate.rs::covers_review`; `map-disputes-review-merge-plan.md` Area 5). `agy-boundary` ran rounds 3 and 4 with nothing to find (`timeline-agy-boundary.md` section 1). Each `ReviewRound` already records `files`, path to content hash, and a scoped round records `scope` (`verify/review/store.rs`).
7. Later review rounds are nearly as severe as the first, 37% non-minor against 42%, and about 18% of later findings sit in a file round 1 already flagged (`measure-review-findings.md` (c), (d)). Narrower re-review must keep seams covered.
8. Workers test in the session sandbox, which reads failures differently. In `agy-boundary` a worker saw the six failing contracts at minute 57 as "/ is owned by another user"; the gate reported them at minute 172 as directory-mode refusals (`timeline-agy-boundary.md` section 2). Six workers made about 55 Bash calls of 60 s or more on one `target` lock (section 3). Two recorded mistakes say a session-sandbox failure is no evidence about the host job (`mistakes/test-sweep-and-fixture-discipline.md`, `mistakes/review-integration-verification.md`).
9. Worker test runs are policed by program name: `hooks/guard/verify/matchers/mod.rs::VERIFY_PROGRAMS` lists 35 runners, `hooks/guard/registry/interest.rs` prefilters on it, and the guard is registered as `hook run subagent-verify-guard` in `fs/permissions/hooks/config.rs` and `fs/permissions/codex_hooks.rs`.

**Settled decisions.** No settled item of the metaplan is contradicted by the code. The first item's open question is answered by fact 2: impact selection cannot carry the scoping, so the input set comes from O2.1.

- **D2.1 One result per check and input.**
  - A check's record keys on its contract digest, its execution identity (`ExecutionIdentity`: environment, containment policy, executables) and a digest of its input set (O2.1). A request whose key matches gets the record, pass or fail, with the failure output `gate-evidence` stored, and nothing runs.
  - Non-criterion checks (goal-backward, contracts, integrity, impact tests, wiring) read the whole tree: their input set is the tree.
  - `loom check --rerun` reruns everything; this plan lets it combine with `--criterion <n>`, which is how a reused flaky failure is retried.
  - Reason: fact 2; the session binding and the Cargo-only vouching are what voided reuse.
  - Deletes `host_verify/kept.rs`, `kept/tests.rs`, `child_kept.rs`, `store/kept.rs`; the keeping phases of `child_complete.rs` (`run_completion_acceptance`, the last phase in `run_after_acceptance`, `forget_unless_eligible`); `RunOrigin::Kept`; `GateStats::criteria_kept` and its web field; `VouchSlot`, `ImpactOutcome::vouched`, `impact_tests/reach/vouch.rs`; the adapter methods `passed_tests`, `selection_equivalent` and `selection_closed` with `cargo_test/{closed,evidence}.rs` and the cached passed-test names; plan 1's job-level record once per-check records answer every label. Whole files alone come to about 1,340 production and 3,500 test lines (`wc -l` at e15c51f46).
- **D2.2 The key moves with the content.**
  - The fingerprint takes the acceptance directory relative to the checkout root, and drops `repo_root` and the `HEAD` text. A criterion that runs `git` stays uncacheable (`cache::is_cacheable`).
  - Reason: a result proved in a stage worktree answers a resumed stage and integration-verify.
  - Deletes `cache_git_state.rs` and the path inputs.
- **D2.3 Review coverage per file.**
  - A changed file is covered at its current hash when a well-formed round recorded that hash for it and was unscoped or listed the file in `scope`. A file is due when it is changed and not covered.
  - The gate needs every due file covered and at least one well-formed unscoped round on the stage. Unprotected prose (`prose.rs`) and an intact frozen replacement (`frozen_cover.rs`) are never due.
  - Reason: fact 6; the hashes are already recorded, so this adds no store.
  - Deletes `counts_for_gate`, the fingerprint-equality rule of `covers_review` and the "scoped rounds do not count" text of `gate.rs::no_gate_round`.
- **D2.4 `loom test -- <command>`.**
  - A new top-level command relays one command to the daemon under a new relay kind beside `RequestKind::Check`. The daemon runs it as a host job of a new `JobKind` in the caller's stage worktree, with the gate's confinement, stage cache and environment, and the command prints its output and exit code.
  - It counts against the host-job ceiling but never supersedes, joins or waits behind a gate job, and its result is no gate record.
  - Reason: fact 8; the worker and the gate then read the same failure.
  - Deletes `hooks/guard/verify/**` (571 production lines), its `interest.rs` entry and both hook registrations.
- **D2.5 Concurrency.**
  - Criteria of one job run concurrently in groups keyed by build lock (ground question 3 defines the key); a group runs its criteria in order.
  - Host-job slots are the number of executing stages plus one, under the ceiling of O2.2.
  - Reason: facts 4 and 5. Deletes `DEFAULT_SLOTS`.

**Decisions the operator must make before the plan is written.**

- **O2.1 How a check's input set is known.** In a single-crate Rust repository every Cargo criterion reads the whole crate under any option; the gain is between packages and languages. The choice sets the `scoped-reuse` territory and whether `plan/schema` is in it.
  - (a) Declared: a criterion may name `reads:` globs in the plan; none means the whole tree, as today. Sound where written; a wrong glob returns a stale result that only integration-verify catches. Adds a schema field and a `loom plan verify` check that every glob matches a file.
  - (b) Inferred: the project root of every simple command the criterion runs (`testrun::recognize::located_invocations` plus project detection), with the manifests and lockfiles above it; the whole tree when any command has no root. No author work, but wrong for a test that reads another package (this repository's `web_bundle_fresh` reads `web/`), so it needs (a) as an override.
  - (c) Traced: record the files the confined process tree opens. Sound and language-free. No such mechanism exists in `verify/criteria/confine*.rs`; Seatbelt support is unverified; tracing adds run time.
- **O2.2 The host-job ceiling.** "Executing stages plus one" can start many suite runs on one machine, and nothing measured bounds it (program decision G3). Options: a fixed default with a `config.toml` key; available cores divided by a per-job estimate; no ceiling.

**Ground first.**

1. What did plan 1 merge?
   - Look: `host_verify/submit_recorded.rs`, `submit_quiet.rs`, `wait.rs`, `wait_report/`, and the gate-autorun section of `PLAN-tail-and-shape.md`.
   - Decides: how per-check records replace the job-level record, and which plan-1 contracts this plan rewrites.
2. Does anything but vouching read `passed_tests`, `cached_passed_tests` or `VouchSlot`?
   - Look: `verify/criteria/{result,cache,cache_contract,probe}.rs`, `verify/contracts/completion.rs::judge_cached`; `rg -n 'passed_tests|vouch|RunOrigin::Kept|criteria_kept' loom/src web/src`.
   - Decides: the exact deletion list of D2.1.
3. What holds a build lock?
   - Look: where a confined Cargo command's target directory resolves (`stage_cache/environment`, `os_confine/scratch.rs`), whether sessions and host jobs share it, and what bun, go, pytest, vitest and Gradle lock.
   - Decides: D2.5's key. Without an answer the key is the project root, and commands with no root share one group.
4. Can a native unit run `loom test`?
   - Look: `native_worker/boundary/**` and `relay/emit*`, for the inbox path and the `LOOM_*` variables a codex or agy unit sees.
   - Decides: whether the relay is direct or goes through the supervisor.
5. How many plan criteria can be recorded at all?
   - Look: count, over the acceptance commands in `doc/plans/*.md`, those `verify/criteria/cache.rs::is_cacheable` refuses (`$`, `mktemp`, `git`, an ignored path).
   - Decides: whether D2.1 also records uncacheable criteria, keyed by command and input digest.
6. What replaces the review park rule, now that `verify/review/churn.rs::MAX_COUNTED_REVIEW_ROUNDS` counts only unscoped rounds?
   - Look: its callers `orchestrator/core/loop_recovery/no_progress.rs`, `monitor/review_churn_watch.rs`, `monitor/completion_blockers.rs`.
   - Decides: a round count that scoped rounds cannot evade.
7. What did the earlier plans move?
   - Look: `wc -l` and `loom map --outline` on every file of the code map; `rg -n 'DEFAULT_SLOTS|counts_for_gate|hash_git_state|VERIFY_PROGRAMS|KeptPasses' loom/src`.
   - Decides: the territories, the near-cap list and the extractions that come first.

**Code map** (read at e15c51f46; plan 1 changes the host-job and relay rows; paths under `loom/src/` unless noted).

| Area | Files | Key symbols | Tests that pin it |
| --- | --- | --- | --- |
| Kept ledger | `host_verify/{kept,child_kept,store/kept,child_complete}.rs` | `KeptPasses`, `kept_indices`, `must_run`, `record_check_passes`, `run_keeping`, `is_test_runner` | `kept/tests.rs`, `tests_kept*.rs`, `kept_*contract_tests.rs`, `child_kept_tests.rs`, `loom/tests/kept_ledger_contracts.rs` |
| Vouching | `verify/impact_tests/reach/vouch.rs`, `verify/completion/{mod,complete_verification_v2}.rs`, `testrun/mod.rs`, `testrun/adapters/cargo_test/{closed,evidence}.rs` | `VouchSlot`, `ImpactOutcome::vouched`, `selection_closed` | `vouch_tests.rs`, `vouch_slot_tests.rs`, `closed_tests.rs`, `loom/tests/impact_vouch_contracts.rs` |
| Pass cache | `verify/criteria/{cache,cache_fingerprint,cache_manifest,cache_git_state,cache_contract,runner_digests}.rs` | `capture_with_budget`, `lookup_pass`, `store_pass`, `ExecutionIdentity` | `verify/criteria/tests/cache_*`, `loom/tests/gate_dedup_contracts.rs` |
| Criteria loop | `verify/criteria/{runner,confine}.rs`, `testrun/recognize` | `run_acceptance_with_config`, `run_with_cache`, `located_invocations` | `verify/criteria/tests/*`, `loom/tests/criteria_authoring_contracts.rs` |
| Host jobs | `host_verify/{mod,submit,pending,runner,store/slots,child}.rs`, `orchestrator/core/{host_jobs,inbox_drain/check}.rs` | `JobKind`, `Submission`, `HostJobRunner::start_queued`, `DEFAULT_SLOTS` | `host_verify/tests_submit*`, `tests_runner*`, `loom/tests/host_verification_contracts.rs` |
| Relay and CLI | `relay/kind.rs`, `cli/types.rs`, `commands/verify_relay.rs` | `RequestKind::all`, `Commands::Check` | `relay/kind_hook_parity_tests.rs`, `relay/tests_matrix.rs` |
| Test guard | `hooks/guard/verify/**`, `hooks/guard/registry/interest.rs`, `fs/permissions/{codex_hooks.rs,hooks/config.rs}` | `VERIFY_PROGRAMS`, `subagent_verify::check` | `matchers/tests.rs`, `subagent_verify/tests.rs` |
| Review gate | `verify/review/{gate,store,store_scope,fingerprint,churn,prose,frozen_cover,base_move}.rs`, `commands/hook/review_{start,harvest}.rs`, `commands/stage/review_status.rs` | `ReviewRound`, `covers_review`, `counts_for_gate`, `ReviewChurn` | `gate_tests.rs`, `gate_scoped_contract_tests.rs`, `gate_freshness_tests.rs`, `review_harvest_*_tests.rs` |
| Statistics | `plan_stats/{gates,record}.rs`, `web/src/api/schema-gates.ts` (repo root) | `GateStats` | `web/src/components/plan-overview/gate-time.contract.test.tsx` |

At or within 30 lines of the 400-line cap (production files the plan touches):

- 400: `verify/criteria/confine.rs`, `host_verify/child_kept.rs` (deleted by D2.1)
- 394: `host_verify/wait.rs`
- 392: `host_verify/wait_report.rs`, `verify/completion/mod.rs`
- 389: `cli/types_stage.rs`
- 383: `commands/hook/review_harvest.rs`
- 380: `verify/review/store.rs`
- 374: `host_verify/child.rs`
- 372: `host_verify/runner.rs`, `commands/verify_timing.rs`

**Proposed shape.** Depth three (skeleton, four stages side by side, doctrine) and width four, then integration-verify and knowledge-distill.

- `verification-skeleton` pins and merges: the per-check record type with its lookup and store signatures in `verify/criteria`; the input-set type O2.1 chooses; the `JobKind` and `RequestKind` variants for `loom test` with the clap entry and the inbox-drain match arm; the per-file coverage function in `verify/review` (proposed: `fn due_files(rounds: &[ReviewRound], current: &ChangeFingerprint) -> Vec<String>`); the build-lock key type. It also deletes `RunOrigin::Kept` and its match arms, which every other stage reads.
- `scoped-reuse`: `verify/criteria/cache*`, `runner_digests.rs`, `host_verify/{kept*,child_kept*,store/kept,child_complete,submit_recorded}*`, `verify/impact_tests/reach/vouch*`, the `VouchSlot` code in `verify/completion`, `testrun/adapters/cargo_test/{closed,evidence}*`, `plan_stats/` and the web statistics files; `plan/schema` only under O2.1 (a).
- `worker-tests`: `commands/test.rs` (new), `relay/`, `orchestrator/core/inbox_drain/test.rs` (new), `host_verify/{submit,pending,store/slots}*` and a new child module for the test job, `hooks/guard/verify/**`, `hooks/guard/registry/interest.rs`, the two hook registrations.
- `gate-concurrency`: `verify/criteria/runner.rs` with a new group module, and `host_verify/runner.rs`.
- `review-coverage`: `verify/review/**`, `commands/hook/review_*`, `commands/stage/review_status.rs`.
- `doctrine` owns every text surface as plan 1's rule 2 defines them: the preamble's "Run the tests for the code YOU wrote" block, the kept-pass and review-round sentences, and the plan-writer's criteria guidance for O2.1.

Lanes: deletions with their tests and the web field, `haiku` or `codex terra`; CLI, relay and drain wiring, `codex terra`; the fingerprint change, `sonnet (why: a wrong key returns a stale result for changed code)`; the per-check record and input set, `opus (why: one invariant spans the cache, the job record and the gate)`; runner groups and slots, `sonnet (why: concurrent criteria share a tree and a cache directory)`; review coverage, `sonnet (why: the rule decides what unreviewed code can merge)`; doctrine, `haiku` with sentinels.

**Traps.**

- Read `architecture/kept-pass-reuse.md`, `architecture/verification-v2-gates.md` (impact tests, host jobs, review gate), `architecture/execution-containment.md`, `architecture/stage-build-cache.md`, `mistakes/gate-pass-reuse-delivery.md`, `mistakes/completion-runtime.md`, `mistakes/test-sweep-and-fixture-discipline.md`, `mistakes/review-final-wave.md`, `mistakes/review-integration-verification.md` and `concerns/gate-pass-reuse-followups.md`. Knowledge-distill rewrites `kept-pass-reuse.md` to the new truth with `replace-section`.
- A reused failure of a flaky test must be rerunnable alone, and the report must say the result was recorded.
- A result that depends on the checkout path (`mistakes/test-sweep-and-fixture-discipline.md`, "A Daemon Test Fixture Overran the macOS Socket Path Limit") moves between worktrees once D2.2 is in. Integration-verify on the merged tree stays the backstop.
- The fingerprint once keyed on git bookkeeping and reran every criterion after a commit (`mistakes/completion-runtime.md`, "The Acceptance Cache Keyed on Git Metadata"). Pin: a dirty tree, then the same bytes committed in another worktree path, serves every criterion.
- Cargo criteria on one target directory serialise on its lock whatever the runner does (`mistakes/completion-runtime.md`, "Four Concurrent Agents in One Rust Crate"). Six workers calling `loom test` are six host jobs on that lock. Compare the wait with the in-session run (`design-verification.md` section 4).
- A per-file round can miss a defect on a seam between files (fact 7); D2.3 keeps one unscoped round.
- The review fingerprint and the pass cache treat modes and symlinks differently (`kept::change_set_files` refuses a non-regular file; `cache_manifest` makes a symlink uncacheable). Use one file-hash source for D2.1 and D2.3.
- `criteria_kept` is read by the web UI: `schema-gates.ts`, `plan-stats-snapshot.json`, `sample-record.ts` and `gate-time.contract.test.tsx` change together.

**Acceptance.** Structural, on any installation:

- `rg -n 'KeptPasses|RunOrigin::Kept|criteria_kept|VouchSlot|selection_closed|VERIFY_PROGRAMS|hash_git_state|DEFAULT_SLOTS' loom/src web/src` prints nothing.
- `git diff --shortstat <plan base> HEAD -- loom/src loom-hooks web/src` shows more deletions than insertions.
- A contract runs a check, edits a file outside criterion A's input set and checks again: A is answered from its record, and every criterion reading the file runs. A second contract does the same from a new session id.
- A contract records a failure, asks again on the same inputs and gets the failure output with nothing run; `--criterion <n> --rerun` runs it.
- A unit test computes the cache key of one tree in two worktree paths on two branches and gets one key.
- A contract records an unscoped round, edits one file and records a round scoped to it: no file is due and the review gate passes. With no edit, nothing is due.
- A contract runs `loom test -- <failing command>` in a stage fixture and gets the output and exit code the gate job records for a criterion with that command.
- A runner unit test shows two criteria with different lock keys overlapping in time, and two with one key never overlapping.
- `cargo test --manifest-path loom/Cargo.toml --test maintainability` passes: no production file over 400 lines.

**Not in this plan.** Failure attribution labels, the assertion-level freeze and contracts outside the run (plan 3). A full-suite job on the integration branch after each merge, which D2.2 makes possible (unassigned; raise it when plan 3 is written). Running checks as units finish, and review dispatched per unit (plan 4). Pinning the runner's umask (open). Turning recorded mistakes into checks (plan 5).

### 3. Compiled plans

**What this plan changes.** The plan becomes data that code checks before a stage runs.

- Each standard stage carries typed units in YAML: id, owned paths, brief, what the unit waits for, lane facts. The prose worker table goes.
- `loom plan verify` resolves every path and symbol the plan and its briefs name, and fails a plan whose changed symbols appear in a file no unit owns.
- A plan declares regenerated paths with their command. Stages do not own them; a merge that conflicts only on them regenerates them.
- A plan with one implementation stage has no integration-verify stage.
- The operator's decision (below) either moves the skeleton and the contract tests to plan time and deletes the contract phase, or keeps the skeleton in the run and starts the contract writer beside the implementer.

It leaves alone: who launches workers and picks their lane at run time (plan 4); check-result reuse and per-file review (plan 2); the gate's timing and the dispute waits (plan 1); the stage as the unit of worktree, gate and merge.

**Depends on.** Each merged and installed before authoring, because `loom plan verify` on this plan's text runs the installed binary.

- `PLAN-agy-support`: the lane vocabulary includes `agy helium` and `Implementer::Agy` exists.
- Plan 1 (`PLAN-tail-and-shape.md`): its `plan-shape` stage prints depth, width and each edge's shared files, and enforces `(why: ...)` on worker rows. This plan replaces those rows with units and reuses that printer. Its `dispute-fast-path` stage provides the assertion-edit fast slot the yes branch reuses for pinned contract files. Its `gate-autorun` stage starts integration-verify's full check at session start, which D3.6 moves to the sole stage.
- Plan 2 (verification core): a single-stage plan's one full suite relies on per-check result reuse.

**Problem and evidence.**

1. Plan defects are mostly checkable facts. Of about 665 classified planning-log entries, about 150 are wrong claims about code, 120 unowned callers, tests or literals, 110 gates that cannot fail and 70 promises with no proof (`doc/evidence/execution-rebuild/omissions-log-classes.md`, section C). Fixes to them moved ownership about 45 times and never merged a stage (section B).
2. The worker table is prose. `check_worker_table_ownership` and `worker_claims` (`loom/src/plan/schema/structural_checks/worker_table.rs`) parse it only for warnings; 91 of 301 stages carry none (`doc/evidence/execution-rebuild/measure-plan-shape.md`).
3. `loom plan verify` checks paths only for criteria and brief inputs: `warn_repo_paths` (`plan/schema/validation/preflight_commands.rs`) checks criterion tool configs and prefixes; `extract_brief_paths` (`structural_checks.rs`) feeds plan-input discovery (`plan/inputs.rs::collect_inputs`). No symbol is resolved.
4. The source graph cannot carry an ownership gate: `loom map --impact` on a real file returned nothing, 322,048 of 523,923 edges were unresolved and 43% of bytes had symbol coverage (`doc/evidence/execution-rebuild/design-planning.md`, verdict A); typed receivers, Kotlin and Swift are outside it (`concerns/source-graph-known-gaps.md`).
5. Shared generated and registry files force order. Of 37 edges in six plans, 8 are forced only by a registry, ledger, generated or documentation path (`doc/evidence/execution-rebuild/measure-counterfactual-schedules.md`, Aggregate). The hottest overlap paths are `loom/maintainability-baseline.txt` (22 edges), `cli/dispatch.rs`, `web/src/plan/api/schema.ts` (7 each) and `web/dist/**` (5) (`measure-plan-shape.md`). `check_overlapping_files_without_dependency` compares literal glob prefixes and knows no generated path.
6. Only the knowledge index is regenerated at merge: `merge_tree_resolving_index` (`git/merge/index_conflict.rs`), called from `merge_stage` (`git/merge/mod.rs`) and `resolver_spawn.rs`. It runs in process over blobs, with no checkout and no command.
7. Every standard stage must reach an integration-verify stage: `check_verify` (`plan/schema/validation/v2_lints/bookends.rs`) is an error in version 2. 39 of 110 plans have one implementation stage (`measure-plan-shape.md`); integration-verify runs a median 99 minutes over six runs (index, "Evidence and its limits").
8. The contract session runs before the implementer, is `opus`/`high` by default and freezes on build failures: `RED_OUTCOMES` (`verify/contracts/mod.rs`) accepts `build_failed`, and 16 of 19 agy-boundary contracts froze that way (`doc/evidence/execution-rebuild/contracts-freeze-diagnosis.md`, sections 1-2). Its contract phase took 32 minutes; every recorded faulty contract was wrong outside its assertions (`design-contracts-repair.md`, section 1).
9. A wave of workers that changed signatures whose callers others owned is a recorded mistake (`mistakes/plan-authoring.md`, "A parallel wave changed signatures whose callers other workers owned"); about 25 same-wave compile-order entries exist (`omissions-log-classes.md`, section A).

**Settled decisions.**

- **D3.1 Units are YAML.** Each standard stage lists `units`. A standard stage has at least one unit; a stage with one unit runs as one session.
  - Reason: code can read and check a field (fact 2), and plan 4 launches from it.
  - Deletes: the worker table, `worker_table.rs` (261 lines) and `worker_table_tests.rs` (234), and plan 1's Tier-cell parsing, which becomes a field check.

```yaml
units:
  - id: w2-store                        # ^[a-z0-9][a-z0-9-]*$, unique in the plan
    owns: [src/store/load.rs, src/store/load_tests.rs]   # globs, relative to working_dir
    creates: [StoreLoad]                # symbols the unit adds; resolve against its owns
    changes: [load_store]               # existing symbols whose signature or meaning changes
    brief: doc/plans/briefs/<slug>/w2-store.md
    after: [w1-types]                   # unit ids in this stage; cross-stage order stays dependencies
    lane: haiku                         # haiku | codex terra | codex luna | agy helium | sonnet | codex sol | opus
    facts:
      settled: true                     # the brief fixes files, signatures, check command
      risk: none                        # none | cross-module | concurrency | security | open-design
    why: ""                             # required, non-empty, when lane is above the floor
```

- **D3.2 Lane facts bind the lane.** A floor lane needs nothing. A lane above the floor needs `why` and either `settled: false` or a risk other than `none`; otherwise verify warns, so `--strict` fails. Reason: plans default to sonnet and opus despite guidance (index, evidence table); the facts are what plan 4's ladder will read. The rule about which floor lane to prefer stays open (program decision G1).
- **D3.3 Claims resolve.** Verify fails a plan when:
  - a path named in the plan or a brief neither exists at the base nor matches a unit's `owns`;
  - a `changes` symbol has no whole-word hit at the base;
  - a `creates` symbol already exists outside the unit's `owns`.

  Reason: fact 1, its largest class. Paths reuse `extract_brief_paths`; a unit's `brief` must exist and be a plan input (`plan/inputs.rs`).
- **D3.4 Consumers are owned, checked lexically.** For each `changes` symbol, every tracked file holding its last name segment as a whole word is owned by some unit or listed in the stage's `waive: [{path, reason}]`.
  - Reason: lexical, never the graph (fact 4). It over-matches but misses fewer consumers, in any language; tests and other packages count.
  - Deletes: the doctrine's foundation-worker and seams-worker rules, whose only job was this check.
- **D3.5 Regenerated paths.** Shape of the plan-level entry:

  ```yaml
  loom:
    regenerated:
      - paths: [web/dist/**]        # globs from the repository root; no stage lists them in files: or owns:
        command: bun run build      # idempotent; writes only inside paths
        working_dir: web
  ```

  - Stages do not own these paths. The overlap check and plan 1's shape block ignore them, so they force no edge.
  - A merge whose conflicts all fall under regenerated paths runs each matching command in a checkout of the merged tree, under the stage's confinement and timeout, checks that only declared paths changed, and merges with no resolver. Any failure returns the original conflict and the resolver starts as today.
  - Precedent for the decision point: `merge_tree_resolving_index`. It is no precedent for running a command (fact 6): the checkout, confinement and lock order are new. The knowledge index stays the in-process case.
  - Deletes: per-stage rebuild-and-commit criteria for generated output, and the edges they force (fact 5).
- **D3.6 One implementation stage, no integration-verify.**
  - `check_verify` accepts a plan whose single standard stage lists a full-suite acceptance command (the rule `v2_lints/contracts.rs` applies to integration-verify today) and carries the plan's `code_review.dimensions`.
  - `validation_suite.rs` stops warning on that stage's full-suite command.
  - Deletes one stage session and its review rounds per such plan. Knowledge-distill stays.
- **D3.7 No compatibility.** A version 2 plan without `units` fails verify; no reader for worker tables, no alias.

**Decision the operator must make: skeleton and contracts at plan time.**

*Yes: the skeleton and contracts are written at plan time.*

- The plan names `skeleton: {branch: <name>, commit: <sha>}`. The commit holds every new or changed signature with a stub body, every registration line, every caller edit needed to build, and every contract test.
- `loom plan verify --dry-run` builds that commit in its `.loom/dry-run/` checkout (`commands/plan/verify/dry_run.rs`, `BaseCheckout`) with the project's own build and runner. Each contract must fail on an assertion or a stub marker, never on a build failure or an environment marker (`verify/environment.rs`). Plain `verify` stays side-effect free.
- Contracts become plan-level `contracts` entries naming file and test id. The plan writer's agent-team rule (commit `6228f0f98`, `SKILL.md` "Briefs as files") moves to plan time.
- Plan changes: no skeleton stage in the run; the yes-only stages in "Proposed shape"; the doctrine stage rewrites `references/v2-contracts.md` as plan-time work.
- Deleted: the contract session, the freeze and its host job, frozen copies, generations and hashes, freeze refusals, contract trials and contract disputes, the contract signal and its writer budget. At `cda059095` the candidate files hold 11,417 production lines in 53 files (`host_verify/freeze*.rs`, `verify/contracts/{freeze,store*,drift,changes,choices*,refusal*,trial*,frozen_*,record_view,format_gate}.rs`, `orchestrator/adjudication/{apply,verdict,prompt}/*contract*` and `*freeze*`, `core/{contract_budget,event_handler/contract_phase,event_handler/freeze_refusal,inbox_drain/freeze}.rs`, `signals/contract*`, `stage_service/contracts*`, `commands/stage/contracts*`, `commands/hook/idle_stop_writer.rs`); an upper bound, since `dispute_admission.rs` and `format_gate.rs` keep parts. The skeleton stage of the run disappears, so depth drops by one.

What test integrity covers, read from the code: `base_test_files` (`verify/integrity/count.rs`) lists every base-tree file a language profile's globs match, at `git merge-base HEAD <target>`, so a contract file committed before the stage branches is covered. It raises `TI-edit` for a lost or changed assertion statement and `TI-decl`/`TI-assert` when a language's totals fall (`edits.rs`, `count.rs`), only for stages `review::gate::covers` admits. What the freeze guarantees today that integrity does not, and that the yes branch must keep by other means:

1. Setup bytes: `drift.rs` fails completion on any change to a frozen file or harness file. Integrity ignores a setup edit that keeps every assertion, a skip attribute that keeps the declaration (`#[ignore]`, pytest skip markers), an early return, and helper or fixture files no profile glob matches.
2. The contract runs by id and must pass: `completion.rs` fails on `NotSelected`. Without it, an unhooked `mod` line silences a contract and no count changes, and the impact gate treats a test that fails at base and at HEAD with no higher count as pre-existing, a note (`verify/impact_tests` base comparison, `verification-v2-gates.md`). Contracts are red at the skeleton base, so that rule would pass an unimplemented stage.
3. The scaffold chain check (`collection_problems`) that the frozen file is the one compiled under its test name.

So the yes branch:

- keeps the per-contract run in `completion.rs`, keyed by plan-level id, where `NotSelected` fails;
- adds one integrity event, `TI-pin-<path>`: any change to a contract or declared harness path against its base blob, judged as an assertion-edit dispute on plan 1's fast slot;
- accepts that fixture faults still appear only against real code (index, "Directions rejected"); the pin dispute is their repair path.

*No: the skeleton and contracts stay in the run.*

- The skeleton stays the first implementation stage (plan 1 doctrine).
- The contract writer starts with the stage, beside the implementers, in the same worktree. A commit guard refuses implementer writes to contract and harness paths until the freeze.
- The skeleton merged first, so contracts compile at the base: `build_failed` leaves `RED_OUTCOMES`, and the freeze proves red against the stage base through `BaseCheckout` instead of the writer's tree. That costs one cold build per stage, run beside the implementers.
- Deleted: the serial handover (`ContractPhaseFinished` before the Stage session, `core/event_handler/contract_phase.rs`) and the build-failure red. The freeze, its hashes and contract disputes stay.
- Plan changes: one `contract-beside` stage instead of the three yes-only stages; plans loom runs later keep the skeleton stage, so their depth does not drop.

**Ground first.**

1. Where do stages branch from, and how would a skeleton branch reach them? Read `git/worktree/base.rs::resolve_base_branch`, `git/branch/operations.rs::resolve_target_branch` and the target guard (`commands/target`). Decides, for yes: fast-forward the target to the skeleton at run start (contracts red on the target until stages land) or run against the skeleton branch and merge it at the end.
2. Does the merge have a checkout to run a regeneration command in? Read `merge_handler/resolver_spawn.rs` and `landing.rs` for whether the stage worktree still exists at landing. Decides whether D3.5 reuses the stage worktree or needs a temporary checkout and its cold build.
3. How are symbols found in briefs? Sample ten briefs under `doc/plans/briefs/` for backticked `Type::name` and `name()` forms. Decides whether D3.3 extracts brief symbols or checks only `creates` and `changes`.
4. How noisy is the D3.4 scan? Run `rg -w -l <name>` for the changed symbols of two merged plans. Decides a minimum-specificity rule (qualified names, a per-symbol file cap) before waivers flood.
5. After plan 1 merges, map again: the shape printer (anchor `depth` in `plan_check/`), the floor-lane spelling function D2 added, what is left of `worker_table.rs` after D3. After plan 2: whether one full-suite run is reused across a single stage's gate runs. After the agy plan: the lane names in `Implementers`.
6. Does any other surface read the worker table? `rg -n "Worker table|worker table" skills loom/src loom-hooks`. Decides the doctrine stage's sentinel list.
7. For yes: the skip markers each language profile misses, from `testrun/languages.rs`. Decides whether `TI-pin` alone suffices or the profiles gain skip patterns.

**Code map** (read at `cda059095`, the merge of `e15c51f46` with the agy worker lane).

| Area | Files | Key symbols | Tests that pin it |
| --- | --- | --- | --- |
| Plan schema | `plan/schema/{types,types_v2}.rs`, `validation/v2_fields.rs` | `StageDefinition`, `ContractSpec`, `LoomConfig`, `PlanIdentity` | `types_v2_tests.rs`, `tests/v2_tests.rs`, `tests/validation_tests.rs` |
| Worker table, overlap | `plan/schema/structural_checks.rs`, `structural_checks/worker_table.rs` | `check_worker_table_ownership`, `check_overlapping_files_without_dependency`, `extract_brief_paths` | `worker_table_tests.rs`, `brief_paths_tests.rs` |
| Verify command | `commands/plan/verify.rs`, `verify/dry_run*.rs`, `plan_check/{checks,report}.rs` | `verify_text`, `soft_checks`, `dag_levels`, `run_dry_run` | `commands/plan/verify/tests.rs`, `dry_run_tests.rs`, `loom/tests/integration/plan_verify.rs` |
| Bookends, suite | `validation/v2_lints/{bookends,contracts}.rs`, `validation_suite.rs` | `check_verify`, `check_distill` | `tests/v2_lint_bookend_tests.rs`, `tests/validation_suite_tests.rs` |
| Merge | `git/merge/{mod,index_conflict,tree}.rs`, `merge_handler/{resolver_spawn,landing}.rs` | `merge_stage`, `merge_tree_resolving_index` | `index_conflict_contract_tests.rs`, `index_conflict/tests.rs`, `landing_contract_tests.rs` |
| Contracts | `verify/contracts/**`, `host_verify/freeze*.rs`, `core/event_handler/contract_phase.rs`, `signals/contract*` | `RED_OUTCOMES`, `judge_run`, `completion::run`, `FreezeRecord`, `frozen_drift` | `freeze_red_contract_tests.rs`, `completion_tests.rs`, `signals/contract_tests.rs` |
| Integrity | `verify/integrity/{mod,count,edits,gate}.rs` | `scan_changes`, `base_test_files`, `shortfall` | `integrity/tests.rs`, `tests_statements.rs`, `lost_contract_tests.rs` |

Within 30 lines of the 400-line cap: `host_verify/freeze.rs` 398, `adjudication/verdict_freeze_refusal.rs` 399, `adjudication/prompt/freeze_refusal_evidence.rs` 393, `stage_service/contracts.rs` 398, `signals/contract.rs` 385, `verify/contracts/{store,completion,choices_validate,freeze}.rs` 385, 383, 377, 371, `adjudication/prompt/contract.rs` 372, `collection/rust/{chain,targets}.rs` 388, 374, `merge_handler/resolver_spawn.rs` 393, `orchestrator/merge_lifecycle.rs` 385, `verify/completion/mod.rs` 392, `commands/verify_timing.rs` 372. `skills/loom-plan-writer/SKILL.md` is 395 lines (prose, under the doctrine pins).

**Proposed shape.**

- **Skeleton stage `units-skeleton`.** Pins `UnitSpec`, `UnitFacts`, `RiskClass`, `StageDefinition.units`, `StageDefinition.waive`, `RegeneratedPath` and `LoomConfig.regenerated` (copied onto `Stage` through `PlanIdentity`, as `ratchet_files` is); one shared `is_regenerated(path, &[RegeneratedPath])`; the `VerifyReport` buckets for unresolved claims and unowned consumers; module lines for `plan/schema/units.rs`, `plan_check/claims.rs`, `plan_check/consumers.rs`, `git/merge/regenerated.rs`, and for yes `plan_check/skeleton.rs` and `verify/integrity/pin.rs`; the merge call site switched to a resolver that tries the index, then regenerated paths, with a stub body for the second.
- **Side by side, each depending on the skeleton alone:**
  - `plan-claims`: `plan_check/**`, `structural_checks*`, deletion of `worker_table.rs`; D3.1 to D3.4.
  - `regenerated-merge`: `git/merge/**`, `merge_handler/resolver_spawn.rs`; D3.5.
  - `single-stage`: `v2_lints/{bookends,contracts}.rs`, `validation_suite.rs`, `verify/completion/complete_verification_v2.rs`; D3.6.
  - Yes only: `contracts-out` (deletion of the contract phase; `completion.rs` keyed on plan-level ids; split by directory past about six units), `contract-pin` (`verify/integrity/**`), `skeleton-verify` (`commands/plan/verify/dry_run*`).
  - No only: `contract-beside` (`core/event_handler/contract_phase.rs`, `verify/contracts/{mod,freeze}.rs`, `host_verify/freeze.rs`).
- **Doctrine stage**, after all of them, owns every text surface (plan 1 rule 2): the plan-writer skill rewritten around units, regenerated paths, single-stage plans and the chosen contract branch (`SKILL.md` sections 3-6, `references/{plan-template,v2-contracts,bookend-stages,stage-sizing,parallelization}.md`), the orchestration skill's worker-table reading, `CLAUDE.md.template`, the stage signal's rendering of units, and the pin tests and byte ceilings.
- **Depth and width.** Depth 3. Width 3 (no) or 6 (yes). `loom run -p` at the width.
- **Lanes.**
  - Schema types, registrations, deletions with listed files, pin-test ceilings, sentinel rewrites: `haiku` or `codex terra`.
  - The lexical scan and claim resolution: `codex terra`, the brief fixing the matching rule.
  - Regeneration at merge: `opus` (why: runs plan-supplied commands under the merge lock; confinement and lock order).
  - `TI-pin`: `sonnet` (why: it replaces the guard against bent tests).
  - Callers orphaned by the contract-phase deletion: `sonnet` (why: consumers span the daemon core).

**Traps.**

- Read `architecture/contract-phase.md`, `contract-collection.md`, `merge-flow.md`, `verification-v2-gates.md` (impact base comparison), `plan-lifecycle-and-fields.md` ("Plan Version 2", "`--dry-run`"), `concerns/worktree-build-cold-start.md` (no build-directory copies, no worktree pool), `conventions/plan-yaml-and-hooks.md` (ledger), `mistakes/{plan-authoring,briefs-and-bug-reports,contract-autonomy-delivery,tests-that-cannot-fail}.md`.
- `plan verify` has no side effects and no builds; the skeleton build belongs to `--dry-run` and its checkout only.
- Adding a field to `Stage` grows the ledgered `Stage::default` literal; pay it with a flattened sub-struct (`plan-lifecycle-and-fields.md`).
- `v2_fields.rs` requires a contract on every standard stage; both branches change that rule's subject.
- A merge that runs a command can hang or write outside its paths: bound it with the stage's timeout and verify only declared paths changed before landing.
- A plan-time contract compiled against stubs still proves nothing about fixtures: the stub panics first (index, "Directions rejected").
- A test name filter is a runner-specific OR of substrings (`briefs-and-bug-reports.md`, "Cargo test name filters are OR-ed substrings").
- The doctrine pins quote worker-table text across surfaces (`map-disputes-review-merge-plan.md`, Area 7).

**Acceptance**, structural on any installation.

1. A fixture plan whose brief names a missing path or a missing `changes` symbol fails `loom plan verify --strict <fixture>`. Check: run it on a fixture under `loom/tests/fixtures/plans/` and read the exit status.
2. A fixture plan changing a symbol whose name appears in an unowned, unwaived file fails `loom plan verify`; owning or waiving that file passes it.
3. `rg -n "fn worker_claims|check_worker_table_ownership" loom/src` returns nothing.
4. Two fixture stages sharing only a regenerated path print no forcing file in the shape block and raise no overlap warning.
5. A merge test in `git/merge` merges a conflict confined to a regenerated path with no resolver session, and returns the conflict when the command fails.
6. A fixture plan with one standard stage and no integration-verify stage passes `loom plan verify --strict`; `loom plan verify` prints depth 1 for it.
7. Yes: `rg -n "FreezeRecord|dispute-contract|RED_OUTCOMES" loom/src skills` returns nothing; `loom stage --help` lists no `contracts`; an edit to a contract file's setup raises `TI-pin`. No: `RED_OUTCOMES` lacks `build_failed` and the Stage session starts with the contract session.
8. `git diff --shortstat <plan base>..HEAD -- loom/src skills` shows more lines deleted than added, in both branches.
9. `loom plan verify --strict` passes on this plan's own text after it merges, with every worker given as a unit.

**Not in this plan.**

- Daemon-launched units, adaptive admission and the lane ladder: plan 4.
- Per-check result reuse and per-file review: plan 2.
- Starting a dependent before its dependency merges: rejected for now (index, "Directions rejected").
- A worktree per unit: rejected (index).
- Recorded mistakes turned into checks: plan 5.
- A rule for choosing between `codex terra` and `codex luna`: program decision G1.

### 4. Native units and admission

**What this plan changes.** The daemon becomes the scheduler of every worker. It holds one unit queue per stage
built from the plan's typed units (plan 3), decides when each unit starts, on which lane and tier, and how many
units each provider runs at once, and records when each unit starts and ends. Codex and agy units keep the
launch path they have today: the daemon admits them and `native_worker` supervises them. Claude units stay
subagents of the stage session: the session spawns exactly the units the daemon queues, the spawn guard refuses
any other spawn, and the subagent lifecycle hooks are the daemon's record of starts and ends. Admission becomes
per provider and adapts to throttle signals under the quota windows. A unit that fails its acceptance moves up
one tier in code. Review is queued per unit when its checks pass. The plan leaves alone: the stage as the unit
of worktree, gate and merge; the native boundary, proxy and record store; the session launcher; how the quota
pollers poll; plan 3's unit schema; plan 2's result reuse.

**Depends on.** Merged and installed, in this order:

- `PLAN-agy-support`: the agy lane (`native_worker::acp`, `supervisor::driver::Driver::Agy`) and agy quota
  (stage `agy-quota`, still to run at e15c51f46), so admission covers three providers.
- Plan 1 (tail and shape): the gate starts when a stage's last worker returns, through the worker-out predicate
  it moves to `host_verify/submit_quiet.rs` over `starts.jsonl`, `lifecycle.jsonl` and
  `native_worker::index::stage_disposition`. This plan feeds that predicate; it does not rebuild it. The tick that calls it (`orchestrator/core/gate_autorun.rs::autorun_stage`) runs for a stage whose named session is active, and `tree_writers` reads that session's subagent ledgers and the native-unit records: units a daemon launches without a stage session must reach the predicate through those records.
- Plan 2 (verification core): `loom test` relays a worker's test command to the host-job runner, results are
  reused per input, and review is tracked per file at a content hash. Per-unit checks and per-unit review stand
  on these.
- Plan 3 (compiled plans): typed units with id, owned paths, brief, `after` and lane facts (decisions settled,
  risk class). Without them the daemon has nothing to schedule.

**Problem and evidence.**

1. The daemon cannot admit, pace or reroute Claude work. A Claude worker exists only when the stage's model
   session spawns one; the spawn guard checks only type, model and effort against the agent definition
   (`loom-hooks/spawn-guard.sh`, sections 2 to 4b), and no code caps or orders Claude subagents
   (doc/evidence/execution-rebuild/measure-stage-overhead-and-limits.md, section 1).
2. Admission is three fixed numbers: `max_parallel_sessions: 4` checked in `Orchestrator::start_ready_stages`
   (`orchestrator/core/stage_executor.rs`), `ids::MAX_ACTIVE_PER_STAGE = 6` refused in
   `admission::check_capacity`, and `host_verify/runner.rs::DEFAULT_SLOTS = 2` (same file, section 1).
3. Quota changes one sentence in a prompt. `signals/format/budget.rs::under_pressure` (75% and more than 1,800 s
   to reset) selects `CLAUDE_ROUTING`, `CODEX_ROUTING` or `BOTH_ROUTING`; nothing in `orchestrator`,
   `native_worker` or `agent_state` reads quota (doc/evidence/execution-rebuild/measure-throttling.md, section
   1).
4. Throttle signals are dropped. Codex `error` notifications with `will_retry` are parsed
   (`protocol::wire::Notification::Error`) and fall through `Machine::on_notification` in `machine/turns.rs`; a
   failed turn ends the unit with free text. agy prompt errors end the unit as `session/prompt failed:
   <message>` (`acp/answers.rs::on_prompt_err`). `orchestrator/retry.rs::FAILURE_RULES` has no throttle class.
   Claude API-error rows (`isApiErrorMessage`) are parsed only for plan sessions
   (`plan_session/transcript/records.rs`) (measure-throttling.md, sections 2 and 5).
5. No throttle has been observed to calibrate against: in 30 days no 429 and no usage-limit event, six 529
   responses, up to 23 agents in one minute without an error, and no error events in Codex rollouts
   (measure-throttling.md, section 3).
6. Staffing follows habit: in 20 stages Claude implementers were 54 sonnet, 6 opus, 4 haiku; Codex units 37 sol,
   10 terra, 0 luna; peak concurrent implementers median 4.5
   (doc/evidence/execution-rebuild/measure-stage-time.md).
7. The binding limit is one provider's weekly quota while another is idle: Claude 49% used, Codex 0% on the day
   measured (measure-throttling.md, section 1).
8. Workers of one stage share one worktree and one build output. Four concurrent agents in one Rust crate spent
   60 to 85% of their time in cargo (`mistakes/completion-runtime.md`); parallel fix workers collided through
   target directories and formatting (`mistakes/dispute-guards-delivery.md`). A worktree per worker is ruled out
   (`concerns/worktree-build-cold-start.md`, "Constraints set by the operator").

**How Claude units start: two options, evaluated against the code.**

| | Option 1: a session per Claude unit, through the session launcher | Option 2: the stage session spawns what the daemon queues |
| --- | --- | --- |
| Needs | A new `SessionType` (five kinds, `models/session/types.rs`); several tracked sessions per stage, while `active_sessions` is a `HashMap<String, Session>` keyed by stage id (`orchestrator/core/orchestrator.rs`), `session_adoption.rs::tracked_incumbent_cleared` defers any spawn beside a live incumbent and `escalate_adoption_conflict` blocks a stage with two live agents; relay-matrix rows per kind (`relay/matrix.rs`); a unit-scoped signal; a completion relay, because interactive Claude never exits by itself (`mistakes/subagent-orchestration.md`, "Interactive Claude cannot be captured") | A daemon-written queue file per stage that the spawn guard reads; a guard check that the spawn names a queued unit with the queued type, model and effort, claimed by rename as `_spawn_policy.sh::_loom_handoff_claim` already does; a unit id in the `starts.jsonl` row; a way to tell a waiting session that units were queued (Ground first 2) |
| Costs | One `claude` process and one tmux server per unit (`architecture/terminal-backends.md`, "One tmux Server Per Session"); memory per process not measured here; a signal per unit (one sample: about 18,400 tokens) plus boot (doc/evidence/execution-rebuild/measure-subagent-context.md, section 5); every unit classified as a main agent by every guard, since the wrapper exports `LOOM_MAIN_AGENT_PID=$$` per session (`terminal/launch/wrapper.rs::build_wrapper_script`), so `loom-control-complete` would let any unit complete the stage; `max_parallel_sessions` would count units | No new process: a Task subagent runs in the main agent's process (`architecture/hook-system.md`, "Subagent Isolation"); about 28,000 tokens of boot per spawn, as today; each handback enters the stage session's context; the daemon can refuse or ask, never start, so a session that stops spawning stalls the queue; `SubagentStop` delivery is intermittent (`mistakes/subagent-liveness-and-watch.md`); a same-type wave whose guards all run before the first start gets no worker briefs (`hook-system.md`, "Brief Handoff") |
| Lets the plan delete | The stage agent's orchestration doctrine, the brief handoff, watch leases for Claude work | The wave and staffing doctrine (the daemon decides), the Model Budget routing sentences, the fixed per-stage native cap |

**Recommendation.** Option 2 for Claude units, with Codex and agy units launched by the daemon as today; option
1 is not built. Option 1 breaks the one-session-per-stage invariant that adoption, liveness, identity and the
relay matrix rest on, adds a process and a tmux server per worker, and adds more mechanism than it removes.
Option 2 adds one file, one guard check and one ledger field, keeps the stage session as the host of Claude
units, and makes the daemon the only author of the decisions the session took from prose. Its gap is the host's
cooperation: a session that stops spawning stalls its Claude units, which the existing hung-session handling
(`orchestrator/monitor/`, `event_handler/recover_hung.rs`) covers. Revisit option 1 if the stage session's
context from handbacks becomes the limit on width.

**Settled decisions.**

- **D4.1 One unit queue per stage, owned by the daemon.** The daemon writes
  `<work_dir>/units/<stage-id>/queue.json`, readable and not writable from the worktree as all of `.loom/work`
  is, from the plan's typed units: unit id, lane, tier, model, effort, brief path, state (`waiting`, `admitted`,
  `started`, `ended`). A unit is admitted when everything in its `after` ended with success and its provider has
  room (D4.5). Codex and agy units are started by the daemon through `native_worker::admission` and
  `runner_chain::advance_queues`; their `--after` chains become the queue's waits. Deletes:
  `MAX_ACTIVE_PER_STAGE` as a fixed cap, the wave planning doctrine, the "up to 6 workers at once" text in
  `signals/format/codex_native.rs`.
- **D4.2 The Claude unit contract.** The stage session spawns a queued Claude unit with the queued agent type,
  `model` and `effort`, and the unit id in the description. `spawn-guard.sh`, through a new sourced file, denies
  with exit 2 and names the admitted units when a spawn names no admitted unit or differs in type, model or
  effort; it never rewrites a call (auto mode refuses a rewritten Agent call;
  `hooks_spawn_guard_gate.rs::spawn_guard_source_never_rewrites_a_call`). The claim is a rename, so two spawns
  never take one unit. `subagent-start.sh` writes the unit id into its `starts.jsonl` row; the end is the
  `SubagentStop` lifecycle row or the handback, reconciled by the existing classifier
  (`commands/subagents/classify.rs`). Outside a daemon-run stage the guard behaves as today.
- **D4.3 Throttle signals, per provider,** from what loom reads already:

| Provider | Signal | Read today | Change |
| --- | --- | --- | --- |
| Claude | quota windows from the poller (`quota/claude.rs`); seven-day only on this installation | `budget.rs` prompt text | caps admission (D4.5) |
| Claude | `isApiErrorMessage` rows with `error` (`server_error` for a 529) in a started unit's transcript | plan sessions only (`records.rs`) | read by the daemon on its tick; `authentication_failed` and network rows are not throttles |
| Codex | `error` notification with `will_retry`; `turn/completed` status `failed` | parsed, then dropped (`machine/turns.rs`) | the reducer emits a throttle action |
| agy | `session/prompt` error answer; `agy usage --json` buckets | unit fails with free text (`acp/answers.rs`); quota from stage `agy-quota` | classified once the rate-limit marker is known (Ground first 6) |

  Claude's internal retries leave no transcript row, so a Claude throttle shows only when its retries are
  exhausted or the quota moves (measure-throttling.md, section 2). Whether any hook payload carries an API error
  is not verified.

- **D4.4 Throttle failure class.** `FAILURE_RULES` gains a throttle class, so a unit that ended because of a
  throttle is queued again on the same tier instead of escalated.
- **D4.5 Admission.** Per provider, a limit `c` starts at the operator's value (decision 1), rises by one when a
  unit of that provider settles with no throttle signal since it started while units of that provider wait, and
  halves (floor 1) on a throttle signal, at most once per daemon tick. A provider whose fresh window is under
  pressure (`budget.rs::under_pressure`) does not grow, and its eligible units go to another provider first
  (D4.6). A stale or missing reading (`quota::STALE_AFTER_SECS`) neither raises nor lowers `c`. The count is
  Claude units started and not ended plus native units neither `Terminal` nor `Queued`. Deletes:
  `CLAUDE_ROUTING`, `CODEX_ROUTING`, `BOTH_ROUTING` and the routing branch of `format_model_budget_section`.
- **D4.6 Lane rule.** From the unit's facts the daemon takes the lowest tier allowed: floor (`haiku`, `codex
  terra`, `codex luna`, `agy helium`), middle (`sonnet`, `codex sol`, `agy neon`), top (`opus`, `agy carbon`;
  the Codex top rung is decision 3). Among providers the stage licenses (`implementers`) whose lane is available
  (`codex::codex_lane`, `agy::agy_lane`) and that have room under D4.5, it takes the one with the lowest used
  percent on its fresh windows; a tie goes to fewer running units. List order means nothing (agy plan, Decision
  9). Cost is the tier; no price across providers is modelled.
- **D4.7 Escalation rule.** A unit whose acceptance fails (its checks through `loom test`, or a blocking review
  finding on its files) is queued again one tier up, with its report and the failing output added to its brief.
  Codex and agy write first implementations only (agy plan, Decision 7), so an attempt that continues partial
  work goes to Claude unless decision 4 says otherwise. A failure at the top tier is an exception (D4.9). The
  ladder is a table in code with a test per rung.
- **D4.8 Review per unit.** When a unit's checks pass, the daemon queues a `loom-code-reviewer` unit over the
  unit's files; the round reaches plan 2's per-file store through the existing harvest
  (`commands/hook/review_harvest.rs`). The final unscoped round stays plan 2's rule.
- **D4.9 Exceptions.** The daemon queues a lead (`loom-lead-engineer` or `loom-senior-software-engineer`) only
  for a unit that failed at the top tier, a unit whose facts mark an open design question, or a conflict between
  units. Every other choice the orchestration doctrine leaves to the stage session goes.

**Decisions the operator must make before the plan is written.**

1. Starting concurrency per provider. Options: 4 (today's stage count), 6 (today's native cap), or the observed
   clean peak (about 20 Claude subagents, 23 Codex rollouts in one minute). It sets the configured start value
   and the first fixtures; nothing else changes.
2. Machine budget: whether `loom run -p` stays the bound on stage sessions, which host Claude units, and how
   host-job slots follow plan 2's rule. A higher `-p` means more hosts and more concurrent builds; a fixed `-p`
   means width comes only from units inside a stage.
3. The Codex top rung (doctrine reserves `gpt-6.3-astra` for explicit requests) and what `gpt-6-luna` is for
   beside `gpt-6.1-terra` (program decision G1). It fills the ladder table.
4. Whether a native lane may take an escalated attempt that continues partial work, which the
   first-implementation rule forbids today. Yes keeps second attempts on the cheaper provider; no sends every
   second attempt to Claude.
5. Confirm option 2 over option 1 for Claude units.

**Ground first.**

1. What does the tree look like after agy-support and plans 1 to 3 merge? Map `loom/src/native_worker` (provider
   dispatch in `supervisor/driver.rs` and `supervisor/session.rs::driver_for`, `admission*.rs`,
   `runner_chain.rs`) and `orchestrator/core` (`stage_executor.rs`, `native_workers.rs`, plan 1's gate-autorun
   module) with `loom map --outline` and `rg`. Decides the skeleton's file list.
2. How does a waiting stage session learn that units were queued? Read the owned wait
   (`commands/subagents/wait/engine.rs`; `orchestrator-loop.md`, "Owned Subagent Waits") and the PostToolUse
   `additionalContext` path (`post-tool-use.sh`). No daemon-to-session push was found by `rg`. Decides whether
   the watch returns on a queue change or the guard's denial carries the queue.
3. Do the hooks built for an interactive stage session hold for daemon-queued units? Check the `LOOM_STAGE_ID`,
   `LOOM_SESSION_ID` and `LOOM_MAIN_AGENT_PID` gating (`_common.sh`, `hooks/guard/identity.rs`), the brief
   handoff for same-type waves, `subagent-stop.sh` and the reviewer harvest, and `spawns.jsonl` and
   `starts.jsonl` (`_lifecycle.sh`). Decides D4.2's ledger field and whether units of one type need distinct
   descriptions.
4. How does a unit in the shared worktree get build and test results without fighting other units for the build
   lock? Read plan 2's `loom test` relay, the host-job runner (`host_verify/runner.rs`),
   `architecture/stage-build-cache.md` and the two mistakes in Problem 8. Decides whether units run checks only
   through the relay and how many check jobs one stage runs at once.
5. Which rows mark a Claude throttle in a subagent transcript, and does any hook event loom registers carry an
   API error (`fs/permissions/hooks/config.rs`, `hooks/config.rs`)? Not verified here. Decides D4.3's Claude
   reader.
6. What does agy return on a rate limit? Not measured (the agy plan's measured table has no such row). Decides
   D4.3's agy marker; with no answer, agy throttles count only through its quota.

**Code map** (read at e15c51f46; † marks rows the running agy plan changes).

| Area | Files | Key symbols | Tests that pin it |
| --- | --- | --- | --- |
| Native admission † | `native_worker/{admission,admission_chain,admission_control,ids}.rs` | `check_capacity`, `MAX_ACTIVE_PER_STAGE` | `admission_tests.rs`, `provider_contract_tests.rs` |
| Native queue and supervisor † | `native_worker/{runner,runner_chain}.rs`, `supervisor/{mod,driver,session}.rs` | `NativeRunner::tick`, `advance_queues`, `Driver` | `runner_chain_tests.rs`, `chain_contract_tests.rs`, `supervisor/agy_contract_tests.rs` |
| Codex reducer | `native_worker/machine/turns.rs`, `protocol/wire.rs` | `on_notification`, `Notification::Error` | `machine/tests_turns.rs`, `protocol/wire_tests.rs` |
| agy reducer † | `native_worker/acp/{answers,wire,mod}.rs` | `on_prompt_err`, `stop_reason` | `acp/tests.rs`, `acp/tests_steer.rs` |
| Quota † | `loom/src/quota/{mod,model,poller,claude,codex}.rs` | `read_snapshot`, `STALE_AFTER_SECS` | `poller_tests.rs`, `freshness_contract_tests.rs` |
| Model Budget † | `orchestrator/signals/format/budget.rs` | `under_pressure`, `*_ROUTING` | `budget_tests.rs` |
| Scheduler † | `orchestrator/core/{stage_executor,orchestrator,native_workers,session_adoption}.rs` | `start_ready_stages`, `max_parallel_sessions` | `stage_executor_tests.rs`, `spawn_publication_tests.rs` |
| Failure classes | `orchestrator/retry.rs` | `FAILURE_RULES` | tests in `retry.rs` |
| Spawn guard | `loom-hooks/{spawn-guard.sh,_spawn_policy.sh}` | `_loom_handoff_claim`, `tier_rank` | `loom-hooks/tests/spawn-guard-*.sh`, `hooks_spawn_guard_gate.rs` |
| Lifecycle ledgers | `loom-hooks/{subagent-start.sh,subagent-stop.sh,_lifecycle.sh}` | `starts.jsonl`, `agent_resumed` | hook tests under `loom-hooks/tests/` |
| Worker records † | `commands/subagents/**` | `classify`, `wait::engine` | `classify_tests.rs`, `wait/native_contract_tests.rs` |
| Claude error rows | `plan_session/transcript/records.rs` | `isApiErrorMessage` parse | tests beside it |
| Signal native text † | `orchestrator/signals/format/codex_native.rs` | Codex and agy implementer sections | `sections_contract_tests.rs` |
| Doctrine † | `skills/loom-orchestration/SKILL.md`, `CLAUDE.md.template`, `skills/loom-plan-writer/**` | wave, watch and staffing text | `signals/tests_size.rs`, `delegation_doctrine_contract_tests.rs` |

Production files within 30 lines of the 400-line cap: `native_worker/store.rs` (396),
`native_worker/runner_recover.rs` (396), `orchestrator/core/event_handler/recover_hung.rs` (396),
`orchestrator/core/inbox_drain/apply.rs` (395), `orchestrator/signals/format/helpers.rs` (394),
`native_worker/model.rs` (385), `orchestrator/terminal/launch/wrapper.rs` (373), `host_verify/runner.rs` (372),
`orchestrator/core/loop_recovery/park.rs` (371), `native_worker/supervisor/mod.rs` (370). The size test
(`loom/tests/maintainability.rs`) shows no shell pattern, but `_spawn_policy.sh` is at 399 lines: new guard
logic goes in a new sourced file.

**Proposed shape.**

1. `units-skeleton`, alone: pins the `UnitQueue` type and its file schema, `Lane` and `Tier` with the ladder
   table, `ThrottleSignal`, `ProviderAdmission`, the unit-id field of the starts ledger, the module and
   registration lines, and every signature the stages below call. No behaviour beyond types, serialization and
   the ladder table.
2. Four stages side by side, disjoint:
   - `admission`: D4.5, the quota reads, the routing deletions in `budget.rs`, the fixed cap's removal. Owns the
     new admission module, `budget.rs`, `native_worker/admission*.rs`, `native_worker/ids.rs`.
   - `throttle-signals`: D4.3 and D4.4. Owns `native_worker/machine/**`, `native_worker/protocol/**`,
     `native_worker/acp/**`, `orchestrator/retry.rs`, a new Claude transcript reader beside `records.rs`.
   - `claude-units`: D4.2 and the wake-up path of Ground first 2. Owns `loom-hooks/**` and
     `commands/subagents/**`.
   - `dispatch`: the daemon tick that fills the queue from plan 3's units and applies D4.1, D4.6, D4.7, D4.8 and
     D4.9, and feeds plan 1's worker-out predicate. Owns `orchestrator/core/**` and
     `native_worker/runner_chain.rs`.
3. `doctrine`: owns all doctrine text. The stage session's instructions become "spawn what the queue names, as
   named". It deletes the wave, staffing, Codex sizing and routing text a daemon-run stage no longer reads from
   `skills/loom-orchestration/SKILL.md`, `CLAUDE.md.template`, `codex_native.rs` and the plan-writer skill, and
   lists for plan 5 the code this plan orphans.

Depth three, width four, then integration-verify and knowledge-distill. Lanes: skeleton `sonnet` (why: it names
the types every stage builds on); `admission` `opus` (why: a feedback loop under concurrency);
`throttle-signals` `codex sol` for the reducer arms and `haiku` for the `FAILURE_RULES` rows; `claude-units`
`sonnet` (why: concurrent claims in shell under auto mode); `dispatch` `opus` (why: scheduler state across
daemon restarts); doctrine deletions `haiku` with every sentence named, rewrites `sonnet`.

**Traps.** Read `architecture/codex-concurrency.md`, `orchestrator-loop.md`, `hook-system.md` ("Subagent
Isolation", "Spawn Guard", "Brief Handoff"), `patterns/subagent-hierarchy.md`,
`patterns/stage-daemon-channels.md`, `mistakes/subagent-liveness-and-watch.md`,
`mistakes/session-identity-env.md`, `mistakes/sessions-and-liveness.md`, `concerns/claude-quota-poller.md`,
`concerns/worktree-build-cold-start.md`. Hazards:

- `SubagentStop` can be missing or doubled; a unit's end is reconciled from the handback and the transcript,
  never from the stop row alone.
- The guard may deny and warn, never rewrite; a denial that does not name what to spawn instead makes the
  session loop.
- `LOOM_STAGE_ID` leaks into plain shells; the guard's daemon-run check stays behind the live-ancestor gate
  (`GATE_PASSED`).
- An expired Claude token reads as HTTP 401 at the poller, and login expiry as `authentication_failed` rows;
  neither is a throttle.
- No throttle was ever observed on this installation; every admission test is synthetic, and the first real
  throttle is an operator check after the run.
- A Codex `error` with `will_retry: true` is followed by Codex's own retry; halving on it is intended, failing
  the unit is not.
- Units building in one worktree contend for one build directory (Problem 8); a unit running its own unscoped
  test loop defeats admission.
- Plan 1's worker-out predicate reads `starts.jsonl`; a unit queued but not yet spawned must keep the gate from
  starting.

**Acceptance.** Structural, on any installation:

- No fixed per-stage native cap: `rg -n "MAX_ACTIVE_PER_STAGE" loom/src` prints nothing.
- No routing prose: `rg -n "CLAUDE_ROUTING|CODEX_ROUTING|BOTH_ROUTING" loom/src` prints nothing.
- Dropped signals are classified: a reducer test feeds a Codex `error` notification and an agy prompt error and
  asserts a throttle action.
- A throttle lowers that provider's limit within one tick and leaves the others unchanged: an admission test
  with a fake clock and three providers.
- Twelve independent units are admitted at once when the limits allow, and a spawn the queue does not name is
  denied: a dispatch test on a twelve-unit fixture and a hook test under `loom-hooks/tests/`.
- A unit that fails acceptance is queued one tier up with its evidence, and a top-tier failure queues an
  exception: one dispatch test per rung.
- The plan deletes more than it adds outside tests: `git diff --shortstat <base>..HEAD -- loom/src loom-hooks
  skills CLAUDE.md.template ':!*tests*'` shows more deletions than insertions.

**Not in this plan.**

- Claude Code headless mode and the Agent SDK as a worker backend: rejected by the operator on 2026-12-20.
  doc/evidence/execution-rebuild/facts-headless-claude.md is kept as the record of that direction.
- Sessions per Claude unit through the session launcher (option 1), unless the revisit condition above is met.
- A worktree per worker or a worktree pool.
- The unit schema and plan-time checks (plan 3); result reuse, `loom test` and per-file review tracking (plan
  2).
- Deleting watch leases, unused guard arms and the remaining orchestration code (plan 5).
- Per-model quota, live requests or tokens per minute, and provider response headers: loom reads none of them.

### 5. Cleanup

**What this plan changes.** Plans 1 to 4 add a daemon that runs the tail, a result cache, compiled plans and daemon-decided spawning. Each leaves behind text and mechanism written for a model that scheduled, waited and routed by itself. This plan deletes them, and it gives a worker a doctrine sized for a worker. It also turns the recorded mistakes that have a mechanical rule into checks the gate runs. It adds no execution behaviour. It leaves alone the hooks that guard credentials, worktree paths, plan locations and commits, the spawn guard (the admission check) and the subagent lifecycle hooks (the record), the knowledge system, the review gate and the plan-writer's grounding protocols.

**Depends on.** Plans 1, 2, 3 and 4 merged and installed (`loom init` run, the daemon restarted), because the deletion inventory is whatever those plans actually orphaned. A plan written earlier would delete text a later plan still reads or miss what it newly orphans. Plan 4 decides how much of Rules 6 and 7 a model orchestrator still needs. Write it after `PLAN-agy-support` and plans 1 to 4, never beside one.

**Problem and evidence** (sizes measured at HEAD `e15c51f46` with `wc -c`).

1. The user-level template reaches every subagent whole: `CLAUDE.md.template` is 21,044 B, about 5,260 tokens, in a worker whose agent body is 460 to 2,320 tokens (`doc/evidence/execution-rebuild/measure-subagent-context.md` section 1c; `doc/loom/knowledge/conventions/guidance-channels-and-plugin-scope.md`, "subagents do receive"). A Codex job loads `AGENTS.md.template`, 9,162 B (ceiling 12,288 in `loom/src/assets/mod.rs`).
2. The template is mostly orchestration and knowledge handling. Rules 4 to 7 hold 6,325 B (1,354 + 597 + 981 + 3,393), Rule 12 holds 3,415 B. The sections a worker acts on, summed as written, come to about 14,200 B, so one fifth (about 4,200 B) is a rewrite and a move, not a deletion. Whether it fits is unverified until the author drafts it.
3. The orchestration skill is 26,144 B (Rule 6 8,044, Rule 7 6,460, plan version 2 stages 7,568), capped at 26,373 in two tests. The plan-writer is 53,665 B and its ten references 157,339 B. `doc/evidence/execution-rebuild/design-planning.md`, `doc/evidence/execution-rebuild/design-independent.md`, `doc/evidence/execution-rebuild/design-verification.md`, `doc/evidence/execution-rebuild/design-contracts-repair.md` and `doc/evidence/execution-rebuild/design-execution-model.md` each list what their design deletes from them.
4. About 47 KB of doctrine tells a stage's main agent how to schedule the tail (`doc/plans/execution-rebuild/index.md`, "Why loom is slow", item 2). Plan 1 rewrites the gate and dispute sentences. Plans 2 to 4 make the check-timing, wave and routing text unread.
5. Hooks that exist to police a model orchestrator: `spawn-guard.sh` 13,830 B with `_spawn_policy.sh` 18,553, `subagent-start.sh` 14,119, `subagent-stop.sh` 9,769, `teammate-idle.sh` 4,826, `stage-terminal-guard.sh` 3,377, `loom-relay-stop.sh` 3,518. The program keeps the spawn guard as admission and the lifecycle hooks as the record, so most stay. `loom/src/fs/permissions/drift.rs` reports a removed hook as `obsolete` drift.
6. The worker's hook-injected brief is capped at 10,000 B, 6,200 B of it retrieval (`doc/evidence/execution-rebuild/measure-subagent-context.md` 1b). Median plan brief: 7,401 B.
7. About 7% of 501 sampled review findings could have been caught by an existing tool; 83% of 35 briefs read were silent on the defect (`doc/evidence/execution-rebuild/measure-review-findings.md` sections e and g). Mechanical checks are hygiene, not a lever.
8. Most recurring plan defects are wrong claims about code (~150) and ownership gaps (~120); they belong to plan 3's verify, not here (`doc/evidence/execution-rebuild/omissions-log-classes.md` section C).

**Settled decisions.**

- **D5.1. The deletion inventory is derived, not recalled.** Each plan's merged diff and its own prose list what it orphaned; this plan deletes only what a search proves unread. Reason: plans 1 to 4 were written against a moving tree, and `mistakes/refactor-stragglers.md` records parallel deletions that missed files outside every assignment table. Deletes: nothing until the inventory exists.
- **D5.2. Orchestration doctrine leaves the shared template.** What a stage's main agent does (Rule 4 and 6 mechanics, the Rule 7 model table and routing prose) lives in `skills/loom-orchestration/SKILL.md` and the stage signal, loaded by a session that spawns. The template keeps the rules every session obeys. Reason: the template reaches workers whole. Deletes: Rule 7's table and routing text from the template; every skill sentence that tells a model to time checks, wait on a lease, run waves or pick a lane the daemon now decides.
- **D5.3. The worker core is one fifth of today's template.** At most 4,200 B, with the ceiling set to the measured size in `tests_size.rs` and `delegation_doctrine_contract_tests.rs`. It holds the hard stops a worker can break (no commit, no branch, native tools, no attribution, silent failure, size limits, memory notes), stated at top and bottom as the guidance-channels convention requires. Deletes: Rule 12 mechanics for a worker, Rule 19's table beyond a pointer, KNOWLEDGE-FIRST beyond the lookup commands.
- **D5.4. A hook whose trigger no longer occurs is deleted with its tests, its constant in `fs/permissions/constants.rs` and its settings entry.** Reason: it still costs a size ceiling, a registration site and a drift check. Deletes: only guards of behaviour plans 1 to 4 removed; the spawn guard and lifecycle hooks stay.
- **D5.5. A recorded mistake becomes a check only when a rule detects it from the tree alone,** in any language, with no false positive on a clean tree. The check runs where the gate already runs checks. No new rule-file format. Reason: 7% does not pay for a new mechanism. Deletes: the doctrine sentence that repeated the rule; the mistakes entry stays.
- **D5.6. Dead dispute kinds go with their consumers, no alias.** Which kinds die depends on plan 3's operator decision (contracts at plan time or not).

**Decisions the operator must make before the plan is written.**

1. Whether interactive sessions outside loom plans also load the one-fifth template, with delegation doctrine loaded on demand through the orchestration skill (recommended; Rule 6 already requires loading it before spawning). The alternative leaves workers at today's size, since subagents receive the user-level file whole.
2. Whether a mistake check may be project-declared (a list a project keeps beside its knowledge). Recommended no: ship only checks that hold in any project.

**Ground first** (before writing any stage; the result replaces the table below).

1. For each plan, open its file under `doc/plans/execution-rebuild/` and read the stage prose for "Left for the doctrine stage", "leaves", "orphan" and the doctrine briefs' lists of retired phrases. Plan 1's are in `doc/plans/briefs/tail-and-shape/common.md` (C3, "Left for the doctrine stage", E4, E5). Then read each plan's merge diff: `git log --stat --diff-filter=D` from the base the plan records.
2. Doctrine sentences naming a removed command: `loom/src/orchestrator/signals/tests_doctrine_commands.rs` resolves every `loom` command in templates, skills, hooks and commands against the real CLI; run `cargo test doctrine_commands` on the merged tree. It reads commands only, so use `rg -F` over `skills/`, `CLAUDE.md.template`, `AGENTS.md.template`, `agents/`, `loom-hooks/`, `loom/src/orchestrator/signals/` and `README.md` for removed flags, env names, file names and symbols.
3. Hooks whose trigger no longer occurs: list the embedded set in `loom/src/fs/permissions/constants.rs` and the events in `loom/src/hooks/config.rs`. For each hook, name what it matches (a tool name, an agent type, `LOOM_STAGE_ID`, a state file) and `rg` the producer of that thing. Dead means nothing produces it.
4. Record kinds nothing writes: `loom map --find-all` on each `DisputeKind` variant (`loom/src/models/dispute.rs`: Criterion, Findings, Contract, Integrity, ImpactTests, FreezeRefusal), each relay kind (`loom-hooks/_relay_kinds.sh`) and each journal under `.loom/work`; `loom map --impact` on the writer. No writer and no reader outside tests means delete.
5. Tests that pin deleted text: `rg` the removed sentences in `loom/src/orchestrator/signals/tests_*.rs`, `*_contract_tests.rs` and `loom-hooks/tests/`. `cargo test --no-run` on the merged tree lists the rest.
6. Which mistakes become checks: read the Prevention line of each topic under `doc/loom/knowledge/mistakes/`. Keep one only if (a) a command over the tree answers it (a grep for a retired name, a line count, a registry that must list a file), (b) it recurred at least twice, and (c) it holds in any language. The sample's mechanical classes are stale references and renamed wiring patterns (about 25 findings), the size ledger (7) and a platform-gated helper (1) (`doc/evidence/execution-rebuild/measure-review-findings.md` section e). Read how `loom check --static` and plan acceptance criteria run for a non-Rust project (`TestRunnerAdapter` and the language adapters under `loom/src/verify/`) and express each check through that path. Unverified: how a project without Rust configures its static gate.

**Inventory so far** (all expected, confirm after the merge).

| Becomes dead | Orphaned by | Where it lives | Check after merge |
| --- | --- | --- | --- |
| Remaining check-timing refusals in `verify_timing.rs` | 1, 2 | `loom/src/commands/verify_timing.rs` (372 lines) | the worker-out refusal stays; the rest |
| Doctrine on when to run `loom check`, exit 3, `--force` after rounds | 1, 2 | orchestration skill, template Rule 4, signal text | plan 1 rewrites; confirm none survives |
| `loom request status` as a dispute step | 1 | skill, template, hooks, signals | command stays; sentences go |
| Kept-pass ledger and its phases | 2 | `host_verify/{kept,child_kept}.rs`, `store/kept.rs`, four kept test files | plan 2 deletes code; sweep doctrine |
| Counted full-change review rounds; "one full check beside the final review" | 2 | `verify/review/`, Rule 4 text | confirm |
| Stage Necessity Test, "STAGES ARE EXPENSIVE", token-only merge rule | 1 | plan-writer `SKILL.md`, `references/stage-sizing.md` | plan 1 rewrites |
| Prose worker table parser; foundation-worker and `w0-seams` pattern | 3 | `plan/schema/structural_checks/worker_table.rs`, `references/parallelization.md` | confirm |
| Integration-verify for single-stage plans | 3 | `references/bookend-stages.md` | confirm |
| Freeze, frozen hashes, Contract and FreezeRefusal disputes, contract adjudicator | 3, only if contracts move to plan time | `verify/contracts/{freeze,trial}.rs`, `orchestrator/adjudication/` | depends on plan 3's decision |
| Waves, wait leases and routing prose a model followed | 4 | orchestration skill Rules 6 and 7, `signals/format/budget.rs` pressure sentence | doctrine only; code if plan 4 leaves it unread |
| Fixed caps text (`--max-parallel 4`, host-job slots) | 4 | signal text, README | plan 4 owns the code |
| `loom-logic-prober`, `loom-lead-engineer` agent bodies | 3, 4 | `agents/` | confirm no stage still spawns them |

**Proposed shape.** Depth 2, width up to 5. Nothing here needs shared signatures, so no skeleton stage.

- `inventory`: one sonnet worker (a search task) writes the confirmed table to `doc/plans/briefs/cleanup/inventory.md` from the ground-first searches. Every later stage reads it.
- After it, side by side: `delete-code` (workers split by territory: host_verify, adjudication, hooks, plan schema; each owns its files and the tests that pin them), `delete-doctrine` (one row per surface: template, skill, plan-writer references, agents, signal text; haiku or `codex terra`, mechanical once the inventory lists each sentence), `worker-doctrine` (one worker above the floor, why: wording under byte ceilings and pinned literals) and `checks` (one floor-lane row per check, each test its own contract).
- A single doctrine owner for every surface, as plan 1 does (rule 2 of `doc/plans/briefs/tail-and-shape/common.md`); code workers report sentences they falsify.
- One integration-verify.

**Traps.**

- Read `doc/loom/knowledge/mistakes/refactor-stragglers.md` ("Parallel Deletion Stages: Straggler Files Outside Assignment Tables", "Registering a New Global PreToolUse Hook Has a Fourth Site", "Stale References After Field Removal", "Source vs Installed") and `mistakes/doctrine-and-acceptance.md` ("After Landing a Doctrine, Grep for the Phrasing It RETIRES", "An Exception Must Live in Every Block That Gets COPIED"). After a deletion run `cargo test --no-run`, not only a build.
- Pinned literals: `tests_size.rs`, `delegation_doctrine_contract_tests.rs`, `tests_doctrine_blocks.rs`, `tests_doctrine_prefixes.rs` (KNOWLEDGE-FIRST is pinned byte for byte to `cache::KNOWLEDGE_CONSUMPTION_CONTRACT`), `tests_guidance_manifest.rs`, `allocation_contract_tests.rs` (Rule 7 must carry the lead's row), `tests_commit_timing.rs`. Moving Rule 7 breaks them by design. Raising or lowering a ceiling is an operator decision, so the plan states the new numbers.
- Literal blocks copied across surfaces (`patterns/doctrine-cross-surface.md`) change in every surface in one worker.
- Installed copies: hooks and templates are embedded in the binary and written to `~/.claude` and `~/.codex` by `loom init`. A deleted hook shows as `obsolete` drift until reinstalled and the daemon restarted (`mistakes/dev-install.md`). Edit repository copies only; no worker runs an install.
- The template also serves sessions outside loom plans (interactive work, the plan writer, Codex). Before deleting a rule, check whether a hook enforces it: `concerns/agent-rule-bending-hardening.md` records which rules are prose only. A hook that re-injects a rule at the point of violation is the guidance (`patterns/hooks-deliver-the-answer.md`); delete a hook only with the prose that repeats it.
- Files at the limit: `child_kept.rs` is 400 lines and goes whole.

**Acceptance** (structural, any installation).

- `wc -c` of the worker core is at most one fifth of 21,044 B; no surface a worker loads (agent bodies, `_subagent-preamble.txt`, `AGENTS.md.template`) grew.
- `cargo test doctrine_commands` passes, so no doctrine sentence names a command the CLI lacks. `rg -F` finds no retired phrase from the inventory in `skills/`, the templates, `agents/`, `loom-hooks/`, `loom/src/orchestrator/signals/` or `README.md`.
- Every hook file in `loom-hooks/` is named in `loom/src/fs/permissions/constants.rs`, and every registered hook names an event a producer in the tree emits.
- `loom map --find-all` finds a writer for each `DisputeKind` variant and relay kind that remains.
- Bytes of `skills/loom-orchestration/` and of `loom-hooks/*.sh` are smaller than at the start of the plan; the plan's overview records both numbers.
- Each added check fails on a fixture that reproduces its mistake and passes on a clean tree, in one non-Rust fixture as well as one Rust.
- `loom knowledge check` passes, and no knowledge page outside the mistakes files names a deleted file, command or hook.

**Not in this plan.** New execution behaviour, new hooks, new dispute kinds, a project rule-file format, removal of the spawn guard or the lifecycle hooks, changes to review dimensions, tooling for the 9% of findings that are weak tests or the 5% that are duplicate helpers, and any reader for old records.

## Expected effect

Estimates from this installation's recorded durations, for the six plans redrawn at worker level. The tail assumption dominates every figure.

| Shape | Wall-clock against today |
| --- | --- |
| Chains merged where stages share files | 1.3 to 2.2 times faster |
| Skeleton, then stages side by side (plan 1 doctrine) | 1.1 to 1.7 times faster with today's tail; more as the skeleton absorbs shared files |
| Units scheduled by what they wait for, one tail (plans 3 and 4) | 1.6 to 2.8 times faster; 3.6 to 6.8 on the deepest chain |
| The same with the tail of plans 1 and 2 | not measured; the tail is 45% of a stage and half of integration-verify |

## Operator decisions (2026-12-20)

Answers the operator gave after reading this file. Where a section above says otherwise, this section wins until that section is rewritten. Labels are those of the table under "Decisions for the operator".

| Subject | Decision |
| --- | --- |
| Where the full suite runs | Ideally only in integration-verify. A full run in every stage is waste when a stage touches a small part of a large codebase. |
| Plan 1's four pressure-test rulings | They stand: `--contract` is optional with `--replacement`; the 90-second quiet period and the uncharged daemon check; the target branch tip and the memory journal as keys of a recorded result; completing a stage retires the session it names. |
| G1, `codex luna` | Mechanical work: scaffolding, very small and easy unit tests, boilerplate, minor UI layout fixes. |
| Doctrine examples | The test-scoping examples written only for cargo are rewritten in terms that hold for any runner, in plan 1's doctrine stage. |
| This file and the evidence | Committed. |
| O2.1, a check's input set | Dropped. Plan 2 builds no input-set mechanism. |
| O2.2, the ceiling on check jobs | A fixed default that the user can change. Cores are only part of what bounds it. The value is not set yet. |
| Concurrent checks | Unit checks may run at the same time. Integration checks may not. |
| Plan-time skeleton and contracts | Open, under discussion. The operator's position: more work at plan time was tried and was worse, and the agent has more information at stage time. |
| Units: concurrency | 6 workers per provider per plan, changeable by the user in the TUI, the web UI and loom's configuration. What bounds the right level: throttling and rate limits, the weekly allowance, the machine. |
| G3, machine budget | Open. To be stated for any project: the first framing argued from loom's own build and was rejected. |
| Units: the Codex ladder | Escalation decides the tier. `gpt-6.3-astra` is reached when the lower GPT tiers fail, or on explicit request. |
| Units: escalated attempts on native lanes | A Codex or agy unit that fails escalates on its own provider's ladder. How this meets the recorded rule that fix work never goes to Codex is to be confirmed. |
| Units: Claude units | They stay subagents of the stage session. |
| Template: sessions outside loom plans | They load the reduced template too. |
| Template: project-declared mistake checks | None. |

Still open after these answers: the rule for what a gate runs again after a fix, and the plan that carries it; changes to plan 1; the two stages of plan 1 estimated above 90 minutes; a required reason for a dependency between implementation stages; failed-test names in the 17 runner adapters that lack them; an unowned consumer as error or warning; and G2, the statistics export.

## Decisions for the operator

Each plan's section states its decisions with their options. Ask them before that plan is written.

| Label | Decision | Where |
| --- | --- | --- |
| O2.1 | How loom knows which files a check reads: declared in the plan, inferred from the project root, or traced | plan 2 |
| O2.2 | The ceiling on host jobs running at once | plan 2 |
| Plan-time | Whether the skeleton and the contract tests are written at plan time; if yes, how stages reach the skeleton; whether an unowned consumer is an error or a warning | plan 3 |
| Units | Starting concurrency per provider; the machine budget; the Codex top rung; whether a native lane may continue an escalated attempt; confirmation that Claude units stay subagents of the stage session | plan 4 |
| Template | Whether sessions outside loom plans load the reduced template; whether a project may declare its own mistake checks | plan 5 |
| G1 | What `gpt-6-luna` is for beside `gpt-6.1-terra`. Plan 1 makes both floor lanes and states no rule for choosing between them. | program |
| G2 | Whether loom offers a content-free export of a run's statistics that a user may choose to send, so that evidence exists beyond one installation | program |
| G3 | The machine budget for wide plans: stage sessions, host jobs and build directories on one machine | program |

## Directions rejected, with the evidence

| Direction | Why not |
| --- | --- |
| A worktree per worker | A loom worktree builds 17 to 20 GB from cold; the operator's constraints rule out copied build trees and a worktree pool (`concerns/worktree-build-cold-start.md`). Stages stay the build shards; workers share a stage's tree behind the skeleton. |
| Starting a dependent on a reviewed, unmerged dependency | The base selection already handles one such dependency, but every fix round then re-merges into its dependents. The skeleton removes most edges first. Revisit if plans stay deeper than two. |
| A retained stub scaffold as the cure for faulty contracts | In the stage studied the writer did run its tests against stubs: every one panicked in the stub before any fixture was exercised. A setup fault shows only against real code. |
| Accepting a setup repair with no judge | Setup is the scenario. An edit that keeps every assertion can still empty it. |
| Recorded mistakes as checks, as a main lever | About 7% of sampled findings were catchable by a tool. |
| Critical-path minutes in `loom plan verify` | There is no duration model per unit. Depth and width are exact. |
| Pinning the gate's umask | Not the cause in the incident studied: the session sandbox's view of the root owner masked the failure. Open. |
| Claude Code headless mode or the Agent SDK as a worker backend | Rejected by the operator on 2026-12-20. loom already launches and polices its Claude sessions, and nothing in the requirement needs a new way to start Claude. `doc/evidence/execution-rebuild/facts-headless-claude.md` records what was looked up. |
| A session per Claude unit through the session launcher | The daemon keys live sessions by stage and treats two live agents on one stage as a fault; each unit would also cost a process and a terminal. Plan 4 gives the revisit condition. |
