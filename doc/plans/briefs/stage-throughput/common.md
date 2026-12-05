# Stage throughput: shared context

Every worker of `doc/plans/PLAN-stage-throughput.md` reads this file first. The plan's
Decisions section is authoritative where the two differ.

## Why this plan exists

One stage of a hosted-planner plan (five units, 159 files, 17 contracts) took about 5.9 hours.
The time went to five places, each a loom defect and none specific to that project:

| Minutes | Where | Defect |
| --- | --- | --- |
| 110 | implementation | one unit ran as five serial cold codex jobs at effort xhigh; lanes advanced in waves that waited for the slowest job |
| 56 | checks before review | a tree-editing pass, the logic probe and the review ran one after the other |
| 112 | review loop | every fix went back to a cold codex job; one hit the 1500 s deadline and returned nothing |
| 47 | completion | blockers surfaced one at a time: a contract frozen with a run directory it could never run from, a wiring gap found after 8.5 minutes of acceptance, three disputes, three session restarts |
| seconds | hook noise | the relay guard refused `loom check --help` |

## Decisions

Each decision has one value. A worker that finds the tree contradicts one records
`loom memory note "plan-conflict: D<n> ..."` and reports it; it does not pick another design.

**D1. A contract runs from its package root.** `resolve_run`
(`src/verify/contracts/run_dir.rs`) picks the run directory in this order: the plan's or the
writer's `cwd`, the recorded cwd, the nearest ancestor holding one of the adapter's
`run_root_markers`, the nearest ancestor that project detection reports as a package whose
runner is this adapter, then the stage `working_dir`. The fourth step is new; it applies to the
adapters whose root marker is not the package manifest (the JS runners), reads the one directory
it is asked about and scans nothing. `committed_marker`
(`src/verify/contracts/choices_validate.rs`) accepts a writer `--cwd` that is such a package
root at the stage base. Vitest's markers stay as they are: a `vite.config.*` alone marks nothing.

**D2. The freeze refuses a red that only proves the run directory is wrong.** A failing run
whose output shows that a bare package specifier could not be resolved (`Cannot find package
'<name>'`, `Cannot find module '<name>'` and `Failed to resolve import "<name>"` where the name
does not start with `.` or `/`) is an environment failure for the JS adapters (`vitest`, `jest`,
`mocha`, `bun-test`, `node-test`). The refusal names the run directory and the package. A
relative import that does not resolve stays an accepted red: the implementation does not exist
yet.

**D3. The vitest filter accepts either title separator.** The vitest adapter builds its `-t`
pattern from the contract's `test` value by replacing every ` > ` with a space, splitting on
single spaces, regex-escaping each word and joining the words with `(?: > | )`, anchored at both
ends. A `test` written with spaces, as the language skill documents for every JS runner, then
selects the test on a vitest that joins titles with ` > ` and on one that joins them with a
space. No other adapter changes.

