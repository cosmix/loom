# Design: repairing frozen contracts

- Question: How should loom change the contract phase so that a faulty frozen test is repaired without a dispute and a judge session?
- Date: 2026-12-20
- Scope: one installation: its completed runs and 30 days of session transcripts. Most runs are loom building loom. No data from other installations exists.
- Tree: the repository between commits 9740b8c7a and 27253c181. File and line references drift, so read the code again before relying on one.
- Produced by: a read-only subagent (opus)
- Status: evidence, not instructions

I recommend this design: freeze the assertions and test declarations, not the whole file. Setup faults go to a separate sonnet repair agent that the implementer cannot direct. Contracts run in the gate's environment from the first commit that compiles them, not at `loom stage complete`. The writer runs beside the implementer instead of before it. I made no changes; labels are [code], [knowledge] and [inferred].

## 1. Verdicts

**What the freeze guards against.** The v2 design table, row 7, reads "Fixes need review; tests bent to pass" (`doc/plans/archive/DONE-PLAN-verification-v2.md:50`) [code]. The guard has three parts: someone other than the implementer writes the tests, each test is shown red before the implementation exists, and the file cannot change (completion checks its sha256) [knowledge: contract-phase]. `agent-rule-bending-hardening.md` is about forged `LOOM_*` variables and sandbox gaps, not test bending, and reports no incident [knowledge]. Test integrity pins only test files that existed at the stage base, so it never covered a new contract file; only the sha256 does [code: `verify/integrity/mod.rs:1-7`].

**Every recorded faulty contract was wrong somewhere other than its assertions** [knowledge; inferred from every record I read]:

- static rules (lint, rg checks, size limits) and runner details the planner guessed: 12 disputes and 11 refused freezes in 31 days, plus 2 over size limits;
- wrong run directory: 3 web contracts, plus the sub-workspace case;
- fixture setup:
  - `save_stage` on an existing stage: 2;
  - missing checkout identity: 1;
  - umask: 5 failing tests in agy-boundary;
  - unbounded wait: 1;
- vitest name separator: 1;
- a stage base declaring a module file it did not hold: 1;
- the spawn guard in integration-verify: 1.

I found none where the behaviour a test asserted was wrong.

**A. Frozen assertions, free fixtures: change.**

- For: `statements.rs` already extracts assertion statements in a lexer-aware way, and `lost_statements` already compares a replacement with its frozen copy [code, knowledge]. All the recorded faults sit outside assertions.
- Against, two holes:
  1. Setup is the scenario. The most frequent defect in this repo is a test that builds its own input, so the test and the production path never meet (`tests-that-cannot-fail.md`, "The Common Root Cause") [knowledge]. An implementer allowed to edit setup can trivialise the input and leave every assertion intact.
  2. The assertion patterns have gaps. The Go pattern is `t.Error|Fatal|Fail` only (`testrun/languages.rs:33`) [code], so testify's `require.Equal` counts as setup. Assertions written as custom helpers in Rust are missed in the same way.
- So: freeze the assertions, but the implementer must not be the one who edits setup.

**B. Plan-time contracts: reject.** Loom moved test ids, runners and directories from the planner to the writer because the planner's guesses caused disputes ("Writer-Chosen Contract Details") [knowledge]. At plan time the symbols do not exist, so the only possible red is a build failure. That is the exact mode that kept 16 of the 19 agy-boundary bodies from ever running. B would also add cost to the serial planning step a person sits in.

**C. Two-key ownership: change.** Keep the rule that the implementer never edits tests. Drop the test owner that stays alive all stage: sessions kept waiting caused recorded deadlocks ("Keeping a Waiting Session Opened Three Wrong Retire and Resume Paths", "No Watchdog Covered Executing With Nobody Working") [knowledge]. Start a repair agent only when a fault is found.

**D. Retained scaffold: change, and weaker than proposed.**

