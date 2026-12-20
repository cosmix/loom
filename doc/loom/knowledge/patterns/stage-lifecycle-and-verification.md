---
verified: 5546d3c47ddc1f8890b40157134f057393b8b90e
---

# Stage Lifecycle And Verification

>

## State Machine Pattern

Stage has 13 states: WaitingForDeps -> Queued -> Executing -> Completed (terminal). From Executing: Blocked, NeedsHandoff, WaitingForInput, MergeConflict, CompletedWithFailures, MergeBlocked, NeedsHumanReview, and NeedsAdjudication. Skipped is terminal. **Critical invariant**: dependents become Queued only when deps have `status == Completed AND merged == true`. Session has 6 states: Spawning -> Running -> Completed/Crashed/ContextExhausted, plus Paused<->Running. All transitions validated via `try_transition()`.

## File-Based State Pattern

All state persisted to `.loom/work/` as markdown with YAML frontmatter. Benefits: git-friendly diffing, human-readable, crash recovery via file re-read. Stage files named with topological depth prefix (e.g., `01-knowledge-bootstrap.md`).

**Concurrency is NOT single-writer.** The orchestrator loop, daemon IPC handlers, and agent-run CLI commands all mutate stage files. Existing-record changes must use the canonical locked `update_stage` transaction; crash-atomic replacement alone does not prevent stale logical writes. See the Locked Stage Read-Modify-Write Pattern below.

## Locked Stage Read-Modify-Write Pattern (A-5)

`locked_read`/`locked_write` serialize _individual_ reads/writes, but the load → mutate → save flow releases the lock between load and save. Each `save_stage` serializes the **entire** `Stage`, so a writer that loaded the stage minutes earlier (e.g. `loom stage complete` holding a stage across a multi-minute acceptance run) reverts any field a concurrent writer changed in the gap — a lost update (status reverted, `dispute_count`/`retry_count`/`close_reason`/`session`/amended `acceptance` clobbered).

**Fix — `fs::stage_store::update_stage(stage_id, work_dir, |s| { ... })`:** holds the `stages/` directory lock across a _fresh_ on-disk read, the closure, and the crash-atomic write. The closure mutates the **current** persisted `Stage`, so it only touches the fields the operation owns; a concurrent writer's other fields survive. Returns the written `Stage`. The file must already exist; creation uses `create_stage` (`save_stage` is a creation-only compatibility alias and refuses overwrites). A closure `Err` leaves the file untouched.

```rust
// Re-read under the lock, apply only the operation-owned delta:
update_stage(stage_id, work_dir, |s| {
    s.dispute_count = s.dispute_count.saturating_add(1); // incremented from on-disk value
    s.try_request_adjudication(reason)                   // status transition validated on-disk
})?;
```

