# How loom should verify work: one runner, one live scoreboard, review tracked per file

- Question: How should loom run, cache and track verification so that checks are not repeated and failures surface together?
- Date: 2026-12-20
- Scope: one installation: its completed runs and 30 days of session transcripts. Most runs are loom building loom. No data from other installations exists.
- Tree: the repository between commits 9740b8c7a and 27253c181. File and line references drift, so read the code again before relying on one.
- Produced by: a read-only subagent (opus)
- Status: evidence, not instructions

Evidence labels: **[code]** read from code, **[kn]** read from knowledge, **[rec]** read from the running plan's `.loom/work` records or `~/.loom/stats/plans`, **[inf]** inferred.

## 0. What the records show

- **agy-boundary already had its failures at minute 5 of its first gate.** The first full check ran from 10:09 to 10:14. Criteria 3, 4, 13 and 14 failed: the `agy::`, `native_worker::boundary`, `agy_cli_contracts` and `integration … stand_in_signal_guard` tests [rec, `verification/agy-boundary/history.jsonl`]. The 10:38 check and the 10:57 completion failed the same four [rec]. Three review rounds followed (10:45, 10:50, 10:57), and rounds 3 and 4 had no findings [rec, `reviews/agy-boundary/round-*.json`]. The contract repair only began after 11:12. So about 60 minutes went by with the defect already reported. The problem was attribution and the repair route, not when the failure was found.
- **Failures surfaced one at a time.** Dispute 1 (integrity) at 10:55 replaced the session. Dispute 2 (contracts) came after a completion that took 6 minutes [rec, `disputes/agy-boundary/`, `stage-events.jsonl`].
- **The kept-pass ledger has never kept anything.** `criteria_kept` is 0 in all 25 standard stages with gate statistics, including 18 that ran after the kept-pass plan merged [rec]. It is also bound to the session id (`host_verify/kept.rs:37`) [code], so every dispute or handoff that replaces the session voids it. agy-boundary's completion kept nothing.
- **Gate machine time is small for standard stages and large for integration-verify.** Standard stages: median 3 gate runs, 3.8 min of total gate wall time. Integration-verify: median 6 runs, 57 min of gate wall time (about 14 min per run, maximum 87 min), against its 111-minute median duration [rec].
- **Criteria run one after another.** `verify/criteria/runner.rs:43` is a plain `for` loop [code]. agy-boundary's per-criterion durations add up to the wall time (301 s of 323 s) [rec].

## 1. Verdicts

**A. One execution environment: keep, but change the umask choice and add the freeze.**

These are the environments in use:

| Environment | Differences | Mistakes it caused |
|---|---|---|
| Session/worker Bash sandbox (Claude Code bwrap) | `TMPDIR` set to a per-uid directory in the system temp directory, dotfiles masked with `/dev/null`, git global config masked, own HOME, AF_UNIX denied, `allowed_domains` network, `LOOM_*` env, sccache withheld | sandbox-state-channels "Same Value Computed in Two Filesystem Views"; completion-runner-blocks "Agent Sandbox Fails Part of the Full Gate" (28 tests); test-sweep "`cargo test --test integration` Inside an Agent Session"; cargo-under-confinement "No Temp Directory That Satisfies Every Test" [kn] |
| Host-job confined (loom bwrap/Seatbelt) | `env_clear` plus allowlist (HOME forwarded, `process/environment.rs:48`), private tmpfs `/tmp`, `GIT_CONFIG_GLOBAL=/dev/null`, no network, stage build cache, host `CARGO_HOME` path, umask inherited from the daemon (no umask call in `verify/criteria`) | dispute-guards-delivery (umask 002, 21 tests; uid 65534 at `/`); macOS Cargo home rebuilt every dependency; stale build-script paths [kn+code] |
| Host-job `inherit` | Unconfined, no execution digest | — |
| Provision | Confined, with network | sandbox-tooling "Provision DNS" [kn] |
| Operator shell, CI | Shell umask (CI and macOS use 022) | host-job-test-guards convention [kn] |
| Daemon observer | Host view, git pinned | — |

