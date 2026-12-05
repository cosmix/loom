# Plan: Stage throughput

Implements: none

## Overview

One stage of a hosted-planner plan took about 5.9 hours for five units, 159 files and 17
contracts. Its transcripts and artifacts place the time in five loom defects, none specific to
that project: fixes routed back to cold codex jobs, one unit built as serial codex slices behind
wave barriers, verification passes run one after the other at the end, completion blockers that
surfaced one at a time (each dispute replacing the session), and a hook refusal on a help call.

This plan removes each one. Contracts run from their package root and the freeze refuses a red
that only proves a wrong run directory. The static completion gates run on demand and ahead of
acceptance. A review round can cover a finished unit while others are still being written. A
session that waits for its verdict continues with it. Codex units chain in the daemon, leave a
report when they time out, run at effort high and never take fix work. `loom plan verify` warns
on an oversized stage, and the relay guard lets a help call through. The orchestration doctrine
also tells a session to take its context from the knowledge index, `loom knowledge context` and
`loom map`, and to hand codebase exploration to haiku or sonnet subagents: reading in volume is
work for the cheaper tiers, and an opus or fable session reads their conclusions.

## Where the time went

Measured from the stage's session transcripts, native-worker records, review rounds and dispute
records. Minutes count from the start of the contract session.

| Window | Minutes | What ran | Defect |
| --- | --- | --- | --- |
| 0-25 | 25 | contract session | three web contracts frozen with run directory `.`, where they cannot run |
| 27-137 | 110 | 18 codex jobs in 6 waves | one unit ran as five serial cold jobs (79 min); each wave waited for its slowest job; effort xhigh |
| 137-193 | 56 | tests, a tree-editing mutation pass (35), logic probe (13) | serial passes; the first review started at minute 193 and found 7 major defects |
| 193-305 | 112 | 4 review rounds (14 min of review), 8 codex fix jobs | each fix a cold job; one hit the 1500 s deadline and returned nothing |
| 305-352 | 47 | contract trial, 3 disputes, 3 fresh sessions, completion | the run-directory defect, a frozen file over the commit hook's size limit, 3 test-integrity events and a wiring gap, found one after the other |

## Goals

- Each defect above has a mechanical fix where one exists, and doctrine only where the choice
  belongs to an agent or a plan author.
- General loom behaviour for any project, language and runner on Linux and macOS. Nothing
  depends on this repository's layout.
- Every new command, flag, state and refusal is reached from its entry point and pinned by a
  contract that rejects a named wrong implementation.
- Non-goals: backwards compatibility or migrations (loom is unreleased); new configuration
  keys; a dispute request that carries several kinds (sibling filings already exist, Decision
  6); codex thread resume across invocations (Decision 7); running the repository's commit hook
  at freeze (Decision 15 and "Options rejected").
- Implementers: Claude only. Haiku takes pieces whose brief settles every decision, sonnet takes
  mainstream development, opus takes the two state-machine changes (verdict apply, the native
  worker chain). A failed piece moves up the escalation ladder.

## Run order and sibling plans

This plan is grounded on `main` at `75885b874`. It runs directly after the plans in flight
(the hosted-rooms plan among them writes `loom/src/plan_server/**`, `loom/src/plan_session/**`
and `web/**`, none of which this plan touches) and before the two pending plans
`doc/plans/PLAN-live-test-lane.md` and `doc/plans/PLAN-autonomous-recovery.md`; the operator
confirmed this order. Both of those edit files this plan also edits (the dispute models and
adjudication modules, the completion host job, the stage commands, the plan-writer and
orchestration skills) and were written against a tree without it. Each carries a stop notice
under its title that lists what this plan changes beneath it, and a `before_stage` check on its
first stages that fails until the plan is re-grounded and the notice is replaced by the line
`Re-grounded after stage-throughput: <merge commit>`. The `knowledge-distill` stage of this
plan leaves those notices in place: re-grounding is a separate task.

The plan runs under the loom it repairs. Its own stages therefore follow the rules the repairs
will enforce: every contract is a cargo test reached through plain `mod` items, every frozen
file is written inside the commit hook's limits, wiring patterns name an unqualified function,
no stage carries more than 10 contracts, fixes go to Claude workers, and each stage states its
critical-path estimate.

## Decisions

**1. A contract runs from its package root.** `resolve_run` picks the run directory in this
order: the plan's or the writer's `cwd`, the recorded cwd, the nearest ancestor holding one of
the adapter's `run_root_markers`, the nearest ancestor that project detection reports as a
package whose runner is this adapter, then the stage `working_dir`. The fourth step is new, and
the writer's `--cwd` is accepted for such a package root. It applies to the adapters whose root
marker is not the package manifest (the JS runners) and reads one directory, with no scan.
Vitest's markers stay: a `vite.config.*` alone marks nothing, because an app has one whether or
not it runs tests.

**2. The freeze refuses a red that only proves the run directory is wrong.** A failing run whose
output shows that a bare package specifier could not be resolved is an environment failure for
the JS adapters. A relative import that does not resolve stays an accepted red.

**3. The vitest filter accepts either title separator.** The language skill documents the `test`
value as titles joined by single spaces. The installed vitest (5.1.0) joins them with ` > `
(`getFullName(task, separator = " > ")`), so such a value selected nothing. The adapter builds a
pattern that matches both joins.

**4. Static gates run on demand and first.** `loom check <stage-id> --static` runs the gates
that read the tree and run no criterion command, at any time. It runs in the calling process,
submits no host job and relays nothing, so the one-full-check rule does not apply to it.
`loom stage complete` runs the same gates before acceptance and fails at once on a gap.
`artifacts` stay after acceptance, because a build can produce them; a `wiring` entry whose
source file does not exist yet is deferred the same way.

**5. A review round can cover part of the change.** A `scope:` list in the `loom-review` block
makes a scoped round: recorded when its own files did not change under the reviewer, its
findings open like any other, never enough for the review gate.

**6. A session that waits for its verdict keeps running.** `loom stage verdict <stage-id> --wait
<secs>` blocks until every open dispute of the stage has an applied verdict and prints the
rulings, the feedback and what was amended. One call waits at most 540 s (a session's shell
tool ends a command at 600 s) and is run again while it prints `pending`. The lease is an
exclusive `flock` on a file in the session's scratch directory: the kernel drops it when the
holder exits, so a dead or idle session cannot hold one. The daemon keeps a live session that
holds the lease and moves the stage back to `Executing`; a session that ended its turn is
replaced as today, so no idle session with stale criteria is ever adopted. A verdict that lets
the daemon complete the stage without a session, or that escalates, still does so, and the kept
session is retired under the same dispute claim. Several disputes may be filed before
waiting: the stage already holds more than one unanswered dispute and judges them in order, so
no request type that mixes kinds is added.

**7. Codex units chain in the daemon, and a timeout leaves a report.** `--after codex:<unit>`
queues a unit behind predecessors the same session already admitted (so no cycle can form); the
daemon starts it once, when each of them succeeded and released ownership, and cancels it when
one did not. A queued unit holds no slot of the six-unit cap. At the deadline the worker asks the same thread for one bounded hand-off turn and
stores the answer as the unit's report. Thread resume across invocations is left out: a job's
context budget is sized per job, a cold job costs about 23,000 tokens, and the chain removes the
orchestrator turn and the wave barrier that the measured time came from.

**8. Codex runs at effort high.** `xhigh` stays available for a unit the plan marks as
algorithmically hard. The sizing numbers in the doctrine describe effort high and were being
applied at twice their time.

**9. Fixes never return to codex.** A failing test, a failed criterion or a review finding in
codex-written code goes to a Claude fix worker. A codex start is refused once the stage has an
unscoped review round.

**10. `loom plan verify` warns on an oversized stage.** More than 16 contracts on a `standard`
stage draws a warning. Measured with a script over the 160 contract-carrying standard stages of
this repository's plans: median 7, 90th percentile 17, maximum 29; the slow stage had 17. The
warning fails `--strict`, so an author splits the stage or lowers the count.

**11. The relay guard ignores a help request.** A relayed loom command whose arguments hold
`--help` or `-h` with no flag before it prints help and relays nothing. The same holds for
`loom check --static`.

**12. Doctrine follows the code, in one stage.** The template and the orchestration skill are
pinned byte for byte across surfaces and both sit at their byte caps (20,499 of 20,500 and
23,174 of 23,177), so one worker of one stage owns every doctrine surface.

**13. The logic probe starts when its files are finished**, with a snapshot of the files in its
scope, while workers on other files may still be out.

**14. No tree-editing pass on the critical path.** The plan-writer doctrine tells authors not to
prescribe a pass that edits and restores the tree across a stage. That pass exists in no loom
doctrine today; it came from a plan.

**15. The contract writer is told about the commit hook**, so frozen files are written inside
its limits.

**16. Stage sizing counts wall-clock time**: the slowest worker chain, the probe, one review
round and its fixes. Past 90 minutes the stage is split or says why it cannot be.

