# Contract Phase

> Freeze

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

Contract phase = an `Executing` standard stage whose `StageSummary.contract_writer` is set, that is a
live writer works beside the stage session (`status/attention_model.rs::is_contract_phase`,
`status/data/collector.rs::live_contract_writer`; `models/stage/phases.rs` records the same phase). Static/compact: a magenta `contracts` tag
right after `[model]` (`render/graph.rs::stage_tags`), added to the legend while such a stage
exists. Live TUI: the activity cell reads `writing contract tests`, or once stale, `contract
writer idle <duration>` (`ui/tui/ledger/rows.rs`). Web dashboard (`web/src/lib/format.ts::isContractPhase`):
the graph node takes the contract tone in place of its status tone
(`graph/stage-node.tsx`, `toneClass("contract")`), so its rail, breathing glow, wash and hover
shadow turn purple and return to the executing tone when the writer is retired. The
node carries no `contracts` tag: node tags name stage types, and a contract-writing stage is a
standard stage. The state key adds a non-interactive `writing contracts` chip while such a stage
exists (`graph/state-key.tsx`), the legend lists `writing contract tests` under activity, the
stage-strip label reads `... · contract phase`, and a session of type `contract` reads
`contract writer` in the stage dialog (`sessionTypeLabel`). `web/src/api/schema.ts` must accept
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

The freeze resolves the run directory in its checkout of the base, while completion and the adjudication briefing resolve it in the stage worktree; a runner config an implementer adds can make them differ, and the recorded `cwd` wins at completion. The file is passed to the runner relative to that directory. The daemon records each contract's normalized `file` (relative to `working_dir`) and resolved `cwd` in `FrozenContract`. `store::recorded_cwd` trusts an entry only for the file it was recorded with: the entry with the contract's id and file, else any entry with its file (a renamed id keeps its cwd, so markers the agent plants cannot move it), else an entry with its id and no `file`. A contract re-pointed to another file gets no recorded cwd and falls to rules 3-5; so does an entry without `cwd`.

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
runs in `run_tick` before `retire_frozen_writers`, manual mode included, for each `Executing` v2
standard stage with contracts, nothing frozen and a writer named in `contract_session`. It files a daemon record at once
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

**Apply** (`orchestrator/adjudication/apply_freeze_refusal.rs`): both sessions of the stage are retired first. Each accepted
patch is one amendment applied in order with dispute id `<dispute>.<k>`, so a retried apply skips what an
earlier attempt applied; at the per-stage amendment cap (default 10, `plan/amendment.rs`) `amend_plan`
escalates and nothing more applies. A `harness` patch value is a bare glob, never YAML (`**/x.json` reads as an
alias, `a #1` loses its tail); every other field takes a YAML body. Every verdict re-queues the stage, held
while a sibling dispute is unanswered, and both agents start again on the same worktree: no freeze exists, so a fresh
writer is launched and its signal carries the notice (`disputes/<stage>/feedback.md`). No freeze
record is read or written.

## Writer-Chosen Contract Details

The planner cannot know the test identifier, and often not the runner or directory, before the code exists, so the writer names them at freeze. `ContractSpec.test` is an optional hint. The writer passes `--test <contract-id>=<identifier>` to `loom stage contracts freeze` for every contract, and `--runner <contract-id>=<adapter>` or `--cwd <contract-id>=<dir>` only where the plan leaves `runner` or `cwd` unset. A planner-set `runner` or `cwd` still wins, and a writer flag for a planner-set value is refused.