Underlying primitives (`fs/locking.rs`): `locked_dir_update(dir, f)` locks a directory inode for the duration of `f` (for find-read-write when the file's exact prefixed path is unknown); `atomic_write_locked(path, content)` is the temp+rename write used _inside_ a held lock.

**Field-ownership rule (the judgment-heavy part):** for a long operation, re-apply only the fields that operation owns and leave every other field at its freshly read on-disk value. Progressive merge owns completed commit/merge/status fields; merge retry owns `fix_attempts` and its merge transition; dispute/adjudication owns its review counters, status, and amendment fields; plan amendment owns only the amendable verification policy.

**Long-op shape:** run the slow work (git merge under its own `MergeLock`, acceptance commands) OUTSIDE the stages-dir lock, then apply the owned fields in a SHORT `update_stage` closure — never hold the stages-dir lock across git/subprocess work.

**Invariants preserved:** never write `merged=true` without ancestry verification (the `merged=true` writes in `merge.rs`/`merge.rs --resolved` follow a real merge or a `verify_or_derive_completed_commit` ancestry check, both done before the closure); `route_complete_for_conflicts` stays a pure read-only seam (no early whole-`Stage` save before its decision); status transitions still go through `try_*`/`force_status_with_reason`.

**No orchestrator exemption:** although the scheduler loop is single-threaded, daemon IPC and CLI writers are concurrent. Recovery, merge, crash, completion, and event handlers therefore apply the same short locked deltas as commands. Whole-record persistence is reserved for actual stage creation.

## Stage Completion Pattern

**Regular stages**: Load stage, run acceptance criteria (unless --no-verify), sync worktree permissions, run task verifications, progressive merge, mark Completed, trigger dependents. **Knowledge stages**: No worktree, commits required (directly to main), auto merged=true, skips merge. Acceptance commands: 5-min timeout, support `${WORKTREE}`, `${PROJECT_ROOT}`, `${STAGE_ID}` variables.

`human-review --force-complete` dispatches `StageType::Knowledge` to `knowledge_complete::finish_knowledge_stage`: it skips acceptance, marks the stage completed with `merged=true`, and releases dependents without resolving a branch. For standard, integration-verify and knowledge-distill stages it records the committed tip of `loom/<stage-id>` as `completed_commit` (`progressive_complete/operator_commit.rs::branch_work`, validated under the stage lock, replacing any earlier commit) and then runs the progressive merge with `MergeGate::Bypass`. It refuses a missing branch, a zero-commit branch, and a branch whose commit count cannot be confirmed, because the bypass skips the zero-commit guard. `complete --no-verify` and `complete --force-unsafe` (without `--assume-merged`) record the same tip at their command boundary; no daemon path derives one ([why](../mistakes/phantom-merges.md#operator-escape-hatches-could-not-land-a-stage-with-no-completion-commit-2026-10-20)).

## Field Propagation Checklist

When adding new fields to StageDefinition: (1) plan/schema/types.rs, (2) models/stage/types.rs + Default, (3) commands/init/plan_setup.rs mapping, (4) plan/schema/tests/mod.rs make_stage(), (5) ALL test files constructing Stage, (6) rules in `plan/schema/validation/` (`stage_rules.rs`, `stage_content_rules.rs`, `plan_rules.rs`), (7) fs/stage_loading.rs, plan/graph/tests.rs, models/stage/methods.rs.

## NeedsHumanReview Orchestrator Handling Pattern

Where the orchestrator handles `NeedsHumanReview`, and how `NeedsAdjudication` differs at each site;
adjudication does NOT mirror human review at every site:

1. `orchestrator/monitor/detection.rs` — a transition to `NeedsHumanReview` pushes
   `MonitorEvent::StageNeedsHumanReview`. `NeedsAdjudication` has no monitor event; the daemon's
   adjudication path observes it directly (see `architecture/adjudication-lifecycle.md`).
2. `orchestrator/core/event_handler.rs` — `MonitorEvent::StageNeedsHumanReview` prints the banner via
   `announce_needs_human_review` (`event_handler/human_review.rs`), which prints and sends the desktop
   notification (`orchestrator/notify.rs`) with only `review_headline(review_reason)`: the reason cut at its
   pane markers (`; pane: "` and the `Last pane lines:` block) and flattened with `inline_safe` to 200
   characters. A stall park's reason ends in pane text an agent controls, so the full multi-line
   `review_reason` stays on the stage record and never reaches `orchestrator.log` or the notification
   body.
3. `orchestrator/core/recovery.rs::stage_file_is_terminal` — `NeedsHumanReview` is terminal;
   `NeedsAdjudication` is never terminal, because the daemon must stay alive to spawn and watch the
   adjudicator judge. `MergeConflict`/`MergeBlocked` are never terminal either: the resolver
   spawn loop ends each in a running resolver or `NeedsHumanReview` (see
   [Merge Resolver Spawn Loop](merge-and-recovery.md#merge-resolver-spawn-loop)). No literal
   `NeedsHumanReview => continue` retry-skip arm exists; retry eligibility comes from this
   function plus `should_auto_retry` on the failure type.
4. `orchestrator/core/recovery.rs` (stage-file to in-memory graph sync) — each status has its own
   `self.graph.mark_status(...)` arm; both count as `blocked` in the status tally.

Adjudication liveness and respawn (attempt budget, session detection) live in
`orchestrator/adjudication/`.

## Session Identity: Setter + Clearer Must Travel Together

Every field group on `Session` that represents a runtime resource identity requires a matching setter AND clearer method.

| Field group | Setter      | Called after    |
| ----------- | ----------- | --------------- |
| `pid`       | `set_pid()` | Session spawned |

**Rule:** Any caller that releases a runtime resource must call the matching clearer before persisting the session file.

## Goal-Backward Verification Pattern

Four verification layers: **Artifacts** (files must exist; stub detection rejects a `TODO`/`FIXME` comment marker and a per-language placeholder body in code position, such as `todo!()`, `pass` or `raise NotImplementedError`; a marker word in a literal or identifier does not count, and a file type with no scanner is not checked). **Wiring** (grep patterns verify code connections). **Wiring Tests** (runtime commands with success criteria). **Dead Code Check** (command + fail/ignore patterns).

**Truths is NOT a layer here.** It is part of the acceptance field as `AcceptanceCriterion::Extended(TruthCheck)`, not a standalone goal-backward layer. Required for `stage_type: standard` and `integration-verify` — must have acceptance OR goal-backward checks.

Validation limits (`plan/schema/validation/stage_content_rules.rs`): max 100 artifacts; max 20 `before_stage` checks; max 20 `after_stage` checks.

Before/after stage checks: before_stage runs AFTER worktree creation, BEFORE Executing — blocking (failed check → stage Blocked, no session spawned), and only while the workspace is pristine (skipped once the stage branch/worktree holds prior work; see architecture.md). after_stage runs in complete.rs (blocking). Both use TruthCheck definitions via `verify_truth_checks()` in truths.rs.

Regression tests: `bug_fix: true` requires `regression_test` with file path and must_contain patterns. Bidirectional validation.

Advisory stderr warning detection: `detect_stderr_warnings()` in runner.rs scans for 9 suspicious patterns (connection refused, blocked, EACCES, etc.) after acceptance. Warnings only, no pass/fail change.

## AcceptanceCriterion Design Pattern

Uses `#[serde(untagged)]` enum with two variants:

- `Simple(String)` — plain shell command, deserializes from YAML string
- `Extended(TruthCheck)` — output validation, deserializes from YAML object with `command` field

Serde tries variants in order: strings match Simple first, objects fail Simple then match Extended. Error messages for malformed objects are poor (inherent untagged limitation). helper methods: `command()`, `is_extended()`, `Display` delegates to `command()`.

## AcceptanceCriterion Untagged Enum

`AcceptanceCriterion` in `plan/schema/types.rs` is a `#[serde(untagged)]` enum:

```rust
#[serde(untagged)]
pub enum AcceptanceCriterion {
    Simple(String),        // YAML: - "cargo test"
    Extended(TruthCheck),  // YAML: - command: "cargo test"\n  exit_code: 0
}
```

**Serialization**: serde tries each variant in declaration order. A plain YAML string deserializes to `Simple`; a mapping with a `command` key deserializes to `Extended(TruthCheck)`.

**Accessing the command**: use `.command()` method — works for both variants.

**`TruthCheck`** fields: `command`, optional `exit_code` (default 0), optional `stdout_contains`, optional `stderr_empty`.

**Why untagged**: avoids requiring a `type: simple` / `type: extended` discriminator in user-authored YAML. The trade-off is that serde error messages on malformed input are less precise.

## Matched Positive and Negative Controls for a Boundary Test

`verify/criteria/tests/confine_tests.rs` ships
`confined_shell_command_does_not_see_ambient_secret` **and**
`inherited_shell_command_does_see_ambient_secret`. The pair distinguishes "the scrub works"
from "the canary was never set", which a single negative assertion cannot. `process/environment.rs::ambient_secret_canary_is_excluded_but_terminal_basics_survive`
does the same at unit level by exec'ing `/usr/bin/env` and asserting the canary is absent
from real child output rather than inspecting a `Command` struct.

**A boundary test needs the allow case asserted alongside the deny case, or it cannot fail
when the boundary silently stops applying.** This is the positive form of
`mistakes/tests-that-cannot-fail.md`.

## Prove a Regression Guard Guards by Reverting It and Watching Red

A green full suite is not evidence a fix is protected — a fix can ship with zero tests reaching it
and a 3950-test suite stays green if reverted. The check: copy the file aside, restore the pre-fix
body, run the narrow test target for that module, confirm it goes red, restore the file
byte-identically (`diff -q`), re-run to confirm green again. Cheap (about two minutes) and worth doing
for every regression guard accepted from a subagent rather than trusting its own claim to have
checked. A module with no `#[cfg(test)] mod tests` at all is the tell that nobody has ever had to
test it. See [Status Broadcast Hardening](../mistakes/status-broadcast-hardening.md) for the case this
caught.

## A Sandboxed Worktree Session Can Prove the Static Status Renderer End to End

`mktemp -d` a fixture dir, `mkdir .loom/work`, copy the real `stages/`, `sessions/`, and config
files into it with `cp -rL` (the `.loom/work` symlink needs `-L`), delete `orchestrator.sock` and
`orchestrator.pid`, then run the built binary with that dir as cwd. It renders the full dashboard,
the legend line, and the Requires Attention blocks (exercising `attention_entries` via
`commands/status/render/attention.rs`) and reports "daemon stopped" — no shared state is touched. The live `--live`
TUI still cannot be proven this way: it needs both a daemon socket and a TTY. Reach for this fixture
instead of skipping functional verification of the static path.

## Degraded Modes Are Reported, Never Silent

`FileCoverage` gives every file a node even when it could not be parsed — `LexicalOnly`,
`Oversized`, `ParseError` — so a consumer can tell "no symbols here" from "not analysed".
When adding a new extractor or analyser, the degraded paths are the ones to test: the happy
path fails loudly, the degraded paths fail silently.

## Stage Block Retires the Session (BLOCK-F)

A stage that cannot finish disputes a wrong check or blocks on a need only a person can meet. The doctrine text is `STAGE_EXIT_RULES` (`orchestrator/signals/helpers.rs`), emitted by `append_completion_rules` for the standard, integration-verify and knowledge-distill prefixes and byte-identical across those three prefixes (the orchestration skill carries no copy; `tests_doctrine_v2.rs` pins the three); `STABLE_PREFIX_MAX_BYTES` is 8,192 (`tests_size.rs`).

- **Block record.** `loom stage block <id> "<reason>"` (relayed, spooled, socket, or the daemon-down write in `commands/stage/state_relay.rs`) sets `Blocked`, `close_reason` and archives `failure_info` into `issue_history` before clearing it; so does `human-review --reject`. "Blocked with no `failure_info`" therefore means an agent's or operator's block or a rejected review, never a crash. Without the clearing, a stage that crashed once would read as crash-blocked after its agent's block: no retirement, the exit filed as a crash, an auto-retry of the stage the agent blocked.
- **Retirement.** `StageBlocked` makes the daemon retire the live agent (`event_handler/blocked.rs`, `stage_takedown.rs::retirable_agents`), the operator's block included (a handoff is written). It never retires an adjudication or merge-resolution session (`MergeConflict -> Blocked` is legal and a killed resolver would never report `MergeSessionCompleted`), and a block with nothing to retire writes nothing, because a daemon restart re-emits `StageBlocked` for every Blocked stage. `take_down_agents` drops the `active_sessions` entry only when the tracked session was among the agents it took down, so a spared resolver keeps its handle.
- **Display.** `loom status` shows `close_reason` after `status/data/sanitize.rs` flattens it (an agent writes it); `attention_model.rs::blocked_guidance` gives an agent block the `loom stage retry <id>` guidance (`--force` at the retry limit) and keeps a crash-blocked stage with retries left on the auto-retry arm.
- **Refused while a criterion, contract or impact test fails.** An agent's block (RPC naming a session, spool, inbox) goes through `stage_service/control_block.rs::handle_agent_block_for_session`: when the session's latest trusted completion checkpoint records a failing `acceptance-<i>` result, a failed `contracts` check or a failed `impact-tests` check, the block is refused. The refusal names the route of each kind that failed (`dispute-criteria --criterion-index <i>...`, `dispute-criteria --field impact-tests --test <id>`, `dispute-contract` for the stage's contracts, or `loom stage contracts restore` for frozen-file drift) plus the generic findings, integrity and wiring routes. No checkpoint, an unreadable one, or a failure naming none of those lets the block through. The operator's block and the signing block keep `handle_block_stage`. The rule text: a criterion failing only because of where completion runs is disputed in one filing, never blocked; block is for a credential, a host install or a person-only decision.
- **Subagents never block or dispute.** `CLAUDE.md.template` and `loom-hooks/_subagent-preamble.txt` tell a subagent to report the need to its orchestrator: a relayed subagent block would retire the main session mid-orchestration. A relayed dispute's notice tells the agent to end its turn, as a relayed block's does.
- **Gaps.** See [agent-rule-bending-hardening](../concerns/agent-rule-bending-hardening.md#stage-agents-stop-and-report-instead-of-disputing-or-blocking).

## Extract the Decision When the Failure Mode Is Not Reproducible in CI

**Problem shape:** a rule guards an OS failure that no CI runner can produce. The test written against
the real command passes _for the wrong reason_ and would still pass with the rule deleted.

Concretely: the e2e case meant to pin tmux's "exit 0 but stderr non-empty is a failure" rule used an
unwritable socket parent — which makes tmux exit **1**, so the plain exit-code check alone satisfied
it. The genuine condition needs the socket dir to exist while socket _creation_ is denied.

**Pattern:** split the rule into a pure decision fn over already-gathered inputs
(`evaluate_new_session(socket, status_success, stderr)`) and unit-test _that_. The impure caller keeps
only the gathering. Applied again in `build_overview_argv`, which takes the viewer socket and
`(socket, tracking_key)` pairs as parameters rather than deriving them, so the whole argv sequence is
assertable without tmux.

**Rule:** when an OS failure mode is not reproducible in CI, extract the decision and test it directly.
Never settle for a test that passes for the wrong reason — see `mistakes/tests-that-cannot-fail.md`.

## Attempt-scoped stage control

Stage-control spool envelopes carry a session id while the worktree identifies the stage. Missing legacy session ids are discarded, and block, dispute and freeze paths recheck the attempt against the fresh stage under its mutation lock. Dispute filing acquires the dispute lock before the stage lock; budget escalation mutates the already locked stage without nesting another stage update. Relay and socket prechecks remain in place.

## A Verdict That Changes Nothing Finishes the Stage Without a Session

A dispute whose accepted verdict leaves the plan, the contracts and the stage's committed tree as the agent's last `loom stage complete` run saw them does not need a fresh agent: the agent's work is done and only a gate refused it. Loom retires the disputing agent, keeps the stage in `NeedsAdjudication` with no session, and the daemon checks the completion gates itself on the committed tree and completes the stage from the agent's own passing `Complete` run, or queues a `JobKind::VerdictComplete` job when that run cannot be reused. The edge `NeedsAdjudication -> Completed` exists only through `Stage::complete_from_verdict`. Preconditions, the hand-back path and the policy-hash rule are in [adjudication-lifecycle](../architecture/adjudication-lifecycle.md#retirement-and-fresh-session-boundary). Two consequences for stage agents: run the completion command BEFORE filing a dispute (the `Complete` job record the sweep reads must exist), and commit before filing so the tree the record saw is the tree that gets finished. A verdict that amends criteria keeps the retirement boundary, because only a new session reads amended criteria fresh.

## Run `loom plan verify --strict --dry-run` Before Handing a Plan Over

`--strict` reads a plan; `--dry-run` runs every criterion in a checkout of `HEAD` under the confinement completion uses and names the environment failures and timeouts a stage would otherwise find after spending tokens (see [plan-lifecycle-and-fields](../architecture/plan-lifecycle-and-fields.md#loom-plan-verify---dry-run-and-the-300-s-extended-default)). Read its output by class: an error is an environment or timeout defect to fix in the plan, a note is expected red-before-implementation, and each warning is a design defect: every acceptance criterion of a dependency-free standard stage passes at base (the stage cannot tell done from not done), or a standard stage's test command runs half or more of the whole suite (narrow it; integration-verify runs the suite). A plan author inside a sandbox that denies namespaces gets the "needs a shell where loom can confine commands" error and runs the flag from a host shell. Prove entry-point reach with `reachable`, write `wiring` only for seams the graph cannot see, never point it at a definition, and declare `consumer_deferred` when the consumer comes later.

## Testing the Pass Cache, Kept Passes and Gate History

- **Run in a `TestRepo`.** `cache::is_cacheable` refuses every command outside a git checkout and any command naming a path outside it (`git check-ignore` exits 128, `verify/criteria/cache_ignore.rs`). Hide outside paths inside a committed script.
- **Resolve confinement to `Inherit`** in a host-job test of the hold-while-failing flow (`host_verify/tests_kept.rs`). A confined `run_job` test returns early wherever confinement cannot start, which includes stage sessions and criteria, so it passes by skipping at every gate. An inherited criterion has no execution digest and is never kept past a passing job, so the tests that prove a pass kept by the impact gate (`tests_kept_vouched.rs`) must run confined: they start with `process::sandbox_probe::{confined_commands_runnable, skip_unless}`, skip inside a stage session and fail under `LOOM_TEST_REQUIRE_SANDBOX_FREE=1`. The host's `loom check` job runs them, so the gate still exercises them.
- **A kept-pass job fixture needs the gate to conclude.** The crate is committed on the target branch before the stage branch forks, a source-graph base layer is published for the merge base (a degraded graph vouches for nothing), and a package manifest with an empty `[workspace]` table is closed (`selection_closed`), as is one with no workspace above it.
- **A fix to a vouching rule gets a witness test and a body-level macro test.** Item-level macros make a source file `InlineOrUnknown`, a macro inside a function body does not; assert both, since a rule that matches body-level macros disables keeping for almost every file.
- **Call the inner function for a branch `run_job` cannot reach.** The static gates read the same merge base first, so the missing-base branch of a standard stage is tested through `run_completion_acceptance`.
- **Save the job record before writing progress**: `store::append_progress` needs the job directory, which `save_current` creates.
- **An end-to-end completion test** (`loom/tests/host_verification_e2e.rs`) records a review round per commit, or the v2 review gate refuses the relay. `plan_stats::finish_plan` is not reachable from integration tests.
- **Count raw `history.jsonl` lines** to prove one write: `history::read` drops duplicate job ids.

## Integration-Verify Review Rounds Are Counted

`verify/review/churn.rs` parks a version 2 stage (`completion_blockers.rs`, `ReviewNoProgress`) once four counted unscoped review rounds exist with any finding open. Every parallel reviewer records its own unscoped round, and an integration-verify stage cannot scope them (`review_harvest_scope.rs` refuses scope files the stage itself has not changed). Group the reviewers into as few recording `loom-code-reviewer` rounds as the plan's groups allow (the agy plan ran three rounds over five groups) so a fix round and a re-review stay within the bound.