- A stub that panics never reaches `trusted_directory`, which is real code inside the system under test. D would therefore not have caught the umask faults, and probably not the hang either [inferred].
- It would catch setup panics that happen before the call (`save_stage`) [inferred].
- It would fix the ~25 planning-omission cases where workers could not compile their scoped tests [inferred].
- Most important, it gives a target for showing that a repaired contract is still red (part 2, step 3).

**E. Recorded mistakes as executable guards: keep, inside the existing freeze gate.** `format_gate.rs` already runs `rg`/`grep` criteria at freeze and hands a failure back to the live writer, without a dispute [knowledge]. Two rules from records that already exist would have refused agy-boundary's files at freeze:

- `tempfile::tempdir(` outside `test_private_dirs`;
- an unbounded `.wait()` in a test.

The contract signal contains the target, a knowledge brief, stage context, the contracts, harness, scaffold, skills, any adjudicator feedback and the rules. It has no list of test-helper conventions [code: `signals/contract.rs:169-368`].

**Repair path today**:

1. The stage session writes scratch copies of the frozen files.
2. It runs a trial host job (`--replacement`).
3. It files `dispute-contract`.
4. An opus adjudicator judges.
5. The stage waits on `loom stage verdict`.
6. Loom re-freezes and re-queues the stage. A fresh stage session takes over.
7. The gate runs again and a review round follows.

Steps 3-7 use the dispute budgets (3 per kind, 6 per stage) and the review budget (4 counted rounds).

The judging itself is fast. In the only dispute recorded under `.loom/work` (an integrity dispute), the sonnet verdict took 23 s, and filing to a new stage session took 31 s (10:55:10 to 10:55:41) [code: `disputes/agy-boundary/1`, `stage-events.jsonl`]. The time goes to finding the fault late, to the fresh session, and to the trial and gate reruns. In a past stage, trial, 3 disputes, 3 fresh sessions and completion took 47 minutes ("One Stage Took 5.9 Hours") [knowledge]. In agy-boundary the contract phase alone took 32 minutes (08:21 to 08:53) [code: `stage-events.jsonl`].

## 2. Design: assertion-frozen contracts with a repair agent

**Delete:**

- the implementer's replacement trial, contract dispute and adjudicator for any edit that keeps every assertion statement and test declaration (`stage_service/dispute_admission.rs` trial receipt, `verify/contracts/trial.rs`, `orchestrator/adjudication/{verdict_contract,apply_contract_rulings,prompt/contract_replacement}.rs`). `dispute-contract` stays only for a change that touches an assertion;
- the serial wait before the implementer starts (`core/event_handler/contract_phase.rs` handover);
- freezing a contract while every one of its tests is a build failure, when stubs exist (`freeze.rs:93-146`).

**Add:**

1. **Early contract runs.** On each `loom stage commit` (at most one at a time), the daemon runs the frozen contracts in the gate's environment, with a timeout per contract. I found no timeout in `completion.rs`, `freeze.rs` or `trial.rs` [code, by grep]. Each failure is classified by where it happened, using the statement spans: inside an assertion is an assertion red, which is normal while work is unfinished; setup, an environment marker or a timeout is a fixture fault.

2. **Repair agent.** For a fixture fault, the daemon starts a sonnet repair session. It receives:
   - the frozen file;
   - the scenario and rejects row;
   - the gate's failing output;
   - the knowledge mistakes that match;
   - the repository's test helpers.

   It may edit frozen contract files only. The implementer may ask for a repair (`loom stage contracts repair <id> --reason`). That reason reaches the repair agent as untrusted text. The implementer keeps working in its own session.

3. **Mechanical re-freeze.** The daemon re-freezes the repaired file only if all of these hold:
   - no assertion statement is lost;
   - the test declarations are identical, including the attribute and decorator prefix, using the identity logic in `verify/integrity/moves.rs`;
   - the file passes the static gate;
   - it still fails against the stubs with the "unimplemented" marker in its output.

   The repair diff goes to a scoped review round, which does not count against the review budget.