- **Where it is kept.** The CLI relays the flags with the freeze request; the daemon saves them in `.loom/work/contracts/<stage>/choices.json` (`verify/contracts/choices.rs`, `stage_service/contracts_choices.rs::save_admitted`) and merges them across freezes, so a later freeze need not repeat them. A saved choice for a contract the plan no longer has, or for a field the plan now sets, is dropped before the merge, so an amendment never leaves a stale choice that refuses every later freeze. `FrozenContract` (`verify/contracts/store.rs`) records `test` beside `adapter` and `cwd`. Completion, the implementer's frozen-contracts table, `contracts show`, `contracts restore` and the adjudication prompts read the freeze record, never the plan, once a stage is frozen.
- **Validation.** `validate_choices` (`verify/contracts/choices_validate.rs`) refuses a `--test` that is blank, over 512 bytes, carries control characters or starts with `-`, one holding `;` for any adapter (whitespace too for sbt), and one given for a contract with no adapter; the format rules apply to a writer-chosen value only, never to the plan's hint. The CLI runs it over the merged choices before it relays a freeze and refuses locally, so a flag mistake costs no dispute; the daemon validates again, and a refusal only the daemon finds is filed as a freeze-refusal dispute. The daemon saves the untrimmed wire values it validated trimmed (open suggestion in [contract-autonomy-followups](../concerns/contract-autonomy-followups.md)).
- **Trust rule for `--cwd`.** The directory must be an ancestor of the contract file inside the stage's `working_dir`, and the runner root marker detection finds there (for a JavaScript runner, a `package.json` of a package that runs it is enough) must exist at the stage's base commit, so a file the writer planted cannot move a run (see "Where a Contract Runs").
- **Duplicate freezes.** A freeze whose choices differ from those of a freeze job still pending for the same stage base and binding is refused by the CLI before it follows or relays anything; the request state records the choices it was sent with.
- **Still refused.** A contract its adapter selects no test for; `loom plan verify` keeps its runner and collection lints for planner-set values.

The freeze child checks the verification-policy binding on `load_stage` before it overlays the choices (`host_verify/freeze.rs`): `ensure_bound_stage` compares `effective_policy_hash`, which covers `stage.contracts`, while the runner hashes the plain stage record, so overlaying first makes every job with a writer choice fail with "verification policy changed".

## The Freeze Runs the Stage's Static Gates

The freeze runs every acceptance and `after_stage` criterion that is a pure check, not only the formatters (`verify/contracts/format_gate.rs`): the recognised formatters, the lint commands `cargo clippy`, `eslint`, `biome lint`, `biome check`, `ruff check`, `tsc --noEmit`, `go vet` and `golangci-lint run`, and simple `rg`/`grep` commands as `validation/base_tree.rs` parses them. A formatter check runs from `after_stage` as well as from `acceptance` (an `after_stage` check keeps its 30 s default). `runs_at_freeze` decides which run:

- the compiler-backed lints (`cargo clippy`, `go vet`, `golangci-lint run`) run only when every contract compiled (every outcome is `failed`), because a build failure stays an accepted red outcome (`verify/contracts/freeze.rs`);
- `tsc --noEmit` never runs at freeze: vitest transpiles without type-checking, so a red TypeScript contract that names a member the stage has not written still "compiles" and tsc would blame the writer's file for that member;
- `eslint`, `biome`, `ruff check`, the formatters and the `rg`/`grep` checks always run.

A pure check that fails and whose output names a file the writer wrote (a contract file, a harness file, or a file the freeze adds; `attribute_failure`) refuses the freeze back to the live writer session. An existing file the freeze changed only by a scaffold declaration loom derived is loom's edit, so a failure naming it is left to completion, as is a pure check that fails without naming a writer's file. `loom stage contracts freeze` waits for its host job the way `loom check` does, so the refusal reaches the writer as `Host job: failed` with the failing output and a "returned (n of 3)" line; the writer fixes its files and freezes again, in the same session. An interrupted or daemon-stopped freeze job of a waiting writer is returned the same way and counts toward the same limit.

