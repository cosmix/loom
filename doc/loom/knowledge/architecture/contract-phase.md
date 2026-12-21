# Contract Phase

> Freeze

## Contract Phase: A Second Writer Session Before the Implementer

A v2 `standard` stage with `contracts` and no `freeze.json` starts a `SessionType::Contract` session
first (`Session::new_contract`, tracking key `loom-v2-contract-<stage_id>`, from `Session::derive_tracking_key`, `LOOM_SESSION_TYPE=contract`).
The stage stays `Executing` across both sessions: no new `StageStatus`, no new edge. The spawn tail of
`start_stage` lives in `orchestrator/core/stage_spawn.rs` so the contract-exit handler reuses it.
`spawn_contract_session` takes the `Session` by value, like `spawn_session`.

**The contract writer** gets a contract signal (`orchestrator/signals/contract.rs`): the contracts table,
`harness`, the scaffold edits it may make (`scaffold_line`, the one description shared with the
freeze-refusal briefing), the knowledge brief and the language skills. It writes contract files, harness
files and the scaffold, every contract test must fail now, and it ends with
`loom stage contracts freeze <stage-id> --test <contract-id>=<identifier> ...` (the writer names each contract's test, and a runner or directory the plan left open; see "Writer-Chosen Contract Details"). It must not commit or complete the stage; `loom hook idle-stop`
(`commands/hook/idle_stop_writer.rs`) blocks an idle contract writer that has recorded no freeze.

**Freeze** has two halves. The CLI pre-check (`commands/stage/contracts/freeze.rs::check_changes`, runs in the
agent's sandbox):

1. every changed path versus the stage base (`verify::contracts::changes::{stage_base, changed_paths}`: merge
   base with the configured target, `status -uall`, so the CLI and the daemon agree by construction) is a
   contract `file`, matches a `harness` glob, or is a scaffold edit, and the scaffold and the module chains are
   sound (`collection::freeze_scaffold`: the strict scaffold diff, then, once the diff is clean, the chain
   check of every Rust contract and the run directory of every one that sets `cwd`; see
   [contract-collection](contract-collection.md)). `git status --porcelain` names an untracked directory as
   `dir/`, so a path-by-path check must expand it. A worktree path that is not UTF-8 or holds a control
   character is refused at the listing (`changes::listed_name`), never escaped: an escaped name read back as a
   path can name a different file, so only refusal fails closed;
2. each contract file exists.

`Request::FreezeContracts` then goes over the dispute-criteria transport (socket, relay, spool). The daemon
(`stage_service::handle_freeze_contracts`) admits only the stage's running Contract session and queues a
`Freeze` host job for the HEAD and tree digest the writer saw. The job (`host_verify/freeze.rs`) re-checks
the changes with git pinned to the stage's registered git directory, runs every contract through the command `resolve_run` builds (see
[Where a Contract Runs](#where-a-contract-runs)) at the stage's resolved confinement, runs the format gate, and checks
its binding (HEAD, tree digest, file hashes, contract definitions) again. `Failed` and `BuildFailed` pass the
freeze; `Passed` and `NotSelected` are errors; `Unparsed` needs a non-zero exit. A failed compile runs once per build
([Shared Failed Builds](#shared-failed-builds)). Each `contract:<id>` outcome goes to the job's `progress.jsonl` as it
is produced. Applying the job
(`freeze::apply_freeze_result`, `stage_service::freeze_with_reports`) re-checks the changes, hashes every
contract and harness-matched file, requires them to equal what the run hashed, copies them to
`.loom/work/contracts/<stage>/files/`, syncs every file and directory it wrote, and only then writes `freeze.json`
(`store_generation::write_initial`), so a freeze record never names copies a crash could lose. The freeze copies and hashes EVERY existing
file a harness glob matches, tracked or not, so a glob over a production file freezes it for the implementer
and `src/**/*.rs` freezes the crate (cap 500 files, 64 MiB). Harness globs belong on test-only files. A
refusal at either half goes to adjudication ([Refused Freezes Are Disputed](#refused-freezes-are-disputed)).

**Handover.** `Detection::detect_session_changes` (`orchestrator/monitor/detection.rs`, `contract_phase_event`)
raises `ContractPhaseFinished` when an `Executing` stage's Contract session has a `freeze.json`, and
`ContractSessionEnded` when the writer died without one. Both carry `session_id` and are level-triggered
re-raises while the stage still names that session, so a failed handler is retried and a stale event cannot
act on a successor. The handler (`core/event_handler/contract_phase.rs`) takes the writer down, then spawns
the `Stage` session; a survivor defers to the next tick. Respawn budget: `MAX_CONTRACT_RESPAWNS = 3`
(`core/contract_budget.rs`), checked then spent right before each respawn, the first writer free; the fourth
end escalates to `NeedsHumanReview`. Orphan recovery charges the budget only for an `Executing` stage whose
dead current session is Contract and unfrozen; `NeedsHandoff` and `Blocked` requeue uncharged. A respawn
failure keeps the worktree and branch, because the handover worktree holds the writer's uncommitted files.
Manual mode never polls monitor events, so `run_tick` runs `hand_off_frozen_contract_phases` there; a
Contract session with no PID identity is released (record marked, signal dropped, operator told to exit it),
not taken down.

**Completion** (`verify/contracts/completion.rs`) requires `freeze.json`, every frozen file's sha256 unchanged,
the chain check of every Rust contract against the implementer's tree (`collection_problems`: `chain_problems`
plus `run_dir_problems` for the directory the contract runs from, so a scaffold the implementer rewrote after
the freeze cannot compile the frozen file out), and each contract `Passed` through the criteria runner
(certified cache reused); `NotSelected` fails. Whether a contract is Rust follows the adapter recorded at
freeze (`is_rust`); `run_contract` still re-detects the adapter on the implementer's worktree to resolve the
run and judge it. A contract without an adapter passes on exit 0 with a warning. `loom stage contracts show`
prints the record; `loom stage contracts restore <stage> [--contract <id>]` copies frozen content back.
`stage.resolved_base` is not what freeze diffs against.

**Session-kind filters.** A second worker kind breaks every filter keyed on `SessionType::Stage`. Six sites
missed it: `orchestrator/coherence.rs` (`worker_session_type`, now `is_worker_session_type` and
`live_worker_sessions`), `core/session_adoption.rs`, `launch/wrapper.rs::kind_env` (`LOOM_WORKTREE_PATH` export, else
`relay/emit/cwd.rs::checkout_boundary` and `loom-control-complete` treat the agent as a main-repo agent),
`status/render/graph.rs`, `self_service.rs` (`BlockStage`), and `relay/matrix.rs` (Contract sends everything
Stage does except `Dispute`, `Verdict` and completion, plus `FreezeContracts`, which only Contract may send).
A relayed freeze is dropped unless `loom-hooks/_relay_kinds.sh` `relay_kind_at` maps `stage:contracts` to
`FreezeContracts` only when the token after `contracts` is `freeze`, and drops it for subagents
(`is_control()`, `drop_control_kinds`).

## Sandbox Placeholders Are Not Changes, and the Daemon Refuses Planted Special Files

Claude Code's Bash sandbox denies writes to eleven names (`.bashrc`, `.gitconfig`, `.mcp.json`,
`.vscode`, ...) and bind-mounts `/dev/null` over one that does not already exist, visible only
inside its own mount namespace. The mount appears at the worktree root for every name and can
appear in a directory below it (see mistakes/parallel-worktree-shared-state.md, "Claude Code's
Bash Sandbox..." and "A Sandbox Placeholder Below the Worktree Root Blocked a Contract Freeze").
`git status` inside that namespace lists the mount point untracked; on the host the same name can
be left behind as an empty regular file or directory. Every in-session freeze check must not treat
any of these as the writer's own change. `changes::changed_paths`/`special_files`
(`verify/contracts/changes.rs`) and `fingerprint::compute_local` (`verify/review/fingerprint.rs`)
drop an untracked path whose final component is one of the eleven names, at any depth, when
`git::tool_artifacts::is_tool_artifact` finds it the `/dev/null` device, an empty regular file,
an empty directory, or gone; a FIFO, a socket, or real content at that name is kept, and so is
every path under another name, an absolute path and a path with a `..` component.

Git for every one of these checks runs through a `WorktreeGit` (`git/worktree/pinned.rs`). The
writer's own freeze pre-check (`commands/stage/contracts/freeze.rs`) uses the worktree's own
`.git` (`WorktreeGit::discovered`): it already runs inside the writer's own sandbox with the
writer's own privileges. The daemon's re-check (`stage_service/contracts.rs`) and the change
fingerprint (`fingerprint::compute_local`) pin git to the worktree's git directory as registered
in the main repository (`WorktreeGit::pinned`), so a `.git` file the writer rewrote to point
elsewhere cannot choose which configuration git reads.

The daemon's own check (`stage_service/contracts.rs::check_changes`, calling
`changes::special_files`, walk in `verify/contracts/special_walk.rs`) walks the worktree — skip
`.git`, skip git-ignored — and refuses the freeze outright if it finds a FIFO, socket, or device
node anywhere, except a device-node placeholder at one of the eleven protected names, at any depth
(`special_walk::sandbox_mount`, the same `is_tool_artifact` rule): git shows none of the rest, and
leaving one where the implementer will write blocks its first `open()`. The writer can still act
during the walk, so every directory is opened from
the worktree root fd through `fs::safe_read::list_dir_no_follow` (`openat2` with
`RESOLVE_NO_SYMLINKS | RESOLVE_BENEATH` on Linux, per-component `O_NOFOLLOW` elsewhere). A
directory swapped for a symlink mid-walk fails the open, and the freeze is refused; the walk
never enumerates outside the worktree. Non-UTF-8 names reach the refusal `\xNN`-escaped. `read_bounded`
(`fs/safe_read.rs`) opens `O_NONBLOCK`, so a FIFO planted as a contract file cannot hang the
daemon's own read of it.

## Visible Everywhere `loom status` Renders

Contract phase = `StageStatus::Executing` + `SessionType::Contract` on a `StageType::Standard`
stage (`status/attention_model.rs::is_contract_phase`). Static/compact: a magenta `contracts` tag
right after `[model]` (`render/graph.rs::stage_tags`), added to the legend while such a stage
exists. Live TUI: the activity cell reads `writing contract tests`, or once stale, `contract
writer idle <duration>` (`ui/tui/ledger/rows.rs`). Web dashboard (`web/src/lib/format.ts::isContractPhase`):
the graph node takes the contract tone in place of its status tone
(`graph/stage-node.tsx`, `toneClass("contract")`), so its rail, breathing glow, wash and hover
shadow turn purple and return to the executing tone when the implementer session takes over. The
node carries no `contracts` tag: node tags name stage types, and a contract-writing stage is a
standard stage. The state key adds a non-interactive `writing contracts` chip while such a stage
exists (`graph/state-key.tsx`), the legend lists `writing contract tests` under activity, the
stage-strip label reads `... · contract phase`, and the stage dialog's session-type row reads
`contract writer` (`sessionTypeLabel`). `web/src/api/schema.ts` must accept
`session_type: "contract"` (see mistakes/web-dashboard-server.md).

While the stage's Freeze host job for the current writer is queued or running,
`StageSummary.contract_testing` (`status/data/contract_testing.rs`: `load_current` plus the `contract:` lines of
`progress.jsonl`) carries `done`, `total`, `queued` and `running_secs`. It is `None` for a dead job child, and
`contract_testing_text` is `None` for a dead, orphaned or crashed writer. Every surface renders
`contracts written, testing 9/11 · 6m12s` (`contracts written, waiting to test` while queued): in place of the
`contracts` tag in static status, which also drops the idle icon and `(stale)` marker because the writer's silence is
expected then; ahead of every live writer wording in the TUI cell and `format-activity.ts`; `... · testing contracts`
on the stage strip; a separate `testing contracts` state-key chip; and a `contract testing` row in the stage dialog.

## Where a Contract Runs

`verify/contracts/run_dir.rs::resolve_run` picks the directory every contract command runs from, and is the only builder of a contract command (freeze CLI, daemon freeze record, completion, dispute re-freeze, contract signal, adjudication prompt). Priority:

1. the plan contract's optional `cwd`, relative to the worktree root (`v2_fields.rs` requires the file to lie beneath it); it always wins. Where the plan sets none, a writer-chosen `--cwd` (see "Writer-Chosen Contract Details") takes this place: it must be an ancestor of the contract file inside `working_dir` and carry the runner root marker (for a JavaScript runner, a `package.json` is enough) at the stage's base commit, so a marker the writer plants cannot move a run (`verify/contracts/choices_validate.rs`);
2. the cwd `freeze.json` recorded for the contract's current file, found by `store::recorded_cwd` (completion, dispute re-freeze, adjudication prompt), so completion runs where the freeze ran even if a runner config is planted since;
3. the nearest ancestor of the contract file holding one of the adapter's `run_root_markers()` (regular files only, symlinks ignored), walking up to the worktree root;
4. for a JavaScript adapter, the nearest ancestor with a regular `package.json` that project detection reports as a package of this runner (`run_dir.rs::package_dir`; a package of another runner is passed over);
5. the stage's `working_dir`.

The freeze refuses a JavaScript red in which no test ran, nothing failed to compile and a bare package specifier did not resolve (`verify/contracts/freeze/prepared.rs::refuse_unresolved`, `testrun/unresolved.rs`): it proves a wrong run directory or install. A relative import that does not resolve stays an accepted red. Specifiers starting `@/`, `~`, `#` or `$` read as path aliases; any other alias is refused and the message says to import by a relative path.

A Rust contract's command is limited to the one cargo target compiling its file (`collection/rust/scope.rs::target_scope`, the `chain` and `targets` derivation the freeze scaffold uses): `--lib`, `--bin <name>` or `--test <name>`, for cargo and nextest. No scope, so the unscoped command, for a doctest name, a run directory cargo would not run the package from, no owning package, no or several targets reaching the file, a dotfile target, or a file that is its own root whose test starts with its stem. A wrong target would exit 101 and read as `build_failed`, so `cargo_target_unselected` (`testrun/recognize.rs`) turns cargo's `no test target named`, `no bin target named` and `no library targets found` into zero tests executed, which the freeze refuses as `NotSelected`. The writer's signal can show the unscoped command, since the chain usually does not exist when the signal is written.

The file is passed to the runner relative to that directory. The daemon records each contract's normalized `file` (relative to `working_dir`) and resolved `cwd` in `FrozenContract`. `store::recorded_cwd` trusts an entry only for the file it was recorded with: the entry with the contract's id and file, else any entry with its file (a renamed id keeps its cwd, so markers the agent plants cannot move it), else an entry with its id and no `file`. A contract re-pointed to another file gets no recorded cwd and falls to rules 3-5; so does an entry without `cwd`.

An accepted contract dispute re-freezes the whole frozen set, including the disputed contract; its `cwd` values still come from `store::recorded_cwd` as above. See [Accepted Dispute Re-Freeze](#accepted-dispute-re-freeze). See mistakes/verification-v2-delivery.md, "Contracts in a Sub-Workspace Ran Under the Root's Runner Config".

## Shared Failed Builds

A failed compile is shared within one freeze job and one completion check, for every adapter
(`verify/contracts/failed_builds.rs`). Contracts with the same `ContractRun::build_key()` compile the same code, so once
`TestRunnerAdapter::compile_rejected` says the compiler rejected one run, later contracts with that key run nothing. The
key is the run directory plus the command rebuilt with a fixed test name, so it needs no knowledge of the runner: one
build per cargo target, Go package or Gradle, Maven or sbt run directory, and one per file where the command names the
file (jest, pytest, rspec).

`compile_rejected` defaults to `build_failed`; cargo and nextest also require `could not compile`, so a killed rustc or
a missing `cargo nextest` reds only its own contract. A freeze takes the report under the contract's own id with a
summary naming the shared build; completion reports `was not run: the build it shares with contract '<id>' failed`. A
build that succeeds is left to the runner's own incremental cache. A failing test and a pass are never shared, and
contracts are not batched into one command because `RunSummary` is aggregate.

## Accepted Dispute Re-Freeze

An accepted `dispute-contract` re-freezes the complete amended contract and harness set under the stage's host-job lock (`host_verify::store::lock_stage`). The verdict is `contract-rulings` (one `accept` or `reject` per disputed contract; see [Frozen Contracts Change Only Through `--replacement`](../conventions/dispute-and-adjudication.md#frozen-contracts-change-only-through---replacement)), and `orchestrator/adjudication/apply_contract_rulings.rs` applies it in this order:

1. `files_to_write` picks the replacement files to write: a contract file when every contract in it is accepted, a harness file (one holding no contract) only when every ruling is an accept. A conflicting base hash (the frozen file changed since filing and is not the replacement either) sends the stage to `NeedsHumanReview` before any write.
2. `amend_plan` applies the accepted `contracts` patches, in descending index order; a replay that finds the amendment already applied drops the ids its own patch inserted (`disputed_contract_files`), so they do not hold back an accepted replacement.
3. `put_back_vetted` writes each accepted replacement byte-exact through `fs/safe_replace.rs::restore_no_follow` (symlinked targets and parents refused, permission bits kept), then restores every other recorded file whose worktree bytes differ from its frozen copy, so a frozen file edited after admission, or one still holding a trial overlay, cannot be frozen as drifted.
4. `apply_contract.rs::refreeze` freezes every recorded path at those vetted bytes (accepted replacement, else frozen copy). Only a path the record lacks (a new contract or harness file) is frozen as the worktree holds it. Nothing recorded is dropped: a deleted harness file is put back. `store::refreeze_set` records the paths, adapters and run directories; newly added contracts receive the `refrozen` outcome because they did not run during the original freeze.

The notice lists the written and the restored files. A crash between the write and the re-freeze replays: the base hash check accepts either the original or the replacement bytes.

A re-freeze writes a version 2 record. It stages a complete generation under `staging/`, checks every copy hash, syncs every file and directory, renames it to `generations/<digest>/` (`<digest>` names its file and hash set), and only then publishes the freeze record (`verify/contracts/store_generation.rs`). Readers resolve copies from the generation their loaded record names, so a reader holding either record sees all of one generation; version 1 records keep the `files/` reader. Only `staging/` is collected, under the store lock and after publication, and a failure to collect changes nothing. A failed step leaves the previous committed record and generation readable, and a re-freeze that crashed restarts with every committed file restorable. Committed generations are kept indefinitely; power loss has not been exercised.

The stage must already be frozen. A replacement is trialled before it is filed ([Contract Trial](contract-collection.md)); see also [Gate-Dedup and Integration-Verify Review Suggestions](../concerns/verification-v2-followups.md#gate-dedup-and-integration-verify-review-suggestions).

## Refused Freezes Are Disputed

A refused freeze never waits for the operator. loom files it as a `freeze-refusal` dispute
(`DisputeKind::FreezeRefusal`), an adjudicator decides it, and a fresh contract writer starts with the verdict
(see [mistakes/contract-autonomy-delivery.md#a-contract-freeze-refusal-waited-on-the-operator](../mistakes/contract-autonomy-delivery.md#a-contract-freeze-refusal-waited-on-the-operator)).

**Where a refusal is kept.** `verify::contracts::refusal` holds both sources.

- The CLI pre-check in the writer's sandbox cannot write the state directory, so it leaves its problems at
  `$LOOM_SCRATCH_DIR/contract-freeze-refused.txt` (`REFUSAL_FILE`, which `loom hook idle-stop` reads through `local_refusal`) and clears the
  file when an attempt reaches the daemon, so it always stands for the latest attempt. The file is the agent's
  text: read bounded, never through a symlink, filed with the `writer-reported:` prefix (`WRITER_PREFIX`).
- A refusal the daemon makes (a relayed admission in `orchestrator/core/inbox_drain/freeze.rs`, a host Freeze
  job in `host_verify/freeze.rs`) is written to `.loom/work/contracts/<stage>/refused.json`
  `{session_id, problems, at, source, declined}`, a file only the daemon writes. Interrupted or daemon-stopped
  host runs and unreadable reports or bindings carry a first problem `infrastructure:`
  (`INFRASTRUCTURE_PREFIX`); host error, job detail and log text is one `run-output:` problem
  (`run_output_line`), escaped to a single line and rendered `[run output, unverified]` in a fence so a writer
  cannot forge `[loom]` labels. The inbox drain never retries (delivery is at most once): a failed
  `refused.json` write settles the request refused, the writer sees a failure and freezes again, and hung
  detection is the backstop. A Freeze job that exhausts `MAX_APPLY_ATTEMPTS` files its refusal through
  `host_verify/apply_retry.rs::record_freeze_failure`; nothing is recorded only when the session is not the
  owner, the stage is not running, or a freeze already exists.

**The one filer.** `Orchestrator::dispute_refused_freezes` (`orchestrator/core/event_handler/freeze_refusal.rs`)
runs in `run_tick` before `hand_off_frozen_contract_phases`, manual mode included, for each `Executing` v2
standard stage with contracts, nothing frozen and a current Contract session. It files a daemon record at once
when it names the current writer (stale otherwise: dropped), and the writer's own file once the file and the
session heartbeat are `REFUSAL_QUIET_SECS = 300` old and the session runs no subagent, since the writer may
still fix and retry in the same turn. Filing goes through `stage_service::file_freeze_refusal`
(`dispute_kinds.rs`); the transport entries refuse a freeze refusal outright, `DisputeKind::filed_by` admits
only a Contract session, and a stage with no current session admits every kind but this one. The receipt key is
`freeze-refusal-<first 32 hex of sha256(request key)>` because `validate_id` rejects `:`, `+` and `.`, and a
retried filing reuses one request file. A filed refusal's record is removed; a record the admission declined is
marked (`declined`) and never filed again. A fresh writer has a new session id, so neither source re-files for
it.

**Budget.** `tally.freeze_refusal_disputes` against `MAX_DISPUTES_PER_KIND = 3`. An exhausted budget makes
`file_dispute_inner` decline (`FreezeRefusalFiling::Declined`) instead of escalating, because
`escalate_exhausted` would write `NeedsHumanReview` while the writer still lives; the tick step retires the
writer, then calls `escalate_freeze_refusal` (the 4th refusal), and a failed escalation after retirement is
logged with the stage id. Approving the escalated stage in human review resets the respawn budget (`commands/stage/human_review.rs::handle_approve`) but not this tally.

**The verdict** is checked when recorded (`orchestrator/adjudication/verdict_freeze_refusal.rs`,
`RecordContext {work_dir, stage}`; the worktree is located only for an accept). Accept needs
`plan_patch.patches` on `contracts`, `harness` or `acceptance`, replayed in array order over a copy of the
stage's fields so each index reads as the apply reads it; an `acceptance` entry may only replace a format-check
criterion with another that sets no output expectation; a harness glob may match no production source and no
path the derived scaffold names; the entries replayed over the plan's own stage definition must leave a plan
`schema::validate` accepts after EACH entry (`plan::apply_amendment` validates per patch and never lints),
and the final plan adds no blocking `plan verify` lint compared with the unpatched one
(`verdict_freeze_plan.rs`). Reject needs `instructions` for the next writer. Needs-more-evidence needs a
question; the writer answers in `loom memory note` and freezes again, and a refusal of that freeze is a new
filing, so the budget bounds the exchange. The briefing (`prompt/freeze_refusal.rs`,
`freeze_refusal_evidence.rs`) re-derives the change-set check from `changes::special_files`,
`collection::freeze_scaffold` and `changes::changed_paths` so the judge sees every changed path classified.

**Apply** (`orchestrator/adjudication/apply_freeze_refusal.rs`): the writer is retired first. Each accepted
patch is one amendment applied in order with dispute id `<dispute>.<k>`, so a retried apply skips what an
earlier attempt applied; at the per-stage amendment cap (default 10, `plan/amendment.rs`) `amend_plan`
escalates and nothing more applies. A `harness` patch value is a bare glob, never YAML (`**/x.json` reads as an
alias, `a #1` loses its tail); every other field takes a YAML body. Every verdict re-queues the stage, held
while a sibling dispute is unanswered, for a fresh writer on the same worktree: no freeze exists, so the
contract phase starts again and the signal carries the notice (`disputes/<stage>/feedback.md`). No freeze
record is read or written.

## Writer-Chosen Contract Details

The planner cannot know the test identifier, and often not the runner or directory, before the code exists, so the writer names them at freeze. `ContractSpec.test` is an optional hint. The writer passes `--test <contract-id>=<identifier>` to `loom stage contracts freeze` for every contract, and `--runner <contract-id>=<adapter>` or `--cwd <contract-id>=<dir>` only where the plan leaves `runner` or `cwd` unset. A planner-set `runner` or `cwd` still wins, and a writer flag for a planner-set value is refused.

- **Where it is kept.** The CLI relays the flags with the freeze request; the daemon saves them in `.loom/work/contracts/<stage>/choices.json` (`verify/contracts/choices.rs`, `stage_service/contracts_choices.rs::save_admitted`) and merges them across freezes, so a later freeze need not repeat them. A saved choice for a contract the plan no longer has, or for a field the plan now sets, is dropped before the merge, so an amendment never leaves a stale choice that refuses every later freeze. `FrozenContract` (`verify/contracts/store.rs`) records `test` beside `adapter` and `cwd`. Completion, the implementer's frozen-contracts table, `contracts show`, `contracts restore` and the adjudication prompts read the freeze record, never the plan, once a stage is frozen.
- **Validation.** `validate_choices` (`verify/contracts/choices_validate.rs`) refuses a `--test` that is blank, over 512 bytes, carries control characters or starts with `-`, one holding `;` for any adapter (whitespace too for sbt), and one given for a contract with no adapter; the format rules apply to a writer-chosen value only, never to the plan's hint. The CLI runs it over the merged choices before it relays a freeze and refuses locally, so a flag mistake costs no dispute; the daemon validates again, and a refusal only the daemon finds is filed as a freeze-refusal dispute. The daemon saves the untrimmed wire values it validated trimmed (open suggestion in [contract-autonomy-followups](../concerns/contract-autonomy-followups.md)).
- **Trust rule for `--cwd`.** The directory must be an ancestor of the contract file inside the stage's `working_dir`, and the runner root marker detection finds there (for a JavaScript runner, a `package.json` of a package that runs it is enough) must exist at the stage's base commit, so a file the writer planted cannot move a run (see "Where a Contract Runs").
- **Duplicate freezes.** A freeze whose choices differ from those of a freeze job still pending for the same head and tree is refused by the CLI before it follows or relays anything; the request state records the choices it was sent with.
- **Still refused.** A contract its adapter selects no test for; `loom plan verify` keeps its runner and collection lints for planner-set values.

The freeze child checks the verification-policy binding on `load_stage` before it overlays the choices (`host_verify/freeze.rs`): `ensure_bound_stage` compares `effective_policy_hash`, which covers `stage.contracts`, while the runner hashes the plain stage record, so overlaying first makes every job with a writer choice fail with "verification policy changed".

## The Freeze Runs the Stage's Static Gates

The freeze runs every acceptance and `after_stage` criterion that is a pure check, not only the formatters (`verify/contracts/format_gate.rs`): the recognised formatters, the lint commands `cargo clippy`, `eslint`, `biome lint`, `biome check`, `ruff check`, `tsc --noEmit`, `go vet` and `golangci-lint run`, and simple `rg`/`grep` commands as `validation/base_tree.rs` parses them. A formatter check runs from `after_stage` as well as from `acceptance` (an `after_stage` check keeps its 30 s default). `runs_at_freeze` decides which run:

- the compiler-backed lints (`cargo clippy`, `go vet`, `golangci-lint run`) run only when every contract compiled (every outcome is `failed`), because a build failure stays an accepted red outcome (`verify/contracts/freeze.rs`);
- `tsc --noEmit` never runs at freeze: vitest transpiles without type-checking, so a red TypeScript contract that names a member the stage has not written still "compiles" and tsc would blame the writer's file for that member;
- `eslint`, `biome`, `ruff check`, the formatters and the `rg`/`grep` checks always run.

A pure check that fails and whose output names a file the writer wrote (a contract file, a harness file, or a file the freeze adds; `attribute_failure`) refuses the freeze back to the live writer session. An existing file the freeze changed only by a scaffold declaration loom derived is loom's edit, so a failure naming it is left to completion, as is a pure check that fails without naming a writer's file. `loom stage contracts freeze` waits for its host job the way `loom check` does, so the refusal reaches the writer as `Host job: failed` with the failing output and a "returned (n of 3)" line; the writer fixes its files and freezes again, in the same session. An interrupted or daemon-stopped freeze job of a waiting writer is returned the same way and counts toward the same limit.

A returned refusal becomes a `freeze-refusal` dispute (see "Refused Freezes Are Disputed") only on the third static refusal in one writer session (`STATIC_RETURN_LIMIT`, `verify/contracts/refusal/static_return.rs::record_static_refusal`) or when the writer stays quiet for 5 minutes after a returned one (`REFUSAL_QUIET_SECS`, `orchestrator/core/event_handler/freeze_refusal.rs`). A newer job that finds an unfiled, undeclined record of the same session keeps it and answers `Filed`; an older order answers `Superseded`. Every filed refusal's `Applied::FreezeRefused` message starts `filed as a freeze-refusal dispute:` and a returned one `returned to the contract writer (n of 3):`; the recorded problems stay unprefixed. The gate removes only its own writes after it runs (`host_verify/freeze_artefacts.rs`): a fixed tool-artefact list (`target/`, `.ruff_cache/`, `node_modules/.cache/`, `.eslintcache`, `Cargo.lock`, `*.tsbuildinfo`) plus the output-redirect targets of the gate commands, removed through `safe_fs` dirfd removal, so a gate write never breaks the freeze's tree binding.
