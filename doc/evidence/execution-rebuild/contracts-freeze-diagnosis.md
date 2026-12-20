# Contract freeze diagnosis

- Question: How does a contract get written and frozen today, and why did the contract and freeze path produce the repeated failures seen in recent stages?
- Date: 2026-12-20
- Scope: one installation: its completed runs and 30 days of session transcripts. Most runs are loom building loom. No data from other installations exists.
- Tree: the repository between commits 9740b8c7a and 27253c181. File and line references drift, so read the code again before relying on one.
- Produced by: a read-only subagent (sonnet)
- Status: evidence, not instructions

## 1. Contract session

- **Model and effort (measured):** the contract writer defaults to `opus` / `high` (`loom/src/claude.rs:69-73`). It can be overridden with `models.contract_writer_model` and `models.contract_writer_effort` (`loom/src/user_config/models.rs:135-149`). The launch path calls `resolve_contract_writer_model_effort` (`loom/src/orchestrator/terminal/launch/prepare.rs:124`).
- **Signal contents:** `format_contract_signal` (`loom/src/orchestrator/signals/contract.rs:159-202`) assembles these sections:
  - Target.
  - The Knowledge Brief, via `format_stage_brief` over `retrieve_stage_pack` (lines 90, 181).
  - Stage Context, the contracts table (scenario and rejects), the writer-choice flags, the harness globs and the scaffold edits.
  - Language skill recommendations.
  - Optional adjudicator feedback, then the rules.
- **Brief selection:** the brief is retrieved from the stage text by `STAGE_QUERY_INPUTS` (`signals/retrieval.rs:26`). Nothing makes the mistakes about fixtures or umask part of it. They appear only if retrieval happens to rank them.
- **Test helper conventions:** I found no text in the signal that names the repo's test helpers, such as `test_private_dirs::private_tempdir`. The only fixture-related rule is rule 7 (`signals/contract/rules.rs:~35-41`). It covers no network, writes only in the worktree and TMPDIR, and no nested sandbox.
- **Rule 6** covers fmt, the 50-line test limit and the commit hook. Nothing in the rules mentions bounded waits, directory modes or umask.
- **Cardinality and ordering:** it is one writer session per stage, not per plan. The tracking key is `loom-contract-<stage_id>`. A stage with contracts and no `freeze.json` starts the Contract session first. The Stage session starts only after `ContractPhaseFinished` (`doc/loom/knowledge/architecture/contract-phase.md`, "Handover"). Within a stage it is strictly serial. The writer respawn budget is `MAX_CONTRACT_RESPAWNS = 3`. Different stages' contract sessions are separate sessions and are not serialized by this code.

## 2. The freeze

- **Decision code (measured):** `verify/contracts/freeze.rs:93-146`, `judge_run`. It classifies by the runner outcome:
  - `Failed` is accepted as red.
  - `BuildFailed` is accepted only if `compile_rejected` is true. Otherwise `stopped_build_refusal` fires.
  - `Passed` and `NotSelected` are refused.
  - `Unparsed` or no adapter is accepted only with a non-zero exit.
  - Any run with no exit code is refused as signal-stopped.
  - Any red that is not `BUILD_FAILED` is then refused if `environment_marker` matches.
- **Markers (`verify/environment.rs:23-45`):** `LAUNCHER_MARKERS` are `bwrap:` and `operation not permitted`. `HOST_MARKERS` cover name-resolution and network failures, `connection refused`, `read-only file system` and `no space left on device`.
- **What it does not do:** it does not classify a failure as a fixture panic, an assertion on the pinned behaviour, or a hang. It has no markers for a permission-mode refusal such as "writable by other users". A `BuildFailed` red skips the marker check entirely (`if outcome != BUILD_FAILED`).
- **Live evidence (measured):** `.loom/work/contracts/agy-boundary/freeze.json` records 19 outcomes: 16 `build_failed` with exit 101 and 3 `failed`. For 16 of 19 contracts, no test body ran at freeze. Those fixtures were never exercised.
- **Execution environment:** both the freeze and the completion check run as daemon host jobs. They use the same criteria runner (`CriteriaProbe`) under `resolve_confinement(stage.sandbox.command_confinement, plan_confinement)` and `stage_network` (`host_verify/freeze.rs:190-200, 258-283`; `host_verify/child_contracts.rs:159-161`). I found no evidence of a different umask or sandbox. Both are children of the same daemon.
- **Differences I found:**
  - The freeze runs on the writer's tree with stubs missing. Completion runs on the implementer's tree after the code exists.
  - The freeze cannot see the fixture failing, as above.
  - Completion's red-marker check (`completion.rs:~216`) lets it flag environment failures. The freeze skips that check for `build_failed`.
  - The freeze uses `confined_stage_cache`. Trials use `CachePolicy::Bypass`.
  - The run directory is recorded at the freeze and reused at completion (`store::recorded_cwd`).
- **Unconfirmed:** I did not verify the umask of the daemon's host children, or whether the umask differs from the session sandbox. The knowledge file says a failure reproduced in one sandbox is not evidence about another (`mistakes/dispute-guards-delivery.md:129`).

## 3. Can-pass check

- **None found.** Nothing proves that a frozen contract can pass under a correct implementation. The architecture doc states the limit in terms: "when the red is a build failure the freeze cannot tell the contract cannot run where completion runs; the recourse is the trial and `--replacement`" (`contract-collection.md`, "Contract Trial").
- **Mitigations that exist:**
  - A static gate at freeze runs the formatter, plus clippy, `go vet` and similar, but only when every contract compiled (`contract-phase.md:279`).
  - The environment-red refusal described in section 2.
  - A mutation-proof convention for contract files that cannot compile at freeze. It is prevention text in `mistakes/verification-v2-delivery.md:184`, enforced by plan gate conventions rather than by loom code.
  - `loom check <stage> --contracts --replacement` trials, but only after a dispute is being prepared.