A returned refusal becomes a `freeze-refusal` dispute (see "Refused Freezes Are Disputed") only on the third static refusal in one writer session (`STATIC_RETURN_LIMIT`, `verify/contracts/refusal/static_return.rs::record_static_refusal`) or when the writer stays quiet for 5 minutes after a returned one (`REFUSAL_QUIET_SECS`, `orchestrator/core/event_handler/freeze_refusal.rs`). A newer job that finds an unfiled, undeclined record of the same session keeps it and answers `Filed`; an older order answers `Superseded`. Every filed refusal's `Applied::FreezeRefused` message starts `filed as a freeze-refusal dispute:` and a returned one `returned to the contract writer (n of 3):`; the recorded problems stay unprefixed. The gate removes only its own writes after it runs (`host_verify/freeze_artefacts.rs`): a fixed tool-artefact list (`target/`, `.ruff_cache/`, `node_modules/.cache/`, `.eslintcache`, `Cargo.lock`, `*.tsbuildinfo`) plus the output-redirect targets of the gate commands, removed through `safe_fs` dirfd removal, so a gate write never breaks the freeze's tree binding.

## Contract Writer: A Companion Session Beside the Stage Session

A version 2 `standard` stage with `contracts` and no `freeze.json` runs two agents in one worktree from the
start: the `Stage` session (`stage.session`, tracked in `active_sessions`) and the `Contract` session
(`stage.unit_record.contract_session`, tracked in the daemon's second map `contract_sessions`;
`orchestrator/core/companion.rs`), launched after it. No implementer waits for the freeze. A frozen stage
starts the stage session alone. A writer is launched only when the stage has no live one (map or disk) and
the stage file says `Executing` or `WaitingForInput`. A launch that fails keeps the stage session, blocks
nothing and costs one attempt of `MAX_CONTRACT_RESPAWNS = 3` (`core/contract_budget.rs`); the tick retries.
The writer is a session, never a subagent: the relay hook drops control kinds from a subagent, only a
Contract session may send a freeze, and a sandbox write-deny is fixed per process, so a subagent writer
would let the stage session freeze contracts it shaped.