- **For:** every row has its own mistakes. The umask cause was already recorded, with its prevention, before agy-boundary started [kn].
- **Against:** pinning umask 022 to match CI would hide real production defects. The proxy socket directory defect in codex-worker-briefing appeared only under 002 [kn].
- **Change:** the runner pins umask 002, the setting most likely to expose mode bugs [inf]. The contract freeze must also prove each contract green against the writer's stub inside the runner, as well as red at base. A red result alone does not tell a fixture fault from missing behaviour (agy, and stage-throughput "save_stage") [kn].

**B. Continuous gate: change the trigger and drop the per-file push.**

- **Keep:** one scoreboard keyed by content (the content-manifest pass cache already does this, `cache_fingerprint.rs` [kn]), and every failing check reported in one pass.
- **Reject running on every file change.** A half-edited tree does not compile in compiled languages, and focused Cargo checks already contend for one target lock (test-sweep "Parallel focused Cargo checks contend…") [kn].
- **Trigger instead on:** a unit ending (SubagentStop or a codex unit ending), a commit, or a worker's own test request.
- **What runs on a partial tree:**
  - Always: the static gates (wiring, unwired files, duplicate symbols, frozen hashes, test integrity) and the formatter on changed files.
  - Once a unit is finished: the unit's contracts and impact-selected tests.
  - Only once all units are in: clippy or type checks that need the whole tree [inf].

**C. Incremental review: keep it.**

- Scoped rounds already exist but never count toward the gate (`store_scope.rs`, `ReviewRound::counts_for_gate`) [kn].
- What forces a full-change round today: any code edit after the latest unscoped round, formatting included, unless it is comment, prose or an intact frozen file (`gate::covers_review`, `frozen_cover.rs`) [kn]. That rule is why agy-boundary ran rounds 3 and 4 with nothing to find.
- Reviewer time is the cheap part: 14 of 112 minutes in the 5.9-hour stage [given]. The cost is the late start (minute 193) and fixes routed in serial.

**D. Integration-verify reduced: keep it, with one fix.**

- **What integration-verify adds over the stages** [kn, review-integration-verification]: the full suite on the merged tree (most of its mistakes are integrated-test failures that scoped filters never selected, for example the `file_shape_contracts` lint allow), review of seams across stages, and spec conformance.
- **The fix:** the pass-cache key includes the HEAD text, which is the branch name [kn, execution-containment]. A post-merge run on the integration branch would therefore never be reused in the integration-verify worktree. The key needs to drop the branch name.
- Integration-verify is also excluded from kept passes, and `iv_review_refusal` blocks the full check until a review round is recorded [kn]. That is the serial tail: review, then a 14-minute suite, then a fix, then the suite again.

## 2. The design

**Delete:**

- The kept-pass ledger: `host_verify/kept.rs`, the phases in `child_kept.rs`, keeping in `run_after_acceptance`. It has kept nothing in practice.
- The check-timing refusals and the "one full check beside the final review" doctrine (`commands/verify_timing.rs`, `ORCHESTRATOR_GATE`, Rule 4 text).
- Counted full-change rounds.
- Contract disputes for fixture edits.
- Tests run inside the session sandbox.
- The integration-verify stage for single-stage plans.

**Add:**

1. **One runner** (`verify/criteria/confine_host.rs`, `host_verify/runner.rs`):
   - fixed umask 002, TMPDIR, HOME and network policy;
   - several concurrent jobs per stage, keyed by selection, instead of one current job and one pending slot (`submit.rs`);
   - criteria inside a job run in parallel, grouped by build-lock key such as the target dir (`runner.rs`).
   - Workers call `loom test <selector>`, which relays to this runner. The shell guard turns in-sandbox test runs into that call (`subagent-verify-guard`).
2. **A scoreboard** (`host_verify/history.rs` plus the pass cache):
   - the daemon runs the affected checks on each trigger in B and records each result by input digest;
   - `loom stage complete` becomes a lookup for the committed tree and runs only what is missing.
3. **Failure attribution in gate output:**
   - a failing test in a frozen file whose panic or failure location lies outside its assertion statements (the extractor in `verify/integrity/statements.rs` already exists) is labelled **fixture fault**;
   - everything else is labelled implementation.
4. **Assertion-level freeze** (`verify/contracts`, `host_verify/freeze.rs`):
   - frozen *assertions* stay protected by the existing TI-edit statement comparison;
   - the stage may edit fixture code when one runner job proves the contract still red at base (`--at-base` exists) and green now;
   - no adjudicator is involved.