- **Not found:** a lint for unbounded `.wait()`, a bare `tempfile::tempdir`, or host-dependent paths. My `rg` over `verify/contracts`, `host_verify/freeze*.rs` and `commands/stage/contracts` found none. I did not search for a test-source linter elsewhere.

## 4. Taxonomy of recorded causes

Counts are of distinct mistake entries I read. They are not a full census. One entry carries a measured aggregate (`contract-autonomy-delivery.md:85`): 12 disputes and 11 refused freezes in 31 days.

| Group | Count (estimated) | Example |
|---|---|---|
| Fixture environment (umask, temp mode, sandbox) | 2 | `dispute-guards-delivery.md:123`: 21 private-root tests fail under umask 002 |
| Fixture misuse of an API (setup panics, red proves nothing) | 2 | `stage-throughput.md:28`: `save_stage` is create-only, "Stage already exists" |
| Wrong run directory or runner config | 3 | `verification-v2-delivery.md:174`, `:259`; every contract exits 101 and the freeze accepts it |
| Contract names or filters match nothing | 3 | `contract-autonomy-delivery.md:131` (vitest ` > ` join); `tests-that-cannot-fail.md:314` |
| Compile reach, module chain or scaffold | 2 | `dispute-guards-delivery.md:23`; `contract-autonomy-delivery.md:141` |
| Over the commit-hook or size limit, or formatter | 4 | `contract-autonomy-delivery.md:123` (53-line test); `verification-v2-delivery.md:194,204` |
| Failed a stage lint or cross-suite guard after freeze | 2 | `contract-autonomy-delivery.md:85`; `verification-v2-delivery.md:388` |
| Flaky timing or load | 2 | `verification-v2-delivery.md:234` |
| Pins an implementation detail | 0 recorded as a dispute cause | The nearest entry is `tests-that-cannot-fail.md`, "Test Named for a Property" |
| Contradicts another contract | 0 found | |

- **Unbounded wait:** I found no mistakes entry for an unbounded `child.wait()`, which is the cause in the live agy-boundary case.
- **Dispute records:** `.loom/work/disputes` holds one dispute, agy-boundary dispute 1. It is an integrity dispute and is not a contract dispute. There are no contract-dispute records to count.

## 5. Dispute cost

- **Steps (measured from the code and docs):**
  1. The stage session writes replacement copies of the frozen files.
  2. It trials them with `loom check <stage> --contracts --replacement` (a confined host job).
  3. It files `loom stage dispute-contract`. Filing is refused without a passing trial of the same bytes at HEAD (`dispute_admission::check_trial`).
  4. An adjudicator session judges it. It is a separate model session, `opus` / `high` by default. Contract disputes use the `General` slot (`models/dispute_slot.rs:14-24`).
  5. The stage session waits with `loom stage verdict --wait`, at most 540 s per call.
  6. An accept writes the replacements, re-freezes, and re-queues the stage. A fresh session is used unless a waiting session is kept.
  7. The completion gate runs again, and a review round follows.
- **Trial constraints:** a re-trial within 120 s cancels the earlier job. The trial receipt is lost once more than 3 newer job directories exist (`KEPT_JOB_DIRS`).
- **Latency reference (measured):** the one dispute record, agy-boundary dispute 1, was an integrity dispute judged by `sonnet`. Its request was written at 10:55:10Z and the verdict at 10:55:33Z, about 23 s. A contract dispute has no measured latency.
- **Budgets:**
  - 3 disputes per kind and 6 agent-filed disputes per stage (`MAX_DISPUTES_PER_KIND`, `MAX_DISPUTES_PER_STAGE`). Exhaustion goes to `NeedsHumanReview`.
  - Reject sends the stage to `NeedsHumanReview` with no automatic rerun.
  - `NeedsMoreEvidence` increments `evidence_rounds`.
- **Review budget (measured):** `MAX_COUNTED_REVIEW_ROUNDS = 4` full-change rounds (`verify/review/churn.rs:9`). Scoped rounds do not count. A full round that leaves a finding open once 4 are counted parks the stage for an operator (`churn.rs:20,29`). I did not find code that exempts a contract replacement from this budget. The replacement edits change the worktree, so the review gate requires a new round, as the live stage's own message says. Whether that round must be full-change or can be scoped is not something I verified.

## 6. Plan-author prevention today

- **A contract entry (`skills/loom-plan-writer/references/v2-contracts.md:56-62`)** holds `id`, `file`, `test`, `cwd`, `scenario` and `rejects`. `scenario` is "the concrete input or state the test sets up". `rejects` names the wrong implementation. `harness` globs list the extra test-only files the writer may add.
- **Fixture construction:** `scenario` is the only place a fixture is described. Its stated rule is that it names inputs and state. Nothing instructs the author to specify fixture helpers, directory modes, or bounded waits.
- **Gate environment:** line 66 states that contracts run confined (no network, writes only in the worktree and TMPDIR, no nested sandbox, assert on what code generates). It says nothing on umask, directory modes, or timeouts.
- **Surface-first rule:** line 69 requires the stage description to name the public surface, because the contracts are written from the description alone. Line 69 also states that a wrong guess costs a `dispute-contract`.
- **Checklist (lines 29-37):** a risk-area walk covers process I/O volume, configuration, reachability and external data. It is aimed at which wrong implementations to reject, not at whether the test's setup can run.

Lookups I needed that were not covered by my tools: I had no `loom map` or `loom knowledge context` beyond the one query I ran through the shell. All other evidence comes from `rg` and `sed` line ranges.