**17. The orchestrator takes context from knowledge and the graph, and delegates
exploration.** The orchestration skill's session-start rule names, in order: the Knowledge
Brief; the project's knowledge `INDEX.md` when it has one (`doc/loom/knowledge/INDEX.md` unless
the project configures another docs root); `loom knowledge context --query` for a specific
question; `loom map` to locate code before opening a file. Exploration beyond one graph lookup
or one ranged read always goes to an `Explore` subagent with a concrete question and a bounded
report, haiku for locating and sonnet for reading behaviour, both at effort high. A main session
on opus or fable never sweeps the codebase itself: high-volume reading belongs to the cheaper,
faster tiers, and the expensive tier reads conclusions with `file:line` evidence. This adds text
to a skill that sits at its byte cap, so the cap rises by the bytes added, with the reason in
the constant's doc comment.

### Options rejected

- **Running the repository's commit hook at freeze.** The hook needs a staged index and may
  rewrite files; the host job has read-only git metadata, and before the implementation exists a
  hook that compiles fails for reasons the writer cannot fix. Decision 15 tells the writer;
  Decision 6 makes the later replacement dispute cost about a minute.
- **Accepting a contract replacement without a judge when its assertions are unchanged.** A
  replacement can keep every assertion and change the setup so that the assertions hold for a
  wrong implementation.
- **Reordering completion so that every gate runs before acceptance.** `artifacts` can be build
  products, so only the source-reading gates move.
- **Returning from `loom subagents watch` when any worker finishes.** Each return costs an
  orchestrator turn over a growing context, and the single-watch rule exists because re-armed
  waits lost workers. The chain moves the ordering into the daemon.

## Execution

```mermaid
graph LR
  EG[early-gates] & VP[verdict-in-place] & CL[codex-lane] --> DO[doctrine]
  DO --> IV[integration-verify] --> KD[knowledge-distill]
```

Knowledge already describes this repository and `loom knowledge sync` runs clean, so the plan
has no bootstrap stage. Worker tables, file lists and contracts live in the YAML, which is
authoritative where prose and YAML differ. Each stage's contract session reads the stage's
contract sheet under `doc/plans/briefs/stage-throughput/`.

### early-gates (Decisions 1-5)

Three sonnet workers on disjoint files: the contract run directory with the freeze refusal and
the vitest filter; the static gates as a check mode and as the first step of completion; scoped
review rounds. Necessity: Q4 (with either of the other two implementation stages it passes
500,000 tokens: 64 files here, two opus state-machine changes there) and no shared file with
them, so it runs beside them. Critical path about 75 minutes: `static-gates` about 40, the
probe 10, one review round and its fixes 25.

Risk walk: untrusted input (`scope-path-outside-worktree-is-malformed`); paths
(`package-root-run-dir`); external data (`vitest-title-either-join`,
`freeze-refuses-unresolved-package` and `relative-import-stays-red`, with fixtures copied from
the installed runner); reachability (`completion-stops-before-acceptance` drives the host job,
`static-check-lists-wiring-gap` the report the command prints, and an `after_stage` check reads
the built binary's help); check-then-use (`scoped-round-refused-on-scope-edit`,
`scoped-round-survives-other-edits`, `scoped-round-never-satisfies-gate`). Process volume,
configuration and lifecycle do not apply: the stage spawns nothing new and adds no setting.

### verdict-in-place (Decision 6)

One opus worker on the daemon side (the lease, the new transition, the keep-or-retire choice at
verdict apply, the signal refresh) and one sonnet worker on the command. Necessity: Q4, as
above; its files are disjoint from the other two. Critical path about 85 minutes: `resume`
about 50, the probe 10, review and fixes 25.

Risk walk: paths and symlinks (`symlinked-lease-is-refused`); lifecycle and concurrency
(`waiting-session-survives-its-verdict`, `session-without-lease-is-retired`,
`sibling-dispute-holds-the-stage`, `held-verdict-retires-kept-session`,
`dead-holder-lease-is-free`); reachability (`verdict-wait-prints-amendments` drives the
command's own entry function, and an `after_stage` check reads the binary's help);
check-then-use (`verdict-wait-refused-with-worker-out`: the worker check and the lease are
taken under one lock). Untrusted input is the stage id, which the existing id validator covers.
The `after_stage` check lists the subcommand; the `--wait` flag is pinned by the command's own
parse tests.

Destructive path: retiring a session kills a process. The change removes kills and adds none;
the two paths that still kill a kept session (a held verdict, an escalation) kill it under the
dispute claim, as today's retirement does.

### codex-lane (Decision 7)

One opus worker on the queued state and the daemon's chain, one sonnet worker on the deadline
hand-off turn, one sonnet worker on the CLI, the watch and the command guard. Necessity: Q4;
its files are disjoint from the other two. Critical path about 85 minutes: `chain` about 50,
the probe 10, review and fixes 25.

Risk walk: untrusted input (`unsafe-predecessor-id-refused`, `unknown-predecessor-refused`);
lifecycle and concurrency (`queued-unit-starts-after-success`, `queued-unit-starts-once`,
`queued-unit-cancelled-on-timeout`, `queued-unit-holds-no-slot`, `handoff-turn-is-bounded`);
admission's own tests pin the six-unit refusal with queued units present;
external data (`timeout-leaves-a-report`: the app-server's turn events, taken from the schema
the installed codex generates); reachability (`watch-waits-through-queued` runs the binary).

No codex runs in this plan. The stage changes the codex lane and proves it with stand-in
programs and scripted peers, as the existing native-worker tests do.

### doctrine (Decisions 8-17, and the text for 1-7)

One sonnet worker owns every doctrine surface and its pin tests; a haiku worker adds the relay
guard's exemptions from a brief that gives the code; a sonnet worker adds the plan-verify lint
and the codex start refusal. Necessity: Q1 (its text names commands the three earlier stages
add, its start refusal calls `has_unscoped_round` from `early-gates`, and it edits
`commands/subagents/native_start.rs` after `codex-lane`) and Q2 (those stages would otherwise
each edit the template and the skills, which are pinned byte for byte). Critical path about 60
minutes: `doctrine-text` about 35, review and fixes 25.

Risk walk: untrusted input (`flag-before-help-still-relays`: a shell command line);
configuration propagation (`codex-effort-is-high`: the constant reaches the signal text);
reachability (`codex-start-refused-after-review` and `codex-start-admitted-after-scoped-round`
drive the start command's entry function; `help-call-is-not-a-relay` and
`static-check-is-not-a-relay` drive the guard's `check`); rule scope (`oversized-stage-warns`
at 16 and 17). The remaining contracts pin doctrine text that sessions act on
(`signals-name-the-verdict-wait`, `session-start-names-knowledge-and-delegation`).

### integration-verify and knowledge-distill

The standard bookends: the full suite, lint and docs on the merged tree with reviewers on the
session-survival handshake, the chain's exactly-once start and the agreement of doctrine with
the commands; then curation of the stage memories into knowledge and the README.

After the plan merges, the operator reinstalls loom's assets (the template, skills and agents
are embedded in the binary and copied by `loom install-assets`), so that sessions read the new
doctrine.

## Environment inventory