5. **A review coverage map** (`verify/review/gate.rs`, `store_scope.rs`):
   - each file is recorded as reviewed at a content hash;
   - the gate needs every changed file covered at its current hash, plus one seam round over files touched by more than one unit and the interfaces they share;
   - an edit makes only the changed files due for re-review.
6. **Post-merge suite** (`orchestrator/core` merge flow): the full suite runs on the integration branch after each merge, with a branch-free cache key (`cache_git_state.rs`).
   - Integration-verify's review covers seams only.
   - Its gate is a lookup plus impact-selected reruns after fixes, and runs while the reviewers work.

**Reuse:** host jobs, the content-manifest cache, the impact gate, the TI statement scanner, scoped rounds, `--at-base`, `history.jsonl`.

## 3. Expected effect [all inf unless marked]

- **agy-boundary:** with attribution plus the assertion-level freeze, the fixture fix starts at 10:14 and is about 10 minutes of sonnet work. That saves roughly 60 minutes of tail, with no dispute and no session replacement. *Assumption:* the agent acts on a "fixture fault" label.
- **Gate wall time per run:** about halved where criteria do not share a lock (agy: 323 s total against a 160 s slowest criterion). *Assumption:* the macOS clippy run uses its own target dir, as it does.
- **Gate runs:** more of them (roughly 5 to 10 per stage), but off the critical path. Completion goes from 6 minutes to under 1 minute when the scoreboard is green.
- **Review:** the first review starts when the first unit ends (around minute 40 to 60 instead of 193 in the 5.9-hour stage). The tail shrinks from 112 minutes to about 30 to 40, leaving one seam round plus scoped re-reviews. agy-boundary's clean rounds 3 and 4 would have been reviews of changed files only.
- **Integration-verify:** gate time drops from 57 minutes to about 14 to 28, overlapped with review, so its duration drops from 111 to about 55 to 65 minutes. *Assumption:* fewer than half of integration-verify fix rounds touch code that only the full suite reaches.
- **Single-stage plans (39 of 109):** about 100 minutes saved each, for one extra suite run in the stage done alongside its review.

## 4. Risks, and what would prove the design wrong

- **Runner congestion.** Moving every worker test run to the runner could make it the bottleneck. *Disproof:* the median wait for `loom test` exceeds the median duration of the equivalent in-session run.
- **Attribution in other languages.** Failures in languages without a file:line location get mislabelled. *Disproof:* more than about 10% of "fixture fault" labels are overturned.
- **Neutered contracts.** A fixture edit could still neuter a contract that is red at base and green now, for example through a skip. *Disproof:* a later stage or integration-verify finds a defect that the original frozen contract would have caught.
- **Per-unit review missing seam defects.** *Disproof:* integration-verify findings per plan go up.
- **Pinned umask 002 against CI's 022.** Low risk, since fixtures robust to 002 generally pass under 022.

## 5. Smallest first step

Ship two changes on the next plan:

1. Pin the runner's umask, and make the freeze require green against the writer's stub inside the runner.
2. Add the assertion-level freeze, so fixture faults are repaired with a red-at-base re-proof instead of a dispute.

**Measure:** contract disputes per stage, minutes from the first gate failure to its fix, and minutes from completion request to merge. All three are visible in `disputes/` and `history.jsonl`.

## 6. What the candidates miss

- **Handling, not detection, cost the most.** The information was there at 10:14. A failure needs a route as well as a report: a fixture-fault label leads to a fixture repair that needs no adjudicator.
- **Disputes should not replace the session.** Today each dispute ends the session and voids state. Let the daemon judge while the session keeps working on other failures.
- **Delete the kept-pass ledger outright.** It is the largest dead mechanism here, at file-size caps, and it has kept zero criteria in every recorded standard stage.
- **The running plan is a chain of 8 stages** (`loom status`) [rec]. Each merge feeds a cold integration-verify, so D's post-merge suite pays off across the whole chain.

### Critical Files for Implementation

- loom/src/verify/criteria/runner.rs
- loom/src/host_verify/child_kept.rs (with loom/src/host_verify/kept.rs)
- loom/src/commands/verify_timing.rs
- loom/src/verify/review/gate.rs (with store_scope.rs)
- loom/src/host_verify/freeze.rs (with loom/src/verify/integrity/statements.rs)