4. **Assertion-level freeze record.** The record stores each file's assertion multiset and declaration list next to its sha256. Completion compares those instead of the sha256 alone (`verify/contracts/store.rs`, `completion.rs`). A test function from which no assertion was extracted is frozen whole.

5. **Writer in parallel.** The writer runs in its own worktree at the stage base, beside the implementer. The freeze copies the contract files and stubs into the implementer's tree. A commit guard refuses implementer writes to contract paths before the freeze.

6. **Guard rules (E)** in the freeze gate, and test-helper conventions in `signals/contract.rs`.

**Reuse:** `integrity::statements`, `lost_statements`, `moves::identity`, `format_gate.rs`, `frozen_cover.rs`, scoped review rounds, host jobs, the adapters' `compile_rejected`.

## 3. Expected effect (all estimates; assumptions labelled)

| Measure | Today | Expected |
| --- | --- | --- |
| Contract minutes on the critical path | median ~10 (32 in agy-boundary) | ~0 (A1) |
| Contract disputes per month | 12 | 0-2 (A2) |
| Faulty contract: detection | at completion, ~3 h in | at the first commit that compiles the contracts (A3) |
| Faulty contract: repair | tens of minutes, 47 in the logged case | ~10 min, beside the implementer (A4) |
| Sessions per fault | adjudicator + fresh stage session + review round | one sonnet repair agent |

- **A1:** the writer finishes before the implementer's first wave. Waves in the logged stage ran 20-110 minutes [knowledge].
- **A2:** none of the recorded faults was in an assertion [inferred].
- **A3:** detection at the first commit that compiles the contracts [inferred].
- **A4:** the repair agent plus one contract-only rerun takes about 10 minutes, with no session replaced [assumption].
- Refused freezes should fall further, because guards and helper conventions catch at freeze what reached completion this time [inferred].

## 4. Risks and what would disprove the design

1. **The repair agent weakens setup at the implementer's prompting.** Mitigations: the agent is independent of the implementer, it must show red against the stubs, and the diff gets a scoped review. **Disproving observation:** a repaired contract passes against the stub tree (re-run it there), or a mutation of the implementation that the original contract caught passes the repaired one.
2. **Assertion patterns miss a language's idiom** (testify, custom helpers). The fallback that freezes a whole test function without extracted assertions covers this only where the miss is total. A partial miss leaves a hole; add `require.`/`assert.` to the Go pattern.
3. **A skip added outside the declaration prefix**, such as a skip call inside the body. The scoped review round has to catch it.
4. **Conflicts from the parallel writer**, on scaffold `mod` files. **Disproving observation:** more than about 1 in 5 freezes fails to apply.
5. **Early runs add host-job load and compete with the gate.** Run at most one early job per stage.

## 5. Smallest first step

Two changes, both made of existing parts:

- in `dispute_admission`, accept a contract replacement automatically when `lost_statements` is empty and the declarations match, with no adjudicator and no session retirement;
- add the two guard rules to the freeze gate.

To show the gain, run the next real plan and compare minutes from the first failing contract to completion against agy-boundary.

## 6. What the candidates miss

- **Late detection is the larger cost, more than the freeze itself.** The contracts first ran in the gate's environment after four review rounds. Step 1 alone would have surfaced all 13 agy-boundary failures early.
- **Filing a dispute replaced the stage session.** After the integrity dispute, the stage-events file shows a new session starting 31 s after filing [code]. Delivering verdicts to the live session would remove that cost for every dispute kind.
- **The gate's environment differs from CI.** The gate inherits umask 002 while CI and macOS run with 022 [knowledge: dispute-guards-delivery]. Running contracts under a fixed umask (022) would remove this whole class without changing any test.

### Critical Files for Implementation

- loom/src/verify/contracts/freeze.rs
- loom/src/verify/contracts/completion.rs
- loom/src/verify/integrity/statements.rs
- loom/src/orchestrator/signals/contract.rs
- loom/src/verify/contracts/format_gate.rs