The writer gets the contract signal (`orchestrator/signals/contract.rs`): the contracts table, `harness`,
the scaffold edits, the knowledge brief and skills. It writes those files, every contract test must fail,
and it ends with the freeze subcommand, naming each contract's test
([Writer-Chosen Contract Details](#writer-chosen-contract-details)). It never commits or finishes the stage;
the idle-stop hook blocks an idle writer with no freeze recorded.

**Every reader of `stage.session` must handle the companion.** Adoption and its conflict escalation,
coherence repair (never re-link `stage.session` to the writer), relay-inbox, freeze and block ownership
(`matches_owner`: a Contract record through either pointer, every other kind through `stage.session`),
heartbeat (the writer writes `heartbeat/<stage>.contract.json`), exit, crash, hung, context ceiling,
takedowns, attach (the stage session while one lives), the test and subagent-watch verbs, and the daemon's
quiet test (`host_verify/submit_quiet_writers.rs` counts a live writer;
`orchestrator::coherence::contract_writer_runs` is the shared liveness predicate). The freeze retires the
writer alone; a handoff, stall, crash or dead stage session leaves the writer running; a park, block,
verdict or spent budget ends both. A writer at its context ceiling is continued by a fresh one, uncharged,
and its handoff never takes down the stage session (`Stage::ceiling_handoff_ends_turn`). A writer is held
in its freeze only by native units it owns; a stage session is held by every unit of the stage.

**A question from one agent does not park the other.** When the question hooks run with the writer's
`LOOM_SESSION_ID`, the stage record is unchanged and the marker `contracts/<stage>/writer-waiting` (content:
the session id) suppresses its hung detection. `WaitingForInput` therefore always means the stage session
waits, and a freeze or a retired writer never ends that wait.

The freeze is described under [The Freeze at the Stage Base](#the-freeze-at-the-stage-base) and the guards under [Guards, Verification and Session-Kind Filters](#guards-verification-and-session-kind-filters).

## The Freeze at the Stage Base

**Freeze** has two halves. The CLI pre-check (`commands/stage/contracts/freeze.rs`, in the writer's sandbox)
computes the binding (`freeze_digest`) of the writer's files: each contract file exists and the scaffold and
module chains are sound ([contract-collection](contract-collection.md)). Harness-glob matches are listed
honouring the worktree's `.gitignore`; an ignored match the stage base's own rules would not ignore, or a
nested repository that may hold a match, is refused (`verify/contracts/hidden_harness.rs`, judged with
`git check-ignore` over the base's `.gitignore` files in a private repository). Non-UTF-8 or
control-character paths are refused, never escaped.

The freeze request goes over the dispute-criteria transport. The daemon admits only the stage's Contract
session and queues a `Freeze` host job keyed by the **stage base** (the request's `head`) and the binding
(`tree_digest`), so implementers' edits and commits change neither value and a repeat call follows the
running job. The job (`host_verify/freeze.rs`) binds the contract and harness files of the worktree once
(bytes, executable bits, base harness files the writer deleted), lays them with loom's derived scaffold over
a kept checkout of the base (`host_verify/freeze_base.rs`, [stage-build-cache](stage-build-cache.md)), judges
scaffold and chains there, runs every contract there with the checkout's own cache, runs the format gate in
the worktree, and binds again. A bound file that moved in either place voids the run and returns it to the
writer. `Failed` passes; `Passed` and `NotSelected` are errors. **`build_failed` is an accepted red only
when no dependency of the stage is a standard stage** (`verify/contracts/freeze.rs::has_base`); behind such
a dependency it is refused, so every symbol a contract there names must exist in the earlier stage's
skeleton. Applying the job requires the binding to hold, copies the files under `contracts/<stage>/files/`,
syncs them, then writes `freeze.json`. A harness glob over a production file freezes it for the implementer
(cap 500 files, 64 MiB): keep harness globs on test-only files.

**Handover.** `contract_phase_event` (`orchestrator/monitor/detection.rs`) keys on `contract_session` and
raises `ContractPhaseFinished` (freeze exists) or `ContractSessionEnded` (writer died without one).
`ContractPhaseFinished` retires the writer and spawns nothing; manual mode polls no monitor, so its tick
calls `retire_frozen_writers` (`core/event_handler/contract_phase.rs`). A writer that ends unfrozen is
replaced under the budget, and a spent budget goes to `NeedsHumanReview`.

## Guards, Verification and Session-Kind Filters

**Commit and write guards.**

- Until the freeze record exists, a relayed stage commit touching a contract file or a `harness` path is
  refused; afterwards every touched frozen file must be what git stores for its frozen bytes, else it is
  refused and the daemon restores the frozen copy (`core/inbox_drain/commit_guard.rs`,
  `commit_guard_blob.rs`). It judges the request's `expected_head` and `expected_tree`, and compares blob
  content itself (raw, CRLF->LF, collapsed ident, LFS pointer), running no filter or attribute, so a custom
  clean filter on a contract file is refused.
- The stage session's settings deny it writes to those paths
  (`sandbox/control_surfaces/session_denies_contracts.rs`, whose module doc tabulates what each writer is
  and is not denied). Not covered: a path missing at spawn (Bash), non-literal harness globs, bracket
  paths, Codex and agy units. The commit guard is the enforcement there.
- The check of an unfrozen stage reports the contracts as not frozen and fails. Residuals:
  [contract-autonomy-followups](../concerns/contract-autonomy-followups.md).

**Verification of the frozen set** (`verify/contracts/completion.rs`) requires `freeze.json`, every frozen
file's sha256 unchanged, the chain check of every Rust contract against the implementer's tree and each
contract `Passed`; `NotSelected` fails. The contracts `show` and `restore` verbs print the record and copy
frozen content back.

**Session-kind filters.** A filter keyed on `SessionType::Stage` must say what it does for `Contract`:
`orchestrator/coherence.rs` (`is_worker_session_type`), `core/session_adoption.rs`,
`launch/wrapper.rs::kind_env`, `status/render/graph.rs`, `self_service.rs`, `relay/matrix.rs` (Contract sends
what Stage does except disputes and verdicts, plus the freeze request, which only Contract may send), and
`loom-hooks/_relay_kinds.sh::relay_kind_at`. A watchdog widened to a new session kind must check its
helper's own `session_type` filter.