**D4. Static gates run on demand and first.** `loom check <stage-id> --static` runs only the
gates that read the tree and run no criterion command: `wiring`, `reachable`, unwired files,
duplicate symbols, the knowledge gate, the frozen-file hashes (changed or missing, without
running a contract) and test integrity. It reports the review gate's state as information. It
runs in the calling process (a session or the operator's shell), submits no host job and relays
nothing, so neither refusal of `src/commands/verify_timing.rs` applies; it records no certified
pass and exits non-zero when any gate has a gap. `artifacts` stay out (a build can produce them), and a
`wiring` entry whose source file does not exist is reported as deferred, not as a gap.
`loom stage complete` runs the same gates before acceptance; a gap fails the run at once with
every gap listed and the line `acceptance not run: fix the static gaps first`. The checks that
follow acceptance are unchanged.

**D5. A review round can cover part of the change.** The `loom-review` block takes an optional
`scope:` list of worktree-relative file paths (no globs, no `..`, each a file the stage
changed). The harvest records a scoped round when every scope file is unchanged between the
reviewer's start and its stop, whatever else changed. Findings of a scoped round are open like
any other finding. A scoped round never satisfies the review gate, never counts as "a round is
recorded" for `verify_timing`, and `loom stage review status` labels it. `ReviewRound` gains
`scope: Option<Vec<String>>`.

**D6. A session that waits for its verdict keeps running.** New command
`loom stage verdict <stage-id> --wait <secs>`: it refuses while a worker of the session is out,
holds a wait lease the daemon can observe, blocks until every open dispute of the stage has an
applied verdict (or the timeout, when it prints `pending` and the caller runs it again), then
prints each ruling, the adjudicator's feedback text and every amended criterion or re-frozen
contract. One call waits at most 540 s, because a session's shell tool ends a command at 600 s;
sessions run it in the foreground. The lease is an exclusive `flock` on a file in the session's
scratch directory, which the kernel drops when the holder exits. At verdict apply the daemon
keeps a session that is alive, is the stage's only retirable agent and holds the lease: it moves
the stage `NeedsAdjudication -> Executing` once no dispute is unanswered, then regenerates that
session's signal file in place. A session without the lease is retired as today. A verdict that
qualifies for completion without a session, or that escalates, still takes that path: the kept
session is retired under the same dispute claim. Several disputes may be filed before waiting;
they are judged in order.

**D7. Codex units chain in the daemon, and a timeout leaves a report.**
`loom subagents start --provider codex ... --after codex:<unit>` (repeatable) admits the unit as
queued. Each predecessor is a unit the same session already admitted in the same stage (at
most 8 per unit), so no cycle can form. The daemon starts the unit when every predecessor ended
in success and released ownership, exactly once, and cancels it, with the predecessor named,
when one failed, timed out or was cancelled. A queued unit holds no slot of
the six-unit cap; a stage holds at most 32 queued units. `loom subagents watch` treats a queued
unit as active without a stall clock. At the deadline the worker interrupts the turn and asks
the same thread for one hand-off turn (what is finished, what remains in order, what a successor
must know), bounded at 90 s; the answer is stored as `report.md` under a first line `TIMED OUT:
partial work`, and the outcome stays timed out. When the server refuses the extra turn the
worker ends as it does today. No thread resume across invocations: a unit's context budget is
sized per job, and a cold job costs about 23,000 tokens.

**D8. Codex runs at effort high.** `CODEX_IMPLEMENTER_EFFORT` becomes `high`; every doctrine
surface says `high`, with `xhigh` only for a unit the plan marks as algorithmically hard.

**D9. Fixes never return to codex.** Codex writes first implementations. A failing test, a
failed criterion or a review finding in codex-written code goes to a Claude fix worker
(`loom-software-engineer`, then the escalation ladder). `loom subagents start --provider codex`
is refused (exit 3) once the stage has a well-formed unscoped review round.

**D10. `loom plan verify` warns on an oversized stage.** A `standard` stage with more than 16
contracts gets a warning that names the stage and the count and says to split it at a seam.
Measured on 160 past stages of this repository: median 7, 90th percentile 17; the slow stage had
17.

**D11. The relay guard ignores a help request.** `relay_guard::kind::invocation` returns `None`
when the arguments contain `--help` or `-h` and no argument before it starts with `-`, and for a
`loom check` whose arguments contain `--static` (D4: it relays nothing).

**D12. Doctrine follows the code, in one stage.** Only the `doctrine` stage edits
`CLAUDE.md.template`, `skills/**`, `agents/**`, `loom-hooks/**` text and
`loom/src/orchestrator/signals/**`. The earlier stages add capabilities and CLI help text only.

**D13. The logic probe starts when its files are finished.** The probe may start once every
worker that writes a logic-risk file has returned; its snapshot and restore cover the files in
its scope, and workers on other files may still be out. Its report goes to the first reviewer
that covers those files, scoped or not.

**D14. No tree-editing pass on the critical path.** The plan-writer doctrine tells authors not
to prescribe a pass that edits and restores the tree across a whole stage (a mutation run over
the contracts): nothing can run beside it, and the freeze already proves each contract red. An
author who wants more has the first-round reviewer judge each contract against its `rejects`
text.

**D15. The contract writer is told about the commit hook.** The contract-phase signal says that
frozen files pass through the repository's commit hook when the stage commits, so the writer
reads the hook and keeps the files inside its limits (formatter, size limits, lints that need no
build).

**D16. Stage sizing counts wall-clock time.** The plan-writer doctrine adds a critical-path
estimate: the slowest worker chain, plus the probe, plus one review round and its fixes. A stage
whose estimate passes 90 minutes is split at a seam or says why it cannot be.

**D17. The orchestrator takes context from knowledge and the graph, and delegates
exploration.** The orchestration skill's session-start rule says, in order: read the Knowledge
Brief; read the project's knowledge `INDEX.md` when the project has one
(`doc/loom/knowledge/INDEX.md` unless the project configures another docs root); pull a specific
question with `loom knowledge context --query`; locate code with `loom map` before opening a
file. Exploration beyond one graph lookup or one ranged read always goes to an `Explore`
subagent with a concrete question and a bounded report: haiku for locating, sonnet when the
answer needs reading behaviour, both at effort high. A main session on opus or fable never
sweeps the codebase itself: high-volume reading belongs to the cheaper, faster tiers, and the
expensive tier reads conclusions with `file:line` evidence.

## Conventions every worker follows

- Locate each seam by symbol (`loom map --outline <file>`, `loom map --find-all <symbol>`)
  before editing. Line numbers in a brief are advisory; record a moved name with `loom memory`.
- No backwards compatibility and no migration code: loom is unreleased.
- General behaviour for any project and language. Nothing may depend on this repository's
  layout; fixtures build their trees under a `TempDir`.
- Limits: 400 lines a file (test files excepted), 50 lines a function. The commit hook runs
  `cargo test --test maintainability`; a function you shrink lowers its row in
  `loom/maintainability-baseline.txt` in the same commit, and you never raise a row.
- Errors: `anyhow` with context at the command boundary, the module's existing typed errors
  inside it. No new error framework.
- Tests that need a facility the sandbox may refuse follow the guards of
  `doc/loom/knowledge/conventions/host-job-test-guards.md`.
- Frozen contract files are read-only. A contract you believe wrong is reported to the
  orchestrator, never edited.
- Subagents run no git command and never the full suite. Compile freely; run the tests of the
  module you changed.