- Every criterion runs in the daemon's confined host job: no network, a private `/tmp`, the
  worktree writable. The commands are `cargo build`, `cargo test` with module or target
  filters, `cargo clippy`, `cargo fmt --check`, one shell test of the hooks and
  `markdownlint-cli2` from `web/node_modules` (the plan's `provision` entry installs it).
- New tests that need a facility the confinement may refuse (bubblewrap for a host job, a
  process tree, `flock` on a read-only path) guard themselves as
  `doc/loom/knowledge/conventions/host-job-test-guards.md` describes.
- No codex, no network service and no credential is used by any stage.
- macOS: the lease uses `flock`, which both platforms provide; the read-only dispute lock may
  be refused by the macOS sandbox, in which case the wait proceeds without it (recorded as a
  residual risk in the `verdict-wait` brief).

## Residual items

- A contract trial (`loom check --contracts --replacement`) still runs every contract uncached.
- The web dashboard shows a queued codex unit as running until it starts
  (`web/src/lib/codex-jobs.ts` is outside this plan).
- The legacy codex forwarder lane is not covered by the start refusal of Decision 9.

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  ratchet_files:
    - loom/maintainability-baseline.txt
    - doc/loom/knowledge/check-baseline.txt
  provision:
    - working_dir: "web"
      command: "test ! -e .npmrc && test ! -L .npmrc && bun install --frozen-lockfile --ignore-scripts --backend=copyfile --config=/dev/null"
  sandbox:
    enabled: true
    auto_allow: true
    filesystem:
      deny_read:
        ["~/.ssh/**", "~/.aws/**", "~/.config/gcloud/**", "~/.gnupg/**"]
    network:
      allowed_domains:
        [
          "crates.io",
          "index.crates.io",
          "static.crates.io",
          "registry.npmjs.org",
        ]
      allow_local_binding: false
      allow_unix_sockets: []
  stages:
    - id: early-gates
      name: "Contract run roots, static gates and scoped review rounds"
      summary: "Contracts run from their package root and the freeze refuses a red that only proves a wrong run directory; loom check --static and loom stage complete report wiring, reachability and integrity gaps before any acceptance command runs; a review round can cover a finished part of the change."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["claude"]
      subagent_timeout_secs: 1200
      working_dir: "loom"
      dependencies: []
      description: |
        Build stage early-gates of doc/plans/PLAN-stage-throughput.md (IN_PROGRESS-PLAN-stage-throughput.md once running): Decisions 1-5. Read doc/plans/briefs/stage-throughput/common.md first.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is loom/; YAML paths are package-relative; brief paths are repo-relative. Locate every seam with loom map --outline / --find-all before briefing; line numbers in briefs are advisory.
        PUBLIC SURFACE: doc/plans/briefs/stage-throughput/early-gates/contracts.md. The contract session reads it before writing a test: per contract it gives the file, the libtest path, the plain mod line, the items called with their paths and visibility, the fixture recipe and the wrong implementation. Contract files are declared with plain mod items only (never #[path]) and import only crate-visible items; a helper private to a #[path]-declared test module is copied into the contract file. Frozen files pass through the commit hook: cargo fmt them, functions under 50 lines, files under 400.
        WAVE: one wave, ONE message, three workers on DISJOINT files. Spawn BY AGENT TYPE (sonnet rows loom-software-engineer), each with a short fixed prompt plus "Read doc/plans/briefs/stage-throughput/common.md and your brief <path> in full before anything else." Workers NEVER spawn subagents. Wait with one loom subagents watch.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | run-root | Run directory, freeze refusal, vitest filter (D1-D3) | sonnet | src/verify/contracts/run_dir.rs; src/verify/contracts/run_dir_tests.rs; src/verify/contracts/choices_validate.rs; src/verify/contracts/choices_tests.rs; src/verify/contracts/freeze.rs; src/verify/contracts/freeze/prepared.rs; src/verify/contracts/freeze_unresolved_guard_tests.rs; src/verify/contracts/mod.rs; src/skills/project.rs; src/testrun/mod.rs; src/testrun/command.rs; src/testrun/unresolved.rs; src/testrun/adapters/vitest.rs | common.md | doc/plans/briefs/stage-throughput/early-gates/run-root.md |
        | static-gates | Static check mode and completion order (D4) | sonnet | src/verify/completion/static_gates.rs; src/verify/completion/static_gates_tests.rs; src/verify/completion/mod.rs; src/verify/goal_backward/static_gaps.rs; src/verify/goal_backward/mod.rs; src/verify/goal_backward/plan.rs; src/commands/verify_static.rs; src/commands/verify_static_tests.rs; src/commands/verify.rs; src/commands/verify_selection.rs; src/commands/verify_relay.rs; src/commands/verify_timing.rs; src/host_verify/child_complete.rs; src/host_verify/mod.rs; src/host_verify/tests_child_base.rs; src/host_verify/tests_child_complete_static_clean.rs; src/commands/stage/complete_pipeline.rs | common.md | doc/plans/briefs/stage-throughput/early-gates/static-gates.md |
        | scoped-rounds | Scoped review rounds (D5) | sonnet | src/verify/review/store.rs; src/verify/review/store_scope.rs; src/verify/review/report.rs; src/verify/review/gate.rs; src/verify/review/store_tests.rs; src/verify/review/gate_base_move_tests.rs; src/commands/hook/review_harvest.rs; src/commands/hook/review_harvest_scope.rs; src/commands/hook/review_harvest_journal.rs; src/commands/hook/review_harvest_tests.rs; src/commands/hook/reviewer_model.rs; src/commands/stage/review_status.rs; src/commands/stage/review_status_tests.rs; src/commands/verify_timing_tests.rs; src/host_verify/tests_complete_support.rs; src/daemon/server/observer_tests.rs; src/daemon/server/dispute_kinds_tests.rs; src/commands/usage/run_evidence_tests.rs; src/orchestrator/adjudication/apply_kinds_tests.rs; tests/check_timing_contracts.rs; tests/usage_evidence_contracts/support.rs; tests/adjudication_e2e/kinds.rs | common.md | doc/plans/briefs/stage-throughput/early-gates/scoped-rounds.md |

        ORDER INSIDE THE WAVE: scoped-rounds adds crate::verify::review::store::has_unscoped_round(work_dir, stage_id) -> Result<bool> as its first step; static-gates switches verify_timing's round_recorded to it as its last step and reports instead of adding it when it is missing. The mod lines the contract session added (src/commands/mod.rs, src/commands/hook/mod.rs, src/verify/review/mod.rs, src/verify/contracts/mod.rs, src/testrun/mod.rs, src/host_verify/mod.rs) stay. A compile error in a file no row owns goes to the row whose change caused it; record the file in loom memory.
        INVARIANTS: a scoped round never satisfies the review gate and never counts as the recorded round of the one-full-check rule; a round is recorded only when every file it covers is byte-identical between the reviewer's start and its stop; the static gates run no criterion command and record no certified pass; a contract's run directory is inside the worktree and an ancestor of the contract file.
        INTEGRITY: ReviewRound gains a field, so literals in existing tests change (the scoped-rounds row lists the files). After the final review, file the events in ONE loom stage dispute-integrity early-gates with the ids from loom stage review integrity early-gates, reason "ReviewRound gained scope (plan Decision 5)".
        AFTER THE WAVE: cargo fmt --all; compile once; the logic probe with the INVARIANTS line; the review rounds (one reviewer; all findings of a round to ONE loom-software-engineer fix worker) with one loom check early-gates beside the final review. CRITICAL PATH: about 75 minutes.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too), including every symbol that moved and a stale-knowledge note for each knowledge section the change contradicts; NEVER loom knowledge; NEVER Claude Code auto-memory.
      files:
        - "src/verify/contracts/**"
        - "src/verify/completion/**"
        - "src/verify/goal_backward/**"
        - "src/verify/review/**"
        - "src/testrun/**"
        - "src/skills/project.rs"
        - "src/commands/mod.rs"
        - "src/commands/verify.rs"
        - "src/commands/verify_static.rs"
        - "src/commands/verify_static_contract_tests.rs"
        - "src/commands/verify_static_tests.rs"
        - "src/commands/verify_selection.rs"
        - "src/commands/verify_relay.rs"
        - "src/commands/verify_timing.rs"
        - "src/commands/verify_timing_tests.rs"
        - "src/commands/hook/**"
        - "src/commands/stage/complete_pipeline.rs"
        - "src/commands/stage/review_status.rs"
        - "src/commands/stage/review_status_tests.rs"
        - "src/commands/usage/run_evidence_tests.rs"
        - "src/host_verify/**"
        - "src/daemon/server/observer_tests.rs"
        - "src/daemon/server/dispute_kinds_tests.rs"
        - "src/orchestrator/adjudication/apply_kinds_tests.rs"
        - "tests/check_timing_contracts.rs"
        - "tests/usage_evidence_contracts/support.rs"
        - "tests/adjudication_e2e/kinds.rs"
      before_stage:
        - command: "rg -qF 'pub fn resolve_run(' src/verify/contracts/run_dir.rs"
          description: "the run directory resolver this stage extends is where the briefs place it"
      after_stage:
        - command: "target/debug/loom check --help | rg -qF -- '--static'"
          description: "the built binary offers loom check --static"
      acceptance:
        - command: "cargo build --all-targets"
          timeout_secs: 1800
        - command: "cargo test --lib verify::contracts::"
          timeout_secs: 1200
        - "cargo test --lib testrun::"
        - "cargo test --lib skills::project"
        - "cargo test --lib verify::completion::"
        - "cargo test --lib verify::goal_backward::"
        - "cargo test --lib verify::review::"
        - "cargo test --lib commands::verify"
        - "cargo test --lib commands::verify_static_contract_tests"
        - "cargo test --lib commands::hook::"
        - "cargo test --lib commands::stage::"
        - "cargo test --lib host_verify::"
        - "cargo test --test check_timing_contracts"
        - "cargo test --test completion_gates_contracts"
        - "cargo test --test maintainability"
        - command: "cargo clippy --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --check"
      wiring:
        - source: "src/host_verify/child_complete.rs"
          pattern: "run_static"
          description: "completion runs the static gates before acceptance"
        - source: "src/verify/contracts/run_dir.rs"
          pattern: "package_runner_in"
          description: "the run directory falls back to the package that owns the runner"
        - source: "src/testrun/adapters/vitest.rs"
          pattern: "exact_title_regex"
          description: "the vitest adapter builds its filter from the title pattern"
        - source: "src/commands/verify_timing.rs"
          pattern: "has_unscoped_round"
          description: "the one-full-check rule counts unscoped rounds only"
      contracts:
        - id: package-root-run-dir
          file: src/verify/contracts/run_dir_package_contract_tests.rs
          test: verify::contracts::run_dir_package_contract_tests::a_vitest_contract_runs_from_its_package_root
          scenario: "a TempDir worktree holding web/package.json that names vitest as its test runner, web/vite.config.ts, no vitest.config.* and no root package.json; resolve_run for the contract file web/src/a.test.ts with the vitest adapter, no cwd and stage working_dir '.'"
          rejects: "a resolver that falls back to the stage working_dir, so the contract runs from the worktree root where the package's dependencies do not resolve"
        - id: freeze-refuses-unresolved-package
          file: src/verify/contracts/freeze_unresolved_contract_tests.rs
          test: verify::contracts::freeze_unresolved_contract_tests::an_unresolved_bare_package_is_refused
          scenario: "judge_prepared_result_at for a vitest contract and a failing run whose output is the runner's own message for an unresolved bare package, with run directory '.'"
          rejects: "a freeze that takes any failing run as red, including one that fails only because the run directory holds no node_modules"
        - id: relative-import-stays-red
          file: src/verify/contracts/freeze_unresolved_contract_tests.rs
          test: verify::contracts::freeze_unresolved_contract_tests::an_unresolved_relative_import_stays_an_accepted_red
          scenario: "the same call with a failing run whose output is the runner's message for an unresolved relative import such as ./rooms"
          rejects: "a refusal keyed on the words of the message alone, which refuses every contract written before its implementation exists"
        - id: vitest-title-either-join
          file: src/testrun/vitest_title_contract_tests.rs
          test: testrun::vitest_title_contract_tests::a_test_written_with_spaces_selects_both_title_joins
          scenario: "single_test_command for the test value 'ChatPanel rooms shows the queue'; the -t pattern is compiled with the regex crate and matched against 'ChatPanel > rooms > shows the queue', 'ChatPanel rooms shows the queue' and 'ChatPanel rooms shows the queue twice'"
          rejects: "a pattern that escapes the value verbatim, which selects nothing on a vitest that joins titles with ' > ', or an unanchored one that also selects the longer title"
        - id: static-check-lists-wiring-gap
          file: src/commands/verify_static_contract_tests.rs
          test: commands::verify_static_contract_tests::the_static_check_reports_the_wiring_gap_and_runs_no_criterion
          scenario: "the tests_complete_support fixture with a plan whose stage has one wiring entry that matches no line and one acceptance command that creates a sentinel file; the static report for that stage"
          rejects: "a static mode that runs the criteria (the sentinel exists afterwards) or reports the stage clean"
        - id: completion-stops-before-acceptance
          file: src/host_verify/tests_child_complete_static.rs
          test: host_verify::tests_child_complete_static::static_gaps_stop_completion_before_acceptance
          scenario: "the same fixture run as a Complete host job through child::run_job, with no confinement guard: the static phase ends the run before any confined command starts"
          rejects: "a completion that runs acceptance first and names the wiring gap only afterwards: the sentinel exists, or the result error is not 'acceptance not run: fix the static gaps first'"
        - id: scoped-round-survives-other-edits
          file: src/commands/hook/review_harvest_scoped_contract_tests.rs
          test: commands::hook::review_harvest_scoped_contract_tests::a_scoped_round_is_recorded_when_another_file_changed
          scenario: "a version 2 stage with two changed files and a reviewer start recorded; the file outside the scope is edited; the reviewer's loom-review block lists the other file under scope; harvest"
          rejects: "a harvest that refuses every round once the whole-change fingerprint moved, so no review can run while a worker still writes other files"
        - id: scoped-round-refused-on-scope-edit
          file: src/commands/hook/review_harvest_scoped_contract_tests.rs
          test: commands::hook::review_harvest_scoped_contract_tests::a_scoped_round_is_refused_when_a_scope_file_changed
          scenario: "the same start; the file the scope lists is edited before the reviewer stops; harvest; then the file is restored while the other edit stays; harvest again"
          rejects: "a harvest that records a scoped round without comparing its own files, so a review of superseded code counts, or one that still refuses after the scope files are back to what the reviewer read"
        - id: scope-path-outside-worktree-is-malformed
          file: src/commands/hook/review_harvest_scoped_contract_tests.rs
          test: commands::hook::review_harvest_scoped_contract_tests::a_scope_path_leaving_the_worktree_makes_the_round_malformed
          scenario: "a loom-review block whose scope lists ../outside.rs; harvest"
          rejects: "a scope taken as given, which lets a round claim a file outside the worktree"
        - id: scoped-round-never-satisfies-gate
          file: src/verify/review/gate_scoped_contract_tests.rs
          test: verify::review::gate_scoped_contract_tests::a_clean_scoped_round_does_not_satisfy_the_gate
          scenario: "a version 2 stage whose only recorded round is scoped, matches the tree and has no open finding; gate::check with the current fingerprint"
          rejects: "a gate that takes the newest round whatever its scope, so a stage completes with files no reviewer saw"

    - id: verdict-in-place
      name: "A waiting session continues with its verdict"
      summary: "A session that files its disputes and runs loom stage verdict --wait is kept alive, sees the rulings and amended criteria, and continues in the same context; a session that ends its turn is replaced as before."
      stage_type: standard
      skills: ["loom-rust", "loom-concurrency", "loom-security-audit"]
      implementers: ["claude"]
      subagent_timeout_secs: 1200
      working_dir: "loom"
      dependencies: []
      description: |
        Build stage verdict-in-place of doc/plans/PLAN-stage-throughput.md (IN_PROGRESS-PLAN-stage-throughput.md once running): Decision 6. Read doc/plans/briefs/stage-throughput/common.md first.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is loom/; YAML paths are package-relative; brief paths are repo-relative. Locate every seam with loom map --outline / --find-all before briefing; line numbers in briefs are advisory.
        PUBLIC SURFACE: doc/plans/briefs/stage-throughput/verdict-in-place/contracts.md. The contract session reads it before writing a test. Contract files are declared with plain mod items only (never #[path]) and import only crate-visible items; a private helper is copied. Frozen files pass through the commit hook: cargo fmt them, functions under 50 lines, files under 400. Tests that start a stand-in process or take a flock follow doc/loom/knowledge/conventions/host-job-test-guards.md.
        WAVE: one wave, ONE message, two workers on DISJOINT files. Spawn BY AGENT TYPE (opus row loom-senior-software-engineer with no effort override, sonnet row loom-software-engineer), each with a short fixed prompt plus "Read doc/plans/briefs/stage-throughput/common.md and your brief <path> in full before anything else." Workers NEVER spawn subagents. Wait with one loom subagents watch.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | resume | Lease, transition, keep-or-retire at verdict apply, signal refresh | opus | src/fs/verdict_wait_lease.rs; src/fs/verdict_wait_lease_tests.rs; src/fs/mod.rs; src/models/stage/mod.rs; src/models/stage/transitions.rs; src/models/stage/lifecycle.rs; src/models/stage/verdict_resume.rs; src/orchestrator/adjudication/apply.rs; src/orchestrator/adjudication/apply_persist.rs; src/orchestrator/adjudication/requeue.rs; src/orchestrator/adjudication/mod.rs; src/orchestrator/adjudication/scan.rs; src/orchestrator/adjudication/closed_disputes.rs; src/orchestrator/adjudication/plan_patch.rs; src/orchestrator/core/verdict_apply.rs; src/orchestrator/core/verdict_apply_tests.rs; src/orchestrator/core/verdict_resume.rs; src/orchestrator/core/verdict_resume_tests.rs; src/orchestrator/core/verdict_completion.rs; src/orchestrator/core/event_handler.rs; src/orchestrator/core/event_handler/verdict_retirement_tests.rs; src/orchestrator/terminal/launch/mod.rs; src/orchestrator/terminal/launch/prepare.rs; src/orchestrator/terminal/launch/prepare/host.rs | common.md | doc/plans/briefs/stage-throughput/verdict-in-place/resume.md |
        | verdict-wait | The loom stage verdict command | sonnet | src/commands/stage/verdict_wait.rs; src/commands/stage/verdict_wait/round.rs; src/commands/stage/verdict_wait/report.rs; src/commands/stage/verdict_wait/tests.rs; src/commands/stage/mod.rs; src/cli/types_stage.rs; src/cli/dispatch_stage.rs; src/fs/dispute_lock.rs | common.md | doc/plans/briefs/stage-throughput/verdict-in-place/verdict-wait.md |

        ORDER INSIDE THE WAVE: resume writes the lease API (src/fs/verdict_wait_lease.rs) and the adjudication/mod.rs re-exports first; both are pinned in both briefs, so verdict-wait codes against them and builds once they exist. The mod lines the contract session added (src/fs/mod.rs, src/orchestrator/core/event_handler.rs, src/commands/stage/mod.rs) stay.
        INVARIANTS: a session continues only when it is alive, is the stage's recorded session and its only retirable agent, and holds the flock; the stage moves from NeedsAdjudication to Executing only when no dispute is unanswered or unapplied; a kept session never runs beside a daemon completion or an escalation of the same stage; every exit of the wait command releases the lease, and it prints resumed only when the stage file shows Executing naming its session.
        AFTER THE WAVE: cargo fmt --all; compile once; the logic probe with the INVARIANTS line; the review rounds (one reviewer with the loom-concurrency and loom-security-audit skills on the handshake between the wait and the apply, the lease probe and the paths that still retire; all findings of a round to ONE loom-software-engineer fix worker, a failed fix moves to loom-senior-software-engineer) with one loom check verdict-in-place beside the final review. CRITICAL PATH: about 85 minutes.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too), including every symbol that moved and stale-knowledge notes for architecture/adjudication-lifecycle.md and mistakes/adjudication-autonomy-deadlock.md where they say a disputing session always ends; NEVER loom knowledge; NEVER Claude Code auto-memory.
      files:
        - "src/fs/mod.rs"
        - "src/fs/verdict_wait_lease.rs"
        - "src/fs/verdict_wait_lease_tests.rs"
        - "src/fs/verdict_wait_lease_contract_tests.rs"
        - "src/fs/dispute_lock.rs"
        - "src/models/stage/**"
        - "src/orchestrator/adjudication/apply.rs"
        - "src/orchestrator/adjudication/apply_persist.rs"
        - "src/orchestrator/adjudication/requeue.rs"
        - "src/orchestrator/adjudication/mod.rs"
        - "src/orchestrator/adjudication/scan.rs"
        - "src/orchestrator/adjudication/closed_disputes.rs"
        - "src/orchestrator/adjudication/plan_patch.rs"
        - "src/orchestrator/core/verdict_apply.rs"
        - "src/orchestrator/core/verdict_apply_tests.rs"
        - "src/orchestrator/core/verdict_resume.rs"
        - "src/orchestrator/core/verdict_resume_tests.rs"
        - "src/orchestrator/core/verdict_completion.rs"
        - "src/orchestrator/core/event_handler.rs"
        - "src/orchestrator/core/event_handler/verdict_retirement_tests.rs"
        - "src/orchestrator/core/event_handler/verdict_resume_contract_tests.rs"
        - "src/orchestrator/terminal/launch/mod.rs"
        - "src/orchestrator/terminal/launch/prepare.rs"
        - "src/orchestrator/terminal/launch/prepare/host.rs"
        - "src/cli/types_stage.rs"
        - "src/cli/dispatch_stage.rs"
        - "src/commands/stage/mod.rs"
        - "src/commands/stage/verdict_wait.rs"
        - "src/commands/stage/verdict_wait/**"
        - "src/commands/stage/verdict_wait_contract_tests.rs"
      before_stage:
        - command: "rg -qF 'fn retire_disputing_agents' src/orchestrator/core/event_handler/stage_takedown.rs"
          description: "the retirement this stage makes conditional is where the briefs place it"
      after_stage:
        - command: "target/debug/loom stage --help | rg -q '^ +verdict '"
          description: "the built binary lists the verdict subcommand of loom stage"
      acceptance:
        - command: "cargo build --all-targets"
          timeout_secs: 1800
        - command: "cargo test --lib fs::"
          timeout_secs: 1200
        - "cargo test --lib models::stage"
        - "cargo test --lib orchestrator::adjudication::"
        - "cargo test --lib orchestrator::core::"
        - "cargo test --lib orchestrator::monitor::"
        - "cargo test --lib commands::stage::"
        - "cargo test --lib commands::hook::idle_stop"
        - "cargo test --lib commands::stage::verdict_wait_contract_tests"
        - "cargo test --test adjudication_e2e"
        - "cargo test --test maintainability"
        - command: "cargo clippy --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --check"
      wiring:
        - source: "src/orchestrator/core/verdict_apply.rs"
          pattern: "waiting_session_to_keep"
          description: "verdict apply asks whether the disputing session is waiting"
        - source: "src/cli/dispatch_stage.rs"
          pattern: "verdict_wait"
          description: "the stage command dispatches the verdict wait"
        - source: "src/commands/stage/verdict_wait.rs"
          pattern: "VerdictWaitLease"
          description: "the wait command holds the lease the daemon probes"
      contracts:
        - id: waiting-session-survives-its-verdict
          file: src/orchestrator/core/event_handler/verdict_resume_contract_tests.rs
          test: orchestrator::core::event_handler::verdict_resume_contract_tests::a_session_holding_the_lease_survives_the_verdict
          scenario: "a stage in NeedsAdjudication whose recorded session is a live stand-in process holding the verdict-wait lease, and one dispute with a needs-more-evidence verdict recorded; apply_pending_verdicts"
          rejects: "an apply that retires every disputing session, so each verdict costs a fresh session and its context: the process is dead, the session changed or the stage is not Executing"
        - id: session-without-lease-is-retired
          file: src/orchestrator/core/event_handler/verdict_resume_contract_tests.rs
          test: orchestrator::core::event_handler::verdict_resume_contract_tests::a_live_session_without_the_lease_is_retired
          scenario: "the same state with a live session that holds no lease"
          rejects: "an apply that keeps any live session, adopting one that ended its turn and never reads the amended criteria"
        - id: sibling-dispute-holds-the-stage
          file: src/orchestrator/core/event_handler/verdict_resume_contract_tests.rs
          test: orchestrator::core::event_handler::verdict_resume_contract_tests::an_unanswered_sibling_keeps_the_stage_in_adjudication
          scenario: "two dispute requests and a verdict for the first only, with the session holding the lease; apply_pending_verdicts"
          rejects: "a resume on the first verdict, which returns the session to Executing while a dispute is unanswered"
        - id: held-verdict-retires-kept-session
          file: src/orchestrator/core/event_handler/verdict_resume_contract_tests.rs
          test: orchestrator::core::event_handler::verdict_resume_contract_tests::a_held_verdict_retires_the_kept_session
          scenario: "a lease-holding live session and an accepted integrity dispute, the verdict that lets the daemon finish the stage itself; apply_pending_verdicts"
          rejects: "a kept session left running beside the daemon's own completion: the process is alive or the stage shows Executing"
        - id: dead-holder-lease-is-free
          file: src/fs/verdict_wait_lease_contract_tests.rs
          test: fs::verdict_wait_lease_contract_tests::a_lease_file_without_a_live_holder_reads_free
          scenario: "a lease file whose record names the stage and the session, left by a holder that dropped its lock; the probe"
          rejects: "a lease read from the file's content alone, which a crashed wait leaves behind"
        - id: symlinked-lease-is-refused
          file: src/fs/verdict_wait_lease_contract_tests.rs
          test: fs::verdict_wait_lease_contract_tests::a_symlinked_lease_file_is_never_held
          scenario: "the lease path is a symlink to a regular file in another directory on which an open descriptor holds an exclusive flock; the probe"
          rejects: "a probe that follows the link and reports a lock some other process holds as the session's lease"
        - id: verdict-wait-prints-amendments
          file: src/commands/stage/verdict_wait_contract_tests.rs
          test: commands::stage::verdict_wait_contract_tests::a_resumed_wait_prints_ruling_amendment_and_feedback
          scenario: "run_wait with a sleep closure that plays the daemon: it applies an accept verdict that replaces acceptance[0], writes the feedback file and moves the stage to Executing naming the session"
          rejects: "a wait that prints only that the session resumed, leaving it to continue against criteria it never saw"
        - id: verdict-wait-refused-with-worker-out
          file: src/commands/stage/verdict_wait_contract_tests.rs
          test: commands::stage::verdict_wait_contract_tests::a_wait_with_a_worker_out_is_refused_and_holds_no_lease
          scenario: "an active subagent of the session in the lifecycle journal; run_wait, then the lease probe"
          rejects: "a wait that takes the lease while a worker still edits the tree, so the judge rules on a moving tree and the session is kept"

    - id: codex-lane
      name: "Chained codex units and a report at the deadline"
      summary: "loom subagents start --after queues a codex unit behind others and the daemon starts it when they succeed; a unit that reaches its deadline leaves a report of what it finished; loom subagents watch waits through queued units."
      stage_type: standard
      skills: ["loom-rust", "loom-concurrency"]
      implementers: ["claude"]
      subagent_timeout_secs: 1200
      working_dir: "loom"
      dependencies: []
      description: |
        Build stage codex-lane of doc/plans/PLAN-stage-throughput.md (IN_PROGRESS-PLAN-stage-throughput.md once running): Decision 7. Read doc/plans/briefs/stage-throughput/common.md first. No codex runs in this stage: the lane is proved with stand-in programs and scripted peers.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is loom/; YAML paths are package-relative; brief paths are repo-relative. Locate every seam with loom map --outline / --find-all before briefing; line numbers in briefs are advisory.
        PUBLIC SURFACE: doc/plans/briefs/stage-throughput/codex-lane/contracts.md. The contract session reads it before writing a test. In-crate contract files are declared with plain mod items only (never #[path]) and import only crate-visible items; the watch contract is its own test target, tests/queued_native_wait_contracts.rs, and may include tests/subagent_owned_wait/support.rs with #[path]. Frozen files pass through the commit hook: cargo fmt them, functions under 50 lines, files under 400.
        WAVE: one wave, ONE message, three workers on DISJOINT files. Spawn BY AGENT TYPE (opus row loom-senior-software-engineer with no effort override, sonnet rows loom-software-engineer), each with a short fixed prompt plus "Read doc/plans/briefs/stage-throughput/common.md and your brief <path> in full before anything else." Workers NEVER spawn subagents. Wait with one loom subagents watch.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | chain | Queued state, admission, the daemon's start and cancel of queued units | opus | src/native_worker/ids.rs; src/native_worker/model.rs; src/native_worker/index.rs; src/native_worker/index_fold.rs; src/native_worker/index_jobs.rs; src/native_worker/store.rs; src/native_worker/admission.rs; src/native_worker/admission_chain.rs; src/native_worker/admission_tests.rs; src/native_worker/runner.rs; src/native_worker/runner_chain.rs; src/native_worker/runner_chain_tests.rs; src/native_worker/runner_recover.rs; src/native_worker/ingress_contract_tests.rs; src/relay/payload.rs; src/relay/payload_tests.rs; src/orchestrator/core/inbox_drain/worker_control.rs; src/orchestrator/core/inbox_drain/worker_control_tests.rs | common.md | doc/plans/briefs/stage-throughput/codex-lane/chain.md |
        | handoff | The hand-off turn at the deadline | sonnet | src/native_worker/machine/mod.rs; src/native_worker/machine/turns.rs; src/native_worker/machine/handoff.rs; src/native_worker/machine/tests_handoff.rs; src/native_worker/machine/tests_cancel.rs; src/native_worker/machine/tests.rs; src/native_worker/supervisor/mod.rs; src/native_worker/supervisor/tests.rs | common.md | doc/plans/briefs/stage-throughput/codex-lane/handoff.md |
        | cli-and-watch | The --after flag, views, the watch and the command guard | sonnet | src/commands/subagents/native_args.rs; src/commands/subagents/native_start.rs; src/commands/subagents/native_view.rs; src/commands/subagents/native_cli_tests.rs; src/commands/subagents/native_cli_parse_tests.rs; src/commands/subagents/native_cli_view_tests.rs; src/commands/subagents/wait/native.rs; src/commands/subagents/wait/mod.rs; src/commands/subagents/wait/output.rs; src/commands/subagents/wait/native_tests.rs; src/commands/subagents/wait/native_contract_tests.rs; src/hooks/guard/relay/control_subagents/grammar.rs; src/hooks/guard/relay/control_subagents/tests.rs; src/commands/status/ui/tui/ledger/tokens_jobs.rs; src/commands/status/ui/tui/ledger/tokens_jobs_tests.rs | common.md | doc/plans/briefs/stage-throughput/codex-lane/cli-and-watch.md |

        ORDER INSIDE THE WAVE: chain adds the shared types in its first step (the Queued and Dequeued events, Phase::Queued, Predecessor, the after field of the start request, create_queued_invocation); they are pinned in the chain and cli-and-watch briefs, so cli-and-watch codes against them and builds once they exist. Other test files under src/native_worker/ that only need a literal updated for a new field go to chain. The mod lines the contract session added (src/native_worker/mod.rs) stay. The existing test tests_cancel.rs::deadline_with_active_turn_interrupts_arms_grace_and_times_out now expects the hand-off turn.
        INVARIANTS: a queued unit is spawned at most once, across ticks, runners and a daemon restart; it starts only when every predecessor succeeded and released ownership; at most six units of a stage hold a slot and at most 32 are queued; a unit whose predecessor did not succeed never starts and ends cancelled naming that predecessor; a unit past its deadline ends timed out whether or not it left a report, and never later than the hand-off bound.
        INTEGRITY: the existing deadline test changes its expectation and literals gain fields (ingress_contract_tests.rs, wait/native_contract_tests.rs). After the final review, file the events in ONE loom stage dispute-integrity codex-lane with the ids from loom stage review integrity codex-lane, reason "queued units and the deadline hand-off turn (plan Decision 7)".
        AFTER THE WAVE: cargo fmt --all; compile once; the logic probe with the INVARIANTS line; the review rounds (one reviewer with the loom-concurrency skill on the exactly-once start, the cap, recovery of queued records and the hand-off timer; all findings of a round to ONE loom-software-engineer fix worker, a failed fix moves to loom-senior-software-engineer) with one loom check codex-lane beside the final review. CRITICAL PATH: about 85 minutes.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too), including every symbol that moved and a stale-knowledge note for each knowledge section on native codex workers the change contradicts; NEVER loom knowledge; NEVER Claude Code auto-memory.
      files:
        - "src/native_worker/**"
        - "src/relay/payload.rs"
        - "src/relay/payload_tests.rs"
        - "src/orchestrator/core/inbox_drain/worker_control.rs"
        - "src/orchestrator/core/inbox_drain/worker_control_tests.rs"
        - "src/commands/subagents/**"
        - "src/hooks/guard/relay/control_subagents/**"
        - "src/commands/status/ui/tui/ledger/tokens_jobs.rs"
        - "src/commands/status/ui/tui/ledger/tokens_jobs_tests.rs"
        - "tests/queued_native_wait_contracts.rs"
      before_stage:
        - command: "rg -qF 'NATIVE_DEADLINE_SECS' src/native_worker/ids.rs"
          description: "the native worker deadline this stage extends is where the briefs place it"
      after_stage:
        - command: "target/debug/loom subagents start --help | rg -qF -- '--after'"
          description: "the built binary offers loom subagents start --after"
      acceptance:
        - command: "cargo build --all-targets"
          timeout_secs: 1800
        - command: "cargo test --lib native_worker::"
          timeout_secs: 1200
        - "cargo test --lib relay::"
        - "cargo test --lib orchestrator::core::inbox_drain::"
        - "cargo test --lib commands::subagents::"
        - "cargo test --lib hooks::guard::relay::"
        - "cargo test --lib tokens_jobs"
        - "cargo test --test subagent_owned_wait"
        - "cargo test --test queued_native_wait_contracts"
        - "cargo test --test maintainability"
        - command: "cargo clippy --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --check"
      wiring:
        - source: "src/native_worker/runner.rs"
          pattern: "advance_queues"
          description: "the daemon's native runner advances queued units on each tick"
        - source: "src/native_worker/machine/*.rs"
          pattern: "begin_handoff"
          description: "the deadline starts the hand-off turn"
        - source: "src/commands/subagents/native_start.rs"
          pattern: "after"
          description: "the start command passes the predecessors to admission"
      contracts:
        - id: queued-unit-starts-after-success
          file: src/native_worker/chain_contract_tests.rs
          test: native_worker::chain_contract_tests::a_queued_unit_starts_once_its_predecessor_succeeded
          scenario: "unit-a settled Succeeded and released, unit-b created queued behind it and reading Phase::Queued; one runner tick with a stand-in program that logs its arguments"
          rejects: "a runner that never starts a queued unit: no spawn naming unit-b's directory, or no Dequeued event in its log"
        - id: queued-unit-starts-once
          file: src/native_worker/chain_contract_tests.rs
          test: native_worker::chain_contract_tests::a_ready_unit_is_spawned_once_across_ticks
          scenario: "a predecessor that succeeded and released; two ticks of one runner and one tick of a second runner over the same work directory"
          rejects: "a runner that spawns on every tick while the unit still reads as queued, two workers on one unit"
        - id: queued-unit-cancelled-on-timeout
          file: src/native_worker/chain_contract_tests.rs
          test: native_worker::chain_contract_tests::a_timed_out_predecessor_cancels_the_queued_unit
          scenario: "a predecessor whose events end Terminal TimedOut and OwnershipReleased; one tick"
          rejects: "a chain that starts the successor on any terminal outcome or leaves it queued: b is not Cancelled with a reason naming codex:unit-a and timed_out, or a spawn happened"
        - id: queued-unit-holds-no-slot
          file: src/native_worker/chain_contract_tests.rs
          test: native_worker::chain_contract_tests::a_queued_unit_holds_no_slot_of_the_cap
          scenario: "five units that hold a slot, one settled predecessor and two queued units ready behind it, the older created first; one tick"
          rejects: "a cap that counts queued units (nothing starts), a start that ignores the cap (both start), or newest-first order"
        - id: unknown-predecessor-refused
          file: src/native_worker/chain_contract_tests.rs
          test: native_worker::chain_contract_tests::an_unknown_predecessor_is_refused
          scenario: "a start whose after names codex:ghost, never admitted in the stage"
          rejects: "an admission that queues behind a unit that does not exist, a unit that can never start"
        - id: unsafe-predecessor-id-refused
          file: src/native_worker/chain_contract_tests.rs
          test: native_worker::chain_contract_tests::a_predecessor_id_with_a_path_component_is_refused
          scenario: "a start whose after is ../unit-a"
          rejects: "a lookup that joins the id into a path before validating it"
        - id: timeout-leaves-a-report
          file: src/native_worker/handoff_contract_tests.rs
          test: native_worker::handoff_contract_tests::a_timed_out_unit_leaves_a_partial_report
          scenario: "run_session with a stepping clock past the deadline and a scripted peer that completes the interrupted turn, accepts a second turn/start and answers it with a final message"
          rejects: "a deadline that ends the worker at the interrupt and discards what it knows: no report.md, a first line other than 'TIMED OUT: partial work', or an outcome other than TimedOut"
        - id: handoff-turn-is-bounded
          file: src/native_worker/handoff_contract_tests.rs
          test: native_worker::handoff_contract_tests::a_silent_handoff_turn_ends_timed_out_without_a_report
          scenario: "the same peer never completes the hand-off turn and the clock passes its 90 s bound"
          rejects: "a hand-off that waits for the model without a bound, a worker that outlives its deadline"
        - id: watch-waits-through-queued
          file: tests/queued_native_wait_contracts.rs
          test: watch_waits_through_a_queued_unit
          scenario: "a stage whose stall budget is one second and a codex unit queued behind a predecessor, silent for two seconds; the loom binary's subagents watch on it with --timeout 3"
          rejects: "a watch that applies the stall clock to a queued unit and exits 6 instead of waiting to its own timeout, or prints no line naming the predecessor"

    - id: doctrine
      name: "Doctrine, the fix lane, the oversize lint and the help exemption"
      summary: "Signals, the template and the skills tell sessions to check static gaps early, review finished units while others are written, wait for verdicts, chain codex units at effort high, send every fix to a Claude worker, take context from knowledge and the graph and delegate exploration to haiku or sonnet; loom refuses a codex start after a review round, plan verify warns on a stage with more than 16 contracts, and a help call passes the relay guard."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["claude"]
      subagent_timeout_secs: 1200
      working_dir: "."
      dependencies: ["early-gates", "verdict-in-place", "codex-lane"]
      description: |
        Build stage doctrine of doc/plans/PLAN-stage-throughput.md (IN_PROGRESS-PLAN-stage-throughput.md once running): Decisions 8-17 and the doctrine text for Decisions 1-7. Read doc/plans/briefs/stage-throughput/common.md first.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is the repository root; every path is repo-relative and every cargo command takes --manifest-path loom/Cargo.toml. The three earlier stages have merged: locate every seam with loom map --outline / --find-all before briefing, and confirm each command spelling the doctrine text names (loom check --static, loom stage verdict --wait, loom subagents start --after, the scope key of the loom-review block) against the merged code; a spelling that differs is corrected in the text, never in the code.
        PUBLIC SURFACE: doc/plans/briefs/stage-throughput/doctrine/contract-surface.md. The contract session reads it before writing a test. Contract files are declared with plain mod items only (never #[path]) and import only crate-visible items; a private helper is copied. Frozen files pass through the commit hook: cargo fmt them, functions under 50 lines, files under 400.
        WAVE: one wave, ONE message, three workers on DISJOINT files. Spawn BY AGENT TYPE (haiku row loom-software-developer, sonnet rows loom-software-engineer), each with a short fixed prompt plus "Read doc/plans/briefs/stage-throughput/common.md and your brief <path> in full before anything else." Workers NEVER spawn subagents. Wait with one loom subagents watch.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | doctrine-text | Every doctrine surface, the effort constant and the pin tests (D8, D9 text, D12-D17, text for D1-D7) | sonnet | CLAUDE.md.template; skills/loom-orchestration/SKILL.md; skills/loom-orchestration/references/logic-probe.md; skills/loom-plan-writer/SKILL.md; skills/loom-plan-writer/references/codex-implementers.md; skills/loom-plan-writer/references/stage-sizing.md; skills/loom-plan-writer/references/v2-contracts.md; skills/loom-typescript/SKILL.md; agents/loom-code-reviewer.md; README.md; loom-hooks/_common.sh; loom-hooks/codex-forward-guard.sh; loom/src/codex.rs; loom/src/orchestrator/signals/helpers.rs; loom/src/orchestrator/signals/v2_section_review.rs; loom/src/orchestrator/signals/cache/blocks.rs; loom/src/orchestrator/signals/format/helpers.rs; loom/src/orchestrator/signals/format/codex.rs; loom/src/orchestrator/signals/format/codex_native.rs; loom/src/orchestrator/signals/contract/rules.rs; loom/src/orchestrator/signals/contract/choose.rs; loom/src/orchestrator/signals/tests_doctrine_blocks.rs; loom/src/orchestrator/signals/tests_doctrine.rs; loom/src/orchestrator/signals/tests_doctrine_gate.rs; loom/src/orchestrator/signals/tests_doctrine_v2.rs; loom/src/orchestrator/signals/v2_section_tests.rs; loom/src/orchestrator/signals/tests_size.rs; loom/src/orchestrator/signals/contract_tests.rs; loom/src/commands/stage/dispute_transport.rs; loom/src/commands/stage/dispute_next_step.rs; loom/src/commands/stage/dispute_next_step_tests.rs; loom/src/commands/stage/mod.rs; loom/src/verify/completion/guidance.rs; loom/src/verify/completion/guidance_tests.rs | common.md | doc/plans/briefs/stage-throughput/doctrine/doctrine-text.md |
        | help-exempt | The relay guard's help and static exemptions (D11) | haiku | loom/src/hooks/guard/relay/relay_guard/kind.rs; loom/src/hooks/guard/relay/relay_guard/mod.rs; loom/src/hooks/guard/relay/relay_guard/help_tests.rs | common.md | doc/plans/briefs/stage-throughput/doctrine/help-exempt.md |
        | lint-and-start-guard | The oversize lint (D10) and the codex start refusal (D9) | sonnet | loom/src/plan/schema/validation/v2_lints/oversized_stage.rs; loom/src/plan/schema/validation/v2_lints/oversized_stage_tests.rs; loom/src/plan/schema/validation/v2_lints/mod.rs; loom/src/commands/subagents/fix_lane.rs; loom/src/commands/subagents/fix_lane_tests.rs; loom/src/commands/subagents/native_start.rs; loom/src/commands/subagents/mod.rs | common.md | doc/plans/briefs/stage-throughput/doctrine/lint-and-start-guard.md |

        The mod lines the contract session added (loom/src/orchestrator/signals/mod.rs, loom/src/hooks/guard/relay/relay_guard/mod.rs, loom/src/plan/schema/tests/mod.rs, loom/src/commands/subagents/mod.rs) stay. doctrine-text's brief quotes every current sentence it replaces and the count of its occurrences; a sentence the merged tree no longer holds is reported, never guessed at. The template and the orchestration skill are capped in bytes (tests_size.rs): the template's edits net to fewer bytes, the skill's cap rises by the bytes added with the reason in the constant's doc comment.
        INVARIANTS: a codex start is refused only when this stage has a well-formed unscoped review round, and an error reading the rounds is reported, never read as either answer; a call that relays keeps its relay line whatever follows a flag; every byte-for-byte copy of a doctrine block still agrees across its surfaces.
        INTEGRITY: pin tests change with the text they pin (doctrine-text's row). After the final review, file the events in ONE loom stage dispute-integrity doctrine with the ids from loom stage review integrity doctrine, reason "doctrine pins follow the reworded doctrine (plan Decisions 8-17)".
        AFTER THE WAVE: cargo fmt --manifest-path loom/Cargo.toml --all; compile once; lint the edited markdown with web/node_modules/.bin/markdownlint-cli2 WITHOUT --fix; the logic probe with the INVARIANTS line; the review rounds (one reviewer on the agreement of every doctrine sentence with the merged commands and on the start refusal; all findings of a round to ONE loom-software-engineer fix worker) with one loom check doctrine beside the final review. CRITICAL PATH: about 60 minutes.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too), and a stale-knowledge note for each knowledge section the new doctrine contradicts (architecture/codex-plugin.md, patterns/subagent-hierarchy.md, patterns/doctrine-cross-surface.md, concerns/agent-rule-bending-hardening.md are known); NEVER loom knowledge; NEVER Claude Code auto-memory.
      files:
        - "CLAUDE.md.template"
        - "skills/loom-orchestration/**"
        - "skills/loom-plan-writer/**"
        - "skills/loom-typescript/SKILL.md"
        - "agents/loom-code-reviewer.md"
        - "README.md"
        - "loom-hooks/**"
        - "loom/src/codex.rs"
        - "loom/src/orchestrator/signals/**"
        - "loom/src/commands/stage/dispute_transport.rs"
        - "loom/src/commands/stage/dispute_next_step.rs"
        - "loom/src/commands/stage/dispute_next_step_tests.rs"
        - "loom/src/commands/stage/mod.rs"
        - "loom/src/verify/completion/guidance.rs"
        - "loom/src/verify/completion/guidance_tests.rs"
        - "loom/src/hooks/guard/**"
        - "loom/src/plan/schema/validation/v2_lints/**"
        - "loom/src/plan/schema/tests/**"
        - "loom/src/commands/subagents/**"
        - "loom/maintainability-baseline.txt"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml --all-targets"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::"
          timeout_secs: 1200
        - "cargo test --manifest-path loom/Cargo.toml --lib hooks::guard::"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan::schema::"
        - "cargo test --manifest-path loom/Cargo.toml --lib commands::subagents::"
        - "cargo test --manifest-path loom/Cargo.toml --lib commands::stage::"
        - "cargo test --manifest-path loom/Cargo.toml --lib verify::completion::"
        - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
        - "bash loom-hooks/tests/codex-forward-guard-native-lane.sh"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - "web/node_modules/.bin/markdownlint-cli2 README.md agents/loom-code-reviewer.md skills/loom-orchestration/SKILL.md skills/loom-orchestration/references/logic-probe.md skills/loom-plan-writer/SKILL.md skills/loom-plan-writer/references/codex-implementers.md skills/loom-plan-writer/references/stage-sizing.md skills/loom-plan-writer/references/v2-contracts.md skills/loom-typescript/SKILL.md"
      wiring:
        - source: "loom/src/commands/subagents/native_start.rs"
          pattern: "fix_lane"
          description: "the codex start asks the fix-lane rule before admission"
        - source: "loom/src/plan/schema/validation/v2_lints/mod.rs"
          pattern: "oversized_stage::"
          description: "plan verify runs the oversize lint"
        - source: "skills/loom-orchestration/SKILL.md"
          pattern: "loom knowledge context --query"
          literal: true
          description: "the orchestration skill's session start names the knowledge pull"
        - source: "CLAUDE.md.template"
          pattern: "loom stage verdict"
          literal: true
          description: "the template names the verdict wait"
      contracts:
        - id: help-call-is-not-a-relay
          file: loom/src/hooks/guard/relay/relay_guard/help_exempt_contract_tests.rs
          test: hooks::guard::relay::relay_guard::help_exempt_contract_tests::a_piped_help_call_is_allowed
          scenario: "relay_guard::check for the Bash command 'loom check --help 2>&1 | head -30'"
          rejects: "a guard that classifies every loom check word as a relay and blocks the piped help call"
        - id: flag-before-help-still-relays
          file: loom/src/hooks/guard/relay/relay_guard/help_exempt_contract_tests.rs
          test: hooks::guard::relay::relay_guard::help_exempt_contract_tests::a_flag_before_help_keeps_the_call_relaying
          scenario: "relay_guard::check for 'loom stage commit s1 -m -h > log'"
          rejects: "an exemption that fires wherever -h appears, letting a commit whose message is -h hide its relay line"
        - id: static-check-is-not-a-relay
          file: loom/src/hooks/guard/relay/relay_guard/help_exempt_contract_tests.rs
          test: hooks::guard::relay::relay_guard::help_exempt_contract_tests::a_piped_static_check_is_allowed
          scenario: "relay_guard::check for 'loom check s1 --static 2>&1 | head -30', and for 'loom check s1 > log'"
          rejects: "a guard that blocks the piped static check, which relays nothing, or one that stops guarding a check that does relay"
        - id: codex-start-refused-after-review
          file: loom/src/commands/subagents/native_cli_fix_lane_contract_tests.rs
          test: commands::subagents::native_cli_fix_lane_contract_tests::a_codex_start_after_a_full_round_is_refused
          scenario: "a stage with one well-formed unscoped review round recorded; loom subagents start --provider codex through start_in"
          rejects: "a start that admits fix work to codex: an exit code other than 3, or a ticket written"
        - id: codex-start-admitted-after-scoped-round
          file: loom/src/commands/subagents/native_cli_fix_lane_contract_tests.rs
          test: commands::subagents::native_cli_fix_lane_contract_tests::a_codex_start_after_a_scoped_round_is_admitted
          scenario: "the same stage with only a scoped round recorded; the same start"
          rejects: "a refusal keyed on any recorded round, which stops first implementations as soon as one unit is reviewed"
        - id: oversized-stage-warns
          file: loom/src/plan/schema/tests/v2_oversized_stage_contract_tests.rs
          test: plan::schema::tests::v2_oversized_stage_contract_tests::a_standard_stage_with_17_contracts_warns
          scenario: "v2_lints::run over a plan whose standard stage has 17 contracts, and over one with 16"
          rejects: "a lint that never fires, fires at 16, or reports an error where a warning is specified"
        - id: codex-effort-is-high
          file: loom/src/orchestrator/signals/effort_doctrine_contract_tests.rs
          test: orchestrator::signals::effort_doctrine_contract_tests::the_codex_section_states_effort_high
          scenario: "format_codex_implementers_section for the native lane, and CODEX_IMPLEMENTER_EFFORT"
          rejects: "doctrine that still launches codex units at xhigh, twice the time the sizing numbers assume"
        - id: signals-name-the-verdict-wait
          file: loom/src/orchestrator/signals/verdict_doctrine_contract_tests.rs
          test: orchestrator::signals::verdict_doctrine_contract_tests::every_prefix_names_the_verdict_wait
          scenario: "the three stable signal prefixes"
          rejects: "a signal that still says filing ends the session, so the session ends its turn and is replaced"
        - id: session-start-names-knowledge-and-delegation
          file: loom/src/orchestrator/signals/session_start_doctrine_contract_tests.rs
          test: orchestrator::signals::session_start_doctrine_contract_tests::session_start_names_knowledge_the_graph_and_delegation
          scenario: "the Session start section of the embedded orchestration skill, whitespace collapsed"
          rejects: "doctrine that lets an opus or fable orchestrator sweep the codebase itself, or that names doc/ as the only docs root"

    - id: integration-verify
      name: "Integration Verification"
      summary: "Confirms on the merged tree that the static check, the verdict wait, the codex chain and the new refusals are wired into the running program, that the full Rust suite, lint and docs pass, and that reviewers found nothing open."
      stage_type: integration-verify
      skills: ["loom-rust", "loom-concurrency", "loom-security-audit"]
      working_dir: "."
      dependencies: ["doctrine"]
      description: |
        Final verification of doc/plans/IN_PROGRESS-PLAN-stage-throughput.md. Verify FUNCTIONAL INTEGRATION, not only tests passing. NEVER Claude Code auto-memory.
        Use parallel subagents and skills to maximize performance.
        CONTEXT: read the plan (its Decisions and the stage sections), doc/plans/briefs/stage-throughput/common.md, loom memory show --all, and the knowledge sections the plan cites. This stage runs at the repository root; three feature stages ran in loom/.
        BUILD AND TEST (zero tolerance; nothing is pre-existing): every acceptance command below, through one loom check integration-verify.
        CODE REVIEW: parallel loom-code-reviewer subagents: (1) concurrency with the loom-concurrency skill: the handshake between loom stage verdict --wait and verdict apply (lease taken and released under the dispute lock, no session kept beside a daemon completion or an escalation, the sweep of a session left on a settled stage), the exactly-once start of a queued codex unit across ticks, runners and a daemon restart, the cap, and the hand-off timer. (2) security with the loom-security-audit skill: the lease probe (O_NOFOLLOW, ownership, link count, the directory check), scope paths and predecessor ids as untrusted input, the unresolved-package match on runner output, the relay guard's exemptions. (3) doctrine against code: every command, flag and message the template, the skills, the agents and the signals name exists with that spelling in the merged binary; every byte-for-byte doctrine block agrees across its surfaces; no surface still sends a fix to codex, states xhigh as the default or says filing a dispute ends the session. Fix or dispute every finding; never defer one.
        SUGGESTIONS: weigh every pending reviewer suggestion the signal lists; resolve each one implemented with loom memory resolve <id> --outcome implemented --reason <what changed>; leave the rest pending.
        FUNCTIONAL (one Bash invocation): build the binary (cargo build --manifest-path loom/Cargo.toml) and with bin=$PWD/loom/target/debug/loom: "$bin" check --help lists --static; "$bin" stage verdict --help lists --wait; "$bin" subagents start --help lists --after; "$bin" plan verify on a copy of this plan under $TMPDIR whose first stage is given 17 contracts prints the oversize warning. Record the transcript summary in loom memory.
        Record discoveries to loom memory for knowledge-distill, including any knowledge file contradicted by the tree: loom memory note "stale-knowledge: ...".
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast"
          timeout_secs: 3600
        - command: "cargo test --manifest-path loom/Cargo.toml --doc --workspace --all-features -- --test-threads=1"
          timeout_secs: 1200
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
      wiring:
        - source: "loom/src/host_verify/child_complete.rs"
          pattern: "run_static"
          description: "completion runs the static gates before acceptance"
        - source: "loom/src/orchestrator/core/verdict_apply.rs"
          pattern: "waiting_session_to_keep"
          description: "verdict apply keeps a waiting session"
        - source: "loom/src/native_worker/runner.rs"
          pattern: "advance_queues"
          description: "the native runner advances queued codex units"
        - source: "loom/src/commands/subagents/native_start.rs"
          pattern: "fix_lane"
          description: "the codex start asks the fix-lane rule"

    - id: knowledge-distill
      name: "Knowledge Distillation"
      summary: "Records what this plan changed about completion order, review rounds, disputes, the codex lane and exploration in the knowledge base, with the slow stage as a mistake entry, and checks the README."
      stage_type: knowledge-distill
      working_dir: "."
      dependencies: ["integration-verify"]
      description: |
        Curate all stage memories into permanent knowledge; check the user docs. NEVER Claude Code auto-memory.
        SINGLE-AGENT: do NOT spawn subagents; memories are compact summaries; keep code spot-reads narrow.
        START with loom memory pending --group (corrections, mistakes, decisions, other); read the plan and the knowledge sections it touches.
        CORRECTIONS FIRST: apply every stale-knowledge memory in place with loom knowledge replace-section <file> "<heading>" "<body>", never loom knowledge update; read each command's output to confirm the heading matched.
        Then curate, current truth only outside the mistakes files: the static gates, loom check --static and the order of completion (the topic covering completion gates); scoped review rounds and what the review gate counts; the verdict wait, the lease and the NeedsAdjudication to Executing edge (architecture/adjudication-lifecycle.md, and the current-state pointers of mistakes/adjudication-autonomy-deadlock.md, keeping its history); queued codex units, the hand-off report and effort high (the topics covering native codex workers and conventions/model-and-effort-config.md); the fix lane rule and the codex start refusal; the oversize lint; the contract run directory order and the unresolved-package refusal (the topic covering contracts); the exploration rule of Decision 17. Record the slow stage as a mistake (what happened: the table in the plan's "Where the time went"; why: the five defects; prevention: the rules this plan added). TIER ROUTING: findings of about 40 lines or fewer go inline in the tier-1 file; larger ones via loom knowledge update <category>/<slug> with a 2-4 line tier-1 summary plus link and loom knowledge annotate --blurb for a new topic. Prefer folding a finding into an existing topic.
        DOCS: README.md already carries the doctrine stage's rows for loom check --static, loom stage verdict --wait, loom subagents start --after and the scope key of a review block; correct any that the merged binary contradicts. Lint with web/node_modules/.bin/markdownlint-cli2 README.md WITHOUT --fix; a non-zero exit with no "markdownlint-cli2 v" banner means the tool never ran.
        SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its topic, then resolve it promoted, merged or discarded.
        RECEIPTS: every memory taken into knowledge gets loom memory resolve <id> --outcome promoted|merged|discarded|deferred right after the write that used it; finish with loom memory pending --strict.
        LAST, if this stage removed structural issues: loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
        - "loom memory pending --strict"
        - "web/node_modules/.bin/markdownlint-cli2 README.md"
        - "web/node_modules/.bin/markdownlint-cli2 README.md 2>&1 | rg -q 'markdownlint-cli2 v'"
      files: ["doc/loom/knowledge/**", "README.md"]
```

<!-- END loom METADATA -->
